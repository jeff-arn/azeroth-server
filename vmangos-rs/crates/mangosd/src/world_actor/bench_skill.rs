//! Bench-only live skill execution (live-skill-wiring slice).
//!
//! Decision 93 (`skill.rs`) made the runner default-off: nothing in
//! `world_actor` constructed one, so production bots behaved exactly as
//! before. This module is the bench-first construction site: when
//! `BenchSkill.Enable` is set and `BenchSkill.Bot` names the ticking bot,
//! one configured skill runs live through a [`SkillRunner`] against the
//! live snapshot, and `skill_start`/`skill_end` go into the bot's
//! `BenchTrace` file from the real server (never a sim wrap).
//!
//! Default-off is structural: [`World::update_bench_skill`] returns after
//! one config branch when disabled, before touching bot state, so stock
//! and production bot behavior is unchanged with the keys unset.
//!
//! Skills are pure observers (`on_tick` takes only the snapshot; the
//! world moves between ticks). The per-tick supplement below fills the
//! skill-relevant snapshot fields the live loop otherwise leaves at
//! defaults, from live world state wherever the server knows it
//! (position, death/ghost/corpse, pet presence) plus episode arrangement
//! from the `BenchSkill.*` keys (hotspot, counts, hub flags), all
//! recorded here so a trace reader is not misled:
//!
//! - `pos_*`: live player position.
//! - `is_dead` / `is_ghost`: live (`is_alive`, `PLAYER_FLAGS` ghost bit).
//! - `corpse_recoverable`: live corpse lookup for the dead/ghost bot.
//! - Hunter `pet_needs_summon`: live pet lookup. `pet_needs_feed` stays
//!   false (no live hunger model).
//! - `has_food` / `has_water` / `has_bandages`: always false — the bench
//!   carries no arranged consumables, so a latched eat/drink need names
//!   `Stuck` instead of demonstrating the channel. Follow-on if a leg
//!   needs the regen path: arrange consumables, then re-run.
//! - `objective_done_count`: live kill credit (`bench.kills` since episode
//!   start) for `KillObjective` only. `CollectObjectiveDrops` never
//!   observes a live drop, so its count stays 0 and the dry kill streak
//!   (`objective_kills_since_drop`) grows with live kills until the
//!   `Stuck` limit names it. `CollectObjectiveObjects` /
//!   `InteractObjective` have no live gather/channel pipeline, so their
//!   counts stay 0 and the timeout bounds them. `EscortObjective` never
//!   sees a live escort (`has_escort` stays false), so it never starts.
//! - `objective_hotspot_empty`: always false — the server has no live
//!   respawn knowledge to report, so an empty hotspot resolves by
//!   timeout, not by a stuck claim the snapshot cannot support.
//! - `at_hub` / hub counts / `needs_train`: episode arrangement from the
//!   `BenchSkill.*` keys. There is no live quest/vendor/trainer pilot,
//!   so arranged hub work never decrements and the timeout bounds it.
//!
//! Start policy: the runner attempts `start` every bot tick until the
//! skill's preconditions hold live (a waiting pull, a death in progress),
//! or the start window below expires. `Recover` additionally waits for a
//! latched eat/drink need so the leg demonstrates work instead of an
//! instant vacuous success. On window expiry the server emits a
//! `skill_start` + `skill_end(failed/precondition_failed)` pair, so every
//! leg leaves a real-server skill episode in the trace.
//!
//! Restart policy (planner re-plan for one skill): the objective quartet
//! (`KillObjective`, both `CollectObjective` variants, `InteractObjective`)
//! plus the hub pair (`QuestAdmin`, `TownTrip`) interrupt on combat ticks
//! by contract, so a single-shot episode in a hot camp would end before
//! any counting/batching logic runs. When one of those ends
//! `interrupted/by Combat`, the episode emits the end and restarts the
//! same skill once the fight is over, keeping the kill baseline across
//! restarts. The terminal pair still closes the episode once.
//!
//! Driver verbs (the HOW the skill observes, via the existing [`BotHost`]
//! surface): `Travel` steers the bot at its destination with `move_point`
//! each tick; `Engage` issues the real pull (`bot_attack_start`) when
//! [`Engage::ready_to_pull`] turns true. Everything else acts through the
//! behavior layers already running that tick (solo self-defense aggro,
//! natural regen); the skill observes.

#[allow(clippy::wildcard_imports)]
use super::*;

