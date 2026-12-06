# Python rules

The Python service is the Flask dashboard (`dashboard/`), plus ops/data scripts (`scripts/`, `vmangos-rs/scripts/`). Style is ruff (config in `ruff.toml`), tests are pytest (config in `pyproject.toml`).

## Target

- Python 3.10+ (`target-version = "py310"` in `ruff.toml`; CI runs 3.10). PEP 604 unions (`int | None`) and parenthesized context managers are fair game.
- Line length 120; `E501` ignored because the formatter owns wrapping. Lints: `E`, `F`, `W`, `I`.
- CI pins **ruff 0.17.6**. A different local ruff will eventually disagree with CI — match the pin (`python3 -m ruff` with the pinned version if PATH has another).

## Layout today (don't document aspirations)

- Dashboard: `dashboard/dashboard.py` (routes, ~1,200 lines) + `dashboard/auth.py` (pure SRP6 verification, no DB/Flask coupling) + `dashboard/client_reports.py` (report pairing/storage logic). New feature areas go in their own module like those two; don't grow `dashboard.py` for them.
- DB driver everywhere is **`mysql-connector-python`** (`mysql.connector`), parameterized queries only.
- Dependencies: `dashboard/requirements.txt` (dashboard runtime), root `requirements-dev.txt` (test/dev, what CI installs). Keep runtime requirements in the service file; the dev file is for test tooling. The deploy pipeline installs the dashboard venv from its requirements file and smoke-tests the imports before restarting.

## Virtual environments

The dashboard has its own gitignored venv (`dashboard/venv/`). Never commit a `venv/` or `__pycache__/`.

## Environment variables

Read config **at startup**, not per-request. Required vars fail loud when missing (`DB_PASSWORD`); optional ones have defaults (`DB_HOST`, `DB_PORT`, `DB_USER`, `FLASK_SECRET_KEY` — ephemeral per-process if unset, `LEVELUP_LOG`, `CLIENT_REPORTS_DIR`, `CLIENT_REPORT_MAX_BYTES`). `.env.example` is the source of truth for which keys exist — add new keys there in the same commit. The dashboard gets them via systemd `EnvironmentFile` on the droplet.

## Flask (dashboard)

- API routes return `jsonify(...)`; status codes reflect reality (no 200-with-`{"error": ...}`).
- The endpoint table in [docs/ARCHITECTURE.md](../../docs/ARCHITECTURE.md#dashboard-api) is the contract record. Phase is `development`, so shapes *may* change — but the table and `dashboard/tests/test_api_shapes.py` must change in the same commit.
- Auth: `login_required` / `admin_required` (gmlevel ≥ 2) decorators in `dashboard.py`; password checks go through `auth._verify_srp6_password` against `realmd.account` SRP6 values. That verifier is load-bearing (a regression locks everyone out) and is covered by test vectors in `dashboard/tests/test_auth.py` — keep them green.
- Jinja2 autoescape stays on; `|safe` only on self-constructed values.
- Client reports: attachments live under `CLIENT_REPORTS_DIR` outside the static web root; only admins read the inbox.

## Scripts

- Bash ops scripts start with `set -euo pipefail`. Python data scripts are standalone (no imports from dashboard) and read creds from `.env`.
- Generators (`generate_talent_builds.py`, `generate_achievement_catalogue.py`) are sources of truth for their outputs — regenerate, never hand-edit generated tables.

## Testing

pytest suites live in `dashboard/tests/` and `scripts/tests/` (see `.agents/rules/testing.md`). New Python behavior in those trees gets a test in the matching suite; DB-dependent tests are marked `integration` and excluded from the default run. The pre-commit hook runs pinned Ruff on staged Python files and the unit suite when staged paths are test-relevant; it discovers a pytest-capable Python from `$PRE_COMMIT_PYTHON`, an active venv, `.venv/`, the dashboard venv, then `python3`, and hard-fails if none is available.

## Logging

Use `logging`, not `print`, in the service. Never log DB passwords, pairing codes/tokens, or unfiltered request bodies.

## Anti-patterns

- Reading env vars per-request, or `.get()`-ing a required secret so it silently becomes `None`
- HTTP 200 with an error body; string-concatenated SQL
- Bare `except Exception: pass` — narrow it or log it
- `eval`/`exec` on user-supplied data
- Adding a dependency without pinning it in the relevant requirements file
