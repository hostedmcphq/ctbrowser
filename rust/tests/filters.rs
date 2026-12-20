//! FilterService end to end on a temp data dir (docs/04 §4, docs/09 §3.2).

mod common;

use common::{config, context, TempDir};
use ct_core::app::AppContext;
use ct_core::domain::model::{ApplyOutcome, EngineStatus, FilterPreset, RequestInfo, Verdict};

const LIST: &str =
    "[Adblock Plus 2.0]\n! Title: test\n! Expires: 2 days\n||ads.example^\n||track.example^\n";

fn ad(ctx: &AppContext) -> Verdict {
    ctx.adblock.check(&RequestInfo {
        url: "https://ads.example/x.js".into(),
        source_url: "https://news.example/".into(),
        is_main_frame: false,
        accept: None,
        tab_id: 1,
    })
}

fn enabled_ids(ctx: &AppContext) -> Vec<String> {
    ctx.filters
        .list()
        .unwrap()
        .into_iter()
        .filter(|l| l.enabled)
        .map(|l| l.id)
        .collect()
}

#[test]
fn catalog_presets_and_regional() {
    let dir = TempDir::new("filters_catalog");
    let std = AppContext::build(config(&dir, "id-ID", 3800)).unwrap();
    let on = enabled_ids(&std);
    assert!(on.contains(&"ublock-filters".into()) && on.contains(&"easylist".into()));
    assert!(
        on.contains(&"IDN-0".into()),
        "ABPindo follows the id locale"
    );
    assert!(!on.contains(&"adguard-generic".into()), "Maksimal only");
    assert!(!on.contains(&"urlhaus".into()), "security lists are opt-in");
    assert_eq!(on.len(), 13);
    assert_eq!(std.settings.get().filter_preset, "standar");

    std.filters.set_preset(FilterPreset::Maksimal).unwrap();
    let on = enabled_ids(&std);
    assert_eq!(on.len(), 25, "{on:?}");
    assert!(
        on.contains(&"IDN-0".into()),
        "regional keeps its state across presets"
    );

    // English phone with an Indonesian SIM still gets ABPindo.
    let dir_sim = TempDir::new("filters_catalog_sim");
    let mut cfg = config(&dir_sim, "en-US", 3000);
    cfg.country = "id".into();
    let sim = AppContext::build(cfg).unwrap();
    assert!(enabled_ids(&sim).contains(&"IDN-0".into()));

    let dir2 = TempDir::new("filters_catalog_de");
    let max = AppContext::build(config(&dir2, "de", 8000)).unwrap();
    let on = enabled_ids(&max);
    assert!(on.contains(&"DEU-0".into()) && !on.contains(&"IDN-0".into()));
    assert_eq!(max.settings.get().filter_preset, "maksimal");
}

#[test]
fn catalog_sync_keeps_user_choices() {
    let dir = TempDir::new("filters_sync");
    let ctx = context(&dir);
    ctx.filters.set_enabled("easylist", false).unwrap();
    drop(ctx);
    let again = context(&dir);
    assert!(!enabled_ids(&again).contains(&"easylist".into()));
}

