mod common;

use common::{context, TempDir};
use ct_core::domain::model::{PermissionState, Settings, SitePermission, SiteSettings};
use ct_core::infra::sqlite::{Db, SCHEMA_VERSION};

#[test]
fn a_version_1_database_gains_the_site_columns_and_keeps_its_rows() {
    let dir = TempDir::new("sites_migrate");
    let path = dir.0.join("ct.db");
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch(include_str!("../src/infra/sqlite/migrations/0001_init.sql"))
            .unwrap();
        c.execute_batch(
            "INSERT INTO schema_meta (key, value) VALUES ('version', '1')
               ON CONFLICT(key) DO UPDATE SET value = excluded.value;
             INSERT INTO site_settings (host, adblock_enabled, updated_at) VALUES ('news.example', 0, 1);",
        )
        .unwrap();
    }
    let db = Db::open(&path).unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    let rows = ct_core::domain::ports::SiteRepo::sites(&db).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0],
        SiteSettings {
            adblock: false,
            ..SiteSettings::new("news.example")
        }
    );
}

#[test]
fn a_subdomain_and_its_site_share_one_row() {
    let dir = TempDir::new("sites_domain");
    let ctx = context(&dir);
    ctx.profile()
        .sites
        .set_permission(
            "news.example",
            SitePermission::Camera,
            PermissionState::Allow,
        )
        .unwrap();
    let s = ctx.settings.get();
    for url in [
        "https://m.news.example/a",
        "news.example",
        "https://www.news.example/",
    ] {
        let site = ct_core::domain::url::registrable_domain(url);
        assert_eq!(
            ctx.profile()
                .sites
                .effective(site.as_deref(), SitePermission::Camera, &s),
            PermissionState::Allow,
            "{url}"
        );
    }
    assert_eq!(ctx.profile().sites.list().len(), 1);
}

#[test]
fn defaults_are_settled_from_settings_except_the_asking_ones() {
    let dir = TempDir::new("sites_defaults");
    let ctx = context(&dir);
    let s = Settings {
        javascript: true,
        popups: false,
        third_party_cookies: false,
        sound: true,
        ..ctx.settings.get()
    };
    let e = |p| ctx.profile().sites.effective(Some("a.example"), p, &s);
    assert_eq!(e(SitePermission::Javascript), PermissionState::Allow);
    assert_eq!(e(SitePermission::Popups), PermissionState::Block);
    assert_eq!(e(SitePermission::ThirdPartyCookies), PermissionState::Block);
    assert_eq!(e(SitePermission::Sound), PermissionState::Allow);
    for p in [
        SitePermission::Camera,
        SitePermission::Microphone,
        SitePermission::Location,
        SitePermission::ProtectedMedia,
    ] {
        assert_eq!(e(p), PermissionState::Default, "{p:?} asks");
    }
    ctx.profile()
        .sites
        .set_permission(
            "a.example",
            SitePermission::Javascript,
            PermissionState::Block,
        )
        .unwrap();
    assert_eq!(e(SitePermission::Javascript), PermissionState::Block);
    assert_eq!(
        ctx.profile()
            .sites
            .effective(None, SitePermission::Javascript, &s),
        PermissionState::Allow
    );
}

#[test]
fn rows_back_at_the_defaults_disappear_and_survive_a_restart_otherwise() {
    let dir = TempDir::new("sites_rows");
    let ctx = context(&dir);
    ctx.profile()
        .sites
        .set_permission("a.example", SitePermission::Sound, PermissionState::Block)
        .unwrap();
    ctx.profile()
        .sites
        .set_permission(
            "b.example",
            SitePermission::Location,
            PermissionState::Allow,
        )
        .unwrap();
    ctx.profile().sites.set_adblock("c.example", false).unwrap();
    ctx.profile()
        .sites
        .set_permission("a.example", SitePermission::Sound, PermissionState::Default)
        .unwrap();
    assert_eq!(
        ctx.profile()
            .sites
            .list()
            .iter()
            .map(|s| s.host.as_str())
            .collect::<Vec<_>>(),
        ["b.example", "c.example"]
    );
    drop(ctx);

    let next = context(&dir);
    assert_eq!(
        next.profile().sites.get("b.example").location,
        PermissionState::Allow
    );
    assert!(!next.adblock.site_enabled("https://c.example/"));
    next.profile().sites.reset("b.example").unwrap();
    assert_eq!(
        next.profile().sites.get("b.example"),
        SiteSettings::new("b.example")
    );
    next.profile().sites.reset_all().unwrap();
    assert!(next.profile().sites.list().is_empty());
}
