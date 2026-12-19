//! User scripts (docs/superpowers/specs/2026-12-19-five-features-design.md §5): header, match
//! patterns, storage and the source each platform injects.

mod common;

use common::{context, TempDir};
use ct_core::app::user_scripts::{matches, parse};
use ct_core::domain::error::DomainError;
use ct_core::domain::model::RunAt;

fn script(meta: &str, body: &str) -> String {
    format!("// ==UserScript==\n{meta}// ==/UserScript==\n{body}")
}

#[test]
fn header_fields_are_read() {
    let s = parse(&script(
        "// @name   Dark mode\n// @match *://*.example.com/*\n// @include https://x.test/a*\n\
         // @exclude-match *://example.com/login*\n// @run-at document-start\n",
        "1;",
    ));
    assert_eq!(s.name, "Dark mode");
    assert_eq!(s.matches, ["*://*.example.com/*", "https://x.test/a*"]);
    assert_eq!(s.excludes, ["*://example.com/login*"]);
    assert_eq!(s.run_at, RunAt::Start);

    let idle = parse(&script(
        "// @match https://a.test/*\n// @run-at document-idle\n",
        "",
    ));
    assert_eq!(idle.run_at, RunAt::End);
    assert_eq!(
        idle.name, "https://a.test/*",
        "no @name: the first site stands in"
    );
    assert_eq!(
        parse(&script("// @match https://a.test/*\n", "")).run_at,
        RunAt::End
    );
}

#[test]
fn save_without_a_site_is_refused() {
    let dir = TempDir::new("scripts_refused");
    let c = context(&dir);
    for source in [
        "alert(1)".to_string(),
        script("// @name No site\n", "1;"),
        script("// @match not a pattern\n", "1;"),
    ] {
        assert!(
            matches!(
                c.scripts.save(None, &source),
                Err(DomainError::InvalidInput(_))
            ),
            "{source}"
        );
    }
    let big = script("// @match https://a.test/*\n", &"x".repeat(1_048_577));
    assert!(matches!(
        c.scripts.save(None, &big),
        Err(DomainError::InvalidInput(_))
    ));
    assert!(c.scripts.list().unwrap().is_empty());
}

#[test]
fn match_patterns() {
    // An address by number, with any port (UserScriptsTest on Android links to 127.0.0.1).
    assert!(matches(
        &["http://127.0.0.1/*"],
        &[],
        "http://127.0.0.1:40123/a"
    ));
    let p = ["*://*.example.com/*"];
    for yes in [
        "https://example.com/",
        "http://a.b.example.com:8080/x?q=1",
        "https://EXAMPLE.com/Path",
    ] {
        assert!(matches(&p, &[], yes), "{yes}");
    }
    for no in [
        "https://notexample.com/",
        "https://example.com.evil.net/",
        "ftp://example.com/",
        "file:///example.com/",
    ] {
        assert!(!matches(&p, &[], no), "{no}");
    }
    assert!(matches(&["<all_urls>"], &[], "http://a.test/"));
    assert!(matches(
        &["https://a.test/docs/*"],
        &[],
        "https://a.test/docs/x?y=1#top"
    ));
    assert!(!matches(
        &["https://a.test/docs/*"],
        &[],
        "https://a.test/blog/"
    ));
    assert!(matches(
        &["http://localhost:8080/*"],
        &[],
        "http://localhost:8080/a"
    ));
    assert!(!matches(
        &["http://localhost:8080/*"],
        &[],
        "http://localhost:9090/a"
    ));
    assert!(matches(
        &["http://127.0.0.1/*"],
        &[],
        "http://127.0.0.1:4567/a"
    ));
}

#[test]
fn include_globs_and_excludes() {
    assert!(matches(&["https://a.test/a*"], &[], "https://a.test/abc"));
    assert!(
        matches(&["*.test/*"], &[], "https://b.test/x"),
        "a glob @include"
    );
    let excl = ["*://a.test/login*"];
    assert!(!matches(
        &["*://a.test/*"],
        &excl,
        "https://a.test/login?next=1"
    ));
    assert!(matches(&["*://a.test/*"], &excl, "https://a.test/home"));
}

