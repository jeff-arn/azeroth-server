//! Silverpine vertical-slice bench (JEF-100): three goldens quest the zone,
//! driven only by planner + skills + extracted data.
//!
//! Decision 100 (`docs/BOT_LEVELING_DESIGN.md`, proving grounds): Brannock
//! (warrior), Selvara (hunter), and Morwyn (priest) each work Silverpine
//! from the level-11 Sepulcher entry through the zone's band with every
//! WHAT decision coming out of [`planner::plan`] over datums resolved by
//! [`zone_data::RawZone`]. Unscripted: the runner never names a quest, a
//! hotspot, or an order — it executes whatever trip the planner returns.
//!
//! What runs here and what does not:
//!
//! - The planner is the real one (`mangos-bots`), same build the server
//!   links. Scoring, filters, batching, grind circuit, and zone exit run
//!   unmodified, with `BotTuning::default()` traveling in every `run_start`.
//! - Skills appear as contract wraps, not live executions: each executed leg
//!   emits `skill_start` / `skill_end` with the canonical skill name
//!   (`Travel`, `Combat`, `KillObjective`, `CollectObjectiveDrops`,
//!   `CollectObjectiveObjects`, `InteractObjective`, `QuestAdmin`,
//!   `TownTrip`, `Recover`, `DeathRecovery`), the tuned timeout, and the
//!   terminal outcome. The HOW inside each wrap is the oracle's closed-form
//!   world model (euclidean travel, TTK/damage rolls, respawn timers), not
//!   the live server — the live-server bench waits on the JEF-84 runtime
//!   morph, and Selvara's runs assume her pet (JEF-85 open; the hunter
//!   damage-taken factor folds the pet in). Per-kill `Combat` pairs stand in
//!   for the rotation; `Engage` pull choices do not exist headless and are
//!   not emulated.
//! - Known sim simplifications, all documented so a trace reader is not
//!   misled: quest accepts happen at the bot's position (`QuestAdmin`
//!   brackets the stop; start-NPC travel is not modeled because the datum
//!   carries no start point), object gathering never contends on respawns,
//!   vendor income is sale-only (quest coin is not in the datum), and
//!   level-ups re-plan on the next trip rather than mid-batch.
//! - Terminal abandon policy lives here (planner docs assign it to the
//!   driver): a quest the planner abandons (`stuck`, death threshold,
//!   failure threshold) joins the run's permanent set and is filtered from
//!   every later plan. Cooldown deferrals stay planner-owned and expire on
//!   the sim clock.
//!
//! Bench-only and default-off: this is an example target, never linked into
//! `mangosd`, and it touches no database. Evidence lands in `--out-dir`:
//! one trace JSONL per golden plus `summary.json`.
//!
//! Usage (from the repository root):
//!
//! ```sh
//! cargo run -p mangos-bots --example silverpine_bench -- \
//!   --zone data/zones/silverpine.json --out-dir /tmp/jef100-bench
//! ```

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use mangos_bots::Class;
use mangos_bots::bench_trace;
use mangos_bots::planner::{
    self, BotPlanState, GrindAftermath, HeldQuest, ObjectiveKind, QuestDatum, QuestOutcome,
    TripAction,
};
use mangos_bots::skill::{SkillDone, SkillFailure, SkillOutcome};
use mangos_bots::tuning::BotTuning;
use mangos_bots::zone_data::{self, ClassModel, RawZone};

/// Game amounts stay far below 2^24, exactly representable in `f32`.
#[allow(
    clippy::cast_precision_loss,
    reason = "bench sim amounts stay below 2^24, exactly representable"
)]
fn f32_of(value: u32) -> f32 {
    value as f32
}

#[allow(
    clippy::cast_precision_loss,
    reason = "bench sim clocks stay far below the f32 precision limit"
)]
fn f32_of_secs(value: f64) -> f32 {
    value as f32
}

/// Deterministic xorshift64* stream (seeded per golden). The bench needs
/// reproducibility, not gameplay randomness, so it owns a tiny RNG instead
/// of pulling a dependency.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[allow(
        clippy::cast_precision_loss,
        reason = "jitter only needs ~3 significant digits"
    )]
    fn range(&mut self, low: f64, high: f64) -> f64 {
        const SCALE: f64 = (u64::MAX >> 11) as f64;
        low + (high - low) * ((self.next_u64() >> 11) as f64 / SCALE)
    }
}

// `player_xp_for_level.xp_for_next_level`, levels 1-30 (world DB, oracle).
const XP_FOR_NEXT: [u32; 31] = [
    0, 400, 900, 1400, 2100, 2800, 3600, 4500, 5400, 6500, 7600, 8800, 10100, 11400, 12900, 14400,
    16000, 17700, 19400, 21300, 23200, 25200, 27300, 29400, 31700, 34000, 36400, 38900, 41400,
    44300, 47400,
];

fn xp_for_next(level: u32) -> u32 {
    usize::try_from(level)
        .ok()
        .and_then(|index| XP_FOR_NEXT.get(index).copied())
        .unwrap_or(u32::MAX)
}

// Oracle world-model literals (`scripts/bot_sim.py` `Params` + `Runner`).
const RUN_SPEED_YPS: f32 = 7.0;
const DROP_CHANCE: f64 = 0.45;
const RESPAWN_S: f64 = 240.0;
const BAG_CAPACITY: f32 = 40.0;
const BAG_PER_KILL: f32 = 0.7;
const RECOVER_RATE_PCT_PER_S: f32 = 0.045;
const ENGAGE_MIN_HEALTH: f32 = 0.65;
const ENGAGE_MIN_MANA: f32 = 0.45;
const DRINK_BELOW_MANA: f32 = 0.35;
const EAT_BELOW_HEALTH: f32 = 0.55;
const GRIND_SESSION_S: f64 = 1800.0;
const MAX_PLANS: usize = 50_000;

