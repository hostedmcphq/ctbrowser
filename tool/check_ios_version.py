"""The iOS app and widget carry Android's version: versionName, and as build number the
versionCode from the same formula (docs/06 §16: 100000 + major×10000 + minor×100 + patch).
Owner, 19 December 2026: iOS builds follow Android's numbers instead of counting 1, 2, 3."""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def android_version(gradle: str) -> tuple[str, str]:
    major, minor, patch = map(int, re.search(r'versionName = "(\d+)\.(\d+)\.(\d+)"', gradle).groups())
    return f"{major}.{minor}.{patch}", str(100000 + major * 10000 + minor * 100 + patch)


def main() -> int:
    want = android_version((ROOT / "apps/android/app/build.gradle.kts").read_text(encoding="utf-8"))
    yml = (ROOT / "apps/ios/project.yml").read_text(encoding="utf-8")
    got = list(zip(re.findall(r'CFBundleShortVersionString: "([^"]+)"', yml),
                   re.findall(r'CFBundleVersion: "([^"]+)"', yml)))
    if len(got) != 2 or any(g != want for g in got):
        print(f"check_ios_version: apps/ios/project.yml has {got}; Android's version is {want}", file=sys.stderr)
        return 1
    print(f"ios version {want[0]} ({want[1]}) as Android")
    return 0


if __name__ == "__main__":
    sys.exit(main())
