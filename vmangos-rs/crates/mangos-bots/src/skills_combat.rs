//! Engage + Combat skills: start the fight on the bot's terms, then run it.
//!
//! Decision 95 (`docs/BOT_LEVELING_DESIGN.md`, skill library; JEF-95):
//! `Engage` picks a target and starts the fight — owning pull distance and
//! adds-awareness — and `Combat` runs the class rotation. Combat is the one
//! skill that is class-specific all the way down (hunter / warrior / priest
//! leveling specs: Beast Mastery, Arms, Shadow); every other skill stays
//! shared. Both implement the JEF-93 [`BotSkill`](crate::skill::BotSkill)
//! contract, so the bench logs every terminal through
//! `bench_trace::skill_start/skill_end` with named failure reasons.
//!
//! Bench-only surface: nothing in `world_actor` constructs these skills, so
//! production bots behave exactly as before. A later slice (planner, JEF-98)
//! wires them in. Thresholds come from the shared [`BotTuning`] set
//! (global or per-class only, never per-zone); the oracle numbers mirror
//! `scripts/bot_sim.py` (`engage_min_health_pct`, `engage_min_mana_pct`),
//! and fresh tunables without an oracle literal say so.
//!
//! Composition, not rewrite: the rotation steps name the existing
//! behavior-layer behaviors (`HunterPetManage`, `WarriorRageDump`, …) the
//! driver already runs — the skill advises *which* layer behavior the tick
//! wants, in priority order, and the layer's own score/execute gates still
//! decide (fallthrough covers whatever the snapshot cannot see, e.g. wand
//! availability or aura state). No per-class branching is added to the
//! shared behaviors themselves (see `.agents/rules/bots.md`); the
//! class-specific dispatch lives only in [`Combat`], where the design puts
//! it.
//!
//! Skills observe the [`SituationContext`] snapshot; the world moves the bot
//! between ticks. A skill never mutates the world itself. Health/mana/rage
//! snapshot bars are percent units (0–100); reserve/minimum tunables are
//! fractions (0–1) and are scaled by 100 at the comparison, mirroring
//! `Recover`'s drink/eat gates.

use crate::context::SituationContext;
use crate::patterns::PatternResponse;
use crate::role::BotRole;
use crate::skill::{BotSkill, SkillFailure, SkillOutcome, SkillStep};
use crate::tuning::BotTuning;

/// Hunter dead-zone radius in yards (vanilla 8yd minimum range; mirrors
/// `HunterDeadZone`'s gate).
const HUNTER_DEAD_ZONE_YD: f32 = 8.0;
/// Defensive stance form id (mirrors `behaviors_class::FORM_DEFENSIVE_STANCE`).
const FORM_DEFENSIVE_STANCE: u8 = 0x12;

/// Mana-user classes in 1.12 (warriors spend rage, rogues energy; every
/// other class drinks). Unknown class ids (0) are treated as mana users so
/// a half-built snapshot never skips a gate it needs. Mirrors
/// `skills_survival::uses_mana`, duplicated so the fight-phase skills stay
/// independent of the survival-phase file.
fn uses_mana(player_class: u8) -> bool {
    !matches!(player_class, 1 | 4)
}

/// Adds currently pressuring the bot: mobs beating on it plus one for a
/// loose pack nearby. Snapshot proxy for the host-side attacker scan the
/// behavior layer uses.
fn add_count(ctx: &SituationContext) -> u8 {
    ctx.melee_attacker_count
        .saturating_add(u8::from(ctx.has_loose_adds))
}

/// Per-class interrupt priority: the rotation score of the `Interrupt` step
/// when the target is casting (JEF-95 per-class interrupt priority).
/// Warriors carry a real kick; priests talent one; leveling hunters have no
/// baseline interrupt and DPS through casts. Unknown classes stay
/// conservative (lowest): DPS through rather than fake a kick.
fn interrupt_prio(player_class: u8, tune: &BotTuning) -> f32 {
    match player_class {
        1 => tune.warrior_interrupt_prio,
        5 => tune.priest_interrupt_prio,
        _ => tune.hunter_interrupt_prio,
    }
}

// === Engage ===

/// Pick a target and start the fight on the bot's terms. Owns pull distance
/// ([`BotTuning::engage_pull_within_yd`]) and adds-awareness
/// ([`BotTuning::engage_max_adds`]): the pull starts only when the target is
/// in range, bars are above the oracle minima, and the add count is
/// tolerated. Completes when the fight starts (`in_combat` — the handoff to
/// [`Combat`] via [`Engage::combat_entry`]); combat-immune like Combat and
/// Disengage, since the pull landing is the success condition, not an
/// interruption (Travel/Recover are the skills a fight truly interrupts).
pub struct Engage {
    interrupted: bool,
}

