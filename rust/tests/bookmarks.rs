//! BookmarkService (docs/04 §6).

mod common;

use common::{context, TempDir};

#[test]
fn tree_operations() {
    let dir = TempDir::new("bookmarks_tree");
    let ctx = context(&dir);
    let p = ctx.profile();
    let b = &p.bookmarks;
    let news = b.add_folder(None, "News").unwrap();
    let k = b
        .add_bookmark(Some(news.id), "https://kompas.com/#x", "Kompas")
        .unwrap();
    let d = b
        .add_bookmark(Some(news.id), "https://detik.com/", "Detik")
        .unwrap();
    let g = b
        .add_bookmark(None, "https://github.com/", "GitHub")
        .unwrap();
    assert_eq!(k.url.as_deref(), Some("https://kompas.com/"));
    assert!(b.is_bookmarked("https://kompas.com/#other"));
    assert!(
        b.add_bookmark(None, "https://kompas.com/", "again")
            .is_err(),
        "one bookmark per URL"
    );
    assert!(b.add_bookmark(None, "javascript:alert(1)", "x").is_err());

    let titles = |p: Option<i64>| {
        b.children(p)
            .unwrap()
            .into_iter()
            .map(|n| n.title)
            .collect::<Vec<_>>()
    };
    assert_eq!(titles(None), ["News", "GitHub"]);
    assert_eq!(titles(Some(news.id)), ["Kompas", "Detik"]);

    b.move_to(d.id, Some(news.id), 0).unwrap();
    assert_eq!(titles(Some(news.id)), ["Detik", "Kompas"]);
    b.move_to(g.id, Some(news.id), 99).unwrap();
    assert_eq!(titles(Some(news.id)), ["Detik", "Kompas", "GitHub"]);
    assert!(
        b.move_to(news.id, Some(news.id), 0).is_err(),
        "folder into itself"
    );
    assert!(
        b.move_to(1, None, 0).is_err() && b.delete(1).is_err(),
        "root is fixed"
    );

    b.update(k.id, "Kompas.com", Some("https://www.kompas.com/"))
        .unwrap();
    assert!(b.is_bookmarked("https://www.kompas.com/") && !b.is_bookmarked("https://kompas.com/"));

    assert_eq!(
        b.find("https://www.kompas.com/#top").unwrap().map(|n| n.id),
        Some(k.id)
    );
    assert!(b.find("https://example.com/").unwrap().is_none());
    let folders = b.folders().unwrap();
    assert_eq!(folders.len(), 2, "root and News");
    assert!(folders[0].parent_id.is_none() && folders[1].id == news.id);

    b.delete(news.id).unwrap();
    assert!(titles(None).is_empty());
    assert!(
        !b.is_bookmarked("https://detik.com/"),
        "cache follows cascading deletes"
    );
}

#[test]
fn netscape_round_trip() {
    let dir = TempDir::new("bookmarks_html");
    let ctx = context(&dir);
    let f = ctx
        .profile()
        .bookmarks
        .add_folder(None, "Kerja & <Riset>")
        .unwrap();
    ctx.profile()
        .bookmarks
        .add_bookmark(
            Some(f.id),
            "https://docs.rs/adblock?x=1&y=2",
            "adblock \"docs\"",
        )
        .unwrap();
    ctx.profile()
        .bookmarks
        .add_bookmark(None, "https://flutter.dev/", "Flutter")
        .unwrap();
    let html = ctx.profile().bookmarks.export_html().unwrap();
    assert!(html.contains("<DT><H3>Kerja &amp; &lt;Riset&gt;</H3>"));
    assert!(html.contains("HREF=\"https://docs.rs/adblock?x=1&amp;y=2\""));

    let dir2 = TempDir::new("bookmarks_html_import");
    let other = context(&dir2);
    assert_eq!(other.profile().bookmarks.import_html(&html).unwrap(), 2);
    let root = other.profile().bookmarks.children(None).unwrap();
    assert_eq!(root[0].title, "Kerja & <Riset>");
    let inner = other
        .profile()
        .bookmarks
        .children(Some(root[0].id))
        .unwrap();
    assert_eq!(
        inner[0].url.as_deref(),
        Some("https://docs.rs/adblock?x=1&y=2")
    );
    assert_eq!(inner[0].title, "adblock \"docs\"");
    assert_eq!(
        other.profile().bookmarks.import_html(&html).unwrap(),
        0,
        "duplicates are skipped"
    );
}

