"""The CTBrowser wordmark as vector paths (docs/decisions/2026-12-07-rebrand-ctbrowser.md §4.2).

"CTBrowser" in Space Grotesk Bold, turned into outlines so no font ships in the app: an Android
vector drawable (black, tinted `ink` by the view) and an iOS template SVG with the same path. The
font is read from the path given (google/fonts, OFL) and never committed. Advances come from the
font; kerning only from a `kern` table, which Space Grotesk does not have.

    .venv/bin/pip install fonttools==4.69.1
    .venv/bin/python -I tool/make_wordmark.py path/to/SpaceGrotesk[wght].ttf
"""

import json
import sys
from pathlib import Path

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

TEXT = "CTBrowser"
WEIGHT = 700
HEIGHT_DP = 22  # the views show it 22 dp (pt) tall
ROOT = Path(__file__).resolve().parent.parent
ANDROID = ROOT / "apps/android/app/src/main/res/drawable/wordmark.xml"
IOS = ROOT / "apps/ios/CTBrowser/Assets.xcassets/Wordmark.imageset"


def number(v: float) -> str:
    s = f"{v:.1f}".rstrip("0").rstrip(".")
    return "0" if s == "-0" else s


def outline(font_path: str) -> tuple[str, float, float]:
    """The path in a y-down box from the ink's top left, and the box's width and height (font units)."""
    font = TTFont(font_path)
    if "fvar" in font:
        font = instantiateVariableFont(font, {"wght": WEIGHT})
    glyphs = font.getGlyphSet()
    cmap = font.getBestCmap()
    names = [cmap[ord(ch)] for ch in TEXT]
    kern = font["kern"].kernTables[0].kernTable if "kern" in font else {}
    placed, x = [], 0
    for i, name in enumerate(names):
        placed.append((name, x))
        x += font["hmtx"][name][0] + (kern.get((name, names[i + 1]), 0) if i + 1 < len(names) else 0)
    bounds = BoundsPen(glyphs)
    for name, dx in placed:
        glyphs[name].draw(TransformPen(bounds, (1, 0, 0, 1, dx, 0)))
    x_min, y_min, x_max, y_max = bounds.bounds
    pen = SVGPathPen(glyphs, ntos=number)
    for name, dx in placed:
        glyphs[name].draw(TransformPen(pen, (1, 0, 0, -1, dx - x_min, y_max)))
    return pen.getCommands(), x_max - x_min, y_max - y_min


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    path, w, h = outline(sys.argv[1])
    width = HEIGHT_DP * w / h
    ANDROID.write_text(f"""<?xml version="1.0" encoding="utf-8"?>
<!-- The CTBrowser wordmark, Space Grotesk Bold as outlines (tool/make_wordmark.py). Tinted `ink`
     by the ImageView; do not edit by hand. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="{number(width)}dp" android:height="{HEIGHT_DP}dp"
    android:viewportWidth="{number(w)}" android:viewportHeight="{number(h)}">
    <path android:fillColor="#FF000000"
        android:pathData="{path}" />
</vector>
""")
    IOS.mkdir(parents=True, exist_ok=True)
    (IOS / "wordmark.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{number(width)}" height="{HEIGHT_DP}" '
        f'viewBox="0 0 {number(w)} {number(h)}"><path fill="#000000" d="{path}"/></svg>\n')
    (IOS / "Contents.json").write_text(json.dumps({
        "images": [{"filename": "wordmark.svg", "idiom": "universal"}],
        "info": {"author": "xcode", "version": 1},
        "properties": {"preserves-vector-representation": True, "template-rendering-intent": "template"},
    }, indent=2) + "\n")
    print(f"wrote {ANDROID.relative_to(ROOT)} and {IOS.relative_to(ROOT)}: {number(width)} × {HEIGHT_DP} dp")
    return 0


if __name__ == "__main__":
    sys.exit(main())
