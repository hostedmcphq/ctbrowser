#!/usr/bin/env python3
"""App Store Connect API for CTBrowser on iOS (docs/decisions/2026-12-07-ios-rilis.md).

    python3 -I tool/asc.py check                    # the key works; CTBrowser's bundle ids and app
    python3 -I tool/asc.py bundle-ids [--commit]    # register com.ctbrowser and com.ctbrowser.widget
    python3 -I tool/asc.py listing [--screenshots web/store/ios] [--commit]
        # docs/marketing/app-store/<locale>/ texts (name, subtitle, keywords, promotional text,
        # description, URLs), the category and version 1.0.0; with --screenshots the 6.9" and 6.1" sets
    python3 -I tool/asc.py listing --platform mac [--screenshots web/store/mac] [--commit]
        # the macOS version (made on --commit when there is none): description_mac.txt and
        # promotional_text_mac.txt, the iOS keywords and URLs, the APP_DESKTOP set; never the app
        # info (name, subtitle, category), which the iOS listing owns
    python3 -I tool/asc.py upload <ipa> [--commit]  # the build, through altool with the same key
    python3 -I tool/asc.py duo web/store/ios [--commit]
        # iPhone Duo screenshots (inner screen open, then outer screen closed) per locale, through
        # the App Asset Library: placement APP_SCREENSHOT, group IPHONE_DUO_PROFILE
    python3 -I tool/asc.py creative web/store/ios [--commit]
        # the search results image and the product page header per locale, through the App Asset
        # Library (upload once, place on each App Store version localization)

The account is PT Billion Jaya Group's (team 59T9LR42SG). The key is the team's App Store Connect
API key. Its id and issuer come from ASC_KEY_ID and ASC_ISSUER_ID, else from
~/.appstoreconnect/ctbrowser.json ({"key_id": ..., "issuer_id": ...}); the key itself is
AuthKey_<id>.p8 in ~/.appstoreconnect/private_keys (0600), or ASC_KEY_PATH. It is read here and
never printed; the token
is signed with `openssl`, so the script needs nothing outside the standard library. Without
--commit nothing is written. Every write is a store change: run it only on the owner's word.
"""
import argparse
import base64
import hashlib
import json
import os
import pathlib
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

TEAM = "59T9LR42SG"
_LOCAL = pathlib.Path.home() / ".appstoreconnect" / "ctbrowser.json"
_SAVED = json.loads(_LOCAL.read_text()) if _LOCAL.is_file() else {}
KEY_ID = os.environ.get("ASC_KEY_ID") or _SAVED.get("key_id", "")
ISSUER = os.environ.get("ASC_ISSUER_ID") or _SAVED.get("issuer_id", "")
KEY = pathlib.Path(os.environ.get("ASC_KEY_PATH", pathlib.Path.home() / ".appstoreconnect" / "private_keys" / f"AuthKey_{KEY_ID}.p8"))
API = "https://api.appstoreconnect.apple.com"
ROOT = pathlib.Path(__file__).resolve().parent.parent
LISTING = ROOT / "docs" / "marketing" / "app-store"
APP = "6844143599"  # made by the owner in App Store Connect on 7 December 2026
VERSION = "1.0.0"   # CFBundleShortVersionString in apps/ios/project.yml
COPYRIGHT = "2026 PT Billion Jaya Group"
CATEGORIES = ("UTILITIES", "PRODUCTIVITY")  # docs/marketing/app-store-listing.md §3
# Screenshot folders of tool/make_store_shots.py --ios per App Store display type.
SETS = {"APP_IPHONE_67": "ios_phone", "APP_IPHONE_61": "ios_phone_61"}
# tool/make_store_shots.py --mac writes web/store/mac/<locale>/{1..5}.jpg (2880 x 1800).
MAC_SETS = {"APP_DESKTOP": "."}
# Locales without screenshots of their own use another's (en-GB shows the en-US set).
SHOTS_OF = {"en-GB": "en-US"}
# Creative assets (App Asset Library reference data, read 8 December 2026): one per placement type
# and localization, group DEFAULT_PROFILE.
CREATIVE = {"search.png": "APP_STORE_SEARCH_RESULTS_ASSET", "header.png": "PRODUCT_PAGE_HEADER_ASSET"}
EDITABLE = ("PREPARE_FOR_SUBMISSION", "DEVELOPER_REJECTED", "REJECTED", "METADATA_REJECTED")
# The release bundle ids (project.yml, Release); Debug keeps the .dev ones.
BUNDLES = {"com.ctbrowser": "CTBrowser", "com.ctbrowser.widget": "CTBrowser Widget"}


