#!/usr/bin/env python3
"""Store screenshots and graphics from the real app's screens (docs/marketing/store-shots.md).

    python3 -I tool/make_store_shots.py <raw dir> --brand-font SpaceGrotesk.ttf [--only en-US,id]
    # Play: writes web/store/<locale>/{1..5}.jpg, feature.jpg
    python3 -I tool/make_store_shots.py <raw dir> --ios --brand-font SpaceGrotesk.ttf [--only en-US,id]
    # App Store: writes web/store/ios/<App Store locale>/ios_phone/{1..5}.jpg (6.9", 1290×2796),
    # ios_phone_61/{1..5}.jpg (6.1", 1206×2622), creative/search.png (3840×2560) and header.png (3840×1646), PNG without alpha
    python3 -I tool/make_store_shots.py <raw dir> --mac --brand-font SpaceGrotesk.ttf [--only en-US,id]
    # Mac App Store: writes web/store/mac/<App Store locale>/{1..5}.jpg (2880×1800)
    python3 -I tool/make_store_shots.py <raw dir> --windows --brand-font SpaceGrotesk.ttf [--only en-US,id]
    # Microsoft Store: writes web/store/windows/<listing folder>/{1..5}.png (2880×1800, PNG without alpha)

<raw dir> holds what StoreShotsTest (Android, 1080×2400) or StoreShotsTests through
tool/ios_store_shots.sh (iOS, 1320×2868) saved, one folder per app language: 1_shield, 2_clean,
3_ads, 4_tabs, 5_incognito, 6_adblock. On the Mac it holds what the desktop app's e2e mode `shots`
saved (CT_DESKTOP_SHOTS=<raw dir>/<app language>, a hidden 1440×900 window): per scene 1_shield,
2a_off, 2b_on, 3_tabs, 4_incognito, 5_adblock one PNG per webview at 2× and frames.json, from which
the window is laid out again; tool/windows_store_shots.ps1 saves the same from Windows, whose
caption buttons are in the chrome's own picture (so no traffic lights are drawn). Texts come from docs/marketing/store-shots.json; on iOS and the Mac its
"ios" texts take the place of the size claim, since no App Store download size is measured yet.
Each slide is an HTML page drawn by Chrome headless and saved as JPEG (no alpha, which Play
refuses): phone screenshots 1080×1920 (Play allows at most 2:1), feature graphic 1024×500.
Headlines use the brand font, Space Grotesk (google/fonts, OFL, never committed; the path is an
argument); the name is the wordmark from tool/make_wordmark.py (docs/decisions/2026-12-07-rebrand-ctbrowser.md §4.2).
"""
import html
import json
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
TEXTS = ROOT / "docs" / "marketing" / "store-shots.json"
OUT = ROOT / "web" / "store"
FONT = ROOT / "apps" / "android" / "app" / "src" / "main" / "res" / "font"
ICON = ROOT / "apps" / "android" / "app" / "src" / "main" / "ic_launcher-playstore.png"
WORDMARK_SVG = ROOT / "apps" / "ios" / "CTBrowser" / "Assets.xcassets" / "Wordmark.imageset" / "wordmark.svg"
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
BRAND_FONT = pathlib.Path()  # set from --brand-font

# Slide order: the raw screens each shows, and its palette (dark and light take turns).
SLIDES = [(["1_shield"], "dark"), (["3_ads", "2_clean"], "light"), (["4_tabs"], "dark"),
          (["5_incognito"], "light"), (["6_adblock"], "dark")]