impl Engage {
    /// Fresh invocation.
    #[must_use]
    pub fn new() -> Self {
        Self { interrupted: false }
    }

    /// Whether the runner preempted this invocation (for tests asserting
    /// the clean handoff drops pull state).
    #[must_use]
    pub const fn was_interrupted(&self) -> bool {
        self.interrupted
    }

    /// Whether the pull may start *now*: terms hold, the target is in pull
    /// range, and the fight has not started yet. The driver attacks when
    /// this turns true; the next combat tick completes (or preempts) the
    /// skill. Terms mirror `check_preconditions` minus the combat gate.
    #[must_use]
    pub fn ready_to_pull(ctx: &SituationContext, tune: &BotTuning) -> bool {
        if ctx.in_combat || ctx.is_dead || ctx.is_ghost {
            return false;
        }
        if pull_terms(ctx, tune).is_err() {
            return false;
        }
        ctx.distance_to_target <= tune.engage_pull_within_yd
    }

    /// The Combat entry path: after `Engage` succeeds (or the runner hands
    /// off with `by: "Combat"`), the planner starts the returned skill for
    /// the bot's class. Hunter / warrior / priest get their own rotation
    /// blocks; any other class runs the shared core only.
    #[must_use]
    pub fn combat_entry(player_class: u8) -> Combat {
        Combat::for_class(player_class)
    }
}

impl Default for Engage {
    fn default() -> Self {
        Self::new()
    }
}

/// The pull terms: a live target, bars above the oracle minima, adds within
/// tolerance. `Err(PreconditionFailed)` when the bot must not pull (recover
/// or disengage instead); `Err(TargetLost)` when there is nothing to pull.
fn pull_terms(ctx: &SituationContext, tune: &BotTuning) -> Result<(), SkillFailure> {
    if ctx.current_target.is_none() {
        return Err(SkillFailure::TargetLost);
    }
    if ctx.health_pct < tune.engage_min_health * 100.0 {
        return Err(SkillFailure::PreconditionFailed);
    }
    if uses_mana(ctx.player_class) && ctx.mana_pct < tune.engage_min_mana * 100.0 {
        return Err(SkillFailure::PreconditionFailed);
    }
    if add_count(ctx) > tune.engage_max_adds {
        return Err(SkillFailure::PreconditionFailed);
    }
    Ok(())
}

impl BotSkill for Engage {
    fn name(&self) -> &'static str {
        "Engage"
    }

    fn interrupt_on_combat(&self) -> bool {
        // The pull landing IS combat starting: a combat tick completes the
        // skill (handoff to Combat via `combat_entry`), it never preempts
        // it. Unlike Travel/Recover — which a fight truly interrupts — an
        // "interrupted" Engage would erase whether the pull succeeded.
        false
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        // Combat owns live fights; Engage starts them, never joins one.
        if ctx.in_combat {
            return Err(SkillFailure::PreconditionFailed);
        }
        pull_terms(ctx, &ctx.tune)
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        // The pull landed: hand off to Combat.
        ctx.in_combat
    }

    fn on_tick(&mut self, ctx: &SituationContext, tune: &BotTuning) -> SkillStep {
        if ctx.is_dead || ctx.is_ghost {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::PreconditionFailed));
        }
        if self.is_complete(ctx) {
            return SkillStep::Done(SkillOutcome::Success);
        }
        // Named reasons, not a wedged pull: adds arriving mid-approach or
        // bars dropping refuse the pull so the planner recovers, and a gone
        // target reports the lost tag race.
        match pull_terms(ctx, tune) {
            Ok(()) => SkillStep::InProgress,
            Err(failure) => SkillStep::Done(SkillOutcome::Failed(failure)),
        }
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Idempotent: the runner may call this on an already-idle skill
        // after a tick race. Drop pull state.
        self.interrupted = true;
    }
}

// === Combat ===

/// The class rotation. The one skill that is class-specific all the way
/// down: hunter / warrior / priest blocks advise the existing behavior-layer
/// behaviors in priority order (class heads first, then the scored shared
/// core), and any other class runs the shared core only. Combat-immune: this
/// skill IS the combat response, so a combat tick must never preempt it.
/// Completes when the fight ends (`!in_combat` — kill, flee, or leash all
/// return to the planner, which re-plans from the boundary).
pub struct Combat {
    player_class: u8,
    last_step: Option<&'static str>,
    interrupted: bool,
}

