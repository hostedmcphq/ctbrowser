//! A local HTTP server for the gate: it serves test pages and writes down every request that
//! reached it (path and Cookie header), so a blocked request is one that never arrives.
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

pub type Log = Arc<Mutex<Vec<String>>>;

pub(super) const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x60, 0x00, 0x00, 0x00,
    0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44,
    0xAE, 0x42, 0x60, 0x82,
];

/// Reports whether the page can see Tauri's globals (Review Focus: a site must not tell the browser is Tauri).
const FP_HTML: &str = r#"<!doctype html><title>FP</title><script>
const seen = ['__TAURI_INTERNALS__', '__TAURI__', '__TAURI_EVENT_PLUGIN_INTERNALS__'].filter((k) => k in window || typeof window[k] !== 'undefined');
fetch('/fp?tauri=' + (seen.length ? 1 : 0) + '&seen=' + seen.join(','));
addEventListener('DOMContentLoaded', () => {
  const f = document.createElement('iframe'); f.src = '/fp-frame.html'; document.body.appendChild(f);
});
</script>"#;

const FP_FRAME_HTML: &str = r#"<!doctype html><title>FP frame</title><script>
fetch('/fp?frame=' + (typeof window.__TAURI_INTERNALS__ === 'undefined' ? 0 : 1));
</script>"#;

/// Whether the page thinks it was clicked a little after it loads, with nobody near it: the
/// browser's own scripts (its cosmetic answer, its look at the history) must not count as a click,
/// or the page may open windows and other apps and play films as if clicked.
const ACT_HTML: &str = r#"<!doctype html><title>Act</title><script>
const act = () => navigator.userActivation ? String(navigator.userActivation.isActive) : 'none';
fetch('/act0?' + act());
setTimeout(() => fetch('/act?' + act()), 1500);
</script>"#;

/// A page whose frame tries to post to the app as the page does, that it plays sound: only the main
/// frame's messages count.
const FRAME_POST_HTML: &str =
    r#"<!doctype html><title>Frame posts</title><iframe src="/frame-posts.html"></iframe>"#;
const FRAME_POSTS_HTML: &str = r#"<!doctype html><title>Frame</title><script>
const m = JSON.stringify({ k: 'audible', a: true });
fetch('/frame-posted');
setInterval(() => {
  try { window.__ctSend(m); } catch (e) {}
  try { webkit.messageHandlers.ct.postMessage(m); } catch (e) {}
}, 100);
</script>"#;

/// Host CSS and a scriptlet must be in place before this inline script runs.
const COSMETIC_HTML: &str = r#"<!doctype html><title>Cosmetic</title><script>fetch('/cos?const=' + (window.ctE2E === 7 ? 1 : 0));</script>
<div class="ct-e2e-generic">generic</div><div class="ct-e2e-host">host</div><div class="ct-e2e-myfilter">mine</div>"#;

/// A user script and a procedural rule (`:has-text(hide me)`) meet this page (five features, Task 9).
const SCRIPTS_HTML: &str = r#"<!doctype html><title>Scripts</title>
<div class="ct-e2e-proc" id="hide">hide me</div><div class="ct-e2e-proc" id="keep">keep</div>
<div class="ct-e2e-has" id="has-hide"><span>Sponsored</span></div><div class="ct-e2e-has" id="has-keep"><span>news</span></div>"#;

const FRAMES_HTML: &str = r#"<!doctype html><title>Frames</title><body><script>
const s = document.createElement('iframe'); s.srcdoc = '<script>fetch("/frame?srcdoc=1")<\/script>'; document.body.appendChild(s);
const b = document.createElement('iframe');
b.src = URL.createObjectURL(new Blob(['<script>fetch("' + location.origin + '/frame?blob=1")<\/script>'], {type: 'text/html'}));
document.body.appendChild(b);
</script>"#;

/// A pop-up ad (its page is under a `$document` rule in the e2e filters) and an ordinary pop-up.
const POPUP_HTML: &str = r#"<!doctype html><title>Popup</title><body>
<a id="ad" href="/e2e-blocked.html?popup" target="_blank">ad</a> <a id="ok" href="/page.html" target="_blank">ok</a>"#;

const IPC_HTML: &str = r#"<!doctype html><title>IPC</title><script>
const say = (ok, why) => fetch('/ipc?ok=' + ok + '&why=' + why);
try {
  const i = window.__TAURI_INTERNALS__;
  if (i && i.invoke) i.invoke('ct_call', {method: 'adblock.engineStatus', args: '{}'})
    .then(() => say(1, 'answered'), () => say(0, 'refused'));
  else say(0, 'absent');
} catch (e) { say(0, 'threw'); }
</script>"#;

/// A link to a file the server sends as an attachment (Task 6).
const DOWNLOAD_HTML: &str =
    r#"<!doctype html><title>Download</title><a id="file" href="/file.bin">file</a>"#;

/// What `/file.bin` holds, to check the saved copy.
pub const FILE_BODY: &[u8] = b"CTBrowser e2e download 0123456789\n";

