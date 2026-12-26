#!/usr/bin/env python3
"""The Microsoft Store listing of CTBrowser for Windows, 13 languages, as a
Partner Center listing CSV (docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md;
BIShare's store/msstore_listing.py way).

    python3 tool/msstore_listing.py                      # check the texts
    python3 tool/msstore_listing.py <exported.csv> <out.csv> --version <x.y.z>

The texts live in docs/marketing/msstore/<lang>/: short_description.txt,
description.txt, features.txt (one per line), keywords.txt (one per line).
In Partner Center, "Import and export Store listings": export the CSV, run
this, import <out.csv>. It writes the title (the reserved name "CTBrowser"),
short description, description, release notes (whats-new.json), features
and search terms of each language column; every other cell stays as it was.
A language column of the export matches a folder by its code, or by its base
language (es-mx takes es-419).
"""

import csv
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LISTING = ROOT / "docs/marketing/msstore"
TITLE = "CTBrowser"  # titles must be names reserved in Partner Center
FORBIDDEN = ["Android", "iPhone", "iPad", "App Store", "Google Play", "WebKit"]


def read(lang_dir: pathlib.Path) -> dict:
    def text(name: str) -> str:
        return (lang_dir / name).read_text(encoding="utf-8").strip()

    def lines(name: str) -> list[str]:
        return [line.strip() for line in text(name).splitlines() if line.strip()]

    return {"short": text("short_description.txt"), "description": text("description.txt"),
            "features": lines("features.txt"), "keywords": lines("keywords.txt")}


def check(lang_dir: pathlib.Path) -> list[str]:
    """What Partner Center would refuse, or a word the Windows listing must not say."""
    d = read(lang_dir)
    problems = []
    if not 1 <= len(d["short"]) <= 1000:
        problems.append(f"short description: {len(d['short'])} characters (1 to 1000)")
    if not 1 <= len(d["description"]) <= 10000:
        problems.append(f"description: {len(d['description'])} characters (1 to 10000)")
    if "http" in d["description"]:
        problems.append("description: no URL allowed")
    if not 1 <= len(d["features"]) <= 20:
        problems.append(f"{len(d['features'])} features (1 to 20 features)")
    problems += [f"feature over 200 characters: {f[:40]}" for f in d["features"] if len(f) > 200]
    if len(d["keywords"]) > 7:
        problems.append(f"{len(d['keywords'])} keywords (at most 7 keywords)")
    problems += [f"keyword over 30 characters: {k}" for k in d["keywords"] if len(k) > 30]
    words = sum(len(k.split()) for k in d["keywords"])
    if words > 21:
        problems.append(f"keywords have {words} words (at most 21 words)")
    every = " ".join([d["short"], d["description"], *d["features"], *d["keywords"]])
    problems += [f"says {w}" for w in FORBIDDEN if w in every]
    return problems


def column_for(lang: str, columns: list[str]) -> str | None:
    lower = {c.lower(): c for c in columns}
    if lang in lower:
        return lower[lang]
    base = lang.split("-")[0]
    return next((c for c in columns if c.lower().split("-")[0] == base), None)


def build(src: pathlib.Path, dst: pathlib.Path, version: str) -> None:
    notes = json.loads((LISTING / "whats-new.json").read_text(encoding="utf-8"))
    if notes["version"] != version:
        sys.exit(f"whats-new.json is for {notes['version']}, not {version}")
    langs = sorted(p.name for p in LISTING.iterdir() if p.is_dir())
    problems = {lang: check(LISTING / lang) for lang in langs}
    if any(problems.values()):
        sys.exit(f"listing problems: {problems}")
    with open(src, encoding="utf-8-sig", newline="") as fh:
        rows = list(csv.reader(fh))
    head = rows[0]
    columns = head[4:]
    col = {name: i for i, name in enumerate(head)}
    by_field = {r[0]: r for r in rows[1:]}

    def put(field: str, column: str, value: str) -> None:
        if field not in by_field:
            return
        row = by_field[field]
        row.extend([""] * (len(head) - len(row)))
        row[col[column]] = value

    missing = [lang for lang in langs if not column_for(lang, columns)]
    if missing:
        sys.exit(f"the export has no column for {missing}: add those languages in Partner Center first")
    for lang in langs:
        column = column_for(lang, columns)
        d = read(LISTING / lang)
        put("Title", column, TITLE)
        put("ShortDescription", column, d["short"])
        put("Description", column, d["description"])
        put("ReleaseNotes", column, notes["notes"][lang])
        for i in range(20):
            put(f"Feature{i + 1}", column, d["features"][i] if i < len(d["features"]) else "")
        for i in range(7):
            put(f"SearchTerm{i + 1}", column, d["keywords"][i] if i < len(d["keywords"]) else "")
    with open(dst, "w", encoding="utf-8-sig", newline="") as fh:
        csv.writer(fh, lineterminator="\r\n").writerows(rows)


def main(argv: list[str]) -> int:
    args = [a for a in argv[1:] if not a.startswith("--")]
    version = argv[argv.index("--version") + 1] if "--version" in argv else None
    if version in args:
        args.remove(version)
    if not args:
        problems = {p.name: check(p) for p in sorted(LISTING.iterdir()) if p.is_dir()}
        bad = {k: v for k, v in problems.items() if v}
        print(bad or f"{len(problems)} listings pass the store limits")
        return 1 if bad else 0
    if len(args) != 2 or not version:
        sys.exit(__doc__)
    build(pathlib.Path(args[0]), pathlib.Path(args[1]), version)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
