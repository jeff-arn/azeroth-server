#!/usr/bin/env python3
"""Live bench-skill episode driver: one configured skill executes on the real server.

Headless nautilus rig run for the live-skill-wiring slice (JEF-102
follow-up): boots the worktree's mangosd/realmd against the bench
databases with BenchTrace.* + BenchSkill.* keys set, waits for the
real-server skill_start/skill_end pair in the trace, and validates the
event shapes. One leg per invocation; legs run serially, forced, one at
a time. Never touches the fixture characters DB or production data.

Usage (from the repository root):
  python3 scripts/bench_live_skill.py --bot Brannock --skill KillObjective \\
      --hotspot 2207.5,565,29.5 --needed 3 --tag kill-live

Prints SKILL-RESULT <outcome> <reason> <skill_events> on success (exit 0),
SKILL-NOEPISODE when no real-server skill pair appeared (exit 1),
SKILL-ERROR on setup failures (exit 2). The trace JSONL and server logs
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


def parse_db_info(value: str) -> tuple[str, str, str, str, str]:
    parts = value.strip().strip('"').split(";")
    if len(parts) != 5:
        raise ValueError(f"unexpected Database.Info shape: {value!r}")
    return parts[0], parts[1], parts[2], parts[3], parts[4]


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


def build_skill_conf(
    template_text: str,
    bench_db: str,
    trace_bot: str,
    kill_target: int,
    skill: str,
    hotspot: str,
    needed: int,
    at_hub: bool,
    turnins: int,
    accepts: int,
    needs_train: bool,
    quest: int = 0,
    giver: str = "",
    turnin: str = "",
    quest_timeout_min: float = 20.0,
    gather_entries: str = "",
    tuning: dict[str, str] | None = None,
) -> str:
    """Return a live-skill mangosd.conf derived from the bench template."""
    lines: list[str] = []

    def set_or_append(key: str, value: str) -> None:
        for index, line in enumerate(lines):
            stripped = line.strip()
            if stripped.startswith(f"{key} ") or stripped.startswith(f"{key}="):
                lines[index] = f"{key} = {value}"
                return
        lines.append(f"{key} = {value}")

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
    set_or_append("BenchSkill.Enable", "1")
    set_or_append("BenchSkill.Bot", f'"{trace_bot}"')
    set_or_append("BenchSkill.Skill", f'"{skill}"')
    set_or_append("BenchSkill.Hotspot", f'"{hotspot}"')
    set_or_append("BenchSkill.Needed", str(needed))
    set_or_append("BenchSkill.AtHub", "1" if at_hub else "0")
    set_or_append("BenchSkill.HubTurnins", str(turnins))
    set_or_append("BenchSkill.HubAccepts", str(accepts))
    set_or_append("BenchSkill.NeedsTrain", "1" if needs_train else "0")
    set_or_append("BenchSkill.Quest", str(quest))
    set_or_append("BenchSkill.QuestGiver", f'"{giver}"')
    set_or_append("BenchSkill.QuestTurnin", f'"{turnin}"')
    set_or_append("BenchSkill.QuestTimeout", str(int(quest_timeout_min * 60.0)))
    set_or_append("BenchSkill.GatherEntries", f'"{gather_entries}"')
    for key, value in (tuning or {}).items():
        set_or_append(f"BotTuning.{key}", value)
    if quest != 0:
        # Quest episodes chain across boots (478 needs 477 done), so
        # progression must reach the bench DB: allow bot saves and save
        # often. Single-skill legs keep the no-save default. The driver
        # waits one interval after a successful episode before stopping.
        set_or_append("PlayerBot.AllowSaving", "1")
        set_or_append("PlayerSave.Interval", "15000")
    return "\n".join(lines) + "\n"


def read_new_events(path: Path, offset: int) -> tuple[list[dict], int]:
    events: list[dict] = []
    if not path.exists():
        return events, offset
    with path.open("rb") as handle:
        handle.seek(offset)
        data = handle.read()
        offset = handle.tell()
    for raw in data.decode("utf-8", "replace").splitlines():
        raw = raw.strip()
        if not raw:
            continue
        try:
            events.append(json.loads(raw))
        except json.JSONDecodeError:
            events.append({"event": "unparsable", "_raw": raw[:200]})
    return events, offset


def wait_for_skill_end(trace_path: Path, timeout_s: float, terminal: bool, poll_s: float = 5.0) -> list[dict]:
    """Poll until a skill_end appears or the timeout expires.

    With terminal=True (restartable objective legs), combat interrupts are
    re-plan restarts, not the verdict: keep polling until a non-interrupted
    skill_end or the timeout.
    """
    seen: list[dict] = []
    offset = 0
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        new_events, offset = read_new_events(trace_path, offset)
        seen.extend(new_events)
        ends = [e for e in seen if e.get("event") == "skill_end"]
        if not terminal and ends:
            return seen
        if terminal and any(e.get("outcome") != "interrupted" for e in ends):
            return seen
        time.sleep(poll_s)
    new_events, _ = read_new_events(trace_path, offset)
    seen.extend(new_events)
    return seen


def wait_for_quest_episode(trace_path: Path, timeout_s: float, poll_s: float = 5.0) -> list[dict]:
    """Poll until a quest_episode outcome line appears or the timeout expires.

    The pilot emits exactly one terminal quest_episode event per boot, so
    the first one is the verdict (no restart filtering needed).
    """
    seen: list[dict] = []
    offset = 0
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        new_events, offset = read_new_events(trace_path, offset)
        seen.extend(new_events)
        if any(e.get("event") == "quest_episode" for e in seen):
            return seen
        time.sleep(poll_s)
    new_events, _ = read_new_events(trace_path, offset)
    seen.extend(new_events)
    return seen


def validate_skill_pair(events: list[dict], bot: str, skill: str) -> list[str]:
    errors: list[str] = []
    for event in events:
        if not isinstance(event, dict):
            errors.append(f"non-object event: {event!r}"[:200])
            continue
        for key in REQUIRED_ENVELOPE:
            if key not in event:
                errors.append(f"event missing {key}: {event}"[:200])
        if event.get("bot") != bot and event.get("event") not in ("unparsable",):
            errors.append(f"event for wrong bot: {event.get('bot')!r}")
    starts = [e for e in events if e.get("event") == "skill_start" and e.get("skill") == skill]
    ends = [e for e in events if e.get("event") == "skill_end" and e.get("skill") == skill]
    if not starts:
        errors.append(f"no skill_start for {skill} from the real server")
    if not ends:
        errors.append(f"no skill_end for {skill} from the real server")
    for end in ends:
        if "outcome" not in end or "reason" not in end or "elapsed_s" not in end:
            errors.append(f"skill_end missing outcome/reason/elapsed_s: {end}"[:200])
        if end.get("outcome") not in ("success", "failed", "interrupted"):
            errors.append(f"skill_end bad outcome: {end.get('outcome')!r}")
    return errors


DOCKER_HOST_ALIASES = {"host.docker.internal", "host.containers.internal", "gateway.docker.internal"}


# Arranged hunter-pet row (substrate slice 3, JEF-85): the Rust port has
# no tame effect and the bench hunter is spell-less (JEF-84), so no
# production path can create the pet headless. The row below is the only
# arranged part; everything after it (login load via `load_current_pet`,
# pet AI, save) is production code. Values mirror a fresh level-11 tame
# of a Worg (entry 1765, Silverpine, level 10-11, tameable):
# slot 0 (current), defensive, loyalty 1 (fresh-tame floor; the port does
# not tick loyalty), happiness 500000 (content band: full damage),
# health/mana 999999 (clamped to max at load = full bars, mirroring the
# oracle's SetHealth(GetMaxHealth)), created_by_spell 0 (recording Tame
# Beast 1515 risks the login path's temporary-summon guard; the spell was
# never cast in this build), no pet_spell rows (wolves teach nothing at
# create in this build's data).
PET_ARRANGE_DEFAULTS = {
    "react_state": 1,
    "loyalty_points": 0,
    "loyalty": 1,
    "training_points": 0,
    "display_id": 0,
    "xp": 0,
    "name": "Worg",
    "renamed": 0,
    "health": 999999,
    "mana": 999999,
    "happiness": 500000,
    "action_bar": "7 2 7 1 7 0 0 0 0 0 0 0 0 0 6 2 6 1 6 0 ",
    "teach_spells": "0 0 0 0 0 0 0 0 ",
    "created_by_spell": 0,
    "pet_type": 1,
}


def arrange_pet(info: str, bench_db: str, bot: str, entry: int, level: int) -> None:
    """Insert the arranged hunter-pet row for one bench leg."""
    import time as _time

    guid_row = sql(info, bench_db, f"SELECT guid FROM characters WHERE name = '{bot}' LIMIT 1")
    if not guid_row.strip().isdigit():
        raise RuntimeError(f"arrange_pet: unknown bot {bot!r}")
    guid = guid_row.strip()
    clear_pet(info, bench_db, guid)
    next_id = sql(info, bench_db, "SELECT COALESCE(MAX(`id`), 0) + 1 FROM character_pet").strip()
    d = PET_ARRANGE_DEFAULTS
    sql(
        info,
        bench_db,
        "INSERT INTO `character_pet` (`id`, `entry`, `owner_guid`, `display_id`, `level`, "
        "`xp`, `react_state`, `loyalty_points`, `loyalty`, `training_points`, `slot`, "
        "`name`, `renamed`, `current_health`, `current_mana`, `current_happiness`, "
        "`action_bar_data`, `teach_spell_data`, `save_time`, `reset_talents_cost`, "
        "`reset_talents_time`, `created_by_spell`, `pet_type`) VALUES "
        f"({next_id}, {entry}, {guid}, {d['display_id']}, {level}, {d['xp']}, "
        f"{d['react_state']}, {d['loyalty_points']}, {d['loyalty']}, {d['training_points']}, "
        f"0, '{d['name']}', {d['renamed']}, {d['health']}, {d['mana']}, {d['happiness']}, "
        f"'{d['action_bar']}', '{d['teach_spells']}', {int(_time.time())}, 0, 0, "
        f"{d['created_by_spell']}, {d['pet_type']})",
    )
    print(f"[live-skill] arranged pet entry={entry} level={level} for {bot} (guid {guid})", flush=True)


def clear_pet(info: str, bench_db: str, guid: str) -> None:
    """Delete every pet row (and its spell/aura/cooldown rows) for one owner."""
    ids = sql(info, bench_db, f"SELECT `id` FROM `character_pet` WHERE `owner_guid` = {guid}")
    id_list = [line.strip() for line in ids.splitlines() if line.strip().isdigit()]
    if id_list:
        in_list = ",".join(id_list)
        for table in ("pet_spell", "pet_aura", "pet_spell_cooldown"):
            sql(info, bench_db, f"DELETE FROM `{table}` WHERE `guid` IN ({in_list})")
    sql(info, bench_db, f"DELETE FROM `character_pet` WHERE `owner_guid` = {guid}")


def sql(info: str, db: str, stmt: str) -> str:
    import subprocess

    host, port, user, password, _ = parse_db_info(info)
    if host in DOCKER_HOST_ALIASES:
        host = "127.0.0.1"
    out = subprocess.run(
        ["mysql", "-h", host, "-P", port, "-u", user, f"-p{password}", "-N", "-B", db, "-e", stmt],
        capture_output=True,
        text=True,
    )
    if out.returncode != 0:
        raise RuntimeError(f"mysql query failed on {db}: {out.stderr.strip()}")
    return out.stdout.strip()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bench-db", default="characters_bench")
    parser.add_argument("--bot", default="Brannock")
    parser.add_argument("--skill", required=True)
    parser.add_argument("--hotspot", default="")
    parser.add_argument("--needed", type=int, default=0)
    parser.add_argument("--at-hub", action="store_true")
    parser.add_argument("--turnins", type=int, default=0)
    parser.add_argument("--accepts", type=int, default=0)
    parser.add_argument("--needs-train", action="store_true")
    parser.add_argument("--kills", type=int, default=30)
    parser.add_argument("--quest", type=int, default=0)
    parser.add_argument("--giver", default="")
    parser.add_argument("--turnin", default="")
    parser.add_argument("--gather-entries", default="")
    parser.add_argument("--quest-timeout-min", type=float, default=20.0)
    parser.add_argument(
        "--quest-mode",
        action="store_true",
        help="wait for the quest_episode outcome (JEF-103 pilot) instead of skill_end",
    )
    parser.add_argument(
        "--terminal",
        action="store_true",
        help="wait for a non-interrupted skill_end (restartable objective legs)",
    )
    parser.add_argument(
        "--tuning",
        default="",
        help="BotTuning overrides KEY=VAL,... e.g. EngageMinHealth=0.55; "
        "bench-only, absent keys keep compiled defaults.",
    )
    parser.add_argument("--timeout-min", type=float, default=12.0)
    parser.add_argument(
        "--pet-arrange",
        default="",
        help="arrange a hunter pet row pre-boot, e.g. 1765,11 (entry,level); "
        "cleared post-stop. Bench-only; production pet flow untouched.",
    )
    parser.add_argument("--only-bot-chance", default="", help="guid:chance override, e.g. 45:100")
    parser.add_argument("--stage", default="", help="guid,map,x,y,z to stage before boot")
    parser.add_argument(
        "--template",
        type=Path,
        default=Path.home() / "azeroth-dev-fixtures" / "boot-test" / "release-test.conf",
    )
    parser.add_argument("--tag", default="live-skill")
    args = parser.parse_args(argv)

    import rig  # noqa: E402
    import server  # noqa: E402

    if not args.template.exists():
        print(f"SKILL-ERROR: template {args.template} not found")
        return 2
    template_text = args.template.read_text()
    skill_text = build_skill_conf(
        template_text,
        args.bench_db,
        args.bot,
        args.kills,
        args.skill,
        args.hotspot,
        args.needed,
        args.at_hub,
        args.turnins,
        args.accepts,
        args.needs_train,
        args.quest,
        args.giver,
        args.turnin,
        args.quest_timeout_min,
        args.gather_entries,
        parse_tuning(args.tuning),
    )
    with tempfile.NamedTemporaryFile("w", prefix="liveskill-mangosd-", suffix=".conf", delete=False) as handle:
        handle.write(skill_text)
        conf_path = handle.name
    os.environ["RIG_MANGOSD_CONF"] = conf_path

    for binary in ("mangosd", "realmd"):
        path = server.bin_dir() / binary
        if not path.exists():
            print(f"SKILL-ERROR: missing {path}; build first (-p mangosd -p mangos-auth)")
            return 2

    stamp = time.strftime("%Y%m%d-%H%M%S")
    os.environ["RIG_RUN_DIR"] = str(rig.run_root() / f"{args.tag}-{stamp}")

    # Bench-DB arrangement: snapshot playerbot chances + staging, apply
    # the leg's setup, restore everything in the finally below.
    char_info = ""
    for line in template_text.splitlines():
        if line.strip().startswith("CharacterDatabase.Info"):
            char_info = parse_db_info(line.strip().split("=", 1)[1].strip())
            break
    if not char_info:
        print("SKILL-ERROR: template has no CharacterDatabase.Info")
        return 2
    host, port, user, password, _ = char_info
    info = f"{host};{port};{user};{password};x"
    # Leg independence: quest-leg saves persist mid-fight wounds (and
    # death), so a later boot can spawn at 0 HP and die to the first
    # hit. Heal the trio pre-boot (values clamp to max at login);
    # same category as position staging, bench-only.
    sql(
        info,
        args.bench_db,
        "UPDATE characters SET health = 10000, power1 = 10000, power2 = 10000, "
        "power3 = 10000, power4 = 10000, power5 = 10000 "
        "WHERE name IN ('Brannock', 'Selvara', 'Morwyn')",
    )
    as_found_chances = sql(info, args.bench_db, "SELECT char_guid, chance FROM playerbot")
    staged: dict[str, str] = {}
    pet_guid = ""
    try:
        if args.pet_arrange:
            entry, level = args.pet_arrange.split(",")
            arrange_pet(info, args.bench_db, args.bot, int(entry), int(level))
            guid_row = sql(info, args.bench_db, f"SELECT guid FROM characters WHERE name = '{args.bot}' LIMIT 1")
            pet_guid = guid_row.strip()
        if args.only_bot_chance:
            sql(info, args.bench_db, "UPDATE playerbot SET chance = 0")
            guid, chance = args.only_bot_chance.split(":")
            sql(info, args.bench_db, f"UPDATE playerbot SET chance = {int(chance)} WHERE char_guid = {int(guid)}")
        if args.stage:
            guid, map_id, x, y, z = args.stage.split(",")
            row = sql(
                info,
                args.bench_db,
                f"SELECT map, position_x, position_y, position_z FROM characters WHERE guid = {int(guid)}",
            )
            staged[guid] = row
            sql(
                info,
                args.bench_db,
                f"UPDATE characters SET map = {int(map_id)}, position_x = {x}, "
                f"position_y = {y}, position_z = {z} WHERE guid = {int(guid)}",
            )
        try:
            server.start()
        except RuntimeError as exc:
            print(f"SKILL-ERROR: server start failed: {exc}")
            return 2
        run_dir = server.run_dir()
        trace_path = run_dir / "bench-trace.jsonl"
        print(f"[live-skill] run dir: {run_dir}", flush=True)
        if args.quest_mode:
            events = wait_for_quest_episode(trace_path, args.quest_timeout_min * 60.0)
        else:
            events = wait_for_skill_end(trace_path, args.timeout_min * 60.0, args.terminal)
    finally:
        try:
            server.stop()
        except Exception as exc:  # noqa: BLE001 - teardown must not mask the verdict
            print(f"[live-skill] server stop failed: {exc}")
        try:
            sql(info, args.bench_db, "UPDATE playerbot SET chance = 0")
            for row in as_found_chances.splitlines():
                if row.strip():
                    guid, chance = row.split()
                    sql(
                        info,
                        args.bench_db,
                        f"UPDATE playerbot SET chance = {int(chance)} WHERE char_guid = {int(guid)}",
                    )
            for guid, pos in staged.items():
                map_id, x, y, z = pos.split()
                sql(
                    info,
                    args.bench_db,
                    f"UPDATE characters SET map = {map_id}, position_x = {x}, "
                    f"position_y = {y}, position_z = {z} WHERE guid = {guid}",
                )
            guid_row = sql(info, args.bench_db, f"SELECT guid FROM characters WHERE name = '{args.bot}' LIMIT 1")
            if guid_row.strip().isdigit():
                sql(info, args.bench_db, f"DELETE FROM corpse WHERE player_guid = {guid_row.strip()}")
            # A stopped server can leave a bot flagged online; the next
            # leg must boot fresh, and the end-state check requires
            # online=0 (slice 4 bench-clean rule). Clear the whole trio:
            # the bench boots one bot at a time, and a mis-scoped leg
            # can leave a different bot flagged than --bot names.
            sql(
                info,
                args.bench_db,
                "UPDATE characters SET online = 0 WHERE name IN ('Brannock', 'Selvara', 'Morwyn')",
            )
            if pet_guid.strip().isdigit():
                clear_pet(info, args.bench_db, pet_guid.strip())
        except Exception as exc:  # noqa: BLE001 - report, do not mask
            print(f"[live-skill] bench restore failed: {exc}")

    print(f"[live-skill] events={len(events)}", flush=True)
    if args.quest_mode:
        episodes = [e for e in events if e.get("event") == "quest_episode"]
        if not episodes:
            print("QUEST-NOEPISODE")
            print(f"evidence: {trace_path}")
            return 1
        ep = episodes[-1]
        pos = ep.get("pos") or []
        pos_s = ",".join(str(v) for v in pos)
        print(
            f"QUEST-RESULT {ep.get('outcome')} {ep.get('reason')} "
            f"quest={ep.get('quest')} elapsed_s={ep.get('elapsed_s')} "
            f"deaths={ep.get('deaths')} kills={ep.get('kills')} level={ep.get('level')} "
            f"pos=[{pos_s}]"
        )
        print(f"evidence: {trace_path}")
        if ep.get("outcome") == "success":
            # Let one save interval pass so the turn-in reaches the
            # bench DB before the server stops (chains read it).
            time.sleep(25.0)
        return 0
    errors = validate_skill_pair(events, args.bot, args.skill)
    ends = [e for e in events if e.get("event") == "skill_end" and e.get("skill") == args.skill]
    outcome = ends[-1].get("outcome") if ends else "none"
    reason = ends[-1].get("reason") if ends else "none"
    if errors:
        print("SKILL-NOEPISODE")
        for error in errors[:20]:
            print(f"  trace: {error}")
        print(f"evidence: {trace_path}")
        return 1
    print(f"SKILL-RESULT {outcome} {reason} skill_events={len(events)}")
    print(f"evidence: {trace_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
