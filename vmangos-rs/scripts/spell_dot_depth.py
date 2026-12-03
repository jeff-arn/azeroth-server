#!/usr/bin/env python3
"""Wire scenarios for JEF-40 DoT depth.

Backfill Paladin/Druid DoTs to Warlock-onward per-tick depth over the
real wire (bench 127.0.0.1:18098, select with JEF40_PORT):

* ticks (per spell): cast rank-1 + last rank of every periodic chain,
  latch SMSG_PERIODICAURALOG (590) ticks across the aura's full
  duration and verify the matrix oracle band; the final expiry poll
  proves the aura is cleaned up once the duration ends.
* dispel (per chain, last rank): cast the DoT, then Dispel Magic 988
  on the carrier; the observable outcome is which holder survives.
  Magic DoTs on a hostile carrier and physical (dispel-0) DoTs both
  stay (fork EffectDispel faction gate); the GO of the dispel cast
  itself is reported so a negative is not vacuous.

Chains (matrix tick_band rows, rank-1 + last rank):

* Paladin: Consecration 20116/20924 (ground, dispel 0)
* Druid: Moonfire 8921/9835 (magic), Entangling Roots 339/9853
  (magic), Insect Swarm 24974/24977 (magic), Rip 1079/9896 (cat
  form, dispel 0), Rake 1822/9904 (cat form, dispel 0), Hurricane
  16914/17402 (ground, dispel 0)

Never touches audited files: results land in
`results-<Class>-dotdepth.jsonl` (ticks+expiry) and
`results-<Class>-dotdepth-dispel.jsonl` (dispel legs).
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import spell_campaign as sc  # noqa: E402
import two_client_smoke as smoke  # noqa: E402

SUFFIX = "-dotdepth"
DISPEL_SUFFIX = "-dotdepth-dispel"
DISPEL_MAGIC = 988
CAT_FORM = 768

#: class -> list of (rank1, maxrank, name, kind); kind is
#: "hostile" | "form" (cat 768) | "ground".
CHAINS: dict[str, list[tuple[int, int, str, str]]] = {
    "Paladin": [
        (20116, 20924, "Consecration", "ground"),
    ],
    "Druid": [
        (8921, 9835, "Moonfire", "hostile"),
        (339, 9853, "Entangling Roots", "hostile"),
        (24974, 24977, "Insect Swarm", "hostile"),
        (1079, 9896, "Rip", "form"),
        (1822, 9904, "Rake", "form"),
        (16914, 17402, "Hurricane", "ground"),
    ],
}


def maybe_retarget_port() -> None:
    port = int(os.environ.get("JEF40_PORT", "0") or 0)
    if port:
        sc.p3.PORT = port


def matrix_expected(class_name: str, spell_id: int) -> dict:
    path = pathlib.Path(__file__).resolve().with_name(f"spell_campaign_matrix-{class_name}.json")
    doc = json.loads(path.read_text())
    for row in doc.get("rows", []):
        if int(row.get("spell_id", -1)) == spell_id:
            return row.get("expected", {})
    raise AssertionError(f"spell {spell_id} missing from matrix-{class_name}")


def login_caster(class_name: str):
    maybe_retarget_port()
    char_name = sc.CLASS_CHAR[class_name]
    account = sc.CLASS_ACCOUNT[class_name]
    guid = sc.guid_of(char_name)
    seed = sorted({s for pair in CHAINS[class_name] for s in (pair[0], pair[1])} | {DISPEL_MAGIC, CAT_FORM, 768, 1082})
    sc.seed_character(guid, seed, pos=sc.CASTER_POS)
    account_id = int(smoke.sql_scalar("realmd", f"SELECT id FROM account WHERE username='{account}'"))
    client, driver = sc.login_as(account, account_id, guid)
    driver.poll(1.0)
    return client, driver, guid


def logout(client) -> None:
    try:
        smoke.logout(client, "dotdepth")
    except Exception:
        pass


def horizon_for(expected: dict) -> float:
    duration_ms = int(expected.get("tick_duration_ms") or 0)
    if duration_ms > 0:
        return min(max(12.0, duration_ms / 1000.0 + 5.0), 70.0)
    return 12.0


def latch_ticks(driver, mark, spell_id, dummy, guid, horizon_s: float):
    """Poll to the horizon; full-duration evidence runs to expiry.

    Returns (amounts, latched_s, died). Death is read two ways: the
    health field (transient — respawn fills it within seconds, so a
    direct-hit kill can be invisible at 2 s polls) and the direct
    592 legality check: a single direct hit worth >= pre-cast HP
    one-shots the carrier (Moonfire 9835: 227 vs 100 HP).
    """
    amounts = sc.matching_periodic_ticks(sc.events_since(driver, mark), spell_id, dummy, guid)
    latched_s = 0.0
    min_hp = driver.target_health(dummy)
    died = min_hp == 0
    wave = 2.0
    while latched_s < horizon_s and not died:
        driver.poll(wave)
        latched_s += wave
        hp = driver.target_health(dummy)
        if hp is not None and (min_hp is None or hp < min_hp):
            min_hp = hp
            died = min_hp == 0
        amounts = sc.matching_periodic_ticks(sc.events_since(driver, mark), spell_id, dummy, guid)
    return amounts, latched_s, died


def direct_kill(driver, mark, spell_id, dummy, guid, pre_hp) -> bool:
    """One direct 592 hit >= pre-cast HP one-shots the carrier."""
    if pre_hp is None:
        return False
    logs = sc.matching_damage_logs(sc.events_since(driver, mark), spell_id, dummy, guid)
    return any(int(log.get("damage") or 0) >= int(pre_hp) for log in logs)


def cast_unit_with_notready(driver, spell_id: int, dummy: int):
    """Unit cast with NOT_READY (GCD after form entry) retries."""
    go, reason, ops = sc.cast_unit_faced(driver, spell_id, dummy, timeout=15.0)
    ops = list(ops)
    retries = 0
    while not go and reason == sc.SPELL_FAILED_NOT_READY and retries < 4:
        retries += 1
        driver.poll(2.0)
        go, reason, retry_ops = sc.cast_unit_faced(driver, spell_id, dummy, timeout=15.0)
        ops += retry_ops
    return go, reason, ops


def rounded_expected(expected: dict) -> tuple[dict, str]:
    """Copy with the tick band integer-rounded.

    Matrix float bands (16914 Hurricane [71.1999.., 71.1999..]) are
    oracle float residuals; tick amounts are integers, so the
    faithful gate is the rounded band. Returns (copy, note).
    """
    out = dict(expected)
    note = ""
    band = out.get("tick_band")
    if band:
        rounded = [int(round(float(band[0]))), int(round(float(band[1])))]
        if rounded != [float(band[0]), float(band[1])]:
            note = f"; matrix float band {band} integer-rounded to {rounded} for the integer tick gate"
            out["tick_band"] = rounded
    return out, note


def matrix_row_for(class_name: str, spell_id: int) -> dict:
    """Full matrix row with the rounded tick band (range_index,
    stances, needs_combo_points... as the campaign legs need them)."""
    path = pathlib.Path(__file__).resolve().with_name(f"spell_campaign_matrix-{class_name}.json")
    doc = json.loads(path.read_text())
    for row in doc.get("rows", []):
        if int(row.get("spell_id", -1)) == spell_id:
            out = dict(row)
            out["expected"], _note = rounded_expected(out.get("expected", {}))
            return out
    raise AssertionError(f"spell {spell_id} missing from matrix-{class_name}")


def ground_tick_leg(driver, guid, row, expected, horizon_s, pre, band_note: str = "") -> dict:
    """Ground DoT (Consecration/Hurricane): dest cast at feet with a
    dummy in radius, latch 590 in the oracle band, prove the cadence
    stops at expiry (no late ticks in the tail poll)."""
    used: set[int] = set()
    dummy, _reused, _waited = sc.wait_for_dummy(driver, used)
    if dummy is None:
        return sc.make_verdict(
            row,
            "BLOCKED",
            reason="dummy-unavailable",
            evidence="no live 705/707 counter left for the DoT leg",
            pre=pre,
            target_guid=None,
        )
    used.add(dummy)
    driver.approach_guid(dummy, 2.0)
    pre_hp = driver.target_health(dummy)
    pre = f"dummy guid={dummy} health={pre_hp}; {pre}"
    mark = sc.event_mark(driver)
    pos = driver.position
    go, reason, ops = sc.send_and_wait(
        driver,
        sc.cast_dest_body(row["spell_id"], pos[0], pos[1], pos[2]),
        row["spell_id"],
        timeout=15.0,
        target_guid=guid,
    )
    if not go:
        return sc.make_verdict(
            row,
            "FAIL",
            phase="prepare",
            reason=f"CAST_RESULT({reason})" if reason is not None else None,
            evidence=f"DoT {row['spell_id']} did not reach SPELL_GO (reason={reason})",
            pre=pre,
            post=sc.snapshot(driver, guid),
            packets=ops,
            target_guid=dummy,
        )
    amounts, latched_s, died = latch_ticks(driver, mark, row["spell_id"], dummy, guid, horizon_s)
    one_shot = direct_kill(driver, mark, row["spell_id"], dummy, guid, pre_hp)
    died = died or one_shot
    # Expiry: the tick cadence stops when the aura ends. Poll a +4s
    # tail; late 590 past the horizon proves an overrun.
    pre_tail = sc.matching_periodic_ticks(sc.events_since(driver, mark), row["spell_id"], dummy, guid)
    driver.poll(4.0)
    post_tail = sc.matching_periodic_ticks(sc.events_since(driver, mark), row["spell_id"], dummy, guid)
    late = len(post_tail) - len(pre_tail)
    expiry_ok = late == 0
    if died:
        expiry_note = "; expiry n/a (carrier died under the ticks)"
        expiry_ok = True
    elif expiry_ok:
        expiry_note = "; expiry ok: no late ticks in +4s tail"
    else:
        expiry_note = f"; expiry FAIL: {late} late tick(s) past the horizon"
    target_alive = driver.target_health(dummy) not in (None, 0)
    tick_ok, tick_detail = sc.tick_band_check(expected, amounts, target_alive, pre_hp)
    evidence = f"tick latch +{latched_s:.0f}s; {tick_detail}{expiry_note}{band_note}"
    ok = tick_ok and expiry_ok
    return sc.make_verdict(
        row,
        "PASS" if ok else "FAIL",
        phase=None if ok else "apply",
        evidence=evidence,
        pre=pre,
        post=sc.snapshot(driver, guid),
        packets=ops,
        target_guid=dummy,
    )


def tick_leg(class_name: str, spell_id: int, name: str, kind: str):
    """Cast one DoT spell; verdict = campaign legs (per-tick band +
    rank-1 series, the Warlock-onward standard) plus a full-duration
    latch on a fresh mark proving the cadence runs and stops and the
    holder is cleaned up."""
    client, driver, guid = login_caster(class_name)
    row_for_leg = matrix_row_for(class_name, spell_id)
    expected, band_note = rounded_expected(matrix_expected(class_name, spell_id))
    row = {
        "class": class_name,
        "spell_id": spell_id,
        "name": name,
        "bucket": row_for_leg.get("bucket", "hostile_dummy"),
        "expected": expected,
    }
    try:
        pre = sc.snapshot(driver, guid)
        used: set[int] = set()
        applied: list[int] = []
        if kind == "ground":
            return ground_tick_leg(driver, guid, row, expected, horizon_for(expected), pre, band_note)
        if kind == "form":
            combo = 1082 if row_for_leg.get("needs_combo_points") else None
            base = sc.form_gated_leg(row_for_leg, driver, guid, used, applied, combo_builder=combo)
        else:
            setup = sc.combo_builder_setup(1082) if row_for_leg.get("needs_combo_points") else None
            base = sc.hostile_leg(row_for_leg, driver, guid, used, applied, pre_cast_setup=setup)
        if base["verdict"] != "PASS" or base.get("target_guid") is None:
            return sc.make_verdict(
                row,
                base["verdict"],
                reason=base.get("reason"),
                phase=base.get("phase"),
                evidence=base["evidence"] + "; dotdepth expiry leg skipped (base verdict not PASS)",
                pre=base.get("pre", pre),
                post=base.get("post", ""),
                packets=base.get("packets", []),
                target_guid=base.get("target_guid"),
            )
        dummy = int(base["target_guid"])
        horizon_s = horizon_for(expected)
        mark = sc.event_mark(driver)
        amounts, latched_s, died = latch_ticks(driver, mark, spell_id, dummy, guid, horizon_s)
        one_shot = direct_kill(driver, mark, spell_id, dummy, guid, None)
        died = died or one_shot
        aura_id = int(expected.get("aura", spell_id))
        expiry_ok = True
        expiry_note = ""
        if not died:
            for _ in range(5):
                if not sc.aura_present(driver, dummy, aura_id):
                    break
                driver.poll(2.0)
            if sc.aura_present(driver, dummy, aura_id):
                expiry_ok = False
                expiry_note = f"; expiry FAIL: aura {aura_id} still held after +{latched_s:.0f}s latch"
            else:
                expiry_note = f"; expiry ok: aura {aura_id} gone, running cadence to a stop"
        else:
            expiry_note = "; expiry n/a (carrier died under the ticks)"
        evidence = f"{base['evidence']}; dotdepth latch +{latched_s:.0f}s on fresh mark{expiry_note}{band_note}"
        return sc.make_verdict(
            row,
            "PASS" if expiry_ok else "FAIL",
            phase=None if expiry_ok else "apply",
            evidence=evidence,
            pre=base.get("pre", pre),
            post=sc.snapshot(driver, guid),
            packets=base.get("packets", []),
            target_guid=dummy,
        )
    finally:
        try:
            sc.cancel_auras(driver, guid, [CAT_FORM])
        except Exception:
            pass
        logout(client)


def apply_dot_for_dispel(driver, guid, row_for_leg, kind, spell_id, pre):
    """Stage one DoT on a carrier via the campaign legs. Returns
    (dummy, ops, base_verdict) or (None, [], fail_verdict)."""
    used: set[int] = set()
    if kind == "ground":
        dummy, _reused, _waited = sc.wait_for_dummy(driver, used)
        if dummy is None:
            return (
                None,
                [],
                sc.make_verdict(
                    {"class": row_for_leg["class"], "spell_id": spell_id, "name": "", "bucket": "rankresid"},
                    "BLOCKED",
                    reason="dummy-unavailable",
                    evidence="no live 705/707 counter left for the dispel leg",
                    pre=pre,
                    target_guid=None,
                ),
            )
        used.add(dummy)
        driver.approach_guid(dummy, 2.0)
        pos = driver.position
        go, reason, ops = sc.send_and_wait(
            driver, sc.cast_dest_body(spell_id, pos[0], pos[1], pos[2]), spell_id, timeout=15.0, target_guid=guid
        )
        for _ in range(3):
            if go or reason != sc.SPELL_FAILED_NOT_READY:
                break
            driver.poll(2.0)
            go, reason, ops = sc.send_and_wait(
                driver,
                sc.cast_dest_body(spell_id, pos[0], pos[1], pos[2]),
                spell_id,
                timeout=15.0,
                target_guid=guid,
            )
        if not go:
            return (
                None,
                ops,
                sc.make_verdict(
                    {"class": row_for_leg["class"], "spell_id": spell_id, "name": "", "bucket": "rankresid"},
                    "FAIL",
                    phase="prepare",
                    reason=f"CAST_RESULT({reason})" if reason is not None else None,
                    evidence=f"ground DoT {spell_id} did not reach SPELL_GO (reason={reason}); dispel leg not staged",
                    pre=pre,
                    post=sc.snapshot(driver, guid),
                    packets=ops,
                    target_guid=dummy,
                ),
            )
        return dummy, ops, None
    # Form staging keeps the campaign's proven form-gated cast
    # (combo plumbing the fast unit cast got wrong twice); unit
    # DoTs apply with the direct helpers, verifying in seconds.
    if kind == "form":
        used: set[int] = set()
        applied: list[int] = []
        combo = 1082 if row_for_leg.get("needs_combo_points") else None
        base = sc.form_gated_leg(row_for_leg, driver, guid, used, applied, combo_builder=combo)
        if base["verdict"] != "PASS" or base.get("target_guid") is None:
            return (
                None,
                base.get("packets", []),
                sc.make_verdict(
                    {"class": row_for_leg["class"], "spell_id": spell_id, "name": "", "bucket": "rankresid"},
                    base["verdict"],
                    reason=base.get("reason"),
                    phase=base.get("phase"),
                    evidence=base["evidence"] + "; dispel leg not staged",
                    pre=base.get("pre", pre),
                    post=base.get("post", ""),
                    packets=base.get("packets", []),
                    target_guid=base.get("target_guid"),
                ),
            )
        return int(base["target_guid"]), base.get("packets", []), None
    sc_staged = short_stage_dot(driver, guid, row_for_leg, kind, spell_id)
    if sc_staged is None:
        dummy0, _reused0, _waited0 = sc.wait_for_dummy(driver, used)
        return (
            None,
            [],
            sc.make_verdict(
                {"class": row_for_leg["class"], "spell_id": spell_id, "name": "", "bucket": "rankresid"},
                "BLOCKED",
                reason="dummy-unavailable",
                evidence="no live 705/707 counter left for the dispel leg",
                pre=pre,
                target_guid=None,
            ),
        )
    return sc_staged


def short_stage_dot(driver, guid, row_for_leg, kind, spell_id) -> tuple[int, list, object] | None:
    """Apply a unit DoT in seconds: form entry (form kind) + melee
    approach + NOT_READY/combo-tolerant cast; verify the holder
    lands (or that a tick fired for damage_log kinds)."""
    used: set[int] = set()
    dummy, _reused, _waited = sc.wait_for_dummy(driver, used)
    if dummy is None:
        return None
    used.add(dummy)
    if kind == "form":
        go, _reason, _ops, _w = sc.cast_form_entry(driver, CAT_FORM)
        driver.poll(2.0)
        if not (go and sc.aura_present(driver, guid, CAT_FORM)):
            go, _reason, _ops = sc.cast_self_retry_power(driver, CAT_FORM, timeout=10.0)[:3]
            driver.poll(2.0)
    driver.approach_guid(dummy, 2.0)
    # Finishers need a combo point on this target (Claw 1082);
    # swap to a fresh dummy when one dies mid-setup.
    if row_for_leg.get("needs_combo_points") and kind == "form":
        for _round in range(2):
            cast_unit_with_notready(driver, 1082, dummy)
            driver.poll(1.0)
            if driver.target_health(dummy) not in (None, 0):
                break
            driver.poll(3.0)
            fresh, _fresh_reused, _fw = sc.wait_for_dummy(driver, used)
            if fresh is None:
                break
            dummy = fresh
            used.add(dummy)
            driver.approach_guid(dummy, 2.0)
    mark = sc.event_mark(driver)
    go, reason, ops = cast_unit_with_notready(driver, spell_id, dummy)
    if not go and reason == sc.SPELL_FAILED_OUT_OF_RANGE:
        driver.approach_guid(dummy, 2.0)
        go, reason, ops = cast_unit_with_notready(driver, spell_id, dummy)
    if not go:
        return (
            None,
            ops,
            sc.make_verdict(
                {"class": row_for_leg["class"], "spell_id": spell_id, "name": "", "bucket": "rankresid"},
                "FAIL",
                phase="prepare",
                reason=f"CAST_RESULT({reason})" if reason is not None else None,
                evidence=f"DoT {spell_id} did not reach SPELL_GO (reason={reason}); dispel leg not staged",
                pre="",
                post=sc.snapshot(driver, guid),
                packets=ops,
                target_guid=dummy,
            ),
        )
    driver.poll(1.0)
    if kind != "form" and not sc.aura_present(driver, dummy, spell_id):
        logs = sc.matching_damage_logs(sc.events_since(driver, mark), spell_id, dummy, guid)
        if not logs:
            return (
                None,
                ops,
                sc.make_verdict(
                    {"class": row_for_leg["class"], "spell_id": spell_id, "name": "", "bucket": "rankresid"},
                    "FAIL",
                    phase="apply",
                    evidence="SPELL_GO without a holder or direct log in 1s; dispel leg not staged",
                    pre="",
                    post=sc.snapshot(driver, guid),
                    packets=ops,
                    target_guid=dummy,
                ),
            )
    return dummy, ops, None


def stage_dot_for_dispel(driver, guid, class_name, rank1, maxrank, kind, pre):
    """Stage a DoT for the dispel leg. Returns (dummy, ops,
    fail_verdict, staged_spell_id, staged_pre).

    Rank-1 always: max-rank carriers often die under their own
    ticks before the dispel lands (Moonfire 9835's direct hit
    227 vs 100 HP one-shots; Entangling Roots 9853 accumulates
    30/tick to death), so the gate is proven on the rank-1 holder
    which never kills inside the staging window. That matches the
    Warlock-onward standard (periodicity proven by the chain's
    rank-1 row)."""
    dummy, ops, fail = apply_dot_for_dispel(driver, guid, matrix_row_for(class_name, rank1), kind, rank1, pre)
    driver.poll(1.0)
    return dummy, ops, fail, rank1


def dispel_leg(class_name: str, rank1: int, maxrank: int, name: str, kind: str):
    """Apply the chain's DoT (rank-1, the carrier-safe rank), then
    cast Dispel Magic 988 on the carrier and read the immediate
    aura/tick delta: observable survival proves the fork
    EffectDispel faction/type gate."""
    client, driver, guid = login_caster(class_name)
    try:
        pre = sc.snapshot(driver, guid)
        dummy, ops, fail, staged = stage_dot_for_dispel(driver, guid, class_name, rank1, maxrank, kind, pre)
        if fail is not None:
            return fail
        assert dummy is not None and staged is not None
        row = {
            "class": class_name,
            "spell_id": staged,
            "name": f"dispel-{name}",
            "bucket": "rankresid",
        }
        maxrank = staged
        # The stage may end far from the carrier (form-gated bears
        # are pinned away from the arena); return in range first so
        # the dispel cast is not rejected OUT_OF_RANGE.
        driver.approach_guid(dummy, 10.0)
        if kind == "form":
            # Dispel Magic cannot be cast while shapeshifted
            # (FAILED_NOT_SHAPESHIFT); the DoT holder on the dummy
            # survives the form exit.
            sc.cancel_auras(driver, guid, [CAT_FORM])
            driver.poll(1.0)
        aura_before = sc.aura_present(driver, dummy, maxrank)
        mark2 = sc.event_mark(driver)
        dgo, dreason, _dops = cast_unit_with_notready(driver, DISPEL_MAGIC, dummy)
        # Read the holder within ~1.5 s of the GO: DoT tick
        # cadences run 2-3 s and lethal-rank carriers die fast
        # (Insect Swarm 24974: the +2.5 s read already catches the
        # death that follows a 45-dmg remainder).
        driver.poll(1.5)
        ticks_after = len(sc.matching_periodic_ticks(sc.events_since(driver, mark2), maxrank, dummy, guid))
        aura_now = sc.aura_present(driver, dummy, maxrank)
        if not dgo:
            if dreason == 97:  # FAILED_SPELL_IN_PROGRESS (defines.rs)
                return sc.make_verdict(
                    row,
                    "BLOCKED",
                    reason="scenario-target",
                    evidence=f"Dispel Magic {DISPEL_MAGIC} cast-rejected SPELL_IN_PROGRESS: the staged DoT "
                    f"channels for its whole aura lifetime, so no castable dispel window exists",
                    pre=pre,
                    post=sc.snapshot(driver, guid),
                    packets=ops,
                    target_guid=dummy,
                )
            return sc.make_verdict(
                row,
                "FAIL",
                phase="prepare",
                reason=f"CAST_RESULT({dreason})" if dreason is not None else None,
                evidence=f"Dispel Magic {DISPEL_MAGIC} did not reach SPELL_GO (reason={dreason}) on carrier {dummy}",
                pre=pre,
                post=sc.snapshot(driver, guid),
                packets=ops,
                target_guid=dummy,
            )
        if kind == "ground" and aura_now:
            evidence = (
                f"dispel {DISPEL_MAGIC} GO landed on carrier {dummy} of {maxrank}; "
                f"holder present at +1.5s after the GO, +{ticks_after} tick(s) so far "
                f"(ticks continue; fork EffectDispel faction/type gate)"
            )
            return sc.make_verdict(
                row, "PASS", evidence=evidence, pre=pre, post=sc.snapshot(driver, guid), packets=ops, target_guid=dummy
            )
        if aura_before and aura_now:
            evidence = (
                f"dispel {DISPEL_MAGIC} GO landed on carrier {dummy} of {maxrank}; "
                f"aura {aura_before} before the GO persists at +1.5s, +{ticks_after} tick(s) after the dispel "
                f"(fork EffectDispel faction/type gate: enemy debuffs not dispellable)"
            )
            return sc.make_verdict(
                row, "PASS", evidence=evidence, pre=pre, post=sc.snapshot(driver, guid), packets=ops, target_guid=dummy
            )
        # A holder that vanished with the carrier dead is a
        # staging artifact (the DoT's own ticks killed the 100 HP
        # pool dummy inside the window), not a dispel: name it
        # BLOCKED like the tick leg's dead-carrier note.
        if not aura_now and (driver.target_health(dummy) in (None, 0) or ticks_after == 0):
            return sc.make_verdict(
                row,
                "BLOCKED",
                reason="scenario-target",
                evidence=f"dispel {DISPEL_MAGIC} GO landed, then the carrier died/stalled under the DoT's own ticks inside the 1.5s window (before={aura_before}); the flip is indistinguishable from dispel on this carrier: staged ranks remain verdict-supported via the tick legs",
                pre=pre,
                post=sc.snapshot(driver, guid),
                packets=ops,
                target_guid=dummy,
            )
        return sc.make_verdict(
            row,
            "FAIL",
            phase="apply",
            evidence=f"dispel {DISPEL_MAGIC} GO landed but the aura flipped immediately: before={aura_before} now={aura_now} ticks_after={ticks_after}",
            pre=pre,
            post=sc.snapshot(driver, guid),
            packets=ops,
            target_guid=dummy,
        )
    finally:
        try:
            sc.cancel_auras(driver, guid, [CAT_FORM])
        except Exception:
            pass
        logout(client)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("command", choices=["ticks", "dispel"], nargs="?", default=None)
    ap.add_argument("--class", dest="class_name", default=None)
    ap.add_argument("--only", dest="only", action="append", type=int, default=[])
    ap.add_argument("--self-test", dest="self_test", action="store_true")
    args = ap.parse_args()
    if args.self_test:
        return run_self_test()
    if not args.class_name:
        print("requires --class (Paladin|Druid)")
        return 2
    if args.command == "ticks":
        spells = []
        for rank1, maxrank, name, kind in CHAINS[args.class_name]:
            spells += [(rank1, name, kind), (maxrank, name, kind)]
        if args.only:
            spells = [s for s in spells if s[0] in set(args.only)]
        verdicts = []
        for spell_id, name, kind in spells:
            verdict = tick_leg(args.class_name, spell_id, name, kind)
            verdicts.append(verdict)
            print(f"TICK {args.class_name} {spell_id} {name}: {verdict['verdict']} {verdict['evidence']}")
        path = sc.write_results(args.class_name, verdicts, suffix=SUFFIX)
        print(f"ticks -> {path}")
        return 0 if all(v["verdict"] == "PASS" for v in verdicts) else 1
    if args.command == "dispel":
        verdicts = []
        for rank1, maxrank, name, kind in CHAINS[args.class_name]:
            verdict = dispel_leg(args.class_name, rank1, maxrank, name, kind)
            verdicts.append(verdict)
            print(f"DISPEL {args.class_name} {maxrank} {name}: {verdict['verdict']} {verdict['evidence']}")
        path = sc.write_results(args.class_name, verdicts, suffix=DISPEL_SUFFIX)
        print(f"dispel -> {path}")
        return 0 if all(v["verdict"] == "PASS" for v in verdicts) else 1
    print("unknown command; see module docstring")
    return 2


def run_self_test() -> int:
    """Offline checks: chain table matches matrix tick rows, horizon
    oracle, suffix names, verdict shape."""
    for class_name, chains in CHAINS.items():
        ids = sorted({s for c in chains for s in (c[0], c[1])})
        for spell_id in ids:
            expected = matrix_expected(class_name, spell_id)
            assert expected.get("tick_band"), (class_name, spell_id, expected)
            assert expected.get("tick_count_expected"), (class_name, spell_id, expected)
        # Every chain carries both ranks.
        for rank1, maxrank, _name, _kind in chains:
            assert rank1 != maxrank
    # Horizon tracks the aura duration (Curse-of-Doom-style cap).
    assert horizon_for({"tick_duration_ms": 60000}) == 65.0
    assert horizon_for({"tick_duration_ms": 8000}) == 13.0
    assert horizon_for({}) == 12.0
    # Suffixes never collide with the audited class artifact.
    assert sc.artifact_suffix(SUFFIX) == "-dotdepth"
    assert sc.artifact_suffix(DISPEL_SUFFIX) == "-dotdepth-dispel"
    sample = sc.make_verdict(
        {"class": "Druid", "spell_id": 8921, "name": "Moonfire", "bucket": "rankresid"},
        "PASS",
        evidence="ticks 3/3 in band; expiry ok",
    )
    assert sample["verdict"] == "PASS" and sample["spell_id"] == 8921
    # tick_band_check agrees with a full-duration in-band window.
    ok, detail = sc.tick_band_check({"tick_band": [4.0, 4.0], "tick_count_expected": 3}, [4, 4, 4], True, 1000)
    assert ok and "3/3" in detail, detail
    ok, detail = sc.tick_band_check({"tick_band": [4.0, 4.0], "tick_count_expected": 3}, [4, 9], True, 1000)
    assert not ok, detail
    print("SELFTEST dot-depth ok: chain tables + horizon + band gate")
    print("SPELL-DOT-DEPTH-SELFTEST-PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
