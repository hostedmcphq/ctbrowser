//! Filter lists as WebKit content-blocking rules for iOS, macOS and Linux (docs/09 §3.8, ADR-31,
//! docs/decisions/2026-12-04-minggu22-ios-spike.md §4.2).
#![cfg(any(target_os = "macos", target_os = "linux"))]

mod common;

use std::path::Path;

use adblock::content_blocking::{CbAction, CbRule, CbTrigger, CbType};
use common::{context, TempDir};
use ct_core::app::AppContext;
use ct_core::infra::adblock::content_rules::split;
use serde_json::Value;

fn rule(url: &str, typ: CbType) -> CbRule {
    CbRule {
        action: CbAction {
            typ,
            selector: None,
        },
        trigger: CbTrigger {
            url_filter: url.into(),
            ..CbTrigger::default()
        },
    }
}

fn files(dir: &Path, files: &[String]) -> Vec<Vec<Value>> {
    files
        .iter()
        .map(|f| serde_json::from_str(&std::fs::read_to_string(dir.join(f)).unwrap()).unwrap())
        .collect()
}

fn apply(ctx: &AppContext, text: &str) {
    ctx.filters
        .apply("easylist", 200, text.as_bytes(), None, None)
        .unwrap();
    ctx.filters.rebuild().unwrap();
}

#[test]
fn starter_when_no_list() {
    let dir = TempDir::new("cr_starter");
    let ctx = context(&dir);
    let out = dir.0.join("rules");
    let info = ctx.filters.content_rules(&out, false).unwrap();
    assert_eq!(info.files.len(), 1);
    assert!(!info.cached);
    assert!(info.converted_filters > 0);
    let chunks = files(&out, &info.files);
    assert!(!chunks[0].is_empty());
    assert_eq!(info.rules as usize, chunks[0].len());
}

#[test]
fn split_caps_and_appends_exceptions() {
    let b1 = rule("b1", CbType::Block);
    let b2 = rule("b2", CbType::Block);
    let b3 = rule("b3", CbType::Block);
    let e1 = rule("e1", CbType::IgnorePreviousRules);
    let out = split(vec![b1.clone(), b2.clone(), b3.clone(), e1.clone()], 2);
    assert_eq!(out, vec![vec![b1, b2, e1.clone()], vec![b3, e1]]);
}

#[test]
fn every_chunk_ends_with_all_exceptions() {
    let dir = TempDir::new("cr_chunks");
    let ctx = context(&dir);
    apply(
        &ctx,
        "[Adblock Plus 2.0]\n||a.example^\n||b.example^\n@@||a.example^$image\n",
    );
    let out = dir.0.join("rules");
    let info = ctx.filters.content_rules_with_max(&out, 1, false).unwrap();
    assert!(info.files.len() >= 2, "{info:?}");
    let chunks = files(&out, &info.files);
    let exceptions: Vec<&Value> = chunks[0]
        .iter()
        .filter(|r| r["action"]["type"] == "ignore-previous-rules")
        .collect();
    assert!(!exceptions.is_empty());
    for chunk in &chunks {
        let tail = &chunk[chunk.len() - exceptions.len()..];
        assert_eq!(tail.iter().collect::<Vec<_>>(), exceptions);
        let blocks = chunk.len() - exceptions.len();
        assert_eq!(blocks, 1, "{chunk:?}");
    }
}

#[test]
fn no_css_display_none() {
    let dir = TempDir::new("cr_css");
    let ctx = context(&dir);
    apply(&ctx, "[Adblock Plus 2.0]\n##.ad\n||x.example^\n");
    let out = dir.0.join("rules");
    let info = ctx.filters.content_rules(&out, false).unwrap();
    for chunk in files(&out, &info.files) {
        assert!(chunk
            .iter()
            .all(|r| r["action"]["type"] != "css-display-none"));
    }
    // The enabled list and exceptions.txt; the cosmetic line is not a network filter.
    assert!(info.network_filters >= 1);
    assert!(info.converted_filters <= info.network_filters);
}

