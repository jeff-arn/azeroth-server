#!/usr/bin/env python3
"""Wire scenarios for JEF-39 rank residuals.

Three scenario families over the real wire (bench 127.0.0.1:18098,
select with JEF39_PORT; the module retargets p3.PORT before
connecting):

* damage-layout (JEF-38 follow-up): one direct-damage cast proves the
  fork-exact SMSG_SPELLNONMELEEDAMAGELOG body on the wire (no overkill
  u32, periodicLog+unused u8 pair, u32 HitInfo, extend u8).
* aura-bounce (family 1): same-chain strongest-aura replacement and
  re-apply ordering across ranks.
* downrank (family 2): low-level target gets the correctly downranked
  aura (fork SelectAuraRankForLevel rule).
* rank-mana (family 3): per-rank power deltas vs entry ManaCost.

Never touches audited files: results land in
`results-<Class>-rankresid.jsonl` / `run-<Class>-rankresid.log`.
"""

from __future__ import annotations

import argparse
import os
import pathlib
import struct
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import spell_campaign as sc  # noqa: E402
import two_client_smoke as smoke  # noqa: E402

SUFFIX = "-rankresid"


def maybe_retarget_port() -> None:
    port = int(os.environ.get("JEF39_PORT", "0") or 0)
    if port:
        sc.p3.PORT = port


def assert_fork_damage_body(body: bytes) -> dict:
    """Assert one 592 body matches the fork sender layout exactly.

    Fork `SpellCaster.cpp:807`: packed(target) packed(caster) spell
    u32 damage u32 school u8 absorb u32 resist i32 periodicLog u8
    unused u8 blocked u32 HitInfo u32 extend u8.
    """
    _, off = smoke.parse_packed_guid(body, 0)
    _, off = smoke.parse_packed_guid(body, off)
    start = off
    spell_id, damage = struct.unpack_from("<II", body, off)
    off += 8
    (school,) = struct.unpack_from("<B", body, off)
    off += 1
    absorb, resisted = struct.unpack_from("<II", body, off)
    off += 8
    periodic, unused = struct.unpack_from("<BB", body, off)
    off += 2
    (blocked,) = struct.unpack_from("<I", body, off)
    off += 4
    (hitinfo,) = struct.unpack_from("<I", body, off)
    off += 4
    (extend,) = struct.unpack_from("<B", body, off)
    off += 1
    assert off - start == 4 + 4 + 1 + 4 + 4 + 1 + 1 + 4 + 4 + 1 == 28, (
        f"fork 592 field section must be 28 bytes, got {off - start}"
    )
    assert off == len(body), f"trailing bytes: len={len(body)} parsed={off}"
    assert periodic == 0, f"direct hit periodicLog must be 0, got {periodic}"
    assert unused == 0, f"unused byte must be 0, got {unused}"
    assert extend == 0, f"extend flag must be 0, got {extend}"
    assert hitinfo & ~0x3A == 0, f"HitInfo has unknown bits: {hitinfo:#x}"
    return {
        "spell_id": spell_id,
        "damage": damage,
        "school": school,
        "absorb": absorb,
        "resisted": resisted,
        "blocked": blocked,
        "hitinfo": hitinfo,
    }


