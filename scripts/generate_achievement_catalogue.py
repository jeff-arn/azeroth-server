#!/usr/bin/env python3
"""Generate the server-side achievement catalogue from the pinned client Data.lua.

Reads the Open Vanilla UI suite's ``Achievements/Data.lua`` (pinned at the
commit in the file header) and emits a checked-in Rust table containing only
the fields the server evaluator needs: ``id, p (points), k (kind), kv, ga/gh
(goals), f (faction), cl (classes), rf (realm-first), cr (criteria)``.
Display strings (names, descriptions, icons, categories, progress labels)
stay client-side; the server never sends them.

Regenerate (never hand-edit the output)::

    python3 scripts/generate_achievement_catalogue.py \
        --input /tmp/vanilla-remastered-ui/Data/Interface/AddOns/Achievements/Data.lua \
        --output vmangos-rs/crates/mangos-protocol/src/wnl_ac_data.rs

The output header pins the source commit. Catalogue drift (ids the server
does not know, ids the client does not know) degrades silently handler-side
by design (DESIGN.md section 7.5).
"""

import argparse
import re
import sys

CLASS_IDS = {
    "WARRIOR": 1,
    "PALADIN": 2,
    "HUNTER": 3,
    "ROGUE": 4,
    "PRIEST": 5,
    "SHAMAN": 7,
    "MAGE": 8,
    "WARLOCK": 9,
    "DRUID": 11,
}

KINDS = [
    "level",
    "money",
    "skill",
    "skills_at",
    "bags",
    "pets",
    "quests",
    "zone_quests",
    "quest",
    "explore",
    "kill",
    "reputation",
    "exalted",
    "honor_kills",
    "bg_wins",
    "pvp_rank",
    "item",
    "meta",
]

# Kinds the S7 evaluator implements from server-derivable state. Everything
# else parses (so the table is complete) but never progresses: waived kinds
# simply never earn, never fake progress (DESIGN.md 7.5).
IMPLEMENTED = {
    "level",
    "money",
    "skill",
    "skills_at",
    "bags",
    "quests",
    "zone_quests",
    "explore",
    "reputation",
    "exalted",
    "honor_kills",
    "pvp_rank",
}


def split_rows(text):
    """Split top-level ``{ ... }`` rows of the ``list = { ... }`` table."""
    start = text.find("list = {")
    if start < 0:
        raise ValueError("no 'list = {' table found")
    rows = []
    i = text.find("{", start) + 1
    depth = 0
    begin = None
    while i < len(text):
        ch = text[i]
        if ch == "{":
            if depth == 0:
                begin = i
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0 and begin is not None:
                rows.append(text[begin : i + 1])
                begin = None
            elif depth < 0:
                break
        i += 1
    return rows


