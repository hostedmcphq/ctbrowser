#!/usr/bin/env python3
"""Tests for tool/msstore_submit.py (no network) and the release notes it sends."""

import json
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import msstore_submit as m  # noqa: E402

LANGS = ["en-us", "ar", "de", "es-419", "fr", "hi", "id", "ja", "ko", "pt-br", "ru", "tr", "vi"]
FORBIDDEN = ["Android", "iPhone", "App Store", "Google Play"]


def whats_new(version="1.0.0", **notes):
    return {"version": version, "notes": {lang: notes.get(lang, f"notes {lang}") for lang in LANGS}}


class Notes(unittest.TestCase):
    def test_notes_need_this_version(self):
        with self.assertRaises(SystemExit):
            m.notes_for(["en-us"], "1.0.1", whats_new("1.0.0"))

    def test_every_store_language_has_notes(self):
        got = m.notes_for(["en-us", "es-mx", "pt-br", "zh-hans"][:3], "1.0.0", whats_new())
        self.assertEqual(got, {"en-us": "notes en-us", "es-mx": "notes es-419", "pt-br": "notes pt-br"})
        with self.assertRaises(SystemExit):
            m.notes_for(["en-us", "nl"], "1.0.0", whats_new())

    def test_the_listing_texts_go_with_the_package(self):
        listings = {lang: {"baseListing": {"title": "CTBrowser", "description": "old", "features": ["old"], "keywords": ["k"]}}
                    for lang in ["en-us", "es-mx"]}
        self.assertEqual(m.put_texts(listings), ["en-us", "es-mx"])
        for lang, folder in [("en-us", "en-us"), ("es-mx", "es-419")]:
            want, got = m.listing.read(m.listing.LISTING / folder), listings[lang]["baseListing"]
            self.assertEqual((got["description"], got["features"]), (want["description"], want["features"]), lang)
            self.assertEqual((got["title"], got["keywords"]), ("CTBrowser", ["k"]), lang)
        # The Store keeps Windows line ends: the same text again is no change.
        listings["en-us"]["baseListing"]["description"] = listings["en-us"]["baseListing"]["description"].replace("\n", "\r\n")
        self.assertEqual(m.put_texts(listings), [])
        with self.assertRaises(SystemExit):
            m.put_texts({"nl": {"baseListing": {}}})

    def test_notes_have_a_limit(self):
        with self.assertRaises(SystemExit):
            m.notes_for(["en-us"], "1.0.0", whats_new(**{"en-us": "x" * 1501}))
        with self.assertRaises(SystemExit):
            m.notes_for(["en-us"], "1.0.0", whats_new(**{"en-us": "  "}))
        self.assertEqual(len(m.notes_for(["en-us"], "1.0.0", whats_new(**{"en-us": "x" * 1500}))["en-us"]), 1500)

    def test_busy_statuses(self):
        for status in ["CommitStarted", "PreProcessing", "Certification", "Release", "Publishing"]:
            self.assertTrue(m.busy(status), status)
        for status in ["PendingCommit", "CommitFailed", "Published", None]:
            self.assertFalse(m.busy(status), status)

    def test_a_draft_is_committed_only_when_it_holds_this_version(self):
        app = {"pendingApplicationSubmission": {"id": "42"}}
        packages = [{"fileName": "CTBrowser-1.0.0-x64-store.msix", "version": "1.0.0.0"}]
        self.assertEqual(m.pending_to_commit(app, "PendingCommit", packages, "1.0.0"), "42")
        with self.assertRaises(SystemExit):
            m.pending_to_commit({}, None, packages, "1.0.0")
        with self.assertRaises(SystemExit):
            m.pending_to_commit(app, "Certification", packages, "1.0.0")
        with self.assertRaises(SystemExit):
            m.pending_to_commit(app, "PendingCommit", packages, "1.0.1")

    def test_a_draft_names_its_new_package_by_file_only(self):
        # What Partner Center answered for desktop-v1.0.1 (31 December 2026): it reads a package's
        # version when the draft is committed, not before.
        app = {"pendingApplicationSubmission": {"id": "42"}}
        old = {"version": "1.0.0.0", "fileName": "CTBrowser-1.0.0-x64-store.msix", "fileStatus": "PendingDelete"}
        new = {"version": None, "fileName": "CTBrowser-1.0.1-x64-store.msix", "fileStatus": "PendingUpload"}
        self.assertEqual(m.pending_to_commit(app, "PendingCommit", [old, new], "1.0.1"), "42")
        for packages, version in (([old, new], "1.0.0"), ([old, new], "1.0.10"), ([old], "1.0.1"),
                                  ([dict(new, fileStatus="PendingDelete")], "1.0.1")):
            with self.assertRaises(SystemExit):
                m.pending_to_commit(app, "PendingCommit", packages, version)

    def test_the_store_not_ready_for_a_new_draft(self):
        # Windows 1.0.0 was in certification when the two-tag release was built (29 December
        # 2026): a busy Store holds back Windows only, with its own exit code, not every store.
        self.assertEqual(m.NOT_READY, 3)
        self.assertIn("no published submission", m.not_ready({}, None))
        published = {"lastPublishedApplicationSubmission": {"id": "1"}}
        self.assertIsNone(m.not_ready(published, None))
        busy = dict(published, pendingApplicationSubmission={"id": "2"})
        self.assertIn("submission 2 (Certification)", m.not_ready(busy, "Certification"))
        self.assertIsNone(m.not_ready(busy, "PendingCommit"))

    def test_whats_new_file_is_complete(self):
        data = json.loads(m.WHATS_NEW.read_text(encoding="utf-8"))
        self.assertRegex(data["version"], r"^\d+\.\d+\.\d+$")
        self.assertEqual(sorted(data["notes"]), sorted(LANGS))
        for lang, text in data["notes"].items():
            self.assertTrue(0 < len(text.strip()) <= 1500, lang)
            for word in FORBIDDEN:
                self.assertNotIn(word, text, lang)


if __name__ == "__main__":
    unittest.main()
