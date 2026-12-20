#!/usr/bin/env python3
"""The search widget's copy of Atkinson Hyperlegible Next with only the letters it shows
(apps/ios/CTBrowserWidget/Localizable.xcstrings): 14 KB less in the zipped app (docs/09 §8.4).
Run it after the widget's words change; QuickActionTests.testWidgetIsEmbedded fails when a letter is missing.

    python3 tool/make_widget_font.py   # needs fonttools
"""
import json
import pathlib

from fontTools import subset
from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
FONT = ROOT / "apps/android/app/src/main/res/font/atkinson_regular.ttf"
WIDGET = ROOT / "apps/ios/CTBrowserWidget"

if __name__ == "__main__":
    words = json.loads((WIDGET / "Localizable.xcstrings").read_text())["strings"]
    letters = {ord(c) for w in words.values() for t in w["localizations"].values() for c in t["stringUnit"]["value"]}
    font = TTFont(FONT)
    options = subset.Options()
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    options.hinting = False
    cut = subset.Subsetter(options)
    cut.populate(unicodes=letters & set(font.getBestCmap()))
    cut.subset(font)
    out = WIDGET / "atkinson_widget.ttf"
    font.save(out)
    print(f"wrote {out.relative_to(ROOT)}: {out.stat().st_size} B")
