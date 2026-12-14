#!/usr/bin/env python3
"""Builds the Fase 0 request corpus from saved homepages: one "url<TAB>source_url" line per
src/href/srcset URL found in the HTML (docs/08 §4, minggu 1).

    python3 -I tool/bench/extract_urls.py tool/.cache/pages > tool/.cache/corpus.tsv

Static HTML only: requests added later by scripts are missing, so the block rate here is a
lower bound, while matching speed per request is representative.
"""
import html
import pathlib
import re
import sys

ATTR = re.compile(r"""(?:src|href|data-src)\s*=\s*["']([^"']+)["']|url\(\s*["']?([^"')]+)""", re.I)
SRCSET = re.compile(r"""srcset\s*=\s*["']([^"']+)["']""", re.I)


def urls(text: str, origin: str):
    for m in ATTR.finditer(text):
        yield m.group(1) or m.group(2)
    for m in SRCSET.finditer(text):
        for part in m.group(1).split(","):
            yield part.strip().split(" ")[0]


def main() -> None:
    seen = set()
    for page in sorted(pathlib.Path(sys.argv[1]).glob("*.html")):
        source = f"https://www.{page.stem}/"
        for raw in urls(page.read_text(errors="replace"), source):
            u = html.unescape(raw.strip())
            if u.startswith("//"):
                u = "https:" + u
            elif u.startswith("/"):
                u = source.rstrip("/") + u
            if not u.startswith(("http://", "https://")) or (u, source) in seen:
                continue
            seen.add((u, source))
            print(f"{u}\t{source}")


if __name__ == "__main__":
    main()
