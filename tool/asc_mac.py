#!/usr/bin/env python3
"""App Store Connect for CTBrowser on the Mac (docs/superpowers/specs/2026-12-14-desktop-mas-design.md).

    python3 -I tool/asc_mac.py mac-signing [--commit]
        # the Mac App Distribution (app) and Mac Installer Distribution (installer) certificates:
        # a new one when missing or expiring within 30 days; never revokes anything
    python3 -I tool/asc_mac.py mas-profile <out> [--commit]
        # the "CTBrowser Mac App Store" profile into <out>; made again when it is missing, not
        # active, expired or without every Mac App Distribution certificate

Signing files live in ~/.appstoreconnect/ctbrowser-mas/ (CT_MAS_DIR), outside the repository:
<kind>.key, .csr, .cer, .pem, .p12 and .p12.password, 0600. The account (team 59T9LR42SG) and the
API key are shared with BIShare: this script deletes only the profile named PROFILE, and never
revokes a certificate. Without --commit nothing is written. It prints names, ids and dates, never
a key or a password. The key and the token come from tool/asc.py.
"""
import argparse
import base64
import datetime
import os
import pathlib
import secrets
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import asc  # noqa: E402

SIGN_DIR = pathlib.Path(os.environ.get("CT_MAS_DIR") or pathlib.Path.home() / ".appstoreconnect" / "ctbrowser-mas")
KINDS = {"app": "MAC_APP_DISTRIBUTION", "installer": "MAC_INSTALLER_DISTRIBUTION"}
PROFILE = "CTBrowser Mac App Store"
BUNDLE_ID = "BPW8YMZ89L"  # com.ctbrowser, registered UNIVERSAL (docs/decisions/2026-12-07-ios-rilis.md)
RENEW_DAYS = 30
# LibreSSL: its .p12 files import with `security` on every macOS (OpenSSL 3+ needs -legacy for that).
OPENSSL = "/usr/bin/openssl"


def cert_expiry(cer: pathlib.Path) -> datetime.date:
    out = subprocess.run([OPENSSL, "x509", "-inform", "DER", "-in", str(cer), "-noout", "-enddate"],
                         capture_output=True, text=True, check=True).stdout
    month, day, _, year = out.strip().split("=", 1)[1].split()[:4]
    return datetime.datetime.strptime(f"{month} {day} {year}", "%b %d %Y").date()


def needs_new(cer: pathlib.Path, today: datetime.date) -> bool:
    return not cer.is_file() or (cert_expiry(cer) - today).days <= RENEW_DAYS


def make_cert(kind: str, commit: bool, today: datetime.date) -> None:
    cer = SIGN_DIR / f"{kind}.cer"
    if not needs_new(cer, today):
        print(f"{kind}: {KINDS[kind]} valid until {cert_expiry(cer)}")
        return
    if not commit:
        print(f"{kind}: would create {KINDS[kind]}" + (f" (the current one ends {cert_expiry(cer)})" if cer.is_file() else ""))
        return
    old = os.umask(0o077)
    try:
        SIGN_DIR.mkdir(mode=0o700, parents=True, exist_ok=True)
        if cer.is_file():  # keep the expiring set: it stays valid until its date
            stamp = cert_expiry(cer).isoformat()
            for f in SIGN_DIR.glob(f"{kind}.*"):
                if ".until-" not in f.name:
                    f.rename(f.with_name(f"{f.name}.until-{stamp}"))
        key, csr, pem, p12 = (SIGN_DIR / f"{kind}.{ext}" for ext in ("key", "csr", "pem", "p12"))
        subprocess.run([OPENSSL, "genrsa", "-out", str(key), "2048"], check=True, capture_output=True)
        subprocess.run([OPENSSL, "req", "-new", "-key", str(key), "-out", str(csr),
                        "-subj", f"/CN=CTBrowser {kind}/O=PT Billion Jaya Group/C=ID"], check=True, capture_output=True)
        made = asc.call("POST", "/v1/certificates", {"data": {"type": "certificates", "attributes": {
            "certificateType": KINDS[kind], "csrContent": csr.read_text()}}})["data"]
        cer.write_bytes(base64.b64decode(made["attributes"]["certificateContent"]))
        subprocess.run([OPENSSL, "x509", "-inform", "DER", "-in", str(cer), "-out", str(pem)], check=True, capture_output=True)
        password = SIGN_DIR / f"{kind}.p12.password"
        password.write_text(secrets.token_urlsafe(24))
        subprocess.run([OPENSSL, "pkcs12", "-export", "-inkey", str(key), "-in", str(pem), "-name", f"CTBrowser {kind}",
                        "-out", str(p12), "-passout", f"file:{password}"], check=True, capture_output=True)
    finally:
        os.umask(old)
    a = made["attributes"]
    print(f"{kind}: made {a['certificateType']} {made['id']} '{a.get('displayName')}', valid until {a['expirationDate'][:10]}")


