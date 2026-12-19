//! Migrations, settings, tab session, downloads (docs/02 §11, docs/03 §6.7–6.8).

mod common;

use common::{context, TempDir};
use ct_core::domain::model::{
    DownloadStatus, Settings, TabGroup, TabSession, TabSnapshot, WindowState,
};
use ct_core::infra::sqlite::{Db, SCHEMA_VERSION};

#[test]
fn migrations_are_idempotent() {
    let dir = TempDir::new("migrations");
    let path = dir.0.join("ct.db");
    let db = Db::open(&path).unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    drop(db);
    let again = Db::open(&path).unwrap();
    assert_eq!(again.schema_version().unwrap(), SCHEMA_VERSION);
    let fts: i64 = again
        .read(|c| {
            c.query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'omnibox_fts'",
                [],
                |r| r.get(0),
            )
        })
        .unwrap();
    assert_eq!(fts, 1, "bundled SQLite has FTS5");
}

#[test]
fn settings_persist_per_field() {
    let dir = TempDir::new("settings");
    let ctx = context(&dir);
    let mut s = ctx.settings.get();
    assert_eq!(
        s,
        Settings {
            filter_preset: "standar".into(),
            ..Settings::default()
        }
    );
    assert_eq!(s.secure_dns, "cloudflare");
    s.secure_dns = "off".into();
    s.search_engine = "brave".into();
    s.max_live_tabs = 4;
    ctx.settings.save(s.clone()).unwrap();
    drop(ctx);
    assert_eq!(context(&dir).settings.get(), s);
}

/// The desktop bookmarks bar (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 10): off
/// until turned on, and kept across a restart.
#[test]
fn bookmarks_bar_defaults_off_and_saves() {
    let dir = TempDir::new("bookmarks_bar");
    let ctx = context(&dir);
    assert!(!ctx.settings.get().bookmarks_bar);
    let mut s = ctx.settings.get();
    s.bookmarks_bar = true;
    ctx.settings.save(s).unwrap();
    drop(ctx);
    assert!(context(&dir).settings.get().bookmarks_bar);
}

#[test]
fn secure_dns_takes_a_known_resolver_or_an_https_address() {
    let dir = TempDir::new("securedns");
    let ctx = context(&dir);
    let base = ctx.settings.get();
    for ok in [
        "off",
        "cloudflare",
        "quad9",
        "adguard",
        "google",
        "https://dns.example/dns-query",
        "https://10.0.0.1/q",
    ] {
        let s = Settings {
            secure_dns: ok.into(),
            ..base.clone()
        };
        assert!(ctx.settings.save(s).is_ok(), "{ok}");
    }
    for bad in [
        "",
        "on",
        "http://dns.example/dns-query",
        "https://",
        "https:///path",
        "https://a b/",
    ] {
        let s = Settings {
            secure_dns: bad.into(),
            ..base.clone()
        };
        assert!(ctx.settings.save(s).is_err(), "{bad}");
    }
    assert_eq!(ctx.settings.get().secure_dns, "https://10.0.0.1/q");
}

#[test]
fn tab_session_round_trip() {
    let dir = TempDir::new("tabs");
    let ctx = context(&dir);
    let tab = |i: u32, closed_at: Option<i64>| TabSnapshot {
        tab_id: format!("00000000-0000-4000-8000-0000000000{i:02}"),
        position: i,
        url: format!("https://t{i}.example/"),
        title: format!("T{i}"),
        scroll_y: 100 * i as i32,
        is_active: i == 1,
        group_id: None,
        closed_at,
        window: 0,
    };
    let open: Vec<TabSnapshot> = (0..3).map(|i| tab(i, None)).collect();
    let session = TabSession {
        tabs: open.clone(),
        groups: vec![],
        windows: vec![],
    };
    ctx.profile().session.save(session.clone()).unwrap();
    assert_eq!(ctx.profile().session.load().unwrap(), session);
    ctx.profile()
        .session
        .save(TabSession {
            tabs: open[..1].to_vec(),
            groups: vec![],
            windows: vec![],
        })
        .unwrap();
    assert_eq!(
        ctx.profile().session.load().unwrap().tabs.len(),
        1,
        "a save replaces the session"
    );
}

