#!/usr/bin/env python3
"""Hill-climb loop driver (JEF-104): propose -> repeat-eval -> accept/reject.

Runs unattended on the nautilus bench against the real server. Load-bearing
rules (design decisions + owner ack on JEF-104):

- Rewards and climb candidates come from bench traces ONLY (kills,
  turn-ins, deaths, XP from trace evidence).
- Weights are global or per-class ONLY. Candidate keys are validated
  against the Rust `BotTuning.*` conf set; any key containing "zone" is
  rejected. If an improvement cannot be expressed by moving a number it is
  a skill code change and out of scope (reported as a finding).
- Composite reward per leg: completions heavy, deaths penalized, XP
  tiebreaker, small elapsed tiebreaker for kill legs. Never XP/hour alone.
- Variance control: fixed staging per episode, alternated (paired) A/B
  legs, 3 repeats per arm. No seed control exists on the real server
  (crits/patrols/respawns are unseeded); repeats + pairing are the control.
- Trace laws STOP the climb as defects with evidence (never tuned around):
  L1 kill-skill success at 0 kills; L2 quest success with elapsed > 30 s
  and < 2 position samples; L3 plans emitted but no skill_start within
  60 s of run_start; plus trace envelope validation.
- Episode inputs come from the verified passing set (tracer, Combat,
  KillObjective, 421/422, DeathRecovery). Open warts stay tracked
  findings, not climb inputs.

Training battery per repeat: tracer10 + Combat + KillObjective(needed=2) +
quest 422. Held-out Silverpine metric: quest 421 + DeathRecovery, run on
the final tuning vs baseline with death non-regression.

Bench isolation: only the named `*_bench` characters DB is written; every
leg stages identically pre-boot (queststatus staging is DELETE+INSERT
idempotent per leg). There is no end-of-run restore: XP, positions, and
morph-granted spells/gear persist as organic leg consequences; the
coordinator clears queststatus staging rows at the boundary. Stuck flags
(online/corpse) must be zero at the boundary.
Prints CANDIDATE-VERDICT lines per candidate and a final HOLDOUT verdict,
and writes a JSON evidence report (per-leg trace paths + measurements).
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
LIB_RS = REPO_ROOT / "vmangos-rs" / "crates" / "mangosd" / "src" / "lib.rs"
TEMPLATE = Path.home() / "azeroth-dev-fixtures" / "boot-test" / "release-test.conf"
FIXTURES = REPO_ROOT / "scripts" / "bot_bench_fixtures.json"

# Incremental JSONL ledger (JEF-301): appended as the climb runs so the
# dashboard can follow a live run and so a killed loop still leaves
# evidence. One JSON object per line, discriminated by `type`:
#   run     — run header (baseline tunables, battery, candidates)
#   leg     — one row per leg (arm/rep/attempt, status, score, laws, trace)
#   verdict — one row per candidate verdict
#   holdout — held-out verdict row
#   tuning  — final tuning row
# The dashboard reads this ledger (never stdout). The final JSON report
# is kept as the archival artifact.
LEDGER_VERSION = 1
BOT_NAME = "Brannock"

# Composite reward weights: completions dominate, deaths penalized hard,
# XP a tiebreaker, elapsed a small tiebreaker so faster equal legs win.
W_COMPLETE = 1000.0
W_KILL = 10.0
W_DEATH = 200.0
W_XP = 0.01
W_TIME = 1.0 / 60.0

REPEATS = 3
MIN_VALID_PER_ARM = 2
# Law-freeze guardrail (owner): the L3 idle-with-candidates shape is final.
# If a violation fires again on a new shape, do NOT edit the laws mid-climb:
# list the episode here and its law-violation legs downgrade to blocked
# (invalid/no-evidence) with the law-design finding recorded in the report,
# letting the insufficient-evidence rule REJECT the candidate.
QUARANTINE_EPISODES: list[str] = []
L3_NO_START_S = 60.0
L2_MIN_ELAPSED_S = 30.0

BRANNOCK_GUID = 43

# Fixed staging per episode (paired A/B legs boot identically). Kill legs
# stage at proven points: the short Combat/KillObjective legs at the calm
# west stretch (deathless single kills proven), the 10-kill tracer at the
# east cluster (the only camp dense enough for 10 kills in-budget; death
# risk is shared by both arms under alternation).
STAGE_EAST_CAMP = f"{BRANNOCK_GUID},0,900,1255,48.2"
STAGE_WEST_CAMP = f"{BRANNOCK_GUID},0,700,1410,55.7"
STAGE_DALAR = f"{BRANNOCK_GUID},0,552,1593,130.1"
# Quest 422 stages at the book (path (a)): the staged-at-book geometry
# completes the take live 2/2 (probe + book leg); the walked-in geometry
# sits at the hotspot without taking (open approach wart, out of scope —
# travel itself is proven in the slice matrices, and every battery leg
# stages at its work site).
STAGE_BOOK = f"{BRANNOCK_GUID},0,867,1232,47"
STAGE_SON_OF_ARUGAL = f"{BRANNOCK_GUID},0,714,1461,61.8"
HOTSPOT_EAST = "900,1255,48.2"
HOTSPOT_WEST = "700,1410,55.7"
HOTSPOT_BOOK = "866,1231,52.6"

CANDIDATES: list[dict] = [
    {
        "name": "C1-engage-min-health",
        "key": "EngageMinHealth",
        "value": "0.55",
        "scope": "global",
        "rationale": "Pull at lower HP: more kills/min on the tracer; death risk capped by the death gate.",
    },
    {
        "name": "C2-recover-eat-below",
        "key": "RecoverEatBelowHealth",
        "value": "0.45",
        "scope": "global",
        "rationale": "Less eat downtime between pulls; risk is entering fights hurt.",
    },
]

BATTERY: list[dict] = [
    {"episode": "tracer10", "kind": "tracer"},
    {"episode": "combat", "kind": "skill", "skill": "Combat"},
    {"episode": "ko2", "kind": "skill", "skill": "KillObjective", "needed": 2},
    {"episode": "q422", "kind": "quest", "quest": 422},
]

HELDOUT: list[dict] = [
    {"episode": "q421", "kind": "quest", "quest": 421},
    {"episode": "dr", "kind": "skill", "skill": "DeathRecovery"},
]


def allowed_tuning_keys() -> set[str]:
    """Extract the real `BotTuning.*` conf key set from the Rust server code."""
    text = LIB_RS.read_text()
    return set(re.findall(r'"BotTuning\.([A-Za-z0-9_]+)"', text))


# Substrings naming specific zones: a key carrying one encodes zone
# knowledge (rejected approach A rebuilt with extra steps).
# `PlannerZoneExitRamp` is explicitly NOT in this class: it names the
# zone-exit *candidate concept* (design: "zone exit is just another
# candidate") and its value applies identically in every zone, so it is a
# global weight by construction.
ZONE_TOKENS = (
    "silverpine",
    "barrens",
    "durotar",
    "tirisfal",
    "mulgore",
    "teldrassil",
    "dunmorogh",
    "elwynn",
    "westfall",
    "loch",
    "redridge",
    "duskwood",
    "wetlands",
    "stonetalon",
    "ashenvale",
    "thousand",
    "hillsbrad",
    "alterac",
    "arathi",
    "stranglethorn",
)


def validate_candidate(candidate: dict, allowed: set[str]) -> None:
    key = candidate["key"]
    if any(token in key.lower() for token in ZONE_TOKENS):
        raise ValueError(f"per-zone key rejected: {key}")
    if key not in allowed:
        raise ValueError(f"unknown BotTuning key (server would ignore it): {key}")
    if candidate["scope"] not in ("global", "per-class"):
        raise ValueError(f"scope must be global or per-class: {candidate['scope']}")


def db_info() -> tuple[str, str, str, str]:
    """Return (host, port, user, password) for the bench MySQL from the template."""
    for line in TEMPLATE.read_text().splitlines():
        if line.strip().startswith("CharacterDatabase.Info"):
            parts = line.split("=", 1)[1].strip().strip('"').split(";")
            host, port, user, password, _db = parts
            if host in ("host.docker.internal", "host.containers.internal"):
                host = "127.0.0.1"
            return host, port, user, password
    raise RuntimeError("CharacterDatabase.Info not found in template")


def sql(db: str, stmt: str) -> str:
    host, port, user, password = db_info()
    out = subprocess.run(
        ["mysql", "-h", host, "-P", port, "-u", user, f"-p{password}", "-N", "-B", db, "-e", stmt],
        capture_output=True,
        text=True,
    )
    if out.returncode != 0:
        raise RuntimeError(f"mysql failed on {db}: {out.stderr.strip()}")
    return out.stdout.strip()


def stage_bot(bench_db: str, stage: str) -> None:
    guid, map_id, x, y, z = stage.split(",")
    sql(
        bench_db,
        f"UPDATE characters SET map = {int(map_id)}, position_x = {x}, "
        f"position_y = {y}, position_z = {z} WHERE guid = {int(guid)}",
    )


def reset_quests(bench_db: str, quests: list[int]) -> None:
    for quest in quests:
        sql(bench_db, f"DELETE FROM character_queststatus WHERE guid = {BRANNOCK_GUID} AND quest = {quest}")


def arrange_421_complete(bench_db: str) -> None:
    """Stage Brannock's log with 421 COMPLETE (5/5 kills banked, unrewarded).

    Bench-only staging, disclosed like the slice-2 turnin leg: quest 422
    chains behind 421 (Prev 421), so without this row Dalar never offers
    422 and every q422 leg classifies blocked with zero evidence. Shape
    mirrors the verified slice-2 staging (status=1, mob_count1=5).
    """
    sql(bench_db, f"DELETE FROM character_queststatus WHERE guid = {BRANNOCK_GUID} AND quest = 421")
    sql(
        bench_db,
        "INSERT INTO character_queststatus (guid, quest, status, rewarded, explored, timer, "
        "mob_count1, mob_count2, mob_count3, mob_count4, "
        "item_count1, item_count2, item_count3, item_count4, reward_choice) "
        f"VALUES ({BRANNOCK_GUID}, 421, 1, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0)",
    )


def run_driver(args: list[str], timeout_s: float) -> tuple[int, str, str]:
    """Run a bench driver; return (exit, stdout tail, evidence trace path)."""
    proc = subprocess.run(
        [sys.executable, *args],
        capture_output=True,
        text=True,
        timeout=timeout_s,
        cwd=str(REPO_ROOT),
    )
    evidence = ""
    for line in proc.stdout.splitlines():
        if line.startswith("evidence:"):
            evidence = line.split("evidence:", 1)[1].strip()
    tail = "\n".join(proc.stdout.splitlines()[-6:])
    return proc.returncode, tail, evidence


def run_leg(bench_db: str, spec: dict, tuning: dict[str, str], tag: str) -> dict:
    """Run one episode leg (one retry); return the leg record with trace path."""
    tuning_flag = ",".join(f"{k}={v}" for k, v in tuning.items())
    kind = spec["kind"]
    if kind == "tracer":
        stage_bot(bench_db, STAGE_EAST_CAMP)
        cmd = [
            "scripts/bot_bench_tracer.py",
            "--bench-db",
            bench_db,
            "--bot",
            "Brannock",
            "--kills",
            "10",
            "--timeout-min",
            "15",
        ]
        if tuning_flag:
            cmd += ["--tuning", tuning_flag]
        timeout_s = 1100.0
    elif kind == "skill":
        skill = spec["skill"]
        if skill == "DeathRecovery":
            stage_bot(bench_db, STAGE_SON_OF_ARUGAL)
        else:
            stage_bot(bench_db, STAGE_WEST_CAMP)
        cmd = [
            "scripts/bench_live_skill.py",
            "--bench-db",
            bench_db,
            "--bot",
            "Brannock",
            "--skill",
            skill,
            "--stage",
            STAGE_SON_OF_ARUGAL if skill == "DeathRecovery" else STAGE_WEST_CAMP,
            "--only-bot-chance",
            f"{BRANNOCK_GUID}:100",
            "--timeout-min",
            "12",
            "--tag",
            tag,
        ]
        if skill == "KillObjective":
            cmd += ["--hotspot", HOTSPOT_WEST, "--needed", str(spec.get("needed", 2)), "--terminal"]
        if tuning_flag:
            cmd += ["--tuning", tuning_flag]
        timeout_s = 1000.0
    elif kind == "quest":
        quest = spec["quest"]
        reset_quests(bench_db, [quest])
        if quest == 422:
            arrange_421_complete(bench_db)
            stage_bot(bench_db, STAGE_BOOK)
        else:
            stage_bot(bench_db, STAGE_DALAR)
        # Giver/turnin are coordinates the pilot steers to (parse_hotspot);
        # Dalar Dawnweaver's spawn, who both gives and receives 421/422.
        cmd = [
            "scripts/bench_live_skill.py",
            "--bench-db",
            bench_db,
            "--bot",
            "Brannock",
            "--skill",
            "CollectObjectiveObjects" if quest == 422 else "KillObjective",
            "--quest-mode",
            "--quest",
            str(quest),
            "--giver",
            "552,1593,130",
            "--turnin",
            "552,1593,130",
            "--stage",
            STAGE_BOOK if quest == 422 else STAGE_DALAR,
            "--only-bot-chance",
            f"{BRANNOCK_GUID}:100",
            "--at-hub",
            "--tag",
            tag,
        ]
        if quest == 422:
            cmd += ["--gather-entries", "1571", "--hotspot", HOTSPOT_BOOK]
        else:
            cmd += ["--hotspot", HOTSPOT_EAST, "--needed", "5"]
        cmd += ["--quest-timeout-min", "10" if quest == 422 else "25", "--timeout-min", "12" if quest == 422 else "30"]
        if tuning_flag:
            cmd += ["--tuning", tuning_flag]
        timeout_s = 1000.0 if quest == 422 else 2000.0
    else:
        raise ValueError(f"unknown leg kind: {kind}")

    for attempt in (1, 2):
        try:
            code, tail, evidence = run_driver(cmd, timeout_s)
        except subprocess.TimeoutExpired:
            code, tail, evidence = 99, "DRIVER-TIMEOUT", ""
        record = {
            "episode": spec["episode"],
            "kind": kind,
            "tuning": dict(tuning),
            "attempt": attempt,
            "exit": code,
            "tail": tail,
            "trace": evidence,
        }
        if code == 0 and evidence and Path(evidence).exists():
            record["status"] = "ran"
            return record
        record["status"] = "driver-fail"
        if attempt == 2:
            return record
        time.sleep(10.0)
    raise AssertionError("unreachable")


def load_trace(path: str) -> list[dict]:
    rows = []
    with open(path) as handle:
        for line in handle:
            line = line.strip()
            if line:
                rows.append(json.loads(line))
    return rows


def is_empty_camp(trace: list[dict]) -> bool:
    """SelfBuff-only plans with no skill_start: an empty camp (depleted spawns),
    i.e. no evidence either way — not a law violation, not a scored leg."""
    if any(e.get("event") == "skill_start" for e in trace):
        return False
    plans = [e for e in trace if e.get("event") == "plan"]
    if not plans:
        return False
    return not any({c for c, _ in p.get("candidates", [])} - {"SelfBuff"} for p in plans)


def score_leg(spec: dict, trace: list[dict]) -> dict:
    """Composite reward from trace evidence ONLY. Never XP/hour alone."""
    kind = spec["kind"]
    kills = sum(1 for e in trace if e.get("event") == "kill")
    deaths = sum(1 for e in trace if e.get("event") == "death")
    xp = sum(int(e.get("xp", 0)) for e in trace if e.get("event") == "quest_turned_in")
    complete, elapsed = False, 0.0
    if kind == "tracer":
        ends = [e for e in trace if e.get("event") == "run_end"]
        if ends:
            complete = ends[-1].get("reason") == "target_reached"
            elapsed = float(ends[-1].get("t", 0.0))
    elif kind == "skill":
        skill = spec["skill"]
        ends = [e for e in trace if e.get("event") == "skill_end" and e.get("skill") == skill]
        if ends:
            complete = ends[-1].get("outcome") == "success"
            elapsed = float(ends[-1].get("elapsed_s", 0.0))
    elif kind == "quest":
        eps = [e for e in trace if e.get("event") == "quest_episode"]
        if ends_episode := eps:
            complete = ends_episode[-1].get("outcome") == "success"
            elapsed = float(ends_episode[-1].get("elapsed_s", 0.0))
            kills = int(ends_episode[-1].get("kills", kills))
            deaths = int(ends_episode[-1].get("deaths", deaths))
    reward = W_COMPLETE * (1.0 if complete else 0.0) + W_KILL * kills - W_DEATH * deaths + W_XP * xp - W_TIME * elapsed
    return {
        "complete": complete,
        "kills": kills,
        "deaths": deaths,
        "xp": xp,
        "elapsed": round(elapsed, 1),
        "reward": round(reward, 2),
    }


def check_laws(spec: dict, trace: list[dict]) -> list[str]:
    """Trace laws. Any violation STOPS the climb as a defect (never tuned around)."""
    violations: list[str] = []
    kind = spec["kind"]
    for e in trace:
        for key in ("t", "run_id", "bot", "event", "level"):
            if key not in e:
                violations.append(f"envelope: event missing {key}: {str(e)[:160]}")
                break
        if e.get("bot") != "Brannock" and e.get("event") != "unparsable":
            violations.append(f"envelope: wrong bot: {e.get('bot')!r}")
    if kind == "tracer":
        if not any(e.get("event") == "run_end" for e in trace):
            violations.append("terminal: tracer leg has no run_end")
    else:
        # Behaviors that score without acting: the perpetual idle shape is a
        # lone failing SelfBuff (warriors have nothing to buff); anything
        # else scoring is a real candidate the runner ignored. The owner law
        # is "IDLE with candidates": a bot that is fighting (engage) or
        # being steered (travel) is not idle — the runner holding entry
        # through a fight, or the pilot traveling to the giver before the
        # first skill can start, is the mechanism working, not a defect.
        IDLE_ONLY = {"SelfBuff"}
        starts = [e for e in trace if e.get("event") == "skill_start"]
        plans = [e for e in trace if e.get("event") == "plan"]

        def busy_before(limit: float) -> bool:
            return any(e.get("event") in ("engage", "travel") and e.get("t", 0.0) < limit for e in trace)

        def has_candidates(window: list[dict]) -> bool:
            return any({c for c, _ in p.get("candidates", [])} - IDLE_ONLY for p in window)

        if not starts:
            if not plans:
                violations.append("terminal: no skill_start and no plans (dead leg)")
            elif has_candidates(plans) and not busy_before(float("inf")):
                violations.append("L3: plans with candidates but no skill_start (runner idle)")
            # else: SelfBuff-only or fighting/traveling with no start —
            # caller marks the leg blocked (empty camp), not a violation.
        elif starts[0].get("t", 0.0) > L3_NO_START_S:
            window = [p for p in plans if p.get("t", 0.0) < L3_NO_START_S]
            if has_candidates(window) and not busy_before(starts[0].get("t", 0.0)):
                violations.append(
                    f"L3: first skill_start at t={starts[0].get('t')} (>{L3_NO_START_S}s idle with candidates)"
                )
            # else: late start after SelfBuff-only idling is a respawn
            # arriving mid-leg, and after a fight or travel it is the
            # entry-hold/pilot working; the leg ran and scored.
    scored = score_leg(spec, trace)
    # L1: a counted success that killed nothing is a broken counter, not a
    # win. Combat is excluded by contract (flee/leash success kills nothing);
    # DeathRecovery and quests are excluded (alive/turn-in, not kills).
    if kind == "tracer" or (kind == "skill" and spec.get("skill") == "KillObjective"):
        if scored["complete"] and scored["kills"] == 0:
            violations.append("L1: success at 0 kills")
    # L2: a quest success that never moved over a long episode is a gate bypass.
    if kind == "quest" and scored["complete"] and scored["elapsed"] > L2_MIN_ELAPSED_S:
        positions = [e for e in trace if e.get("event") == "quest_pos"]
        if len(positions) < 2:
            violations.append(
                f"L2: quest success with {len(positions)} position samples over {scored['elapsed']}s (no movement)"
            )
    return violations


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def resolve_bot_class(bot: str, fixtures_path: Path = FIXTURES) -> str | None:
    """Map a bench bot name to its class via the bench fixtures file.

    Returns None when the fixtures file is missing or names no such bot —
    the ledger records the null honestly rather than guessing.
    """
    try:
        fixtures = json.loads(fixtures_path.read_text())
    except (OSError, ValueError):
        return None
    for fixture in fixtures.get("fixtures", []):
        if fixture.get("name") == bot:
            return fixture.get("class_name")
    return None


class Ledger:
    """Incremental JSONL ledger writer. Each `append_*` call writes one
    line and flushes, so a killed loop keeps every row up to the kill."""

    def __init__(self, path: str | Path | None):
        self.path = Path(path) if path else None
        self._handle = None

    def open(self) -> "Ledger":
        if self.path is not None:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            self._handle = open(self.path, "a")
        return self

    def close(self) -> None:
        if self._handle is not None:
            self._handle.close()
            self._handle = None

    def __enter__(self) -> "Ledger":
        return self.open()

    def __exit__(self, *exc: object) -> None:
        self.close()

    def _write(self, row: dict) -> None:
        if self._handle is None:
            return
        self._handle.write(json.dumps(row) + "\n")
        self._handle.flush()

    def append_run(
        self,
        run_id: str,
        baseline_tunables: dict,
        battery: list[dict],
        heldout: list[dict],
        candidates: list[dict],
        bot: str = BOT_NAME,
        bot_class: str | None = None,
        note: str = "",
        started_at: str | None = None,
    ) -> None:
        self._write(
            {
                "type": "run",
                "ledger_version": LEDGER_VERSION,
                "run_id": run_id,
                "started_at": started_at or utc_now(),
                "bot": bot,
                "bot_class": bot_class,
                "baseline_tunables": dict(baseline_tunables),
                "battery": battery,
                "heldout": heldout,
                "candidates": candidates,
                "note": note,
            }
        )

    def append_leg(
        self,
        run_id: str,
        phase: str,
        candidate: str | None,
        key: str | None,
        value: str | None,
        arm: str,
        rep: int | None,
        attempt: int | None,
        episode: str,
        kind: str,
        bot: str,
        bot_class: str | None,
        status: str,
        score: dict | None,
        laws: list[str],
        trace: str,
        exit_code: int | None = None,
        reason: str = "",
        prior_run: bool = False,
        wall_ts: str | None = None,
    ) -> None:
        self._write(
            {
                "type": "leg",
                "run_id": run_id,
                "phase": phase,
                "candidate": candidate,
                "key": key,
                "value": value,
                "arm": arm,
                "rep": rep,
                "attempt": attempt,
                "episode": episode,
                "kind": kind,
                "bot": bot,
                "bot_class": bot_class,
                "status": status,
                "reason": reason,
                "score": score,
                "laws": list(laws),
                "trace": trace,
                "exit": exit_code,
                "wall_ts": wall_ts or utc_now(),
                "prior_run": prior_run,
            }
        )

    def append_verdict(
        self,
        run_id: str,
        candidate: str,
        key: str,
        value: str,
        verdict: str,
        reason: str,
        table: dict,
        quarantined: list,
        wall_ts: str | None = None,
    ) -> None:
        self._write(
            {
                "type": "verdict",
                "run_id": run_id,
                "candidate": candidate,
                "key": key,
                "value": value,
                "verdict": verdict,
                "reason": reason,
                "table": table,
                "quarantined": quarantined,
                "wall_ts": wall_ts or utc_now(),
            }
        )

    def append_holdout(self, run_id: str, verdict: str, table: dict, wall_ts: str | None = None) -> None:
        self._write(
            {
                "type": "holdout",
                "run_id": run_id,
                "verdict": verdict,
                "table": table,
                "wall_ts": wall_ts or utc_now(),
            }
        )

    def append_tuning(self, run_id: str, final_tuning: dict, defect_stop: bool, wall_ts: str | None = None) -> None:
        self._write(
            {
                "type": "tuning",
                "run_id": run_id,
                "final_tuning": dict(final_tuning),
                "defect_stop": defect_stop,
                "wall_ts": wall_ts or utc_now(),
            }
        )


def read_ledger(path: str | Path) -> dict[str, list]:
    """Read a ledger file into rows grouped by type.

    Bad lines do not raise: they are collected under `errors` (with the
    1-based line number) so readers can degrade honestly instead of
    showing a truncated run as complete.
    """
    grouped: dict[str, list] = {
        "runs": [],
        "legs": [],
        "verdicts": [],
        "holdouts": [],
        "tunings": [],
        "errors": [],
    }
    with open(path) as handle:
        for lineno, line in enumerate(handle, start=1):
            if not line.strip():
                continue
            try:
                row = json.loads(line)
            except ValueError as exc:
                grouped["errors"].append({"line": lineno, "error": f"{type(exc).__name__}: {exc}"})
                continue
            bucket = {
                "run": "runs",
                "leg": "legs",
                "verdict": "verdicts",
                "holdout": "holdouts",
                "tuning": "tunings",
            }.get(row.get("type") if isinstance(row, dict) else None)
            if bucket is None:
                grouped["errors"].append({"line": lineno, "error": "unknown or missing row type"})
                continue
            grouped[bucket].append(row)
    return grouped


def log_leg_record(
    ledger: Ledger,
    run_id: str,
    bot_class: str | None,
    phase: str,
    candidate: dict | None,
    record: dict,
) -> None:
    """Append one ledger leg row for a finalized leg record."""
    ledger.append_leg(
        run_id,
        phase,
        candidate["name"] if candidate else None,
        candidate["key"] if candidate else None,
        candidate["value"] if candidate else None,
        record["arm"],
        record.get("rep"),
        record.get("attempt"),
        record["episode"],
        record["kind"],
        BOT_NAME,
        bot_class,
        record.get("status", "unknown"),
        record.get("score"),
        record.get("laws", []),
        record.get("trace", ""),
        exit_code=record.get("exit"),
        reason=record.get("reason", ""),
    )


def summarize(legs: list[dict]) -> dict:
    valid = [leg for leg in legs if leg.get("status") == "valid"]
    rewards = [leg["score"]["reward"] for leg in valid]
    deaths = sum(leg["score"]["deaths"] for leg in valid)
    return {
        "n_valid": len(valid),
        "mean_reward": round(sum(rewards) / len(rewards), 2) if rewards else 0.0,
        "rewards": rewards,
        "deaths": deaths,
    }


def verdict_candidate(name: str, base_legs: list[dict], cand_legs: list[dict]) -> dict:
    """Accept iff the candidate wins-or-ties every episode on mean reward,
    strictly wins at least one, and does not regress deaths. Any law
    violation in either arm STOPS the climb (returned as a defect)."""
    quarantined = []
    for leg in base_legs + cand_legs:
        if leg.get("status") != "law-violation":
            continue
        if leg.get("episode") in QUARANTINE_EPISODES:
            leg["status"] = "blocked"
            leg["reason"] = f"quarantined law-design finding (frozen laws): {leg.get('laws')}"
            quarantined.append({k: leg.get(k) for k in ("episode", "arm", "rep", "trace", "laws")})
            continue
        return {
            "verdict": "DEFECT-STOP",
            "reason": "law violation",
            "leg": {k: leg.get(k) for k in ("episode", "arm", "rep", "trace", "laws")},
            "quarantined": quarantined,
        }
    episodes = sorted({leg["episode"] for leg in base_legs + cand_legs})
    table = {}
    wins = 0
    for episode in episodes:
        base = summarize([leg for leg in base_legs if leg["episode"] == episode])
        cand = summarize([leg for leg in cand_legs if leg["episode"] == episode])
        table[episode] = {"base": base, "cand": cand}
        if base["n_valid"] < MIN_VALID_PER_ARM or cand["n_valid"] < MIN_VALID_PER_ARM:
            return {
                "verdict": "REJECT",
                "reason": f"insufficient evidence on {episode}",
                "table": table,
                "quarantined": quarantined,
            }
        if cand["mean_reward"] < base["mean_reward"]:
            return {
                "verdict": "REJECT",
                "reason": f"loses on {episode} ({cand['mean_reward']} < {base['mean_reward']})",
                "table": table,
                "quarantined": quarantined,
            }
        if cand["mean_reward"] > base["mean_reward"]:
            wins += 1
    deaths_base = sum(table[e]["base"]["deaths"] for e in episodes)
    deaths_cand = sum(table[e]["cand"]["deaths"] for e in episodes)
    if deaths_cand > deaths_base:
        return {
            "verdict": "REJECT",
            "reason": f"death regression ({deaths_cand} > {deaths_base})",
            "table": table,
            "quarantined": quarantined,
        }
    if wins == 0:
        return {
            "verdict": "REJECT",
            "reason": "no strict win on any episode",
            "table": table,
            "quarantined": quarantined,
        }
    return {
        "verdict": "ACCEPT",
        "reason": f"wins {wins}/{len(episodes)} episodes, deaths {deaths_cand} vs {deaths_base}",
        "table": table,
        "quarantined": quarantined,
    }


def default_run_id() -> str:
    return datetime.now().strftime("climb-%Y%m%d-%H%M%S")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bench-db", default="characters_bench")
    parser.add_argument("--report", default="/tmp/hillclimb-report.json")
    parser.add_argument("--ledger", default="/tmp/hillclimb-ledger.jsonl")
    parser.add_argument("--run-id", default=None)
    parser.add_argument("--heldout-repeats", type=int, default=2)
    args = parser.parse_args(argv)

    allowed = allowed_tuning_keys()
    for candidate in CANDIDATES:
        validate_candidate(candidate, allowed)

    run_id = args.run_id or default_run_id()
    bot_class = resolve_bot_class(BOT_NAME)
    # Explicit open/close (not `with`): every append flushes, so a kill
    # loses at most the in-flight row; close is hygiene.
    ledger = Ledger(args.ledger).open()

    report: dict = {"candidates": [], "defect_stop": None, "baseline": {}, "final_tuning": {}}
    current: dict[str, str] = {}
    stopped = False
    ledger.append_run(run_id, current, BATTERY, HELDOUT, CANDIDATES, bot=BOT_NAME, bot_class=bot_class)

    for candidate in CANDIDATES:
        if stopped:
            break
        cand_tuning = dict(current)
        cand_tuning[candidate["key"]] = candidate["value"]
        base_legs: list[dict] = []
        cand_legs: list[dict] = []
        # Paired A/B: adjacent baseline/candidate legs per episode per repeat,
        # so both arms face the same camp depletion and respawn timing.
        for spec in BATTERY:
            for rep in range(1, REPEATS + 1):
                for arm, tuning in (("base", current), ("cand", cand_tuning)):
                    record = run_leg(args.bench_db, spec, tuning, f"climb-{candidate['name']}-{arm}")
                    if record["status"] == "ran":
                        try:
                            trace = load_trace(record["trace"])
                        except (OSError, ValueError) as exc:
                            record["status"] = "unparsable"
                            record["error"] = f"{type(exc).__name__}: {exc}"
                        else:
                            record["score"] = score_leg(spec, trace)
                            record["laws"] = check_laws(spec, trace)
                            if record["laws"]:
                                record["status"] = "law-violation"
                            elif spec["kind"] != "tracer" and is_empty_camp(trace):
                                record["status"] = "blocked"
                                record["reason"] = "empty camp (SelfBuff-only, no start)"
                            else:
                                record["status"] = "valid"
                    record["arm"] = arm
                    record["rep"] = rep
                    log_leg_record(ledger, run_id, bot_class, "battery", candidate, record)
                    (base_legs if arm == "base" else cand_legs).append(record)
        result = verdict_candidate(candidate["name"], base_legs, cand_legs)
        result["candidate"] = candidate
        result["legs"] = base_legs + cand_legs
        report["candidates"].append(result)
        ledger.append_verdict(
            run_id,
            candidate["name"],
            candidate["key"],
            candidate["value"],
            result["verdict"],
            result["reason"],
            result.get("table", {}),
            result.get("quarantined", []),
        )
        print(f"CANDIDATE-VERDICT {candidate['name']} {result['verdict']}: {result['reason']}", flush=True)
        if result["verdict"] == "DEFECT-STOP":
            report["defect_stop"] = result
            stopped = True
        elif result["verdict"] == "ACCEPT":
            current = cand_tuning

    report["final_tuning"] = current
    if not stopped:
        held_base: list[dict] = []
        held_final: list[dict] = []
        for spec in HELDOUT:
            for rep in range(1, args.heldout_repeats + 1):
                for arm, tuning in (("base", {}), ("final", current)):
                    record = run_leg(args.bench_db, spec, tuning, f"heldout-{spec['episode']}-{arm}")
                    if record["status"] == "ran":
                        try:
                            trace = load_trace(record["trace"])
                        except (OSError, ValueError) as exc:
                            record["status"] = "unparsable"
                            record["error"] = f"{type(exc).__name__}: {exc}"
                        else:
                            record["score"] = score_leg(spec, trace)
                            record["laws"] = check_laws(spec, trace)
                            if record["laws"]:
                                record["status"] = "law-violation"
                            elif spec["kind"] != "tracer" and is_empty_camp(trace):
                                record["status"] = "blocked"
                                record["reason"] = "empty camp (SelfBuff-only, no start)"
                            else:
                                record["status"] = "valid"
                    record["arm"] = arm
                    record["rep"] = rep
                    log_leg_record(ledger, run_id, bot_class, "heldout", None, record)
                    (held_base if arm == "base" else held_final).append(record)
        held_table = {}
        for spec in HELDOUT:
            episode = spec["episode"]
            held_table[episode] = {
                "base": summarize([leg for leg in held_base if leg["episode"] == episode]),
                "final": summarize([leg for leg in held_final if leg["episode"] == episode]),
            }
        deaths_base = sum(v["base"]["deaths"] for v in held_table.values())
        deaths_final = sum(v["final"]["deaths"] for v in held_table.values())
        laws = [leg["laws"] for leg in held_base + held_final if leg.get("status") == "law-violation"]
        if laws:
            held_verdict = f"DEFECT-STOP: {laws[0]}"
        elif deaths_final > deaths_base:
            held_verdict = (
                f"DEATH-REGRESSION: held-out deaths final={deaths_final} "
                f"> base={deaths_base} (finding, tuning not validated)"
            )
        else:
            held_verdict = f"HELDOUT-OK: deaths final={deaths_final} vs base={deaths_base} (non-regression holds)"
        report["heldout"] = {"table": held_table, "verdict": held_verdict, "legs": held_base + held_final}
        ledger.append_holdout(run_id, held_verdict, held_table)
        print(f"HOLDOUT-VERDICT {held_verdict}", flush=True)

    ledger.append_tuning(run_id, current, stopped)
    ledger.close()
    Path(args.report).write_text(json.dumps(report, indent=1))
    print(f"evidence: {args.report}", flush=True)
    return 0 if not stopped else 3


if __name__ == "__main__":
    raise SystemExit(main())
