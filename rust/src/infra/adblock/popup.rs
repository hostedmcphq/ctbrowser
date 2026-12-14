//! `$popup` rules (docs/09 §3.7). `adblock` 0.13.5 drops every rule with the `popup` option, so
//! the hostname ones (`||ads.example^$popup`, the shape of EasyList's pop-up sections) are
//! collected here when the engine is built, minus their `@@` exceptions. Rules limited to some
//! sites (`domain=`) or to a path are left out: closing a tab on a guess would break pages.

use std::collections::HashSet;

/// Hosts named by `||host^$popup` rules in `texts`, without those of `@@||host^$popup` rules;
/// sorted, so the same lists give the same `engine.meta.json`.
pub fn popup_hosts<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut hosts = HashSet::new();
    let mut allowed = HashSet::new();
    for text in texts {
        for line in text.lines() {
            if let Some((host, exception)) = popup_rule(line) {
                if exception {
                    allowed.insert(host);
                } else {
                    hosts.insert(host);
                }
            }
        }
    }
    let mut out: Vec<String> = hosts.difference(&allowed).cloned().collect();
    out.sort();
    out
}

/// True when `host` or a domain above it is in `hosts` (the `||` anchor).
pub fn host_listed(hosts: &HashSet<String>, host: &str) -> bool {
    if hosts.is_empty() {
        return false;
    }
    let mut rest = host;
    loop {
        if hosts.contains(rest) {
            return true;
        }
        match rest.split_once('.') {
            Some((_, up)) if up.contains('.') => rest = up,
            _ => return false,
        }
    }
}

/// `(host, is_exception)` for a line shaped `[@@]||host^$popup[,third-party|3p|important]`.
fn popup_rule(line: &str) -> Option<(String, bool)> {
    let line = line.trim();
    if !line.contains("popup") {
        return None;
    }
    let (exception, rule) = match line.strip_prefix("@@") {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    let (pattern, options) = rule.strip_prefix("||")?.split_once('$')?;
    let host = pattern.strip_suffix('^')?;
    let valid_host = host.contains('.')
        && !host.starts_with('.')
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-');
    if !valid_host {
        return None;
    }
    let mut popup = false;
    for option in options.split(',') {
        match option.trim() {
            "popup" => popup = true,
            "third-party" | "3p" | "important" => {}
            _ => return None,
        }
    }
    popup.then(|| (host.to_string(), exception))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostname_popup_rules_are_kept_and_others_left_out() {
        let list = "! comment\n\
            ||pop.example^$popup\n\
            ||ads.example^$popup,third-party\n\
            ||site.example^$popup,domain=news.example\n\
            ||path.example/ad^$popup\n\
            ||plain.example^\n\
            ||freed.example^$popup\n\
            @@||freed.example^$popup\n";
        assert_eq!(popup_hosts([list]), vec!["ads.example", "pop.example"]);
    }

    #[test]
    fn subdomains_match_their_listed_domain() {
        let hosts: HashSet<String> = ["pop.example".to_string()].into();
        assert!(host_listed(&hosts, "pop.example"));
        assert!(host_listed(&hosts, "www.pop.example"));
        assert!(!host_listed(&hosts, "notpop.example"));
        assert!(!host_listed(&hosts, "example"));
    }
}
