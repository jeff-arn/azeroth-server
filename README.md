# Azeroth Server

A World of Warcraft 1.12.1 private server with intelligent bot AI, a live web dashboard, and Discord integration. The game server is a from-scratch Rust implementation (`vmangos-rs/`), deployed and running; the original VMaNGOS C++ server (`vmangos/`) is deprecated and kept as a behavioral reference. Agent/contributor rules live in [AGENTS.md](AGENTS.md); the deep-dive architecture reference is [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Features

### PartyBot AI
Class-aware bot companions that tank, heal, and DPS in dungeons and raids, built on a scored behavior-layer system (situation snapshot → per-behavior urgency scores → execute with fallthrough) shared across all nine classes.

### Guild System
A persistent bot guild whose members gear up over time, respect raid lockouts, chat with per-bot personalities, and can be assembled on demand with `.guildraid` commands.

### Auction House Economy
A realistic AH simulation with 12 seller personas across 4 archetypes, farmability-weighted item selection, category quotas, price jitter, and a buyer agent that purchases fairly-priced player listings.

### Bot Director & Crowd Bots
Dynamic placement spawns bots near active players — friendly in safe zones, mixed-faction and occasionally aggressive in contested territory — while lightweight crowd bots keep cities and inns feeling populated on a time-of-day curve.

### Bot Social Behavior
Bots advertise tradeskill services in trade chat, hold threaded general-chat conversations, and respond to player service requests (portals, enchants, transmutes) through a trade flow.

### Open Vanilla (WNL) Hook
An opt-in addon protocol (achievements, dual-spec, loot helper, and more) served only to greeted addon clients over stock chat opcodes. Stock 1.12.1 clients see pure vanilla.

### Web Dashboard
Live server status, online players, guild roster management and raid planning, addon hosting, and a paired client bug/crash-report inbox.

### Discord Bot
Server status updates, activity feeds, level-up announcements, and automated patch notes.

## Architecture

```
vmangos-rs/           Rust game server (mangosd + realmd) — production
vmangos/              Deprecated C++ server — semantic oracle, read-only
dashboard/            Python (Flask) — web UI and JSON API
discord-bot/          Python (discord.py) — Discord integration
scripts/              Backups, releases, data generators
docs/                 Architecture reference, feature designs
vmangos-database/     Initial DB imports (gitignored dumps)
```

## Quick Start

### Prerequisites
- Linux or macOS host
- MySQL 5.7+ / MariaDB
- Rust toolchain (pinned in `vmangos-rs/rust-toolchain.toml`)
- Python 3.10+
- [GitHub CLI](https://cli.github.com/) (`gh`) for releases

### Setup

1. **Clone and configure**
   ```bash
   git clone https://github.com/jeff-arn/azeroth-server.git
   cd azeroth-server
   cp .env.example .env        # fill in DB_PASSWORD and DISCORD_BOT_TOKEN
   git config core.hooksPath .githooks
   ```

2. **Build and verify the game server**
   ```bash
   vmangos-rs/ci.sh            # fmt, clippy, build, tests
   cargo build --release --manifest-path vmangos-rs/Cargo.toml
   ```

3. **Configure the servers**
   ```bash
   cp vmangos/run/etc/mangosd.conf.example vmangos/run/etc/mangosd.conf
   cp vmangos/run/etc/realmd.conf.example vmangos/run/etc/realmd.conf
   # Edit both .conf files with your DB credentials and data paths
   ```

4. **Set up Python services**
   ```bash
   python3 -m venv dashboard/venv
   dashboard/venv/bin/pip install -r dashboard/requirements.txt -r requirements-dev.txt
   python3 -m venv discord-bot/venv
   discord-bot/venv/bin/pip install -r discord-bot/requirements.txt
   ```

5. **Import databases** — base schemas in `vmangos/sql/`, world content dump in `vmangos-database/` (not tracked; obtained separately).

6. **Run** — in production all four services run under systemd on the droplet (`azeroth-realmd`, `azeroth-mangosd`, `azeroth-dashboard`, `azeroth-discord-bot`); unit files live on the host, not in this repo.

## Development

```bash
vmangos-rs/ci.sh                  # Rust gate (same script runs in GitHub Actions)
pytest -q -m "not integration"    # Python unit suites
ruff check . && ruff format --check .
```

Project phase is **development**: schemas are reset rather than migrated and breaking changes are allowed — see [AGENTS.md](AGENTS.md) and `.agents/rules/` for the working rules (commits, testing, database, security, bot AI, WoW-domain sources).

## Configuration

Secrets live in `.env` (gitignored). Game server config lives in `vmangos/run/etc/*.conf` (also gitignored) — use the `.conf.example` templates. Key toggles in `mangosd.conf`:

| Setting | Description |
|---------|-------------|
| `AHBot.Enable` | Auction House bot simulation |
| `GuildBot.Enable` | Persistent guild bot system |
| `BotChat.Enable` | Bot trade/general chat |
| `BotService.Enable` | Bot tradeskill services (portals, enchants, etc.) |
| `BotDirector.Enable` | Dynamic bot placement |
| `CrowdBot.Enable` | City/inn crowd bots |

## API

The dashboard serves a web UI plus a JSON API at `http://localhost:5000`. The full endpoint table (35 routes: status/players/activity/auctions/raids/bots, guild roster and raid planning, addons, client reports) is maintained in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#dashboard-api).

## In-Game Commands

| Command | Description |
|---------|-------------|
| `.partybot` | Manage party bots (spawn, roles, debug) |
| `.partyrole tank\|healer\|dps\|clear` | Declare your group role (all players) |
| `.guildraid assemble` / `disband` | Spawn or dismiss raid-assigned guild bots |
| `.guildraid check` | Raid composition and buff coverage |
| `.guildraid roster` / `botinfo <name>` | Inspect guild bots |

## Releasing

```bash
scripts/release.sh              # auto-detect bump from commits
scripts/release.sh patch        # force patch bump
scripts/release.sh minor        # force minor bump
scripts/release.sh --dry-run    # preview without doing anything
```

The script creates a git tag, publishes a GitHub Release, and posts patch notes to Discord.

## Backups

```bash
scripts/backup-db.sh            # manual backup (cron runs nightly, 14-day retention)
```

## License

Private project. Not for redistribution. The deprecated `vmangos/` tree retains its own upstream license file.