def cmd_mac_signing(args) -> None:
    for kind in KINDS:
        make_cert(kind, args.commit, datetime.date.today())
    if not args.commit:
        print("dry run: nothing changed")


def cert_ids(kind: str) -> set[str]:
    return {c["id"] for c in asc.call("GET", f"/v1/certificates?filter[certificateType]={kind}&limit=200")["data"]}


def profile_ok(profile: dict, app_cert_ids: set[str], today: datetime.date) -> bool:
    a = profile["attributes"]
    ends = datetime.date.fromisoformat(a["expirationDate"][:10])
    return a["profileState"] == "ACTIVE" and ends > today and app_cert_ids <= profile["certificate_ids"]


def ensure_profile(out: pathlib.Path | None, commit: bool, today: datetime.date) -> None:
    app = cert_ids("MAC_APP_DISTRIBUTION")
    if not app:
        sys.exit("no Mac App Distribution certificate: run `tool/asc_mac.py mac-signing --commit` first")
    mine = [p for p in asc.call("GET", f"/v1/bundleIds/{BUNDLE_ID}/profiles?limit=200")["data"]
            if p["attributes"]["name"] == PROFILE]
    for p in mine:
        p["certificate_ids"] = {c["id"] for c in asc.call("GET", f"/v1/profiles/{p['id']}/certificates?limit=200")["data"]}
    good = next((p for p in mine if profile_ok(p, app, today)), None)
    if good is None:
        if not commit:
            print(f"profile: would make '{PROFILE}' again" if mine else f"profile: would make '{PROFILE}'")
            return
        for p in mine:  # only ours, by name
            asc.call("DELETE", f"/v1/profiles/{p['id']}")
        certs = sorted(cert_ids("DISTRIBUTION") | app)
        good = asc.call("POST", "/v1/profiles", {"data": {"type": "profiles",
            "attributes": {"name": PROFILE, "profileType": "MAC_APP_STORE"},
            "relationships": {"bundleId": {"data": {"type": "bundleIds", "id": BUNDLE_ID}},
                              "certificates": {"data": [{"type": "certificates", "id": i} for i in certs]}}}})["data"]
        print(f"profile: made '{PROFILE}' {good['id']} with {len(certs)} certificates")
    else:
        print(f"profile: '{PROFILE}' {good['id']} is active until {good['attributes']['expirationDate'][:10]}")
    if out is not None:
        out.write_bytes(base64.b64decode(good["attributes"]["profileContent"]))


def cmd_mas_profile(args) -> None:
    ensure_profile(pathlib.Path(args.out), args.commit, datetime.date.today())


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("mac-signing")
    s.add_argument("--commit", action="store_true")
    s.set_defaults(run=cmd_mac_signing)
    pr = sub.add_parser("mas-profile")
    pr.add_argument("out")
    pr.add_argument("--commit", action="store_true")
    pr.set_defaults(run=cmd_mas_profile)
    args = p.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
