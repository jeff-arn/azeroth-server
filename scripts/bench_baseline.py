#!/usr/bin/env python3
"""Bench-trio baseline snapshot / restore / verify (slice 4, JEF-84).

Snapshots every character-owned row for the bench trio
(Brannock 43, Selvara 39, Morwyn 45) in a bench DB, restores the exact
baseline afterward, and verifies zero diff. This is how the slice proves
"bench DBs fully clean afterward": chances/positions/corpse/online/
queststatus/inventory restored, no arranged spells/gear/pet rows left.

Usage:
  python3 scripts/bench_baseline.py snapshot --bench-db characters_bench --out /tmp/slice4-baseline.json
  python3 scripts/bench_baseline.py verify --bench-db characters_bench --snapshot /tmp/slice4-baseline.json
  python3 scripts/bench_baseline.py restore --bench-db characters_bench --snapshot /tmp/slice4-baseline.json

Read-only except `restore`. Never touches the fixture `characters` DB.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "vmangos-rs" / "scripts" / "client_rig"))

TRIO = (39, 43, 45)

# Table -> owner column. Rows are snapshotted for TRIO owners only.
TABLES: dict[str, str] = {
    "characters": "guid",
    "character_spell": "guid",
    "character_skills": "guid",
    "character_inventory": "guid",
    "character_queststatus": "guid",
    "character_action": "guid",
    "character_homebind": "guid",
    "character_stats": "guid",
    "character_aura": "guid",
    "playerbot": "char_guid",
    "corpse": "player_guid",
    "item_instance": "owner_guid",
    "character_pet": "owner_guid",
}


def sql(info: str, db: str, stmt: str) -> str:
    import server  # noqa: E402  (needs sys.path above)

    return server.sql(info, db, stmt)


def db_info(bench_db: str, template: Path) -> str:
    text = template.read_text()
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("CharacterDatabase.Info"):
            value = stripped.split("=", 1)[1].strip().strip('"')
            host, port, user, password, _db = value.split(";")
            return f"{host};{port};{user};{password};x"
    raise RuntimeError(f"template {template} has no CharacterDatabase.Info")


def columns(info: str, db: str, table: str) -> list[str]:
    out = sql(info, db, f"SHOW COLUMNS FROM `{table}`")
    return [line.split("\t")[0] for line in out.splitlines() if line.strip()]


def snapshot_db(bench_db: str, template: Path) -> dict:
    info = db_info(bench_db, template)
    snap: dict = {"db": bench_db, "tables": {}}
    owners = ",".join(str(g) for g in TRIO)
    for table, owner_col in TABLES.items():
        cols = columns(info, bench_db, table)
        if owner_col not in cols:
            snap["tables"][table] = {"skipped": f"no {owner_col}"}
            continue
        col_list = ", ".join(f"`{c}`" for c in cols)
        out = sql(
            info,
            bench_db,
            f"SELECT {col_list} FROM `{table}` WHERE `{owner_col}` IN ({owners})",
        )
        rows = [line.split("\t") for line in out.splitlines() if line.strip()]
        snap["tables"][table] = {"columns": cols, "rows": rows}
    return snap


def current_rows(info: str, db: str, table: str, cols: list[str]) -> list[list[str]]:
    from server import sql as run_sql  # noqa: E402

    owner_col = TABLES[table]
    owners = ",".join(str(g) for g in TRIO)
    col_list = ", ".join(f"`{c}`" for c in cols)
    out = run_sql(info, db, f"SELECT {col_list} FROM `{table}` WHERE `{owner_col}` IN ({owners})")
    return [line.split("\t") for line in out.splitlines() if line.strip()]


def verify_db(bench_db: str, snap: dict, info: str) -> list[str]:
    diffs: list[str] = []
    for table, data in snap["tables"].items():
        if "skipped" in data:
            continue
        cols = data["columns"]
        want = sorted(tuple(r) for r in data["rows"])
        got = sorted(tuple(r) for r in current_rows(info, bench_db, table, cols))
        if want != got:
            only_want = sorted(set(want) - set(got))[:5]
            only_got = sorted(set(got) - set(want))[:5]
            diffs.append(
                f"{table}: baseline {len(want)} rows, now {len(got)} rows (missing={only_want}, extra={only_got})"
            )
    return diffs


def quote(value: str | None) -> str:
    if value is None or value == "NULL":
        return "NULL"
    escaped = value.replace("\\", "\\\\").replace("'", "\\'")
    return f"'{escaped}'"


def restore_db(bench_db: str, snap: dict, info: str) -> None:
    owners = ",".join(str(g) for g in TRIO)
    for table, data in snap["tables"].items():
        if "skipped" in data:
            continue
        cols = data["columns"]
        owner_col = TABLES[table]
        sql(info, bench_db, f"DELETE FROM `{table}` WHERE `{owner_col}` IN ({owners})")
        if not data["rows"]:
            continue
        col_list = ", ".join(f"`{c}`" for c in cols)
        chunks: list[str] = []
        for row in data["rows"]:
            chunks.append(f"({', '.join(quote(v) for v in row)})")
        sql(info, bench_db, f"INSERT INTO `{table}` ({col_list}) VALUES {', '.join(chunks)}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("command", choices=("snapshot", "verify", "restore"))
    parser.add_argument("--bench-db", default="characters_bench")
    parser.add_argument("--snapshot", default="", help="baseline JSON path")
    parser.add_argument("--out", default="", help="snapshot output path")
    parser.add_argument(
        "--template",
        type=Path,
        default=Path.home() / "azeroth-dev-fixtures" / "boot-test" / "release-test.conf",
        help="bench mangosd.conf template carrying the DB credentials",
    )
    args = parser.parse_args(argv)

    if args.command == "snapshot":
        snap = snapshot_db(args.bench_db, args.template)
        path = args.out or f"/tmp/bench-baseline-{args.bench_db}.json"
        Path(path).write_text(json.dumps(snap, indent=1))
        total = sum(len(t.get("rows", [])) for t in snap["tables"].values())
        print(f"[baseline] snapshot {total} rows -> {path}")
        return 0
    if not args.snapshot:
        print("need --snapshot for verify/restore")
        return 2
    snap = json.loads(Path(args.snapshot).read_text())
    snap_info = db_info(args.bench_db, args.template)
    if args.command == "verify":
        diffs = verify_db(args.bench_db, snap, snap_info)
        if not diffs:
            print("[baseline] VERIFY-CLEAN: bench DB matches baseline")
            return 0
        print("[baseline] VERIFY-DIRTY:")
        for diff in diffs:
            print(f"  {diff}")
        return 1
    restore_db(args.bench_db, snap, snap_info)
    diffs = verify_db(args.bench_db, snap, snap_info)
    if diffs:
        print("[baseline] RESTORE-FAILED:")
        for diff in diffs:
            print(f"  {diff}")
        return 1
    print("[baseline] RESTORE-CLEAN: bench DB matches baseline")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
