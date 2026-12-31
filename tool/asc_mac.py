#!/usr/bin/env python3
"""App Store Connect for CTBrowser on the Mac (docs/superpowers/specs/2026-12-14-desktop-mas-design.md).

    python3 -I tool/asc_mac.py mac-signing [--commit]
        # the Mac App Distribution (app) and Mac Installer Distribution (installer) certificates:
        # a new one when missing or expiring within 30 days; never revokes anything
    python3 -I tool/asc_mac.py mas-profile <out> [--commit]
        # the "CTBrowser Mac App Store" profile into <out>; made again when it is missing, not
        # active, expired or without every Mac App Distribution certificate
    python3 -I tool/asc_mac.py mac-release <pkg> --version 1.0.0 --build 7 [--commit]
        # the macOS version, altool validate and upload, Apple's processing, the build on the
        # version, "What's New", the iOS review notes, then the review submission (the release
        # workflow runs it for a tag desktop-v<version>; a rerun never submits twice)
    python3 -I tool/asc_mac.py tag-version desktop-v1.0.1
        # the tag's version; for a desktop tag it stops when a store has no release notes for it

Signing files live in ~/.appstoreconnect/ctbrowser-mas/ (CT_MAS_DIR), outside the repository:
<kind>.key, .csr, .cer, .pem, .p12 and .p12.password, 0600. The account (team 59T9LR42SG) and the
API key are shared with BIShare: this script deletes only the profile named PROFILE, and never
revokes a certificate. Without --commit nothing is written. It prints names, ids and dates, never
a key or a password. The key and the token come from tool/asc.py.
"""
import argparse
import base64
import datetime
import json
import os
import pathlib
import re
import secrets
import subprocess
import sys
import time
import urllib.parse

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import asc  # noqa: E402

SIGN_DIR = pathlib.Path(os.environ.get("CT_MAS_DIR") or pathlib.Path.home() / ".appstoreconnect" / "ctbrowser-mas")
KINDS = {"app": "MAC_APP_DISTRIBUTION", "installer": "MAC_INSTALLER_DISTRIBUTION"}
PROFILE = "CTBrowser Mac App Store"
BUNDLE_ID = "BPW8YMZ89L"  # com.ctbrowser, registered UNIVERSAL (docs/decisions/2026-12-07-ios-rilis.md)
RENEW_DAYS = 30
LISTING = pathlib.Path(__file__).resolve().parent.parent / "docs" / "marketing" / "app-store"
MAC_REVIEW_NOTES = LISTING / "review_notes_mac.txt"
TAGS = {"desktop": re.compile(r"desktop-v(\d+\.\d+\.\d+)"), "mobile": re.compile(r"mobile-v(\d+\.\d+\.\d+)")}
# --platform: App Store Connect's platform, altool's --type, the name in messages, What's New per locale
PLATFORMS = {"mac": ("MAC_OS", "macos", "macOS", "whats_new.txt"), "ios": ("IOS", "ios", "iOS", "whats_new_ios.txt")}
# A version in one of these states is in Apple's hands or out: a rerun reports it and stops.
SKIP = {"WAITING_FOR_REVIEW", "IN_REVIEW", "PENDING_DEVELOPER_RELEASE", "PROCESSING_FOR_APP_STORE", "READY_FOR_SALE"}
EDITABLE = {"PREPARE_FOR_SUBMISSION", "DEVELOPER_REJECTED", "REJECTED", "METADATA_REJECTED"}
LIVE = {"READY_FOR_SALE", "REPLACED_WITH_NEW_VERSION", "REMOVED_FROM_SALE", "DEVELOPER_REMOVED_FROM_SALE"}
OPEN_SUBMISSION = {"READY_FOR_REVIEW", "UNRESOLVED_ISSUES"}
# Another version in one of these states holds the platform: Apple reviews one version at a time.
HELD = {"WAITING_FOR_REVIEW", "IN_REVIEW", "PENDING_DEVELOPER_RELEASE", "PROCESSING_FOR_APP_STORE", "READY_FOR_REVIEW"}
REVIEW_FIELDS = ("contactFirstName", "contactLastName", "contactPhone", "contactEmail", "demoAccountRequired",
                 "demoAccountName", "demoAccountPassword", "notes")
