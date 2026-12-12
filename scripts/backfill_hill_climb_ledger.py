#!/usr/bin/env python3
"""Backfill a JEF-301 hill-climb ledger from a preserved final report.

The 2026-12-12 climb ran before the ledger existed. The owner preserved
its final report; this script converts that report PLUS the leg traces
still on disk into the same JSONL ledger `hill_climb.py` now appends
live:

- report legs/verdicts/holdout/tuning -> rows under --run-id,
- `climb-*` / `heldout-*` trace dirs the report does NOT reference
  (stopped runs whose reports were overwritten) -> reconstructed rows
  under --prior-run-id, each marked `prior_run: true`.

Leg wall times are trace-file mtimes (report mtime when the trace is
gone); the run headers say so. Trace scoring reuses `score_leg` /
`check_laws` / `is_empty_camp`, so reconstructed rows match live rows.
"""

from __future__ import annotations

import argparse
import json
import sys
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from hill_climb import (  # noqa: E402
    BATTERY,
    BOT_NAME,
    HELDOUT,
    Ledger,
    check_laws,
    is_empty_camp,
    resolve_bot_class,
    score_leg,
)

REPO_ROOT = Path(__file__).resolve().parents[1]

# skill_end skill name -> reconstructed leg spec (mirrors hill_climb BATTERY/HELDOUT).
SKILL_SPECS = {
    "Combat": {"episode": "combat", "kind": "skill", "skill": "Combat"},
    "KillObjective": {"episode": "ko2", "kind": "skill", "skill": "KillObjective"},
    "DeathRecovery": {"episode": "dr", "kind": "skill", "skill": "DeathRecovery"},
    "CollectObjectiveObjects": {"episode": "q422", "kind": "quest", "quest": 422},
}
QUEST_SPECS = {
    421: {"episode": "q421", "kind": "quest", "quest": 421},
    422: {"episode": "q422", "kind": "quest", "quest": 422},
}
TRACER_SPEC = {"episode": "tracer10", "kind": "tracer"}

PRIOR_REASON = "stopped-run report overwritten; reconstructed from trace on disk"


def run_order_key(legs_spec: list[dict], leg: dict) -> tuple:
    """Sort key recovering true run order from a grouped report.

    The loop runs paired legs per episode per repeat (base then cand),
    but the report stores `base_legs + cand_legs`, grouping by arm. The
    loop structure is fixed, so (episode index, rep, arm) reconstructs
    the exact order the legs ran in — the order a live ledger records.
    """
    episodes = [spec["episode"] for spec in legs_spec]
    try:
        episode_idx = episodes.index(leg.get("episode"))
    except ValueError:
        episode_idx = len(episodes)
    arm_idx = {"base": 0, "cand": 1, "final": 1}.get(leg.get("arm"), 2)
    return (episode_idx, leg.get("rep") or 0, arm_idx)


def mtime_iso(path: str | Path) -> str | None:
    try:
        ts = Path(path).stat().st_mtime
    except OSError:
        return None
    return datetime.fromtimestamp(ts, tz=timezone.utc).isoformat(timespec="seconds")


def parse_climb_dir(name: str) -> dict | None:
    """`climb-<candidate>-<arm>-<date>-<time>` -> {candidate, arm}."""
    if not name.startswith("climb-"):
        return None
    tokens = name[len("climb-") :].split("-")
    if len(tokens) < 4 or tokens[-3] not in ("base", "cand"):
        return None
    return {"candidate": "-".join(tokens[:-3]), "arm": tokens[-3]}


def parse_heldout_dir(name: str) -> dict | None:
    """`heldout-<episode>-<arm>-<date>-<time>` -> {episode, arm}."""
    if not name.startswith("heldout-"):
        return None
    tokens = name[len("heldout-") :].split("-")
    if len(tokens) != 4 or tokens[1] not in ("base", "final"):
        return None
    return {"episode": tokens[0], "arm": tokens[1]}


