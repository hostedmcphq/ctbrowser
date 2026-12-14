#!/usr/bin/env python3
"""Every values-*/strings.xml has the keys and placeholders of values/strings.xml, and each
plural the categories of its language (docs/06 §11). The languages come from tool/locales.json;
locales_config.xml, localeFilters and Language.SUPPORTED must list the same ones."""
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RES = ROOT / "apps/android/app/src/main/res"
LOCALES = json.loads((ROOT / "tool/locales.json").read_text())["locales"]
PLACEHOLDER = re.compile(r"%(?:\d+\$)?[sd]")


def entries(path):
    root = ET.parse(path).getroot()
    out = {}
    for e in root:
        if e.tag == "string":
            out[e.get("name")] = "".join(e.itertext())
        elif e.tag == "plurals":
            out["plurals:" + e.get("name")] = " ".join("".join(i.itertext()) for i in e)
    return out


def plurals(path):
    """name -> its quantities."""
    return {e.get("name"): {i.get("quantity") for i in e} for e in ET.parse(path).getroot() if e.tag == "plurals"}


def configs(errors):
    """locales_config.xml, localeFilters and Language.SUPPORTED name the languages of locales.json."""
    tags = set(LOCALES)
    folders = {v["folder"] for v in LOCALES.values()}
    found = {p.parent.name for p in RES.glob("values*/strings.xml")}
    if found != folders:
        errors.append(f"string folders {sorted(found)} != locales.json {sorted(folders)}")
    config = ET.parse(RES / "xml/locales_config.xml").getroot()
    named = {e.get("{http://schemas.android.com/apk/res/android}name") for e in config}
    if named != tags:
        errors.append(f"locales_config.xml {sorted(named)} != {sorted(tags)}")
    gradle = (ROOT / "apps/android/app/build.gradle.kts").read_text()
    m = re.search(r"localeFilters \+= listOf\(([^)]*)\)", gradle)
    filters = set(re.findall(r'"([^"]+)"', m.group(1))) if m else set()
    want = {f.removeprefix("values-") if f != "values" else "en" for f in folders}
    if filters != want:
        errors.append(f"localeFilters {sorted(filters)} != {sorted(want)}")
    kotlin = (ROOT / "apps/android/app/src/main/kotlin/com/ctbrowser/settings/Language.kt").read_text()
    supported = set(re.findall(r'"([A-Za-z0-9-]+)" to "', kotlin))
    if supported != tags:
        errors.append(f"Language.SUPPORTED {sorted(supported)} != {sorted(tags)}")


def main():
    source = entries(RES / "values/strings.xml")
    errors = []
    configs(errors)
    categories = {v["folder"]: set(v["plurals"]) for v in LOCALES.values()}
    for path in [RES / "values/strings.xml"] + sorted(RES.glob("values-*/strings.xml")):
        for name, have in plurals(path).items():
            want = categories.get(path.parent.name)
            if want is not None and have != want:
                errors.append(f"{path.parent.name}: plural {name} has {sorted(have)}, the language uses {sorted(want)}")
    for path in sorted(RES.glob("values-*/strings.xml")):
        locale = entries(path)
        for k in source.keys() - locale.keys():
            errors.append(f"{path.parent.name}: missing {k}")
        for k in locale.keys() - source.keys():
            errors.append(f"{path.parent.name}: extra {k}")
        for k in source.keys() & locale.keys():
            want = set(PLACEHOLDER.findall(source[k]))
            got = set(PLACEHOLDER.findall(locale[k]))
            # A plural may say "1" in words for one; every placeholder of the locale must exist in English.
            if (got - want) or (not k.startswith("plurals:") and want != got):
                errors.append(f"{path.parent.name}: {k} placeholders {sorted(got)} != {sorted(want)}")
    for e in errors:
        print(e)
    if errors:
        sys.exit(1)
    print(f"l10n ok: {len(source)} keys, {len(LOCALES)} languages")


main()
