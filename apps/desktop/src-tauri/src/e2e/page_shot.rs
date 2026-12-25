//! Menu › Full-page screenshot (docs/superpowers/specs/2026-12-20-full-page-screenshot-design.md): one
//! picture of the whole page, what stands still on it once, and the page as it was afterwards (iOS
//! `PageShotTests`, Android `PageShotTest`). `pageshot` takes pictures, `pageshot-stop` ends them early.
use std::sync::atomic::Ordering;
use std::time::Duration;

use base64::Engine;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use super::{chrome_eval, first, on_main, open, poll, poll_for, report, reset, tab_eval};
use crate::i18n::tr;
use crate::page_shot;
use crate::tabs::Tabs;

const NAME: &str = "Shot page.jpg";

/// 4,000 CSS px: a bar that stays at the top (red), one at the bottom (magenta), a sticky one at 600
/// (blue), one that says `fixed` in a box it scrolls along with at 1,200 (yellow), a part made once it
/// is scrolled to at 2,000 (green), a band at 3,900 (orange), and down the left side a grey that tells
/// how far down the page it is.
pub const HTML: &str = r#"<!doctype html><title>Shot page</title>
<style>html{scroll-behavior:smooth}body{margin:0;background:#fff;position:relative}div{box-sizing:border-box}
#ruler{position:absolute;left:0;top:0;width:40px;height:4000px;background:linear-gradient(#000,#fff)}
#head,#foot{position:fixed;left:60px;right:0;height:40px;background:#f00;transition:opacity 2s}#head{top:0}#foot{bottom:0;height:30px;background:#f0f}
#bar{position:sticky;top:40px;height:30px;margin-left:60px;background:#00f}
#box{position:absolute;top:1200px;left:60px;right:0;height:50px;transform:translateZ(0)}#held{position:fixed;inset:0;background:#ff0}
.late{height:100px;margin-left:60px}.late.in{background:#0c0}#band{height:50px;margin-left:60px;background:#f80}</style>
<div id=ruler></div><div id=head></div><div style="height:600px"></div><div id=bar style="top: 40px;"></div><div style="height:1370px"></div>
<div class=late></div><div style="height:1800px"></div><div id=band></div><div style="height:50px"></div><div id=foot></div>
<div id=box><div id=held></div></div>
<script>new IntersectionObserver(l=>l.forEach(e=>{if(e.isIntersecting)e.target.classList.add('in')})).observe(document.querySelector('.late'))
const get=i=>document.getElementById(i),part=()=>{const d=document.createElement('div');d.style.height='100px';return d},pair=location.search=='?pair';let tops=0,deep=false,once=false
if(location.search=='?swap')document.querySelector('.late').style.pointerEvents='none'
if(pair)for(let n=0;n<27;n++){const d=part();d.style.height='50px';document.querySelector('.late').previousElementSibling.append(d)}
if(location.search=='?header'){const d=part();d.id='lead';d.style.height='40px';document.body.prepend(d);get('ruler').style.top='40px';get('box').style.top='1240px'}
onscroll=()=>{
  if(location.search=='?header'){const up=scrollY>0;get('lead').style.display=up?'none':'';get('ruler').style.top=up?'0px':'40px';get('box').style.top=up?'1200px':'1240px';return}
  if(scrollY<1&&deep)tops++;deep||=scrollY>1500;
  if(once)return;
  if(location.search=='?shift'&&tops&&scrollY>1500){once=true;get('ruler').style.top='100px';get('box').style.top='1300px';document.body.prepend(part())}
  if((location.search=='?swap'||pair)&&tops&&scrollY>1500){once=true;get('ruler').style.cssText='top:100px;height:3900px'+(pair?';background-size:100% 4000px':'');get('box').style.top='1300px';document.querySelector('.late').nextElementSibling.style.height='1700px';document.body.prepend(part())}
  if(location.search=='?grow'&&tops&&scrollY>1500){once=true;document.body.insertBefore(part(),get('band'))}
  if(location.search=='?more'&&scrollY+innerHeight>3990){once=true;fetch('/page.html?shot-part').then(()=>{const d=part();d.style.height='1000px';document.body.insertBefore(d,get('band'))})}
  if(location.search.startsWith('?slow')){once=true;const i=new Image(100,100);i.style.cssText='position:absolute;left:60px;top:3000px';i.src='/shot-slow.svg';const k=part();k.style.cssText='position:absolute;left:60px;top:3100px;width:100px;height:100px;background-image:url(/shot-back.svg)';document.body.append(i,k)}
}</script>"#;

/// Comes 2 s after it is asked for, as a background 3 s (fixture.rs).
pub const SLOW: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100'><rect width='100' height='100' fill='#0cc'/></svg>";

/// Place and styles of the page, and what the scripts left in it.
const STATE: &str = "JSON.stringify([scrollX, Math.round(scrollY), ['head', 'foot', 'bar', 'held'].map((i) => document.getElementById(i).getAttribute('style')), Object.getOwnPropertySymbols(window).filter((k) => /^ct\\.(shot|capture)/.test(k.description)).length])";

fn tab(app: &AppHandle, id: u32) -> Option<crate::tablist::TabInfo> {
    on_main(app, move |a| a.state::<Tabs>().tab(id))
}

fn load(app: &AppHandle, id: u32, url: String) -> bool {
    let want = url.clone();
    on_main(app, move |a| a.state::<Tabs>().navigate(a, id, &url)).is_ok()
        && poll(|| {
            tab(app, id).is_some_and(|t| t.url == want && !t.loading && t.title == "Shot page")
        })
        && {
            std::thread::sleep(Duration::from_millis(300));
            true
        }
}

/// The note and its button's label, as `text|label`.
fn note(app: &AppHandle) -> String {
    let v = chrome_eval(
        app,
        "(() => { const b = document.querySelector('ct-toolbar'); const a = b.querySelector('.note-action'); return b.querySelector('.message').textContent + '|' + (a && !a.hidden ? a.textContent : ''); })()",
    );
    serde_json::from_str(&v).unwrap_or_default()
}

/// A notice with the name in it and its button, as `note` reads them.
fn said(text: &str, button: &str) -> String {
    format!("{}|{button}", text.replace("{1}", NAME))
}

fn list() -> Vec<ct_core::domain::model::DownloadRecord> {
    ct_core::api::downloads::list_downloads(None)
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d.mime_type.as_deref() == Some("image/jpeg"))
        .collect()
}

fn clear() {
    for d in list() {
        let _ = crate::downloads::remove(d.id, true);
    }
}

fn start(app: &AppHandle) -> bool {
    on_main(app, |a| crate::menu::run(a, "full-page-screenshot"));
    page_shot::running()
}

/// The picture called `name` here, as what tab `id`'s page makes of it: its size, the runs of one colour
/// down the column at 200 CSS px and at 110, and the greys of the one at 20.
fn taken(app: &AppHandle, id: u32, name: &str) -> Result<Value, String> {
    // The page's size as the picture is taken: after a WebView2 picture the page can read without
    // its scroll bar, wider than the picture (Windows run, 21 December 2026).
    let size: Vec<f64> = serde_json::from_str(&tab_eval(
        app,
        id,
        "[document.documentElement.clientWidth, document.documentElement.clientHeight]",
    ))
    .unwrap_or_default();
    let [width, view] = size[..] else {
        return Err("no size".into());
    };
    if !start(app) {
        return Err("not started".into());
    }
    let text = if name == "cut" {
        tr("downloaded_x_without_its_end")
    } else {
        tr("downloaded_x")
    };
    if !poll(|| note(app) == said(&tr("taking_full_page_screenshot"), &tr("cancel"))) {
        return Err(format!("note while taking: {}", note(app)));
    }
    if !poll_for(Duration::from_secs(45), || !page_shot::running())
        || !poll(|| note(app) == said(&text, &tr("open")))
    {
        return Err(format!("note at the end: {}", note(app)));
    }
    let files = list();
    let [file] = &files[..] else {
        return Err(format!("{} files", files.len()));
    };
    if file.file_name != NAME {
        return Err(format!("called {}", file.file_name));
    }
    let bytes =
        std::fs::read(file.local_uri.clone().unwrap_or_default()).map_err(|e| e.to_string())?;
    if let Ok(dir) = std::env::var("CT_DESKTOP_KEEP") {
        let _ = std::fs::write(format!("{dir}/{name}.jpg"), &bytes);
    }
    clear();
    let mut seen = look(app, id, &bytes, width)?;
    seen["view"] = json!(view);
    Ok(seen)
}

fn look(app: &AppHandle, id: u32, jpeg: &[u8], css: f64) -> Result<Value, String> {
    let data = base64::engine::general_purpose::STANDARD.encode(jpeg);
    tab_eval(
        app,
        id,
        format!(
            r"window.__seen = ''; (async () => {{
              const i = new Image(); i.src = 'data:image/jpeg;base64,{data}'; await i.decode();
              const css = {css}, px = i.naturalWidth / css, h = i.naturalHeight;
              const column = (x) => {{
                const c = document.createElement('canvas'); c.width = 1; c.height = h;
                const g = c.getContext('2d'); g.drawImage(i, -Math.floor(x * px), 0);
                return g.getImageData(0, 0, 1, h).data;
              }};
              const band = (x, r, g, b) => {{
                const d = column(x); let first = -1, last = -1, rows = 0;
                for (let y = 0; y < h; y++) if (Math.abs(d[y * 4] - r) < 14 && Math.abs(d[y * 4 + 1] - g) < 14 && Math.abs(d[y * 4 + 2] - b) < 14) {{ if (first < 0) first = y; last = y; rows++; }}
                return [first / px, (last + 1) / px, rows / px];
              }};
              const grey = column(20); let from = 0;
              while (from < h && grey[from * 4 + 1] >= 128) from++;
              let off = 0;
              for (let y = from; y < h; y++) if (Math.abs(255 * (y - from) / (Math.max(h, 4000 * px) - from) - grey[y * 4 + 1]) > 3) off++;
              window.__seen = JSON.stringify({{ width: i.naturalWidth, height: h, sharp: px / devicePixelRatio, css: h / px, from: from / px, off,
                top: band(200, 255, 0, 0), sticky: band(200, 0, 0, 255), box: band(200, 255, 255, 0), late: band(200, 0, 204, 0),
                band: band(200, 255, 136, 0), bottom: band(200, 255, 0, 255), image: band(110, 0, 204, 204) }});
            }})().catch((e) => window.__seen = JSON.stringify({{ error: String(e) }})); 1"
        ),
    );
    let seen =
        || serde_json::from_str::<String>(&tab_eval(app, id, "window.__seen")).unwrap_or_default();
    if !poll(|| !seen().is_empty()) {
        return Err("the picture does not open".into());
    }
    serde_json::from_str(&seen()).map_err(|e| e.to_string())
}

