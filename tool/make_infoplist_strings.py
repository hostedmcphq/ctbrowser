#!/usr/bin/env python3
"""The macOS permission texts in the 13 app languages -> apps/desktop/src-tauri/lproj/<tag>.lproj/InfoPlist.strings.

    python3 -I tool/make_infoplist_strings.py          # write the files
    python3 -I tool/make_infoplist_strings.py --check  # exit 1 when a file is stale

Microphone and speech recognition use the iOS app's texts (apps/ios/CTBrowser/InfoPlist.xcstrings),
which are word for word the desktop's English. The camera text is desktop-only: the iOS one starts
with "Scans QR codes", which the desktop cannot do, so it comes from `camera_usage_desktop` in
apps/desktop/strings (docs/superpowers/specs/2026-12-14-desktop-mas-design.md). The tags are those
of tool/locales.json, which are also the iOS .lproj names. tauri.conf.json copies each file into
Contents/Resources through bundle.macOS.files, so the DMG and the Mac App Store app both get them.
"""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import make_desktop_strings  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
IOS = ROOT / "apps/ios/CTBrowser/InfoPlist.xcstrings"
DESKTOP = ROOT / "apps/desktop/strings"
OUT = ROOT / "apps/desktop/src-tauri/lproj"
LOCALES = json.loads((ROOT / "tool/locales.json").read_text())["locales"]
FROM_IOS = ("NSMicrophoneUsageDescription", "NSSpeechRecognitionUsageDescription")
CAMERA = "camera_usage_desktop"


def strings_for(tag: str) -> dict[str, str]:
    ios = json.loads(IOS.read_text(encoding="utf-8"))["strings"]
    out = {}
    for key in FROM_IOS:
        try:
            out[key] = ios[key]["localizations"][tag]["stringUnit"]["value"]
        except KeyError:
            sys.exit(f"{IOS.name}: {key} has no {tag} text")
    desktop = make_desktop_strings.read(DESKTOP / LOCALES[tag]["folder"] / "strings.xml")
    if CAMERA not in desktop:
        sys.exit(f"apps/desktop/strings/{LOCALES[tag]['folder']}: no {CAMERA}")
    out["NSCameraUsageDescription"] = desktop[CAMERA]
    return out


def render(entries: dict[str, str]) -> str:
    quote = lambda s: s.replace("\\", "\\\\").replace('"', '\\"')
    return "".join(f'"{quote(k)}" = "{quote(v)}";\n' for k, v in sorted(entries.items()))


def files() -> dict[pathlib.Path, str]:
    return {OUT / f"{tag}.lproj" / "InfoPlist.strings": render(strings_for(tag)) for tag in LOCALES}


def main() -> None:
    check = "--check" in sys.argv[1:]
    stale = []
    for path, content in files().items():
        if path.exists() and path.read_text(encoding="utf-8") == content:
            continue
        if check:
            stale.append(str(path.relative_to(ROOT)))
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="utf-8")
    if stale:
        sys.exit("stale, run tool/make_infoplist_strings.py: " + ", ".join(stale))


if __name__ == "__main__":
    main()
