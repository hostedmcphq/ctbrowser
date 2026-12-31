//! Contract of the JSON door used by the native apps (ADR-25, docs/01 §7.2).

mod common;

use common::TempDir;
use ct_core::platform::dispatch::{call, METHODS};
use serde_json::{json, Value};

fn parse(s: &str) -> Value {
    serde_json::from_str(s).expect("dispatcher answers JSON")
}

fn ok(method: &str, args: Value) -> Value {
    let v = parse(&call(method, &args.to_string()));
    assert!(v.get("err").is_none(), "{method}: {v}");
    v["ok"].clone()
}

#[test]
fn every_method_routes_and_answers_json() {
    let dir = TempDir::new("dispatch");
    ct_core::api::init::init_core(common::config(&dir, "en", 4096)).unwrap();

    // Every listed method is known: missing arguments may fail, but never as "unknown method".
    for m in METHODS {
        let v = parse(&call(m, "{}"));
        let msg = v["err"]["message"].as_str().unwrap_or("");
        assert!(!msg.contains("unknown method"), "{m} is not routed");
    }

    // Errors keep their kind; unknown methods and bad JSON are InvalidInput.
    let v = parse(&call("nope.nothing", "{}"));
    assert_eq!(v["err"]["kind"], "InvalidInput");
    let v = parse(&call("settings.getSettings", "{not json"));
    assert_eq!(v["err"]["kind"], "InvalidInput");

    // Shapes the Kotlin side relies on (docs/03 §8).
    let s = ok("settings.getSettings", json!({}));
    assert_eq!(s["search_engine"], "duckduckgo");
    let mut s2 = s.clone();
    s2["theme"] = json!("dark");
    ok("settings.saveSettings", json!({ "settings": s2 }));
    assert_eq!(ok("settings.getSettings", json!({}))["theme"], "dark");

    let node = ok(
        "bookmarks.addBookmark",
        json!({ "parent_id": null, "url": "https://example.com/", "title": "Example" }),
    );
    assert_eq!(node["is_folder"], false);
    let found = ok(
        "bookmarks.findBookmark",
        json!({ "url": "https://example.com/#x" }),
    );
    assert_eq!(found["id"], node["id"]);
    assert_eq!(
        ok(
            "bookmarks.isBookmarked",
            json!({ "url": "https://example.com/" })
        ),
        true
    );

    // Optional arguments may be left out; unit enums are strings.
    ok(
        "history.recordVisit",
        json!({
            "url": "https://news.example/a", "title": "A", "transition": "Typed", "incognito": false
        }),
    );
    let page = ok("history.listHistory", json!({ "limit": 10 }));
    assert_eq!(page.as_array().unwrap().len(), 1);
    ok("history.clearHistory", json!({ "range": "All" }));

    // Data enums are externally tagged.
    let kind = ok("omnibox.classifyInput", json!({ "text": "kompas.com" }));
    assert_eq!(kind["Url"]["url"], "https://kompas.com/");
    // Selected text is always a search, even when it looks like an address or a keyword.
    let search = ok("omnibox.searchUrl", json!({ "text": " g  kompas.com\n" }));
    assert_eq!(search, "https://duckduckgo.com/?q=g+kompas.com");
    // Reading list: made on first use, unread first.
    let item = ok(
        "bookmarks.addToReadingList",
        json!({ "url": "https://kompas.com/read", "title": "Read later" }),
    );
    assert_eq!(item["unread"], true);
    ok(
        "bookmarks.setRead",
        json!({ "id": item["id"], "read": true }),
    );
    let list = ok("bookmarks.listReadingList", json!({}));
    assert_eq!(list[0]["unread"], false);
    let verdict = ok(
        "adblock.checkRequest",
        json!({ "req": {
            "url": "https://ads.example/x.js", "source_url": "https://news.example/",
            "is_main_frame": false, "accept": null, "tab_id": 1
        }}),
    );
    assert!(
        verdict == json!("Allow") || verdict.get("Block").is_some() || verdict == json!("Block")
    );
    // A plain address passes; the answer is a Verdict like checkRequest's.
    assert_eq!(
        ok(
            "adblock.checkNavigation",
            json!({ "url": "https://news.example/a" })
        ),
        json!("Allow")
    );
    // My filters (docs/decisions/2026-12-07-setelan-via.md §5.1).
    let r = ok(
        "adblock.setMyFilters",
        json!({ "text": "||mine.example^\n||bad.example^$nonsense-option" }),
    );
    assert_eq!(r["rules"], 1);
    assert_eq!(r["invalid"][0]["line"], 2);
    assert_eq!(r["invalid"][0]["text"], "||bad.example^$nonsense-option");
    ok(
        "adblock.addMyFilter",
        json!({ "rule": "news.example##.promo" }),
    );
    ok(
        "adblock.removeMyFilter",
        json!({ "rule": "||mine.example^" }),
    );
    // User scripts: the shapes the platforms read.
    let src = "// ==UserScript==\n// @name T\n// @match *://a.test/*\n// ==/UserScript==\n1";
    let saved = ok("scripts.save", json!({ "source": src }));
    assert_eq!(saved["name"], "T");
    assert_eq!(saved["run_at"], "end");
    assert_eq!(saved["enabled"], true);
    let id = saved["id"].as_i64().unwrap();
    assert_eq!(
        ok("scripts.forUrl", json!({ "url": "https://a.test/" }))
            .as_array()
            .unwrap()
            .len(),
        1
    );
    ok("scripts.setEnabled", json!({ "id": id, "enabled": false }));
    assert_eq!(ok("scripts.list", json!({}))[0]["enabled"], false);
    ok("scripts.delete", json!({ "id": id }));
    let v = parse(&call("scripts.save", &json!({ "source": "1" }).to_string()));
    assert_eq!(v["err"]["kind"], "InvalidInput");

    let mine = ok("adblock.myFilters", json!({}));
    assert_eq!(
        mine["text"],
        "||bad.example^$nonsense-option\nnews.example##.promo"
    );
    assert_eq!(mine["rules"], 1);
    // Site user agent and images (§5.2, §5.5).
    ok(
        "sites.setSiteUserAgent",
        json!({ "url_or_host": "https://m.news.example/a", "value": "iphone" }),
    );
    let site = ok(
        "sites.getSiteSettings",
        json!({ "url_or_host": "news.example" }),
    );
    assert_eq!(site["user_agent"], "iphone");
    assert_eq!(site["images"], "Default");
    let presets = ok("sites.userAgentPresets", json!({}));
    assert!(presets["android"].as_str().unwrap().contains("Android"));
    assert_eq!(
        ok(
            "sites.sitePermission",
            json!({ "url": "https://news.example/", "permission": "Images" })
        ),
        "Allow"
    );
    // Data saver: one answer for images, video and list updates.
    let saves = |metered: bool| ok("settings.savesData", json!({ "metered": metered }));
    assert_eq!((saves(false), saves(true)), (json!(false), json!(false)));
    let mut s = ok("settings.getSettings", json!({}));
    s["data_saver"] = json!("mobile");
    ok("settings.saveSettings", json!({ "settings": s }));
    assert_eq!((saves(false), saves(true)), (json!(false), json!(true)));
    let images = json!({ "url": "https://news.example/", "permission": "Images" });
    assert_eq!(ok("sites.sitePermission", images.clone()), "Default");
    s["data_saver"] = json!("always");
    ok("settings.saveSettings", json!({ "settings": s }));
    assert_eq!((saves(false), saves(true)), (json!(true), json!(true)));
    assert_eq!(ok("sites.sitePermission", images), "Block");
    // Show everything on this site: a site whose own Images is Allow is let through, videos too.
    let choose = |state: &str| {
        ok(
            "sites.setSitePermission",
            json!({ "url_or_host": "https://news.example/", "permission": "Images", "state": state }),
        )
    };
    let on = |url: &str| {
        ok(
            "settings.savesData",
            json!({ "metered": false, "url": url }),
        )
    };
    assert_eq!(on("https://news.example/a"), true);
    choose("Allow");
    assert_eq!(on("https://www.news.example/b"), false, "the whole site");
    assert_eq!(on("https://other.example/"), true, "only that site");
    assert_eq!(on("about:blank"), true, "no site");
    assert_eq!(saves(false), true, "lists wait as before");
    let named = || {
        let script = ok("settings.videoScript", json!({}));
        let script = script.as_str().unwrap().trim_end().to_string();
        script.ends_with(r#"})(["news.example"]);"#)
    };
    assert!(named(), "the script knows the site");
    choose("Block");
    assert_eq!(on("https://news.example/a"), true);
    assert!(!named());
    choose("Default");
    assert_eq!(on("https://news.example/a"), true);
    assert!(ok("settings.videoScript", json!({}))
        .as_str()
        .unwrap()
        .contains("HTMLMediaElement"));
    // `metered` may be left out; lists never fetched come with the saver on too.
    let plan = |args: Value| ok("filters.planUpdate", args).as_array().unwrap().len();
    assert!(plan(json!({ "force": false })) > 0);
    assert_eq!(
        plan(json!({ "force": false, "metered": true })),
        plan(json!({ "force": true, "metered": true }))
    );
    s["data_saver"] = json!("off");
    ok("settings.saveSettings", json!({ "settings": s }));

    let s = ok("settings.getSettings", json!({}));
    assert_eq!(s["images"], "always");
    assert_eq!(s["gpc"], true);
}
