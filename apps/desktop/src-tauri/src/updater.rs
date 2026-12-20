//! Filter list updates (docs/superpowers/plans/2026-12-09-desktop-screens.md, Task 5; Android
//! FilterUpdateCoordinator): the core says what is due and checks what comes back; this module only
//! moves bytes through the OS's HTTP (fetch.rs). One update at a time: a second request waits for
//! the running one and gets its result.
use std::sync::{Condvar, Mutex};

use ct_core::domain::model::{ApplyOutcome, FetchPlan};
use serde::Serialize;
use tauri::{AppHandle, Emitter, EventTarget, Manager};

use crate::fetch::{self, Response};
use crate::{Shell, main_thread, window};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Report {
    pub updated: u32,
    pub failed: u32,
}

/// The GET the update uses (fetch::get in the app, a fake in tests).
pub type Get<'a> = &'a dyn Fn(&str, &[(&str, &str)]) -> Result<Response, String>;

fn err(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
}

/// Every due list (every enabled one with `force`; with the data saver on, only those never
/// fetched), then one engine rebuild if any changed.
pub fn update(force: bool, get: Get) -> Result<Report, String> {
    let plans =
        ct_core::api::filters::plan_update(force, crate::network_cost::expensive()).map_err(err)?;
    let mut report = Report::default();
    for plan in &plans {
        match one(plan, get) {
            Ok(true) => report.updated += 1,
            Ok(false) => {}
            Err(e) => {
                eprintln!("filters {}: {e}", plan.id);
                report.failed += 1;
            }
        }
    }
    if report.updated > 0 {
        ct_core::api::filters::rebuild_engine().map_err(err)?;
    }
    Ok(report)
}

/// One list and its `!#include` files; true when the list changed. A list that cannot be reached
/// is recorded by the core as `HTTP 0` (its `last_error`).
fn one(plan: &FetchPlan, get: Get) -> Result<bool, String> {
    let mut headers = Vec::new();
    if let Some(v) = &plan.if_none_match {
        headers.push(("If-None-Match", v.as_str()));
    }
    if let Some(v) = &plan.if_modified_since {
        headers.push(("If-Modified-Since", v.as_str()));
    }
    let res = match get(&plan.url, &headers) {
        Ok(r) => r,
        Err(e) => {
            let _ = ct_core::api::filters::apply_list(plan.id.clone(), 0, Vec::new(), None, None);
            return Err(e);
        }
    };
    let mut outcome = ct_core::api::filters::apply_list(
        plan.id.clone(),
        res.status,
        res.body,
        res.etag,
        res.last_modified,
    )
    .map_err(err)?;
    while let ApplyOutcome::NeedsIncludes { urls } = outcome {
        outcome = ApplyOutcome::NotModified;
        for url in urls {
            let body = get(&url, &[])?.body;
            outcome =
                ct_core::api::filters::apply_include(plan.id.clone(), url, body).map_err(err)?;
        }
    }
    match outcome {
        ApplyOutcome::Updated { .. } => Ok(true),
        ApplyOutcome::NotModified => Ok(false),
        ApplyOutcome::Rejected { reason } => Err(reason),
        ApplyOutcome::NeedsIncludes { .. } => Ok(false),
    }
}

/// How often the open app looks for due lists (docs/superpowers/specs/2026-12-19-five-features-design.md §2).
pub const PERIOD: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);

/// Whether an update runs, and the last one's result.
static STATE: Mutex<(bool, Option<Result<Report, String>>)> = Mutex::new((false, None));
static DONE: Condvar = Condvar::new();

/// Whether an update runs now.
pub fn running() -> bool {
    STATE.lock().unwrap().0
}

/// Runs an update off the main thread, then hands the new lists to the engine and tells every
/// window's chrome (`filters-changed`). While one runs, this waits for it and returns its result.
pub fn run(app: &AppHandle, force: bool) -> Result<Report, String> {
    {
        let mut state = STATE.lock().unwrap();
        if state.0 {
            while state.0 {
                state = DONE.wait(state).unwrap();
            }
            return state.1.clone().unwrap_or(Ok(Report::default()));
        }
        state.0 = true;
    }
    // e2e: https://e2e.test/ is the fixture server; the real lists' hosts are reached only by the
    // store screenshots (`shots`).
    #[cfg(feature = "e2e")]
    let get = |url: &str, h: &[(&str, &str)]| match (
        url.strip_prefix("https://e2e.test/"),
        crate::e2e::fixture_base(),
    ) {
        (Some(path), Some(base)) => fetch::get(&format!("{base}/{path}"), h),
        _ if crate::e2e::online() => fetch::get(url, h),
        _ => Err("e2e: offline".to_string()),
    };
    #[cfg(not(feature = "e2e"))]
    let get = fetch::get;
    let result = update(force, &get).and_then(|report| {
        if report.updated > 0 {
            refresh(app)?;
        }
        Ok(report)
    });
    {
        let mut state = STATE.lock().unwrap();
        *state = (false, Some(result.clone()));
        DONE.notify_all();
    }
    changed(app, result.as_ref().ok().copied().unwrap_or_default());
    result
}

/// The engine loads the core's current lists (for the next page each tab opens).
pub fn refresh(app: &AppHandle) -> Result<(), String> {
    let dir = crate::core::dir().ok_or("the core has not started")?;
    main_thread::on_main(app, move |a| a.state::<Shell>().engine.refresh(&dir))?
}

/// Every window's chrome hears that the lists changed.
pub fn changed(app: &AppHandle, report: Report) {
    let windows = main_thread::on_main(app, |a| a.state::<crate::tabs::Tabs>().windows());
    for n in windows.unwrap_or_default() {
        let _ = app.emit_to(
            EventTarget::webview(window::chrome(n)),
            "filters-changed",
            report,
        );
    }
}