struct Golden {
    name: &'static str,
    class: Class,
}

static GOLDENS: [Golden; 3] = [
    Golden {
        name: "Brannock",
        class: Class::Warrior,
    },
    Golden {
        name: "Selvara",
        class: Class::Hunter,
    },
    Golden {
        name: "Morwyn",
        class: Class::Priest,
    },
];

struct SimBot {
    run_id: String,
    name: String,
    model: ClassModel,
    state: BotPlanState,
    xp: u32,
    time_s: f64,
    health: f32,
    mana: f32,
    bags: f32,
    kills: u32,
    money_copper: i64,
    events: Vec<String>,
    respawn: HashMap<(i32, i32), Vec<f64>>,
    rng: Rng,
}

impl SimBot {
    fn max_hp(&self) -> f32 {
        self.model.hp_base + self.model.hp_per_level * f32_of(self.state.level)
    }

    fn max_mana(&self) -> f32 {
        self.model.mana_base + self.model.mana_per_level * f32_of(self.state.level)
    }

    fn emit(&mut self, line: String) {
        self.events.push(line);
    }

    fn travel(&mut self, to: [f32; 2], why: &str) {
        let from = self.state.pos;
        let dist = (to[0] - from[0]).hypot(to[1] - from[1]);
        let seconds = dist / RUN_SPEED_YPS;
        let start = self.time_s;
        self.emit(bench_trace::skill_start(
            start,
            &self.run_id,
            &self.name,
            self.state.level,
            "Travel",
            30.0,
        ));
        self.time_s += f64::from(seconds);
        self.state.pos = to;
        let done = SkillDone {
            skill: "Travel",
            outcome: SkillOutcome::Success,
            elapsed_s: seconds,
            by: None,
        };
        self.emit(bench_trace::skill_end(
            self.time_s,
            &self.run_id,
            &self.name,
            self.state.level,
            "Travel",
            done,
        ));
        self.emit(bench_trace::travel(
            self.time_s,
            &self.run_id,
            &self.name,
            self.state.level,
            why,
            seconds,
            to[0],
            to[1],
        ));
    }

    fn recover(&mut self, why: &str) {
        let mut need = (1.0 - self.health) / RECOVER_RATE_PCT_PER_S;
        if self.max_mana() > 0.0 {
            need = need.max((1.0 - self.mana) / RECOVER_RATE_PCT_PER_S);
        }
        if need > 0.0 {
            let start = self.time_s;
            self.emit(bench_trace::skill_start(
                start,
                &self.run_id,
                &self.name,
                self.state.level,
                "Recover",
                30.0,
            ));
            self.time_s += f64::from(need);
            self.health = 1.0;
            self.mana = 1.0;
            let done = SkillDone {
                skill: "Recover",
                outcome: SkillOutcome::Success,
                elapsed_s: need,
                by: None,
            };
            self.emit(bench_trace::skill_end(
                self.time_s,
                &self.run_id,
                &self.name,
                self.state.level,
                "Recover",
                done,
            ));
            self.emit(bench_trace::recover(
                self.time_s,
                &self.run_id,
                &self.name,
                self.state.level,
                why,
                need,
            ));
        }
    }

    fn needs_recover_before_pull(&self) -> bool {
        if self.health < ENGAGE_MIN_HEALTH {
            return true;
        }
        self.max_mana() > 0.0 && self.mana < ENGAGE_MIN_MANA
    }

    fn gain_xp(&mut self, amount: u32, source: &str) {
        self.xp += amount;
        while self.xp >= xp_for_next(self.state.level) {
            self.xp -= xp_for_next(self.state.level);
            self.state.level += 1;
            self.health = 1.0;
            self.mana = 1.0;
            self.emit(bench_trace::level_up(
                self.time_s,
                &self.run_id,
                &self.name,
                self.state.level,
                source,
            ));
        }
    }

    fn hubs(&self, hubs: &[[f32; 2]]) -> [f32; 2] {
        let mut best = hubs[0];
        let mut best_dist = f32::MAX;
        for hub in hubs {
            let dist = (hub[0] - self.state.pos[0]).hypot(hub[1] - self.state.pos[1]);
            if dist < best_dist {
                best_dist = dist;
                best = *hub;
            }
        }
        best
    }

    fn die(&mut self, mob_level: u32, quest_id: u32, hubs: &[[f32; 2]]) {
        // The planner's abandon threshold reads deaths off the held quest.
        if let Some(held) = self
            .state
            .log
            .iter_mut()
            .find(|held| held.quest_id == quest_id)
        {
            held.deaths += 1;
        }
        self.emit(bench_trace::death(
            self.time_s,
            &self.run_id,
            &self.name,
            self.state.level,
            Some(mob_level),
            0,
            &format!("quest-{quest_id}-mob"),
        ));
        self.emit(bench_trace::skill_start(
            self.time_s,
            &self.run_id,
            &self.name,
            self.state.level,
            "DeathRecovery",
            30.0,
        ));
        let hub = self.hubs(hubs);
        let dist = (hub[0] - self.state.pos[0]).hypot(hub[1] - self.state.pos[1]);
        let seconds = 120.0 + dist / RUN_SPEED_YPS;
        self.time_s += f64::from(seconds);
        self.state.pos = hub;
        self.health = 1.0;
        self.mana = 1.0;
        let done = SkillDone {
            skill: "DeathRecovery",
            outcome: SkillOutcome::Success,
            elapsed_s: seconds,
            by: None,
        };
        self.emit(bench_trace::skill_end(
            self.time_s,
            &self.run_id,
            &self.name,
            self.state.level,
            "DeathRecovery",
            done,
        ));
    }

