//! Blocking decisions and cosmetic CSS (docs/04 §3). `check` is the hot path: no I/O, no
//! write lock, `Allow` on anything unexpected.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use adblock::cosmetic_filter_cache::UrlSpecificResources;
use adblock::request::Request;
use adblock::Engine;
use arc_swap::{ArcSwap, ArcSwapOption};
use parking_lot::{Mutex, RwLock};

use super::procedural;
use super::stats::StatsService;
use crate::domain::model::{
    CosmeticPayload, EngineStatus, RequestInfo, SiteRequests, TabRequests, Verdict,
};
use crate::domain::url::registrable_domain;
use crate::infra::adblock::cosmetic_cache::CosmeticCache;

/// Runs procedural rules in the page, as the body of `function(R){…}` (procedural_runner).
const PROCEDURAL: &str = include_str!("procedural.js");

/// `function(R){…}`: runs the procedural rules `R` in the page. The host script calls it; the
/// fallback scripts (a redirect to another origin) define it once and call it with the payload's
/// `procedural`, without eval.
pub fn procedural_runner() -> String {
    format!("function(R){{\n{PROCEDURAL}\n}}")
}
use crate::infra::adblock::kind::{guess_kind, ResourceKind};
use crate::infra::adblock::popup::host_listed;
use crate::infra::adblock::resources::resources;

pub struct AdblockService {
    engine: ArcSwapOption<Engine>,
    /// My filters (docs/decisions/2026-12-07-setelan-via.md §5.1): the user's own rules,
    /// checked before `engine`. Empty for most people, so the hot path pays one atomic load.
    user: ArcSwapOption<Engine>,
    status: RwLock<EngineStatus>,
    allowlist: ArcSwap<HashSet<String>>,
    /// Hosts of `||host^$popup` rules, which the engine itself drops (docs/09 §3.7).
    popup_hosts: ArcSwap<HashSet<String>>,
    enabled: AtomicBool,
    cosmetic_enabled: AtomicBool,
    cosmetic_cache: CosmeticCache,
    /// Pages freed by an exception matching the document (`@@||site^$document`), per page URL.
    page_exceptions: Mutex<VecDeque<(String, bool)>>,
    pub stats: Arc<StatsService>,
}

const PAGE_EXCEPTION_CACHE: usize = 16;

impl AdblockService {
    pub fn new(stats: Arc<StatsService>) -> Self {
        crate::infra::adblock::domains::install();
        AdblockService {
            engine: ArcSwapOption::empty(),
            user: ArcSwapOption::empty(),
            status: RwLock::new(EngineStatus::Empty),
            allowlist: ArcSwap::from_pointee(HashSet::new()),
            popup_hosts: ArcSwap::from_pointee(HashSet::new()),
            enabled: AtomicBool::new(true),
            cosmetic_enabled: AtomicBool::new(true),
            cosmetic_cache: CosmeticCache::default(),
            page_exceptions: Mutex::default(),
            stats,
        }
    }

    /// Swaps in `engine` with the scriptlet and redirect resources attached.
    pub fn install(&self, mut engine: Engine, status: EngineStatus) {
        engine.use_resources(resources().iter().cloned());
        self.engine.store(Some(Arc::new(engine)));
        self.cosmetic_cache.clear();
        self.page_exceptions.lock().clear();
        *self.status.write() = status;
    }

    /// Swaps in the engine of My filters, or none when the user has no rules.
    pub fn install_user(&self, engine: Option<Engine>) {
        let engine = engine.map(|mut e| {
            e.use_resources(resources().iter().cloned());
            Arc::new(e)
        });
        self.user.store(engine);
        self.cosmetic_cache.clear();
        self.page_exceptions.lock().clear();
    }

    pub fn status(&self) -> EngineStatus {
        self.status.read().clone()
    }

    pub fn set_status(&self, status: EngineStatus) {
        *self.status.write() = status;
    }

    pub fn set_enabled(&self, adblock: bool, cosmetic: bool) {
        self.enabled.store(adblock, Ordering::Relaxed);
        self.cosmetic_enabled.store(cosmetic, Ordering::Relaxed);
    }

    pub fn set_popup_hosts(&self, hosts: Vec<String>) {
        self.popup_hosts
            .store(Arc::new(hosts.into_iter().collect()));
    }

