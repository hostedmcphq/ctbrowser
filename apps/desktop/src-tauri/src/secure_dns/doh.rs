//! DNS over HTTPS (RFC 8484) with a TTL cache in memory, one for normal tabs and one for
//! incognito tabs (docs/07 §12): a port of Android `DohClient` (net/SecureDns.kt). Blocking; called
//! from the proxy's threads. A and AAAA are asked at once.
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::dns::{TYPE_A, TYPE_AAAA, answers, question};

/// How a question reaches a resolver: its URL and the DNS message; the answer's DNS message back.
pub type Transport = fn(&str, &[u8]) -> Result<Vec<u8>, String>;

/// Names kept per cache before it starts over.
const MAX_NAMES: usize = 2000;
/// A resolver that just failed is skipped this long, so each new site does not wait for it.
const DOWN_FOR: Duration = Duration::from_secs(30);

/// Looked-up names: their addresses and when they expire.
type Cache = Mutex<HashMap<String, (Vec<IpAddr>, Instant)>>;

pub struct Doh {
    urls: Vec<String>,
    transport: Transport,
    /// Normal tabs, incognito tabs.
    caches: [Cache; 2],
    down: Mutex<HashMap<String, Instant>>,
}

impl Doh {
    pub fn new(urls: Vec<String>, transport: Transport) -> Self {
        Doh {
            urls,
            transport,
            caches: Default::default(),
            down: Mutex::default(),
        }
    }

    /// The last incognito tab closed: its lookups are forgotten.
    pub fn clear_incognito(&self) {
        self.caches[1].lock().unwrap().clear();
    }

    pub fn is_down(&self, url: &str) -> bool {
        self.down
            .lock()
            .unwrap()
            .get(url)
            .is_some_and(|until| *until > Instant::now())
    }

    /// Addresses for `host`; empty when no resolver answered.
    pub fn lookup(&self, host: &str, incognito: bool) -> Vec<IpAddr> {
        let cache = &self.caches[usize::from(incognito)];
        let now = Instant::now();
        if let Some((found, expires)) = cache.lock().unwrap().get(host)
            && *expires > now
        {
            return found.clone();
        }
        for url in &self.urls {
            if self.is_down(url) {
                continue;
            }
            let (v4, v6) = std::thread::scope(|s| {
                let six = s.spawn(|| self.query(url, host, TYPE_AAAA));
                let four = self.query(url, host, TYPE_A);
                (
                    four,
                    six.join().unwrap_or_else(|_| Err("lookup failed".into())),
                )
            });
            let Ok(v4) = v4 else {
                self.down
                    .lock()
                    .unwrap()
                    .insert(url.clone(), Instant::now() + DOWN_FOR);
                continue;
            };
            self.down.lock().unwrap().remove(url);
            let v6 = v6.ok();
            let mut all = v4.0.clone();
            if let Some((six, _)) = &v6 {
                all.extend(six.iter().copied());
            }
            // A server failure: the next resolver may know.
            if all.is_empty() && v4.1 < 0 {
                continue;
            }
            let ttl = [Some(v4.1), v6.as_ref().map(|v| v.1)]
                .into_iter()
                .flatten()
                .filter(|t| *t > 0)
                .min()
                .unwrap_or(60)
                .clamp(30, 3600);
            let mut c = cache.lock().unwrap();
            if c.len() >= MAX_NAMES {
                c.clear();
            }
            c.insert(
                host.to_string(),
                (all.clone(), now + Duration::from_secs(ttl as u64)),
            );
            return all;
        }
        Vec::new()
    }

    fn query(&self, url: &str, host: &str, qtype: u16) -> Result<(Vec<IpAddr>, i64), String> {
        let q = question(host, qtype)?;
        answers(&(self.transport)(url, &q)?, qtype)
    }
}

