"""Tests for scripts/bot_bench_tracer.py — bench tracer driver.

Static tests cover the tracer conf derivation and the bot_sim contract
validation (the shape gate the bench trace must pass). The live server
run itself is the tracer episode, not a pytest.
"""

from pathlib import Path

import pytest
from bot_bench_tracer import REQUIRED_FIELDS, build_tracer_conf, validate_trace

TEMPLATE = """RealmID = 1
LoginDatabase.Info = "127.0.0.1;3306;mangos;pw;realmd"
CharacterDatabase.Info = "127.0.0.1;3306;mangos;pw;characters"
RandomBot.Enable = 0
RandomBot.MinBots = 3
RandomBot.MaxBots = 10
"""


def test_conf_points_at_bench_db_and_enables_bots():
    text = build_tracer_conf(TEMPLATE, "characters_bench", "Brannock", 10)
    assert 'CharacterDatabase.Info = "127.0.0.1;3306;mangos;pw;characters_bench"' in text
    assert "RandomBot.Enable = 1" in text
    assert "RandomBot.MinBots = 1" in text
    assert "RandomBot.MaxBots = 1" in text
    assert 'BenchTrace.Bot = "Brannock"' in text
    assert "BenchTrace.KillTarget = 10" in text


def test_conf_never_touches_production_characters_db():
    text = build_tracer_conf(TEMPLATE, "characters_bench", "Brannock", 10)
    assert ';characters"' not in text


def good_trace() -> list[dict]:
    return [
        {
            "t": 0.0,
            "run_id": "Brannock-1",
            "bot": "Brannock",
            "event": "run_start",
            "level": 11,
            "start_level": 11,
            "target_kills": 2,
            "tunables": {"direct_score": 45.0},
        },
        {
            "t": 5.0,
            "run_id": "Brannock-1",
            "bot": "Brannock",
            "event": "engage",
            "level": 11,
            "target": 99,
            "target_name": "Rotting Dead",
        },
        {
            "t": 5.1,
            "run_id": "Brannock-1",
            "bot": "Brannock",
            "event": "plan",
            "level": 11,
            "chosen": "ExecuteTarget",
            "held": True,
            "score": 88.0,
            "candidates": [["ExecuteTarget", 88.0]],
            "attempts": [["ExecuteTarget", 88.0, True]],
        },
        {
            "t": 30.0,
            "run_id": "Brannock-1",
            "bot": "Brannock",
            "event": "kill",
            "level": 11,
            "victim": 99,
            "victim_name": "Rotting Dead",
            "kills_total": 1,
        },
        {
            "t": 60.0,
            "run_id": "Brannock-1",
            "bot": "Brannock",
            "event": "kill",
            "level": 11,
            "victim": 100,
            "victim_name": "Rotting Dead",
            "kills_total": 2,
        },
        {
            "t": 60.0,
            "run_id": "Brannock-1",
            "bot": "Brannock",
            "event": "run_end",
            "level": 11,
            "deaths": 0,
            "kills": 2,
            "sim_hours": 0.02,
            "reason": "target_reached",
        },
    ]


def test_validate_trace_accepts_contract_shapes():
    assert validate_trace(good_trace()) == []


def test_validate_trace_rejects_missing_keys_and_bad_candidates():
    events = good_trace()
    del events[2]["score"]
    events[2]["candidates"] = ["ExecuteTarget"]
    errors = validate_trace(events)
    assert any("score" in error for error in errors)
    assert any("candidates" in error for error in errors)


def test_validate_trace_requires_terminal_event():
    events = [event for event in good_trace() if event["event"] != "run_end"]
    assert any("terminal" in error for error in validate_trace(events))


def test_validate_trace_rejects_empty_and_unknown():
    assert validate_trace([]) == ["empty trace: no events"]
    events = good_trace()
    events.insert(1, {"t": 1.0, "run_id": "Brannock-1", "bot": "Brannock", "event": "warp", "level": 11})
    assert any("unknown event" in error for error in validate_trace(events))


def test_validate_trace_rejects_missing_run_id_attempts_tunables():
    events = good_trace()
    del events[0]["run_id"]
    del events[0]["tunables"]
    del events[2]["attempts"]
    errors = validate_trace(events)
    assert any("run_id" in error for error in errors)
    assert any("tunables" in error for error in errors)
    assert any("attempts" in error for error in errors)


def test_validate_trace_rejects_malformed_attempts():
    events = good_trace()
    events[2]["attempts"] = [["ExecuteTarget", 88.0]]
    assert any("attempts" in error for error in validate_trace(events))


def test_required_fields_cover_every_native_reference_event():
    # The validator must know every event the reference sim emits that the
    # tracer can also emit; kill/death/run_stalled/run_end included.
    assert set(REQUIRED_FIELDS) >= {
        "run_start",
        "plan",
        "engage",
        "travel",
        "recover",
        "kill",
        "death",
        "run_stalled",
        "run_end",
    }


@pytest.mark.integration
def test_template_exists_in_dev_fixtures():
    # Documents the driver's default input; the live tracer run needs it.
    assert (Path.home() / "azeroth-dev-fixtures" / "boot-test" / "release-test.conf").exists()
