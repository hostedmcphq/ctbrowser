#!/usr/bin/env python3
"""Tests for tool/msix_manifest.py: the Microsoft Store package's manifest
(docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md)."""

import json
import pathlib
import sys
import unittest
import xml.etree.ElementTree as ET

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import msix_manifest as m  # noqa: E402

NS = {
    "f": "http://schemas.microsoft.com/appx/manifest/foundation/windows10",
    "uap": "http://schemas.microsoft.com/appx/manifest/uap/windows10",
    "uap3": "http://schemas.microsoft.com/appx/manifest/uap/windows10/3",
    "uap5": "http://schemas.microsoft.com/appx/manifest/uap/windows10/5",
    "rescap": "http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities",
}
IDENTITY = {
    "name": "1382PTBILLIONJAYAGROUP.CTBrowser",
    "publisher": "CN=AD0EE839-9334-4472-ADA4-13297DF912A6",
    "publisherDisplayName": "PT BILLION JAYA GROUP",
}


def rendered(version: str = "1.0.0") -> ET.Element:
    return ET.fromstring(m.render(version, IDENTITY))


class Version(unittest.TestCase):
    def test_version_has_four_parts(self):
        self.assertEqual(m.msix_version("1.0.0"), "1.0.0.0")
        self.assertEqual(m.msix_version("2.13.65535"), "2.13.65535.0")
        for bad in ["1.0", "1.0.0.1", "a.b.c", "70000.0.0", "", "1..0"]:
            with self.assertRaises(ValueError, msg=bad):
                m.msix_version(bad)


class Manifest(unittest.TestCase):
    def test_identity_and_device_family(self):
        root = rendered("1.2.3")
        identity = root.find("f:Identity", NS)
        self.assertEqual(identity.get("Name"), IDENTITY["name"])
        self.assertEqual(identity.get("Publisher"), IDENTITY["publisher"])
        self.assertEqual(identity.get("Version"), "1.2.3.0")
        self.assertEqual(identity.get("ProcessorArchitecture"), "x64")
        family = root.find("f:Dependencies/f:TargetDeviceFamily", NS)
        self.assertEqual(family.get("Name"), "Windows.Desktop")
        self.assertEqual(family.get("MinVersion"), "10.0.19041.0")
        self.assertEqual(root.find("f:Properties/f:PublisherDisplayName", NS).text, IDENTITY["publisherDisplayName"])

    def test_capabilities(self):
        caps = rendered().find("f:Capabilities", NS)
        names = {c.get("Name") for c in caps}
        self.assertEqual(names, {"runFullTrust", "internetClient", "internetClientServer",
                                 "privateNetworkClientServer", "webcam", "microphone"})
        self.assertIsNotNone(caps.find("rescap:Capability[@Name='runFullTrust']", NS))
        self.assertIsNotNone(caps.find("f:DeviceCapability[@Name='webcam']", NS))
        self.assertIsNotNone(caps.find("f:DeviceCapability[@Name='microphone']", NS))

    def test_protocols_only(self):
        root = rendered()
        # uap3, which carries Parameters: the address reaches the app as its first argument.
        found = list(root.iter(f"{{{NS['uap3']}}}Protocol"))
        self.assertEqual({p.get("Name") for p in found}, {"http", "https"})
        self.assertTrue(all(p.get("Parameters") == '"%1"' for p in found))
        self.assertEqual(list(root.iter(f"{{{NS['uap']}}}Protocol")), [])
        self.assertEqual(list(root.iter(f"{{{NS['uap']}}}FileTypeAssociation")), [])

    def test_alias_and_entry(self):
        app = rendered().find("f:Applications/f:Application", NS)
        self.assertEqual(app.get("Executable"), "ctbrowser.exe")
        self.assertEqual(app.get("EntryPoint"), "Windows.FullTrustApplication")
        aliases = [a.get("Alias") for a in app.iter(f"{{{NS['uap5']}}}ExecutionAlias")]
        self.assertEqual(aliases, ["ctbrowser.exe"])
        visual = app.find("uap:VisualElements", NS)
        self.assertEqual(visual.get("DisplayName"), "CTBrowser")
        for attr in ["Square150x150Logo", "Square44x44Logo"]:
            self.assertTrue(visual.get(attr).startswith("Assets\\"), attr)

    def test_languages(self):
        langs = [r.get("Language") for r in rendered().find("f:Resources", NS)]
        self.assertEqual(langs, ["en-us", "ar", "de", "es-419", "fr", "hi", "id", "ja", "ko",
                                 "pt-br", "ru", "tr", "vi"])

    def test_identity_file(self):
        path = pathlib.Path(__file__).resolve().parent.parent / "apps/desktop/src-tauri/msix/identity.json"
        self.assertEqual(json.loads(path.read_text(encoding="utf-8")), IDENTITY)

    def test_placeholders_all_filled(self):
        self.assertNotIn("{{", m.render("1.0.0", IDENTITY))


if __name__ == "__main__":
    unittest.main()