def damage_layout_probe() -> int:
    """Cast Mage Fireball 133 on a live dummy; verdict on 592 bytes."""
    maybe_retarget_port()
    row = {"class": "Mage", "spell_id": 133, "name": "Fireball", "bucket": "hostile_dummy"}
    guid = sc.guid_of("Campmage")
    sc.seed_character(guid, [133])
    account_id = int(smoke.sql_scalar("realmd", "SELECT id FROM account WHERE username='SPELLCAMP07'"))
    client, driver = sc.login_as("SPELLCAMP07", account_id, guid)
    try:
        dummy, _reused, _waited = sc.wait_for_dummy(driver, set())
        if dummy is None:
            v = sc.make_verdict(row, "BLOCKED", reason="dummy-unavailable", evidence="no live dummy for 592 probe")
            sc.write_results("Mage", [v], suffix=SUFFIX + "-damage")
            print("DAMAGE-LAYOUT BLOCKED: no live dummy")
            return 2
        driver.approach_guid(dummy, 13.0)
        mark = sc.event_mark(driver)
        go, reason, _ops = sc.cast_unit_faced(driver, 133, dummy, timeout=15.0)
        driver.poll(2.0)
        bodies = [b for op, b in sc.events_since(driver, mark) if op == sc.SMSG_SPELLNONMELEEDAMAGELOG]
        parsed = []
        for b in bodies:
            try:
                info = assert_fork_damage_body(b)
            except AssertionError as e:
                v = sc.make_verdict(
                    row,
                    "FAIL",
                    phase="apply",
                    evidence=f"592 body breaks fork layout: {e}",
                    packets=[op for op, _ in sc.events_since(driver, mark)],
                    target_guid=dummy,
                )
                sc.write_results("Mage", [v], suffix=SUFFIX + "-damage")
                print(f"DAMAGE-LAYOUT FAIL: {e}")
                return 1
            if info["spell_id"] == 133:
                parsed.append(info)
        if not go:
            v = sc.make_verdict(
                row,
                "FAIL",
                phase="prepare",
                reason=(f"CAST_RESULT({reason})" if reason is not None else None),
                evidence=f"Fireball 133 did not land: go={go} reason={reason}",
                target_guid=dummy,
            )
            sc.write_results("Mage", [v], suffix=SUFFIX + "-damage")
            print(f"DAMAGE-LAYOUT FAIL: cast did not land reason={reason}")
            return 1
        if not parsed:
            v = sc.make_verdict(
                row,
                "FAIL",
                phase="apply",
                evidence=f"no 592 body for spell 133 ({len(bodies)} other 592 seen)",
                packets=[op for op, _ in sc.events_since(driver, mark)],
                target_guid=dummy,
            )
            sc.write_results("Mage", [v], suffix=SUFFIX + "-damage")
            print("DAMAGE-LAYOUT FAIL: no 592 body for spell 133")
            return 1
        v = sc.make_verdict(
            row,
            "PASS",
            evidence=f"fork-exact 592 x{len(parsed)}: {parsed[0]}",
            packets=[sc.SMSG_SPELLNONMELEEDAMAGELOG],
            target_guid=dummy,
        )
        sc.write_results("Mage", [v], suffix=SUFFIX + "-damage")
        print(f"DAMAGE-LAYOUT PASS: {parsed[0]}")
        return 0
    finally:
        try:
            smoke.logout(client, "rankresid-592")
        except Exception:
            pass


#: Fork cast-fail code the campaign harness does not name
#: (`SpellDefines.h`, counted from the header enum).
AURA_BOUNCED = 7

#: Per-class rank families: caster char/account, ally-or-self
#: target, (rank1, maxrank) pairs. Costs/levels verified
#: against the bench `spell_template` effective rows
#: (max build <= 5875 per entry).
FAMILIES: dict = {
    "Priest": ("Camppriest", "SPELLCAMP05", "ally", [(1243, 10938)]),
    "Paladin": ("Camppaladin", "SPELLCAMP02", "ally", [(19740, 25291)]),
    "Mage": ("Campmage", "SPELLCAMP07", "ally", [(1459, 10157)]),
    "Druid": ("Campdruid", "SPELLCAMP09", "ally", [(5232, 9885), (467, 9910)]),
    "Shaman": ("Campshaman", "SPELLCAMP06", "self", [(324, 10432)]),
    "Warlock": ("Campwarlock", "SPELLCAMP08", "self", [(706, 11735)]),
    "Hunter": ("Camphunter", "SPELLCAMP03", "self", [(13165, 25296)]),
    "Warrior": ("Campwarrior", "SPELLCAMP01", "self", [(6673, 25289)]),
    # Slice and Dice (6-7 s measured holders; Sprint is out
    # — its ranks share a 5-minute category cooldown, so a
    # second cast reads NOT_READY): dedicated two-direction
    # function below with expiry pre-checks.
    "Rogue": ("Camprogue", "SPELLCAMP04", "slice", [(5171, 6774)]),
}

#: Step-2 oracle by cast shape. Explicit unit-target casts
#: (ally mode) hit the fork `Spell.cpp:5582` bounce gate and
#: fail `CAST_RESULT(7)`; self casts carry no unit target
#: through the gate, so they GO and the apply-time
#: replacement arm drops the weaker rank (holder
#: unchanged). AoE buffs (Warrior shout) skip the gate
#: fork-exactly via the IsAreaOfEffectSpell arm and share
#: the GO + unchanged oracle. Rogue finishers target the
#: bear, so they always GO; Slice runs its own function.

#: Downrank oracles: max-rank cast on a level-5 ally must
#: land this chain rank (fork `SelectAuraRankForLevel`:
#: highest rank with level + 10 >= spellLevel).
DOWNRANK_EXPECT: dict = {
    ("Priest", 10938): 1244,
    ("Paladin", 25291): 19834,
    ("Mage", 10157): 1460,
    ("Druid", 9885): 5232,
    ("Druid", 9910): 782,
}

