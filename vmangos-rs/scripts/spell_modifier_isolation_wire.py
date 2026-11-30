#!/usr/bin/env python3
"""Wire legs for JEF-38 modifier isolation (Improved-X deltas).

One measurement per talent spell: seed the class fixture WITHOUT the
talent, run scenario casts (WITHOUT), learn the talent over the real
wire with CMSG_LEARN_TALENT, run the same casts again (WITH), compare
the isolated delta against the fork-expected delta from the bench
`spell_template` row. Imported by spell_modifier_isolation.py
`--class`; never run standalone against audited files.

Port: default 18099 (tunnel/container bench). A native bench on
another port is selected with JEF38_PORT (the module retargets
p3.PORT/HOST before connecting).
"""

from __future__ import annotations

import json
import os
import pathlib
import select
import struct
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import spell_campaign as sc  # noqa: E402
import spell_modifier_isolation as mi  # noqa: E402
import spell_passive_diff as pd  # noqa: E402
import two_client_smoke as smoke  # noqa: E402

CMSG_LEARN_TALENT = 593
SMSG_LEARNED_SPELL = 299

# Fine poll for GO-latency legs (the stock send_and_wait polls at
# 250 ms, too coarse for -100 ms cast-time deltas).
FINE_POLL_S = 0.01
# Aura-expiry poll for duration legs.
EXPIRY_POLL_S = 0.5
# Cooldown-boundary recast cadence. Half-second probes: a 2 s cadence
# aliases the boundary by a full interval (HoJ measured 61.5/45.1).
COOLDOWN_PROBE_S = 0.5


def maybe_retarget_port() -> None:
    port = int(os.environ.get("JEF38_PORT", "0") or 0)
    if port:
        sc.p3.PORT = port


def drain(driver, seconds: float) -> list[tuple[int, bytes]]:
    seen: list[tuple[int, bytes]] = []
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        for op, body in driver.poll(0.5):
            seen.append((op, body))
    return seen


def exec_sql(db: str, stmt: str) -> None:
    import subprocess

    r = subprocess.run(
        ["/opt/homebrew/bin/mysql", "-u", "mangos", f"-p{pd.bench_password()}", db, "-e", stmt],
        capture_output=True,
        text=True,
    )
    if r.returncode != 0:
        raise RuntimeError(r.stderr)


def snapshot_values(driver, guid: int) -> dict[int, int]:
    obj = driver.world.get(guid)
    assert obj is not None, "player object missing from WorldState"
    return dict(obj.values)


def fine_send_and_wait(
    driver, spell_id: int, body: bytes, target_guid: int | None = None, timeout: float = 15.0
) -> tuple[bool, int | None, list[int], float, float | None]:
    """CMSG cast with 10 ms polling; returns (go, reason, ops, latency_s, start_s).

    start_s is the first SMSG_SPELL_START arrival after send (None when the
    cast never starts): START prompt + GO late means cast-completion delay
    (pushback/server tick); both late means systemic send-path delay.
    """
    t0 = time.monotonic()
    driver.client.send_packet(302, body)
    deadline = t0 + timeout
    ops: list[int] = []
    start_s: float | None = None
    driver.client.sock.settimeout(5)
    while time.monotonic() < deadline:
        ready, _, _ = select.select([driver.client.sock], [], [], FINE_POLL_S)
        if not ready:
            continue
        opcode, pkt = driver.client.read_packet()
        driver.observe(opcode, pkt)
        ops.append(opcode)
        if opcode == sc.SMSG_SPELL_START and start_s is None:
            start_s = time.monotonic() - t0
        if opcode == sc.SMSG_SPELL_GO:
            parsed = sc.parse_spell_go_body(pkt)
            if sc.spell_go_matches(parsed, spell_id, driver.own_guid, target_guid):
                return True, None, ops, time.monotonic() - t0, start_s
        if opcode == sc.SMSG_CAST_RESULT:
            parsed = sc.parse_cast_result_body(pkt)
            if parsed is not None and parsed[0] == spell_id:
                return False, parsed[1], ops, time.monotonic() - t0, start_s
    return False, None, ops, time.monotonic() - t0, start_s


def cast_unit_fine(driver, spell_id: int, target: int, timeout: float = 15.0):
    sc.face_guid(driver, target)
    return fine_send_and_wait(driver, spell_id, sc.cast_unit_body(spell_id, target), target, timeout)


def cast_self_fine(driver, spell_id: int, timeout: float = 15.0):
    return fine_send_and_wait(driver, spell_id, sc.cast_self_body(spell_id), driver.own_guid, timeout)


def learn_talent(driver, talent_id: int, rank: int) -> bool:
    driver.client.send_packet(CMSG_LEARN_TALENT, struct.pack("<II", talent_id, rank))
    deadline = time.monotonic() + 8.0
    while time.monotonic() < deadline:
        for op, _body in driver.poll(0.5):
            if op == SMSG_LEARNED_SPELL:
                return True
    return False


def seed_for(class_name: str, item: dict) -> list[int]:
    """Manifest-driven seed minus the talent (mirrors JEF-37)."""
    stem = item["source"][len("results-") : -len(".jsonl")]
    spells = pd.result_row_spells(item["source"], class_name)
    historic = pd.manifest_talent(stem)
    if historic is not None:
        known, required = historic
        spells |= set(known) | set(required)
    spells |= set(sc.SETUP_SPELLS.get(class_name, ()))
    if item["spell_id"] in spells:
        return sorted(spells)
    matrix_path = pd.matrix_for_source(item["source"], pd.manifest_matrix_map())
    if matrix_path is not None:
        doc = json.loads(pathlib.Path(matrix_path).read_text())
        return sc.seed_spells_for(class_name, doc)
    return sc.seed_spells_for(class_name, sc.matrix_doc_for(class_name))


def login_seeded(
    class_name: str,
    seed: list[int],
    dmg_self: int | None = None,
    full_power: bool = False,
    set_powers: dict[int, int] | None = None,
) -> tuple:
    """Seed + gear + optional offline SQL damage, then login. Returns (client, driver, guid)."""
    account = sc.CLASS_ACCOUNT[class_name]
    char_name = sc.CLASS_CHAR[class_name]
    guid = sc.guid_of(char_name)
    account_id = int(smoke.sql_scalar("realmd", f"SELECT id FROM account WHERE username='{account}'"))
    sc.seed_character(guid, seed, pos=sc.CASTER_POS, hunter_pet=(class_name == "Hunter"))
    if class_name == "Hunter":
        sc.seed_hunter_gear(guid)
    if class_name == "Warrior":
        sc.seed_warrior_gear(guid)
    if class_name in ("Mage", "Priest"):
        sc.seed_caster_gear(guid)
    if dmg_self is not None:
        smoke.sql_scalar("characters", f"UPDATE characters SET health={dmg_self} WHERE guid={guid}")
    if full_power:
        smoke.sql_scalar("characters", f"UPDATE characters SET power1=999999 WHERE guid={guid}")
    if set_powers:
        cols = ", ".join(f"power{f - 22}={v}" for f, v in sorted(set_powers.items()))
        smoke.sql_scalar("characters", f"UPDATE characters SET {cols} WHERE guid={guid}")
    # Cooldowns persist across relog (`character_spell_cooldown`): clear
    # them at every leg login so both sides start cooldown-clean.
    exec_sql("characters", f"DELETE FROM character_spell_cooldown WHERE guid={guid}")
    client, driver = sc.login_as(account, account_id, guid)
    return client, driver, guid, account_id


def ensure_stance(driver, guid: int, stance_spell: int) -> bool:
    if sc.aura_present(driver, guid, stance_spell):
        return True
    go, _reason, _ops = sc.send_and_wait(driver, sc.cast_self_body(stance_spell), stance_spell)
    driver.poll(1.5)
    return bool(go and sc.wait_for_aura(driver, guid, stance_spell))


def rage_setup(driver, dummy: int, cost: int) -> str:
    setup = sc.warrior_rage_setup(cost)
    return setup(driver, dummy)


def wait_for_power(driver, guid: int, field: int, minimum: int, timeout_s: float = 120.0) -> bool:
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        obj = driver.world.get(guid)
        if obj is not None and obj.values.get(field, 0) >= minimum:
            return True
        driver.poll(2.0)
    return False


def power_field(power_type: int) -> int:
    return 23 + int(power_type)


def matrix_row_for(class_name: str, spell_id: int) -> dict | None:
    try:
        doc = sc.matrix_doc_for(class_name)
    except Exception:
        return None
    for r in doc.get("rows", []):
        if r.get("spell_id") == spell_id and r.get("class") == class_name:
            return r
    return None


def fresh_dummy(driver, used: set[int]) -> int | None:
    dummy, _reused, _waited = sc.wait_for_dummy(driver, used)
    return dummy


def cast_with_power_wait(driver, guid, spell_id, target, cost, field, cast_fn, retries=6):
    """Cast, refilling power via regen waits on NO_POWER. Returns (go, reason, latency, waits)."""
    waits = 0
    for _ in range(retries + 1):
        go, reason, _ops, latency, _start_ms = cast_fn(driver, spell_id, target)
        if go or reason != sc.SPELL_FAILED_NO_POWER:
            return go, reason, latency, waits
        waits += 1
        driver.poll(9.0)
    return go, reason, latency, waits


