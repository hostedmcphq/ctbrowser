//! Windows: every request of a tab goes through the core's engine (`check_request`, the path
//! Android's shouldInterceptRequest takes, ADR-16 budget); a blocked one gets an empty 403 before
//! it reaches the network. WebView2 has no content blocker JSON.
use std::path::Path;

use ct_core::domain::model::{RequestInfo, Verdict};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
};
use webview2_com::{take_pwstr, WebResourceRequestedEventHandler};
use windows_core::{HSTRING, PCWSTR, PWSTR};

use super::Engine;

#[derive(Default)]
pub struct WinEngine;

impl Engine for WinEngine {
    /// The core's engine is already loaded (`adblock.loadEngine` at start).
    fn prepare(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }

    fn install(&self, webview: &tauri::Webview) -> Result<(), String> {
        webview
            .with_webview(|platform| unsafe {
                let environment = platform.environment();
                let Ok(core) = platform.controller().CoreWebView2() else {
                    eprintln!("no CoreWebView2");
                    return;
                };
                let all = HSTRING::from("*");
                if let Err(e) = core.AddWebResourceRequestedFilter(PCWSTR(all.as_ptr()), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL) {
                    eprintln!("filter: {e}");
                    return;
                }
                let page: ICoreWebView2 = core.clone();
                let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                    args.ResourceContext(&mut context)?;
                    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                        return Ok(()); // navigations are the core's check_navigation, not this
                    }
                    let mut uri = PWSTR::null();
                    args.Request()?.Uri(&mut uri)?;
                    let mut source = PWSTR::null();
                    page.Source(&mut source)?;
                    let request = RequestInfo { url: take_pwstr(uri), source_url: take_pwstr(source), is_main_frame: false, accept: None, tab_id: 0 };
                    if matches!(ct_core::api::adblock::check_request(request), Verdict::Block) {
                        let reason = HSTRING::from("Blocked");
                        let headers = HSTRING::from("");
                        let response = environment.CreateWebResourceResponse(None, 403, PCWSTR(reason.as_ptr()), PCWSTR(headers.as_ptr()))?;
                        args.SetResponse(&response)?;
                    }
                    Ok(())
                }));
                let mut token = 0i64;
                if let Err(e) = core.add_WebResourceRequested(&handler, &mut token) {
                    eprintln!("handler: {e}");
                }
            })
            .map_err(|e| e.to_string())
    }
}