/// A DoH answer (RFC 8484 GET `dns=`) for Secure DNS's e2e: names under e2e.test are 127.0.0.1,
/// others have no address.
fn dns_answer(path: &str) -> Vec<u8> {
    use base64::Engine;
    let q = path
        .split_once("dns=")
        .and_then(|(_, b)| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(b)
                .ok()
        })
        .unwrap_or_default();
    if q.len() < 17 {
        return Vec::new();
    }
    let (mut i, mut name) = (12, Vec::new());
    while i < q.len() && q[i] != 0 {
        let len = usize::from(q[i]);
        name.push(String::from_utf8_lossy(&q[i + 1..(i + 1 + len).min(q.len())]).into_owned());
        i += len + 1;
    }
    let qtype = q
        .get(i + 1..i + 3)
        .map_or(0, |b| u16::from_be_bytes([b[0], b[1]]));
    let mut m = q.clone();
    m[2] = 0x81;
    m[3] = 0x80;
    if qtype == 1 && name.join(".").ends_with("e2e.test") {
        m[7] = 1;
        m.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 127, 0, 0, 1]);
    }
    m
}

/// A page with a quiet tone it plays when asked (the tab strip's audio icon).
/// P2 Tasks 2–3: a link, a mail link, words to select, an element with its own menu, a field, a
/// linked image and an image.
/// P2 Task 7: a page that asks for the camera when told to and shows what it got.
const MEDIA_HTML: &str = r#"<!doctype html><title>Media</title><p id=out>waiting</p><script>
function ask() {
  const out = document.getElementById('out');
  out.textContent = 'asking';
  navigator.mediaDevices.getUserMedia({ video: true }).then(
    (s) => { s.getTracks().forEach((t) => t.stop()); out.textContent = 'granted'; },
    (e) => { out.textContent = e.name; });
}
</script>"#;

/// P2 Task 8: links to other apps, clicked and started by the page itself.
/// P2 Task 10: an article Readability takes, with a script and an onerror that must not run in
/// simplified view.
const ARTICLE_HTML: &str = r#"<!doctype html><html lang="en"><head><title>Reader article</title></head><body><nav><a href="/page.html">Home</a> <a href="/page.html">More</a></nav><article><h1>Reader article</h1><p class="byline">By Test Writer</p><p>Paragraph 1 of the reader check tells a plain story about rivers, bridges and the towns that grew beside them, with enough sentences that Readability counts it as the body of an article and not as a menu, a footer or a caption. The words carry no meaning beyond their length, which is what the check needs.</p><p>Paragraph 2 of the reader check tells a plain story about rivers, bridges and the towns that grew beside them, with enough sentences that Readability counts it as the body of an article and not as a menu, a footer or a caption. The words carry no meaning beyond their length, which is what the check needs.</p><p>Paragraph 3 of the reader check tells a plain story about rivers, bridges and the towns that grew beside them, with enough sentences that Readability counts it as the body of an article and not as a menu, a footer or a caption. The words carry no meaning beyond their length, which is what the check needs.</p><p>Paragraph 4 of the reader check tells a plain story about rivers, bridges and the towns that grew beside them, with enough sentences that Readability counts it as the body of an article and not as a menu, a footer or a caption. The words carry no meaning beyond their length, which is what the check needs.</p><p>Paragraph 5 of the reader check tells a plain story about rivers, bridges and the towns that grew beside them, with enough sentences that Readability counts it as the body of an article and not as a menu, a footer or a caption. The words carry no meaning beyond their length, which is what the check needs.</p><img src="/ok.png" width="200" height="100" alt="A figure"><p>Paragraph 6 of the reader check tells a plain story about rivers, bridges and the towns that grew beside them, with enough sentences that Readability counts it as the body of an article and not as a menu, a footer or a caption. The words carry no meaning beyond their length, which is what the check needs.</p><img src="/nope.png" onerror="window.__ct_pwned=2"><script>window.__ct_pwned=1</script></article></body></html>"#;

const APPS_HTML: &str = r#"<!doctype html><title>Apps</title>
<a id=mail href="mailto:ct@example.com">mail</a> <a id=none href="ctbrowser-none:x">none</a>
<script>
function later() { setTimeout(() => { location.href = 'ctbrowser-test:once'; }, 50); }
function many() { for (let i = 0; i < 20; i++) setTimeout(() => { location.href = 'ctbrowser-test:x' + i; }, i * 10); }
</script>"#;

const MENU_HTML: &str = r#"<!doctype html><title>Menu</title>
<p><a id="link" href="/page.html">Link text</a> <a id="mail" href="mailto:a@b.c">mail</a></p>
<p><span id="sel">Some words to select</span></p>
<div id="own" oncontextmenu="event.preventDefault()">own menu</div>
<input id="field" value="field">
<p><a id="imglink" href="/page.html"><img id="limg" src="/ok.png" width="40" height="40"></a>
<img id="img" src="/ok.png" width="40" height="40"></p>"#;

const AUDIO_HTML: &str = r#"<!doctype html><title>Audio</title><audio id=a loop></audio><script>
const rate = 8000, n = rate, b = new ArrayBuffer(44 + n * 2), v = new DataView(b);
const w = (o, s) => [...s].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
w(0, "RIFF"); v.setUint32(4, 36 + n * 2, true); w(8, "WAVEfmt "); v.setUint32(16, 16, true);
v.setUint16(20, 1, true); v.setUint16(22, 1, true); v.setUint32(24, rate, true); v.setUint32(28, rate * 2, true);
v.setUint16(32, 2, true); v.setUint16(34, 16, true); w(36, "data"); v.setUint32(40, n * 2, true);
for (let i = 0; i < n; i++) v.setInt16(44 + i * 2, Math.sin(i / rate * 2 * Math.PI * 440) * 300, true);
a.src = URL.createObjectURL(new Blob([b], { type: "audio/wav" }));
</script>audio"#;