#[test]
fn reading_list_is_made_on_first_use_and_kept_out_of_the_tree() {
    let dir = TempDir::new("bookmarks_reading_list");
    let p = context(&dir).profile();
    let b = &p.bookmarks;
    b.add_folder(None, "News").unwrap();
    assert!(
        b.reading_list().unwrap().is_empty(),
        "nothing made before first use"
    );
    let folders_before = b.folders().unwrap().len();

    let a = b
        .add_to_reading_list("https://kompas.com/a#top", "A")
        .unwrap();
    assert!(a.unread);
    assert_eq!(a.url.as_deref(), Some("https://kompas.com/a"));
    b.add_to_reading_list("https://kompas.com/b", "B").unwrap();
    b.add_to_reading_list("https://kompas.com/c", "C").unwrap();
    let titles = || {
        b.reading_list()
            .unwrap()
            .into_iter()
            .map(|n| n.title)
            .collect::<Vec<_>>()
    };
    assert_eq!(titles(), ["C", "B", "A"], "newest first");

    // Read items sink below unread ones; re-adding brings one back to the top, unread.
    b.set_read(a.id, true).unwrap();
    let c = b.reading_list().unwrap()[0].clone();
    b.set_read(c.id, true).unwrap();
    assert_eq!(titles(), ["B", "C", "A"]);
    b.add_to_reading_list("https://kompas.com/a", "A").unwrap();
    assert_eq!(titles(), ["A", "B", "C"]);
    assert!(b.reading_list().unwrap()[0].unread);

    // Not a folder of the tree, not the star, not the export.
    let names: Vec<_> = b
        .children(None)
        .unwrap()
        .into_iter()
        .map(|n| n.title)
        .collect();
    assert_eq!(names, ["News"]);
    assert_eq!(b.folders().unwrap().len(), folders_before);
    assert!(!b.is_bookmarked("https://kompas.com/b"));
    assert!(b.find("https://kompas.com/b").unwrap().is_none());
    assert!(!b.export_html().unwrap().contains("kompas.com/b"));

    // A bookmarked URL is refused; bookmarking a waiting URL moves it out of the list.
    b.add_bookmark(None, "https://detik.com/", "Detik").unwrap();
    assert!(b
        .add_to_reading_list("https://detik.com/", "Detik")
        .is_err());
    let moved = b
        .add_bookmark(None, "https://kompas.com/b", "B kept")
        .unwrap();
    assert!(!moved.unread);
    assert_eq!(moved.parent_id, Some(1));
    assert!(b.is_bookmarked("https://kompas.com/b"));
    assert_eq!(titles(), ["A", "C"]);
    assert!(b.add_to_reading_list("javascript:alert(1)", "x").is_err());
}

#[test]
fn the_reading_list_folder_is_found_again_after_a_restart() {
    let dir = TempDir::new("bookmarks_reading_list_restart");
    {
        let p = context(&dir).profile();
        let b = &p.bookmarks;
        b.add_to_reading_list("https://kompas.com/a", "A").unwrap();
    }
    let p = context(&dir).profile();
    let b = &p.bookmarks;
    assert_eq!(b.reading_list().unwrap().len(), 1);
    assert!(b.children(None).unwrap().is_empty());
    b.add_to_reading_list("https://kompas.com/b", "B").unwrap();
    assert_eq!(b.reading_list().unwrap().len(), 2);
}

/// Moving at the top level counts the places the tree shows: the hidden Reading list folder, made
/// before the bookmarks here, does not shift them (the desktop bookmarks bar drags by them).
#[test]
fn a_move_at_the_top_counts_only_what_the_tree_shows() {
    let dir = TempDir::new("bookmarks_move_shown");
    let p = context(&dir).profile();
    let b = &p.bookmarks;
    b.add_to_reading_list("https://kompas.com/r", "R").unwrap();
    let one = b.add_bookmark(None, "https://one.example/", "One").unwrap();
    let two = b.add_bookmark(None, "https://two.example/", "Two").unwrap();
    let three = b
        .add_bookmark(None, "https://three.example/", "Three")
        .unwrap();
    let shown = || {
        b.children(None)
            .unwrap()
            .into_iter()
            .map(|n| n.title)
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(), ["One", "Two", "Three"]);
    b.move_to(three.id, None, 0).unwrap();
    assert_eq!(shown(), ["Three", "One", "Two"]);
    b.move_to(three.id, None, 1).unwrap();
    assert_eq!(shown(), ["One", "Three", "Two"]);
    b.move_to(one.id, None, 2).unwrap();
    assert_eq!(shown(), ["Three", "Two", "One"]);
    let _ = two;
    assert_eq!(
        b.reading_list().unwrap().len(),
        1,
        "the Reading list keeps its page"
    );
}

/// A link of the file that waits in the Reading list becomes a bookmark, as with the star; it does
/// not stop the links after it.
#[test]
fn an_import_takes_a_page_of_the_reading_list() {
    let dir = TempDir::new("import-reading");
    let ctx = context(&dir);
    let b = &ctx.profile().bookmarks;
    b.add_to_reading_list("https://a.example/", "A").unwrap();
    let html = r#"<DL><DT><H3>Kopi</H3><DL>
        <DT><A HREF="https://a.example/">A baru</A>
        <DT><A HREF="https://b.example/">B</A></DL></DL>"#;
    assert_eq!(b.import_html(html).unwrap(), 2);
    let folder = b.children(None).unwrap()[0].id;
    let titles: Vec<_> = b
        .children(Some(folder))
        .unwrap()
        .into_iter()
        .map(|n| n.title)
        .collect();
    assert_eq!(titles, ["A baru", "B"]);
    assert!(b.reading_list().unwrap().is_empty());
    assert!(b.is_bookmarked("https://a.example/"));
    assert_eq!(b.import_html(html).unwrap(), 0);
}
