//! AdblockService against a fixture list (docs/04 §3.5).

mod common;

use std::sync::Arc;

use adblock::lists::{FilterSet, ParseOptions};
use adblock::Engine;
use common::{fixture, TempDir};
use ct_core::app::adblock::AdblockService;
use ct_core::app::stats::StatsService;
use ct_core::domain::model::{EngineStatus, RequestInfo, Verdict};
use ct_core::infra::sqlite::Db;

fn service(dir: &TempDir) -> AdblockService {
    let db = Arc::new(Db::open(&dir.0.join("ct.db")).unwrap());
    let stats = Arc::new(StatsService::new(db, 0));
    let s = AdblockService::new(stats);
    let mut set = FilterSet::new(false);
    set.add_filter_list(fixture("adblock_fixture.txt"), ParseOptions::default());
    s.install(
        Engine::new_with_filter_set(set),
        EngineStatus::Starter { rules: 0 },
    );
    s
}

fn req(url: &str, source: &str, accept: &str, main: bool) -> RequestInfo {
    RequestInfo {
        url: url.into(),
        source_url: source.into(),
        is_main_frame: main,
        accept: Some(accept.into()),
        tab_id: 7,
    }
}

#[test]
fn fixture_cases() {
    let dir = TempDir::new("adblock_cases");
    let s = service(&dir);
    let mut failures = Vec::new();
    let mut n = 0;
    for line in fixture("adblock_cases.tsv")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let c: Vec<&str> = line.split('\t').collect();
        let verdict = s.check(&req(c[0], c[1], c[2], c[3] == "1"));
        let blocked = !matches!(verdict, Verdict::Allow | Verdict::Rewrite { .. });
        if blocked != (c[4] == "block") {
            failures.push(format!("{line} → {verdict:?}"));
        }
        n += 1;
    }
    assert!(n >= 30);
    assert!(
        failures.is_empty(),
        "{} of {n} cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Every blocking host rule of the fixture, across resource types and pages: 120 generated cases.
#[test]
fn generated_cases() {
    let dir = TempDir::new("adblock_generated");
    let s = service(&dir);
    let kinds = [
        ("x.js", "*/*"),
        ("x.png", "image/png"),
        ("x", "application/json"),
        ("x.css", "text/css"),
        ("f", "text/html"),
        ("x.woff2", "*/*"),
    ];
    let pages = [
        "https://news.example/",
        "https://blog.example/a",
        "https://shop.example/",
    ];
    let mut n = 0;
    for host in ["ads.example", "sub.ads.example", "a.b.ads.example"] {
        for (file, accept) in kinds {
            for page in pages {
                let v = s.check(&req(&format!("https://{host}/{file}"), page, accept, false));
                assert_eq!(v, Verdict::Block, "{host}/{file} on {page}");
                n += 1;
            }
        }
    }
    for host in ["notads.example", "example.com", "ads.example.org"] {
        for (file, accept) in kinds {
            for page in pages {
                let v = s.check(&req(&format!("https://{host}/{file}"), page, accept, false));
                assert_eq!(v, Verdict::Allow, "{host}/{file} on {page}");
                n += 1;
            }
        }
    }
    // Main frames are never blocked by network rules.
    for page in pages {
        assert_eq!(
            s.check(&req("https://ads.example/", page, "text/html", true)),
            Verdict::Allow
        );
        n += 1;
    }
    assert!(n >= 100);
}

#[test]
fn allowlist_and_switches() {
    let dir = TempDir::new("adblock_allow");
    let s = service(&dir);
    let ad = req(
        "https://ads.example/x.js",
        "https://www.news.example/p",
        "*/*",
        false,
    );
    assert_eq!(s.check(&ad), Verdict::Block);

    s.allow_site("news.example", true);
    assert_eq!(
        s.check(&ad),
        Verdict::Allow,
        "allowlist works on the registrable domain"
    );
    assert!(!s.site_enabled("https://m.news.example/"));
    assert!(s.site_enabled("https://blog.example/"));
    s.allow_site("news.example", false);
    assert_eq!(s.check(&ad), Verdict::Block);

    s.set_enabled(false, true);
    assert_eq!(s.check(&ad), Verdict::Allow);
    assert_eq!(s.cosmetic("https://news.example/").css, "");
    s.set_enabled(true, false);
    assert_eq!(s.check(&ad), Verdict::Block);
    assert_eq!(
        s.cosmetic("https://news.example/").css,
        "",
        "cosmetic switch"
    );
}

#[test]
fn cosmetic_specific_generic_and_exceptions() {
    let dir = TempDir::new("adblock_cosmetic");
    let s = service(&dir);
    let news = s.cosmetic("https://news.example/article");
    assert!(news.css.contains(".sponsored"), "{}", news.css);
    assert!(news.css.contains("#top-ad"));
    assert!(news.css.ends_with("{display:none!important}\n"));
    assert!(!news.generichide);

    let other = s.cosmetic("https://shop.example/");
    assert!(!other.css.contains(".sponsored"));

    let generic = s.hidden(
        "https://news.example/article",
        &["ad-banner".into(), "generic-ad".into(), "content".into()],
        &[],
    );
    assert!(
        generic.contains(".ad-banner") && generic.contains(".generic-ad"),
        "{generic}"
    );
    assert!(!generic.contains(".content"));

    // blog.example#@#.generic-ad
    s.cosmetic("https://blog.example/");
    let blog = s.hidden(
        "https://blog.example/",
        &["ad-banner".into(), "generic-ad".into()],
        &[],
    );
    assert!(
        blog.contains(".ad-banner") && !blog.contains(".generic-ad"),
        "{blog}"
    );
}

#[test]
fn stats_count_per_tab() {
    let dir = TempDir::new("adblock_stats");
    let s = service(&dir);
    for _ in 0..3 {
        s.check(&req(
            "https://ads.example/x.js",
            "https://news.example/",
            "*/*",
            false,
        ));
    }
    s.check(&req(
        "https://tracker.example/collect",
        "https://news.example/",
        "*/*",
        false,
    ));
    let t = s.stats.tab(7);
    assert_eq!((t.blocked, t.trackers), (4, 1));
    s.stats.reset_tab(7);
    assert_eq!(s.stats.tab(7).blocked, 0);
    s.stats.flush().unwrap();
    let days = s.stats.summary(1).unwrap();
    assert_eq!(days.iter().map(|d| d.requests_blocked).sum::<u32>(), 4);
    assert_eq!(days[0].held, 0);

    // What the data saver held counts beside it, also when nothing else was blocked since.
    s.stats.count_held(12);
    s.stats.flush().unwrap();
    s.stats.count_held(3);
    s.stats.count_held(4_000_000_000);
    let days = s.stats.summary(1).unwrap();
    assert_eq!((days[0].requests_blocked, days[0].held), (4, 1015));
}

#[test]
fn no_engine_allows_everything() {
    let dir = TempDir::new("adblock_empty");
    let db = Arc::new(Db::open(&dir.0.join("ct.db")).unwrap());
    let s = AdblockService::new(Arc::new(StatsService::new(db, 0)));
    assert_eq!(
        s.check(&req(
            "https://ads.example/x.js",
            "https://news.example/",
            "*/*",
            false
        )),
        Verdict::Allow
    );
    assert_eq!(s.cosmetic("https://news.example/").css, "");
}

/// uBO resources (ADR-15): scriptlets reach the page script, `$redirect` returns a body,
/// trusted scriptlets run only from uBO's own lists.
#[test]
fn scriptlets_redirects_and_trust() {
    use ct_core::infra::adblock::resources::TRUSTED;

    let dir = TempDir::new("adblock_resources");
    let db = Arc::new(Db::open(&dir.0.join("ct.db")).unwrap());
    let s = AdblockService::new(Arc::new(StatsService::new(db, 0)));
    let mut set = FilterSet::new(false);
    set.add_filter_list(
        "news.example##+js(set-constant, adBlockDetected, false)\n||ads.example/tag.js$script,redirect=noopjs\nnews.example##+js(trusted-set-constant, untrustedOnly, 1)\n".into(),
        ParseOptions::default(),
    );
    set.add_filter_list(
        "blog.example##+js(trusted-set-constant, fromUbo, 1)\n".into(),
        ParseOptions {
            permissions: TRUSTED,
            ..ParseOptions::default()
        },
    );
    s.install(
        Engine::new_with_filter_set(set),
        EngineStatus::Starter { rules: 0 },
    );

    let news = s.cosmetic("https://news.example/a");
    assert!(
        news.script.contains("adBlockDetected"),
        "{}",
        &news.script[..news.script.len().min(300)]
    );
    assert!(
        news.script.contains("function setConstantFn"),
        "dependencies are included: {}",
        news.script.chars().take(600).collect::<String>()
    );
    assert!(
        !news.script.contains("untrustedOnly"),
        "trusted scriptlet from a normal list is dropped"
    );

    // The injected source wraps the scriptlets with the globals uBO's wrapper declares.
    let host = s.host_script("https://news.example/a");
    assert!(host.starts_with("(function(){if(window.__ctHost)return;"));
    assert!(host.contains("const scriptletGlobals = {};") && host.contains("adBlockDetected"));
    assert_eq!(s.host_script("https://plain.example/"), "");

    assert!(s
        .cosmetic("https://blog.example/")
        .script
        .contains("fromUbo"));

    match s.check(&req(
        "https://ads.example/tag.js",
        "https://news.example/",
        "*/*",
        false,
    )) {
        Verdict::Redirect { data_url } => assert!(
            data_url.starts_with("data:application/javascript;base64,"),
            "{data_url}"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn navigations_are_blocked_or_cleaned() {
    let dir = TempDir::new("adblock_navigation");
    let db = Arc::new(Db::open(&dir.0.join("ct.db")).unwrap());
    let s = AdblockService::new(Arc::new(StatsService::new(db, 0)));
    let mut set = FilterSet::new(false);
    set.add_filter_list(
        "||tracker-site.example^\n\
         ||cdn.example/ads/*\n\
         ||freed-site.example^\n\
         @@||freed-site.example^$document\n\
         $removeparam=utm_source\n\
         ||shop.example^$removeparam=ref\n"
            .to_string(),
        ParseOptions::default(),
    );
    s.install(
        Engine::new_with_filter_set(set),
        EngineStatus::Starter { rules: 0 },
    );

    // A hostname rule blocks the page itself (uBO "strict blocking"); a path rule does not.
    assert_eq!(
        s.check_navigation("https://tracker-site.example/landing"),
        Verdict::Block
    );
    assert_eq!(
        s.check_navigation("https://cdn.example/ads/page.html"),
        Verdict::Allow
    );
    assert_eq!(
        s.check_navigation("https://freed-site.example/"),
        Verdict::Allow,
        "a $document exception frees the page"
    );

    // removeparam: only the listed parameters go; the rest and the fragment stay.
    assert_eq!(
        s.check_navigation("https://news.example/a?id=4&utm_source=mail#top"),
        Verdict::Rewrite {
            url: "https://news.example/a?id=4#top".into()
        }
    );
    assert_eq!(
        s.check_navigation("https://shop.example/p?ref=feed&utm_source=x"),
        Verdict::Rewrite {
            url: "https://shop.example/p".into()
        }
    );
    assert_eq!(
        s.check_navigation("https://news.example/a?ref=feed"),
        Verdict::Allow,
        "a rule for one site leaves others alone"
    );
    assert_eq!(s.check_navigation("https://news.example/a"), Verdict::Allow);

    // The page's site in the allowlist, or blocking off: nothing changes.
    s.allow_site("tracker-site.example", true);
    assert_eq!(
        s.check_navigation("https://tracker-site.example/landing"),
        Verdict::Allow
    );
    s.set_enabled(false, true);
    assert_eq!(
        s.check_navigation("https://news.example/a?utm_source=mail"),
        Verdict::Allow
    );
}

/// Pop-ups (docs/09 §3.7): closed when a `$popup` rule names the host or the page itself is
/// blocked; the opener's site decides whether blocking applies.
#[test]
fn popup_ads_are_closed() {
    let dir = TempDir::new("adblock_popup");
    let db = Arc::new(Db::open(&dir.0.join("ct.db")).unwrap());
    let s = AdblockService::new(Arc::new(StatsService::new(db, 0)));
    let mut set = FilterSet::new(false);
    set.add_filter_list(
        "||blocked-site.example^\n".to_string(),
        ParseOptions::default(),
    );
    s.install(
        Engine::new_with_filter_set(set),
        EngineStatus::Starter { rules: 0 },
    );
    s.set_popup_hosts(vec!["pop.example".into()]);
    let opener = "https://news.example/article";

    assert!(s.check_popup("https://pop.example/x", opener, 3));
    assert!(
        s.check_popup("https://www.pop.example:443/x", opener, 3),
        "subdomain and port"
    );
    assert!(
        s.check_popup("https://blocked-site.example/", opener, 3),
        "a blocked page"
    );
    assert!(!s.check_popup("https://shop.example/", opener, 3));
    assert!(!s.check_popup("https://notpop.example/", opener, 3));

    // Ads allowed on the opener's site: its pop-ups stay.
    s.allow_site("news.example", true);
    assert!(!s.check_popup("https://pop.example/x", opener, 3));
}

/// The privacy report's request log (docs/decisions/2026-12-05-laporan-privasi.md §5.1).
#[test]
fn request_log_groups_by_site() {
    let dir = TempDir::new("adblock_log");
    let s = service(&dir);
    let page = "https://news.example/";
    for _ in 0..3 {
        s.check(&req("https://ads.example/x.js", page, "*/*", false));
    }
    s.check(&req("https://tracker.example/collect", page, "*/*", false));
    for _ in 0..2 {
        s.check(&req(
            "https://cdn.news.example/a.css",
            page,
            "text/css",
            false,
        ));
    }
    s.check(&req(
        "https://fonts.other.example/f.woff",
        page,
        "*/*",
        false,
    ));
    s.check(&req(page, page, "text/html", true));

    let r = s.tab_requests(7, page);
    assert_eq!(r.page_site, "news.example");
    assert_eq!(r.overflow, 0);
    let site = |name: &str| r.sites.iter().find(|x| x.site == name).cloned().unwrap();
    assert_eq!(r.sites[0].site, "ads.example", "most blocked first");
    let ads = site("ads.example");
    assert_eq!(
        (ads.blocked, ads.allowed, ads.tracker_like, ads.third_party),
        (3, 0, 0, true)
    );
    let own = site("news.example");
    assert_eq!(
        (own.allowed, own.blocked, own.third_party),
        (2, 0, false),
        "the main frame is not logged"
    );
    let other = site("other.example");
    assert_eq!((other.allowed, other.third_party), (1, true));
    assert_eq!(site("tracker.example").tracker_like, 1);
}

#[test]
fn request_log_counts_when_blocking_is_off() {
    let dir = TempDir::new("adblock_log_off");
    let s = service(&dir);
    s.allow_site("news.example", true);
    s.check(&req(
        "https://ads.example/x.js",
        "https://news.example/",
        "*/*",
        false,
    ));
    let r = s.tab_requests(7, "https://news.example/");
    let ads = r.sites.iter().find(|x| x.site == "ads.example").unwrap();
    assert_eq!((ads.allowed, ads.blocked), (1, 0));
}

#[test]
fn request_log_keeps_500_hosts() {
    let dir = TempDir::new("adblock_log_many");
    let s = service(&dir);
    for i in 0..510 {
        s.check(&req(
            &format!("https://h{i}.example/x.js"),
            "https://news.example/",
            "*/*",
            false,
        ));
    }
    let r = s.tab_requests(7, "https://news.example/");
    assert_eq!(r.sites.len(), 500);
    assert_eq!(r.overflow, 10);
}

#[test]
fn request_log_resets_with_the_tab() {
    let dir = TempDir::new("adblock_log_reset");
    let s = service(&dir);
    s.check(&req(
        "https://ads.example/x.js",
        "https://news.example/",
        "*/*",
        false,
    ));
    s.stats.reset_tab(7);
    let r = s.tab_requests(7, "https://news.example/");
    assert!(r.sites.is_empty());
    assert_eq!(r.overflow, 0);
}

#[test]
fn closed_popup_is_logged_blocked() {
    let dir = TempDir::new("adblock_log_popup");
    let s = service(&dir);
    s.set_popup_hosts(vec!["pop.example".into()]);
    assert!(s.check_popup("https://pop.example/x", "https://news.example/", 7));
    let r = s.tab_requests(7, "https://news.example/");
    let pop = r.sites.iter().find(|x| x.site == "pop.example").unwrap();
    assert_eq!((pop.blocked, pop.third_party), (1, true));
}

fn procedural(dir: &TempDir, rules: &str) -> AdblockService {
    let db = Arc::new(Db::open(&dir.0.join("ct.db")).unwrap());
    let s = AdblockService::new(Arc::new(StatsService::new(db, 0)));
    let mut set = FilterSet::new(false);
    set.add_filter_list(rules.into(), ParseOptions::default());
    s.install(
        Engine::new_with_filter_set(set),
        EngineStatus::Starter { rules: 0 },
    );
    s
}

#[test]
fn procedural_rules_reach_the_host_script() {
    let dir = TempDir::new("adblock_procedural");
    let s = procedural(
        &dir,
        "proc.example##div:has-text(Sponsored)\nproc.example##.card:upward(2):remove()",
    );
    let page = s.cosmetic("https://proc.example/");
    assert_eq!(page.css, "", "procedural selectors stay out of the CSS");
    assert_eq!(
        page.procedural,
        vec![
            r#"{"selector":[{"type":"css-selector","arg":".card"},{"type":"upward","arg":"2"}],"action":{"type":"remove"}}"#,
            r#"{"selector":[{"type":"css-selector","arg":"div"},{"type":"has-text","arg":"Sponsored"}],"action":null}"#,
        ]
    );
    let host = s.host_script("https://proc.example/a");
    assert!(host.contains(r#"})(["{\"selector\""#), "{host}");
    assert!(host.contains("MutationObserver"), "the runner is included");
    assert_eq!(s.host_script("https://other.example/"), "");

    // A user rule reaches the page too.
    let mut mine = FilterSet::new(false);
    mine.add_filter_list(
        "other.example##p:has-text(/buy now/i)".into(),
        ParseOptions::default(),
    );
    s.install_user(Some(Engine::new_with_filter_set(mine)));
    assert!(s.host_script("https://other.example/").contains("buy now"));
}

#[test]
fn a_page_with_only_procedural_rules_is_not_empty() {
    // The fallback scripts (a redirect to another origin) ask for this payload and need the rules.
    let dir = TempDir::new("adblock_procedural_payload");
    let s = procedural(&dir, "proc.example##div:has-text(Sponsored)");
    let page = s.cosmetic("https://proc.example/");
    assert!(page.css.is_empty() && page.script.is_empty() && !page.generichide);
    assert!(
        !page.is_empty(),
        "procedural rules alone are something to inject"
    );
    assert!(s.cosmetic("https://other.example/").is_empty());
}

#[test]
fn the_runner_is_one_function_of_the_rules() {
    let runner = ct_core::app::adblock::procedural_runner();
    assert!(runner.starts_with("function(R){"), "{runner}");
    assert!(runner.trim_end().ends_with('}'));
    assert!(runner.contains("MutationObserver"));
    let dir = TempDir::new("adblock_procedural_runner");
    let s = procedural(&dir, "proc.example##div:has-text(Sponsored)");
    assert!(s
        .host_script("https://proc.example/")
        .contains(&format!("({runner})(")));
}

#[test]
fn procedural_rules_follow_the_cosmetic_switch() {
    let dir = TempDir::new("adblock_procedural_switch");
    let s = procedural(&dir, "proc.example##div:has-text(Sponsored)");
    s.set_enabled(true, false);
    assert_eq!(s.host_script("https://proc.example/"), "");
}

#[test]
fn procedural_rules_skip_excepted_sites() {
    let dir = TempDir::new("adblock_procedural_site");
    let s = procedural(&dir, "proc.example##div:has-text(Sponsored)");
    s.allow_site("proc.example", true);
    assert_eq!(s.host_script("https://proc.example/"), "");
}
