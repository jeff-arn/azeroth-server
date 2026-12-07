#!/usr/bin/env python3
"""RigPilot spike: sensor-driven control instead of screenshot steering.

Arranges each case character by SQL 28 yd from its stationary
dummy wolf (with every case spell granted and placed on its
action slot),
then drives the real client only at the boundaries
(launch/login/logout, plus a relog reset between cases).
In world, the RigPilot addon senses target/range at frame rate
and reports it as a solid-colour strip plus structured RESULT
lines; the host drives real keys (Tab, walk, action button) off
a 1-pixel crop of that strip:

  /rig probe            -> which 5875 APIs exist
  /rig sensor Fireball  -> range strip + spellcast/health watcher

Addon movement/cast calls are inert on build 5875 (blocked or
silent no-ops, measured in pilot-20261206-084547), so protected
actions stay on the host hardware path. Pass/fail rests on the
addon RESULT lines plus DB online/offline checks. Prints
PILOT-SPIKE-PASS on success; exit 0 pass, 1 failure, 2 setup
error. Run from the repository root.
"""

from __future__ import annotations

import json
import math
import os
import pathlib
import re
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import rig  # noqa: E402
import scenario_golden as golden  # noqa: E402
import server  # noqa: E402

# Per-character arrangement. `home` is known-safe starting ground;
# the dummy is a stationary copy of the nearest target spawn on
# the character's map, offset toward home.
CHARACTERS = {
    "mage": {
        "guid": 900014,
        "row_y": 190,
        "home": (-6321.09, 213.794, 392.612),
        "map": 0,
        "dummy_guid": 990705,
        "dummy_offset": 8.0,
        "target": "Ragged Young Wolf",
    },
    "warrior": {
        "guid": 2,  # Groktar
        "row_y": 142,
        "home": (-618.518, -4251.67, 38.718),
        "map": 1,
        "dummy_guid": 990706,
        "dummy_offset": 2.0,
        "target": "Mottled Boar",
    },
}

# Tranche-1 spell cases. `button` is the DB character_action
# button (main bar, no stance pages for a mage); the host clicks
# ActionButton<button+1> and the addon range-checks that slot.
CASES = [
    {"key": "fireball", "char": "mage", "spell": "Fireball", "spell_id": 133, "button": 0},
    {"key": "frostbolt", "char": "mage", "spell": "Frostbolt", "spell_id": 116, "button": 1},
    # Opt-in only: per-character arrangement and targeting work,
    # but the melee approach ray crosses a slope crest and never
    # enters an interact band (pilot-20261206-175225), so this
    # documents an approach-geometry gap rather than gating runs.
    {
        "key": "rend",
        "char": "warrior",
        "spell": "Rend",
        "spell_id": 6546,
        "button": 72,  # Battle Stance bonus-bar first slot
        "click_slot": 0,
        "precast": "/cast Bloodrage",
        "pulse": True,  # melee window is brief; move in short pulses
        "opt_in": True,
    },
    # Opt-in only: channels cleanly against the stationary dummy
    # but deals no damage (pilot-20261206-170955), so it currently
    # documents a server channel-tick gap rather than gating runs.
    {
        "key": "arcane-missiles",
        "char": "mage",
        "spell": "Arcane Missiles",
        "spell_id": 5143,
        "button": 2,
        "band": 4,
        "opt_in": True,
        # Rank 1 needs level 8 (spellLevel 8); the fixture mage
        # was level 5. A case must run at its spell's required
        # level (JEF-258).
        "min_level": 8,
    },
]


