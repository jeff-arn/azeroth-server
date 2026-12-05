# Database rules

The server uses MySQL (MariaDB in CI) with four databases. The project phase is `development` (see `AGENTS.md`): schemas are changed by editing the base schema and resetting, not by writing defensive migration chains. The discipline below keeps resets cheap and the Rust server bootable.

## Databases

| DB | Source of truth | Base schema |
|---|---|---|
| `realmd` | account credentials, realmlist, banlist | `vmangos/sql/logon.sql` |
| `mangos` | world content (creatures, gameobjects, quests, AH listings, scripts) | initial dump pulled separately (gitignored) |
| `characters` | player characters, inventory, guilds, mail, social | `vmangos/sql/characters.sql` |
| `logs` | event logging, client reports (`client_report_*`) | `vmangos/sql/logs.sql` |

Access:

- Host: `127.0.0.1:3306`, user `mangos`, password from `.env` (gitignored)
- The game servers read credentials from `mangosd.conf` / `realmd.conf` (gitignored); tracked `*.conf.example` templates live in `vmangos/run/etc/`

## Changing schema (development phase)

1. **Edit the base schema** in `vmangos/sql/*.sql` — that is the canonical shape a fresh reset produces.
2. If the change must also reach an already-built database without a full reset (e.g. the droplet between resets), add a timestamped file under `vmangos/sql/migrations/` as well:
   ```bash
   python3 vmangos/sql/make_migration.py "add personality column to guild_bot_roster"
   ```
   Write it idempotently (`CREATE TABLE IF NOT EXISTS`, `ADD COLUMN IF NOT EXISTS`, `INSERT ... ON DUPLICATE KEY UPDATE`) so re-runs are no-ops.
3. **Bump the `mangos-db` census in the same diff.** The Rust DB layer pins an expected migration census per database and refuses to boot when the applied set doesn't match. A migration file without a census bump breaks the workspace's own gate tests.
4. Reset/rebuild the affected database and boot the server against it before calling the change done.

`DROP`, column renames, and type narrowing are all fine in development phase as long as every consumer (Rust crates, dashboard queries, discord-bot queries) is updated in the same change and the DB is reset. There is no live player data to preserve — but there *are* seeded fixtures (bot characters, guild roster, bench character `guid=1`) that must still seed cleanly.

### `custom/` vs base schema

- `vmangos/sql/*.sql` — the base schemas a reset builds from.
- `vmangos/sql/custom/` — reusable content snippets sourced into world DB rebuilds (custom items/NPCs/events). Not schema evolution.

## Schema conventions

- Table names: lowercase, underscore-separated, plural where it makes sense (`guild_bot_roster`, `character_inventory`, `item_instance`).
- Primary keys: match the surrounding table family (`guid`, `id`, or composite) — MaNGOS-era tables are inconsistent; don't "fix" them as a side effect.
- Booleans: `TINYINT(1)`. Timestamps: `INT UNSIGNED` epoch seconds on legacy tables, `DATETIME` on new ones — don't mix in one table.
- Charset: `utf8mb4` for new tables. Legacy `utf8` (3-byte) tables stay until they're rebuilt anyway.
- Foreign keys: legacy schemas mostly don't use them; the application maintains integrity. Self-contained new table families may use FKs if it helps.

## Access layers

- Rust: all queries go through `mangos-db` (actor with per-character serial lanes for character writes — positional rows, low-GUID keys, empty-string-not-NULL blobs). Don't invent a second save path; new persistence follows the same conventions.
- Python: dashboard and discord-bot use `mysql-connector-python` with parameterized queries (`%s` placeholders). Never string-concatenate user input into SQL.
- Async DB completions must not touch game objects directly; hand results back to the world actor (see `.agents/rules/rust.md`).

## Credentials

- `.env` for Python services, `mangosd.conf` / `realmd.conf` for the game servers — all gitignored, templates tracked as `.example`. New keys go in the template in the same commit.
- Never embed or log a DB password. The pre-commit `gitleaks` scan is a backstop, not the defense.

## Backups and resets

- `scripts/backup-db.sh` runs nightly via cron on the droplet (14-day retention, output gitignored). It still matters in development: take a backup before a destructive reset you might want to undo.
- A reset rebuilds from base schema + world dump + seeds. If your change adds data a reset needs, the seed path must produce it — a change that only exists in a hand-run SQL snippet is lost on the next reset.

## Anti-patterns

- Adding a migration file without the `mangos-db` census bump (breaks boot + gate tests).
- Schema changes made only in a live DB, never in `vmangos/sql/` (next reset silently reverts them).
- Schema changes from inside Python services at runtime. All schema lives in `vmangos/sql/`.
- Hardcoded DB credentials anywhere in the repo.
