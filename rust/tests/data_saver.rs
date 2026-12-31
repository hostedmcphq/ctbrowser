//! Data saver (docs/superpowers/specs/2026-12-19-data-saver-design.md): off until chosen, and one
//! place that says when it holds images, video and list updates back.

mod common;

use std::sync::Arc;

use common::{context, TempDir};
use ct_core::app::settings::video_script;
use ct_core::domain::error::DomainError;
use ct_core::domain::model::{PermissionState, Settings, SitePermission};
use ct_core::domain::ports::SettingsRepo;
use ct_core::infra::sqlite::Db;

fn with(images: &str, data_saver: &str) -> Settings {
    Settings {
        images: images.into(),
        data_saver: data_saver.into(),
        ..Default::default()
    }
}

#[test]
fn off_until_chosen_and_kept() {
    let dir = TempDir::new("saver_default");
    let c = context(&dir);
    assert_eq!(c.settings.get().data_saver, "off");
    for choice in ["always", "off", "mobile"] {
        c.settings.save(with("always", choice)).unwrap();
        assert_eq!(c.settings.get().data_saver, choice);
    }
    drop(c);
    assert_eq!(context(&dir).settings.get().data_saver, "mobile");
}

#[test]
fn only_known_values() {
    let dir = TempDir::new("saver_validate");
    let c = context(&dir);
    for bad in ["", "on", "Always", "wifi"] {
        assert!(
            matches!(
                c.settings.save(with("always", bad)),
                Err(DomainError::InvalidInput(_))
            ),
            "{bad:?}"
        );
    }
    assert_eq!(
        c.settings.get().data_saver,
        "off",
        "a refused save changes nothing"
    );
}

#[test]
fn a_stored_value_that_does_not_pass_goes_back_to_off() {
    let dir = TempDir::new("saver_repair");
    {
        let db = Arc::new(Db::open(&dir.0.join("ct.db")).unwrap());
        db.set_many(&[
            ("data_saver".into(), "\"sometimes\"".into()),
            ("images".into(), "\"wifi\"".into()),
        ])
        .unwrap();
    }
    let s = context(&dir).settings.get();
    assert_eq!(s.data_saver, "off");
    assert_eq!(s.images, "wifi", "a valid stored value stays");
}

#[test]
fn settings_from_before_read_as_off() {
    let s: Settings = serde_json::from_str(r#"{"images":"never"}"#).unwrap();
    assert_eq!(s.data_saver, "off");
}

/// The site's own choice, then Images › Never, then the data saver, then the network.
#[test]
fn images_follow_the_site_then_the_setting_then_the_saver() {
    use PermissionState::{Allow, Block, Default as Network};
    let dir = TempDir::new("saver_images");
    let ctx = context(&dir);
    let sites = &ctx.profile().sites;
    let state = |s: &Settings| sites.effective(Some("a.example"), SitePermission::Images, s);
    let table = [
        // images, data saver, without a choice for the site
        ("always", "off", Allow),
        ("always", "mobile", Network),
        ("always", "always", Block),
        ("wifi", "off", Network),
        ("wifi", "mobile", Network),
        ("wifi", "always", Block),
        ("never", "off", Block),
        ("never", "mobile", Block),
        ("never", "always", Block),
    ];
    for (images, saver, want) in table {
        assert_eq!(state(&with(images, saver)), want, "{images} + {saver}");
        // A page that belongs to no site gets the same.
        assert_eq!(
            sites.effective(None, SitePermission::Images, &with(images, saver)),
            want,
            "{images} + {saver}, no site"
        );
    }
    for own in [Allow, Block] {
        sites
            .set_permission("a.example", SitePermission::Images, own)
            .unwrap();
        for (images, saver, _) in table {
            assert_eq!(state(&with(images, saver)), own, "{images} + {saver}, site");
        }
    }
}

/// The saver is about images only here: every other site default stays what it was.
#[test]
fn nothing_else_of_a_site_changes() {
    let dir = TempDir::new("saver_others");
    let ctx = context(&dir);
    for p in [
        SitePermission::Javascript,
        SitePermission::Popups,
        SitePermission::ThirdPartyCookies,
        SitePermission::Sound,
        SitePermission::Camera,
    ] {
        let sites = &ctx.profile().sites;
        assert_eq!(
            sites.effective(Some("a.example"), p, &with("always", "always")),
            sites.effective(Some("a.example"), p, &with("always", "off")),
            "{p:?}"
        );
    }
}

#[test]
fn saves_data_always_or_on_a_metered_network() {
    for (saver, metered, want) in [
        ("off", false, false),
        ("off", true, false),
        ("mobile", false, false),
        ("mobile", true, true),
        ("always", false, true),
        ("always", true, true),
    ] {
        assert_eq!(
            with("always", saver).saves_data(metered),
            want,
            "{saver}, metered {metered}"
        );
    }
}

/// Lists wait while the saver holds, except one that is not there yet: the person just switched it
/// on, or the first download never came through, and without it nothing is blocked. "Update now"
/// fetches all the same.
#[test]
fn list_updates_wait_but_a_missing_list_comes() {
    let dir = TempDir::new("saver_lists");
    let ctx = context(&dir);
    for l in ctx.filters.list().unwrap() {
        let on = ["easylist", "easyprivacy"].contains(&l.id.as_str());
        ctx.filters.set_enabled(&l.id, on).unwrap();
    }
    let body = b"[Adblock Plus 2.0]\n! Title: T\n||ads.example^\n||more.example^\n";
    ctx.filters
        .apply("easylist", 200, body, Some("\"v1\""), None)
        .unwrap();
    // Checked long ago: due.
    rusqlite::Connection::open(dir.0.join("ct.db"))
        .unwrap()
        .execute(
            "UPDATE filter_lists SET last_checked_at = 1 WHERE id = 'easylist'",
            [],
        )
        .unwrap();
    let ids = |force: bool, hold: bool| {
        let mut ids: Vec<String> = ctx
            .filters
            .plan_update(force, hold)
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(false, false), ["easylist", "easyprivacy"]);
    assert_eq!(ids(false, true), ["easyprivacy"]);
    assert_eq!(ids(true, true), ["easylist", "easyprivacy"]);
    ctx.filters
        .apply("easyprivacy", 200, body, None, None)
        .unwrap();
    assert!(ids(false, true).is_empty());
}

/// The page script is a program of its own: platforms hand it to the page as it is.
#[test]
fn the_video_script_stands_alone() {
    let js = video_script(&[]);
    assert!(
        js.trim_start().starts_with("(function"),
        "no globals of its own"
    );
    assert!(js.trim_end().ends_with("})([]);"));
    let through = video_script(&["news.example".into(), "forum.example".into()]);
    assert!(through
        .trim_end()
        .ends_with(r#"})(["news.example","forum.example"]);"#));
    assert!(
        js.is_ascii(),
        "no encoding to get wrong on the way to a page"
    );
}

/// Its comments stay in the repo: every frame of every page would get them, and the apps carry them.
#[test]
fn the_video_script_goes_out_without_its_comments() {
    let script = video_script(&[]);
    let out: Vec<&str> = script.lines().collect();
    // images.js has its place before the last lines of video.js.
    let (before, after) = include_str!("../src/app/video.js")
        .split_once("  // images.js:")
        .unwrap();
    let code: Vec<&str> = before
        .lines()
        .chain(include_str!("../src/app/images.js").lines())
        .chain(after.lines().skip(1))
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .collect();
    assert!(code.len() > 100, "the script is there");
    assert_eq!(out, code, "the code and nothing else");
}
