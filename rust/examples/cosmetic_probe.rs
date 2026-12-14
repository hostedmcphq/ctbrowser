//! Which ad-looking elements of a page the cosmetic rules leave visible (docs/08 G2 site test).
//!
//!   cosmetic_probe <lists_dir> <page_url> <page.html>
//!
//! Prints the class and id names in the HTML that look like ad slots and whether the host CSS or
//! the generic rules cover them. Static HTML only: slots added by scripts are not seen.

use std::sync::Arc;

use adblock::lists::{FilterSet, ParseOptions};
use adblock::Engine;
use ct_core::app::adblock::AdblockService;
use ct_core::app::stats::StatsService;
use ct_core::domain::model::EngineStatus;
use ct_core::infra::adblock::resources::{is_trusted_list, TRUSTED};
use ct_core::infra::sqlite::Db;

fn names(html: &str, attr: &str) -> Vec<String> {
    let key = format!("{attr}=\"");
    let mut out = Vec::new();
    for part in html.split(&key).skip(1) {
        if let Some(end) = part.find('"') {
            out.extend(part[..end].split_whitespace().map(str::to_string));
        }
    }
    out.sort();
    out.dedup();
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::env::temp_dir().join(format!("ct_probe_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = Arc::new(Db::open(&dir.join("ct.db")).unwrap());
    let service = AdblockService::new(Arc::new(StatsService::new(db, 0)));
    let mut set = FilterSet::new(false);
    for e in std::fs::read_dir(&args[1]).unwrap() {
        let path = e.unwrap().path();
        let id = path.file_stem().unwrap().to_string_lossy().to_string();
        let mut opts = ParseOptions::default();
        if is_trusted_list(&id) {
            opts.permissions = TRUSTED;
        }
        set.add_filter_list(std::fs::read_to_string(&path).unwrap(), opts);
    }
    service.install(Engine::new_with_filter_set(set), EngineStatus::Loading);

    let url = &args[2];
    let html = std::fs::read_to_string(&args[3]).unwrap();
    let classes = names(&html, "class");
    let ids = names(&html, "id");
    let host = service.cosmetic(url);
    let generic = service.hidden(url, &classes, &ids);
    let css = format!("{}\n{}", host.css, generic);
    println!(
        "host css {} B, scriptlets {} B, generic css {} B",
        host.css.len(),
        host.script.len(),
        generic.len()
    );
    let adlike = |n: &str| {
        let l = n.to_lowercase();
        [
            "ad",
            "ads",
            "iklan",
            "banner",
            "sponsor",
            "gpt",
            "interstitial",
            "sticky",
            "promo",
        ]
        .iter()
        .any(|k| l.contains(k))
    };
    for (sigil, list) in [(".", &classes), ("#", &ids)] {
        for n in list.iter().filter(|n| adlike(n)) {
            let sel = format!("{sigil}{n}");
            let covered = css.split([',', '{', '\n']).any(|s| {
                s.trim() == sel
                    || s.trim().ends_with(&sel)
                    || s.contains(&format!("{sel}["))
                    || s.contains(&format!("{sel}:"))
                    || s.contains(&format!("{sel} "))
            });
            println!("{} {sel}", if covered { "hidden " } else { "VISIBLE" });
        }
    }
}