DUPLICATE = ("ENTITY_ERROR.ATTRIBUTE.INVALID.DUPLICATE", "Redundant Binary Upload", "has already been used")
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


def tag_version(tag: str, line: str = "desktop") -> str:
    found = TAGS[line].fullmatch(tag)
    if not found:
        sys.exit(f"{tag!r} is not a {line} release tag ({line}-v<major>.<minor>.<patch>)")
    return found.group(1)


def desktop_notes_missing(version: str, root: pathlib.Path | None = None) -> list[str]:
    """The release notes a desktop tag needs and the repository does not have (docs/marketing)."""
    root = root or LISTING.parent
    found = []
    windows = json.loads((root / "msstore/whats-new.json").read_text(encoding="utf-8"))["version"]
    if windows != version:
        found.append(f"msstore/whats-new.json is for {windows}")
    marker = root / "mac-notes-version.txt"
    mac = marker.read_text(encoding="utf-8").strip() if marker.is_file() else "missing"
    if mac != version:
        found.append(f"mac-notes-version.txt says {mac}")
    for folder in sorted(p for p in (root / "app-store").iterdir() if p.is_dir()):
        file = folder / "whats_new.txt"
        if not file.is_file() or not file.read_text(encoding="utf-8").strip():
            found.append(f"app-store/{folder.name}/whats_new.txt")
    return found


def cmd_tag_version(args) -> None:
    version = tag_version(args.tag, args.line)
    missing = desktop_notes_missing(version) if args.line == "desktop" else []
    if missing:
        sys.exit(f"write the release notes of {version} first (docs/marketing): " + "; ".join(missing))
    print(version)


def upload_result(output: str) -> str:
    """altool can print ERROR and still exit 0, so its words decide: ok, duplicate or error."""
    # Its closing banner wins: Xcode 27's altool logs a harmless "ERROR: ... ResumeFilePath" line on
    # a good upload, and prints "VERIFY SUCCEEDED" for a good validation.
    if re.search(r"(UPLOAD|VALIDATION|VERIFY) SUCCEEDED", output):
        return "ok"
    if any("ERROR" in line or "*** Error" in line for line in output.splitlines()):
        return "duplicate" if any(d in output for d in DUPLICATE) else "error"
    return "ok" if re.search(r"No errors(, \d+ warnings?)?,? (uploading|validating)", output) else "error"


def run_altool(args: list[str], kind: str = "macos") -> str:
    """altool reads AuthKey_<id>.p8 from ~/.appstoreconnect/private_keys itself."""
    done = subprocess.run(["xcrun", "altool", *args, "--type", kind, "--apiKey", asc.KEY_ID, "--apiIssuer", asc.ISSUER],
                          capture_output=True, text=True)
    out = done.stdout + done.stderr
    print(out, end="" if out.endswith("\n") else "\n")  # the only record of a signing or SDK error in CI
    return out


def wait_valid(build: str, version: str, timeout: int = 3600, poll: int = 30, sleep=time.sleep, now=time.monotonic,
               platform: str = "MAC_OS") -> str:
    q = urllib.parse.urlencode({"filter[app]": asc.APP, "filter[version]": build, "filter[preReleaseVersion.version]": version,
                                "filter[preReleaseVersion.platform]": platform, "limit": 5})
    ends = now() + timeout
    while True:
        found = asc.call("GET", f"/v1/builds?{q}")["data"]
        state = found[0]["attributes"]["processingState"] if found else "not listed yet"
        if state == "VALID":
            return found[0]["id"]
        if state in ("INVALID", "FAILED"):
            sys.exit(f"build {version} ({build}) is {state} after Apple's processing")
        if now() >= ends:
            sys.exit(f"build {version} ({build}) still {state} after {timeout} s")
        print(f"build {version} ({build}): {state}")
        sleep(poll)


def versions(platform: str = "MAC_OS") -> list[dict]:
    return asc.call("GET", f"/v1/apps/{asc.APP}/appStoreVersions?filter[platform]={platform}&limit=20")["data"]


def whats_new(locale: str, name: str = "whats_new.txt") -> str | None:
    f = LISTING / locale / name
    return f.read_text(encoding="utf-8").strip() if f.is_file() else None


