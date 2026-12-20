//! Backup and restore (docs/09 §11.5) between two devices.

mod common;

use common::{context, TempDir};
use ct_core::app::{backup, AppContext};
use ct_core::domain::model::{PermissionState, SitePermission};

const SCRIPT: &str =
    "// ==UserScript==\n// @name A\n// @match https://a.example/*\n// ==/UserScript==\n1;";

fn filled(ctx: &AppContext) {
    let mut s = ctx.settings.get();
    s.search_engine = "https://a.example/?q=%s".into();
    s.text_zoom = 130;
    s.onboarding_done = true;
    ctx.settings.save(s).unwrap();
    ctx.my_filters.set("||ads.example^\n! mine").unwrap();
    ctx.filters
        .add_custom("https://lists.example/x.txt")
        .unwrap();
    ctx.scripts.save_as(None, SCRIPT, Some(false)).unwrap();
    let p = ctx.profile();
    p.sites
        .set_permission("a.example", SitePermission::Camera, PermissionState::Block)
        .unwrap();
    p.sites.set_adblock("b.example", false).unwrap();
    let folder = p.bookmarks.add_folder(None, "Kopi & teh").unwrap();
    p.bookmarks
        .add_bookmark(Some(folder.id), "https://kopi.example/", "Kopi")
        .unwrap();
    let old = p
        .bookmarks
        .add_to_reading_list("https://lama.example/", "Lama")
        .unwrap();
    p.bookmarks.set_read(old.id, true).unwrap();
    p.bookmarks
        .add_to_reading_list("https://baru.example/", "Baru")
        .unwrap();
}

#[test]
fn another_device_gets_everything_and_twice_changes_nothing() {
    let (a, b) = (TempDir::new("backup-a"), TempDir::new("backup-b"));
    let from = context(&a);
    filled(&from);
    let file = backup::create(&from, "rahasia", 5).unwrap();
    assert!(!file.contains("example"));

    let to = context(&b);
    to.my_filters.set("||own.example^").unwrap();
    // Bookmarked in the backup, waiting in the Reading list here.
    to.profile()
        .bookmarks
        .add_to_reading_list("https://kopi.example/", "Kopi")
        .unwrap();
    to.profile()
        .bookmarks
        .add_bookmark(None, "https://own.example/", "Own")
        .unwrap();
    for _ in 0..2 {
        backup::restore(&to, &file, "rahasia").unwrap();
        let s = to.settings.get();
        assert_eq!(s.search_engine, "https://a.example/?q=%s");
        assert_eq!(s.text_zoom, 130);
        assert!(!s.onboarding_done, "what happened on a device stays there");
        assert_eq!(
            to.my_filters.get().unwrap().text,
            "||own.example^\n||ads.example^\n! mine"
        );
        let lists = to.filters.list().unwrap();
        assert_eq!(lists.iter().filter(|l| !l.builtin && l.enabled).count(), 1);
        let scripts = to.scripts.list().unwrap();
        assert_eq!(scripts.len(), 1);
        assert!(!scripts[0].enabled);
        let p = to.profile();
        let camera = p.sites.get("a.example").camera;
        assert_eq!(camera, PermissionState::Block);
        assert_eq!(p.sites.disabled(), ["b.example"]);
        let top = p.bookmarks.children(None).unwrap();
        let folders: Vec<_> = top.iter().filter(|n| n.title == "Kopi & teh").collect();
        assert_eq!(folders.len(), 1);
        assert_eq!(p.bookmarks.children(Some(folders[0].id)).unwrap().len(), 1);
        assert!(p.bookmarks.is_bookmarked("https://own.example/"));
        let reading: Vec<_> = p
            .bookmarks
            .reading_list()
            .unwrap()
            .into_iter()
            .map(|n| (n.title, n.unread))
            .collect();
        assert_eq!(reading, [("Baru".into(), true), ("Lama".into(), false)]);
    }
}

#[test]
fn a_wrong_password_changes_nothing() {
    let (a, b) = (TempDir::new("backup-c"), TempDir::new("backup-d"));
    let from = context(&a);
    filled(&from);
    let file = backup::create(&from, "rahasia", 5).unwrap();
    assert!(backup::create(&from, "  ", 5).is_err());
    let to = context(&b);
    let before = to.settings.get();
    assert!(backup::restore(&to, &file, "Rahasia").is_err());
    assert!(backup::restore(&to, "not a backup", "rahasia").is_err());
    assert_eq!(to.settings.get(), before);
    assert!(to.scripts.list().unwrap().is_empty());
}

/// A file of another version: what this one does not know or take is left out, the rest comes.
#[test]
fn parts_this_version_refuses_are_left_out() {
    let dir = TempDir::new("backup-e");
    let to = context(&dir);
    let file = ct_core::domain::seal::seal(
        r#"{"settings":{"text_zoom":9000,"images":"sometimes","later":1,"sound":false,"language":""},
            "sites":[{"host":"https://x/"},{"host":"c.example"}],
            "scripts":[{"source":"no header","enabled":true}],"later":[1]}"#,
        "p",
        5,
    );
    backup::restore(&to, &file, "p").unwrap();
    let s = to.settings.get();
    assert_eq!(
        (s.text_zoom, s.images.as_str(), s.sound),
        (100, "always", false)
    );
    assert!(to.scripts.list().unwrap().is_empty());
    assert!(to.profile().sites.list().is_empty());
}
