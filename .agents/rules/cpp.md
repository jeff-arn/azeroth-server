# C++ rules (legacy tree)

The C++ server in `vmangos/` is **deprecated globally**. The Rust workspace (`vmangos-rs/`) is the production server; new work lands there (see `.agents/rules/rust.md`). Keep this file because the C++ tree remains the semantic oracle: agents read it to learn intended behavior before implementing or verifying the Rust equivalent.

## Ground rules

- **Do not land features or fixes in `vmangos/` C++.** Acceptable touches: comment/documentation corrections that make the oracle easier to read, and build fixes needed to keep an oracle binary compilable for differential testing. Anything else belongs in Rust — if the C++ behavior is wrong, diverge in Rust and say so in the commit body.
- Commit scope for such touches is `vmangos` (see `.agents/rules/commits.md`).
- If you do touch it: `clang-format` (pinned 18.1.8 in the pre-commit hook and manual CI job, config `vmangos/.clang-format`) must pass locally, and the tree must still build (`cmake .. -DCMAKE_BUILD_TYPE=Release`, doctests via `-DBUILD_TESTS=ON`). The pre-commit hook is format-only for this deprecated tree and warns that build/CTest are manual; routine CI also skips it. Use the root workflow's manual `run_legacy_cpp` dispatch option for a hosted rebuild and test run.

## Reading the oracle

Conventions you'll encounter (C++14, MaNGOS style — match them when reading, don't modernize):

- Types and methods `PascalCase`; members `m_camelCase`; statics `s_`; constants `SCREAMING_SNAKE_CASE`
- Raw non-owning pointers everywhere (`Player*`, `Unit*`); lifetimes owned by World/Map/session containers. `ObjectGuid` values cross ticks, pointers don't.
- No exceptions across the world tick; `sLog.outX(...)` for logging; single-threaded game logic with async network/DB at the edges.
- Bot stack source of record: `vmangos/src/game/PlayerBots/` — the Rust `mangos-bots` crate mirrors it file-for-file in spirit (`BotBehaviors_Shared.cpp` ↔ `behaviors_shared.rs`, `BotFormation.cpp` ↔ `formation.rs`/`breadcrumb.rs`, `BotSpellKit` ↔ `spell_kit.rs`).

## Inventories come from code, not prose

When porting or verifying, take lists (opcodes, behaviors, routes, GUID pools) from the C++ source and data files directly. The prose in `docs/ARCHITECTURE.md` is the design narrative; its counts and tables have drifted before.
