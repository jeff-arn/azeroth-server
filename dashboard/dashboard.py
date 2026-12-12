"""Azeroth Private Server Dashboard — Flask backend."""

import functools
import hmac
import json
import logging
import os
import re
import secrets
import subprocess
import uuid
from datetime import datetime, timezone
from pathlib import Path

import mysql.connector
from auth import _verify_srp6_password
from client_reports import (
    ClientReportError,
    ClientReportNotFound,
    ClientReportService,
    MySQLClientReportRepository,
)
from flask import (
    Flask,
    jsonify,
    redirect,
    render_template,
    request,
    send_file,
    send_from_directory,
    session,
    url_for,
)
from werkzeug.utils import secure_filename

app = Flask(__name__, static_folder="static", static_url_path="/static")
app.secret_key = os.environ.get("FLASK_SECRET_KEY", os.urandom(32))

ADDONS_DIR = os.path.join(os.path.dirname(__file__), "static", "addons")
ADDONS_JSON = os.path.join(ADDONS_DIR, "addons.json")
CLIENT_REPORTS_DIR = Path(
    os.environ.get(
        "CLIENT_REPORTS_DIR",
        os.path.join(os.path.dirname(__file__), "client_report_uploads"),
    )
)
CLIENT_REPORT_MAX_BYTES = int(os.environ.get("CLIENT_REPORT_MAX_BYTES", str(10 * 1024 * 1024)))
HILL_CLIMB_DATA_DIR = Path(
    os.environ.get(
        "HILL_CLIMB_DATA_DIR",
        os.path.join(os.path.dirname(__file__), "hill_climb_data"),
    )
)
HILL_CLIMB_LEDGER_NAME = "hillclimb-ledger.jsonl"
HILL_CLIMB_REPORT_NAME = "hillclimb-report.json"
# Composite reward weights, mirroring scripts/hill_climb.py (the ledger is
# the contract; these only decompose recorded rewards for display).
_HC_W_COMPLETE = 1000.0
_HC_W_KILL = 10.0
_HC_W_DEATH = 200.0
_HC_W_XP = 0.01
_HC_W_TIME = 1.0 / 60.0
logger = logging.getLogger(__name__)

DB_CONFIG = {
    "host": os.environ.get("DB_HOST", "127.0.0.1"),
    "user": os.environ.get("DB_USER", "mangos"),
    "password": os.environ["DB_PASSWORD"],
    "port": int(os.environ.get("DB_PORT", "3306")),
}

LEVELUP_LOG = os.environ.get("LEVELUP_LOG", "/home/wow/wow-private-server/vmangos/run/bin/LevelUp.log")
MAINTENANCE_FLAG = "/tmp/azeroth-maintenance"

RACES = {1: "Human", 2: "Orc", 3: "Dwarf", 4: "Night Elf", 5: "Undead", 6: "Tauren", 7: "Gnome", 8: "Troll"}
CLASSES = {
    1: "Warrior",
    2: "Paladin",
    3: "Hunter",
    4: "Rogue",
    5: "Priest",
    7: "Shaman",
    8: "Mage",
    9: "Warlock",
    11: "Druid",
}
CLASS_COLORS = {
    1: "#C69B6D",
    2: "#F48CBA",
    3: "#AAD372",
    4: "#FFF468",
    5: "#FFFFFF",
    7: "#0070DD",
    8: "#3FC7EB",
    9: "#8788EE",
    11: "#FF7C0A",
}
ALLIANCE_RACES = {1, 3, 4, 7}
QUALITY_NAMES = {0: "Poor", 1: "Common", 2: "Uncommon", 3: "Rare", 4: "Epic", 5: "Legendary"}
QUALITY_COLORS = {0: "#9d9d9d", 1: "#ffffff", 2: "#1eff00", 3: "#0070dd", 4: "#a335ee", 5: "#ff8000"}

ZONE_NAMES = {
    1519: "Stormwind",
    1537: "Ironforge",
    1657: "Darnassus",
    1637: "Orgrimmar",
    1638: "Thunder Bluff",
    1497: "Undercity",
    12: "Elwynn Forest",
    40: "Westfall",
    38: "Loch Modan",
    44: "Redridge Mountains",
    10: "Duskwood",
    11: "Wetlands",
    148: "Darkshore",
    141: "Teldrassil",
    267: "Hillsbrad Foothills",
    33: "Stranglethorn Vale",
    331: "Ashenvale",
    3: "Badlands",
    8: "Swamp of Sorrows",
    45: "Arathi Highlands",
    440: "Tanaris",
    357: "Feralas",
    361: "Felwood",
    28: "Western Plaguelands",
    139: "Eastern Plaguelands",
    46: "Burning Steppes",
    51: "Searing Gorge",
    618: "Winterspring",
    1377: "Silithus",
    490: "Un'Goro Crater",
    405: "Desolace",
    406: "Stonetalon Mountains",
    15: "Dustwallow Marsh",
    400: "Thousand Needles",
    36: "Alterac Mountains",
    130: "Silverpine Forest",
    85: "Tirisfal Glades",
    14: "Durotar",
    215: "Mulgore",
    17: "The Barrens",
    47: "The Hinterlands",
    1: "Dun Morogh",
    1581: "The Deadmines",
    718: "Wailing Caverns",
    209: "Shadowfang Keep",
    491: "Razorfen Kraul",
    717: "The Stockade",
    1583: "Blackfathom Deeps",
    721: "Gnomeregan",
    2100: "Maraudon",
    1584: "Blackrock Depths",
    1585: "Blackrock Spire",
    2257: "Dire Maul",
    2057: "Scholomance",
    2017: "Stratholme",
}

RAIDS = {
    409: {"name": "Molten Core", "phase": 1},
    249: {"name": "Onyxia's Lair", "phase": 1},
    469: {"name": "Blackwing Lair", "phase": 3},
    309: {"name": "Zul'Gurub", "phase": 4},
    509: {"name": "Ruins of Ahn'Qiraj", "phase": 5},
    531: {"name": "Temple of Ahn'Qiraj", "phase": 5},
    533: {"name": "Naxxramas", "phase": 6},
}

_zone_cache = {}


def get_db(database):
    config = DB_CONFIG.copy()
    config["database"] = database
    return mysql.connector.connect(**config)


client_report_service = ClientReportService(
    MySQLClientReportRepository(get_db),
    CLIENT_REPORTS_DIR,
)