def episode_from_trace(trace: list[dict]) -> dict | None:
    """Recover the leg spec from trace terminal events.

    Quest episodes win over skill names: q421 legs run KillObjective in
    quest mode, so a quest_episode marker decides before skill_end does.
    """
    for event in reversed(trace):
        if event.get("event") == "quest_episode" and event.get("quest") in QUEST_SPECS:
            return dict(QUEST_SPECS[event["quest"]])
    for event in reversed(trace):
        if event.get("event") == "skill_end" and event.get("skill") in SKILL_SPECS:
            return dict(SKILL_SPECS[event["skill"]])
    for event in reversed(trace):
        if event.get("event") == "skill_start" and event.get("skill") in SKILL_SPECS:
            return dict(SKILL_SPECS[event["skill"]])
    if any(event.get("event") == "run_end" for event in trace):
        return dict(TRACER_SPEC)
    return None


def score_prior_trace(spec: dict, trace: list[dict]) -> tuple[str, dict | None, list[str], str]:
    """Finalize a reconstructed leg exactly like the live loop does."""
    score = score_leg(spec, trace)
    laws = check_laws(spec, trace)
    if laws:
        return "law-violation", score, laws, ""
    if spec["kind"] != "tracer" and is_empty_camp(trace):
        return "blocked", score, [], "empty camp (SelfBuff-only, no start)"
    return "valid", score, [], ""


def load_trace(path: Path) -> list[dict] | None:
    try:
        rows = []
        with open(path) as handle:
            for line in handle:
                if line.strip():
                    rows.append(json.loads(line))
        return rows
    except (OSError, ValueError):
        return None


