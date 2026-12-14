#!/usr/bin/env bash
# Mac App Store screenshots, raw (docs/marketing/store-shots.md): the desktop e2e mode `shots` once
# per language, in a hidden 1440×900 window with the real filter lists and the demo news site.
# WebKit's own snapshot of each webview at 2×, never a capture of the screen.
#   tool/mac_store_shots.sh <raw dir> [lang ...]     # langs: the "app" values of store-shots.json
# Then: python3 -I tool/make_store_shots.py <raw dir> --mac --brand-font <SpaceGrotesk[wght].ttf>
# It needs the network; each language runs on a fresh data folder.
set -uo pipefail
raw=$(cd "${1:?usage: tool/mac_store_shots.sh <raw dir> [lang ...]}" && pwd) || exit 1
shift
langs=("$@")
[ ${#langs[@]} -gt 0 ] || langs=(en id es-419 pt-BR de fr ru tr ja ko hi vi ar)
cd "$(dirname "$0")/../apps/desktop/src-tauri" || exit 1
cargo build -q --features e2e || exit 1
fail=0
for lang in "${langs[@]}"; do
  rm -rf "${raw:?}/$lang" && mkdir -p "$raw/$lang"
  d=$(mktemp -d)
  line=$(CT_DESKTOP_CHECK=shots CT_DESKTOP_SHOTS="$raw/$lang" CT_DESKTOP_LOCALE="$lang" CT_DESKTOP_DATA="$d" \
    CT_DESKTOP_DOWNLOADS="$d/downloads" timeout 300 ./target/debug/ctbrowser 2>/dev/null | grep CT_DESKTOP | tail -1)
  rm -rf "$d"
  echo "$lang: $(echo "$line" | grep -o '"pass":[a-z]*\|"blocked":[0-9]*' | tr '\n' ' ')"
  echo "$line" | grep -q '"pass":true' || fail=1
done
exit $fail
