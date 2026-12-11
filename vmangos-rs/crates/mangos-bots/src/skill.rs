//! Skill contract framework: the shared runner every leveling skill plugs into.
//!
//! Decision 93 (`docs/BOT_LEVELING_DESIGN.md`, skill library): each skill is
//! a goal with preconditions, a success condition, a timeout, and **named
//! failure reasons** — the reasons are what the bench logs record, and what
//! make hill-climb regressions diagnosable. Every skill is **interruptible
//! with a clean handoff**: most bot deaths happen at skill boundaries, not
//! inside skills.
//!
//! Shape of the contract (mirrors the `bot_sim.py` oracle, where
//! `Runner.work_quest` returns `"complete"`, `"died"`, or `"stuck"`):
//!
//! - [`BotSkill`] is the trait later slices implement (`Travel`, `Engage`,
//!   `Combat`, `Recover`, `KillObjective`, the two `CollectObjective`
//!   variants, `InteractObjective`, `EscortObjective`, `QuestAdmin`,
//!   `TownTrip`, `DeathRecovery`, `Disengage`).
//! - [`SkillRunner`] owns the active skill: it gates `start` on
//!   preconditions, enforces the timeout as an **absolute deadline** (never
//!   a countdown, per `.agents/rules/bots.md`), and converts a combat tick
//!   into an interrupt with a recorded handoff instead of letting the skill
//!   die mid-stride.
//! - [`SkillDone`] carries the terminal outcome with bench-stable names
//!   (`success` / `failed` / `interrupted` plus the named reason), which the
//!   eval layer serialises through `bench_trace::skill_start/skill_end`.
//!
//! Composition, not rewrite: the planner/skill layer sits above the scored
//! `BehaviorSet` combat layers. A skill's tick may score and run behaviour
//! sets internally; the runner never replaces them. The runner is also
//! default-off: nothing in `world_actor` constructs one, so production bots
//! behave exactly as before until a later slice wires it in (bench first).

use crate::context::SituationContext;
use crate::tuning::BotTuning;

/// Canonical skill names from the design's first skill set. The two
/// `CollectObjective` variants share one design entry but are distinct
/// skills with different dominant failure modes (drop-rate variance versus
/// navigation), so they get distinct names here.
pub const SKILL_NAMES: [&str; 13] = [
    "Travel",
    "Engage",
    "Combat",
    "Recover",
    "KillObjective",
    "CollectObjectiveDrops",
    "CollectObjectiveObjects",
    "InteractObjective",
    "EscortObjective",
    "QuestAdmin",
    "TownTrip",
    "DeathRecovery",
    "Disengage",
];

/// Named failure reasons. These strings are what the bench logs record, so
/// they are stable bench vocabulary: renaming one breaks trace comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillFailure {
    /// `start` (or a tick) found the skill's preconditions unmet.
    PreconditionFailed,
    /// The absolute deadline passed before the success condition held.
    Timeout,
    /// The skill cannot make progress (oracle's `"stuck"`).
    Stuck,
    /// The skill's target is gone (dead despawn, lost tag race).
    TargetLost,
}

impl SkillFailure {
    /// Bench-stable name recorded in `skill_end` events.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            SkillFailure::PreconditionFailed => "precondition_failed",
            SkillFailure::Timeout => "timeout",
            SkillFailure::Stuck => "stuck",
            SkillFailure::TargetLost => "target_lost",
        }
    }
}

/// Terminal outcome of one skill invocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillOutcome {
    /// The success condition held.
    Success,
    /// The skill failed for a named reason.
    Failed(SkillFailure),
    /// Another skill preempted this one (clean handoff, not a failure).
    /// `by` names the preempting skill; `"Combat"` when combat interrupted
    /// a non-combat skill.
    Interrupted { by: &'static str },
}

impl SkillOutcome {
    /// Bench-stable outcome bucket recorded in `skill_end` events.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            SkillOutcome::Success => "success",
            SkillOutcome::Failed(_) => "failed",
            SkillOutcome::Interrupted { .. } => "interrupted",
        }
    }

    /// Bench-stable reason recorded in `skill_end` events: `None` on
    /// success, the failure name on failure, `"interrupted"` on interrupt
    /// (the preempting skill travels in the event's `by` field).
    #[must_use]
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            SkillOutcome::Success => None,
            SkillOutcome::Failed(failure) => Some(failure.as_str()),
            SkillOutcome::Interrupted { .. } => Some("interrupted"),
        }
    }
}

/// One tick of skill work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillStep {
    /// Still working; the runner keeps this skill active.
    InProgress,
    /// Terminal: the runner records the outcome and goes idle.
    Done(SkillOutcome),
}