def measure_damage(
    driver,
    guid: int,
    used: set[int],
    affected: int,
    n: int,
    setup: str | None = None,
    dest_cast: bool = False,
    per_cast=None,
    gap_s: float = 0.0,
) -> dict:
    """N unit/dest casts on fresh dummies. Returns per-cast damage + latencies."""
    casts = []
    for i in range(n):
        dummy = fresh_dummy(driver, used)
        if dummy is None:
            casts.append({"ok": False, "reason": "dummy-unavailable"})
            continue
        used.add(dummy)
        # Ground-style dest casts (Flamestrike) go to the caster's feet
        # with the dummy inside the radius (ground-leg pattern); a dummy-pos
        # dest is rejected (FAILED_UNKNOWN). Unit casts close to melee for
        # melee spells, else hold the 13 yd standoff.
        if dest_cast:
            driver.approach_guid(dummy, 2.0)
        else:
            # Melee and short-range (JoR 10 yd, CoC cone) close in; 30-yd shots hold 13 yd.
            driver.approach_guid(dummy, 2.0 if affected in (78, 2098, 120, 20286) else 13.0)
        if per_cast is not None:
            note = per_cast(driver, dummy)
        else:
            note = ""
        mark = sc.event_mark(driver)
        if dest_cast:
            sc.face_guid(driver, dummy)
            pos = driver.position
            go, reason, _ops, latency, _start_ms = fine_send_and_wait(
                driver, affected, sc.cast_dest_body(affected, pos[0], pos[1], pos[2]), guid
            )
        else:
            go, reason, _ops, latency, _start_ms = cast_unit_fine(driver, affected, dummy)
        driver.poll(1.0)
        events = sc.events_since(driver, mark)
        logs = sc.matching_damage_logs(events, affected, dummy)
        direct = [
            lg["damage"]
            for op, body in events
            if op == sc.SMSG_SPELLNONMELEEDAMAGELOG
            for lg in [sc.parse_damage_log_body(body)]
            if lg is not None and lg["spell_id"] == affected and lg["target_guid"] == dummy
        ]
        crit = [
            flag
            for op, body in events
            if op == sc.SMSG_SPELLNONMELEEDAMAGELOG
            for lg in [sc.parse_damage_log_body(body)]
            if lg is not None and lg["spell_id"] == affected and lg["target_guid"] == dummy
            for flag in [parse_damage_log_crit(body)]
            if flag is not None
        ]
        casts.append(
            {
                "ok": bool(go),
                "reason": reason,
                "latency_ms": round(latency * 1000, 1),
                "direct": direct,
                "crit": crit,
                "all": [lg["damage"] for lg in logs],
                "note": note,
            }
        )
        driver.poll(1.5)
        if gap_s > 0:
            time.sleep(gap_s)
    return {"casts": casts, "setup": setup}


def measure_cost(driver, guid: int, affected: int, target: int, field: int) -> dict:
    """Single cast power delta. Returns before/after/spent."""
    before = (driver.world.get(guid).values.get(field, 0)) if driver.world.get(guid) else None
    go, reason, _ops, latency, _start_ms = cast_unit_fine(driver, affected, target)
    driver.poll(1.5)
    after = (driver.world.get(guid).values.get(field, 0)) if driver.world.get(guid) else None
    return {
        "go": go,
        "reason": reason,
        "before": before,
        "after": after,
        "spent": (before - after) if before is not None and after is not None else None,
        "latency_ms": round(latency * 1000, 1),
    }


def measure_casttime(
    driver, guid: int, affected: int, target: int | None, n: int, used: set[int] | None = None, dest: bool = False
) -> dict:
    """N GO-latency samples. Hostile casts use fresh dummies; self casts repeat."""
    lat = []
    outcomes = []
    for _ in range(n):
        if target is None and used is not None:
            dummy = fresh_dummy(driver, used)
            if dummy is None:
                lat.append(None)
                outcomes.append({"ok": False})
                continue
            used.add(dummy)
            # Gray-mob pushback contaminates GO timing at melee standoff:
            # cast 30-yd spells from 25 yd, outside aggro range.
            driver.approach_guid(dummy, 25.0 if not dest else 13.0)
            tgt = dummy
        else:
            tgt = target if target is not None else guid
        mark = sc.event_mark(driver)
        if dest:
            pos = driver.world.position(tgt)
            sc.face_guid(driver, tgt)
            go, reason, _ops, latency, start_ms = fine_send_and_wait(
                driver, affected, sc.cast_dest_body(affected, pos[0], pos[1], pos[2]), tgt
            )
        elif tgt == guid:
            # Unit-targeted heals on the caster ride a unit packet, not the self body.
            if affected in (331, 25297):
                go, reason, _ops, latency, start_ms = cast_unit_fine(driver, affected, guid)
            else:
                go, reason, _ops, latency, start_ms = cast_self_fine(driver, affected)
        else:
            go, reason, _ops, latency, start_ms = cast_unit_fine(driver, affected, tgt)
        driver.poll(1.5)
        events = sc.events_since(driver, mark)
        logs = sc.matching_damage_logs(events, affected, tgt)
        heals = sc.matching_heal_logs(events, affected, tgt)
        lat.append(round(latency * 1000, 1) if go else None)
        outcomes.append(
            {
                "ok": bool(go),
                "reason": reason,
                "start_ms": round(start_ms * 1000, 1) if start_ms is not None else None,
                "damage": [lg["damage"] for lg in logs],
                "heal": [lg["amount"] for lg in heals],
            }
        )
        driver.poll(1.0)
    return {"latencies_ms": lat, "outcomes": outcomes}


def measure_buff_field(driver, guid: int, affected: int, names: dict[int, str], unit_self: bool = False) -> dict:
    """Self-buff field diff. Unit-targeted buffs (target 21) ride a
    unit packet aimed at the caster; true self-casts use the self body."""
    drain(driver, 1.0)
    without = snapshot_values(driver, guid)
    if unit_self:
        go, reason, _ops, _lat, _start_ms = cast_unit_fine(driver, affected, guid)
    else:
        go, reason, _ops, _lat, _start_ms = cast_self_fine(driver, affected)
    drain(driver, 2.0)
    with_ = snapshot_values(driver, guid)
    deltas = pd.diff_snapshots(without, with_, names)
    return {
        "go": go,
        "reason": reason,
        "deltas": deltas,
        "aura_latched": bool(pd.aura_slots_containing(with_, affected)),
    }


def measure_duration_self(driver, guid: int, affected: int) -> dict:
    """Self-buff expiry latency (cast -> aura clears)."""
    go, reason, _ops, _lat, _start_ms = cast_self_fine(driver, affected)
    if not go:
        return {"go": False, "reason": reason}
    t0 = time.monotonic()
    deadline = t0 + 120.0
    while time.monotonic() < deadline:
        driver.poll(EXPIRY_POLL_S)
        if not sc.aura_present(driver, guid, affected):
            return {"go": True, "duration_s": round(time.monotonic() - t0, 2)}
    return {"go": True, "reason": "expiry-timeout"}


def measure_duration_dummy(
    driver, used: set[int], affected: int, poll_guid: int | None = None, dummy_override: int | None = None
) -> dict:
    """Debuff expiry latency on a fresh dummy (or on poll_guid for
    finishers like Slice and Dice that target the enemy but buff the caster)."""
    if dummy_override is not None:
        dummy = dummy_override
    else:
        dummy = fresh_dummy(driver, used)
        if dummy is None:
            return {"go": False, "reason": "dummy-unavailable"}
        used.add(dummy)
    driver.approach_guid(dummy, 2.0)
    go, reason, _ops, _lat, _start_ms = cast_unit_fine(driver, affected, dummy)
    if not go:
        return {"go": False, "reason": reason, "dummy": dummy}
    watch = poll_guid if poll_guid is not None else dummy
    t0 = time.monotonic()
    deadline = t0 + 180.0
    while time.monotonic() < deadline:
        driver.poll(EXPIRY_POLL_S)
        if not sc.aura_present(driver, watch, affected):
            return {"go": True, "duration_s": round(time.monotonic() - t0, 2), "dummy": dummy}
    return {"go": True, "reason": "expiry-timeout", "dummy": dummy}


def measure_cooldown(driver, guid: int, target: int, affected: int, is_self: bool = False, dest: bool = False) -> dict:
    """Time from first GO to second GO under immediate recast."""
    if is_self:
        go, reason, _ops, _lat, _start_ms = cast_self_fine(driver, affected)
    elif dest:
        # PBAoE emanates from the caster: dest at the caster's feet (ground-leg pattern).
        sc.face_guid(driver, target)
        pos = driver.position
        go, reason, _ops, _lat, _start_ms = fine_send_and_wait(
            driver, affected, sc.cast_dest_body(affected, pos[0], pos[1], pos[2]), guid
        )
    else:
        go, reason, _ops, _lat, _start_ms = cast_unit_fine(driver, affected, target)
    if not go:
        return {"go": False, "reason": reason}
    t0 = time.monotonic()
    deadline = t0 + 400.0
    probes = 0
    while time.monotonic() < deadline:
        time.sleep(COOLDOWN_PROBE_S)
        probes += 1
        if is_self:
            go2, _r2, _o2, _l2, _start_ms = cast_self_fine(driver, affected, timeout=4.0)
        elif dest:
            pos = driver.position
            go2, _r2, _o2, _l2, _start_ms = fine_send_and_wait(
                driver, affected, sc.cast_dest_body(affected, pos[0], pos[1], pos[2]), guid, timeout=4.0
            )
        else:
            go2, _r2, _o2, _l2, _start_ms = cast_unit_fine(driver, affected, target, timeout=4.0)
        if go2:
            return {"go": True, "cooldown_s": round(time.monotonic() - t0, 2), "probes": probes}
    return {"go": True, "reason": "cooldown-timeout", "probes": probes}


