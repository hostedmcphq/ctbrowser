#!/usr/bin/env python3
"""A mobile-v<x.y.z> tag builds only when its versions and release notes are right
(docs/superpowers/specs/2026-12-29-store-release-tags-design.md).

    python3 -I tool/mobile_release.py check mobile-v1.0.7          # exit 1 with each problem
    python3 -I tool/mobile_release.py check mobile-v1.0.7 --warn   # print them, exit 0 (branch dry runs)
    python3 -I tool/mobile_release.py check mobile-v1.0.7 --only android   # or ios: a repeat sends one app

Checked: the tag's version is Android's versionName and the iOS version in apps/ios/project.yml
(the build number from the versionCode formula, docs/06 §16); docs/marketing/mobile-notes-version.txt
names that version; every Play locale has release_notes.txt (1 to 500 characters); every App Store
locale has whats_new_ios.txt (1 to 4000 characters).
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TAG = re.compile(r"mobile-v(\d+)\.(\d+)\.(\d+)")
LIMITS = {"play": ("release_notes.txt", 500), "app-store": ("whats_new_ios.txt", 4000)}
STORES = {"all": ("play", "app-store"), "android": ("play",), "ios": ("app-store",)}


def build_number(version: str) -> str:
    major, minor, patch = map(int, version.split("."))
    return str(100000 + major * 10000 + minor * 100 + patch)


def notes_problems(root: pathlib.Path, only: str = "all") -> list[str]:
    found = []
    for store in STORES[only]:
        name, limit = LIMITS[store]
        folder = root / "docs/marketing" / store
        for loc in sorted(p for p in folder.iterdir() if p.is_dir()) if folder.is_dir() else []:
            f = loc / name
            text = f.read_text(encoding="utf-8").strip() if f.is_file() else ""
            rel = f"docs/marketing/{store}/{loc.name}/{name}"
            if not text:
                found.append(f"{rel}: missing or empty")
            elif len(text) > limit:
                found.append(f"{rel}: {len(text)} characters, {limit} at most")
    return found


def problems(tag: str, root: pathlib.Path = ROOT, only: str = "all") -> list[str]:
    m = TAG.fullmatch(tag)
    if not m:
        return [f"{tag!r} is not a mobile release tag (mobile-v<major>.<minor>.<patch>)"]
    version = ".".join(m.groups())
    found = []
    gradle = (root / "apps/android/app/build.gradle.kts").read_text(encoding="utf-8")
    android = re.search(r'versionName = "([^"]+)"', gradle)
    if only != "ios" and (not android or android.group(1) != version):
        found.append(f"tag {tag} is {version}, apps/android/app/build.gradle.kts versionName is "
                     f"{android.group(1) if android else 'missing'}")
    yml = (root / "apps/ios/project.yml").read_text(encoding="utf-8")
    ios = list(zip(re.findall(r'CFBundleShortVersionString: "([^"]+)"', yml), re.findall(r'CFBundleVersion: "([^"]+)"', yml)))
    want = (version, build_number(version))
    if only != "android" and (len(ios) != 2 or any(v != want for v in ios)):
        found.append(f"apps/ios/project.yml has {ios}, the tag wants {want} for the app and the widget")
    marker = root / "docs/marketing/mobile-notes-version.txt"
    noted = marker.read_text(encoding="utf-8").strip() if marker.is_file() else "missing"
    if noted != version:
        found.append(f"docs/marketing/mobile-notes-version.txt says {noted}: write the notes for {version}, then set it")
    return found + notes_problems(root, only)


def main(argv: list[str], root: pathlib.Path = ROOT) -> int:
    only = (argv[argv.index("--only") + 1:] or [""])[0] if "--only" in argv else "all"
    if len(argv) < 2 or argv[0] != "check" or only not in STORES:
        print(__doc__, file=sys.stderr)
        return 2
    found = problems(argv[1], root, only)
    for p in found:
        print(p, file=sys.stderr)
    if not found:
        version = ".".join(TAG.fullmatch(argv[1]).groups())
        print(f"mobile {version} ({build_number(version)}): versions and notes are right")
        return 0
    return 0 if "--warn" in argv[2:] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