/// The real transport: GET `url?dns=<base64url>` (RFC 8484 §4.1) through the OS's HTTP client,
/// 4 s. In e2e, https://e2e.test/ is the fixture server (as for the filter lists).
pub fn https(url: &str, q: &[u8]) -> Result<Vec<u8>, String> {
    use base64::Engine;
    let dns = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(q);
    let sep = if url.contains('?') { '&' } else { '?' };
    #[cfg(feature = "e2e")]
    let url = &match (
        url.strip_prefix("https://e2e.test/"),
        crate::e2e::fixture_base(),
    ) {
        (Some(path), Some(base)) => format!("{base}/{path}"),
        _ => url.to_string(),
    };
    let answer = crate::fetch::get_within(
        &format!("{url}{sep}dns={dns}"),
        &[("Accept", "application/dns-message")],
        Duration::from_secs(4),
    )?;
    if answer.status != 200 {
        return Err(format!("DoH {}", answer.status));
    }
    if answer.body.len() > 65_535 {
        return Err("DoH answer too large".into());
    }
    Ok(answer.body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secure_dns::dns::{TYPE_A, answers, question};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static CALLS: AtomicUsize = AtomicUsize::new(0);

    /// The answer of a resolver that knows 192.0.2.7 (A) and nothing (AAAA), TTL 300.
    fn reply_a(q: &[u8]) -> Vec<u8> {
        let qtype = u16::from_be_bytes([q[q.len() - 4], q[q.len() - 3]]);
        let mut m = q.to_vec();
        m[2] = 0x81;
        m[3] = 0x80;
        if qtype == TYPE_A {
            m[7] = 1;
            m.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 1, 44, 0, 4, 192, 0, 2, 7]);
        }
        m
    }

    /// reply_a, counting the questions (this test's own transport).
    fn counting(_url: &str, q: &[u8]) -> Result<Vec<u8>, String> {
        CALLS.fetch_add(1, Ordering::SeqCst);
        Ok(reply_a(q))
    }

    fn failing(_url: &str, _q: &[u8]) -> Result<Vec<u8>, String> {
        Err("offline".into())
    }

    /// SERVFAIL from the first resolver, an answer from the second.
    fn servfail_then_ok(url: &str, q: &[u8]) -> Result<Vec<u8>, String> {
        if url.contains("first") {
            let mut m = q.to_vec();
            m[2] = 0x81;
            m[3] = 0x82;
            Ok(m)
        } else {
            Ok(reply_a(q))
        }
    }

    #[test]
    fn caches_by_ttl_and_tab_kind() {
        let doh = Doh::new(vec!["https://r.example/q".into()], counting);
        let before = CALLS.load(Ordering::SeqCst);
        let ip: std::net::IpAddr = "192.0.2.7".parse().unwrap();
        assert_eq!(doh.lookup("a.example", false), [ip]);
        assert_eq!(doh.lookup("a.example", false), [ip]);
        let normal = CALLS.load(Ordering::SeqCst) - before;
        assert_eq!(normal, 2, "A and AAAA once, then the cache");
        assert_eq!(doh.lookup("a.example", true), [ip]);
        assert_eq!(
            CALLS.load(Ordering::SeqCst) - before,
            4,
            "incognito has a cache of its own"
        );
        doh.clear_incognito();
        let _ = doh.lookup("a.example", true);
        assert_eq!(CALLS.load(Ordering::SeqCst) - before, 6);
        let _ = (question, answers);
    }

    #[test]
    fn skips_a_down_resolver_for_30_s() {
        let doh = Doh::new(vec!["https://down.example/q".into()], failing);
        assert!(doh.lookup("b.example", false).is_empty());
        assert!(doh.is_down("https://down.example/q"));
    }

    #[test]
    fn servfail_tries_the_next_resolver() {
        let doh = Doh::new(
            vec![
                "https://first.example/q".into(),
                "https://second.example/q".into(),
            ],
            servfail_then_ok,
        );
        assert_eq!(
            doh.lookup("c.example", false),
            ["192.0.2.7".parse::<std::net::IpAddr>().unwrap()]
        );
        assert!(
            !doh.is_down("https://first.example/q"),
            "a server failure is no outage"
        );
    }
}
