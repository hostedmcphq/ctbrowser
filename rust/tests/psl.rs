//! The Public Suffix List as data (`domain::psl`, docs/09 §8.4) answers as the `psl` crate behind
//! `addr` did: the same registrable domain, suffix and "known" for every rule of the list, and
//! the same domain for adblock's third-party checks.

use adblock::url_parser::ResolvesDomain;
use ct_core::domain::psl;
use ct_core::infra::adblock::domains::PslResolver;

const LIST: &str = include_str!("../assets/psl.txt");

/// Hosts around every rule (the rule, one and two labels under it, a wildcard filled in), plus
/// names that are not valid hosts.
fn hosts() -> Vec<String> {
    let mut out = Vec::new();
    for rule in LIST
        .lines()
        .filter(|l| !l.starts_with("//") && !l.is_empty())
    {
        let body = rule.trim_start_matches('!').trim_start_matches("*.");
        for h in [
            body.to_string(),
            format!("a.{body}"),
            format!("www.a.{body}"),
            format!("{body}."),
            format!("x-1.a.{body}"),
        ] {
            out.push(h);
        }
    }
    for h in [
        "localhost",
        "com",
        "example.com",
        "news.bbc.co.uk",
        "user.github.io",
        "github.io",
        "example.unknowntld",
        "a.b.example.unknowntld",
        "bücher.de",
        "www.bücher.de",
        "公司.cn",
        "www.公司.cn",
        "xn--55qx5d.cn",
        "a.xn--55qx5d.cn",
        "a..b",
        ".com",
        "-a.com",
        "a-.com",
        "a.123",
        "a.inf",
        "a.nan",
        "a_b.com",
        "a.b_c.com",
        "1.2.3.4",
        "",
        ".",
        "a.",
        "a.com..",
        "x.city.kawasaki.jp",
        "city.kawasaki.jp",
        "b.kawasaki.jp",
        "www.ck",
        "a.www.ck",
        "foo.ck",
        &"a".repeat(64),
        &format!("{}.com", "a".repeat(63)),
        &format!("{}.com", "a".repeat(64)),
        &format!("{}.com", "a.".repeat(130)),
    ] {
        out.push(h.to_string());
    }
    out
}

#[test]
fn every_rule_resolves_as_the_psl_crate_did() {
    let mut differ = Vec::new();
    for h in hosts() {
        let want = addr::parse_domain_name(&h).ok().map(|n| {
            (
                n.root().map(str::to_string),
                n.suffix().to_string(),
                n.has_known_suffix(),
            )
        });
        let got = psl::parse(&h).map(|n| {
            (
                n.root().map(str::to_string),
                n.suffix().to_string(),
                n.has_known_suffix(),
            )
        });
        if got != want {
            differ.push(format!("{h}: got {got:?}, want {want:?}"));
        }
    }
    assert!(
        differ.is_empty(),
        "{} hosts differ:\n{}",
        differ.len(),
        differ[..differ.len().min(20)].join("\n")
    );
}

#[test]
fn adblock_sees_the_same_domains() {
    let mut differ = Vec::new();
    for h in hosts() {
        let want = if h.is_empty() {
            (0, 0)
        } else {
            match addr::parse_domain_name(&h) {
                Err(_) => (0, h.len()),
                Ok(n) => (
                    h.len() - n.root().unwrap_or_else(|| n.suffix()).len(),
                    h.len(),
                ),
            }
        };
        let got = PslResolver.get_host_domain(&h);
        if got != want {
            differ.push(format!("{h}: got {got:?}, want {want:?}"));
        }
    }
    assert!(
        differ.is_empty(),
        "{} hosts differ:\n{}",
        differ.len(),
        differ[..differ.len().min(20)].join("\n")
    );
}

#[test]
fn registrable_domains_of_familiar_hosts() {
    let root = |h: &str| psl::parse(h).and_then(|n| n.root().map(str::to_string));
    assert_eq!(root("news.bbc.co.uk").as_deref(), Some("bbc.co.uk"));
    assert_eq!(root("user.github.io").as_deref(), Some("user.github.io"));
    assert_eq!(root("github.io"), None);
    assert_eq!(
        root("x.city.kawasaki.jp").as_deref(),
        Some("city.kawasaki.jp")
    );
    assert_eq!(root("b.kawasaki.jp"), None);
    assert_eq!(
        root("a.b.example.unknowntld").as_deref(),
        Some("example.unknowntld")
    );
    assert!(!psl::parse("example.unknowntld").unwrap().has_known_suffix());
    assert!(psl::parse("a..b").is_none());
}