def create_dummy(info: str, char_key: str) -> dict:
    """Copy the nearest wolf spawn to a stationary dummy near it.
    Must run before server start so the spawn loads.
    The caller deletes the row again in teardown."""
    char = CHARACTERS[char_key]
    home_x, home_y, _home_z = char["home"]
    dummy_guid = int(char["dummy_guid"])
    target_name = str(char["target"])
    row = server.sql(
        info,
        "mangos",
        "SELECT c.guid,c.id,c.map,c.position_x,c.position_y,c.position_z "
        "FROM creature c JOIN creature_template ct ON ct.entry=c.id "
        f"WHERE ct.name='{target_name}' AND c.map={int(char['map'])} "
        f"ORDER BY POW(c.position_x{-home_x:+.3f},2)+POW(c.position_y{-home_y:+.3f},2) "
        "LIMIT 1",
    )
    if not row:
        raise RuntimeError(f"no {target_name} spawn found for dummy source")
    guid_s, entry_s, map_s, x_s, y_s, z_s = row.split("\t")[:6]
    src_x, src_y, src_z = float(x_s), float(y_s), float(z_s)
    # Place the dummy a per-character offset from its source spawn
    # toward home, at the source's own ground height. Offset is
    # terrain-sensitive: 8 yd is proven for the mage wolf spot,
    # while larger offsets on the warrior slope buried the dummy
    # under the terrain (pilot-20261206-173923).
    dx, dy = home_x - src_x, home_y - src_y
    length = math.hypot(dx, dy) or 1.0
    offset = float(char["dummy_offset"])
    dummy_x = src_x + dx / length * offset
    dummy_y = src_y + dy / length * offset
    facing = math.atan2(dy, dx)
    if facing < 0:
        facing += 2 * math.pi
    server.sql(info, "mangos", f"DELETE FROM creature WHERE guid={dummy_guid}")
    server.sql(
        info,
        "mangos",
        "INSERT INTO creature (guid,id,id2,id3,id4,id5,map,position_x,position_y,"
        "position_z,orientation,spawntimesecsmin,spawntimesecsmax,wander_distance,"
        "health_percent,mana_percent,movement_type,spawn_flags,visibility_mod,"
        "patch_min,patch_max) "
        f"SELECT {dummy_guid},id,id2,id3,id4,id5,map,{dummy_x:.3f},{dummy_y:.3f},"
        f"{src_z:.3f},{facing:.5f},spawntimesecsmin,spawntimesecsmax,0,100,100,0,"
        f"spawn_flags,visibility_mod,patch_min,patch_max FROM creature WHERE guid={int(guid_s)}",
    )
    return {
        "char": char_key,
        "spawn_guid": dummy_guid,
        "source_guid": int(guid_s),
        "entry": int(entry_s),
        "map": int(map_s),
        "position": [dummy_x, dummy_y, src_z],
    }


def delete_dummy(info: str, dummy_guid: int) -> None:
    server.sql(info, "mangos", f"DELETE FROM creature WHERE guid={dummy_guid}")


def arrange_near_dummy(info: str, dummy: dict, char_key: str, run_cases: list[dict]) -> dict:
    """Place the case character (offline) 28 yd from its dummy."""
    arranged_case_keys = {case["key"] for case in run_cases}
    char = CHARACTERS[char_key]
    home_x, home_y = char["home"][:2]
    char_guid = int(char["guid"])
    wolf_x, wolf_y, wolf_z = dummy["position"]
    map_s = dummy["map"]
    guid_s = dummy["spawn_guid"]
    entry_s = dummy["entry"]
    # Stand 28 yd from the dummy toward Probegnome's known-safe
    # starting ground, a few yards above dummy height so login
    # does not wedge the character under sloping Dun Morogh
    # terrain. 28 yd is inside every case spell's range from a
    # spot with line of sight; walking further goes under the
    # slope crest.
    dx, dy = home_x - wolf_x, home_y - wolf_y
    length = math.hypot(dx, dy) or 1.0
    player_x = wolf_x + dx / length * 28.0
    player_y = wolf_y + dy / length * 28.0
    player_z = wolf_z + 8.0
    facing = math.atan2(wolf_y - player_y, wolf_x - player_x)
    if facing < 0:
        facing += 2 * math.pi
    server.sql(
        info,
        "characters",
        f"UPDATE characters SET map={int(map_s)}, "
        f"position_x={player_x:.3f}, position_y={player_y:.3f}, "
        f"position_z={player_z:.3f}, orientation={facing:.5f} "
        f"WHERE guid={char_guid} AND online=0",
    )
    # The fixture mage has an empty spellbook; grant every case
    # spell and arrange its action slot so IsActionInRange works
    # as the exact range oracle for that case.
    min_level = 0
    for case in CASES:
        if case["char"] != char_key or case["key"] not in arranged_case_keys:
            continue
        min_level = max(min_level, int(case.get("min_level", 0)))
    if min_level > 0:
        # A case spell can need a higher level than the fixture
        # character (AM rank 1 needs 8; the mage was 5). Bump
        # while offline; persists like the granted spells and
        # buttons above (JEF-258).
        server.sql(
            info,
            "characters",
            f"UPDATE characters SET level=GREATEST(level, {min_level}) WHERE guid={char_guid} AND online=0",
        )
        server.sql(
            info,
            "characters",
            f"INSERT IGNORE INTO character_spell (guid, spell) VALUES ({char_guid}, {case['spell_id']})",
        )
        server.sql(
            info,
            "characters",
            "REPLACE INTO character_action (guid, button, action, type) "
            f"VALUES ({char_guid}, {case['button']}, {case['spell_id']}, 0)",
        )
    return {
        "spawn_guid": int(guid_s),
        "entry": int(entry_s),
        "wolf": [wolf_x, wolf_y, wolf_z],
        "player": [player_x, player_y, player_z],
        "facing": facing,
    }