/// The contract every skill implements. Later slices provide the thirteen
/// skills; this trait is the plug-in surface they share.
pub trait BotSkill: Send {
    /// Debug label; one of [`SKILL_NAMES`] for real skills.
    fn name(&self) -> &'static str;

    /// Gate checked at `start` (and only there): `Err` refuses the
    /// invocation with a named reason instead of wedging the runner.
    ///
    /// # Errors
    ///
    /// Returns the named [`SkillFailure`] when the skill must not start.
    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure>;

    /// Whether the goal already holds (checked every tick before working,
    /// so a skill that starts complete succeeds without side effects).
    fn is_complete(&self, ctx: &SituationContext) -> bool;

    /// Skill timeout in seconds. Thresholds come from the shared
    /// [`BotTuning`] set (global or per-class only, never per-zone); the
    /// default implementation returns the global skill timeout.
    fn timeout_s(&self, tune: &BotTuning) -> f32 {
        tune.skill_default_timeout_s
    }

    /// Whether a combat tick preempts this skill. Non-combat skills return
    /// `true` (Travel interrupted by combat, Recover by an add); the Combat
    /// skill itself returns `false`.
    fn interrupt_on_combat(&self) -> bool {
        true
    }

    /// One tick of work. Must be side-effect free when it returns
    /// [`SkillStep::InProgress`] without having acted; returning `Done`
    /// hands the terminal outcome to the runner.
    fn on_tick(&mut self, ctx: &SituationContext, tune: &BotTuning) -> SkillStep;

    /// Clean-handoff hook, called exactly once when the runner preempts or
    /// times out the skill (stop movement, drop channel state). Must be
    /// idempotent: the runner may call it on an already-idle skill after a
    /// tick race, and it must not panic or wedge.
    fn on_interrupt(&mut self, by: &'static str);
}

/// Terminal record of one skill invocation, for the bench trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkillDone {
    /// Skill that ran.
    pub skill: &'static str,
    /// How it ended.
    pub outcome: SkillOutcome,
    /// Runner seconds from `start` to terminal (for `skill_end`).
    pub elapsed_s: f32,
    /// Preempting skill on interrupt, else `None`.
    pub by: Option<&'static str>,
}

/// The last handoff: which skill was preempted and by what, so the planner
/// re-plans from the boundary instead of resuming blind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillHandoff {
    /// Skill that was preempted.
    pub from: &'static str,
    /// Skill that preempted it (`"Combat"` on a combat interrupt).
    pub by: &'static str,
}

/// Owns the active skill: precondition gate, absolute-deadline timeout, and
/// combat interrupt with a recorded handoff. One runner per bot; the
/// planner starts the next skill after each [`SkillDone`].
#[derive(Default)]
pub struct SkillRunner {
    active: Option<ActiveSkill>,
    last_handoff: Option<SkillHandoff>,
}

struct ActiveSkill {
    skill: Box<dyn BotSkill>,
    deadline_s: f64,
    started_s: f64,
}

