//! A local HTTP server for the gate: it serves test pages and writes down every request that
//! reached it (path and Cookie header), so a blocked request is one that never arrives.
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

pub type Log = Arc<Mutex<Vec<String>>>;

const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49,
    0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x60, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
    0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

const IPC_HTML: &str = r#"<!doctype html><title>IPC</title><script>
const say = (ok, why) => fetch('/ipc?ok=' + ok + '&why=' + why);
try {
  const i = window.__TAURI_INTERNALS__;
  if (i && i.invoke) i.invoke('ct_call', {method: 'adblock.engineStatus', args: '{}'})
    .then(() => say(1, 'answered'), () => say(0, 'refused'));
  else say(0, 'absent');
} catch (e) { say(0, 'threw'); }
</script>"#;

/// Starts the server on 127.0.0.1 and an ephemeral port.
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
                let mut cookie = String::new();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).is_err() || h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.strip_prefix("Cookie:").or_else(|| h.strip_prefix("cookie:")) {
                        cookie = v.trim().to_string();
                    }
                }
                seen.lock().unwrap().push(format!("{path} cookie={cookie}"));
                let (status, kind, extra, body): (&str, &str, &str, Vec<u8>) = match path.split('?').next().unwrap_or("") {
                    "/page.html" => ("200 OK", "text/html", "", br#"<!doctype html><title>Page</title><img src="/ok.png"><img src="/ads728x90.png">"#.to_vec()),
                    "/ok.png" | "/ads728x90.png" => ("200 OK", "image/png", "", PNG.to_vec()),
                    "/ipc.html" => ("200 OK", "text/html", "", IPC_HTML.as_bytes().to_vec()),
                    "/set-cookie" => ("200 OK", "text/html", "Set-Cookie: ct=1; Path=/\r\n", b"<title>Cookie</title>set".to_vec()),
                    "/echo-cookie" => ("200 OK", "text/html", "", b"<title>Echo</title>echo".to_vec()),
                    "/ipc" => ("204 No Content", "text/plain", "", Vec::new()),
                    _ => ("404 Not Found", "text/plain", "", b"not found".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{extra}Connection: close\r\n\r\n",
                    body.len()
                );
                let mut out = &stream;
                let _ = out.write_all(head.as_bytes()).and_then(|_| out.write_all(&body));
            });
        }
    });
    (port, log)
}
