#!/usr/bin/env bash
# Builds the macOS DMG for this Mac's architecture and recompresses it with lzma (ULMO, readable
# from macOS 10.15; the app needs macOS 14), then fails above the 4,000,000 B budget (docs/09 §8.5,
# docs/decisions/2026-12-19-dmg-lzma.md, ADR-34). Usage: tool/build_dmg.sh [target dir].
# CI=true (the default here) keeps Tauri's Finder layout step out of sight.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
budget=4000000
export CARGO_TARGET_DIR=${1:-${CARGO_TARGET_DIR:-$root/apps/desktop/src-tauri/target}}

(cd "$root/apps/desktop" && CI=${CI:-true} cargo tauri build --bundles dmg)

dmg=$(ls -t "$CARGO_TARGET_DIR"/release/bundle/dmg/*.dmg | head -1)
udzo=$(stat -f %z "$dmg")
tmp="${dmg%.dmg}.ulmo.dmg"
rm -f "$tmp"
hdiutil convert "$dmg" -format ULMO -o "$tmp" -quiet
hdiutil verify "$tmp" -quiet
mv -f "$tmp" "$dmg"

size=$(stat -f %z "$dmg")
echo "$dmg: $size B ULMO ($udzo B UDZO), budget $budget B"
if [ "$size" -gt "$budget" ]; then
  echo "DMG over budget by $((size - budget)) B" >&2
  exit 1
fi
