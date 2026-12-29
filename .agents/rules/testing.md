# Testing rules

This project has real gates. "Tested" means the gate for the layer you touched is green — plus an in-game smoke test when the change is client-visible gameplay. CI is `.github/workflows/ci.yml`; the sections below mirror it.

## Pre-commit gates

`.githooks/pre-commit` (wire with `git config core.hooksPath .githooks`) always runs the staged `gitleaks` scan, then trigger-based local gates: Rust-affecting staged paths run format, Clippy, and the full workspace unit tests; Python-affecting staged paths run Ruff on staged files and the pytest unit suite; legacy-C++ staged sources run only the pinned format check; Lean-affecting staged paths run the full `lean/ci.sh` gate. Formatters are check-only and never rewrite the index. The hook refuses gate-relevant partially staged files and hard-fails on missing/wrong-version tools for a triggered stack. It does not run DB/fixture-gated Rust suites, Python integration tests, legacy C++ builds/CTest, or in-game smoke — CI and the layer gates below still own those.

## Gates by layer

### Rust game server (`vmangos-rs/`)

```bash
vmangos-rs/ci.sh   # cargo fmt --check, clippy -D warnings, build, test
```

- GitHub Actions runs this same script, so the hosted and local Rust gates cannot drift. Still run it locally on nautilus before calling a Rust change done instead of using a pull request as the first compiler.
- Live-DB and production-fixture suites are `#[ignore]`d and env-gated (`TEST_MYSQL_URL*`, `MANGOS_*_DIR`, oracle fixtures). GitHub does not provide those fixtures, so its run explicitly skips them. Run the relevant ones locally when you touch DB, asset, spell, map, or save code; if the env isn't available, say which suites you did **not** run.
- Scripted oracle/driver harnesses live in `vmangos-rs/scripts/` (wire probes, `scripted_driver.py`, `*_oracle_gen.py`). Prefer extending those for protocol/behavior proofs over ad hoc manual checks.
- The DB migration census test in `mangos-db` fails if schema files and census disagree — see `.agents/rules/database.md`.

### Lean verification (`lean/`)

```bash
lean/ci.sh   # leg1 sorry-grep, leg2 axiom audit, leg3 XP oracle DRT, leg4 cooldown trace DRT
```

- GitHub runs this same script as the `lean` job in `.github/workflows/ci.yml` — no path filter, no manual-only mode — so every PR and main push proves the checked-in gate. The job pins Lean from `lean/lean-toolchain`, materializes Mathlib from `lean/lake-manifest.json` (never `lake update`, which would float transitive pins), fetches Reservoir oleans via `lake cache get`, and installs the Rust toolchain plus native build deps for legs 3-4.
- The pre-commit hook runs the same script when staged paths touch `lean/`, the oracle-linked Rust tests (`xp_lean_oracle`, `cooldown_trace`), or CI/hook config (`.github/workflows/`, `.githooks/`). (`agent-docs/spec-mapping.md` is gitignored agent working state and never staged.)
- Leg 1 greps project `.lean` for `sorry`/`admit`/`native_decide`/`axiom` via `find`, so files a later slice adds are covered with no list to update. Leg 2 fails closed on the axiom allowlist (`propext`, `Classical.choice`, `Quot.sound` only) and on residual-warning pins. Legs 3-4 run the Rust differential tests in required-oracle mode (`AZEROTH_ORACLE_REQUIRED=1`).

### Python services & scripts

```bash
ruff check . && ruff format --check .     # pinned ruff 0.17.6
pytest -q -m "not integration"           # unit suites, every PR
pytest -q -m integration                 # MariaDB-backed, main pushes + manual CI runs
```

- Suites: `dashboard/tests/`, `scripts/tests/` (paths wired in `pyproject.toml`, importlib mode). Unit tests mock the DB; integration tests need `TEST_DB_*` env against a real MariaDB/MySQL.
- Dashboard changes must keep `test_api_shapes.py` truthful: shape changes are allowed in development phase, but the test and the `docs/ARCHITECTURE.md` table change in the same commit.
- `dashboard/auth.py` SRP6 vectors (`test_auth.py`) are a hard gate — a silent regression there locks every account out of the dashboard.