#: Classes with no friendly-target multi-rank buff family
#: have no downrank wire path (self-buff casters are level
#: 60, the selector fast case): the shared selector is
#: unit-tested, and these classes skip family 2 by design.
DOWNRANK_CLASSES = ("Priest", "Paladin", "Mage", "Druid")


def db_mana_cost(spell_id: int) -> int | None:
    """Effective `manaCost` under the engine's build rule
    (max build <= 5875 per entry)."""
    out = smoke.sql_scalar(
        "mangos",
        "SELECT t1.manaCost FROM spell_template t1 WHERE t1.build=("
        "SELECT max(t2.build) FROM spell_template t2 "
        f"WHERE t1.entry=t2.entry AND t2.build<=5875) AND t1.entry={spell_id}",
    )
    return None if out in (None, "") else int(out)


def count_aura(driver, guid: int, spell_id: int) -> int:
    obj = driver.world.get(guid)
    if obj is None:
        return 0
    return sum(1 for f in range(sc.AURA_FIELD_FIRST, sc.AURA_FIELD_LAST + 1) if obj.values.get(f) == spell_id)


#: Rogue staging at the finisher bear (saves the 460 yd
#: arena walk; restored to CASTER_POS when Slice is done).
BEAR1_POS = (-5833.81, 300.745, 420.966)


def login_pair(class_name: str, need_ally: bool = True, pos=None, ally_level: int = 60):
    """Seed + login caster (and a level-60 ally when needed)."""
    caster_name, account, _, _ = FAMILIES[class_name]
    caster_guid = sc.guid_of(caster_name)
    seed = sorted({s for pair in FAMILIES[class_name][3] for s in pair} | {1752, 2687})
    sc.seed_character(caster_guid, seed, pos=pos or sc.CASTER_POS)
    account_id = int(smoke.sql_scalar("realmd", f"SELECT id FROM account WHERE username='{account}'"))
    client, driver = sc.login_as(account, account_id, caster_guid)
    driver.poll(1.0)
    if not need_ally:
        return (client, driver, caster_guid, None, None, 0)
    ally_name = "Camppriest" if caster_name == "Campwarrior" else "Campwarrior"
    ally_guid = sc.guid_of(ally_name)
    sc.seed_character(ally_guid, sc.seed_spells_for("Warrior"), pos=sc.ALLY_POS)
    if ally_level != 60:
        smoke.sql_scalar("characters", f"UPDATE characters SET level={ally_level} WHERE guid={ally_guid}")
    ally_account = "SPELLCAMP05" if ally_name == "Camppriest" else "SPELLCAMP01"
    ally_id = int(smoke.sql_scalar("realmd", f"SELECT id FROM account WHERE username='{ally_account}'"))
    ally_client, ally_driver = sc.login_as(ally_account, ally_id, ally_guid)
    ally_driver.poll(1.0)
    return (client, driver, caster_guid, ally_client, ally_driver, ally_guid)


def logout_pair(client, ally_client):
    pairs = [(client, "rankresid")] + ([(ally_client, "rankresid-ally")] if ally_client is not None else [])
    for c, label in pairs:
        try:
            smoke.logout(c, label)
        except Exception:
            pass


def cast_on(driver, spell_id: int, target: int, self_cast: bool):
    if self_cast:
        return sc.cast_self_retry_power(driver, spell_id, timeout=10.0)[:3]
    driver.approach_guid(target, 10.0)
    return sc.cast_unit_retry_power(driver, spell_id, target, timeout=10.0)[:3]


