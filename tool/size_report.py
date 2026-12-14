#!/usr/bin/env python3
"""Size breakdown of release APKs per ABI (docs/09 §8.4).

    python3 -I tool/size_report.py apps/android/app/build/outputs/apk/prod/release/
    python3 -I tool/size_report.py --download <apk>   # one number, for tool/check.sh

Groups every zip entry (native libs by name, dex, assets, resources, other) and shows
the stored size next to the uncompressed size. The .so is stored uncompressed and loaded from
the APK (useLegacyPackaging = false), so the file is not what the download costs: "download"
counts an uncompressed native library at its deflate -9 size, as Play compresses it.
"""
import pathlib
import sys
import zipfile
import zlib


def group(name: str) -> str:
    if name.startswith("lib/"):
        return name.rsplit("/", 1)[-1]
    if name.endswith(".dex"):
        return "dex"
    if name.startswith("assets/"):
        return "assets"
    if name.startswith("res/") or name == "resources.arsc":
        return "resources"
    return "other"


def download(apk: pathlib.Path) -> int:
    total = 0
    with zipfile.ZipFile(apk) as z:
        for info in z.infolist():
            if info.compress_type == zipfile.ZIP_STORED and info.filename.endswith(".so"):
                total += len(zlib.compress(z.read(info), 9))
            else:
                total += info.compress_size
    return total


def main() -> None:
    if sys.argv[1] == "--download":
        print(download(pathlib.Path(sys.argv[2])))
        return
    for apk in sorted(pathlib.Path(sys.argv[1]).glob("*-release.apk")):
        rows: dict[str, list[int]] = {}
        with zipfile.ZipFile(apk) as z:
            for info in z.infolist():
                r = rows.setdefault(group(info.filename), [0, 0])
                r[0] += info.compress_size
                r[1] += info.file_size
        print(f"{apk.name}  {apk.stat().st_size / 1_048_576:.2f} MB, download {download(apk) / 1_048_576:.2f} MB")
        for name, (stored, raw) in sorted(rows.items(), key=lambda kv: -kv[1][0]):
            print(f"  {name:22} stored {stored / 1_048_576:6.2f} MB   raw {raw / 1_048_576:6.2f} MB")


if __name__ == "__main__":
    main()
