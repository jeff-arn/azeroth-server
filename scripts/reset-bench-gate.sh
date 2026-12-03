#!/bin/bash
# Reset the JEF-204 bench gate to its recorded-green DB baseline.
#
# WHY: bench_creature_ai_and_melee (live_ai.rs) and bench_kill_xp_and_level_up
# (live_xp.rs) load the shared fixture character Ruikanis (characters.guid=1)
# straight from the bench DBs. Any external writer that saves that row in a
# non-baseline state reds the gate deterministically on identical engine code:
#   - health=0  -> pillager found but never aggroes (live_ai.rs:396,
#                  AGGRO in_combat=false). Proven on demand 2026-12-01 on
#                  characters_clone (health 0 red / 483 green, all else equal).
#   - character_flags & 0x2000 (ghost) -> perception finds nothing
#                  (live_ai.rs:332, live_xp.rs:391). Proven on demand likewise.
# Writers: native mangosd bench runs (player save on logout/death) and any
# mangosd loopback run that touches guid 1. The Rust suites themselves are
# read-only against the DBs and cannot self-flap (6/6 alternating green runs
# observed on the baseline state).
#
# BASELINE (recorded 2026-12-01, quiesced, all-green):
#   characters.guid=1: Ruikanis, race 1/class 1, level 19, xp 4263, map 0,
#     pos (-10641.1, 1181.13, 34.7032, o 1.5708), health 193, powers 0,
#     online 0, rest_bonus 15975, character_flags 0, extra_flags 2,
#     death_expire_time 1776129718.
#   corpse (player_guid=1): 0 rows. creature_respawn: 0 rows.
#   gameobject_respawn: 0 rows. (mangos world DB has no respawn tables;
#   the two live_* suites use RespawnTimes::default() and never read them,
#   but other suites load them, so the reset clears them too.)
#   character_aura (guid=1): 3 buff rows (71, 976, 2791), no ghost aura;
#   left untouched (the Slice-5 aura load is not what decides ghost state;
#   character_flags does).
#
# S-57C CLOSE-OUT EXTENSION (recorded 2026-12-02, same guid-1 treatment):
#   characters.guid=3 (BOT_Zulrath) and guid=4 (BOT_Morka): map 1,
#     pos 3 (-602.52, -4239.67, 38.72), pos 4 (-618.52, -4223.67, 38.72),
#     online 0. Source: S-57C close-out TWO-CLIENT-SMOKE-PASS LOGIN-OK
#     lines on the 18101 alt-port bench (22.6 yd apart, inside the 25.0
#     ListenRange.Say gate, lib.rs:787 / chat.rs:117). Saved positions
#     walk ~+4/run via the relay + logout save, so later runs red
#     deterministically once past 25 yd — re-pin restores the recorded
#     passing state. Orientation untouched (not recorded, not range-gated).
#   characters.guid=900017 (Campdruid): online 0 only (stale flag left by
#     the killed S-57C Druid gate; blocks re-login until cleared).
#
# GATE USE (run first, quiesced):
#   ./scripts/reset-bench-gate.sh && <cargo test ...>
# The script refuses to run while a mangosd/realmd proc exists, so a live
# external writer can never race the reset. Credentials come from
# vmangos-rs/.env.test (TEST_MYSQL_URL_CHARACTERS) and are never printed.
#
# JEF-204 A/B substrate: clean HEAD leg, then S-41A leg, both after this reset.

set -euo pipefail

# mysql lives under Homebrew on bench machines.
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
ENV_FILE="$PROJECT_DIR/vmangos-rs/.env.test"

if pgrep -x mangosd >/dev/null 2>&1 || pgrep -x realmd >/dev/null 2>&1; then
    echo "RESET-REFUSED: mangosd/realmd running; quiesce first" >&2
    exit 2
fi

if [ ! -f "$ENV_FILE" ]; then
    echo "RESET-REFUSED: $ENV_FILE not found" >&2
    exit 2