    /// One kill attempt (oracle `fight_one` mirror). Returns true on a kill.
    /// Each pull is one `Combat` skill invocation in the trace; a death
    /// interrupts it into `DeathRecovery`.
    fn fight_one(&mut self, mob_level: u32, quest_id: u32, hubs: &[[f32; 2]]) -> bool {
        let level = f32_of(self.state.level);
        let mob = f32_of(mob_level);
        let over = (mob - level).max(0.0);
        let dps = (self.model.dps_base + self.model.dps_per_level * level)
            * (1.0 - 0.07 * over).max(0.55);
        let ttk = f32_of_secs(
            f64::from(zone_data::mob_hp(mob_level)) / f64::from(dps.max(1.0))
                * self.rng.range(0.9, 1.1),
        )
        .max(1.0);
        let mob_dps = 1.6 * mob * (1.0 + 0.18 * over) * self.model.damage_taken_factor;
        let damage = f32_of_secs(
            f64::from(mob_dps) * f64::from(ttk) / f64::from(self.max_hp().max(1.0))
                * self.rng.range(0.85, 1.15),
        );
        let start = self.time_s;
        self.emit(bench_trace::skill_start(
            start,
            &self.run_id,
            &self.name,
            self.state.level,
            "Combat",
            30.0,
        ));
        self.time_s += f64::from(ttk);
        self.mana = (self.mana - self.model.mana_per_kill_pct).max(0.0);
        self.health -= damage;
        if self.health <= 0.0 {
            let done = SkillDone {
                skill: "Combat",
                outcome: SkillOutcome::Interrupted {
                    by: "DeathRecovery",
                },
                elapsed_s: ttk,
                by: Some("DeathRecovery"),
            };
            self.emit(bench_trace::skill_end(
                self.time_s,
                &self.run_id,
                &self.name,
                self.state.level,
                "Combat",
                done,
            ));
            self.die(mob_level, quest_id, hubs);
            return false;
        }
        self.kills += 1;
        self.bags = (self.bags + BAG_PER_KILL).min(BAG_CAPACITY);
        let done = SkillDone {
            skill: "Combat",
            outcome: SkillOutcome::Success,
            elapsed_s: ttk,
            by: None,
        };
        self.emit(bench_trace::skill_end(
            self.time_s,
            &self.run_id,
            &self.name,
            self.state.level,
            "Combat",
            done,
        ));
        self.gain_xp(planner::mob_xp(self.state.level, mob_level), "kill");
        true
    }
}

/// One executed objective: the oracle `work_quest` outcomes the planner's
/// `report_quest_outcome` consumes.
enum WorkOutcome {
    Complete,
    Died,
    Stuck,
}

fn hotspot_key(point: [f32; 2]) -> (i32, i32) {
    (point[0].round() as i32, point[1].round() as i32)
}

/// Kill / kill-for-drops until the count is met (oracle `do_kill_like`).
/// Returns false when the bot died (caller replans).
#[allow(clippy::too_many_arguments)]
fn do_kill_like(
    bot: &mut SimBot,
    quest_id: u32,
    count: u32,
    mob_level: u32,
    hotspot: [f32; 2],
    spawns: u32,
    log_index: usize,
    objective_index: usize,
    is_drop: bool,
    hubs: &[[f32; 2]],
) -> bool {
    let skill = if is_drop {
        "CollectObjectiveDrops"
    } else {
        "KillObjective"
    };
    let start = bot.time_s;
    bot.emit(bench_trace::skill_start(
        start,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        skill,
        30.0,
    ));
    bot.travel(hotspot, &format!("quest {quest_id} hotspot"));
    let mut ok = true;
    while bot.state.log[log_index].counts[objective_index] < count {
        let key = hotspot_key(hotspot);
        bot.respawn
            .entry(key)
            .or_default()
            .retain(|expiry| *expiry > bot.time_s);
        let active = bot.respawn.get(&key).map_or(0, Vec::len);
        if active >= spawns.max(1) as usize {
            // Everything is on respawn: wait out the shortest timer (oracle
            // `wait_respawn` rule, folded into the leg clock).
            let wait = bot
                .respawn
                .get(&key)
                .and_then(|queue| queue.iter().copied().reduce(f64::min))
                .map_or(RESPAWN_S, |expiry| (expiry - bot.time_s).max(1.0));
            bot.time_s += wait;
            continue;
        }
        bot.respawn
            .entry(key)
            .or_default()
            .push(bot.time_s + RESPAWN_S);
        if bot.needs_recover_before_pull() {
            bot.recover("pre-pull");
        }
        if !bot.fight_one(mob_level, quest_id, hubs) {
            ok = false;
            break;
        }
        if !is_drop || bot.rng.range(0.0, 1.0) < DROP_CHANCE {
            bot.state.log[log_index].counts[objective_index] += 1;
            bot.time_s += 2.0; // loot
        }
        if bot.mana < DRINK_BELOW_MANA || bot.health < EAT_BELOW_HEALTH {
            bot.recover("between pulls");
        }
    }
    let done = SkillDone {
        skill,
        outcome: if ok {
            SkillOutcome::Success
        } else {
            SkillOutcome::Interrupted {
                by: "DeathRecovery",
            }
        },
        elapsed_s: f32_of_secs(bot.time_s - start),
        by: if ok { None } else { Some("DeathRecovery") },
    };
    bot.emit(bench_trace::skill_end(
        bot.time_s,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        skill,
        done,
    ));
    ok
}