def get_zone_name(zone_id):
    if zone_id in ZONE_NAMES:
        return ZONE_NAMES[zone_id]
    if zone_id in _zone_cache:
        return _zone_cache[zone_id]
    try:
        conn = get_db("mangos")
        cursor = conn.cursor()
        cursor.execute("SELECT name FROM area_template WHERE entry = %s", (zone_id,))
        row = cursor.fetchone()
        cursor.close()
        conn.close()
        name = row[0] if row else f"Zone {zone_id}"
        _zone_cache[zone_id] = name
        return name
    except Exception:
        return f"Zone {zone_id}"


def format_money(copper):
    gold = copper // 10000
    silver = (copper % 10000) // 100
    cop = copper % 100
    return f"{gold}g {silver}s {cop}c"


def format_uptime(seconds):
    days = seconds // 86400
    hours = (seconds % 86400) // 3600
    mins = (seconds % 3600) // 60
    if days > 0:
        return f"{days}d {hours}h {mins}m"
    return f"{hours}h {mins}m"


@app.route("/")
def index():
    return render_template("dashboard.html")


@app.route("/api/status")
def api_status():
    maintenance = os.path.exists(MAINTENANCE_FLAG)
    try:
        result = subprocess.run(["pgrep", "mangosd"], capture_output=True, text=True)
        online = result.returncode == 0
        uptime_seconds = 0
        if online:
            pid = result.stdout.strip().split("\n")[0]
            try:
                up = subprocess.run(["ps", "-o", "etimes=", "-p", pid], capture_output=True, text=True)
                uptime_seconds = int(up.stdout.strip())
            except Exception:
                pass
        players = 0
        bots = 0
        try:
            conn = get_db("characters")
            cursor = conn.cursor()
            cursor.execute("SELECT COUNT(*) FROM characters WHERE online = 1 AND account < 100")
            players = cursor.fetchone()[0]
            cursor.execute("SELECT COUNT(*) FROM characters WHERE online = 1 AND account >= 100")
            bots = cursor.fetchone()[0]
            cursor.close()
            conn.close()
        except Exception:
            pass
        return jsonify(
            {
                "online": online,
                "maintenance": maintenance,
                "uptime_seconds": uptime_seconds,
                "uptime_display": format_uptime(uptime_seconds),
                "players_online": players,
                "bots_online": bots,
            }
        )
    except Exception as e:
        return jsonify(
            {
                "online": False,
                "maintenance": maintenance,
                "uptime_display": "0h 0m",
                "players_online": 0,
                "bots_online": 0,
                "error": str(e),
            }
        )


@app.route("/api/players")
def api_players():
    try:
        conn = get_db("characters")
        cursor = conn.cursor(dictionary=True)
        cursor.execute("""
            SELECT c.guid, c.name, c.level, c.race, c.class as cls, c.zone, c.money,
                   c.played_time_total, a.username
            FROM characters c
            JOIN realmd.account a ON c.account = a.id
            WHERE c.account < 100 AND c.online = 1
        """)
        rows = cursor.fetchall()
        cursor.close()
        conn.close()
        players = []
        for r in rows:
            players.append(
                {
                    "name": r["name"],
                    "level": r["level"],
                    "race": RACES.get(r["race"], "Unknown"),
                    "class": CLASSES.get(r["cls"], "Unknown"),
                    "class_color": CLASS_COLORS.get(r["cls"], "#ffffff"),
                    "zone": get_zone_name(r["zone"]),
                    "faction": "Alliance" if r["race"] in ALLIANCE_RACES else "Horde",
                    "money": format_money(r["money"]),
                    "played_time": format_uptime(r["played_time_total"]),
                    "account": r["username"],
                }
            )
        return jsonify(players)
    except Exception:
        return jsonify([])


@app.route("/api/activity")
def api_activity():
    try:
        if not os.path.exists(LEVELUP_LOG):
            return jsonify([])
        with open(LEVELUP_LOG, "r") as f:
            lines = f.readlines()
        pattern = re.compile(
            r"(\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}).*Character (\w+):\d+ \[(c\d+) (r\d+)\] reaches level\s+(\d+)"
        )
        class_map = {
            "c1": "Warrior",
            "c2": "Paladin",
            "c3": "Hunter",
            "c4": "Rogue",
            "c5": "Priest",
            "c7": "Shaman",
            "c8": "Mage",
            "c9": "Warlock",
            "c11": "Druid",
        }
        class_color_map = {
            "c1": "#C69B6D",
            "c2": "#F48CBA",
            "c3": "#AAD372",
            "c4": "#FFF468",
            "c5": "#FFFFFF",
            "c7": "#0070DD",
            "c8": "#3FC7EB",
            "c9": "#8788EE",
            "c11": "#FF7C0A",
        }
        events = []
        for line in reversed(lines):
            if "<BOT>" in line:
                continue
            match = pattern.search(line)
            if match:
                events.append(
                    {
                        "timestamp": match.group(1),
                        "name": match.group(2),
                        "class": class_map.get(match.group(3), "Unknown"),
                        "class_color": class_color_map.get(match.group(3), "#ffffff"),
                        "level": int(match.group(5)),
                    }
                )
            if len(events) >= 10:
                break
        return jsonify(events)
    except Exception:
        return jsonify([])


@app.route("/api/auctions")
def api_auctions():
    try:
        conn = get_db("characters")
        cursor = conn.cursor()
        cursor.execute("SELECT COUNT(*) FROM auction")
        total = cursor.fetchone()[0]
        cursor.execute("""
            SELECT it.Quality, COUNT(*) as count
            FROM auction a
            JOIN mangos.item_template it ON a.item_id = it.entry
            GROUP BY it.Quality
            ORDER BY it.Quality
        """)
        rows = cursor.fetchall()
        cursor.close()
        conn.close()
        by_quality = []
        for quality, count in rows:
            by_quality.append(
                {
                    "name": QUALITY_NAMES.get(quality, "Unknown"),
                    "color": QUALITY_COLORS.get(quality, "#ffffff"),
                    "count": count,
                }
            )
        return jsonify({"total": total, "by_quality": by_quality})
    except Exception as e:
        return jsonify({"total": 0, "by_quality": [], "error": str(e)})


@app.route("/api/raids")
def api_raids():
    try:
        conn = get_db("mangos")
        cursor = conn.cursor()
        cursor.execute("SELECT map, COUNT(*) FROM creature_disabled GROUP BY map")
        disabled_maps = {row[0] for row in cursor.fetchall()}
        cursor.close()
        conn.close()
        raids = []
        for map_id, info in sorted(RAIDS.items(), key=lambda x: x[1]["phase"]):
            raids.append(
                {
                    "name": info["name"],
                    "phase": info["phase"],
                    "unlocked": map_id not in disabled_maps,
                }
            )
        return jsonify(raids)
    except Exception:
        return jsonify([])