/// Start window: a skill whose preconditions never hold live (no escort,
/// no hub, a death that never comes) resolves `precondition_failed`
/// instead of wedging the episode open for the whole run.
const BENCH_SKILL_START_WINDOW_S: f64 = 300.0;

/// `PLAYER_FLAGS_GHOST` bit (`mangos-entities/src/player.rs`, private
/// there): the ghost bit of `PLAYER_FLAGS`. Repeated here so the bench
/// driver can tell a ghost from a corpse.
const PLAYER_FLAGS_GHOST: u32 = 0x0000_0010;

/// Live bench-skill episode for one bot: the runner plus the baselines
/// the snapshot supplement needs.
pub(crate) struct BenchSkillEpisode {
    runner: mangos_bots::SkillRunner,
    /// Run-relative second of the first tick (start-window base).
    first_seen_s: f64,
    /// Whether `skill_start` was emitted.
    started: bool,
    /// How many invocations started (restarts included; the give-up fires
    /// only when none ever started).
    starts: u32,
    /// Whether the terminal `skill_end` was emitted.
    done: bool,
    /// `bench.kills` when the episode opened (kill-credit baseline for
    /// `KillObjective` progress and the `CollectDrops` dry streak).
    baseline_kills: u32,
}

/// Whether the bench-skill tick applies to this bot at all. Pure gate
/// predicate (default-off): disabled, unnamed, or a name mismatch means
/// the tick is a no-op and production behavior is untouched.
#[must_use]
pub(crate) fn bench_skill_gated(enable: bool, configured_bot: &str, bot_name: &str) -> bool {
    enable && !configured_bot.is_empty() && configured_bot == bot_name
}

/// Whether a skill name is a runnable bench episode (one of the
/// canonical `SKILL_NAMES`). Unknown names never construct.
#[must_use]
pub(crate) fn bench_skill_known(name: &str) -> bool {
    mangos_bots::skill::SKILL_NAMES.contains(&name)
}

/// Whether the episode restarts the skill after a combat interrupt (the
/// objective quartet plus the hub pair, whose counting/batching logic
/// would otherwise never run in a hot camp). A planner re-plan for one
/// skill: the planner restarts the same leg after the fight.
#[must_use]
pub(crate) fn bench_skill_restartable(name: &str) -> bool {
    matches!(
        name,
        "KillObjective"
            | "CollectObjectiveDrops"
            | "CollectObjectiveObjects"
            | "InteractObjective"
            | "QuestAdmin"
            | "TownTrip"
    )
}

/// Parses a `BenchSkill.Hotspot` value (`"x,y,z"` yards). `None` is empty
/// or malformed (objective skills then fail preconditions honestly).
#[must_use]
pub(crate) fn parse_hotspot(raw: &str) -> Option<[f32; 3]> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parts = trimmed.split(',');
    let x: f32 = parts.next()?.trim().parse().ok()?;
    let y: f32 = parts.next()?.trim().parse().ok()?;
    let z: f32 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    if !x.is_finite() || !y.is_finite() || !z.is_finite() {
        return None;
    }
    Some([x, y, z])
}

/// Builds the configured skill. `from` is the bot's live position
/// (`Travel` origin); `corpse_recoverable` is the live corpse lookup
/// (`DeathRecovery` mode). `None` is an unknown skill name.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub(crate) fn bench_skill_for(
    name: &str,
    from: [f32; 3],
    hotspot: [f32; 3],
    needed: u32,
    turnins: u32,
    accepts: u32,
    player_class: u8,
    corpse_recoverable: bool,
    tune: &mangos_bots::BotTuning,
) -> Option<Box<dyn mangos_bots::BotSkill>> {
    match name {
        "Travel" => Some(Box::new(mangos_bots::Travel::new(from, hotspot, tune))),
        "Engage" => Some(Box::new(mangos_bots::Engage::new())),
        "Combat" => Some(Box::new(mangos_bots::Combat::for_class(player_class))),
        "Recover" => Some(Box::new(mangos_bots::Recover::new())),
        "KillObjective" => Some(Box::new(mangos_bots::KillObjective::new(
            hotspot, needed, tune,
        ))),
        "CollectObjectiveDrops" => Some(Box::new(mangos_bots::CollectObjectiveDrops::new(
            needed, tune,
        ))),
        "CollectObjectiveObjects" => Some(Box::new(mangos_bots::CollectObjectiveObjects::new(
            hotspot, needed, tune,
        ))),
        "InteractObjective" => Some(Box::new(mangos_bots::InteractObjective::new(needed, tune))),
        "EscortObjective" => Some(Box::new(mangos_bots::EscortObjective::new(tune))),
        "QuestAdmin" => Some(Box::new(mangos_bots::QuestAdmin::new(
            turnins, accepts, tune,
        ))),
        "TownTrip" => Some(Box::new(mangos_bots::TownTrip::new(tune))),
        "DeathRecovery" => Some(Box::new(mangos_bots::DeathRecovery::new(
            0,
            corpse_recoverable,
            tune,
        ))),
        "Disengage" => Some(Box::new(mangos_bots::Disengage::new())),
        _ => None,
    }
}

