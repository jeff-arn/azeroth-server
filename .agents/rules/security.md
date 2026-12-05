# Security rules

This is a private server with real accounts and a public-internet-facing auth server. The project phase is `development`, which relaxes backwards-compatibility — it relaxes nothing here.

## Secrets

### What lives where

- `.env` (gitignored) — DB password, Discord bot token, Flask secret key (optional), log paths
- `vmangos/run/etc/mangosd.conf` (gitignored) — game server DB credentials, bot/AH config, console password
- `vmangos/run/etc/realmd.conf` (gitignored) — auth server DB credentials, realm registration

Tracked templates: `.env.example`, `vmangos/run/etc/mangosd.conf.example`, `vmangos/run/etc/realmd.conf.example`. New env vars or config keys update the template in the same commit.

### Never in git

DB passwords, Discord tokens, API keys, console passwords, session/signing keys, SSH/TLS private keys, `.env`/`mangosd.conf`/`realmd.conf` themselves, player IPs, emails, or account password verifiers (`v`/`s`).

### Secret scanning

`.githooks/pre-commit` runs `gitleaks` on staged changes and **hard-fails** if gitleaks is missing; CI repeats the scan repo-wide. `.gitleaks.toml` allowlists known-safe paths (build artifacts, vendored deps, `.example` templates) — read any flag before allowlisting it; gitleaks is right more often than it's wrong.

Leaked secret response: rotate first, then rewrite history. A secret that reached the remote is compromised even after removal — rotation is not optional.

## Auth (realmd, Rust `mangos-auth`)

- WoW 1.12.1 login is **SRP6**; the client and server prove knowledge without transmitting the password. `mangos-protocol` implements it. **Don't roll new auth.**
- `realmd.account.v`/`s` cannot be computed externally from a plaintext guess list; set passwords via the server console (`.account set password`), which also enforces the client's **16-character maximum**.
- Bans are `realmd.account_banned` / `realmd.ip_banned`. Use them; don't invent a parallel ban system.
- The dashboard re-implements SRP6 verification (`dashboard/auth.py`) for web login. It must match the server computation exactly and is pinned by test vectors — a mismatch fails closed (nobody can log in), which is the safe direction; never "fix" it by loosening comparison.

## World server (mangosd)

- Only the auth port (3724) is public-facing; the world port (8085) is reached post-auth via redirect.
- Console access (`Console.Enable`) defaults off. Enable only for use, then disable — an exposed console is control of the server process.
- GM commands are gated by security level (`SEC_PLAYER` < `SEC_MODERATOR` < `SEC_GAMEMASTER` < `SEC_ADMINISTRATOR`). New commands take the **lowest** level that makes sense (PartyBot commands were deliberately downgraded to `SEC_MODERATOR`; `.partyrole` is `SEC_PLAYER`).
- Run servers as an unprivileged user, never root.

## Dashboard (Flask)

- Write/admin endpoints are gated: `login_required` for player surfaces, `admin_required` (gmlevel ≥ 2) for addon management and the client-report inbox. **Every new write endpoint gets a gate in the same commit** — "auth later" is how breaches happen.
- SQL via `mysql-connector` parameterized queries only. Jinja autoescape on; `|safe` only for self-constructed values.
- Session signing uses `FLASK_SECRET_KEY` when set; the per-process ephemeral fallback is acceptable but resets sessions on restart. Set it on the droplet.
- **Client reports** are an upload surface: one-time pairing codes exchanged for per-install bearer tokens (only the hash is stored), request-size ceiling (`CLIENT_REPORT_MAX_BYTES`), redacted payloads, attachments stored under `CLIENT_REPORTS_DIR` outside the web root, admin-only reads. Keep all five properties when extending it.
- Addon release uploads: validate size and extension; stored under `dashboard/static/addons/` (gitignored).

## Discord bot

The bot token is full credentials — never in chat, commits, logs, or error messages. Bot replies surface user-facing info only (no emails, IPs, verifiers). Leak response: regenerate in the Discord portal, update `.env`, restart (old token dies on regen).

## Dependencies

- **Rust**: dependencies pinned in the workspace `Cargo.toml`/`Cargo.lock`. Don't add one without checking what it pulls in; `cargo audit` periodically.
- **Python**: pinned in `discord-bot/requirements.txt` and root `requirements-dev.txt` (the dashboard requirements gap is noted in `.agents/rules/python.md`). `pip-audit -r <file>` periodically.
- **Legacy C++ deps** (`vmangos/dep/`) are vendored and frozen with the deprecated tree.
- Version bumps for a CVE are their own commit naming the CVE.

## Logs and backups

- Server logs contain GM commands, IPs, and chat — redact before pasting into issues/PRs. Backup dumps (`scripts/backup-db.sh`, gitignored) contain the full account table; never paste or upload them anywhere.

## Finding a vulnerability

Don't file it publicly or describe the exploit in a commit message. Take it to the maintainer (jeff-arn) privately, land the fix quietly, rotate anything exposed, write it up after deployment.

## Anti-patterns

- `git add .env` "to share it with myself on the other machine"
- String-concatenating user input into SQL or shell commands
- A new write endpoint or GM command without its auth gate
- Logging request bodies, tokens, or credentials
- Catching an auth/verification exception and continuing as if it passed
