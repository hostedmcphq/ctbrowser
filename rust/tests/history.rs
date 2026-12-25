//! HistoryService (docs/04 §5, docs/02 §12).

mod common;

use common::{context, TempDir};
use ct_core::domain::model::{ClearRange, Transition};

#[test]
fn records_dedups_and_normalizes() {
    let dir = TempDir::new("history_record");
    let ctx = context(&dir);
    let p = ctx.profile();
    let h = &p.history;
    h.record_visit(
        "https://Kompas.com/berita#top",
        "Berita",
        Transition::Typed,
        false,
    )
    .unwrap();
    h.record_visit("https://kompas.com/berita", "", Transition::Link, false)
        .unwrap();
    h.record_visit("https://detik.com/", "detikcom", Transition::Link, false)
        .unwrap();
    for skipped in [
        "about:blank",
        "javascript:alert(1)",
        "data:text/html,x",
        "file:///sdcard/a.html",
    ] {
        h.record_visit(skipped, "x", Transition::Link, false)
            .unwrap();
    }
    h.record_visit("https://secret.example/", "secret", Transition::Typed, true)
        .unwrap();

    let list = h.list(None, 50).unwrap();
    assert_eq!(
        list.len(),
        2,
        "two visits of one URL today list once, plus one other; skipped and incognito absent"
    );
    assert!(list
        .iter()
        .all(|e| !e.url.contains("secret") && !e.url.contains('#')));
    let kompas: Vec<_> = list
        .iter()
        .filter(|e| e.url == "https://kompas.com/berita")
        .collect();
    assert_eq!(kompas.len(), 1);
    assert_eq!(kompas[0].title, "Berita", "empty title keeps the old one");

    let page = h.list(Some(list[0].visited_at), 50).unwrap();
    assert!(page.iter().all(|e| e.visited_at < list[0].visited_at));
}

#[test]
fn lists_one_row_per_page_and_day_across_pages() {
    use ct_core::domain::ports::{HistoryRepo, VisitInput};
    let dir = TempDir::new("history_days");
    let db = ct_core::infra::sqlite::Db::open(&dir.0.join("ct.db")).unwrap();
    let day = 86_400_000;
    let base = 1_780_000_000_000 / day * day; // a UTC midnight
    let visit = |url: &str, at: i64| VisitInput {
        url: url.into(),
        host: "a.example".into(),
        title: url.into(),
        transition: 0,
        typed: false,
        at,
    };
    db.record(&[
        visit("https://a.example/", base + 1_000),
        visit("https://a.example/", base + 5_000),
        visit("https://b.example/", base + 3_000),
        visit("https://a.example/", base + day + 1_000),
        visit("https://a.example/", base + day + 2_000),
    ])
    .unwrap();

    let all = db.list(None, 50, 0).unwrap();
    let got: Vec<_> = all.iter().map(|e| (e.url.as_str(), e.visited_at)).collect();
    assert_eq!(
        got,
        vec![
            ("https://a.example/", base + day + 2_000),
            ("https://a.example/", base + 5_000),
            ("https://b.example/", base + 3_000),
        ]
    );

    // Paging one row at a time gives the same rows: a page's newer visit that day keeps its
    // older visits off the next page.
    let mut paged = Vec::new();
    let mut before = None;
    while let Some(e) = db.list(before, 1, 0).unwrap().pop() {
        before = Some(e.visited_at);
        paged.push((e.url, e.visited_at));
    }
    assert_eq!(paged.len(), 3);
    assert_eq!(paged[1], ("https://a.example/".to_string(), base + 5_000));

    // Days are local: seven hours east, 23:00 UTC is already the next day.
    let dir = TempDir::new("history_days_tz");
    let db = ct_core::infra::sqlite::Db::open(&dir.0.join("ct.db")).unwrap();
    db.record(&[
        visit("https://a.example/", base + 1_000),
        visit("https://a.example/", base + day - 3_600_000),
    ])
    .unwrap();
    assert_eq!(db.list(None, 50, 0).unwrap().len(), 1);
    assert_eq!(db.list(None, 50, 7 * 3_600_000).unwrap().len(), 2);
}

#[test]
fn batches_flush_on_their_own() {
    let dir = TempDir::new("history_batch");
    let ctx = context(&dir);
    for i in 0..45 {
        ctx.profile()
            .history
            .record_visit(
                &format!("https://site{i}.example/"),
                "t",
                Transition::Link,
                false,
            )
            .unwrap();
    }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    // Read straight from the repo, without HistoryService's flush-before-read.
    let db = ct_core::infra::sqlite::Db::open(&dir.0.join("ct.db")).unwrap();
    let rows = ct_core::domain::ports::HistoryRepo::list(&db, None, 100, 0).unwrap();
    assert_eq!(rows.len(), 45);
}

