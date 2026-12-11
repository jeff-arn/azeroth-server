//! Bench decision-trace events in the `scripts/bot_sim.py` JSONL shape.
//!
//! The leveling-bench tracer (one golden kills N mobs headless) emits one
//! JSON object per line with the same envelope `bot_sim.py` uses — `t`
//! (run-relative seconds, 1 decimal), `bot`, `event`, `level` — plus the
//! event's own fields. Native `bot_sim` event names are reused where the
//! meaning matches (`run_start`, `plan`, `travel`, `recover`, `death`,
//! `run_stalled`, `run_end`); combat on the real server needs two
//! additive events `bot_sim` never emits (`engage` for target
//! acquisition, `kill` for kill credit), because the reference sim only
//! counts kills in `run_end` while the bench must observe each one.
//!
//! Pure string builders: the world actor supplies the clock, the file,
//! and the names. Unit tests below pin the exact shapes.

use std::fmt::Write as _;

use crate::behavior::{Attempt, ScoredCandidate};
use crate::skill::SkillDone;

/// Minimal JSON string escaper for trace fields (bot/mob names are
/// `[A-Za-z']` in practice; control characters and quotes still escape).
#[must_use]
pub fn esc(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn head(t: f64, run_id: &str, bot: &str, event: &str, level: u32) -> String {
    format!(
        "{{\"t\":{t:.1},\"run_id\":\"{}\",\"bot\":\"{}\",\"event\":\"{event}\",\"level\":{level}",
        esc(run_id),
        esc(bot)
    )
}

/// `run_start`: the traced bot entered the world. `tunables_json` is the
/// active `BotTuning` object, so the run's parameter set travels with the
/// trace (per-run summary requirement from the design's Metrics section).
#[must_use]
pub fn run_start(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    start_level: u32,
    target_kills: u32,
    tunables_json: &str,
) -> String {
    format!(
        "{},\"start_level\":{start_level},\"target_kills\":{target_kills},\"tunables\":{tunables_json}}}",
        head(t, run_id, bot, "run_start", level)
    )
}

/// `plan`: scored behaviour candidates this tick plus the winner, mirroring
/// the reference `plan` event (`chosen`, `held`, `score`, `candidates`).
/// `held` is true when the tick continues an existing fight; `score` is
/// the winner's role-weighted score, or 0 when nothing scored. `attempts`
/// records every fallthrough try (`[name, score, ok]`), so a regression
/// trace shows which behaviour was tried and failed, not just what won.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn plan(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    chosen: Option<&str>,
    held: bool,
    score: f32,
    candidates: &[ScoredCandidate],
    attempts: &[Attempt],
) -> String {
    let mut line = format!(
        "{},\"chosen\":{},\"held\":{held},\"score\":{score:.1},\"candidates\":[",
        head(t, run_id, bot, "plan", level),
        chosen.map_or_else(|| "null".to_owned(), |name| format!("\"{}\"", esc(name))),
    );
    for (index, candidate) in candidates.iter().enumerate() {
        if index > 0 {
            line.push(',');
        }
        let _ = write!(line, "[\"{}\",{:.1}]", esc(candidate.name), candidate.score);
    }
    line.push_str("],\"attempts\":[");
    for (index, attempt) in attempts.iter().enumerate() {
        if index > 0 {
            line.push(',');
        }
        let _ = write!(
            line,
            "[\"{}\",{:.1},{}]",
            esc(attempt.name),
            attempt.score,
            attempt.ok
        );
    }
    line.push_str("]}");
    line
}

/// `engage`: the bot started an attack (the Engage skill invocation).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn engage(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    target_raw: u64,
    target_name: &str,
) -> String {
    format!(
        "{},\"target\":{target_raw},\"target_name\":\"{}\"}}",
        head(t, run_id, bot, "engage", level),
        esc(target_name)
    )
}

/// `travel`: the bot moved for a reason (the Travel skill invocation).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn travel(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    why: &str,
    seconds: f32,
    to_x: f32,
    to_y: f32,
) -> String {
    format!(
        "{},\"why\":\"{}\",\"seconds\":{seconds:.1},\"to\":[{to_x:.1},{to_y:.1}]}}",
        head(t, run_id, bot, "travel", level),
        esc(why)
    )
}

/// `recover`: the bot regenerated back to full health out of combat.
#[must_use]
pub fn recover(t: f64, run_id: &str, bot: &str, level: u32, why: &str, seconds: f32) -> String {
    format!(
        "{},\"why\":\"{}\",\"seconds\":{seconds:.1}}}",
        head(t, run_id, bot, "recover", level),
        esc(why)
    )
}