def measure_ticks_dot(driver, used: set[int], affected: int, timeout_s: float = 60.0) -> dict:
    """Full-duration periodic ticks on a fresh dummy.

    Channeled ticks (Drain Life) break when wolves maul the caster, so
    channel from outside aggro range; melee-range Rend stays close.
    """
    dummy = fresh_dummy(driver, used)
    if dummy is None:
        return {"go": False, "reason": "dummy-unavailable"}
    used.add(dummy)
    driver.approach_guid(dummy, 2.0 if affected == 772 else 25.0)
    mark = sc.event_mark(driver)
    go, reason, _ops, _lat, _start_ms = cast_unit_fine(driver, affected, dummy)
    if not go:
        return {"go": False, "reason": reason, "dummy": dummy}
    t0 = time.monotonic()
    amounts: list[int] = []
    while time.monotonic() - t0 < timeout_s:
        driver.poll(1.0)
        if not sc.aura_present(driver, dummy, affected) and amounts:
            break
    events = sc.events_since(driver, mark)
    for op, body in events:
        if op != sc.SMSG_PERIODICAURALOG:
            continue
        parsed = sc.parse_periodicaura_log_body(body)
        if parsed is not None and parsed["spell_id"] == affected and parsed["target_guid"] == dummy:
            amounts.append(parsed["damage"])
    return {"go": True, "dummy": dummy, "ticks": amounts}


def measure_healcrit(driver, guid: int, affected: int, n: int) -> dict:
    """N self casts; heal-log amounts + crit flags (overheal still logs)."""
    logs = []
    oks = 0
    for _ in range(n):
        mark = sc.event_mark(driver)
        go, _reason, _ops, _lat, _start_ms = cast_unit_fine(driver, affected, guid)
        driver.poll(2.0)
        oks += bool(go)
        for op, body in sc.events_since(driver, mark):
            if op != sc.SMSG_SPELLHEALLOG:
                continue
            parsed = sc.parse_heal_log_body(body)
            if parsed is not None and parsed["spell_id"] == affected:
                logs.append({"amount": parsed["amount"], "crit": parsed["crit"]})
        driver.poll(1.0)
    return {"casts_ok": oks, "n": n, "logs": logs}


def measure_ticks_hot_self(driver, guid: int, affected: int, timeout_s: float = 30.0) -> dict:
    """Self-HoT periodic ticks via 1 s health jumps.

    The engine applies periodic heals but defers the 590 log packet
    (periodic-heal arm), so ticks are read as health jumps (regen is
    smooth ~15-25/s; HoT ticks land as ~150+/3 s jumps).
    """
    from scripted_driver import UNIT_FIELD_HEALTH as UF_HEALTH

    go, reason, _ops, _lat, _start_ms = cast_unit_fine(driver, affected, guid)
    if not go:
        return {"go": False, "reason": reason}
    samples: list[int] = []
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout_s:
        time.sleep(1.0)
        drain(driver, 0.1)
        obj = driver.world.get(guid)
        if obj is None:
            break
        samples.append(obj.values.get(UF_HEALTH, 0))
        if len(samples) >= 4 and not sc.aura_present(driver, guid, affected):
            break
    jumps = [b - a for a, b in zip(samples, samples[1:]) if b - a >= 60]
    return {"go": True, "ticks": jumps, "samples": samples}


def measure_rage_series(driver, guid: int, affected: int, seconds: float = 13.0) -> dict:
    """Bloodrage: instant rage + 1 s tick series on the rage field."""
    field = sc.WARRIOR_RAGE_FIELD
    before = snapshot_values(driver, guid).get(field, 0)
    go, reason, _ops, _lat, _start_ms = cast_self_fine(driver, affected)
    series = []
    t0 = time.monotonic()
    while time.monotonic() - t0 < seconds:
        time.sleep(1.0)
        drain(driver, 0.1)
        series.append(snapshot_values(driver, guid).get(field, 0))
    return {"go": go, "reason": reason, "before": before, "series": series}


def measure_power_gain(driver, guid: int, affected: int, field: int, target: int | None = None) -> dict:
    """Single-cast power delta (Life Tap mana, Berserker Rage rage).

    Read immediately after GO: regen/decay during a long settle would
    swamp the fixed-yield signal, and max-clamped pools hide it entirely
    (caller seeds off-max pools).
    """
    before = snapshot_values(driver, guid).get(field, 0)
    if target is None:
        go, reason, _ops, _lat, _start_ms = cast_self_fine(driver, affected)
    else:
        go, reason, _ops, _lat, _start_ms = cast_unit_fine(driver, affected, target)
    drain(driver, 0.3)
    after = snapshot_values(driver, guid).get(field, 0)
    return {"go": go, "reason": reason, "before": before, "after": after, "gain": after - before}


def measure_ragemark_gate(
    driver, guid: int, used: set[int], mark_spell: int, shot_spell: int, n_marked: int, n_unmarked: int
) -> dict:
    """Hunter's Mark gate: Arcane Shot damage marked vs unmarked (no talent).

    Arcane Shot has a 6 s cooldown: pace shots 7 s apart so every sample
    is a real cast, not a NOT_READY rejection.
    """
    out = {"unmarked": [], "marked": []}
    for _ in range(n_unmarked):
        dummy = fresh_dummy(driver, used)
        if dummy is None:
            break
        used.add(dummy)
        driver.approach_guid(dummy, 13.0)
        mark = sc.event_mark(driver)
        go, _reason, _o, _l, _start_ms = cast_unit_fine(driver, shot_spell, dummy)
        driver.poll(1.5)
        if go:
            out["unmarked"].extend(
                lg["damage"] for lg in sc.matching_damage_logs(sc.events_since(driver, mark), shot_spell, dummy)
            )
        time.sleep(6.0)
        driver.poll(1.0)
    for _ in range(n_marked):
        dummy = fresh_dummy(driver, used)
        if dummy is None:
            break
        used.add(dummy)
        driver.approach_guid(dummy, 13.0)
        mgo, _mr, _mo, _ml, _start_ms = cast_unit_fine(driver, mark_spell, dummy)
        # Settle past the mark's GCD before the aura check and the shot;
        # the aura can also take ~1 s to be visible, so re-check once.
        drain(driver, 1.5)
        if mgo and not sc.aura_present(driver, dummy, mark_spell):
            drain(driver, 1.0)
        if not (mgo and sc.aura_present(driver, dummy, mark_spell)):
            out["marked"].append({"mark_failed": True})
            continue
        mark = sc.event_mark(driver)
        go, _reason, _o, _l, _start_ms = cast_unit_fine(driver, shot_spell, dummy)
        driver.poll(1.5)
        if go:
            out["marked"].extend(
                lg["damage"] for lg in sc.matching_damage_logs(sc.events_since(driver, mark), shot_spell, dummy)
            )
        time.sleep(6.0)
        driver.poll(1.0)
    return out


def measure_rate_attempt(driver, used: set[int], affected: int, trigger: int, n: int) -> dict:
    """N Shadow Bolts; count trigger-aura (Shadow Vulnerability) applications."""
    latches = 0
    gos = 0
    for _ in range(n):
        dummy = fresh_dummy(driver, used)
        if dummy is None:
            break
        used.add(dummy)
        driver.approach_guid(dummy, 13.0)
        go, _reason, _o, _l, _start_ms = cast_unit_fine(driver, affected, dummy)
        gos += bool(go)
        driver.poll(2.0)
        if go and sc.aura_present(driver, dummy, trigger):
            latches += 1
    return {"casts_ok": gos, "n": n, "trigger": trigger, "latches": latches}


def measure_regen_window(
    driver, guid: int, affected: int, settle_s: float = 12.0, window_s: float = 60.0, unit_self: bool = False
) -> dict:
    """Wisdom regen: settle past the five-second rule, then sample power/2 s."""
    if unit_self:
        go, reason, _ops, _lat, _start_ms = cast_unit_fine(driver, affected, guid)
    else:
        go, reason, _ops, _lat, _start_ms = cast_self_fine(driver, affected)
    if not go:
        return {"go": False, "reason": reason}
    drain(driver, 1.0)  # let the aura broadcast before latching the check
    if not sc.aura_present(driver, guid, affected):
        return {"go": False, "reason": "buff-not-latched"}
    drain(driver, settle_s)
    samples = [snapshot_values(driver, guid).get(23, 0)]
    t0 = time.monotonic()
    while time.monotonic() - t0 < window_s:
        time.sleep(2.0)
        drain(driver, 0.1)
        samples.append(snapshot_values(driver, guid).get(23, 0))
    return {"go": True, "samples": samples, "gain": samples[-1] - samples[0]}


def measure_loh(driver, guid: int, affected: int, trigger: int, names: dict) -> dict:
    """Lay on Hands on damaged self: proc-aura (20236) + armor fields."""
    before = snapshot_values(driver, guid)
    go, reason, _ops, _lat, _start_ms = cast_unit_fine(driver, affected, guid)
    driver.poll(2.0)
    after = snapshot_values(driver, guid)
    return {
        "go": go,
        "reason": reason,
        "trigger_latched": bool(pd.aura_slots_containing(after, trigger)),
        "deltas": pd.diff_snapshots(before, after, names),
    }


# --------------------------------------------------------------------------
# Verdicts (pure).
# --------------------------------------------------------------------------


def mean(xs: list[float]) -> float | None:
    xs = [x for x in xs if x is not None]
    return sum(xs) / len(xs) if xs else None


def median(xs: list[float]) -> float | None:
    xs = sorted(x for x in xs if x is not None)
    if not xs:
        return None
    mid = len(xs) // 2
    return xs[mid] if len(xs) % 2 else (xs[mid - 1] + xs[mid]) / 2.0


def engine_amount(cfg: dict) -> int:
    """Template amount -> engine amount (baseDice 1, no scaling: +1)."""
    assert cfg["amount"] is not None
    return int(cfg["amount"]) + 1


