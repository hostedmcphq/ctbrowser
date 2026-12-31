#!/usr/bin/env python3
"""Sends CTBrowser for Windows to the Microsoft Store and submits it, with the
release notes of docs/marketing/msstore/whats-new.json and the description and
features of docs/marketing/msstore/<lang>/, through the Store submission API (docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md;
BIShare's store/msstore_submit.py, the same account).

    python3 tool/msstore_submit.py <store.msix> --version <x.y.z> [--dry-run] [--no-commit]
    python3 tool/msstore_submit.py --commit-pending --version <x.y.z>

Needs MSSTORE_TENANT_ID, MSSTORE_CLIENT_ID, MSSTORE_CLIENT_SECRET (an Entra
app added to Partner Center with the Manager role) and MSSTORE_PRODUCT_ID
(CTBrowser's Store ID).

What it does: a new submission (a copy of the last published one, so the
first submission is made by hand in Partner Center), the old packages out and
<store.msix> in, the release notes, description and features of every listing
language (what was typed in Partner Center for these is replaced), then the commit; it waits for the Store to accept the package. --dry-run only reads
and prints. --no-commit leaves the submission as a draft in Partner Center.
A submission the Store is still working on is never replaced; a draft is. When
the Store is not ready for a new one (still working on one, or nothing
published yet) it writes nothing and exits with 3, so the release workflow holds
back Windows only. It stops before anything is written when the notes are not
for this version or a Store language has none. --commit-pending commits the draft a tag left in
Partner Center (sends nothing new), only when its package is this version's.
"""

import io
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import msstore_listing as listing  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
WHATS_NEW = ROOT / "docs/marketing/msstore/whats-new.json"
API = "https://manage.devcenter.microsoft.com/v1.0/my/applications"
# Statuses of a submission the Store is still working on: it cannot be replaced.
BUSY = {"CommitStarted", "PreProcessing", "Certification", "Release", "Publishing"}
# Exit code when the Store is not ready for a new submission (not_ready).
NOT_READY = 3
NOTES_MAX = 1500


def busy(status: str | None) -> bool:
    return status in BUSY


def notes_for(listing_langs: list[str], version: str, whats_new: dict) -> dict[str, str]:
    """Each Store listing language's notes: its own, else those of a language of the same
    base (es-mx takes es-419). Exits when the notes are not for `version`, one is empty or too
    long, or a language has none."""
    if whats_new.get("version") != version:
        sys.exit(f"whats-new.json is for {whats_new.get('version')}, the release is {version}: write its notes first")
    notes = {k.lower(): v for k, v in whats_new["notes"].items()}
    out, missing = {}, []
    for lang in listing_langs:
        key = lang.lower()
        text = notes.get(key) or next((v for k, v in notes.items() if k.split("-")[0] == key.split("-")[0]), None)
        if text is None:
            missing.append(lang)
            continue
        if not text.strip() or len(text) > NOTES_MAX:
            sys.exit(f"whats-new.json {lang}: {len(text)} characters (1 to {NOTES_MAX})")
        out[lang] = text
    if missing:
        sys.exit(f"no release notes for {', '.join(missing)}: add them to whats-new.json")
    return out


def put_texts(listings: dict) -> list[str]:
    """The repository's description and features on each Store listing, a language's own or those of
    the same base; the languages that changed. Exits before anything is written when one has none
    or Partner Center would refuse it."""
    folders = {p.name: p for p in listing.LISTING.iterdir() if p.is_dir()}
    found = {}
    for lang in listings:
        name = listing.column_for(lang.lower(), sorted(folders))
        if name is None:
            sys.exit(f"no listing texts for {lang}: add {listing.LISTING.name}/{lang}/")
        problems = listing.check(folders[name])
        if problems:
            sys.exit(f"{name}: {'; '.join(problems)}")
        found[lang] = listing.read(folders[name])
    changed = []
    for lang, texts in found.items():
        base = listings[lang]["baseListing"]
        have = (base.get("description") or "").replace("\r\n", "\n").strip(), base.get("features")
        if have != (texts["description"], texts["features"]):
            base.update(description=texts["description"], features=texts["features"])
            changed.append(lang)
    return changed


def pending_to_commit(app: dict, status: str | None, packages: list[dict], version: str) -> str:
    """The draft submission to commit for `version`: there is one, the Store is not working on
    it, and it holds this version's package (x.y.z.0). Exits otherwise. The Store reads a new
    package's version when the draft is committed: until then only its file name says it."""
    pending = app.get("pendingApplicationSubmission")
    if not pending:
        sys.exit("no draft submission to commit: push the tag first")
    if busy(status) or status != "PendingCommit":
        sys.exit(f"submission {pending['id']} is {status}, not a draft")
    kept = [p for p in packages if p.get("fileStatus") != "PendingDelete"]
    if not any(p["version"] == f"{version}.0" if p.get("version")
               else str(p.get("fileName")).startswith(f"CTBrowser-{version}-") for p in kept):
        sys.exit(f"the draft holds no {version}.0 package: {[p.get('version') or p.get('fileName') for p in kept]}")
    return pending["id"]


def not_ready(app: dict, pending_status: str | None) -> str | None:
    """Why the Store takes no new submission now, or None: nothing published yet (the first
    submission is made in Partner Center), or a submission it is still working on."""
    if not app.get("lastPublishedApplicationSubmission"):
        return "CTBrowser has no published submission yet: the first one is made in Partner Center"
    pending = app.get("pendingApplicationSubmission")
    if pending and busy(pending_status):
        return f"the Store is still working on submission {pending['id']} ({pending_status}); try again when it is done"
    return None