impl World {
    /// Bench-only live skill tick for one bot (called after the behavior
    /// run and the bench trace tick, so the skill observes the tick the
    /// behaviors just acted in). Default-off: returns after the gate when
    /// `BenchSkill.Enable` is unset or the bot is not the configured one.
    pub(super) fn update_bench_skill(
        &mut self,
        guid_low: u32,
        ctx: &mangos_bots::SituationContext,
    ) {
        if !self.config.bench_skill_enable {
            return;
        }
        let bot_name = self
            .player_name_race_of(guid_low)
            .map_or_else(|| format!("Bot{guid_low}"), |(name, _)| name);
        let configured_bot = self.config.bench_skill_bot.clone();
        if !bench_skill_gated(self.config.bench_skill_enable, &configured_bot, &bot_name) {
            return;
        }
        // The episode rides the existing trace: no BenchTrace, no skill.
        let trace_active = self
            .bots
            .get(&guid_low)
            .is_some_and(|bot| bot.bench.is_some());
        if !trace_active {
            return;
        }
        let skill_name = self.config.bench_skill_skill.clone();
        if !bench_skill_known(&skill_name) {
            return;
        }
        let supp = self.bench_skill_snapshot(guid_low, ctx);
        let tune = self.config.bot_tuning.clone();
        let now_s = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map_or(0.0, super::BenchTrace::elapsed_s);
        // Driver verbs first (the HOW the skill observes this tick).
        self.bench_skill_drive(guid_low, &skill_name, &supp, &tune);
        // Then the runner: start attempts, ticks, terminal emission.
        self.bench_skill_tick_runner(guid_low, &skill_name, &supp, &tune, now_s);
    }

