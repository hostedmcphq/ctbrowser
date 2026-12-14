#!/usr/bin/env python3
"""The Public Suffix List → rust/assets/psl.txt, one rule per line (docs/09 §8.4).

The core reads the list as data (`ct_core::domain::psl`) instead of the `psl` crate's generated
code: about 45 KB compressed instead of ~790 KB of machine code in libct_core.so.

Usage: tool/make_psl.py [SOURCE]. SOURCE is a list file or URL in the PSL format; default
https://publicsuffix.org/list/public_suffix_list.dat. Comments and blank lines are dropped; a
rule with non-ASCII labels is written twice, as given and in punycode, because hosts reach the
core in punycode. `--check` fails when rust/assets/psl.txt does not match SOURCE.
"""
import pathlib
import sys
import unicodedata
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "rust/assets/psl.txt"
DEFAULT = "https://publicsuffix.org/list/public_suffix_list.dat"
HEADER = ("// Public Suffix List (https://publicsuffix.org), Mozilla Public License 2.0\n"
          "// (https://mozilla.org/MPL/2.0/). Made by tool/make_psl.py; rules only.\n")


def ascii_label(label: str) -> str:
    return label if label.isascii() else "xn--" + label.encode("punycode").decode("ascii")


def rules(text: str) -> list[str]:
    out: list[str] = []
    seen: set[str] = set()
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("//"):
            continue
        rule = unicodedata.normalize("NFC", line.split()[0].lower())
        prefix = rule[0] if rule[0] in "!" else ""
        body = rule[len(prefix):]
        forms = [rule]
        if not body.isascii():
            forms.append(prefix + ".".join(ascii_label(label) for label in body.split(".")))
        for form in forms:
            if form not in seen:
                seen.add(form)
                out.append(form)
    return out


def read(source: str) -> str:
    if source.startswith("https://"):
        with urllib.request.urlopen(source, timeout=30) as resp:
            return resp.read().decode("utf-8")
    return pathlib.Path(source).read_text(encoding="utf-8")


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if a != "--check"]
    new = HEADER + "\n".join(rules(read(args[0] if args else DEFAULT))) + "\n"
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_text(encoding="utf-8") != new:
            sys.exit(f"{OUT.relative_to(ROOT)} is out of date: run tool/make_psl.py")
        print("psl ok")
    else:
        OUT.write_text(new, encoding="utf-8")
        print(f"wrote {OUT.relative_to(ROOT)}: {new.count(chr(10)) - 2} rules")