/// P3 Task 2: an image from the network, a `data:` image, and a frame on the other host that
/// tells the page what its own image and a new audio element came to.
const SITEMEDIA_HTML: &str = r#"<!doctype html><title>Site media</title>
<img id="net" src="/ok.png"><img id="data" src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==">
<iframe id="f"></iframe><script>
window.addEventListener('message', (e) => { window.__ct_frame = e.data; });
const host = location.hostname === 'localhost' ? '127.0.0.1' : 'localhost';
document.getElementById('f').src = location.protocol + '//' + host + ':' + location.port + '/sitemedia-frame.html';
</script>"#;
const SITEMEDIA_FRAME_HTML: &str = r#"<!doctype html><title>Frame</title><img id="net" src="/ok.png"><script>
const img = document.getElementById('net'), a = document.createElement('audio');
a.muted = false;
const tell = () => parent.postMessage({ net: img.naturalWidth, muted: a.muted }, '*');
img.addEventListener('load', tell); img.addEventListener('error', tell);
if (img.complete) tell();
// WebKitGTK never asks for an image it holds: the frame tells once it has loaded.
window.addEventListener('load', tell);
</script>"#;

/// The data saver's page: an image, a video that plays by itself, one that loads ahead, one the
/// page's own script starts (`__own`: what its play() came to), and a sound nobody plays yet. Each
/// is asked for under the page's own query (`{x}`).
const DATASAVER_HTML: &str = r#"<!doctype html><title>Data saver</title>
<img id="p" src="/ok.png?p-{x}">
<video id="v" autoplay muted loop playsinline width="300" src="/clip.mp4?v-{x}"></video>
<video id="w" preload="auto" muted width="100" src="/clip.mp4?w-{x}"></video>
<video id="s" muted playsinline width="100" src="/clip.mp4?s-{x}"></video><script>
window.__sound = new Audio('/clip.mp4?n-{x}');
document.getElementById('s').play().then(() => { window.__own = 'plays'; }, (e) => { window.__own = e.name; });
</script>"#;
/// Images for their boxes (`imagebox`), each asked for under its own letter: `a` free, with words;
/// `l` in a link; `g` not on the server (`__lost` counts what the page hears of it); `s` a picture's
/// source; `w` shown at a third of its size; `d` in a shadow root.
const IMAGEBOX_HTML: &str = r#"<!doctype html><title>Boxes</title><style>
body { margin: 0; height: 100vh } body > * { position: fixed; left: 20px }</style><script>window.__lost = 0;</script>
<img id="a" style="top:20px" width="300" height="200" alt="Boats &amp; <gulls>" src="/ok.png?a-{x}">
<a href="/page.html?left" style="top:240px"><img id="l" width="120" height="80" src="/ok.png?l-{x}"></a>
<img id="g" style="top:340px" width="120" height="60" onerror="window.__lost++" src="/gone.png?g-{x}">
<picture style="left:340px;top:20px"><source srcset="/ok.png?s-{x}"><img id="s" width="100" height="60" src="/ok.png?z-{x}"></picture>
<img id="w" style="left:340px;top:100px;width:200px;height:auto" width="600" height="300" src="/ok.png?w-{x}">
<div id="d" style="left:340px;top:240px"></div><script>
document.getElementById('d').attachShadow({ mode: 'open' }).innerHTML = '<img width="80" height="60" src="/ok.png?d-{x}">';
</script>"#;
/// Players as the big sites have them: `f` fetches its film itself once its media source has opened
/// (`__opened` times), `l` starts only once it has data.
const DATASAVER_FED_HTML: &str = r#"<!doctype html><title>Players</title>
<video id="f" muted playsinline disableremoteplayback width="300"></video>
<video id="l" muted playsinline width="300" src="/clip.mp4?l-{x}"></video><script>
const film = document.getElementById('f'), later = document.getElementById('l');
const source = new (window.ManagedMediaSource || MediaSource)();
window.__opened = 0;
source.addEventListener('sourceopen', async () => {
  window.__opened++;
  const data = await (await fetch('/clip.mp4?f-{x}')).arrayBuffer();
  source.addSourceBuffer('video/mp4; codecs="avc1.42c00a"').appendBuffer(data);
});
film.src = URL.createObjectURL(source);
film.play().then(() => { window.__own = 'plays'; }, (e) => { window.__own = e.name; });
later.onloadedmetadata = () => { if (window.__tapped) later.play(); };
</script>"#;
/// A big page on its way: each piece arrives alone, with a video at its end, so that the engine has
/// it before any script runs. `a` plays by itself, `b` loads ahead, `c` has its address in a source.
const DATASAVER_PIECES: [&str; 5] = [
    "<!doctype html><title>Pieces</title><body>{pad}",
    r#"<video id="a" autoplay muted loop playsinline width="200" src="/clip.mp4?a-{x}"></video>{pad}"#,
    r#"<video id="b" preload="auto" muted playsinline width="200" src="/clip.mp4?b-{x}"></video>{pad}"#,
    r#"<video id="c" autoplay muted loop playsinline width="200"><source src="/clip.mp4?c-{x}" type="video/mp4"></video>{pad}"#,
    "<p>end</p>",
];
/// Pages for a real click (`savertaps`), by the first part of their query: `cover.2` is `cover`
/// again. A film lies at 20, 20 and is 320 × 240, as what covers it; the page's button is 160 × 40
/// at 20, 300; the rest is empty. A film `clip.mp4?y` that runs asks for `/plays?y`, and for
/// `/stays?y` if it still runs a second later.
const DATASAVER_TAPS_HTML: &str = r#"<!doctype html><title>Taps</title><style>
body { margin: 0; height: 100vh } video, .over { position: fixed; left: 20px; top: 20px; width: 320px; height: 240px }
button { position: fixed; left: 20px; top: 300px; width: 160px; height: 40px }
iframe { position: fixed; left: 400px; top: 0; width: 360px; height: 280px; border: 0 }</style><script>
addEventListener('playing', (e) => {
  const film = e.target.currentSrc.split('?')[1];
  fetch('/plays?' + film);
  setTimeout(() => e.target.paused || fetch('/stays?' + film), 1000);
}, true);
</script>"#;
const DATASAVER_TAPS: [(&str, &str); 14] = [
    // Nothing but the browser's own controls.
    (
        "plain",
        r#"<video autoplay muted loop playsinline src="/clip.mp4?v-{x}"></video>"#,
    ),
    // The page starts and stops its film by itself.
    (
        "own",
        r#"<video id="v" autoplay muted loop playsinline src="/clip.mp4?v-{x}"></video><script>
v.onclick = () => { if (v.paused) v.play(); else v.pause(); };</script>"#,
    ),
    // Something of the page lies over the film and does nothing with a click.
    (
        "cover",
        r#"<video autoplay muted loop playsinline src="/clip.mp4?v-{x}"></video><div class="over"></div>"#,
    ),
    // The page's button plays the film.
    (
        "button",
        r#"<video id="v" preload="auto" muted loop playsinline src="/clip.mp4?v-{x}"></video><button onclick="v.play()">Play</button>"#,
    ),
    // The page's button plays the film of a player from another site.
    (
        "frame",
        r#"<iframe id="f" allow="autoplay"></iframe><button onclick="f.contentWindow.postMessage('play', '*')">Play</button><script>
f.src = '//' + (location.hostname === 'localhost' ? '127.0.0.1' : 'localhost') + ':' + location.port + '/datasaver-taps.html?framed.{x}';</script>"#,
    ),
    (
        "framed",
        r#"<video id="v" muted loop playsinline src="/clip.mp4?v-{x}"></video><script>
onmessage = (e) => { if (e.data === 'play') v.play(); };</script>"#,
    ),
    // A sound got ready for later, on no page.
    (
        "sound",
        r#"<script>const sound = new Audio('/clip.mp4?v-{x}'); sound.preload = 'auto';</script>"#,
    ),
    // A film that is a link's picture.
    (
        "link",
        r#"<a href="/page.html?left"><video autoplay muted loop playsinline src="/clip.mp4?v-{x}"></video></a>"#,
    ),
    // "Loading" lies where the film comes once it has data.
    (
        "hidden",
        r#"<div class="over" id="w">Loading</div><video id="v" autoplay muted loop playsinline style="display:none" src="/clip.mp4?v-{x}"></video><script>
v.onloadeddata = () => { w.remove(); v.style.display = 'block'; };</script>"#,
    ),
    // The page's button is off until the film can play.
    (
        "waiting",
        r#"<video id="v" preload="auto" muted loop playsinline src="/clip.mp4?v-{x}"></video><button id="b" disabled>Play</button><script>
v.oncanplay = () => { if (b.disabled) fetch('/ready?v-{x}'); b.disabled = false; }; b.onclick = () => v.play();</script>"#,
    ),
    // Films on top of each other, one of them in sight.
    (
        "stack",
        r#"<video autoplay muted loop playsinline src="/clip.mp4?v-{x}"></video><video autoplay muted loop playsinline style="opacity:0" src="/clip.mp4?u-{x}"></video>"#,
    ),
    // A carousel: its next slide lies beside it, cut off.
    (
        "slides",
        r#"<div style="position:absolute;left:20px;top:20px;width:200px;height:200px;overflow:hidden"><div style="display:flex;width:400px">
<video autoplay muted loop playsinline style="position:static;width:200px;height:200px" src="/clip.mp4?v-{x}"></video>
<video autoplay muted loop playsinline style="position:static;width:200px;height:200px" src="/clip.mp4?u-{x}"></video></div></div>"#,
    ),
    // The page plays its film as the mouse button goes down, wherever that is.
    (
        "press",
        r#"<video id="v" muted loop playsinline src="/clip.mp4?v-{x}"></video><script>
document.addEventListener('mousedown', () => v.play().catch(() => {}));</script>"#,
    ),
    // A film on no page that nobody but its own handler knows, while the browser sweeps up.
    (
        "measured",
        r#"<script>(() => {
const film = document.createElement('video');
film.preload = 'metadata';
film.onloadedmetadata = () => fetch('/ready?v-{x}');
film.src = '/clip.mp4?v-{x}';
})();
setInterval(() => { for (let i = 0; i < 40; i++) new Uint8Array(1 << 20).fill(i); }, 25);</script>"#,
    ),
];
/// Four seconds of a small H.264 film, fragmented: a player can feed itself with it.
const CLIP: &[u8] = include_bytes!("../testdata/clip.mp4");

