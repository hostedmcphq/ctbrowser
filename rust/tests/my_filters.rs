//! My filters: the user's own rules, checked before the lists
//! (docs/decisions/2026-12-07-setelan-via.md §5.1).

mod common;

use adblock::lists::{FilterSet, ParseOptions};
use adblock::Engine;
use common::{context, fixture, TempDir};
use ct_core::app::AppContext;
use ct_core::domain::error::DomainError;
use ct_core::domain::model::{EngineStatus, InvalidLine, RequestInfo, Verdict};

/// A context with the fixture list as its engine.
fn with_lists(dir: &TempDir) -> AppContext {
    let c = context(dir);
    let mut set = FilterSet::new(false);
    set.add_filter_list(fixture("adblock_fixture.txt"), ParseOptions::default());
    c.adblock.install(
        Engine::new_with_filter_set(set),
        EngineStatus::Starter { rules: 0 },
    );
    c
}

fn req(url: &str, source: &str) -> RequestInfo {
    RequestInfo {
        url: url.into(),
        source_url: source.into(),
        is_main_frame: false,
        accept: Some("*/*".into()),
        tab_id: 3,
    }
}

fn blocked(c: &AppContext, url: &str, source: &str) -> bool {
    matches!(
        c.adblock.check(&req(url, source)),
        Verdict::Block | Verdict::Redirect { .. }
    )
}

#[test]
fn user_block_blocks_what_lists_allow() {
    let dir = TempDir::new("mf_block");
    let c = with_lists(&dir);
    let url = "https://mine.example/x.js";
    assert!(!blocked(&c, url, "https://news.example/"));
    c.my_filters.set("||mine.example^").unwrap();
    assert!(blocked(&c, url, "https://news.example/"));
}

#[test]
fn user_rules_work_without_any_list_engine() {
    let dir = TempDir::new("mf_alone");
    let c = context(&dir);
    c.my_filters.set("||mine.example^").unwrap();
    assert!(blocked(
        &c,
        "https://mine.example/x.js",
        "https://news.example/"
    ));
}

#[test]
fn user_exception_frees_what_lists_block_and_the_request_is_still_logged() {
    let dir = TempDir::new("mf_exception");
    let c = with_lists(&dir);
    let url = "https://tracker.example/t.js";
    assert!(blocked(&c, url, "https://news.example/"));
    c.my_filters.set("@@||tracker.example^").unwrap();
    assert!(!blocked(&c, url, "https://news.example/"));
    let report = c.adblock.tab_requests(3, "https://news.example/");
    let row = report
        .sites
        .iter()
        .find(|s| s.site == "tracker.example")
        .expect("logged");
    assert_eq!((row.allowed, row.blocked), (1, 1));
}

#[test]
fn user_domain_rule_blocks_navigation_to_it() {
    let dir = TempDir::new("mf_nav");
    let c = with_lists(&dir);
    assert_eq!(
        c.adblock.check_navigation("https://mine.example/page"),
        Verdict::Allow
    );
    c.my_filters.add("||mine.example^").unwrap();
    assert_eq!(
        c.adblock.check_navigation("https://mine.example/page"),
        Verdict::Block
    );
    assert_eq!(
        c.adblock.check_navigation("https://sub.mine.example/"),
        Verdict::Block
    );
}

#[test]
fn user_link_rule_blocks_only_that_address() {
    let dir = TempDir::new("mf_link");
    let c = with_lists(&dir);
    // "Block link" (§6): a page address, so `$document`; a frame showing it too.
    c.my_filters
        .add("|https://a.example/p?x=1|$document,subdocument")
        .unwrap();
    assert_eq!(
        c.adblock.check_navigation("https://a.example/p?x=1"),
        Verdict::Block
    );
    assert_eq!(
        c.adblock.check_navigation("https://a.example/p?x=2"),
        Verdict::Allow
    );
    assert_eq!(
        c.adblock.check_navigation("https://a.example/"),
        Verdict::Allow
    );
}

#[test]
fn user_element_rule_hides_on_its_host_only() {
    let dir = TempDir::new("mf_element");
    let c = with_lists(&dir);
    c.my_filters.add("news.example##.promo").unwrap();
    assert!(c
        .adblock
        .cosmetic("https://news.example/a")
        .css
        .contains(".promo"));
    assert!(!c
        .adblock
        .cosmetic("https://other.example/a")
        .css
        .contains(".promo"));
    // The lists' own selectors stay.
    assert!(c
        .adblock
        .cosmetic("https://news.example/a")
        .css
        .contains(".sponsored"));
}

