//! User scripts (docs/superpowers/specs/2026-12-19-five-features-design.md §5): the
//! `==UserScript==` header, Chrome match patterns, and the guarded source each platform injects
//! at document start. Never fetched from a URL, never run in incognito (the platforms ask only
//! for normal tabs), no `GM_*` API.

use std::sync::Arc;

use parking_lot::RwLock;
use url::{Position, Url};

use crate::domain::error::{DomainError, Result};
use crate::domain::model::{RunAt, UserScript};
use crate::domain::ports::ScriptRepo;
use crate::domain::time::now_ms;

/// The largest source kept: a script is typed or imported, never a bundle.
pub const MAX_SOURCE: usize = 1_048_576;

/// What the header says.
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub name: String,
    /// `@match` (valid patterns only) and `@include`, in order.
    pub matches: Vec<String>,
    /// `@exclude-match` and `@exclude`.
    pub excludes: Vec<String>,
    pub run_at: RunAt,
}

/// Reads the `// ==UserScript==` block. `document-idle` and a missing `@run-at` run at
/// `document-end`. With no `@name`, the first site stands in.
pub fn parse(source: &str) -> Header {
    let mut open = false;
    let mut name: Option<String> = None;
    let mut matches = Vec::new();
    let mut excludes = Vec::new();
    let mut run_at = RunAt::End;
    for line in source.lines() {
        let t = line.trim();
        if !open {
            open = t.starts_with("//") && t.trim_start_matches('/').trim() == "==UserScript==";
            continue;
        }
        let Some(body) = t.strip_prefix("//").map(str::trim) else {
            if t.is_empty() {
                continue;
            }
            break;
        };
        if body == "==/UserScript==" {
            break;
        }
        let Some(field) = body.strip_prefix('@') else {
            continue;
        };
        let (key, value) = field
            .split_once(char::is_whitespace)
            .map(|(k, v)| (k, v.trim()))
            .unwrap_or((field, ""));
        if value.is_empty() {
            continue;
        }
        match key {
            "name" if name.is_none() => name = Some(value.to_string()),
            "match" if Pattern::parse(value).is_some() => matches.push(value.to_string()),
            "include" => matches.push(value.to_string()),
            "exclude-match" | "exclude" => excludes.push(value.to_string()),
            "run-at" => {
                run_at = if value == "document-start" {
                    RunAt::Start
                } else {
                    RunAt::End
                }
            }
            _ => {}
        }
    }
    Header {
        name: name
            .or_else(|| matches.first().cloned())
            .unwrap_or_default(),
        matches,
        excludes,
        run_at,
    }
}

/// True when `url` is one of `include` and none of `exclude`. An entry that reads as a Chrome
/// match pattern is one; anything else is a `*` glob over the whole address.
pub fn matches(include: &[&str], exclude: &[&str], url: &str) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    let any = |list: &[&str]| list.iter().any(|s| Matcher::new(s).matches(&url));
    any(include) && !any(exclude)
}

#[derive(Debug, Clone, PartialEq)]
enum Host {
    Any,
    /// `*.example.com`: the domain and every subdomain.
    Domain(String),
    Exact(String),
}

#[derive(Debug, Clone, PartialEq)]
struct Pattern {
    /// None: http or https.
    scheme: Option<String>,
    host: Host,
    /// None: any port.
    port: Option<u16>,
    path: String,
}

impl Pattern {
    fn parse(s: &str) -> Option<Pattern> {
        if s == "<all_urls>" {
            return Some(Pattern {
                scheme: None,
                host: Host::Any,
                port: None,
                path: "/*".into(),
            });
        }
        let (scheme, rest) = s.split_once("://")?;
        let scheme = match scheme {
            "*" => None,
            "http" | "https" => Some(scheme.to_string()),
            _ => return None,
        };
        let slash = rest.find('/')?;
        let (authority, path) = rest.split_at(slash);
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, "*")) => (h, None),
            Some((h, p)) => (h, Some(p.parse().ok()?)),
            None => (authority, None),
        };
        let host = if host == "*" {
            Host::Any
        } else if let Some(domain) = host.strip_prefix("*.") {
            Host::Domain(normal_host(domain)?)
        } else {
            Host::Exact(normal_host(host)?)
        };
        Some(Pattern {
            scheme,
            host,
            port,
            path: path.to_string(),
        })
    }

    /// Scheme, host and port: the part an origin decides.
    fn origin_matches(&self, url: &Url) -> bool {
        let scheme = url.scheme();
        if scheme != "http" && scheme != "https" {
            return false;
        }
        if self.scheme.as_deref().is_some_and(|s| s != scheme) {
            return false;
        }
        let host = url.host_str().unwrap_or("");
        let host_ok = match &self.host {
            Host::Any => true,
            Host::Domain(d) => {
                host == d
                    || host
                        .strip_suffix(d.as_str())
                        .is_some_and(|h| h.ends_with('.'))
            }
            Host::Exact(h) => host == h,
        };
        host_ok
            && self
                .port
                .is_none_or(|p| url.port_or_known_default() == Some(p))
    }

    /// A JavaScript RegExp source for `location.href` without its fragment.
    fn regex(&self) -> String {
        let scheme = self
            .scheme
            .as_deref()
            .map(escape)
            .unwrap_or("https?".into());
        let host = match &self.host {
            Host::Any => "[^/:]+".to_string(),
            Host::Domain(d) => format!("(?:[^/:]+\\.)?{}", escape(d)),
            Host::Exact(h) => escape(h),
        };
        let port = match self.port {
            None => "(?::\\d+)?".to_string(),
            Some(p @ (80 | 443)) => format!("(?::{p})?"),
            Some(p) => format!(":{p}"),
        };
        format!("^{scheme}://{host}{port}{}$", glob_regex(&self.path))
    }
}

