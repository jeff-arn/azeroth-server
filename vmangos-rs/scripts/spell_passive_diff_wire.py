#!/usr/bin/env python3
"""Wire leg for JEF-37 passive differentials (talent passives).

One login per passive: seed the class fixture WITHOUT the audited rank,
snapshot update fields (WITHOUT), learn the rank over the real wire with
CMSG_LEARN_TALENT, snapshot again (WITH), diff. Imported by
spell_passive_diff.py `--class`; never run standalone against audited files.
"""

from __future__ import annotations

import json
import pathlib
import struct
import sys
import time

sys.path.insert(0, str(__import__("pathlib").Path(__file__).resolve().parent))

import spell_campaign as sc  # noqa: E402
import spell_passive_diff as pd  # noqa: E402
import two_client_smoke as smoke  # noqa: E402

CMSG_LEARN_TALENT = 593
SMSG_LEARNED_SPELL = 299

# No free-point drift: seed-minus-target frees exactly the removed rank cost.
MAX_LEG_SECONDS = 90


def drain(driver, seconds: float) -> list[tuple[int, bytes]]:
    """Poll the socket, feeding the driver; return raw packets seen."""
    seen: list[tuple[int, bytes]] = []
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        for op, body in driver.poll(0.5):
            seen.append((op, body))
    return seen


def snapshot_values(driver, guid: int) -> dict[int, int]:
    obj = driver.world.get(guid)
    assert obj is not None, "player object missing from WorldState"
    return dict(obj.values)


def run_one(
    class_name: str, item: dict, seed_all: list[int], account: str, account_id: int, guid: int, names: dict[int, str]
) -> dict:
    """With/without differential for one talent passive. Returns result row."""
    from spell_passive_diff import (  # noqa: PLC0415
        aura_slots_containing,
        diff_snapshots,
    )

    target = item["spell_id"]
    pos = item["talent"]
    talent_id, rank = pos["talent_id"], pos["rank"]
    seed = [s for s in seed_all if s != target]
    assert len(seed) == len(seed_all) - 1, f"{target} not in class seed"
    row = {
        "class": class_name,
        "spell_id": target,
        "name": item["name"],
        "bucket": item["bucket"],
        "auras": item["auras"],
        "talent_id": talent_id,
        "talent_rank": rank,
    }

    def leg_once() -> dict:
        sc.seed_character(guid, seed, pos=sc.CASTER_POS, hunter_pet=(class_name == "Hunter"))
        if class_name == "Hunter":
            sc.seed_hunter_gear(guid)
        if class_name == "Warrior":
            sc.seed_warrior_gear(guid)
        if class_name in ("Mage", "Priest"):
            sc.seed_caster_gear(guid)
        client, driver = sc.login_as(account, account_id, guid)
        try:
            drain(driver, 2.0)
            without = snapshot_values(driver, guid)
            if target in without.values():
                return {
                    **row,
                    "verdict": "BLOCKED",
                    "reason": "contaminated-baseline",
                    "evidence": f"spell {target} already present in update fields before learning",
                }
            client.send_packet(CMSG_LEARN_TALENT, struct.pack("<II", talent_id, rank))
            seen = drain(driver, 8.0)
            learned_wire = any(op == SMSG_LEARNED_SPELL for op, _ in seen)
            with_ = snapshot_values(driver, guid)
            aura_slots = aura_slots_containing(with_, target)
            deltas = diff_snapshots(without, with_, names)
            pretty = [
                {"field": d["field"], "name": d["name"], "without": d["without"], "with": d["with"]} for d in deltas
            ]
            if deltas:
                return {
                    **row,
                    "verdict": "PASS",
                    "evidence": f"learned_wire={learned_wire} aura_slots={aura_slots}",
                    "deltas": pretty,
                    "aura_latched": bool(aura_slots),
                }
            if aura_slots:
                return {
                    **row,
                    "verdict": "PASS",
                    "evidence": f"learned_wire={learned_wire} aura latched at {aura_slots} "
                    f"(spellmod/proc aura; no flat field change expected; "
                    f"precise delta is JEF-38)",
                    "deltas": pretty,
                    "aura_latched": True,
                }
            if not learned_wire:
                return {
                    **row,
                    "verdict": "BLOCKED",
                    "reason": "learn-rejected",
                    "evidence": "no SMSG_LEARNED_SPELL after CMSG_LEARN_TALENT "
                    "(points/row/dependency gate?); no field change",
                    "deltas": pretty,
                    "aura_latched": False,
                }
            return {
                **row,
                "verdict": "FAIL",
                "reason": "no-effect",
                "evidence": "SMSG_LEARNED_SPELL seen but no aura latch and no field delta; engine fix candidate",
                "deltas": pretty,
                "aura_latched": False,
            }
        finally:
            smoke.logout(client, f"passive-diff-{target}")

    first = leg_once()
    # Retry at most once on the same failure before reporting. A rejected
    # learn (no SMSG_LEARNED_SPELL: points/row/dependency gate) is
    # deterministic, not transient, so it is reported without a retry.
    if first["verdict"] in ("FAIL", "BLOCKED") and first.get("reason") not in (
        "contaminated-baseline",
        "learn-rejected",
    ):
        time.sleep(1.0)
        second = leg_once()
        second["retried"] = True
        second["first_attempt"] = {k: first.get(k) for k in ("verdict", "reason", "evidence")}
        return second
    return first


