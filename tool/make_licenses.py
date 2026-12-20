#!/usr/bin/env python3
"""Settings → About data (docs/06 §18.1, docs/07 §11): every third-party part in the APK with its
licence texts, and the filter lists with theirs.

    python3 -I tool/make_licenses.py          # writes apps/android/app/src/main/assets/licenses.json
    python3 -I tool/make_licenses.py --check  # fails when the file is out of date
    python3 -I tool/make_licenses.py --ios [--check]  # apps/ios/CTBrowser/licenses.json
    python3 -I tool/make_licenses.py --desktop [--check]  # apps/desktop/ui/licences.js

Desktop carries the app crate (apps/desktop/src-tauri: Tauri and the core) for macOS, Windows and
Linux in one list (the union of the three targets), the uBlock resources, the Atkinson font and the
Material Symbols drawn from Android's icons; the web engines are the systems' own.

iOS carries the Rust core built for aarch64-apple-ios (system SQLite, ADR-03), the uBlock
resources inside it and the Atkinson font; its icons are the system's SF Symbols.

Rust crates come from `cargo metadata` for the Android target: normal dependencies of ct_core,
not proc-macros or build scripts (they do not end up in libct_core.so). Licence files are read
from each crate's source; a crate that ships none gets the standard text of its licence.
Android libraries come from Gradle's prodRelease runtime classpath; an unknown group stops the
script so a new dependency's licence is looked at by a person.

A component names its `texts`, a text its `paragraphs`, each by its place in that list: the licences
share most of their paragraphs, and each is stored once (docs/09 §8.4).
"""
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ANDROID = ROOT / "apps" / "android"
LICENSES = ANDROID / "licenses"
OUT = ANDROID / "app" / "src" / "main" / "assets" / "licenses.json"
OUT_IOS = ROOT / "apps" / "ios" / "CTBrowser" / "licenses.json"
# A module, not JSON: the chrome's CSP lets it import its own scripts but not fetch.
OUT_DESKTOP = ROOT / "apps" / "desktop" / "ui" / "licences.js"
DESKTOP_TARGETS = ("aarch64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu")
LICENSE_FILES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE")

# Maven groups in the APK and their licence: Apache 2.0, except Google Play's rating dialog
# (docs/06 §18) and the Play services parts it brings, under Google's own terms (MAVEN_TEXT).
MAVEN = {
    "androidx.": ("Apache-2.0", "https://developer.android.com/jetpack/androidx"),
    "org.jetbrains.kotlin": ("Apache-2.0", "https://kotlinlang.org"),
    "org.jetbrains.kotlinx": ("Apache-2.0", "https://github.com/Kotlin/kotlinx.coroutines"),
    "org.jetbrains:annotations": ("Apache-2.0", "https://github.com/JetBrains/java-annotations"),
    "com.google.guava": ("Apache-2.0", "https://github.com/google/guava"),
    "org.jspecify": ("Apache-2.0", "https://jspecify.dev"),
    "com.google.android.gms:": ("Android SDK License", "https://developer.android.com/studio/terms.html"),
    "com.google.android.play:": ("Play Core SDK Terms of Service", "https://developer.android.com/guide/playcore/license"),
}
# The text shown for a licence that is not Apache 2.0, from apps/android/licenses.
MAVEN_TEXT = {
    "Android SDK License": "Android-SDK-License.txt",
    "Play Core SDK Terms of Service": "Play-Core-SDK-Terms.txt",
}