/// P3 Task 5: the `DNT` and `Sec-GPC` headers this page's request had, what the page's scripts
/// see of the three privacy switches, and the same from a frame on the other host.
const SIGNALS_HTML: &str = r#"<!doctype html><title>Signals</title><a id="link" href="/signals.html?link">link</a>
<iframe id="f"></iframe><script>
const seen = () => ({ gpc: String(navigator.globalPrivacyControl), dnt: String(navigator.doNotTrack), rtc: typeof RTCPeerConnection });
window.__ct_headers = { dnt: '{dnt}', gpc: '{gpc}' };
window.__ct_own = seen();
window.addEventListener('message', (e) => { window.__ct_frame = e.data; });
const host = location.hostname === 'localhost' ? '127.0.0.1' : 'localhost';
document.getElementById('f').src = location.protocol + '//' + host + ':' + location.port + '/signals-frame.html';
</script>"#;
const SIGNALS_FRAME_HTML: &str = r#"<!doctype html><title>Frame</title><script>
parent.postMessage({ gpc: String(navigator.globalPrivacyControl), dnt: String(navigator.doNotTrack), rtc: typeof RTCPeerConnection }, '*');
</script>"#;

/// Block element's page (P3 Task 7): a box with a paragraph in it, and text that stays.
const PICKER_HTML: &str = r#"<!doctype html><title>Picker</title><style>#ad-box{width:240px;height:80px;margin:16px}</style><div id="ad-box"><p class="inner">x</p></div><p id="text">Some text that stays.</p>"#;