impl Combat {
    /// Rotation for a 1.12 class id ([`crate::Class`]).
    #[must_use]
    pub fn for_class(player_class: u8) -> Self {
        Self {
            player_class,
            last_step: None,
            interrupted: false,
        }
    }

    /// The class this rotation runs.
    #[must_use]
    pub const fn class_id(&self) -> u8 {
        self.player_class
    }

    /// The behavior-layer behavior this tick advised (the rotation step).
    /// `None` before the first target-present tick and on throttled ticks.
    #[must_use]
    pub const fn last_step(&self) -> Option<&'static str> {
        self.last_step
    }

    /// Shared rotation core: the highest-scoring eligible behavior wins;
    /// fixed order (`Interrupt`, `Execute`, `ApplyDots`, `AoeDamage`,
    /// `DirectDamage`) breaks ties, mirroring the layer's stable sort. Class
    /// gates mirror the behaviors exactly (Execute is warrior/lock/paladin
    /// only; dots exclude mage/paladin), and every step honors the throttle
    /// gate. Always returns a step: `DirectDamage` is eligible whenever a
    /// target is present and the bot is not throttling.
    fn core_step(&self, ctx: &SituationContext, tune: &BotTuning) -> Option<&'static str> {
        if ctx.current_target.is_none() || ctx.should_throttle {
            return None;
        }
        let mut best: (&'static str, f32) = ("DirectDamage", tune.direct_score);
        let mut consider = |name: &'static str, eligible: bool, score: f32| {
            if eligible && score > best.1 {
                best = (name, score);
            }
        };
        let interrupt_score = if ctx
            .active_pattern
            .as_ref()
            .is_some_and(|pattern| pattern.response_type == PatternResponse::Interrupt)
        {
            // A learned interrupt pattern outranks class priority,
            // mirroring `Interrupt::score`.
            tune.interrupt_pattern
        } else {
            interrupt_prio(self.player_class, tune)
        };
        consider("Interrupt", ctx.target_is_casting, interrupt_score);
        consider(
            "Execute",
            matches!(self.player_class, 1 | 9 | 2) && ctx.target_health_pct <= tune.execute_below,
            tune.execute_score,
        );
        consider(
            "ApplyDots",
            matches!(self.player_class, 9 | 5 | 11 | 3 | 7 | 4 | 1)
                && ctx.target_health_pct >= tune.dots_above,
            tune.dots_score,
        );
        consider(
            "AoeDamage",
            ctx.melee_attacker_count >= tune.aoe_min_enemies,
            tune.aoe_score,
        );
        Some(best.0)
    }

    /// One rotation tick with a live target: class heads first (observable
    /// state only), then the scored shared core.
    fn select_step(&self, ctx: &SituationContext, tune: &BotTuning) -> Option<&'static str> {
        match self.player_class {
            3 => {
                // Hunter (Beast Mastery leveling): pet, dead-zone, conserve.
                // Aspect state is not in the snapshot, so the aspect swap
                // stays layer-side (its execute no-ops when already up).
                if ctx.pet_needs_summon {
                    return Some("HunterPetManage");
                }
                if ctx.distance_to_target < HUNTER_DEAD_ZONE_YD {
                    return Some("HunterDeadZone");
                }
                if ctx.mana_pct < tune.hunter_mana_reserve * 100.0 {
                    // Mana-free filler; the layer's gates decide (fallthrough
                    // covers classes without wands).
                    return Some("WandFiller");
                }
            }
            1 => {
                // Warrior (Arms leveling): stance, then rage dumps. The dump
                // threshold is the per-class cooldown tunable; Cleave-vs-
                // Heroic selection stays layer-side (it sees the attackers).
                let wants_defensive = ctx.role == BotRole::Tank;
                let in_defensive = ctx.current_form == FORM_DEFENSIVE_STANCE;
                if wants_defensive != in_defensive {
                    return Some("WarriorStanceDance");
                }
                if ctx.rage_pct >= tune.warrior_rage_dump_at {
                    return Some("WarriorRageDump");
                }
            }
            5 => {
                // Priest (Shadow leveling): form, healer-shield, conserve.
                // Shadowform state is not in the snapshot; the layer no-ops
                // when already shifted, same as its behavior. Grouped
                // healers heal; solo healers (no party) DPS like shadow.
                if ctx.role != BotRole::Healer || !ctx.has_party {
                    return Some("PriestShadowformToggle");
                }
                if ctx.critical_heal_needed || ctx.tank_needs_heal {
                    return Some("PriestShieldLogic");
                }
                if ctx.mana_pct < tune.priest_mana_reserve * 100.0 {
                    return Some("WandFiller");
                }
            }
            _ => {}
        }
        self.core_step(ctx, tune)
    }
}

