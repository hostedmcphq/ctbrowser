//! OmniboxService local suggestions (docs/04 §7, docs/09 §4.2).

mod common;

use common::{context, TempDir};
use ct_core::domain::model::{SuggestionSource, Transition};

#[test]
fn ranking_and_inline_completion() {
    let dir = TempDir::new("omnibox");
    let ctx = context(&dir);
    let p = ctx.profile();
    let h = &p.history;
    for _ in 0..3 {
        h.record_visit(
            "https://www.kompas.com/",
            "Kompas.com",
            Transition::Typed,
            false,
        )
        .unwrap();
    }
    h.record_visit(
        "https://kompas.id/baca",
        "Kompas.id",
        Transition::Link,
        false,
    )
    .unwrap();
    h.record_visit(
        "https://news.example/kompas-review",
        "Review of kompas",
        Transition::Link,
        false,
    )
    .unwrap();
    ctx.profile()
        .bookmarks
        .add_bookmark(None, "https://kompasiana.com/", "Kompasiana")
        .unwrap();
    h.flush().unwrap();

    let s = ctx.profile().omnibox.local("kom", 8).unwrap();
    assert_eq!(s[0].url, "https://www.kompas.com/", "{s:?}");
    assert_eq!(s[0].inline_completion.as_deref(), Some("pas.com"));
    assert!(s
        .iter()
        .any(|x| x.url == "https://kompasiana.com/" && x.source == SuggestionSource::Bookmark));
    assert!(s.iter().skip(1).all(|x| x.inline_completion.is_none()));
    assert!(ctx.profile().omnibox.local("kom", 2).unwrap().len() <= 2);
    assert!(ctx.profile().omnibox.local("   ", 8).unwrap().is_empty());
    assert!(ctx
        .profile()
        .omnibox
        .local("kompas review", 8)
        .unwrap()
        .iter()
        .all(|x| x.inline_completion.is_none()));
}

#[test]
fn remote_suggestion_urls() {
    let dir = TempDir::new("omnibox_remote");
    let ctx = context(&dir);
    let p = ctx.profile();
    let o = &p.omnibox;
    assert_eq!(
        o.suggest_url("cuaca jak", "duckduckgo", true).as_deref(),
        Some("https://duckduckgo.com/ac/?q=cuaca+jak&type=list")
    );
    assert_eq!(o.suggest_url("c", "duckduckgo", true), None);
    assert_eq!(o.suggest_url("cuaca", "duckduckgo", false), None);
    assert_eq!(o.suggest_url("cuaca", "startpage", true), None);
    assert_eq!(
        o.parse_remote(r#"["cuaca",["cuaca jakarta","cuaca bandung"]]"#),
        ["cuaca jakarta", "cuaca bandung"]
    );
    assert!(o.parse_remote("<html>").is_empty());
}