@app.route("/api/bots")
def api_bots():
    try:
        conn = get_db("characters")
        cursor = conn.cursor()
        cursor.execute("SELECT COUNT(*) FROM characters WHERE online = 1 AND account >= 100")
        total = cursor.fetchone()[0]
        cursor.execute("""
            SELECT zone, COUNT(*) as count
            FROM characters
            WHERE online = 1 AND account >= 100
            GROUP BY zone
            ORDER BY count DESC
        """)
        rows = cursor.fetchall()
        cursor.close()
        conn.close()
        by_zone = [{"zone": get_zone_name(z), "count": c} for z, c in rows]
        return jsonify({"total_online": total, "by_zone": by_zone})
    except Exception:
        return jsonify({"total_online": 0, "by_zone": []})


# ============================================================================
# Hill-climb (JEF-301) — reads the incremental JSONL ledger written by
# scripts/hill_climb.py (never stdout). scripts/ is not deployed to the
# droplet, so the row parser below mirrors hill_climb.read_ledger by
# contract rather than by import. Missing/unparsable data degrades to an
# honest no-data state — never zeros presented as success.
# ============================================================================


def _read_hill_climb_ledger(path):
    grouped = {"runs": [], "legs": [], "verdicts": [], "holdouts": [], "tunings": [], "errors": []}
    buckets = {"run": "runs", "leg": "legs", "verdict": "verdicts", "holdout": "holdouts", "tuning": "tunings"}
    try:
        handle = open(path)
    except OSError as exc:
        grouped["errors"].append({"line": 0, "error": f"{type(exc).__name__}: {exc}"})
        return grouped
    with handle:
        for lineno, line in enumerate(handle, start=1):
            if not line.strip():
                continue
            try:
                row = json.loads(line)
            except ValueError as exc:
                grouped["errors"].append({"line": lineno, "error": f"{type(exc).__name__}: {exc}"})
                continue
            bucket = buckets.get(row.get("type") if isinstance(row, dict) else None)
            if bucket is None:
                grouped["errors"].append({"line": lineno, "error": "unknown or missing row type"})
                continue
            grouped[bucket].append(row)
    return grouped


def _hc_mean(values):
    return round(sum(values) / len(values), 2) if values else None


def _hc_valid_legs(legs, run_id=None, candidate=None, final_run_only=True):
    out = []
    for leg in legs:
        if leg.get("status") != "valid" or not isinstance(leg.get("score"), dict):
            continue
        if final_run_only and leg.get("prior_run"):
            continue
        if run_id is not None and leg.get("run_id") != run_id:
            continue
        if candidate is not None and leg.get("candidate") != candidate:
            continue
        out.append(leg)
    return out


def _hc_weights(grouped):
    """Incumbent-vs-baseline weights: one row per candidate key.

    Baseline values come from the run header (null = server default, the
    climb starts from an empty tuning). Current values walk the verdicts
    in ledger order: ACCEPT adopts the candidate value.
    """
    ordered = []
    seen = set()
    for run in grouped["runs"]:
        for cand in run.get("candidates", []):
            if cand.get("key") not in seen:
                seen.add(cand.get("key"))
                ordered.append(cand)
    baseline = {}
    for run in grouped["runs"]:
        baseline.update(run.get("baseline_tunables") or {})
    incumbent = dict(baseline)
    verdict_by_name = {v.get("candidate"): v for v in grouped["verdicts"]}
    rows = []
    for cand in ordered:
        verdict = verdict_by_name.get(cand.get("name"), {})
        if verdict.get("verdict") == "ACCEPT":
            incumbent[cand["key"]] = cand.get("value")
        rows.append(
            {
                "key": cand.get("key"),
                "scope": cand.get("scope"),
                "candidate": cand.get("name"),
                "baseline": baseline.get(cand.get("key")),
                "current": incumbent.get(cand.get("key")),
                "verdict": verdict.get("verdict"),
            }
        )
    return rows


def _hc_candidates(grouped):
    """Candidate history: verdict + reason + mean reward base vs cand per episode."""
    out = []
    for verdict in grouped["verdicts"]:
        name = verdict.get("candidate")
        legs = [leg for leg in grouped["legs"] if leg.get("candidate") == name and not leg.get("prior_run")]
        episodes = sorted({leg.get("episode") for leg in legs})
        per_episode = {}
        for episode in episodes:
            base = [
                leg["score"]["reward"]
                for leg in legs
                if leg.get("episode") == episode
                and leg.get("arm") == "base"
                and leg.get("status") == "valid"
                and isinstance(leg.get("score"), dict)
            ]
            cand = [
                leg["score"]["reward"]
                for leg in legs
                if leg.get("episode") == episode
                and leg.get("arm") == "cand"
                and leg.get("status") == "valid"
                and isinstance(leg.get("score"), dict)
            ]
            per_episode[episode] = {
                "base_n": len(base),
                "base_mean": _hc_mean(base),
                "cand_n": len(cand),
                "cand_mean": _hc_mean(cand),
            }
        out.append(
            {
                "name": name,
                "key": verdict.get("key"),
                "value": verdict.get("value"),
                "verdict": verdict.get("verdict"),
                "reason": verdict.get("reason"),
                "per_episode": per_episode,
            }
        )
    return out


def _hc_trend(grouped):
    """Incumbent mean valid-leg reward after each candidate verdict.

    The start point is the base arm of the first candidate; each later
    point is the arm the verdict left as incumbent (cand on ACCEPT, base
    otherwise). Prior-run legs are excluded: they belong to no verdict.
    """
    verdicts = grouped["verdicts"]
    if not verdicts:
        return {"definition": "", "points": []}
    first = verdicts[0].get("candidate")
    start = [
        leg["score"]["reward"] for leg in _hc_valid_legs(grouped["legs"], candidate=first) if leg.get("arm") == "base"
    ]
    points = [{"label": "start (baseline)", "mean": _hc_mean(start)}]
    for verdict in verdicts:
        arm = "cand" if verdict.get("verdict") == "ACCEPT" else "base"
        rewards = [
            leg["score"]["reward"]
            for leg in _hc_valid_legs(grouped["legs"], candidate=verdict.get("candidate"))
            if leg.get("arm") == arm
        ]
        points.append(
            {"label": f"after {verdict.get('candidate')} ({verdict.get('verdict')})", "mean": _hc_mean(rewards)}
        )
    return {
        "definition": "Mean valid-leg reward of the incumbent arm after each candidate verdict; "
        "start = base arm of the first candidate. Prior-run legs excluded.",
        "points": points,
    }


