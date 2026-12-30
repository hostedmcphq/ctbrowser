#!/usr/bin/env bash
# Local CI (docs/07 §8). Usage: tool/check.sh [rust] [rust-device] [android] [android-device] [ios] [docs]
# (no argument = rust android docs; rust-device and android-device need an emulator; ios needs
# Xcode and runs the XCTest suite on the iOS simulator only)
set -euo pipefail
cd "$(dirname "$0")/.."
parts=("$@"); [ ${#parts[@]} -eq 0 ] && parts=(rust android docs)

for part in "${parts[@]}"; do
  case "$part" in
    rust)
      (cd rust && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test)
      ;;
    rust-device)
      # The core's tests on an emulator, against Android's bundled SQLite, which leaves out what
      # the core does not use (rust/.cargo/config.toml, docs/09 §8.4). Emulator only.
      : "${ANDROID_SERIAL:?set ANDROID_SERIAL to an emulator, e.g. emulator-5554}"
      case "$ANDROID_SERIAL" in emulator-*) ;; *) echo "rust-device runs on emulators only" >&2; exit 2 ;; esac
      abi=$(adb shell getprop ro.product.cpu.abi | tr -d '\r')
      case "$abi" in
        arm64-v8a) triple=aarch64-linux-android ;;
        x86_64) triple=x86_64-linux-android ;;
        *) echo "emulator ABI $abi is not built" >&2; exit 2 ;;
      esac
      (cd rust && ANDROID_NDK_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/27.0.12077973" \
        cargo ndk -t "$abi" --platform 24 test --no-run -q)
      dir=/data/local/tmp/ct_core_tests
      adb shell "rm -rf $dir && mkdir -p $dir"
      for t in ct_core $(cd rust/tests && ls -- *.rs | sed 's/\.rs$//'); do
        # The newest test executable of each target (cargo-ndk does not print their paths).
        bin=$(ls -t $(find "rust/target/$triple/debug/deps" -maxdepth 1 -type f -perm -u+x -name "$t-*") | head -1)
        adb push -q "$bin" "$dir/$t" >/dev/null
        out=$(adb shell "cd $dir && TMPDIR=$dir ./$t -q 2>&1; echo exit=\$?" | tr -d '\r')
        echo "$t: $(grep 'test result' <<<"$out")"
        grep -qx 'exit=0' <<<"$out" || { echo "$out" >&2; adb shell "rm -rf $dir"; echo "$t failed on $ANDROID_SERIAL" >&2; exit 1; }
      done
      adb shell "rm -rf $dir"
      ;;
    android)
      # JVM unit tests, the release build, and the size budget of docs/09 §8 (arm64 split
      # target 6 MB, hard ceiling 8 MB). Instrumented tests need a device: android-device.
      python3 tool/check_l10n.py
      python3 -I tool/make_engine_icons.py --check   # the search engines' marks, all platforms
      python3 -I tool/make_licenses.py --check   # Settings → About lists every part in the APK
      python3 -I tool/test_mobile_release.py   # a mobile-v tag's versions and notes
      python3 -I tool/test_play.py   # what tool/play.py bundle sends to Play
      (cd apps/android && ./gradlew -q :app:testDevDebugUnitTest :app:lintProdRelease :app:assembleProdRelease)
      for apk in apps/android/app/build/outputs/apk/prod/release/*-arm64-v8a-*.apk; do
        # The budget is the download: the .so is stored uncompressed in the file (docs/09 §8.4).
        size=$(python3 -I tool/size_report.py --download "$apk")
        echo "$(basename "$apk"): download $((size / 1024)) KB"
        [ "$size" -le $((6 * 1024 * 1024)) ] || { echo "over the 6 MB budget (docs/09 §8)" >&2; exit 1; }
        # The release library is ~5 MB unpacked; the dev profile's is ~13 MB (docs/01 §7.3).
        lib=$(unzip -lv "$apk" | awk '/lib\/arm64-v8a\/libct_core.so/ {print $1}')
        [ "${lib:-0}" -gt 0 ] && [ "$lib" -le $((8 * 1024 * 1024)) ] || { echo "libct_core.so is $lib B: not the release build" >&2; exit 1; }
      done
      ;;
    android-device)
      # Emulator only (ANDROID_SERIAL); never a phone with owner data on it.
      : "${ANDROID_SERIAL:?set ANDROID_SERIAL to an emulator, e.g. emulator-5554}"
      case "$ANDROID_SERIAL" in emulator-*) ;; *) echo "android-device runs on emulators only" >&2; exit 2 ;; esac
      (cd apps/android && ./gradlew -q :app:connectedDevDebugAndroidTest)
      ;;
    ios)
      # Simulator only (owner, 4 December 2026). Prints the test counts; fails on any failure.
      python3 -I tool/make_ios_strings.py --check   # text from Android's strings.xml
      python3 -I tool/make_licenses.py --ios --check  # About › Open source licences
      # Android's version and build number (docs/06 §16). CT_VERSION_CHECKED: the mobile release
      # workflow's guard checked the versions against its tag (a branch run lets iOS lag).
      [ -n "${CT_VERSION_CHECKED:-}" ] || python3 -I tool/check_ios_version.py
      tool/build_apple.sh
      # CT_IOS_LOG keeps xcodebuild's log there; CT_IOS_TEST_TIMEOUT (seconds) fails a test that
      # runs longer; CT_IOS_RETRY runs a failed test once more, for a slow runner (the mobile
      # release workflow sets all three).
      log=${CT_IOS_LOG:-$(mktemp)}
      keep=${CT_IOS_LOG:+1}
      limit=()
      [ -z "${CT_IOS_TEST_TIMEOUT:-}" ] || limit=(-test-timeouts-enabled YES
        -default-test-execution-time-allowance "$CT_IOS_TEST_TIMEOUT" -maximum-test-execution-time-allowance "$CT_IOS_TEST_TIMEOUT")
      [ -z "${CT_IOS_RETRY:-}" ] || limit+=(-retry-tests-on-failure -test-iterations 2)
      (cd apps/ios && xcodegen generate --quiet && xcodebuild test -project CTBrowser.xcodeproj \
        -scheme CTBrowser -destination "platform=iOS Simulator,name=${CT_IOS_SIMULATOR:-iPhone 17},OS=${CT_IOS_OS:-27.2}" \
        ${limit[@]+"${limit[@]}"}) \
        >"$log" 2>&1 || { grep -E '\.swift:[0-9]+: error|^Test Case .* failed|error: |\*\* TEST FAILED' "$log" | grep -v -e nw_listener -e ProcessSuspension -e 'RBS assertion' -e AXSupportCommon | head -40 >&2 || true; [ -n "$keep" ] || rm -f "$log"; exit 1; }
      grep -E "^Test Case .*(passed|failed)|Executed [0-9]+ tests?" "$log" | sort -u | tail -20
      [ -n "$keep" ] || rm -f "$log"
      ;;
    desktop)
      # Desktop app (ADR-31): its text from strings.xml, the chrome UI's types and tests, then the Rust side.
      python3 -I tool/test_make_desktop_strings.py
      python3 -I tool/test_make_store_shots.py
      python3 -I tool/make_desktop_strings.py --check
      python3 -I tool/test_make_infoplist_strings.py
      python3 -I tool/make_infoplist_strings.py --check   # macOS permission texts (Info.plist)
      python3 -I tool/test_mas_config.py   # Mac App Store entitlements and config
      python3 -I tool/test_asc_mac.py   # Mac signing, profile and release logic (no network)
      # These run on Windows too, where text files open as cp1252 unless told UTF-8: run them here
      # under an ASCII locale with UTF-8 mode off, so a missing encoding= fails on the Mac as well.
      for t in test_msix_manifest test_msstore_submit test_msstore_listing; do
        PYTHONCOERCECLOCALE=0 LC_ALL=C python3 -X utf8=0 -I "tool/$t.py"
      done   # Microsoft Store manifest, submission and release notes (no network), listing in 13 languages
      python3 -I tool/test_snapcraft.py   # Snap Store package (snap/snapcraft.yaml)
      python3 -I tool/test_release_workflow.py   # store jobs: owner's word, promotion, secret scope
      python3 -I tool/test_mobile_workflow.py   # mobile store jobs: guard, both builds first, secret scope
      python3 -I tool/make_licenses.py --desktop --check
      (cd apps/desktop && npm ci --silent && npm run check --silent && npm test --silent)
      (cd apps/desktop/src-tauri && cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test)
      ;;
    docs)
      python3 -I "$HOME/.claude/skills/project-blueprint/scripts/audit_docs.py" .
      python3 -I tool/check_listing.py   # Play listing texts, docs/marketing/play-listing.md
      python3 -I tool/test_check_listing.py  # the Mac listing checks
      python3 -I tool/check_brand.py     # no word of the old brand (docs/decisions/2026-12-07-rebrand-ctbrowser.md §8)
      ;;
    *) echo "unknown part: $part" >&2; exit 2 ;;
  esac
done
echo "check ok: ${parts[*]}"