/// Starts the server on 127.0.0.1 and an ephemeral port.
/// `/big.bin`: 21 MB, over Large files wait for Wi-Fi's 20 MB.
pub const BIG_BYTES: usize = 21 * 1_048_576;

/// The slow download (`/slow.bin`): 16 pieces of 64 KB, one each 250 ms (750 ms with `long`).
/// The privacy report's page (P3 Task 6): an ad the list blocks, an image from the other host and
/// an item in local storage. Its two cookies come with the response.
const REPORT_HTML: &str = r#"<!doctype html><title>Report</title><img src="/ads728x90.png"><script>
localStorage.setItem('rp_key', 'stored value');
const host = location.hostname === 'localhost' ? '127.0.0.1' : 'localhost';
const other = new Image(); other.src = location.protocol + '//' + host + ':' + location.port + '/ok.png'; document.body.appendChild(other);
</script>"#;

/// The first and the last byte a `Range` header asks for, within `len`.
fn part(range: &str, len: usize) -> (usize, usize) {
    let (from, to) = range
        .trim_start_matches("bytes=")
        .split_once('-')
        .unwrap_or(("", ""));
    let from = from.parse().unwrap_or(0).min(len - 1);
    (from, to.parse().unwrap_or(len - 1).clamp(from, len - 1))
}

const SLOW_CHUNK: usize = 64 * 1024;
const SLOW_CHUNKS: usize = 16;

