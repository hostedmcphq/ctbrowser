"""tool/make_infoplist_strings.py: the macOS permission texts per language.

Run: python3 -I tool/test_make_infoplist_strings.py (from the repo root).
"""
import json
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import make_infoplist_strings as m  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
KEYS = {"NSCameraUsageDescription", "NSMicrophoneUsageDescription", "NSSpeechRecognitionUsageDescription"}


class Sources(unittest.TestCase):
    def test_microphone_comes_from_ios(self):
        self.assertEqual(m.strings_for("id")["NSMicrophoneUsageDescription"],
                         "Situs yang Anda izinkan dapat memakai mikrofon, misalnya untuk panggilan dan pencarian suara.")

    def test_camera_is_the_desktop_string(self):
        text = m.strings_for("en")["NSCameraUsageDescription"]
        self.assertEqual(text, "Sites you allow can use the camera, for example for video calls.")
        self.assertNotIn("QR", text)

    def test_every_locale_has_three_keys(self):
        tags = json.loads((ROOT / "tool/locales.json").read_text())["locales"]
        self.assertEqual(len(tags), 13)
        for tag in tags:
            entries = m.strings_for(tag)
            self.assertEqual(set(entries), KEYS, tag)
            self.assertTrue(all(v.strip() for v in entries.values()), tag)
            self.assertNotIn("QR", entries["NSCameraUsageDescription"], tag)


class Render(unittest.TestCase):
    def test_render_escapes_quotes_and_backslashes(self):
        self.assertEqual(m.render({"K": 'a "b" \\ c'}), '"K" = "a \\"b\\" \\\\ c";\n')

    def test_render_sorts_keys(self):
        self.assertEqual(m.render({"B": "2", "A": "1"}), '"A" = "1";\n"B" = "2";\n')


class TauriConf(unittest.TestCase):
    def test_tauri_conf_lists_every_file(self):
        conf = json.loads((ROOT / "apps/desktop/src-tauri/tauri.conf.json").read_text())
        files = conf["bundle"]["macOS"]["files"]
        tags = json.loads((ROOT / "tool/locales.json").read_text())["locales"]
        for tag in tags:
            self.assertEqual(files.get(f"Resources/{tag}.lproj/InfoPlist.strings"),
                             f"lproj/{tag}.lproj/InfoPlist.strings", tag)


if __name__ == "__main__":
    unittest.main()