#[test]
fn download_build_load_cycle() {
    let dir = TempDir::new("filters_cycle");
    let ctx = context(&dir);
    for l in ctx.filters.list().unwrap() {
        ctx.filters.set_enabled(&l.id, l.id == "easylist").unwrap();
    }

    // Nothing downloaded: starter list.
    assert!(matches!(
        ctx.filters.load_engine().unwrap(),
        EngineStatus::Starter { .. }
    ));

    let plan = ctx.filters.plan_update(false, false).unwrap();
    assert_eq!(plan.len(), 1);
    assert_eq!(plan[0].if_none_match, None);

    let out = ctx
        .filters
        .apply("easylist", 200, LIST.as_bytes(), Some("\"v1\""), None)
        .unwrap();
    assert_eq!(out, ApplyOutcome::Updated { rules: 2 });
    assert!(
        ctx.filters.plan_update(false, false).unwrap().is_empty(),
        "fresh for 2 days"
    );
    let forced = ctx.filters.plan_update(true, false).unwrap();
    assert_eq!(forced[0].if_none_match.as_deref(), Some("\"v1\""));

    assert_eq!(
        ctx.filters.rebuild().unwrap(),
        match ctx.adblock.status() {
            s @ EngineStatus::Ready {
                rules: 2, lists: 1, ..
            } => s,
            other => panic!("{other:?}"),
        }
    );
    assert_eq!(ad(&ctx), Verdict::Block);
    assert_eq!(
        ctx.filters.apply("easylist", 304, &[], None, None).unwrap(),
        ApplyOutcome::NotModified
    );
    drop(ctx);

    // Next start: engine.dat is used as is.
    let next = context(&dir);
    assert!(next.filters.engine_cached().unwrap());
    assert!(matches!(
        next.filters.load_engine().unwrap(),
        EngineStatus::Ready { rules: 2, .. }
    ));
    assert_eq!(ad(&next), Verdict::Block);
}

#[test]
fn corrupt_engine_is_rebuilt_from_lists() {
    let dir = TempDir::new("filters_corrupt");
    let ctx = context(&dir);
    for l in ctx.filters.list().unwrap() {
        ctx.filters.set_enabled(&l.id, l.id == "easylist").unwrap();
    }
    ctx.filters
        .apply("easylist", 200, LIST.as_bytes(), None, None)
        .unwrap();
    ctx.filters.rebuild().unwrap();
    std::fs::write(dir.0.join("filters/engine.dat"), b"garbage").unwrap();
    drop(ctx);
    let next = context(&dir);
    assert!(matches!(
        next.filters.load_engine().unwrap(),
        EngineStatus::Ready { .. }
    ));
    assert_eq!(ad(&next), Verdict::Block);
}

#[test]
fn rejections_and_backoff() {
    let dir = TempDir::new("filters_reject");
    let ctx = context(&dir);
    let html = b"<!doctype html><html><body>Rate limited</body></html>";
    assert!(matches!(
        ctx.filters
            .apply("easylist", 200, html, None, None)
            .unwrap(),
        ApplyOutcome::Rejected { .. }
    ));
    assert!(matches!(
        ctx.filters.apply("easylist", 503, &[], None, None).unwrap(),
        ApplyOutcome::Rejected { .. }
    ));
    let row = ctx
        .filters
        .list()
        .unwrap()
        .into_iter()
        .find(|l| l.id == "easylist")
        .unwrap();
    assert_eq!(row.last_error.as_deref(), Some("HTTP 503"));
    assert!(
        !ctx.filters
            .plan_update(false, false)
            .unwrap()
            .iter()
            .any(|p| p.id == "easylist"),
        "backing off"
    );
    assert!(
        ctx.filters
            .plan_update(true, false)
            .unwrap()
            .iter()
            .any(|p| p.id == "easylist"),
        "force ignores backoff"
    );

    // A list that shrinks to under 10% of its rules is treated as truncated.
    let big: String = std::iter::once("! Title: big\n".to_string())
        .chain((0..100).map(|i| format!("||ad{i}.example^\n")))
        .collect();
    assert_eq!(
        ctx.filters
            .apply("easylist", 200, big.as_bytes(), None, None)
            .unwrap(),
        ApplyOutcome::Updated { rules: 100 }
    );
    let small = "! Title: big\n||ad1.example^\n";
    assert!(matches!(
        ctx.filters
            .apply("easylist", 200, small.as_bytes(), None, None)
            .unwrap(),
        ApplyOutcome::Rejected { .. }
    ));
    assert!(ctx
        .filters
        .apply("nope", 200, LIST.as_bytes(), None, None)
        .is_err());
}