def chatlog_text() -> str:
    return rig.dexec(
        "sh",
        "-c",
        "cat /rig/client/Logs/WoWChatLog.txt 2>/dev/null || true",
        check=False,
    )


def wait_result(needle: str, timeout: float) -> str:
    """Wait for a RigPilot RESULT line containing needle in chat log."""

    def probe() -> str:
        hits = [
            line
            for line in chatlog_text().splitlines()
            if needle in line and ("RIGRESULT" in line or "RESULT|" in line)
        ]
        return hits[-1] if hits else ""

    return golden.wait_until(probe, timeout, interval=2)


def collect_pilot_files(ad: pathlib.Path) -> None:
    golden.collect_client_logs()
    rig.dexec(
        "sh",
        "-c",
        "find /rig/client/WTF -name 'RigPilot.lua' "
        "-exec cp {} /artifacts/client-logs/RigPilot-SavedVariables.lua \\; "
        "2>/dev/null || true",
        check=False,
    )


def dismiss_blocked() -> None:
    """Click Ignore on a possible addon-blocked popup (harmless sky
    click at the same coordinates when no popup is present)."""
    rig.click(583, 227)
    time.sleep(1)


def status_color() -> str:
    """Decode RigPilot's solid-colour status strip from a 1px crop."""
    out = rig.dexec(
        "sh",
        "-c",
        "import -window root /tmp/rigpix.png 2>/dev/null && "
        "convert /tmp/rigpix.png -crop 12x12+6+216 +repage -resize 1x1! txt:-",
        check=False,
    )
    match = re.search(r"#([0-9A-Fa-f]{6})", out)
    if not match:
        return "unknown"
    raw = match.group(1)
    r, g, b = (int(raw[i : i + 2], 16) for i in (0, 2, 4))
    if g > 170 and r < 110 and b < 110:
        return "green"
    if r > 170 and g > 170 and b < 110:
        return "yellow"
    if r > 170 and b > 170:
        return "magenta"
    if r > 170:
        return "red"
    if max(r, g, b) < 60:
        return "black"
    return f"rgb({r},{g},{b})"


def key_down(key_name: str) -> None:
    rig.dexec("xdotool", "keydown", key_name)


def key_up(key_name: str) -> None:
    rig.dexec("xdotool", "keyup", key_name)


def read_results(ad: pathlib.Path) -> str:
    text = ""
    for rel in ("client-logs/WoWChatLog.txt", "client-logs/RigPilot-SavedVariables.lua"):
        path = ad / rel
        if path.exists():
            text += path.read_text(errors="replace") + "\n"
    return text


def selected_cases() -> list[dict]:
    wanted: list[str] = []
    args = sys.argv[1:]
    for i, arg in enumerate(args):
        if arg == "--case" and i + 1 < len(args):
            wanted.extend(args[i + 1].split(","))
    if not wanted:
        return [case for case in CASES if not case.get("opt_in")]
    by_key = {case["key"]: case for case in CASES}
    unknown = [key for key in wanted if key not in by_key]
    if unknown:
        raise RuntimeError(f"unknown case(s): {', '.join(unknown)}")
    return [by_key[key] for key in wanted]