STYLE = """
@font-face{font-family:A;src:url("%(font)s/atkinson_regular.ttf");font-weight:400}
@font-face{font-family:A;src:url("%(font)s/atkinson_semibold.ttf");font-weight:600}
@font-face{font-family:S;src:url("%(brand)s");font-weight:300 700}
html,body{margin:0;overflow:hidden}
body{background:var(--bg);color:var(--ink);font-family:A,system-ui,"Hiragino Sans","Apple SD Gothic Neo","Kohinoor Devanagari","Geeza Pro",sans-serif}
.dark{--bg:#0F1A2B;--ink:#F4F5F7;--muted:#9AA3B0;--accent:#F5B301;--frame:#070B12;--edge:#252D38;--on:#0F1A2B}
.light{--bg:#E6E9EE;--ink:#0F1A2B;--muted:#5B6472;--accent:#0F1A2B;--frame:#0F1A2B;--edge:#C5CAD3;--on:#F5B301}
em{font-style:normal;color:var(--accent)}
h1{text-wrap:balance}
:lang(ja) em{white-space:nowrap}
.light em{text-decoration:underline #F5B301 .14em;text-underline-offset:.12em;text-decoration-skip-ink:none}
.mark{position:absolute;top:84px;inset-inline-start:96px;display:flex;align-items:center;gap:18px;font-weight:600;font-size:34px}
.mark img{width:64px;height:64px;border-radius:16px;box-shadow:0 0 0 2px var(--edge)}
.mark svg,.f svg{display:block;width:auto;fill:currentColor}
.mark svg{height:30px}
h1{position:absolute;top:196px;inset-inline:96px;margin:0;font-family:S,A,system-ui,"Hiragino Sans","Apple SD Gothic Neo","Kohinoor Devanagari","Geeza Pro",sans-serif;font-weight:700;font-size:92px;line-height:1.08;letter-spacing:-.01em}
.sub{position:absolute;inset-inline:96px;margin:0;font-size:38px;line-height:1.35;color:var(--muted)}
.phones{position:absolute;inset-inline:0;display:flex;justify-content:center;gap:36px}
.phone{position:relative;width:%(w)spx;border-radius:%(r)spx;background:var(--frame);padding:14px;box-shadow:0 0 0 2px var(--edge)}
.phone img{display:block;width:100%%;border-radius:%(ri)spx}
.label{position:absolute;top:-78px;inset-inline-start:50%%;transform:translateX(-50%%);white-space:nowrap;font-weight:600;font-size:30px;padding:10px 26px;border-radius:999px;border:2px solid var(--edge);color:var(--muted)}
[dir=rtl] .label{transform:translateX(50%%)}
.label.on{background:var(--accent);border-color:var(--accent);color:var(--on)}
"""

# Two lines at most for the title and the line under it; then the phones go below them.
FIT = """<script>
document.fonts.ready.then(()=>{
const h=document.querySelector('h1'),s=document.querySelector('.sub'),p=document.querySelector('.phones');
let f=92;while(h.offsetHeight>f*1.08*2+4&&f>52){f-=2;h.style.fontSize=f+'px'}
let bottom=h.offsetTop+h.offsetHeight;
if(s){s.style.top=(bottom+28)+'px';let g=38;while(s.offsetHeight>g*1.35*2+4&&g>28){g-=1;s.style.fontSize=g+'px'}bottom=s.offsetTop+s.offsetHeight}
p.style.top=(bottom+(p.dataset.pair?150:72))+'px';
});
</script>"""


def wordmark() -> str:
    """The wordmark as inline SVG in the slide's text colour, read out as the name."""
    svg = WORDMARK_SVG.read_text(encoding="utf-8")
    view = re.search(r'viewBox="([^"]+)"', svg).group(1)
    path = re.search(r' d="([^"]+)"', svg).group(1)
    return f'<svg role="img" aria-label="CTBrowser" viewBox="{view}"><path d="{path}"/></svg>'


def accent(text: str) -> str:
    return re.sub(r"\*(.+?)\*", r"<em>\1</em>", html.escape(text, quote=False))


