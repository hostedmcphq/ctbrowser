#!/usr/bin/env python3
"""Android strings.xml (+ apps/desktop/strings for desktop-only text) -> apps/desktop/ui/i18n/<tag>.json,
in the 13 languages of tool/locales.json, with only the keys the desktop sources use.

One source for the app's text on every platform (docs/superpowers/plans/2026-12-09-desktop-screens.md,
Task 1; the iOS precedent is tool/make_ios_strings.py). Keys are found in calls: t("k"), plural("k", n)
in apps/desktop/ui/src and tr("k"), tr_args("k", ..), tr_plural("k", n) in apps/desktop/src-tauri/src.
Placeholders become {1}, {2}: %1$s -> {1}, a bare %s or %d is numbered in order. A plural becomes `k`
(other) plus `k.<category>`. A key English lacks fails the run; a language without a key gets English's
text, except desktop-only keys, which every language must have. `--check` fails when a JSON is stale.
"""
import json
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent
RES = ROOT / "apps/android/app/src/main/res"
EXTRA = ROOT / "apps/desktop/strings"
OUT = ROOT / "apps/desktop/ui/i18n"
SOURCES = [ROOT / "apps/desktop/ui/src", ROOT / "apps/desktop/src-tauri/src"]
LOCALES = json.loads((ROOT / "tool/locales.json").read_text())["locales"]
LANGS = {tag: v["folder"] for tag, v in LOCALES.items()}
CALL = re.compile(r'(?<![\w.])(?:t|plural|tr|tr_args|tr_plural)\(\s*"([a-z0-9_]+)"|\.t\(\s*"([a-z0-9_]+)"')


def placeholders(s: str) -> str:
    count = 0

    def place(m: re.Match) -> str:
        nonlocal count
        if m.group(0) == "%%":
            return "%"
        count += 1
        return "{" + (m.group(1) or str(count)) + "}"

    return re.sub(r"%%|%(?:(\d+)\$)?[sd]", place, s)


def text(node: ET.Element) -> str:
    s = "".join(node.itertext()).strip()
    if len(s) >= 2 and s[0] == s[-1] == '"':
        s = s[1:-1]
    s = re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t"}.get(m.group(1), m.group(1)), s)
    return placeholders(s)


def read(path: pathlib.Path) -> dict[str, str]:
    out: dict[str, str] = {}
    if not path.exists():
        return out
    for node in ET.parse(path).getroot():
        name = node.get("name")
        if node.tag == "string" and node.get("translatable") != "false":
            out[name] = text(node)
        elif node.tag == "plurals":
            items = {i.get("quantity"): text(i) for i in node}
            out[name] = items.get("other") or next(iter(items.values()))
            for quantity, value in items.items():
                if quantity != "other":
                    out[f"{name}.{quantity}"] = value
    return out


def used_keys(roots: list[pathlib.Path]) -> set[str]:
    keys: set[str] = set()
    for root in roots:
        for path in sorted(root.rglob("*")):
            if path.suffix in (".ts", ".rs") and path.is_file():
                for m in CALL.finditer(path.read_text()):
                    keys.add(m.group(1) or m.group(2))
    return keys


OPEN = re.compile(r'(?<![\w.])(?<!function )(?<!fn )(?:t|plural|tr|tr_args|tr_plural)\((?!\s*")')


def dynamic_calls(roots: list[pathlib.Path]) -> list[tuple[pathlib.Path, str]]:
    """Calls whose key is not a string literal: the generator cannot see which text they need."""
    found = []
    for root in roots:
        for path in sorted(root.rglob("*")):
            if path.suffix not in (".ts", ".rs") or path.stem == "i18n" or not path.is_file():
                continue
            text = path.read_text()
            for m in OPEN.finditer(text):
                depth, end = 0, m.end() - 1
                for end in range(m.end() - 1, len(text)):
                    depth += {"(": 1, ")": -1}.get(text[end], 0)
                    if depth == 0:
                        break
                found.append((path, text[m.start() : end + 1]))
    return found


def build() -> dict[str, str]:
    """File name -> JSON text."""
    dynamic = dynamic_calls(SOURCES)
    if dynamic:
        where = "; ".join(f"{p.relative_to(ROOT)}: {call}" for p, call in dynamic)
        sys.exit(f"make_desktop_strings: keys must be string literals, found {where}")
    keys = used_keys(SOURCES)
    android = {tag: read(RES / folder / "strings.xml") for tag, folder in LANGS.items()}
    desktop = {tag: read(EXTRA / folder / "strings.xml") for tag, folder in LANGS.items()}
    en = {**android["en"], **desktop["en"]}
    missing = sorted(k for k in keys if k not in en)
    if missing:
        sys.exit(f"make_desktop_strings: not in English strings.xml: {', '.join(missing)}")
    for tag in LANGS:
        lacking = sorted(k for k in desktop["en"] if k in keys and k not in desktop[tag])
        if lacking:
            sys.exit(f"make_desktop_strings: apps/desktop/strings/{LANGS[tag]} lacks {', '.join(lacking)}")
    plurals = {k.split(".")[0] for k in en if "." in k}
    files = {}
    for tag in LANGS:
        lang = {**android[tag], **desktop[tag]}
        out = {}
        for key in sorted(keys):
            out[key] = lang.get(key) or en[key]
            if key in plurals:
                # Only the language's own categories; one it lacks reads as its own `other`.
                for category in LOCALES[tag]["plurals"]:
                    if category != "other":
                        out[f"{key}.{category}"] = lang.get(f"{key}.{category}") or out[key]
        files[f"{tag}.json"] = json.dumps(out, ensure_ascii=False, indent=0, sort_keys=True) + "\n"
    return files


def main() -> None:
    files = build()
    if "--check" in sys.argv:
        stale = [n for n, body in files.items() if not (OUT / n).exists() or (OUT / n).read_text() != body]
        if stale:
            sys.exit(f"make_desktop_strings: stale {', '.join(stale)}; run python3 -I tool/make_desktop_strings.py")
        return
    OUT.mkdir(parents=True, exist_ok=True)
    for name, body in files.items():
        (OUT / name).write_text(body)
    print(f"make_desktop_strings: {len(files)} files, {len(json.loads(files['en.json']))} strings each")


if __name__ == "__main__":
    main()