    pub fn set_allowlist(&self, hosts: HashSet<String>) {
        self.allowlist.store(Arc::new(hosts));
    }

    pub fn allow_site(&self, host: &str, allowed: bool) {
        let mut next = HashSet::clone(&self.allowlist.load());
        if allowed {
            next.insert(host.to_string());
        } else {
            next.remove(host);
        }
        self.allowlist.store(Arc::new(next));
    }

    /// True when blocking applies to pages of `url` (global switch and site allowlist).
    pub fn site_enabled(&self, url: &str) -> bool {
        if !self.enabled.load(Ordering::Relaxed) {
            return false;
        }
        let allow = self.allowlist.load();
        if allow.is_empty() {
            return true;
        }
        registrable_domain(url).is_none_or(|d| !allow.contains(&d))
    }

    pub fn check(&self, req: &RequestInfo) -> Verdict {
        if req.is_main_frame {
            return Verdict::Allow;
        }
        // Every request is logged for the privacy report, also where nothing is blocked.
        let host = host_of(&req.url).map(bare_host).unwrap_or("");
        let allow = |s: &Self| {
            s.stats.request(req.tab_id, host, None);
            Verdict::Allow
        };
        if !self.site_enabled(&req.source_url) {
            return allow(self);
        }
        let main = self.engine.load();
        let user = self.user.load();
        if main.is_none() && user.is_none() {
            return allow(self);
        }
        if self.page_excepted(main.as_deref(), user.as_deref(), &req.source_url) {
            return allow(self);
        }
        let kind = guess_kind(&req.url, req.accept.as_deref(), false);
        let Ok(request) = Request::new(&req.url, &req.source_url, kind.as_adblock_str(), "GET")
        else {
            return allow(self);
        };
        // The user's rules first: their block blocks, their exception frees (§5.1).
        if let Some(user) = user.as_deref() {
            // Exceptions are looked up even where no block of the user's matched: a user `@@`
            // frees what the lists block.
            let mine = user.check_network_request_subset(&request, false, true);
            if mine.should_block() {
                self.stats.request(req.tab_id, host, Some(kind));
                return match mine.redirect {
                    Some(data_url) => Verdict::Redirect { data_url },
                    None => Verdict::Block,
                };
            }
            if mine.exception.is_some() {
                return allow(self);
            }
        }
        let Some(engine) = main.as_deref() else {
            return allow(self);
        };
        let result = engine.check_network_request(&request);
        if result.should_block() {
            self.stats.request(req.tab_id, host, Some(kind));
            return match result.redirect {
                Some(data_url) => Verdict::Redirect { data_url },
                None => Verdict::Block,
            };
        }
        self.stats.request(req.tab_id, host, None);
        match result.rewritten_url {
            Some(url) => Verdict::Rewrite { url },
            None => Verdict::Allow,
        }
    }

    /// A main-frame navigation (docs/09 §3.7): `Block` when a rule blocks the page itself (a
    /// hostname rule such as `||site^`, or `$document`), `Rewrite` when `removeparam` rules drop
    /// tracking parameters from the address, else `Allow`. The page's own site decides whether
    /// blocking applies.
    pub fn check_navigation(&self, url: &str) -> Verdict {
        if !self.site_enabled(url) {
            return Verdict::Allow;
        }
        let Ok(request) = Request::new(url, url, "document", "GET") else {
            return Verdict::Allow;
        };
        if let Some(user) = self.user.load().as_deref() {
            let mine = user.check_network_request_subset(&request, false, true);
            if mine.should_block() {
                return Verdict::Block;
            }
            if mine.exception.is_some() {
                return Verdict::Allow;
            }
        }
        let guard = self.engine.load();
        let Some(engine) = guard.as_deref() else {
            return Verdict::Allow;
        };
        let result = engine.check_network_request(&request);
        if result.should_block() {
            return Verdict::Block;
        }
        match result.rewritten_url {
            Some(clean) if clean != url => Verdict::Rewrite { url: clean },
            _ => Verdict::Allow,
        }
    }