def backfill(
    report_path: Path,
    rig_runs: Path,
    out_path: Path,
    run_id: str,
    prior_run_id: str,
) -> dict:
    report = json.loads(report_path.read_text())
    report_ts = mtime_iso(report_path)
    bot_class = resolve_bot_class(BOT_NAME)
    counts = {"report_legs": 0, "verdicts": 0, "prior_legs": 0, "prior_skipped": 0}
    # One-shot conversion: start fresh, never append to a previous backfill.
    out_path.unlink(missing_ok=True)

    referenced = set()
    for entry in report.get("candidates", []):
        for leg in entry.get("legs", []):
            if leg.get("trace"):
                referenced.add(leg["trace"])
    for leg in report.get("heldout", {}).get("legs", []):
        if leg.get("trace"):
            referenced.add(leg["trace"])

    def leg_ts(trace: str) -> str | None:
        return mtime_iso(trace) or report_ts

    with Ledger(out_path) as ledger:
        candidates = [entry["candidate"] for entry in report.get("candidates", [])]
        started_mtimes = [
            ts
            for entry in report.get("candidates", [])
            for leg in entry.get("legs", [])
            if leg.get("trace") and (ts := mtime_iso(leg["trace"]))
        ]
        started = min(started_mtimes) if started_mtimes else None
        ledger.append_run(
            run_id,
            report.get("baseline", {}),
            BATTERY,
            HELDOUT,
            candidates,
            bot=BOT_NAME,
            bot_class=bot_class,
            note="backfilled from preserved final report; leg times are trace mtimes (report mtime fallback)",
            started_at=started or report_ts,
        )
        for entry in report.get("candidates", []):
            candidate = entry["candidate"]
            legs = sorted(entry.get("legs", []), key=lambda leg: run_order_key(BATTERY, leg))
            for leg in legs:
                ledger.append_leg(
                    run_id,
                    "battery",
                    candidate["name"],
                    candidate["key"],
                    candidate["value"],
                    leg.get("arm", ""),
                    leg.get("rep"),
                    leg.get("attempt"),
                    leg["episode"],
                    leg["kind"],
                    BOT_NAME,
                    bot_class,
                    leg.get("status", "unknown"),
                    leg.get("score"),
                    leg.get("laws", []),
                    leg.get("trace", ""),
                    exit_code=leg.get("exit"),
                    reason=leg.get("reason", ""),
                    wall_ts=leg_ts(leg.get("trace", "")),
                )
                counts["report_legs"] += 1
            ledger.append_verdict(
                run_id,
                candidate["name"],
                candidate["key"],
                candidate["value"],
                entry["verdict"],
                entry["reason"],
                entry.get("table", {}),
                entry.get("quarantined", []),
                wall_ts=report_ts,
            )
            counts["verdicts"] += 1
        held = report.get("heldout")
        if held:
            held_legs = sorted(held.get("legs", []), key=lambda leg: run_order_key(HELDOUT, leg))
            for leg in held_legs:
                ledger.append_leg(
                    run_id,
                    "heldout",
                    None,
                    None,
                    None,
                    leg.get("arm", ""),
                    leg.get("rep"),
                    leg.get("attempt"),
                    leg["episode"],
                    leg["kind"],
                    BOT_NAME,
                    bot_class,
                    leg.get("status", "unknown"),
                    leg.get("score"),
                    leg.get("laws", []),
                    leg.get("trace", ""),
                    exit_code=leg.get("exit"),
                    reason=leg.get("reason", ""),
                    wall_ts=leg_ts(leg.get("trace", "")),
                )
                counts["report_legs"] += 1
            ledger.append_holdout(run_id, held["verdict"], held.get("table", {}), wall_ts=report_ts)
        ledger.append_tuning(
            run_id, report.get("final_tuning", {}), report.get("defect_stop") is not None, wall_ts=report_ts
        )

        by_name = {c["name"]: c for c in candidates}
        prior_dirs = sorted(
            [
                d
                for d in rig_runs.iterdir()
                if d.is_dir() and (d.name.startswith("climb-") or d.name.startswith("heldout-"))
            ]
        )
        header_written = False
        for rundir in prior_dirs:
            trace_path = rundir / "bench-trace.jsonl"
            if not trace_path.exists() or str(trace_path.resolve()) in referenced or str(trace_path) in referenced:
                counts["prior_skipped"] += 1
                continue
            parsed = parse_climb_dir(rundir.name)
            phase = "battery"
            if parsed is None:
                held_parsed = parse_heldout_dir(rundir.name)
                if held_parsed is None:
                    counts["prior_skipped"] += 1
                    continue
                parsed = {"candidate": None, "arm": held_parsed["arm"]}
                phase = "heldout"
            trace = load_trace(trace_path)
            if trace is None:
                status, score, laws, reason = "unparsable", None, [], "trace file unreadable"
                spec = {"episode": "unknown", "kind": "unknown"}
            else:
                spec = episode_from_trace(trace)
                if spec is None:
                    status, score, laws, reason = "unparsable", None, [], "no terminal event; episode unknown"
                    spec = {"episode": "unknown", "kind": "unknown"}
                else:
                    status, score, laws, reason = score_prior_trace(spec, trace)
            candidate = by_name.get(parsed["candidate"], {})
            if not header_written:
                ledger.append_run(
                    prior_run_id,
                    {},
                    BATTERY,
                    HELDOUT,
                    candidates,
                    bot=BOT_NAME,
                    bot_class=bot_class,
                    note="stopped runs: reports overwritten, rows reconstructed from traces on disk",
                )
                header_written = True
            ledger.append_leg(
                prior_run_id,
                phase,
                parsed["candidate"],
                candidate.get("key"),
                candidate.get("value"),
                parsed["arm"],
                None,
                None,
                spec["episode"],
                spec["kind"],
                BOT_NAME,
                bot_class,
                status,
                score,
                laws,
                str(trace_path),
                reason=f"{PRIOR_REASON}; {reason}" if reason else PRIOR_REASON,
                prior_run=True,
                wall_ts=mtime_iso(trace_path),
            )
            counts["prior_legs"] += 1
    return counts


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--report", required=True)
    parser.add_argument("--rig-runs", default=str(REPO_ROOT / ".rig-runs"))
    parser.add_argument("--out", required=True)
    parser.add_argument("--run-id", default="run-final")
    parser.add_argument("--prior-run-id", default="prior-runs")
    args = parser.parse_args(argv)
    counts = backfill(Path(args.report), Path(args.rig_runs), Path(args.out), args.run_id, args.prior_run_id)
    print(json.dumps(counts))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
