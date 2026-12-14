#!/usr/bin/env bash
# Screen recording for App Review (docs/decisions/2026-12-07-ios-rilis.md §6): the Release build
# (com.ctbrowser) installed fresh on the simulator of tool/ios_store_shots.sh, a warm-up run off
# camera so the filter lists are on the device, then ReviewFlowUITests.testFlow recorded from the
# Home Screen with `simctl io recordVideo`.
#   tool/ios_review_video.sh <out.mp4>
set -euo pipefail
cd "$(dirname "$0")/.."
[ $# -eq 1 ] || { echo "usage: tool/ios_review_video.sh <out.mp4>" >&2; exit 2; }
out=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
sim=${CT_SHOTS_SIMULATOR:-CTBrowser Shots}
udid=$(xcrun simctl list devices available | sed -n "s/^    $sim (\([0-9A-F-]*\)).*/\1/p" | head -1)
[ -n "$udid" ] || { echo "no simulator '$sim' (made by tool/ios_store_shots.sh)" >&2; exit 1; }
xcrun simctl boot "$udid" 2>/dev/null || true
xcrun simctl bootstatus "$udid" -b >/dev/null
xcrun simctl ui "$udid" appearance light
xcrun simctl status_bar "$udid" override --time 9:41 --dataNetwork wifi --wifiMode active --wifiBars 3 \
  --cellularMode active --cellularBars 4 --operatorName '' --batteryState discharging --batteryLevel 100
rec=
trap 'xcrun simctl status_bar "$udid" clear; [ -n "$rec" ] && kill -INT "$rec" 2>/dev/null || true' EXIT

tool/build_apple.sh release
derived=apps/ios/build/review
(cd apps/ios && xcodegen generate --quiet)
xcodebuild build-for-testing -project apps/ios/CTBrowser.xcodeproj -scheme CTBrowserReview -configuration Release \
  -destination "id=$udid" -derivedDataPath "$derived" -only-testing:CTBrowserUITests/ReviewFlowUITests -quiet
xcrun simctl uninstall "$udid" com.ctbrowser 2>/dev/null || true
# One CTBrowser icon on the Home Screen: the dev build of the store screenshots goes too.
xcrun simctl uninstall "$udid" com.ctbrowser.dev 2>/dev/null || true

run() {
  TEST_RUNNER_CT_REVIEW_FLOW=1 xcodebuild test-without-building -project apps/ios/CTBrowser.xcodeproj -scheme CTBrowserReview \
    -configuration Release -destination "id=$udid" -derivedDataPath "$derived" \
    -only-testing:"CTBrowserUITests/ReviewFlowUITests/$1" -testLanguage en -testRegion US
}
run testWarmUp >/dev/null
xcrun simctl io "$udid" recordVideo --codec=h264 --force "$out" >/dev/null 2>&1 &
rec=$!
sleep 2
run testFlow > "${out%.*}.log" 2>&1 || { echo "testFlow failed, see ${out%.*}.log" >&2; exit 1; }
sleep 1
kill -INT "$rec"; wait "$rec" 2>/dev/null || true
rec=
echo "recorded $out"
