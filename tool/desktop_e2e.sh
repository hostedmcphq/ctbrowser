#!/usr/bin/env bash
# Runs the desktop e2e modes given as arguments (apps/desktop/README.md), each with a hidden
# window, on one data folder; fails if any does not pass. `cache` goes twice: the first run fills
# the store, the second must compile nothing.
#   nice -n 10 tool/desktop_e2e.sh cache cache block cosmetic popup
# CT_E2E_SANDBOX=1 runs them inside the App Sandbox, as the Mac App Store build runs: the binary
# goes into "target/e2e-sandbox/CTBrowser e2e.app" (com.ctbrowser.e2e, never com.ctbrowser, whose
# container is the iOS app's on this Mac), signed ad hoc with Entitlements.plist minus the
# profile's keys, plus read-write access to $TMPDIR for the data folder (e2e only).
# CT_E2E_ARCH=x86_64 builds for Intel and runs under Rosetta (the universal app's other half).
set -uo pipefail
cd "$(dirname "$0")/../apps/desktop/src-tauri"
run=()
if [ "${CT_E2E_ARCH:-}" = x86_64 ]; then
  cargo build -q --features e2e --target x86_64-apple-darwin || exit 1
  bin=./target/x86_64-apple-darwin/debug/ctbrowser
  run=(arch -x86_64)
else
  cargo build -q --features e2e || exit 1
  bin=./target/debug/ctbrowser
fi
if [ -n "${CT_E2E_SANDBOX:-}" ]; then
  app="target/e2e-sandbox/CTBrowser e2e.app"
  ent=target/e2e-sandbox/e2e.entitlements
  rm -rf "$app" && mkdir -p "$app/Contents/MacOS" && cp "$bin" "$app/Contents/MacOS/ctbrowser"
  cat >"$app/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>com.ctbrowser.e2e</string>
  <key>CFBundleExecutable</key><string>ctbrowser</string>
  <key>CFBundleName</key><string>CTBrowser e2e</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
</dict>
</plist>
EOF
  cp Entitlements.plist "$ent"
  pb() { /usr/libexec/PlistBuddy -c "$1" "$ent" >/dev/null; }
  pb "Delete :com.apple.application-identifier"
  pb "Delete :com.apple.developer.team-identifier"
  key=":com.apple.security.temporary-exception.files.absolute-path.read-write"
  pb "Add $key array"
  pb "Add $key: string ${TMPDIR%/}/"
  pb "Add $key: string $(cd "${TMPDIR:-/tmp}" && pwd -P)/"
  codesign --force -s - --entitlements "$ent" "$app" 2>/dev/null || exit 1
  bin="$app/Contents/MacOS/ctbrowser"
fi
d=$(mktemp -d); fail=0
for m in "$@"; do
  loc=""; [ "$m" = i18n ] && loc=id-ID
  line=$(CT_DESKTOP_LOCALE=$loc CT_DESKTOP_CHECK=$m CT_DESKTOP_DATA=$d CT_DESKTOP_DOWNLOADS=$d/downloads timeout 300 ${run[@]+"${run[@]}"} "$bin" 2>/dev/null | grep CT_DESKTOP | tail -1)
  echo "$m: $line"
  case "$m" in
    quit) [ -n "$line" ] || fail=1 ;;
    cache) if [ -z "${filled:-}" ]; then filled=1; [ -n "$line" ] || fail=1
           else echo "$line" | grep -q '"pass":true' || fail=1; fi ;;
    *) echo "$line" | grep -q '"pass":true' || fail=1 ;;
  esac
done
exit $fail
