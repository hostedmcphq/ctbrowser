#!/usr/bin/env python3
"""tool/play.py bundle: what it sends to Play, with Play faked (no network)."""

import argparse
import contextlib
import io
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import play as p  # noqa: E402


class FakePlay:
    def __init__(self):
        self.calls = []

    def edit(self):
        return "E1"

    def call(self, method, url, body=None, data=None, ctype=None):
        self.calls.append((method, url, body, data))
        return {"versionCode": 110007} if "/bundles?" in url else {}

    def finish(self, edit, commit):
        self.calls.append(("FINISH", edit, commit, None))


class Bundle(unittest.TestCase):
    def bundle(self, **kw):
        play = FakePlay()
        with tempfile.TemporaryDirectory() as d:
            aab = pathlib.Path(d) / "app.aab"
            aab.write_bytes(b"AAB")
            args = dict(aab=str(aab), track="production", status="completed", notes=False, commit=False, mapping=None)
            if kw.pop("with_mapping", False):
                mapping = pathlib.Path(d) / "mapping.txt"
                mapping.write_bytes(b"R8 MAP")
                args["mapping"] = str(mapping)
            args.update(kw)
            with contextlib.redirect_stdout(io.StringIO()):
                p.cmd_bundle(play, argparse.Namespace(**args))
        return play.calls

    def test_mapping_goes_into_the_same_edit_for_the_new_version_code(self):
        calls = self.bundle(with_mapping=True)
        up = [c for c in calls if "deobfuscationFiles" in c[1]]
        self.assertEqual(len(up), 1)
        self.assertIn("/edits/E1/apks/110007/deobfuscationFiles/proguard", up[0][1])
        self.assertEqual(up[0][3], b"R8 MAP")
        self.assertLess(calls.index(up[0]), [i for i, c in enumerate(calls) if c[0] == "FINISH"][0])

    def test_no_mapping_sends_none(self):
        self.assertEqual([c for c in self.bundle() if "deobfuscationFiles" in c[1]], [])

    def test_production_completed_track(self):
        put = [c for c in self.bundle() if c[0] == "PUT"][0]
        self.assertTrue(put[1].endswith("/edits/E1/tracks/production"))
        self.assertEqual(put[2]["releases"][0], {"versionCodes": ["110007"], "status": "completed"})


if __name__ == "__main__":
    unittest.main()