    /// A page opened `url` in a new tab or window (docs/09 §3.7): true for an ad to close at
    /// once, because a `$popup` rule names its host or a rule blocks the page itself. The
    /// opener's site decides whether blocking applies; a closed pop-up counts on `tab_id`, the
    /// opener's shield.
    pub fn check_popup(&self, url: &str, opener: &str, tab_id: u32) -> bool {
        if !self.site_enabled(opener) {
            return false;
        }
        let host = host_of(url)
            .map(|h| h.rsplit('@').next().unwrap_or(h))
            .map(|h| h.split(':').next().unwrap_or(h).to_ascii_lowercase());
        let listed = host.is_some_and(|h| host_listed(&self.popup_hosts.load(), &h));
        let blocked = listed || matches!(self.check_navigation(url), Verdict::Block);
        if blocked {
            let host = host_of(url).map(bare_host).unwrap_or("");
            self.stats
                .request(tab_id, host, Some(ResourceKind::Document));
        }
        blocked
    }

    /// The privacy report's requests of `tab_id`, per registrable domain, as seen from the page
    /// `page_url`: most blocked first, then most allowed, then by name.
    pub fn tab_requests(&self, tab_id: u32, page_url: &str) -> TabRequests {
        let page_site = registrable_domain(page_url).unwrap_or_default();
        let (hosts, overflow) = self.stats.hosts(tab_id);
        let mut by_site: std::collections::HashMap<String, SiteRequests> = Default::default();
        for (host, c) in hosts {
            let site = registrable_domain(&host).unwrap_or(host);
            let row = by_site.entry(site.clone()).or_insert_with(|| SiteRequests {
                third_party: site != page_site,
                site,
                allowed: 0,
                blocked: 0,
                tracker_like: 0,
            });
            row.allowed += c.allowed;
            row.blocked += c.blocked;
            row.tracker_like += c.tracker_like;
        }
        let mut sites: Vec<SiteRequests> = by_site.into_values().collect();
        sites.sort_by(|a, b| {
            b.blocked
                .cmp(&a.blocked)
                .then(b.allowed.cmp(&a.allowed))
                .then(a.site.cmp(&b.site))
        });
        TabRequests {
            page_site,
            sites,
            overflow,
        }
    }

    pub fn cosmetic(&self, url: &str) -> CosmeticPayload {
        if !self.cosmetic_enabled.load(Ordering::Relaxed) || !self.site_enabled(url) {
            return CosmeticPayload::default();
        }
        let main = self.engine.load();
        let user = self.user.load();
        if main.is_none() && user.is_none() {
            return CosmeticPayload::default();
        }
        if self.page_excepted(main.as_deref(), user.as_deref(), url) {
            return CosmeticPayload::default();
        }
        let res = main
            .as_deref()
            .map(|e| e.url_cosmetic_resources(url))
            .unwrap_or_else(UrlSpecificResources::empty);
        let mine = user
            .as_deref()
            .map(|e| e.url_cosmetic_resources(url))
            .unwrap_or_else(UrlSpecificResources::empty);
        // A user `#@#` unhides list selectors too.
        let mut procedural: Vec<String> = Vec::new();
        let mut selectors: Vec<&String> = res
            .hide_selectors
            .iter()
            .filter(|s| !mine.exceptions.contains(*s))
            .filter(|s| !take_procedural(s, &mut procedural))
            .collect();
        selectors.sort(); // stable CSS for identical input
        let mut css = hide_rule(&selectors);
        // Each user selector is its own rule: one the browser cannot parse drops only itself.
        let mut own: Vec<&String> = mine
            .hide_selectors
            .iter()
            .filter(|s| !take_procedural(s, &mut procedural))
            .collect();
        own.sort();
        for s in own {
            css.push_str(&hide_rule(&[s]));
        }
        let mut script = res.injected_script;
        if !mine.injected_script.is_empty() {
            if !script.is_empty() {
                script.push('\n');
            }
            script.push_str(&mine.injected_script);
        }
        procedural.extend(
            res.procedural_actions
                .iter()
                .chain(&mine.procedural_actions)
                .filter_map(|json| procedural::from_adblock(json)),
        );
        procedural.sort();
        procedural.dedup();
        if let Some(host) = host_of(url) {
            let mut exceptions = res.exceptions;
            exceptions.extend(mine.exceptions);
            self.cosmetic_cache.remember(host, exceptions);
        }
        CosmeticPayload {
            css,
            script,
            generichide: res.generichide || mine.generichide,
            procedural,
        }
    }

