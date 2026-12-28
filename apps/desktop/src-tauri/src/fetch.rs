//! A plain HTTP GET through the OS's own client, for the filter lists (docs/superpowers/plans/
//! 2026-12-09-desktop-screens.md, Task 5): NSURLSession on macOS, libsoup on Linux (WebKitGTK's
//! own), WinHTTP on Windows. No crate of its own: the app ships no HTTP stack. Blocking; call it off
//! the main thread. No cookies, no cache, 30 s per request (`get_within` for another limit: DNS
//! over HTTPS waits 4 s). While Secure DNS is on, https requests go through its proxy and answer
//! its 407 (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 5); the token never travels
//! as a header to a site.
use std::time::Duration;

/// What came back.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    /// A redirect's target, as the server wrote it (only seen when redirects are not followed).
    pub location: Option<String>,
    pub content_type: Option<String>,
    /// The size the server gives (`Content-Length`), for a HEAD request.
    pub content_length: Option<u64>,
}

pub const TIMEOUT: Duration = Duration::from_secs(30);

/// GET `url` with `headers` (name, value).
pub fn get(url: &str, headers: &[(&str, &str)]) -> Result<Response, String> {
    get_within(url, headers, TIMEOUT)
}

/// GET with no more than `timeout` of silence from the server.
pub fn get_within(
    url: &str,
    headers: &[(&str, &str)],
    timeout: Duration,
) -> Result<Response, String> {
    get_via(url, headers, timeout, crate::secure_dns::port())
}

/// GET through the Secure DNS proxy on 127.0.0.1:`proxy` (https only), or straight out.
pub fn get_via(
    url: &str,
    headers: &[(&str, &str)],
    timeout: Duration,
    proxy: Option<u16>,
) -> Result<Response, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(format!("{url}: not a web address"));
    }
    let proxy = proxy.filter(|_| url.starts_with("https://"));
    os::get("GET", url, headers, timeout, proxy, true)
}

/// HEAD `url` (redirects followed, 10 s), for the size a download will have (wifi_wait.rs).
/// Through Secure DNS like every request.
pub fn head(url: &str) -> Result<Response, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(format!("{url}: not a web address"));
    }
    let proxy = crate::secure_dns::port().filter(|_| url.starts_with("https://"));
    os::get("HEAD", url, &[], Duration::from_secs(10), proxy, true)
}

/// The most of a page's source View page source shows (Android `Http.fetchText`, 2 MB).
pub const SOURCE_LIMIT: usize = 2 << 20;

/// A page's source as the site sends it, and whether it was cut at [`SOURCE_LIMIT`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Source {
    pub text: String,
    pub truncated: bool,
}

/// The page at `url` for View page source (Android `Http.fetchText`): redirects are followed here,
/// at most 10, so each hop gets the Cookie header `cookie_for` gives for its own address and a
/// site's cookies never travel to another. Through Secure DNS like every request. Only an answer
/// of 200 in a text type is taken; the whole answer is read, then cut.
pub fn page(
    url: &str,
    headers: &[(&str, &str)],
    cookie_for: impl Fn(&str) -> Option<String>,
) -> Result<Source, String> {
    let mut at = url.to_string();
    for _ in 0..10 {
        if !(at.starts_with("https://") || at.starts_with("http://")) {
            return Err(format!("{at}: not a web address"));
        }
        let cookie = cookie_for(&at);
        let mut sent: Vec<(&str, &str)> = headers.to_vec();
        if let Some(c) = cookie.as_deref() {
            sent.push(("Cookie", c));
        }
        let proxy = crate::secure_dns::port().filter(|_| at.starts_with("https://"));
        let r = os::get("GET", &at, &sent, TIMEOUT, proxy, false)?;
        if (300..400).contains(&r.status) {
            let next = r
                .location
                .as_deref()
                .and_then(|l| url::Url::parse(&at).ok()?.join(l).ok())
                .ok_or(format!("{at}: HTTP {} with nowhere to go", r.status))?;
            at = next.to_string();
            continue;
        }
        if r.status != 200 {
            return Err(format!("{at}: HTTP {}", r.status));
        }
        // No Content-Type: text unless a NUL shows up early (Android).
        if !textual(r.content_type.as_deref())
            || (r.content_type.is_none() && r.body.iter().take(512).any(|b| *b == 0))
        {
            return Err(format!("{at}: not text"));
        }
        let (text, truncated) = source_text(&r.body, SOURCE_LIMIT);
        return Ok(Source { text, truncated });
    }
    Err(format!("{url}: too many redirects"))
}