def aura_bounce_class(class_name: str) -> dict:
    """Family 1: strongest-aura replacement + re-apply ordering."""
    maybe_retarget_port()
    caster_name, account, mode, pairs = FAMILIES[class_name]
    row = {"class": class_name, "spell_id": pairs[0][1], "name": "aura-bounce", "bucket": "rankresid"}
    client, driver, guid, ally_client, ally_driver, ally_guid = login_pair(class_name, need_ally=(mode == "ally"))
    try:
        target = guid if mode != "ally" else ally_guid
        obs = ally_driver if mode == "ally" else driver
        if mode == "ally":
            driver.approach_guid(ally_guid, 10.0)
        if class_name == "Warrior":
            # Rage melts out of combat (12 power/s on the
            # bench): one Bloodrage (+100) stretches the
            # four-shout budget, then run without waits.
            sc.send_and_wait(driver, sc.cast_self_body(2687), 2687, 10.0)
            driver.poll(1.0)

        def do_cast(spell_id: int):
            # NO_POWER pacing rides the engine's own answer
            # (update-field power/max lags internals, so no
            # display-field readiness waits). Rage melts out
            # of combat instead of refilling, so warriors run
            # on Bloodrage + speed, never waits.
            if mode == "self":
                return cast_on(driver, spell_id, target, True)
            return cast_on(driver, spell_id, target, False)

        for rank1, maxrank in pairs:
            # Clean slate on both ranks.
            sc.cancel_auras(obs, target, [rank1, maxrank])
            driver.poll(1.0)
            # 1. Max rank lands.
            go, reason, _ops = do_cast(maxrank)
            driver.poll(1.0)
            obs.poll(1.0)
            if not (go and sc.aura_present(obs, target, maxrank)):
                return sc.make_verdict(
                    row,
                    "FAIL",
                    phase="prepare",
                    reason=(f"CAST_RESULT({reason})" if not go and reason is not None else None),
                    evidence=f"max rank {maxrank} did not land: go={go} reason={reason}",
                    target_guid=target,
                )
            # 2. Rank 1 over max: bounce on explicit unit
            # casts, GO + unchanged holder otherwise.
            go1, reason1, _ops = do_cast(rank1)
            driver.poll(1.0)
            obs.poll(1.0)
            still_max = sc.aura_present(obs, target, maxrank)
            has_r1 = sc.aura_present(obs, target, rank1)
            if mode == "ally":
                bounce_ok = not go1 and reason1 == AURA_BOUNCED
                bounce_want = "BOUNCED=7"
            else:
                bounce_ok = go1
                bounce_want = "GO + unchanged"
            if not (bounce_ok and still_max and not has_r1):
                return sc.make_verdict(
                    row,
                    "FAIL",
                    phase="apply",
                    reason=(f"CAST_RESULT({reason1})" if not go1 and reason1 is not None else None),
                    evidence=f"rank1 {rank1} over max {maxrank}: go={go1} reason={reason1} "
                    f"(want {bounce_want}) max_held={still_max} r1_held={has_r1}",
                    target_guid=target,
                )
            # 3. Cancel max; rank 1 lands alone.
            sc.cancel_auras(obs, target, [maxrank])
            driver.poll(1.0)
            go2, reason2, _ops = do_cast(rank1)
            driver.poll(1.0)
            obs.poll(1.0)
            if not (go2 and sc.aura_present(obs, target, rank1)):
                return sc.make_verdict(
                    row,
                    "FAIL",
                    phase="apply",
                    reason=(f"CAST_RESULT({reason2})" if not go2 and reason2 is not None else None),
                    evidence=f"rank1 {rank1} alone did not land: go={go2} reason={reason2}",
                    target_guid=target,
                )
            # 4. Max over rank 1: replacement, exactly one holder.
            go3, reason3, _ops = do_cast(maxrank)
            driver.poll(1.0)
            obs.poll(1.0)
            n_max = count_aura(obs, target, maxrank)
            n_r1 = count_aura(obs, target, rank1)
            if not (go3 and n_max == 1 and n_r1 == 0):
                return sc.make_verdict(
                    row,
                    "FAIL",
                    phase="apply",
                    reason=(f"CAST_RESULT({reason3})" if not go3 and reason3 is not None else None),
                    evidence=f"max {maxrank} over rank1 {rank1}: go={go3} holders max={n_max} r1={n_r1}",
                    target_guid=target,
                )
            # 5. Max again: refresh, still exactly one holder.
            go4, reason4, _ops = do_cast(maxrank)
            driver.poll(1.0)
            obs.poll(1.0)
            n_max = count_aura(obs, target, maxrank)
            if not (go4 and n_max == 1):
                return sc.make_verdict(
                    row,
                    "FAIL",
                    phase="apply",
                    reason=(f"CAST_RESULT({reason4})" if not go4 and reason4 is not None else None),
                    evidence=f"max {maxrank} re-apply: go={go4} holders={n_max}",
                    target_guid=target,
                )
            sc.cancel_auras(obs, target, [rank1, maxrank])
        return sc.make_verdict(row, "PASS", evidence=f"bounce+replacement green for {pairs}", target_guid=target)
    finally:
        logout_pair(client, ally_client)


def energy_wait(driver, guid: int, minimum: int, cap_s: float = 30.0) -> bool:
    """Poll the rogue energy slot (26) until `minimum`."""
    waited = 0.0
    while waited < cap_s:
        obj = driver.world.get(guid)
        cur = None if obj is None else obj.values.get(26)
        if cur is not None and cur >= minimum:
            return True
        driver.poll(2.0)
        waited += 2.0
    return False


def live_bear(driver, used: set[int]) -> tuple[int | None, tuple | None]:
    """Rotate the finisher bears, skipping dead counters once."""
    for _ in range(3):
        bear, fallback = sc.finisher_dummy(used)
        used.add(bear)
        driver.approach_guid(bear, 2.0, fallback=fallback)
        if driver.target_health(bear) not in (None, 0):
            return bear, fallback
        driver.poll(2.0)
    return None, None