def _hc_subsegments(grouped):
    """Per episode x class aggregates over final-run valid legs, with mean
    reward-component breakdown (complete/kill/death/xp/time terms)."""
    cells = {}
    for leg in _hc_valid_legs(grouped["legs"]):
        score = leg["score"]
        key = (leg.get("episode"), leg.get("bot_class") or "unknown")
        cell = cells.setdefault(
            key,
            {"n": 0, "completions": 0, "kills": 0, "deaths": 0, "rewards": [], "components": []},
        )
        cell["n"] += 1
        cell["completions"] += 1 if score.get("complete") else 0
        cell["kills"] += score.get("kills", 0) or 0
        cell["deaths"] += score.get("deaths", 0) or 0
        cell["rewards"].append(score.get("reward", 0.0) or 0.0)
        cell["components"].append(
            {
                "complete": _HC_W_COMPLETE * (1.0 if score.get("complete") else 0.0),
                "kill": _HC_W_KILL * (score.get("kills", 0) or 0),
                "death": -_HC_W_DEATH * (score.get("deaths", 0) or 0),
                "xp": _HC_W_XP * (score.get("xp", 0) or 0),
                "time": -_HC_W_TIME * (score.get("elapsed", 0.0) or 0.0),
            }
        )
    out = []
    for (episode, bot_class), cell in sorted(cells.items()):
        comps = cell["components"]
        out.append(
            {
                "episode": episode,
                "class": bot_class,
                "n": cell["n"],
                "completions": cell["completions"],
                "kills": cell["kills"],
                "deaths": cell["deaths"],
                "mean_reward": _hc_mean(cell["rewards"]),
                "mean_components": {
                    name: round(sum(c[name] for c in comps) / len(comps), 2)
                    for name in ("complete", "kill", "death", "xp", "time")
                },
            }
        )
    return out


def _hc_defect_stops(grouped):
    stops = []
    for verdict in grouped["verdicts"]:
        if verdict.get("verdict") == "DEFECT-STOP":
            stops.append(
                {
                    "source": "verdict",
                    "candidate": verdict.get("candidate"),
                    "episode": (verdict.get("leg") or {}).get("episode"),
                    "arm": (verdict.get("leg") or {}).get("arm"),
                    "rep": (verdict.get("leg") or {}).get("rep"),
                    "detail": verdict.get("reason"),
                    "trace": (verdict.get("leg") or {}).get("trace", ""),
                }
            )
    for leg in grouped["legs"]:
        if leg.get("status") == "law-violation":
            stops.append(
                {
                    "source": "leg",
                    "candidate": leg.get("candidate"),
                    "episode": leg.get("episode"),
                    "arm": leg.get("arm"),
                    "rep": leg.get("rep"),
                    "detail": "; ".join(leg.get("laws", [])),
                    "trace": leg.get("trace", ""),
                }
            )
    return stops


def _hc_trace_short(trace):
    if not trace:
        return ""
    parts = trace.rstrip("/").split("/")
    if len(parts) >= 2 and parts[-1] == "bench-trace.jsonl":
        return parts[-2]
    return parts[-1]


def hill_climb_view():
    """Build the /hill-climb view model from the ledger on disk."""
    ledger_path = HILL_CLIMB_DATA_DIR / HILL_CLIMB_LEDGER_NAME
    report_path = HILL_CLIMB_DATA_DIR / HILL_CLIMB_REPORT_NAME
    degraded = []
    if not ledger_path.exists():
        return {
            "status": "no-data",
            "degraded": [f"No ledger at {ledger_path} (set HILL_CLIMB_DATA_DIR or publish one)."],
            "ledger_path": str(ledger_path),
            "report_present": report_path.exists(),
            "runs": [],
            "weights": [],
            "candidates": [],
            "trend": {"definition": "", "points": []},
            "subsegments": [],
            "defect_stops": [],
            "legs": [],
            "updated_at": None,
        }
    grouped = _read_hill_climb_ledger(ledger_path)
    if grouped["errors"]:
        degraded.append(f"{len(grouped['errors'])} ledger line(s) failed to parse; shown data excludes them.")
    if not report_path.exists():
        degraded.append("Final JSON report not published alongside the ledger.")
    legs = []
    for order, leg in enumerate(grouped["legs"]):
        score = leg.get("score") or {}
        legs.append(
            {
                "order": order,
                "run_id": leg.get("run_id"),
                "phase": leg.get("phase"),
                "candidate": leg.get("candidate"),
                "episode": leg.get("episode"),
                "arm": leg.get("arm"),
                "rep": leg.get("rep"),
                "attempt": leg.get("attempt"),
                "status": leg.get("status"),
                "reason": leg.get("reason", ""),
                "reward": score.get("reward"),
                "complete": score.get("complete"),
                "kills": score.get("kills"),
                "deaths": score.get("deaths"),
                "trace": leg.get("trace", ""),
                "trace_short": _hc_trace_short(leg.get("trace", "")),
                "wall_ts": leg.get("wall_ts"),
                "prior_run": bool(leg.get("prior_run")),
            }
        )
    try:
        updated_at = datetime.fromtimestamp(ledger_path.stat().st_mtime, tz=timezone.utc).isoformat(timespec="seconds")
    except OSError:
        updated_at = None
    runs = []
    for run in grouped["runs"]:
        runs.append(
            {
                "run_id": run.get("run_id"),
                "started_at": run.get("started_at"),
                "bot": run.get("bot"),
                "bot_class": run.get("bot_class"),
                "baseline_tunables": run.get("baseline_tunables", {}),
                "candidates": run.get("candidates", []),
                "note": run.get("note", ""),
                "n_legs": sum(1 for leg in grouped["legs"] if leg.get("run_id") == run.get("run_id")),
            }
        )
    return {
        "status": "ok",
        "degraded": degraded,
        "ledger_path": str(ledger_path),
        "report_present": report_path.exists(),
        "runs": runs,
        "weights": _hc_weights(grouped),
        "candidates": _hc_candidates(grouped),
        "trend": _hc_trend(grouped),
        "subsegments": _hc_subsegments(grouped),
        "defect_stops": _hc_defect_stops(grouped),
        "legs": legs,
        "updated_at": updated_at,
    }


