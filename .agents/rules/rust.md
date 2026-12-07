# Rust rules

The Rust workspace in `vmangos-rs/` is the production game server (world `mangosd`, auth `realmd`). The C++ tree in `vmangos/` is deprecated and serves as the semantic oracle: when intended behavior is unclear, read the C++ — then implement in Rust. Never land changes in the C++ tree.

## Workspace

- 19 crates under `vmangos-rs/crates/`; see [vmangos-rs/README.md](../../vmangos-rs/README.md) for the crate map.
- Edition 2024; `rust-version` floor 1.85; `rust-toolchain.toml` pins the toolchain for CI/rustup. A Homebrew-rustc dev machine must be kept in step manually.
- `unsafe_code` is forbidden workspace-wide. The single named exception is `mangos-detour` (FFI over the vendored Detour navmesh). Do not add new `unsafe` elsewhere; if a design seems to need it, that is a design smell to raise, not a lint to allow.
- Create a new crate only when the work needs it. Do not scaffold speculative crates "for the map."

## Gates

`vmangos-rs/ci.sh` is the shared Rust gate. Developers run it locally, and the root GitHub workflow runs the same script on pull requests, main pushes, and manual runs. The pre-commit hook runs the environment-free core of that gate (`cargo fmt --check`, Clippy, `cargo doc`, and `cargo test --locked --workspace`) whenever staged paths can affect the Rust workspace:

```bash
vmangos-rs/ci.sh   # cargo fmt --check, clippy -D warnings, doc -D warnings, build, test
```

- Warnings are errors on every surface (build, check, test, clippy, doc), not only inside ci.sh: the `[workspace.lints]` tables in `vmangos-rs/Cargo.toml` deny rustc, rustdoc, and Clippy (`all` + `pedantic`) warnings, `vmangos-rs/.cargo/config.toml` adds `-D warnings` via rustflags, and ci.sh / the GitHub workflows pass `-D warnings` explicitly. Fix the lint; do not `#[allow(...)]` it away without a comment saying why the allowed code is correct. One-off local escape hatch while iterating: `RUSTFLAGS="--cap-lints warn" cargo ...`.
- Live-DB and production-fixture tests are `#[ignore]`d and env-gated (`TEST_MYSQL_URL*`, `MANGOS_DBC_DIR`, `MANGOS_MAPS_DIR`, …). ci.sh runs them only when the env vars are set. A change to DB or asset code that only passes the env-free suite is not fully verified — say so in the report.
- The bench gate (`scripts/reset-bench-gate.sh`) restores the shared fixture character the live AI/XP benches load. If those benches go red after unrelated DB writes, reset the fixture before assuming a code regression.

## Compatibility contracts

The phase is `development` (see `AGENTS.md`), so internal shapes may change freely. Two boundaries are still fixed:

1. **The 1.12.1 wire protocol.** Packet framing, opcode table, and payload layouts are baked into the client binary. `mangos-protocol` owns wire types; match the C++ handler/write sites byte-for-byte.
2. **Config compatibility.** Both binaries read the existing `mangosd.conf` / `realmd.conf` files via `mangos-config` (byte-compatible parser). New keys go in the `.conf.example` templates in the same commit.

DB schemas and save formats may change with a DB reset; keep `mangos-db`'s migration census in sync (see `.agents/rules/database.md`).

## The C++ oracle

- Port *semantics* from the C++ and the rules files; port *inventories* (opcode lists, spell tables, endpoint lists) from code and data, never from prose tables, which drift.
- Oracle generators and scripted socket drivers live in `vmangos-rs/scripts/` (`*_oracle_gen.py`, `scripted_driver.py`, wire probes). Reuse them for differential checks instead of inventing new harnesses.
- Where Rust and C++ observably disagree and no rule covers it, the C++ behavior is the default answer — flag deliberate divergences in the commit body.

## Style

- `rustfmt` is authoritative; `rustfmt.toml` at the workspace root.
- Match the surrounding crate's idioms before reaching for generic Rust advice. The codebase favors explicit, byte-exact code (LE-explicit parsers, positional rows) over clever abstraction — the wire and DB formats demand it.
- Errors at the world-tick boundary must not panic the server. Follow the error-handling pattern of the crate you are in; log via the existing facilities (`mangos-log` where applicable), not `println!`.
- GUIDs are values (`mangos-guid`), never raw integers passed across crate boundaries.

## Anti-patterns

- Editing `vmangos/` C++ to "fix the oracle first." The oracle is frozen; diverge in Rust if the C++ is wrong, and say so.
- Adding a workspace dependency for something the stdlib or an existing dependency already does. New dependencies are pinned in the workspace `Cargo.toml`.
- Hand-editing generated tables (talent builds, opcode tables, spell matrices). Regenerate with the scripts in `vmangos-rs/scripts/` or `scripts/`.
- Silencing clippy or ignoring a test to get ci.sh green.