    /// The document-start script for pages of `url`'s host: its hide CSS and scriptlets, or ""
    /// when there is nothing to inject. Every platform injects this same source (docs/09 §3.5).
    pub fn host_script(&self, url: &str) -> String {
        let p = self.cosmetic(url);
        if p.is_empty() {
            return String::new();
        }
        let mut out = String::from("(function(){if(window.__ctHost)return;window.__ctHost=1;");
        if p.generichide {
            out.push_str("window.__ctGenericHide=true;");
        }
        if !p.css.is_empty() {
            let css = serde_json::to_string(&p.css).unwrap_or_default();
            out.push_str(&format!(
                "var s=document.createElement(\"style\");s.textContent={css};\
                 (document.head||document.documentElement).appendChild(s);"
            ));
        }
        out.push_str("})();\n");
        if !p.procedural.is_empty() {
            let rules = serde_json::to_string(&p.procedural).unwrap_or_default();
            out.push_str(&format!("({})({rules});\n", procedural_runner()));
        }
        // Scriptlets, kept out of the page's globals. uBO's own wrapper declares
        // scriptletGlobals; its scriptlets read it (safe-self.js) and throw without it.
        if !p.script.is_empty() {
            out.push_str("(function(){\nconst scriptletGlobals = {};\n");
            out.push_str(&p.script);
            out.push_str("\n})();");
        }
        out
    }

    pub fn hidden(&self, url: &str, classes: &[String], ids: &[String]) -> String {
        if !self.cosmetic_enabled.load(Ordering::Relaxed) || !self.site_enabled(url) {
            return String::new();
        }
        let main = self.engine.load();
        let user = self.user.load();
        if main.is_none() && user.is_none() {
            return String::new();
        }
        if self.page_excepted(main.as_deref(), user.as_deref(), url) {
            return String::new();
        }
        let exceptions = host_of(url)
            .map(|h| self.cosmetic_cache.exceptions_for(h))
            .unwrap_or_default();
        let found = |e: &Engine| {
            e.hidden_class_id_selectors(classes.iter().take(500), ids.iter().take(500), &exceptions)
        };
        let mut css = main
            .as_deref()
            .map(|e| hide_rule(&found(e).iter().collect::<Vec<_>>()))
            .unwrap_or_default();
        if let Some(e) = user.as_deref() {
            for s in found(e) {
                css.push_str(&hide_rule(&[&s]));
            }
        }
        css
    }
}

impl AdblockService {
    /// uBO semantics kept by `adblock` (uBlock-issues#1501): an exception rule that matches the
    /// top document frees the whole page. Checked once per page URL, then cached.
    fn page_excepted(&self, main: Option<&Engine>, user: Option<&Engine>, page_url: &str) -> bool {
        if let Some((_, hit)) = self
            .page_exceptions
            .lock()
            .iter()
            .find(|(u, _)| u == page_url)
        {
            return *hit;
        }
        let hit = Request::new(page_url, page_url, "document", "GET")
            .map(|r| {
                [main, user].into_iter().flatten().any(|e| {
                    e.check_network_request_subset(&r, false, true)
                        .exception
                        .is_some()
                })
            })
            .unwrap_or(false);
        let mut cache = self.page_exceptions.lock();
        cache.push_front((page_url.to_string(), hit));
        cache.truncate(PAGE_EXCEPTION_CACHE);
        hit
    }
}

/// The host of an authority: no user info, no port, no IPv6 brackets.
fn bare_host(authority: &str) -> &str {
    let a = authority.rsplit('@').next().unwrap_or(authority);
    if let Some(rest) = a.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest);
    }
    a.split(':').next().unwrap_or(a)
}

fn host_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    Some(&rest[..end])
}

/// One rule per 1,000 selectors: a single invalid selector only voids its own block.
/// A procedural selector goes to `out` as a rule (or is dropped when it cannot run), not to CSS.
fn take_procedural(selector: &str, out: &mut Vec<String>) -> bool {
    if !procedural::is_procedural(selector) {
        return false;
    }
    out.extend(procedural::rule(selector, None));
    true
}

fn hide_rule(selectors: &[&String]) -> String {
    let mut out = String::new();
    for chunk in selectors.chunks(1000) {
        for (i, s) in chunk.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(s);
        }
        out.push_str("{display:none!important}\n");
    }
    out
}
