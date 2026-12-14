//! Public suffixes and registrable domains (eTLD+1) from the Public Suffix List as data,
//! `rust/assets/psl.txt` made by tool/make_psl.py (docs/09 §8.4). Answers as `addr` over the
//! `psl` crate did (`tests/psl.rs`); that crate compiled the list into ~790 KB of machine code,
//! the list as data is ~47 KB compressed.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::OnceLock;

const LIST: &str = include_str!("../../assets/psl.txt");

const MAX_NAME_LEN: usize = 253;
const MAX_LABELS: usize = 127;
const MAX_LABEL_LEN: usize = 63;

/// A rule names this suffix.
const EXACT: u8 = 1;
/// `*.ck` kept as `ck`: any one label under it is a suffix.
const WILDCARD: u8 = 2;
/// `!www.ck` kept as `www.ck`: its first label is not part of the suffix.
const EXCEPTION: u8 = 4;
/// A name right under a wildcard that other rules go through (`r.cloud.int.apple` under
/// `*.cloud.int.apple`, because of `*.r.cloud.int.apple`). The `psl` crate's tree let such a name
/// shadow the wildcard, and this flag keeps its answers.
const SHADOWED: u8 = 8;

/// FNV-1a. The keys are the list's own rules, so a host name cannot steer the table, and a
/// lookup costs a fraction of SipHash's on the `check` hot path (docs/09 §8.4).
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// Every name the list mentions, with its flags.
type Rules = HashMap<&'static str, u8, BuildHasherDefault<Fnv>>;

fn rules() -> &'static Rules {
    static RULES: OnceLock<Rules> = OnceLock::new();
    RULES.get_or_init(|| {
        let mut r = Rules::default();
        let lines = || {
            LIST.lines()
                .filter(|l| !l.is_empty() && !l.starts_with("//"))
        };
        for line in lines() {
            let (rule, flag) = if let Some(rule) = line.strip_prefix('!') {
                (rule, EXCEPTION)
            } else if let Some(rule) = line.strip_prefix("*.") {
                (rule, WILDCARD)
            } else {
                (line, EXACT)
            };
            *r.entry(rule).or_default() |= flag;
        }
        let mut shadowed = Vec::new();
        for line in lines() {
            let mut name = line.trim_start_matches('!').trim_start_matches("*.");
            while let Some((_, parent)) = name.split_once('.') {
                if r.get(parent).is_some_and(|f| f & WILDCARD != 0) {
                    shadowed.push(name);
                }
                name = parent;
            }
        }
        for name in shadowed {
            *r.entry(name).or_default() |= SHADOWED;
        }
        r
    })
}

/// A valid domain name split at its public suffix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name<'a> {
    full: &'a str,
    suffix_len: usize,
    known: bool,
}

impl<'a> Name<'a> {
    /// The public suffix, with the trailing dot of a fully qualified name.
    pub fn suffix(&self) -> &'a str {
        &self.full[self.full.len() - self.suffix_len..]
    }

    /// The registrable domain: the suffix and one label before it. None when the whole name is
    /// a public suffix.
    pub fn root(&self) -> Option<&'a str> {
        if self.full.len() == self.suffix_len {
            return None;
        }
        let before = self.full.get(..self.full.len() - self.suffix_len - 1)?;
        let start = before.rfind('.').map_or(0, |i| i + 1);
        self.full.get(start..)
    }

    /// A rule of the list named the suffix, rather than the default "last label" rule.
    pub fn has_known_suffix(&self) -> bool {
        self.known
    }
}

/// `name` (lowercase; a trailing dot allowed) at its public suffix. None when it is not a valid
/// domain name: an empty or over-long label, a character other than letters, digits and inner
/// hyphens, or a numeric last label.
pub fn parse(name: &str) -> Option<Name<'_>> {
    let stripped = name.strip_suffix('.').unwrap_or(name);
    let valid = if stripped.contains('.') {
        valid_name(stripped)
    } else {
        valid_label(stripped, true)
    };
    if !valid {
        return None;
    }
    let (len, known) = suffix_len(stripped);
    Some(Name {
        full: name,
        suffix_len: len + (name.len() - stripped.len()),
        known,
    })
}

/// Bytes of the public suffix at the end of `name`, and whether a rule named it. Suffixes are
/// tried longest first; an exception rule gives up its first label; a wildcard covers one label
/// unless that label is shadowed.
fn suffix_len(name: &str) -> (usize, bool) {
    let r = rules();
    let flags = |s: &str| r.get(s).copied().unwrap_or(0);
    let mut start = 0;
    let mut here = flags(name);
    loop {
        let candidate = &name[start..];
        let next = candidate.find('.').map(|i| start + i + 1);
        if here & EXCEPTION != 0 {
            return (next.map_or(0, |n| name.len() - n), true);
        }
        // The parent's flags are the next candidate's: one lookup per label.
        let parent = next.map_or(0, |n| flags(&name[n..]));
        let wildcard = parent & WILDCARD != 0 && here & SHADOWED == 0;
        if here & EXACT != 0 || wildcard {
            return (candidate.len(), true);
        }
        match next {
            Some(n) => {
                start = n;
                here = parent;
            }
            None => return (candidate.len(), false),
        }
    }
}

fn valid_name(name: &str) -> bool {
    if name.chars().count() > MAX_NAME_LEN {
        return false;
    }
    let dots = name.matches('.').count();
    dots < MAX_LABELS
        && name
            .split('.')
            .enumerate()
            .all(|(i, label)| valid_label(label, i == dots))
}

fn valid_label(label: &str, last: bool) -> bool {
    let bad_edge = |c: char| c.is_ascii() && !c.is_ascii_alphanumeric();
    !label.is_empty()
        && label.chars().count() <= MAX_LABEL_LEN
        && !(last && label.parse::<f64>().is_ok())
        && !label.starts_with(bad_edge)
        && !label.ends_with(bad_edge)
        && !label.contains(|c: char| c != '-' && bad_edge(c))
}