/// Host as `Url` writes it (lowercase, punycode), so it compares with the page's.
fn normal_host(host: &str) -> Option<String> {
    if host.is_empty() || host.contains('*') {
        return None;
    }
    Url::parse(&format!("http://{host}/"))
        .ok()?
        .host_str()
        .map(str::to_string)
}

#[derive(Debug, Clone)]
enum Matcher {
    Pattern(Pattern),
    Glob(String),
}

impl Matcher {
    fn new(s: &str) -> Matcher {
        Pattern::parse(s)
            .map(Matcher::Pattern)
            .unwrap_or_else(|| Matcher::Glob(s.to_string()))
    }

    fn matches(&self, url: &Url) -> bool {
        match self {
            Matcher::Pattern(p) => {
                let path = &url[Position::BeforePath..Position::AfterQuery];
                p.origin_matches(url) && glob(&p.path, path)
            }
            Matcher::Glob(g) => glob(g, &url[..Position::AfterQuery]),
        }
    }

    /// Some page of `url`'s origin could match: the platforms inject per origin.
    fn may_match_origin(&self, url: &Url) -> bool {
        match self {
            Matcher::Pattern(p) => p.origin_matches(url),
            Matcher::Glob(g) => glob_prefix(g, &format!("{}/", &url[..Position::BeforePath])),
        }
    }

    fn regex(&self) -> String {
        match self {
            Matcher::Pattern(p) => p.regex(),
            Matcher::Glob(g) => format!("^{}$", glob_regex(g)),
        }
    }
}

/// `*` matches any run of characters; everything else matches itself.
fn glob(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    let (mut pi, mut ti) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if let Some((sp, st)) = star {
            pi = sp + 1;
            ti = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|c| *c == '*')
}