def read(path: pathlib.Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip() + "\n"


class Texts:
    def __init__(self):
        self.by_id: dict[str, str] = {}

    def add(self, text: str) -> str:
        key = hashlib.sha256(text.encode()).hexdigest()[:12]
        self.by_id[key] = text
        return key


def paragraphs(text: str) -> list[str]:
    """A licence file wraps at 80 columns; in the app it reads better without. Rules of `=` or `-` under
    headings go."""
    out = []
    for part in re.split(r"\n[ \t]*\n", text.strip()):
        lines = [" ".join(line.split()) for line in part.split("\n")]
        lines = [line for line in lines if line.strip("=-")]
        if lines:
            out.append(" ".join(lines))
    return out


def rust(texts: Texts, target: str = "aarch64-linux-android", bundled_sqlite: bool = True,
         crate: pathlib.Path = ROOT / "rust", targets: tuple[str, ...] = ()) -> list[dict]:
    packages, nodes, roots = {}, {}, set()
    for t in targets or (target,):
        meta = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--filter-platform", t, "--locked"],
            cwd=crate, stderr=subprocess.DEVNULL))
        packages.update({p["id"]: p for p in meta["packages"]})
        for n in meta["resolve"]["nodes"]:
            nodes.setdefault(n["id"], {"deps": []})["deps"].extend(n["deps"])
        roots.add(meta["resolve"]["root"])
    root = next(iter(roots))

    def proc_macro(p):
        return any("proc-macro" in t["kind"] for t in p["targets"])

    seen, stack = set(), [root]
    while stack:
        i = stack.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            dep = packages[d["pkg"]]
            if any(k["kind"] is None for k in d["dep_kinds"]) and not proc_macro(dep):
                stack.append(d["pkg"])
    seen.discard(root)
    # The app's own crates are not third-party parts.
    seen = {i for i in seen if packages[i]["name"] not in ("ct_core", "ctbrowser")}

    standard = {"Apache-2.0": read(LICENSES / "Apache-2.0.txt")}
    # The MPL-2.0 text as the adblock crate ships it (it is in every tree).
    adblock = next((packages[i] for i in seen if packages[i]["name"] == "adblock"), None)
    if adblock:
        standard["MPL-2.0"] = read(pathlib.Path(adblock["manifest_path"]).parent / "LICENSE")
    out = []
    for i in seen:
        p = packages[i]
        folder = pathlib.Path(p["manifest_path"]).parent
        files = sorted(f for f in os.listdir(folder) if f.upper().startswith(LICENSE_FILES) and (folder / f).is_file())
        ids = [texts.add(read(folder / f)) for f in files]
        if not ids:
            # No file in the crate: the standard text of each licence it names.
            for name in re.findall(r"[A-Za-z0-9.\-]+", p["license"] or ""):
                if name in ("OR", "AND", "WITH"):
                    continue
                if name in HOLDER_TEMPLATES:
                    authors = ", ".join(a.split(" <")[0] for a in p.get("authors") or []) or f"the {p['name']} authors"
                    ids.append(texts.add(HOLDER_TEMPLATES[name].format(holder=authors)))
                elif name in standard:
                    ids.append(texts.add(standard[name]))
                else:
                    sys.exit(f"{p['name']}: no licence file and no standard text for {name}")
        out.append({
            "name": p["name"], "version": p["version"], "license": (p["license"] or "").replace("/", " OR "),
            "url": p.get("repository") or p.get("homepage") or f"https://crates.io/crates/{p['name']}",
            "texts": ids,
        })
    # SQLite is compiled in from libsqlite3-sys' bundled source (not on Apple systems).
    sqlite = next((packages[i] for i in seen if packages[i]["name"] == "libsqlite3-sys"), None)
    if sqlite is None:
        return sorted(out, key=lambda c: (c["name"].lower(), c["version"]))
    header = pathlib.Path(sqlite["manifest_path"]).parent / "sqlite3" / "sqlite3.h"
    version = re.search(r'#define SQLITE_VERSION\s+"([^"]+)"', header.read_text()).group(1)
    if bundled_sqlite:
        out.append({"name": "SQLite", "version": version, "license": "Public domain", "url": "https://sqlite.org/copyright.html",
                    "texts": [texts.add("The author disclaims copyright to this source code. In place of a legal notice, here is a blessing:\n\n"
                                        "May you do good and not evil.\nMay you find forgiveness for yourself and forgive others.\n"
                                        "May you share freely, never taking more than you give.\n")]})
    # The public suffix list in rust/assets/psl.txt (tool/make_psl.py) decides what a "site" is,
    # for third-party rules and per-site settings.
    mpl = read(pathlib.Path(next(packages[i] for i in seen if packages[i]["name"] == "adblock")["manifest_path"]).parent / "LICENSE")
    out.append({"name": "Public Suffix List", "version": "", "license": "MPL-2.0", "url": "https://publicsuffix.org",
                "texts": [texts.add(mpl)]})
    return sorted(out, key=lambda c: (c["name"].lower(), c["version"]))


def android(texts: Texts) -> list[dict]:
    lines = subprocess.check_output(
        ["./gradlew", "-q", ":app:dependencies", "--configuration", "prodReleaseRuntimeClasspath"],
        cwd=ANDROID, text=True, stderr=subprocess.DEVNULL).splitlines()
    resolved: dict[str, str] = {}
    for line in lines:
        m = re.search(r"([\w.\-]+:[\w.\-]+):([\w.\-]+)(?: -> ([\w.\-]+))?", line)
        if m and not line.strip().startswith("("):
            resolved[m.group(1)] = m.group(3) or m.group(2)
        elif m:
            resolved.setdefault(m.group(1), m.group(3) or m.group(2))
    apache = texts.add(read(LICENSES / "Apache-2.0.txt"))
    out = []
    for artifact, version in sorted(resolved.items()):
        if artifact.endswith("-bom"):
            continue  # a version list, no code
        match = next(((lic, url) for prefix, (lic, url) in MAVEN.items() if artifact.startswith(prefix)), None)
        if match is None:
            sys.exit(f"{artifact}: unknown licence; add its group to MAVEN after checking it")
        text = texts.add(read(LICENSES / MAVEN_TEXT[match[0]])) if match[0] in MAVEN_TEXT else apache
        out.append({"name": artifact, "version": version, "license": match[0], "url": match[1], "texts": [text]})
    return out