pub fn serve() -> (u16, Log) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("fixture port");
    let port = listener.local_addr().expect("fixture addr").port();
    let log: Log = Arc::default();
    let seen = log.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let seen = seen.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    return;
                }
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                // HEAD (Large files wait for Wi-Fi asks a file's size): the head alone.
                let head_only = line.starts_with("HEAD ");
                let mut cookie = String::new();
                let mut authorization = String::new();
                let (mut dnt, mut gpc, mut range) = (String::new(), String::new(), String::new());
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).is_err() || h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h
                        .strip_prefix("Cookie:")
                        .or_else(|| h.strip_prefix("cookie:"))
                    {
                        cookie = v.trim().to_string();
                    }
                    if let Some(v) = h
                        .strip_prefix("Authorization:")
                        .or_else(|| h.strip_prefix("authorization:"))
                    {
                        authorization = v.trim().to_string();
                    }
                    if let Some((name, v)) = h.split_once(':') {
                        match name.to_ascii_lowercase().as_str() {
                            "dnt" => dnt = v.trim().to_string(),
                            "sec-gpc" => gpc = v.trim().to_string(),
                            "range" => range = v.trim().to_string(),
                            _ => {}
                        }
                    }
                }
                seen.lock().unwrap().push(format!("{path} cookie={cookie}"));
                // A page that takes its time, so a tab shows it loading.
                if path.starts_with("/slow.html") {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                }
                // An image of a full-page screenshot that is not there at once.
                if path.starts_with("/shot-slow.svg") {
                    std::thread::sleep(std::time::Duration::from_millis(2000));
                }
                if path.starts_with("/shot-back.svg") {
                    std::thread::sleep(std::time::Duration::from_millis(3000));
                }
                if path.starts_with("/page.html?shot-part") {
                    std::thread::sleep(std::time::Duration::from_millis(700));
                }
                // A film slow enough to be swept up before it comes.
                if path.starts_with("/clip.mp4?v-measured") {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
                let to_local = format!("Location: http://localhost:{port}/scripts.html\r\n");
                let query = path.split_once('?').map_or("", |(_, q)| q);
                let pieces = DATASAVER_PIECES
                    .map(|p| p.replace("{x}", query).replace("{pad}", &" ".repeat(1500)));
                let (from, to) = part(&range, CLIP.len());
                let clip_range = format!(
                    "Accept-Ranges: bytes\r\nContent-Range: bytes {from}-{to}/{}\r\n",
                    CLIP.len()
                );
                let (status, kind, extra, body): (&str, &str, &str, Vec<u8>) = match path.split('?').next().unwrap_or("") {
                    "/dns-query" => ("200 OK", "application/dns-message", "", dns_answer(&path)),
                    "/dns-fail" => ("500 Internal Server Error", "text/plain", "", Vec::new()),
                    "/dns-page" => ("200 OK", "text/html", "", b"<!doctype html><title>dns ok</title>ok".to_vec()),
                    "/icon-page.html" => ("200 OK", "text/html", "", b"<!doctype html><title>Icon</title><link rel=icon href=/ok.png>icon".to_vec()),
                    "/junk-page.html" => ("200 OK", "text/html", "", b"<!doctype html><title>Junk</title><link rel=icon href=/page.html>junk".to_vec()),
                    "/big-page.html" => ("200 OK", "text/html", "", b"<!doctype html><title>Big</title><link rel=icon href=/big-icon>big".to_vec()),
                    "/big-icon" => ("200 OK", "image/png", "", [PNG, &vec![0u8; 100 * 1024][..]].concat()),
                    "/x-page.html" => ("200 OK", "text/html", "", b"<!doctype html><title>Cross</title><link rel=icon id=i><script>i.href = location.protocol + '//localhost:' + location.port + '/ok.png'</script>x".to_vec()),
                    "/slow.html" => ("200 OK", "text/html", "", b"<!doctype html><title>Slow</title>slow".to_vec()),
                    "/audio.html" => ("200 OK", "text/html", "", AUDIO_HTML.as_bytes().to_vec()),
                    // P4 Task 6: a page that asks before it is left (a form being filled).
                    "/guard.html" => ("200 OK", "text/html", "", b"<!doctype html><title>Guard</title><script>addEventListener('beforeunload', (e) => e.preventDefault())</script>guard".to_vec()),
            "/media.html" => ("200 OK", "text/html", "", MEDIA_HTML.as_bytes().to_vec()),
            "/apps.html" => ("200 OK", "text/html", "", APPS_HTML.as_bytes().to_vec()),
            "/article.html" => ("200 OK", "text/html", "", ARTICLE_HTML.as_bytes().to_vec()),
            "/video.html" => ("200 OK", "text/html", "", br#"<!doctype html><title>Video</title><video id=v width=320 height=180 muted playsinline></video><canvas id=c width=32 height=18></canvas><script>const c = document.getElementById('c'), x = c.getContext('2d'); let n = 0; setInterval(() => { x.fillStyle = n++ % 2 ? '#0F1A2B' : '#F5B301'; x.fillRect(0, 0, 32, 18); }, 100); const v = document.getElementById('v'); v.srcObject = c.captureStream(10); v.addEventListener('loadedmetadata', () => { window.__ct_ready = true; }); v.play().catch(() => {});</script>"#.to_vec()),
            "/datasaver.html" => ("200 OK", "text/html", "", DATASAVER_HTML.replace("{x}", query).into_bytes()),
            "/imagebox.html" => ("200 OK", "text/html", "", IMAGEBOX_HTML.replace("{x}", query).into_bytes()),
            "/datasaver-pieces.html" => ("200 OK", "text/html", "", pieces.concat().into_bytes()),
            "/datasaver-fed.html" => ("200 OK", "text/html", "", DATASAVER_FED_HTML.replace("{x}", query).into_bytes()),
            "/datasaver-taps.html" => {
                let page = query.split('.').next().unwrap_or("");
                let body = DATASAVER_TAPS.iter().find(|(name, _)| *name == page).map_or("", |(_, body)| body);
                ("200 OK", "text/html", "", (DATASAVER_TAPS_HTML.to_string() + body).replace("{x}", query).into_bytes())
            }
            "/plays" | "/stays" => ("204 No Content", "text/plain", "", Vec::new()),
            // The same article with a video that plays by itself on the page.
            "/datasaver-article.html" => ("200 OK", "text/html", "", ARTICLE_HTML.replacen(
                "<img src=\"/ok.png\"",
                &format!("<video autoplay muted playsinline src=\"/clip.mp4?v-{query}\"></video><img src=\"/ok.png?p-{query}\""),
                1,
            ).into_bytes()),
            // WebKit plays a film only from a server that gives it in parts.
            "/clip.mp4" if range.is_empty() => ("200 OK", "video/mp4", "Accept-Ranges: bytes\r\n", CLIP.to_vec()),
            "/clip.mp4" => ("206 Partial Content", "video/mp4", &clip_range, CLIP[from..=to].to_vec()),
            "/shot.html" => ("200 OK", "text/html", "", super::page_shot::HTML.as_bytes().to_vec()),
            "/shot-slow.svg" | "/shot-back.svg" => ("200 OK", "image/svg+xml", "", super::page_shot::SLOW.to_vec()),
            "/offline.html" => ("200 OK", "text/html", "", br#"<!doctype html><title>Offline page</title><p>Saved words</p><img src="/ok.png">"#.to_vec()),
                    "/ac/" => ("200 OK", "application/json", "", br#"["q",["alpha one","alpha two"]]"#.to_vec()),
                    "/api/trending" => ("200 OK", "application/json", "", br#"{"terms":["trend a","trend b"]}"#.to_vec()),
                    "/download-toolbar.html" => ("200 OK", "text/html", "", br#"<!doctype html><title>Download</title><a id="file" href="/toolbar.bin">file</a>"#.to_vec()),
                    "/download-slow.html" => ("200 OK", "text/html", "", br#"<!doctype html><title>Download</title><a id="file" href="/slow.bin">file</a>"#.to_vec()),
                    "/slow.bin" => ("200 OK", "application/octet-stream", "Content-Disposition: attachment; filename=\"slow-check.bin\"\r\n", vec![0u8; SLOW_CHUNK * SLOW_CHUNKS]),
                    "/toolbar.bin" => ("200 OK", "application/octet-stream", "Content-Disposition: attachment; filename=\"toolbar-check.bin\"\r\n", FILE_BODY.to_vec()),
                    // P4 Task 17: a file over 20 MB and a small one, each from a page's link.
                    "/download-big.html" => ("200 OK", "text/html", "", br#"<!doctype html><title>Download</title><a id="file" href="/big.bin">big</a> <a id="other" href="/big.bin?2">other</a>"#.to_vec()),
                    "/download-small.html" => ("200 OK", "text/html", "", br#"<!doctype html><title>Download</title><a id="file" href="/small.bin">small</a>"#.to_vec()),
                    "/big.bin" => ("200 OK", "application/octet-stream", "Content-Disposition: attachment; filename=\"big-check.bin\"\r\n", vec![0u8; BIG_BYTES]),
                    "/small.bin" => ("200 OK", "application/octet-stream", "Content-Disposition: attachment; filename=\"small-check.bin\"\r\n", FILE_BODY.to_vec()),
                    "/menu.html" => ("200 OK", "text/html", "", MENU_HTML.as_bytes().to_vec()),
                    "/find.html" => ("200 OK", "text/html", "", b"<!doctype html><title>Find</title><p>alpha beta alpha <b>al</b>pha gamma</p>".to_vec()),
                    // Its title is its query (profiles: a strip of tabs to tell apart).
                    "/titled.html" => ("200 OK", "text/html", "", b"<!doctype html><title></title><link rel=icon href=/ok.png><script>document.title = location.search.slice(1)</script>titled".to_vec()),
                    "/page.html" => ("200 OK", "text/html", "", br#"<!doctype html><title>Page</title><img src="/ok.png"><img src="/ads728x90.png">"#.to_vec()),
                    // A script that a rule replaces (shield): this one says that it is the site's own.
                    "/e2e-swap.js" => ("200 OK", "text/javascript", "Access-Control-Allow-Origin: *\r\n", b"window.ctReal = 'real'".to_vec()),
                    "/ok.png" | "/ads728x90.png" => ("200 OK", "image/png", "", PNG.to_vec()),
                    "/ipc.html" => ("200 OK", "text/html", "", IPC_HTML.as_bytes().to_vec()),
                    "/fp.html" => ("200 OK", "text/html", "", FP_HTML.as_bytes().to_vec()),
                    "/fp-frame.html" => ("200 OK", "text/html", "", FP_FRAME_HTML.as_bytes().to_vec()),
                    "/fp" => ("204 No Content", "text/plain", "", Vec::new()),
                    "/act.html" => ("200 OK", "text/html", "", ACT_HTML.as_bytes().to_vec()),
                    "/act" | "/act0" | "/frame-posted" => ("204 No Content", "text/plain", "", Vec::new()),
                    "/frame-post.html" => ("200 OK", "text/html", "", FRAME_POST_HTML.as_bytes().to_vec()),
                    "/frame-posts.html" => ("200 OK", "text/html", "", FRAME_POSTS_HTML.as_bytes().to_vec()),
                    "/set-cookie" => ("200 OK", "text/html", "Set-Cookie: ct=1; Path=/\r\n", b"<title>Cookie</title>set".to_vec()),
                    "/echo-cookie" => ("200 OK", "text/html", "", b"<title>Echo</title>echo".to_vec()),
                    // View page source (P2 Task 11): the Cookie header the request had, in a
                    // comment, and a script that must stay text; /source-hop redirects there.
                    "/source-echo.html" => (
                        "200 OK",
                        "text/html; charset=utf-8",
                        "",
                        format!("<!doctype html>\n<title>Source</title>\n<!-- cookie=[{cookie}] -->\n<p class=\"x\">caf\u{e9}</p>\n<script>window.__ct_pwned=1</script>\n").into_bytes(),
                    ),
                    "/source-hop" => ("302 Found", "text/html", "Location: /source-echo.html\r\n", Vec::new()),
                    // Site settings (P3 Task 1): a script that renames the page and asks for a
                    // window without a click.
                    "/policy.html" => ("200 OK", "text/html", "", br#"<!doctype html><title>Policy</title><noscript>no script</noscript><script>document.title = 'js'; window.open('/policy-popup.html');</script>"#.to_vec()),
                    "/sitemedia.html" => ("200 OK", "text/html", "", SITEMEDIA_HTML.as_bytes().to_vec()),
                    "/signals.html" => ("200 OK", "text/html", "", SIGNALS_HTML.replace("{dnt}", &dnt).replace("{gpc}", &gpc).into_bytes()),
                    "/picker.html" => ("200 OK", "text/html", "", PICKER_HTML.as_bytes().to_vec()),
                    "/report.html" => ("200 OK", "text/html", "Set-Cookie: rp_a=one; Path=/\r\nSet-Cookie: rp_b=two; Path=/\r\n", REPORT_HTML.as_bytes().to_vec()),
                    "/signals-frame.html" => ("200 OK", "text/html", "", SIGNALS_FRAME_HTML.as_bytes().to_vec()),
                    "/sitemedia-frame.html" => ("200 OK", "text/html", "", SITEMEDIA_FRAME_HTML.as_bytes().to_vec()),
                    "/policy-popup.html" => ("200 OK", "text/html", "", b"<!doctype html><title>Popup</title>popup".to_vec()),
                    "/ipc" => ("204 No Content", "text/plain", "", Vec::new()),
                    "/cosmetic.html" => ("200 OK", "text/html", "", COSMETIC_HTML.as_bytes().to_vec()),
                    "/scripts.html" => ("200 OK", "text/html", "", SCRIPTS_HTML.as_bytes().to_vec()),
                    // A redirect to another origin: the page's fallback script asks for its rules.
                    "/to-local" => ("302 Found", "text/html", &to_local, Vec::new()),
                    // A filter list of two rules (Task 5 of the week 34 plan).
                    "/list.txt" => (
                        "200 OK",
                        "text/plain",
                        "ETag: \"e2e-1\"\r\n",
                        b"! Title: CTBrowser e2e list\n||e2e-list-a.example^\n||e2e-list-b.example^\n".to_vec(),
                    ),
                    "/frames.html" => ("200 OK", "text/html", "", FRAMES_HTML.as_bytes().to_vec()),
                    "/popup.html" => ("200 OK", "text/html", "", POPUP_HTML.as_bytes().to_vec()),
                    "/e2e-blocked.html" => ("200 OK", "text/html", "", b"<title>Blocked</title>opened".to_vec()),
                    "/download.html" => ("200 OK", "text/html", "", DOWNLOAD_HTML.as_bytes().to_vec()),
                    "/file.bin" => ("200 OK", "application/octet-stream", "Content-Disposition: attachment; filename=\"file.bin\"\r\n", FILE_BODY.to_vec()),
                    "/cos" | "/frame" => ("204 No Content", "text/plain", "", Vec::new()),
                    // HTTP sign-in (P2 Task 6): /auth takes ct:pw; /auth2 takes nothing (a realm
                    // of its own, so a sign-in kept for /auth is not reused there).
                    "/auth" if authorization == "Basic Y3Q6cHc=" => ("200 OK", "text/html", "", b"<!doctype html><title>Auth</title>signed in".to_vec()),
                    "/auth" => ("401 Unauthorized", "text/html", "WWW-Authenticate: Basic realm=\"ct\"\r\n", b"<!doctype html><title>401</title>needs sign-in".to_vec()),
                    "/auth2" => ("401 Unauthorized", "text/html", "WWW-Authenticate: Basic realm=\"ct2\"\r\n", b"<!doctype html><title>401</title>needs sign-in".to_vec()),
                    // Status pages (P2 Task 4): error statuses with and without a page of their own.
                    "/missing-empty" => ("404 Not Found", "text/html", "", Vec::new()),
                    "/missing-own" => ("404 Not Found", "text/html", "", b"<!doctype html><title>Gone</title><p>Our own page</p>".to_vec()),
                    "/error-empty" => ("500 Internal Server Error", "text/html", "", Vec::new()),
                    "/status.bin" => ("200 OK", "application/octet-stream", "Content-Disposition: attachment; filename=\"status-check.bin\"\r\n", FILE_BODY.to_vec()),
                    "/loop" => ("302 Found", "text/html", "Location: /loop\r\n", Vec::new()),
                    _ => ("404 Not Found", "text/plain", "", b"not found".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{extra}Connection: close\r\n\r\n",
                    body.len()
                );
                let mut out = &stream;
                if head_only {
                    let _ = out.write_all(head.as_bytes());
                    return;
                }
                if path.starts_with("/slow.bin") {
                    // A download that grows over 4 s, so the downloads panel shows its progress;
                    // with `long` in the query over 12 s, for checks that act while it runs.
                    let pause = if path.contains("long") { 750 } else { 250 };
                    let _ = out.write_all(head.as_bytes());
                    for chunk in body.chunks(SLOW_CHUNK) {
                        if out.write_all(chunk).and_then(|_| out.flush()).is_err() {
                            return;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(pause));
                    }
                    return;
                }
                if path.starts_with("/datasaver-pieces.html") {
                    let _ = out.write_all(head.as_bytes());
                    for piece in &pieces {
                        let _ = out.write_all(piece.as_bytes()).and_then(|_| out.flush());
                        std::thread::sleep(std::time::Duration::from_millis(300));
                    }
                    return;
                }
                let _ = out
                    .write_all(head.as_bytes())
                    .and_then(|_| out.write_all(&body));
            });
        }
    });
    (port, log)
}