fi

CHARS_URL="$(grep '^TEST_MYSQL_URL_CHARACTERS=' "$ENV_FILE" | cut -d= -f2-)"
if [ -z "${CHARS_URL:-}" ]; then
    echo "RESET-REFUSED: TEST_MYSQL_URL_CHARACTERS unset" >&2
    exit 2
fi

run_sql() {
    python3 - "$CHARS_URL" "$1" <<'EOF'
import sys, urllib.parse, subprocess
u = urllib.parse.urlparse(sys.argv[1])
env = dict(__import__('os').environ); env['MYSQL_PWD'] = u.password
r = subprocess.run(['mysql', '-h'+u.hostname, '-P'+str(u.port or 3306),
                    '-u'+u.username, 'characters', '-N', '-e', sys.argv[2]],
                   capture_output=True, text=True, env=env)
sys.stdout.write(r.stdout)
if r.returncode != 0:
    sys.stderr.write('mysql failed\n')
    sys.exit(1)
EOF
}

# --- Reset to baseline (gameplay columns only; audit/money/inventory kept) ---
run_sql "UPDATE characters SET level=19, xp=4263, map=0,
    position_x=-10641.1, position_y=1181.13, position_z=34.7032, orientation=1.5708,
    health=193, power1=0, power2=0, power3=0, power4=0, power5=0, online=0,
    rest_bonus=15975, character_flags=0, extra_flags=2,
    death_expire_time=1776129718 WHERE guid=1;"
run_sql "DELETE FROM corpse WHERE player_guid=1;"
run_sql "DELETE FROM creature_respawn;"
run_sql "DELETE FROM gameobject_respawn;"
# --- S-57C smoke substrate (see header): BOT spawn re-pin + druid flag ---
run_sql "UPDATE characters SET map=1,
    position_x=-602.52, position_y=-4239.67, position_z=38.72, online=0
    WHERE guid=3;"
run_sql "UPDATE characters SET map=1,
    position_x=-618.52, position_y=-4223.67, position_z=38.72, online=0
    WHERE guid=4;"
run_sql "UPDATE characters SET online=0 WHERE guid=900017;"

# --- Verify (fail loudly; never pass a dirty gate) ---
CHECK="$(run_sql "SELECT CONCAT_WS(',', level, xp, health, character_flags, online) FROM characters WHERE guid=1;")"
LEFT="$(run_sql "SELECT (SELECT COUNT(*) FROM corpse WHERE player_guid=1) + (SELECT COUNT(*) FROM creature_respawn) + (SELECT COUNT(*) FROM gameobject_respawn);")"
BOTPOS="$(run_sql "SELECT GROUP_CONCAT(CONCAT(map,':',ROUND(position_x,2),':',ROUND(position_y,2),':',ROUND(position_z,2),':',online) ORDER BY guid SEPARATOR '|') FROM characters WHERE guid IN (3,4);")"
CAMP="$(run_sql "SELECT online FROM characters WHERE guid=900017;")"

fail=0
[ "$CHECK" = "19,4263,193,0,0" ] || { echo "RESET-FAIL: fixture row = $CHECK (want 19,4263,193,0,0)"; fail=1; }
[ "$LEFT" = "0" ] || { echo "RESET-FAIL: leftover rows = $LEFT (want 0)"; fail=1; }
[ "$BOTPOS" = "1:-602.52:-4239.67:38.72:0|1:-618.52:-4223.67:38.72:0" ] || { echo "RESET-FAIL: bot spawn = $BOTPOS"; fail=1; }
[ "$CAMP" = "0" ] || { echo "RESET-FAIL: campdruid online = $CAMP (want 0)"; fail=1; }

if [ "$fail" -ne 0 ]; then exit 1; fi
echo "RESET-PASS: fixture (19,4263,193,0,0), leftovers 0; bots co-located, campdruid offline"
