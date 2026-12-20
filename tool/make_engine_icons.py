#!/usr/bin/env python3
"""The search engines' marks for the first run and Settings, from tool/engines/*.svg.

    python3 tool/make_engine_icons.py [--check]   # needs fonttools

Each mark stays a vector and costs about a kilobyte: every path is written on a 512 grid with
relative whole numbers, and all of them fill even-odd, so one rule serves every platform.

- Android: apps/android/app/src/main/res/drawable/engine_<id>.xml
- iOS:     apps/ios/CTBrowser/UI/EngineMarks.swift (drawn by EngineMark)
- desktop: apps/desktop/ui/src/engines.ts

The marks belong to their owners and stand only beside the engine they name (NOTICE).
"""

import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

from fontTools.pens.recordingPen import RecordingPen
from fontTools.svgLib.path import parse_path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "tool/engines"
ANDROID = ROOT / "apps/android/app/src/main/res/drawable"
IOS = ROOT / "apps/ios/CTBrowser/UI/EngineMarks.swift"
DESKTOP = ROOT / "apps/desktop/ui/src/engines.ts"
ENGINES = ["duckduckgo", "google", "bing", "startpage", "ecosia", "brave"]
GRID = 512
SVG = "{http://www.w3.org/2000/svg}"


def numbers(values: list[int]) -> str:
    """Whole numbers as SVG path data takes them: a minus sign is separator enough."""
    out = ""
    for v in values:
        out += str(v) if v < 0 or not out else f" {v}"
    return out


def compact(d: str, scale: float) -> str:
    """`d` as relative m, l, c and z on the grid. Each step starts from the rounded point before
    it, so rounding never adds up."""
    pen = RecordingPen()
    parse_path(d, pen)
    out, at, start, last = [], (0, 0), (0, 0), ""
    for op, points in pen.value:
        if op in ("closePath", "endPath"):
            out.append("z")
            at, last = start, "z"
            continue
        to = [(round(x * scale), round(y * scale)) for x, y in points]
        letter = {"moveTo": "m", "lineTo": "l", "curveTo": "c"}[op]
        if letter != "m" and all(p == at for p in to):
            continue  # shorter than the grid
        text = numbers([v for x, y in to for v in (x - at[0], y - at[1])])
        if letter == last:
            out.append(text if text.startswith("-") else " " + text)
        else:
            out.append(letter + text)
        at, last = to[-1], letter
        if letter == "m":
            start = at
    return "".join(out)


def blend(colour: str, opacity: float) -> str:
    """The colour on white at this opacity, so no platform has to blend."""
    parts = [int(colour[i : i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{round(c * opacity + 255 * (1 - opacity)):02x}" for c in parts)


def mark(engine: str) -> list[tuple[str, str]]:
    root = ET.parse(SOURCE / f"{engine}.svg").getroot()
    x, y, w, h = map(float, root.get("viewBox").split())
    if (x, y) != (0, 0) or w != h:
        sys.exit(f"{engine}.svg: the viewBox must be square and start at 0 0")
    layers: list[tuple[str, str]] = []

    def walk(el: ET.Element, fill: str, opacity: float) -> None:
        fill, opacity = el.get("fill", fill), opacity * float(el.get("opacity", 1))
        if el.tag == SVG + "path":
            colour = fill.lower()
            if re.fullmatch(r"#[0-9a-f]{3}", colour):
                colour = "#" + "".join(c * 2 for c in colour[1:])
            if not re.fullmatch(r"#[0-9a-f]{6}", colour):
                sys.exit(f"{engine}.svg: {fill} is not a plain colour")
            layers.append((blend(colour, opacity), compact(el.get("d"), GRID / w)))
        for child in el:
            walk(child, fill, opacity)

    walk(root, "#000000", 1.0)
    return layers


def android(layers: list[tuple[str, str]]) -> str:
    paths = "".join(
        f'    <path android:fillColor="{c.upper()}" android:fillType="evenOdd" android:pathData="{d}"/>\n' for c, d in layers
    )
    return (
        "<!-- Written by tool/make_engine_icons.py. -->\n"
        '<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="24dp" android:height="24dp"'
        f' android:viewportWidth="{GRID}" android:viewportHeight="{GRID}">\n{paths}</vector>\n'
    )


def ios(marks: dict[str, list[tuple[str, str]]]) -> str:
    out = (
        "// Written by tool/make_engine_icons.py.\n\n"
        "extension EngineMark {\n"
        "    /// Each engine's layers from back to front: a colour and a path on a 512 grid.\n"
        "    static let layers: [String: [(Int, String)]] = [\n"
    )
    for engine, layers in marks.items():
        out += f'        "{engine}": [\n'
        out += "".join(f'            (0x{c[1:].upper()}, "{d}"),\n' for c, d in layers)
        out += "        ],\n"
    return out + "    ]\n}\n"


def desktop(marks: dict[str, list[tuple[str, str]]]) -> str:
    out = (
        "// Written by tool/make_engine_icons.py.\n\n"
        "/** Each search engine's mark from back to front: a colour and a path on a 512 grid. */\n"
        "export const ENGINE_MARKS: Record<string, [string, string][]> = {\n"
    )
    for engine, layers in marks.items():
        out += f"  {engine}: [\n"
        out += "".join(f'    ["{c}", "{d}"],\n' for c, d in layers)
        out += "  ],\n"
    return out + "};\n"


def main() -> None:
    marks = {e: mark(e) for e in ENGINES}
    files = {ANDROID / f"engine_{e}.xml": android(layers) for e, layers in marks.items()}
    files[IOS] = ios(marks)
    files[DESKTOP] = desktop(marks)
    check = "--check" in sys.argv[1:]
    stale = [p for p, text in files.items() if not p.exists() or p.read_text() != text]
    if check:
        if stale:
            sys.exit("run tool/make_engine_icons.py: " + ", ".join(str(p.relative_to(ROOT)) for p in stale))
        return
    for p in stale:
        p.write_text(files[p])
    print(f"{len(ENGINES)} marks, {sum(len(d) for m in marks.values() for _, d in m)} characters of paths")


if __name__ == "__main__":
    main()
