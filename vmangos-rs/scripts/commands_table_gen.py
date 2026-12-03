#!/usr/bin/env python3
"""Generate the Rust GM-command table for mangosd.

Source of truth: the `getCommandTable` static tables in
vmangos/src/game/Chat/Chat.cpp at their production-commit shape
(`ChatCommand` rows: name, `SEC_*` level, console flag, handler,
help text, child table), with the `SEC_*` numeric values from the
`AccountTypes` enum in vmangos/src/shared/Common.h.

Method: parse every `static ChatCommand <name>[]` table inside
`getCommandTable`, map each row to `CommandDef` (`has_handler` is
true iff the handler is not `nullptr`; the `{nullptr, ...}`
terminator rows are skipped), and emit the tables in depth-first
post-order from the root `commandTable` (a child table is emitted
before the table that references it). Tables with a single row use
the inline `&[CommandDef { ... }]` form.

This script asserts its census (83 tables, closed `SEC_*`
vocabulary, every child reference resolves, every table reachable
from the root) so drift in the C++ source fails loudly instead of
silently shifting the table.

Output: vmangos-rs/crates/mangosd/src/commands_table.rs
(checked-in generated data; regenerate, never hand-edit).
Run from the repository root, then `cargo fmt -p mangosd`.
"""

import re

SOURCE = "vmangos/src/game/Chat/Chat.cpp"
LEVELS = "vmangos/src/shared/Common.h"
OUT = "vmangos-rs/crates/mangosd/src/commands_table.rs"

EXPECTED_TABLES = 83  # 82 sub-tables + the root `commandTable`

HEADER = """\
// Generated from `vmangos/src/game/Chat/Chat.cpp`
// `getCommandTable` static tables by
// the Slice C extractor; regenerate
// rather than hand-editing.

use super::CommandDef;
"""

FOOTER = """\
/// The root command table (`commandTable`).
pub static ROOT_COMMAND_TABLE: &[CommandDef] = COMMAND_TABLE;
"""

ROW_RE = re.compile(
    r'\{\s*"((?:[^"\\]|\\.)*)"\s*,\s*'
    r"(SEC_\w+)\s*,\s*"
    r"(true|false)\s*,\s*"
    r"(nullptr|&ChatHandler::\w+)\s*,\s*"
    r'"((?:[^"\\]|\\.)*)"\s*,\s*'
    r"(nullptr|\w+)\s*\}"
)


def parse_levels(text):
    m = re.search(r"enum AccountTypes\s*\{(.*?)\};", text, re.S)
    assert m, "AccountTypes enum not found"
    levels = {}
    for chunk in m.group(1).split(","):
        chunk = chunk.split("//")[0].strip()
        if not chunk or "=" not in chunk:
            continue
        name, _, num = chunk.partition("=")
        levels[name.strip()] = int(num.strip(), 0)
    return levels


def rust_name(cpp_name):
    base = cpp_name
    assert base.lower().endswith("commandtable"), cpp_name
    base = base[: -len("CommandTable")]
    return re.sub(r"(?<!^)(?=[A-Z])", "_", base).upper() + "_COMMAND_TABLE"


def rust_str(text):
    assert '"' not in text and "\\" not in text, f"unescaped literal: {text!r}"
    return text


def parse_tables(text):
    start = text.index("ChatCommand* ChatHandler::getCommandTable()")
    end = text.index("return commandTable;", start)
    fn = text[start:end]
    tables = {}
    order = []
    for m in re.finditer(r"static ChatCommand (\w+)\[\] = \{(.*?)\};", fn, re.S):
        name, body = m.groups()
        assert name not in tables, f"duplicate table {name}"
        tables[name] = ROW_RE.findall(body)
        order.append(name)
    return tables, order


def main():
    levels = parse_levels(open(LEVELS, encoding="utf-8").read())
    tables, _order = parse_tables(open(SOURCE, encoding="utf-8").read())

    assert len(tables) == EXPECTED_TABLES, f"tables: {len(tables)}"
    assert "commandTable" in tables, "root commandTable missing"

    rows = {}
    for name, entries in tables.items():
        parsed = []
        for cname, sec, console, handler, helptext, child in entries:
            assert sec in levels, f"unknown level {sec} in {name}"
            assert child == "nullptr" or child in tables, f"unresolved child {child} in {name}"
            parsed.append(
                {
                    "name": cname,
                    "security": levels[sec],
                    "console": console,
                    "handler": handler != "nullptr",
                    "help": helptext,
                    "child": child,
                }
            )
        rows[name] = parsed

    emitted = []
    seen = set()

    def visit(name):
        if name in seen:
            return
        seen.add(name)
        for row in rows[name]:
            if row["child"] != "nullptr":
                visit(row["child"])
        emitted.append(name)

    visit("commandTable")
    assert len(emitted) == len(tables), f"unreachable tables: {sorted(set(tables) - seen)}"

    total = sum(len(rows[n]) for n in emitted)
    print(f"tables={len(emitted)} rows={total}")

    out = [HEADER]
    for i, name in enumerate(emitted):
        entries = rows[name]
        if name == "commandTable":
            rust = "COMMAND_TABLE"
        else:
            rust = rust_name(name)
        if len(entries) == 1:
            out.append(f"pub static {rust}: &[CommandDef] = &[CommandDef {{")
        else:
            out.append(f"pub static {rust}: &[CommandDef] = &[")
        for row in entries:
            child = rust_name(row["child"]) if row["child"] != "nullptr" else "&[]"
            if row["child"] == "commandTable":
                child = "COMMAND_TABLE"
            if len(entries) == 1:
                out.append(f'    name: "{rust_str(row["name"])}",')
                out.append(f"    security: {row['security']},")
                out.append(f"    allow_console: {row['console']},")
                out.append(f"    has_handler: {str(row['handler']).lower()},")
                out.append(f'    help: "{rust_str(row["help"])}",')
                out.append(f"    children: {child},")
            else:
                out.append("    CommandDef {")
                out.append(f'        name: "{rust_str(row["name"])}",')
                out.append(f"        security: {row['security']},")
                out.append(f"        allow_console: {row['console']},")
                out.append(f"        has_handler: {str(row['handler']).lower()},")
                out.append(f'        help: "{rust_str(row["help"])}",')
                out.append(f"        children: {child},")
                out.append("    },")
        out.append("}];" if len(entries) == 1 else "];")
        if i + 1 < len(emitted):
            out.append("")

    root_body = "\n".join(out)
    with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(root_body + "\n\n" + FOOTER)


if __name__ == "__main__":
    main()
