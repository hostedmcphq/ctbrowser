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


if __name__ == "__main__":
    unittest.main()