#[test]
fn tab_session_keeps_windows() {
    let dir = TempDir::new("tab_windows");
    let ctx = context(&dir);
    let tab = |i: u32, window: u32, position: u32| TabSnapshot {
        tab_id: i.to_string(),
        position,
        url: format!("https://w{window}t{i}.example/"),
        title: format!("T{i}"),
        scroll_y: 0,
        is_active: position == 0,
        group_id: None,
        closed_at: None,
        window,
    };
    let session = TabSession {
        tabs: vec![tab(1, 0, 0), tab(2, 0, 1), tab(3, 1, 0)],
        groups: vec![],
        windows: vec![
            WindowState {
                window: 0,
                x: -40,
                y: 30,
                width: 1280,
                height: 800,
                maximized: false,
            },
            WindowState {
                window: 1,
                x: 120,
                y: 140,
                width: 900,
                height: 600,
                maximized: true,
            },
        ],
    };
    ctx.profile().session.save(session.clone()).unwrap();
    assert_eq!(ctx.profile().session.load().unwrap(), session);
    // A window without open tabs is dropped, as a group without tabs is.
    let mut lonely = session.clone();
    lonely.tabs.retain(|t| t.window == 0);
    ctx.profile().session.save(lonely).unwrap();
    let back = ctx.profile().session.load().unwrap();
    assert_eq!(back.windows.len(), 1);
    assert_eq!(back.windows[0].window, 0);
}

#[test]
fn a_session_without_windows_serializes_as_before() {
    let tab = TabSnapshot {
        tab_id: "a".into(),
        position: 0,
        url: "https://a.example/".into(),
        title: "A".into(),
        scroll_y: 0,
        is_active: true,
        group_id: None,
        closed_at: None,
        window: 0,
    };
    let session = TabSession {
        tabs: vec![tab],
        groups: vec![],
        windows: vec![],
    };
    let json = serde_json::to_string(&session).unwrap();
    assert!(!json.contains("window"), "phones get the same JSON: {json}");
    let old = r#"{"tabs":[{"tab_id":"a","position":0,"url":"https://a.example/","title":"A"}],"groups":[]}"#;
    let read: TabSession = serde_json::from_str(old).unwrap();
    assert_eq!(read.tabs[0].window, 0);
    assert!(read.windows.is_empty());
}

#[test]
fn a_version_2_session_is_read_after_the_closed_tab_columns_arrive() {
    let dir = TempDir::new("tabs_migrate");
    let path = dir.0.join("ct.db");
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch(include_str!("../src/infra/sqlite/migrations/0001_init.sql"))
            .unwrap();
        c.execute_batch(include_str!(
            "../src/infra/sqlite/migrations/0002_site_settings.sql"
        ))
        .unwrap();
        c.execute_batch(
            "INSERT INTO schema_meta (key, value) VALUES ('version', '2')
               ON CONFLICT(key) DO UPDATE SET value = excluded.value;
             INSERT INTO tab_session (tab_id, position, url, title, scroll_y, is_active, updated_at)
               VALUES ('00000000-0000-4000-8000-000000000001', 0, 'https://a.example/', 'A', 40, 1, 1);",
        )
        .unwrap();
    }
    let db = Db::open(&path).unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    let s = ct_core::domain::ports::SettingsRepo::load_session(&db).unwrap();
    assert_eq!(s.tabs.len(), 1);
    assert_eq!(s.tabs[0].url, "https://a.example/");
    assert_eq!(s.tabs[0].closed_at, None);
    assert!(s.groups.is_empty());
}

#[test]
fn the_ten_newest_closed_tabs_and_the_groups_are_kept() {
    let dir = TempDir::new("closed_tabs");
    let ctx = context(&dir);
    let tab = |i: u32, closed_at: Option<i64>, group: Option<&str>| TabSnapshot {
        tab_id: format!("00000000-0000-4000-8000-0000000000{i:02}"),
        position: i,
        url: format!("https://t{i}.example/"),
        title: String::new(),
        scroll_y: 0,
        is_active: false,
        group_id: group.map(str::to_owned),
        closed_at,
        window: 0,
    };
    let mut tabs = vec![tab(0, None, Some("g1")), tab(1, None, None)];
    // Fourteen closed tabs, the oldest first; and one repeated id, which is dropped.
    tabs.extend((2..16).map(|i| tab(i, Some(1_000 + i as i64), None)));
    tabs.push(tab(1, Some(5_000), None));
    let groups = vec![
        TabGroup {
            group_id: "g1".into(),
            title: "Trip".into(),
            color: 9,
            collapsed: true,
        },
        TabGroup {
            group_id: "empty".into(),
            title: "Gone".into(),
            color: 0,
            collapsed: false,
        },
    ];
    ctx.profile()
        .session
        .save(TabSession {
            tabs,
            groups,
            windows: vec![],
        })
        .unwrap();
    let back = ctx.profile().session.load().unwrap();
    let open: Vec<_> = back.tabs.iter().filter(|t| t.closed_at.is_none()).collect();
    let closed: Vec<_> = back.tabs.iter().filter_map(|t| t.closed_at).collect();
    assert_eq!(open.len(), 2);
    assert_eq!(open[0].group_id.as_deref(), Some("g1"));
    assert_eq!(
        closed,
        (6..16).rev().map(|i| 1_000 + i as i64).collect::<Vec<_>>(),
        "newest first"
    );
    assert_eq!(back.groups.len(), 1, "a group without tabs is dropped");
    assert_eq!(
        back.groups[0].color, 5,
        "colour index stays within the six tints"
    );
}