/// Some text that starts with `prefix` matches the glob.
fn glob_prefix(pattern: &str, prefix: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = prefix.chars().collect();
    // reach[i]: the glob's first i characters can consume the prefix read so far.
    let mut reach = vec![false; p.len() + 1];
    reach[0] = true;
    for i in 0..p.len() {
        if p[i] == '*' && reach[i] {
            reach[i + 1] = true;
        }
    }
    for c in t {
        let mut next = vec![false; p.len() + 1];
        for i in 0..p.len() {
            if !reach[i] {
                continue;
            }
            if p[i] == '*' {
                next[i] = true;
            } else if p[i] == c {
                next[i + 1] = true;
            }
        }
        for i in 0..p.len() {
            if p[i] == '*' && next[i] {
                next[i + 1] = true;
            }
        }
        if !next.iter().any(|r| *r) {
            return false;
        }
        reach = next;
    }
    true
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if "\\^$.|?*+()[]{}/".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn glob_regex(g: &str) -> String {
    g.split('*').map(escape).collect::<Vec<_>>().join(".*")
}

struct Compiled {
    script: UserScript,
    include: Vec<Matcher>,
    exclude: Vec<Matcher>,
}

impl Compiled {
    fn new(id: i64, source: String, enabled: bool) -> Compiled {
        let h = parse(&source);
        Compiled {
            include: h.matches.iter().map(|s| Matcher::new(s)).collect(),
            exclude: h.excludes.iter().map(|s| Matcher::new(s)).collect(),
            script: UserScript {
                id,
                name: h.name,
                matches: h.matches,
                excludes: h.excludes,
                run_at: h.run_at,
                enabled,
                source,
            },
        }
    }

    /// The script in its own function and `try`, in the main frame only, run when the address
    /// (without its fragment) is one of its sites and none of its exclusions.
    fn wrapped(&self) -> String {
        let list = |m: &[Matcher]| {
            serde_json::to_string(&m.iter().map(Matcher::regex).collect::<Vec<_>>())
                .unwrap_or_else(|_| "[]".into())
        };
        let start = match self.script.run_at {
            RunAt::Start => "run();",
            RunAt::End => {
                "if(document.readyState===\"loading\")\
                 document.addEventListener(\"DOMContentLoaded\",run,{once:true});else run();"
            }
        };
        format!(
            "(function(){{if(window.top!==window)return;var u=location.href.split(\"#\")[0];\
             var t=function(l){{return l.some(function(r){{return new RegExp(r).test(u)}})}};\
             if(!t({})||t({}))return;\
             var run=function(){{try{{\n{}\n}}catch(e){{console.error(e)}}}};{start}}})();",
            list(&self.include),
            list(&self.exclude),
            self.script.source
        )
    }
}

pub struct UserScriptService {
    repo: Arc<dyn ScriptRepo>,
    scripts: RwLock<Vec<Compiled>>,
}

impl UserScriptService {
    pub fn new(repo: Arc<dyn ScriptRepo>) -> Result<Self> {
        let scripts = repo
            .scripts()?
            .into_iter()
            .map(|(id, source, enabled)| Compiled::new(id, source, enabled))
            .collect();
        Ok(UserScriptService {
            repo,
            scripts: RwLock::new(scripts),
        })
    }

    pub fn list(&self) -> Result<Vec<UserScript>> {
        Ok(self
            .scripts
            .read()
            .iter()
            .map(|c| c.script.clone())
            .collect())
    }

    /// Stores a new script (no `id`) or replaces one's source. Refused when the header names
    /// no site or the source is over 1 MB.
    pub fn save(&self, id: Option<i64>, source: &str) -> Result<UserScript> {
        if source.len() > MAX_SOURCE {
            return Err(DomainError::InvalidInput("script over 1 MB".into()));
        }
        if parse(source).matches.is_empty() {
            return Err(DomainError::InvalidInput(
                "no @match or @include in the ==UserScript== header".into(),
            ));
        }
        let mut scripts = self.scripts.write();
        let (id, enabled) = match id {
            None => (self.repo.insert_script(source, now_ms())?, true),
            Some(id) => {
                if !self.repo.update_script(id, source)? {
                    return Err(DomainError::InvalidInput(format!("no script {id}")));
                }
                let enabled = scripts
                    .iter()
                    .find(|c| c.script.id == id)
                    .is_none_or(|c| c.script.enabled);
                (id, enabled)
            }
        };
        let compiled = Compiled::new(id, source.to_string(), enabled);
        let script = compiled.script.clone();
        match scripts.iter_mut().find(|c| c.script.id == id) {
            Some(slot) => *slot = compiled,
            None => scripts.push(compiled),
        }
        Ok(script)
    }

    pub fn set_enabled(&self, id: i64, enabled: bool) -> Result<()> {
        if !self.repo.set_script_enabled(id, enabled)? {
            return Err(DomainError::InvalidInput(format!("no script {id}")));
        }
        if let Some(c) = self.scripts.write().iter_mut().find(|c| c.script.id == id) {
            c.script.enabled = enabled;
        }
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.repo.delete_script(id)?;
        self.scripts.write().retain(|c| c.script.id != id);
        Ok(())
    }

    /// One guarded source per enabled script that may run on some page of `url`'s origin.
    pub fn for_url(&self, url: &str) -> Vec<String> {
        let Ok(url) = Url::parse(url) else {
            return Vec::new();
        };
        self.scripts
            .read()
            .iter()
            .filter(|c| c.script.enabled && c.include.iter().any(|m| m.may_match_origin(&url)))
            .map(Compiled::wrapped)
            .collect()
    }

    /// Every switched-on script, guarded, for a platform that registers them for all origins.
    pub fn all_enabled(&self) -> Vec<String> {
        self.scripts
            .read()
            .iter()
            .filter(|c| c.script.enabled)
            .map(Compiled::wrapped)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs() {
        assert!(glob("/a*", "/abc"));
        assert!(glob("*", ""));
        assert!(!glob("/a*c", "/abd"));
        assert!(glob("*b*", "abc"));
        assert!(glob_prefix("https://*.test/*", "https://a.test/"));
        assert!(glob_prefix("https://a.test/x*", "https://a.test/"));
        assert!(!glob_prefix("https://b.test/*", "https://a.test/"));
    }

    #[test]
    fn regex_for_a_pattern() {
        let p = Pattern::parse("*://*.example.com/a*").unwrap();
        assert_eq!(
            p.regex(),
            "^https?://(?:[^/:]+\\.)?example\\.com(?::\\d+)?\\/a.*$"
        );
    }
}