def hill_climb_trend_svg(trend, width=640, height=240):
    """Inline SVG line chart for the incumbent-mean-reward trend."""
    points = [(p["label"], p["mean"]) for p in trend.get("points", []) if p.get("mean") is not None]
    if not points:
        return '<svg viewBox="0 0 640 240" role="img" aria-label="no trend data"><text x="20" y="30" fill="#8b8878">No trend data yet.</text></svg>'
    values = [v for _, v in points]
    lo, hi = min(values), max(values)
    if lo == hi:
        lo, hi = lo - 1.0, hi + 1.0
    pad_l, pad_r, pad_t, pad_b = 70, 20, 20, 60

    def xy(i, v):
        x = pad_l + (i * (width - pad_l - pad_r) / max(len(points) - 1, 1))
        y = pad_t + (1 - (v - lo) / (hi - lo)) * (height - pad_t - pad_b)
        return round(x, 1), round(y, 1)

    coords = [xy(i, v) for i, (_, v) in enumerate(points)]
    dots = "".join(f'<circle cx="{x}" cy="{y}" r="4" fill="#ffd100"/>' for x, y in coords)
    labels = "".join(
        f'<text x="{x}" y="{y - 10}" fill="#e0d8c8" font-size="11" text-anchor="middle">{v}</text>'
        f'<text x="{x}" y="{height - 10}" fill="#8b8878" font-size="10" text-anchor="middle">'
        f"{label.replace(' (', '&#10;(')}</text>"
        for (x, y), (label, v) in zip(coords, points)
    )
    axis = (
        f'<text x="10" y="{pad_t + 4}" fill="#8b8878" font-size="11">{hi}</text>'
        f'<text x="10" y="{height - pad_b + 4}" fill="#8b8878" font-size="11">{lo}</text>'
        f'<line x1="{pad_l}" y1="{pad_t}" x2="{pad_l}" y2="{height - pad_b}" stroke="#8b8878"/>'
        f'<line x1="{pad_l}" y1="{height - pad_b}" x2="{width - pad_r}" y2="{height - pad_b}" stroke="#8b8878"/>'
    )
    if len(coords) == 1:
        line = ""
    else:
        line = '<polyline points="{}" fill="none" stroke="#ffd100" stroke-width="2"/>'.format(
            " ".join(f"{x},{y}" for x, y in coords)
        )
    return f'<svg viewBox="0 0 {width} {height}" role="img" aria-label="incumbent mean reward trend">{axis}{line}{dots}{labels}</svg>'


@app.route("/api/hill-climb")
def api_hill_climb():
    return jsonify(hill_climb_view())


@app.route("/hill-climb")
def hill_climb_page():
    view = hill_climb_view()
    return render_template("hill_climb.html", view=view, trend_svg=hill_climb_trend_svg(view["trend"]))


# ============================================================================
# Authentication — SRP6 verifier lives in dashboard/auth.py (pure crypto).
# This module owns the DB-integration side: look up the account, hand the
# stored salt/verifier to the pure verifier, then load guild context.
# ============================================================================


def authenticate_user(username, password):
    """Check credentials against realmd.account. Returns account dict or None."""
    try:
        conn = mysql.connector.connect(**DB_CONFIG, database="realmd")
        cursor = conn.cursor(dictionary=True)
        cursor.execute(
            "SELECT id, username, gmlevel, v, s FROM account WHERE username = %s",
            (username.upper(),),
        )
        account = cursor.fetchone()
        cursor.close()
        conn.close()

        if not account:
            return None

        if not _verify_srp6_password(username, password, account["s"], account["v"]):
            return None

        return account
    except Exception:
        return None


def get_user_guild_info(account_id):
    """Get the logged-in user's guild membership and rank."""
    try:
        conn = mysql.connector.connect(**DB_CONFIG, database="characters")
        cursor = conn.cursor(dictionary=True)
        cursor.execute(
            """SELECT gm.guild_id, gm.rank, c.guid, c.name AS char_name
               FROM characters c
               JOIN guild_member gm ON c.guid = gm.guid
               WHERE c.account = %s
               LIMIT 1""",
            (account_id,),
        )
        result = cursor.fetchone()
        cursor.close()
        conn.close()
        return result
    except Exception:
        return None


def login_required(f):
    """Decorator: redirect to login if not authenticated."""

    @functools.wraps(f)
    def decorated(*args, **kwargs):
        if "account_id" not in session:
            return redirect(url_for("login", next=request.path))
        return f(*args, **kwargs)

    return decorated


def guild_write_required(f):
    """Decorator: require guild master (rank 0) or officer (rank 1) for write ops."""

    @functools.wraps(f)
    def decorated(*args, **kwargs):
        if "account_id" not in session:
            return jsonify({"error": "Not authenticated"}), 401
        guild_rank = session.get("guild_rank")
        if guild_rank is None or guild_rank > 1:
            return jsonify({"error": "Insufficient guild rank"}), 403
        return f(*args, **kwargs)

    return decorated


@app.route("/login", methods=["GET", "POST"])
def login():
    error = None
    if request.method == "POST":
        username = request.form.get("username", "")
        password = request.form.get("password", "")
        account = authenticate_user(username, password)
        if account:
            session["account_id"] = account["id"]
            session["username"] = account["username"]
            session["gmlevel"] = account["gmlevel"]

            # Load guild info
            guild_info = get_user_guild_info(account["id"])
            if guild_info:
                session["guild_id"] = guild_info["guild_id"]
                session["guild_rank"] = guild_info["rank"]
                session["char_name"] = guild_info["char_name"]
            else:
                session["guild_id"] = None
                session["guild_rank"] = None
                session["char_name"] = account["username"]

            next_url = request.args.get("next", url_for("guild_page"))
            return redirect(next_url)
        else:
            error = "Invalid username or password."

    return render_template("login.html", error=error)


@app.route("/logout")
def logout():
    session.clear()
    return redirect(url_for("index"))


SLOT_NAMES = {
    0: "Head",
    1: "Neck",
    2: "Shoulder",
    3: "Shirt",
    4: "Chest",
    5: "Waist",
    6: "Legs",
    7: "Feet",
    8: "Wrists",
    9: "Hands",
    10: "Finger 1",
    11: "Finger 2",
    12: "Trinket 1",
    13: "Trinket 2",
    14: "Back",
    15: "Main Hand",
    16: "Off Hand",
    17: "Ranged",
    18: "Tabard",
}


@app.route("/guild")
@login_required
def guild_page():
    can_edit = session.get("guild_rank") is not None and session.get("guild_rank") <= 1
    return render_template(
        "guild.html",
        char_name=session.get("char_name", ""),
        can_edit=can_edit,
    )


