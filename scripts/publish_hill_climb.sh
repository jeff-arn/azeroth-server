#!/usr/bin/env bash
# Publish hill-climb data (ledger + final report) to the droplet dashboard.
#
# Copies ONLY the two data files into the dashboard's data directory over
# tailnet. No code deploy, no service restart, no writes anywhere else.
# Run by the hill-climb coordinator at run boundaries only — never from
# unattended loops.
#
# Usage:
#   scripts/publish_hill_climb.sh [--ledger PATH] [--report PATH]
#                                 [--dest user@host:dir] [--dry-run]
#
# Defaults can also come from the environment:
#   HILL_CLIMB_LEDGER, HILL_CLIMB_REPORT, HILL_CLIMB_DEST
set -euo pipefail

LEDGER="${HILL_CLIMB_LEDGER:-/tmp/hillclimb-ledger.jsonl}"
REPORT="${HILL_CLIMB_REPORT:-/tmp/hillclimb-report.json}"
DEST="${HILL_CLIMB_DEST:-wow@100.126.96.57:/home/wow/wow-private-server/dashboard/hill_climb_data}"
DRY_RUN=0

while [ $# -gt 0 ]; do
  case "$1" in
    --ledger) LEDGER="$2"; shift 2 ;;
    --report) REPORT="$2"; shift 2 ;;
    --dest) DEST="$2"; shift 2 ;;
    --dry-run) DRY_RUN=1; shift ;;
    -h|--help)
      sed -n '2,/^$/p' "$0" | sed 's/^# \?//'
      exit 0
      ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

for f in "$LEDGER" "$REPORT"; do
  if [ ! -f "$f" ]; then
    echo "missing local file: $f" >&2
    exit 1
  fi
done

HOST="${DEST%%:*}"
DIR="${DEST#*:}"
if [ "$HOST" = "$DEST" ] || [ -z "$DIR" ]; then
  echo "dest must be user@host:/remote/dir, got: $DEST" >&2
  exit 2
fi

echo "ledger: $LEDGER ($(wc -l < "$LEDGER") lines)"
echo "report: $REPORT ($(wc -c < "$REPORT") bytes)"
echo "dest:   $DEST"

if [ "$DRY_RUN" = 1 ]; then
  echo "dry-run: no files copied."
  echo "would run: ssh $HOST mkdir -p $DIR"
  echo "would run: scp $LEDGER $REPORT $DEST/"
  exit 0
fi

ssh "$HOST" "mkdir -p '$DIR'"
scp "$LEDGER" "$REPORT" "$DEST/"
ssh "$HOST" "wc -l '$DIR/hillclimb-ledger.jsonl' && ls -l '$DIR/hillclimb-ledger.jsonl' '$DIR/hillclimb-report.json'"
echo "published."
