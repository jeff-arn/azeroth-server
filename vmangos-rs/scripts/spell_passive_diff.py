#!/usr/bin/env python3
"""JEF-37 passive differential: with/without observable deltas for audited passives.

Scope: every PASSIVE-VERIFIED row in
`docs/rust-migration-evidence/spell-campaign/results-*.jsonl` is verified as
*learned* only. This leg re-proves each passive as *working* by comparing
observable wire state without the passive vs with it.

Method per passive (talent passives):
  1. seed the class fixture WITHOUT the target talent (frees its point cost),
  2. login, settle, snapshot the player's full update-field dict (WITHOUT),
  3. send CMSG_LEARN_TALENT for rank 0 over the real wire (the actual game
     mechanic: server `learn_talent` -> triggered passive cast -> aura),
  4. drain updates, snapshot again (WITH),
  5. diff the two dicts, excluding regen-volatile current health/power.

A row passes when the diff shows the passive's predicted observable: stat
fields (POSSTAT/NEGSTAT, MAXHEALTH, resistances, damage mods), the passive's
aura id latched in UNIT_FIELD_AURA*, or a cast-measured behavior change.
ADD_FLAT/ADD_PCT_MODIFIER spell-mod passives (Improved-X) latch their mod
aura here; precise delta quantification stays with JEF-38.

Spell facts come from `mangos.spell_template` at the bench build (<= 5875),
the same table the server's `spell_template` loader reads
(`mangos-world-data/src/spell_template.rs`). Talent positions come from
`Talent.dbc` (server `sTalentStore`).

Artifacts (namespaced; audited files are never overwritten):
  docs/rust-migration-evidence/spell-campaign/results-<Class>-passive-diff.jsonl
  docs/rust-migration-evidence/spell-campaign/run-<Class>-passive-diff.log

Usage:
  spell_passive_diff.py --self-test      # offline checks, no server needed
  spell_passive_diff.py --categorize     # DBC category table for all 265
  spell_passive_diff.py --class Paladin [--only 20261 ...]
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import struct
import subprocess
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
EVIDENCE_DIR = REPO_ROOT / "docs" / "rust-migration-evidence" / "spell-campaign"
DBC_DIR = pathlib.Path.home() / "azeroth-dev-fixtures" / "datadir" / "5875" / "dbc"

ATTR_PASSIVE = 0x40
BENCH_BUILD = 5875

# Effect ids (mangos-spells/src/defines.rs, effect module).
EFF_SCHOOL_DAMAGE = 2
EFF_DUMMY = 3
EFF_APPLY_AURA = 6
EFF_HEAL = 10
EFF_LEARN_SPELL = 36
EFF_SKILL = 118
EFF_SCRIPT_EFFECT = 77
EFF_TRIGGER_SPELL = 126

# Aura ids (mangos-spells/src/defines.rs, aura module).
AURA_PERIODIC_DAMAGE = 3
AURA_DUMMY = 4
AURA_PERIODIC_HEAL = 8
AURA_MOD_DAMAGE_DONE = 13
AURA_PERIODIC_TRIGGER_SPELL = 23
AURA_MOD_STAT = 29
AURA_MOD_INCREASE_HEALTH = 34
AURA_MOD_CRIT_PERCENT = 52
AURA_PERIODIC_LEECH = 53
AURA_MOD_DAMAGE_DONE_CREATURE = 59
AURA_MOD_DAMAGE_PERCENT_DONE = 79
AURA_MOD_PERCENT_STAT = 80
AURA_PERIODIC_DAMAGE_PERCENT = 89
AURA_ADD_FLAT_MODIFIER = 107
AURA_ADD_PCT_MODIFIER = 108
AURA_MOD_INCREASE_HEALTH_PERCENT = 133
AURA_MOD_TOTAL_STAT_PERCENTAGE = 137
AURA_MOD_DAMAGE_DONE_VERSUS = 168

STAT_AURAS = frozenset(
    {
        AURA_MOD_STAT,
        AURA_MOD_PERCENT_STAT,
        AURA_MOD_TOTAL_STAT_PERCENTAGE,
        AURA_MOD_INCREASE_HEALTH,
        AURA_MOD_INCREASE_HEALTH_PERCENT,
    }
)

SPELLMOD_AURAS = frozenset({AURA_ADD_FLAT_MODIFIER, AURA_ADD_PCT_MODIFIER})

# Update-field names whose current values drift with regen while idle;
# excluded from the with/without diff (derived MAX* fields are kept).
VOLATILE_SUBSTRINGS = ("UNIT_FIELD_HEALTH", "UNIT_FIELD_POWER1", "UNIT_FIELD_POWER2")


def bench_password() -> str:
    env = (REPO_ROOT / "vmangos-rs" / ".env.test").read_text()
    return re.search(r"DEV_MYSQL_PASSWORD=(\S+)", env).group(1).strip("'\"")


def sql_rows(db: str, stmt: str) -> list[list[str]]:
    r = subprocess.run(
        ["mysql", "-u", "mangos", f"-p{bench_password()}", "-N", "-B", db, "-e", stmt],
        capture_output=True,
        text=True,
    )
    if r.returncode != 0:
        raise RuntimeError(r.stderr)
    return [line.split("\t") for line in r.stdout.splitlines() if line]


# --------------------------------------------------------------------------
# Spell facts from mangos.spell_template (pure shaping over SQL rows).
# --------------------------------------------------------------------------

EFFECT_COLS = ("effect", "aura", "base_points", "misc_value", "trigger_spell")


def load_spell_table() -> dict[int, dict]:
    """All bench-build spell_template rows keyed by entry.

    Mirrors the server loader's build-pinned selection
    (`spell_template.rs`: newest row per entry with build <= 5875).
    """
    cols = [r[0] for r in sql_rows("mangos", "SHOW COLUMNS FROM spell_template")]
    idx = {c: i for i, c in enumerate(cols)}
    need = ["entry", "name", "attributes", "procFlags", "procChance", "procCharges", "spellFamilyName", "spellIconId"]
    for i in (1, 2, 3):
        need += [
            f"effect{i}",
            f"effectApplyAuraName{i}",
            f"effectBasePoints{i}",
            f"effectMiscValue{i}",
            f"effectTriggerSpell{i}",
        ]
    missing = [c for c in need if c not in idx]
    assert not missing, missing
    # Newest row per entry at or below the bench build, server-loader style.
    # manaCostPercentage rides along for cost-mod sanity where needed.
    qcols = ["entry"] + need[1:]
    if "manaCostPercentage" in idx:
        qcols.append("manaCostPercentage")
    stmt = (
        f"SELECT {', '.join('`' + c + '`' for c in qcols)} FROM spell_template t1 "
        "WHERE build=(SELECT max(build) FROM spell_template t2 "
        f"WHERE t1.entry=t2.entry AND build <= {BENCH_BUILD})"
    )
    table: dict[int, dict] = {}
    for row in sql_rows("mangos", stmt):
        rec = dict(zip(qcols, row))
        sid = int(rec.pop("entry"))
        table[sid] = rec
    return table


def to_int(v: str) -> int:
    v = v.strip()
    if v in ("", "NULL"):
        return 0
    try:
        return int(v)
    except ValueError:
        return int(float(v))


def spell_summary(spell_id: int, rec: dict) -> dict:
    effects = []
    for i in (1, 2, 3):
        effects.append(
            {
                "effect": to_int(rec[f"effect{i}"]),
                "aura": to_int(rec[f"effectApplyAuraName{i}"]),
                "base_points": to_int(rec[f"effectBasePoints{i}"]),
                "misc_value": to_int(rec[f"effectMiscValue{i}"]),
                "trigger_spell": to_int(rec[f"effectTriggerSpell{i}"]),
            }
        )
    return {
        "spell_id": spell_id,
        "name": rec["name"],
        "attributes": to_int(rec["attributes"]),
        "proc_flags": to_int(rec["procFlags"]),
        "proc_chance": to_int(rec["procChance"]),
        "proc_charges": to_int(rec["procCharges"]),
        "family": to_int(rec["spellFamilyName"]),
        "icon": to_int(rec["spellIconId"]),
        "effects": effects,
    }


def is_passive(summary: dict) -> bool:
    return bool(summary["attributes"] & ATTR_PASSIVE)


def categorize(summary: dict) -> dict:
    """Predict the observable bucket for a passive from its template effects."""
    auras = [e["aura"] for e in summary["effects"] if e["effect"] == EFF_APPLY_AURA]
    aura_set = set(auras)
    triggers = [e["trigger_spell"] for e in summary["effects"] if e["trigger_spell"]]
    if aura_set & STAT_AURAS:
        bucket = "stat-fields"
    elif aura_set & SPELLMOD_AURAS:
        bucket = "spellmod-aura"
    elif summary["proc_flags"] or summary["proc_chance"]:
        bucket = "proc"
    elif AURA_PERIODIC_TRIGGER_SPELL in aura_set or triggers:
        bucket = "trigger"
    elif aura_set:
        bucket = "aura-other"
    else:
        non_apply = [e["effect"] for e in summary["effects"] if e["effect"] not in (0, EFF_APPLY_AURA)]
        bucket = "no-aura" if non_apply or not auras else "aura-other"
    return {"bucket": bucket, "auras": sorted(aura_set), "triggers": triggers}


class DbcFile:
    """Minimal WDBC reader for Talent.dbc: records as u32 columns."""

    def __init__(self, path: pathlib.Path):
        raw = path.read_bytes()
        magic, records, _fields, record_size, _string_size = struct.unpack_from("<IIIII", raw, 0)
        assert magic == 0x43424457, f"{path}: bad magic {magic:#x}"
        n_cols = record_size // 4
        assert record_size % 4 == 0
        self.rows: dict[int, tuple[int, ...]] = {}
        off = 20
        for _ in range(records):
            cols = struct.unpack_from(f"<{n_cols}I", raw, off)
            off += record_size
            self.rows[cols[0]] = cols


# --------------------------------------------------------------------------
# Update-field names + snapshot diff (pure).
# --------------------------------------------------------------------------


def load_field_names() -> dict[int, str]:
    """Parse `pub const NAME: u16 = N;` out of the Rust update-field table."""
    names: dict[int, str] = {}
    path = REPO_ROOT / "vmangos-rs" / "crates" / "mangos-protocol" / "src" / "update_field_table.rs"
    # Indices are per-type (item/unit/player families reuse numbers), so
    # one index can carry several names; keep them all for labeling.
    for line in path.read_text().splitlines():
        m = re.match(r"\s*pub const (\w+): u16 = (\d+);", line)
        if m:
            idx, name = int(m.group(2)), m.group(1)
            names[idx] = f"{names[idx]}|{name}" if idx in names else name
    assert names, f"no field names parsed from {path}"
    return names


def is_volatile(field_name: str | None) -> bool:
    if field_name is None:
        return False
    parts = field_name.split("|")
    return any(part == v or part.startswith(v + "_") for part in parts for v in VOLATILE_SUBSTRINGS)


def diff_snapshots(
    without: dict[int, int],
    with_: dict[int, int],
    names: dict[int, str] | None = None,
) -> list[dict]:
    """Field-level with/without diff, skipping regen-volatile currents."""
    deltas = []
    for field in sorted(set(without) | set(with_)):
        name = (names or {}).get(field)
        if is_volatile(name):
            continue
        a = without.get(field, 0)
        b = with_.get(field, 0)
        if a != b:
            deltas.append({"field": field, "name": name, "without": a, "with": b})
    return deltas


def aura_slots_containing(values: dict[int, int], spell_id: int) -> list[int]:
    """Update-field indices whose raw u32 equals the spell id (aura slots)."""
    return sorted(f for f, v in values.items() if v == spell_id)


# --------------------------------------------------------------------------
# Passive inventory: audited PASSIVE-VERIFIED rows + Talent.dbc positions.
# --------------------------------------------------------------------------


def audited_passives() -> list[dict]:
    """Unique (class, spell_id, name) PASSIVE-VERIFIED rows, all result files."""
    seen: dict[tuple[str, int], dict] = {}
    for path in sorted(EVIDENCE_DIR.glob("results-*.jsonl")):
        # JEF-37's own diff artifacts must not feed back into the inventory.
        if path.name.endswith("-passive-diff.jsonl"):
            continue
        for line in path.read_text().splitlines():
            line = line.strip()
            if not line or "PASSIVE-VERIFIED" not in line:
                continue
            try:
                row = json.loads(line)
            except json.JSONDecodeError:
                continue
            if row.get("verdict") != "PASSIVE-VERIFIED":
                continue
            sid = row.get("spell_id") or row.get("spell") or row.get("id")
            cls = row.get("class")
            if cls is None or sid is None:
                continue
            key = (cls, int(sid))
            if key not in seen:
                seen[key] = {
                    "class": cls,
                    "spell_id": int(sid),
                    "name": row.get("name"),
                    "source": path.name,
                }
    return [seen[k] for k in sorted(seen)]


def manifest_talent(stem: str) -> tuple[list[int], list[int]] | None:
    """Historical talent seed from manifest-<stem>.json.

    The matrices on disk were regenerated after the audits (JEF-36) and
    no longer reproduce every audited seed (e.g. Druid balance lost
    16820/16825/16847/16901 from its seed). The run manifests record the
    exact `talent_build.known_spell_ids` (+ `required_spell_ids`) the
    audited rows were seeded with, so the differential rebuilds that seed
    instead of trusting regenerated matrices.
    """
    path = EVIDENCE_DIR / f"manifest-{stem}.json"
    try:
        doc = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError):
        return None
    build = doc.get("talent_build") or {}
    known = build.get("known_spell_ids") or []
    required = build.get("required_spell_ids") or []
    if not known:
        return None
    return ([int(x) for x in known], [int(x) for x in required])


def result_row_spells(source: str, class_name: str) -> set[int]:
    """Spell ids of one class's rows in an audited result artifact."""
    spells: set[int] = set()
    if source.endswith("-passive-diff.jsonl"):
        return spells
    try:
        lines = (EVIDENCE_DIR / source).read_text().splitlines()
    except OSError:
        return spells
    for line in lines:
        line = line.strip()
        if not line:
            continue
        try:
            row = json.loads(line)
        except json.JSONDecodeError:
            continue
        if row.get("class") != class_name:
            continue
        sid = row.get("spell_id") or row.get("spell") or row.get("id")
        if sid is not None:
            spells.add(int(sid))
    return spells


