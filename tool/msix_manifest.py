#!/usr/bin/env python3
"""Writes the Microsoft Store package's manifest with its version
(docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md).

    python3 tool/msix_manifest.py <version> <out-file>

<version> is the release's x.y.z (from the tag desktop-v<x.y.z>); the package
takes x.y.z.0, the four parts the Store asks for. The identity comes from
apps/desktop/src-tauri/msix/identity.json (the Partner Center reservation).
"""

import json
import pathlib
import re
import sys
from xml.sax.saxutils import escape

ROOT = pathlib.Path(__file__).resolve().parent.parent
MSIX = ROOT / "apps/desktop/src-tauri/msix"


def msix_version(version: str) -> str:
    """x.y.z → x.y.z.0; each part 0–65535."""
    if not re.fullmatch(r"\d+\.\d+\.\d+", version) or any(int(p) > 65535 for p in version.split(".")):
        raise ValueError(f"not x.y.z: {version!r}")
    return f"{version}.0"


def render(version: str, identity: dict) -> str:
    text = (MSIX / "AppxManifest.xml").read_text(encoding="utf-8")
    values = {
        "NAME": identity["name"],
        "PUBLISHER": identity["publisher"],
        "PUBLISHER_DISPLAY": identity["publisherDisplayName"],
        "VERSION": msix_version(version),
    }
    for key, value in values.items():
        text = text.replace("{{" + key + "}}", escape(value, {'"': "&quot;"}))
    return text


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    identity = json.loads((MSIX / "identity.json").read_text(encoding="utf-8"))
    pathlib.Path(argv[2]).write_text(render(argv[1], identity), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