# App Store targets (App Store Connect screenshot specifications): canvas, then the CSS height of a
# 1080 px wide page with the same shape; Chrome draws it at the canvas width.
IOS_TARGETS = {"ios_phone": (1290, 2796), "ios_phone_61": (1206, 2622)}
# iPhone Duo (App Asset Library specs i1398x2034a0 and i2007x2853a0): the outer screen closed and the
# inner screen open, from tool/ios_store_shots.sh with CT_SHOTS_DUO=1 (raw sub-folders duo_outer,
# duo_inner). Squarer canvases: a narrower phone, and the Duo's flatter corners.
DUO_TARGETS = {"ios_duo_outer": ((1398, 2034), "duo_outer", 0.07), "ios_duo_inner": ((2007, 2853), "duo_inner", 0.06)}
# The pair of phones sits in the middle of the space under the title on the tall iPhone canvas.
CENTER = """<script>document.fonts.ready.then(()=>setTimeout(()=>{const p=document.querySelector('.phones[data-center]');
if(!p)return;const free=innerHeight-p.offsetTop-p.offsetHeight;if(free>0)p.style.top=(p.offsetTop+free/2)+'px'},50))</script>"""
# A screen whose point sits at its bottom (the page info sheet) shows the whole phone: it gets
# narrower until its lower edge clears the canvas, instead of running off it.
WHOLE = """<script>addEventListener('load',()=>setTimeout(()=>{const ph=document.querySelector('.phones[data-whole] .phone');
if(!ph)return;const room=innerHeight-ph.parentElement.offsetTop-64;let w=ph.offsetWidth;
while(ph.offsetHeight>room&&w>500){w-=10;ph.style.width=w+'px'}},120))</script>"""


def page(body: str, lang: str, theme: str, width: int, height: int, phone_w: int, corner: float = 1 / 11) -> str:
    rtl = ' dir="rtl"' if lang == "ar" else ""
    r = round(phone_w * corner)
    style = STYLE % {"font": FONT.as_uri(), "brand": BRAND_FONT.as_uri(), "w": phone_w, "r": r, "ri": r - 12}
    return (f'<!doctype html><html lang="{lang}"{rtl}><head><meta charset="utf-8"><style>{style}'
            f'html,body{{width:{width}px;height:{height}px}}</style></head><body class="{theme}">{body}</body></html>')


def slide(text: dict, raws: list[pathlib.Path], theme: str, lang: str, height: int = 1920, ios: bool = False,
          whole: bool = False, single: int = 860, corner_ios: float = 0.135) -> str:
    """One screenshot: 1080 CSS px wide; Play is 1080×1920, the iPhone canvases are taller."""
    mark = f'<div class="mark"><img src="{ICON.as_uri()}" alt="">{wordmark()}</div>'
    title = f"<h1>{accent(text['title'])}</h1>"
    sub = f'<p class="sub">{html.escape(text["sub"], quote=False)}</p>' if text.get("sub") else ""
    # iPhone screens have rounder corners than the Android frame.
    corner = corner_ios if ios else 1 / 11
    if len(raws) == 2:
        labels = text["labels"]
        phones = "".join(f'<div class="phone"><span class="label{" on" if i else ""}">{html.escape(labels[i])}</span>'
                         f'<img src="{r.as_uri()}" alt=""></div>' for i, r in enumerate(raws))
        center = " data-center" if ios else ""
        body = f'{mark}{title}{sub}<div class="phones" data-pair="1"{center}>{phones}</div>{FIT}{CENTER if ios else ""}'
        return page(body, lang, theme, 1080, height, 490 if ios else 470, corner)
    keep = " data-whole" if whole else ""
    body = (f'{mark}{title}{sub}<div class="phones"{keep}><div class="phone"><img src="{raws[0].as_uri()}" alt=""></div></div>'
            f'{FIT}{WHOLE if whole else ""}')
    return page(body, lang, theme, 1080, height, single if ios else 780, corner)


def feature(text: dict, lang: str) -> str:
    rtl = ' dir="rtl"' if lang == "ar" else ""
    style = STYLE % {"font": FONT.as_uri(), "brand": BRAND_FONT.as_uri(), "w": 0, "r": 0, "ri": 0}
    return (f'<!doctype html><html lang="{lang}"{rtl}><head><meta charset="utf-8"><style>{style}'
            "html,body{width:1024px;height:500px}"
            ".f{position:absolute;inset:0;display:flex;align-items:center;gap:56px;padding:0 96px}"
            ".f img{width:200px;height:200px;border-radius:44px;flex:none;box-shadow:0 0 0 3px var(--edge)}"
            ".f svg{height:34px;margin:0 0 26px}"
            ".f h1{position:static;font-size:56px;line-height:1.1;margin:0 0 18px}"
            ".f p{margin:0;font-size:30px;color:var(--accent);font-weight:600}"
            f'</style></head><body class="dark"><div class="f"><img src="{ICON.as_uri()}" alt="">'
            f'<div>{wordmark()}<h1>{html.escape(text["title"], quote=False)}</h1><p>{html.escape(text["sub"], quote=False)}</p></div></div>'
            "</body></html>")


