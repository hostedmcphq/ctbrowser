#!/usr/bin/env python3
"""Checks the store listing texts: Google Play in docs/marketing/play/<locale>/ (docs/marketing/play-listing.md)
and the App Store in docs/marketing/app-store/<locale>/ (docs/marketing/app-store-listing.md).

    python3 -I tool/check_listing.py

The folders follow the fastlane `supply` metadata layout (title.txt, short_description.txt,
full_description.txt). Checked per locale: Play's length limits, the "<phrase>: CTBrowser" title,
the same 17 bullets as the English source, the support address, no em dash, and no words that
Play's metadata policy or docs/marketing/play-listing.md §1 rule out. The App Store folders follow
the fastlane `deliver` layout (name.txt, subtitle.txt, keywords.txt, promotional_text.txt,
description.txt): Apple's limits, the same name rule, keywords without spaces, repeats of the name
or subtitle or other apps' names, the same bullets as the English source, and no Android words.
The Mac listing adds description_mac.txt and promotional_text_mac.txt per locale: the same limits
and rules, and no iPhone words (iPhone, iPad, Face ID, iOS).
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PLAY = ROOT / "docs" / "marketing" / "play"
LOCALES = ["en-US", "id", "es-419", "pt-BR", "de-DE", "fr-FR", "ru-RU", "tr-TR", "ja-JP", "ko-KR", "hi-IN", "vi", "ar"]
LIMITS = {"title.txt": 30, "short_description.txt": 80, "full_description.txt": 4000}
SOURCE = "en-US"
SUPPORT = "support@billiongroup.net"
# Other browsers and ad blockers by name, rankings and price claims (play-listing.md §1).
FORBIDDEN = re.compile(r"(?<!\w)(brave|chrome|opera|firefox|adblock|adblock plus|ublock origin|top[- ]rated|#1|number one|nomor 1"
                       r"|best|terbaik|beste[rns]?|mejor(es)?|melhor(es)?|meilleure?s?|лучш\w*|en iyi|最高|最強|최고|सबसे अच्छा|tốt nhất|أفضل)(?!\w)", re.I)
ASC = ROOT / "docs" / "marketing" / "app-store"
ASC_LOCALES = ["en-US", "en-GB", "id", "es-MX", "pt-BR", "de-DE", "fr-FR", "ru", "tr", "ja", "ko", "hi", "vi", "ar-SA"]
ASC_LIMITS = {"name.txt": 30, "subtitle.txt": 30, "keywords.txt": 100, "promotional_text.txt": 170, "description.txt": 4000}
# Facts of the Android app that are not true on iOS (docs/marketing/app-store-listing.md §1).
NOT_IOS = re.compile(r"Android|Google Play|fbclid|WebView", re.I)
# Apple's keywords: no other apps or brands (App Review Guidelines 2.3.7).
ASC_KEYWORD_BRANDS = re.compile(r"(?<!\w)(safari|google|bing|duckduckgo|edge|samsung|apple|iphone|ios)(?!\w)", re.I)
# The Mac listing (description_mac.txt, promotional_text_mac.txt): no phone words.
NOT_MAC = re.compile(r"(?<!\w)(iPhone|iPad|Face ID|iOS)(?!\w)")
TITLE_ONLY = re.compile(r"(?<!\w)(free|gratis|kostenlos|gratuit|бесплатн\w*|ücretsiz|無料|무료|मुफ़्त|miễn phí|مجاني)(?!\w)", re.I)


def bullets(text: str) -> int:
    return sum(line.startswith("• ") for line in text.splitlines())


def main() -> int:
    problems = []
    found = sorted(p.name for p in PLAY.iterdir() if p.is_dir())
    for extra in sorted(set(found) - set(LOCALES)):
        problems.append(f"{extra}: not one of the listing locales")
    want = bullets((PLAY / SOURCE / "full_description.txt").read_text(encoding="utf-8"))
    for loc in LOCALES:
        folder = PLAY / loc
        if not folder.is_dir():
            problems.append(f"{loc}: missing")
            continue
        texts = {}
        for name, limit in LIMITS.items():
            path = folder / name
            if not path.exists():
                problems.append(f"{loc}/{name}: missing")
                continue
            text = path.read_text(encoding="utf-8")
            texts[name] = text
            if text != text.strip():
                problems.append(f"{loc}/{name}: leading or trailing whitespace (Play counts it)")
            if len(text) > limit:
                problems.append(f"{loc}/{name}: {len(text)} characters, limit {limit}")
            if "—" in text:
                problems.append(f"{loc}/{name}: em dash")
            if m := FORBIDDEN.search(text):
                problems.append(f"{loc}/{name}: '{m.group(0)}' is not allowed")
        title = texts.get("title.txt", "")
        if title and not title.endswith(": CTBrowser"):
            problems.append(f"{loc}/title.txt: not '<search phrase>: CTBrowser'")
        if "\n" in title or "\n" in texts.get("short_description.txt", ""):
            problems.append(f"{loc}: title and short description are one line")
        if m := TITLE_ONLY.search(title):
            problems.append(f"{loc}/title.txt: '{m.group(0)}' is not allowed in a title")
        # "What's new" of the current release (tool/play.py notes): the same words rules, 500 characters.
        notes = folder / "release_notes.txt"
        if notes.exists():
            text = notes.read_text(encoding="utf-8").strip()
            if len(text) > 500:
                problems.append(f"{loc}/release_notes.txt: {len(text)} characters, limit 500")
            if "—" in text:
                problems.append(f"{loc}/release_notes.txt: em dash")
            if m := FORBIDDEN.search(text):
                problems.append(f"{loc}/release_notes.txt: '{m.group(0)}' is not allowed")
        full = texts.get("full_description.txt", "")
        if full:
            if bullets(full) != want:
                problems.append(f"{loc}/full_description.txt: {bullets(full)} bullets, {SOURCE} has {want}")
            if "CTBrowser" not in full or SUPPORT not in full:
                problems.append(f"{loc}/full_description.txt: needs 'CTBrowser' and {SUPPORT}")
    problems += app_store()
    for p in problems:
        print(p, file=sys.stderr)
    if problems:
        return 1
    print(f"listing ok: {len(LOCALES)} Play and {len(ASC_LOCALES)} App Store locales")
    return 0


def words(text: str) -> set[str]:
    return {w for w in re.split(r"[\s:,&·]+", text.lower()) if w}


def app_store() -> list[str]:
    problems = []
    found = sorted(p.name for p in ASC.iterdir() if p.is_dir())
    for extra in sorted(set(found) - set(ASC_LOCALES)):
        problems.append(f"app-store/{extra}: not one of the listing locales")
    want = bullets((ASC / "en-US" / "description.txt").read_text(encoding="utf-8"))
    for loc in ASC_LOCALES:
        folder = ASC / loc
        if not folder.is_dir():
            problems.append(f"app-store/{loc}: missing")
            continue
        texts = {}
        for name, limit in ASC_LIMITS.items():
            path = folder / name
            if not path.exists():
                problems.append(f"app-store/{loc}/{name}: missing")
                continue
            text = path.read_text(encoding="utf-8")
            texts[name] = text.strip() if name == "description.txt" else text
            if name != "description.txt" and (text != text.strip() or "\n" in text):
                problems.append(f"app-store/{loc}/{name}: one line, no outer whitespace")
            if len(texts[name]) > limit:
                problems.append(f"app-store/{loc}/{name}: {len(texts[name])} characters, limit {limit}")
            if "—" in text:
                problems.append(f"app-store/{loc}/{name}: em dash")
            if m := FORBIDDEN.search(text):
                problems.append(f"app-store/{loc}/{name}: '{m.group(0)}' is not allowed")
            if m := NOT_IOS.search(text):
                problems.append(f"app-store/{loc}/{name}: '{m.group(0)}' is Android, not iOS")
        name, subtitle, keywords = texts.get("name.txt", ""), texts.get("subtitle.txt", ""), texts.get("keywords.txt", "")
        if name and not name.endswith(": CTBrowser"):
            problems.append(f"app-store/{loc}/name.txt: not '<search phrase>: CTBrowser'")
        for field, text in (("name", name), ("subtitle", subtitle)):
            if m := TITLE_ONLY.search(text):
                problems.append(f"app-store/{loc}/{field}: '{m.group(0)}' is not allowed")
        if keywords:
            items = keywords.split(",")
            if any(i != i.strip() or not i for i in items):
                problems.append(f"app-store/{loc}/keywords.txt: spaces around commas or an empty keyword")
            if m := ASC_KEYWORD_BRANDS.search(keywords):
                problems.append(f"app-store/{loc}/keywords.txt: '{m.group(0)}' names another app or brand")
            repeated = sorted({i.lower() for i in items} & words(name + " " + subtitle))
            if repeated:
                problems.append(f"app-store/{loc}/keywords.txt: {', '.join(repeated)} already in the name or subtitle")
            if len(items) != len({i.lower() for i in items}):
                problems.append(f"app-store/{loc}/keywords.txt: a keyword twice")
        desc = texts.get("description.txt", "")
        if desc:
            if bullets(desc) != want:
                problems.append(f"app-store/{loc}/description.txt: {bullets(desc)} bullets, en-US has {want}")
            if "CTBrowser" not in desc or SUPPORT not in desc:
                problems.append(f"app-store/{loc}/description.txt: needs 'CTBrowser' and {SUPPORT}")
        for url in ("privacy_url.txt", "support_url.txt"):
            if not (folder / url).read_text(encoding="utf-8").startswith("https://ctbrowser.com") if (folder / url).exists() else True:
                problems.append(f"app-store/{loc}/{url}: missing or not on ctbrowser.com")
    return problems + mac_texts(ASC, ASC_LOCALES)


def mac_texts(root: pathlib.Path, locales: list[str]) -> list[str]:
    """The Mac App Store texts: name, subtitle, keywords and URLs are the iOS files (one app record),
    the description and promotional text have their own Mac files."""
    problems = []
    source = root / "en-US" / "description_mac.txt"
    want = bullets(source.read_text(encoding="utf-8")) if source.exists() else None
    for loc in locales:
        for name, limit in (("description_mac.txt", 4000), ("promotional_text_mac.txt", 170)):
            path = root / loc / name
            if not path.exists():
                problems.append(f"app-store/{loc}/{name}: missing")
                continue
            raw = path.read_text(encoding="utf-8")
            text = raw.strip()
            if name == "promotional_text_mac.txt" and (raw != text or "\n" in text):
                problems.append(f"app-store/{loc}/{name}: one line, no outer whitespace")
            if len(text) > limit:
                problems.append(f"app-store/{loc}/{name}: {len(text)} characters, limit {limit}")
            if "—" in text:
                problems.append(f"app-store/{loc}/{name}: em dash")
            for rule, why in ((FORBIDDEN, "is not allowed"), (NOT_IOS, "is Android"), (NOT_MAC, "is iPhone, not Mac")):
                if m := rule.search(text):
                    problems.append(f"app-store/{loc}/{name}: '{m.group(0)}' {why}")
            if name == "description_mac.txt":
                if want is not None and bullets(text) != want:
                    problems.append(f"app-store/{loc}/{name}: {bullets(text)} bullets, en-US has {want}")
                if "CTBrowser" not in text or SUPPORT not in text:
                    problems.append(f"app-store/{loc}/{name}: needs 'CTBrowser' and {SUPPORT}")
    return problems


if __name__ == "__main__":
    sys.exit(main())