def manifest_matrix_map() -> dict[str, str]:
    """Result stem -> backing matrix file, from manifest-*.json records.

    The JEF-36 feralcat run reused the default Druid matrix under a suffixed
    artifact name, so the filename heuristic alone misresolves it; the
    manifests record the exact `matrix_file` each run executed.
    """
    mapping: dict[str, str] = {}
    for path in sorted(EVIDENCE_DIR.glob("manifest-*.json")):
        if not path.name.startswith("manifest-") or "-passive-diff" in path.name:
            continue
        stem = path.name[len("manifest-") : -len(".json")]
        try:
            doc = json.loads(path.read_text())
        except json.JSONDecodeError:
            continue
        matrix_file = doc.get("matrix_file")
        if not matrix_file:
            continue
        candidate = REPO_ROOT / matrix_file
        if candidate.exists():
            mapping[stem] = str(candidate)
    return mapping


def matrix_for_source(source: str, mapping: dict[str, str] | None = None) -> str | None:
    """Result artifact -> backing matrix artifact (rotation-aware).

    Primary: the run's manifest record. Fallback: the stem heuristic
    (results-<stem>.jsonl -> spell_campaign_matrix-<stem>.json). None when
    neither resolves (caller falls back to the class default seed).
    """
    assert source.startswith("results-") and source.endswith(".jsonl"), source
    stem = source[len("results-") : -len(".jsonl")]
    if mapping is None:
        mapping = manifest_matrix_map()
    if stem in mapping:
        return mapping[stem]
    candidate = SCRIPT_DIR / f"spell_campaign_matrix-{stem}.json"
    return str(candidate) if candidate.exists() else None