def is_pct_talent(table: dict, talent_id: int, op: int) -> bool:
    rec = table.get(talent_id)
    if rec is None:
        return False
    summary = pd.spell_summary(talent_id, rec)
    for e in summary["effects"]:
        if e["misc_value"] == op and e["aura"] in (pd.AURA_ADD_FLAT_MODIFIER, pd.AURA_ADD_PCT_MODIFIER):
            return e["aura"] == pd.AURA_ADD_PCT_MODIFIER
    return False


def verdict_ratio(m0: float | None, m1: float | None, mult: float, tol: float, label: str) -> tuple[str, str]:
    """PASS if with/without ratio matches the fork multiplier."""
    if m0 is None or m1 is None or m0 == 0:
        return "BLOCKED", f"{label}: empty sample (m0={m0}, m1={m1})"
    ratio = m1 / m0
    if abs(ratio - mult) <= tol:
        return "PASS", f"{label}: ratio {ratio:.3f} in fork-expected [{mult - tol:.3f}, {mult + tol:.3f}]"
    if abs(ratio - 1.0) <= tol:
        return "FAIL", (
            f"{label}: DEAD MODIFIER candidate: ratio {ratio:.3f} == 1 "
            f"but fork predicts {mult:.3f} (spell_template-driven)"
        )
    return "FAIL", (f"{label}: wrong magnitude: ratio {ratio:.3f} vs fork-expected {mult:.3f} (tol {tol})")


def verdict_shift(
    d0: float | None, d1: float | None, expected: float, tol: float, label: str, unit: str = "ms"
) -> tuple[str, str]:
    """PASS if the absolute shift matches the fork-expected delta."""
    if d0 is None or d1 is None:
        return "BLOCKED", f"{label}: empty sample (d0={d0}, d1={d1})"
    shift = d1 - d0
    if abs(shift - expected) <= tol:
        return "PASS", f"{label}: shift {shift:.1f}{unit} in fork-expected [{expected - tol:.1f}, {expected + tol:.1f}]"
    if abs(shift) <= tol:
        return "FAIL", (
            f"{label}: DEAD MODIFIER candidate: shift {shift:.1f}{unit} == 0 but fork predicts {expected:.1f}{unit}"
        )
    return "FAIL", (
        f"{label}: wrong magnitude: shift {shift:.1f}{unit} vs fork-expected {expected:.1f}{unit} (tol {tol})"
    )


# --------------------------------------------------------------------------
# Per-talent run + class runner.
# --------------------------------------------------------------------------

TALENT_RANK_CACHE: dict[int, dict] = {}


def talent_pos(talent_id: int) -> dict:
    if talent_id not in TALENT_RANK_CACHE:
        TALENT_RANK_CACHE[talent_id] = pd.load_talent_positions()[talent_id]
    return TALENT_RANK_CACHE[talent_id]


def run_side(driver, guid: int, used: set[int], class_name: str, cfg: dict, names: dict, table: dict) -> dict:
    """One side (without or with) of a talent measurement."""
    leg, affected, n = cfg["leg"], cfg["affected"], cfg.get("n", 1)
    if leg == "damage":
        dest = affected in (2120,)  # Flamestrike: ground dest at dummy
        gap = 10.0 if affected == 20286 else (6.0 if affected == 14287 else 0.0)

        def per_cast(driver, dummy):
            notes = []
            if class_name == "Warrior":
                if not ensure_stance(driver, guid, 2457):
                    return "stance-failed"
                notes.append(rage_setup(driver, dummy, 150))
            if affected in (2098, 5171):
                wait_for_power(driver, guid, 26, 80)
                b = sc.combo_builder_setup(1752)
                notes.append(b(driver, dummy))
            if affected == 20286:
                s = sc.judgement_seal_setup(20154, guid)
                notes.append(s(driver, dummy))
            return ";".join(notes)

        res = measure_damage(driver, guid, used, affected, n, per_cast=per_cast, dest_cast=dest, gap_s=gap)
        if affected == 120 and not any(c.get("ok") for c in res["casts"]):
            # Cone of Cold may need dest-style: retry dest once.
            res = measure_damage(driver, guid, used, affected, n, per_cast=per_cast, dest_cast=True, gap_s=gap)
            res["dest_fallback"] = True
        return res
    if leg == "cost":
        # Rage/energy pools move during the leg (combat income, regen ticks):
        # the with/without delta cancels it, but allow +-2 integer jitter.
        field = 24 if class_name == "Warrior" else (26 if class_name == "Rogue" else 23)
        if affected in (2050,):  # heals target the damaged self, not the hostile dummy
            res = measure_cost(driver, guid, affected, guid, field)
            res["setup"] = "self-heal"
            return res
        dummy = fresh_dummy(driver, used)
        if dummy is None:
            return {"go": False, "reason": "dummy-unavailable"}
        used.add(dummy)
        if class_name == "Warrior":
            if not ensure_stance(driver, guid, 2457):
                return {"go": False, "reason": "stance-failed"}
            driver.approach_guid(dummy, 2.0)
            note = rage_setup(driver, dummy, 150)
        elif class_name == "Rogue":
            wait_for_power(driver, guid, 26, 60)
            driver.approach_guid(dummy, 2.0)
            note = "energy-wait"
        else:
            driver.approach_guid(dummy, 13.0)
            note = ""
        res = measure_cost(driver, guid, affected, dummy, field)
        res["setup"] = note
        return res
    if leg == "casttime":
        if affected in (2645,):  # Ghost Wolf: self
            return measure_casttime(driver, guid, affected, guid, n)
        if affected in (331, 25297):  # heals on self (may need damaged self; caller seeds)
            return measure_casttime(driver, guid, affected, guid, n)
        return measure_casttime(driver, guid, affected, None, n, used)
    if leg == "buff_field":
        # Unit-targeted buffs (target 21) need an explicit unit target (the caster).
        unit_self = affected in (10938, 25291, 25290, 9885)
        return measure_buff_field(driver, guid, affected, names, unit_self=unit_self)
    if leg == "duration":
        if affected == 2565:  # Shield Block: self buff, Defensive-Stance-gated
            if not ensure_stance(driver, guid, 71):
                return {"go": False, "reason": "defensive-stance-failed"}
            return measure_duration_self(driver, guid, affected)
        if affected == 5171:  # Slice and Dice: finisher targets the enemy, buffs the caster
            wait_for_power(driver, guid, 26, 80)
            dummy = fresh_dummy(driver, used)
            if dummy is None:
                return {"go": False, "reason": "dummy-unavailable"}
            used.add(dummy)
            driver.approach_guid(dummy, 2.0)
            b = sc.combo_builder_setup(1752)
            b(driver, dummy)
            res = measure_duration_dummy(driver, used, affected, poll_guid=guid, dummy_override=dummy)
            res["combo"] = True
            return res
        return measure_duration_dummy(driver, used, affected)
    if leg == "cooldown":
        dest = affected in (122, 8122)
        if dest:
            dummy = fresh_dummy(driver, used)
            if dummy is None:
                return {"go": False, "reason": "dummy-unavailable"}
            used.add(dummy)
            driver.approach_guid(dummy, 2.0)
            return measure_cooldown(driver, guid, dummy, affected, dest=True)
        dummy = fresh_dummy(driver, used)
        if dummy is None:
            return {"go": False, "reason": "dummy-unavailable"}
        used.add(dummy)
        driver.approach_guid(dummy, 2.0 if affected == 10308 else 13.0)
        return measure_cooldown(driver, guid, dummy, affected)
    if leg == "ticks":
        if affected in (25299,):  # Rejuvenation on damaged self
            return measure_ticks_hot_self(driver, guid, affected)
        if affected == 772:  # Rend: stance + rage, melee
            if not ensure_stance(driver, guid, 2457):
                return {"go": False, "reason": "stance-failed"}
            dummy = fresh_dummy(driver, used)
            if dummy is None:
                return {"go": False, "reason": "dummy-unavailable"}
            used.add(dummy)
            driver.approach_guid(dummy, 2.0)
            note = rage_setup(driver, dummy, 100)
            res = measure_ticks_dot(driver, used, affected, timeout_s=30.0)
            res["setup"] = note
            return res
        return measure_ticks_dot(driver, used, affected, timeout_s=40.0 if affected == 980 else 30.0)
    if leg == "healcrit":
        return measure_healcrit(driver, guid, affected, n)
    if leg == "critmean":
        return measure_damage(driver, guid, used, affected, n, dest_cast=True)
    if leg == "rage_ticks":
        return measure_rage_series(driver, guid, affected)
    if leg == "power_gain":
        if affected == 18499:  # Berserker Rage: stance + no cost
            if not ensure_stance(driver, guid, 2458):
                return {"go": False, "reason": "berserker-stance-failed"}
            return measure_power_gain(driver, guid, affected, sc.WARRIOR_RAGE_FIELD)
        # Life Tap: spend mana first (Shadow Bolt) so the five-second rule
        # blocks spirit regen during the measurement window; otherwise regen
        # (~38/window) swamps the +3 talent delta.
        dummy = fresh_dummy(driver, used)
        if dummy is None:
            return {"go": False, "reason": "dummy-unavailable"}
        used.add(dummy)
        driver.approach_guid(dummy, 13.0)
        pre = (driver.world.get(guid).values.get(23, 0)) if driver.world.get(guid) else None
        sgo, sreason, _, _, _ = cast_unit_fine(driver, 686, dummy)
        if not sgo:
            drain(driver, 2.0)  # ride out a possible GCD, retry once
            sgo, sreason, _, _, _ = cast_unit_fine(driver, 686, dummy)
        post = (driver.world.get(guid).values.get(23, 0)) if driver.world.get(guid) else None
        note = f"fsr-spend:{None if pre is None or post is None else pre - post}"
        if not sgo:
            return {"go": False, "reason": f"fsr-setup-failed:{sreason}", "setup": note}
        drain(driver, 2.0)  # the setup SB's GCD must expire before Life Tap
        res = measure_power_gain(driver, guid, affected, 23)  # Life Tap mana
        res["setup"] = note
        return res
    if leg == "rage_mark":
        return measure_ragemark_gate(driver, guid, used, affected, 14287, n, 4)
    if leg == "rate_attempt":
        return measure_rate_attempt(driver, used, affected, 17800, n)
    if leg == "regen_attempt":
        # Blessing of Wisdom is unit-targeted (target 21). The window stays
        # clear of the max-power ceiling so gains compare rates, not saturation.
        unit_self = affected in (25290,)
        return measure_regen_window(driver, guid, affected, settle_s=10.0, window_s=40.0, unit_self=unit_self)
    if leg == "loh_proc":
        return measure_loh(driver, guid, affected, cfg["trigger"], names)
    raise AssertionError(f"unknown leg {leg}")