/// `kill`: kill credit for the traced bot (tracer additive event).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn kill(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    victim_raw: u64,
    victim_name: &str,
    kills_total: u32,
) -> String {
    format!(
        "{},\"victim\":{victim_raw},\"victim_name\":\"{}\",\"kills_total\":{kills_total}}}",
        head(t, run_id, bot, "kill", level),
        esc(victim_name)
    )
}

/// `death`: the traced bot died. `mob_level` carries the killer's creature
/// level like the reference event; `killer_name` is additive context.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn death(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    mob_level: Option<u32>,
    killer_raw: u64,
    killer_name: &str,
) -> String {
    format!(
        "{},\"mob_level\":{},\"killer\":{killer_raw},\"killer_name\":\"{}\"}}",
        head(t, run_id, bot, "death", level),
        mob_level.map_or_else(|| "null".to_owned(), |level| level.to_string()),
        esc(killer_name)
    )
}

/// `run_stalled`: the run cannot continue (reference early-termination
/// event). The tracer emits it when the traced bot dies.
#[must_use]
pub fn run_stalled(t: f64, run_id: &str, bot: &str, level: u32, reason: &str) -> String {
    format!(
        "{},\"reason\":\"{}\"}}",
        head(t, run_id, bot, "run_stalled", level),
        esc(reason)
    )
}

/// `plan` for a quest trip (JEF-98 trip-planner emission point): mirrors
/// the reference `plan` event in `scripts/bot_sim.py` (`chosen`, `held`,
/// `score`, `candidates`), with quest ids in place of behaviour names.
/// `chosen` is the batch seed, `held` whether it was already held,
/// `candidates` the top-scored quest ids. Grind, exit, and stall trips
/// carry no quest scores; the driver logs those through the existing
/// `run_stalled` / `travel` vocabulary with the [`TripPlan`](crate::planner::TripPlan)
/// debug shape.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "mirrors the reference plan event's eight fields"
)]
pub fn quest_plan(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    chosen: Option<u32>,
    held: bool,
    score: f32,
    candidates: &[(u32, f32)],
) -> String {
    let mut line = format!(
        "{},\"chosen\":{},\"held\":{held},\"score\":{score:.1},\"candidates\":[",
        head(t, run_id, bot, "plan", level),
        chosen.map_or_else(|| "null".to_owned(), |id| id.to_string()),
    );
    for (index, (quest_id, quest_score)) in candidates.iter().enumerate() {
        if index > 0 {
            line.push(',');
        }
        let _ = write!(line, "[{quest_id},{quest_score:.1}]");
    }
    line.push_str("]}");
    line
}

/// `quest_deferred`: a quest left the log for the blacklist cooldown after
/// repeated failures (JEF-99 fail-N defer). Mirrors the reference
/// `quest_abandoned` fields (`quest`, `reason`); the event name tells the
/// bench the quest is retryable after the cooldown, not given up on.
#[must_use]
pub fn quest_deferred(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    quest: u32,
    reason: &str,
) -> String {
    format!(
        "{},\"quest\":{quest},\"reason\":\"{}\"}}",
        head(t, run_id, bot, "quest_deferred", level),
        esc(reason)
    )
}

/// `quest_abandoned`: a quest was given up on for this pass (JEF-99 fail-N
/// abandon, oracle `stuck` / deaths-threshold abandon). Same fields as
/// `quest_deferred`; the driver treats the terminal name as the
/// do-not-re-accept signal for this zone pass.
#[must_use]
pub fn quest_abandoned(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    quest: u32,
    reason: &str,
) -> String {
    format!(
        "{},\"quest\":{quest},\"reason\":\"{}\"}}",
        head(t, run_id, bot, "quest_abandoned", level),
        esc(reason)
    )
}

/// `skill_start`: the planner invoked a skill (JEF-93 contract emission
/// point). `timeout_s` records the absolute-deadline budget so a later
/// `skill_end` with `reason: "timeout"` is attributable.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn skill_start(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    skill: &str,
    timeout_s: f32,
) -> String {
    format!(
        "{},\"skill\":\"{}\",\"timeout_s\":{timeout_s:.1}}}",
        head(t, run_id, bot, "skill_start", level),
        esc(skill)
    )
}

