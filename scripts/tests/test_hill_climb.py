"""Unit tests for the JEF-104 hill-climb loop (synthetic traces only)."""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from hill_climb import (  # noqa: E402
    BATTERY,
    CANDIDATES,
    HELDOUT,
    LEDGER_VERSION,
    Ledger,
    allowed_tuning_keys,
    check_laws,
    log_leg_record,
    read_ledger,
    resolve_bot_class,
    score_leg,
    validate_candidate,
    verdict_candidate,
)


def ev(t, event, **kw):
    base = {"t": t, "run_id": "r1", "bot": "Brannock", "event": event, "level": 11}
    base.update(kw)
    return base


def tracer_trace(kills=10, deaths=0, reason="target_reached", t=403.1):
    rows = [ev(0.0, "run_start", start_level=11, target_kills=10, tunables={})]
    for i in range(kills):
        rows.append(ev(4.0 + i, "kill", kills_total=i + 1))
    for i in range(deaths):
        rows.append(ev(5.0 + i, "death", mob_level=13))
    rows.append(ev(t, "run_end", level=11, deaths=deaths, kills=kills, sim_hours=0.11, reason=reason))
    return rows


def test_score_tracer_composite():
    spec = {"episode": "tracer10", "kind": "tracer"}
    scored = score_leg(spec, tracer_trace(kills=10, deaths=0))
    assert scored["complete"] is True
    assert scored["kills"] == 10
    # 1000 completion + 100 kills - ~6.7 time; XP tiebreaker is zero here.
    assert scored["reward"] == pytest.approx(1100 - 403.1 / 60, abs=0.05)


def test_score_death_penalty_dominates_kills():
    spec = {"episode": "tracer10", "kind": "tracer"}
    clean = score_leg(spec, tracer_trace(kills=10, deaths=0))
    bloody = score_leg(spec, tracer_trace(kills=10, deaths=1))
    # One death (-200) costs twenty kills (+10 each): the penalty dominates.
    assert clean["reward"] - bloody["reward"] == pytest.approx(200.0, abs=0.01)


def test_score_quest_episode_uses_episode_counts():
    spec = {"episode": "q422", "kind": "quest", "quest": 422}
    trace = [
        ev(0.0, "run_start", start_level=11, target_kills=0, tunables={}),
        ev(1.0, "quest_pos"),
        ev(2.0, "quest_pos"),
        ev(100.0, "kill"),  # stray kill outside the episode counters
        ev(206.8, "quest_turned_in", quest=422, xp=390),
        ev(
            206.8,
            "quest_episode",
            quest=422,
            outcome="success",
            reason="turned in",
            elapsed_s=206.2,
            deaths=0,
            kills=1,
            pos=[557.0, 1587.0, 128.0],
        ),
    ]
    scored = score_leg(spec, trace)
    assert scored["complete"] is True
    assert (scored["kills"], scored["deaths"], scored["xp"], scored["elapsed"]) == (1, 0, 390, 206.2)
    assert scored["reward"] == pytest.approx(round(1000 + 10 + 3.9 - 206.2 / 60, 2))


def test_law_l1_success_zero_kills():
    spec = {"episode": "tracer10", "kind": "tracer"}
    laws = check_laws(spec, tracer_trace(kills=0, reason="target_reached", t=300.0))
    assert any(v.startswith("L1") for v in laws)


def test_law_l1_ignores_combat_contract():
    spec = {"episode": "combat", "kind": "skill", "skill": "Combat"}
    trace = [
        ev(0.0, "run_start", start_level=11, target_kills=0, tunables={}),
        ev(0.5, "skill_start"),
        ev(8.5, "skill_end", outcome="success", reason="fight over", elapsed_s=8.0),
    ]
    assert check_laws(spec, trace) == []