def env(name: str) -> str:
    v = os.environ.get(name, "").strip()
    if not v:
        sys.exit(f"{name} is not set")
    return v


def token() -> str:
    body = urllib.parse.urlencode({
        "grant_type": "client_credentials",
        "client_id": env("MSSTORE_CLIENT_ID"),
        "client_secret": env("MSSTORE_CLIENT_SECRET"),
        "resource": "https://manage.devcenter.microsoft.com",
    }).encode()
    url = f"https://login.microsoftonline.com/{env('MSSTORE_TENANT_ID')}/oauth2/token"
    return json.load(urllib.request.urlopen(url, body))["access_token"]


def call(tok: str, method: str, path: str, body: dict | None = None) -> dict:
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(f"{API}/{path}", data=data, method=method,
                                 headers={"Authorization": f"Bearer {tok}", "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req) as r:
            raw = r.read()
            return json.loads(raw) if raw else {}
    except urllib.error.HTTPError as e:
        sys.exit(f"{method} {path}: HTTP {e.code} {e.read().decode(errors='replace')[:600]}")


def wait_for_commit(tok: str, app_id: str, sub_id: str) -> int:
    status, details = "CommitStarted", None
    for _ in range(60):
        s = call(tok, "GET", f"{app_id}/submissions/{sub_id}/status")
        status, details = s.get("status"), s.get("statusDetails")
        if status != "CommitStarted":
            break
        time.sleep(30)
    print(f"status: {status}")
    if status == "CommitFailed":
        print(json.dumps(details, indent=2)[:3000])
        return 1
    return 0


def commit_pending(version: str) -> int:
    tok = token()
    app_id = env("MSSTORE_PRODUCT_ID")
    app = call(tok, "GET", app_id)
    pending = app.get("pendingApplicationSubmission") or {}
    status = call(tok, "GET", f"{app_id}/submissions/{pending['id']}/status").get("status") if pending else None
    sub = call(tok, "GET", f"{app_id}/submissions/{pending['id']}") if pending else {}
    sub_id = pending_to_commit(app, status, sub.get("applicationPackages", []), version)
    call(tok, "POST", f"{app_id}/submissions/{sub_id}/commit")
    print(f"committed submission {sub_id}")
    return wait_for_commit(tok, app_id, sub_id)


def main(argv: list[str]) -> int:
    if "--commit-pending" in argv:
        if "--version" not in argv:
            sys.exit(__doc__)
        return commit_pending(argv[argv.index("--version") + 1])
    args = [a for a in argv[1:] if not a.startswith("--")]
    dry, commit = "--dry-run" in argv, "--no-commit" not in argv
    version = argv[argv.index("--version") + 1] if "--version" in argv else None
    if version in args:
        args.remove(version)
    if len(args) != 1 or not version:
        sys.exit(__doc__)
    msix = pathlib.Path(args[0])
    if not msix.is_file():
        sys.exit(f"no package at {msix}")
    whats_new = json.loads(WHATS_NEW.read_text(encoding="utf-8"))

    tok = token()
    app_id = env("MSSTORE_PRODUCT_ID")
    app = call(tok, "GET", app_id)
    pending = app.get("pendingApplicationSubmission")
    status = call(tok, "GET", f"{app_id}/submissions/{pending['id']}/status").get("status") if pending else None
    reason = not_ready(app, status)
    if reason:
        print(f"not ready: {reason}", file=sys.stderr)
        return NOT_READY
    published = call(tok, "GET", f"{app_id}/submissions/{app['lastPublishedApplicationSubmission']['id']}")
    notes = notes_for(list(published.get("listings", {})), version, whats_new)
    put_texts(json.loads(json.dumps(published.get("listings", {}))))  # stops here when a text is missing
    if pending:
        print(f"draft submission {pending['id']} ({status}) is replaced")
        if not dry:
            call(tok, "DELETE", f"{app_id}/submissions/{pending['id']}")

    sub = published if dry else call(tok, "POST", f"{app_id}/submissions")
    for p in sub.get("applicationPackages", []):
        p["fileStatus"] = "PendingDelete"
    sub.setdefault("applicationPackages", []).append({"fileName": msix.name, "fileStatus": "PendingUpload"})
    for lang, entry in sub.get("listings", {}).items():
        entry["baseListing"]["releaseNotes"] = notes[lang]
    print(f"release notes for {len(notes)} listings")
    print(f"new description or features: {', '.join(put_texts(sub.get('listings', {}))) or 'none'}")
    print(f"package: {msix.name} ({msix.stat().st_size // 1024} KB), replacing {len(sub['applicationPackages']) - 1}")
    if dry:
        print("dry run: nothing sent")
        return 0

    call(tok, "PUT", f"{app_id}/submissions/{sub['id']}", sub)
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        z.write(msix, msix.name)
    put = urllib.request.Request(sub["fileUploadUrl"].replace("+", "%2B"), data=buf.getvalue(), method="PUT",
                                 headers={"x-ms-blob-type": "BlockBlob"})
    urllib.request.urlopen(put).read()
    print(f"uploaded to submission {sub['id']}")
    if not commit:
        print("left as a draft in Partner Center")
        return 0

    call(tok, "POST", f"{app_id}/submissions/{sub['id']}/commit")
    return wait_for_commit(tok, app_id, sub["id"])


if __name__ == "__main__":
    sys.exit(main(sys.argv))
