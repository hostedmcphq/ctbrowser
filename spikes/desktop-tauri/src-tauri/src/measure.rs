//! Gate runs (`CT_SPIKE=<mode>`), each printing `CT_SPIKE {json}` lines and then quitting.
//! They run on a worker thread; anything that touches webviews goes to the main thread.
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::fixture::Log;
use crate::tabs::Tabs;

pub fn report(v: Value) {
    println!("CT_SPIKE {v}");
}

/// Runs `f` on the main thread and waits for its answer.
pub fn on_main<T: Send + 'static>(app: &AppHandle, f: impl FnOnce(&AppHandle) -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(f(&handle));
    })
    .expect("main thread");
    rx.recv().expect("main thread answer")
}

fn tabs(app: &AppHandle) -> Arc<Tabs> {
    app.state::<Arc<Tabs>>().inner().clone()
}

fn seen(log: &Log, needle: &str) -> Vec<String> {
    log.lock().unwrap().iter().filter(|l| l.contains(needle)).cloned().collect()
}

/// Review Focus: a page that tries the app's IPC must be refused (`/ipc?ok=0`).
pub fn ipc(app: AppHandle, base: String, log: Log) {
    std::thread::sleep(Duration::from_secs(2));
    let url = format!("{base}/ipc.html");
    on_main(&app, move |a| tabs(a).open(&url, false)).expect("open tab");
    std::thread::sleep(Duration::from_secs(6));
    let answers = seen(&log, "/ipc?");
    let pass = !answers.is_empty() && answers.iter().all(|l| l.contains("ok=0"));
    report(json!({"check": "ipc", "pass": pass, "seen": answers}));
    app.exit(if pass { 0 } else { 1 });
}

/// Plan Task 2 Step 2: the chrome reaches the core (`ct_call`) and opens a tab (`open_tab`).
pub fn chrome(app: AppHandle, base: String, log: Log) {
    std::thread::sleep(Duration::from_secs(2));
    let js = format!(
        "const i=window.__TAURI_INTERNALS__;\
         i.invoke('ct_call',{{method:'adblock.engineStatus',args:'{{}}'}}).then(r=>fetch('{base}/ipc?chrome='+(JSON.parse(r).ok?1:0)));\
         i.invoke('open_tab',{{url:'{base}/page.html'}});"
    );
    on_main(&app, move |a| a.get_webview("chrome").expect("chrome").eval(js)).expect("eval");
    std::thread::sleep(Duration::from_secs(5));
    let core = seen(&log, "/ipc?chrome=1");
    let page = seen(&log, "/page.html");
    let open = on_main(&app, |a| tabs(a).labels().len());
    let pass = !core.is_empty() && !page.is_empty() && open == 1;
    report(json!({"check": "chrome", "pass": pass, "core": core, "page": page, "tabs": open}));
    app.exit(if pass { 0 } else { 1 });
}

/// Gate 1: the first page of a new tab loads without the request the filters block.
pub fn block(app: AppHandle, base: String, log: Log) {
    for _ in 0..120 {
        if on_main(&app, |a| tabs(a).engine_ready()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let url = format!("{base}/page.html");
    on_main(&app, move |a| tabs(a).open(&url, false)).expect("open tab");
    std::thread::sleep(Duration::from_secs(5));
    let (page, ok, ad) = (seen(&log, "/page.html"), seen(&log, "/ok.png"), seen(&log, "/ads728x90.png"));
    let pass = !page.is_empty() && !ok.is_empty() && ad.is_empty();
    report(json!({"gate": 1, "check": "block", "pass": pass, "page": page.len(), "ok": ok.len(), "ad": ad.len()}));
    app.exit(if pass { 0 } else { 1 });
}

/// Resident memory (KB) of this process plus every WebKit/WebView helper process on the machine.
/// Taken before and after opening tabs in the same run, so helpers of other apps cancel out
/// as long as they stay idle (docs/decisions/2026-12-07-desktop-tauri.md §4, gate 3).
fn rss_kb() -> u64 {
    let me = std::process::id();
    let out = std::process::Command::new("ps").args(["-axo", "pid=,rss=,comm="]).output().expect("ps");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let (pid, rss) = (it.next()?.parse::<u32>().ok()?, it.next()?.parse::<u64>().ok()?);
            let comm = it.collect::<Vec<_>>().join(" ");
            let helper = comm.contains("com.apple.WebKit") || comm.contains("WebKitWebProcess")
                || comm.contains("WebKitNetworkProcess") || comm.contains("msedgewebview2");
            (pid == me || helper).then_some(rss)
        })
        .sum()
}

