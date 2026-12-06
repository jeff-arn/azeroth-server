# Continuous deployment

Every CI-green commit on `main` ships to the droplet automatically. Manual
redeploys of any SHA are available from the Actions tab.

## How it works

```text
push to main --> CI workflow --> Deploy workflow (on CI success)
                                     |
                    gate: resolve SHA, refuse red CI
                                     |
                    build (ubuntu-22.04 runner, glibc 2.35 floor):
                      cargo build --release -p mangosd -p mangos-auth
                      verify mangosd --version contains the SHA
                                     |
                    deploy (SSH as the deploy key):
                      git archive SHA -> staging; scp binaries -> staging
                      run staging's scripts/deploy.sh on the droplet:
                        1. refuse if vmangos/sql/ changed (DB reset is manual)
                        2. hardlink-snapshot the checkout for rollback
                        3. rsync tree (droplet-only state excluded), install
                           binaries (keeping .prev), pip-sync both venvs
                        4. restart all three units, health-check, roll back
                           the snapshot + binaries on failure
```

Only one deploy runs at a time and a running deploy is never cancelled, so
the droplet cannot strand itself between revisions.

## Secrets and variables

GitHub holds *access* material only. No droplet secret (DB password,
`.env` contents, `*.conf` contents) ever goes into GitHub, the repo,
or the workflow log. The tree ships via `git archive`, which contains tracked
files only, so ignored secret files cannot be overwritten; `deploy.sh`
additionally excludes them from the sync and never prints them.

Set these under Settings > Secrets and variables > Actions (create a
`production` environment first and put the secrets in it):

| Name | Kind | Value |
|------|------|-------|
| `DROPLET_HOST` | Variable | Droplet IP or hostname (the exact string SSH dials) |
| `DROPLET_USER` | Variable | `wow` |
| `DROPLET_PORT` | Variable | `22` (optional; defaults to 22 when unset) |
| `DROPLET_SSH_KEY` | Secret (`production`) | Private half of the deploy key (below) |
| `DROPLET_KNOWN_HOSTS` | Secret (`production`) | `ssh-keyscan` output for `DROPLET_HOST` (below) |

## One-time setup

Run these from your own machine. Paste values into the GitHub web UI only —
never into chat, issues, or the repo.

1. Generate a dedicated deploy key (no passphrase; it lives in GitHub, and a
   passphrase the workflow cannot type adds nothing):
   `ssh-keygen -t ed25519 -f ~/.ssh/azeroth-deploy -N "" -C "github-deploy"`.
2. Append the **public** half to the droplet's authorized keys:
   `ssh wow@<droplet> "cat >>~/.ssh/authorized_keys" <~/.ssh/azeroth-deploy.pub`,
   then confirm `ssh -i ~/.ssh/azeroth-deploy wow@<droplet> true` works.
3. Let the deploy user restart services without a password. On the droplet,
   as root, create `/etc/sudoers.d/azeroth-deploy` (mode 0440, via `visudo`):
   `wow ALL=(ALL) NOPASSWD: /usr/bin/systemctl restart azeroth-realmd, /usr/bin/systemctl restart azeroth-mangosd, /usr/bin/systemctl restart azeroth-dashboard, /usr/bin/systemctl restart azeroth-realmd azeroth-mangosd azeroth-dashboard`.
   (If you already added a `discord-bot` rule from an earlier revision of
   these steps, leaving it is harmless.)
   Verify with `sudo -n systemctl restart azeroth-dashboard` as `wow`.
   (`is-active` and `cat` need no sudo, so they are not listed.)
4. Capture the host key with the **exact** host string from step 1's dial:
   `ssh-keyscan -t ed25519 <DROPLET_HOST>`. Store the output as
   `DROPLET_KNOWN_HOSTS`. This pins the droplet identity so a
   machine-in-the-middle cannot harvest the deploy key.
5. Create the `production` environment (Settings > Environments) with no
   required reviewers — reviewers would make every `main` commit wait — and
   add the two secrets plus the three variables above.
6. Ensure `rsync`, `curl`, and the `mysql` client exist on the droplet,
   with a non-empty `DB_PASSWORD` in `.env` (`deploy.sh` reads it to
   verify migrations and fails fast with a clear error if anything is
   missing; the password is passed to mysql via environment and never
   printed).