/// Ground-object gathering (oracle `do_collect_object`): no combat, no
/// respawn contention at bench scale.
fn do_collect_object(
    bot: &mut SimBot,
    quest_id: u32,
    count: u32,
    hotspot: [f32; 2],
    log_index: usize,
    objective_index: usize,
) {
    let start = bot.time_s;
    bot.emit(bench_trace::skill_start(
        start,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        "CollectObjectiveObjects",
        30.0,
    ));
    bot.travel(hotspot, &format!("quest {quest_id} object"));
    while bot.state.log[log_index].counts[objective_index] < count {
        bot.time_s += 3.0; // interact channel
        bot.state.log[log_index].counts[objective_index] += 1;
    }
    let done = SkillDone {
        skill: "CollectObjectiveObjects",
        outcome: SkillOutcome::Success,
        elapsed_s: f32_of_secs(bot.time_s - start),
        by: None,
    };
    bot.emit(bench_trace::skill_end(
        bot.time_s,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        "CollectObjectiveObjects",
        done,
    ));
}

/// Execute every incomplete objective of one held quest (oracle `work_quest`
/// mirror). Progress counters live on the planner's [`HeldQuest`] so the
/// keep-bonus and the abandon threshold read the same numbers the planner
/// scores. Completed quests stay in the log until the next trip's turn-in
/// prefix clears them — that is the hub-trip batching the reference lacks.
fn work_quest(bot: &mut SimBot, quest: &QuestDatum, hubs: &[[f32; 2]]) -> WorkOutcome {
    let quest_id = quest.quest_id;
    let held_index = bot
        .state
        .log
        .iter()
        .position(|held| held.quest_id == quest_id);
    let Some(index) = held_index else {
        return WorkOutcome::Stuck;
    };
    for (objective_index, objective) in quest.objectives.iter().enumerate() {
        let done = bot.state.log[index]
            .counts
            .get(objective_index)
            .copied()
            .unwrap_or(0);
        if done >= objective.count {
            continue;
        }
        let needed = objective.count - done;
        match objective.kind {
            ObjectiveKind::Kill | ObjectiveKind::CollectDrop => {
                let Some(point) = objective.hotspot else {
                    return WorkOutcome::Stuck;
                };
                if !do_kill_like(
                    bot,
                    quest_id,
                    needed,
                    objective.mob_level,
                    point,
                    objective.spawn_count,
                    index,
                    objective_index,
                    objective.kind == ObjectiveKind::CollectDrop,
                    hubs,
                ) {
                    return WorkOutcome::Died;
                }
            }
            ObjectiveKind::CollectObject => {
                let Some(point) = objective.hotspot else {
                    return WorkOutcome::Stuck;
                };
                do_collect_object(bot, quest_id, needed, point, index, objective_index);
            }
            ObjectiveKind::InteractGo => {
                if !do_talk_like(bot, quest_id, objective.hotspot, "InteractObjective") {
                    return WorkOutcome::Stuck;
                }
                bot.state.log[index].counts[objective_index] += 1;
            }
            ObjectiveKind::Deliver | ObjectiveKind::Talk => {
                // Courier handovers and conversations run through QuestAdmin:
                // they are hub business, not field work.
                if !do_talk_like(bot, quest_id, objective.hotspot, "QuestAdmin") {
                    return WorkOutcome::Stuck;
                }
                bot.state.log[index].counts[objective_index] += 1;
            }
            ObjectiveKind::Explore => {
                // No explore trigger survives extraction as implementable;
                // reaching one means the datum lied — wedge loudly.
                return WorkOutcome::Stuck;
            }
        }
    }
    WorkOutcome::Complete
}

/// Accept a quest (oracle `accept_quest` mirror, minus start-NPC travel:
/// the datum carries no start point, so the `QuestAdmin` stop happens at
/// the bot's position and the work leg's travel covers the distance).
fn accept_quest(bot: &mut SimBot, quest: &QuestDatum) {
    let start = bot.time_s;
    bot.emit(bench_trace::skill_start(
        start,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        "QuestAdmin",
        30.0,
    ));
    bot.time_s += 2.0;
    let count = quest.objectives.len();
    bot.state.log.push(HeldQuest {
        quest_id: quest.quest_id,
        counts: vec![0; count],
        deaths: 0,
    });
    let done = SkillDone {
        skill: "QuestAdmin",
        outcome: SkillOutcome::Success,
        elapsed_s: 2.0,
        by: None,
    };
    bot.emit(bench_trace::skill_end(
        bot.time_s,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        "QuestAdmin",
        done,
    ));
}