def parse_row(row):
    entry = {}
    m = re.search(r"id\s*=\s*(\d+)", row)
    entry["id"] = int(m.group(1))
    m = re.search(r"\bp\s*=\s*(\d+)", row)
    entry["points"] = int(m.group(1)) if m else 0
    m = re.search(r'k\s*=\s*"([a-z_]+)"', row)
    entry["kind"] = m.group(1) if m else None
    m = re.search(r"kv\s*=\s*(\d+)", row)
    entry["kv"] = int(m.group(1)) if m else None
    m = re.search(r"ga\s*=\s*(\d+)", row)
    entry["ga"] = int(m.group(1)) if m else None
    m = re.search(r"gh\s*=\s*(\d+)", row)
    entry["gh"] = int(m.group(1)) if m else None
    m = re.search(r'f\s*=\s*"([A-Za-z]+)"', row)
    entry["faction"] = m.group(1) if m else None
    m = re.search(r"cl\s*=\s*\{([^}]*)\}", row)
    classes = []
    if m:
        for name in re.findall(r"([A-Z]+)\s*=\s*true", m.group(1)):
            if name not in CLASS_IDS:
                raise ValueError("unknown class %r in row %d" % (name, entry["id"]))
            classes.append(CLASS_IDS[name])
    entry["classes"] = sorted(classes)
    entry["rf"] = "rf = true" in row
    criteria = []
    for cm in re.finditer(
        r"\{\s*id\s*=\s*(\d+)\s*,\s*label\s*=\s*\"[^\"]*\"\s*(?:,\s*meta\s*=\s*(\d+))?\s*\}",
        row,
    ):
        criteria.append((int(cm.group(1)), int(cm.group(2)) if cm.group(2) else 0))
    entry["criteria"] = criteria
    if entry["kind"] is not None and entry["kind"] not in KINDS:
        raise ValueError("unknown kind %r in row %d" % (entry["kind"], entry["id"]))
    return entry


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--input", required=True)
    ap.add_argument("--output", required=True)
    ap.add_argument("--pin", default="6fd5057")
    args = ap.parse_args()

    with open(args.input, encoding="utf-8") as fh:
        text = fh.read()
    rows = split_rows(text)
    entries = [parse_row(r) for r in rows]
    ids = [e["id"] for e in entries]
    if len(ids) != len(set(ids)):
        raise ValueError("duplicate achievement ids")
    entries.sort(key=lambda e: e["id"])

    # Inventory for the slice report: kinds covered, waived, odd rows.
    from collections import Counter

    kind_count = Counter(e["kind"] or ("meta_steps" if e["criteria"] else "none") for e in entries)
    print("rows: %d" % len(entries))
    for kind, count in sorted(kind_count.items()):
        impl = (
            "implement" if kind in IMPLEMENTED else ("rf/meta" if kind in ("none", "meta_steps", "meta") else "WAIVE")
        )
        print("  k=%-12s n=%-4d %s" % (kind, count, impl))
    rf = [e for e in entries if e["rf"]]
    print("realm-first rows: %d" % len(rf))
    odd = [e for e in entries if e["kind"] is None and not e["criteria"]]
    if odd:
        print("KINDLESS rows without criteria (need triage): %s" % [e["id"] for e in odd])
    waived_ids = [e["id"] for e in entries if e["kind"] not in IMPLEMENTED and e["kind"] != "meta"]
    print("waived ids: %d rows" % len(waived_ids))

    # Rust variant names: mirror the catalogue kinds 1:1.
    variant = {
        "level": "Level",
        "money": "Money",
        "skill": "Skill",
        "skills_at": "SkillsAt",
        "bags": "Bags",
        "pets": "Pets",
        "quests": "Quests",
        "zone_quests": "ZoneQuests",
        "quest": "Quest",
        "explore": "Explore",
        "kill": "Kill",
        "reputation": "Reputation",
        "exalted": "Exalted",
        "honor_kills": "HonorKills",
        "bg_wins": "BgWins",
        "pvp_rank": "PvpRank",
        "item": "Item",
        "meta": "Meta",
    }

    def kind_of(e):
        if e["kind"] is None:
            if not e["criteria"]:
                raise ValueError("kindless row %d without criteria" % e["id"])
            return "CountedMeta"
        return variant[e["kind"]]

    out = []
    out.append("//! Achievement catalogue generated from the pinned client `Data.lua`.")
    out.append("//! DO NOT EDIT: regenerate with `scripts/generate_achievement_catalogue.py`.")
    out.append("//!")
    out.append("//! Source: `orionopenwow/vanilla-remastered-ui` release 1.47.0 at")
    out.append("//! `%s` (`Data/Interface/AddOns/Achievements/Data.lua`)." % args.pin)
    out.append("//! Only the server-needed fields are kept")
    out.append("//! (`id`, `p`, `k`, `kv`, `ga`/`gh`, `f`, `cl`, `rf`, `cr`);")
    out.append("//! display strings stay client-side (DESIGN.md 7.5).")
    out.append("")
    out.append("use super::wnl::AcDef;")
    out.append("use super::wnl::AcKind;")
    out.append("")
    crit_blocks = []
    row_lines = []
    for e in entries:
        if e["criteria"]:
            cname = "AC_CR_%d" % e["id"]
            # rustfmt keeps short arrays on one line and expands
            # long ones one-pair-per-line: mirror that so
            # regenerating never re-dirties the tree.
            flat = "const %s: &[(u32, u32)] = &[%s];" % (
                cname,
                ", ".join("(%d, %d)" % c for c in e["criteria"]),
            )
            if len(flat) <= 100:
                crit_blocks.append(flat)
            else:
                pairs = ",\n".join("    (%d, %d)" % c for c in e["criteria"])
                crit_blocks.append("const %s: &[(u32, u32)] = &[\n%s,\n];" % (cname, pairs))
            crit_ref = cname
        else:
            crit_ref = "&[]"
        kv = str(e["kv"]) if e["kv"] is not None else "None"
        kv = ("Some(%s)" % kv) if e["kv"] is not None else "None"
        ga = ("Some(%d)" % e["ga"]) if e["ga"] is not None else "None"
        gh = ("Some(%d)" % e["gh"]) if e["gh"] is not None else "None"
        faction = {"Alliance": 1, "Horde": 2}.get(e["faction"], 0)
        mask = 0
        for c in e["classes"]:
            mask |= 1 << c
        # Struct rows always exceed the width: emit rustfmt's
        # expanded style directly.
        row_lines.append(
            "    AcDef {\n"
            "        id: %d,\n"
            "        points: %d,\n"
            "        kind: AcKind::%s,\n"
            "        kv: %s,\n"
            "        ga: %s,\n"
            "        gh: %s,\n"
            "        faction: %d,\n"
            "        classes: %#x,\n"
            "        rf: %s,\n"
            "        criteria: %s,\n"
            "    },"
            % (e["id"], e["points"], kind_of(e), kv, ga, gh, faction, mask, "true" if e["rf"] else "false", crit_ref)
        )
    out.extend(crit_blocks)
    out.append("")
    out.append("/// The full pinned catalogue, sorted by id (%d rows)." % len(entries))
    out.append("pub const AC_CATALOGUE: &[AcDef] = &[")
    out.extend(row_lines)
    out.append("];")
    out.append("")
    with open(args.output, "w", encoding="utf-8") as fh:
        fh.write("\n".join(out))

    print("wrote %s (%d rows)" % (args.output, len(entries)))


if __name__ == "__main__":
    sys.exit(main())