@app.route("/api/guild/roster")
def api_guild_roster():
    try:
        conn = get_db("characters")
        cursor = conn.cursor(dictionary=True)
        cursor.execute("""
            SELECT r.guid, c.name, c.race, c.class AS cls, c.level,
                   r.spec, r.role, r.gear_score, r.gear_tier,
                   r.raid_assigned, r.active,
                   g.name AS guild_name, gm.rank AS guild_rank
            FROM guild_bot_roster r
            JOIN characters c ON r.guid = c.guid
            LEFT JOIN guild_member gm ON c.guid = gm.guid
            LEFT JOIN guild g ON gm.guild_id = g.guild_id
            WHERE r.active = 1
            ORDER BY r.role, c.class, c.name
        """)
        rows = cursor.fetchall()
        cursor.close()
        conn.close()
        roster = []
        for r in rows:
            roster.append(
                {
                    "guid": r["guid"],
                    "name": r["name"],
                    "race": RACES.get(r["race"], "Unknown"),
                    "class": CLASSES.get(r["cls"], "Unknown"),
                    "class_id": r["cls"],
                    "class_color": CLASS_COLORS.get(r["cls"], "#ffffff"),
                    "level": r["level"],
                    "spec": r["spec"] or "",
                    "role": r["role"] or "dps",
                    "gear_score": round(r["gear_score"], 1) if r["gear_score"] else 0,
                    "gear_tier": r.get("gear_tier", "dungeon_geared"),
                    "raid_assigned": bool(r["raid_assigned"]),
                    "active": bool(r["active"]),
                    "guild_name": r["guild_name"] or "",
                    "guild_rank": r["guild_rank"],
                    "faction": "Alliance" if r["race"] in ALLIANCE_RACES else "Horde",
                }
            )
        return jsonify(roster)
    except Exception as e:
        return jsonify({"error": str(e)}), 500


@app.route("/api/guild/bot/<int:guid>")
def api_guild_bot_detail(guid):
    try:
        conn = get_db("characters")
        cursor = conn.cursor(dictionary=True)
        cursor.execute(
            """
            SELECT r.guid, c.name, c.race, c.class AS cls, c.level,
                   r.spec, r.role, r.gear_score, r.raid_assigned, r.active
            FROM guild_bot_roster r
            JOIN characters c ON r.guid = c.guid
            WHERE r.guid = %s
        """,
            (guid,),
        )
        row = cursor.fetchone()
        if not row:
            cursor.close()
            conn.close()
            return jsonify({"error": "Bot not found"}), 404

        bot = {
            "guid": row["guid"],
            "name": row["name"],
            "race": RACES.get(row["race"], "Unknown"),
            "class": CLASSES.get(row["cls"], "Unknown"),
            "class_id": row["cls"],
            "class_color": CLASS_COLORS.get(row["cls"], "#ffffff"),
            "level": row["level"],
            "spec": row["spec"] or "",
            "role": row["role"] or "dps",
            "gear_score": round(row["gear_score"], 1) if row["gear_score"] else 0,
            "raid_assigned": bool(row["raid_assigned"]),
        }

        # Fetch equipped items
        cursor.execute(
            """
            SELECT ci.slot, ci.item_id, it.name, it.Quality, it.ItemLevel
            FROM character_inventory ci
            JOIN mangos.item_template it ON ci.item_id = it.entry
            WHERE ci.guid = %s AND ci.bag = 0 AND ci.slot < 19
            ORDER BY ci.slot
        """,
            (guid,),
        )
        items = cursor.fetchall()
        cursor.close()
        conn.close()

        gear = []
        for item in items:
            gear.append(
                {
                    "slot": SLOT_NAMES.get(item["slot"], f"Slot {item['slot']}"),
                    "item_id": item["item_id"],
                    "name": item["name"],
                    "quality": QUALITY_NAMES.get(item["Quality"], "Unknown"),
                    "quality_color": QUALITY_COLORS.get(item["Quality"], "#ffffff"),
                    "item_level": item["ItemLevel"],
                }
            )
        bot["gear"] = gear
        return jsonify(bot)
    except Exception as e:
        return jsonify({"error": str(e)}), 500


@app.route("/api/guild/bot/<int:guid>/spec", methods=["POST"])
@guild_write_required
def api_guild_bot_update_spec(guid):
    try:
        data = request.get_json()
        if not data:
            return jsonify({"error": "No data provided"}), 400
        spec = data.get("spec")
        role = data.get("role")
        if role and role not in ("tank", "healer", "dps"):
            return jsonify({"error": "Invalid role"}), 400
        conn = get_db("characters")
        cursor = conn.cursor()
        updates = []
        params = []
        gear_tier = data.get("gear_tier")
        if spec is not None:
            updates.append("spec = %s")
            params.append(spec)
        if role is not None:
            updates.append("role = %s")
            params.append(role)
        if gear_tier is not None:
            if gear_tier not in ("fresh_60", "dungeon_geared", "pre_raid_bis"):
                return jsonify({"error": "Invalid gear_tier"}), 400
            updates.append("gear_tier = %s")
            params.append(gear_tier)
        if not updates:
            return jsonify({"error": "Nothing to update"}), 400
        params.append(guid)
        cursor.execute(
            f"UPDATE guild_bot_roster SET {', '.join(updates)} WHERE guid = %s",
            params,
        )
        conn.commit()
        affected = cursor.rowcount
        cursor.close()
        conn.close()
        if affected == 0:
            return jsonify({"error": "Bot not found"}), 404
        return jsonify({"ok": True})
    except Exception as e:
        return jsonify({"error": str(e)}), 500


@app.route("/api/guild/raid-plan", methods=["POST"])
@guild_write_required
def api_guild_raid_plan():
    try:
        data = request.get_json()
        if not data or "assignments" not in data:
            return jsonify({"error": "No assignments provided"}), 400
        assignments = data["assignments"]  # list of {guid, raid_assigned}
        conn = get_db("characters")
        cursor = conn.cursor()
        # Clear all raid assignments first, then set the selected ones
        cursor.execute("UPDATE guild_bot_roster SET raid_assigned = 0 WHERE active = 1")
        if assignments:
            guids = [a["guid"] for a in assignments if a.get("raid_assigned")]
            if guids:
                placeholders = ", ".join(["%s"] * len(guids))
                cursor.execute(
                    f"UPDATE guild_bot_roster SET raid_assigned = 1 WHERE guid IN ({placeholders})",
                    guids,
                )
        conn.commit()
        cursor.close()
        conn.close()
        return jsonify({"ok": True})
    except Exception as e:
        return jsonify({"error": str(e)}), 500