/// A Cookie header from a page's cookies (name, value); None when none can be sent. A name must
/// be an HTTP token and a value must hold no `;` and no control character (a line break is one),
/// so nothing a page stored can add a header or another cookie.
pub fn cookie_header(pairs: &[(String, String)]) -> Option<String> {
    let token = |n: &str| {
        !n.is_empty()
            && n.bytes()
                .all(|b| b.is_ascii_graphic() && !b"()<>@,;:\\\"/[]?={}".contains(&b))
    };
    let fine = |v: &str| !v.chars().any(|c| c == ';' || c.is_control());
    let joined: Vec<String> = pairs
        .iter()
        .filter(|(n, v)| token(n) && fine(v))
        .map(|(n, v)| format!("{n}={v}"))
        .collect();
    (!joined.is_empty()).then(|| joined.join("; "))
}

/// The text of a source's `bytes`, at most `limit` of them: UTF-8 when it is (a character the cut
/// split is left out), else Latin-1, with line ends made `\n`; and whether it was cut.
pub fn source_text(bytes: &[u8], limit: usize) -> (String, bool) {
    let cut = bytes.len() > limit;
    let head = &bytes[..bytes.len().min(limit)];
    let text = match std::str::from_utf8(head) {
        Ok(s) => s.to_string(),
        Err(e) if cut && e.error_len().is_none() => {
            String::from_utf8_lossy(&head[..e.valid_up_to()]).into_owned()
        }
        Err(_) => head.iter().map(|&b| char::from(b)).collect(),
    };
    (text.replace("\r\n", "\n").replace('\r', "\n"), cut)
}

/// A Content-Type View page source shows (Android `Http.textual`); none at all counts as text.
pub fn textual(content_type: Option<&str>) -> bool {
    let Some(t) = content_type else {
        return true;
    };
    let mime = t
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    mime.starts_with("text/")
        || mime.ends_with("+xml")
        || mime.ends_with("+json")
        || [
            "application/xhtml+xml",
            "application/xml",
            "application/json",
            "application/javascript",
            "application/x-javascript",
            "application/ecmascript",
        ]
        .contains(&mime.as_str())
}

/// The biggest image Copy image and Share image take (Android `MAX_IMAGE_BYTES`).
pub const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;

/// The image types the clipboard and the share sheet get.
const IMAGE_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/// An image of `len` bytes and type `mime` is taken.
pub fn image_ok(len: usize, mime: &str) -> bool {
    len > 0 && len <= MAX_IMAGE_BYTES && IMAGE_TYPES.contains(&mime)
}

/// The type the image's first bytes say (PNG, JPEG, GIF or WebP); the server's word is not taken.
pub fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// The image at `url` for the page at `referer`, with its type (no cookies, as every request
/// here). The whole answer is read before its size is checked.
pub fn image(url: &str, referer: &str) -> Result<(Vec<u8>, String), String> {
    let r = get(url, &[("Referer", referer), ("Accept", "image/*")])?;
    if r.status != 200 {
        return Err(format!("{url}: HTTP {}", r.status));
    }
    let mime = image_mime(&r.body).ok_or(format!("{url}: not an image"))?;
    if !image_ok(r.body.len(), mime) {
        return Err(format!("{url}: too big"));
    }
    Ok((r.body, mime.into()))
}

#[cfg(target_os = "macos")]
mod os {
    use std::sync::mpsc;