# Apple's art safe areas (App Store Connect Help, "Creative assets specifications", read 8 December
# 2026), in CSS px of the half-size page: what must stay visible on every device. The phones are
# auxiliary art outside it.
SAFE = {"header": (548.5, 246.5, 823, 330.5), "search": (418, 382.5, 1084, 515)}


def creative(text: dict, ios: dict, raws: list[pathlib.Path], lang: str, kind: str) -> str:
    """App Store creative assets at half size: the product page header (21:9, 1920×823) and the
    search results image (3:2, 1920×1280). Icon, wordmark, the welcome line and the claim sit in
    the art safe area; the same page with blocking off and on stands on either side."""
    w, h = (1920, 823) if kind == "header" else (1920, 1280)
    x, y, sw, sh = SAFE[kind]
    rtl = ' dir="rtl"' if lang == "ar" else ""
    phone, top, edge = (300, 110, 150) if kind == "header" else (330, 160, 60)
    r = round(phone * 0.135)
    style = STYLE % {"font": FONT.as_uri(), "brand": BRAND_FONT.as_uri(), "w": phone, "r": r, "ri": r - 12}
    icon, title, claim = (72, 50, 26) if kind == "header" else (96, 70, 34)
    labels = text["shots"][1]["labels"]
    side = ["start", "end"]
    phones = "".join(f'<div class="phone side-{side[i]}"><span class="label{" on" if i else ""}">{html.escape(labels[i])}</span>'
                     f'<img src="{raw.as_uri()}" alt=""></div>' for i, raw in enumerate(raws))
    extra = (f"html,body{{width:{w}px;height:{h}px}}"
             f".c{{position:absolute;left:{x}px;top:{y}px;width:{sw}px;height:{sh}px;display:flex;flex-direction:column;"
             "align-items:center;justify-content:center;text-align:center}"
             f".brand{{display:flex;align-items:center;gap:{icon // 5}px;margin:0 0 {icon // 4}px}}"
             f".brand img{{width:{icon}px;height:{icon}px;border-radius:{round(icon * 0.22)}px;box-shadow:0 0 0 3px var(--edge)}}"
             f".brand svg{{display:block;width:auto;fill:currentColor;height:{round(icon * 0.38)}px}}"
             f".c h1{{position:static;font-size:{title}px;line-height:1.08;margin:0 0 {icon // 5}px;max-width:{sw}px}}"
             f".c p{{margin:0;font-size:{claim}px;color:var(--accent);font-weight:600}}"
             f".phone{{position:absolute;top:{top}px}}.side-start{{inset-inline-start:{edge}px}}.side-end{{inset-inline-end:{edge}px}}")
    fit = ("<script>document.fonts.ready.then(()=>{const t=document.querySelector('.c h1');"
           f"let f={title};while(t.offsetHeight>f*1.08*2+4&&f>24){{f-=2;t.style.fontSize=f+'px'}}}})</script>")
    return (f'<!doctype html><html lang="{lang}"{rtl}><head><meta charset="utf-8"><style>{style}{extra}</style></head>'
            f'<body class="dark"><div class="c"><div class="brand"><img src="{ICON.as_uri()}" alt="">{wordmark()}</div>'
            f'<h1>{html.escape(text["feature"]["title"], quote=False)}</h1><p>{html.escape(ios["badge"], quote=False)}</p></div>'
            f'{phones}{fit}</body></html>')


