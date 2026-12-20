"""PNG app icons from the CTBrowser keyhole mark (docs/decisions/2026-12-07-rebrand-ctbrowser.md §4.1).

A navy C on white, open to the right, with a saffron keyhole in its counter. The vector drawables in
apps/android/app/src/main/res/drawable/ic_launcher_*.xml are the source on Android 8+; this draws
the same shapes for Android 7 (mipmap PNGs) and the Play Store. With --ios it writes the iOS app
icon instead: 1024 px, light, dark and tinted (iOS 18+), and the search widget's 120 px mark.
--splash writes the launch mark without a tile, light and dark: Android 12+'s splash icon and the
iOS launch screen's image. --check measures the C on the round launcher icon.

    python3 -m venv .venv && .venv/bin/pip install pillow fonttools==4.69.1
    .venv/bin/python -I tool/make_icons.py [--ios | --splash | --check]
"""

import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw

WHITE = (255, 255, 255, 255)
BLACK = (0, 0, 0, 255)
NAVY = (0x0F, 0x1A, 0x2B, 255)
SAFFRON = (0xF5, 0xB3, 0x01, 255)
# The dark theme's `ink`, for the C on the dark splash (DESIGN.md §3).
INK_DARK = (0xE7, 0xEA, 0xEF, 255)
CLEAR = (0, 0, 0, 0)
# iOS tinted icon: grey levels the system colours; the keyhole a step darker than the C.
GREY_C = (0xE6, 0xE6, 0xE6, 255)
GREY_KEY = (0x9A, 0x9A, 0x9A, 255)
ROOT = Path(__file__).resolve().parent.parent
RES = ROOT / "apps/android/app/src/main/res"
IOS_ICON = ROOT / "apps/ios/CTBrowser/Assets.xcassets/AppIcon.appiconset"
# The search widget's copy of the icon: 120 px, 40 pt at 3x (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.11).
IOS_WIDGET_MARK = ROOT / "apps/ios/CTBrowserWidget/Assets.xcassets/Mark.imageset/mark.png"
IOS_LAUNCH = ROOT / "apps/ios/CTBrowser/Assets.xcassets/LaunchMark.imageset"
# Android 12+ draws a splash icon without a tile at 288 dp, masked to a 192 dp circle; one
# xxxhdpi file (1152 px) per theme, scaled down on other screens, keeps the APK small.
SPLASH_PX = 1152
SPLASH_SPAN = 128 / 288  # the C is 128 dp across on the 288 dp splash icon
IOS_LAUNCH_PT = 128  # the launch image is drawn at its own size: the C, 128 pt across
SS = 8  # supersampling for smooth edges
# The mark is drawn on the 108-unit adaptive grid at 2/3 around the centre, as the vector
# drawable's <group> does: the C (54 units) then spans half of the 72 units a launcher shows.
GLYPH_SCALE = 2 / 3
OPENING = 34  # degrees each side of the C's right-hand axis


def mark(size: int, shape: str, bg=WHITE, c=NAVY, keyhole=SAFFRON, span: float = 0.5) -> Image.Image:
    """`shape`: "square" (Play Store, iOS: full bleed), "legacy" (rounded square), "round", or
    "none" (no tile: the splash). The C spans `span` of the image; at 0.5 every shape shows the
    launcher's 72 visible units, so the C is half the tile everywhere."""
    big = size * SS
    img = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    if shape == "round":
        d.ellipse((0, 0, big - 1, big - 1), fill=bg)
    elif shape == "legacy":
        d.rounded_rectangle((0, 0, big - 1, big - 1), radius=big * 0.22, fill=bg)
    elif shape != "none":
        d.rectangle((0, 0, big, big), fill=bg)
    # The C is 54 × 2/3 = 36 units across; the image shows 36 / span units around the centre.
    view = 36 / span
    origin = 54 - view / 2
    u = big / view

    def p(x: float, y: float) -> tuple[float, float]:
        x, y = 54 + (x - 54) * GLYPH_SCALE, 54 + (y - 54) * GLYPH_SCALE
        return ((x - origin) * u, (y - origin) * u)

    def r(v: float) -> float:
        return v * u * GLYPH_SCALE

    # The C: a ring of radius 27 and 15, its right-hand wedge of ±34° cut away (radial ends).
    cx, cy = p(54, 54)
    ring = Image.new("L", (big, big), 0)
    rd = ImageDraw.Draw(ring)
    rd.ellipse((cx - r(27), cy - r(27), cx + r(27), cy + r(27)), fill=255)
    rd.ellipse((cx - r(15), cy - r(15), cx + r(15), cy + r(15)), fill=0)
    reach = r(27) * 2
    rd.polygon([(cx, cy), (cx + reach * math.cos(math.radians(OPENING)), cy - reach * math.sin(math.radians(OPENING))),
                (cx + reach, cy), (cx + reach * math.cos(math.radians(OPENING)), cy + reach * math.sin(math.radians(OPENING)))],
               fill=0)
    img.paste(Image.new("RGBA", (big, big), c), (0, 0), ring)
    # The keyhole: a head of radius 6.2 at (54, 50) and a stem widening from y 52 to y 65.
    hx, hy = p(54, 50)
    d.ellipse((hx - r(6.2), hy - r(6.2), hx + r(6.2), hy + r(6.2)), fill=keyhole)
    d.polygon([p(50.8, 52), p(57.2, 52), p(59, 65), p(49, 65)], fill=keyhole)
    return img.resize((size, size), Image.LANCZOS)