/// Turn in one finished quest (oracle `turn_in` mirror). Vendor income is
/// sale-only in this bench: quest coin is not in the planner datum, so the
/// money line understates the oracle by the quest rewards.
fn turn_in(bot: &mut SimBot, quest: &QuestDatum) {
    let start = bot.time_s;
    bot.emit(bench_trace::skill_start(
        start,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        "QuestAdmin",
        30.0,
    ));
    if let Some(point) = quest.turn_in_point {
        bot.travel(point, &format!("turn in {}", quest.quest_id));
    }
    bot.time_s += 2.0;
    let xp = planner::quest_xp_scaled(quest.reward_xp, quest.quest_level, bot.state.level);
    bot.state.log.retain(|held| held.quest_id != quest.quest_id);
    bot.state.completed.insert(quest.quest_id);
    planner::note_quest_completed(&mut bot.state, quest.quest_id);
    bot.gain_xp(xp, &format!("quest {}", quest.quest_id));
    bot.emit(bench_trace::quest_turned_in(
        bot.time_s,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        quest.quest_id,
        xp,
    ));
    let done = SkillDone {
        skill: "QuestAdmin",
        outcome: SkillOutcome::Success,
        elapsed_s: f32_of_secs(bot.time_s - start),
        by: None,
    };
    bot.emit(bench_trace::skill_end(
        bot.time_s,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        "QuestAdmin",
        done,
    ));
}

/// Vendor, repair, restock, train (oracle `town_trip` mirror, flat 20 s
/// plus the recover the skills own).
fn town_trip(bot: &mut SimBot, hubs: &[[f32; 2]]) {
    let start = bot.time_s;
    bot.emit(bench_trace::skill_start(
        start,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        "TownTrip",
        30.0,
    ));
    bot.travel(bot.hubs(hubs), "town trip");
    let sold = (bot.bags * 35.0) as i64;
    bot.money_copper += sold;
    bot.bags = 0.0;
    bot.time_s += 20.0;
    bot.recover("town trip");
    let done = SkillDone {
        skill: "TownTrip",
        outcome: SkillOutcome::Success,
        elapsed_s: f32_of_secs(bot.time_s - start),
        by: None,
    };
    bot.emit(bench_trace::skill_end(
        bot.time_s,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        "TownTrip",
        done,
    ));
}

/// Grind filler until the next level (oracle `grind_until` mirror): the
/// planner names the spot, the bench works it, and the circuit state flows
/// back through [`planner::note_grind_outcome`]. Returns deaths suffered.
fn grind_until(
    bot: &mut SimBot,
    spot_index: usize,
    spots: &[planner::GrindSpotDatum],
    target_level: u32,
    deadline: f64,
    hubs: &[[f32; 2]],
) -> u32 {
    let Some(spot) = spots.get(spot_index) else {
        return 0;
    };
    let (mob_level, spawns) = (spot.mob_level, spot.spawn_count);
    bot.emit(bench_trace::grind_start(
        bot.time_s,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        mob_level,
        spawns,
    ));
    bot.travel(spot.center, "grind spot");
    let mut deaths = 0;
    let session_end = (bot.time_s + GRIND_SESSION_S).min(deadline);
    while bot.state.level < target_level && bot.time_s < session_end {
        if bot.needs_recover_before_pull() {
            bot.recover("grind");
        }
        // Grind pulls are questless combat (quest id 0 carries no counters).
        if !bot.fight_one(mob_level, 0, hubs) {
            deaths += 1;
            if deaths >= 2 {
                bot.emit(bench_trace::grind_aborted(
                    bot.time_s,
                    &bot.run_id,
                    &bot.name,
                    bot.state.level,
                    mob_level,
                    deaths,
                ));
                return deaths;
            }
            bot.travel(spot.center, "grind spot (return)");
            continue;
        }
        if bot.mana < DRINK_BELOW_MANA || bot.health < EAT_BELOW_HEALTH {
            bot.recover("grind");
        }
    }
    deaths
}

/// Deliver / talk / interact legs resolve at the turn-in point (oracle
/// `do_talk_like`): travel plus a short stop. A missing point means the
/// datum has no work site — the quest is stuck, never silently skipped.
fn do_talk_like(
    bot: &mut SimBot,
    quest_id: u32,
    point: Option<[f32; 2]>,
    skill: &'static str,
) -> bool {
    let Some(target) = point else {
        // No work site: the leg fails named-stuck instead of vanishing.
        let at = bot.time_s;
        bot.emit(bench_trace::skill_start(
            at,
            &bot.run_id,
            &bot.name,
            bot.state.level,
            skill,
            30.0,
        ));
        let done = SkillDone {
            skill,
            outcome: SkillOutcome::Failed(SkillFailure::Stuck),
            elapsed_s: 0.0,
            by: None,
        };
        bot.emit(bench_trace::skill_end(
            at,
            &bot.run_id,
            &bot.name,
            bot.state.level,
            skill,
            done,
        ));
        return false;
    };
    let start = bot.time_s;
    bot.emit(bench_trace::skill_start(
        start,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        skill,
        30.0,
    ));
    bot.travel(target, &format!("quest {quest_id} turn-in talk"));
    bot.time_s += 2.0;
    let done = SkillDone {
        skill,
        outcome: SkillOutcome::Success,
        elapsed_s: f32_of_secs(bot.time_s - start),
        by: None,
    };
    bot.emit(bench_trace::skill_end(
        bot.time_s,
        &bot.run_id,
        &bot.name,
        bot.state.level,
        skill,
        done,
    ));
    true
}

struct GoldenSummary {
    class: &'static str,
    final_level: u32,
    quests_completed: usize,
    deaths: u32,
    kills: u32,
    sim_hours: f64,
    abandoned: Vec<u32>,
    events_file: String,
    end_reason: String,
}