/// Linux: proportional set size (Pss, shared pages split between their users) of this app and its
/// WebKit processes, from /proc. The container runs nothing else.
#[cfg(target_os = "linux")]
fn footprint_kb() -> u64 {
    let mut total = 0;
    for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let pid = entry.file_name();
        if !pid.to_string_lossy().chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let comm = std::fs::read_to_string(entry.path().join("comm")).unwrap_or_default();
        if !(comm.starts_with("ct-desktop-spik") || comm.starts_with("WebKit")) {
            continue;
        }
        let rollup = std::fs::read_to_string(entry.path().join("smaps_rollup")).unwrap_or_default();
        total += rollup.lines().find_map(|l| l.strip_prefix("Pss:")).and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok()).unwrap_or(0);
    }
    total
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn footprint_kb() -> u64 {
    0
}

/// macOS: physical memory (KB) as `top` shows it (MEM: the phys footprint, without shared clean
/// pages), for the same processes as [`rss_kb`].
#[cfg(target_os = "macos")]
fn footprint_kb() -> u64 {
    let me = std::process::id();
    let out = std::process::Command::new("top").args(["-l", "1", "-stats", "pid,mem,command"]).output();
    let Ok(out) = out else { return 0 };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let pid = it.next()?.parse::<u32>().ok()?;
            let mem = it.next()?;
            let comm = it.collect::<Vec<_>>().join(" ");
            let helper = comm.contains("com.apple.WebK");
            if pid != me && !helper {
                return None;
            }
            let (num, unit) = mem.trim_end_matches(['+', '-']).split_at(mem.trim_end_matches(['+', '-']).len() - 1);
            let n: f64 = num.parse().ok()?;
            Some(match unit { "K" => n, "M" => n * 1024.0, "G" => n * 1048576.0, "B" => n / 1024.0, _ => return None } as u64)
        })
        .sum()
}

const DEMO: [&str; 4] = ["", "weather", "bakeries", "football"];

/// Gate 3 for one mode: memory per tab with 10 demo tabs, after 10 s.
fn per_tab_kb(app: &AppHandle) -> (u64, u64, u64) {
    let (before, before_fp) = (rss_kb(), footprint_kb());
    for n in 0..10 {
        let url = format!("https://riverside-daily.pages.dev/{}", DEMO[n % DEMO.len()]);
        on_main(app, move |a| tabs(a).open(&url, false)).expect("open demo tab");
        std::thread::sleep(Duration::from_millis(300));
    }
    std::thread::sleep(Duration::from_secs(10));
    let (after, after_fp) = (rss_kb(), footprint_kb());
    (after.saturating_sub(before) / 10, after_fp.saturating_sub(before_fp) / 10, after)
}

