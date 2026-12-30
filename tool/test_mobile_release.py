#!/usr/bin/env python3
"""tool/mobile_release.py: a mobile-v tag builds only when its versions and notes are right
(docs/superpowers/specs/2026-12-29-store-release-tags-design.md)."""

import contextlib
import io
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import mobile_release as m  # noqa: E402


def tree(d: pathlib.Path, android="1.0.7", ios=("1.0.7", "110007"), notes="1.0.7",
         play=("en-US", "id"), app_store=("en-US", "id")) -> pathlib.Path:
    (d / "apps/android/app").mkdir(parents=True)
    (d / "apps/android/app/build.gradle.kts").write_text(f'        versionName = "{android}"\n')
    (d / "apps/ios").mkdir(parents=True)
    (d / "apps/ios/project.yml").write_text(
        "".join(f'        CFBundleShortVersionString: "{ios[0]}"\n        CFBundleVersion: "{ios[1]}"\n' for _ in range(2)))
    (d / "docs/marketing").mkdir(parents=True)
    (d / "docs/marketing/mobile-notes-version.txt").write_text(notes + "\n")
    for loc in play:
        (d / "docs/marketing/play" / loc).mkdir(parents=True)
        (d / "docs/marketing/play" / loc / "release_notes.txt").write_text("The address bar at the bottom.\n")
    for loc in app_store:
        (d / "docs/marketing/app-store" / loc).mkdir(parents=True)
        (d / "docs/marketing/app-store" / loc / "whats_new_ios.txt").write_text("The address bar at the bottom.\n")
    return d


class Problems(unittest.TestCase):
    def check(self, tag="mobile-v1.0.7", only="all", **kw):
        with tempfile.TemporaryDirectory() as d:
            root = tree(pathlib.Path(d), **kw)
            self.root_hook(root)
            return m.problems(tag, root, only)

    def root_hook(self, root):
        pass

    def test_everything_right(self):
        self.assertEqual(self.check(), [])

    def test_not_a_mobile_tag(self):
        self.assertTrue(any("desktop-v1.0.7" in p for p in self.check("desktop-v1.0.7")))

    def test_tag_differs_from_android(self):
        found = self.check(android="1.0.6")
        self.assertTrue(any("1.0.6" in p and "1.0.7" in p for p in found), found)

    def test_ios_differs_from_android(self):
        found = self.check(ios=("1.0.5", "110005"))
        self.assertTrue(any("project.yml" in p for p in found), found)

    def test_notes_written_for_another_version(self):
        found = self.check(notes="1.0.6")
        self.assertTrue(any("mobile-notes-version.txt" in p and "1.0.6" in p for p in found), found)

    def test_play_notes_missing_empty_or_too_long(self):
        def hook(root):
            (root / "docs/marketing/play/id/release_notes.txt").unlink()
            (root / "docs/marketing/play/fr-FR").mkdir()
            (root / "docs/marketing/play/fr-FR/release_notes.txt").write_text("  \n")
            (root / "docs/marketing/play/ja-JP").mkdir()
            (root / "docs/marketing/play/ja-JP/release_notes.txt").write_text("x" * 501)
        self.root_hook = hook
        found = self.check()
        for loc in ("id", "fr-FR", "ja-JP"):
            self.assertTrue(any(f"play/{loc}" in p for p in found), (loc, found))
        self.assertFalse(any("play/en-US" in p for p in found), found)

    def test_app_store_locale_without_ios_notes(self):
        def hook(root):
            (root / "docs/marketing/app-store/en-GB").mkdir()
        self.root_hook = hook
        found = self.check()
        self.assertTrue(any("app-store/en-GB" in p and "whats_new_ios.txt" in p for p in found), found)


    def test_one_app_needs_only_its_own_version_and_notes(self):
        # A repeat on the tag sends one app: iOS may wait for its review while Android moves on.
        def hook(root):
            (root / "docs/marketing/app-store/en-GB").mkdir()
        self.root_hook = hook
        old_ios = {"ios": ("1.0.5", "110005")}
        self.assertEqual(self.check(only="android", **old_ios), [])
        self.assertEqual(len(self.check(only="ios", **old_ios)), 2)
        self.assertEqual(len(self.check(only="all", **old_ios)), 2)

    def test_android_alone_is_still_checked(self):
        found = self.check(only="android", android="1.0.6", notes="1.0.6", play=("en-US", "id"))
        self.assertTrue(any("versionName" in p for p in found), found)
        self.assertTrue(any("mobile-notes-version.txt" in p for p in found), found)

    def test_ios_alone_does_not_need_plays_notes(self):
        def hook(root):
            (root / "docs/marketing/play/id/release_notes.txt").unlink()
        self.root_hook = hook
        self.assertEqual(self.check(only="ios"), [])


class Cli(unittest.TestCase):
    def run_cli(self, args, root):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            code = m.main(args, root)
        return code, out.getvalue()

    def test_problems_stop_the_run_unless_warned(self):
        with tempfile.TemporaryDirectory() as d:
            root = tree(pathlib.Path(d), notes="1.0.6")
            self.assertEqual(self.run_cli(["check", "mobile-v1.0.7"], root)[0], 1)
            code, text = self.run_cli(["check", "mobile-v1.0.7", "--warn"], root)
            self.assertEqual(code, 0)
            self.assertIn("mobile-notes-version.txt", text)

    def test_only_takes_an_app_or_all(self):
        with tempfile.TemporaryDirectory() as d:
            root = tree(pathlib.Path(d), ios=("1.0.5", "110005"))
            self.assertEqual(self.run_cli(["check", "mobile-v1.0.7", "--only", "android"], root)[0], 0)
            self.assertEqual(self.run_cli(["check", "mobile-v1.0.7", "--only", "all"], root)[0], 1)
            self.assertEqual(self.run_cli(["check", "mobile-v1.0.7", "--only", "mac"], root)[0], 2)
            self.assertEqual(self.run_cli(["check", "mobile-v1.0.7", "--only"], root)[0], 2)

    def test_good_tag_prints_its_version(self):
        with tempfile.TemporaryDirectory() as d:
            code, text = self.run_cli(["check", "mobile-v1.0.7"], tree(pathlib.Path(d)))
        self.assertEqual(code, 0)
        self.assertIn("1.0.7 (110007)", text)


if __name__ == "__main__":
    unittest.main()
