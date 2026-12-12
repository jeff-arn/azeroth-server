#!/usr/bin/env python3
"""Silverpine quest-episode set runner (JEF-103): forced accept-to-turn-in
episodes live, serially, one leg per boot.

The episode set is derived from data/zones/silverpine.json plus the JEF-100
golden quest sets (oracle-identical): warrior 14 / hunter 13 / priest 14,
union 14 unique quests, run here in golden order per class. Each leg boots
the worktree server against the bench DBs with BenchSkill.Quest* keys, the
minimum quest pilot runs the episode, and the leg's quest_episode outcome
(success / failed / blocked-with-evidence) is appended to the outcomes
JSONL in the form JEF-105 learned-cost feedback consumes: quest id,
completion flag, deaths, failure reason, and elapsed time.

Usage (from the repository root):
  python3 scripts/bench_quest_episode.py --class warrior
  python3 scripts/bench_quest_episode.py --class hunter --quest 421
  python3 scripts/bench_quest_episode.py --class priest --list

Quest state persists across legs of one run (chains need it); each class
runs on its own character, so classes never interfere. Blocked-kind legs
(no live loot/gather pilot, chain prereqs on blocked quests) still boot
and record their blocked outcome live on their own merits.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
ZONE_JSON = REPO_ROOT / "data" / "zones" / "silverpine.json"

# Golden quest sets in golden completion order (JEF-100 oracle rerun).
GOLDEN_SETS: dict[str, list[int]] = {
    "warrior": [6321, 421, 429, 428, 430, 422, 425, 477, 478, 481, 482, 423, 424, 479],
    "hunter": [429, 421, 428, 430, 422, 425, 477, 478, 481, 482, 423, 424, 479],
    "priest": [6321, 421, 429, 428, 430, 422, 425, 477, 478, 481, 482, 423, 424, 479],
}

BOTS: dict[str, tuple[str, int]] = {
    "warrior": ("Brannock", 43),
    "hunter": ("Selvara", 39),
    "priest": ("Morwyn", 45),
}

MAP_EASTERN_KINGDOMS = 0


def load_zone() -> dict[int, dict]:
    zone = json.loads(ZONE_JSON.read_text())
    return {q["id"]: q for q in zone["quests"]}


def spawn_of(endpoint: list[dict]) -> tuple[float, float, float]:
    spawns = endpoint[0].get("spawns") or []
    s = spawns[0]
    return (float(s["x"]), float(s["y"]), float(s["z"]))


def fmt_pt(pt: tuple[float, float, float]) -> str:
    return f"{pt[0]},{pt[1]},{pt[2]}"


def episode_args(quest: dict) -> tuple[str, str, str, str]:
    """Return (giver, turnin, hotspot, gather_entries) for one quest episode.

    The hotspot is the cluster nearest the giver spawn across kill,
    collect_drop, and collect_object objectives: every listed cluster
    holds the same objective mobs or nodes, so the nearest is the honest
    live pick (less cross-country travel, same real kills/loot). Gather
    entries come from the collect_object source gameobjects (data-driven,
    no per-quest code).
    """
    giver = fmt_pt(spawn_of(quest["start"]))
    turnin = fmt_pt(spawn_of(quest["end"]))
    gx, gy, _ = (float(v) for v in giver.split(","))
    hotspot = ""
    best = float("inf")
    gather_entries: list[str] = []
    for obj in quest.get("objectives", []):
        if obj.get("kind") not in ("kill", "collect_drop", "collect_object"):
            continue
        if obj.get("kind") == "collect_object":
            for entry in obj.get("source_gameobjects", []):
                if str(entry) not in gather_entries:
                    gather_entries.append(str(entry))
        for h in obj.get("hotspots", []):
            dist = ((h["x"] - gx) ** 2 + (h["y"] - gy) ** 2) ** 0.5
            if dist < best:
                best = dist
                hotspot = f"{h['x']},{h['y']},{h['z']}"
    return giver, turnin, hotspot, ",".join(gather_entries)


def run_leg(
    bot: str,
    guid: int,
    quest_id: int,
    quests: dict[int, dict],
    tag: str,
    quest_timeout_min: float,
    outcomes: Path,
    pet_arrange: str = "",
) -> int:
    quest = quests[quest_id]
    giver, turnin, hotspot, gather_entries = episode_args(quest)
    title = quest.get("title", "?")
    print(f"[episode] {bot} quest={quest_id} {title!r}", flush=True)
    print(f"[episode]   giver={giver} turnin={turnin} hotspot={hotspot or '-'}", flush=True)
    # Equals-form for coords: Silverpine has negative x values (the
    # Dalaran Crate), which argparse would otherwise read as flags.
    cmd = [
        sys.executable,
        "scripts/bench_live_skill.py",
        "--bot",
        bot,
        "--skill",
        "QuestAdmin",
        f"--quest={quest_id}",
        f"--giver={giver}",
        f"--turnin={turnin}",
        "--quest-mode",
        f"--quest-timeout-min={quest_timeout_min}",
        f"--only-bot-chance={guid}:100",
        f"--stage={guid},{MAP_EASTERN_KINGDOMS},{giver}",
        f"--tag={tag}-q{quest_id}",
    ]
    if hotspot:
        cmd += [f"--hotspot={hotspot}"]
    if gather_entries:
        cmd += [f"--gather-entries={gather_entries}"]
    if pet_arrange:
        cmd += [f"--pet-arrange={pet_arrange}"]
    wall_start = time.time()
    proc = subprocess.run(cmd, capture_output=True, text=True, cwd=REPO_ROOT)
    wall_s = time.time() - wall_start
    print(proc.stdout[-2000:], flush=True)
    if proc.stderr.strip():
        print(proc.stderr[-1000:], flush=True)
    outcome, reason = "error", "driver failed"
    elapsed_s, deaths, kills, level = 0.0, 0, 0, 0
    pos: list[float] = []
    for line in proc.stdout.splitlines():
        if line.startswith("QUEST-RESULT"):
            parts = line.split()
            outcome = parts[1] if len(parts) > 1 else outcome
            quest_idx = next((i for i, p in enumerate(parts) if p.startswith("quest=")), len(parts))
            if quest_idx > 2:
                reason = " ".join(parts[2:quest_idx])
            for part in parts[quest_idx:]:
                if "=" in part:
                    key, _, value = part.partition("=")
                    try:
                        if key == "elapsed_s":
                            elapsed_s = float(value)
                        elif key == "deaths":
                            deaths = int(value)
                        elif key == "kills":
                            kills = int(value)
                        elif key == "level":
                            level = int(value)
                        elif key == "pos":
                            pos = [float(v) for v in value.strip("[]").split(",") if v]
                    except ValueError:
                        pass
        elif line.startswith("QUEST-NOEPISODE"):
            outcome, reason = "failed", "no quest_episode in trace"
    record = {
        "bot": bot,
        "quest": quest_id,
        "title": title,
        "outcome": outcome,
        "reason": reason,
        "elapsed_s": elapsed_s,
        "deaths": deaths,
        "kills": kills,
        "level": level,
        "pos": pos,
        "wall_s": round(wall_s, 1),
        "exit": proc.returncode,
    }
    with outcomes.open("a") as handle:
        handle.write(json.dumps(record) + "\n")
    print(f"[episode] -> {outcome} {reason} (wall {wall_s:.0f}s)", flush=True)
    return proc.returncode


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--class", dest="cls", choices=tuple(GOLDEN_SETS), required=True)
    parser.add_argument("--quest", type=int, default=0, help="run one quest only")
    parser.add_argument("--list", action="store_true", help="print the episode set and exit")
    parser.add_argument("--quest-timeout-min", type=float, default=20.0)
    parser.add_argument("--outcomes", default="", help="outcomes JSONL path")
    parser.add_argument(
        "--pet-arrange",
        default="",
        help="hunter pet row pre-boot, e.g. 1765,11 (entry,level); cleared post-stop",
    )
    args = parser.parse_args(argv)

    quests = load_zone()
    quest_ids = GOLDEN_SETS[args.cls]
    if args.list:
        for qid in quest_ids:
            q = quests[qid]
            kinds = [(o.get("kind"), o.get("count")) for o in q.get("objectives", [])]
            print(f"{qid} {q.get('title')} qlvl={q.get('quest_level')} {kinds}")
        return 0
    if args.quest:
        if args.quest not in quest_ids:
            print(f"quest {args.quest} not in {args.cls} golden set")
            return 2
        quest_ids = [args.quest]

    stamp = time.strftime("%Y%m%d-%H%M%S")
    outcomes = Path(args.outcomes) if args.outcomes else REPO_ROOT / f"/tmp/jef103-episodes-{args.cls}-{stamp}.jsonl"
    bot, guid = BOTS[args.cls]
    tag = f"q103-{args.cls}"
    failures = 0
    for qid in quest_ids:
        code = run_leg(bot, guid, qid, quests, tag, args.quest_timeout_min, outcomes, args.pet_arrange)
        if code != 0:
            failures += 1
    print(f"[episode] done: {len(quest_ids)} legs, {failures} nonzero exits")
    print(f"[episode] outcomes: {outcomes}")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