@app.route("/api/guild/gear-tier", methods=["POST"])
@guild_write_required
def api_guild_gear_tier():
    """Set gear tier globally for all guild bots, or per-bot if guid provided."""
    try:
        data = request.get_json()
        if not data or "gear_tier" not in data:
            return jsonify({"error": "No gear_tier provided"}), 400
        gear_tier = data["gear_tier"]
        if gear_tier not in ("fresh_60", "dungeon_geared", "pre_raid_bis"):
            return jsonify({"error": "Invalid gear_tier"}), 400
        conn = get_db("characters")
        cursor = conn.cursor()
        guid = data.get("guid")
        if guid:
            cursor.execute(
                "UPDATE guild_bot_roster SET gear_tier = %s WHERE guid = %s",
                (gear_tier, guid),
            )
        else:
            cursor.execute(
                "UPDATE guild_bot_roster SET gear_tier = %s WHERE active = 1",
                (gear_tier,),
            )
        conn.commit()
        affected = cursor.rowcount
        cursor.close()
        conn.close()
        return jsonify({"ok": True, "updated": affected})
    except Exception as e:
        return jsonify({"error": str(e)}), 500


# ============================================================================
# Addons — JSON-backed addon registry with file uploads
# ============================================================================


def _load_addons():
    if not os.path.exists(ADDONS_JSON):
        return []
    with open(ADDONS_JSON, "r") as f:
        return json.load(f)


def _save_addons(addons):
    with open(ADDONS_JSON, "w") as f:
        json.dump(addons, f, indent=2)


def admin_required(f):
    """Decorator: require GM level >= 2 (SEC_MODERATOR)."""

    @functools.wraps(f)
    def decorated(*args, **kwargs):
        if "account_id" not in session:
            return jsonify({"error": "Not authenticated"}), 401
        if session.get("gmlevel", 0) < 2:
            return jsonify({"error": "Admin access required"}), 403
        return f(*args, **kwargs)

    return decorated


@app.route("/addons")
@login_required
def addons_page():
    return render_template("addons.html", char_name=session.get("char_name", ""))


@app.route("/addons/<addon_id>")
@login_required
def addon_detail_page(addon_id):
    is_admin = session.get("gmlevel", 0) >= 2
    return render_template(
        "addon_detail.html",
        addon_id=addon_id,
        char_name=session.get("char_name", ""),
        is_admin=is_admin,
    )


@app.route("/api/addons")
def api_addons():
    addons = _load_addons()
    # Return summary list (without full release file details)
    result = []
    for a in addons:
        latest = a["releases"][-1] if a.get("releases") else None
        result.append(
            {
                "id": a["id"],
                "name": a["name"],
                "description": a["description"],
                "author": a["author"],
                "latest_version": latest["version"] if latest else None,
                "latest_date": latest["date"] if latest else None,
                "release_count": len(a.get("releases", [])),
            }
        )
    return jsonify(result)


@app.route("/api/addons/<addon_id>")
def api_addon_detail(addon_id):
    addons = _load_addons()
    addon = next((a for a in addons if a["id"] == addon_id), None)
    if not addon:
        return jsonify({"error": "Addon not found"}), 404
    return jsonify(addon)


@app.route("/api/addons", methods=["POST"])
@admin_required
def api_create_addon():
    data = request.get_json()
    if not data:
        return jsonify({"error": "No data provided"}), 400
    name = data.get("name", "").strip()
    description = data.get("description", "").strip()
    author = data.get("author", "").strip()
    if not name:
        return jsonify({"error": "Name is required"}), 400

    addons = _load_addons()
    addon = {
        "id": str(uuid.uuid4())[:8],
        "name": name,
        "description": description,
        "author": author or "Azeroth",
        "releases": [],
    }
    addons.append(addon)
    _save_addons(addons)
    return jsonify(addon), 201


@app.route("/api/addons/<addon_id>/releases", methods=["POST"])
@admin_required
def api_upload_release(addon_id):
    addons = _load_addons()
    addon = next((a for a in addons if a["id"] == addon_id), None)
    if not addon:
        return jsonify({"error": "Addon not found"}), 404

    version = request.form.get("version", "").strip()
    changelog = request.form.get("changelog", "").strip()
    if not version:
        return jsonify({"error": "Version is required"}), 400

    zip_file = request.files.get("file")
    if not zip_file or not zip_file.filename:
        return jsonify({"error": "Zip file is required"}), 400

    filename = secure_filename(zip_file.filename)
    if not filename.endswith(".zip"):
        return jsonify({"error": "File must be a .zip"}), 400

    # Save as <addon_id>_v<version>.zip
    safe_version = secure_filename(version)
    stored_name = f"{addon_id}_v{safe_version}.zip"
    zip_file.save(os.path.join(ADDONS_DIR, stored_name))

    from datetime import datetime, timezone

    release = {
        "version": version,
        "changelog": changelog,
        "filename": stored_name,
        "date": datetime.now(timezone.utc).strftime("%Y-%m-%d"),
    }
    addon["releases"].append(release)
    _save_addons(addons)
    return jsonify(release), 201


@app.route("/api/addons/<addon_id>", methods=["DELETE"])
@admin_required
def api_delete_addon(addon_id):
    addons = _load_addons()
    addon = next((a for a in addons if a["id"] == addon_id), None)
    if not addon:
        return jsonify({"error": "Addon not found"}), 404

    # Delete associated zip files
    for release in addon.get("releases", []):
        filepath = os.path.join(ADDONS_DIR, release["filename"])
        if os.path.exists(filepath):
            os.remove(filepath)

    addons = [a for a in addons if a["id"] != addon_id]
    _save_addons(addons)
    return jsonify({"ok": True})


@app.route("/addons/download/<filename>")
@login_required
def download_addon(filename):
    safe = secure_filename(filename)
    return send_from_directory(ADDONS_DIR, safe, as_attachment=True)


# ============================================================================
# Client bug/crash reports — pairing, companion ingestion, and admin inbox
# ============================================================================


def _is_admin():
    return session.get("gmlevel", 0) >= 2


def _client_report_error(exc):
    status = getattr(exc, "status", 400)
    if status >= 500:
        logger.exception("client report operation failed")
        return jsonify({"error": "Client report operation failed"}), status
    return jsonify({"error": str(exc)}), status


def _bearer_token():
    header = request.headers.get("Authorization", "")
    if header.lower().startswith("bearer "):
        return header[7:].strip()
    return None


def _require_client_install():
    return client_report_service.authenticate(_bearer_token())


def _client_reports_csrf_token():
    if "client_reports_csrf" not in session:
        session["client_reports_csrf"] = secrets.token_urlsafe(24)
    return session["client_reports_csrf"]


