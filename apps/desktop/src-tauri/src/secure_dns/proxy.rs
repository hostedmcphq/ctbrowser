//! The Secure DNS proxy (ADR-22 stage 1, docs/09 §10.4): an HTTP CONNECT proxy on 127.0.0.1 that
//! the page webviews use. Names are looked up through the resolver it is given (DNS over HTTPS),
//! then the bytes pass through untouched; TLS stays between the page and the site. Only this app
//! knows the session token, so other programs cannot use it. A port of Android `SecureDnsProxy`
//! (net/SecureDns.kt): the same answers, limits and dialling.
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::{REALM, USER_INCOGNITO, USER_NORMAL};

/// Addresses for a host; the flag is true for an incognito tab (its own cache).
pub type Resolver = Arc<dyn Fn(&str, bool) -> Vec<IpAddr> + Send + Sync>;

pub struct Proxy {
    port: u16,
    connections: Arc<AtomicU64>,
}

fn spawn(f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new()
        .name("ct-dns".into())
        .stack_size(256 * 1024)
        .spawn(f);
}

impl Proxy {
    /// Listens on 127.0.0.1 and a free port for as long as the app runs.
    pub fn start(token: String, resolve: Resolver) -> io::Result<Proxy> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let connections = Arc::new(AtomicU64::new(0));
        let counted = connections.clone();
        let token = Arc::new(token);
        spawn(move || {
            for client in listener.incoming().flatten() {
                let (token, resolve, counted) = (token.clone(), resolve.clone(), counted.clone());
                spawn(move || {
                    let _ = handle(client, &token, &resolve, &counted);
                });
            }
        });
        Ok(Proxy { port, connections })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Tunnels opened so far.
    pub fn connections(&self) -> u64 {
        self.connections.load(Ordering::Relaxed)
    }
}

fn handle(
    mut client: TcpStream,
    token: &str,
    resolve: &Resolver,
    counted: &AtomicU64,
) -> io::Result<()> {
    client.set_nodelay(true)?;
    client.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut asked = 0;
    let (authority, user) = loop {
        let Some(head) = read_head(&mut client)? else {
            return Ok(());
        };
        let mut lines = head.split("\r\n");
        let parts: Vec<&str> = lines.next().unwrap_or("").split(' ').collect();
        if parts.len() < 3 || parts[0] != "CONNECT" {
            return reply(client, "405 Method Not Allowed");
        }
        if let Some(user) = auth_user(lines, token) {
            break (parts[1].to_string(), user);
        }
        asked += 1;
        if asked > 2 {
            return reply(client, "407 Proxy Authentication Required");
        }
        // The connection stays open: the answer to a 407 may come on the same socket.
        client.write_all(
            format!("HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"{REALM}\"\r\nContent-Length: 0\r\n\r\n")
                .as_bytes(),
        )?;
    };
    let Some((host, port)) = target(&authority) else {
        return reply(client, "400 Bad Request");
    };
    let addresses = resolve(&host, user == USER_INCOGNITO);
    if addresses.is_empty() {
        super::note_unfound(&host);
        return refuse(client, "502 Bad Gateway");
    }
    let Some(upstream) = dial(
        &addresses,
        port,
        Duration::from_secs(1),
        Duration::from_secs(10),
    ) else {
        return refuse(client, "504 Gateway Timeout");
    };
    counted.fetch_add(1, Ordering::Relaxed);
    client.set_read_timeout(None)?;
    client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?;
    tunnel(client, upstream)
}

fn reply(mut client: TcpStream, status: &str) -> io::Result<()> {
    let _ = client.write_all(
        format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes(),
    );
    let _ = client.shutdown(Shutdown::Both);
    Ok(())
}

/// No tunnel to the site. libsoup (Linux) gives the page a refused CONNECT's status as the site's own
/// answer, with nothing in it, so no error page shows; a connection closed without an answer is a
/// failed load there.
fn refuse(client: TcpStream, status: &str) -> io::Result<()> {
    if cfg!(target_os = "linux") {
        return client.shutdown(Shutdown::Both);
    }
    reply(client, status)
}

/// The request head up to the blank line, byte by byte so nothing of the tunnel is read; None at
/// the end of the stream or past 8 KB.
fn read_head(client: &mut TcpStream) -> io::Result<Option<String>> {
    let mut head = Vec::with_capacity(512);
    let mut byte = [0u8; 1];
    while head.len() < 8192 {
        if client.read(&mut byte)? == 0 {
            return Ok(None);
        }
        head.push(byte[0]);
        if head.ends_with(b"\r\n\r\n") {
            head.truncate(head.len() - 4);
            return Ok(Some(head.iter().map(|&b| char::from(b)).collect()));
        }
    }
    Ok(None)
}

