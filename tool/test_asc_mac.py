"""tool/asc_mac.py without the network: certificate expiry, the profile check and its remake, and
the Mac release from upload to review submission.

Run: python3 -I tool/test_asc_mac.py (from the repo root).
"""
import base64
import contextlib
import datetime
import io
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest
import urllib.parse

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import asc_mac as m  # noqa: E402

TODAY = datetime.date.today()


def make_cer(folder: pathlib.Path, days: int) -> pathlib.Path:
    cer = folder / "app.cer"
    subprocess.run(["/usr/bin/openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", str(days),
                    "-subj", "/CN=test", "-keyout", str(folder / "k.pem"), "-outform", "DER", "-out", str(cer)],
                   check=True, capture_output=True)
    return cer


class NeedsNew(unittest.TestCase):
    def test_missing_file(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertTrue(m.needs_new(pathlib.Path(d) / "app.cer", TODAY))

    def test_expiring_soon(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertTrue(m.needs_new(make_cer(pathlib.Path(d), 10), TODAY))

    def test_valid_long(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertFalse(m.needs_new(make_cer(pathlib.Path(d), 300), TODAY))


def profile(state="ACTIVE", days=200, certs=("D1", "A1"), name=m.PROFILE, pid="P1"):
    return {"id": pid, "attributes": {"name": name, "profileState": state, "profileType": "MAC_APP_STORE",
            "expirationDate": (TODAY + datetime.timedelta(days=days)).isoformat() + "T00:00:00.000+0000",
            "profileContent": base64.b64encode(b"profile-" + pid.encode()).decode()},
            "certificate_ids": set(certs)}


class ProfileOk(unittest.TestCase):
    def test_invalid_state(self):
        self.assertFalse(m.profile_ok(profile(state="INVALID"), {"A1"}, TODAY))

    def test_expired(self):
        self.assertFalse(m.profile_ok(profile(days=-1), {"A1"}, TODAY))

    def test_app_certificate_missing(self):
        self.assertFalse(m.profile_ok(profile(certs=("D1",)), {"A1"}, TODAY))

    def test_good(self):
        self.assertTrue(m.profile_ok(profile(), {"A1"}, TODAY))


class FakeApi:
    """Answers the calls asc_mac makes, records every call."""

    def __init__(self, profiles, certs):
        self.profiles = profiles  # list of profile() dicts
        self.certs = certs        # {id: type}
        self.calls = []

    def __call__(self, method, path, body=None):
        self.calls.append((method, path, body))
        if method == "GET" and path.startswith(f"/v1/bundleIds/{m.BUNDLE_ID}/profiles"):
            return {"data": [{k: v for k, v in p.items() if k != "certificate_ids"} for p in self.profiles]}
        if method == "GET" and path.startswith("/v1/profiles/") and path.endswith("/certificates?limit=200"):
            pid = path.split("/")[3]
            p = next(p for p in self.profiles if p["id"] == pid)
            return {"data": [{"id": c, "type": "certificates"} for c in sorted(p["certificate_ids"])]}
        if method == "GET" and path.startswith("/v1/certificates"):
            kind = path.split("filter[certificateType]=")[1].split("&")[0]
            return {"data": [{"id": i, "attributes": {"certificateType": t}} for i, t in sorted(self.certs.items()) if t == kind]}
        if method == "DELETE" and path.startswith("/v1/profiles/"):
            return {}
        if method == "POST" and path == "/v1/profiles":
            return {"data": profile(pid="NEW", certs=())}
        raise AssertionError(f"unexpected {method} {path}")


class MasProfileFlow(unittest.TestCase):
    CERTS = {"D1": "DISTRIBUTION", "D2": "DISTRIBUTION", "A1": "MAC_APP_DISTRIBUTION"}

    def run_flow(self, api):
        saved = m.asc.call
        m.asc.call = api
        try:
            with tempfile.TemporaryDirectory() as d, contextlib.redirect_stdout(io.StringIO()):
                out = pathlib.Path(d) / "embedded.provisionprofile"
                m.ensure_profile(out, commit=True, today=TODAY)
                return out.read_bytes()
        finally:
            m.asc.call = saved

    def test_good_profile_is_used_as_is(self):
        api = FakeApi([profile(certs=("D1", "D2", "A1"))], self.CERTS)
        self.assertEqual(self.run_flow(api), b"profile-P1")
        self.assertFalse([c for c in api.calls if c[0] in ("POST", "DELETE")])

    def test_bad_profile_is_deleted_and_made_again(self):
        api = FakeApi([profile(certs=("D1",))], self.CERTS)
        self.assertEqual(self.run_flow(api), b"profile-NEW")
        self.assertIn(("DELETE", "/v1/profiles/P1", None), api.calls)
        post = next(c for c in api.calls if c[0] == "POST")[2]["data"]
        self.assertEqual(post["attributes"], {"name": m.PROFILE, "profileType": "MAC_APP_STORE"})
        self.assertEqual({c["id"] for c in post["relationships"]["certificates"]["data"]}, {"D1", "D2", "A1"})
        self.assertEqual(post["relationships"]["bundleId"]["data"]["id"], m.BUNDLE_ID)

    def test_other_profiles_are_never_deleted(self):
        api = FakeApi([profile(certs=("D1",)), profile(name="iOS Team Store Provisioning Profile: com.ctbrowser", pid="IOS")],
                      self.CERTS)
        self.run_flow(api)
        self.assertNotIn(("DELETE", "/v1/profiles/IOS", None), api.calls)

    def test_no_app_certificate_stops(self):
        api = FakeApi([], {"D1": "DISTRIBUTION"})
        with self.assertRaises(SystemExit):
            self.run_flow(api)



class TagVersion(unittest.TestCase):
    def test_good_tag(self):
        self.assertEqual(m.tag_version("desktop-v1.2.3"), "1.2.3")

    def test_bad_tags_exit(self):
        for tag in ("desktop-v1.0", "v1.0.0", "desktop-v1.0.0-rc1", "desktop-v1.0.0 "):
            with self.assertRaises(SystemExit, msg=tag):
                m.tag_version(tag)


class DesktopNotes(unittest.TestCase):
    """A tag submits by itself, so notes that are missing stop it before anything is built."""

    def test_the_repository_has_the_notes_of_one_version_for_every_store(self):
        version = (m.LISTING.parent / "mac-notes-version.txt").read_text(encoding="utf-8").strip()
        self.assertEqual(m.desktop_notes_missing(version), [])

    def test_each_store_without_notes_for_the_version_is_named(self):
        found = " | ".join(m.desktop_notes_missing("9.9.9"))
        self.assertIn("whats-new.json", found)
        self.assertIn("mac-notes-version.txt", found)
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d) / "marketing"
            (root / "msstore").mkdir(parents=True)
            (root / "msstore/whats-new.json").write_text('{"version": "9.9.9"}')
            (root / "mac-notes-version.txt").write_text("9.9.9\n")
            for loc, text in (("en-US", "Faster tabs."), ("id", " ")):
                (root / "app-store" / loc).mkdir(parents=True)
                (root / "app-store" / loc / "whats_new.txt").write_text(text)
            (root / "app-store" / "ja").mkdir()
            self.assertEqual(m.desktop_notes_missing("9.9.9", root), ["app-store/id/whats_new.txt", "app-store/ja/whats_new.txt"])


class MobileTag(unittest.TestCase):
    def test_mobile_tag(self):
        self.assertEqual(m.tag_version("mobile-v1.0.7", "mobile"), "1.0.7")
        with self.assertRaises(SystemExit):
            m.tag_version("desktop-v1.0.7", "mobile")
        with self.assertRaises(SystemExit):
            m.tag_version("mobile-v1.0.7")


class UploadResult(unittest.TestCase):
    def test_success(self):
        self.assertEqual(m.upload_result("2026-12-14 Running altool...\nUPLOAD SUCCEEDED with no errors\n"), "ok")
        self.assertEqual(m.upload_result("No errors uploading 'CTBrowser-1.0.0-1.pkg'\n"), "ok")

    def test_verify_succeeded_with_a_warning_is_ok(self):
        out = ("No errors, 1 warnings, validating archive at 'x.pkg'.\n"
               "==========================================\n"
               "VERIFY SUCCEEDED with no errors, 1 warning\n"
               "==========================================\n"
               "WARN: [altool] Incomplete Document Type Configuration. ... (90788)\n")
        self.assertEqual(m.upload_result(out), "ok")

    def test_success_banner_wins_over_a_logged_error(self):
        out = ("2026-12-14 21:57:36.183 ERROR: [ContentDelivery.Uploader.758D054F80] Failed to create URL for "
               "'CDUploaderStateInfoResumeFilePath'. The file doesn't exist. (4) The file doesn't exist.\n"
               "UPLOAD SUCCEEDED with no errors, 1 warning\n")
        self.assertEqual(m.upload_result(out), "ok")

    def test_duplicate_is_not_an_error(self):
        out = ("ERROR: [ContentDelivery.Uploader] ... The bundle version, 1, must be higher than the previously "
               "uploaded version. (ENTITY_ERROR.ATTRIBUTE.INVALID.DUPLICATE)\n")
        self.assertEqual(m.upload_result(out), "duplicate")

    def test_error_with_exit_zero_is_an_error(self):
        out = "ERROR: [ContentDelivery.Uploader] Asset validation failed (90284) Invalid Code Signing.\n"
        self.assertEqual(m.upload_result(out), "error")

    def test_no_success_line_is_an_error(self):
        self.assertEqual(m.upload_result("something else\n"), "error")


class Clock:
    def __init__(self):
        self.t = 0.0

    def now(self):
        return self.t

    def sleep(self, s):
        self.t += s


def builds(*states):
    """A fake call answering the builds query with each state in turn."""
    answers = list(states)

    def call(method, path, body=None):
        assert method == "GET" and path.startswith("/v1/builds?"), path
        state = answers.pop(0) if len(answers) > 1 else answers[0]
        return {"data": [] if state is None else [{"id": "B1", "attributes": {"processingState": state}}]}
    return call


class WaitValid(unittest.TestCase):
    def wait(self, call, timeout=3600):
        saved, m.asc.call = m.asc.call, call
        clock = Clock()
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                return m.wait_valid("1", "1.0.0", timeout=timeout, poll=30, sleep=clock.sleep, now=clock.now)
        finally:
            m.asc.call = saved

    def test_processing_then_valid(self):
        self.assertEqual(self.wait(builds(None, "PROCESSING", "PROCESSING", "VALID")), "B1")

    def test_invalid_exits(self):
        with self.assertRaises(SystemExit):
            self.wait(builds("PROCESSING", "INVALID"))

    def test_timeout_exits(self):
        with self.assertRaises(SystemExit):
            self.wait(builds("PROCESSING"), timeout=120)


class FakeStore:
    """App Store Connect as mac-release sees it: versions, builds, localizations, review details,
    review submissions. Records every write."""

    def __init__(self, mac_versions, submissions=(), locales=("en-US",), build_state="VALID", ios_versions=None):
        self.mac_versions = list(mac_versions)  # [{"id", "versionString", "appStoreState"}]
        # iOS as the Mac flow sees it (a rejected 1.0.0 with review details), unless a test sets its own
        self.ios_versions = list(ios_versions) if ios_versions is not None else [
            {"id": "IOSV", "versionString": "1.0.0", "appStoreState": "REJECTED"}]
        self.submissions = list(submissions)    # [{"id", "state", "items": [version ids]}]
        self.locales = locales
        self.build_state = build_state
        self.writes = []
        self.reads = []

    def __call__(self, method, path, body=None):
        if method != "GET":
            self.writes.append((method, path, body))
        else:
            self.reads.append(path)
        for platform, versions in (("MAC_OS", self.mac_versions), ("IOS", self.ios_versions)):
            if method == "GET" and "/appStoreVersions?" in path and f"filter[platform]={platform}" in path:
                data = versions
                if "filter[versionString]=" in path:
                    want = path.split("filter[versionString]=")[1].split("&")[0]
                    data = [v for v in data if v["versionString"] == want]
                if "limit=1" in path.split("?")[1].split("&"):
                    data = data[:1]
                return {"data": [{"id": v["id"], "attributes": {"versionString": v["versionString"],
                                  "appStoreState": v["appStoreState"], "platform": platform}} for v in data]}
        if method == "POST" and path == "/v1/appStoreVersions":
            v = {"id": "NEWV", "versionString": body["data"]["attributes"]["versionString"], "appStoreState": "PREPARE_FOR_SUBMISSION"}
            (self.ios_versions if body["data"]["attributes"]["platform"] == "IOS" else self.mac_versions).append(v)
            return {"data": {"id": "NEWV", "attributes": {"appStoreState": v["appStoreState"]}}}
        if method == "GET" and path.startswith("/v1/builds?"):
            return {"data": [{"id": "B1", "attributes": {"processingState": self.build_state}}]}
        if method == "GET" and path.endswith("/appStoreVersionLocalizations?limit=50"):
            return {"data": [{"id": f"L-{l}", "attributes": {"locale": l}} for l in self.locales]}
        if method == "GET" and "?include=appStoreReviewDetail" in path:
            vid = path.split("/")[3].split("?")[0]
            if vid == "IOSV":
                return {"data": {"id": vid}, "included": [{"type": "appStoreReviewDetails", "id": "RD-IOS", "attributes": {
                    "contactFirstName": "A", "contactLastName": "B", "contactPhone": "+1", "contactEmail": "a@b.c",
                    "demoAccountRequired": False, "notes": "Answers to 2.1."}}]}
            return {"data": {"id": vid}, "included": []}
        if method == "GET" and path.startswith("/v1/reviewSubmissions?"):
            return {"data": [{"id": s["id"], "attributes": {"state": s["state"], "platform": "MAC_OS"}} for s in self.submissions]}
        if method == "GET" and path.startswith("/v1/reviewSubmissions/") and "/items" in path:
            sid = path.split("/")[3]
            s = next(s for s in self.submissions if s["id"] == sid)
            if "include=appStoreVersion" not in path:  # App Store Connect gives only links without include
                return {"data": [{"id": f"I-{v}", "relationships": {"appStoreVersion": {"links": {}}}} for v in s["items"]]}
            return {"data": [{"id": f"I-{v}", "relationships": {"appStoreVersion": {"data": {"id": v}}}} for v in s["items"]]}
        if method == "POST" and path == "/v1/reviewSubmissions":
            self.submissions.append({"id": "NEWS", "state": "READY_FOR_REVIEW", "items": []})
            return {"data": {"id": "NEWS"}}
        if method in ("PATCH", "POST", "DELETE"):
            return {"data": {}}
        raise AssertionError(f"unexpected {method} {path}")


class Release(unittest.TestCase):
    def release(self, store, altool_outputs=("UPLOAD SUCCEEDED with no errors",), listing=None):
        saved = (m.asc.call, m.run_altool, m.LISTING)
        ran = []
        outputs = list(altool_outputs)

        def altool(args, kind="macos"):
            ran.append(args[0])
            return outputs.pop(0) if len(outputs) > 1 else outputs[0]
        m.asc.call, m.run_altool = store, altool
        if listing is not None:
            m.LISTING = listing
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                m.release("/tmp/x.pkg", "1.1.0", "7", commit=True, sleep=lambda s: None)
        finally:
            m.asc.call, m.run_altool, m.LISTING = saved
        return ran

    def posts(self, store, path):
        return [w for w in store.writes if w[0] == "POST" and w[1] == path]


class ReleaseRerun(Release):
    def test_version_in_review_is_left_alone(self):
        store = FakeStore([{"id": "V", "versionString": "1.1.0", "appStoreState": "WAITING_FOR_REVIEW"}])
        self.assertEqual(self.release(store), [])
        self.assertEqual(store.writes, [])

    def test_duplicate_upload_goes_on_and_submits_once(self):
        store = FakeStore([{"id": "V", "versionString": "1.1.0", "appStoreState": "PREPARE_FOR_SUBMISSION"}])
        dup = "ERROR: ... (ENTITY_ERROR.ATTRIBUTE.INVALID.DUPLICATE)"
        ran = self.release(store, altool_outputs=(dup,))
        self.assertEqual(ran, ["--validate-app", "--upload-app"])
        self.assertEqual(len(self.posts(store, "/v1/reviewSubmissions")), 1)
        self.assertEqual(len(self.posts(store, "/v1/reviewSubmissionItems")), 1)
        submitted = [w for w in store.writes if w[0] == "PATCH" and w[1] == "/v1/reviewSubmissions/NEWS"]
        self.assertEqual(submitted[0][2]["data"]["attributes"], {"submitted": True})

    def test_open_submission_is_reused(self):
        store = FakeStore([{"id": "V", "versionString": "1.1.0", "appStoreState": "PREPARE_FOR_SUBMISSION"}],
                          submissions=[{"id": "S1", "state": "READY_FOR_REVIEW", "items": ["V"]}])
        self.release(store)
        self.assertEqual(self.posts(store, "/v1/reviewSubmissions"), [])
        self.assertEqual(self.posts(store, "/v1/reviewSubmissionItems"), [])
        self.assertTrue([w for w in store.writes if w[0] == "PATCH" and w[1] == "/v1/reviewSubmissions/S1"])

    def test_rejected_version_resubmits_in_its_open_submission(self):
        store = FakeStore([{"id": "V", "versionString": "1.0.0", "appStoreState": "REJECTED"}],
                          submissions=[{"id": "S1", "state": "UNRESOLVED_ISSUES", "items": ["V"]}])
        self.release(store)
        self.assertEqual(self.posts(store, "/v1/reviewSubmissions"), [])
        self.assertEqual(self.posts(store, "/v1/reviewSubmissionItems"), [])
        self.assertTrue([w for w in store.writes if w[0] == "PATCH" and w[1] == "/v1/reviewSubmissions/S1"])

    def test_upload_error_stops_before_any_submission(self):
        store = FakeStore([{"id": "V", "versionString": "1.1.0", "appStoreState": "PREPARE_FOR_SUBMISSION"}])
        with self.assertRaises(SystemExit):
            self.release(store, altool_outputs=("UPLOAD SUCCEEDED", "ERROR: Invalid Code Signing."))
        self.assertEqual(self.posts(store, "/v1/reviewSubmissions"), [])

    def test_first_version_is_created_and_gets_the_ios_review_notes(self):
        store = FakeStore([])
        self.release(store)
        made = self.posts(store, "/v1/appStoreVersions")[0][2]["data"]
        self.assertEqual(made["attributes"], {"platform": "MAC_OS", "versionString": "1.1.0", "releaseType": "AFTER_APPROVAL"})
        detail = self.posts(store, "/v1/appStoreReviewDetails")[0][2]["data"]
        expected_mac_notes = m.MAC_REVIEW_NOTES.read_text(encoding="utf-8").strip()
        self.assertEqual(detail["attributes"]["notes"], "Answers to 2.1.\n\n" + expected_mac_notes)
        self.assertEqual(detail["relationships"]["appStoreVersion"]["data"]["id"], "NEWV")


class WhatsNewRequired(Release):
    def test_update_without_a_locale_file_exits_naming_it(self):
        store = FakeStore([{"id": "OLD", "versionString": "1.0.0", "appStoreState": "READY_FOR_SALE"},
                           {"id": "V", "versionString": "1.1.0", "appStoreState": "PREPARE_FOR_SUBMISSION"}],
                          locales=("en-US", "id"))
        with tempfile.TemporaryDirectory() as d:
            (pathlib.Path(d) / "en-US").mkdir()
            (pathlib.Path(d) / "en-US" / "whats_new.txt").write_text("Faster tabs.\n")
            with self.assertRaises(SystemExit) as stop:
                self.release(store, listing=pathlib.Path(d))
        self.assertIn("id", str(stop.exception))
        self.assertEqual(self.posts(store, "/v1/reviewSubmissions"), [])

    def test_update_with_every_file_patches_each_localization(self):
        store = FakeStore([{"id": "OLD", "versionString": "1.0.0", "appStoreState": "READY_FOR_SALE"},
                           {"id": "V", "versionString": "1.1.0", "appStoreState": "PREPARE_FOR_SUBMISSION"}],
                          locales=("en-US", "id"))
        with tempfile.TemporaryDirectory() as d:
            for loc, text in (("en-US", "Faster tabs."), ("id", "Tab lebih cepat.")):
                (pathlib.Path(d) / loc).mkdir()
                (pathlib.Path(d) / loc / "whats_new.txt").write_text(text + "\n")
            self.release(store, listing=pathlib.Path(d))
        patched = {w[1]: w[2]["data"]["attributes"]["whatsNew"] for w in store.writes
                   if w[0] == "PATCH" and w[1].startswith("/v1/appStoreVersionLocalizations/")}
        self.assertEqual(patched, {"/v1/appStoreVersionLocalizations/L-en-US": "Faster tabs.",
                                   "/v1/appStoreVersionLocalizations/L-id": "Tab lebih cepat."})


class Steps(Release):
    """The release in two steps (docs/superpowers/specs/2026-12-29-store-release-tags-design.md): upload
    on a macOS runner, finish (Apple's processing, the build, What's New, the submission) on any."""

    def finish(self, store, platform, version="1.0.7", build="110007", listing=None):
        saved = (m.asc.call, m.run_altool, m.subprocess.run, m.LISTING)

        def no_tool(*a, **k):
            raise AssertionError("finish ran a tool")
        m.asc.call, m.run_altool, m.subprocess.run = store, no_tool, no_tool
        if listing is not None:
            m.LISTING = listing
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                m.finish(version, build, platform, commit=True, sleep=lambda s: None)
        finally:
            m.asc.call, m.run_altool, m.subprocess.run, m.LISTING = saved

    def test_ios_finish_writes_ios_whats_new_and_keeps_its_review_notes(self):
        store = FakeStore([], locales=("en-US", "id"), ios_versions=[
            {"id": "OLD", "versionString": "1.0.5", "appStoreState": "READY_FOR_SALE"},
            {"id": "IV", "versionString": "1.0.7", "appStoreState": "PREPARE_FOR_SUBMISSION"}])
        with tempfile.TemporaryDirectory() as d:
            for loc, text in (("en-US", "Address bar at the bottom."), ("id", "Bilah alamat di bawah.")):
                (pathlib.Path(d) / loc).mkdir()
                (pathlib.Path(d) / loc / "whats_new_ios.txt").write_text(text + "\n")
                (pathlib.Path(d) / loc / "whats_new.txt").write_text("The Mac's notes.\n")
            self.finish(store, "ios", listing=pathlib.Path(d))
        patched = {w[1]: w[2]["data"]["attributes"]["whatsNew"] for w in store.writes
                   if w[0] == "PATCH" and w[1].startswith("/v1/appStoreVersionLocalizations/")}
        self.assertEqual(patched, {"/v1/appStoreVersionLocalizations/L-en-US": "Address bar at the bottom.",
                                   "/v1/appStoreVersionLocalizations/L-id": "Bilah alamat di bawah."})
        self.assertEqual([w for w in store.writes if "appStoreReviewDetails" in w[1]], [])
        made = self.posts(store, "/v1/reviewSubmissions")[0][2]["data"]
        self.assertEqual(made["attributes"], {"platform": "IOS"})
        self.assertTrue(any("filter[preReleaseVersion.platform]=IOS" in urllib.parse.unquote(r) for r in store.reads))

    def test_another_version_in_review_stops(self):
        store = FakeStore([], ios_versions=[{"id": "V5", "versionString": "1.0.5", "appStoreState": "WAITING_FOR_REVIEW"}])
        with self.assertRaises(SystemExit) as stop:
            self.finish(store, "ios")
        self.assertIn("1.0.5", str(stop.exception))
        self.assertIn("WAITING_FOR_REVIEW", str(stop.exception))
        self.assertEqual(store.writes, [])

    def test_dry_run_reports_another_version_in_review(self):
        store = FakeStore([], ios_versions=[{"id": "V5", "versionString": "1.0.5", "appStoreState": "WAITING_FOR_REVIEW"}])
        saved, m.asc.call = m.asc.call, store
        out = io.StringIO()
        try:
            with contextlib.redirect_stdout(out):
                m.finish("1.0.7", "110007", "ios", commit=False)
        finally:
            m.asc.call = saved
        self.assertIn("1.0.5 is WAITING_FOR_REVIEW", out.getvalue())
        self.assertEqual(store.writes, [])

    def test_finish_runs_no_altool(self):
        store = FakeStore([{"id": "V", "versionString": "1.0.7", "appStoreState": "PREPARE_FOR_SUBMISSION"}])
        self.finish(store, "mac")
        self.assertTrue([w for w in store.writes if w[0] == "PATCH" and w[1] == "/v1/reviewSubmissions/NEWS"])

    def test_finish_twice_submits_once(self):
        store = FakeStore([], ios_versions=[{"id": "IV", "versionString": "1.0.7", "appStoreState": "WAITING_FOR_REVIEW"}])
        self.finish(store, "ios")
        self.assertEqual(store.writes, [])


class TokenRenewal(unittest.TestCase):
    """A Mac release waits up to an hour for Apple's processing; the token lives 1100 s."""

    def setUp(self):
        self.saved = (m.asc.token, m.asc._token, getattr(m.asc, "_made", 0.0), m.asc.urllib.request.urlopen)
        self.made = 0

        def token():
            self.made += 1
            return f"T{self.made}"
        m.asc.token = token
        m.asc._token = None

    def tearDown(self):
        m.asc.token, m.asc._token, m.asc._made, m.asc.urllib.request.urlopen = self.saved

    def test_token_is_renewed_before_it_expires(self):
        self.assertEqual(m.asc.bearer(now=lambda: 0), "T1")
        self.assertEqual(m.asc.bearer(now=lambda: 600), "T1")
        self.assertEqual(m.asc.bearer(now=lambda: 1000), "T2")

    def test_401_gets_a_new_token_and_one_retry(self):
        auths = []

        class Resp:
            def __enter__(self):
                return self

            def __exit__(self, *a):
                return False

            def read(self):
                return b'{"data": []}'

        def urlopen(req, timeout):
            auths.append(req.get_header("Authorization"))
            if len(auths) == 1:
                raise m.asc.urllib.error.HTTPError(req.full_url, 401, "Unauthorized", None, io.BytesIO(b"NOT_AUTHORIZED"))
            return Resp()
        m.asc.urllib.request.urlopen = urlopen
        self.assertEqual(m.asc.call("GET", "/v1/apps"), {"data": []})
        self.assertEqual(auths, ["Bearer T1", "Bearer T2"])


class AltoolOutput(unittest.TestCase):
    def test_altool_output_is_printed(self):
        saved = m.subprocess.run
        m.subprocess.run = lambda *a, **k: subprocess.CompletedProcess(a, 0, stdout="ERROR ITMS-90000: SDK too old\n", stderr="")
        out = io.StringIO()
        try:
            with contextlib.redirect_stdout(out):
                got = m.run_altool(["--upload-app", "--file", "x.pkg"])
        finally:
            m.subprocess.run = saved
        self.assertIn("ITMS-90000", got)
        self.assertIn("ITMS-90000", out.getvalue())

if __name__ == "__main__":
    unittest.main()