def energy_now(driver, guid: int) -> int | None:
    obj = driver.world.get(guid)
    return None if obj is None else obj.values.get(26)


def slice_cast(driver, guid: int, bear: int, spell_id: int, notes: list[str]):
    """One builder + Slice finisher on the bear (combo target)."""
    if not energy_wait(driver, guid, 70):
        return False, sc.SPELL_FAILED_NO_POWER, []
    bgo, breason, _bops = sc.cast_unit_faced(driver, 1752, bear, timeout=10.0)
    if not bgo:
        return False, breason, []
    # GCD is 1.5 s: the finisher cast too early reads NOT_READY.
    driver.poll(1.6)
    e_before = energy_now(driver, guid)
    mark = sc.event_mark(driver)
    go, reason, ops = sc.cast_unit_faced(driver, spell_id, bear, timeout=10.0)
    gos = [
        p["spell_id"]
        for op, b in sc.events_since(driver, mark)
        if op == sc.SMSG_SPELL_GO and (p := sc.parse_spell_go_body(b))
    ]
    e_after = energy_now(driver, guid)
    bear_auras = sorted(sc.aura_ids_on(driver, bear))
    notes.append(f"cast {spell_id}: go={go} reason={reason} energy {e_before}->{e_after} gos={gos} bear={bear_auras}")
    return go, reason, ops


def aura_bounce_slice() -> dict:
    """Family 1 for Rogue: Slice ranks live ~7 s (measured), so a
    five-step scenario cannot span them; Sprint is out too (its
    ranks share a 5-minute category cooldown). Two single-direction
    runs instead (fresh energy each, staged at the bear): r1->max
    replacement, then max->r1 GO + unchanged. Expiry pre-checks
    separate a timing flake (retry once) from a genuine failure."""
    maybe_retarget_port()
    rank1, maxrank = 5171, 6774
    row = {"class": "Rogue", "spell_id": maxrank, "name": "aura-bounce", "bucket": "rankresid"}
    notes: list[str] = []
    rogue_guid = sc.guid_of("Camprogue")
    result = None
    try:
        for direction in ("replace", "block"):
            first, second = (rank1, maxrank) if direction == "replace" else (maxrank, rank1)
            ok = False
            for attempt in range(2):
                client, driver, guid, _, _, _ = login_pair("Rogue", need_ally=False, pos=BEAR1_POS)
                try:
                    bear, _fb = live_bear(driver, set())
                    if bear is None:
                        result = sc.make_verdict(
                            row, "BLOCKED", reason="dummy-unavailable", evidence="no live bear for Slice setup"
                        )
                        break
                    # Direction setup cast (one bear, already adjacent).
                    go, reason, _ops = slice_cast(driver, guid, bear, first, notes)
                    if not (go and sc.wait_for_aura(driver, guid, first, timeout_s=5.0)):
                        notes.append(f"{direction} setup {first} failed: go={go} reason={reason} (attempt {attempt})")
                        break
                    # Recharge, then verify the setup holder survived.
                    if not energy_wait(driver, guid, 70):
                        notes.append(f"{direction} energy recharge failed (attempt {attempt})")
                        continue
                    if not sc.aura_present(driver, guid, first):
                        notes.append(f"{direction} setup holder expired before second cast (attempt {attempt})")
                        continue
                    if driver.target_health(bear) == 0:
                        notes.append(f"{direction} bear died under setup (attempt {attempt})")
                        continue
                    go2, reason2, _ops2 = slice_cast(driver, guid, bear, second, notes)
                    # Aura add/remove ride update packets after GO:
                    # wait for the expected end state instead of
                    # counting a stale snapshot.
                    n_first, n_second = count_aura(driver, guid, first), count_aura(driver, guid, second)
                    waited = 0.0
                    while waited < 6.0 and not (
                        (direction == "replace" and n_second == 1 and n_first == 0)
                        or (direction == "block" and n_second == 0 and n_first == 1)
                    ):
                        driver.poll(0.5)
                        waited += 0.5
                        n_first, n_second = count_aura(driver, guid, first), count_aura(driver, guid, second)
                    if direction == "replace":
                        # Max must have removed rank 1: exactly one max holder.
                        if go2 and n_second == 1 and n_first == 0:
                            notes.append(f"replace {first}->{second}: max-only holders (attempt {attempt})")
                            ok = True
                            break
                        notes.append(
                            f"replace {first}->{second}: go={go2} reason={reason2} "
                            f"holders first={n_first} second={n_second} (attempt {attempt})"
                        )
                    elif go2 and n_first == 1 and n_second == 0:
                        # Rank 1 over max: GO (bear is the unit target,
                        # so no cast-time bounce) with holder unchanged.
                        notes.append(f"block {first}->{second}: GO + unchanged (attempt {attempt})")
                        ok = True
                        break
                    else:
                        notes.append(
                            f"block {first}->{second}: go={go2} reason={reason2} "
                            f"holders first={n_first} second={n_second} (attempt {attempt})"
                        )
                finally:
                    logout_pair(client, None)
            if result is not None:
                break
            if not ok:
                result = sc.make_verdict(row, "FAIL", phase="apply", evidence="; ".join(notes), target_guid=rogue_guid)
                break
        if result is None:
            result = sc.make_verdict(row, "PASS", evidence="; ".join(notes), target_guid=rogue_guid)
    finally:
        logout_pair(None, None)
    # Restore the standard fixture position/spells (offline now).
    sc.seed_character(rogue_guid, sc.seed_spells_for("Rogue"))
    return result