    use block2::{DynBlock, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2::{AnyThread, ClassType, DefinedClass, define_class, msg_send};
    use objc2_foundation::{
        NSData, NSDictionary, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSNumber, NSObject,
        NSObjectProtocol, NSString, NSURL, NSURLAuthenticationChallenge, NSURLCredential,
        NSURLCredentialPersistence, NSURLRequest, NSURLResponse, NSURLSession,
        NSURLSessionAuthChallengeDisposition, NSURLSessionConfiguration, NSURLSessionDelegate,
        NSURLSessionTask, NSURLSessionTaskDelegate,
    };

    /// What a session's delegate knows: the Secure DNS proxy's port (0 for none), and whether
    /// redirects are followed.
    struct Ivars {
        port: u16,
        follow: bool,
    }

    define_class!(
        /// Answers the Secure DNS proxy's 407 with the run's credentials, and nothing else:
        /// NSURLSession gives no realm for a proxy's challenge, so the challenge is ours when it is
        /// Basic, from the proxy's port on 127.0.0.1. Stops redirects when they are not followed,
        /// so the 3xx comes back to `fetch::page`.
        #[unsafe(super(NSObject))]
        #[name = "CTFetchDelegate"]
        #[ivars = Ivars]
        struct ProxyAuth;

        unsafe impl NSObjectProtocol for ProxyAuth {}
        unsafe impl NSURLSessionDelegate for ProxyAuth {}
        unsafe impl NSURLSessionTaskDelegate for ProxyAuth {
            #[unsafe(method(URLSession:task:didReceiveChallenge:completionHandler:))]
            fn challenge(
                &self,
                _session: &NSURLSession,
                _task: &NSURLSessionTask,
                challenge: &NSURLAuthenticationChallenge,
                done: &DynBlock<dyn Fn(NSURLSessionAuthChallengeDisposition, *mut NSURLCredential)>,
            ) {
                let space = challenge.protectionSpace();
                let ours = space.isProxy()
                    && space.authenticationMethod().to_string()
                        == "NSURLAuthenticationMethodHTTPBasic"
                    && space.host().to_string() == "127.0.0.1"
                    && self.ivars().port != 0
                    && space.port() == self.ivars().port as isize
                    && challenge.previousFailureCount() == 0;
                if ours {
                    let credential = NSURLCredential::credentialWithUser_password_persistence(
                        &NSString::from_str(crate::secure_dns::USER_NORMAL),
                        &NSString::from_str(crate::secure_dns::token()),
                        NSURLCredentialPersistence::ForSession,
                    );
                    done.call((
                        NSURLSessionAuthChallengeDisposition::UseCredential,
                        Retained::as_ptr(&credential).cast_mut(),
                    ));
                } else {
                    done.call((
                        NSURLSessionAuthChallengeDisposition::PerformDefaultHandling,
                        std::ptr::null_mut(),
                    ));
                }
            }

            #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
            fn redirect(
                &self,
                _session: &NSURLSession,
                _task: &NSURLSessionTask,
                _response: &NSHTTPURLResponse,
                request: &NSURLRequest,
                done: &DynBlock<dyn Fn(*mut NSURLRequest)>,
            ) {
                if self.ivars().follow {
                    done.call(((request as *const NSURLRequest).cast_mut(),));
                } else {
                    done.call((std::ptr::null_mut(),));
                }
            }
        }
    );

    impl ProxyAuth {
        fn new(port: u16, follow: bool) -> Retained<Self> {
            let this = Self::alloc().set_ivars(Ivars { port, follow });
            unsafe { msg_send![super(this), init] }
        }
    }

    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::Duration;

    use super::Response;

    /// A session kept for the app's life, so requests to one server reuse its connection (DNS
    /// over HTTPS asks for every new name). NSURLSession is thread-safe.
    struct Kept(Retained<NSURLSession>);
    unsafe impl Send for Kept {}
    unsafe impl Sync for Kept {}

    /// The session for `timeout`, through the Secure DNS proxy on `proxy` or not, following
    /// redirects or not. Ephemeral: no cache or credentials kept on disk, nothing shared with the
    /// pages. It neither keeps nor sends cookies of its own (a site would know one profile again in
    /// another): only the Cookie header its caller gives goes out (View page source).
    fn session(timeout: Duration, proxy: Option<u16>, follow: bool) -> Retained<NSURLSession> {
        /// Sessions by timeout (ms), proxy port and following.
        type Sessions = HashMap<(u128, Option<u16>, bool), Kept>;
        static KEPT: Mutex<Option<Sessions>> = Mutex::new(None);
        let mut kept = KEPT.lock().unwrap();
        kept.get_or_insert_with(HashMap::new)
            .entry((timeout.as_millis(), proxy, follow))
            .or_insert_with(|| {
                let config = NSURLSessionConfiguration::ephemeralSessionConfiguration();
                config.setTimeoutIntervalForRequest(timeout.as_secs_f64());
                config.setURLCache(None);
                config.setHTTPShouldSetCookies(false);
                let delegated = |auth: Retained<ProxyAuth>| {
                    let delegate = ProtocolObject::<dyn NSURLSessionDelegate>::from_ref(&*auth);
                    Kept(unsafe {
                        NSURLSession::sessionWithConfiguration_delegate_delegateQueue(
                            &config,
                            Some(delegate),
                            None,
                        )
                    })
                };
                let Some(port) = proxy else {
                    return if follow {
                        Kept(NSURLSession::sessionWithConfiguration(&config))
                    } else {
                        delegated(ProxyAuth::new(0, false))
                    };
                };
                // kCFNetworkProxiesHTTPSEnable / HTTPSProxy / HTTPSPort.
                let keys = [
                    NSString::from_str("HTTPSEnable"),
                    NSString::from_str("HTTPSProxy"),
                    NSString::from_str("HTTPSPort"),
                ];
                let values: [Retained<NSObject>; 3] = [
                    Retained::into_super(Retained::into_super(NSNumber::new_i32(1))),
                    Retained::into_super(NSString::from_str("127.0.0.1")),
                    Retained::into_super(Retained::into_super(NSNumber::new_i32(i32::from(port)))),
                ];
                let key_refs: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
                let dict =
                    NSDictionary::<NSString, NSObject>::from_retained_objects(&key_refs, &values);
                unsafe {
                    config.setConnectionProxyDictionary(Some(
                        Retained::cast_unchecked::<NSDictionary>(dict).as_ref(),
                    ))
                };
                delegated(ProxyAuth::new(port, follow))
            })
            .0
            .clone()
    }

    pub fn get(
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        timeout: Duration,
        proxy: Option<u16>,
        follow: bool,
    ) -> Result<Response, String> {
        let address =
            NSURL::URLWithString(&NSString::from_str(url)).ok_or(format!("{url}: bad address"))?;
        let request = NSMutableURLRequest::requestWithURL(&address);
        request.setHTTPMethod(&NSString::from_str(method));
        request.setHTTPShouldHandleCookies(false);
        for (name, value) in headers {
            request.setValue_forHTTPHeaderField(
                Some(&NSString::from_str(value)),
                &NSString::from_str(name),
            );
        }
        let session = session(timeout, proxy, follow);
        let (tx, rx) = mpsc::channel::<Result<Response, String>>();
        let done = RcBlock::new(
            move |data: *mut NSData, response: *mut NSURLResponse, error: *mut NSError| {
                let _ = tx.send(answer(data, response, error));
            },
        );
        // The handler only sends on a channel, so it may run on the session's queue.
        let task = unsafe { session.dataTaskWithRequest_completionHandler(&request, &done) };
        task.resume();
        match rx.recv_timeout(timeout * 2) {
            Ok(result) => result,
            Err(_) => {
                task.cancel();
                Err(format!("{url}: no answer"))
            }
        }
    }

    fn answer(
        data: *mut NSData,
        response: *mut NSURLResponse,
        error: *mut NSError,
    ) -> Result<Response, String> {
        if let Some(e) = unsafe { error.as_ref() } {
            return Err(e.localizedDescription().to_string());
        }
        let response: Retained<NSURLResponse> =
            unsafe { Retained::retain(response) }.ok_or("no response")?;
        if !response.isKindOfClass(NSHTTPURLResponse::class()) {
            return Err("not an HTTP response".into());
        }
        // Checked above: the response is an NSHTTPURLResponse.
        let http: Retained<NSHTTPURLResponse> = unsafe { Retained::cast_unchecked(response) };
        let header = |name: &str| {
            http.valueForHTTPHeaderField(&NSString::from_str(name))
                .map(|v| v.to_string())
        };
        let status: isize = unsafe { msg_send![&*http, statusCode] };
        Ok(Response {
            status: u16::try_from(status).unwrap_or(0),
            body: unsafe { data.as_ref() }
                .map(|d| d.to_vec())
                .unwrap_or_default(),
            etag: header("ETag"),
            last_modified: header("Last-Modified"),
            location: header("Location"),
            content_type: header("Content-Type"),
            content_length: header("Content-Length").and_then(|v| v.trim().parse().ok()),
        })
    }
}

#[cfg(target_os = "linux")]
mod os {
    use soup::prelude::*;

