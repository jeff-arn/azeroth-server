"""Unit tests for the hill-climb ledger backfill (synthetic report + traces)."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from backfill_hill_climb_ledger import (  # noqa: E402
    backfill,
    episode_from_trace,
    parse_climb_dir,
    parse_heldout_dir,
    run_order_key,
)
from hill_climb import BATTERY, read_ledger  # noqa: E402


def ev(t, event, **kw):
    base = {"t": t, "run_id": "r1", "bot": "Brannock", "event": event, "level": 11}
    base.update(kw)
    return base


def combat_trace():
    return [
        ev(0.0, "run_start", start_level=11, target_kills=0, tunables={}),
        ev(0.5, "skill_start", skill="Combat"),
        ev(8.5, "skill_end", skill="Combat", outcome="success", reason=None, elapsed_s=8.0),
    ]


def write_trace(path):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(json.dumps(row) for row in combat_trace()) + "\n")
    return str(path)


def test_parse_dir_names():
    assert parse_climb_dir("climb-C1-engage-min-health-base-20261212-084922") == {
        "candidate": "C1-engage-min-health",
        "arm": "base",
    }
    assert parse_climb_dir("climb-C2-recover-eat-below-cand-20261212-144349")["arm"] == "cand"
    assert parse_climb_dir("tracer-20261212-114826") is None
    assert parse_heldout_dir("heldout-q421-base-20261212-152625") == {"episode": "q421", "arm": "base"}
    assert parse_heldout_dir("heldout-dr-final-20261212-152625")["arm"] == "final"
    assert parse_heldout_dir("climb-C1-x-base-20261212-1") is None


def test_episode_from_trace_prefers_quest_marker():
    assert episode_from_trace(combat_trace())["episode"] == "combat"
    quest_mode = combat_trace() + [
        ev(9.0, "quest_episode", quest=421, outcome="failed", elapsed_s=9.0, deaths=0, kills=0)
    ]
    assert episode_from_trace(quest_mode) == {"episode": "q421", "kind": "quest", "quest": 421}
    assert episode_from_trace([ev(0.0, "run_start")]) is None


def test_backfill_report_plus_prior_traces(tmp_path):
    rig_runs = tmp_path / "rig-runs"
    live_trace = write_trace(tmp_path / "live.jsonl")
    prior_trace = rig_runs / "climb-C1-cand-20261212-000000" / "bench-trace.jsonl"
    write_trace(prior_trace)
    (rig_runs / "climb-C1-base-20261212-000001").mkdir(parents=True)  # no trace -> skipped
    report = {
        "candidates": [
            {
                "verdict": "REJECT",
                "reason": "loses",
                "table": {},
                "quarantined": [],
                "candidate": {"name": "C1", "key": "K", "value": "V", "scope": "global"},
                "legs": [
                    {
                        "episode": "combat",
                        "kind": "skill",
                        "attempt": 1,
                        "exit": 0,
                        "trace": live_trace,
                        "status": "valid",
                        "score": {"complete": True, "kills": 0, "deaths": 0, "xp": 0, "elapsed": 8.0, "reward": 999.0},
                        "laws": [],
                        "arm": "base",
                        "rep": 1,
                    },
                    {
                        "episode": "combat",
                        "kind": "skill",
                        "attempt": 2,
                        "exit": 1,
                        "trace": "",
                        "status": "driver-fail",
                        "arm": "cand",
                        "rep": 1,
                    },
                ],
            }
        ],
        "defect_stop": None,
        "baseline": {},
        "final_tuning": {},
        "heldout": {"table": {}, "verdict": "HELDOUT-OK", "legs": []},
    }
    report_path = tmp_path / "report.json"
    report_path.write_text(json.dumps(report))
    out = tmp_path / "ledger.jsonl"

    counts = backfill(report_path, rig_runs, out, "run-final", "prior-runs")
    assert counts == {"report_legs": 2, "verdicts": 1, "prior_legs": 1, "prior_skipped": 1}

    grouped = read_ledger(out)
    assert grouped["errors"] == []
    assert [r["run_id"] for r in grouped["runs"]] == ["run-final", "prior-runs"]
    assert grouped["runs"][1]["note"].startswith("stopped runs")
    legs = grouped["legs"]
    assert [leg["run_id"] for leg in legs] == ["run-final", "run-final", "prior-runs"]
    assert legs[0]["score"]["reward"] == 999.0 and legs[1]["score"] is None
    prior = legs[2]
    assert prior["prior_run"] is True
    assert (prior["episode"], prior["arm"], prior["status"]) == ("combat", "cand", "valid")
    assert prior["rep"] is None and prior["attempt"] is None
    assert prior["reason"].startswith("stopped-run report overwritten")
    assert prior["trace"] == str(prior_trace)
    assert grouped["verdicts"][0]["candidate"] == "C1"
    assert grouped["holdouts"][0]["verdict"] == "HELDOUT-OK"
    assert grouped["tunings"][0]["defect_stop"] is False


def test_backfill_emits_run_order_not_report_grouping(tmp_path):
    # The report groups base_legs + cand_legs; the ledger must recover the
    # paired run order (base then cand per episode per repeat) so the
    # per-leg table shows base/cand adjacency.
    def leg(episode, arm, rep):
        return {
            "episode": episode,
            "kind": "skill",
            "attempt": 1,
            "exit": 0,
            "trace": "",
            "status": "valid",
            "arm": arm,
            "rep": rep,
        }

    grouped = [
        leg("combat", "base", 1),
        leg("combat", "base", 2),
        leg("combat", "cand", 1),
        leg("combat", "cand", 2),
    ]
    ordered = sorted(grouped, key=lambda g: run_order_key(BATTERY, g))
    assert [(g["arm"], g["rep"]) for g in ordered] == [
        ("base", 1),
        ("cand", 1),
        ("base", 2),
        ("cand", 2),
    ]
    report = {
        "candidates": [
            {
                "verdict": "REJECT",
                "reason": "x",
                "table": {},
                "quarantined": [],
                "candidate": {"name": "C1", "key": "K", "value": "V", "scope": "global"},
                "legs": grouped,
            }
        ],
        "defect_stop": None,
        "baseline": {},
        "final_tuning": {},
    }
    report_path = tmp_path / "report.json"
    report_path.write_text(json.dumps(report))
    (tmp_path / "rig-runs").mkdir()
    out = tmp_path / "ledger.jsonl"
    backfill(report_path, tmp_path / "rig-runs", out, "run-final", "prior-runs")
    legs = read_ledger(out)["legs"]
    assert [(g["arm"], g["rep"]) for g in legs] == [
        ("base", 1),
        ("cand", 1),
        ("base", 2),
        ("cand", 2),
    ]


def test_backfill_skips_referenced_traces(tmp_path):
    rig_runs = tmp_path / "rig-runs"
    trace = write_trace(rig_runs / "climb-C1-base-20261212-000000" / "bench-trace.jsonl")
    report = {
        "candidates": [],
        "defect_stop": None,
        "baseline": {},
        "final_tuning": {},
        "heldout": {
            "table": {},
            "verdict": "HELDOUT-OK",
            "legs": [
                {
                    "episode": "combat",
                    "kind": "skill",
                    "attempt": 1,
                    "exit": 0,
                    "trace": trace,
                    "status": "valid",
                    "arm": "base",
                    "rep": 1,
                }
            ],
        },
    }
    report_path = tmp_path / "report.json"
    report_path.write_text(json.dumps(report))
    out = tmp_path / "ledger.jsonl"
    counts = backfill(report_path, rig_runs, out, "run-final", "prior-runs")
    assert counts["prior_legs"] == 0
    # No prior legs -> no second run header.
    assert [r["run_id"] for r in read_ledger(out)["runs"]] == ["run-final"]