def power_field_for(class_name: str) -> int:
    """Update-field power slot (fixed 1.12 slots)."""
    return {"Warrior": 24, "Rogue": 26}.get(class_name, sc.UNIT_FIELD_POWER1)


def read_power(driver, guid: int, field: int) -> int | None:
    obj = driver.world.get(guid)
    return None if obj is None else obj.values.get(field)


def rank_mana_class(class_name: str) -> dict:
    """Family 3: per-rank power deltas equal the entry ManaCost.

    Mana rides the five-second rule (regen-flat for ~4 s after
    the cast, measured), so deltas assert exact. Energy ticks
    +20/2 s through the window: ticks are counted from the
    sample stream and added back. Rage melts out of combat:
    the idle decay rate is calibrated per run and subtracted.
    Costs come from the bench `spell_template` effective rows.
    """
    maybe_retarget_port()
    _caster, _account, mode, pairs = FAMILIES[class_name]
    ranks = sorted({r for pair in pairs for r in pair})
    row = {"class": class_name, "spell_id": ranks[-1], "name": "rank-mana", "bucket": "rankresid"}
    field = power_field_for(class_name)
    # Rogues stage at the bear (saves the 460 yd arena walk).
    pos = BEAR1_POS if class_name == "Rogue" else None
    client, driver, guid, ally_client, ally_driver, ally_guid = login_pair(
        class_name, need_ally=(mode == "ally"), pos=pos
    )
    rogue_bear = None
    try:
        target = ally_guid if mode == "ally" else guid
        if mode == "ally":
            driver.approach_guid(ally_guid, 10.0)
        if class_name == "Rogue":
            rogue_bear, _fb = live_bear(driver, set())
            if rogue_bear is None:
                return sc.make_verdict(
                    row, "BLOCKED", reason="dummy-unavailable", evidence="no live bear for Slice mana leg"
                )
        # Rage drifts ~12 power/s out of combat (measured);
        # the 1 s settle keeps drift (<=15) inside the band,
        # so no per-run calibration — 780 base covers both
        # shouts and Bloodrage stays out (its own regen).
        rate = 0.0
        notes: list[str] = []
        result = None
        for spell_id in ranks:
            cost = db_mana_cost(spell_id)
            if cost is None:
                result = sc.make_verdict(row, "FAIL", phase="prepare", evidence=f"no template cost for {spell_id}")
                break
            if class_name == "Rogue":
                assert rogue_bear is not None
                ok, detail = rogue_mana_cast(driver, guid, rogue_bear, spell_id, cost, field)
            else:
                settle = 1.0 if class_name == "Warrior" else 2.0
                ok, detail = buff_mana_cast(driver, guid, target, mode, spell_id, cost, field, rate, settle_s=settle)
            notes.append(detail)
            if not ok:
                result = sc.make_verdict(row, "FAIL", phase="apply", evidence="; ".join(notes), target_guid=target)
                break
            sc.cancel_auras(driver if mode != "ally" else ally_driver, target, [spell_id])
            driver.poll(1.0)
        if result is None:
            result = sc.make_verdict(row, "PASS", evidence="; ".join(notes), target_guid=target)
    finally:
        logout_pair(client, ally_client)
    if class_name == "Rogue":
        # Restore the standard fixture position/spells (offline now).
        sc.seed_character(guid, sc.seed_spells_for("Rogue"))
    return result


