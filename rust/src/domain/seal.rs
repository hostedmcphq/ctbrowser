//! A text locked with a password, for the backup file (docs/07 §6).
//!
//! Built from HMAC-SHA256 alone, since SHA-256 is already in the core and a cipher crate would
//! make every app larger: PBKDF2 (RFC 8018) stretches the password, two keys come out of it, one
//! for a keystream of HMAC in counter mode (NIST SP 800-108's construction) and one for the tag
//! over everything (encrypt-then-MAC). A file has its own salt, so its keys are used once.

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// PBKDF2-HMAC-SHA256 rounds of a new file (OWASP's figure).
pub const ROUNDS: u32 = 600_000;
/// More than this is refused when a file is read: it would only hold the app up.
const MAX_ROUNDS: u32 = 10_000_000;
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Sealed {
    ctbrowser_backup: u32,
    rounds: u32,
    salt: String,
    data: String,
    tag: String,
}

/// HMAC-SHA256 (RFC 2104) with the key's two blocks already taken in.
struct Hmac {
    inner: Sha256,
    outer: Sha256,
}

impl Hmac {
    fn new(key: &[u8]) -> Self {
        let mut block = [0u8; 64];
        if key.len() > block.len() {
            block[..32].copy_from_slice(&Sha256::digest(key));
        } else {
            block[..key.len()].copy_from_slice(key);
        }
        let start = |pad: u8| {
            let mut h = Sha256::new();
            h.update(block.map(|b| b ^ pad));
            h
        };
        Hmac {
            inner: start(0x36),
            outer: start(0x5c),
        }
    }

    fn mac(&self, parts: &[&[u8]]) -> [u8; 32] {
        let mut inner = self.inner.clone();
        for part in parts {
            inner.update(part);
        }
        let mut outer = self.outer.clone();
        outer.update(inner.finalize());
        outer.finalize().into()
    }
}

/// The first 32 bytes of PBKDF2-HMAC-SHA256.
fn pbkdf2(password: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    let hmac = Hmac::new(password);
    let mut u = hmac.mac(&[salt, &1u32.to_be_bytes()]);
    let mut out = u;
    for _ in 1..rounds {
        u = hmac.mac(&[&u]);
        for (o, b) in out.iter_mut().zip(u) {
            *o ^= b;
        }
    }
    out
}

struct Keys {
    stream: Hmac,
    tag: Hmac,
}

impl Keys {
    fn new(password: &str, salt: &[u8], rounds: u32) -> Self {
        let master = Hmac::new(&pbkdf2(password.trim().as_bytes(), salt, rounds));
        Keys {
            stream: Hmac::new(&master.mac(&[b"ctbrowser backup stream"])),
            tag: Hmac::new(&master.mac(&[b"ctbrowser backup tag"])),
        }
    }

    /// Locks and unlocks: the same keystream over the bytes.
    fn apply(&self, data: &mut [u8]) {
        for (i, chunk) in data.chunks_mut(32).enumerate() {
            let pad = self.stream.mac(&[&(i as u64).to_be_bytes()]);
            for (b, p) in chunk.iter_mut().zip(pad) {
                *b ^= p;
            }
        }
    }

    fn tag(&self, rounds: u32, salt: &[u8], data: &[u8]) -> [u8; 32] {
        self.tag
            .mac(&[&VERSION.to_be_bytes(), &rounds.to_be_bytes(), salt, data])
    }
}

/// Sixteen bytes no other file has. They are no secret: std's hash keys come from the system's
/// random source, which is all a salt needs.
fn salt() -> [u8; 16] {
    use std::hash::{BuildHasher, RandomState};
    let mut hash = Sha256::new();
    for i in 0..4u8 {
        hash.update(RandomState::new().hash_one(i).to_be_bytes());
    }
    let mut out = [0; 16];
    out.copy_from_slice(&hash.finalize()[..16]);
    out
}

/// `text` locked with `password`, as the text of a file.
pub fn seal(text: &str, password: &str, rounds: u32) -> String {
    let salt = salt();
    let keys = Keys::new(password, &salt, rounds);
    let mut data = text.as_bytes().to_vec();
    keys.apply(&mut data);
    let file = Sealed {
        ctbrowser_backup: VERSION,
        rounds,
        tag: STANDARD.encode(keys.tag(rounds, &salt, &data)),
        salt: STANDARD.encode(salt),
        data: STANDARD.encode(data),
    };
    serde_json::to_string(&file).unwrap_or_default()
}

/// What [`seal`] locked; `None` for another password, a changed file, or no such file at all.
pub fn open(file: &str, password: &str) -> Option<String> {
    let file: Sealed = serde_json::from_str(file.trim_start_matches('\u{feff}')).ok()?;
    if file.ctbrowser_backup != VERSION || !(1..=MAX_ROUNDS).contains(&file.rounds) {
        return None;
    }
    let salt = STANDARD.decode(file.salt).ok()?;
    let mut data = STANDARD.decode(file.data).ok()?;
    let tag = STANDARD.decode(file.tag).ok()?;
    let keys = Keys::new(password, &salt, file.rounds);
    let right = keys.tag(file.rounds, &salt, &data);
    // Every byte is looked at, whichever differs.
    let differ = right.iter().zip(&tag).fold(0, |d, (a, b)| d | (a ^ b));
    if tag.len() != right.len() || differ != 0 {
        return None;
    }
    keys.apply(&mut data);
    String::from_utf8(data).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// RFC 4231, cases 1, 2 and 6 (a key longer than the block).
    #[test]
    fn hmac_gives_the_rfc_answers() {
        let mac = |key: &[u8], data: &[u8]| hex(&Hmac::new(key).mac(&[data]));
        assert_eq!(
            mac(&[0x0b; 20], b"Hi There"),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            mac(b"Jefe", b"what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            mac(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            ),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    /// RFC 7914 §11 (its first 32 bytes).
    #[test]
    fn pbkdf2_gives_the_rfc_answers() {
        assert_eq!(
            hex(&pbkdf2(b"passwd", b"salt", 1)),
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc"
        );
        assert_eq!(
            hex(&pbkdf2(b"Password", b"NaCl", 80_000)),
            "4ddcd8f60b98be21830cee5ef22701f9641a4418d04c0414aeff08876b34ab56"
        );
    }

    #[test]
    fn only_the_password_opens_what_it_locked() {
        let text = "Kopi ☕ ".repeat(30);
        let file = seal(&text, "rahasia 1", 10);
        assert_eq!(open(&file, " rahasia 1 ").as_deref(), Some(text.as_str()));
        assert_eq!(open(&file, "rahasia 2"), None);
        assert!(!file.contains("Kopi"));
        // The same text and password never give the same file.
        assert_ne!(file, seal(&text, "rahasia 1", 10));
        assert_eq!(open(&seal("", "p", 1), "p").as_deref(), Some(""));
    }

    #[test]
    fn a_changed_file_does_not_open() {
        let file = seal("settings", "p", 10);
        let change = |key: &str, value: serde_json::Value| {
            let mut v: serde_json::Value = serde_json::from_str(&file).unwrap();
            v[key] = value;
            v.to_string()
        };
        assert!(open(&file, "p").is_some());
        for bad in [
            change("data", STANDARD.encode("settinga").into()),
            change("tag", "".into()),
            change("rounds", 11.into()),
            change("rounds", 0.into()),
            change("rounds", u32::MAX.into()),
            change("salt", STANDARD.encode([0; 16]).into()),
            change("ctbrowser_backup", 2.into()),
            "<html>".into(),
            String::new(),
        ] {
            assert_eq!(open(&bad, "p"), None, "{bad}");
        }
    }
}