def test_law_l2_quest_success_without_movement():
    spec = {"episode": "q422", "kind": "quest", "quest": 422}
    trace = [
        ev(0.0, "run_start", start_level=11, target_kills=0, tunables={}),
        ev(0.5, "skill_start"),
        ev(
            206.8,
            "quest_episode",
            quest=422,
            outcome="success",
            reason="turned in",
            elapsed_s=206.2,
            deaths=0,
            kills=0,
            pos=[557.0, 1587.0, 128.0],
        ),
    ]
    laws = check_laws(spec, trace)
    assert any(v.startswith("L2") for v in laws)


def selfbuff_plan(t):
    return ev(
        t,
        "plan",
        chosen=None,
        held=False,
        score=0.0,
        candidates=[["SelfBuff", 40.0]],
        attempts=[["SelfBuff", 40.0, False]],
    )


def test_law_l3_selfbuff_only_idle_is_not_a_violation():
    # Empty camp: SelfBuff-only plans, no start. Not a defect — the caller
    # marks the leg blocked (no evidence either way).
    from hill_climb import is_empty_camp

    spec = {"episode": "combat", "kind": "skill", "skill": "Combat"}
    trace = [
        ev(0.0, "run_start", start_level=11, target_kills=0, tunables={}),
        selfbuff_plan(5.0),
        selfbuff_plan(65.0),
    ]
    assert check_laws(spec, trace) == []
    assert is_empty_camp(trace) is True


def test_law_l3_fires_with_real_candidates_and_no_start():
    # Runner ignoring work: DirectDamage scores but no skill starts.
    spec = {"episode": "combat", "kind": "skill", "skill": "Combat"}
    fight_plan = ev(
        5.0,
        "plan",
        chosen=None,
        held=False,
        score=55.0,
        candidates=[["SelfBuff", 40.0], ["DirectDamage", 55.0]],
        attempts=[],
    )
    trace = [
        ev(0.0, "run_start", start_level=11, target_kills=0, tunables={}),
        fight_plan,
    ]
    laws = check_laws(spec, trace)
    assert any(v.startswith("L3") for v in laws)


def test_law_l3_late_start_after_empty_camp_is_not_a_violation():
    # The C1 rep-2 shape: 73 s of SelfBuff-only idling (depleted camp),
    # then a respawn arrives and the skill starts the same tick.
    spec = {"episode": "combat", "kind": "skill", "skill": "Combat"}
    trace = [
        ev(0.0, "run_start", start_level=11, target_kills=0, tunables={}),
        selfbuff_plan(5.0),
        selfbuff_plan(70.0),
        ev(73.6, "skill_start"),
        ev(103.7, "skill_end", outcome="failed", reason="timeout", elapsed_s=30.1),
    ]
    assert check_laws(spec, trace) == []


def test_law_l3_late_start_with_candidates_is_a_violation():
    spec = {"episode": "combat", "kind": "skill", "skill": "Combat"}
    fight_plan = ev(
        5.0,
        "plan",
        chosen=None,
        held=False,
        score=55.0,
        candidates=[["SelfBuff", 40.0], ["DirectDamage", 55.0]],
        attempts=[],
    )
    trace = [
        ev(0.0, "run_start", start_level=11, target_kills=0, tunables={}),
        fight_plan,
        selfbuff_plan(70.0),
        ev(73.6, "skill_start"),
        ev(103.7, "skill_end", outcome="failed", reason="timeout", elapsed_s=30.1),
    ]
    laws = check_laws(spec, trace)
    assert any(v.startswith("L3") for v in laws)


def test_law_l3_exempts_fight_before_late_start():
    # Second defect shape: staged in a hot camp, the bot fights at boot
    # (engage/kill) while the pilot positions for the first skill. Fighting
    # is not idling — the entry-hold through combat is the mechanism.
    spec = {"episode": "q422", "kind": "quest", "quest": 422}
    fight_plan = ev(
        5.0,
        "plan",
        chosen=None,
        held=False,
        score=55.0,
        candidates=[["SelfBuff", 40.0], ["DirectDamage", 55.0]],
        attempts=[],
    )
    trace = [
        ev(0.0, "run_start", start_level=11, target_kills=0, tunables={}),
        ev(0.5, "engage", target=1, target_name="Moonrage Whitescalp"),
        ev(9.0, "kill", kills_total=1),
        fight_plan,
        selfbuff_plan(65.0),
        ev(69.4, "skill_start"),
    ]
    assert check_laws(spec, trace) == []