7. If the droplet checkout predates this pipeline, normalize its ownership
   (past `sudo` use leaves root-owned files that break the deploy
   snapshot): `sudo chown -R wow:wow /home/wow/wow-private-server`.

## Schema changes

`deploy.sh` verifies database readiness before touching anything, in two
halves. Base schema files (everything under `vmangos/sql/` except
`migrations/`) are compared file-wise against the live checkout; pending
migrations are checked directly against each live database's `migrations`
table — the same comparison the server's boot census makes. Either half
aborts the deploy (exit 2, nothing touched):

- **Base schema files changed** → reset the affected databases from the new
  base schema (backup first with `scripts/backup-db.sh`), then refresh the
  checkout's sql dir so the re-run passes:
  `git fetch origin && git checkout <deploy-sha> -- vmangos/sql`
  (surgical on purpose: the droplet checkout is not on a branch the deploy
  manages, so a plain `git pull` may refuse). Caveat: the gate cannot verify
  a reset actually happened — the census only covers migrations — so a
  skipped reset may only surface as runtime errors later.
- **Migrations missing from a database** → apply each named file by hand
  per its `RUNBOOK` header (backup first) — no reset and no checkout
  change needed; the re-run re-reads the tables. The server gates on the
  census at boot but never applies migrations itself.

Then re-run the failed Deploy from the Actions tab. A changed
`*.conf.example` only warns — merge new keys into the live (gitignored)
conf by hand.

## Discord bot (removed)

The bot was deleted from the repo; the pipeline manages only
`realmd`/`mangosd`/dashboard. Its leftover droplet copy is excluded
from the sync entirely, so deploys neither break nor revive it. To
finish the removal on the host:
`sudo systemctl disable --now azeroth-discord-bot`, then
`rm -rf /home/wow/wow-private-server/discord-bot`. The
`DISCORD_BOT_TOKEN` key can also come out of the droplet `.env` (it is
already gone from `.env.example`), and the `discord-bot` rule can come
out of `/etc/sudoers.d/azeroth-deploy`.

## Rollback

Failures after the snapshot restore the previous tree and `.prev` binaries
and restart the units automatically; the snapshot is kept at
`/home/wow/wow-private-server.prev` for forensics. To roll back a *healthy*
but unwanted deploy, run the workflow manually with the previous good SHA.
Binaries are also kept as GitHub artifacts for 7 days.

## Troubleshooting

- `hardlink snapshot failed` / `cannot create hard link ... Operation not
  permitted`: files in the checkout are owned by another user (old `sudo`
  usage trips the kernel's protected-hardlinks guard). Nothing was deployed;
  repair with `sudo chown -R wow:wow /home/wow/wow-private-server`, remove
  any partial `/home/wow/wow-private-server.prev`, and re-run.
- `pip sync failed` / `bad interpreter`: the service venv predates a
  checkout move, so pip's shebang points at a dead path. The deploy
  rebuilds the venv automatically (logged as a WARNING); if the rebuild
  itself fails, check that `python3` works on the droplet.
- `import smoke test failed`: the dashboard imports a package missing from
  `dashboard/requirements.txt` (a rebuild drops anything never pinned).
  Add it there and re-run; nothing was restarted.
- Services still down after a rollback (deploys before venv-aware
  rollback): the old venvs survive in the kept snapshot. Restore them
  with `rm -rf dashboard/venv discord-bot/venv`, then
  `cp -a /home/wow/wow-private-server.prev/dashboard/venv dashboard/venv`
  (same for `discord-bot`), then restart the two units. Do not delete the
  `.prev` snapshot until the services are healthy.
- `systemctl restart failed (missing NOPASSWD sudoers?)`: step 3 above is
  missing or misspelled — unit names must match exactly.
- `Host key verification failed`: `DROPLET_KNOWN_HOSTS` does not match the
  `DROPLET_HOST` string (IP vs hostname matters); re-run `ssh-keyscan`
  against the exact dial string.
- `mangosd --version does not contain <sha>`: the builder shipped a binary
  whose stamped revision mismatches the tree — do not retry blindly;
  inspect the build job log.
- Health-check timeouts: the workflow log shows per-unit `is-active` state;
  on the droplet, `journalctl -u azeroth-mangosd` and
  `curl -sf localhost:8080/api/status` are the next steps.
- Rotate the deploy key by repeating steps 1–2 and 5, then removing the old
  public half from `authorized_keys`.
