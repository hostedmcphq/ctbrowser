#!/usr/bin/env python3
"""Tests for the Mac listing checks in tool/check_listing.py.

    python3 -I tool/test_check_listing.py
"""
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import check_listing  # noqa: E402

GOOD = ("CTBrowser blocks ads on Mac.\n\nAd blocker\n• One\n• Two\n\n"
        "Questions: support@billiongroup.net\n")
PROMO = "Blocks ads before they load. Your history stays on your Mac."


class MacTexts(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        for loc in ("en-US", "id"):
            (self.root / loc).mkdir()
            self.write(loc, "description_mac.txt", GOOD)
            self.write(loc, "promotional_text_mac.txt", PROMO)

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, loc, name, text):
        (self.root / loc / name).write_text(text, encoding="utf-8")

    def problems(self):
        return check_listing.mac_texts(self.root, ["en-US", "id"])

    def test_good_texts_pass(self):
        self.assertEqual(self.problems(), [])

    def test_every_locale_has_both_files(self):
        (self.root / "id" / "promotional_text_mac.txt").unlink()
        (self.root / "id" / "description_mac.txt").unlink()
        got = self.problems()
        self.assertIn("app-store/id/promotional_text_mac.txt: missing", got)
        self.assertIn("app-store/id/description_mac.txt: missing", got)

    def test_description_limit_is_4000(self):
        self.write("id", "description_mac.txt", GOOD.strip() + "x" * (4001 - len(GOOD.strip())))
        self.assertTrue(any("description_mac.txt: 4001 characters, limit 4000" in p for p in self.problems()))

    def test_promotional_text_limit_is_170(self):
        self.write("id", "promotional_text_mac.txt", "x" * 171)
        self.assertIn("app-store/id/promotional_text_mac.txt: 171 characters, limit 170", self.problems())

    def test_no_phone_words(self):
        for word in ("iPhone", "iPad", "Face ID"):
            with self.subTest(word=word):
                self.write("id", "promotional_text_mac.txt", f"Unlock with {word}.")
                self.assertTrue(any(f"'{word}'" in p for p in self.problems()), self.problems())

    def test_macos_is_not_a_phone_word(self):
        self.write("id", "promotional_text_mac.txt", "Drawn by WebKit, built into macOS.")
        self.assertEqual(self.problems(), [])

    def test_bullets_match_english(self):
        self.write("id", "description_mac.txt", GOOD.replace("• Two\n", ""))
        self.assertIn("app-store/id/description_mac.txt: 1 bullets, en-US has 2", self.problems())

    def test_promotional_text_is_one_line(self):
        self.write("id", "promotional_text_mac.txt", PROMO + "\nSecond line")
        self.assertIn("app-store/id/promotional_text_mac.txt: one line, no outer whitespace", self.problems())


if __name__ == "__main__":
    unittest.main()
