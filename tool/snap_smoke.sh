#!/bin/bash
# The snap's install test (docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md):
# installs an e2e snap from its file (CT_SNAP_FEATURES=e2e) and runs, inside its confinement,
# the modes that touch the system. Camera and microphone stay disconnected on purpose: the
# permission mode must pass without them. Runs on Linux with snapd; without a display it starts
# Xvfb and openbox itself.
#
#   tool/snap_smoke.sh <ctbrowser.snap>          # MODES="..." to choose; logs in $LOGS
set -uo pipefail
snap=${1:?usage: tool/snap_smoke.sh <snap-file>}
# `snap run` puts the app in a scope of the person's systemd, over their session bus: a bus of
# its own (dbus-run-session) has no systemd and the app never starts. A CI runner has no login
# session, so its user lingers.
uid=$(id -u)
if [ ! -S "/run/user/$uid/bus" ]; then
  sudo loginctl enable-linger "$(id -un)"
  for _ in $(seq 20); do [ -S "/run/user/$uid/bus" ] && break; sleep 1; done
fi
export XDG_RUNTIME_DIR=/run/user/$uid DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$uid/bus
if [ -z "${DISPLAY:-}" ] && [ -z "${CT_SMOKE_X:-}" ]; then
  exec env CT_SMOKE_X=1 xvfb-run -a -s "-screen 0 1600x1000x24" \
    bash -c 'openbox >/dev/null 2>&1 & sleep 1; exec "$0" "$@"' "$0" "$@"
fi
MODES=${MODES:-opened downloads securedns adblock profiles single permission quit}
LOGS=${LOGS:-$HOME/snap-smoke}
mkdir -p "$LOGS"
sudo snap remove --purge ctbrowser >/dev/null 2>&1
sudo snap install --dangerous "$snap" || { echo "install failed"; exit 2; }
snap connections ctbrowser > "$LOGS/connections.txt"
fail=0
for m in $MODES; do
  d="$HOME/snap/ctbrowser/common/e2e-$m"
  rm -rf "$d"; mkdir -p "$d/downloads"
  line=$(CT_DESKTOP_CHECK=$m CT_DESKTOP_DATA=$d CT_DESKTOP_DOWNLOADS=$d/downloads \
    timeout 300 snap run ctbrowser 2>>"$LOGS/$m.log" | grep CT_DESKTOP | tail -1)
  echo "$m: $line"
  case "$m" in
    quit) [ -n "$line" ] || fail=1 ;;
    *) echo "$line" | grep -q '"pass":true' || fail=1 ;;
  esac
done
echo SMOKE_DONE
exit $fail
