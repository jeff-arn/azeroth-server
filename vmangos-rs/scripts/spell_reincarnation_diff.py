#!/usr/bin/env python3
"""JEF-37 Reincarnation (20608) death differential: JustDied res-spell save.

Fork: on death `Player::JustDied` saves `GetResurrectionSpellId()` into
`PLAYER_SELF_RES_SPELL` (`Player.cpp:1507-1537`); with 20608 known, 21169
off cooldown, and an ankh (17030) in bags the Shamam resolves 21169
(`Player.cpp:19692`), and the release dialog offers Reincarnate
(`SpellHandler.cpp:524` accept path).

Method per leg: seed the enhance fixture with/without 20608 in the book
(plus an ankh), set 5 hp next to a proximity-aggro trogg, login, wait for
death over the real wire, read PLAYER_SELF_RES_SPELL (1224), logout as
ghost. Engine has no 20608/21169 references, so both legs are expected to
read 0 — the failing-first record for the missing JustDied save path.

Artifacts (namespaced; audited files are never overwritten):
  docs/.../spell-campaign/results-Shaman-reincarnation.jsonl
  docs/.../spell-campaign/run-Shaman-reincarnation.log

Usage:
  spell_reincarnation_diff.py --self-test   # offline checks, no server needed
  spell_reincarnation_diff.py --run         # wire legs (needs bench 127.0.0.1:18099)
"""

from __future__ import annotations

import argparse
import json
import sys
import time

REPO_ROOT = __import__("pathlib").Path(__file__).resolve().parents[2]
SCRIPT_DIR = __import__("pathlib").Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))

import spell_campaign as sc  # noqa: E402
import spell_passive_diff as pd  # noqa: E402
import two_client_smoke as smoke  # noqa: E402

SELF_RES_FIELD = 1224  # PLAYER_SELF_RES_SPELL
REINCARNATION = 20608
SELF_REZ_SPELL = 21169
ANKH = 17030
ANKH_GUID = 909001
# Proximity-aggro trogg spots (death_wire_probe KILL_SPOTS, entry 707).
TROGG_SPOTS = [
    (-6324.98, 294.269, 379.937),
    (-6303.39, 270.471, 380.585),
    (-6331.14, 268.768, 380.622),
]


def run_self_test() -> int:
    names = pd.load_field_names()
    assert names[SELF_RES_FIELD].split("|")[0] == "PLAYER_SELF_RES_SPELL", names[SELF_RES_FIELD]
    print("SELFTEST reincarnation ok: res field pin holds")
    print("SPELL-REINCARNATION-SELFTEST-PASS")
    return 0


def grant_ankh(guid: int) -> None:
    for stmt in (
        f"DELETE FROM character_inventory WHERE guid={guid} AND bag=0 AND slot=23",
        f"DELETE FROM item_instance WHERE guid={ANKH_GUID}",
        "INSERT INTO item_instance (guid, item_id, owner_guid, count, enchantments) VALUES "
        f"({ANKH_GUID}, {ANKH}, {guid}, 1, '')",
        "INSERT INTO character_inventory (guid, bag, slot, item_guid, item_id) VALUES "
        f"({guid}, 0, 23, {ANKH_GUID}, {ANKH})",
    ):
        smoke.sql_scalar("characters", stmt)


def base_seed() -> list[int]:
    historic = pd.manifest_talent("Shaman")
    assert historic is not None, "enhance manifest build missing"
    known, required = historic
    spells = set(known) | set(required) | {REINCARNATION}
    spells |= set(sc.SETUP_SPELLS.get("Shaman", ()))
    talent_pos = pd.load_talent_positions()
    used = sum(talent_pos[s]["rank"] + 1 for s in spells if s in talent_pos)
    assert used == 51, f"talent accounting used={used}, want 51"
    return sorted(spells)