impl SkillRunner {
    /// Empty runner: no active skill, no handoff.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a skill is currently running.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Name of the running skill, if any.
    #[must_use]
    pub fn active_name(&self) -> Option<&'static str> {
        self.active.as_ref().map(|active| active.skill.name())
    }

    /// The last interrupt handoff, if any.
    #[must_use]
    pub fn last_handoff(&self) -> Option<SkillHandoff> {
        self.last_handoff
    }

    /// Starts a skill after its precondition gate. `now_s` is the runner
    /// clock (same clock as `tick`); the deadline is stored as an absolute
    /// timestamp so a variable tick rate cannot stretch or shrink it.
    /// Starting while a skill is active replaces it without an interrupt
    /// record — the planner owns sequencing, so a replace is a re-plan,
    /// not a preemption.
    ///
    /// # Errors
    ///
    /// Returns the named [`SkillFailure`] when the skill's preconditions
    /// fail; the runner is left unchanged (a previously active skill keeps
    /// running).
    pub fn start(
        &mut self,
        skill: Box<dyn BotSkill>,
        ctx: &SituationContext,
        tune: &BotTuning,
        now_s: f64,
    ) -> Result<(), SkillFailure> {
        skill.check_preconditions(ctx)?;
        let timeout_s = f64::from(skill.timeout_s(tune)).max(0.0);
        self.active = Some(ActiveSkill {
            skill,
            deadline_s: now_s + timeout_s,
            started_s: now_s,
        });
        Ok(())
    }

    /// Requests preemption from outside the tick (planner re-plan). Calls
    /// the handoff hook, records the handoff, and goes idle. Returns the
    /// terminal record, or `None` when no skill was active.
    pub fn interrupt(&mut self, now_s: f64, by: &'static str) -> Option<SkillDone> {
        let mut active = self.active.take()?;
        active.skill.on_interrupt(by);
        self.last_handoff = Some(SkillHandoff {
            from: active.skill.name(),
            by,
        });
        Some(SkillDone {
            skill: active.skill.name(),
            outcome: SkillOutcome::Interrupted { by },
            elapsed_s: (now_s - active.started_s).max(0.0) as f32,
            by: Some(by),
        })
    }

    /// Advances the active skill one tick. Returns `Some(done)` exactly once
    /// per invocation, when the skill succeeds, fails, times out, or is
    /// preempted by combat. Order per tick: combat interrupt first (a
    /// boundary death beats a success claim), then timeout, then the
    /// already-complete fast path, then the skill's own tick.
    pub fn tick(
        &mut self,
        ctx: &SituationContext,
        tune: &BotTuning,
        now_s: f64,
    ) -> Option<SkillDone> {
        let active = self.active.as_mut()?;
        if ctx.in_combat && active.skill.interrupt_on_combat() {
            let name = active.skill.name();
            let started_s = active.started_s;
            active.skill.on_interrupt("Combat");
            self.active = None;
            self.last_handoff = Some(SkillHandoff {
                from: name,
                by: "Combat",
            });
            return Some(SkillDone {
                skill: name,
                outcome: SkillOutcome::Interrupted { by: "Combat" },
                elapsed_s: (now_s - started_s).max(0.0) as f32,
                by: Some("Combat"),
            });
        }
        if now_s >= active.deadline_s {
            let name = active.skill.name();
            let started_s = active.started_s;
            active.skill.on_interrupt("Timeout");
            self.active = None;
            return Some(SkillDone {
                skill: name,
                outcome: SkillOutcome::Failed(SkillFailure::Timeout),
                elapsed_s: (now_s - started_s).max(0.0) as f32,
                by: None,
            });
        }
        if active.skill.is_complete(ctx) {
            let done = SkillDone {
                skill: active.skill.name(),
                outcome: SkillOutcome::Success,
                elapsed_s: (now_s - active.started_s).max(0.0) as f32,
                by: None,
            };
            self.active = None;
            return Some(done);
        }
        match active.skill.on_tick(ctx, tune) {
            SkillStep::InProgress => None,
            SkillStep::Done(outcome) => {
                let done = SkillDone {
                    skill: active.skill.name(),
                    outcome,
                    elapsed_s: (now_s - active.started_s).max(0.0) as f32,
                    by: match outcome {
                        SkillOutcome::Interrupted { by } => Some(by),
                        _ => None,
                    },
                };
                if let SkillOutcome::Interrupted { by } = outcome {
                    self.last_handoff = Some(SkillHandoff {
                        from: done.skill,
                        by,
                    });
                }
                self.active = None;
                Some(done)
            }
        }
    }
}