enum RunEnd {
    TargetReached,
    ZoneExit,
    Stalled(String),
    TimeBudget,
}

/// Fold a planner quest outcome into the trace and the driver's permanent
/// abandon set (the terminal policy the planner docs assign to the driver).
fn fold_terminal(
    bot: &mut SimBot,
    abandoned: &mut HashSet<u32>,
    quest_id: u32,
    outcome: QuestOutcome,
) {
    match outcome {
        QuestOutcome::Kept => {}
        QuestOutcome::Deferred { reason } => {
            bot.emit(bench_trace::quest_deferred(
                bot.time_s,
                &bot.run_id,
                &bot.name,
                bot.state.level,
                quest_id,
                reason,
            ));
        }
        QuestOutcome::Abandoned { reason } => {
            abandoned.insert(quest_id);
            bot.emit(bench_trace::quest_abandoned(
                bot.time_s,
                &bot.run_id,
                &bot.name,
                bot.state.level,
                quest_id,
                reason,
            ));
        }
    }
}

/// One golden's traversal: every WHAT comes out of [`planner::plan`].
#[allow(clippy::too_many_lines)]
fn run_golden(
    zone: &RawZone,
    golden: &Golden,
    start_level: u32,
    target_level: u32,
    max_hours: f64,
    seed: u64,
    tune: &BotTuning,
) -> Result<(SimBot, GoldenSummary), String> {
    let model = zone_data::class_model(golden.class)
        .ok_or_else(|| format!("no oracle class model for {:?}", golden.class))?;
    let hubs = zone.hub_centers().map_err(|err| err.0)?;
    let zone_datum = zone.zone().map_err(|err| err.0)?;
    let run_id = format!("{}-silverpine-{seed}", golden.name);
    let mut bot = SimBot {
        run_id: run_id.clone(),
        name: golden.name.to_string(),
        model,
        state: BotPlanState {
            level: start_level,
            pos: hubs[0],
            race_id: model.race_id,
            class: golden.class,
            completed: HashSet::new(),
            log: Vec::new(),
            blacklisted_until: Vec::new(),
            quest_failures: Vec::new(),
            grind_cap_offset: 1,
            grind_failures_at_floor: 0,
            needs_town_trip: false,
            contested: Vec::new(),
        },
        xp: 0,
        time_s: 0.0,
        health: 1.0,
        mana: 1.0,
        bags: 0.0,
        kills: 0,
        money_copper: 5000,
        events: Vec::new(),
        respawn: HashMap::new(),
        rng: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1)),
    };
    let mut deaths = 0;
    bot.emit(bench_trace::run_start(
        0.0,
        &run_id,
        golden.name,
        start_level,
        start_level,
        0,
        &tune.to_json(),
    ));
    // Terminal abandon policy (driver-owned per the planner docs): abandoned
    // quests never re-enter this zone pass. Cooldown deferrals stay
    // planner-owned and expire on the sim clock.
    let mut abandoned: HashSet<u32> = HashSet::new();
    let deadline = max_hours * 3600.0;
    let mut end = RunEnd::TimeBudget;
    let mut plans = 0;
    while bot.state.level < target_level && bot.time_s < deadline && plans < MAX_PLANS {
        plans += 1;
        bot.state.needs_town_trip = bot.bags >= BAG_CAPACITY * tune.towntrip_bag_full_pct;
        let quests_all = zone
            .quests(golden.class, bot.state.level, bot.state.pos)
            .map_err(|err| err.0)?;
        let quests: Vec<QuestDatum> = quests_all
            .iter()
            .filter(|quest| !abandoned.contains(&quest.quest_id))
            .cloned()
            .collect();
        let spots = zone
            .grind_spots(golden.class, bot.state.level, bot.state.grind_cap_offset)
            .map_err(|err| err.0)?;
        let trip = planner::plan(&bot.state, &zone_datum, &quests, &spots, tune, bot.time_s);
        let (chosen, held, score) = match &trip.action {
            TripAction::QuestBatch {
                seed, held_seed, ..
            } => (
                Some(*seed),
                *held_seed,
                trip.scored
                    .iter()
                    .find(|row| row.quest_id == *seed)
                    .map_or(0.0, |row| row.score),
            ),
            _ => (
                None,
                false,
                trip.scored.first().map_or(0.0, |row| row.score),
            ),
        };
        let candidates: Vec<(u32, f32)> = trip
            .scored
            .iter()
            .map(|row| (row.quest_id, row.score))
            .collect();
        bot.emit(bench_trace::quest_plan(
            bot.time_s,
            &run_id,
            golden.name,
            bot.state.level,
            chosen,
            held,
            score,
            &candidates,
        ));
        // Turn-in prefix first (oracle order): finished work clears the log.
        for quest_id in trip.turnins.clone() {
            if let Some(quest) = quests.iter().find(|quest| quest.quest_id == quest_id) {
                turn_in(&mut bot, quest);
            }
        }
        if trip.service_town_trip {
            town_trip(&mut bot, &hubs);
        }
        match trip.action {
            TripAction::TurnInAndReplan => {}
            TripAction::QuestBatch { visit_order, .. } => {
                for quest_id in visit_order {
                    let Some(quest) = quests
                        .iter()
                        .find(|quest| quest.quest_id == quest_id)
                        .cloned()
                    else {
                        continue;
                    };
                    if !bot.state.log.iter().any(|held| held.quest_id == quest_id) {
                        accept_quest(&mut bot, &quest);
                    }
                    match work_quest(&mut bot, &quest, &hubs) {
                        WorkOutcome::Complete => {}
                        WorkOutcome::Died => {
                            deaths += 1;
                            let quest_deaths = bot
                                .state
                                .log
                                .iter()
                                .find(|held| held.quest_id == quest_id)
                                .map_or(0, |held| held.deaths);
                            let outcome = planner::report_quest_outcome(
                                &mut bot.state,
                                quest_id,
                                false,
                                quest_deaths,
                                tune,
                                bot.time_s,
                            );
                            fold_terminal(&mut bot, &mut abandoned, quest_id, outcome);
                            break;
                        }
                        WorkOutcome::Stuck => {
                            let outcome = planner::report_quest_outcome(
                                &mut bot.state,
                                quest_id,
                                true,
                                0,
                                tune,
                                bot.time_s,
                            );
                            fold_terminal(&mut bot, &mut abandoned, quest_id, outcome);
                            break;
                        }
                    }
                    planner::prune_blacklist(&mut bot.state, bot.time_s);
                }
            }
            TripAction::Grind { spot } => {
                let level_before = bot.state.level;
                let grind_target = level_before + 1;
                let session_deaths =
                    grind_until(&mut bot, spot, &spots, grind_target, deadline, &hubs);
                deaths += session_deaths;
                let leveled = bot.state.level > level_before;
                match planner::note_grind_outcome(&mut bot.state, leveled, session_deaths) {
                    GrindAftermath::Reset => {}
                    GrindAftermath::SteppedDownTo(offset) => {
                        bot.emit(bench_trace::grind_step_down(
                            bot.time_s,
                            &run_id,
                            golden.name,
                            bot.state.level,
                            offset,
                        ));
                    }
                    GrindAftermath::StalledFloor => {
                        bot.emit(bench_trace::run_stalled(
                            bot.time_s,
                            &run_id,
                            golden.name,
                            bot.state.level,
                            "grinding lethal even at level-4 mobs",
                        ));
                        end = RunEnd::Stalled("grinding lethal even at level-4 mobs".to_string());
                        break;
                    }
                }
            }
            TripAction::ZoneExit => {
                bot.emit(bench_trace::zone_exit(
                    bot.time_s,
                    &run_id,
                    golden.name,
                    bot.state.level,
                    zone_datum.exit_level,
                ));
                end = RunEnd::ZoneExit;
                break;
            }
            TripAction::Stalled { reason } => {
                bot.emit(bench_trace::run_stalled(
                    bot.time_s,
                    &run_id,
                    golden.name,
                    bot.state.level,
                    reason,
                ));
                end = RunEnd::Stalled(reason.to_string());
                break;
            }
        }
        planner::prune_blacklist(&mut bot.state, bot.time_s);
    }
    if plans >= MAX_PLANS {
        bot.emit(bench_trace::run_stalled(
            bot.time_s,
            &run_id,
            golden.name,
            bot.state.level,
            "plan budget exhausted",
        ));
        end = RunEnd::Stalled("plan budget exhausted".to_string());
    }
    if bot.state.level >= target_level && matches!(end, RunEnd::TimeBudget) {
        end = RunEnd::TargetReached;
    }
    let reason = match &end {
        RunEnd::TargetReached => "target_reached".to_string(),
        RunEnd::ZoneExit => "zone_exit".to_string(),
        RunEnd::Stalled(why) => format!("stalled: {why}"),
        RunEnd::TimeBudget => "time_budget".to_string(),
    };
    bot.emit(bench_trace::run_end(
        bot.time_s,
        &run_id,
        golden.name,
        bot.state.level,
        deaths,
        bot.kills,
        &reason,
    ));
    let summary = GoldenSummary {
        class: match golden.class {
            Class::Warrior => "warrior",
            Class::Hunter => "hunter",
            Class::Priest => "priest",
            _ => "other",
        },
        final_level: bot.state.level,
        quests_completed: bot.state.completed.len(),
        deaths,
        kills: bot.kills,
        sim_hours: bot.time_s / 3600.0,
        abandoned: {
            let mut ids: Vec<u32> = abandoned.into_iter().collect();
            ids.sort_unstable();
            ids
        },
        events_file: format!("events-{}.jsonl", golden.name.to_lowercase()),
        end_reason: reason,
    };
    Ok((bot, summary))
}