def render(doc: str, size: tuple[int, int], out: pathlib.Path, tmp: pathlib.Path, pixels: tuple[int, int] | None = None,
           png: bool = False):
    """Chrome draws `doc` at `size` CSS px; with `pixels` (width, height), scaled to that canvas."""
    src = tmp / f"{out.parent.parent.name}-{out.parent.name}-{out.stem}.html"
    src.write_text(doc, encoding="utf-8")
    shot = src.with_suffix(".png")
    scale = pixels[0] / size[0] if pixels else 1
    subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars", f"--force-device-scale-factor={scale}",
                    "--allow-file-access-from-files", f"--window-size={size[0]},{size[1]}", "--virtual-time-budget=4000",
                    f"--screenshot={shot}", src.as_uri()], check=True, capture_output=True)
    out.parent.mkdir(parents=True, exist_ok=True)
    exact = ["-z", str(pixels[1]), str(pixels[0])] if pixels else []
    if png:
        # Apple takes no alpha channel in creative assets: a JPEG pass at full quality flattens it.
        flat = shot.with_suffix(".flat.jpg")
        subprocess.run(["sips", *exact, "-s", "format", "jpeg", "-s", "formatOptions", "100", str(shot), "--out", str(flat)],
                       check=True, capture_output=True)
        subprocess.run(["sips", "-s", "format", "png", str(flat), "--out", str(out)], check=True, capture_output=True)
        return
    subprocess.run(["sips", *exact, "-s", "format", "jpeg", "-s", "formatOptions", "92", str(shot), "--out", str(out)],
                   check=True, capture_output=True)


# Mac App Store (App Store Connect screenshot specifications: 2880×1800, 16:10), drawn at 2× from a
# 1440×900 page: the scenes of the e2e mode `shots` and their palettes.
MAC_SCENES = [(["1_shield"], "dark"), (["2a_off", "2b_on"], "light"), (["3_tabs"], "dark"),
              (["4_incognito"], "light"), (["5_adblock"], "dark")]
MAC_STYLE = """
.mark{top:44px;inset-inline-start:64px;gap:14px;font-size:24px}
.mark img{width:44px;height:44px;border-radius:11px}
.mark svg{height:22px}
h1{top:104px;inset-inline:140px;text-align:center;font-size:60px}
.sub{inset-inline:200px;text-align:center;font-size:26px}
.wins{position:absolute;inset-inline:0;display:flex;justify-content:center;gap:36px}
.slot{position:relative}
.win{position:absolute;left:0;top:0;overflow:hidden;border-radius:12px;background:#fff;transform-origin:0 0;direction:ltr;
box-shadow:0 0 0 1px rgba(15,26,43,.22),0 28px 70px rgba(7,11,18,.38)}
.win img{position:absolute;display:block}
.win img.overlay{border-radius:12px;box-shadow:0 0 0 1px rgba(15,26,43,.12),0 10px 32px rgba(7,11,18,.22)}
.lights{position:absolute;left:14px;top:12px;display:flex;gap:8px}
.lights i{width:12px;height:12px;border-radius:50%;background:#FF5F57;box-shadow:inset 0 0 0 .5px rgba(0,0,0,.2)}
.lights i+i{background:#FEBC2E}.lights i+i+i{background:#28C840}
.slot .label{top:-64px;font-size:22px;padding:8px 22px}
.win.windows{border-radius:8px}
"""
# The title takes two lines at most; the windows go under it (a pair leaves room for its labels).
MAC_FIT = """<script>
document.fonts.ready.then(()=>{
const h=document.querySelector('h1'),s=document.querySelector('.sub'),w=document.querySelector('.wins');
let f=60;while(h.offsetHeight>f*1.08*2+4&&f>36){f-=2;h.style.fontSize=f+'px'}
let bottom=h.offsetTop+h.offsetHeight;
if(s){s.style.top=(bottom+18)+'px';let g=26;while(s.offsetHeight>g*1.35*2+4&&g>18){g-=1;s.style.fontSize=g+'px'}bottom=s.offsetTop+s.offsetHeight}
let top=bottom+(w.dataset.pair?104:44);
if(w.dataset.pair){const free=innerHeight-top-w.offsetHeight-40;if(free>0)top+=free/2}
w.style.top=top+'px';
});
</script>"""


