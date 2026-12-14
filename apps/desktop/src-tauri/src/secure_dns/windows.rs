//! Windows: WebView2 takes its proxy as a browser argument when its environment starts, and every
//! webview on one data folder must start with the same arguments. So whether pages go through the
//! Secure DNS proxy is decided once per run, from a marker file the last run wrote
//! (`<data>/secure-dns`); a change applies at the next start (`secure_dns_next_start`). Turning
//! Secure DNS off works at once: the proxy then passes names to the system's DNS. The proxy's 407
//! is answered in `BasicAuthenticationRequested`.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// wry's own arguments (no mini menu, no SmartScreen), which a custom set would otherwise drop.
const WRY_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";

/// The marker in the data folder: present while Secure DNS is on (its choice and strictness).
fn marker(data: &Path) -> PathBuf {
    data.join("secure-dns")
}

/// The proxy's port when this run's webviews go through it (decided at the first webview).
static STARTED: OnceLock<Option<u16>> = OnceLock::new();

/// The browser arguments of every webview in this run.
pub fn browser_args(data: &Path) -> String {
    let port = *STARTED.get_or_init(|| {
        let text = std::fs::read_to_string(marker(data)).ok()?;
        let mut lines = text.lines();
        let choice = lines.next()?.trim().to_string();
        let strict = lines.next().is_some_and(|l| l.trim() == "strict");
        super::apply(&choice, strict)
    });
    match port {
        Some(p) => format!("{WRY_ARGS} --proxy-server=https=127.0.0.1:{p}"),
        None => WRY_ARGS.to_string(),
    }
}

/// Settings changed: the next run starts as they say now.
pub fn remember(data: &Path, choice: &str, strict: bool) {
    let path = marker(data);
    let _ = if super::urls_for(choice).is_some() {
        std::fs::write(
            path,
            format!("{choice}\n{}\n", if strict { "strict" } else { "" }),
        )
    } else {
        std::fs::remove_file(path)
    };
}

/// Secure DNS is on but this run's webviews started without the proxy.
pub fn needs_restart() -> bool {
    super::active() && STARTED.get().copied().flatten().is_none()
}

/// The proxy's 407 for page webview `core`: the run's credentials, as `user`.
pub fn answer_proxy(
    core: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    incognito: bool,
) {
    use webview2_com::BasicAuthenticationRequestedEventHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_10;
    use windows_core::{HSTRING, Interface, PWSTR};
    let Ok(core) = core.cast::<ICoreWebView2_10>() else {
        return;
    };
    let user = if incognito {
        super::USER_INCOGNITO
    } else {
        super::USER_NORMAL
    };
    let handler = BasicAuthenticationRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        unsafe {
            let mut challenge = PWSTR::null();
            args.Challenge(&mut challenge)?;
            if !webview2_com::take_pwstr(challenge).contains(super::REALM) {
                return Ok(());
            }
            let response = args.Response()?;
            response.SetUserName(&HSTRING::from(user))?;
            response.SetPassword(&HSTRING::from(super::token()))?;
        }
        Ok(())
    }));
    let mut token = 0i64;
    if let Err(e) = unsafe { core.add_BasicAuthenticationRequested(&handler, &mut token) } {
        eprintln!("Secure DNS credentials: {e}");
    }
}