#[test]
fn ubo_includes_are_assembled() {
    let dir = TempDir::new("filters_include");
    let ctx = context(&dir);
    for l in ctx.filters.list().unwrap() {
        ctx.filters
            .set_enabled(&l.id, l.id == "ublock-filters")
            .unwrap();
    }
    let root = "! Title: uBlock filters\n!#include filters-2025.txt\n||root.example^\n!#include filters-2026.txt\n";
    let out = ctx
        .filters
        .apply("ublock-filters", 200, root.as_bytes(), Some("\"e\""), None)
        .unwrap();
    let ApplyOutcome::NeedsIncludes { urls } = out else {
        panic!("{out:?}")
    };
    assert_eq!(
        urls,
        vec![
            "https://ublockorigin.github.io/uAssets/filters/filters-2025.txt".to_string(),
            "https://ublockorigin.github.io/uAssets/filters/filters-2026.txt".to_string(),
        ]
    );
    let first = ctx
        .filters
        .apply_include("ublock-filters", &urls[0], b"||ads.example^\n")
        .unwrap();
    assert_eq!(
        first,
        ApplyOutcome::NeedsIncludes {
            urls: vec![urls[1].clone()]
        }
    );
    assert!(ctx
        .filters
        .apply_include("ublock-filters", "https://evil.example/x.txt", b"")
        .is_err());
    let done = ctx
        .filters
        .apply_include("ublock-filters", &urls[1], b"||y.example^\n")
        .unwrap();
    assert_eq!(done, ApplyOutcome::Updated { rules: 3 });
    ctx.filters.rebuild().unwrap();
    assert_eq!(ad(&ctx), Verdict::Block, "rule from an include is active");
    let row = ctx
        .filters
        .list()
        .unwrap()
        .into_iter()
        .find(|l| l.id == "ublock-filters")
        .unwrap();
    assert_eq!(row.rule_count, Some(3));
}

#[test]
fn custom_lists_need_https() {
    let dir = TempDir::new("filters_custom");
    let ctx = context(&dir);
    assert!(ctx
        .filters
        .add_custom("http://lists.example/a.txt")
        .is_err());
    let l = ctx
        .filters
        .add_custom("https://lists.example/a.txt")
        .unwrap();
    assert!(l.id.starts_with("custom-") && l.enabled && !l.builtin);
    ctx.filters.set_preset(FilterPreset::Standar).unwrap();
    assert!(
        enabled_ids(&ctx).contains(&l.id),
        "presets leave custom lists alone"
    );
}

/// `$popup` rules, which the engine drops, live in `engine.meta.json` (docs/09 §3.7); a file from
/// before them makes the next start rebuild.
#[test]
fn popup_rules_survive_the_engine_cache() {
    const POPUPS: &str =
        "[Adblock Plus 2.0]\n! Title: test\n||ads.example^\n||pop.example^$popup,third-party\n";
    let dir = TempDir::new("filters_popup");
    let ctx = context(&dir);
    for l in ctx.filters.list().unwrap() {
        ctx.filters.set_enabled(&l.id, l.id == "easylist").unwrap();
    }
    ctx.filters
        .apply("easylist", 200, POPUPS.as_bytes(), None, None)
        .unwrap();
    ctx.filters.rebuild().unwrap();
    let opener = "https://news.example/a";
    assert!(ctx
        .adblock
        .check_popup("https://www.pop.example/offer", opener, 1));
    drop(ctx);

    let next = context(&dir);
    assert!(next.filters.engine_cached().unwrap());
    next.filters.load_engine().unwrap();
    assert!(next.adblock.check_popup("https://pop.example/", opener, 1));
    drop(next);

    // engine.meta.json written before popup rules were kept: not current, rebuilt from lists.
    let meta_path = dir.0.join("filters/engine.meta.json");
    let mut meta: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&meta_path).unwrap()).unwrap();
    meta.as_object_mut().unwrap().remove("popup_hosts");
    std::fs::write(&meta_path, serde_json::to_vec(&meta).unwrap()).unwrap();
    let old = context(&dir);
    assert!(!old.filters.engine_cached().unwrap());
    assert!(matches!(
        old.filters.load_engine().unwrap(),
        EngineStatus::Ready { .. }
    ));
    assert!(old.adblock.check_popup("https://pop.example/", opener, 1));
}