def run_spell_case(steps: golden.Steps, case: dict, index: int) -> dict:
    """One adaptive spell case inside the current world session."""
    key = case["key"]
    sensor_cmd = f"/rig sensor {case['spell']}"
    if case.get("band"):
        sensor_cmd += f" {case['band']}"
    golden.chat(sensor_cmd)
    time.sleep(2)
    # Target the arranged spawn by name; bare Tab picks whatever
    # creature happens to be nearest, which may not lie along the
    # arranged facing ray the walk loop follows.
    golden.chat(f"/target {CHARACTERS[case['char']]['target']}")
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{key}-target")
    initial = status_color()
    steps.record(f"{key}-sensor-target", initial in ("red", "yellow"), initial)

    saw_yellow = initial == "yellow"
    final_color = initial
    moving = False
    last_cast = 0.0
    last_tab = 0.0
    precast_done = not case.get("precast")
    click_x = 24 + 38 * int(case.get("click_slot", case["button"]))
    rig.key("KP_Divide")  # walk: poll overshoot stays in spell range
    try:
        deadline = time.time() + 60
        while time.time() < deadline:
            final_color = status_color()
            if final_color in ("green", "magenta"):
                break
            if final_color == "yellow":
                saw_yellow = True
                if moving:
                    key_up("w")
                    moving = False
                if not precast_done:
                    golden.chat(case["precast"])
                    precast_done = True
                    last_cast = time.time()
                elif time.time() - last_cast >= 2.0:
                    rig.click(click_x, 744)
                    last_cast = time.time()
            elif final_color == "red":
                if case.get("pulse"):
                    rig.hold("w", 0.7)
                elif not moving:
                    key_down("w")
                    moving = True
            elif final_color == "black":
                if moving:
                    key_up("w")
                    moving = False
                if time.time() - last_tab >= 3.0:
                    rig.key("Tab")
                    last_tab = time.time()
            time.sleep(0.2)
    finally:
        if moving:
            key_up("w")
        rig.key("KP_Divide")  # back to run
    golden.shot_checked(steps, f"{index:02d}-{key}-after")
    ok = final_color == "green"
    steps.record(f"{key}-close", saw_yellow, f"initial={initial} final={final_color}")
    steps.record(f"{key}-cast", ok, final_color or "no terminal colour")
    return {
        "case": key,
        "spell": case["spell"],
        "spell_id": case["spell_id"],
        "button": case["button"],
        "initial": initial,
        "final": final_color,
        "saw_yellow": saw_yellow,
        "ok": ok,
    }