def load_talent_positions() -> dict[int, dict]:
    """Parse Talent.dbc: spell_id -> {talent_id, rank, tab}.

    Layout per DBCStructure.h:652: id, tab, row, col, rank_spells[5],
    depends_on, depends_on_rank, depends_on_spell.
    """
    dbc = DbcFile(DBC_DIR / "Talent.dbc")
    pos: dict[int, dict] = {}
    for tid, cols in dbc.rows.items():
        ranks = [cols[4 + i] for i in range(5)]
        for rank_index, spell in enumerate(ranks):
            if spell:
                pos[spell] = {"talent_id": tid, "rank": rank_index, "tab": cols[1]}
    return pos


# --------------------------------------------------------------------------
# Self-test (offline) + categorize.
# --------------------------------------------------------------------------


def run_self_test() -> int:
    table = load_spell_table()
    assert len(table) > 20000, len(table)
    # Fireball 133: direct school damage, not passive.
    fireball = spell_summary(133, table[133])
    assert fireball["effects"][0]["effect"] == EFF_SCHOOL_DAMAGE, fireball["effects"][0]
    assert not is_passive(fireball), fireball["attributes"]
    assert fireball["name"] == "Fireball", fireball["name"]
    # Divine Strength 20266: the engine's passive-at-learn bit must be set.
    divine = spell_summary(20266, table[20266])
    assert is_passive(divine), divine["attributes"]
    # Talent.dbc cross-check: every rank spell must exist in spell_template.
    talent_pos = load_talent_positions()
    assert len(talent_pos) > 300, len(talent_pos)
    missing = [s for s in talent_pos if s not in table]
    assert not missing, missing[:5]
    # Pure diff: volatile currents ignored, discrete changes reported.
    names = load_field_names()
    assert len(names) > 200, len(names)
    labels = "|".join(names.values())
    for want in (
        "UNIT_FIELD_HEALTH",
        "UNIT_FIELD_MAXHEALTH",
        "PLAYER_FIELD_POSSTAT0",
        "PLAYER_FIELD_NEGSTAT0",
        "PLAYER_FIELD_MOD_DAMAGE_DONE_POS",
    ):
        assert want in labels, want
    health_idx = next(i for i, n in names.items() if "UNIT_FIELD_HEALTH" in n.split("|"))
    maxhealth_idx = next(
        i
        for i, n in names.items()
        if n.split("|")[0] == "UNIT_FIELD_MAXHEALTH" or "UNIT_FIELD_MAXHEALTH" in n.split("|")
    )
    deltas = diff_snapshots(
        {health_idx: 5000, maxhealth_idx: 5000, 9999: 1},
        {health_idx: 4100, maxhealth_idx: 5200, 9999: 1},
        names,
    )
    assert len(deltas) == 1 and deltas[0]["field"] == maxhealth_idx, deltas
    # Aura-slot finder.
    assert aura_slots_containing({10: 20266, 11: 0}, 20266) == [10]
    # Inventory: only audited files, own diff artifacts excluded.
    inv = audited_passives()
    assert len(inv) > 200, len(inv)
    assert all(i.get("source", "").startswith("results-") for i in inv), inv[:2]
    # Rotation mapping: every passive's source resolves to a matrix file.
    mapping = manifest_matrix_map()
    unresolved = [i for i in inv if matrix_for_source(i["source"], mapping) is None]
    assert not unresolved, unresolved[:5]
    # Manifest seeds: the Druid balance build must still resolve its
    # historically seeded (matrix-regen-lost) passives.
    druid_stem = "Druid"
    mt = manifest_talent(druid_stem)
    assert mt is not None and 16820 in mt[0] and 16901 in mt[0], mt
    druid_rows = result_row_spells("results-Druid.jsonl", "Druid")
    assert len(druid_rows) > 50, len(druid_rows)
    # Seed coverage: every talent-positioned passive must be reproducible
    # from its source artifacts (rows + manifest build + class setup).
    import sys as _sys

    _sys.path.insert(0, str(SCRIPT_DIR))
    import spell_campaign as _sc  # noqa: PLC0415

    uncovered = []
    for item in inv:
        if item["spell_id"] not in (talent_pos or {}):
            continue
        stem = item["source"][len("results-") : -len(".jsonl")]
        spells = result_row_spells(item["source"], item["class"])
        historic = manifest_talent(stem)
        if historic is not None:
            spells |= set(historic[0]) | set(historic[1])
        spells |= set(_sc.SETUP_SPELLS.get(item["class"], ()))
        if item["spell_id"] not in spells:
            uncovered.append((item["class"], item["spell_id"], item["source"]))
    assert not uncovered, uncovered[:10]
    print(
        f"SELFTEST passive-diff ok: spells={len(table)} "
        f"talent_spells={len(talent_pos)} passives={len(inv)} fields={len(names)}"
    )
    print("SPELL-PASSIVE-DIFF-SELFTEST-PASS")
    return 0