#[test]
fn search_title_and_delete() {
    let dir = TempDir::new("history_search");
    let ctx = context(&dir);
    let p = ctx.profile();
    let h = &p.history;
    h.record_visit(
        "https://www.cnnindonesia.com/ekonomi/harga-beras",
        "Harga beras naik",
        Transition::Link,
        false,
    )
    .unwrap();
    h.record_visit(
        "https://tekno.kompas.com/read/hp",
        "HP murah 2026",
        Transition::Link,
        false,
    )
    .unwrap();
    let found = h.search("bera", 10).unwrap();
    assert_eq!(found.len(), 1);
    assert!(found[0].url.contains("harga-beras"));
    assert_eq!(
        h.search("kompas", 10).unwrap().len(),
        1,
        "URL tokens are indexed"
    );

    h.update_title("https://tekno.kompas.com/read/hp", "Ponsel terjangkau")
        .unwrap();
    assert_eq!(h.search("ponsel", 10).unwrap().len(), 1);
    assert_eq!(
        h.search("murah", 10).unwrap().len(),
        0,
        "old title left the index"
    );

    let id = found[0].id;
    h.delete(&[id]).unwrap();
    assert_eq!(h.search("bera", 10).unwrap().len(), 0);
    assert_eq!(h.list(None, 10).unwrap().len(), 1);
}

#[test]
fn clear_ranges() {
    let dir = TempDir::new("history_clear");
    let ctx = context(&dir);
    ctx.profile()
        .history
        .record_visit("https://a.example/", "a", Transition::Link, false)
        .unwrap();
    ctx.profile()
        .history
        .record_visit("https://b.example/", "b", Transition::Link, false)
        .unwrap();
    assert_eq!(
        ctx.profile().history.clear(ClearRange::LastHour).unwrap(),
        2
    );
    assert!(ctx.profile().history.list(None, 10).unwrap().is_empty());
    assert!(ctx
        .profile()
        .history
        .search("example", 10)
        .unwrap()
        .is_empty());

    ctx.profile()
        .history
        .record_visit("https://c.example/", "c", Transition::Link, false)
        .unwrap();
    assert_eq!(ctx.profile().history.clear(ClearRange::All).unwrap(), 1);
}

#[test]
fn purge_keeps_bookmarked_and_caps_rows() {
    let dir = TempDir::new("history_purge");
    let ctx = context(&dir);
    for i in 0..5 {
        ctx.profile()
            .history
            .record_visit(
                &format!("https://p{i}.example/"),
                "p",
                Transition::Link,
                false,
            )
            .unwrap();
    }
    ctx.profile().history.flush().unwrap();
    let db = ct_core::infra::sqlite::Db::open(&dir.0.join("ct.db")).unwrap();
    use ct_core::domain::ports::HistoryRepo;
    // Cap of 3 rows drops the 2 weakest.
    assert_eq!(db.purge(ct_core::domain::time::now_ms(), 3).unwrap(), 2);
    // 100 days later everything is past retention except bookmarked URLs.
    ctx.profile()
        .bookmarks
        .add_bookmark(None, "https://p4.example/", "keep")
        .unwrap();
    let later = ct_core::domain::time::now_ms() + 100 * 86_400_000;
    db.purge(later, 50_000).unwrap();
    let left: Vec<String> = db
        .list(None, 10, 0)
        .unwrap()
        .into_iter()
        .map(|e| e.url)
        .collect();
    assert!(left.is_empty(), "visits older than 90 days go: {left:?}");
    let kept = db.candidates("\"p4\"*", 10).unwrap();
    assert!(kept
        .iter()
        .any(|c| c.url == "https://p4.example/" && c.is_bookmark));
}

#[test]
fn top_sites_one_per_host() {
    let dir = TempDir::new("history_top");
    let ctx = context(&dir);
    let p = ctx.profile();
    let h = &p.history;
    for _ in 0..3 {
        h.record_visit("https://news.example.com/a", "A", Transition::Link, false)
            .unwrap();
    }
    h.record_visit(
        "https://news.example.com/",
        "Home",
        Transition::Typed,
        false,
    )
    .unwrap();
    h.record_visit("https://other.example/", "Other", Transition::Link, false)
        .unwrap();
    let top = h.top_sites(8).unwrap();
    assert_eq!(
        top.iter().map(|t| t.host.as_str()).collect::<Vec<_>>(),
        ["news.example.com", "other.example"]
    );
    assert_eq!(
        top[0].url, "https://news.example.com/",
        "typed visit weighs 4x"
    );
}

#[test]
fn delete_history_by_url_and_host() {
    let dir = TempDir::new("history_delete_scope");
    let ctx = context(&dir);
    let p = ctx.profile();
    let h = &p.history;
    h.record_visit(
        "https://news.example.com/article",
        "Article",
        Transition::Link,
        false,
    )
    .unwrap();
    h.record_visit("https://news.example.com/", "Home", Transition::Link, false)
        .unwrap();
    h.record_visit("https://other.example/", "Other", Transition::Link, false)
        .unwrap();

    h.delete_url("https://other.example/").unwrap();
    let remaining = h.list(None, 50).unwrap();
    assert_eq!(remaining.len(), 2);
    assert!(remaining
        .iter()
        .all(|entry| entry.url.contains("news.example.com")));

    h.delete_host("news.example.com").unwrap();
    assert!(h.list(None, 50).unwrap().is_empty());
}

/// Once the service is dropped its writer holds the database no more: Windows cannot delete a
/// profile's folder while the database in it is open.
#[test]
fn a_dropped_service_lets_go_of_its_database() {
    let dir = TempDir::new("history_drop");
    let db = std::sync::Arc::new(ct_core::infra::sqlite::Db::open(&dir.0.join("ct.db")).unwrap());
    for _ in 0..20 {
        let service = ct_core::app::history::HistoryService::new(db.clone(), 0);
        service
            .record_visit("https://a.example/", "A", Transition::Typed, false)
            .unwrap();
        drop(service);
        assert_eq!(std::sync::Arc::strong_count(&db), 1);
    }
}
