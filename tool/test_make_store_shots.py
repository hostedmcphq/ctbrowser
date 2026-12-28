#!/usr/bin/env python3
"""Tests for tool/make_store_shots.py's desktop layouts: python3 -I tool/test_make_store_shots.py"""
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import make_store_shots as m  # noqa: E402


class WindowsShots(unittest.TestCase):
    def scene(self, d: pathlib.Path) -> pathlib.Path:
        s = d / "1_shield"
        s.mkdir()
        (s / "frames.json").write_text(json.dumps({"window": [1440, 900], "scale": 2, "views": [
            {"name": "page", "x": 0, "y": 80, "w": 1440, "h": 820, "blank": False},
            {"name": "chrome", "x": 0, "y": 0, "w": 1440, "h": 80, "blank": False}]}), encoding="utf-8")
        return s

    def test_the_windows_window_has_no_traffic_lights(self):
        # Windows draws its caption buttons in the chrome webview, so the capture has them already.
        with tempfile.TemporaryDirectory() as d:
            win, height = m.mac_window(self.scene(pathlib.Path(d)), 1080, lights=False)
        self.assertNotIn("lights", win)
        self.assertIn('class="win windows"', win)
        self.assertEqual(height, 675)

    def test_the_mac_window_keeps_its_traffic_lights(self):
        with tempfile.TemporaryDirectory() as d:
            win, _ = m.mac_window(self.scene(pathlib.Path(d)), 1080)
        self.assertIn('<span class="lights">', win)

    def test_each_language_goes_to_its_partner_center_listing_folder(self):
        # The folders of docs/marketing/msstore, one per listing language.
        self.assertEqual(m.windows_dir("en"), "en-us")
        self.assertEqual(m.windows_dir("pt-BR"), "pt-br")
        self.assertEqual(m.windows_dir("es-419"), "es-419")
        self.assertEqual(m.windows_dir("ja"), "ja")
        with self.assertRaises(SystemExit):
            m.windows_dir("xx")


if __name__ == "__main__":
    unittest.main()
