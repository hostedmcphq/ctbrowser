//! Profiles (docs/superpowers/specs/2026-12-19-profiles-design.md): one database each, one active.

mod common;

use common::{config, context, TempDir};
use ct_core::app::AppContext;
use ct_core::domain::error::DomainError;
use ct_core::domain::model::{
    ClearRange, DownloadStatus, TabSession, TabSnapshot, Transition, MAX_PROFILES,
};

const B: &str = "0b7e1c5a-53f1-4a53-9d8e-6b1f0c2d3e4f";
const C: &str = "1b7e1c5a-53f1-4a53-9d8e-6b1f0c2d3e4f";

fn tab(id: &str, url: &str) -> TabSnapshot {
    TabSnapshot {
        tab_id: id.into(),
        position: 0,
        url: url.into(),
        title: String::new(),
        scroll_y: 0,
        is_active: true,
        group_id: None,
        closed_at: None,
        window: 0,
    }
}

fn session(id: &str, url: &str) -> TabSession {
    TabSession {
        tabs: vec![tab(id, url)],
        ..TabSession::default()
    }
}

/// One visit, bookmark, download, site setting and tab, all named after `host`.
fn fill(ctx: &AppContext, host: &str) {
    let p = ctx.profile();
    let url = format!("https://{host}/");
    p.history
        .record_visit(&url, host, Transition::Typed, false)
        .unwrap();
    p.bookmarks.add_bookmark(None, &url, host).unwrap();
    p.downloads
        .create(&url, &format!("{host}.pdf"), None, None, false)
        .unwrap();
    p.sites.set_user_agent(host, "iphone").unwrap();
    ctx.save_session(None, session(host, &url)).unwrap();
}

/// What `fill` left in the active profile, as host names.
fn hosts(ctx: &AppContext) -> Vec<Vec<String>> {
    let p = ctx.profile();
    vec![
        p.history
            .list(None, 10)
            .unwrap()
            .into_iter()
            .map(|h| h.title)
            .collect(),
        p.bookmarks
            .children(None)
            .unwrap()
            .into_iter()
            .map(|b| b.title)
            .collect(),
        p.downloads
            .list()
            .unwrap()
            .into_iter()
            .map(|d| d.file_name.trim_end_matches(".pdf").to_string())
            .collect(),
        p.sites.list().into_iter().map(|s| s.host).collect(),
        p.session
            .load()
            .unwrap()
            .tabs
            .into_iter()
            .map(|t| t.tab_id)
            .collect(),
    ]
}

fn all(host: &str) -> Vec<Vec<String>> {
    vec![vec![host.to_string()]; 5]
}

fn invalid<T: std::fmt::Debug>(r: Result<T, DomainError>) {
    assert!(matches!(r, Err(DomainError::InvalidInput(_))), "{r:?}");
}

#[test]
fn a_new_core_has_main_only() {
    let dir = TempDir::new("profiles_new");
    let ctx = context(&dir);
    let all = ctx.profiles().unwrap();
    assert_eq!(all.active, "main");
    assert_eq!(all.max, MAX_PROFILES);
    assert_eq!(all.profiles.len(), 1);
    assert_eq!(all.profiles[0].id, "main");
    assert_eq!(all.profiles[0].name, "");
}

#[test]
fn each_profile_has_its_own_data() {
    let dir = TempDir::new("profiles_data");
    let ctx = context(&dir);
    fill(&ctx, "main.example");
    ctx.create_profile(B, " Shop ", 2).unwrap();
    ctx.switch_profile(B).unwrap();
    assert_eq!(ctx.profile().id, B);
    assert_eq!(hosts(&ctx), vec![Vec::<String>::new(); 5]);
    assert!(ctx.profile().omnibox.local("main", 8).unwrap().is_empty());
    fill(&ctx, "shop.example");
    assert_eq!(hosts(&ctx), all("shop.example"));

    ctx.switch_profile("main").unwrap();
    assert_eq!(hosts(&ctx), all("main.example"));
    let list = ctx.profiles().unwrap();
    assert_eq!(list.active, "main");
    let shop = list.profiles.iter().find(|p| p.id == B).unwrap();
    assert_eq!((shop.name.as_str(), shop.color, shop.tabs), ("Shop", 2, 1));
}

#[test]
fn a_visit_queued_before_a_switch_stays_in_its_profile() {
    let dir = TempDir::new("profiles_queue");
    let ctx = context(&dir);
    ctx.create_profile(B, "Shop", 1).unwrap();
    ctx.profile()
        .history
        .record_visit("https://late.example/", "late", Transition::Link, false)
        .unwrap();
    ctx.switch_profile(B).unwrap();
    assert!(ctx.profile().history.list(None, 10).unwrap().is_empty());
    ctx.switch_profile("main").unwrap();
    assert_eq!(ctx.profile().history.list(None, 10).unwrap().len(), 1);
}