def copy_review_detail(version_id: str) -> None:
    """Copy the iOS contact details and append Mac-specific notes. Values are never printed."""
    ios = asc.call("GET", f"/v1/apps/{asc.APP}/appStoreVersions?filter[platform]=IOS&limit=1")["data"]
    attrs = {}
    if ios:
        source = asc.call("GET", f"/v1/appStoreVersions/{ios[0]['id']}?include=appStoreReviewDetail").get("included", [])
        if source:
            attrs = {k: v for k, v in source[0]["attributes"].items() if k in REVIEW_FIELDS and v is not None}
    mac_notes = MAC_REVIEW_NOTES.read_text(encoding="utf-8").strip()
    attrs["notes"] = "\n\n".join(filter(None, (attrs.get("notes", "").strip(), mac_notes)))
    have = asc.call("GET", f"/v1/appStoreVersions/{version_id}?include=appStoreReviewDetail").get("included", [])
    if have:
        asc.call("PATCH", f"/v1/appStoreReviewDetails/{have[0]['id']}",
                 {"data": {"type": "appStoreReviewDetails", "id": have[0]["id"], "attributes": attrs}})
    else:
        asc.call("POST", "/v1/appStoreReviewDetails", {"data": {"type": "appStoreReviewDetails", "attributes": attrs,
                 "relationships": {"appStoreVersion": {"data": {"type": "appStoreVersions", "id": version_id}}}}})
    print("review notes: copied from the iOS version")


def submit(version_id: str, platform: str = "MAC_OS") -> None:
    q = urllib.parse.urlencode({"filter[app]": asc.APP, "filter[platform]": platform, "limit": 20})
    subs = [x for x in asc.call("GET", f"/v1/reviewSubmissions?{q}")["data"] if x["attributes"]["state"] in OPEN_SUBMISSION]
    if subs:
        sid = subs[0]["id"]
        items = asc.call("GET", f"/v1/reviewSubmissions/{sid}/items?include=appStoreVersion&limit=50")["data"]
        has = any(((i.get("relationships") or {}).get("appStoreVersion") or {}).get("data", {}).get("id") == version_id for i in items)
    else:
        sid = asc.call("POST", "/v1/reviewSubmissions", {"data": {"type": "reviewSubmissions", "attributes": {"platform": platform},
                       "relationships": {"app": {"data": {"type": "apps", "id": asc.APP}}}}})["data"]["id"]
        has = False
    if not has:
        asc.call("POST", "/v1/reviewSubmissionItems", {"data": {"type": "reviewSubmissionItems", "relationships": {
            "reviewSubmission": {"data": {"type": "reviewSubmissions", "id": sid}},
            "appStoreVersion": {"data": {"type": "appStoreVersions", "id": version_id}}}}})
    asc.call("PATCH", f"/v1/reviewSubmissions/{sid}", {"data": {"type": "reviewSubmissions", "id": sid,
             "attributes": {"submitted": True}}})
    print(f"submitted for review ({sid})")


def upload(pkg: str, platform: str, commit: bool) -> None:
    """altool validates and uploads the package; a build already uploaded goes on (a rerun)."""
    _, kind, name, _ = PLATFORMS[platform]
    for step in ("--validate-app", "--upload-app"):
        if not commit:
            print(f"would altool {step} {pathlib.Path(pkg).name} ({name})")
            continue
        print(f"altool {step} {pathlib.Path(pkg).name}")
        result = upload_result(run_altool([step, "--file", pkg], kind))
        if result == "error":
            sys.exit(f"altool {step} failed (output above is altool's; nothing was submitted)")
        if result == "duplicate":
            print(f"altool {step}: this build is already uploaded; going on")