def run_class_diffs(class_name: str, only: list[int] | None) -> int:
    table = pd.load_spell_table()
    talent_pos = pd.load_talent_positions()
    names = pd.load_field_names()
    inv = [p for p in pd.audited_passives() if p["class"] == class_name]
    if only:
        inv = [p for p in inv if p["spell_id"] in only]
    # Attach DBC category + talent position.
    work = []
    skipped = []
    for item in inv:
        rec = table.get(item["spell_id"])
        if rec is None:
            skipped.append(
                {
                    **item,
                    "verdict": "BLOCKED",
                    "reason": "missing-template",
                    "evidence": "spell absent from spell_template at bench build",
                }
            )
            continue
        summary = pd.spell_summary(item["spell_id"], rec)
        cat = pd.categorize(summary)
        pos = talent_pos.get(item["spell_id"])
        if pos is None:
            skipped.append(
                {
                    **item,
                    "verdict": "BLOCKED",
                    "reason": "non-talent-special",
                    "evidence": f"no Talent.dbc position; phase-2 targeted leg; auras={cat['auras']}",
                }
            )
            continue
        work.append({**item, **cat, "talent": pos})

    # Rotation-aware seeds: each passive runs against the seed of the matrix
    # backing the result file where its PASSIVE-VERIFIED row lives.
    mapping = pd.manifest_matrix_map()
    groups: dict[str, tuple[dict, list[int]]] = {}
    default_doc = sc.matrix_doc_for(class_name)
    default_seed = sc.seed_spells_for(class_name, default_doc)
    for item in work:
        matrix_path = pd.matrix_for_source(item["source"], mapping)
        if matrix_path is None or matrix_path in groups:
            continue
        doc = json.loads(pathlib.Path(matrix_path).read_text())
        groups[matrix_path] = (doc, sc.seed_spells_for(class_name, doc))
    try:
        account = sc.CLASS_ACCOUNT[class_name]
        char_name = sc.CLASS_CHAR[class_name]
    except KeyError:
        print(f"passive-diff {class_name}: no §2 fixture", file=sys.stderr)
        return 2
    guid = sc.guid_of(char_name)
    account_id = int(smoke.sql_scalar("realmd", f"SELECT id FROM account WHERE username='{account}'"))
    out_path = pd.EVIDENCE_DIR / f"results-{class_name}-passive-diff.jsonl"

    def emit(res: dict) -> None:
        with open(out_path, "a") as fh:
            fh.write(json.dumps(res) + "\n")
        print(
            f"ROW {class_name} {res['spell_id']} {res.get('name')}: "
            f"{res['verdict']} | {res.get('reason', '')} {res.get('evidence', '')}"
        )

    def seed_for(item: dict) -> list[int]:
        # Primary: rebuild the audited seed from the run's own artifacts
        # (result rows + the manifest's historical talent build). This is
        # immune to post-audit matrix regeneration (Druid balance lost
        # 16820/16825/16847/16901 from its on-disk matrix seed).
        assert item["source"].startswith("results-") and item["source"].endswith(".jsonl")
        stem = item["source"][len("results-") : -len(".jsonl")]
        spells = pd.result_row_spells(item["source"], class_name)
        historic = pd.manifest_talent(stem)
        if historic is not None:
            known, required = historic
            spells |= set(known) | set(required)
        spells |= set(sc.SETUP_SPELLS.get(class_name, ()))
        if item["spell_id"] in spells:
            return sorted(spells)
        # Fallback: regenerated-matrix seed (pre-manifest behavior).
        matrix_path = pd.matrix_for_source(item["source"], mapping)
        if matrix_path is not None and matrix_path in groups:
            return groups[matrix_path][1]
        return default_seed

    def leg() -> None:
        results: list[dict] = []
        # Fresh namespaced artifact per run (audited files untouched).
        if out_path.exists():
            out_path.unlink()
        sc.acquire_lock()
        try:
            for item in work:
                try:
                    res = run_one(class_name, item, seed_for(item), account, account_id, guid, names)
                except Exception as exc:  # noqa: BLE001
                    res = {k: item.get(k) for k in ("class", "spell_id", "name")}
                    res.update(
                        {"verdict": "BLOCKED", "reason": "harness-error", "evidence": f"{type(exc).__name__}: {exc}"}
                    )
                results.append(res)
                emit(res)
        finally:
            sc.release_lock()
        for res in skipped:
            results.append(res)
            emit(res)
        counts: dict[str, int] = {}
        for res in results:
            counts[res["verdict"]] = counts.get(res["verdict"], 0) + 1
        print(f"passive-diff {class_name}: {len(results)} rows, {json.dumps(counts, sort_keys=True)}")

    sc.run_leg_with_log(class_name, leg, label="-passive-diff")
    return 0