/// The user of a `Proxy-Authorization: Basic` header with the session token: tab or incognito.
fn auth_user<'a>(headers: impl Iterator<Item = &'a str>, token: &str) -> Option<&'static str> {
    use base64::Engine;
    let value = headers
        .filter_map(|h| h.split_once(':'))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("proxy-authorization"))?
        .1
        .trim();
    let (scheme, encoded) = value.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let pair = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .ok()?;
    let pair = String::from_utf8(pair).ok()?;
    let (user, pass) = pair.split_once(':')?;
    if pass != token {
        return None;
    }
    [USER_NORMAL, USER_INCOGNITO]
        .into_iter()
        .find(|u| *u == user)
}

fn ip_literal(host: &str) -> Option<IpAddr> {
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return inner.parse::<Ipv6Addr>().ok().map(IpAddr::V6);
    }
    host.parse::<Ipv4Addr>().ok().map(IpAddr::V4)
}

/// A name of letters, digits and hyphens in dot-separated labels of 1 to 63, starting with a
/// letter or digit (Android's `HOST`).
fn host_name(host: &str) -> bool {
    let name = host.strip_suffix('.').unwrap_or(host);
    name.as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && name.split('.').all(|l| {
            (1..=63).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

/// `host:port` of a CONNECT line; None for anything that is not a plain name or address.
pub fn target(authority: &str) -> Option<(String, u16)> {
    let (host, port) = authority.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    if host.is_empty() || host.len() > 253 || !(host_name(host) || ip_literal(host).is_some()) {
        return None;
    }
    Some((host.to_string(), port))
}

/// The first of `addresses` to connect, IPv4 first, at most 4. As RFC 8305: the next address
/// starts `stagger` after the one before, or at once when one fails; the first to connect wins.
/// Nothing within `deadline` gives None (docs/09 §10.4).
pub fn dial(
    addresses: &[IpAddr],
    port: u16,
    stagger: Duration,
    deadline: Duration,
) -> Option<TcpStream> {
    let mut list: Vec<IpAddr> = addresses.to_vec();
    list.sort_by_key(|a| u8::from(a.is_ipv6()));
    list.truncate(4);
    if list.is_empty() {
        return None;
    }
    let (tx, rx) = mpsc::channel::<Option<TcpStream>>();
    let end = Instant::now() + deadline;
    let mut started = 0;
    let mut failed = 0;
    let start = |at: IpAddr| {
        let tx = tx.clone();
        spawn(move || {
            let s = TcpStream::connect_timeout(&SocketAddr::new(at, port), deadline).ok();
            if let Some(s) = &s {
                let _ = s.set_nodelay(true);
            }
            let _ = tx.send(s);
        });
    };
    start(list[0]);
    started += 1;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        let more = started < list.len();
        let wait = if more { stagger.min(left) } else { left };
        match rx.recv_timeout(wait) {
            Ok(Some(stream)) => return Some(stream),
            Ok(None) => {
                failed += 1;
                if failed == list.len() {
                    return None;
                }
                if more {
                    start(list[started]);
                    started += 1;
                }
            }
            Err(_) if more => {
                start(list[started]);
                started += 1;
            }
            Err(_) => return None,
        }
    }
}

/// Bytes both ways until each side is done.
fn tunnel(client: TcpStream, upstream: TcpStream) -> io::Result<()> {
    let (mut client_in, mut up_out) = (client.try_clone()?, upstream.try_clone()?);
    let (mut up_in, mut client_out) = (upstream, client);
    let up = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let _ = io::copy(&mut client_in, &mut up_out);
            let _ = up_out.shutdown(Shutdown::Write);
        })?;
    let _ = io::copy(&mut up_in, &mut client_out);
    let _ = client_out.shutdown(Shutdown::Write);
    let _ = up.join();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{IpAddr, TcpListener, TcpStream};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    const TOKEN: &str = "s3cret";

    fn basic(user: &str, pass: &str) -> String {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pass}"))
    }

    /// An echo server on 127.0.0.1; returns its port.
    fn echo() -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                std::thread::spawn(move || {
                    let mut s = s;
                    let mut buf = [0u8; 64];
                    while let Ok(n) = s.read(&mut buf) {
                        if n == 0 || s.write_all(&buf[..n]).is_err() {
                            break;
                        }
                    }
                });
            }
        });
        port
    }

    fn proxy(answer: Vec<IpAddr>) -> Proxy {
        Proxy::start(
            TOKEN.into(),
            Arc::new(move |_: &str, _: bool| answer.clone()),
        )
        .unwrap()
    }

    fn connect(p: &Proxy) -> TcpStream {
        let s = TcpStream::connect(("127.0.0.1", p.port())).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s
    }

    /// The status line of the next answer, and its head read to the blank line.
    fn status(s: &mut TcpStream) -> String {
        let mut head = Vec::new();
        let mut b = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            match s.read(&mut b) {
                Ok(1) => head.push(b[0]),
                _ => break,
            }
        }
        String::from_utf8_lossy(&head)
            .lines()
            .next()
            .unwrap_or("")
            .to_string()
    }

    #[test]
    fn proxy_requires_the_token() {
        let p = proxy(vec!["127.0.0.1".parse().unwrap()]);
        let port = echo();
        let mut s = connect(&p);
        for _ in 0..3 {
            write!(
                s,
                "CONNECT a.example:{port} HTTP/1.1\r\nHost: a.example\r\n\r\n"
            )
            .unwrap();
            assert_eq!(status(&mut s), "HTTP/1.1 407 Proxy Authentication Required");
        }
        let mut rest = [0u8; 8];
        assert_eq!(s.read(&mut rest).unwrap_or(0), 0, "closed after the third");
        let mut s = connect(&p);
        write!(
            s,
            "CONNECT a.example:{port} HTTP/1.1\r\nProxy-Authorization: Basic {}\r\n\r\n",
            basic("tab", "wrong")
        )
        .unwrap();
        assert_eq!(status(&mut s), "HTTP/1.1 407 Proxy Authentication Required");
        let mut s = connect(&p);
        write!(
            s,
            "CONNECT a.example:{port} HTTP/1.1\r\nproxy-authorization: basic {}\r\n\r\n",
            basic("tab", TOKEN)
        )
        .unwrap();
        assert_eq!(status(&mut s), "HTTP/1.1 200 Connection Established");
        s.write_all(b"ping").unwrap();
        let mut back = [0u8; 4];
        s.read_exact(&mut back).unwrap();
        assert_eq!(&back, b"ping");
        assert_eq!(p.connections(), 1);
    }

    #[test]
    fn proxy_refuses_other_methods() {
        let p = proxy(vec!["127.0.0.1".parse().unwrap()]);
        let mut s = connect(&p);
        s.write_all(b"GET http://x.example/ HTTP/1.1\r\nHost: x.example\r\n\r\n")
            .unwrap();
        assert_eq!(status(&mut s), "HTTP/1.1 405 Method Not Allowed");
    }

    #[test]
    fn strict_without_answer_opens_no_tunnel() {
        let p = proxy(Vec::new());
        let mut s = connect(&p);
        write!(
            s,
            "CONNECT nx.example:443 HTTP/1.1\r\nProxy-Authorization: Basic {}\r\n\r\n",
            basic("incognito", TOKEN)
        )
        .unwrap();
        let want = if cfg!(target_os = "linux") {
            "" // closed: the page's load fails (`refuse`)
        } else {
            "HTTP/1.1 502 Bad Gateway"
        };
        assert_eq!(status(&mut s), want);
    }

    #[test]
    fn bad_target_is_400() {
        let p = proxy(vec!["127.0.0.1".parse().unwrap()]);
        let mut s = connect(&p);
        write!(
            s,
            "CONNECT ../x:1 HTTP/1.1\r\nProxy-Authorization: Basic {}\r\n\r\n",
            basic("tab", TOKEN)
        )
        .unwrap();
        assert_eq!(status(&mut s), "HTTP/1.1 400 Bad Request");
    }

    #[test]
    fn dial_takes_the_first_that_connects() {
        let port = echo();
        // A closed port first: its refusal starts the next address at once.
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let dead = closed.local_addr().unwrap().port();
        drop(closed);
        let start = Instant::now();
        let to_dead = dial(
            &["127.0.0.1".parse().unwrap()],
            dead,
            Duration::from_secs(1),
            Duration::from_secs(2),
        );
        assert!(to_dead.is_none());
        // Windows tries a refused connection again for about two seconds; elsewhere the refusal
        // comes at once.
        if !cfg!(windows) {
            assert!(start.elapsed() < Duration::from_millis(1500));
        }
        let start = Instant::now();
        let ok = dial(
            &["127.0.0.1".parse().unwrap(), "::1".parse().unwrap()],
            port,
            Duration::from_secs(1),
            Duration::from_secs(10),
        );
        assert!(ok.is_some());
        assert!(start.elapsed() < Duration::from_millis(1500));
    }

    #[test]
    fn target_parses_host_and_port() {
        assert_eq!(target("a.example:443"), Some(("a.example".into(), 443)));
        assert_eq!(target("a.example.:80"), Some(("a.example.".into(), 80)));
        assert_eq!(target("[::1]:8443"), Some(("[::1]".into(), 8443)));
        assert_eq!(target("10.0.0.1:1"), Some(("10.0.0.1".into(), 1)));
        assert_eq!(target("a.example"), None);
        assert_eq!(target("a.example:0"), None);
        assert_eq!(target("a.example:65536"), None);
        assert_eq!(target("-a.example:443"), None);
        assert_eq!(target("a_b.example:443"), None);
        assert_eq!(target("../x:1"), None);
        assert_eq!(target(":443"), None);
    }
}
