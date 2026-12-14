//! Service-level latency of `AdblockService::check` (docs/08 §4 minggu 3): the engine plus
//! type guess, allowlist and page exception cache, as the bridge calls it.
//!
//!   bench_check <lists_dir> <corpus.tsv>...

use std::sync::Arc;
use std::time::Instant;

use adblock::lists::{FilterSet, ParseOptions};
use adblock::Engine;
use ct_core::app::adblock::AdblockService;
use ct_core::app::stats::StatsService;
use ct_core::domain::model::{EngineStatus, RequestInfo, Verdict};
use ct_core::infra::sqlite::Db;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::env::temp_dir().join(format!("ct_bench_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = Arc::new(Db::open(&dir.join("ct.db")).unwrap());
    let service = AdblockService::new(Arc::new(StatsService::new(db, 0)));

    let mut set = FilterSet::new(false);
    for e in std::fs::read_dir(&args[1]).unwrap() {
        set.add_filter_list(
            std::fs::read_to_string(e.unwrap().path()).unwrap(),
            ParseOptions::default(),
        );
    }
    service.install(Engine::new_with_filter_set(set), EngineStatus::Loading);

    for path in &args[2..] {
        let reqs: Vec<RequestInfo> = std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(u, s)| RequestInfo {
                url: u.into(),
                source_url: s.into(),
                is_main_frame: false,
                accept: Some("*/*".into()),
                tab_id: 1,
            })
            .collect();
        for r in &reqs {
            service.check(r); // warm-up
        }
        let mut times: Vec<f64> = Vec::with_capacity(reqs.len());
        let mut blocked = 0;
        for r in &reqs {
            let t = Instant::now();
            if service.check(r) != Verdict::Allow {
                blocked += 1;
            }
            times.push(t.elapsed().as_secs_f64() * 1e6);
        }
        times.sort_by(f64::total_cmp);
        let p = |q: f64| times[((times.len() as f64 * q) as usize).min(times.len() - 1)];
        println!(
            "{path}: {} requests, {blocked} blocked, p50 {:.1} µs, p90 {:.1} µs, p99 {:.1} µs",
            reqs.len(),
            p(0.5),
            p(0.9),
            p(0.99)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
