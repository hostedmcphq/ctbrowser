#!/usr/bin/env python3
"""Google Play Developer API for CTBrowser (docs/marketing/play-listing.md, docs/08 minggu 19).

    python3 -I tool/play.py check                   # the service account can open an edit
    python3 -I tool/play.py listing                 # validate the 13 listings, change nothing
    python3 -I tool/play.py listing --commit        # save them in Play (store uploads: owner's word only)
    python3 -I tool/play.py bundle <aab> --track internal [--notes] [--mapping <mapping.txt>] [--commit]
    python3 -I tool/play.py images web/store [--with-listing] [--commit]   # icon, screenshots, feature graphic per locale
    python3 -I tool/play.py details --email <address> [--website <url>] [--commit]   # store contact details
    python3 -I tool/play.py notes --track production --version-code 110000 [--commit]   # release notes per locale

The key is the service account JSON at apps/android/play-service-account.json (git-ignored, 0600,
or CT_PLAY_KEY). It is read here and never printed; the access token is signed with `openssl`, so the
script needs nothing outside the standard library. Without --commit every edit is validated and then
deleted, so a dry run leaves Play as it was. Play cannot create the app: it is made in Play Console
first, and the service account is given access to it there (Users and permissions).
"""
import argparse
import base64
import json
import os
import pathlib
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
PACKAGE = "com.ctbrowser"
KEY = pathlib.Path(os.environ.get("CT_PLAY_KEY", ROOT / "apps" / "android" / "play-service-account.json"))
PLAY = ROOT / "docs" / "marketing" / "play"
API = f"https://androidpublisher.googleapis.com/androidpublisher/v3/applications/{PACKAGE}"
UPLOAD = f"https://androidpublisher.googleapis.com/upload/androidpublisher/v3/applications/{PACKAGE}"


