#!/usr/bin/env bash
# deploy.sh — droplet-side half of continuous deployment.
#
# Invoked over SSH by .github/workflows/deploy.yml AFTER the commit tree
# (via `git archive`, so only tracked files — never .env or *.conf) and the
# release binaries have been copied to DEPLOY_STAGING. This script:
#
#   1. Refuses schema changes (DB resets are manual in the dev phase).
#   2. Snapshots the checkout with hardlinks for rollback.
#   3. Syncs the tree, installs binaries (keeping .prev copies), syncs the dashboard venv.
#   4. Restarts the three units and health-checks; rolls back on failure.
#
# No Discord bot: it was removed from the repo, and the droplet copy is
# excluded from the sync entirely (see DEPLOY.md) until it is deleted
# on the host.
#
# Required env: DEPLOY_SHA, DEPLOY_STAGING.
# Optional env (mainly for local simulation tests):
#   DEPLOY_ROOT (default /home/wow/wow-private-server),
#   SYSTEMCTL   (default "sudo -n systemctl"),
#   HEALTH_URL  (default http://127.0.0.1:8080/api/status),
#   HEALTH_TIMEOUT (default 90, seconds).
#
# This script never prints secrets: it only reads unit paths via
# `systemctl cat` and never cats .env or *.conf. The rsync excludes below
# are the other half of that guarantee — live credential files are never
# overwritten because the staging tree cannot contain them (git archive
# only ships tracked files) and the excludes protect droplet-only state
# from --delete.
set -euo pipefail

DEPLOY_ROOT="${DEPLOY_ROOT:-/home/wow/wow-private-server}"
SYSTEMCTL="${SYSTEMCTL:-sudo -n systemctl}"
HEALTH_URL="${HEALTH_URL:-http://127.0.0.1:8080/api/status}"
HEALTH_TIMEOUT="${HEALTH_TIMEOUT:-90}"
UNITS="azeroth-realmd azeroth-mangosd azeroth-dashboard"

: "${DEPLOY_SHA:?DEPLOY_SHA must be set to the commit being deployed}"
: "${DEPLOY_STAGING:?DEPLOY_STAGING must be set to the extracted tree}"

log() { echo "$(date -u +%H:%M:%S) deploy: $*"; }
# Log-only by design: every call site already ends its block with an
# explicit `exit`, and a nonzero return here would trip `set -e` and
# silently skip the rollback that follows the message.
fail() { log "ERROR: $*"; }

# ---------------------------------------------------------------------------
# Pre-flight checks. Nothing on the droplet is modified before this returns.
# ---------------------------------------------------------------------------

log "deploying $DEPLOY_SHA to $DEPLOY_ROOT (staged in $DEPLOY_STAGING)"

[ -d "$DEPLOY_STAGING" ] || { fail "staging dir missing: $DEPLOY_STAGING"; exit 1; }
[ -d "$DEPLOY_ROOT" ] || { fail "checkout missing: $DEPLOY_ROOT"; exit 1; }
[ -x "$DEPLOY_STAGING/dist/mangosd" ] || { fail "staged mangosd missing/not executable"; exit 1; }
[ -x "$DEPLOY_STAGING/dist/realmd" ] || { fail "staged realmd missing/not executable"; exit 1; }
command -v rsync >/dev/null || { fail "rsync not installed on droplet"; exit 1; }
command -v curl >/dev/null || { fail "curl not installed on droplet"; exit 1; }
command -v mysql >/dev/null || { fail "mysql client not installed on droplet"; exit 1; }

# Schema changes need a manual DB reset (dev-phase rule: reset, don't migrate)
# followed by a re-run of the deploy. Compare the staged schemas against the
# live checkout BEFORE touching anything. A missing live sql dir means there
# is nothing to drift from (fresh box), so the check is skipped.
# Schema gate, two halves. Base schema files have no machine-readable
# oracle in the database, so they are compared file-wise (staging vs the
# live checkout). Migrations are verified directly against each live
# database's `migrations` table — the same comparison the server's boot
# census makes (mangos-db/src/migrations.rs): missing names abort, extras
# only warn. Nothing on the droplet is modified before both halves pass.
db_env() {
    # $1 = key; prints the plain value from the droplet .env (parsed, never
    # sourced, never logged).
    sed -n "s/^$1=//p" "$DEPLOY_ROOT/.env" 2>/dev/null | tail -n 1 | tr -d '\r'
}

schema_gate_failed=0

if [ -d "$DEPLOY_ROOT/vmangos/sql" ]; then
    if ! diff -rq -x 'migrations' "$DEPLOY_STAGING/vmangos/sql" "$DEPLOY_ROOT/vmangos/sql" >/dev/null 2>&1; then
        schema_gate_failed=1
        log "ERROR: base schema files differ from the live checkout:"
        diff -rq -x 'migrations' "$DEPLOY_STAGING/vmangos/sql" "$DEPLOY_ROOT/vmangos/sql" || true
    fi
