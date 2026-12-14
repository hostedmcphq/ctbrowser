"""The Mac App Store build's config: entitlements, Info.plist keys, the profile in the bundle
(docs/superpowers/specs/2026-12-14-desktop-mas-design.md).

Run: python3 -I tool/test_mas_config.py (from the repo root).
"""
import json
import pathlib
import plistlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
TAURI = ROOT / "apps/desktop/src-tauri"

WANT = {
    "com.apple.security.app-sandbox": True,
    "com.apple.security.network.client": True,
    "com.apple.security.network.server": True,
    "com.apple.security.files.downloads.read-write": True,
    "com.apple.security.files.user-selected.read-write": True,
    "com.apple.security.device.camera": True,
    "com.apple.security.device.audio-input": True,
    "com.apple.security.print": True,
    "com.apple.application-identifier": "59T9LR42SG.com.ctbrowser",
    "com.apple.developer.team-identifier": "59T9LR42SG",
}


class Entitlements(unittest.TestCase):
    def test_entitlements_are_the_spec_table(self):
        with open(TAURI / "Entitlements.plist", "rb") as f:
            self.assertEqual(plistlib.load(f), WANT)

    def test_no_temporary_exception(self):
        with open(TAURI / "Entitlements.plist", "rb") as f:
            self.assertFalse([k for k in plistlib.load(f) if "temporary-exception" in k])


class InfoPlist(unittest.TestCase):
    def test_info_plist_store_keys(self):
        with open(TAURI / "Info.plist", "rb") as f:
            info = plistlib.load(f)
        self.assertEqual(info["LSApplicationCategoryType"], "public.app-category.utilities")
        self.assertIs(info["ITSAppUsesNonExemptEncryption"], False)

    def test_pages_may_load_over_http(self):
        # A bundled app is under App Transport Security: without this, http:// sites by name fail
        # with NSURLErrorDomain -1022 (sandbox e2e, 14 December 2026). Web content only, as on iOS.
        with open(TAURI / "Info.plist", "rb") as f:
            ats = plistlib.load(f).get("NSAppTransportSecurity", {})
        self.assertEqual(ats, {"NSAllowsArbitraryLoadsInWebContent": True})


class AppStoreConf(unittest.TestCase):
    def test_appstore_conf_embeds_profile(self):
        conf = json.loads((TAURI / "tauri.appstore.conf.json").read_text())
        mac = conf["bundle"]["macOS"]
        self.assertEqual(mac["entitlements"], "./Entitlements.plist")
        self.assertEqual(mac["files"]["embedded.provisionprofile"], "./embedded.provisionprofile")


if __name__ == "__main__":
    unittest.main()