impl std::fmt::Debug for SkillRunner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SkillRunner")
            .field(
                "active",
                &self.active.as_ref().map(|active| active.skill.name()),
            )
            .field("last_handoff", &self.last_handoff)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench_trace;

    /// JEF-93 done-criterion stub: configurable precondition gate,
    /// completion flag, and tick countdown, recording handoff-hook calls.
    struct StubSkill {
        name: &'static str,
        preconditions_ok: bool,
        complete: bool,
        ticks_left: u32,
        interrupts: Vec<String>,
        combat_sensitive: bool,
    }

    impl StubSkill {
        fn stub() -> Self {
            Self {
                name: "Travel",
                preconditions_ok: true,
                complete: false,
                ticks_left: 2,
                interrupts: Vec::new(),
                combat_sensitive: true,
            }
        }
    }

    impl BotSkill for StubSkill {
        fn name(&self) -> &'static str {
            self.name
        }

        fn check_preconditions(&self, _ctx: &SituationContext) -> Result<(), SkillFailure> {
            if self.preconditions_ok {
                Ok(())
            } else {
                Err(SkillFailure::PreconditionFailed)
            }
        }

        fn is_complete(&self, _ctx: &SituationContext) -> bool {
            self.complete
        }

        fn interrupt_on_combat(&self) -> bool {
            self.combat_sensitive
        }

        fn on_tick(&mut self, _ctx: &SituationContext, _tune: &BotTuning) -> SkillStep {
            if self.ticks_left == 0 {
                return SkillStep::Done(SkillOutcome::Success);
            }
            self.ticks_left -= 1;
            if self.ticks_left == 0 {
                SkillStep::Done(SkillOutcome::Success)
            } else {
                SkillStep::InProgress
            }
        }

        fn on_interrupt(&mut self, by: &'static str) {
            self.interrupts.push(by.to_owned());
        }
    }

    fn ctx() -> (SituationContext, BotTuning) {
        (SituationContext::default(), BotTuning::default())
    }

    #[test]
    fn stub_invocation_succeeds_with_named_success_outcome() {
        let (ctx, tune) = ctx();
        let mut runner = SkillRunner::new();
        assert!(
            runner
                .start(Box::new(StubSkill::stub()), &ctx, &tune, 0.0)
                .is_ok()
        );
        assert_eq!(runner.active_name(), Some("Travel"));
        // First tick works, second tick completes.
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        let done = runner.tick(&ctx, &tune, 2.0).expect("stub finishes");
        assert_eq!(done.skill, "Travel");
        assert_eq!(done.outcome, SkillOutcome::Success);
        assert_eq!(done.outcome.name(), "success");
        assert_eq!(done.outcome.reason(), None);
        assert!(!runner.is_active());
        // The bench log for this outcome names success with no reason.
        let line = bench_trace::skill_end(2.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"success\""), "{line}");
        assert!(line.contains("\"reason\":null"), "{line}");
    }

    #[test]
    fn combat_tick_interrupts_with_clean_handoff() {
        let (mut ctx, tune) = ctx();
        let mut runner = SkillRunner::new();
        assert!(
            runner
                .start(Box::new(StubSkill::stub()), &ctx, &tune, 0.0)
                .is_ok()
        );
        ctx.in_combat = true;
        let done = runner.tick(&ctx, &tune, 1.0).expect("combat preempts");
        assert_eq!(done.outcome, SkillOutcome::Interrupted { by: "Combat" });
        assert_eq!(done.outcome.name(), "interrupted");
        assert_eq!(done.by, Some("Combat"));
        assert_eq!(
            runner.last_handoff(),
            Some(SkillHandoff {
                from: "Travel",
                by: "Combat",
            })
        );
        assert!(!runner.is_active());
        // A fresh skill starts cleanly after the handoff (no wedged state).
        ctx.in_combat = false;
        assert!(
            runner
                .start(Box::new(StubSkill::stub()), &ctx, &tune, 2.0)
                .is_ok()
        );
        assert_eq!(runner.active_name(), Some("Travel"));
        let line = bench_trace::skill_end(3.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"interrupted\""), "{line}");
        assert!(line.contains("\"by\":\"Combat\""), "{line}");
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact decimal-literal round-trip
    fn deadline_expiry_fails_with_named_timeout() {
        let (ctx, tune) = ctx();
        assert_eq!(tune.skill_default_timeout_s, 30.0);
        let mut runner = SkillRunner::new();
        let mut stub = StubSkill::stub();
        stub.ticks_left = u32::MAX;
        assert!(runner.start(Box::new(stub), &ctx, &tune, 0.0).is_ok());
        assert!(runner.tick(&ctx, &tune, 29.9).is_none());
        let done = runner.tick(&ctx, &tune, 30.0).expect("deadline fires");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::Timeout));
        assert_eq!(done.outcome.name(), "failed");
        assert_eq!(done.outcome.reason(), Some("timeout"));
        assert!(!runner.is_active());
        let line = bench_trace::skill_end(30.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"reason\":\"timeout\""), "{line}");
    }

    #[test]
    fn failed_preconditions_refuse_start_with_named_reason() {
        let (ctx, tune) = ctx();
        let mut runner = SkillRunner::new();
        let mut stub = StubSkill::stub();
        stub.preconditions_ok = false;
        assert_eq!(
            runner.start(Box::new(stub), &ctx, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
        assert!(!runner.is_active());
    }

    #[test]
    fn combat_immune_skill_survives_combat_tick() {
        let (mut ctx, tune) = ctx();
        let mut runner = SkillRunner::new();
        let mut stub = StubSkill::stub();
        stub.name = "Combat";
        stub.combat_sensitive = false;
        assert!(runner.start(Box::new(stub), &ctx, &tune, 0.0).is_ok());
        ctx.in_combat = true;
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        assert_eq!(runner.active_name(), Some("Combat"));
    }

    #[test]
    fn failure_names_are_bench_stable() {
        assert_eq!(
            SkillFailure::PreconditionFailed.as_str(),
            "precondition_failed"
        );
        assert_eq!(SkillFailure::Timeout.as_str(), "timeout");
        assert_eq!(SkillFailure::Stuck.as_str(), "stuck");
        assert_eq!(SkillFailure::TargetLost.as_str(), "target_lost");
    }

    #[test]
    fn skill_names_cover_the_design_set() {
        assert_eq!(SKILL_NAMES.len(), 13);
        for name in [
            "Travel",
            "Engage",
            "Combat",
            "Recover",
            "QuestAdmin",
            "TownTrip",
        ] {
            assert!(SKILL_NAMES.contains(&name), "{name}");
        }
    }
}
