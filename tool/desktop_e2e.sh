#!/usr/bin/env bash
# Runs the desktop e2e modes given as arguments (apps/desktop/README.md), each in its own run of
# the app (windows hidden on the Mac), on one data folder; fails if any does not pass. `cache` goes
# twice: the first run fills the store, the second must compile nothing.
#   nice -n 10 tool/desktop_e2e.sh cache cache block cosmetic popup
# CT_E2E_LOGS=<dir> keeps each mode's stderr in <dir>/<mode>.log (otherwise it is dropped).
# Linux: run it under Xvfb (dbus-run-session -- xvfb-run -a tool/desktop_e2e.sh ...).
# CT_E2E_SANDBOX=1 runs them inside the App Sandbox, as the Mac App Store build runs: the binary
# goes into "target/e2e-sandbox/CTBrowser e2e.app" (com.ctbrowser.e2e, never com.ctbrowser, whose
# container is the iOS app's on this Mac) with the app's Info.plist, signed ad hoc with Entitlements.plist minus the
# profile's keys, plus read-write access to $TMPDIR for the data folder (e2e only).
# CT_E2E_ARCH=x86_64 builds for Intel and runs under Rosetta (the universal app's other half).
set -uo pipefail
cd "$(dirname "$0")/../apps/desktop/src-tauri"
(cd .. && npm run build --silent) || exit 1   # build/ui, which the binary carries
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
  # The app's own Info.plist (ATS, usage texts, document types), with the e2e bundle's identity.
  plist="$app/Contents/Info.plist"
  cp Info.plist "$plist"
  for kv in "CFBundleIdentifier com.ctbrowser.e2e" "CFBundleExecutable ctbrowser" "CFBundleName CTBrowser e2e" \
            "CFBundlePackageType APPL" "LSMinimumSystemVersion 14.0"; do
    /usr/libexec/PlistBuddy -c "Delete :${kv%% *}" "$plist" >/dev/null 2>&1
    /usr/libexec/PlistBuddy -c "Add :${kv%% *} string ${kv#* }" "$plist" >/dev/null || exit 1
  done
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
# Windows: the downloads folder as the system writes it. Git Bash would hand over C:/.../downloads, and
# WebView2 fails a download whose path has forward slashes; the app's own folder never has them.
downloads=$d/downloads; command -v cygpath >/dev/null && downloads="$(cygpath -wl "$d")\\downloads"
# Linux: the app's and WebKitGTK's own folders follow XDG; this run keeps them in its data folder.
xdg=(); [ "$(uname)" = Linux ] && xdg=(XDG_DATA_HOME="$d/xdg/data" XDG_CACHE_HOME="$d/xdg/cache" XDG_CONFIG_HOME="$d/xdg/config")
# A server with a certificate nobody trusts, for `status` (CT_E2E_TLS, its port); where openssl is.
case " $* " in *" status "*)
  port=$("$(command -v python3 || command -v python)" -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
  if openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=e2e -keyout "$d/tls.key" -out "$d/tls.pem" >/dev/null 2>&1; then
    openssl s_server -accept "$port" -www -quiet -key "$d/tls.key" -cert "$d/tls.pem" </dev/null >/dev/null 2>&1 &
    trap "kill $! 2>/dev/null" EXIT
    export CT_E2E_TLS=$port
  fi ;;
esac
for m in "$@"; do
  loc=""; [ "$m" = i18n ] && loc=id-ID
  err=/dev/null; [ -n "${CT_E2E_LOGS:-}" ] && mkdir -p "$CT_E2E_LOGS" && err="$CT_E2E_LOGS/$m.log"
  line=$(env ${xdg[@]+"${xdg[@]}"} CT_DESKTOP_LOCALE=$loc CT_DESKTOP_CHECK=$m CT_DESKTOP_DATA=$d CT_DESKTOP_DOWNLOADS="$downloads" timeout 300 ${run[@]+"${run[@]}"} "$bin" 2>>"$err" | grep CT_DESKTOP | tail -1)
  echo "$m: $line"
  case "$m" in
    quit) [ -n "$line" ] || fail=1 ;;
    cache) if [ -z "${filled:-}" ]; then filled=1; [ -n "$line" ] || fail=1
           else echo "$line" | grep -q '"pass":true' || fail=1; fi ;;
    *) echo "$line" | grep -q '"pass":true' || fail=1 ;;
  esac
done
exit $fail