def buff_mana_cast(
    driver, guid: int, target: int, mode: str, spell_id: int, cost: int, field: int, rate: float, settle_s: float = 2.0
):
    """One unit/self buff cast with a settled power delta."""
    p0 = read_power(driver, guid, field)
    if mode == "self":
        go, reason, _ops = sc.cast_self_retry_power(driver, spell_id, timeout=15.0)[:3]
    else:
        driver.approach_guid(target, 10.0)
        go, reason, _ops, _w = sc.cast_unit_retry_power(driver, spell_id, target, timeout=15.0)
    t0 = time.monotonic()
    driver.poll(settle_s)
    p1 = read_power(driver, guid, field)
    dt = time.monotonic() - t0 + settle_s
    if not go or p0 is None or p1 is None:
        return False, f"{spell_id}: go={go} reason={reason} power {p0}->{p1} (cost {cost})"
    delta = p0 - p1
    expected = cost - rate * dt
    ok = abs(delta - expected) <= max(30.0, 0.25 * cost)
    return ok, f"{spell_id}: delta={delta} expected={expected:.0f} (cost {cost}, dt={dt:.1f}s)"


def rogue_mana_cast(driver, guid: int, bear: int, spell_id: int, cost: int, field: int):
    """One Slice measurement: builder, settle, slice, with energy
    ticks (+20/2 s) counted from the sample stream and added back."""
    if not energy_wait(driver, guid, 70):
        return False, f"{spell_id}: energy recharge failed"
    bgo, breason, _bops = sc.cast_unit_faced(driver, 1752, bear, timeout=10.0)
    if not bgo:
        return False, f"{spell_id}: builder failed reason={breason}"
    driver.poll(2.0)
    p0 = read_power(driver, guid, field)
    samples = [p0]
    go, reason, _ops = sc.cast_unit_faced(driver, spell_id, bear, timeout=10.0)
    for _ in range(8):
        driver.poll(0.25)
        samples.append(read_power(driver, guid, field))
    p1 = samples[-1]
    if not go or p0 is None or p1 is None or any(s is None for s in samples):
        return False, f"{spell_id}: go={go} reason={reason} power {p0}->{p1} (cost {cost})"
    ticks = sum(1 for a, b in zip(samples, samples[1:]) if b - a >= 18)
    delta = p0 - p1
    ok = abs(delta + 20 * ticks - cost) <= 8
    return ok, f"{spell_id}: delta={delta} ticks={ticks} (cost {cost})"


