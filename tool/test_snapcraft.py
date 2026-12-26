#!/usr/bin/env python3
"""Checks snap/snapcraft.yaml and the snap's desktop file against the design
(docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md), as text: no YAML library."""

import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
YAML = ROOT / "snap/snapcraft.yaml"
DESKTOP = ROOT / "snap/gui/ctbrowser.desktop"
PLUGS = {"network", "network-bind", "network-status", "home", "removable-media", "audio-playback", "audio-record",
         "camera", "browser-support", "desktop", "wayland", "x11", "opengl"}


def field(text: str, name: str) -> str:
    m = re.search(rf"^{re.escape(name)}:\s*(.+)$", text, re.M)
    return m.group(1).strip() if m else ""


class Snapcraft(unittest.TestCase):
    def setUp(self):
        self.text = YAML.read_text(encoding="utf-8")

    def test_identity(self):
        for name, value in [("name", "ctbrowser"), ("base", "core24"), ("confinement", "strict"),
                            ("grade", "stable"), ("license", "Apache-2.0"), ("adopt-info", "ctbrowser")]:
            self.assertEqual(field(self.text, name), value, name)

    def test_app(self):
        self.assertIn("extensions: [gnome]", self.text)
        self.assertIn("common-id: com.ctbrowser", self.text)
        plugs = re.search(r"^    plugs:\n((?:      - .+\n)+)", self.text, re.M)
        self.assertIsNotNone(plugs)
        found = {re.sub(r"\s*#.*", "", line).strip()[2:] for line in plugs.group(1).splitlines()}
        self.assertEqual(found, PLUGS)

    def test_both_architectures(self):
        for arch in ["amd64", "arm64"]:
            self.assertRegex(self.text, rf"(?m)^  {arch}:$", arch)

    def test_version_and_features_come_from_the_build(self):
        self.assertIn("craftctl set version=", self.text)
        self.assertIn("CT_SNAP_FEATURES", self.text)
        self.assertIn("--no-bundle", self.text)


class Desktop(unittest.TestCase):
    def test_web_addresses_only(self):
        text = DESKTOP.read_text(encoding="utf-8")
        self.assertRegex(text, r"(?m)^MimeType=x-scheme-handler/http;x-scheme-handler/https;$")
        self.assertNotIn("text/html", text)
        self.assertRegex(text, r"(?m)^Exec=ctbrowser %U$")
        self.assertRegex(text, r"(?m)^Categories=Network;WebBrowser;$")
        self.assertTrue((ROOT / "snap/gui/ctbrowser.png").is_file())


class Smoke(unittest.TestCase):
    def test_refuses_to_purge_an_installed_ctbrowser_outside_ci(self):
        import os
        import subprocess
        env = {k: v for k, v in os.environ.items() if k not in ("CI", "CT_SMOKE_ALLOW_PURGE")}
        run = subprocess.run(["bash", str(ROOT / "tool/snap_smoke.sh"), "x.snap"], env=env,
                             capture_output=True, text=True, timeout=30)
        self.assertEqual(run.returncode, 3, run.stdout + run.stderr)
        self.assertIn("removes an installed CTBrowser", run.stdout + run.stderr)


if __name__ == "__main__":
    unittest.main()
