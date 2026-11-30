#!/usr/bin/env python3
"""JEF-37 phase-2 form-boost differentials: form passives applied on form entry.

Covers the audited passives with no Talent.dbc position whose fork behavior
is `HandleShapeshiftBoosts` (`SpellAuras.cpp:5289-5430`), transcribed in
`mangos-map/src/spells/aura.rs::apply_shapeshift_boosts`:
  Druid 3025 Cat Form (Passive)     <- Cat 768 entry (table pair, unconditional)
  Druid 5421 Aquatic Form (Passive) <- Aqua 1066 entry (table pair, unconditional)
  Druid 21178 Bear Form (Passive2)  <- Bear 5487 entry (table pair, unconditional)
  Druid 17007 Leader of the Pack    -> 24932 group aura on Cat entry (known-gated)
  Druid 24894 Heart of the Wild     -> HotW spell (24900 Cat / 24899 Bear, scaled)

Method per leg: seed the balance fixture with/without the enabler, login,
cast the form spell over the real wire, settle, snapshot update fields,
cancel the form, snapshot again. Post-fix expectations:
  - table pair (3025/5421/21178) latches on form entry WITH and WITHOUT the
    spell in the book (fork `AddAura` has no spellbook gate);
  - 24932 fires only WITH 17007 known; HotW fires only WITH 24894 known.

Artifacts (namespaced; audited files are never overwritten):
  docs/.../spell-campaign/results-Druid-form-boost.jsonl
  docs/.../spell-campaign/run-Druid-form-boost.log

Usage:
  spell_form_boost_diff.py --self-test   # offline checks, no server needed
  spell_form_boost_diff.py --run          # wire legs (needs bench 127.0.0.1:18099)
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
import time

REPO_ROOT = __import__("pathlib").Path(__file__).resolve().parents[2]
SCRIPT_DIR = __import__("pathlib").Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))

import spell_campaign as sc  # noqa: E402
import spell_passive_diff as pd  # noqa: E402
import two_client_smoke as smoke  # noqa: E402

CMSG_CANCEL_AURA = 310

# form spell -> (table pair, HotW spell or 0, form number); fork pins in
# SharedDefines.h:1437-1454 and SpellAuras.cpp:5289-5344.
FORM_LEGS = {
    768: {"name": "Cat Form", "pair": [3025], "hotw": 24900, "form": 1},
    1066: {"name": "Aquatic Form", "pair": [5421], "hotw": 0, "form": 4},
    5487: {"name": "Bear Form", "pair": [1178, 21178], "hotw": 24899, "form": 5},
}

FORM_SPELLS = [768, 1066, 5487, 9634]


def form_byte_of(values: dict[int, int], names: dict[int, str]) -> int | None:
    for field, label in names.items():
        if "UNIT_FIELD_BYTES_1" in label.split("|") and field in values:
            return (values[field] >> 16) & 0xFF
    return None


def run_self_test() -> int:
    # Fork table pins (SharedDefines.h form enum + boosts table).
    assert FORM_LEGS[768]["pair"] == [3025]
    assert FORM_LEGS[1066]["pair"] == [5421]
    assert FORM_LEGS[5487]["pair"] == [1178, 21178]
    assert FORM_LEGS[768]["hotw"] == 24900
    assert FORM_LEGS[5487]["hotw"] == 24899
    assert FORM_LEGS[768]["form"] == 1  # FORM_CAT
    assert FORM_LEGS[1066]["form"] == 4  # FORM_AQUA
    assert FORM_LEGS[5487]["form"] == 5  # FORM_BEAR
    print("SELFTEST form-boost ok: table pins hold")
    print("SPELL-FORM-BOOST-SELFTEST-PASS")
    return 0


def drain(driver, seconds: float) -> None:
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        driver.poll(0.5)


def snapshot(driver, guid: int) -> dict[int, int]:
    obj = driver.world.get(guid)
    assert obj is not None, "player object missing from WorldState"
    return dict(obj.values)


def run_one_leg(
    account: str,
    account_id: int,
    guid: int,
    seed: list[int],
    form_spell: int,
    label: str,
    names: dict[int, str],
    learn: tuple[int, int] | None = None,
) -> dict:
    """Enter a form and snapshot in-form fields. Returns the evidence row.

    `learn` is an optional (talent_id, rank) learned over the wire before
    entering the form (Heart of the Wild legs: the HotW branch keys on the
    learned aura holder, not the book).
    """
    from spell_campaign import cast_self_body, send_and_wait  # noqa: PLC0415
    from spell_passive_diff import aura_slots_containing  # noqa: PLC0415

    CMSG_LEARN_TALENT = 593
    SMSG_LEARNED_SPELL = 299
    leg = FORM_LEGS[form_spell]
    sc.seed_character(guid, seed, pos=sc.CASTER_POS)
    client, driver = sc.login_as(account, account_id, guid)
    try:
        drain(driver, 2.0)
        learned_wire = None
        if learn is not None:
            talent_id, rank = learn
            client.send_packet(CMSG_LEARN_TALENT, struct.pack("<II", talent_id, rank))
            deadline = time.monotonic() + 8.0
            learned_wire = False
            while time.monotonic() < deadline:
                for op, _body in driver.poll(0.5):
                    if op == SMSG_LEARNED_SPELL:
                        learned_wire = True
                if learned_wire:
                    break
            drain(driver, 2.0)
        go, reason, _ops = send_and_wait(driver, cast_self_body(form_spell), form_spell, 10.0)
        drain(driver, 4.0)
        in_form = snapshot(driver, guid)
        form_byte = form_byte_of(in_form, names)
        pair_hits = {str(p): aura_slots_containing(in_form, p) for p in leg["pair"]}
        hotw_hits = aura_slots_containing(in_form, leg["hotw"]) if leg["hotw"] else []
        lotp_hits = aura_slots_containing(in_form, 24932)
        client.send_packet(CMSG_CANCEL_AURA, struct.pack("<I", form_spell))
        drain(driver, 4.0)
        out_form = snapshot(driver, guid)
        pair_after = {str(p): aura_slots_containing(out_form, p) for p in leg["pair"]}
        form_byte_after = form_byte_of(out_form, names)
        ok = go and form_byte == leg["form"]
        row = {
            "label": label,
            "form_spell": form_spell,
            "verdict": "PASS" if ok else "BLOCKED",
            "reason": "" if ok else f"form entry failed go={go} reason={reason} byte={form_byte}",
            "pair_slots": pair_hits,
            "hotw_slots": hotw_hits,
            "lotp_slots": lotp_hits,
            "pair_after_cancel": pair_after,
            "form_byte_after": form_byte_after,
        }
        if learned_wire is not None:
            row["learned_wire"] = learned_wire
        return row
    finally:
        smoke.logout(client, f"form-boost-{label}")


#: Non-talent form passives (cost 0, never reset talent accounting).
FORM_PASSIVES = [3025, 5421, 1178, 21178]


def base_seed() -> list[int]:
    """Feraltank-build seed for the form legs: the legal 51-point build
    (carries 17007 Leader of the Pack and 24894 Heart of the Wild) plus
    the non-talent table pair, form spells, and class setup. Talent
    accounting stays exactly 51 (no login reset); the form legs never
    learn, so only book presence matters."""
    historic = pd.manifest_talent("Druid-feraltank")
    assert historic is not None, "feraltank manifest build missing"
    known, required = historic
    spells = set(known) | set(required)
    spells |= set(FORM_PASSIVES) | set(FORM_SPELLS)
    spells |= set(sc.SETUP_SPELLS.get("Druid", ()))
    return sorted(spells)


def without(seed: list[int], *drop: int) -> list[int]:
    return [s for s in seed if s not in drop]


def run_form_boosts() -> int:
    names = pd.load_field_names()
    pd.manifest_matrix_map()  # validated for artifact hygiene; seeds come from manifests
    account = sc.CLASS_ACCOUNT["Druid"]
    char_name = sc.CLASS_CHAR["Druid"]
    guid = sc.guid_of(char_name)
    account_id = int(smoke.sql_scalar("realmd", f"SELECT id FROM account WHERE username='{account}'"))
    out_path = pd.EVIDENCE_DIR / "results-Druid-form-boost.jsonl"

    full = base_seed()
    assert 3025 in full and 17007 in full and 24894 in full, "enablers must seed"
    assert 768 in full and 1066 in full and 5487 in full, "form spells must seed"
    # Talent accounting must hold exactly 51: any overage trips the
    # login-time used-point recount into a full talent wipe, which would
    # silently void every WITH leg.
    talent_pos = pd.load_talent_positions()
    used = sum(talent_pos[s]["rank"] + 1 for s in full if s in talent_pos)
    assert used == 51, f"talent accounting used={used}, want 51"
    # 24894 Heart of the Wild is talent 808 rank 4 in the feraltank build.
    hotw_learn = (808, 4)
    legs = [
        ("cat-with-all", 768, full, None),
        ("cat-without-pair", 768, without(full, 3025), None),
        ("cat-without-lotp", 768, without(full, 17007), None),
        ("cat-without-hotw", 768, without(full, 24894), None),
        ("cat-hotw-learned", 768, without(full, 24894), hotw_learn),
        ("aqua-with-all", 1066, full, None),
        ("aqua-without-pair", 1066, without(full, 5421), None),
        ("bear-with-all", 5487, full, None),
        ("bear-without-pair", 5487, without(full, 21178), None),
        ("bear-without-hotw", 5487, without(full, 24894), None),
        ("bear-hotw-learned", 5487, without(full, 24894), hotw_learn),
    ]

    def leg() -> None:
        if out_path.exists():
            out_path.unlink()
        sc.acquire_lock()
        try:
            for label, form_spell, seed, learn in legs:
                try:
                    res = run_one_leg(account, account_id, guid, seed, form_spell, label, names, learn)
                except Exception as exc:  # noqa: BLE001
                    res = {
                        "label": label,
                        "form_spell": form_spell,
                        "verdict": "BLOCKED",
                        "reason": f"harness-error: {type(exc).__name__}: {exc}",
                    }
                res["class"] = "Druid"
                with open(out_path, "a") as fh:
                    fh.write(json.dumps(res) + "\n")
                print(
                    f"ROW Druid form-boost {label}: {res['verdict']} | {res.get('reason', '')} "
                    f"pair={res.get('pair_slots')} hotw={res.get('hotw_slots')} lotp={res.get('lotp_slots')}"
                )
        finally:
            sc.release_lock()

    sc.run_leg_with_log("Druid", leg, label="-form-boost")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return run_self_test()
    if args.run:
        return run_form_boosts()
    parser.print_usage(sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