### Legacy C++ (`vmangos/` — deprecated)

No changes should land here. If you must build it as an oracle: `cmake` build plus its doctest binary (`-DBUILD_TESTS=ON`, target `vmangos_tests`). Routine CI deliberately skips it; the root workflow has a manual `run_legacy_cpp` dispatch option that checks formatting (pinned clang-format 18.1.8), builds, and runs CTest.

## In-game smoke tests (nautilus rig first, atlas when needed)

Automated gates don't cover client-visible gameplay. For bot behavior, spell, movement, or WNL hook changes:

- Baseline first on **nautilus**: run `python3 vmangos-rs/scripts/client_rig/scenario_golden.py` against your build (real 1.12.1 client in the Colima `wowvm` profile plus an ephemeral local server stack; see `vmangos-rs/scripts/client_rig/README.md`). Require `CLIENT-SMOKE-PASS`, inspect the run's screenshots and `result.json`, and cite the `.rig-runs/run-*/` evidence dir. Use `rig.py` interactively for exploratory client checks the fixed scenario does not cover.
- Spell-behavior gate: `python3 vmangos-rs/scripts/client_rig/scenario_pilot.py` (RigPilot). The default batch (Fireball, Frostbolt, Fire Blast, Pyroblast) runs green with in-session reset and no relog; opt-in cases (`--case <key>`) cover the wedge regression (`multi-cast`), channel damage (`arcane-missiles`), melee (`rend`, `hamstring`), aura/mana/XP/death sensors (`frost-armor`, `evocation`, `xp-kill`, `death`), scorch, and the visual bar gate (`castbar`). Per-case terminal states (default PASS, opt-in GREEN/RED/UNRUN) live in the rig README's JEF-265 disposition table — read it before re-driving a RED case.
- Scripted wire probes and validators in `vmangos-rs/scripts/` (`*_wire_probe.py`, `login_train_audit.py`, `update_burst_validator.py`, `character_state_dump.py`, `phase3/phase4`, `two_client_smoke.py`, spell differentials) stay regressions at the packet/DB layer — the rig supplements them, it does not replace them.
- For bot AI: a 5-man Deadmines clear (or equivalent) watching tank survival, healer mana, caster range discipline, formation stacking/jitter, and clean pull completion. That judgment run is not automated yet; it stays on **atlas** (or an interactive nautilus session) until a rig scenario covers it.
- For WNL families: verify both a greeted addon client (feature works) and a stock client (total silence — see the silent-client rule in `.agents/rules/wow-domain.md`). The nautilus rig covers the stock baseline by default (`RIG_KEEP_ADDONS=1` only when the run intentionally stages addons); greeted-addon confirmation still needs the addon actually provisioned in the client under test.
- Atlas remains required when the change needs a normal desktop/GPU session or human judgment about movement feel/rendering quality that software-rendered llvmpipe cannot answer — plus the standing manual/atlas list in the rig README's JEF-265 table (two-client group play, real-GPU rendering/projectile presence, Rend melee proof, aura/XP/death actuation, AM live damage).
- Record what you ran and observed on the Linear issue. Screenshots and log excerpts count as evidence; an unverified path is named as unverified, not omitted.

## Database changes

- Rebuild/reset the affected DB from base schema and boot the server against it. If you added a migration file, run it twice — the second run must be a no-op — and confirm the `mangos-db` census agrees.

## Test hygiene

- A failing test is investigated, not rewritten on sight: first decide whether the code or the test is wrong, then fix that one with intent. Never delete or `#[ignore]` a test to get a gate green.
- A flaky test is a failing test (race, ordering, external fixture state) — the bench fixture reset (`scripts/reset-bench-gate.sh`) exists for the known shared-character case.
- Don't test generated output (talent arrays, opcode tables) — test the generator. Don't test third-party libraries.
- Naming: Rust tests follow the crate's existing style; Python tests are `test_<thing>_<condition>`.

## Reporting

Your change report is part of the test record. State: gates run (exact commands), suites skipped and why, smoke scenario and evidence run dir (nautilus rig or atlas, if any), and anything left unverified — especially the env-gated Rust suites that GitHub cannot run.