def direct_means(res: dict) -> list[float]:
    out = []
    for c in res.get("casts", []):
        if c.get("ok") and c.get("direct"):
            out.extend(float(x) for x in c["direct"])
    return out


def direct_crit_flags(res: dict) -> list[bool]:
    """Parsed SMSG_SPELLNONMELEEDAMAGELOG crit flags (`True` = crit)."""
    out = []
    for c in res.get("casts", []):
        if c.get("ok"):
            out.extend(bool(f) for f in c.get("crit", []))
    return out


def parse_damage_log_crit(body: bytes) -> bool | None:
    """Crit bit of one SMSG_SPELLNONMELEEDAMAGELOG packet.

    Reads the engine sender's trailing HitInfo u16
    (`damage.rs::send_damage_log`: blocked u32 then crit u16).
    NOTE the fork's 1.12 layout differs (u32 HitInfo after a
    periodicLog byte); the engine is self-consistent here, so the
    flag is valid for modifier measurement, but the packet-bytes
    divergence is a separate client-display issue (not this slice).
    """
    try:
        import two_client_smoke as smoke

        _, off = smoke.parse_packed_guid(body, 0)
        _, off = smoke.parse_packed_guid(body, off)
        _spell_id, _damage = struct.unpack_from("<II", body, off)
        off += 8
        _overkill, _school = struct.unpack_from("<IB", body, off)
        off += 5
        _absorb, _resisted = struct.unpack_from("<II", body, off)
        off += 8
        _physical = struct.unpack_from("<B", body, off)[0]
        off += 1
        _blocked = struct.unpack_from("<I", body, off)[0]
        off += 4
        (hitinfo,) = struct.unpack_from("<H", body, off)
        return bool(hitinfo & 0x2)
    except Exception:
        return None