def test_law_l3_exempts_travel_before_late_start():
    # Pilot steering to the giver before the first skill can start is not
    # runner idleness either.
    spec = {"episode": "q422", "kind": "quest", "quest": 422}
    fight_plan = ev(
        5.0,
        "plan",
        chosen=None,
        held=False,
        score=55.0,
        candidates=[["SelfBuff", 40.0], ["DirectDamage", 55.0]],
        attempts=[],
    )
    trace = [
        ev(0.0, "run_start", start_level=11, target_kills=0, tunables={}),
        fight_plan,
        ev(20.0, "travel", why="to_giver", seconds=40.0, to=[552.0, 1593.0]),
        selfbuff_plan(65.0),
        ev(69.4, "skill_start"),
    ]
    assert check_laws(spec, trace) == []


def test_quarantine_downgrades_violation_to_blocked():
    # Frozen-law guardrail: a quarantined episode's violations become
    # invalid/no-evidence instead of stopping the climb.
    import hill_climb

    bad = dict(
        valid_leg("q422", 100.0),
        status="law-violation",
        arm="base",
        rep=1,
        laws=["L3: ..."],
    )
    good = [valid_leg("q422", 200.0), valid_leg("q422", 210.0)]
    old, hill_climb.QUARANTINE_EPISODES = hill_climb.QUARANTINE_EPISODES, ["q422"]
    try:
        result = verdict_candidate("C", [bad, good[0]], good)
    finally:
        hill_climb.QUARANTINE_EPISODES = old
    assert result["verdict"] == "REJECT"  # one valid base leg < MIN_VALID_PER_ARM
    assert "insufficient evidence" in result["reason"]
    assert result["quarantined"] and result["quarantined"][0]["episode"] == "q422"


def test_laws_clean_on_passing_trace():
    spec = {"episode": "tracer10", "kind": "tracer"}
    assert check_laws(spec, tracer_trace()) == []


def valid_leg(episode, reward, deaths=0):
    return {
        "episode": episode,
        "status": "valid",
        "score": {"reward": reward, "deaths": deaths},
        "trace": f"/tmp/{episode}.jsonl",
        "laws": [],
    }


def test_verdict_accept_wins_with_death_parity():
    base = [
        valid_leg("tracer10", 1000.0),
        valid_leg("tracer10", 1010.0),
        valid_leg("combat", 900.0),
        valid_leg("combat", 910.0),
    ]
    cand = [
        valid_leg("tracer10", 1050.0),
        valid_leg("tracer10", 1060.0),
        valid_leg("combat", 900.0),
        valid_leg("combat", 910.0),
    ]
    result = verdict_candidate("C", base, cand)
    assert result["verdict"] == "ACCEPT"


def test_verdict_reject_on_episode_loss():
    base = [valid_leg("tracer10", 1000.0), valid_leg("tracer10", 1000.0)]
    cand = [valid_leg("tracer10", 900.0), valid_leg("tracer10", 900.0)]
    result = verdict_candidate("C", base, cand)
    assert result["verdict"] == "REJECT"


def test_verdict_reject_on_death_regression():
    base = [valid_leg("tracer10", 1000.0, deaths=0), valid_leg("tracer10", 1000.0, deaths=0)]
    cand = [valid_leg("tracer10", 1200.0, deaths=1), valid_leg("tracer10", 1200.0, deaths=0)]
    result = verdict_candidate("C", base, cand)
    assert result["verdict"] == "REJECT"
    assert "death" in result["reason"]