struct BenchArgs {
    zone: PathBuf,
    classes: Vec<String>,
    start_level: u32,
    target_level: u32,
    max_hours: f64,
    seed: u64,
    out_dir: PathBuf,
    /// "target" (default): every golden must reach `--target-level`.
    /// "`zone_exit`": every golden must end in the `ZoneExit` trip — the
    /// exit-probe mode, run with `--start-level 24 --target-level 25`.
    expect: String,
}

fn parse_args(argv: &[String]) -> Result<BenchArgs, String> {
    let mut zone = PathBuf::from("data/zones/silverpine.json");
    let mut classes = vec![
        "warrior".to_string(),
        "hunter".to_string(),
        "priest".to_string(),
    ];
    let mut start_level = 11;
    let mut target_level = 20;
    let mut max_hours = 16.0;
    let mut seed = 42;
    let mut out_dir = PathBuf::from("/tmp/jef100-bench");
    let mut expect = "target".to_string();
    let mut index = 1;
    while index < argv.len() {
        let key = argv[index].as_str();
        let value = |index: usize| {
            argv.get(index + 1)
                .cloned()
                .ok_or_else(|| format!("{key} needs a value"))
        };
        match key {
            "--zone" => zone = PathBuf::from(value(index)?),
            "--classes" => {
                classes = value(index)?
                    .split(',')
                    .map(str::trim)
                    .map(str::to_string)
                    .collect();
            }
            "--start-level" => {
                start_level = value(index)?
                    .parse::<u32>()
                    .map_err(|_| "--start-level needs a u32")?;
            }
            "--target-level" => {
                target_level = value(index)?
                    .parse::<u32>()
                    .map_err(|_| "--target-level needs a u32")?;
            }
            "--max-hours" => {
                max_hours = value(index)?
                    .parse::<f64>()
                    .map_err(|_| "--max-hours needs a number")?;
            }
            "--seed" => {
                seed = value(index)?
                    .parse::<u64>()
                    .map_err(|_| "--seed needs a u64")?;
            }
            "--out-dir" => out_dir = PathBuf::from(value(index)?),
            "--expect" => expect = value(index)?,
            other => return Err(format!("unknown flag {other}")),
        }
        index += 2;
    }
    if expect != "target" && expect != "zone_exit" {
        return Err("--expect is target or zone_exit".to_string());
    }
    Ok(BenchArgs {
        zone,
        classes,
        start_level,
        target_level,
        max_hours,
        seed,
        out_dir,
        expect,
    })
}