/// `skill_end`: terminal record of one skill invocation (JEF-93 contract
/// emission point). `outcome` is `success` / `failed` / `interrupted`,
/// `reason` the named failure (or `"interrupted"`, or null on success),
/// `by` the preempting skill on interrupt (else null).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn skill_end(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    skill: &str,
    done: SkillDone,
) -> String {
    let reason = done
        .outcome
        .reason()
        .map_or_else(|| "null".to_owned(), |reason| format!("\"{reason}\""));
    let by = done
        .by
        .map_or_else(|| "null".to_owned(), |by| format!("\"{}\"", esc(by)));
    format!(
        "{},\"skill\":\"{}\",\"outcome\":\"{}\",\"reason\":{reason},\"elapsed_s\":{:.1},\"by\":{by}}}",
        head(t, run_id, bot, "skill_end", level),
        esc(skill),
        done.outcome.name(),
        done.elapsed_s,
    )
}

/// `run_end`: terminal summary mirroring the reference fields.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn run_end(
    t: f64,
    run_id: &str,
    bot: &str,
    level: u32,
    deaths: u32,
    kills: u32,
    reason: &str,
) -> String {
    format!(
        "{},\"deaths\":{deaths},\"kills\":{kills},\"sim_hours\":{:.2},\"reason\":\"{}\"}}",
        head(t, run_id, bot, "run_end", level),
        t / 3600.0,
        esc(reason)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esc_handles_quotes_and_controls() {
        assert_eq!(esc("Say \"hi\"\n"), "Say \\\"hi\\\"\\n");
        assert_eq!(esc("plain"), "plain");
    }

    #[test]
    fn plan_shape_matches_reference_contract() {
        let candidates = [
            ScoredCandidate {
                name: "ExecuteTarget",
                score: 88.0,
            },
            ScoredCandidate {
                name: "DirectDamage",
                score: 12.5,
            },
        ];
        let attempts = [
            Attempt {
                name: "ExecuteTarget",
                score: 88.0,
                ok: false,
            },
            Attempt {
                name: "DirectDamage",
                score: 12.5,
                ok: true,
            },
        ];
        let line = plan(
            12.34,
            "Brannock-1",
            "Brannock",
            11,
            Some("DirectDamage"),
            true,
            12.5,
            &candidates,
            &attempts,
        );
        assert_eq!(
            line,
            "{\"t\":12.3,\"run_id\":\"Brannock-1\",\"bot\":\"Brannock\",\"event\":\"plan\",\"level\":11,\
             \"chosen\":\"DirectDamage\",\"held\":true,\"score\":12.5,\
             \"candidates\":[[\"ExecuteTarget\",88.0],[\"DirectDamage\",12.5]],\
             \"attempts\":[[\"ExecuteTarget\",88.0,false],[\"DirectDamage\",12.5,true]]}"
        );
    }

    #[test]
    fn plan_shape_empty_candidates() {
        let line = plan(
            1.0,
            "Brannock-1",
            "Brannock",
            11,
            None,
            false,
            0.0,
            &[],
            &[],
        );
        assert_eq!(
            line,
            "{\"t\":1.0,\"run_id\":\"Brannock-1\",\"bot\":\"Brannock\",\"event\":\"plan\",\"level\":11,\
             \"chosen\":null,\"held\":false,\"score\":0.0,\"candidates\":[],\"attempts\":[]}"
        );
    }

    #[test]
    fn quest_plan_shape_matches_reference_contract() {
        let line = quest_plan(
            12.34,
            "Brannock-1",
            "Brannock",
            11,
            Some(42),
            false,
            485.2,
            &[(42, 485.2), (43, 120.5)],
        );
        assert_eq!(
            line,
            "{\"t\":12.3,\"run_id\":\"Brannock-1\",\"bot\":\"Brannock\",\"event\":\"plan\",\"level\":11,\
             \"chosen\":42,\"held\":false,\"score\":485.2,\
             \"candidates\":[[42,485.2],[43,120.5]]}"
        );
        let empty = quest_plan(1.0, "Brannock-1", "Brannock", 11, None, false, 0.0, &[]);
        assert!(empty.contains("\"chosen\":null"), "{empty}");
    }

    #[test]
    fn quest_defer_and_abandon_shapes() {
        assert_eq!(
            quest_deferred(824.5, "run-1", "Brannock", 14, 42, "failures deferred"),
            "{\"t\":824.5,\"run_id\":\"run-1\",\"bot\":\"Brannock\",\"event\":\"quest_deferred\",\"level\":14,\
             \"quest\":42,\"reason\":\"failures deferred\"}"
        );
        assert_eq!(
            quest_abandoned(900.0, "run-1", "Brannock", 14, 42, "stuck"),
            "{\"t\":900.0,\"run_id\":\"run-1\",\"bot\":\"Brannock\",\"event\":\"quest_abandoned\",\"level\":14,\
             \"quest\":42,\"reason\":\"stuck\"}"
        );
    }

    #[test]
    fn skill_start_and_end_shapes() {
        use crate::skill::{SkillDone, SkillFailure, SkillOutcome};
        assert_eq!(
            skill_start(0.0, "run-1", "Brannock", 11, "Travel", 30.0),
            "{\"t\":0.0,\"run_id\":\"run-1\",\"bot\":\"Brannock\",\"event\":\"skill_start\",\"level\":11,\
             \"skill\":\"Travel\",\"timeout_s\":30.0}"
        );
        let done = SkillDone {
            skill: "Travel",
            outcome: SkillOutcome::Interrupted { by: "Combat" },
            elapsed_s: 4.5,
            by: Some("Combat"),
        };
        assert_eq!(
            skill_end(4.5, "run-1", "Brannock", 11, "Travel", done),
            "{\"t\":4.5,\"run_id\":\"run-1\",\"bot\":\"Brannock\",\"event\":\"skill_end\",\"level\":11,\
             \"skill\":\"Travel\",\"outcome\":\"interrupted\",\"reason\":\"interrupted\",\
             \"elapsed_s\":4.5,\"by\":\"Combat\"}"
        );
        let failed = SkillDone {
            skill: "Travel",
            outcome: SkillOutcome::Failed(SkillFailure::Timeout),
            elapsed_s: 30.0,
            by: None,
        };
        assert_eq!(
            skill_end(30.0, "run-1", "Brannock", 11, "Travel", failed),
            "{\"t\":30.0,\"run_id\":\"run-1\",\"bot\":\"Brannock\",\"event\":\"skill_end\",\"level\":11,\
             \"skill\":\"Travel\",\"outcome\":\"failed\",\"reason\":\"timeout\",\
             \"elapsed_s\":30.0,\"by\":null}"
        );
    }

    #[test]
    fn run_start_and_end_shapes() {
        assert_eq!(
            run_start(
                0.0,
                "Brannock-1",
                "Brannock",
                11,
                11,
                10,
                "{\"direct_score\":45}"
            ),
            "{\"t\":0.0,\"run_id\":\"Brannock-1\",\"bot\":\"Brannock\",\"event\":\"run_start\",\"level\":11,\
             \"start_level\":11,\"target_kills\":10,\"tunables\":{\"direct_score\":45}}"
        );
        assert_eq!(
            run_end(372.0, "Brannock-1", "Brannock", 11, 0, 10, "target_reached"),
            "{\"t\":372.0,\"run_id\":\"Brannock-1\",\"bot\":\"Brannock\",\"event\":\"run_end\",\"level\":11,\
             \"deaths\":0,\"kills\":10,\"sim_hours\":0.10,\"reason\":\"target_reached\"}"
        );
    }

    #[test]
    fn kill_death_stalled_shapes() {
        assert_eq!(
            kill(10.0, "Brannock-1", "Brannock", 11, 1234, "Rotting Dead", 3),
            "{\"t\":10.0,\"run_id\":\"Brannock-1\",\"bot\":\"Brannock\",\"event\":\"kill\",\"level\":11,\
             \"victim\":1234,\"victim_name\":\"Rotting Dead\",\"kills_total\":3}"
        );
        assert_eq!(
            death(
                20.0,
                "Brannock-1",
                "Brannock",
                11,
                Some(6),
                5678,
                "Rotting Dead"
            ),
            "{\"t\":20.0,\"run_id\":\"Brannock-1\",\"bot\":\"Brannock\",\"event\":\"death\",\"level\":11,\
             \"mob_level\":6,\"killer\":5678,\"killer_name\":\"Rotting Dead\"}"
        );
        assert_eq!(
            run_stalled(20.5, "Brannock-1", "Brannock", 11, "bot died with 3 kills"),
            "{\"t\":20.5,\"run_id\":\"Brannock-1\",\"bot\":\"Brannock\",\"event\":\"run_stalled\",\"level\":11,\
             \"reason\":\"bot died with 3 kills\"}"
        );
    }
}
