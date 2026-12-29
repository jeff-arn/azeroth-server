# Azeroth Server

World of Warcraft 1.12.1 private server with a custom bot stack and a Flask web dashboard. The game server is the Rust port in `vmangos-rs/` — it is deployed on the droplet today. The original C++ server in `vmangos/` is **deprecated globally**: it stays in the tree as a read-only semantic oracle for the port, not as a place to land changes.

This file is the canonical agent entry point (harness-agnostic). Domain rules live in `.agents/rules/`.

## Stack

- Game server: Rust (edition 2024, toolchain pinned in `vmangos-rs/rust-toolchain.toml`), 19-crate workspace in `vmangos-rs/crates/`. Two binaries: `mangosd` (world, port 8085) and `realmd` (auth, port 3724, from `mangos-auth`). MySQL with four databases: `realmd`, `mangos`, `characters`, `logs`.
- Legacy server: C++14 VMaNGOS fork in `vmangos/` — deprecated, fully owned (no upstream relationship). Read it to learn intended behavior; do not change it.
- Dashboard: Python 3.10+, Flask, `mysql-connector-python`, systemd-managed (`dashboard/`)
- Style gates: `rustfmt` + `clippy -D warnings` for Rust, ruff for Python (`ruff.toml`), clang-format only if legacy C++ is ever touched (`vmangos/.clang-format`)
- Scripts: bash for ops (`scripts/backup-db.sh`, `scripts/release.sh`, `scripts/maintenance.sh`), Python for data gen (`scripts/generate_talent_builds.py`, `scripts/generate_achievement_catalogue.py`)

## Project phase

**Current phase**: `development`

The Rust server is deployed on the droplet, but the project is still in development — there are no backwards-compatibility locks:

- Breaking changes are allowed. Dashboard JSON shapes, DB schemas, and save formats may change; update the consumers, tests, and `docs/ARCHITECTURE.md` tables in the same change.
- Databases are reset rather than migrated. Prefer editing the base schema (`vmangos/sql/*.sql`) and rebuilding over writing defensive migration chains. If you do add a migration file, bump the `mangos-db` census in the same diff — the server refuses to boot on a census mismatch (see `.agents/rules/database.md`).
- Bot behaviors may be rewritten or replaced; keep the scored-behavior architecture (see `.agents/rules/bots.md`), but nothing binds you to preserving an individual behavior for a "live population."

What does **not** relax in development phase: secret hygiene, and the 1.12.1 client wire freeze — packet shapes are baked into the client binary and cannot change regardless of phase.

## Machines

- **nautilus** (Mac mini) — server-side development; this repo lives here. It also hosts the automated real-client smoke rig (Colima `wowvm` profile; see `vmangos-rs/scripts/client_rig/README.md`).
- **atlas** (Linux desktop) — has the WoW 1.12.1 client on a normal desktop/GPU session; use it for in-game judgment smokes the nautilus rig cannot answer.
- **droplet** (`jeffs-awesome-droplet`) — deployed Rust server + Python services under systemd.

## Tracking and coordination

- Work is tracked in **Linear** (`JEF-` issues, `P-JEF-` projects), not GitHub issues. Commits stay tracker-agnostic — no Linear IDs in messages (see `.agents/rules/commits.md`); the parent links the work when updating the tracker.
- Child/sub agents never commit, push, amend, or write to Linear. They report diffs; the coordinating parent reviews, batches commits, and updates the tracker. One scoped exception: the parent's standing project-manager lane writes plain-language tracker summaries and non-terminal status mirrors under parent-assigned scope; verdicts (Done flips, new issues) stay with the parent.
- One writer per working tree at a time. Parallel agents on one checkout corrupt it — serialize writers, parallelize only read-only work or use separate worktrees.

## Hard requirements

- **Secret hygiene**. Never commit `.env`, `mangosd.conf`, or `realmd.conf`. The `.example` templates are committed; the live files are gitignored. The pre-commit hook scans staged changes via `gitleaks` and hard-fails if gitleaks is not installed — secret scanning is not optional. See `.agents/rules/security.md`.
- **Conventional commits**. The `commit-msg` hook enforces `<type>[(<scope>)][!]: <subject>`. Project scopes: `rust`, `vmangos`, `dashboard`, `scripts`, `db`, `bots`, `docs`. See `.agents/rules/commits.md`.
- **Sources for WoW mechanics**. Patch notes, wowhead-classic, vanilla wiki, Wayback Machine, BlueTracker. Never private-server forums. See `.agents/rules/wow-domain.md`.
- **Silent clients stay vanilla**. Custom features (the WNL addon hook: achievements, dual-spec, etc.) must be invisible to a stock 1.12.1 client. See `.agents/rules/wow-domain.md` and `docs/open-vanilla-hook/DESIGN.md`.

## Rules files

Read these for their respective domains:

- `.agents/rules/rust.md` — Rust workspace, crate discipline, gates, the C++ oracle
- `.agents/rules/bots.md` — Bot AI scored-behavior architecture and the gotchas that bite
- `.agents/rules/wow-domain.md` — Vanilla 1.12.1 mechanics, GUIDs, opcodes, talent system, sources of truth
- `.agents/rules/database.md` — MySQL schema layout, census gate, dev-phase reset workflow
- `.agents/rules/python.md` — Python service (Flask dashboard), ruff, venv conventions
- `.agents/rules/testing.md` — The real gates: ci.sh, pytest, scripted harnesses, in-game smoke
- `.agents/rules/security.md` — Secrets, dependency hygiene, auth handling
- `.agents/rules/commits.md` — Conventional Commits with this project's scopes
- `.agents/rules/cpp.md` — Legacy C++ tree: deprecated; read-only oracle conventions