fn golden_for(name: &str) -> Option<&'static Golden> {
    let wanted = name.to_lowercase();
    GOLDENS.iter().find(|golden| {
        golden.name.to_lowercase() == wanted
            || match golden.class {
                Class::Warrior => wanted == "warrior",
                Class::Hunter => wanted == "hunter",
                Class::Priest => wanted == "priest",
                _ => false,
            }
    })
}

/// One golden's run plus its evidence write. Returns the summary JSON row,
/// or `None` when the run failed its expectation (the caller counts those).
fn run_one(zone: &RawZone, name: &str, args: &BenchArgs, tune: &BotTuning) -> Option<String> {
    let Some(golden) = golden_for(name) else {
        eprintln!("silverpine_bench: unknown golden {name} (have Brannock, Selvara, Morwyn)");
        std::process::exit(2);
    };
    let (bot, summary) = run_golden(
        zone,
        golden,
        args.start_level,
        args.target_level,
        args.max_hours,
        args.seed,
        tune,
    )
    .inspect_err(|err| eprintln!("silverpine_bench: {name} failed: {err}"))
    .ok()?;
    let path = args.out_dir.join(&summary.events_file);
    let body = bot.events.join("\n") + "\n";
    if let Err(err) = fs::write(&path, body) {
        eprintln!("silverpine_bench: cannot write {}: {err}", path.display());
        std::process::exit(2);
    }
    println!(
        "{} ({}): level {} (target {}), {} quests, {} deaths, {} kills, {:.2} sim-hours, end={} trace={}",
        golden.name,
        summary.class,
        summary.final_level,
        args.target_level,
        summary.quests_completed,
        summary.deaths,
        summary.kills,
        summary.sim_hours,
        summary.end_reason,
        path.display(),
    );
    let ok = if args.expect == "zone_exit" {
        summary.end_reason == "zone_exit"
    } else {
        summary.final_level >= args.target_level
    };
    if !ok {
        eprintln!(
            "silverpine_bench: {} stopped at {} ({})",
            golden.name, summary.final_level, summary.end_reason
        );
        return None;
    }
    Some(format!(
        "{{\"class\":\"{}\",\"final_level\":{},\"quests_completed\":{},\"deaths\":{},\"kills\":{},\"sim_hours\":{:.2},\"abandoned\":{:?},\"end_reason\":\"{}\",\"events_file\":\"{}\"}}",
        summary.class,
        summary.final_level,
        summary.quests_completed,
        summary.deaths,
        summary.kills,
        summary.sim_hours,
        summary.abandoned,
        summary.end_reason,
        path.display(),
    ))
}

fn main() {
    let args = parse_args(&std::env::args().collect::<Vec<_>>()).unwrap_or_else(|err| {
        eprintln!("silverpine_bench: {err}");
        std::process::exit(2);
    });
    let json = fs::read_to_string(&args.zone).unwrap_or_else(|err| {
        eprintln!(
            "silverpine_bench: cannot read {}: {err}",
            args.zone.display()
        );
        std::process::exit(2);
    });
    let zone = RawZone::parse(&json).unwrap_or_else(|err| {
        eprintln!("silverpine_bench: cannot parse zone: {}", err.0);
        std::process::exit(2);
    });
    fs::create_dir_all(&args.out_dir).unwrap_or_else(|err| {
        eprintln!(
            "silverpine_bench: cannot create {}: {err}",
            args.out_dir.display()
        );
        std::process::exit(2);
    });
    let tune = BotTuning::default();
    let mut summaries: Vec<String> = Vec::new();
    let mut failed = false;
    for name in &args.classes {
        match run_one(&zone, name, &args, &tune) {
            Some(summary_json) => summaries.push(summary_json),
            None => failed = true,
        }
    }
    let summary_path = args.out_dir.join("summary.json");
    if let Err(err) = fs::write(&summary_path, format!("[\n{}\n]\n", summaries.join(",\n"))) {
        eprintln!(
            "silverpine_bench: cannot write {}: {err}",
            summary_path.display()
        );
        std::process::exit(2);
    }
    println!("summary: {}", summary_path.display());
    if failed {
        std::process::exit(1);
    }
}