def finish(version: str, build: str, platform: str, commit: bool, sleep=time.sleep) -> None:
    """The version, the uploaded build on it, What's New, the review notes (macOS), the submission.
    API calls only, so it runs on any runner after every build of the tag passed."""
    store, _, name, notes_file = PLATFORMS[platform]
    say = (lambda what: print(what)) if commit else (lambda what: print("would " + what))
    every = versions(store)
    mine = [v for v in every if v["attributes"]["versionString"] == version]
    if mine and mine[0]["attributes"]["appStoreState"] in SKIP:
        print(f"{name} {version} is {mine[0]['attributes']['appStoreState']}: nothing to do")
        return
    held = [v for v in every if v["attributes"]["versionString"] != version and v["attributes"]["appStoreState"] in HELD]
    if held:
        a = held[0]["attributes"]
        why = (f"{name} {a['versionString']} is {a['appStoreState']}: Apple reviews one {name} version at a time. "
               f"The build of {version} stays uploaded; repeat this release once {a['versionString']} is out of review.")
        if not commit:
            print("would stop: " + why)
            return
        sys.exit(why)
    update = any(v["attributes"]["appStoreState"] in LIVE for v in every)
    if mine:
        vid = mine[0]["id"]
    else:
        editable = [v for v in every if v["attributes"]["appStoreState"] in EDITABLE]
        if editable:  # Apple allows one editable version per platform: it takes the new number
            vid = editable[0]["id"]
            say(f"rename {name} version {editable[0]['attributes']['versionString']} to {version}")
            if commit:
                asc.call("PATCH", f"/v1/appStoreVersions/{vid}", {"data": {"type": "appStoreVersions", "id": vid,
                         "attributes": {"versionString": version}}})
        else:
            say(f"create {name} version {version}")
            vid = asc.call("POST", "/v1/appStoreVersions", {"data": {"type": "appStoreVersions",
                "attributes": {"platform": store, "versionString": version, "releaseType": "AFTER_APPROVAL"},
                "relationships": {"app": {"data": {"type": "apps", "id": asc.APP}}}}})["data"]["id"] if commit else None
    if not commit:
        say(f"wait for build {version} ({build}), attach it, write What's New and submit")
        print("dry run: nothing changed")
        return
    bid = wait_valid(build, version, sleep=sleep, platform=store)
    asc.call("PATCH", f"/v1/appStoreVersions/{vid}/relationships/build", {"data": {"type": "builds", "id": bid}})
    print(f"build {bid} attached to {name} {version}")
    if update:
        locs = asc.call("GET", f"/v1/appStoreVersions/{vid}/appStoreVersionLocalizations?limit=50")["data"]
        missing = [l["attributes"]["locale"] for l in locs if not whats_new(l["attributes"]["locale"], notes_file)]
        if missing:
            sys.exit("What's New is missing for " + ", ".join(missing) + f" ({LISTING}/<locale>/{notes_file})")
        for l in locs:
            asc.call("PATCH", f"/v1/appStoreVersionLocalizations/{l['id']}", {"data": {"type": "appStoreVersionLocalizations",
                     "id": l["id"], "attributes": {"whatsNew": whats_new(l["attributes"]["locale"], notes_file)}}})
        print(f"What's New written in {len(locs)} languages")
    if platform == "mac":
        copy_review_detail(vid)
    submit(vid, store)


def release(pkg: str, version: str, build: str, commit: bool, sleep=time.sleep) -> None:
    """Both steps on the Mac, as before the release tags: nothing uploaded for a version in review."""
    mine = [v for v in versions("MAC_OS") if v["attributes"]["versionString"] == version]
    if mine and mine[0]["attributes"]["appStoreState"] in SKIP:
        print(f"macOS {version} is {mine[0]['attributes']['appStoreState']}: nothing to do")
        return
    upload(pkg, "mac", commit)
    finish(version, build, "mac", commit, sleep=sleep)


def cmd_mac_release(args) -> None:
    release(args.pkg, args.version, args.build, args.commit)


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
    r = sub.add_parser("mac-release")
    r.add_argument("pkg")
    r.add_argument("--version", required=True)
    r.add_argument("--build", required=True)
    r.add_argument("--commit", action="store_true")
    r.set_defaults(run=cmd_mac_release)
    u = sub.add_parser("upload")
    u.add_argument("pkg")
    u.add_argument("--platform", required=True, choices=sorted(PLATFORMS))
    u.add_argument("--commit", action="store_true")
    u.set_defaults(run=lambda a: upload(a.pkg, a.platform, a.commit))
    f = sub.add_parser("finish")
    f.add_argument("--platform", required=True, choices=sorted(PLATFORMS))
    f.add_argument("--version", required=True)
    f.add_argument("--build", required=True)
    f.add_argument("--commit", action="store_true")
    f.set_defaults(run=lambda a: finish(a.version, a.build, a.platform, a.commit))
    t = sub.add_parser("tag-version")
    t.add_argument("tag")
    t.add_argument("--line", default="desktop", choices=sorted(TAGS))
    t.set_defaults(run=cmd_tag_version)
    args = p.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