#[test]
fn settings_and_scripts_are_shared() {
    let dir = TempDir::new("profiles_shared");
    let ctx = context(&dir);
    ctx.create_profile(B, "Shop", 1).unwrap();
    let mut s = ctx.settings.get();
    s.theme = "dark".into();
    ctx.settings.save(s).unwrap();
    ctx.switch_profile(B).unwrap();
    assert_eq!(ctx.settings.get().theme, "dark");
}

#[test]
fn ad_blocking_off_for_a_site_stays_in_its_profile() {
    let dir = TempDir::new("profiles_allow");
    let ctx = context(&dir);
    ctx.create_profile(B, "Shop", 1).unwrap();
    ctx.profile()
        .sites
        .set_adblock("news.example", false)
        .unwrap();
    ctx.adblock.allow_site("news.example", true);
    assert!(!ctx.adblock.site_enabled("https://news.example/"));
    ctx.switch_profile(B).unwrap();
    assert!(ctx.adblock.site_enabled("https://news.example/"));
    ctx.switch_profile("main").unwrap();
    assert!(!ctx.adblock.site_enabled("https://news.example/"));
}

#[test]
fn the_active_profile_survives_a_restart() {
    let dir = TempDir::new("profiles_restart");
    {
        let ctx = context(&dir);
        ctx.create_profile(B, "Shop", 1).unwrap();
        ctx.switch_profile(B).unwrap();
        fill(&ctx, "shop.example");
    }
    let ctx = context(&dir);
    assert_eq!(ctx.profile().id, B);
    assert_eq!(hosts(&ctx), all("shop.example"));
}

/// The registry without its folder (a half-deleted profile): Main, not an empty stranger.
#[test]
fn a_missing_folder_falls_back_to_main() {
    let dir = TempDir::new("profiles_missing");
    {
        let ctx = context(&dir);
        fill(&ctx, "main.example");
        ctx.create_profile(B, "Shop", 1).unwrap();
        ctx.switch_profile(B).unwrap();
    }
    std::fs::remove_dir_all(dir.0.join("profiles").join(B)).unwrap();
    let ctx = AppContext::build(config(&dir, "en", 3000)).unwrap();
    assert_eq!(ctx.profile().id, "main");
    assert_eq!(ctx.profiles().unwrap().active, "main");
    assert_eq!(hosts(&ctx), all("main.example"));
}

#[test]
fn the_limit_names_and_ids_are_checked() {
    let dir = TempDir::new("profiles_limits");
    let ctx = context(&dir);
    let long = "x".repeat(31);
    for name in ["", "   ", long.as_str()] {
        invalid(ctx.create_profile(B, name, 0));
    }
    for id in [
        "main",
        "",
        "../x",
        "0B7E1C5A-53F1-4A53-9D8E-6B1F0C2D3E4F",
        "0b7e1c5a",
    ] {
        invalid(ctx.create_profile(id, "Shop", 0));
    }
    invalid(ctx.create_profile(B, "Shop", 6));
    // 30 characters count as characters, not bytes.
    ctx.create_profile(B, &"é".repeat(30), 5).unwrap();
    invalid(ctx.create_profile(B, "Again", 0));
    invalid(ctx.update_profile(B, "", 0));
    invalid(ctx.update_profile(C, "Nobody", 0));
    invalid(ctx.switch_profile(C));
    for i in 2..MAX_PROFILES {
        ctx.create_profile(&format!("{i}{}", &B[1..]), "More", 0)
            .unwrap();
    }
    assert_eq!(
        ctx.profiles().unwrap().profiles.len(),
        MAX_PROFILES as usize
    );
    invalid(ctx.create_profile(&format!("f{}", &B[1..]), "One too many", 0));
}

#[test]
fn main_takes_a_name_and_gives_it_back() {
    let dir = TempDir::new("profiles_rename");
    let ctx = context(&dir);
    assert_eq!(ctx.update_profile("main", "Home", 3).unwrap().name, "Home");
    let main = &ctx.profiles().unwrap().profiles[0];
    assert_eq!((main.name.as_str(), main.color), ("Home", 3));
    // An empty name is Main's own: the app shows its translated one.
    assert_eq!(ctx.update_profile("main", " ", 3).unwrap().name, "");
}

#[test]
fn delete_removes_the_folder_and_refuses_main_and_the_active_one() {
    let dir = TempDir::new("profiles_delete");
    let ctx = context(&dir);
    ctx.create_profile(B, "Shop", 1).unwrap();
    ctx.switch_profile(B).unwrap();
    fill(&ctx, "shop.example");
    invalid(ctx.delete_profile(B));
    invalid(ctx.delete_profile("main"));
    ctx.switch_profile("main").unwrap();
    invalid(ctx.delete_profile("main"));
    let folder = dir.0.join("profiles").join(B);
    assert!(folder.exists());
    ctx.delete_profile(B).unwrap();
    assert!(!folder.exists());
    assert_eq!(ctx.profiles().unwrap().profiles.len(), 1);
    // The same id again starts empty.
    ctx.create_profile(B, "Shop", 1).unwrap();
    ctx.switch_profile(B).unwrap();
    assert_eq!(hosts(&ctx), vec![Vec::<String>::new(); 5]);
}