#[test]
fn downloads_lifecycle() {
    let dir = TempDir::new("downloads");
    let ctx = context(&dir);
    let d = ctx
        .profile()
        .downloads
        .create(
            "https://a.example/f.pdf",
            "../f.pdf",
            Some("application/pdf"),
            Some(42),
            true,
        )
        .unwrap();
    assert_eq!(d.file_name, "_f.pdf");
    assert!(d.incognito && d.status == DownloadStatus::Pending);
    ctx.profile()
        .downloads
        .update_status(
            d.id,
            DownloadStatus::Done,
            Some(1234),
            Some("content://downloads/1"),
        )
        .unwrap();
    let list = ctx.profile().downloads.list().unwrap();
    assert_eq!(list[0].status, DownloadStatus::Done);
    assert_eq!(list[0].total_bytes, Some(1234));
    ctx.profile().downloads.rename(d.id, "f-1.pdf").unwrap();
    assert_eq!(
        ctx.profile().downloads.list().unwrap()[0].file_name,
        "f-1.pdf"
    );
    assert!(ctx.profile().downloads.rename(d.id, "").is_err());
    assert!(ctx
        .profile()
        .downloads
        .update_status(999, DownloadStatus::Done, None, None)
        .is_err());
    ctx.profile().downloads.delete(d.id).unwrap();
    assert!(ctx.profile().downloads.list().unwrap().is_empty());
}

#[test]
fn site_allowlist_survives_restart() {
    let dir = TempDir::new("sites");
    let ctx = context(&dir);
    ctx.profile()
        .sites
        .set_adblock("news.example", false)
        .unwrap();
    drop(ctx);
    let next = context(&dir);
    assert!(!next.adblock.site_enabled("https://www.news.example/a"));
}

#[test]
fn adblock_version_matches_cargo_lock() {
    let lock = include_str!("../Cargo.lock");
    let key = "name = \"adblock\"\nversion = \"";
    let at = lock.find(key).unwrap() + key.len();
    let version = &lock[at..at + lock[at..].find('"').unwrap()];
    assert_eq!(version, ct_core::infra::adblock::ADBLOCK_VERSION);
}

#[test]
fn week_16_settings_are_checked_and_bad_stored_values_fall_back() {
    let dir = TempDir::new("settings16");
    let ctx = context(&dir);
    let base = ctx.settings.get();
    assert!(base.https_first && !base.do_not_track && !base.dark_sites);
    assert_eq!((base.text_zoom, base.homepage.as_str()), (100, ""));
    assert_eq!(base.toolbar_shortcut, "new_tab");
    let good = Settings {
        text_zoom: 300,
        homepage: "https://kompas.com/".into(),
        toolbar_shortcut: "share".into(),
        ..base.clone()
    };
    ctx.settings.save(good.clone()).unwrap();
    for bad in [
        Settings {
            text_zoom: 49,
            ..good.clone()
        },
        Settings {
            text_zoom: 301,
            ..good.clone()
        },
        Settings {
            homepage: "kompas.com".into(),
            ..good.clone()
        },
        Settings {
            homepage: "javascript:alert(1)".into(),
            ..good.clone()
        },
        Settings {
            homepage: "https://kompas.com/#top".into(),
            ..good.clone()
        },
        Settings {
            toolbar_shortcut: "print".into(),
            ..good.clone()
        },
    ] {
        assert!(ctx.settings.save(bad.clone()).is_err(), "{bad:?}");
    }
    assert_eq!(ctx.settings.get(), good);
    drop(ctx);
    // Values an older build might have stored: each bad field alone goes back to its default.
    {
        let conn = rusqlite::Connection::open(dir.0.join("ct.db")).unwrap();
        conn.execute(
            "UPDATE settings SET value = '7' WHERE key = 'text_zoom'",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE settings SET value = '\"print\"' WHERE key = 'toolbar_shortcut'",
            [],
        )
        .unwrap();
    }
    let s = context(&dir).settings.get();
    assert_eq!((s.text_zoom, s.toolbar_shortcut.as_str()), (100, "new_tab"));
    assert_eq!(s.homepage, "https://kompas.com/");
}