#[test]
fn same_key_is_cached() {
    let dir = TempDir::new("cr_key");
    let ctx = context(&dir);
    apply(&ctx, "[Adblock Plus 2.0]\n||x.example^\n");
    let out = dir.0.join("rules");
    let first = ctx.filters.content_rules(&out, false).unwrap();
    let second = ctx.filters.content_rules(&out, false).unwrap();
    assert_eq!(first.key, second.key);
    assert!(!first.cached);
    assert!(second.cached);
    apply(&ctx, "[Adblock Plus 2.0]\n||x.example^\n||y.example^\n");
    let third = ctx.filters.content_rules(&out, false).unwrap();
    assert_ne!(third.key, first.key);
    assert!(!third.cached);
}

#[test]
fn cached_without_files_until_forced() {
    let dir = TempDir::new("cr_force");
    let ctx = context(&dir);
    apply(&ctx, "[Adblock Plus 2.0]\n||x.example^\n");
    let out = dir.0.join("rules");
    let first = ctx.filters.content_rules(&out, false).unwrap();
    // The app deletes the JSON once WebKit compiled it (docs/09 §3.8).
    for f in &first.files {
        std::fs::remove_file(out.join(f)).unwrap();
    }
    let second = ctx.filters.content_rules(&out, false).unwrap();
    assert!(second.cached);
    assert_eq!(second.key, first.key);
    let forced = ctx.filters.content_rules(&out, true).unwrap();
    assert!(!forced.cached);
    assert_eq!(forced.key, first.key);
    assert!(forced.files.iter().all(|f| out.join(f).is_file()));
}

#[test]
fn concurrent_calls_leave_whole_files() {
    let dir = TempDir::new("cr_lock");
    let ctx = context(&dir);
    apply(
        &ctx,
        "[Adblock Plus 2.0]\n||a.example^\n||b.example^\n||c.example^\n||d.example^\n",
    );
    let out = dir.0.join("rules");
    std::thread::scope(|s| {
        let workers: Vec<_> = (0..4)
            .map(|_| {
                s.spawn(|| {
                    for _ in 0..5 {
                        ctx.filters.content_rules_with_max(&out, 1, true).unwrap();
                    }
                })
            })
            .collect();
        for w in workers {
            w.join().unwrap();
        }
    });
    let info = ctx.filters.content_rules_with_max(&out, 1, false).unwrap();
    assert!(info.cached);
    assert_eq!(files(&out, &info.files).len(), info.files.len());
}

/// My filters (docs/decisions/2026-12-07-setelan-via.md §5.1): blocks and element rules in their
/// own `rules-user.json`, the user's `@@` in every list of the lists.
#[test]
fn my_filters_get_their_own_list_and_their_exceptions_reach_every_chunk() {
    let dir = TempDir::new("cr_user");
    let ctx = context(&dir);
    let out = dir.0.join("rules");
    let before = ctx.filters.content_rules(&out, false).unwrap();
    assert_eq!(before.user_file, None);

    // A block and an element rule: only the user's list changes.
    ctx.my_filters
        .set("||mine.example^\nnews.example##.promo")
        .unwrap();
    let blocks = ctx.filters.content_rules(&out, false).unwrap();
    assert_eq!(blocks.key, before.key);
    assert!(blocks.cached);
    let user = blocks.user_file.clone().expect("user list");
    let rules = &files(&out, &[user])[0];
    let text = serde_json::to_string(rules).unwrap();
    assert!(text.contains("mine\\\\.example"), "{text}");
    assert!(
        text.contains("css-display-none") && text.contains(".promo"),
        "{text}"
    );

    // A user `@@`: every chunk of the lists carries it, so their key changes.
    ctx.my_filters.add("@@||tracker.example^").unwrap();
    let freed = ctx.filters.content_rules(&out, false).unwrap();
    assert_ne!(freed.key, before.key);
    assert_ne!(freed.user_key, blocks.user_key);
    for chunk in files(&out, &freed.files) {
        assert!(
            chunk.iter().any(|r| {
                let r = serde_json::to_string(r).unwrap();
                r.contains("ignore-previous-rules") && r.contains("tracker\\\\.example")
            }),
            "no user exception in a chunk"
        );
    }

    // No rules left: no user list.
    ctx.my_filters.set("").unwrap();
    let none = ctx.filters.content_rules(&out, false).unwrap();
    assert_eq!(none.user_file, None);
    assert_eq!(none.key, before.key);
}
