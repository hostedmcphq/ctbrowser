#!/usr/bin/env python3
"""Phone measurements for docs/09 §8 and gate G5 (docs/08 §5), on the dev build (core.Bench).

    ANDROID_SERIAL=<serial> python3 -I tool/bench/phone.py [--swipe] [--rounds 3]

Only the dev app (com.ctbrowser.dev) is started, stopped and driven; the owner's
app is never touched. Touches are not injected: pages scroll with WebView.flingScroll from inside
the app (HyperOS refuses adb input). --swipe adds one round of `input swipe` on detik.com for
phones that allow it, the ADR-21 way. --pageload N measures only gate G5: page load with blocking
on against off, cold cache, N times each. After the sites, `bench replay` runs the recorded requests
again on one thread (core.Bench.replay). Prints one summary; raw dumps go to --out.
"""
import argparse
import os
import pathlib
import re
import subprocess
import sys
import time

PKG = "com.ctbrowser.dev"
ACTIVITY = f"{PKG}/com.ctbrowser.browser.BrowserActivity"
# Heavy pages with many ads and trackers: Indonesian news and one global.
SITES = ["https://www.detik.com/", "https://www.kompas.com/", "https://www.tribunnews.com/",
         "https://www.cnnindonesia.com/", "https://edition.cnn.com/"]


def adb(*args, check=True) -> str:
    serial = os.environ.get("ANDROID_SERIAL")
    if not serial:
        sys.exit("set ANDROID_SERIAL")
    r = subprocess.run(["adb", "-s", serial, *args], capture_output=True, text=True)
    if check and r.returncode != 0:
        sys.exit(f"adb {' '.join(args)}: {r.stderr.strip()}")
    return r.stdout


def bench(command: str, url: str | None = None, label: str | None = None, **extras: str):
    extra = (["--es", "url", url] if url else []) + (["--es", "label", label] if label else [])
    for key, value in extras.items():
        extra += ["--es", key, value]
    adb("shell", "am", "start", "-n", ACTIVITY, "--es", "bench", command, *extra)


def bench_log() -> list[str]:
    return [line.split("CT_BENCH", 1)[1].lstrip(": ").strip() for line in adb("logcat", "-d", "-s", "CT_BENCH:I").splitlines() if "CT_BENCH" in line]


def total_time(out: str) -> int:
    m = re.search(r"TotalTime: (\d+)", out)
    return int(m.group(1)) if m else -1


def starts(n: int) -> tuple[list[int], list[str], list[int]]:
    cold, engine = [], []
    for _ in range(n):
        adb("shell", "am", "force-stop", PKG)
        time.sleep(2)
        adb("logcat", "-c")
        cold.append(total_time(adb("shell", "am", "start", "-W", "-n", ACTIVITY)))
        time.sleep(5)
        engine += [l for l in bench_log() if l.startswith("engine ready")]
    warm = []
    for _ in range(n):
        adb("shell", "am", "start", "-a", "android.intent.action.MAIN", "-c", "android.intent.category.HOME")
        time.sleep(2)
        warm.append(total_time(adb("shell", "am", "start", "-W", "-n", ACTIVITY)))
        time.sleep(2)
    return cold, engine, warm


def gfx(raw: str) -> dict:
    def num(pattern):
        m = re.search(pattern, raw)
        return float(m.group(1)) if m else -1.0
    total = num(r"Total frames rendered: (\d+)")
    out = {
        "frames": int(total),
        "janky%": num(r"Janky frames: \d+ \(([\d.]+)%\)"),
        "deadline%": round(100 * num(r"Number Frame deadline missed: (\d+)") / total, 2) if total > 0 else -1,
        "p50": num(r"50th percentile: (\d+)ms"),
        "p90": num(r"90th percentile: (\d+)ms"),
        "p99": num(r"99th percentile: (\d+)ms"),
    }
    return out