/// A save that was still on its way when the profile changed must not land in the new one.
#[test]
fn a_session_for_another_profile_is_refused() {
    let dir = TempDir::new("profiles_session");
    let ctx = context(&dir);
    ctx.create_profile(B, "Shop", 1).unwrap();
    ctx.save_session(Some("main"), session("a", "https://a.example/"))
        .unwrap();
    ctx.switch_profile(B).unwrap();
    invalid(ctx.save_session(Some("main"), session("late", "https://late.example/")));
    assert!(ctx.profile().session.load().unwrap().tabs.is_empty());
    ctx.switch_profile("main").unwrap();
    assert_eq!(ctx.profile().session.load().unwrap().tabs[0].tab_id, "a");
}

#[test]
fn a_download_finishing_after_a_switch_updates_its_own_profile() {
    let dir = TempDir::new("profiles_download");
    let ctx = context(&dir);
    let new = |name: &str| {
        ctx.profile()
            .downloads
            .create("https://a.example/f", name, None, None, false)
            .unwrap()
            .id
    };
    let in_main = new("main.pdf");
    ctx.create_profile(B, "Shop", 1).unwrap();
    ctx.switch_profile(B).unwrap();
    let in_shop = new("shop.pdf");
    assert_eq!(in_main, in_shop, "ids repeat between databases");

    ctx.with_downloads(Some("main"), |d| {
        d.update_status(in_main, DownloadStatus::Done, Some(9), None)
    })
    .unwrap();
    assert_ne!(
        ctx.profile().downloads.list().unwrap()[0].status,
        DownloadStatus::Done
    );
    ctx.switch_profile("main").unwrap();
    assert_eq!(
        ctx.profile().downloads.list().unwrap()[0].status,
        DownloadStatus::Done
    );
    invalid(ctx.with_downloads(Some(C), |d| d.list()));
}

#[test]
fn clear_others_empties_inactive_profiles_only() {
    let dir = TempDir::new("profiles_clear");
    let ctx = context(&dir);
    fill(&ctx, "main.example");
    ctx.create_profile(B, "Shop", 1).unwrap();
    ctx.switch_profile(B).unwrap();
    fill(&ctx, "shop.example");
    ctx.clear_other_profiles(&["history".into(), "tabs".into()])
        .unwrap();
    assert_eq!(hosts(&ctx), all("shop.example"));
    let main = ctx.profiles().unwrap().profiles[0].clone();
    assert_eq!((main.id.as_str(), main.tabs), ("main", 0));
    ctx.switch_profile("main").unwrap();
    let left = hosts(&ctx);
    assert!(left[0].is_empty() && left[4].is_empty(), "{left:?}");
    assert_eq!(left[1], ["main.example"], "bookmarks stay");
    assert_eq!(
        ctx.profile().history.clear(ClearRange::All).unwrap(),
        0,
        "nothing left to clear"
    );
}

/// The profile left closes on a thread of its own: switching straight back opens it again while
/// it may still be closing, and nothing written on either side is lost.
#[test]
fn switching_back_and_forth_at_once_keeps_every_visit() {
    let dir = TempDir::new("profiles_back_and_forth");
    let ctx = context(&dir);
    ctx.create_profile(B, "Shop", 1).unwrap();
    for i in 0..20 {
        let id = if i % 2 == 0 { B } else { "main" };
        ctx.switch_profile(id).unwrap();
        let url = format!("https://site{i}.example/");
        ctx.profile()
            .history
            .record_visit(&url, &url, Transition::Typed, false)
            .unwrap();
        ctx.save_session(None, session(&format!("t{i}"), &url))
            .unwrap();
    }
    let seen = |ctx: &AppContext| {
        let mut v: Vec<String> = ctx
            .profile()
            .history
            .list(None, 50)
            .unwrap()
            .into_iter()
            .map(|h| h.url)
            .collect();
        v.sort();
        v
    };
    let want = |odd: bool| {
        let mut v: Vec<String> = (0..20)
            .filter(|i| (i % 2 == 1) == odd)
            .map(|i| format!("https://site{i}.example/"))
            .collect();
        v.sort();
        v
    };
    assert_eq!(seen(&ctx), want(true), "main");
    assert_eq!(ctx.profile().session.load().unwrap().tabs[0].tab_id, "t19");
    ctx.switch_profile(B).unwrap();
    assert_eq!(seen(&ctx), want(false), "shop");
    assert_eq!(ctx.profile().session.load().unwrap().tabs[0].tab_id, "t18");
    // Left just now, and gone at once with its folder.
    ctx.switch_profile("main").unwrap();
    ctx.delete_profile(B).unwrap();
    assert!(!dir.0.join("profiles").join(B).exists());
}