def run_categorize() -> int:
    table = load_spell_table()
    talent_pos = load_talent_positions()
    inv = audited_passives()
    by_bucket: dict[str, int] = {}
    rows = []
    for item in inv:
        rec = table.get(item["spell_id"])
        if rec is None:
            rows.append({**item, "bucket": "missing-template", "auras": [], "talent": None})
            by_bucket["missing-template"] = by_bucket.get("missing-template", 0) + 1
            continue
        summary = spell_summary(item["spell_id"], rec)
        cat = categorize(summary)
        if not is_passive(summary):
            cat["bucket"] = "NOT-PASSIVE-BIT!"
        pos = talent_pos.get(item["spell_id"])
        rows.append({**item, **cat, "talent": pos})
        by_bucket[cat["bucket"]] = by_bucket.get(cat["bucket"], 0) + 1
    print(f"passives={len(inv)} buckets={json.dumps(by_bucket, sort_keys=True)}")
    for r in rows:
        t = r["talent"]
        tstr = f"T{t['talent_id']}r{t['rank']}" if t else "non-talent"
        print(f"{r['class']:8} {r['spell_id']:6} {r['bucket']:14} {tstr:10} auras={r['auras']} {r['name']}")
    non_talent = [r for r in rows if r["talent"] is None]
    print(f"non-talent passives: {len(non_talent)}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--categorize", action="store_true")
    parser.add_argument("--class", dest="class_name", default=None)
    parser.add_argument("--only", type=int, action="append", default=None)
    args = parser.parse_args()
    if args.self_test:
        return run_self_test()
    if args.categorize:
        return run_categorize()
    if args.class_name:
        from spell_passive_diff_wire import run_class_diffs  # noqa: PLC0415

        return run_class_diffs(args.class_name, args.only)
    parser.print_usage(sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