    use std::time::Duration;

    use super::Response;

    pub fn get(
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        timeout: Duration,
        proxy: Option<u16>,
        follow: bool,
    ) -> Result<Response, String> {
        // A session per call (and so no cookie jar: libsoup adds none of its own) on a main context of this thread's own: libsoup objects stay on the
        // thread that made them, and the app's main loop is not touched.
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| {
                let session = soup::Session::new();
                session.set_timeout(timeout.as_secs().max(1) as u32);
                if let Some(port) = proxy {
                    let resolver = soup::gio::SimpleProxyResolver::new(
                        Some(&format!("http://127.0.0.1:{port}")),
                        &[] as &[&str],
                    );
                    session.set_proxy_resolver(Some(&resolver));
                }
                let message = soup::Message::new(method, url).map_err(|e| e.to_string())?;
                if !follow {
                    message.add_flags(soup::MessageFlags::NO_REDIRECT);
                }
                if proxy.is_some() {
                    // The Secure DNS proxy's 407 only (a site's own sign-in is left alone).
                    message.connect_authenticate(|_, auth, retrying| {
                        if auth.is_for_proxy() && !retrying {
                            auth.authenticate(
                                crate::secure_dns::USER_NORMAL,
                                crate::secure_dns::token(),
                            );
                        }
                        false
                    });
                }
                if let Some(h) = message.request_headers() {
                    for (name, value) in headers {
                        h.append(name, value);
                    }
                }
                let body = context
                    .block_on(session.send_and_read_future(&message, glib::Priority::DEFAULT))
                    .map_err(|e| e.to_string())?;
                let header = |name: &str| {
                    message
                        .response_headers()
                        .and_then(|h| h.one(name))
                        .map(|v| v.to_string())
                };
                Ok(Response {
                    status: u16::try_from(message.status_code()).unwrap_or(0),
                    body: body.to_vec(),
                    etag: header("ETag"),
                    last_modified: header("Last-Modified"),
                    location: header("Location"),
                    content_type: header("Content-Type"),
                    content_length: header("Content-Length").and_then(|v| v.trim().parse().ok()),
                })
            })
            .map_err(|e| e.to_string())?
    }
}

