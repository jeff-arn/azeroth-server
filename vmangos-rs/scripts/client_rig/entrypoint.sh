#!/bin/bash
# Start the virtual display, then run the requested command.
set -eu

RESOLUTION="${RIG_RESOLUTION:-1024x768x24}"

if ! xdpyinfo -display "$DISPLAY" >/dev/null 2>&1; then
  Xvfb "$DISPLAY" -screen 0 "$RESOLUTION" -ac &
  for _ in $(seq 1 50); do
    if xdpyinfo -display "$DISPLAY" >/dev/null 2>&1; then
      break
    fi
    sleep 0.2
  done
fi

exec "$@"