#[test]
fn for_url_gives_one_guarded_source_per_script() {
    let dir = TempDir::new("scripts_for_url");
    let c = context(&dir);
    let a = c
        .scripts
        .save(None, &script("// @match *://a.test/one*\n", "window.one=1"))
        .unwrap();
    c.scripts
        .save(None, &script("// @match *://a.test/two*\n", "window.two=2"))
        .unwrap();
    let off = c
        .scripts
        .save(None, &script("// @match *://a.test/*\n", "window.off=1"))
        .unwrap();
    c.scripts.set_enabled(off.id, false).unwrap();
    c.scripts
        .save(None, &script("// @match *://b.test/*\n", "window.b=1"))
        .unwrap();

    // Both a.test scripts come: the platforms inject per origin, the guard checks the path.
    let got = c.scripts.for_url("https://a.test/two/x");
    assert_eq!(got.len(), 2);
    assert!(got[0].contains("window.one=1") && got[1].contains("window.two=2"));
    for s in &got {
        assert!(s.contains("try{") && s.contains("location.href"), "{s}");
        assert!(s.contains("window.top!==window"), "main frame only: {s}");
    }
    assert!(c.scripts.for_url("https://c.test/").is_empty());
    assert!(c.scripts.for_url("not a url").is_empty());

    // An edit is read again; a delete removes it.
    c.scripts
        .save(
            Some(a.id),
            &script("// @match *://a.test/*\n", "window.one=11"),
        )
        .unwrap();
    assert!(c.scripts.for_url("https://a.test/")[0].contains("window.one=11"));
    c.scripts.delete(a.id).unwrap();
    assert_eq!(c.scripts.for_url("https://a.test/two").len(), 1);
}

#[test]
fn end_scripts_wait_for_the_dom() {
    let dir = TempDir::new("scripts_run_at");
    let c = context(&dir);
    c.scripts
        .save(
            None,
            &script("// @match *://a.test/*\n// @run-at document-start\n", "1"),
        )
        .unwrap();
    c.scripts
        .save(None, &script("// @match *://a.test/*\n", "2"))
        .unwrap();
    let got = c.scripts.for_url("https://a.test/");
    assert!(!got[0].contains("DOMContentLoaded"));
    assert!(got[1].contains("DOMContentLoaded"));
}

#[test]
fn scripts_survive_a_reopen() {
    let dir = TempDir::new("scripts_reopen");
    {
        let c = context(&dir);
        c.scripts
            .save(
                None,
                &script("// @name Keep\n// @match *://a.test/*\n", "1"),
            )
            .unwrap();
    }
    let c = context(&dir);
    let list = c.scripts.list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "Keep");
    assert!(list[0].enabled);
}

#[test]
fn all_enabled_gives_every_switched_on_script_once() {
    // Android registers these for every origin of a tab's WebView: a script added during a
    // navigation to a new origin misses that origin's first document (UserScriptsTest).
    let dir = TempDir::new("scripts_all_enabled");
    let c = context(&dir);
    c.scripts
        .save(None, &script("// @match *://a.test/*\n", "window.a=1"))
        .unwrap();
    let off = c
        .scripts
        .save(None, &script("// @match *://b.test/*\n", "window.b=1"))
        .unwrap();
    c.scripts.set_enabled(off.id, false).unwrap();
    let got = c.scripts.all_enabled();
    assert_eq!(got.len(), 1);
    assert!(
        got[0].contains("window.a=1") && got[0].contains("location.href"),
        "{}",
        got[0]
    );
    assert!(
        got[0].contains("window.top!==window"),
        "main frame only: {}",
        got[0]
    );
}

#[test]
fn an_invalid_match_is_named_in_the_refusal() {
    let dir = TempDir::new("scripts_bad_match");
    let c = context(&dir);
    let Err(DomainError::InvalidInput(message)) = c
        .scripts
        .save(None, &script("// @match example.com\n", "1;"))
    else {
        panic!("refused");
    };
    assert!(
        message.contains("not a valid pattern: example.com"),
        "{message}"
    );
    let Err(DomainError::InvalidInput(none)) = c.scripts.save(None, &script("// @name x\n", "1;"))
    else {
        panic!("refused");
    };
    assert!(!none.contains("not a valid pattern"), "{none}");
}

#[test]
fn a_restored_script_keeps_its_switch() {
    // Undo after a delete puts the script back as it was, off included.
    let dir = TempDir::new("scripts_restore");
    let c = context(&dir);
    let source = script("// @match *://a.test/*\n", "window.a=1");
    let off = c.scripts.save_as(None, &source, Some(false)).unwrap();
    assert!(!off.enabled);
    assert!(!c.scripts.list().unwrap()[0].enabled);
    assert!(c.scripts.for_url("https://a.test/").is_empty());
    let on = c.scripts.save_as(None, &source, None).unwrap();
    assert!(on.enabled, "a new script starts on");
    c.scripts
        .save_as(Some(on.id), &source, Some(false))
        .unwrap();
    assert!(!c.scripts.list().unwrap()[1].enabled);
}

#[test]
fn idn_hosts_match_in_either_form() {
    for pattern in ["*://*.bücher.de/*", "*://*.xn--bcher-kva.de/*"] {
        assert!(
            matches(&[pattern], &[], "https://xn--bcher-kva.de/a"),
            "{pattern}"
        );
        assert!(
            matches(&[pattern], &[], "https://www.bücher.de/a"),
            "{pattern}"
        );
        assert!(
            !matches(&[pattern], &[], "https://buecher.de/"),
            "{pattern}"
        );
    }
    assert!(matches(
        &["https://ДОМ.рф/*"],
        &[],
        "https://xn--d1aqf.xn--p1ai/x"
    ));
}