def b64(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def raw_signature(der: bytes) -> bytes:
    """ES256 wants r||s, 32 bytes each; openssl gives the DER SEQUENCE of two INTEGERs."""
    assert der[0] == 0x30, "not a DER signature"
    i = 2 if der[1] < 0x80 else 2 + (der[1] & 0x7F)
    out = b""
    for _ in range(2):
        assert der[i] == 0x02
        n = der[i + 1]
        out += der[i + 2:i + 2 + n].lstrip(b"\0").rjust(32, b"\0")
        i += 2 + n
    return out


def token() -> str:
    if not KEY.is_file():
        sys.exit(f"no App Store Connect key at {KEY}")
    now = int(time.time())
    head = b64(json.dumps({"alg": "ES256", "kid": KEY_ID, "typ": "JWT"}).encode())
    body = b64(json.dumps({"iss": ISSUER, "iat": now, "exp": now + 1100, "aud": "appstoreconnect-v1"}).encode())
    der = subprocess.run(["openssl", "dgst", "-sha256", "-sign", str(KEY)], input=f"{head}.{body}".encode(),
                         capture_output=True, check=True).stdout
    return f"{head}.{body}.{b64(raw_signature(der))}"


_token = None
_made = 0.0
TOKEN_AGE = 900  # renewed well before its 1100 s expiry: a Mac release waits up to an hour for Apple


def bearer(fresh: bool = False, now=None) -> str:
    global _token, _made
    at = (now or time.time)()
    if fresh or _token is None or at - _made > TOKEN_AGE:
        _token, _made = token(), at
    return _token


def call(method: str, path: str, body=None) -> dict:
    renewed = False
    for attempt in range(4):
        req = urllib.request.Request(API + path, method=method, data=json.dumps(body).encode() if body is not None else None,
                                     headers={"Authorization": f"Bearer {bearer()}", "Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=120) as res:
                data = res.read()
                return json.loads(data) if data else {}
        except urllib.error.HTTPError as e:
            detail = e.read().decode(errors="replace")[:600]
            if e.code == 401 and not renewed:  # once: an expired token, not a wrong key
                renewed = True
                bearer(fresh=True)
                continue
            if e.code >= 500 and attempt < 3:
                time.sleep(5 * (attempt + 1))
                continue
            sys.exit(f"{method} {path}: HTTP {e.code} {detail}")
        except (urllib.error.URLError, OSError):  # a dropped connection
            if attempt == 3:
                raise
            time.sleep(5 * (attempt + 1))
    raise RuntimeError("unreachable")


def put_chunk(op: dict, chunk: bytes) -> None:
    """One part of a screenshot to Apple's upload URL (no App Store Connect token)."""
    for attempt in range(4):
        try:
            req = urllib.request.Request(op["url"], method=op["method"], data=chunk,
                                         headers={h["name"]: h["value"] for h in op["requestHeaders"]})
            with urllib.request.urlopen(req, timeout=300) as res:
                res.read()
            return
        except (urllib.error.URLError, OSError):
            if attempt == 3:
                raise
            time.sleep(5 * (attempt + 1))


def bundle_ids() -> dict:
    """identifier -> (id, name, platform) for CTBrowser's ids already in the account."""
    q = urllib.parse.urlencode({"filter[identifier]": ",".join(BUNDLES), "limit": 50})
    out = {}
    for item in call("GET", f"/v1/bundleIds?{q}")["data"]:
        a = item["attributes"]
        if a["identifier"] in BUNDLES:  # the filter also matches longer ids that start the same way
            out[a["identifier"]] = (item["id"], a["name"], a["platform"])
    return out


def cmd_check(_):
    have = bundle_ids()
    for ident in BUNDLES:
        print(f"{ident}: " + (f"registered as '{have[ident][1]}' ({have[ident][2]})" if ident in have else "not registered"))
    apps = call("GET", "/v1/apps?" + urllib.parse.urlencode({"filter[bundleId]": "com.ctbrowser"}))["data"]
    print("app: " + (f"{apps[0]['attributes']['name']} (Apple ID {apps[0]['id']})" if apps else "none yet (made in App Store Connect › Apps › New App)"))


def cmd_bundle_ids(args):
    have = bundle_ids()
    for ident, name in BUNDLES.items():
        if ident in have:
            print(f"{ident}: already registered")
            continue
        if not args.commit:
            print(f"{ident}: would register as '{name}' (IOS); dry run")
            continue
        made = call("POST", "/v1/bundleIds", {"data": {"type": "bundleIds", "attributes": {
            "identifier": ident, "name": name, "platform": "IOS"}}})
        print(f"{ident}: registered ({made['data']['id']})")


def texts(locale: str, platform: str = "IOS") -> dict:
    folder = LISTING / locale
    read = lambda name: (folder / name).read_text(encoding="utf-8").strip()
    mac = "_mac" if platform == "MAC_OS" else ""
    return {"name": read("name.txt"), "subtitle": read("subtitle.txt"), "keywords": read("keywords.txt"),
            "promotionalText": read(f"promotional_text{mac}.txt"), "description": read(f"description{mac}.txt"),
            "supportUrl": read("support_url.txt"), "marketingUrl": read("marketing_url.txt"),
            "privacyPolicyUrl": read("privacy_url.txt")}


def editable_version(commit: bool, platform: str = "IOS") -> str | None:
    """The editable version's id. The macOS one is made on commit when the app has no macOS version
    yet (None in a dry run), and its version string is left alone: mac-release names it per tag."""
    vers = call("GET", f"/v1/apps/{APP}/appStoreVersions?filter[platform]={platform}&limit=10")["data"]
    ver = next((v for v in vers if v["attributes"]["appStoreState"] in EDITABLE), None)
    if ver is None and platform == "MAC_OS" and not vers:
        print(f"would create macOS version {VERSION}" + ("" if commit else "; dry run"))
        if not commit:
            return None
        return call("POST", "/v1/appStoreVersions", {"data": {"type": "appStoreVersions", "attributes": {
            "platform": "MAC_OS", "versionString": VERSION, "copyright": COPYRIGHT, "releaseType": "AFTER_APPROVAL"},
            "relationships": {"app": {"data": {"type": "apps", "id": APP}}}}})["data"]["id"]
    if ver is None:
        sys.exit(f"no editable {platform} version in App Store Connect")
    if platform == "MAC_OS":
        if ver["attributes"].get("copyright") != COPYRIGHT:
            print(f"copyright {COPYRIGHT}" + ("" if commit else "; dry run"))
            if commit:
                call("PATCH", f"/v1/appStoreVersions/{ver['id']}", {"data": {"type": "appStoreVersions", "id": ver["id"],
                     "attributes": {"copyright": COPYRIGHT}}})
        return ver["id"]
    if ver["attributes"]["versionString"] != VERSION or ver["attributes"].get("copyright") != COPYRIGHT:
        print(f"version {ver['attributes']['versionString']} -> {VERSION}, copyright {COPYRIGHT}" + ("" if commit else "; dry run"))
        if commit:
            call("PATCH", f"/v1/appStoreVersions/{ver['id']}", {"data": {"type": "appStoreVersions", "id": ver["id"],
                 "attributes": {"versionString": VERSION, "copyright": COPYRIGHT}}})
    return ver["id"]


def upsert(kind: str, parent: str, parent_id: str, have: dict, locale: str, attrs: dict, commit: bool) -> None:
    if not commit:
        print(f"  {kind} {locale}: would {'update' if locale in have else 'add'} {', '.join(sorted(attrs))}")
        return
    if locale in have:
        call("PATCH", f"/v1/{kind}/{have[locale]}", {"data": {"type": kind, "id": have[locale], "attributes": attrs}})
    else:
        call("POST", f"/v1/{kind}", {"data": {"type": kind, "attributes": {"locale": locale, **attrs},
             "relationships": {parent: {"data": {"type": parent + "s", "id": parent_id}}}}})
    print(f"  {kind} {locale}: saved")


def replace_set(localization_id: str, display: str, files: list) -> None:
    """The set of one display type becomes `files`; a rerun with the same files changes nothing."""
    sets = call("GET", f"/v1/appStoreVersionLocalizations/{localization_id}/appScreenshotSets?limit=50")["data"]
    set_id = next((x["id"] for x in sets if x["attributes"]["screenshotDisplayType"] == display), None)
    if set_id is None:
        set_id = call("POST", "/v1/appScreenshotSets", {"data": {"type": "appScreenshotSets", "attributes": {"screenshotDisplayType": display},
                      "relationships": {"appStoreVersionLocalization": {"data": {"type": "appStoreVersionLocalizations", "id": localization_id}}}}})["data"]["id"]
    existing = call("GET", f"/v1/appScreenshotSets/{set_id}/appScreenshots?limit=50")["data"]
    done = [(x["attributes"]["fileName"], x["attributes"]["sourceFileChecksum"]) for x in existing]
    want = [(f.name, hashlib.md5(f.read_bytes()).hexdigest()) for f in files]
    if done == want:
        print(f"    {display}: already there")
        return
    for shot in existing:
        call("DELETE", f"/v1/appScreenshots/{shot['id']}")
    for f in files:
        data = f.read_bytes()
        shot = call("POST", "/v1/appScreenshots", {"data": {"type": "appScreenshots", "attributes": {"fileName": f.name, "fileSize": len(data)},
                    "relationships": {"appScreenshotSet": {"data": {"type": "appScreenshotSets", "id": set_id}}}}})["data"]
        for op in shot["attributes"]["uploadOperations"]:
            put_chunk(op, data[op["offset"]:op["offset"] + op["length"]])
        call("PATCH", f"/v1/appScreenshots/{shot['id']}", {"data": {"type": "appScreenshots", "id": shot["id"],
             "attributes": {"uploaded": True, "sourceFileChecksum": hashlib.md5(data).hexdigest()}}})
    print(f"    {display}: {len(files)} uploaded")


def cmd_listing(args):
    platform = "MAC_OS" if getattr(args, "platform", "ios") == "mac" else "IOS"
    locales = sorted(p.name for p in LISTING.iterdir() if p.is_dir())
    app = call("GET", f"/v1/apps/{APP}")["data"]["attributes"]
    print(f"app {APP}: primary locale {app['primaryLocale']}, {len(locales)} listing locales")
    vid = editable_version(args.commit, platform)
    have = {} if vid is None else {l["attributes"]["locale"]: l["id"] for l in
            call("GET", f"/v1/appStoreVersions/{vid}/appStoreVersionLocalizations?limit=50")["data"]}
    print(f"{'macOS' if platform == 'MAC_OS' else 'iOS'} version:")
    for loc in locales:
        t = texts(loc, platform)
        upsert("appStoreVersionLocalizations", "appStoreVersion", vid, have, loc,
               {k: t[k] for k in ("description", "keywords", "promotionalText", "supportUrl", "marketingUrl")}, args.commit)
    if args.screenshots:
        root = pathlib.Path(args.screenshots)
        if args.commit:
            have = {l["attributes"]["locale"]: l["id"] for l in
                    call("GET", f"/v1/appStoreVersions/{vid}/appStoreVersionLocalizations?limit=50")["data"]}
        for loc in locales:
            for display, folder in (MAC_SETS if platform == "MAC_OS" else SETS).items():
                files = sorted((root / SHOTS_OF.get(loc, loc) / folder).glob("*.jpg"))
                if len(files) != 5:
                    sys.exit(f"{root / SHOTS_OF.get(loc, loc) / folder}: {len(files)} screenshots, want 5")
                print(f"  screenshots {loc} {display}: {len(files)} from {SHOTS_OF.get(loc, loc)}/{folder}" + ("" if args.commit else "; dry run"))
                if args.commit:
                    replace_set(have[loc], display, files)
    if platform == "MAC_OS":  # the app info (name, subtitle, category) is shared and set by the iOS listing
        print("committed" if args.commit else "dry run: nothing changed in App Store Connect")
        return
    infos = call("GET", f"/v1/apps/{APP}/appInfos")["data"]
    info = next((i for i in infos if i["attributes"].get("state") not in ("READY_FOR_DISTRIBUTION", "REPLACED_WITH_NEW_INFO")), None)
    if info is None:
        sys.exit("no editable app info")
    print(f"app info: category {' / '.join(CATEGORIES)}" + ("" if args.commit else "; dry run"))
    if args.commit:
        call("PATCH", f"/v1/appInfos/{info['id']}", {"data": {"type": "appInfos", "id": info["id"], "relationships": {
             "primaryCategory": {"data": {"type": "appCategories", "id": CATEGORIES[0]}},
             "secondaryCategory": {"data": {"type": "appCategories", "id": CATEGORIES[1]}}}}})
    have = {l["attributes"]["locale"]: l["id"] for l in
            call("GET", f"/v1/appInfos/{info['id']}/appInfoLocalizations?limit=50")["data"]}
    for loc in locales:
        t = texts(loc)
        upsert("appInfoLocalizations", "appInfo", info["id"], have, loc,
               {k: t[k] for k in ("name", "subtitle", "privacyPolicyUrl")}, args.commit)
    print("committed" if args.commit else "dry run: nothing changed in App Store Connect")


def library_image(library: str, f: pathlib.Path, name: str, category: str = "CREATIVE_ASSETS") -> str:
    """Reserve, upload and commit one image in the app's asset library; its id once processed."""
    data = f.read_bytes()
    image = call("POST", "/v1/appAssetLibraryImages", {"data": {"type": "appAssetLibraryImages",
                 "attributes": {"fileName": f.name, "fileSize": len(data), "category": category, "referenceName": name},
                 "relationships": {"assetLibrary": {"data": {"type": "appAssetLibraries", "id": library}}}}})["data"]
    for op in image["attributes"]["uploadOperations"]:
        put_chunk(op, data[op["offset"]:op["offset"] + op["length"]])
    call("PATCH", f"/v1/appAssetLibraryImages/{image['id']}", {"data": {"type": "appAssetLibraryImages", "id": image["id"],
         "attributes": {"uploaded": True}}})
    for _ in range(90):
        a = call("GET", f"/v1/appAssetLibraryImages/{image['id']}")["data"]["attributes"]
        if a["state"] == "PREPARE_FOR_SUBMISSION":
            return image["id"]
        if a["state"] == "FAILED":
            sys.exit(f"{f}: processing failed: {a.get('stateDetails')}")
        time.sleep(4)
    sys.exit(f"{f}: still processing after 6 minutes")


def cmd_creative(args):
    root = pathlib.Path(args.root)
    locales = sorted(p.name for p in LISTING.iterdir() if p.is_dir())
    vid = editable_version(args.commit)
    have = {l["attributes"]["locale"]: l["id"] for l in
            call("GET", f"/v1/appStoreVersions/{vid}/appStoreVersionLocalizations?limit=50")["data"]}
    library = call("GET", f"/v1/apps/{APP}/assetLibrary")["data"]["id"]
    uploaded: dict[str, str] = {}  # file checksum -> image id: en-GB reuses the en-US files
    for loc in locales:
        for fname, ptype in CREATIVE.items():
            f = root / SHOTS_OF.get(loc, loc) / "creative" / fname
            if not f.is_file():
                sys.exit(f"{f}: missing (tool/make_store_shots.py --ios)")
            digest = hashlib.md5(f.read_bytes()).hexdigest()
            name = f"CTBrowser {fname[:-4]} {SHOTS_OF.get(loc, loc)} {digest[:10]}"
            if not args.commit:
                print(f"  {loc} {ptype}: would place {f.relative_to(root)}; dry run")
                continue
            if loc not in have:
                sys.exit(f"{loc}: no App Store version localization (run listing --commit first)")
            current = call("GET", f"/v1/appStoreVersionLocalizations/{have[loc]}/placements?filter[placementType]={ptype}"
                                  "&include=image&fields[appAssetLibraryImages]=referenceName")
            names = {i["id"]: i["attributes"].get("referenceName") for i in current.get("included", [])}
            placed = current.get("data", [])
            if placed and all(names.get((pl.get("relationships", {}).get("image", {}).get("data") or {}).get("id")) == name for pl in placed):
                print(f"  {loc} {ptype}: already there")
                continue
            for pl in placed:  # a placement cannot change; a new asset takes a new placement
                call("DELETE", f"/v1/appAssetLibraryPlacements/{pl['id']}")
            if digest not in uploaded:
                uploaded[digest] = library_image(library, f, name)
            call("POST", "/v1/appAssetLibraryPlacements", {"data": {"type": "appAssetLibraryPlacements",
                 "attributes": {"placementType": ptype, "placementGroup": "DEFAULT_PROFILE"},
                 "relationships": {"image": {"data": {"type": "appAssetLibraryImages", "id": uploaded[digest]}},
                                   "appStoreVersionLocalization": {"data": {"type": "appStoreVersionLocalizations", "id": have[loc]}}}}})
            print(f"  {loc} {ptype}: placed")
    print("committed" if args.commit else "dry run: nothing changed in App Store Connect")


def cmd_duo(args):
    root = pathlib.Path(args.root)
    locales = sorted(p.name for p in LISTING.iterdir() if p.is_dir())
    vid = editable_version(args.commit)
    have = {l["attributes"]["locale"]: l["id"] for l in
            call("GET", f"/v1/appStoreVersions/{vid}/appStoreVersionLocalizations?limit=50")["data"]}
    library = call("GET", f"/v1/apps/{APP}/assetLibrary")["data"]["id"]
    uploaded: dict[str, str] = {}
    for loc in locales:
        src = SHOTS_OF.get(loc, loc)
        files = sorted((root / src / "ios_duo_inner").glob("*.jpg")) + sorted((root / src / "ios_duo_outer").glob("*.jpg"))
        if len(files) != 10:
            sys.exit(f"{root / src}: {len(files)} Duo screenshots, want 5 inner and 5 outer")
        names = [f"CTBrowser duo {src} {f.parent.name[-5:]} {f.stem} {hashlib.md5(f.read_bytes()).hexdigest()[:10]}" for f in files]
        if not args.commit:
            print(f"  {loc}: would place 10 Duo screenshots from {src}; dry run")
            continue
        current = call("GET", f"/v1/appStoreVersionLocalizations/{have[loc]}/placements?filter[placementType]=APP_SCREENSHOT"
                              "&filter[placementGroup]=IPHONE_DUO_PROFILE&sort=placementGroupPosition&include=image"
                              "&fields[appAssetLibraryImages]=referenceName&limit=50")
        ref = {i["id"]: i["attributes"].get("referenceName") for i in current.get("included", [])}
        placed = [ref.get((pl.get("relationships", {}).get("image", {}).get("data") or {}).get("id")) for pl in current.get("data", [])]
        if placed == names:
            print(f"  {loc}: already there")
            continue
        for pl in current.get("data", []):
            call("DELETE", f"/v1/appAssetLibraryPlacements/{pl['id']}")
        for f, name in zip(files, names):
            digest = name.rsplit(" ", 1)[1]
            if digest not in uploaded:
                uploaded[digest] = library_image(library, f, name, "APP_SCREENSHOTS_AND_PREVIEWS")
            call("POST", "/v1/appAssetLibraryPlacements", {"data": {"type": "appAssetLibraryPlacements",
                 "attributes": {"placementType": "APP_SCREENSHOT", "placementGroup": "IPHONE_DUO_PROFILE"},
                 "relationships": {"image": {"data": {"type": "appAssetLibraryImages", "id": uploaded[digest]}},
                                   "appStoreVersionLocalization": {"data": {"type": "appStoreVersionLocalizations", "id": have[loc]}}}}})
        print(f"  {loc}: 10 Duo screenshots placed")
    print("committed" if args.commit else "dry run: nothing changed in App Store Connect")


def cmd_upload(args):
    ipa = pathlib.Path(args.ipa)
    if not ipa.is_file():
        sys.exit(f"{ipa}: no such file")
    cmd = ["xcrun", "altool", "--upload-app", "--type", "ios", "--file", str(ipa), "--apiKey", KEY_ID, "--apiIssuer", ISSUER]
    if not args.commit:
        print(f"would upload {ipa.name} ({ipa.stat().st_size} bytes) with altool; dry run")
        return
    # altool reads AuthKey_<id>.p8 from ~/.appstoreconnect/private_keys itself.
    sys.exit(subprocess.run(cmd).returncode)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("check").set_defaults(run=cmd_check)
    b = sub.add_parser("bundle-ids")
    b.add_argument("--commit", action="store_true")
    b.set_defaults(run=cmd_bundle_ids)
    li = sub.add_parser("listing")
    li.add_argument("--screenshots")
    li.add_argument("--platform", choices=("ios", "mac"), default="ios")
    li.add_argument("--commit", action="store_true")
    li.set_defaults(run=cmd_listing)
    du = sub.add_parser("duo")
    du.add_argument("root")
    du.add_argument("--commit", action="store_true")
    du.set_defaults(run=cmd_duo)
    cr = sub.add_parser("creative")
    cr.add_argument("root")
    cr.add_argument("--commit", action="store_true")
    cr.set_defaults(run=cmd_creative)
    up = sub.add_parser("upload")
    up.add_argument("ipa")
    up.add_argument("--commit", action="store_true")
    up.set_defaults(run=cmd_upload)
    args = p.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
