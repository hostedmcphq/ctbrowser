#!/usr/bin/env python3
"""Builds rust/assets/catalog.json, the filter list catalog of docs/09 §3.2, from uBlock Origin's
assets.json (GPLv3). Run before every release so URLs and regional lists follow uBO.

    curl -sSL -o /tmp/assets.json https://raw.githubusercontent.com/gorhill/uBlock/master/assets/assets.json
    python3 -I tool/make_catalog.py /tmp/assets.json > rust/assets/catalog.json

The general lists and their presets are chosen here (ADR-15); every uBO "regions" list is added
with its language codes so FilterService can enable it from the system locale.
"""
import json
import sys

UBO = "https://ublockorigin.github.io/uAssets"
ADG = "https://filters.adtidy.org/extension/ublock/filters"
BOTH = ["standar", "maksimal"]
MAX = ["maksimal"]

# id, title, group, presets, uBO asset key (URL source) or explicit URL, licence
GENERAL = [
    ("ublock-filters", "uBlock filters", "ads", BOTH, "ublock-filters", "GPLv3"),
    ("ublock-badware", "uBlock badware risks", "ads", BOTH, "ublock-badware", "GPLv3"),
    ("ublock-privacy", "uBlock privacy", "privacy", BOTH, "ublock-privacy", "GPLv3"),
    ("ublock-unbreak", "uBlock unbreak", "fixes", BOTH, "ublock-unbreak", "GPLv3"),
    ("ublock-quick-fixes", "uBlock quick fixes", "fixes", BOTH, "ublock-quick-fixes", "GPLv3"),
    ("easylist", "EasyList", "ads", BOTH, "easylist", "GPLv3 / CC BY-SA 3.0"),
    ("easyprivacy", "EasyPrivacy", "privacy", BOTH, "easyprivacy", "GPLv3 / CC BY-SA 3.0"),
    ("adguard-mobile", "AdGuard Mobile Ads", "ads", BOTH, "adguard-mobile", "GPLv3"),
    ("plowe", "Peter Lowe's list", "ads", BOTH,
     "https://pgl.yoyo.org/adservers/serverlist.php?hostformat=adblockplus&showintro=1&mimetype=plaintext",
     "Site terms (unverified)"),
    ("easylist-cookies", "EasyList Cookie", "annoyances_light", BOTH, "fanboy-cookiemonster", "GPLv3 / CC BY-SA 3.0"),
    ("ublock-cookies", "uBlock cookie notices", "annoyances_light", BOTH, "ublock-cookies-adguard", "GPLv3"),
    ("adguard-app-banners", "AdGuard mobile app banners", "annoyances_light", BOTH, "adguard-mobile-app-banners", "GPLv3"),
    ("adguard-generic", "AdGuard Base", "ads", MAX, "adguard-generic", "GPLv3"),
    ("adguard-social", "AdGuard Social Media", "annoyances", MAX, "adguard-social", "GPLv3"),
    ("adguard-popups", "AdGuard Popup Overlays", "annoyances", MAX, "adguard-popup-overlays", "GPLv3"),
    ("adguard-other", "AdGuard Other Annoyances", "annoyances", MAX, "adguard-other-annoyances", "GPLv3"),
    ("adguard-widgets", "AdGuard Widgets", "annoyances", MAX, "adguard-widgets", "GPLv3"),
    ("easylist-annoyances", "EasyList Annoyances", "annoyances", MAX, "easylist-annoyances", "GPLv3 / CC BY-SA 3.0"),
    ("easylist-social", "EasyList Social", "annoyances", MAX, "fanboy-social", "GPLv3 / CC BY-SA 3.0"),
    ("easylist-newsletters", "EasyList Newsletters", "annoyances", MAX, "easylist-newsletters", "GPLv3 / CC BY-SA 3.0"),
    ("easylist-notifications", "EasyList Notifications", "annoyances", MAX, "easylist-notifications", "GPLv3 / CC BY-SA 3.0"),
    ("easylist-chat", "EasyList Chat", "annoyances", MAX, "easylist-chat", "GPLv3 / CC BY-SA 3.0"),
    ("ublock-annoyances", "uBlock annoyances", "annoyances", MAX, "ublock-annoyances", "GPLv3"),
    ("ublock-removeparam", "uBlock URL tracking params", "privacy", MAX, "adguard-spyware-url", "GPLv3"),
    ("urlhaus", "Online Malicious URL Blocklist", "security", [], "urlhaus-1", "CC0 / MIT"),
    ("phishing", "Phishing URL Blocklist", "security", [], "curben-phishing", "CC0 / MIT"),
]


def https_url(asset: dict) -> str:
    urls = asset.get("contentURL")
    urls = urls if isinstance(urls, list) else [urls]
    return next(u for u in urls if u and u.startswith("https://"))


def main() -> None:
    assets = json.load(open(sys.argv[1]))
    out = []
    for id_, title, group, presets, src, licence in GENERAL:
        url = src if src.startswith("https://") else https_url(assets[src])
        out.append({"id": id_, "title": title, "group": group, "presets": presets,
                    "url": url, "lang": None, "license": licence})
    for key, asset in assets.items():
        if asset.get("content") != "filters" or asset.get("group") != "regions":
            continue
        out.append({"id": key, "title": asset.get("title", key), "group": "regional",
                    "presets": [], "url": https_url(asset), "lang": asset.get("lang") or None,
                    "license": "see list header"})
    for e in out:
        assert e["url"].startswith("https://"), e
    json.dump(out, sys.stdout, indent=1, ensure_ascii=False)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
