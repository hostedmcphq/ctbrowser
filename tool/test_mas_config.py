"""The Mac App Store build's config: entitlements, Info.plist keys, the profile in the bundle
(docs/superpowers/specs/2026-12-14-desktop-mas-design.md).

Run: python3 -I tool/test_mas_config.py (from the repo root).
"""
import argparse
import contextlib
import io
import json
import pathlib
import plistlib
import re
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import asc  # noqa: E402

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


class MacListing(unittest.TestCase):
    """asc.py listing --platform mac against a fake App Store Connect (no network)."""

    def run_listing(self, commit):
        calls = []

        def fake(method, path, body=None):
            calls.append((method, path, body))
            if path == f"/v1/apps/{asc.APP}":
                return {"data": {"attributes": {"primaryLocale": "en-US"}}}
            if "/appStoreVersions?" in path:
                return {"data": []}  # no Mac version yet
            if method == "POST" and path == "/v1/appStoreVersions":
                return {"data": {"id": "MACV"}}
            if path.startswith("/v1/appStoreVersions/MACV/appStoreVersionLocalizations"):
                return {"data": []}
            return {"data": {"id": "new"}}

        saved, asc.call = asc.call, fake
        try:
            with contextlib.redirect_stdout(io.StringIO()) as out:
                asc.cmd_listing(argparse.Namespace(platform="mac", screenshots=None, commit=commit))
        finally:
            asc.call = saved
        return calls, out.getvalue()

    def test_mac_asks_for_the_macos_version(self):
        calls, _ = self.run_listing(commit=False)
        self.assertTrue(any("filter[platform]=MAC_OS" in path for _, path, _ in calls))
        self.assertFalse(any("filter[platform]=IOS" in path for _, path, _ in calls))

    def test_mac_dry_run_says_it_would_create_the_version(self):
        calls, out = self.run_listing(commit=False)
        self.assertIn("would create macOS version 1.0.0", out)
        self.assertEqual([c for c in calls if c[0] != "GET"], [])

    def test_mac_never_writes_app_info(self):
        for commit in (False, True):
            calls, _ = self.run_listing(commit=commit)
            self.assertFalse([path for _, path, _ in calls if "appInfo" in path], commit)

    def test_mac_creates_the_version_and_writes_the_mac_texts(self):
        calls, _ = self.run_listing(commit=True)
        made = [b for m, path, b in calls if m == "POST" and path == "/v1/appStoreVersions"]
        self.assertEqual(len(made), 1)
        self.assertEqual(made[0]["data"]["attributes"]["platform"], "MAC_OS")
        self.assertEqual(made[0]["data"]["attributes"]["versionString"], asc.VERSION)
        locs = {b["data"]["attributes"]["locale"]: b["data"]["attributes"] for m, path, b in calls
                if m == "POST" and path == "/v1/appStoreVersionLocalizations"}
        self.assertEqual(len(locs), 14)
        en = ROOT / "docs/marketing/app-store/en-US"
        self.assertEqual(locs["en-US"]["description"], (en / "description_mac.txt").read_text(encoding="utf-8").strip())
        self.assertEqual(locs["en-US"]["promotionalText"], (en / "promotional_text_mac.txt").read_text(encoding="utf-8").strip())
        self.assertEqual(locs["en-US"]["keywords"], (en / "keywords.txt").read_text(encoding="utf-8").strip())


class Workflow(unittest.TestCase):
    """.github/workflows/desktop-release.yml: a failed step must fail the job, and the runner's Xcode
    must be one App Store Connect accepts."""

    text = (ROOT / ".github/workflows/desktop-release.yml").read_text()

    def test_steps_fail_on_a_failed_pipe(self):
        self.assertRegex(self.text, r"(?m)^defaults:\n  run:\n    shell: bash$")

    def test_no_command_substitution_hidden_in_echo(self):
        self.assertNotRegex(self.text, r'echo "[^"\n]*\$\([^\n]*GITHUB_OUTPUT')

    def test_runners_have_an_xcode_apple_accepts(self):
        # The Mac jobs; the Windows and Linux jobs of the same workflow run elsewhere.
        runners = set(re.findall(r"runs-on: (\S+)", self.text))
        self.assertEqual({r for r in runners if r.startswith("macos")}, {"macos-26"})
        self.assertEqual(re.findall(r"(?ms)^  (build|mas):\n.*?runs-on: (\S+)", self.text),
                         [("build", "macos-26"), ("mas", "macos-26")])
        self.assertIn("xcodebuild -version", self.text)

if __name__ == "__main__":
    unittest.main()
