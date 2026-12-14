//! CTBrowser desktop spike (gate G-DESKTOP, docs/decisions/2026-12-07-desktop-tauri.md §4): one
//! window, the chrome webview on top, a page webview per tab, ct_core in process.
mod engine;
mod fixture;
mod measure;
mod tabs;

use std::sync::Arc;

use tauri::webview::WebviewBuilder;
use tauri::{LogicalPosition, LogicalSize, Manager, State, WebviewUrl, WindowEvent};

use ct_core::domain::model::{CoreConfig, Flavor};
use tabs::{Tabs, CHROME_H};

#[tauri::command]
fn ct_call(method: String, args: String) -> String {
    ct_core::platform::dispatch::call(&method, &args)
}

// Async: on Windows a webview made from a synchronous command deadlocks (docs.rs Window::add_child).
#[tauri::command]
async fn open_tab(app: tauri::AppHandle, url: String) -> Result<String, String> {
    measure::on_main(&app, move |a| a.state::<Arc<Tabs>>().open(&url, false)).map_err(|e| e.to_string())
}

#[tauri::command]
async fn activate_tab(tabs: State<'_, Arc<Tabs>>, label: String) -> Result<(), String> {
    tabs.activate(&label);
    Ok(())
}

#[tauri::command]
async fn close_tab(tabs: State<'_, Arc<Tabs>>, label: String) -> Result<(), String> {
    tabs.close(&label);
    Ok(())
}

/// The core on a fresh folder, My filters with the rule the fixture's ad matches, and its engine.
fn start_core() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ct-spike-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("core dir");
    ct_core::api::init::init_core(CoreConfig {
        data_dir: dir.to_string_lossy().into_owned(),
        flavor: Flavor::Dev,
        locale: "en".into(),
        country: String::new(),
        total_ram_mb: 8192,
        utc_offset_minutes: 0,
    })
    .expect("core init");
    let call = |m: &str, a: serde_json::Value| ct_core::platform::dispatch::call(m, &a.to_string());
    call("adblock.setMyFilters", serde_json::json!({"text": "/ads728x90.\n"}));
    call("adblock.loadEngine", serde_json::json!({}));
    dir
}

fn tabs_for_cold(app: &tauri::App) -> Arc<Tabs> {
    app.state::<Arc<Tabs>>().inner().clone()
}

fn main() {
    let started = std::time::Instant::now();
    let mode = std::env::var("CT_SPIKE").unwrap_or_default();
    // The baseline is a plain page webview: no core, no engine, no chrome (gate 3).
    let core_dir = if mode == "baseline" { std::env::temp_dir() } else { start_core() };
    let (port, log) = fixture::serve();
    let base = format!("http://127.0.0.1:{port}");
    eprintln!("fixture {base}, core {}", core_dir.display());

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ct_call, open_tab, activate_tab, close_tab])
        .setup(move |app| {
            let window = tauri::window::WindowBuilder::new(app, "main")
                .title("CTBrowser spike")
                .inner_size(1280.0, 800.0)
                .build()?;
            if mode != "baseline" {
                window.add_child(
                    WebviewBuilder::new("chrome", WebviewUrl::App("index.html".into())),
                    LogicalPosition::new(0.0, 0.0),
                    LogicalSize::new(1280.0, CHROME_H),
                )?;
            }
            let engine = engine::engine();
            engine.prepare(&core_dir).map_err(|e| format!("engine: {e}"))?;
            let tabs = Arc::new(Tabs::new(app.handle().clone(), engine));
            app.manage(tabs.clone());
            window.on_window_event(move |e| {
                if let WindowEvent::Resized(_) = e {
                    tabs.relayout();
                }
            });
            let handle = app.handle().clone();
            if mode == "cold" {
                // Gate 4, one run: from main() to the first finished page, then quit.
                *tabs_for_cold(app).on_loaded.lock().unwrap() = Some(Arc::new(move |_, _| {
                    measure::report(serde_json::json!({"cold_ms": started.elapsed().as_millis() as u64}));
                    std::process::exit(0);
                }));
                let url = format!("{base}/page.html");
                let cold = handle.clone();
                std::thread::spawn(move || {
                    while !measure::on_main(&cold, |a| a.state::<Arc<Tabs>>().engine_ready()) {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                    let _ = measure::on_main(&cold, move |a| a.state::<Arc<Tabs>>().open(&url, false));
                });
                return Ok(());
            }
            match mode.as_str() {
                "measure" => {
                    std::thread::spawn(move || measure::measure(handle, base, log));
                }
                "baseline" => {
                    std::thread::spawn(move || measure::ram(handle, "baseline"));
                }
                "ram" => {
                    std::thread::spawn(move || measure::ram(handle, "ram"));
                }
                "chrome" => {
                    std::thread::spawn(move || measure::chrome(handle, base, log));
                }
                "block" => {
                    std::thread::spawn(move || measure::block(handle, base, log));
                }
                "ipc" => {
                    std::thread::spawn(move || measure::ipc(handle, base, log));
                }
                _ => {}
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("tauri run");
}