/// `part` of what `taken` saw begins and ends there, and is there once. An edge may be 5 CSS px off:
/// JPEG keeps colours in blocks of 16 px.
fn is(seen: &Value, part: &str, from: f64, to: f64) -> bool {
    let at = |i: usize| seen[part][i].as_f64().unwrap_or(-9.0);
    (at(0) - from).abs() <= 5.0 && (at(1) - to).abs() <= 5.0 && (at(2) - (to - from)).abs() <= 8.0
}

/// (The page's width is a whole number where the page is zoomed in, and the scale comes from it.)
fn tall(seen: &Value, css: f64) -> bool {
    (seen["css"].as_f64().unwrap_or(0.0) - css).abs() <= 4.0 && seen["off"] == 0
}

/// The bar fixed at the bottom ends where the picture does, at `end`, or is not in it (None). WebView2
/// leaves it where the window's bottom was (spec, Limits).
fn bottom(seen: &Value, end: Option<f64>) -> bool {
    let view = seen["view"].as_f64().unwrap_or(0.0);
    match end {
        _ if cfg!(windows) => is(seen, "bottom", view - 30.0, view),
        Some(end) => is(seen, "bottom", end - 30.0, end),
        None => seen["bottom"][0].as_f64() < Some(0.0),
    }
}