def test_verdict_reject_insufficient_evidence():
    base = [valid_leg("tracer10", 1000.0)]
    cand = [valid_leg("tracer10", 1200.0), valid_leg("tracer10", 1210.0)]
    result = verdict_candidate("C", base, cand)
    assert result["verdict"] == "REJECT"
    assert "insufficient evidence" in result["reason"]


def test_verdict_defect_stop_on_law_violation():
    base = [valid_leg("tracer10", 1000.0), valid_leg("tracer10", 1000.0)]
    bad = dict(valid_leg("tracer10", 1000.0), status="law-violation", laws=["L1: success at 0 kills"])
    result = verdict_candidate("C", base, [bad, valid_leg("tracer10", 1000.0)])
    assert result["verdict"] == "DEFECT-STOP"


def test_candidate_keys_resolve_against_server():
    allowed = allowed_tuning_keys()
    assert allowed, "no BotTuning keys extracted from lib.rs"
    for candidate in CANDIDATES:
        validate_candidate(candidate, allowed)


def test_no_specific_zone_keys_in_server_set():
    from hill_climb import ZONE_TOKENS

    for key in allowed_tuning_keys():
        assert not any(t in key.lower() for t in ZONE_TOKENS), f"specific-zone key in climb surface: {key}"


def test_zone_exit_ramp_is_documented_global():
    # The one key with "zone" in its name is the global exit-candidate
    # weight (design: zone exit is just another candidate), not a
    # per-zone rule; the validator must accept it.
    from hill_climb import ZONE_TOKENS

    assert "PlannerZoneExitRamp" in allowed_tuning_keys()
    validate_candidate({"key": "PlannerZoneExitRamp", "scope": "global"}, allowed_tuning_keys())
    assert not any(t in "plannerzoneexitramp" for t in ZONE_TOKENS)


def test_validate_rejects_unknown_and_zone_keys():
    allowed = allowed_tuning_keys()
    with pytest.raises(ValueError):
        validate_candidate({"key": "NotARealKey", "scope": "global"}, allowed)
    with pytest.raises(ValueError):
        validate_candidate({"key": "SilverpinePullRange", "scope": "global"}, allowed | {"SilverpinePullRange"})


SCORE = {"complete": True, "kills": 2, "deaths": 0, "xp": 0, "elapsed": 30.0, "reward": 1019.5}


def test_ledger_round_trip(tmp_path):
    path = tmp_path / "ledger.jsonl"
    with Ledger(path) as ledger:
        ledger.append_run("r1", {}, BATTERY, HELDOUT, CANDIDATES, bot="Brannock", bot_class="Warrior")
        ledger.append_leg(
            "r1",
            "battery",
            "C1",
            "EngageMinHealth",
            "0.55",
            "base",
            1,
            1,
            "combat",
            "skill",
            "Brannock",
            "Warrior",
            "valid",
            SCORE,
            [],
            "/tmp/t.jsonl",
            exit_code=0,
        )
        ledger.append_leg(
            "r1",
            "battery",
            "C1",
            "EngageMinHealth",
            "0.55",
            "cand",
            1,
            2,
            "combat",
            "skill",
            "Brannock",
            "Warrior",
            "driver-fail",
            None,
            [],
            "",
            exit_code=1,
            reason="driver timeout",
        )
        ledger.append_verdict("r1", "C1", "EngageMinHealth", "0.55", "REJECT", "loses", {}, [])
        ledger.append_holdout("r1", "HELDOUT-OK", {})
        ledger.append_tuning("r1", {}, False)
    grouped = read_ledger(path)
    assert grouped["errors"] == []
    assert len(grouped["runs"]) == 1
    run = grouped["runs"][0]
    assert run["ledger_version"] == LEDGER_VERSION
    assert run["run_id"] == "r1" and run["bot_class"] == "Warrior"
    assert run["baseline_tunables"] == {}
    assert len(grouped["legs"]) == 2
    leg = grouped["legs"][0]
    assert leg["score"] == SCORE and leg["status"] == "valid" and leg["prior_run"] is False
    assert grouped["legs"][1]["status"] == "driver-fail"
    assert grouped["legs"][1]["score"] is None
    assert grouped["verdicts"][0]["verdict"] == "REJECT"
    assert grouped["holdouts"][0]["verdict"] == "HELDOUT-OK"
    assert grouped["tunings"][0] == {
        "type": "tuning",
        "run_id": "r1",
        "final_tuning": {},
        "defect_stop": False,
        "wall_ts": grouped["tunings"][0]["wall_ts"],
    }


