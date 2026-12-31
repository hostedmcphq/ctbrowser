#!/usr/bin/env python3
"""Tests for the Microsoft Store listing (docs/marketing/msstore/<lang>/) and
tool/msstore_listing.py, which fills a listing CSV exported from Partner Center."""

import csv
import io
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import msstore_listing as m  # noqa: E402

LANGS = ["en-us", "ar", "de", "es-419", "fr", "hi", "id", "ja", "ko", "pt-br", "ru", "tr", "vi"]


class Texts(unittest.TestCase):
    def test_every_language_passes_the_store_limits(self):
        self.assertEqual(sorted(p.name for p in m.LISTING.iterdir() if p.is_dir()), sorted(LANGS))
        for lang in LANGS:
            self.assertEqual(m.check(m.LISTING / lang), [], lang)

    def test_same_number_of_features_as_english(self):
        en = len(m.read(m.LISTING / "en-us")["features"])
        for lang in LANGS:
            self.assertEqual(len(m.read(m.LISTING / lang)["features"]), en, lang)

    def test_check_finds_each_problem(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = pathlib.Path(tmp)
            (d / "short_description.txt").write_text("A browser for Android", encoding="utf-8")
            (d / "description.txt").write_text("See https://example.com " + "x" * 10_000, encoding="utf-8")
            (d / "features.txt").write_text("\n".join(["f"] * 21), encoding="utf-8")
            (d / "keywords.txt").write_text("\n".join(["one two three four"] * 6 + ["x" * 31, "eight"]), encoding="utf-8")
            problems = " | ".join(m.check(d))
            for words in ["Android", "URL", "10000", "20 features", "7 keywords", "30 characters", "21 words"]:
                self.assertIn(words, problems)


class Csv(unittest.TestCase):
    def export(self) -> str:
        head = ["Field", "ID", "Type (Type)", "default"] + [("es-mx" if l == "es-419" else l) for l in LANGS]
        fields = ["Title", "ShortDescription", "Description", "ReleaseNotes", "Feature1", "Feature2",
                  "SearchTerm1", "DesktopScreenshot1", "CopyrightTrademarkInformation"]
        rows = [head] + [[f, str(i), "Text", ""] + ["keep"] * len(LANGS) for i, f in enumerate(fields)]
        out = io.StringIO()
        csv.writer(out, lineterminator="\r\n").writerows(rows)
        return out.getvalue()

    def test_csv_fills_texts_and_keeps_other_cells(self):
        with tempfile.TemporaryDirectory() as tmp:
            src, dst = pathlib.Path(tmp, "in.csv"), pathlib.Path(tmp, "out.csv")
            # Bytes, not write_text: on Windows text mode turns the export's \r\n into \r\r\n.
            src.write_bytes(self.export().encode("utf-8-sig"))
            whats_new = json.loads((m.LISTING / "whats-new.json").read_text(encoding="utf-8"))
            m.build(src, dst, whats_new["version"])
            with open(dst, encoding="utf-8-sig", newline="") as fh:
                rows = {r[0]: r for r in csv.reader(fh)}
            head = rows["Field"]
            col = {name: i for i, name in enumerate(head)}
            en = m.read(m.LISTING / "en-us")
            self.assertEqual(rows["Title"][col["en-us"]], "CTBrowser")
            self.assertEqual(rows["Description"][col["en-us"]], en["description"])
            self.assertEqual(rows["Feature1"][col["en-us"]], en["features"][0])
            self.assertEqual(rows["SearchTerm1"][col["ar"]], m.read(m.LISTING / "ar")["keywords"][0])
            self.assertEqual(rows["ShortDescription"][col["es-mx"]],
                             m.read(m.LISTING / "es-419")["short"])
            for lang in ("en-us", "ar"):
                self.assertTrue(whats_new["notes"][lang])
                self.assertEqual(rows["ReleaseNotes"][col[lang]], whats_new["notes"][lang])
            self.assertEqual(rows["DesktopScreenshot1"][col["en-us"]], "keep")
            self.assertEqual(rows["CopyrightTrademarkInformation"][col["ar"]], "keep")


if __name__ == "__main__":
    unittest.main()