/// `to`, or where WebView2's bar at the window's bottom begins when that is higher: it covers the rest.
fn above_bar(seen: &Value, to: f64) -> f64 {
    match seen["view"].as_f64() {
        Some(view) if cfg!(windows) => to.min(view - 30.0),
        _ => to,
    }
}

/// Every part once and in its place.
fn whole(seen: &Value) -> bool {
    tall(seen, 4000.0)
        && is(seen, "top", 0.0, 40.0)
        && is(seen, "sticky", 600.0, 630.0)
        && is(seen, "box", 1200.0, 1250.0)
        && is(seen, "late", 2000.0, 2100.0)
        && is(seen, "band", 3900.0, 3950.0)
        && bottom(seen, Some(4000.0))
}

/// The white over the still picture fades as a picture begins.
#[cfg(target_os = "macos")]
fn fades(app: &AppHandle, id: u32) -> bool {
    let webview = app.get_webview(&crate::tabs::label(id)).expect("tab");
    let white = || crate::engine::flashing(&webview);
    let begun = start(app) && poll(|| white().is_some_and(|w| w > 0.0));
    let faded = poll_for(Duration::from_secs(2), || white() == Some(0.0));
    page_shot::cancel();
    let over = poll(|| !page_shot::running()) && white().is_none();
    begun && faded && over
}

