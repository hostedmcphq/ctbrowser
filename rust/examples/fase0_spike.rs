//! Fase 0 spike (docs/08 §4 minggu 1, gate G0): measures what the engine costs on a device.
//!
//!   fase0_spike build <lists_dir> <engine.dat>        parse lists, build, serialize
//!   fase0_spike check <engine.dat> <corpus.tsv>...     deserialize, time every request, cosmetic
//!
//! `check` runs in a fresh process so its RSS reflects a deserialized engine, as at app startup.

use std::env;
use std::fs;
use std::time::{Duration, Instant};

use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;

fn main() {
    // The engine is used here without AdblockService, which installs this (docs/09 §8.4).
    ct_core::infra::adblock::domains::install();
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("build") => build(&args[2], &args[3]),
        Some("check") => check(&args[2], &args[3..]),
        _ => eprintln!("usage: fase0_spike build <lists_dir> <engine.dat> | check <engine.dat> <corpus.tsv>..."),
    }
}

fn build(lists_dir: &str, out: &str) {
    let rss0 = rss_kb();
    let mut paths: Vec<_> = fs::read_dir(lists_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();

    let t = Instant::now();
    let mut set = FilterSet::new(false);
    let mut lines = 0;
    for p in &paths {
        let text = fs::read_to_string(p).unwrap();
        lines += text.lines().count();
        set.add_filter_list(text, ParseOptions::default());
    }
    let parse = t.elapsed();

    let t = Instant::now();
    let engine = Engine::new_with_filter_set(set);
    let compile = t.elapsed();

    let t = Instant::now();
    let bytes = engine.serialize();
    let ser = t.elapsed();
    fs::write(out, &bytes).unwrap();

    println!("lists            {}", paths.len());
    println!("lines            {lines}");
    println!("parse            {}", ms(parse));
    println!("compile          {}", ms(compile));
    println!("serialize        {}", ms(ser));
    println!(
        "engine.dat       {:.2} MB",
        bytes.len() as f64 / 1_048_576.0
    );
    println!(
        "rss build delta  {:.1} MB",
        (rss_kb() - rss0) as f64 / 1024.0
    );
}

fn check(dat: &str, corpora: &[String]) {
    let rss0 = rss_kb();
    let bytes = fs::read(dat).unwrap();
    let t = Instant::now();
    let mut engine = Engine::default();
    engine.deserialize(&bytes).unwrap();
    let de = t.elapsed();
    drop(bytes);
    let rss_engine = rss_kb() - rss0;
    println!("deserialize      {}", ms(de));
    println!("rss engine       {:.1} MB", rss_engine as f64 / 1024.0);

    let mut sources = Vec::new();
    for path in corpora {
        let reqs: Vec<(String, String)> = fs::read_to_string(path)
            .unwrap()
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(u, s)| (u.to_string(), s.to_string()))
            .collect();

        // Warm-up pass: first regex compilations are counted separately below.
        let t = Instant::now();
        for (u, s) in &reqs {
            one(&engine, u, s);
        }
        let cold = t.elapsed();

        let mut times = Vec::with_capacity(reqs.len());
        let mut blocked = 0;
        for (u, s) in &reqs {
            let t = Instant::now();
            if one(&engine, u, s) {
                blocked += 1;
            }
            times.push(t.elapsed());
        }
        // Same requests, URL parsing only: separates Request::new from matching.
        let mut parse_times = Vec::with_capacity(reqs.len());
        for (u, s) in &reqs {
            let t = Instant::now();
            let _ = std::hint::black_box(Request::new(u, s, guess_type(u), "GET"));
            parse_times.push(t.elapsed());
        }
        parse_times.sort();
        let pp = |q: f64| {
            us(parse_times[((parse_times.len() as f64 * q) as usize).min(parse_times.len() - 1)])
        };
        println!("  Request::new only  p50 {}  p99 {}", pp(0.50), pp(0.99));

        times.sort();
        let p = |q: f64| us(times[((times.len() as f64 * q) as usize).min(times.len() - 1)]);
        println!(
            "{path}\n  requests {}  blocked {blocked} ({:.1}%)  cold total {}\n  p50 {}  p90 {}  p99 {}  max {}",
            reqs.len(),
            blocked as f64 * 100.0 / reqs.len() as f64,
            ms(cold),
            p(0.50),
            p(0.90),
            p(0.99),
            us(*times.last().unwrap()),
        );
        sources.extend(reqs.into_iter().map(|(_, s)| s));
    }

    sources.sort();
    sources.dedup();
    for s in &sources {
        let t = Instant::now();
        let res = engine.url_cosmetic_resources(s);
        println!(
            "cosmetic {s:<34} {:>4} selectors  generichide={}  {}",
            res.hide_selectors.len(),
            res.generichide,
            us(t.elapsed())
        );
    }
}

fn one(engine: &Engine, url: &str, source: &str) -> bool {
    match Request::new(url, source, guess_type(url), "GET") {
        Ok(r) => engine.check_network_request(&r).should_block(),
        Err(_) => false,
    }
}

/// Extension part of docs/09 §3.3 only; the full guess (Accept header) lands in Fase 1.
fn guess_type(url: &str) -> &'static str {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    let ext = path
        .rsplit('/')
        .next()
        .and_then(|f| f.rsplit_once('.'))
        .map(|(_, e)| e)
        .unwrap_or("");
    match ext {
        "js" | "mjs" => "script",
        "css" => "stylesheet",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "avif" => "image",
        "woff" | "woff2" | "ttf" | "otf" => "font",
        "mp4" | "webm" | "m3u8" | "mp3" | "ts" => "media",
        _ => "other",
    }
}

fn rss_kb() -> i64 {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let statm = fs::read_to_string("/proc/self/statm").unwrap();
        let pages: i64 = statm.split_whitespace().nth(1).unwrap().parse().unwrap();
        pages * 4
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        let out = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().parse().unwrap()
    }
}

fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1e3)
}

fn us(d: Duration) -> String {
    format!("{:.1} µs", d.as_secs_f64() * 1e6)
}