    /// Issues the per-tick driver verbs while the episode runs: `Travel`
    /// steers at the hotspot, `Engage` pulls when
    /// [`Engage::ready_to_pull`] turns true. Everything else acts through
    /// the behavior layers; the skill observes.
    fn bench_skill_drive(
        &mut self,
        guid_low: u32,
        skill_name: &str,
        ctx: &mangos_bots::SituationContext,
        tune: &mangos_bots::BotTuning,
    ) {
        let active = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_skill.as_ref())
            .is_some_and(|episode| episode.started && !episode.done);
        if !active {
            return;
        }
        match skill_name {
            "Travel" => {
                let hotspot = parse_hotspot(&self.config.bench_skill_hotspot.clone())
                    .unwrap_or([ctx.pos_x, ctx.pos_y, ctx.pos_z]);
                let mut host = ActorBotHost {
                    world: self,
                    bot_low: guid_low,
                };
                <ActorBotHost<'_> as mangos_bots::BotHost>::move_point(
                    &mut host, hotspot[0], hotspot[1], hotspot[2],
                );
            }
            "Engage" if mangos_bots::Engage::ready_to_pull(ctx, tune) => {
                if let Some(target) = ctx.current_target {
                    self.bot_attack_start(guid_low, target);
                }
            }
            _ => {}
        }
    }

    /// Advances the episode runner: attempts `start` until preconditions
    /// hold live (or the start window expires), then ticks to terminal,
    /// emitting `skill_start`/`skill_end` into the bench trace.
    fn bench_skill_tick_runner(
        &mut self,
        guid_low: u32,
        skill_name: &str,
        ctx: &mangos_bots::SituationContext,
        tune: &mangos_bots::BotTuning,
        now_s: f64,
    ) {
        let tune_owned = tune.clone();
        let skill_owned = skill_name.to_owned();
        let first_seen_s = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_skill.as_ref())
            .map_or(now_s, |episode| episode.first_seen_s);
        if self
            .bots
            .get(&guid_low)
            .is_none_or(|bot| bot.bench_skill.is_none())
        {
            let baseline = self
                .bots
                .get(&guid_low)
                .and_then(|bot| bot.bench.as_ref())
                .map_or(0, |bench| bench.kills);
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                bot.bench_skill = Some(BenchSkillEpisode {
                    runner: mangos_bots::SkillRunner::new(),
                    first_seen_s,
                    started: false,
                    starts: 0,
                    done: false,
                    baseline_kills: baseline,
                });
            }
        }
        let (started, done) = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_skill.as_ref())
            .map_or((true, true), |episode| (episode.started, episode.done));
        if done {
            return;
        }
        if !started {
            // `Recover` waits for a latched need so the leg demonstrates
            // work, not a vacuous instant success at full bars. The
            // restartable quartet waits for a quiet tick so the counting
            // logic runs between fights instead of interrupting inside
            // the first one.
            let restartable = bench_skill_restartable(&skill_owned);
            let entry_held = (skill_owned == "Recover" && !Self::bench_skill_needs_work(ctx, tune))
                || (restartable && (ctx.in_combat || ctx.current_target.is_some()));
            if entry_held {
                if self.bench_skill_never_started(guid_low)
                    && now_s - first_seen_s >= BENCH_SKILL_START_WINDOW_S
                {
                    self.bench_skill_give_up(guid_low, &skill_owned, now_s);
                }
                return;
            }
            let skill = self.bench_skill_construct(ctx, &tune_owned, &skill_owned);
            let Some(skill) = skill else { return };
            let timeout_s = skill.timeout_s(&tune_owned);
            let start_ok = self
                .bots
                .get_mut(&guid_low)
                .and_then(|bot| bot.bench_skill.as_mut())
                .is_some_and(|episode| {
                    episode.runner.start(skill, ctx, &tune_owned, now_s).is_ok()
                });
            if start_ok {
                self.bench_skill_mark_started(guid_low, &skill_owned, timeout_s, now_s);
            } else if self.bench_skill_never_started(guid_low)
                && now_s - first_seen_s >= BENCH_SKILL_START_WINDOW_S
            {
                self.bench_skill_give_up(guid_low, &skill_owned, now_s);
            }
            return;
        }
        let done_record = self
            .bots
            .get_mut(&guid_low)
            .and_then(|bot| bot.bench_skill.as_mut())
            .and_then(|episode| episode.runner.tick(ctx, &tune_owned, now_s));
        if let Some(done_record) = done_record {
            let interrupted_by_combat = matches!(
                done_record.outcome,
                mangos_bots::SkillOutcome::Interrupted { by: "Combat" }
            );
            self.bench_skill_emit_end(guid_low, &skill_owned, done_record, now_s);
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(episode) = bot.bench_skill.as_mut() {
                    if interrupted_by_combat && bench_skill_restartable(&skill_owned) {
                        // Planner re-plan: back to the start gate with the
                        // baseline kept, so the next quiet tick restarts.
                        episode.started = false;
                    } else {
                        episode.done = true;
                    }
                }
            }
        }
    }

    /// Whether the live snapshot shows a latched `Recover` need (below
    /// the eat/drink thresholds for a mana user or below the eat
    /// threshold for warriors/rogues). Mirrors the skill's own
    /// thresholds without duplicating its channel logic.
    fn bench_skill_needs_work(
        ctx: &mangos_bots::SituationContext,
        tune: &mangos_bots::BotTuning,
    ) -> bool {
        let uses_mana = !matches!(ctx.player_class, 1 | 4);
        let needs_eat = ctx.health_pct < tune.recover_eat_below_health * 100.0;
        let needs_drink = uses_mana && ctx.mana_pct < tune.recover_drink_below_mana * 100.0;
        needs_eat || needs_drink
    }

    /// Constructs the configured skill against the supplemented snapshot
    /// (`Travel` origin, `DeathRecovery` corpse mode, class for `Combat`).
    fn bench_skill_construct(
        &self,
        ctx: &mangos_bots::SituationContext,
        tune: &mangos_bots::BotTuning,
        skill_name: &str,
    ) -> Option<Box<dyn mangos_bots::BotSkill>> {
        let hotspot = parse_hotspot(&self.config.bench_skill_hotspot)
            .unwrap_or([ctx.pos_x, ctx.pos_y, ctx.pos_z]);
        bench_skill_for(
            skill_name,
            [ctx.pos_x, ctx.pos_y, ctx.pos_z],
            hotspot,
            self.config.bench_skill_needed,
            self.config.bench_skill_hub_turnins,
            self.config.bench_skill_hub_accepts,
            ctx.player_class,
            ctx.corpse_recoverable,
            tune,
        )
    }

    /// Supplements the tick snapshot with the skill-relevant fields the
    /// live loop leaves at defaults: live position/death/ghost/corpse/pet
    /// plus the arrangement (hotspot, counts, hub flags) from the
    /// `BenchSkill.*` keys. Kill credit comes from the live bench
    /// counters; drops, gathers, and hub work have no live pipeline and
    /// stay at zero by construction (see module docs).
    fn bench_skill_snapshot(
        &self,
        guid_low: u32,
        ctx: &mangos_bots::SituationContext,
    ) -> mangos_bots::SituationContext {
        use mangos_protocol::update_field_table::offsets;
        let mut supp = ctx.clone();
        let me = player_guid(guid_low);
        let mut pos = None;
        let mut alive = true;
        let mut ghost = false;
        let mut has_corpse = false;
        let mut has_pet = false;
        if let Some(map_key) = self.player_map.get(&guid_low).copied() {
            if let Some(map) = self.maps.get(&map_key) {
                if let Some(player) = map.player(me) {
                    let position = player.unit.world.position();
                    pos = Some((position.x, position.y, position.z));
                    alive = player.unit.is_alive();
                    ghost = player
                        .unit
                        .world
                        .object
                        .values()
                        .get_u32(offsets::PLAYER_FLAGS)
                        & PLAYER_FLAGS_GHOST
                        != 0;
                }
                has_corpse = map.corpse_for_player(me).is_some();
                has_pet = map.pet_of(me).is_some();
            }
        }
        if let Some((x, y, z)) = pos {
            supp.pos_x = x;
            supp.pos_y = y;
            supp.pos_z = z;
        }
        supp.is_dead = !alive;
        supp.is_ghost = ghost;
        supp.corpse_recoverable = has_corpse && !alive;
        if supp.player_class == 3 {
            supp.pet_needs_summon = !has_pet;
        }
        let kills = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map_or(0, |bench| bench.kills);
        let baseline = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_skill.as_ref())
            .map_or(kills, |episode| episode.baseline_kills);
        let kills_since = kills.saturating_sub(baseline);
        let hotspot = parse_hotspot(&self.config.bench_skill_hotspot);
        supp.has_objective_hotspot = hotspot.is_some();
        if let Some([x, y, z]) = hotspot {
            supp.objective_hotspot_x = x;
            supp.objective_hotspot_y = y;
            supp.objective_hotspot_z = z;
        }
        supp.objective_done_count = if self.config.bench_skill_skill == "KillObjective" {
            kills_since
        } else {
            0
        };
        supp.objective_kills_since_drop = kills_since;
        supp.at_hub = self.config.bench_skill_at_hub;
        supp.hub_quest_turnins = self.config.bench_skill_hub_turnins;
        supp.hub_quest_accepts = self.config.bench_skill_hub_accepts;
        supp.needs_train = self.config.bench_skill_needs_train;
        supp
    }

    /// Whether the episode ever started an invocation (the give-up fires
    /// only before the first start, never after a restart cycle).
    fn bench_skill_never_started(&self, guid_low: u32) -> bool {
        self.bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_skill.as_ref())
            .is_none_or(|episode| episode.starts == 0)
    }

    /// Emits `skill_start` for a started invocation and marks the episode started.
    fn bench_skill_mark_started(
        &mut self,
        guid_low: u32,
        skill_name: &str,
        timeout_s: f32,
        now_s: f64,
    ) {
        let line = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map(|bench| {
                mangos_bots::bench_trace::skill_start(
                    now_s,
                    &bench.run_id.clone(),
                    &bench.bot_name.clone(),
                    bench.level,
                    skill_name,
                    timeout_s,
                )
            });
        if let Some(line) = line {
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(bench) = bot.bench.as_mut() {
                    bench.write_line(&self.log, &line);
                }
                if let Some(episode) = bot.bench_skill.as_mut() {
                    episode.started = true;
                    episode.starts = episode.starts.saturating_add(1);
                }
            }
        }
    }

    /// Emits the terminal `skill_end` for one invocation and closes the
    /// episode (single-invocation legs: the planner owns sequencing).
    fn bench_skill_emit_end(
        &mut self,
        guid_low: u32,
        skill_name: &str,
        done: mangos_bots::SkillDone,
        now_s: f64,
    ) {
        let line = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map(|bench| {
                mangos_bots::bench_trace::skill_end(
                    now_s,
                    &bench.run_id.clone(),
                    &bench.bot_name.clone(),
                    bench.level,
                    skill_name,
                    done,
                )
            });
        if let Some(line) = line {
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(bench) = bot.bench.as_mut() {
                    bench.write_line(&self.log, &line);
                }
            }
        }
    }

    /// Start-window expiry: the skill never met its preconditions live.
    /// Emits a `skill_start` + `skill_end(failed/precondition_failed)`
    /// pair so the leg still leaves a real-server episode, then closes.
    fn bench_skill_give_up(&mut self, guid_low: u32, skill_name: &str, now_s: f64) {
        let Some(canonical) = mangos_bots::skill::SKILL_NAMES
            .iter()
            .copied()
            .find(|known| *known == skill_name)
        else {
            return;
        };
        let timeout_s = self.config.bot_tuning.skill_default_timeout_s;
        self.bench_skill_mark_started(guid_low, canonical, timeout_s, now_s);
        self.bench_skill_emit_end(
            guid_low,
            canonical,
            mangos_bots::SkillDone {
                skill: canonical,
                outcome: mangos_bots::SkillOutcome::Failed(
                    mangos_bots::SkillFailure::PreconditionFailed,
                ),
                elapsed_s: 0.0,
                by: None,
            },
            now_s,
        );
        if let Some(bot) = self.bots.get_mut(&guid_low) {
            if let Some(episode) = bot.bench_skill.as_mut() {
                episode.done = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        bench_skill_for, bench_skill_gated, bench_skill_known, bench_skill_restartable,
        parse_hotspot,
    };

    #[test]
    fn gate_is_default_off() {
        assert!(!bench_skill_gated(false, "Brannock", "Brannock"));
        assert!(!bench_skill_gated(true, "", "Brannock"));
        assert!(!bench_skill_gated(true, "Brannock", "Selvara"));
        assert!(bench_skill_gated(true, "Brannock", "Brannock"));
    }

    #[test]
    fn every_canonical_skill_constructs() {
        let tune = mangos_bots::BotTuning::default();
        for name in mangos_bots::skill::SKILL_NAMES {
            assert!(
                bench_skill_for(name, [0.0; 3], [1.0, 2.0, 3.0], 10, 2, 2, 1, true, &tune,)
                    .is_some(),
                "{name} must construct"
            );
            assert!(bench_skill_known(name), "{name} must be known");
        }
        assert!(!bench_skill_known("Fishing"));
        assert!(
            bench_skill_for(
                "Fishing",
                [0.0; 3],
                [1.0, 2.0, 3.0],
                10,
                2,
                2,
                1,
                true,
                &tune,
            )
            .is_none()
        );
    }

    #[test]
    fn only_objective_and_hub_legs_restart() {
        for name in [
            "KillObjective",
            "CollectObjectiveDrops",
            "CollectObjectiveObjects",
            "InteractObjective",
            "QuestAdmin",
            "TownTrip",
        ] {
            assert!(bench_skill_restartable(name), "{name} must restart");
        }
        for name in mangos_bots::skill::SKILL_NAMES.iter().filter(|name| {
            !matches!(
                **name,
                "KillObjective"
                    | "CollectObjectiveDrops"
                    | "CollectObjectiveObjects"
                    | "InteractObjective"
                    | "QuestAdmin"
                    | "TownTrip"
            )
        }) {
            assert!(!bench_skill_restartable(name), "{name} must not restart");
        }
    }

    #[test]
    fn hotspot_parses_xyz_only() {
        assert_eq!(parse_hotspot("1.5,-2.0,3.25"), Some([1.5, -2.0, 3.25]));
        assert_eq!(parse_hotspot(""), None);
        assert_eq!(parse_hotspot("1,2"), None);
        assert_eq!(parse_hotspot("1,2,3,4"), None);
        assert_eq!(parse_hotspot("a,b,c"), None);
        assert_eq!(parse_hotspot("1,2,NaN"), None);
    }
}