def _valid_client_reports_csrf():
    expected = session.get("client_reports_csrf", "")
    supplied = request.form.get("csrf_token", "")
    return bool(expected) and hmac.compare_digest(expected, supplied)


def _render_client_reports(pair=None, error=None):
    is_admin = _is_admin()
    installs = []
    reports = []
    setup_error = error
    status_filter = request.args.get("status", "")
    kind_filter = request.args.get("kind", "")
    try:
        installs = client_report_service.list_installs(session["account_id"])
        if is_admin:
            reports = client_report_service.list_reports(
                status=status_filter or None,
                kind=kind_filter or None,
                limit=200,
            )
    except Exception:
        logger.exception("failed to load client report inbox")
        if not setup_error:
            setup_error = "Client reports are not available yet. Apply the logs migration and check the dashboard log."
    return render_template(
        "client_reports.html",
        char_name=session.get("char_name", ""),
        username=session.get("username", ""),
        is_admin=is_admin,
        installs=installs,
        reports=reports,
        pair=pair,
        error=setup_error,
        status_filter=status_filter,
        kind_filter=kind_filter,
        dashboard_url=request.host_url.rstrip("/"),
        csrf_token=_client_reports_csrf_token(),
    )


@app.route("/client-reports")
@login_required
def client_reports_page():
    return _render_client_reports()


@app.route("/client-reports/pair", methods=["POST"])
@login_required
def client_reports_pair_page():
    if not _valid_client_reports_csrf():
        return _render_client_reports(error="The form expired. Refresh and try again.")
    try:
        pair = client_report_service.create_pair_code(
            {"id": session["account_id"], "username": session.get("username", "")}
        )
        return _render_client_reports(pair=pair)
    except Exception:
        logger.exception("failed to create client report pairing code")
        return _render_client_reports(error="Could not create a pairing code. Check the dashboard log.")


@app.route("/client-reports/installs/<install_id>/revoke", methods=["POST"])
@login_required
def client_reports_revoke_page(install_id):
    if not _valid_client_reports_csrf():
        return _render_client_reports(error="The form expired. Refresh and try again.")
    try:
        client_report_service.revoke_install(install_id, session["account_id"], _is_admin())
        return redirect(url_for("client_reports_page"))
    except ClientReportError as exc:
        return _render_client_reports(error=str(exc))


@app.route("/client-reports/<report_id>")
@login_required
def client_report_detail_page(report_id):
    if not _is_admin():
        return "Admin access required", 403
    try:
        report = client_report_service.get_report(report_id)
    except ClientReportNotFound:
        return "Client report not found", 404
    return render_template(
        "client_report_detail.html",
        char_name=session.get("char_name", ""),
        report=report,
        context_json=json.dumps(report.get("context") or {}, indent=2, ensure_ascii=False),
        csrf_token=_client_reports_csrf_token(),
    )


@app.route("/client-reports/<report_id>/status", methods=["POST"])
@login_required
def client_report_status_page(report_id):
    if not _is_admin():
        return "Admin access required", 403
    if not _valid_client_reports_csrf():
        return "The form expired. Refresh and try again.", 400
    try:
        client_report_service.set_status(report_id, request.form.get("status", ""))
    except ClientReportError as exc:
        return str(exc), exc.status
    return redirect(url_for("client_report_detail_page", report_id=report_id))


@app.route("/client-reports/<report_id>/files/<file_id>")
@login_required
def client_report_download(report_id, file_id):
    if not _is_admin():
        return "Admin access required", 403
    try:
        path, row = client_report_service.file_path(report_id, file_id)
    except ClientReportNotFound:
        return "Client report file not found", 404
    return send_file(
        path,
        mimetype=row.get("content_type") or "text/plain",
        as_attachment=True,
        download_name=secure_filename(row.get("filename") or "report.txt"),
    )


@app.route("/api/client-reports/pair", methods=["POST"])
def api_client_reports_pair():
    data = request.get_json(silent=True) or {}
    try:
        result = client_report_service.exchange_pair_code(data.get("code", ""), data.get("label", "Gaming PC"))
        return jsonify(result), 201
    except ClientReportError as exc:
        return _client_report_error(exc)


@app.route("/api/client-reports/ping")
def api_client_reports_ping():
    try:
        install = _require_client_install()
        return jsonify(client_report_service.ping(install))
    except ClientReportError as exc:
        return _client_report_error(exc)


@app.route("/api/client-reports", methods=["POST"])
def api_client_reports_submit():
    try:
        install = _require_client_install()
        if request.content_length and request.content_length > CLIENT_REPORT_MAX_BYTES:
            return jsonify({"error": "Report bundle exceeds the size limit"}), 413
        if request.files or request.form.get("report"):
            raw_report = request.form.get("report", "")
            try:
                payload = json.loads(raw_report)
            except (TypeError, json.JSONDecodeError):
                return jsonify({"error": "report form field must contain JSON"}), 400
            files = []
            for uploaded in request.files.getlist("files"):
                content = uploaded.stream.read(1024 * 1024 + 1)
                files.append((uploaded.filename, content, uploaded.mimetype))
        else:
            payload = request.get_json(silent=True)
            files = []
            if payload is None:
                return jsonify({"error": "JSON report body is required"}), 400
        result, created = client_report_service.submit_report(install, payload, files)
        return jsonify(result), 201 if created else 200
    except ClientReportError as exc:
        return _client_report_error(exc)
    except Exception:
        logger.exception("client report submission failed")
        return jsonify({"error": "Client report submission failed"}), 500


@app.route("/api/client-reports")
@admin_required
def api_client_reports_list():
    try:
        return jsonify(
            client_report_service.list_reports(
                status=request.args.get("status") or None,
                kind=request.args.get("kind") or None,
                limit=request.args.get("limit", 100, type=int),
            )
        )
    except ClientReportError as exc:
        return _client_report_error(exc)


@app.route("/api/client-reports/<report_id>")
@admin_required
def api_client_report_detail(report_id):
    try:
        return jsonify(client_report_service.get_report(report_id))
    except ClientReportError as exc:
        return _client_report_error(exc)


@app.route("/api/client-reports/<report_id>/status", methods=["POST"])
@admin_required
def api_client_report_status(report_id):
    data = request.get_json(silent=True) or {}
    try:
        return jsonify(client_report_service.set_status(report_id, data.get("status", "")))
    except ClientReportError as exc:
        return _client_report_error(exc)


if __name__ == "__main__":
    from waitress import serve

    print("Azeroth Dashboard starting on port 8080...")
    serve(app, host="0.0.0.0", port=8080)