def mac_window(scene: pathlib.Path, width: float, lights: bool = True) -> tuple[str, int]:
    """The window of one scene, laid out from frames.json and scaled to `width` CSS px; a Mac
    window gets its traffic lights, a Windows one (lights=False) has its buttons in the chrome."""
    frames = json.loads((scene / "frames.json").read_text(encoding="utf-8"))
    w, h = frames["window"]
    k = width / w
    views = "".join(f'<img class="{v["name"]}" src="{(scene / (v["name"] + ".png")).as_uri()}" alt="" '
                    f'style="left:{v["x"]}px;top:{v["y"]}px;width:{v["w"]}px;height:{v["h"]}px">'
                    for v in frames["views"] if not v.get("missing"))
    kind, buttons = ("win", '<span class="lights"><i></i><i></i><i></i></span>') if lights else ("win windows", "")
    return (f'<div class="{kind}" style="width:{w}px;height:{h}px;transform:scale({k})">{views}'
            f'{buttons}</div>'), round(h * k)


def mac_slide(text: dict, scenes: list[pathlib.Path], theme: str, lang: str, lights: bool = True) -> str:
    """One Mac screenshot: the title over the window, or over two windows with their labels."""
    mark = f'<div class="mark"><img src="{ICON.as_uri()}" alt="">{wordmark()}</div>'
    title = f"<h1>{accent(text['title'])}</h1>"
    sub = f'<p class="sub">{html.escape(text["sub"], quote=False)}</p>' if text.get("sub") else ""
    width = 670 if len(scenes) == 2 else 1080
    slots = []
    for i, scene in enumerate(scenes):
        win, height = mac_window(scene, width, lights)
        label = (f'<span class="label{" on" if i else ""}">{html.escape(text["labels"][i])}</span>'
                 if len(scenes) == 2 else "")
        slots.append(f'<div class="slot" style="width:{width}px;height:{height}px">{label}{win}</div>')
    pair = ' data-pair="1"' if len(scenes) == 2 else ""
    body = f'{mark}{title}{sub}<div class="wins"{pair}>{"".join(slots)}</div>{MAC_FIT}'
    rtl = ' dir="rtl"' if lang == "ar" else ""
    style = STYLE % {"font": FONT.as_uri(), "brand": BRAND_FONT.as_uri(), "w": 0, "r": 0, "ri": 0}
    return (f'<!doctype html><html lang="{lang}"{rtl}><head><meta charset="utf-8"><style>{style}{MAC_STYLE}'
            f'html,body{{width:1440px;height:900px}}</style></head><body class="{theme}">{body}</body></html>')


def mac_store(text: dict, shots: pathlib.Path, lang: str, tmp: pathlib.Path):
    """The Mac App Store set of one language: five 2880×1800 slides."""
    words = [dict(w) for w in text["shots"]]
    words[4]["sub"] = text["ios"]["sub5"]
    out = OUT / "mac" / text["ios"]["asc"]
    for i, ((names, theme), slide_words) in enumerate(zip(MAC_SCENES, words), 1):
        doc = mac_slide(slide_words, [shots / n for n in names], theme, lang)
        render(doc, (1440, 900), out / f"{i}.jpg", tmp, (2880, 1800))


MSSTORE = ROOT / "docs" / "marketing" / "msstore"


def windows_dir(app: str) -> str:
    """The Partner Center listing folder of app language `app` (docs/marketing/msstore/<folder>)."""
    folders = sorted(d.name for d in MSSTORE.iterdir() if d.is_dir())
    tag = app.lower()
    match = [f for f in folders if f == tag] or [f for f in folders if f.startswith(tag + "-")]
    if len(match) != 1:
        sys.exit(f"{app}: no single listing folder in {MSSTORE}")
    return match[0]


def windows_store(text: dict, shots: pathlib.Path, lang: str, tmp: pathlib.Path):
    """The Microsoft Store set of one language: five 2880×1800 PNGs (Partner Center: 1366×768 at
    least), with the Mac's slides and words, the window as Windows draws it."""
    words = [dict(w) for w in text["shots"]]
    words[4]["sub"] = text["ios"]["sub5"]
    out = OUT / "windows" / windows_dir(text["app"])
    for i, ((names, theme), slide_words) in enumerate(zip(MAC_SCENES, words), 1):
        doc = mac_slide(slide_words, [shots / n for n in names], theme, lang, lights=False)
        render(doc, (1440, 900), out / f"{i}.png", tmp, (2880, 1800), png=True)