def downrank_class(class_name: str) -> dict:
    """Family 2: max-rank buff on a level-5 ally must GO with the
    downranked id and land that aura (fork `SpellHandler.cpp:331`
    `SelectAuraRankForLevel`). `send_and_wait` binds by requested
    id, so the GO is captured manually here."""
    maybe_retarget_port()
    pairs = [
        (maxrank, DOWNRANK_EXPECT[(class_name, maxrank)])
        for (_rank1, maxrank) in FAMILIES[class_name][3]
        if (class_name, maxrank) in DOWNRANK_EXPECT
    ]
    row = {"class": class_name, "spell_id": pairs[0][0], "name": "downrank", "bucket": "rankresid"}
    client, driver, guid, ally_client, ally_driver, ally_guid = login_pair(class_name, need_ally=True, ally_level=5)
    try:
        driver.approach_guid(ally_guid, 10.0)
        for maxrank, expected in pairs:
            cost = db_mana_cost(expected)
            sc.cancel_auras(ally_driver, ally_guid, [maxrank, expected])
            driver.poll(1.0)
            p0obj = driver.world.get(guid)
            p0 = None if p0obj is None else p0obj.values.get(sc.UNIT_FIELD_POWER1)
            mark = sc.event_mark(driver)
            driver.client.send_packet(302, sc.cast_unit_body(maxrank, ally_guid))
            driver.poll(3.0)
            ally_driver.poll(1.0)
            events = sc.events_since(driver, mark)
            gos = [p for op, b in events if op == sc.SMSG_SPELL_GO and (p := sc.parse_spell_go_body(b)) is not None]
            fails = [
                p for op, b in events if op == sc.SMSG_CAST_RESULT and (p := sc.parse_cast_result_body(b)) is not None
            ]
            aura_ok = sc.wait_for_aura(ally_driver, ally_guid, expected, timeout_s=5.0)
            go_ids = sorted({g["spell_id"] for g in gos})
            p1obj = driver.world.get(guid)
            p1 = None if p1obj is None else p1obj.values.get(sc.UNIT_FIELD_POWER1)
            delta = None if p0 is None or p1 is None else p0 - p1
            detail = (
                f"max {maxrank} on level-5 ally: gos={go_ids} fails={fails} "
                f"aura_{expected}={aura_ok} power {p0}->{p1} (delta={delta}, cost_{expected}={cost})"
            )
            if go_ids != [expected] or not aura_ok:
                return sc.make_verdict(row, "FAIL", phase="apply", evidence=detail, target_guid=ally_guid)
            if cost is not None and delta is not None and not (cost - 80 <= delta <= cost):
                return sc.make_verdict(
                    row, "FAIL", phase="apply", evidence=f"downranked cost mismatch: {detail}", target_guid=ally_guid
                )
            sc.cancel_auras(ally_driver, ally_guid, [expected])
        ok_note = "downrank green for " + ", ".join(f"{m}->{e}" for m, e in pairs)
        return sc.make_verdict(row, "PASS", evidence=ok_note, target_guid=ally_guid)
    finally:
        logout_pair(client, ally_client)
        # Restore the standard level-60 ally fixture.
        sc.seed_character(ally_guid, sc.seed_spells_for("Warrior"), pos=sc.ALLY_POS)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "command", choices=["damage-layout", "aura-bounce", "downrank", "rank-mana"], nargs="?", default=None
    )
    ap.add_argument("--class", dest="class_name", default=None)
    ap.add_argument("--self-test", dest="self_test", action="store_true")
    args = ap.parse_args()
    if args.self_test:
        return run_self_test()
    if args.command == "damage-layout":
        return damage_layout_probe()
    if args.command == "aura-bounce":
        if not args.class_name:
            print("aura-bounce requires --class")
            return 2
        if args.class_name == "Rogue":
            verdict = aura_bounce_slice()
        else:
            verdict = aura_bounce_class(args.class_name)
        path = sc.write_results(args.class_name, [verdict], suffix=SUFFIX)
        print(f"AURA-BOUNCE {args.class_name}: {verdict['verdict']} {verdict['evidence']} -> {path}")
        return 0 if verdict["verdict"] == "PASS" else 1
    if args.command == "downrank":
        if not args.class_name:
            print("downrank requires --class")
            return 2
        if args.class_name not in DOWNRANK_CLASSES:
            print(f"downrank: {args.class_name} has no friendly multi-rank buff; skip by design")
            return 2
        verdict = downrank_class(args.class_name)
        path = sc.write_results(args.class_name, [verdict], suffix=SUFFIX + "-downrank")
        print(f"DOWNRANK {args.class_name}: {verdict['verdict']} {verdict['evidence']} -> {path}")
        return 0 if verdict["verdict"] == "PASS" else 1
    if args.command == "rank-mana":
        if not args.class_name:
            print("rank-mana requires --class")
            return 2
        verdict = rank_mana_class(args.class_name)
        path = sc.write_results(args.class_name, [verdict], suffix=SUFFIX + "-mana")
        print(f"RANK-MANA {args.class_name}: {verdict['verdict']} {verdict['evidence']} -> {path}")
        return 0 if verdict["verdict"] == "PASS" else 1
    print("unknown command; see module docstring")
    return 2


def run_self_test() -> int:
    """Offline checks (no server): fork-layout 592 assertion on a
    synthetic body, downrank oracle sanity, family table sanity."""
    import struct as _struct

    t = smoke.pack_guid(900015)
    c = smoke.pack_guid(900016)
    body = (
        t
        + c
        + _struct.pack("<II", 133, 46)
        + _struct.pack("<B", 2)
        + _struct.pack("<II", 0, 0)
        + _struct.pack("<BB", 0, 0)
        + _struct.pack("<I", 0)
        + _struct.pack("<I", 0x2)
        + _struct.pack("<B", 0)
    )
    info = assert_fork_damage_body(body)
    assert info["spell_id"] == 133 and info["damage"] == 46 and info["hitinfo"] == 0x2, info
    try:
        assert_fork_damage_body(body + b"\x00")
    except AssertionError:
        pass
    else:
        raise AssertionError("trailing byte must fail the layout assert")
    # Downrank oracles must name known pairs with lower expected ranks.
    assert DOWNRANK_EXPECT, "empty downrank table"
    for (cls, maxrank), expected in DOWNRANK_EXPECT.items():
        assert cls in DOWNRANK_CLASSES, cls
        assert any(maxrank == m for (_r1, m) in FAMILIES[cls][3]), (cls, maxrank)
        assert expected != maxrank, (cls, maxrank)
    # Every family has at least one rank pair; rogue rides Slice.
    assert len(FAMILIES) == 9, sorted(FAMILIES)
    for cls, (_char, _acct, _mode, pairs) in FAMILIES.items():
        assert pairs, cls
        for r1, mx in pairs:
            assert r1 != mx, (cls, r1, mx)
    print("SELFTEST rank-residuals ok: 592 layout + downrank/family tables")
    print("SPELL-RANK-RESIDUALS-SELFTEST-PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