impl BotSkill for Combat {
    fn name(&self) -> &'static str {
        "Combat"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        // Something to fight: the melee victim or the pull Engage started.
        if !ctx.in_combat && ctx.current_target.is_none() {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        // The fight is over (kill, flee, or leash): report back so the
        // planner re-plans from the boundary. Death is a failure, not
        // completion — `on_tick` names it.
        !ctx.in_combat && !ctx.is_dead && !ctx.is_ghost
    }

    fn interrupt_on_combat(&self) -> bool {
        false
    }

    fn on_tick(&mut self, ctx: &SituationContext, tune: &BotTuning) -> SkillStep {
        if ctx.is_dead || ctx.is_ghost {
            // Death attribution: the bench death event records the death;
            // this reason marks the combat that ended with it.
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::PreconditionFailed));
        }
        if self.is_complete(ctx) {
            return SkillStep::Done(SkillOutcome::Success);
        }
        if ctx.current_target.is_some() {
            self.last_step = self.select_step(ctx, tune);
        }
        // Target gone mid-fight (kill landing, or adds the snapshot does not
        // track): keep fighting — the timeout bounds a truly wedged combat.
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Only the planner preempts Combat (re-plan). Idempotent.
        self.interrupted = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench_trace;
    use crate::skill::{SkillDone, SkillRunner};
    use mangos_guid::ObjectGuid;

    fn target_ctx(player_class: u8) -> (SituationContext, BotTuning) {
        let mut ctx = SituationContext::default();
        let tune = BotTuning::default();
        ctx.player_class = player_class;
        ctx.current_target = Some(ObjectGuid::from_raw(0xF130_0000_0000_0001));
        ctx.distance_to_target = 20.0;
        ctx.has_food = true;
        ctx.has_water = true;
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

    // === Engage ===

    #[test]
    fn engage_refuses_low_health_before_pull() {
        let (mut ctx, tune) = target_ctx(1);
        ctx.health_pct = 50.0;
        assert_eq!(
            run_skill(Engage::new(), &ctx, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
        assert!(!Engage::ready_to_pull(&ctx, &tune));
    }

    #[test]
    fn engage_mana_gate_applies_only_to_mana_classes() {
        let (mut ctx, tune) = target_ctx(5);
        ctx.mana_pct = 30.0;
        assert_eq!(
            run_skill(Engage::new(), &ctx, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
        // Warriors spend rage: an empty mana bar never blocks the pull.
        let (mut ctx, tune) = target_ctx(1);
        ctx.mana_pct = 0.0;
        assert!(run_skill(Engage::new(), &ctx, &tune, 0.0).is_ok());
    }

    #[test]
    fn engage_refuses_pull_over_add_tolerance() {
        let (mut ctx, tune) = target_ctx(3);
        ctx.melee_attacker_count = 1;
        ctx.has_loose_adds = true; // two adds > default max 1
        assert_eq!(
            run_skill(Engage::new(), &ctx, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
        assert!(!Engage::ready_to_pull(&ctx, &tune));
    }

    #[test]
    fn engage_out_of_range_is_not_ready_but_still_working() {
        let (mut ctx, tune) = target_ctx(3);
        ctx.distance_to_target = 100.0;
        assert!(!Engage::ready_to_pull(&ctx, &tune));
        // Out of pull range: the driver is still closing, not stuck.
        let done = run_skill(Engage::new(), &ctx, &tune, 0.0).expect("starts");
        assert!(done.is_none());
    }

    #[test]
    fn engage_ready_pull_completes_when_combat_starts() {
        let (mut ctx, tune) = target_ctx(3);
        assert!(Engage::ready_to_pull(&ctx, &tune));
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(Engage::new()), &ctx, &tune, 0.0)
            .unwrap();
        // Driver attacks on ready_to_pull; the combat tick completes Engage.
        ctx.in_combat = true;
        let done = runner.tick(&ctx, &tune, 1.0).expect("pull landed");
        assert_eq!(done.skill, "Engage");
        assert_eq!(done.outcome, SkillOutcome::Success);
        let line = bench_trace::skill_end(1.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"success\""), "{line}");
    }

    #[test]
    fn engage_target_lost_names_the_lost_tag_race() {
        let (mut ctx, tune) = target_ctx(3);
        ctx.current_target = None;
        assert!(!Engage::ready_to_pull(&ctx, &tune));
        let mut runner = SkillRunner::new();
        // Start against a present target, then lose it mid-approach.
        let (present, _) = target_ctx(3);
        runner
            .start(Box::new(Engage::new()), &present, &tune, 0.0)
            .unwrap();
        let done = runner.tick(&ctx, &tune, 1.0).expect("target gone");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::TargetLost));
        let line = bench_trace::skill_end(1.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"reason\":\"target_lost\""), "{line}");
    }

    #[test]
    fn engage_success_is_the_combat_entry_path() {
        let (mut ctx, tune) = target_ctx(1);
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(Engage::new()), &ctx, &tune, 0.0)
            .unwrap();
        // The pull lands (or an add jumps the bot mid-approach): either way
        // the fight is on, Engage succeeds, and the planner enters Combat.
        // Combat-immune like Disengage — the fight starting is the success
        // condition, never a preemption.
        ctx.in_combat = true;
        let done = runner.tick(&ctx, &tune, 1.0).expect("fight started");
        assert_eq!(done.outcome, SkillOutcome::Success);
        assert_eq!(runner.last_handoff(), None);
        // The planner follows success into the class rotation.
        let entry = Engage::combat_entry(ctx.player_class);
        assert_eq!(entry.class_id(), 1);
        assert_eq!(entry.name(), "Combat");
        runner.start(Box::new(entry), &ctx, &tune, 2.0).unwrap();
        assert_eq!(runner.active_name(), Some("Combat"));
        // Combat-immune: further combat ticks never preempt it.
        assert!(runner.tick(&ctx, &tune, 3.0).is_none());
    }

    // === Combat ===

    #[test]
    fn combat_hunter_sends_pet_first() {
        let (mut ctx, tune) = target_ctx(3);
        ctx.in_combat = true;
        ctx.pet_needs_summon = true;
        // Direct rotation probe: pet first.
        let probe = Combat::for_class(3);
        assert_eq!(probe.select_step(&ctx, &tune), Some("HunterPetManage"));
        // And through the runner the tick stays live while fighting.
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(Combat::for_class(3)), &ctx, &tune, 0.0)
            .unwrap();
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        assert!(runner.is_active());
    }

    #[test]
    fn combat_hunter_dead_zone_and_conserve_steps() {
        let (mut ctx, tune) = target_ctx(3);
        ctx.in_combat = true;
        ctx.distance_to_target = 5.0;
        let probe = Combat::for_class(3);
        assert_eq!(probe.select_step(&ctx, &tune), Some("HunterDeadZone"));
        ctx.distance_to_target = 20.0;
        ctx.mana_pct = 10.0;
        assert_eq!(probe.select_step(&ctx, &tune), Some("WandFiller"));
    }

    #[test]
    fn combat_warrior_stance_then_rage_dump_then_filler() {
        let (mut ctx, tune) = target_ctx(1);
        ctx.in_combat = true;
        ctx.role = BotRole::Tank; // battle stance on a tank: fix stance first
        let probe = Combat::for_class(1);
        assert_eq!(probe.select_step(&ctx, &tune), Some("WarriorStanceDance"));
        ctx.current_form = FORM_DEFENSIVE_STANCE;
        ctx.rage_pct = 80.0;
        assert_eq!(probe.select_step(&ctx, &tune), Some("WarriorRageDump"));
        // Low rage, healthy target: Rend (dots outrank filler in the layer).
        ctx.rage_pct = 10.0;
        assert_eq!(probe.select_step(&ctx, &tune), Some("ApplyDots"));
    }

    #[test]
    fn combat_priest_shadow_shield_and_conserve_steps() {
        let (mut ctx, tune) = target_ctx(5);
        ctx.in_combat = true;
        ctx.role = BotRole::RangeDps; // leveling Shadow: keep form up
        let probe = Combat::for_class(5);
        assert_eq!(
            probe.select_step(&ctx, &tune),
            Some("PriestShadowformToggle")
        );
        ctx.role = BotRole::Healer;
        ctx.has_party = true; // grouped healer: shield the party
        ctx.critical_heal_needed = true;
        assert_eq!(probe.select_step(&ctx, &tune), Some("PriestShieldLogic"));
        ctx.critical_heal_needed = false;
        ctx.tank_needs_heal = false;
        ctx.mana_pct = 10.0;
        assert_eq!(probe.select_step(&ctx, &tune), Some("WandFiller"));
        // Solo healer (no party): no tank owns the pull, DPS like shadow.
        ctx.has_party = false;
        ctx.mana_pct = 100.0;
        assert_eq!(
            probe.select_step(&ctx, &tune),
            Some("PriestShadowformToggle")
        );
    }

    #[test]
    fn combat_interrupt_priority_is_per_class() {
        // Warrior kicks through everything (85 > execute 65).
        let (mut ctx, tune) = target_ctx(1);
        ctx.in_combat = true;
        ctx.target_is_casting = true;
        ctx.target_health_pct = 10.0;
        let probe = Combat::for_class(1);
        assert_eq!(probe.select_step(&ctx, &tune), Some("Interrupt"));
        // Hunter has no baseline interrupt: filler outranks the 40.0 prio.
        let (mut ctx, tune) = target_ctx(3);
        ctx.in_combat = true;
        ctx.target_is_casting = true;
        ctx.target_health_pct = 10.0;
        let probe = Combat::for_class(3);
        assert_eq!(probe.select_step(&ctx, &tune), Some("DirectDamage"));
        // ...unless the climb raises the prio above the filler score.
        let mut tune = tune;
        tune.hunter_interrupt_prio = 90.0;
        assert_eq!(probe.select_step(&ctx, &tune), Some("Interrupt"));
    }

    #[test]
    fn combat_execute_and_dots_follow_shared_gates() {
        let (mut ctx, tune) = target_ctx(1);
        ctx.in_combat = true;
        ctx.target_health_pct = 15.0; // execute range, no cast
        let probe = Combat::for_class(1);
        assert_eq!(probe.select_step(&ctx, &tune), Some("Execute"));
        // Mages run the shared core without the warrior execute gate —
        // and without a dot behavior in the layer, so they nuke through.
        let (mut ctx, tune) = target_ctx(8);
        ctx.in_combat = true;
        ctx.target_health_pct = 15.0;
        let probe = Combat::for_class(8);
        assert_eq!(probe.select_step(&ctx, &tune), Some("DirectDamage"));
        ctx.target_health_pct = 80.0;
        assert_eq!(probe.select_step(&ctx, &tune), Some("DirectDamage"));
        // Healthy target: dots outrank filler for dot classes (hunter).
        let (mut ctx, tune) = target_ctx(3);
        ctx.in_combat = true;
        ctx.target_health_pct = 80.0;
        let probe = Combat::for_class(3);
        assert_eq!(probe.select_step(&ctx, &tune), Some("ApplyDots"));
    }

    #[test]
    fn combat_ends_when_fight_ends_and_names_death() {
        let (mut ctx, tune) = target_ctx(1);
        ctx.in_combat = true;
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(Combat::for_class(1)), &ctx, &tune, 0.0)
            .unwrap();
        ctx.in_combat = false; // kill landed
        let done = runner.tick(&ctx, &tune, 1.0).expect("fight over");
        assert_eq!(done.skill, "Combat");
        assert_eq!(done.outcome, SkillOutcome::Success);
        // Death is a named failure, not completion.
        let (mut ctx, tune) = target_ctx(1);
        ctx.in_combat = true;
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(Combat::for_class(1)), &ctx, &tune, 0.0)
            .unwrap();
        ctx.is_dead = true;
        let done = runner.tick(&ctx, &tune, 1.0).expect("died");
        assert_eq!(
            done.outcome,
            SkillOutcome::Failed(SkillFailure::PreconditionFailed)
        );
        let line = bench_trace::skill_end(1.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(
            line.contains("\"reason\":\"precondition_failed\""),
            "{line}"
        );
    }

    #[test]
    fn combat_records_last_step_and_survives_throttle() {
        let (mut ctx, tune) = target_ctx(1);
        ctx.in_combat = true;
        let combat = Combat::for_class(1);
        assert_eq!(combat.last_step(), None);
        let mut runner = SkillRunner::new();
        runner.start(Box::new(combat), &ctx, &tune, 0.0).unwrap();
        // Throttled (party threat): no step advised, tick still lives.
        ctx.should_throttle = true;
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
    }
}