def bundled(texts: Texts, ios: bool = False) -> tuple[list[dict], list[dict]]:
    readability = ANDROID / "app" / "src" / "main" / "assets" / "js" / "readability" / "LICENSE.md"
    web = [
        {"name": "uBlock Origin scriptlets and redirect resources", "version": "1.75.2", "license": "GPL-3.0",
         "url": "https://github.com/gorhill/uBlock", "texts": [texts.add(read(LICENSES / "GPL-3.0.txt"))]},
    ]
    # Simplified view on both platforms, from the same files (docs/09 §11.4).
    web.append({"name": "Mozilla Readability", "version": "0.6.0", "license": "Apache-2.0",
                "url": "https://github.com/mozilla/readability", "texts": [texts.add(read(readability))]})
    design = [
        {"name": "Atkinson Hyperlegible Next", "version": "", "license": "OFL-1.1",
         "url": "https://www.brailleinstitute.org/freefont/", "texts": [texts.add(read(LICENSES / "OFL-AtkinsonHyperlegibleNext.txt"))]},
    ]
    # Its file comes from a repository of DuckDuckGo's; the other engines' marks are plain shapes (NOTICE).
    design.append({"name": "DuckDuckGo logo", "version": "", "license": "Apache-2.0",
                   "url": "https://github.com/duckduckgo/duckduckgo-privacy-extension", "texts": [texts.add(read(LICENSES / "Apache-2.0.txt"))]})
    if not ios:
        design.append({"name": "Material Symbols", "version": "", "license": "Apache-2.0",
                       "url": "https://github.com/google/material-design-icons", "texts": [texts.add(read(LICENSES / "Apache-2.0.txt"))]})
    return web, design


def lists() -> list[dict]:
    catalog = json.loads((ROOT / "rust" / "assets" / "catalog.json").read_text())
    return [{"title": e["title"], "url": e["url"], "license": e.get("license") or "see list header"} for e in catalog]


MIT = """MIT License

Copyright (c) {holder}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"""


ZLIB = """zlib License

Copyright (c) {holder}

This software is provided 'as-is', without any express or implied
warranty. In no event will the authors be held liable for any damages
arising from the use of this software.

Permission is granted to anyone to use this software for any purpose,
including commercial applications, and to alter it and redistribute it
freely, subject to the following restrictions:

1. The origin of this software must not be misrepresented; you must not
   claim that you wrote the original software. If you use this software
   in a product, an acknowledgment in the product documentation would be
   appreciated but is not required.
2. Altered source versions must be plainly marked as such, and must not be
   misrepresented as being the original software.
3. This notice may not be removed or altered from any source distribution.
"""


BSD3 = """BSD 3-Clause License

Copyright (c) {holder}

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
"""

ISC = """ISC License

Copyright (c) {holder}

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
"""

HOLDER_TEMPLATES = {"MIT": MIT, "Zlib": ZLIB, "BSD-3-Clause": BSD3, "ISC": ISC}


def main():
    ios = "--ios" in sys.argv
    desktop = "--desktop" in sys.argv
    out = OUT_IOS if ios else OUT_DESKTOP if desktop else OUT
    texts = Texts()
    web, design = bundled(texts, ios=ios)
    platform = [] if ios or desktop else [{"id": "android", "components": android(texts)}]
    if desktop:
        core = rust(texts, crate=ROOT / "apps" / "desktop" / "src-tauri", targets=DESKTOP_TARGETS)
    else:
        core = rust(texts, "aarch64-apple-ios", bundled_sqlite=False) if ios else rust(texts)
    groups = platform + [
        {"id": "rust", "components": core},
        {"id": "web", "components": web},
        {"id": "design", "components": design},
    ]
    order = sorted(texts.by_id)
    for group in groups:
        for component in group["components"]:
            component["texts"] = [order.index(key) for key in component["texts"]]
    parts: dict[str, int] = {}
    data = {
        "groups": groups,
        "lists": lists(),
        "texts": [[parts.setdefault(part, len(parts)) for part in paragraphs(texts.by_id[key])] for key in order],
        "paragraphs": list(parts),
    }
    body = json.dumps(data, ensure_ascii=False, separators=(",", ":"), sort_keys=False) + "\n"
    if desktop:
        body = "// tool/make_licenses.py --desktop\nexport default " + body
    if "--check" in sys.argv:
        if not out.exists() or out.read_text(encoding="utf-8") != body:
            flag = " --ios" if ios else " --desktop" if desktop else ""
            sys.exit(f"{out.name} is out of date: run python3 -I tool/make_licenses.py{flag}")
        print("licences in sync")
        return
    out.write_text(body, encoding="utf-8")
    count = sum(len(g["components"]) for g in data["groups"])
    print(f"{out.relative_to(ROOT)}: {count} components, {len(data['lists'])} lists, {len(texts.by_id)} texts, {len(body) // 1024} KB")


if __name__ == "__main__":
    main()