def compare_sides(
    class_name: str, item: dict, cfg: dict, without: dict, with_: dict, table: dict
) -> tuple[str, str, dict]:
    """Verdict + evidence + numbers for one talent."""
    leg, affected = cfg["leg"], cfg["affected"]
    tid = item["spell_id"]
    label = f"{tid} {item['name']}"
    numbers: dict = {"without": without, "with": with_}
    if leg in ("damage", "ticks", "critmean"):
        if leg == "ticks":
            xs0, xs1 = without.get("ticks", []), with_.get("ticks", [])
        else:
            xs0, xs1 = direct_means(without), direct_means(with_)
        m0, m1 = mean(xs0), mean(xs1)
        numbers.update({"mean_without": m0, "mean_with": m1, "n_without": len(xs0), "n_with": len(xs1)})
        if leg != "ticks" and min(len(xs0), len(xs1)) < 3:
            return "BLOCKED", (f"{label}: low-sample: {len(xs0)}/{len(xs1)} landed hits; need >=3 per side"), numbers
        if leg == "critmean":
            return compare_critmean(label, xs0, xs1, numbers)
        # Crit-trim: the crit arm is separately measured (Flamestrike/Regrowth);
        # direct-damage means exclude >1.35x median outliers so the isolated
        # delta tests the damage/ALL arm only.
        t0 = sorted(xs0)[len(xs0) // 2] if xs0 else 0
        t1 = sorted(xs1)[len(xs1) // 2] if xs1 else 0
        xs0t = [x for x in xs0 if x <= 1.35 * t0] if t0 else xs0
        xs1t = [x for x in xs1 if x <= 1.35 * t1] if t1 else xs1
        if len(xs0t) != len(xs0) or len(xs1t) != len(xs1):
            numbers.update({"trimmed_without": len(xs0) - len(xs0t), "trimmed_with": len(xs1) - len(xs1t)})
            m0, m1 = mean(xs0t), mean(xs1t)
            numbers.update(
                {
                    "mean_trimmed_without": m0,
                    "mean_trimmed_with": m1,
                    "n_trimmed_without": len(xs0t),
                    "n_trimmed_with": len(xs1t),
                }
            )
            if not xs0t or not xs1t:
                return "BLOCKED", f"{label}: all samples trimmed as crits?", numbers
            xs0, xs1 = xs0t, xs1t
        mult = 1.0 + engine_amount(cfg) / 100.0
        if leg == "ticks" and affected != 25299:
            # Deterministic periodic ticks: tight band (dither is +/-1).
            tol = 0.03
        else:
            tol = 0.05 if cfg.get("n", 6) >= 12 else (0.08 if cfg.get("n", 6) >= 3 else 0.12)
        if leg == "ticks":
            # Median: HoT ticks read as health jumps admit a partial
            # (clamped/interrupted) final tick that drags the mean;
            # the median is the robust full-tick signal.
            d0 = sorted(xs0)[len(xs0) // 2] if xs0 else None
            d1 = sorted(xs1)[len(xs1) // 2] if xs1 else None
            numbers.update({"med_without": d0, "med_with": d1})
            m0, m1 = d0, d1
        verdict, evidence = verdict_ratio(m0, m1, mult, tol, f"{label} affected={affected}")
        if (
            verdict == "FAIL"
            and leg == "ticks"
            and affected != 25299
            and m0 is not None
            and m1 is not None
            and m0 < 30
            and abs(m1 - int(m0 * mult)) <= 1
        ):
            # Small-integer ticks quantize: the fork truncates the
            # scaled tick to an int (C++ float->int), so e.g. rank-1
            # Rend 5 x 1.35 lands 6 (ratio 1.20, never 1.35).
            verdict = "PASS"
            evidence = f"{label} affected={affected}: tick {m0} -> {m1} == fork-truncated int({m0} x {mult:.2f})"
        return verdict, evidence, numbers
    if leg == "cost":
        s0, s1 = without.get("spent"), with_.get("spent")
        numbers.update({"spent_without": s0, "spent_with": s1})
        if not without.get("go") or not with_.get("go"):
            return (
                "BLOCKED",
                (f"{label}: cast failed without={without.get('reason')} with={with_.get('reason')}"),
                numbers,
            )
        exp = mi.expected_delta(float(s0), engine_amount(cfg), is_pct_talent(table, tid, cfg["op"]))
        # Rage pools decay ~20/2 s out of combat and gain combat income, so
        # rage-cost legs compare with a wide band; energy/mana use exact ints.
        tol = 25 if cfg["affected"] in (78, 7386) else 2
        if abs(s1 - int(exp)) <= tol:
            return "PASS", f"{label}: cost {s0} -> {s1} == fork-expected {int(exp)} (+-{tol} pool jitter)", numbers
        if abs(s1 - s0) <= tol:
            return (
                "FAIL",
                (f"{label}: DEAD MODIFIER candidate: cost {s0} -> {s1} == unchanged but fork predicts {int(exp)}"),
                numbers,
            )
        return "FAIL", (f"{label}: wrong magnitude: cost {s0} -> {s1} vs fork-expected {int(exp)}"), numbers
    if leg == "casttime":
        # Medians: GO latency sees server-side scheduling jitter (single
        # slow casts observed); the shift of medians is the robust signal.
        l0 = median(without.get("latencies_ms", []))
        l1 = median(with_.get("latencies_ms", []))
        numbers.update(
            {
                "latency_without_ms": l0,
                "latency_with_ms": l1,
                "mean_without_ms": mean(without.get("latencies_ms", [])),
                "mean_with_ms": mean(with_.get("latencies_ms", [])),
            }
        )
        verdict, evidence = verdict_shift(l0, l1, float(engine_amount(cfg)), 75.0, f"{label} affected={affected}")
        # Control: outcome distributions must not move (mod is time-only).
        o0 = [o for o in without.get("outcomes", []) if o.get("ok")]
        o1 = [o for o in with_.get("outcomes", []) if o.get("ok")]
        evidence += (
            f"; control outcomes ok without={len(o0)}/{len(without.get('outcomes', []))} "
            f"with={len(o1)}/{len(with_.get('outcomes', []))}"
        )
        if verdict == "BLOCKED":
            return verdict, evidence, numbers
        if not o0 or not o1:
            return "BLOCKED", f"{label}: no successful casts to compare", numbers
        return verdict, evidence, numbers
    if leg == "buff_field":
        return compare_buff_field(label, cfg, without, with_, numbers)
    if leg == "duration":
        d0, d1 = without.get("duration_s"), with_.get("duration_s")
        numbers.update({"duration_without_s": d0, "duration_with_s": d1})
        if not without.get("go") or not with_.get("go"):
            return (
                "BLOCKED",
                (f"{label}: cast failed without={without.get('reason')} with={with_.get('reason')}"),
                numbers,
            )
        if cfg["op"] == 1 and is_pct_talent(table, tid, cfg["op"]):
            m = 1.0 + engine_amount(cfg) / 100.0
            verdict, evidence = verdict_ratio(d0, d1, m, 0.12, f"{label} affected={affected}")
            return verdict, evidence, numbers
        verdict, evidence = verdict_shift(
            d0, d1, engine_amount(cfg) / 1000.0, 1.0, f"{label} affected={affected}", unit="s"
        )
        return verdict, evidence, numbers
    if leg == "cooldown":
        c0, c1 = without.get("cooldown_s"), with_.get("cooldown_s")
        numbers.update({"cooldown_without_s": c0, "cooldown_with_s": c1})
        if not without.get("go") or not with_.get("go"):
            return (
                "BLOCKED",
                (f"{label}: cast failed without={without.get('reason')} with={with_.get('reason')}"),
                numbers,
            )
        verdict, evidence = verdict_shift(
            c0, c1, engine_amount(cfg) / 1000.0, 1.0, f"{label} affected={affected}", unit="s"
        )
        return verdict, evidence, numbers
    if leg == "healcrit":
        l0 = without.get("logs", [])
        l1 = with_.get("logs", [])
        f0 = sum(1 for lg in l0 if lg["crit"]) / len(l0) if l0 else None
        f1 = sum(1 for lg in l1 if lg["crit"]) / len(l1) if l1 else None
        numbers.update({"crit_without": f0, "crit_with": f1, "n_without": len(l0), "n_with": len(l1)})
        if f0 is None or f1 is None:
            return "BLOCKED", f"{label}: no heal logs captured", numbers
        shift = f1 - f0
        if 0.30 <= shift <= 0.70 and f0 <= 0.30:
            return "PASS", f"{label}: crit {f0:.2f} -> {f1:.2f} (fork +50pp)", numbers
        if abs(shift) <= 0.15:
            return (
                "FAIL",
                (f"{label}: DEAD MODIFIER candidate: crit {f0:.2f} -> {f1:.2f} but fork predicts +50pp"),
                numbers,
            )
        return "FAIL", f"{label}: crit shift {shift:+.2f} outside fork-expected +50pp", numbers
    if leg == "rage_ticks":
        return compare_rage_series(label, cfg, without, with_, numbers)
    if leg == "power_gain":
        return compare_power_gain(label, cfg, without, with_, numbers)
    if leg == "rage_mark":
        return compare_rage_mark(label, cfg, without, with_, numbers)
    if leg == "rate_attempt":
        l0, l1 = without.get("latches", 0), with_.get("latches", 0)
        numbers.update(
            {
                "latches_without": l0,
                "latches_with": l1,
                "casts_without": without.get("casts_ok"),
                "casts_with": with_.get("casts_ok"),
            }
        )
        if l0 == 0 and l1 == 0:
            return (
                "BLOCKED",
                (
                    f"{label}: underpowered: 0/{without.get('casts_ok')} + 0/{with_.get('casts_ok')} "
                    "vulnerability latches; crit-gated rate needs more casts than budgeted"
                ),
                numbers,
            )
        if l1 > l0:
            return "PASS", f"{label}: vulnerability latches {l0} -> {l1}", numbers
        return "FAIL", f"{label}: latches {l0} -> {l1} (no talent-gated increase)", numbers
    if leg == "regen_attempt":
        g0, g1 = without.get("gain"), with_.get("gain")
        numbers.update({"gain_without": g0, "gain_with": g1})
        if not without.get("go") or not with_.get("go"):
            return (
                "BLOCKED",
                (f"{label}: cast failed without={without.get('reason')} with={with_.get('reason')}"),
                numbers,
            )
        if g0 is None or g1 is None:
            return "BLOCKED", f"{label}: no power samples", numbers
        if g1 - g0 > 0:
            return "PASS", f"{label}: regen window gain {g0} -> {g1}", numbers
        return (
            "FAIL",
            (f"{label}: DEAD MODIFIER candidate: regen gain {g0} -> {g1} (fork predicts increased wisdom bonus)"),
            numbers,
        )
    if leg == "loh_proc":
        numbers.update(
            {"trigger_without": without.get("trigger_latched"), "trigger_with": with_.get("trigger_latched")}
        )
        if not without.get("go"):
            return "BLOCKED", f"{label}: LoH without-talent cast failed: {without.get('reason')}", numbers
        if without.get("trigger_latched"):
            return "FAIL", f"{label}: 20236 latched WITHOUT the talent (trigger not talent-gated?)", numbers
        if not with_.get("go"):
            if with_.get("reason") == sc.SPELL_FAILED_NOT_READY:
                return (
                    "BLOCKED",
                    (f"{label}: cooldown-saved-across-relog: WITH cast NOT_READY; 60min CD blocks the talent side"),
                    numbers,
                )
            return "BLOCKED", f"{label}: LoH with-talent cast failed: {with_.get('reason')}", numbers
        if with_.get("trigger_latched"):
            return "PASS", f"{label}: 20236 armor proc latched only WITH the talent", numbers
        return (
            "FAIL",
            (
                f"{label}: DEAD MODIFIER candidate: 20236 did not latch WITH the talent "
                "(cooldown arm already a shared-path remainder)"
            ),
            numbers,
        )
    raise AssertionError(f"unknown leg {leg}")


def compare_critmean(label: str, xs0: list[float], xs1: list[float], numbers: dict) -> tuple[str, str, dict]:
    # True log crit flags when the measuring leg captured them
    # (Flamestrike re-runs); the amount heuristic otherwise. The
    # heuristic undercounts (~1/3 of true crits: only crits of
    # above-median rolls clear without-max x 1.15), so flag-based
    # verdicts supersede it wherever flags exist.
    flags0 = direct_crit_flags(numbers["without"])
    flags1 = direct_crit_flags(numbers["with"])
    if flags0 and flags1:
        f0 = sum(flags0) / len(flags0)
        f1 = sum(flags1) / len(flags1)
        numbers.update({"flag_without": f0, "flag_with": f1, "nflag_without": len(flags0), "nflag_with": len(flags1)})
        if f1 - f0 >= 0.05 and f1 >= 0.08 and f0 <= 0.10:
            return "PASS", f"{label}: crit fraction {f0:.2f} -> {f1:.2f} (fork +15pp)", numbers
        if f1 <= f0 + 0.02 and f1 < 0.08:
            return (
                "FAIL",
                (f"{label}: DEAD MODIFIER candidate: crit {f0:.2f} -> {f1:.2f} but fork predicts +15pp"),
                numbers,
            )
        return "FAIL", f"{label}: crit shift {f1 - f0:+.2f} outside fork-expected +15pp", numbers
    if not xs0 or not xs1:
        return "BLOCKED", f"{label}: empty damage sample", numbers
    lo, hi = min(xs0), max(xs0)
    f0 = sum(1 for x in xs0 if x > hi * 1.15) / len(xs0)
    f1 = sum(1 for x in xs1 if x > hi * 1.15) / len(xs1)
    numbers.update({"band_without": [lo, hi], "crit_without": f0, "crit_with": f1})
    if f1 - f0 >= 0.05 and f1 >= 0.08 and f0 <= 0.10:
        return "PASS", f"{label}: crit fraction {f0:.2f} -> {f1:.2f} (fork +15pp)", numbers
    if f1 <= f0 + 0.02 and f1 < 0.08:
        return "FAIL", (f"{label}: DEAD MODIFIER candidate: crit {f0:.2f} -> {f1:.2f} but fork predicts +15pp"), numbers
    return "FAIL", f"{label}: crit shift {f1 - f0:+.2f} outside fork-expected +15pp", numbers


def compare_buff_field(label: str, cfg: dict, without: dict, with_: dict, numbers: dict):
    if not without.get("go") or not with_.get("go"):
        return (
            "BLOCKED",
            (f"{label}: buff cast failed without={without.get('reason')} with={with_.get('reason')}"),
            numbers,
        )
    numbers["deltas_without"] = without.get("deltas")
    numbers["deltas_with"] = with_.get("deltas")
    mult = 1.0 + engine_amount(cfg) / 100.0
    # Base buff amounts: every non-bookkeeping field the WITHOUT cast moved
    # (aura slots, talent points, and volatile currents excluded). Derived
    # fields (MAXHEALTH from stamina, MAXPOWER from intellect, ranged damage
    # float-bit patterns) follow the engine's stat-derivation chain, not a
    # direct scale of their own base, so they cannot be checked against
    # int(base * mult); the primary stat fields prove the delta instead.
    skip = (
        "AURA",
        "CHARACTER_POINTS",
        "UNIT_FIELD_MINDAMAGE",
        "UNIT_FIELD_MAXDAMAGE",
        "UNIT_FIELD_MINRANGEDDAMAGE",
        "UNIT_FIELD_MAXRANGEDDAMAGE",
        "UNIT_FIELD_MAXHEALTH",
        "UNIT_FIELD_MAXPOWER",
    )
    base = {}
    for d in without.get("deltas") or []:
        name = str(d.get("name"))
        if any(s in name for s in skip):
            continue
        delta = d["with"] - d["without"]
        if delta != 0:
            base[name] = delta
    withmap = {str(d.get("name")): d["with"] - d["without"] for d in (with_.get("deltas") or [])}
    msgs = []
    dead = 0
    checked = 0
    for fname, b in sorted(base.items()):
        exp = int(b * mult) - b
        if exp == 0:
            msgs.append(f"{fname}: truncation-invisible at this rank (base {b}); skipped")
            continue
        checked += 1
        got = withmap.get(fname)
        if got is None:
            msgs.append(f"{fname}: with-side delta missing")
            continue
        # `got` is the with-side absolute buff amount; the fork-expected
        # absolute is the scaled base `int(b * mult)` (= b + exp).
        if abs(got - (b + exp)) <= 2:
            msgs.append(f"{fname}: {b} -> {got} == fork-expected +{exp}")
        elif got == b:
            dead += 1
            msgs.append(f"{fname}: DEAD? with-side {got} == without-side {b} (fork predicts +{exp})")
        else:
            msgs.append(f"{fname}: wrong magnitude {b} -> {got} vs +{exp}")
    numbers["fields"] = msgs
    if checked == 0:
        return "BLOCKED", f"{label}: no separable buff-field baseline moved: " + "; ".join(msgs), numbers
    if dead == checked:
        return "FAIL", f"{label}: DEAD MODIFIER candidate: " + "; ".join(msgs), numbers
    if all("==" in m or "skipped" in m for m in msgs):
        return "PASS", f"{label}: " + "; ".join(msgs), numbers
    return "FAIL", f"{label}: " + "; ".join(msgs), numbers


def compare_rage_series(label: str, cfg: dict, without: dict, with_: dict, numbers: dict):
    if not without.get("go") or not with_.get("go"):
        return (
            "BLOCKED",
            (f"{label}: Bloodrage cast failed without={without.get('reason')} with={with_.get('reason')}"),
            numbers,
        )
    s0, s1 = without.get("series", []), with_.get("series", [])
    i0 = (s0[0] - without.get("before", 0)) if s0 else None
    i1 = (s1[0] - with_.get("before", 0)) if s1 else None
    numbers.update({"instant_without": i0, "instant_with": i1})
    if i0 is None or i1 is None:
        return "BLOCKED", f"{label}: empty rage series", numbers
    # Fork-expected: instant +100 without, +150 with (flat +50). Combat
    # income/decay moves both sides, so compare instant gains, tol +-15.
    if abs(i0 - 100) > 30:
        return "BLOCKED", f"{label}: without-side instant {i0} != ~100 (pool not rage-clean?)", numbers
    if abs((i1 - i0) - 50) <= 15:
        return "PASS", f"{label}: instant rage {i0} -> {i1} == fork-expected +50", numbers
    if abs(i1 - i0) <= 15:
        return (
            "FAIL",
            (
                f"{label}: DEAD MODIFIER candidate: instant rage {i0} -> {i1} "
                "(fork predicts +50 flat on the energize value)"
            ),
            numbers,
        )
    return "FAIL", f"{label}: instant rage {i0} -> {i1} vs fork-expected +50", numbers


def compare_power_gain(label: str, cfg: dict, without: dict, with_: dict, numbers: dict):
    if not without.get("go") or not with_.get("go"):
        return "BLOCKED", (f"{label}: cast failed without={without.get('reason')} with={with_.get('reason')}"), numbers
    g0, g1 = without.get("gain"), with_.get("gain")
    numbers.update({"gain_without": g0, "gain_with": g1})
    affected = cfg["affected"]
    if affected == 1454:  # Life Tap x1.20 (dummy-aura script path, FSR-quiet window)
        if g0 in (19, 20) and g1 in (22, 24):
            return "PASS", f"{label}: mana {g0} -> {g1} (fork x1.20 script path)", numbers
        if g0 in (19, 20) and g1 in (19, 20):
            return "FAIL", f"{label}: DEAD MODIFIER candidate: mana {g0} -> {g1}", numbers
        return "FAIL", f"{label}: mana {g0} -> {g1} vs fork-expected ~19/20 -> ~22-24", numbers
    if affected == 18499:  # Berserker Rage is a PLAN remainder (proc-dead-data); this guard
        # only fires if the PLAN entry is ever re-measured.
        return "BLOCKED", f"{label}: Berserker Rage is a named remainder, not power_gain", numbers
    raise AssertionError(f"power_gain on unexpected spell {affected}")


def compare_rage_mark(label: str, cfg: dict, without: dict, with_: dict, numbers: dict):
    un0 = [x for x in without.get("unmarked", []) if isinstance(x, (int, float))]
    mk0 = [x for x in without.get("marked", []) if isinstance(x, (int, float))]
    mk1 = [x for x in with_.get("marked", []) if isinstance(x, (int, float))]
    un1 = [x for x in with_.get("unmarked", []) if isinstance(x, (int, float))]
    m_un0, m_mk0, m_mk1, m_un1 = mean(un0), mean(mk0), mean(mk1), mean(un1)
    numbers.update(
        {
            "mean_unmarked_without": m_un0,
            "mean_marked_without": m_mk0,
            "mean_marked_with": m_mk1,
            "mean_unmarked_with": m_un1,
        }
    )
    if m_un0 is None or m_mk0 is None:
        return "BLOCKED", f"{label}: gate sample empty", numbers
    gate = m_mk0 / m_un0 if m_un0 else None
    if gate is None or abs(gate - 1.0) < 0.03:
        return (
            "BLOCKED",
            (
                f"{label}: BASE-MARK-INERT: marked {m_mk0} vs unmarked {m_un0} "
                "(engine ignores mark RAP: auras 68/127 unmodeled); talent delta unmeasurable"
            ),
            numbers,
        )
    if m_mk1 is None:
        return "BLOCKED", f"{label}: with-side marked sample empty", numbers
    if m_mk1 > m_mk0 and (m_un1 is None or abs(m_un1 - m_un0) / (m_un0 or 1) < 0.10):
        return (
            "PASS",
            (f"{label}: marked {m_mk0:.1f} -> {m_mk1:.1f} with talent (unmarked control {m_un0:.1f} -> {m_un1})"),
            numbers,
        )
    if abs(m_mk1 - m_mk0) / (m_mk0 or 1) < 0.05:
        return (
            "FAIL",
            (
                f"{label}: DEAD MODIFIER candidate: marked {m_mk0:.1f} -> {m_mk1:.1f} "
                "but fork predicts increased mark AP"
            ),
            numbers,
        )
    return "FAIL", f"{label}: marked {m_mk0:.1f} -> {m_mk1:.1f}, unmarked {m_un0:.1f} -> {m_un1}", numbers


def run_one(
    class_name: str, item: dict, seed_all: list[int], account: str, account_id: int, guid: int, names: dict, table: dict
) -> dict:
    """With/without differential for one Improved-X talent. Returns result row."""
    target = item["spell_id"]
    cfg = mi.PLAN[target]
    row = {
        "class": class_name,
        "spell_id": target,
        "name": item["name"],
        "leg": cfg["leg"],
        "affected": cfg["affected"],
    }
    if cfg["leg"] == "remainder":
        # No wire contact and no Talent.dbc position needed: some audited
        # passives (Pummel/Challenging-Shout ranks) have no talent learn
        # path at all (JEF-37 R2 phantom rows).
        return {**row, "verdict": "BLOCKED", "reason": "named-remainder", "evidence": cfg["reason"]}
    pos = talent_pos(target)
    talent_id, rank = pos["talent_id"], pos["rank"]
    row.update({"talent_id": talent_id, "talent_rank": rank})
    seed = [s for s in seed_all if s != target]
    assert len(seed) == len(seed_all) - 1, f"{target} not in class seed"
    # The affected spell lives in the base class seed, not necessarily in a
    # JEF-36 rotation file's seed: always seed it (same-class trainable spell).
    if cfg["affected"] not in seed:
        seed = sorted(seed + [cfg["affected"]])
    # Measuring instruments that are not the subject (Arcane Shot for the
    # mark legs) ride along the same way.
    for extra in cfg.get("extra_seed", []):
        if extra not in seed:
            seed = sorted(seed + [extra])

    dmg_self = None
    full_power = False
    set_powers: dict[int, int] | None = None
    if cfg["leg"] == "ticks" and cfg["affected"] == 25299:
        dmg_self = 1000  # Rejuvenation on damaged self
    if cfg["leg"] == "cost" and cfg["affected"] == 2050:
        dmg_self = 1000  # observe the heal alongside the cost
    if cfg["leg"] == "loh_proc":
        dmg_self = 1500
        full_power = True
    if cfg["leg"] == "regen_attempt":
        set_powers = {23: 250}  # regen needs headroom, never a saturating pool
    if cfg["leg"] == "power_gain" and cfg["affected"] == 1454:
        dmg_self = 1500  # Life Tap needs damageable health, off-max mana
        set_powers = {23: 1000}
    if cfg["leg"] == "power_gain" and cfg["affected"] == 18499:
        set_powers = {24: 0}  # Berserker Rage delta off an empty rage pool
    if cfg["leg"] == "rage_ticks":
        set_powers = {24: 0}  # Bloodrage instant off an empty pool (avoids max clamp)

    def leg_once(learn: bool) -> dict | None:
        client, driver, guid_, _account_id = login_seeded(
            class_name, seed, dmg_self=dmg_self, full_power=full_power, set_powers=set_powers
        )
        try:
            drain(driver, 1.0)
            if learn:
                if target in snapshot_values(driver, guid_).values():
                    return {
                        "harness": "contaminated-baseline",
                        "detail": f"spell {target} already present before learning",
                    }
                if not learn_talent(driver, talent_id, rank):
                    return {
                        "harness": "learn-rejected",
                        "detail": f"no SMSG_LEARNED_SPELL for talent {talent_id} rank {rank}",
                    }
                drain(driver, 1.0)
            used: set[int] = set()
            return run_side(driver, guid_, used, class_name, cfg, names, table)
        finally:
            smoke.logout(client, f"modifier-isolation-{target}-{int(learn)}")

    # Casttime and healcrit legs: one cast per fresh login. Gray-mob
    # pushback contaminates GO latency once wolves engage (first cast of a
    # login is reliably clean), and the fixture mana pool caps multi-cast
    # legs (Regrowth 880x10 overflows); each sample gets its own login.
    if cfg["leg"] in ("casttime", "healcrit"):
        return run_single_cast_series(class_name, item, seed, talent_id, rank, dmg_self, full_power, names, table)
    try:
        without = leg_once(False)
    except Exception as exc:  # noqa: BLE001
        return {
            **row,
            "verdict": "BLOCKED",
            "reason": "harness-error",
            "evidence": f"without-side: {type(exc).__name__}: {exc}",
        }
    if isinstance(without, dict) and "harness" in without:
        return {**row, "verdict": "BLOCKED", "reason": without["harness"], "evidence": without["detail"]}
    try:
        with_ = leg_once(True)
    except Exception as exc:  # noqa: BLE001
        return {
            **row,
            "verdict": "BLOCKED",
            "reason": "harness-error",
            "evidence": f"with-side: {type(exc).__name__}: {exc}",
        }
    if isinstance(with_, dict) and "harness" in with_:
        reason = with_["harness"]
        if reason == "learn-rejected":
            return {**row, "verdict": "BLOCKED", "reason": reason, "evidence": with_["detail"], "without": without}
        return {**row, "verdict": "BLOCKED", "reason": reason, "evidence": with_["detail"]}
    verdict, evidence, numbers = compare_sides(class_name, item, cfg, without, with_, table)
    return {**row, "verdict": verdict, "evidence": evidence, "numbers": numbers}


def run_healcrit_series(n: int, one_cast, row: dict, class_name: str, item: dict, cfg: dict, table: dict) -> dict:
    """Healcrit aggregation over per-login single casts."""
    without_logs, with_logs = [], []
    without_ok = with_ok = 0
    for learn in (False, True):
        for _ in range(n):
            try:
                r = one_cast(learn)
            except Exception as exc:  # noqa: BLE001
                side = "without" if not learn else "with"
                return {
                    **row,
                    "verdict": "BLOCKED",
                    "reason": "harness-error",
                    "evidence": f"{side}-side: {type(exc).__name__}: {exc}",
                }
            if "harness" in r:
                if r["harness"] == "learn-rejected":
                    return {
                        **row,
                        "verdict": "BLOCKED",
                        "reason": r["harness"],
                        "evidence": "no SMSG_LEARNED_SPELL for talent rank",
                    }
                return {**row, "verdict": "BLOCKED", "reason": r["harness"], "evidence": "baseline issue"}
            (without_logs if not learn else with_logs).extend(r.get("logs", []))
            if learn:
                with_ok += r.get("casts_ok", 0)
            else:
                without_ok += r.get("casts_ok", 0)
    without = {"casts_ok": without_ok, "n": n, "logs": without_logs}
    with_ = {"casts_ok": with_ok, "n": n, "logs": with_logs}
    verdict, evidence, numbers = compare_sides(class_name, item, cfg, without, with_, table)
    return {**row, "verdict": verdict, "evidence": evidence, "numbers": numbers}


def run_single_cast_series(
    class_name: str,
    item: dict,
    seed: list[int],
    talent_id: int,
    rank: int,
    dmg_self: int | None,
    full_power: bool,
    names: dict,
    table: dict,
) -> dict:
    """Casttime/healcrit differential with one cast per fresh login."""
    target = item["spell_id"]
    cfg = mi.PLAN[target]
    n = cfg.get("n", 5)
    row = {
        "class": class_name,
        "spell_id": target,
        "name": item["name"],
        "leg": cfg["leg"],
        "affected": cfg["affected"],
        "talent_id": talent_id,
        "talent_rank": rank,
    }

    def one_cast(learn: bool) -> dict:
        client, driver, guid_, _account_id = login_seeded(class_name, seed, dmg_self=dmg_self, full_power=full_power)
        try:
            drain(driver, 1.0)
            if learn:
                if target in snapshot_values(driver, guid_).values():
                    return {"harness": "contaminated-baseline"}
                if not learn_talent(driver, talent_id, rank):
                    return {"harness": "learn-rejected"}
                drain(driver, 1.0)
            used: set[int] = set()
            res = run_side(driver, guid_, used, class_name, {**cfg, "n": 1}, names, table)
            if isinstance(res, dict) and "harness" in res:
                return res
            if cfg["leg"] == "healcrit":
                return {"logs": res.get("logs", []), "casts_ok": res.get("casts_ok", 0)}
            lat = (res.get("latencies_ms") or [None])[0]
            out = (res.get("outcomes") or [{}])[0]
            return {"latency_ms": lat, "outcome": out}
        finally:
            smoke.logout(client, f"modifier-isolation-{target}-ct-{int(learn)}")

    if cfg["leg"] == "healcrit":
        return run_healcrit_series(n, one_cast, row, class_name, item, cfg, table)
    without_lats, with_lats, without_out, with_out = [], [], [], []
    for _ in range(n):
        try:
            r = one_cast(False)
        except Exception as exc:  # noqa: BLE001
            return {
                **row,
                "verdict": "BLOCKED",
                "reason": "harness-error",
                "evidence": f"without-side: {type(exc).__name__}: {exc}",
            }
        if "harness" in r:
            return {**row, "verdict": "BLOCKED", "reason": r["harness"], "evidence": "without-side baseline issue"}
        without_lats.append(r["latency_ms"])
        without_out.append(r["outcome"])
    for _ in range(n):
        try:
            r = one_cast(True)
        except Exception as exc:  # noqa: BLE001
            return {
                **row,
                "verdict": "BLOCKED",
                "reason": "harness-error",
                "evidence": f"with-side: {type(exc).__name__}: {exc}",
            }
        if "harness" in r:
            reason = r["harness"]
            if reason == "learn-rejected":
                return {
                    **row,
                    "verdict": "BLOCKED",
                    "reason": reason,
                    "evidence": "no SMSG_LEARNED_SPELL for talent rank",
                }
            return {**row, "verdict": "BLOCKED", "reason": reason, "evidence": "with-side baseline issue"}
        with_lats.append(r["latency_ms"])
        with_out.append(r["outcome"])
    without = {
        "latencies_ms": without_lats,
        "outcomes": [
            {
                "ok": bool(o.get("ok")),
                "reason": o.get("reason"),
                "damage": o.get("damage", []),
                "heal": o.get("heal", []),
            }
            for o in without_out
        ],
    }
    with_ = {
        "latencies_ms": with_lats,
        "outcomes": [
            {
                "ok": bool(o.get("ok")),
                "reason": o.get("reason"),
                "damage": o.get("damage", []),
                "heal": o.get("heal", []),
            }
            for o in with_out
        ],
    }
    verdict, evidence, numbers = compare_sides(class_name, item, cfg, without, with_, table)
    return {**row, "verdict": verdict, "evidence": evidence, "numbers": numbers}


def run_class_diffs(class_name: str, only: list[int] | None) -> int:
    maybe_retarget_port()
    table = pd.load_spell_table()
    names = pd.load_field_names()
    inv = [p for p in mi.audited_improved_x() if p["class"] == class_name]
    if only:
        inv = [p for p in inv if p["spell_id"] in only]
    try:
        account = sc.CLASS_ACCOUNT[class_name]
    except KeyError:
        print(f"modifier-isolation {class_name}: no §2 fixture", file=sys.stderr)
        return 2
    char_name = sc.CLASS_CHAR[class_name]
    guid = sc.guid_of(char_name)
    account_id = int(smoke.sql_scalar("realmd", f"SELECT id FROM account WHERE username='{account}'"))
    out_path = mi.EVIDENCE_DIR / f"results-{class_name}-modifier-isolation.jsonl"

    def seed_all_for(item: dict) -> list[int]:
        stem = item["source"][len("results-") : -len(".jsonl")]
        spells = pd.result_row_spells(item["source"], class_name)
        historic = pd.manifest_talent(stem)
        if historic is not None:
            known, required = historic
            spells |= set(known) | set(required)
        spells |= set(sc.SETUP_SPELLS.get(class_name, ()))
        if item["spell_id"] in spells:
            return sorted(spells)
        matrix_path = pd.matrix_for_source(item["source"], pd.manifest_matrix_map())
        if matrix_path is not None:
            doc = json.loads(pathlib.Path(matrix_path).read_text())
            return sc.seed_spells_for(class_name, doc)
        return sc.seed_spells_for(class_name, sc.matrix_doc_for(class_name))

    def emit(res: dict) -> None:
        with open(out_path, "a") as fh:
            fh.write(json.dumps(res) + "\n")
        print(
            f"ROW {class_name} {res['spell_id']} {res.get('name')}: "
            f"{res['verdict']} | {res.get('reason', '')} {res.get('evidence', '')}"
        )

    def leg() -> None:
        results: list[dict] = []
        if out_path.exists():
            out_path.unlink()
        sc.acquire_lock()
        try:
            for item in inv:
                try:
                    res = run_one(class_name, item, seed_all_for(item), account, account_id, guid, names, table)
                    # Retry once on transient BLOCKED only: FAIL is a
                    # deterministic engine measurement, not a flake.
                    if res.get("verdict") == "BLOCKED" and res.get("reason") not in (
                        "contaminated-baseline",
                        "learn-rejected",
                        "named-remainder",
                        "harness-error",
                    ):
                        time.sleep(1.0)
                        second = run_one(class_name, item, seed_all_for(item), account, account_id, guid, names, table)
                        second["retried"] = True
                        second["first_attempt"] = {k: res.get(k) for k in ("verdict", "reason", "evidence")}
                        res = second
                except Exception as exc:  # noqa: BLE001
                    res = {k: item.get(k) for k in ("class", "spell_id", "name")}
                    res.update(
                        {"verdict": "BLOCKED", "reason": "harness-error", "evidence": f"{type(exc).__name__}: {exc}"}
                    )
                results.append(res)
                emit(res)
        finally:
            sc.release_lock()
        counts: dict[str, int] = {}
        for res in results:
            counts[res["verdict"]] = counts.get(res["verdict"], 0) + 1
        print(f"modifier-isolation {class_name}: {len(results)} rows, {json.dumps(counts, sort_keys=True)}")

    sc.run_leg_with_log(class_name, leg, label="-modifier-isolation")
    return 0
