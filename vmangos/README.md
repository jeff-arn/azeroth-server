# vmangos (deprecated)

> **This C++ tree is deprecated.** The production game server is the Rust implementation in [`../vmangos-rs/`](../vmangos-rs/). This tree is kept frozen as the semantic oracle for the port: read it to learn intended behavior, implement changes in Rust. See [`../AGENTS.md`](../AGENTS.md) and [`../.agents/rules/cpp.md`](../.agents/rules/cpp.md).

This is a fully-owned fork of the VMaNGOS (Progressive Vanilla) codebase — Elysium / LightsHope lineage — with the Azeroth custom bot stack (`src/game/PlayerBots/`). It targets the WoW 1.12.1 client (build 5875) only, regardless of what upstream documentation in subdirectories says.

Still canonical here (the Rust server consumes them):

- `sql/` — base schemas (`characters.sql`, `logon.sql`, `logs.sql`), migrations, custom content
- `run/etc/*.conf.example` — config templates read by both servers

Build (oracle use only): `mkdir build && cd build && cmake .. -DCMAKE_BUILD_TYPE=Release && make -j$(nproc)`; unit tests via `-DBUILD_TESTS=ON` (`vmangos_tests` doctest binary). License: see [LICENSE](LICENSE).
