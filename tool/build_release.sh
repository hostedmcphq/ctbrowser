#!/usr/bin/env bash
# Release build with the size report (docs/06 §13.3). Usage: tool/build_release.sh [apk|aab|all]
set -euo pipefail
cd "$(dirname "$0")/.."
what="${1:-all}"
out=apps/android/app/build/outputs
version=$(sed -n 's/.*versionName = "\([^"]*\)".*/\1/p' apps/android/app/build.gradle.kts)

if [ "$what" = apk ] || [ "$what" = all ]; then
  (cd apps/android && ./gradlew -q :app:assembleProdRelease)
  python3 -I tool/size_report.py "$out/apk/prod/release/"
fi
if [ "$what" = aab ] || [ "$what" = all ]; then
  (cd apps/android && ./gradlew -q :app:bundleProdRelease)
  ls -l "$out/bundle/prodRelease/"*.aab
fi
echo "R8 mapping for $version: $out/mapping/prodRelease/mapping.txt (keep a copy in ~/.config/ctbrowser/mapping/$version/)"