#[test]
fn a_broken_user_selector_does_not_take_the_list_selectors_with_it() {
    let dir = TempDir::new("mf_broken_css");
    let c = with_lists(&dir);
    c.my_filters.add("news.example##div[").unwrap();
    let css = c.adblock.cosmetic("https://news.example/a").css;
    // Each user selector is its own CSS rule: a browser drops only the rule it cannot parse.
    let rule = css
        .lines()
        .find(|l| l.contains(".sponsored"))
        .expect("list rule");
    assert!(!rule.contains("div["), "{css}");
}

#[test]
fn user_cosmetic_exception_unhides_a_list_selector() {
    let dir = TempDir::new("mf_unhide");
    let c = with_lists(&dir);
    c.my_filters.set("news.example#@#.sponsored").unwrap();
    assert!(!c
        .adblock
        .cosmetic("https://news.example/a")
        .css
        .contains(".sponsored"));
}

#[test]
fn user_generic_rules_join_the_class_and_id_answer() {
    let dir = TempDir::new("mf_generic");
    let c = with_lists(&dir);
    c.my_filters.set("##.my-ad").unwrap();
    let css = c.adblock.hidden(
        "https://news.example/",
        &["my-ad".into(), "ad-banner".into()],
        &[],
    );
    assert!(css.contains(".my-ad"), "{css}");
    assert!(css.contains(".ad-banner"), "{css}");
}

#[test]
fn invalid_lines_are_kept_and_reported_by_number() {
    let dir = TempDir::new("mf_invalid");
    let c = with_lists(&dir);
    let text = "||ok.example^\n||bad.example^$nonsense-option\n! a comment\n\n[Adblock Plus 2.0]";
    let r = c.my_filters.set(text).unwrap();
    assert_eq!(r.rules, 1);
    assert_eq!(
        r.invalid,
        vec![InvalidLine {
            line: 2,
            text: "||bad.example^$nonsense-option".into()
        }]
    );
    let stored = c.my_filters.get().unwrap();
    assert_eq!(stored.text, text);
    assert_eq!(stored.rules, 1);
    assert!(blocked(
        &c,
        "https://ok.example/a.js",
        "https://news.example/"
    ));
}

#[test]
fn add_does_not_repeat_and_remove_takes_exactly_that_line() {
    let dir = TempDir::new("mf_add_remove");
    let c = with_lists(&dir);
    c.my_filters.set("||one.example^\n! keep me").unwrap();
    c.my_filters.add("||two.example^").unwrap();
    let again = c.my_filters.add("||two.example^").unwrap();
    assert_eq!(again.rules, 2);
    assert_eq!(
        c.my_filters.get().unwrap().text,
        "||one.example^\n! keep me\n||two.example^"
    );
    // The user edits another line meanwhile; Undo still takes only its own.
    c.my_filters
        .set("||one.example^\n! keep me\n||two.example^\n||three.example^")
        .unwrap();
    c.my_filters.remove("||two.example^").unwrap();
    assert_eq!(
        c.my_filters.get().unwrap().text,
        "||one.example^\n! keep me\n||three.example^"
    );
    assert!(!blocked(
        &c,
        "https://two.example/a.js",
        "https://news.example/"
    ));
}

#[test]
fn rules_survive_a_restart() {
    let dir = TempDir::new("mf_restart");
    {
        let c = with_lists(&dir);
        c.my_filters.set("||mine.example^").unwrap();
    }
    let c = context(&dir);
    c.my_filters.load().unwrap();
    assert!(blocked(
        &c,
        "https://mine.example/x.js",
        "https://news.example/"
    ));
}

#[test]
fn more_than_10000_lines_is_refused() {
    let dir = TempDir::new("mf_limit");
    let c = with_lists(&dir);
    let text = (0..10_001)
        .map(|i| format!("||h{i}.example^"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(matches!(
        c.my_filters.set(&text),
        Err(DomainError::InvalidInput(_))
    ));
    assert_eq!(c.my_filters.get().unwrap().text, "");
}

#[test]
fn empty_user_filters_leave_the_lists_as_they_were() {
    let dir = TempDir::new("mf_empty");
    let c = with_lists(&dir);
    c.my_filters.set("||mine.example^").unwrap();
    c.my_filters.set("").unwrap();
    assert!(!blocked(
        &c,
        "https://mine.example/x.js",
        "https://news.example/"
    ));
    assert!(blocked(
        &c,
        "https://ads.example/x.js",
        "https://news.example/"
    ));
}