## Architecture reference

Deep dive into the bot stack, formation system, social/services architecture, dashboard endpoints, and design lessons: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). It was written against the C++ implementation; the Rust port mirrors those semantics, so it reads as the behavior spec — but file paths in it are C++ paths unless marked Rust. When this file and the architecture reference disagree, this file wins for *rules*; code wins over both for *facts*.

## Git hooks

Two hooks live in `.githooks/`, wired up with one command per clone:

```bash
git config core.hooksPath .githooks
```

- **`pre-commit`** — always scans staged changes for secrets via `gitleaks` (hard-fails if missing), then runs the gates for whichever stacks the staged paths affect: Rust `cargo fmt --check` + `clippy -D warnings` + `cargo test --locked --workspace`; Python Ruff lint/format check on staged files + `pytest -q -m "not integration"`; legacy C++ pinned `clang-format --dry-run -Werror`. Formatters run in check mode — the hook never rewrites files or the index. Relevant missing/wrong-version tools hard-fail instead of skipping. It also refuses gate-relevant partially staged files, because checks/tests run against the working tree.
- **`commit-msg`** — validates the subject line against Conventional Commits 1.0 with this project's scopes. Pure bash, no commitlint dependency.

Python test discovery for the hook checks `$PRE_COMMIT_PYTHON`, an active virtualenv, `.venv/`, `dashboard/venv/`, then `python3`; set `PRE_COMMIT_PYTHON=/path/to/python` in worktrees without a local venv. `PRE_COMMIT_RUFF` and `PRE_COMMIT_CLANG_FORMAT` override those tools.

If `gitleaks` is not on PATH, install it:
- macOS/Linux: `brew install gitleaks` or download a release binary from https://github.com/gitleaks/gitleaks/releases
- Windows: `winget install Gitleaks.Gitleaks`

## Common commands

```bash
# --- Rust game server (same script runs in GitHub Actions) ---
vmangos-rs/ci.sh                 # fmt --check, clippy -D warnings, build, test
cargo build --release --manifest-path vmangos-rs/Cargo.toml

# --- Python services ---
pytest -q -m "not integration"   # unit suites (dashboard, scripts)
ruff check . && ruff format --check .

# --- systemd on the droplet ---
sudo systemctl status azeroth-realmd azeroth-mangosd azeroth-dashboard
sudo systemctl restart azeroth-dashboard

# --- Database (password from .env) ---
mysql -u mangos -p characters
scripts/backup-db.sh             # manual backup; cron runs nightly

# --- Legacy C++ (oracle only; do not land changes here) ---
cd vmangos/build && cmake .. -DCMAKE_BUILD_TYPE=Release && make -j$(nproc)

# --- Release ---
scripts/release.sh               # auto-detect bump from commits since last tag
scripts/release.sh --dry-run     # preview

# --- Logs ---
tail -f vmangos/run/bin/Server.log        # LogFile.Basic default name
journalctl -u azeroth-dashboard -f
```

Pinned tool versions in CI (`.github/workflows/ci.yml`): Rust from `vmangos-rs/rust-toolchain.toml`, Python 3.10, ruff 0.17.6, and clang-format 18.1.8 for the manual legacy-C++ job. Local tools that drift from these pins will disagree with CI — match the pins.

## Definition of done

A change is done when:

- Rust changes: `vmangos-rs/ci.sh` passes (fmt, clippy `-D warnings`, build, tests)
- Lean verification changes (`lean/`, `agent-docs/spec-mapping.md`, oracle-linked Rust tests): `lean/ci.sh` passes all four legs (sorry-grep, axiom audit, XP oracle DRT, cooldown trace DRT)
- Python changes: `ruff check`, `ruff format --check`, and `pytest -q -m "not integration"` pass
- Schema changes: base SQL (or migration file) and the `mangos-db` census agree; DB rebuilt/reset where needed
- Dashboard API changes: `docs/ARCHITECTURE.md` endpoint table and `dashboard/tests/test_api_shapes.py` updated in the same change
- For bot behavior, spell, or movement changes: the nautilus real-client rig baseline passed (`vmangos-rs/scripts/client_rig/scenario_golden.py`), plus an atlas in-game smoke test when the change needs desktop/GPU judgment (e.g. a Deadmines clear with the affected role), and the result is noted on the Linear issue — screenshots or log excerpts count as evidence
- Commit subject matches Conventional Commits with a project scope
- Secrets review: nothing in the diff looks like a real credential, token, or password

## What lives in this repo vs elsewhere

In this repo:
- Rust game server (`vmangos-rs/`) — the server
- Deprecated C++ game server (`vmangos/`) — semantic oracle
- Flask dashboard (`dashboard/`)
- Ops scripts (`scripts/`), Rust test/oracle harnesses (`vmangos-rs/scripts/`)
- DB schemas (`vmangos/sql/`)
- Architecture reference and feature designs (`docs/`)

Not in this repo:
- World DB content dumps (too large; pulled separately into `vmangos-database/`, gitignored)
- Extracted client data (maps, mmaps, vmaps, dbc — gitignored)
- Player-facing addons / UI mods (their own repos; the dashboard hosts release zips, listed at `/addons`)
- systemd unit files (live on the droplet only)
- Compiled binaries (gitignored)

Note: `docs/*` is gitignored with an explicit allowlist in `.gitignore`. A new doc or doc directory will silently not track until you add it to the allowlist.
