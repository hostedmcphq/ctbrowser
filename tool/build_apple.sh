#!/usr/bin/env bash
# Builds the Rust core for iOS as apps/ios/Frameworks/ct_core.xcframework (docs/01 §7.3,
# docs/decisions/2026-12-04-minggu22-ios-spike.md §4.4). Usage: tool/build_apple.sh [debug|release]
# Slices: ios-arm64 (iPhone) and ios-arm64-simulator (Apple silicon Mac). Static library only, so
# no cdylib is linked for iOS. The xcframework is git-ignored and rebuilt by tool/check.sh ios.
set -euo pipefail
cd "$(dirname "$0")/.."
profile="${1:-debug}"
case "$profile" in
  debug) flag=() ; dir=debug ;;
  release) flag=(--release) ; dir=release ;;
  *) echo "usage: tool/build_apple.sh [debug|release]" >&2; exit 2 ;;
esac
export IPHONEOS_DEPLOYMENT_TARGET=17.0   # ADR-30
out=apps/ios/Frameworks/ct_core.xcframework
args=()
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
  (cd rust && cargo rustc --quiet --lib --crate-type staticlib --target "$target" ${flag[@]+"${flag[@]}"})
  args+=(-library "rust/target/$target/$dir/libct_core.a" -headers apps/ios/CtCore/include)
done
rm -rf "$out"
xcodebuild -create-xcframework "${args[@]}" -output "$out" >/dev/null
echo "$out ($profile)"