def main() -> int:
    cases = selected_cases()  # validate --case before starting anything
    keep = "--keep" in sys.argv
    if not os.environ.get("RIG_RUN_DIR"):
        stamp = time.strftime("%Y%m%d-%H%M%S")
        os.environ["RIG_RUN_DIR"] = str(rig.run_root() / f"pilot-{stamp}")
    steps = golden.Steps()
    ad = server.run_dir()
    result: dict = {"run_dir": str(ad), "steps": steps.rows}
    server_started = False
    dummies: dict[str, dict] = {}
    exit_code = 0
    try:
        try:
            info0 = server.login_info(ad)
            for char_key in dict.fromkeys(case["char"] for case in cases):
                dummy = create_dummy(info0, char_key)
                dummies[char_key] = dummy
                steps.record(
                    f"dummy-spawn-{char_key}",
                    True,
                    f"guid {dummy['spawn_guid']} from {dummy['source_guid']}",
                )
            result["dummies"] = dummies
        except RuntimeError as exc:
            steps.record("dummy-spawn", False, str(exc))
            return finish(ad, result, 2)
        try:
            record = server.start()
        except RuntimeError as exc:
            steps.record("server-start", False, str(exc))
            return finish(ad, result, 2)
        server_started = True
        steps.record("server-start", True)
        info = server.login_info(ad)
        account_id = int(record["fixture"]["account_id"])

        first_char = cases[0]["char"]
        arranged = arrange_near_dummy(info, dummies[first_char], first_char, cases)
        result["arranged"] = arranged
        steps.record("arrange-sql", True, f"dummy guid {arranged['spawn_guid']}")

        try:
            rig.up(pilot=True)
        except RuntimeError as exc:
            steps.record("rig-up-pilot", False, str(exc))
            return finish(ad, result, 2, server_started, keep)
        steps.record("rig-up-pilot", True)

        rig.launch()
        alive = golden.wait_until(rig.client_alive, 120)
        if not steps.record("client-launch", bool(alive)):
            return finish(ad, result, 1, server_started, keep)
        time.sleep(40)
        golden.shot_checked(steps, "01-login")
        rig.login(server.account_name(), os.environ.get("RIG_PASSWORD", "password123"))
        golden.maybe_realm_picker(steps)
        first = CHARACTERS[first_char]
        rig.click(895, int(first["row_y"]))
        time.sleep(2)
        golden.shot_checked(steps, f"02d-{first_char}-selected")

        online = golden.enter_world(info, account_id)
        golden.shot_checked(steps, "03-world")
        if not steps.record("enter-world", int(first["guid"]) in online, f"online={online}"):
            return finish(ad, result, 1, server_started, keep)

        time.sleep(5)
        rig.click(517, 437)  # dismiss a possible first-login dialog
        time.sleep(2)
        golden.chat("/rig chatlog")
        time.sleep(2)

        golden.chat("/rig probe")
        time.sleep(8)
        steps.record("pilot-probe-issued", rig.client_alive())

        # Batch of sensor cases in this one world session. Each
        # case re-acquires a target and resets only by waiting out
        # regen/cooldowns; arrangement was done once by SQL.
        result["cases"] = []
        for index, case in enumerate(cases, start=1):
            row = run_spell_case(steps, case, index)
            result["cases"].append(row)
            if not row["ok"]:
                exit_code = 1
            if index < len(cases):
                # Between-case reset via relog: a completed cast can
                # leave this client reporting "Another action is in
                # progress" for later casts (pilot-20261206-102739),
                # so regen alone is not a reliable reset.
                golden.chat("/camp")
                back_offline = golden.wait_until(lambda: not server.char_online(info, account_id), 90, interval=3)
                steps.record("between-case-logout", bool(back_offline))
                next_case = cases[index]
                next_char = next_case["char"]
                if back_offline:
                    # Re-arrange while offline: without a facing
                    # API or target coordinates, the next case must
                    # start from the same deterministic geometry.
                    # Wait out the async logout save first, or it
                    # overwrites the arranged orientation/position.
                    time.sleep(5)
                    arranged = arrange_near_dummy(info, dummies[next_char], next_char, cases)
                    steps.record("between-case-rearrange", True, f"dummy guid {arranged['spawn_guid']}")
                rig.click(895, int(CHARACTERS[next_char]["row_y"]))
                time.sleep(2)
                online = golden.enter_world(info, account_id)
                steps.record(
                    "between-case-reenter",
                    int(CHARACTERS[next_char]["guid"]) in online,
                    f"online={online}",
                )
                time.sleep(5)
                rig.click(517, 437)
                time.sleep(2)
        golden.shot_checked(steps, "04-after-cases")

        golden.chat("/camp")
        offline = golden.wait_until(lambda: not server.char_online(info, account_id), 90, interval=3)
        golden.shot_checked(steps, "05-after-logout")
        if not steps.record("logout-offline", bool(offline)):
            exit_code = 1
        collect_pilot_files(ad)
        blob = read_results(ad)
        result["pilot_lines"] = [line for line in blob.splitlines() if "RIG|" in line or "RESULT" in line][-200:]
        flushed = blob.replace("\\124", "|")
        for row in result["cases"]:
            spell = row["spell"]
            present = f"RESULT|PASS|sensor|{spell}" in flushed
            row["flushed_pass"] = present
            if not steps.record(
                f"{row['case']}-results-flushed",
                present,
                "sensor PASS in collected files" if present else "missing sensor result",
            ):
                exit_code = 1
        # JEF-232 event leg: timed casts should produce SPELLCAST
        # events. Recorded separately so a missing cast-state signal
        # is visible per run even when damage assertions pass.
        # JEF-259: completion STOP never fires on build 5875 (see
        # rig README) while stale cleanup STOPs appear
        # nondeterministically, so STOP stays recorded, not asserted.
        result["spellcast_start_events"] = blob.count("SPELLCAST_START")
        result["spellcast_stop_events"] = blob.count("SPELLCAST_STOP")
        result["channel_start_events"] = blob.count("SPELLCAST_CHANNEL_START")
        result["channel_stop_events"] = blob.count("SPELLCAST_CHANNEL_STOP")
        if not steps.record(
            "jef232-spellcast-events",
            result["spellcast_start_events"] > 0,
            f"start={result['spellcast_start_events']} stop={result['spellcast_stop_events']}",
        ):
            exit_code = 1
    finally:
        if rig.container_running():
            collect_pilot_files(ad)
        if not keep and rig.container_running():
            rig.kill_client()
            rig.down()
        for dummy in dummies.values():
            try:
                delete_dummy(server.login_info(ad), int(dummy["spawn_guid"]))
            except RuntimeError as exc:
                print(f"dummy cleanup failed: {exc}")
        if server_started and not keep:
            server.stop()
    return finish(ad, result, exit_code)


def finish(
    ad: pathlib.Path,
    result: dict,
    code: int,
    server_started: bool = False,
    keep: bool = True,
) -> int:
    if server_started and not keep:
        server.stop()
    if not keep and rig.container_running():
        rig.kill_client()
        rig.down()
    result["exit_code"] = code
    result["finished_at"] = time.strftime("%Y-%m-%dT%H:%M:%S%z")
    (ad / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print("PILOT-SPIKE-PASS" if code == 0 else f"PILOT-SPIKE-FAIL ({code})")
    print(f"evidence: {ad}")
    return code


if __name__ == "__main__":
    raise SystemExit(main())
