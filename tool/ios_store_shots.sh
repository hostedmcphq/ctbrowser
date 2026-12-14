#!/usr/bin/env bash
# App Store screenshots, raw (docs/marketing/store-shots.md): StoreShotsTests once per language on
# the 6.9" iPhone simulator; this script takes each picture with `simctl io screenshot` when the
# test asks (a <name>.ready file), so the status bar is the simulator's, set to 9:41 and full.
#   tool/ios_store_shots.sh <raw dir> [lang ...]     # langs: the "app" values of store-shots.json
#   CT_SHOTS_DUO=1 tool/ios_store_shots.sh <raw dir> [lang ...]
#     iPhone Duo: the same scenes on its outer screen (closed, 1398×2034) and its inner screen
#     (open, 2007×2853), written to <raw>/<lang>/duo_outer and duo_inner. The fold is the power of
#     each screen (`simctl io screenConfig`); the Duo needs its own iOS 27.2 runtime.
# Then: python3 -I tool/make_store_shots.py <raw dir> --ios --brand-font <SpaceGrotesk[wght].ttf>
# Simulator only; it needs the network (the demo site and the real filter lists).
set -euo pipefail
cd "$(dirname "$0")/.."
[ $# -ge 1 ] || { sed -n 2,7p "$0" >&2; exit 2; }
mkdir -p "$1"
raw=$(cd "$1" && pwd)
shift
if [ $# -gt 0 ]; then langs=("$@"); else
  # shellcheck disable=SC2207
  langs=($(python3 -I -c 'import json; print(" ".join(v["app"] for k, v in json.load(open("docs/marketing/store-shots.json")).items() if not k.startswith("_")))'))
fi
# A simulator of its own: other apps on a shared one can come to the front during a run (another
# app's permission prompt covered the pictures on 7 December 2026). Made once, kept for the next run.
os=${CT_IOS_OS:-27.2}
if [ -n "${CT_SHOTS_DUO:-}" ]; then
  sim=${CT_SHOTS_SIMULATOR:-CTBrowser Shots Duo}
  devtype=com.apple.CoreSimulator.SimDeviceType.iPhone-Duo
  runtime="com.apple.CoreSimulator.SimRuntime.iOS-${os//./-}-iPhone19-4"
  folds=(outer inner)
else
  sim=${CT_SHOTS_SIMULATOR:-CTBrowser Shots}
  devtype=com.apple.CoreSimulator.SimDeviceType.iPhone-18-Pro-Max
  runtime="com.apple.CoreSimulator.SimRuntime.iOS-${os//./-}"
  folds=(phone)
fi
if ! xcrun simctl list devices available | grep -q "^    $sim ("; then
  xcrun simctl create "$sim" "$devtype" "$runtime" >/dev/null
fi
udid=$(xcrun simctl list devices available -j | python3 -I -c '
import json, sys
name, os_ = sys.argv[1], sys.argv[2]
for runtime, devices in json.load(sys.stdin)["devices"].items():
    if "iOS-" + os_.replace(".", "-") in runtime:
        for d in devices:
            if d["name"] == name: print(d["udid"]); sys.exit()
sys.exit("no simulator " + name + " on iOS " + os_)' "$sim" "$os")
xcrun simctl boot "$udid" 2>/dev/null || true
xcrun simctl bootstatus "$udid" -b >/dev/null
# The status bar follows the simulator's own region (a copy of the Mac's), not the app's language:
# en_US shows "9:41" in every set. A changed region needs a restart.
if [ "$(xcrun simctl spawn "$udid" defaults read -g AppleLocale 2>/dev/null)" != en_US ]; then
  xcrun simctl spawn "$udid" defaults write -g AppleLocale -string en_US
  xcrun simctl spawn "$udid" defaults write -g AppleLanguages -array en
  xcrun simctl shutdown "$udid"
  xcrun simctl boot "$udid"
  xcrun simctl bootstatus "$udid" -b >/dev/null
fi
xcrun simctl ui "$udid" appearance light
xcrun simctl status_bar "$udid" override --time 9:41 --dataNetwork wifi --wifiMode active --wifiBars 3 \
  --cellularMode active --cellularBars 4 --operatorName '' --batteryState discharging --batteryLevel 100
trap 'xcrun simctl status_bar "$udid" clear; [ -n "${snap:-}" ] && kill "$snap" 2>/dev/null || true' EXIT

tool/build_apple.sh
derived=apps/ios/build/shots
(cd apps/ios && xcodegen generate --quiet)
xcodebuild build-for-testing -project apps/ios/CTBrowser.xcodeproj -scheme CTBrowser -destination "id=$udid" \
  -derivedDataPath "$derived" -quiet

# The Duo's screens by size: the outer one is 1398 wide, the inner one 2007 (portrait).
screen() {
  xcrun simctl io "$udid" enumerate 2>/dev/null | python3 -I -c '
import sys
want, uuid, cls = sys.argv[1], None, None
for line in sys.stdin:
    line = line.strip()
    if line.startswith("UUID:"): uuid = line.split()[-1]
    elif line.startswith("Display class:"): cls = line.split()[-1]
    elif line.startswith("Default width:") and line.split()[-1] == want and cls == "0": print(uuid); break' "$1"
}

region() {  # the region shown with each language
  case "$1" in
    en) echo US ;; id) echo ID ;; es-419) echo MX ;; pt-BR) echo BR ;; de) echo DE ;; fr) echo FR ;; ru) echo RU ;;
    tr) echo TR ;; ja) echo JP ;; ko) echo KR ;; hi) echo IN ;; vi) echo VN ;; ar) echo SA ;; *) echo US ;;
  esac
}

for lang in "${langs[@]}"; do
 for fold in "${folds[@]}"; do
  display=()
  out="$raw/$lang"
  if [ "$fold" != phone ]; then
    outer=$(screen 1398); inner=$(screen 2007)
    [ -n "$outer" ] && [ -n "$inner" ] || { echo "no Duo screens found" >&2; exit 1; }
    on=$outer; off=$inner; [ "$fold" = inner ] && { on=$inner; off=$outer; }
    xcrun simctl io "$udid" screenConfig --display="$on" power on
    xcrun simctl io "$udid" screenConfig --display="$off" power off
    sleep 2
    display=(--display="$on")
    out="$raw/$lang/duo_$fold"
  fi
  rm -rf "${out:?}"
  mkdir -p "$out"
  (while true; do
    for ready in "$out"/*.ready; do
      [ -e "$ready" ] || continue
      name=$(basename "$ready" .ready)
      xcrun simctl io "$udid" screenshot ${display[@]+"${display[@]}"} --type=png "$out/$name.tmp" >/dev/null 2>&1 && mv "$out/$name.tmp" "$out/$name.png"
      rm -f "$ready"
    done
    sleep 0.3
  done) &
  snap=$!
  log="$out/test.log"
  if TEST_RUNNER_CT_STORE_SHOTS="$out" xcodebuild test-without-building -project apps/ios/CTBrowser.xcodeproj -scheme CTBrowser \
      -destination "id=$udid" -derivedDataPath "$derived" -only-testing:CTBrowserTests/StoreShotsTests \
      -testLanguage "$lang" -testRegion "$(region "$lang")" >"$log" 2>&1; then
    rm -f "$log"
    echo "  $lang ${fold}: $(ls "$out" | grep -c '\.png$') pictures"
  else
    grep -E 'error|failed|Skipped' "$log" | head -5 >&2
    echo "  $lang: failed, see $log" >&2
  fi
  kill "$snap" 2>/dev/null || true
  snap=
 done
done
echo "raw screenshots in $raw"