def wait_dead(driver, timeout_per_spot: float = 30.0) -> bool:
    """Walk the trogg spots waiting for proximity aggro to finish the 5hp
    fixture. One spot may hold a dead/evading trogg; the route covers that."""
    if driver.self_health() == 0:
        return True
    for x, y, z in TROGG_SPOTS:
        driver.walk_to(x, y, z)
        deadline = time.monotonic() + timeout_per_spot
        while time.monotonic() < deadline:
            if driver.self_health() == 0:
                return True
            driver.poll(0.5)
    return driver.self_health() == 0


def run_one_leg(account: str, account_id: int, guid: int, seed: list[int], label: str, with_reinc: bool) -> dict:
    sc.seed_character(guid, seed, pos=sc.CASTER_POS)
    if with_reinc:
        grant_ankh(guid)
    x0, y0, z0 = TROGG_SPOTS[0]
    smoke.sql_scalar(
        "characters",
        f"UPDATE characters SET health=5, position_x={x0}, "
        f"position_y={y0}, position_z={z0}, online=0 WHERE guid={guid}",
    )
    smoke.sql_scalar("characters", f"DELETE FROM corpse WHERE player_guid={guid}")
    client, driver = sc.login_as(account, account_id, guid)
    try:
        died = wait_dead(driver)
        values = dict(driver.world.get(guid).values) if driver.world.get(guid) else {}
        res_value = values.get(SELF_RES_FIELD, 0)
        if not died:
            return {
                "label": label,
                "verdict": "BLOCKED",
                "reason": "survived",
                "evidence": "trogg did not kill the 5hp fixture",
                "self_res_spell": res_value,
            }
        if with_reinc and res_value == SELF_REZ_SPELL:
            return {
                "label": label,
                "verdict": "PASS",
                "evidence": f"PLAYER_SELF_RES_SPELL={res_value} with 20608+ankh",
                "self_res_spell": res_value,
            }
        return {
            "label": label,
            "verdict": "FAIL",
            "reason": "no-effect",
            "evidence": f"PLAYER_SELF_RES_SPELL={res_value} (want {SELF_REZ_SPELL} with 20608+ankh); "
            "engine lacks the JustDied resurrection-spell save "
            "(fork Player.cpp:1507-1537,GetResurrectionSpellId:19692)",
            "self_res_spell": res_value,
        }
    finally:
        smoke.logout(client, f"reincarnation-{label}")


def run_reincarnation() -> int:
    account = sc.CLASS_ACCOUNT["Shaman"]
    char_name = sc.CLASS_CHAR["Shaman"]
    guid = sc.guid_of(char_name)
    account_id = int(smoke.sql_scalar("realmd", f"SELECT id FROM account WHERE username='{account}'"))
    out_path = pd.EVIDENCE_DIR / "results-Shaman-reincarnation.jsonl"
    full = base_seed()
    assert REINCARNATION in full

    def leg() -> None:
        if out_path.exists():
            out_path.unlink()
        sc.acquire_lock()
        try:
            for label, seed, with_reinc in [
                ("with-reincarnation", full, True),
                ("without-reincarnation", [s for s in full if s != REINCARNATION], False),
            ]:
                try:
                    res = run_one_leg(account, account_id, guid, seed, label, with_reinc)
                except Exception as exc:  # noqa: BLE001
                    res = {
                        "label": label,
                        "verdict": "BLOCKED",
                        "reason": f"harness-error: {type(exc).__name__}: {exc}",
                    }
                res["class"] = "Shaman"
                res["spell_id"] = REINCARNATION
                with open(out_path, "a") as fh:
                    fh.write(json.dumps(res) + "\n")
                print(
                    f"ROW Shaman reincarnation {label}: {res['verdict']} | "
                    f"{res.get('reason', '')} {res.get('evidence', '')}"
                )
        finally:
            sc.release_lock()

    sc.run_leg_with_log("Shaman", leg, label="-reincarnation")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return run_self_test()
    if args.run:
        return run_reincarnation()
    parser.print_usage(sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
