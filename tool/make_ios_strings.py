#!/usr/bin/env python3
"""Android strings.xml → apps/ios/CTBrowser/Strings/strings-*.txt, the search widget's few words →
apps/ios/CTBrowserWidget/Localizable.xcstrings, and the permission prompts →
apps/ios/CTBrowser/InfoPlist.xcstrings, in the 13 languages of tool/locales.json.

One source for the app's text on both platforms (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §2).
The app's text is a line per key: the names once in strings-keys.txt, and their text at the same line of each
language's file, empty where it has none. A catalog becomes a table with every name in it for each of the 13
languages, which made the zipped app 155 KB larger (docs/09 §8.4). `L` and `LP` read them (UI/Strings.swift).
Placeholders become Apple's: %1$s → %1$@, %d → %ld. A plural becomes `name` (other) plus
`name.<category>` for each other CLDR category of the language, picked by `LP` in Swift; a key
that English lacks (`tabs_count.few`) gets English's other form. `--check` fails when a catalog is
out of date.
"""
import json
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent
RES = ROOT / "apps/android/app/src/main/res"
OUT = ROOT / "apps/ios/CTBrowser/Strings"
# The search widget's own catalog: only the words it shows (§3.11 of the weeks 25-26 part C spec).
WIDGET_OUT = ROOT / "apps/ios/CTBrowserWidget/Localizable.xcstrings"
WIDGET_KEYS = {"search", "search_or_type_a_web_address", "search_by_voice", "scan_qr_code", "new_incognito_tab",
               "search_widget", "search_widget_description"}
INFO_OUT = ROOT / "apps/ios/CTBrowser/InfoPlist.xcstrings"
EXTRA = ROOT / "apps/ios/strings"  # iOS-only text in the same format; infoplist.xml for the prompts
# Apple language tag → Android values folder, English first.
LANGS = {tag: v["folder"] for tag, v in json.loads((ROOT / "tool/locales.json").read_text())["locales"].items()}


def text(node: ET.Element) -> str:
    s = "".join(node.itertext()).strip()
    if len(s) >= 2 and s[0] == s[-1] == '"':
        s = s[1:-1]
    s = re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t"}.get(m.group(1), m.group(1)), s)
    s = re.sub(r"%(\d+\$)?s", lambda m: f"%{m.group(1) or ''}@", s)
    return re.sub(r"%(\d+\$)?d", lambda m: f"%{m.group(1) or ''}ld", s)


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


def build(langs: dict[str, dict[str, str]], keys: set[str] | None = None) -> str:
    en = langs["en"]
    strings = {}
    for key in sorted(set().union(*langs.values())):
        base = key.rsplit(".", 1)[0] if key not in en else key
        if base not in en or (keys is not None and base not in keys):
            continue
        loc = {}
        for lang, table in langs.items():
            value = table.get(key, en[base] if lang == "en" else None)
            if value is not None:
                loc[lang] = {"stringUnit": {"state": "translated", "value": value}}
        strings[key] = {"extractionState": "manual", "localizations": loc}
    return json.dumps({"sourceLanguage": "en", "strings": strings, "version": "1.0"},
                      ensure_ascii=False, indent=2, sort_keys=True) + "\n"


def lines(langs: dict[str, dict[str, str]]) -> list[tuple[pathlib.Path, str]]:
    en = langs["en"]
    keys = [k for k in sorted(set().union(*langs.values())) if k in en or k.rsplit(".", 1)[0] in en]
    for lang, table in langs.items():
        bad = [k for k in keys if "\\" in table.get(k, "")]
        if bad:
            sys.exit(f"{lang}: {bad[0]} has a backslash, which stands for a new line in strings-{lang}.txt")
    out = [(OUT / "strings-keys.txt", "\n".join(keys) + "\n")]
    for lang, table in langs.items():
        out.append((OUT / f"strings-{lang}.txt", "\n".join(table.get(k, "").replace("\n", "\\n") for k in keys) + "\n"))
    return out


def app_text() -> dict[str, dict[str, str]]:
    langs = {}
    for lang, folder in LANGS.items():
        langs[lang] = read(RES / folder / "strings.xml")
        langs[lang].update(read(EXTRA / folder / "strings.xml"))
    return langs


def check_complete(langs: dict[str, dict[str, str]], what: str) -> None:
    """Every language has every English key of its source file (plural categories aside)."""
    en = {k for k in langs["en"] if "." not in k}
    for lang, table in langs.items():
        missing = sorted(en - table.keys())
        if missing:
            sys.exit(f"{what}: {lang} misses {', '.join(missing[:5])}{' …' if len(missing) > 5 else ''}")


if __name__ == "__main__":
    extra = {lang: read(EXTRA / folder / "strings.xml") for lang, folder in LANGS.items()}
    info = {lang: read(EXTRA / folder / "infoplist.xml") for lang, folder in LANGS.items()}
    check_complete(extra, "apps/ios/strings/*/strings.xml")
    check_complete(info, "apps/ios/strings/*/infoplist.xml")
    langs = app_text()
    outputs = [*lines(langs), (WIDGET_OUT, build(langs, WIDGET_KEYS)), (INFO_OUT, build(info))]
    if "--check" in sys.argv:
        for out, new in outputs:
            if not out.exists() or out.read_text() != new:
                sys.exit(f"{out.relative_to(ROOT)} is out of date: run tool/make_ios_strings.py")
        print("ios strings ok")
    else:
        for out, new in outputs:
            out.parent.mkdir(exist_ok=True)
            out.write_text(new)
            print(f"wrote {out.relative_to(ROOT)}")
