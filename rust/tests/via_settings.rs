//! Settings and site fields of the Via-parity work (docs/decisions/2026-12-07-setelan-via.md
//! §5.2–§5.6).

mod common;

use std::sync::Arc;

use common::{context, TempDir};
use ct_core::domain::error::DomainError;
use ct_core::domain::model::{PermissionState, Settings, SitePermission};
use ct_core::domain::ports::SettingsRepo;
use ct_core::domain::user_agent;
use ct_core::infra::sqlite::Db;

#[test]
fn new_settings_have_their_defaults() {
    let dir = TempDir::new("via_defaults");
    let s = context(&dir).settings.get();
    assert!(!s.clear_on_exit);
    assert_eq!(s.clear_on_exit_types, "tabs,history,cookies,cache");
    assert!(s.gpc);
    assert!(!s.block_webrtc);
    assert_eq!(s.images, "always");
    assert!(s.hide_toolbar_on_scroll);
}

/// Settings › Search › Trending searches (docs/decisions/2026-12-07-trending.md): on until
/// turned off, and kept across a restart.
#[test]
fn trending_is_on_until_turned_off() {
    let dir = TempDir::new("via_trending");
    let c = context(&dir);
    assert!(c.settings.get().trending);
    let mut s = c.settings.get();
    s.trending = false;
    c.settings.save(s).unwrap();
    drop(c);
    assert!(!context(&dir).settings.get().trending);
}

/// Settings › Accessibility › Haptic feedback (docs/decisions/2026-12-07-settings-kategori.md): on
/// until the person turns it off, and kept across a restart.
#[test]
fn haptics_are_on_until_turned_off() {
    let dir = TempDir::new("via_haptics");
    let c = context(&dir);
    assert!(c.settings.get().haptics);
    let mut s = c.settings.get();
    s.haptics = false;
    c.settings.save(s).unwrap();
    drop(c);
    assert!(!context(&dir).settings.get().haptics);
}

#[test]
fn images_and_clear_types_only_take_known_values() {
    let dir = TempDir::new("via_validate");
    let ctx = context(&dir);
    let base = ctx.settings.get();
    for images in ["always", "wifi", "never"] {
        ctx.settings
            .save(Settings {
                images: images.into(),
                ..base.clone()
            })
            .unwrap();
    }
    let bad = ctx.settings.save(Settings {
        images: "sometimes".into(),
        ..base.clone()
    });
    assert!(matches!(bad, Err(DomainError::InvalidInput(_))));
    for types in ["", "tabs", "cache,history", "tabs,history,cookies,cache"] {
        ctx.settings
            .save(Settings {
                clear_on_exit_types: types.into(),
                ..base.clone()
            })
            .unwrap();
    }
    let bad = ctx.settings.save(Settings {
        clear_on_exit_types: "tabs,passwords".into(),
        ..base
    });
    assert!(matches!(bad, Err(DomainError::InvalidInput(_))));
}

#[test]
fn a_stored_value_that_no_longer_passes_goes_back_to_its_default() {
    let dir = TempDir::new("via_repair");
    {
        let db = Arc::new(Db::open(&dir.0.join("ct.db")).unwrap());
        db.set_many(&[
            ("images".into(), "\"sometimes\"".into()),
            ("clear_on_exit_types".into(), "\"tabs,passwords\"".into()),
            ("gpc".into(), "false".into()),
        ])
        .unwrap();
    }
    let s = context(&dir).settings.get();
    assert_eq!(s.images, "always");
    assert_eq!(s.clear_on_exit_types, "tabs,history,cookies,cache");
    assert!(!s.gpc, "a valid stored value stays");
}

#[test]
fn a_site_user_agent_is_one_of_the_choices_and_survives_a_restart() {
    let dir = TempDir::new("via_ua");
    {
        let ctx = context(&dir);
        for v in ["desktop", "iphone", "android", "custom:Foo/1.0 (bar)", ""] {
            ctx.profile().sites.set_user_agent("a.example", v).unwrap();
            assert_eq!(ctx.profile().sites.get("a.example").user_agent, v);
        }
        // Back at "" the row is gone.
        assert!(ctx.profile().sites.list().is_empty());
        for bad in [
            "custom:",
            "custom:a\nb",
            "mobile",
            &format!("custom:{}", "x".repeat(513)),
        ] {
            assert!(
                matches!(
                    ctx.profile().sites.set_user_agent("a.example", bad),
                    Err(DomainError::InvalidInput(_))
                ),
                "{bad:?}"
            );
        }
        ctx.profile()
            .sites
            .set_user_agent("a.example", "iphone")
            .unwrap();
    }
    let ctx = context(&dir);
    assert_eq!(ctx.profile().sites.get("a.example").user_agent, "iphone");
    assert_eq!(ctx.profile().sites.list().len(), 1);
}

#[test]
fn images_follow_the_site_then_the_global_choice() {
    let dir = TempDir::new("via_images");
    let ctx = context(&dir);
    let with = |images: &str| Settings {
        images: images.into(),
        ..ctx.settings.get()
    };
    let e = |s: &Settings| {
        ctx.profile()
            .sites
            .effective(Some("a.example"), SitePermission::Images, s)
    };
    assert_eq!(e(&with("always")), PermissionState::Allow);
    assert_eq!(e(&with("never")), PermissionState::Block);
    // "Only on Wi-Fi": the platform decides from the network.
    assert_eq!(e(&with("wifi")), PermissionState::Default);
    ctx.profile()
        .sites
        .set_permission("a.example", SitePermission::Images, PermissionState::Allow)
        .unwrap();
    assert_eq!(e(&with("never")), PermissionState::Allow);
    ctx.profile()
        .sites
        .set_permission("a.example", SitePermission::Images, PermissionState::Block)
        .unwrap();
    assert_eq!(e(&with("always")), PermissionState::Block);
    // The typed JNI call numbers it after the others.
    assert_eq!(SitePermission::from_index(8), Some(SitePermission::Images));
}

#[test]
fn presets_name_their_platforms() {
    assert!(user_agent::IPHONE.contains("iPhone") && user_agent::IPHONE.contains("Safari"));
    assert!(user_agent::ANDROID.contains("Android") && user_agent::ANDROID.contains("Chrome/"));
    assert!(user_agent::valid(""));
    assert!(!user_agent::valid("custom: "));
}