else
    log "no live sql dir (fresh box); skipping base-schema check"
fi

# Migration file list mirrors mangos-db build.rs: *.sql only, stem split
# at the LAST underscore into (name, db_key); unknown keys ignored.
MIG_STAGING="$DEPLOY_STAGING/vmangos/sql/migrations"
if [ -d "$MIG_STAGING" ]; then
    DB_HOST="$(db_env DB_HOST)"; DB_HOST="${DB_HOST:-127.0.0.1}"
    DB_PORT="$(db_env DB_PORT)"; DB_PORT="${DB_PORT:-3306}"
    DB_USER="$(db_env DB_USER)"; DB_USER="${DB_USER:-mangos}"
    DB_PASS="$(db_env DB_PASSWORD)"
    [ -n "$DB_PASS" ] || { fail "DB_PASSWORD is empty in $DEPLOY_ROOT/.env; cannot verify migrations"; exit 1; }
    MIG_TMP="$(mktemp -d)" || { fail "mktemp failed"; exit 1; }
    for key_db in "world:mangos" "characters:characters" "logon:realmd" "logs:logs"; do
        key="${key_db%%:*}"; db="${key_db##*:}"
        : > "$MIG_TMP/expected"
        for f in "$MIG_STAGING"/*.sql; do
            [ -e "$f" ] || continue
            base="$(basename "$f" .sql)"
            case "$base" in *_*) ;; *) continue ;; esac
            [ "${base##*_}" = "$key" ] || continue
            printf '%s\n' "${base%_*}" >> "$MIG_TMP/expected"
        done
        [ -s "$MIG_TMP/expected" ] || continue
        if ! MYSQL_PWD="$DB_PASS" mysql -h "$DB_HOST" -P "$DB_PORT" -u "$DB_USER" \
                --batch --skip-column-names --connect-timeout=5 \
                -e 'SELECT * FROM `migrations`' "$db" 2>"$MIG_TMP/mysql.err" \
                | cut -f1 | sort -u > "$MIG_TMP/applied"; then
            schema_gate_failed=1
            log "ERROR: could not read the \`$db\` migrations table; refusing to deploy blind:"
            head -n 3 "$MIG_TMP/mysql.err" | sed 's/^/  /'
            continue
        fi
        sort -uo "$MIG_TMP/expected" "$MIG_TMP/expected"
        miss="$(comm -23 "$MIG_TMP/expected" "$MIG_TMP/applied")"
        if [ -n "$miss" ]; then
            schema_gate_failed=1
            log "ERROR: database \`$db\` is missing migrations:"
            printf '%s\n' "$miss" | sed 's/^/  /'
        fi
    done
    rm -rf "$MIG_TMP"
fi

if [ "$schema_gate_failed" -ne 0 ]; then
    log "Bring the databases to the new shape by hand, then re-run the deploy:"
    log "  base files changed -> reset the affected DBs (backup first), then refresh"
    log "    the checkout sql dir: git fetch origin && git checkout $DEPLOY_SHA -- vmangos/sql"
    log "  migrations missing -> apply each file per its RUNBOOK header (backup first);"
    log "    no reset and no checkout change needed, this check re-reads the DBs."
    log "The server gates on the census at boot but never applies migrations itself."
    exit 2
fi
log "schemas and migrations verified; no DB work needed"

# A changed conf template means the live (gitignored) conf may need a manual
# merge. Warn only — the deploy itself is safe to proceed.
for conf in mangosd realmd; do
    staged="$DEPLOY_STAGING/vmangos/run/etc/$conf.conf.example"
    live="$DEPLOY_ROOT/vmangos/run/etc/$conf.conf.example"
    if [ -f "$staged" ] && [ -f "$live" ] && ! cmp -s "$staged" "$live"; then
        log "WARNING: $conf.conf.example changed; check the live $conf.conf for new keys"
    fi
done

# Resolve install paths from the units themselves so this script never
# hardcodes droplet paths (unit files live only on the droplet).
exec_path() {
    $SYSTEMCTL cat "$1" 2>/dev/null \
        | sed -n 's/^ExecStart=//p' | head -n 1 | awk '{print $1}'
}
MANGOSD_PATH="$(exec_path azeroth-mangosd)"
REALMD_PATH="$(exec_path azeroth-realmd)"
[ -n "$MANGOSD_PATH" ] || { fail "could not resolve ExecStart for azeroth-mangosd"; exit 1; }
[ -n "$REALMD_PATH" ] || { fail "could not resolve ExecStart for azeroth-realmd"; exit 1; }
log "mangosd -> $MANGOSD_PATH"
log "realmd  -> $REALMD_PATH"

# ---------------------------------------------------------------------------
# Snapshot (hardlinks: no data copied, safe as long as nothing below edits a
# snapshotted file in place — rsync defaults and cp both write-then-rename).
# ---------------------------------------------------------------------------

SNAPSHOT="$DEPLOY_ROOT.prev"
rm -rf "$SNAPSHOT"
# Hardlinks to files owned by another user (or unreadable ones) are refused
# by fs.protected_hardlinks, which aborts cp with a flood of per-file
# errors. Capture the output: on failure, drop the partial snapshot and
# print the ownership repair instead of the flood.
if ! cp -al "$DEPLOY_ROOT" "$SNAPSHOT" 2>"$DEPLOY_STAGING/snapshot.err"; then
    log "ERROR: hardlink snapshot failed — usually files in the checkout not owned by $(id -un)."
    log "Repair over your own SSH (one time, as a sudoer), then re-run the deploy:"
    log "  sudo chown -R $(id -un):$(id -gn) $DEPLOY_ROOT"
    head -n 3 "$DEPLOY_STAGING/snapshot.err" | sed 's/^/  /'
    rm -rf "$SNAPSHOT"
    exit 1
fi
log "snapshot at $SNAPSHOT"

# Droplet-only state that rsync must neither overwrite nor --delete. Live
# credential files (.env, *.conf) lead the list; the rest is venvs, build
# output, extracted game data, uploads, logs, and deploy bookkeeping.
RSYNC_EXCLUDES=(
    --exclude=/.git/
    --exclude=/dist/
    --exclude=/.env
    --exclude=/vmangos/run/etc/mangosd.conf
    --exclude=/vmangos/run/etc/realmd.conf
    --exclude=/vmangos/run/etc/*.conf.dist
    --exclude=/docs/rust-migration-evidence/
    --exclude=/.deploy-sha
    --exclude=/.sql-manifest.sha256
    --exclude=/dashboard/venv/
    --exclude=/discord-bot/
    --exclude=/.venv/
    --exclude=/vmangos-rs/target/
    --exclude=/vmangos/build/
    --exclude=/vmangos/run/bin/
    --exclude=/vmangos-database/
    --exclude=/backups/
    --exclude=/dashboard/client_report_uploads/
    --exclude=/dashboard/static/addons/*.zip
    --exclude=*.log
    --exclude=*.Log
)

sync_tree() {
    # $1 = source dir, $2 = dest dir
    rsync -a --delete "${RSYNC_EXCLUDES[@]}" "$1/" "$2/"
}

rollback() {
    log "ROLLBACK: restoring snapshot, venv, and previous binaries"
    sync_tree "$SNAPSHOT" "$DEPLOY_ROOT" || log "WARNING: tree restore had errors"
    # The venv is excluded from the tree sync but lives in the full snapshot,
    # so restore it explicitly: a rebuilt venv is otherwise left behind
    # to crash-loop services that the tree rollback just revived.
    for venv in dashboard/venv; do
        if [ -d "$SNAPSHOT/$venv" ]; then
            rm -rf "$DEPLOY_ROOT/$venv"
            cp -a "$SNAPSHOT/$venv" "$DEPLOY_ROOT/$venv" \
                || log "WARNING: could not restore $venv"
        else
            # No pre-deploy venv: this run created it, so remove it.
            rm -rf "$DEPLOY_ROOT/$venv"
        fi
    done
    for unit_path in "$MANGOSD_PATH" "$REALMD_PATH"; do
        if [ -f "$unit_path.prev" ]; then
            cp -f "$unit_path.prev" "$unit_path" || log "WARNING: could not restore $unit_path"
        fi
    done
    # shellcheck disable=SC2086
    $SYSTEMCTL restart $UNITS || log "WARNING: restart during rollback had errors"
    if HEALTH_TIMEOUT=30 health_check lax; then
        log "rollback verified: units active again"
    else
        log "WARNING: units not all active after rollback — investigate on the droplet"
    fi
    log "rollback restarts issued; snapshot kept at $SNAPSHOT for forensics"
}

health_check() {
    # $1 = "strict" (require online:true) or "lax" (units active only)
    local mode="$1" deadline start now unit body state
    start=$(date +%s)
    deadline=$((start + HEALTH_TIMEOUT))
    while :; do
        local all_active=true
        for unit in $UNITS; do
            # shellcheck disable=SC2086
            if [ "$($SYSTEMCTL is-active "$unit" 2>/dev/null)" != "active" ]; then
                all_active=false
                break
            fi
        done
        if [ "$all_active" = true ] && { [ "$mode" = "lax" ] || {
            body="$(curl -sf --max-time 5 "$HEALTH_URL" 2>/dev/null || true)"
            [ -n "$body" ] && echo "$body" | grep -q '"online": *true';
        }; }; then
            return 0
        fi
        now=$(date +%s)
        if [ "$now" -ge "$deadline" ]; then
            log "health check ($mode) timed out after ${HEALTH_TIMEOUT}s"
            for unit in $UNITS; do
                # shellcheck disable=SC2086
                state=$($SYSTEMCTL is-active "$unit" 2>/dev/null || true)
                log "  $unit: ${state:-unknown}"
            done
            return 1
        fi
        sleep 5
    done
}

# ---------------------------------------------------------------------------
# Sync tree, install binaries, sync venv.
# ---------------------------------------------------------------------------

sync_tree "$DEPLOY_STAGING" "$DEPLOY_ROOT" || { fail "tree sync failed"; rollback; exit 1; }
log "tree synced (excludes protected droplet-only state)"

install_binary() {
    # $1 = staged binary, $2 = install path. The mkdir recreates the parent
    # dir, and the snapshot fallback covers the binary itself: ExecStart may
    # point inside the checkout, where --delete above can remove the old
    # binary (and prune its dir) before the new one lands.
    mkdir -p "$(dirname "$2")"
    if [ -f "$2" ]; then
        cp -f "$2" "$2.prev"
    else
        case "$2" in
            "$DEPLOY_ROOT"/*)
                prev_source="$SNAPSHOT/${2#"$DEPLOY_ROOT"/}"
                if [ -f "$prev_source" ]; then
                    cp -f "$prev_source" "$2.prev"
                fi
                ;;
        esac
    fi
    install -m 0755 "$1" "$2"
}
install_binary "$DEPLOY_STAGING/dist/mangosd" "$MANGOSD_PATH" \
    || { fail "mangosd install failed"; rollback; exit 1; }
install_binary "$DEPLOY_STAGING/dist/realmd" "$REALMD_PATH" \
    || { fail "realmd install failed"; rollback; exit 1; }
log "binaries installed (.prev copies kept)"

# mangosd --version exits before touching the DB, so this safely proves the
# installed binary was built from the deployed commit. (realmd has no
# --version flag, hence existence + executable bit only for it.)
SHORT_SHA="$(printf '%s' "$DEPLOY_SHA" | cut -c1-20)"
if ! "$MANGOSD_PATH" --version 2>/dev/null | grep -q "$SHORT_SHA"; then
    log "ERROR: installed mangosd --version does not contain $SHORT_SHA"
    rollback
    exit 1
fi
log "mangosd --version matches $SHORT_SHA"

sync_venv() {
    # $1 = service dir, $2 = requirements file (relative to checkout root).
    # Probe pip itself, not just its presence: a venv whose checkout moved
    # keeps an executable pip with a stale shebang ("bad interpreter"), and
    # only a rebuild fixes that. (Safe while services run: live processes
    # hold the deleted inodes and the restart below picks up the new venv.)
    local venv="$DEPLOY_ROOT/$1/venv"
    if ! "$venv/bin/pip" --version >/dev/null 2>&1; then
        log "WARNING: $1 venv missing or broken — rebuilding from $2"
        rm -rf "$venv"
        python3 -m venv "$venv" || return 1
    fi
    "$venv/bin/pip" install -q -r "$DEPLOY_ROOT/$2" || return 1
}
sync_venv dashboard dashboard/requirements.txt || { fail "dashboard pip sync failed"; rollback; exit 1; }
log "venv synced"

smoke_imports() {
    # $1 = service dir, $2 = comma-separated third-party modules. A venv
    # rebuild drops anything never pinned in requirements, so prove the
    # imports resolve BEFORE the restart. Third-party modules only: no
    # service code runs, no env needed, no side effects.
    "$DEPLOY_ROOT/$1/venv/bin/python" -c "import $2" || return 1
}
smoke_imports dashboard "waitress, flask, mysql.connector, werkzeug" \
    || { fail "dashboard import smoke test failed"; rollback; exit 1; }
log "import smoke test passed"

# ---------------------------------------------------------------------------
# Restart + verify. From here on, any failure rolls back.
# ---------------------------------------------------------------------------

# shellcheck disable=SC2086
$SYSTEMCTL restart $UNITS || { fail "systemctl restart failed (missing NOPASSWD sudoers?)"; rollback; exit 1; }
log "restarts issued"

if ! health_check strict; then
    rollback
    log "deploy FAILED and was rolled back"
    exit 1
fi

# ---------------------------------------------------------------------------
# Success bookkeeping.
# ---------------------------------------------------------------------------

printf '%s\n' "$DEPLOY_SHA" >"$DEPLOY_ROOT/.deploy-sha"
(cd "$DEPLOY_ROOT/vmangos/sql" && find . -type f | sort | xargs sha256sum) \
    >"$DEPLOY_ROOT/.sql-manifest.sha256" 2>/dev/null || true
rm -rf "$SNAPSHOT"
log "deploy of $DEPLOY_SHA healthy; snapshot removed"