def main():
    global BRAND_FONT
    args = sys.argv[1:]
    only = args[args.index("--only") + 1].split(",") if "--only" in args else None
    if not args or args[0].startswith("--") or "--brand-font" not in args:
        sys.exit(__doc__)
    BRAND_FONT = pathlib.Path(args[args.index("--brand-font") + 1]).resolve()
    if not BRAND_FONT.is_file():
        sys.exit(f"{BRAND_FONT}: no such font")
    raw = pathlib.Path(args[0])
    ios = "--ios" in args
    mac = "--mac" in args
    windows = "--windows" in args
    texts = {k: v for k, v in json.loads(TEXTS.read_text(encoding="utf-8")).items()
             if not k.startswith("_") and (only is None or k in only)}
    with tempfile.TemporaryDirectory() as d:
        tmp = pathlib.Path(d)
        for locale, text in texts.items():
            shots = raw / text["app"]
            lang = text["app"].split("-")[0]
            if mac or windows:
                missing = [n for names, _ in MAC_SCENES for n in names if not (shots / n / "frames.json").exists()]
                if missing:
                    sys.exit(f"{shots}: missing {', '.join(missing)}")
                if windows:
                    windows_store(text, shots, lang, tmp)
                    print(f"  windows {windows_dir(text['app'])}")
                else:
                    mac_store(text, shots, lang, tmp)
                    print(f"  mac {text['ios']['asc']}")
                continue
            missing = [f"{n}.png" for names, _ in SLIDES for n in names if not (shots / f"{n}.png").exists()]
            if missing:
                sys.exit(f"{shots}: missing {', '.join(missing)}")
            lang = text["app"].split("-")[0]
            if ios:
                ios_store(text, shots, lang, tmp)
                print(f"  {text['ios']['asc']}")
                continue
            for i, ((names, theme), words) in enumerate(zip(SLIDES, text["shots"]), 1):
                render(slide(words, [shots / f"{n}.png" for n in names], theme, lang), (1080, 1920), OUT / locale / f"{i}.jpg", tmp)
            render(feature(text["feature"], lang), (1024, 500), OUT / locale / "feature.jpg", tmp)
            print(f"  {locale}")
    print(f"wrote {(OUT / 'mac' if mac else OUT / 'ios' if ios else OUT).relative_to(ROOT)}")


def ios_store(text: dict, shots: pathlib.Path, lang: str, tmp: pathlib.Path):
    """The App Store set of one language: both iPhone sizes and the two creative assets."""
    words = [dict(w) for w in text["shots"]]
    words[4]["sub"] = text["ios"]["sub5"]
    out = OUT / "ios" / text["ios"]["asc"]
    for target, (w, h) in IOS_TARGETS.items():
        height = round(1080 * h / w)
        for i, ((names, theme), slide_words) in enumerate(zip(SLIDES, words), 1):
            render(slide(slide_words, [shots / f"{n}.png" for n in names], theme, lang, height, ios=True,
                         whole=names == ["1_shield"]),
                   (1080, height), out / target / f"{i}.jpg", tmp, (w, h))
    for target, ((w, h), folder, corner) in DUO_TARGETS.items():
        duo = shots / folder
        if not duo.is_dir():
            continue
        height = round(1080 * h / w)
        for i, ((names, theme), slide_words) in enumerate(zip(SLIDES, words), 1):
            render(slide(slide_words, [duo / f"{n}.png" for n in names], theme, lang, height, ios=True,
                         whole=names == ["1_shield"], single=740, corner_ios=corner),
                   (1080, height), out / target / f"{i}.jpg", tmp, (w, h))
    pair = [shots / "3_ads.png", shots / "2_clean.png"]
    for name, size, px in (("search", (1920, 1280), (3840, 2560)), ("header", (1920, 823), (3840, 1646))):
        render(creative(text, text["ios"], pair, lang, name), size, out / "creative" / f"{name}.png", tmp, px, png=True)


if __name__ == "__main__":
    main()
