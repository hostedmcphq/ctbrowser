//! DNS messages for DNS over HTTPS (RFC 1035 wire format, RFC 8484 §4.1): one question out, the
//! A or AAAA answers back. A port of Android `DohClient.question/answers` (net/SecureDns.kt), with
//! every read bounds-checked: a resolver's answer is never trusted to be well formed.
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const TYPE_A: u16 = 1;
pub const TYPE_AAAA: u16 = 28;

/// The question for `host` and `qtype`: id 0 (RFC 8484 §4.1), recursion desired, class IN.
pub fn question(host: &str, qtype: u16) -> Result<Vec<u8>, String> {
    let name = host.trim_end_matches('.');
    if name.is_empty() || name.len() > 253 {
        return Err(format!("{host}: bad name"));
    }
    let mut out = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in name.split('.') {
        let bytes = label.as_bytes();
        if bytes.is_empty() || bytes.len() > 63 || !label.is_ascii() {
            return Err(format!("{host}: bad label"));
        }
        out.push(bytes.len() as u8);
        out.extend_from_slice(bytes);
    }
    out.push(0);
    out.extend_from_slice(&qtype.to_be_bytes());
    out.extend_from_slice(&[0, 1]);
    Ok(out)
}

fn u16_at(msg: &[u8], i: usize) -> Result<u16, String> {
    msg.get(i..i + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
        .ok_or_else(|| "short answer".to_string())
}

/// The index after the name at `i` (labels, or a compression pointer).
fn skip_name(msg: &[u8], mut i: usize) -> Result<usize, String> {
    loop {
        let len = usize::from(*msg.get(i).ok_or("short answer")?);
        if len == 0 {
            return Ok(i + 1);
        }
        if len & 0xc0 == 0xc0 {
            return Ok(i + 2);
        }
        i += len + 1;
    }
}

/// The addresses of type `qtype` in `msg` (the resolver follows CNAMEs) and their smallest TTL,
/// 60 when no record says; TTL -1 when the server failed (SERVFAIL, REFUSED).
pub fn answers(msg: &[u8], qtype: u16) -> Result<(Vec<IpAddr>, i64), String> {
    if msg.len() < 12 {
        return Err("short answer".into());
    }
    let rcode = msg[3] & 0x0f;
    if rcode == 2 || rcode == 5 {
        return Ok((Vec::new(), -1));
    }
    let questions = u16_at(msg, 4)?;
    let count = u16_at(msg, 6)?;
    let mut i = 12;
    for _ in 0..questions {
        i = skip_name(msg, i)? + 4;
    }
    let mut out = Vec::new();
    let mut ttl = i64::MAX;
    for _ in 0..count {
        i = skip_name(msg, i)?;
        let rtype = u16_at(msg, i)?;
        let rttl = i64::from(u32::from(u16_at(msg, i + 4)?) << 16 | u32::from(u16_at(msg, i + 6)?));
        let len = usize::from(u16_at(msg, i + 8)?);
        i += 10;
        let data = msg.get(i..i + len).ok_or("short answer")?;
        let address = match (rtype == qtype, qtype, len) {
            (true, TYPE_A, 4) => Some(IpAddr::V4(Ipv4Addr::new(
                data[0], data[1], data[2], data[3],
            ))),
            (true, TYPE_AAAA, 16) => {
                let mut b = [0u8; 16];
                b.copy_from_slice(data);
                Some(IpAddr::V6(Ipv6Addr::from(b)))
            }
            _ => None,
        };
        if let Some(a) = address {
            out.push(a);
            ttl = ttl.min(rttl);
        }
        i += len;
    }
    Ok((out, if ttl == i64::MAX { 60 } else { ttl }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A response for example.com: a CNAME first, then the records of `qtype` with `ttl`.
    pub fn response(qtype: u16, records: &[&[u8]], ttl: u32) -> Vec<u8> {
        let mut m = question("example.com", qtype).unwrap();
        m[2] = 0x81;
        m[3] = 0x80;
        m[7] = (records.len() + 1) as u8;
        // CNAME pointing at the question's name (compression pointer to offset 12).
        m.extend_from_slice(&[0xc0, 12, 0, 5, 0, 1, 0, 0, 1, 44, 0, 2, 0xc0, 12]);
        for r in records {
            m.extend_from_slice(&[0xc0, 12]);
            m.extend_from_slice(&qtype.to_be_bytes());
            m.extend_from_slice(&[0, 1]);
            m.extend_from_slice(&ttl.to_be_bytes());
            m.extend_from_slice(&(r.len() as u16).to_be_bytes());
            m.extend_from_slice(r);
        }
        m
    }

    #[test]
    fn question_encodes_labels() {
        let q = question("example.com", TYPE_A).unwrap();
        let mut want = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 7];
        want.extend_from_slice(b"example");
        want.push(3);
        want.extend_from_slice(b"com");
        want.extend_from_slice(&[0, 0, 1, 0, 1]);
        assert_eq!(q, want);
        assert_eq!(question("example.com.", TYPE_A).unwrap(), want);
    }

    #[test]
    fn question_rejects_long_labels() {
        assert!(question(&format!("{}.com", "a".repeat(64)), TYPE_A).is_err());
        assert!(question("a..com", TYPE_A).is_err());
        assert!(question("", TYPE_A).is_err());
        assert!(question("bücher.example", TYPE_A).is_err());
    }

    #[test]
    fn answers_read_a_aaaa_and_ttl() {
        let a = response(TYPE_A, &[&[93, 184, 216, 34], &[10, 0, 0, 1]], 120);
        let (ips, ttl) = answers(&a, TYPE_A).unwrap();
        assert_eq!(
            ips,
            [
                "93.184.216.34".parse::<IpAddr>().unwrap(),
                "10.0.0.1".parse().unwrap()
            ]
        );
        assert_eq!(ttl, 120);
        let six: [u8; 16] = "2606:2800::1".parse::<Ipv6Addr>().unwrap().octets();
        let (ips, ttl) = answers(&response(TYPE_AAAA, &[&six], 30), TYPE_AAAA).unwrap();
        assert_eq!(ips, ["2606:2800::1".parse::<IpAddr>().unwrap()]);
        assert_eq!(ttl, 30);
        let (none, ttl) = answers(&response(TYPE_A, &[], 0), TYPE_A).unwrap();
        assert!(none.is_empty());
        assert_eq!(ttl, 60);
    }

    #[test]
    fn answers_flag_servfail() {
        let mut m = response(TYPE_A, &[&[1, 2, 3, 4]], 60);
        m[3] = 0x82;
        assert_eq!(answers(&m, TYPE_A).unwrap(), (Vec::new(), -1));
        m[3] = 0x85;
        assert_eq!(answers(&m, TYPE_A).unwrap().1, -1);
    }

    #[test]
    fn answers_never_panic_on_truncated_input() {
        let m = response(TYPE_A, &[&[93, 184, 216, 34]], 120);
        for end in 0..m.len() {
            let _ = answers(&m[..end], TYPE_A);
        }
        let mut wrong = m.clone();
        let last = wrong.len() - 5;
        wrong[last] = 200; // a record length past the end
        assert!(answers(&wrong, TYPE_A).is_err());
    }
}