/// The white that Windows and Linux put in the page leaves nothing in it. Where the system asks for
/// less motion there is none (spec, step 8).
fn flashes(app: &AppHandle, id: u32) -> bool {
    let divs = "document.documentElement.querySelectorAll(':scope > div').length";
    if tab_eval(
        app,
        id,
        "matchMedia('(prefers-reduced-motion: reduce)').matches",
    ) == "true"
    {
        return tab_eval(app, id, page_shot::FLASH) == "0" && tab_eval(app, id, divs) == "0";
    }
    tab_eval(app, id, page_shot::FLASH) == "1"
        && tab_eval(app, id, divs) == "1"
        && poll(|| tab_eval(app, id, divs) == "0")
}

pub fn run(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    clear();
    let blank = tab(app, a).is_some_and(|t| !page_shot::can(&t)) && !start(app);
    let url = |query: &str| format!("{base}/shot.html{query}");
    let mut seen = serde_json::Map::new();
    let mut shot = |name: &str, good: &dyn Fn(&Value) -> bool| {
        let began = std::time::Instant::now();
        let result = taken(app, a, name);
        let pass = result.as_ref().is_ok_and(good);
        let said = result.unwrap_or_else(|e| json!(e));
        seen.insert(
            name.into(),
            json!({"pass": pass, "ms": began.elapsed().as_millis() as u64, "seen": said}),
        );
        pass
    };

    let loaded = load(app, a, url(""));
    let on = tab(app, a).is_some_and(|t| page_shot::can(&t));
    tab_eval(app, a, "scrollTo({ top: 900, behavior: 'instant' })");
    let before = tab_eval(app, a, STATE);
    let plain = shot("plain", &|s| {
        whole(s) && (s["sharp"].as_f64().unwrap_or(0.0) - 1.0).abs() < 0.01
    });
    let after = tab_eval(app, a, STATE);

    on_main(app, |a| crate::menu::run(a, "zoom-in"));
    std::thread::sleep(Duration::from_millis(500));
    let zoomed = shot("zoomed", &|s| {
        whole(s) && (s["sharp"].as_f64().unwrap_or(0.0) - 1.0).abs() < 0.01
    });
    on_main(app, |a| crate::menu::run(a, "zoom-reset"));

    let shift = load(app, a, url("?shift"))
        && shot("shift", &|s| {
            tall(s, 4000.0)
                && s["from"].as_f64().is_some_and(|y| y <= 1.0)
                && is(s, "top", 0.0, 40.0)
                && is(s, "late", 2000.0, 2100.0)
                && bottom(s, Some(4000.0))
        });
    // Swap, pair and grow change only when scrolled down a second time (HTML): WebView2 takes its
    // picture after one pass, so there the page and its picture stay as they were.
    let swap = load(app, a, url("?swap"))
        && shot("swap", &|s| {
            (cfg!(windows) && whole(s))
                || tall(s, 4000.0)
                    && (s["from"].as_f64().unwrap_or(0.0) - 100.0).abs() <= 1.0
                    && is(s, "top", 0.0, 40.0)
                    && is(s, "late", 2100.0, 2200.0)
                    && is(s, "band", 3900.0, 3950.0)
                    && is(s, "bottom", 3970.0, 4000.0)
        });
    let pair = load(app, a, url("?pair"))
        && shot("pair", &|s| {
            (cfg!(windows) && whole(s))
                || tall(s, 3900.0)
                    && s["from"].as_f64().is_some_and(|y| y <= 1.0)
                    && is(s, "top", 0.0, 40.0)
                    && is(s, "late", 2000.0, 2100.0)
                    && is(s, "band", 3800.0, 3850.0)
                    && is(s, "bottom", 3870.0, 3900.0)
        });
    let grow = load(app, a, url("?grow"))
        && shot("grow", &|s| {
            (cfg!(windows) && whole(s))
                || (s["css"].as_f64().unwrap_or(0.0) - 4100.0).abs() <= 2.0
                    && is(s, "band", 4000.0, 4050.0)
                    && is(s, "bottom", 4070.0, 4100.0)
        });
    // It asks for its next part only once its end is in view.
    let more = load(app, a, url("?more"))
        && shot("more", &|s| {
            (s["css"].as_f64().unwrap_or(0.0) - 5000.0).abs() <= 2.0
                && is(s, "band", 4900.0, 4950.0)
                && bottom(s, Some(5000.0))
        });
    let header = load(app, a, url("?header"))
        && shot("header", &|s| {
            tall(s, 4040.0)
                && (s["from"].as_f64().unwrap_or(0.0) - 40.0).abs() <= 1.0
                && is(s, "top", 0.0, 40.0)
                && is(s, "sticky", 640.0, above_bar(s, 670.0))
                && is(s, "box", 1240.0, 1290.0)
                && is(s, "late", 2040.0, 2140.0)
                && is(s, "band", 3940.0, 3990.0)
                && bottom(s, Some(4040.0))
        });
    let slow = load(app, a, url("?slow")) && shot("slow", &|s| is(s, "image", 3000.0, 3200.0));

    page_shot::MAX_PIXELS.store(600_000, Ordering::SeqCst);
    let cut = load(app, a, url(""))
        && shot("cut", &|s| {
            let pixels = s["width"].as_u64().unwrap_or(0) * s["height"].as_u64().unwrap_or(0);
            (590_000..=600_000).contains(&pixels)
                && (s["sharp"].as_f64().unwrap_or(0.0) - 0.5).abs() < 0.01
                && is(s, "top", 0.0, 40.0)
                && bottom(s, None)
        });
    page_shot::MAX_PIXELS.store(80_000_000, Ordering::SeqCst);

    let flash = load(app, a, url("")) && flashes(app, a);
    #[cfg(target_os = "macos")]
    let flash = flash && fades(app, a);

    let w = first(app);
    let secret = on_main(app, {
        let url = url("");
        move |x| x.state::<Tabs>().open(x, w, &url, true)
    })
    .unwrap_or(0);
    let incognito = poll(|| tab(app, secret).is_some_and(|t| !t.loading && t.title == "Shot page"))
        && tab(app, secret).is_some_and(|t| t.incognito && !page_shot::can(&t))
        && !start(app)
        && list().is_empty();
    let same = before == after && before.contains("900");
    let pass = blank
        && loaded
        && on
        && plain
        && same
        && zoomed
        && shift
        && swap
        && pair
        && grow
        && more
        && header
        && slow
        && cut
        && flash
        && incognito;
    report(
        json!({"check": "pageshot", "pass": pass, "blank": blank, "loaded": loaded, "on": on,
        "plain": plain, "same": same, "zoomed": zoomed, "shift": shift, "swap": swap, "pair": pair, "grow": grow, "more": more, "header": header, "slow": slow, "cut": cut, "flash": flash,
        "incognito": incognito, "before": before, "after": after, "seen": seen}),
    );
    pass
}