def ios() -> None:
    """One 1024 px icon per appearance; iOS draws every size from it and rounds the corners.
    Light: the Play Store square. Dark: navy, a white C, the keyhole saffron. Tinted: grey on
    black, which iOS colours."""
    IOS_ICON.mkdir(parents=True, exist_ok=True)
    mark(1024, "square").convert("RGB").save(IOS_ICON / "icon.png", optimize=True)
    mark(1024, "square", bg=NAVY, c=WHITE).convert("RGB").save(IOS_ICON / "icon-dark.png", optimize=True)
    mark(1024, "square", bg=BLACK, c=GREY_C, keyhole=GREY_KEY).convert("RGB").save(IOS_ICON / "icon-tinted.png", optimize=True)
    mark(120, "square").convert("RGB").save(IOS_WIDGET_MARK, optimize=True)

    def image(name: str, appearance: str | None) -> dict:
        entry = {"filename": name, "idiom": "universal", "platform": "ios", "size": "1024x1024"}
        if appearance:
            entry["appearances"] = [{"appearance": "luminosity", "value": appearance}]
        return entry

    contents = {
        "images": [image("icon.png", None), image("icon-dark.png", "dark"), image("icon-tinted.png", "tinted")],
        "info": {"author": "xcode", "version": 1},
    }
    (IOS_ICON / "Contents.json").write_text(json.dumps(contents, indent=2) + "\n")
    catalog = IOS_ICON.parent / "Contents.json"
    catalog.write_text(json.dumps({"info": {"author": "xcode", "version": 1}}, indent=2) + "\n")
    print(f"wrote {IOS_ICON.relative_to(ROOT)}")


def small(img: Image.Image, path: Path) -> None:
    """A tile-less mark in a palette: a few flat colours and their soft edges, with alpha."""
    path.parent.mkdir(parents=True, exist_ok=True)
    img = img.quantize(colors=64, method=Image.Quantize.FASTOCTREE)
    webp(img, path) if path.suffix == ".webp" else img.save(path, optimize=True)


def webp(img: Image.Image, path: Path) -> None:
    """Android's pictures: the pixels of a PNG in about half the bytes."""
    img.convert("RGBA").save(path, lossless=True, quality=100, method=6, exact=True)


def splash() -> None:
    """The mark without a tile on the theme's paper (owner, 7 December 2026: the white tile on the
    splash looked bad): the C in `ink` (navy light, light grey dark), the keyhole saffron in both."""
    for folder, c in (("drawable-xxxhdpi", NAVY), ("drawable-night-xxxhdpi", INK_DARK)):
        small(mark(SPLASH_PX, "none", c=c, span=SPLASH_SPAN), RES / folder / "ic_splash.webp")
    # iOS: 3x, the C edge to edge with a pixel of room for its soft edge.
    px = IOS_LAUNCH_PT * 3
    small(mark(px, "none", c=NAVY, span=0.98), IOS_LAUNCH / "launch-mark.png")
    small(mark(px, "none", c=INK_DARK, span=0.98), IOS_LAUNCH / "launch-mark-dark.png")

    def image(name: str, dark: bool) -> dict:
        entry = {"filename": name, "idiom": "universal", "scale": "3x"}
        if dark:
            entry["appearances"] = [{"appearance": "luminosity", "value": "dark"}]
        return entry

    (IOS_LAUNCH / "Contents.json").write_text(json.dumps({
        "images": [image("launch-mark.png", False), image("launch-mark-dark.png", True)],
        "info": {"author": "xcode", "version": 1},
    }, indent=2) + "\n")
    print(f"wrote ic_splash.webp (light, night) and {IOS_LAUNCH.relative_to(ROOT)}")


def check() -> int:
    """The C fills half the launcher tile (§4.1): the navy pixels' bounding box, its larger side
    (the C's diameter; the opening cuts its width), is 0.47 to 0.53 of the 192 px round icon."""
    img = Image.open(RES / "mipmap-xxxhdpi/ic_launcher_round.webp").convert("RGBA")
    px = img.load()
    xs, ys = [], []
    for y in range(img.height):
        for x in range(img.width):
            r, g, b, a = px[x, y]
            if a > 128 and abs(r - NAVY[0]) + abs(g - NAVY[1]) + abs(b - NAVY[2]) < 120:
                xs.append(x)
                ys.append(y)
    share = (max(max(xs) - min(xs), max(ys) - min(ys)) + 1) / img.width if xs else 0.0
    if not 0.47 <= share <= 0.53:
        print(f"the C is {share:.3f} of the round icon, not 0.47 to 0.53", file=sys.stderr)
        return 1
    print(f"icons ok: the C is {share:.3f} of the round icon")
    return 0


def main() -> None:
    if "--check" in sys.argv[1:]:
        sys.exit(check())
    if "--ios" in sys.argv[1:]:
        return ios()
    if "--splash" in sys.argv[1:]:
        return splash()
    for folder, px in {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}.items():
        out = RES / f"mipmap-{folder}"
        webp(mark(px, "legacy"), out / "ic_launcher.webp")
        webp(mark(px, "round"), out / "ic_launcher_round.webp")
    store = RES.parent / "ic_launcher-playstore.png"
    mark(512, "square").convert("RGB").save(store, optimize=True)
    print(f"wrote mipmaps and {store.relative_to(RES.parents[5])}")


if __name__ == "__main__":
    main()