def test_ledger_readable_mid_run(tmp_path):
    # The dashboard follows a live run: rows appended so far must read
    # back before the run finishes.
    path = tmp_path / "ledger.jsonl"
    ledger = Ledger(path).open()
    ledger.append_run("r1", {}, BATTERY, HELDOUT, CANDIDATES)
    assert len(read_ledger(path)["runs"]) == 1
    ledger.append_leg(
        "r1",
        "battery",
        "C1",
        "K",
        "V",
        "base",
        1,
        1,
        "combat",
        "skill",
        "Brannock",
        None,
        "blocked",
        None,
        [],
        "/tmp/t.jsonl",
        reason="empty camp",
    )
    grouped = read_ledger(path)
    assert len(grouped["legs"]) == 1
    assert grouped["legs"][0]["bot_class"] is None
    ledger.close()


def test_ledger_bad_lines_collected_not_raised(tmp_path):
    path = tmp_path / "ledger.jsonl"
    path.write_text(
        '{"type": "run", "run_id": "r1"}\n'
        "\n"
        "not json at all\n"
        '{"type": "mystery", "run_id": "r1"}\n'
        '{"type": "tuning", "run_id": "r1", "final_tuning": {}, "defect_stop": false}\n'
    )
    grouped = read_ledger(path)
    assert len(grouped["runs"]) == 1 and len(grouped["tunings"]) == 1
    assert [e["line"] for e in grouped["errors"]] == [3, 4]


def test_ledger_none_path_is_noop():
    ledger = Ledger(None).open()
    ledger.append_run("r1", {}, [], [], [])
    ledger.append_tuning("r1", {}, False)
    ledger.close()


def test_log_leg_record_carries_record_fields(tmp_path):
    path = tmp_path / "ledger.jsonl"
    record = {
        "episode": "q422",
        "kind": "quest",
        "attempt": 1,
        "exit": 0,
        "trace": "/tmp/q.jsonl",
        "status": "law-violation",
        "score": SCORE,
        "laws": ["L3: ..."],
        "arm": "cand",
        "rep": 2,
    }
    with Ledger(path) as ledger:
        log_leg_record(ledger, "r1", "Warrior", "battery", CANDIDATES[0], record)
    leg = read_ledger(path)["legs"][0]
    assert leg["candidate"] == CANDIDATES[0]["name"]
    assert leg["key"] == CANDIDATES[0]["key"] and leg["value"] == CANDIDATES[0]["value"]
    assert (leg["arm"], leg["rep"], leg["attempt"]) == ("cand", 2, 1)
    assert leg["status"] == "law-violation" and leg["laws"] == ["L3: ..."]


def test_resolve_bot_class(tmp_path):
    fixtures = tmp_path / "fixtures.json"
    fixtures.write_text('{"fixtures": [{"name": "Brannock", "class_name": "Warrior"}]}')
    assert resolve_bot_class("Brannock", fixtures) == "Warrior"
    assert resolve_bot_class("Nobody", fixtures) is None
    assert resolve_bot_class("Brannock", tmp_path / "missing.json") is None


def test_resolve_bot_class_real_fixtures():
    assert resolve_bot_class("Brannock") == "Warrior"