def b64(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def token() -> str:
    sa = json.loads(KEY.read_text())
    now = int(time.time())
    head = b64(json.dumps({"alg": "RS256", "typ": "JWT"}).encode())
    claims = b64(json.dumps({"iss": sa["client_email"], "scope": "https://www.googleapis.com/auth/androidpublisher",
                             "aud": sa["token_uri"], "iat": now, "exp": now + 3600}).encode())
    signing = f"{head}.{claims}".encode()
    # The private key reaches openssl through a pipe, never a file or the command line.
    r, w = os.pipe()
    os.write(w, sa["private_key"].encode())
    os.close(w)
    try:
        sig = subprocess.run(["openssl", "dgst", "-sha256", "-sign", f"/dev/fd/{r}"], input=signing,
                             capture_output=True, pass_fds=(r,), check=True).stdout
    finally:
        os.close(r)
    body = urllib.parse.urlencode({"grant_type": "urn:ietf:params:oauth:grant-type:jwt-bearer",
                                   "assertion": f"{signing.decode()}.{b64(sig)}"}).encode()
    with urllib.request.urlopen(urllib.request.Request(sa["token_uri"], body), timeout=30) as resp:
        return json.load(resp)["access_token"]


class Play:
    def __init__(self):
        self.auth = {"Authorization": f"Bearer {token()}"}

    def call(self, method: str, url: str, body=None, data: bytes | None = None, ctype: str | None = None):
        headers = dict(self.auth)
        if body is not None:
            data, ctype = json.dumps(body).encode(), "application/json"
        if ctype:
            headers["Content-Type"] = ctype
        for attempt in range(4):
            req = urllib.request.Request(url, data=data, method=method, headers=headers)
            try:
                with urllib.request.urlopen(req, timeout=600) as resp:
                    raw = resp.read()
                    return json.loads(raw) if raw else {}
            except urllib.error.HTTPError as e:
                # Play answers 429 and 5xx now and then; a short wait usually clears it.
                if (e.code == 429 or e.code >= 500) and attempt < 3:
                    time.sleep(2 ** attempt * 3)
                    continue
                detail = e.read().decode(errors="replace")
                try:
                    detail = json.loads(detail)["error"]["message"]
                except (ValueError, KeyError):
                    pass
                sys.exit(f"Play API {method} {url.split(PACKAGE)[-1] or '/'}: HTTP {e.code}: {detail}")

    def edit(self) -> str:
        return self.call("POST", f"{API}/edits", {})["id"]

    def finish(self, edit: str, commit: bool):
        self.call("POST", f"{API}/edits/{edit}:validate")
        if commit:
            self.call("POST", f"{API}/edits/{edit}:commit")
            print("committed")
        else:
            self.call("DELETE", f"{API}/edits/{edit}")
            print("valid; dry run, nothing changed in Play (add --commit to save)")


def read(locale: str, name: str) -> str:
    return (PLAY / locale / name).read_text(encoding="utf-8")


def cmd_check(play: Play, _):
    edit = play.edit()
    details = play.call("GET", f"{API}/edits/{edit}/details")
    listings = play.call("GET", f"{API}/edits/{edit}/listings").get("listings", [])
    tracks = play.call("GET", f"{API}/edits/{edit}/tracks").get("tracks", [])
    play.call("DELETE", f"{API}/edits/{edit}")
    print(f"{PACKAGE}: access ok")
    print(f"  default language: {details.get('defaultLanguage')}")
    print(f"  listings in Play: {', '.join(sorted(l['language'] for l in listings)) or 'none'}")
    print(f"  tracks: {', '.join(t['track'] for t in tracks) or 'none'}")


def cmd_listing(play: Play, a):
    if subprocess.run([sys.executable, "-I", str(ROOT / "tool" / "check_listing.py")]).returncode:
        sys.exit("fix the listing texts first")
    locales = a.locales or sorted(p.name for p in PLAY.iterdir() if p.is_dir())
    edit = play.edit()
    for loc in locales:
        put_listing(play, edit, loc)
        print(f"  {loc}")
    play.finish(edit, a.commit)


def put_listing(play: Play, edit: str, loc: str):
    play.call("PUT", f"{API}/edits/{edit}/listings/{loc}", {
        "language": loc,
        "title": read(loc, "title.txt"),
        "shortDescription": read(loc, "short_description.txt"),
        "fullDescription": read(loc, "full_description.txt"),
    })


ICON = ROOT / "apps" / "android" / "app" / "src" / "main" / "ic_launcher-playstore.png"


def cmd_details(play: Play, a):
    """The listing's contact details, shown on the store page; the default language stays."""
    edit = play.edit()
    details = play.call("GET", f"{API}/edits/{edit}/details")
    details["contactEmail"] = a.email
    if a.website:
        details["contactWebsite"] = a.website
    play.call("PUT", f"{API}/edits/{edit}/details", details)
    print(f"  contact email set{', website ' + a.website if a.website else ''}")
    play.finish(edit, a.commit)


def release_notes() -> list[dict]:
    """Each locale's release_notes.txt, 500 characters at most, as Play's releaseNotes."""
    notes = []
    for d in sorted(p for p in PLAY.iterdir() if p.is_dir()):
        f = d / "release_notes.txt"
        if f.exists():
            text = f.read_text(encoding="utf-8").strip()
            if len(text) > 500:
                sys.exit(f"{f}: {len(text)} characters, Play takes 500")
            notes.append({"language": d.name, "text": text})
    return notes


def cmd_notes(play: Play, a):
    """Sets the "What's new" text of the release holding <version code> on <track>, from each
    locale's release_notes.txt (500 characters at most); the release keeps its status."""
    notes = release_notes()
    edit = play.edit()
    track = play.call("GET", f"{API}/edits/{edit}/tracks/{a.track}")
    release = next((r for r in track.get("releases", []) if str(a.version_code) in r.get("versionCodes", [])), None)
    if release is None:
        sys.exit(f"no release with versionCode {a.version_code} on {a.track}")
    release["releaseNotes"] = notes
    play.call("PUT", f"{API}/edits/{edit}/tracks/{a.track}", track)
    print(f"  {a.track} {a.version_code} ({release.get('status')}): notes in {len(notes)} languages")
    play.finish(edit, a.commit)


def cmd_images(play: Play, a):
    """Replaces each locale's icon (the Play icon, 512 px), phone screenshots (1.jpg, 2.jpg, ... in
    order) and feature graphic with the files in <dir>/<locale>/ (tool/make_store_shots.py);
    --with-listing also sends the texts."""
    if a.with_listing and subprocess.run([sys.executable, "-I", str(ROOT / "tool" / "check_listing.py")]).returncode:
        sys.exit("fix the listing texts first")
    root = pathlib.Path(a.dir)
    locales = a.locales or sorted(p.name for p in root.iterdir() if p.is_dir())
    edit = play.edit()
    for loc in locales:
        shots = sorted(root.glob(f"{loc}/[0-9]*.jpg"), key=lambda p: int(p.stem))
        if not shots:
            sys.exit(f"{root}/{loc}: no screenshots")
        if a.with_listing:
            put_listing(play, edit, loc)
        for kind, files in (("icon", [ICON]), ("phoneScreenshots", shots), ("featureGraphic", [root / loc / "feature.jpg"])):
            play.call("DELETE", f"{API}/edits/{edit}/listings/{loc}/{kind}")
            for f in files:
                play.call("POST", f"{UPLOAD}/edits/{edit}/listings/{loc}/{kind}?uploadType=media",
                          data=f.read_bytes(), ctype="image/png" if f.suffix == ".png" else "image/jpeg")
        print(f"  {loc}: icon, {len(shots)} screenshots, feature graphic{', texts' if a.with_listing else ''}")
    play.finish(edit, a.commit)


def cmd_bundle(play: Play, a):
    aab = pathlib.Path(a.aab)
    edit = play.edit()
    up = play.call("POST", f"{UPLOAD}/edits/{edit}/bundles?uploadType=media", data=aab.read_bytes(),
                   ctype="application/octet-stream")
    code = up["versionCode"]
    print(f"  uploaded versionCode {code}")
    if a.mapping:  # R8's mapping, so Play shows crash stacks with the real names
        play.call("POST", f"{UPLOAD}/edits/{edit}/apks/{code}/deobfuscationFiles/proguard?uploadType=media",
                  data=pathlib.Path(a.mapping).read_bytes(), ctype="application/octet-stream")
        print(f"  R8 mapping for versionCode {code}")
    release = {"versionCodes": [str(code)], "status": a.status}
    if a.notes:
        release["releaseNotes"] = release_notes()
    play.call("PUT", f"{API}/edits/{edit}/tracks/{a.track}", {"track": a.track, "releases": [release]})
    print(f"  track {a.track}: {a.status}")
    play.finish(edit, a.commit)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("check")
    li = sub.add_parser("listing")
    li.add_argument("--locales", nargs="*")
    li.add_argument("--commit", action="store_true")
    bu = sub.add_parser("bundle")
    bu.add_argument("aab")
    bu.add_argument("--track", default="internal", choices=["internal", "alpha", "beta", "production"])
    bu.add_argument("--status", default="draft", choices=["draft", "completed"])
    bu.add_argument("--notes", action="store_true", help="release notes from each locale's release_notes.txt")
    bu.add_argument("--mapping", help="R8 mapping.txt of this build, uploaded in the same edit")
    bu.add_argument("--commit", action="store_true")
    de = sub.add_parser("details")
    de.add_argument("--email", required=True)
    de.add_argument("--website")
    de.add_argument("--commit", action="store_true")
    no = sub.add_parser("notes")
    no.add_argument("--track", required=True, choices=["internal", "alpha", "beta", "production"])
    no.add_argument("--version-code", required=True, type=int)
    no.add_argument("--commit", action="store_true")
    im = sub.add_parser("images")
    im.add_argument("dir")
    im.add_argument("--locales", nargs="*")
    im.add_argument("--with-listing", action="store_true")
    im.add_argument("--commit", action="store_true")
    a = ap.parse_args()
    if not KEY.exists():
        sys.exit(f"no service account key at {KEY}")
    play = Play()
    {"check": cmd_check, "listing": cmd_listing, "bundle": cmd_bundle, "images": cmd_images, "details": cmd_details, "notes": cmd_notes}[a.cmd](play, a)


if __name__ == "__main__":
    main()
