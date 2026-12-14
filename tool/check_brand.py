#!/usr/bin/env python3
"""Fails when the old BI Browser brand is still somewhere in the repo (docs/decisions/2026-12-07-rebrand-ctbrowser.md §8).

    python3 -I tool/check_brand.py   # "brand ok", or path:line: word per leftover and exit 1

Scans every file git tracks, except the history (docs/decisions, docs/superpowers) and binary
files. A line may keep an old word only for a reason listed in ALLOWED.
"""
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OLD = re.compile(r"BI Browser|BIBrowser|BI Dev|billiongroup|bibrowser|bi_core|BiCore|BiApp|BiError|\bledger\b|onLedger|ledgerPill", re.I)
SKIP_DIRS = ("docs/decisions/", "docs/superpowers/")
SKIP_FILES = {"rust/Cargo.lock", "tool/check_brand.py"}
# Old words a line may keep, and why.
ALLOWED = [
    "support@billiongroup.net",  # the support address stays (owner, 7 December 2026)
    "bibrowser-test",  # the Android emulator's AVD name, not shown to anyone
    '"bibrowser://new-tab"',  # BrandTests: the old scheme no longer opens the app
]


def leftovers():
    files = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.splitlines()
    for rel in files:
        if rel.startswith(SKIP_DIRS) or rel in SKIP_FILES:
            continue
        try:
            text = (ROOT / rel).read_text(encoding="utf-8")
        except (UnicodeDecodeError, FileNotFoundError, IsADirectoryError):
            continue
        for n, line in enumerate(text.splitlines(), 1):
            rest = line
            for ok in ALLOWED:
                rest = rest.replace(ok, "")
            for m in OLD.finditer(rest):
                yield f"{rel}:{n}: {m.group(0)}"


def main() -> int:
    found = list(leftovers())
    if not found:
        print("brand ok")
        return 0
    print("\n".join(found))
    print(f"{len(found)} leftovers of the old brand", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
