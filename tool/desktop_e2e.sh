#!/usr/bin/env bash
# Runs the desktop e2e modes given as arguments (apps/desktop/README.md), each with a hidden
# window, on one data folder; fails if any does not pass. `cache` goes twice: the first run fills
# the store, the second must compile nothing.
#   nice -n 10 tool/desktop_e2e.sh cache cache block cosmetic popup
set -uo pipefail
cd "$(dirname "$0")/../apps/desktop/src-tauri"
cargo build -q --features e2e || exit 1
d=$(mktemp -d); fail=0
for m in "$@"; do
  loc=""; [ "$m" = i18n ] && loc=id-ID
  line=$(CT_DESKTOP_LOCALE=$loc CT_DESKTOP_CHECK=$m CT_DESKTOP_DATA=$d CT_DESKTOP_DOWNLOADS=$d/downloads timeout 300 ./target/debug/ctbrowser 2>/dev/null | grep CT_DESKTOP | tail -1)
  echo "$m: $line"
  case "$m" in
    quit) [ -n "$line" ] || fail=1 ;;
    cache) if [ -z "${filled:-}" ]; then filled=1; [ -n "$line" ] || fail=1
           else echo "$line" | grep -q '"pass":true' || fail=1; fi ;;
    *) echo "$line" | grep -q '"pass":true' || fail=1 ;;
  esac
done
exit $fail