def scroll_round(swipe: bool) -> dict:
    adb("shell", "dumpsys", "gfxinfo", PKG, "reset")
    if swipe:
        size = re.search(r"(\d+)x(\d+)", adb("shell", "wm", "size")).groups()
        w, h = int(size[0]), int(size[1])
        for i in range(12):
            down = i < 8
            y1, y2 = (int(h * 0.75), int(h * 0.3)) if down else (int(h * 0.3), int(h * 0.75))
            adb("shell", "input", "swipe", str(w // 2), str(y1), str(w // 2), str(y2), "150")
            time.sleep(0.9)
    else:
        bench("scroll")
        time.sleep(12 * 0.9 + 2)
    raw = adb("shell", "dumpsys", "gfxinfo", PKG)
    return gfx(raw) | {"raw": raw}


def median(values: list[int]) -> float | None:
    values = sorted(values)
    if not values:
        return None
    mid = len(values) // 2
    return values[mid] if len(values) % 2 else (values[mid - 1] + values[mid]) / 2


def pageload(rounds: int) -> None:
    """G5 (08 §5): every site loaded `rounds` times with blocking on and `rounds` times off,
    alternating which goes first, each time with WebView's HTTP cache cleared. The verdict per
    site compares medians of the load event (onPageFinished)."""
    results: dict[str, dict[str, list[tuple[int | None, int | None, int]]]] = {}
    for url in SITES:
        site = re.sub(r"^https://(www\.|edition\.)?", "", url).rstrip("/")
        for i in range(rounds):
            for mode in (("on", "off") if i % 2 == 0 else ("off", "on")):
                bench("adblock", value=mode)
                time.sleep(1.5)
                adb("logcat", "-c")
                bench("load", url, cold="1")
                visible = finished = None
                blocked = 0
                deadline = time.time() + 45
                while finished is None and time.time() < deadline:
                    time.sleep(1)
                    for line in bench_log():
                        m = re.match(r"page_visible \S+ ms=(\d+)", line)
                        if m and visible is None:
                            visible = int(m.group(1))
                        m = re.match(r"page_finished \S+ ms=(\d+) blocked=(\d+)", line)
                        if m:
                            finished, blocked = int(m.group(1)), int(m.group(2))
                results.setdefault(site, {}).setdefault(mode, []).append((visible, finished, blocked))
                time.sleep(2)
    bench("adblock", value="on")
    print(f"\nG5, waktu muat dengan cache kosong, median dari {rounds} kali (ms):")
    print("| Situs | Tampil ON | Tampil OFF | Selesai ON | Selesai OFF | Diblokir ON | ON ≤ OFF |")
    print("|---|---|---|---|---|---|---|")
    passed = True
    for site, modes in results.items():
        on, off = modes.get("on", []), modes.get("off", [])
        v_on, v_off = median([v for v, _, _ in on if v is not None]), median([v for v, _, _ in off if v is not None])
        f_on, f_off = median([f for _, f, _ in on if f is not None]), median([f for _, f, _ in off if f is not None])
        b_on = median([b for _, f, b in on if f is not None])
        ok = f_on is not None and f_off is not None and f_on <= f_off
        passed &= ok
        missing = sum(f is None for _, f, _ in on + off)
        print(f"| {site} | {v_on} | {v_off} | {f_on} | {f_off} | {b_on} | {'ya' if ok else 'tidak'}{f' ({missing} tanpa onPageFinished dalam 45 s)' if missing else ''} |")
    print(f"G5 {'lulus' if passed else 'belum lulus'}")
    for site, modes in results.items():
        for mode, runs in modes.items():
            print(f"  {site} {mode}: {[(v, f, b) for v, f, b in runs]}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--starts", type=int, default=5)
    ap.add_argument("--swipe", action="store_true")
    ap.add_argument("--skip-starts", action="store_true")
    ap.add_argument("--skip-switch", action="store_true")
    ap.add_argument("--out", default=".")
    ap.add_argument("--pageload", type=int, default=0, metavar="N",
                    help="only G5: each site N times with blocking on and N times off, cold cache")
    a = ap.parse_args()
    out = pathlib.Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    model = adb("shell", "getprop", "ro.product.model").strip()
    webview = re.search(r"versionName=(\S+)", adb("shell", "dumpsys", "package", "com.google.android.webview"))
    print(f"# {model}, Android {adb('shell', 'getprop', 'ro.build.version.release').strip()}, WebView {webview.group(1) if webview else '?'}")
    if a.pageload:
        adb("shell", "am", "start", "-W", "-n", ACTIVITY)
        time.sleep(5)
        pageload(a.pageload)
        return

    if not a.skip_starts:
        cold, engine, warm = starts(a.starts)
        print(f"cold start ms: {cold}")
        print(f"warm start ms: {warm}")
        for e in engine:
            print(f"  {e}")
    else:
        adb("shell", "am", "start", "-W", "-n", ACTIVITY)
        time.sleep(5)

    bench("report", label="before")  # a fresh window for the intercept timings
    time.sleep(1)
    adb("logcat", "-c")
    rows, intercepts = [], []
    for url in SITES:
        bench("load", url)
        time.sleep(15)
        site = re.sub(r"^https://(www\.|edition\.)?", "", url).rstrip("/")
        for r in range(a.rounds):
            g = scroll_round(False)
            (out / f"gfx-{site}-{r + 1}.txt").write_text(g.pop("raw"))
            rows.append((site, "fling", r + 1, g))
        bench("report", label=site)
        time.sleep(1)
        # Read at once: WebView logs a lot and the ring buffer forgets.
        intercepts += [l for l in bench_log() if l.split(" ")[0].startswith(("intercept_", "core_check"))]
        adb("logcat", "-c")
    if a.swipe:
        bench("load", SITES[0])
        time.sleep(15)
        g = scroll_round(True)
        (out / "gfx-detik-swipe.txt").write_text(g.pop("raw"))
        rows.append(("detik.com", "swipe", 1, g))

    if rows:
        print("\n| Situs | Cara | Putaran | Frame | Janky | Deadline terlewat | p50 / p90 / p99 ms |")
        print("|---|---|---|---|---|---|---|")
        for site, how, r, g in rows:
            print(f"| {site} | {how} | {r} | {g['frames']} | {g['janky%']}% | {g['deadline%']}% | {g['p50']:.0f} / {g['p90']:.0f} / {g['p99']:.0f} |")
    print("\nintercept per site (wall = end to end, cpu = this thread's CPU, core = CtCore.check,")
    print("little/big = wall by core type, one call in four; threads = callers and most at once):")
    for line in intercepts:
        print(f"  {line}")
    # The last 2000 requests again through JNI on one thread: back to back (JNI + engine, and
    # JNI alone), then 3 ms apart. The gap between the two is the CPU clock, not the code.
    adb("logcat", "-c")
    bench("replay")
    time.sleep(25)
    print("replay:")
    for line in bench_log():
        if line.startswith("replay"):
            print(f"  {line}")
    if a.skip_switch:
        return

    # A second live tab, then ten switches between the two.
    adb("shell", "am", "start", "-a", "android.intent.action.VIEW", "-d", "https://www.kompas.com/", "-n", ACTIVITY)
    time.sleep(12)
    adb("logcat", "-c")
    bench("switch")
    time.sleep(10 * 0.6 + 4)
    for line in bench_log():
        if line.startswith("switch"):
            print(line)
    meminfo = adb("shell", "dumpsys", "meminfo", PKG)
    (out / "meminfo.txt").write_text(meminfo)
    pss = re.search(r"TOTAL PSS:\s+(\d+)", meminfo) or re.search(r"TOTAL\s+(\d+)", meminfo)
    print(f"total PSS after the run: {int(pss.group(1)) // 1024 if pss else '?'} MB")


if __name__ == "__main__":
    main()
