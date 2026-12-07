# vmangos-rs

Rust implementation of the Azeroth game server — the production `mangosd` (world) and `realmd` (auth) binaries. The C++ tree it replaced (`../vmangos/`) is deprecated and kept as the semantic oracle. Working rules: [`../AGENTS.md`](../AGENTS.md) and [`../.agents/rules/rust.md`](../.agents/rules/rust.md). Originally built phase by phase against [`../docs/RUST_MIGRATION_ARCHITECTURE.md`](../docs/RUST_MIGRATION_ARCHITECTURE.md) (now historical).

## Crates

| Crate | Role |
|---|---|
| `mangosd` | World server binary: Tokio runtime, world actor, session/socket handling, bot hosting |
| `mangos-auth` | Auth server binary (`realmd`): SRP6 logon, realm list, patch transfer |
| `mangos-assets` | LE-explicit parsers for extracted client data (maps/vmaps); terrain & collision queries |
| `mangos-bots` | Bot AI: scored behaviors, formation/breadcrumb, chat, director, AH bot, spell kit, talents |
| `mangos-build-info` | Git revision stamping for the binaries |
| `mangos-config` | Byte-compatible VMaNGOS `.conf` parser |
| `mangos-db` | MySQL access layer (actor, per-character serial lanes, migration census gate) |
| `mangos-dbc` | DBC (WDBC) parsing with produce/index store semantics |
| `mangos-detour` | Navmesh loading/path queries over vendored Detour (the workspace's one `unsafe` FFI exception) |
| `mangos-entities` | Entity value store and object-update block building |
| `mangos-guid` | `ObjectGuid` wire/DB identity types, byte-compatible with the C++ layout |
| `mangos-log` | File logging in the production line format |
| `mangos-map` | Map/grid/visibility simulation and update replication |
| `mangos-movement` | Movement splines + `SMSG_MONSTER_MOVE` builder, f32/byte-exact |
| `mangos-protocol` | 1.12.1 wire types (auth + world), SRP6, WNL hook framing |
| `mangos-scripts-engine` | DB script engine data (ScriptInfo, EventAI, conditions, texts) |
| `mangos-spells` | Spell data and deterministic spell math |
| `mangos-threat` | Per-creature threat tables |
| `mangos-world-data` | Read-only static world stores loaded at boot |

Create new crates only when the work needs one — no speculative scaffolding.

## Toolchain

- Edition 2024, `rust-version` floor 1.85 (workspace `Cargo.toml`).
- `rust-toolchain.toml` pins 1.98.1 for rustup/CI. A Homebrew-rustc dev machine must be kept in step manually.
- `unsafe_code` is forbidden workspace-wide except `mangos-detour`.

## Gates

```bash
./ci.sh   # fmt --check, clippy -D warnings, doc -D warnings, build, test
```

The root GitHub workflow runs this same script on pull requests, main pushes, and manual runs. Warnings are errors on every surface (build, check, test, clippy, doc): `[workspace.lints]` in `Cargo.toml` denies rustc, rustdoc, and Clippy warnings, `.cargo/config.toml` adds `-D warnings` via rustflags, and ci.sh / CI pass it explicitly. Escape hatch while iterating: `RUSTFLAGS="--cap-lints warn" cargo ...`.

## Live DB / fixture tests

Database- and asset-backed tests are `#[ignore]`d and env-gated (`TEST_MYSQL_URL*`, `MANGOS_DBC_DIR`, `MANGOS_MAPS_DIR`, `MANGOS_VMAPS_DIR`, `MANGOS_MMAPS_DIR`, `MANGOS_DATADIR`, oracle vars). `ci.sh` runs each group only when its variables are set and says so when skipping — a skipped group is unverified surface, not a pass. Oracle generators and scripted drivers live in `scripts/`.
