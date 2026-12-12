#!/usr/bin/env python3
"""Leveling-bench tracer driver: one golden kills N mobs, headless, with bots on.

See docs/BOT_LEVELING_DESIGN.md (bench infrastructure, decision 16: the
reference slice). This proves the bench loop end to end against the real
server on the nautilus rig stack:

  1. Generate a tracer ``mangosd.conf`` from the bench template pointing at
     a ``*_bench`` characters DB with ``RandomBot`` enabled and the
     ``BenchTrace.*`` keys set for one golden.
  2. Boot the rig stack headless (``server.start`` — no client container).
  3. Wait for the ``run_end`` (or ``run_stalled``) line in the trace JSONL.
  4. Validate every event against the ``bot_sim.py`` contract shapes.

Bench isolation: the fixture ``characters`` DB is never touched — only the
bench DB named by ``--bench-db``. No push, no deploy.

Usage (from the repository root):
  python3 scripts/bot_bench_tracer.py --bench-db characters_bench --bot Brannock

Prints TRACER-PASS on success (exit 0), TRACER-FAIL otherwise (exit 1),
TRACER-ERROR on setup failures (exit 2). The trace JSONL and server logs
stay in the printed run directory.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
import time
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "vmangos-rs" / "scripts" / "client_rig"))

REQUIRED_ENVELOPE = ("t", "run_id", "bot", "event", "level")

# bot_sim.py contract: required extra keys per native event type.
# `kill` is the tracer's additive combat event (the reference sim only
# counts kills in run_end); `death` carries the reference's mob_level.
# JEF-101 additions: every event carries a run_id; run_start records the
# active tunable set; plan records every fallthrough attempt.
# JEF-85 addition: `pet_attack` records a bench-driver pet order onto a
# target (hunter legs only; the tracer's own runs never emit it).
REQUIRED_FIELDS: dict[str, tuple[str, ...]] = {
    "run_start": ("start_level", "target_kills", "tunables"),
    "plan": ("chosen", "held", "score", "candidates", "attempts"),
    "pet_attack": ("target", "target_name"),
    "engage": ("target", "target_name"),
    "travel": ("why", "seconds", "to"),
    "recover": ("why", "seconds"),
    "kill": ("victim", "victim_name", "kills_total"),
    "death": ("mob_level",),
    "run_stalled": ("reason",),
    "run_end": ("deaths", "kills", "sim_hours", "reason"),
}


def parse_tuning(raw: str) -> dict[str, str]:
    """Parse ``KEY=VAL,...`` tuning overrides (KEY without the BotTuning prefix)."""
    out: dict[str, str] = {}
    for chunk in raw.split(","):
        chunk = chunk.strip()
        if not chunk:
            continue
        key, sep, value = chunk.partition("=")
        if not sep or not key.strip() or not value.strip():
            raise ValueError(f"bad --tuning chunk: {chunk!r} (want KEY=VAL)")
        out[key.strip()] = value.strip()
    return out


def build_tracer_conf(
    template_text: str,
    bench_db: str,
    trace_bot: str,
    kill_target: int,
    tuning: dict[str, str] | None = None,
) -> str:
    """Return a tracer mangosd.conf derived from the bench template text."""
    lines: list[str] = []
    seen: set[str] = set()

    def set_or_append(key: str, value: str) -> None:
        for index, line in enumerate(lines):
            stripped = line.strip()
            if stripped.startswith(f"{key} ") or stripped.startswith(f"{key}="):
                lines[index] = f"{key} = {value}"
                seen.add(key)
                return
        lines.append(f"{key} = {value}")
        seen.add(key)

    for raw in template_text.splitlines():
        stripped = raw.strip()
        if stripped.startswith("CharacterDatabase.Info"):
            host, port, user, password, _db = parse_db_info(stripped.split("=", 1)[1].strip())
            raw = f'CharacterDatabase.Info = "{host};{port};{user};{password};{bench_db}"'
        elif stripped.startswith("RandomBot.Enable"):
            raw = "RandomBot.Enable = 1"
        elif stripped.startswith("RandomBot.MinBots"):
            raw = "RandomBot.MinBots = 1"
        elif stripped.startswith("RandomBot.MaxBots"):
            raw = "RandomBot.MaxBots = 1"
        lines.append(raw)
    set_or_append("BenchTrace.Enable", "1")
    set_or_append("BenchTrace.Bot", f'"{trace_bot}"')
    set_or_append("BenchTrace.Path", '"bench-trace.jsonl"')
    set_or_append("BenchTrace.KillTarget", str(kill_target))
    for key, value in (tuning or {}).items():
        set_or_append(f"BotTuning.{key}", value)
    return "\n".join(lines) + "\n"


def parse_db_info(value: str) -> tuple[str, str, str, str, str]:
    parts = value.strip().strip('"').split(";")
    if len(parts) != 5:
        raise ValueError(f"unexpected Database.Info shape: {value!r}")
    return parts[0], parts[1], parts[2], parts[3], parts[4]


def validate_trace(events: list[dict]) -> list[str]:
    """Check decoded trace events against the bot_sim contract. Returns errors."""
    errors: list[str] = []
    if not events:
        return ["empty trace: no events"]
    for index, event in enumerate(events):
        where = f"event {index}"
        if not isinstance(event, dict):
            errors.append(f"{where}: not an object")
            continue
        for key in REQUIRED_ENVELOPE:
            if key not in event:
                errors.append(f"{where}: missing envelope key {key!r}")
        name = event.get("event")
        required = REQUIRED_FIELDS.get(name, ()) if isinstance(name, str) else ()
        if not isinstance(name, str) or name not in REQUIRED_FIELDS:
            errors.append(f"{where}: unknown event {name!r}")
            continue
        for key in required:
            if key not in event:
                errors.append(f"{where} ({name}): missing key {key!r}")
        if name == "plan":
            candidates = event.get("candidates")
            if not isinstance(candidates, list) or not all(
                isinstance(pair, list)
                and len(pair) == 2
                and isinstance(pair[0], str)
                and isinstance(pair[1], (int, float))
                for pair in candidates
            ):
                errors.append(f"{where} (plan): candidates must be [name, score] pairs")
            attempts = event.get("attempts")
            if not isinstance(attempts, list) or not all(
                isinstance(item, list)
                and len(item) == 3
                and isinstance(item[0], str)
                and isinstance(item[1], (int, float))
                and isinstance(item[2], bool)
                for item in attempts
            ):
                errors.append(f"{where} (plan): attempts must be [name, score, ok] triples")
        if name == "run_start":
            tunables = event.get("tunables")
            if not isinstance(tunables, dict):
                errors.append(f"{where} (run_start): tunables must be an object")
        if name == "kill":
            kills_total = event.get("kills_total")
            if not isinstance(kills_total, int) or kills_total < 1:
                errors.append(f"{where} (kill): kills_total must be a positive int")
    kinds = [event.get("event") for event in events if isinstance(event, dict)]
    if "run_start" not in kinds:
        errors.append("missing run_start")
    if "run_end" not in kinds and "run_stalled" not in kinds:
        errors.append("missing terminal event (run_end or run_stalled)")
    return errors


def read_new_events(path: Path, offset: int) -> tuple[list[dict], int]:
    """Decode JSONL rows appended since offset. Returns (events, new offset)."""
    if not path.exists():
        return [], offset
    text = path.read_text()
    rows = text.splitlines()
    events: list[dict] = []
    for row in rows[offset:]:
        row = row.strip()
        if row:
            events.append(json.loads(row))
    return events, len(rows)


def wait_for_terminal(trace_path: Path, timeout_s: float, poll_s: float = 5.0) -> tuple[list[dict], str]:
    """Poll the trace until run_end/run_stalled or the timeout. Returns all events + status."""
    deadline = time.time() + timeout_s
    seen: list[dict] = []
    offset = 0
    last_kills = 0
    while time.time() < deadline:
        new_events, offset = read_new_events(trace_path, offset)
        for event in new_events:
            seen.append(event)
            if event.get("event") == "kill":
                last_kills = event.get("kills_total", last_kills)
                print(f"[tracer] kill {last_kills} at t={event.get('t')}", flush=True)
            if event.get("event") in ("run_end", "run_stalled"):
                return seen, str(event.get("event"))
        time.sleep(poll_s)
    return seen, "timeout"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bench-db", default="characters_bench")
    parser.add_argument("--bot", default="Brannock")
    parser.add_argument("--kills", type=int, default=10)
    parser.add_argument(
        "--tuning",
        default="",
        help="BotTuning overrides KEY=VAL,... e.g. EngageMinHealth=0.55; "
        "bench-only, absent keys keep compiled defaults.",
    )
    parser.add_argument("--timeout-min", type=float, default=50.0)
    parser.add_argument(
        "--template",
        type=Path,
        default=Path.home() / "azeroth-dev-fixtures" / "boot-test" / "release-test.conf",
        help="bench mangosd.conf template to derive the tracer conf from",
    )
    args = parser.parse_args(argv)

    import rig  # noqa: E402  (needs sys.path above)
    import server  # noqa: E402

    if not args.template.exists():
        print(f"TRACER-ERROR: template {args.template} not found")
        return 2
    template_text = args.template.read_text()
    tracer_text = build_tracer_conf(template_text, args.bench_db, args.bot, args.kills, parse_tuning(args.tuning))
    with tempfile.NamedTemporaryFile("w", prefix="tracer-mangosd-", suffix=".conf", delete=False) as handle:
        handle.write(tracer_text)
        conf_path = handle.name
    os.environ["RIG_MANGOSD_CONF"] = conf_path

    for binary in ("mangosd", "realmd"):
        path = server.bin_dir() / binary
        if not path.exists():
            print(f"TRACER-ERROR: missing {path}; build first (-p mangosd -p mangos-auth)")
            return 2

    # A tracer run is evidence: never reuse the `current` pointer's
    # manual session directory (same rule as scenario_golden.py).
    stamp = time.strftime("%Y%m%d-%H%M%S")
    os.environ["RIG_RUN_DIR"] = str(rig.run_root() / f"tracer-{stamp}")

    try:
        try:
            server.start()
        except RuntimeError as exc:
            print(f"TRACER-ERROR: server start failed: {exc}")
            return 2
        run_dir = server.run_dir()
        trace_path = run_dir / "bench-trace.jsonl"
        print(f"[tracer] run dir: {run_dir}", flush=True)
        events, terminal = wait_for_terminal(trace_path, args.timeout_min * 60.0)
    finally:
        try:
            server.stop()
        except Exception as exc:  # noqa: BLE001 - teardown must not mask the verdict
            print(f"[tracer] server stop failed: {exc}")
    print(f"[tracer] terminal={terminal} events={len(events)}", flush=True)
    errors = validate_trace(events)
    kills = max((e.get("kills_total", 0) for e in events if e.get("event") == "kill"), default=0)
    if terminal == "run_end" and not errors and kills >= args.kills:
        print(f"TRACER-PASS: {args.bot} killed {kills} mobs; trace valid")
        print(f"evidence: {trace_path}")
        return 0
    print("TRACER-FAIL")
    print(f"  terminal: {terminal} (want run_end)")
    print(f"  kills: {kills} (want >= {args.kills})")
    for error in errors[:20]:
        print(f"  trace: {error}")
    print(f"evidence: {trace_path}")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