/// Cancel leaves no word and no file; a page that is closed, left or no longer in view leaves the
/// note that the picture could not be saved. Early, while the page is scrolled through, and late.
pub fn stop(app: &AppHandle, base: &str) -> bool {
    let mut a = reset(app);
    clear();
    // At work for 2 s at least, most of them at a screenful further down.
    let url = |n: u64| format!("{base}/shot.html?slow{n}");
    let mut wrong = Vec::new();
    let mut loaded = true;
    let gone = || poll(|| !page_shot::running());
    for ms in [50, 400, 1500, 3000] {
        loaded &= load(app, a, url(ms));
        tab_eval(app, a, "scrollTo({ top: 900, behavior: 'instant' })");
        let before = tab_eval(app, a, STATE);
        let began = start(app);
        std::thread::sleep(Duration::from_millis(ms));
        let working = page_shot::running();
        chrome_eval(
            app,
            "document.querySelector('ct-toolbar .note-action').click(); 1",
        );
        let ended = gone();
        let quiet = poll(|| note(app) == "|");
        let after = tab_eval(app, a, STATE);
        if !(began && ended && quiet && after == before) || (ms < 2000 && !working) {
            wrong.push(json!([
                "cancel",
                ms,
                began,
                working,
                ended,
                note(app),
                after
            ]));
        }
        if !list().is_empty() {
            clear();
            if working {
                wrong.push(json!(["cancel", ms, "a file"]));
            }
        }
    }
    let failed = said(&tr("x_could_not_be_saved"), "");
    for ms in [50, 800] {
        for (n, way) in (ms..).zip(["close", "leave", "behind"]) {
            let other = open(app, format!("{base}/page.html"));
            poll(|| tab(app, other).is_some_and(|t| !t.loading));
            on_main(app, move |x| x.state::<Tabs>().activate(x, a));
            std::thread::sleep(Duration::from_millis(300));
            let began = start(app);
            std::thread::sleep(Duration::from_millis(ms));
            let working = page_shot::running();
            match way {
                "close" => {
                    let _ = on_main(app, move |x| x.state::<Tabs>().close(x, a));
                }
                "leave" => {
                    let next = format!("{base}/page.html?next");
                    let _ = on_main(app, move |x| x.state::<Tabs>().navigate(x, a, &next));
                }
                _ => {
                    on_main(app, move |x| x.state::<Tabs>().activate(x, other));
                }
            }
            let ended = gone();
            let told = poll(|| note(app) == failed);
            if !(began && working && ended && told && list().is_empty()) {
                wrong.push(json!([
                    way,
                    ms,
                    began,
                    working,
                    ended,
                    note(app),
                    list().len()
                ]));
            }
            clear();
            // Before the other one closes: a window without a tab closes too.
            if way == "close" {
                a = open(app, url(n));
                poll(|| tab(app, a).is_some_and(|t| !t.loading && t.title == "Shot page"));
            } else {
                load(app, a, url(n));
            }
            let _ = on_main(app, move |x| x.state::<Tabs>().close(x, other));
        }
    }
    let pass = loaded && wrong.is_empty();
    report(json!({"check": "pageshot-stop", "pass": pass, "loaded": loaded, "wrong": wrong}));
    pass
}