/// Gate 3 in a fresh process: `baseline` (plain webviews) or `ram` (chrome, core and engine).
pub fn ram(app: AppHandle, mode: &'static str) {
    for _ in 0..120 {
        if on_main(&app, |a| tabs(a).engine_ready()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    std::thread::sleep(Duration::from_secs(2));
    let (per_tab, fp_per_tab, total) = per_tab_kb(&app);
    report(json!({"gate": 3, "mode": mode, "rss_per_tab_kb": per_tab, "footprint_per_tab_kb": fp_per_tab, "rss_total_kb": total}));
    app.exit(0);
}

/// Gates 2, 3 and 4, and the Review Focus checks for incognito cookies and resizing.
pub fn measure(app: AppHandle, base: String, log: Log) {
    for _ in 0..120 {
        if on_main(&app, |a| tabs(a).engine_ready()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    // Gate 2: 20 tabs opened, each shown, all closed; three times. Webviews follow the tabs.
    let mut gate2 = true;
    for round in 0..3 {
        for _ in 0..20 {
            let url = format!("{base}/page.html");
            on_main(&app, move |a| tabs(a).open(&url, false)).expect("open");
        }
        for label in on_main(&app, |a| tabs(a).labels()) {
            on_main(&app, move |a| tabs(a).activate(&label));
        }
        let (labels, views) = on_main(&app, |a| (tabs(a).labels().len(), a.get_window("main").unwrap().webviews().len() - 1));
        gate2 &= labels == 20 && views == 20;
        for label in on_main(&app, |a| tabs(a).labels()) {
            on_main(&app, move |a| tabs(a).close(&label));
        }
        std::thread::sleep(Duration::from_millis(500));
        let left = on_main(&app, |a| (tabs(a).labels().len(), a.get_window("main").unwrap().webviews().len() - 1));
        gate2 &= left == (0, 0);
        report(json!({"gate": 2, "round": round + 1, "tabs": labels, "webviews": views, "left": [left.0, left.1]}));
    }
    report(json!({"gate": 2, "pass": gate2}));

    // Review Focus: an incognito tab carries none of a normal tab's cookies.
    for (path, incognito) in [("/set-cookie", false), ("/echo-cookie", false), ("/echo-cookie", true)] {
        let url = format!("{base}{path}");
        on_main(&app, move |a| tabs(a).open(&url, incognito)).expect("open");
        std::thread::sleep(Duration::from_secs(2));
    }
    let echoes = seen(&log, "/echo-cookie");
    let cookie_ok = echoes.len() == 2 && echoes[0].ends_with("cookie=ct=1") && echoes[1].ends_with("cookie=");
    report(json!({"check": "incognito-cookie", "pass": cookie_ok, "seen": echoes}));

    // Review Focus: after a resize the active tab sits under the chrome and fills the rest.
    let bounds = on_main(&app, |a| {
        let w = a.get_window("main").unwrap();
        let _ = w.set_size(tauri::LogicalSize::new(900.0, 700.0));
        w.scale_factor().unwrap_or(1.0)
    });
    std::thread::sleep(Duration::from_secs(1));
    let (y, h) = on_main(&app, move |a| {
        let label = tabs(a).labels().last().cloned().unwrap();
        let wv = a.get_webview(&label).unwrap();
        (wv.position().map(|p| p.y as f64 / bounds).unwrap_or(-1.0), wv.size().map(|s| s.height as f64 / bounds).unwrap_or(-1.0))
    });
    report(json!({"check": "resize", "pass": (y - 80.0).abs() < 1.5 && (h - 620.0).abs() < 1.5, "y": y, "height": h}));
    for label in on_main(&app, |a| tabs(a).labels()) {
        on_main(&app, move |a| tabs(a).close(&label));
    }


    // Gate 4: cold start to the first finished page, five fresh processes, median.
    let exe = std::env::current_exe().expect("exe");
    let mut runs: Vec<u64> = (0..5)
        .filter_map(|_| {
            let out = std::process::Command::new(&exe).env("CT_SPIKE", "cold").output().ok()?;
            let text = String::from_utf8_lossy(&out.stdout).to_string();
            let line = text.lines().find(|l| l.starts_with("CT_SPIKE "))?;
            serde_json::from_str::<Value>(&line[9..]).ok()?["cold_ms"].as_u64()
        })
        .collect();
    runs.sort_unstable();
    let median = runs.get(runs.len() / 2).copied();
    report(json!({"gate": 4, "runs_ms": runs, "median_ms": median, "pass": runs.len() == 5 && median.is_some_and(|m| m <= 1000)}));
    app.exit(0);
}