#[cfg(windows)]
mod os {
    use windows::Win32::Networking::WinHttp::*;
    use windows::core::{HSTRING, PCWSTR};

    use std::time::Duration;

    use super::Response;

    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn header(request: &Handle, query: u32) -> Option<String> {
        let mut size = 0u32;
        unsafe {
            let _ = WinHttpQueryHeaders(
                request.0,
                query,
                PCWSTR::null(),
                None,
                &mut size,
                std::ptr::null_mut(),
            );
        }
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        unsafe {
            WinHttpQueryHeaders(
                request.0,
                query,
                PCWSTR::null(),
                Some(buf.as_mut_ptr().cast()),
                &mut size,
                std::ptr::null_mut(),
            )
        }
        .ok()?;
        Some(String::from_utf16_lossy(&buf[..size as usize / 2]))
    }

    pub fn get(
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        timeout: Duration,
        proxy: Option<u16>,
        follow: bool,
    ) -> Result<Response, String> {
        let parsed: url::Url = url.parse().map_err(|e| format!("{url}: {e}"))?;
        let host = parsed.host_str().ok_or("no host")?;
        let secure = parsed.scheme() == "https";
        let port = parsed.port_or_known_default().unwrap_or(443);
        // The request target: path and query as the parsed address has them (not an offset into
        // `url`, which is another string).
        let path = &parsed[url::Position::BeforePath..url::Position::AfterQuery];
        let err = |what: &str| format!("{what}: {}", windows::core::Error::from_thread());
        unsafe {
            // Through the Secure DNS proxy while it is on, else the system's proxy settings.
            let proxy_name = proxy.map(|p| HSTRING::from(format!("127.0.0.1:{p}")));
            let bypass = HSTRING::from("<local>");
            let session = Handle(match &proxy_name {
                Some(name) => WinHttpOpen(
                    &HSTRING::from("CTBrowser"),
                    WINHTTP_ACCESS_TYPE_NAMED_PROXY,
                    name,
                    &bypass,
                    0,
                ),
                None => WinHttpOpen(
                    &HSTRING::from("CTBrowser"),
                    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                    PCWSTR::null(),
                    PCWSTR::null(),
                    0,
                ),
            });
            if session.0.is_null() {
                return Err(err("WinHttpOpen"));
            }
            let ms = timeout.as_millis() as i32;
            let _ = WinHttpSetTimeouts(session.0, ms, ms, ms, ms);
            let connect = Handle(WinHttpConnect(session.0, &HSTRING::from(host), port, 0));
            if connect.0.is_null() {
                return Err(err("WinHttpConnect"));
            }
            let request = Handle(WinHttpOpenRequest(
                connect.0,
                &HSTRING::from(method),
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                if secure {
                    WINHTTP_FLAG_SECURE
                } else {
                    WINHTTP_OPEN_REQUEST_FLAGS(0)
                },
            ));
            if request.0.is_null() {
                return Err(err("WinHttpOpenRequest"));
            }
            if !follow {
                // View page source: the 3xx comes back to `fetch::page`, WinHTTP keeps and sends
                // no cookies of its own, and a compressed answer is taken (as a browser's is).
                let off = (WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES).to_ne_bytes();
                let _ =
                    WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off));
                let decode = (WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE)
                    .to_ne_bytes();
                let _ =
                    WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DECOMPRESSION, Some(&decode));
            }
            if proxy.is_some() {
                // The proxy's credentials, used when it answers 407. WinHTTP wants these two
                // options' lengths in characters, so each slice is as long as its string in
                // UTF-16 units while it points at the units themselves (twice that many bytes).
                // It also reads on to a NUL, so the units end with one past that length.
                for (option, text) in [
                    (
                        WINHTTP_OPTION_PROXY_USERNAME,
                        crate::secure_dns::USER_NORMAL,
                    ),
                    (WINHTTP_OPTION_PROXY_PASSWORD, crate::secure_dns::token()),
                ] {
                    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
                    let units =
                        std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() - 1);
                    let _ = WinHttpSetOption(Some(request.0), option, Some(units));
                }
            }
            let extra: String = headers
                .iter()
                .map(|(n, v)| format!("{n}: {v}\r\n"))
                .collect();
            let extra: Vec<u16> = extra.encode_utf16().collect();
            WinHttpSendRequest(
                request.0,
                (!extra.is_empty()).then_some(&extra[..]),
                None,
                0,
                0,
                0,
            )
            .map_err(|e| format!("WinHttpSendRequest: {e}"))?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut())
                .map_err(|e| format!("WinHttpReceiveResponse: {e}"))?;
            let mut status = 0u32;
            let mut size = 4u32;
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&mut status as *mut u32).cast()),
                &mut size,
                std::ptr::null_mut(),
            )
            .map_err(|e| format!("WinHttpQueryHeaders: {e}"))?;
            let mut body = Vec::new();
            loop {
                let mut available = 0u32;
                WinHttpQueryDataAvailable(request.0, &mut available)
                    .map_err(|e| format!("WinHttpQueryDataAvailable: {e}"))?;
                if available == 0 {
                    break;
                }
                let start = body.len();
                body.resize(start + available as usize, 0);
                let mut read = 0u32;
                WinHttpReadData(
                    request.0,
                    body[start..].as_mut_ptr().cast(),
                    available,
                    &mut read,
                )
                .map_err(|e| format!("WinHttpReadData: {e}"))?;
                body.truncate(start + read as usize);
                if read == 0 {
                    break;
                }
            }
            Ok(Response {
                status: u16::try_from(status).unwrap_or(0),
                body,
                etag: header(&request, WINHTTP_QUERY_ETAG),
                last_modified: header(&request, WINHTTP_QUERY_LAST_MODIFIED),
                location: header(&request, WINHTTP_QUERY_LOCATION),
                content_type: header(&request, WINHTTP_QUERY_CONTENT_TYPE),
                content_length: header(&request, WINHTTP_QUERY_CONTENT_LENGTH)
                    .and_then(|v| v.trim().parse().ok()),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    use super::*;

    #[test]
    fn cookie_header_joins_name_value_pairs() {
        let pairs = |v: &[(&str, &str)]| -> Vec<(String, String)> {
            v.iter()
                .map(|(n, v)| (n.to_string(), v.to_string()))
                .collect()
        };
        assert_eq!(
            cookie_header(&pairs(&[("a", "1"), ("b", "two words")])),
            Some("a=1; b=two words".into())
        );
        // A name with separators, or a value with `;` or a line break, is left out.
        assert_eq!(
            cookie_header(&pairs(&[
                ("", "x"),
                ("a b", "1"),
                ("c", "x;y"),
                ("d", "x\ny"),
                ("e", "ok")
            ])),
            Some("e=ok".into())
        );
        assert_eq!(cookie_header(&[]), None);
    }

    #[test]
    fn source_text_is_utf8_or_latin1_and_cut() {
        assert_eq!(
            source_text("héllo".as_bytes(), 100),
            ("héllo".to_string(), false)
        );
        assert_eq!(
            source_text(&[b'c', 0xE9, b'!'], 100),
            ("cé!".to_string(), false)
        );
        // Cut at the limit, never inside a character.
        assert_eq!(source_text("aé".as_bytes(), 2), ("a".to_string(), true));
        assert_eq!(source_text(b"abcdef", 4), ("abcd".to_string(), true));
        assert_eq!(source_text(b"a\r\nb", 100), ("a\nb".to_string(), false));
    }

    #[test]
    fn only_text_is_shown_as_source() {
        assert!(textual(None));
        assert!(textual(Some("text/html; charset=utf-8")));
        assert!(textual(Some("application/xhtml+xml")));
        assert!(textual(Some("application/json")));
        assert!(textual(Some("image/svg+xml")));
        assert!(!textual(Some("image/png")));
        assert!(!textual(Some("application/pdf")));
    }

    #[test]
    fn images_are_checked_by_size_and_kind() {
        assert!(image_ok(100, "image/png"));
        assert!(image_ok(MAX_IMAGE_BYTES, "image/webp"));
        assert!(!image_ok(MAX_IMAGE_BYTES + 1, "image/png"), "over 10 MB");
        assert!(!image_ok(100, "text/html"));
        assert!(!image_ok(0, "image/png"));
        assert_eq!(image_mime(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(image_mime(b"\xff\xd8\xffrest"), Some("image/jpeg"));
        assert_eq!(image_mime(b"GIF89arest"), Some("image/gif"));
        assert_eq!(image_mime(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_mime(b"<!doctype html>"), None);
        assert_eq!(image_mime(b""), None);
    }

    /// A one-shot server: hands the request's lines to `check`, then answers `reply`.
    fn serve(reply: &'static str, check: fn(&[String])) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut lines = Vec::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                lines.push(line.trim_end().to_string());
            }
            check(&lines);
            let mut stream = stream;
            stream.write_all(reply.as_bytes()).unwrap();
        });
        format!("http://127.0.0.1:{port}/list.txt")
    }

    #[test]
    fn get_returns_status_body_and_validators() {
        let url = serve(
            "HTTP/1.1 200 OK\r\nETag: \"x\"\r\nLast-Modified: Tue, 08 Dec 2026 10:00:00 GMT\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc",
            |_| {},
        );
        let r = get(&url, &[]).unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(r.body, b"abc");
        assert_eq!(r.etag.as_deref(), Some("\"x\""));
        assert_eq!(
            r.last_modified.as_deref(),
            Some("Tue, 08 Dec 2026 10:00:00 GMT")
        );
    }

    #[test]
    fn get_sends_conditional_headers() {
        let url = serve(
            "HTTP/1.1 304 Not Modified\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            |lines| {
                assert!(
                    lines
                        .iter()
                        .any(|l| l.eq_ignore_ascii_case("if-none-match: \"x\"")),
                    "{lines:?}"
                );
            },
        );
        let r = get(&url, &[("If-None-Match", "\"x\"")]).unwrap();
        assert_eq!(r.status, 304);
    }

    #[test]
    fn get_via_uses_the_proxy() {
        // A stub proxy: the first CONNECT gets a 407 with the realm, the retry must carry the
        // run's token. A name only the stub sees proves the request went through it.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(3).flatten() {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut out = stream;
                    loop {
                        let mut head = Vec::new();
                        loop {
                            let mut line = String::new();
                            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                                return;
                            }
                            if line == "\r\n" {
                                break;
                            }
                            head.push(line.trim_end().to_string());
                        }
                        let auth = head
                            .iter()
                            .find(|l| l.to_ascii_lowercase().starts_with("proxy-authorization:"))
                            .cloned();
                        let _ = tx.send(head.first().cloned().unwrap_or_default());
                        match auth {
                            Some(a) => {
                                let _ = tx.send(a);
                                let _ = out.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                                return;
                            }
                            None => {
                                let _ = out.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"CTBrowser Secure DNS\"\r\nContent-Length: 0\r\n\r\n");
                            }
                        }
                    }
                });
            }
        });
        let _ = get_via(
            "https://only-the-stub.example/q",
            &[],
            Duration::from_secs(5),
            Some(port),
        );
        let seen: Vec<String> = rx.try_iter().collect();
        use base64::Engine;
        let want = format!(
            "basic {}",
            base64::engine::general_purpose::STANDARD
                .encode(format!("tab:{}", crate::secure_dns::token()))
        );
        assert!(
            seen.iter()
                .any(|l| l.starts_with("CONNECT only-the-stub.example:443")),
            "{seen:?}"
        );
        assert!(
            seen.iter()
                .any(|l| l.to_ascii_lowercase().ends_with(&want.to_ascii_lowercase())),
            "{seen:?}"
        );
    }

    #[test]
    fn get_within_times_out() {
        // A server that takes the connection and never answers.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let held: Vec<_> = listener.incoming().take(2).collect();
            std::thread::sleep(Duration::from_secs(20));
            drop(held);
        });
        let start = std::time::Instant::now();
        let r = get_within(
            &format!("http://127.0.0.1:{port}/q"),
            &[],
            Duration::from_secs(1),
        );
        assert!(r.is_err(), "{r:?}");
        // Far less than the server's 20 s hold. URLSession's own timer for a 1 s timeout fires
        // after 1.7 to 2.3 s (measured), the code's net is twice the timeout from the task's
        // start, and making the session counts too: with the whole suite running on the Mac it
        // came to 3 to 6 s. WinHTTP's timeouts are per phase: on the windows-2025 runner its send
        // came back after 4.0 s and the receive timed out at once (4.01 s, 28 December 2026).
        assert!(
            start.elapsed() < Duration::from_millis(8000),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn get_fails_on_a_closed_port_and_other_schemes() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert!(get(&format!("http://127.0.0.1:{port}/x"), &[]).is_err());
        assert!(get("file:///etc/hosts", &[]).is_err());
    }
}
