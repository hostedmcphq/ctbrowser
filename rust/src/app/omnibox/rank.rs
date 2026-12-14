//! Frecency of docs/02 §4.

use crate::domain::ports::Candidate;

const DAY: i64 = 86_400_000;

pub fn score(c: &Candidate, now: i64, host_prefix_match: bool) -> f64 {
    let age = now - c.last_visit_at;
    let weight = match age {
        a if a <= 4 * DAY => 1.0,
        a if a <= 14 * DAY => 0.7,
        a if a <= 31 * DAY => 0.5,
        a if a <= 90 * DAY => 0.3,
        _ => 0.1,
    };
    let mut s = (c.visit_count + 4 * c.typed_count) as f64 * weight
        + if c.is_bookmark { 50.0 } else { 0.0 };
    if host_prefix_match {
        s *= 2.0;
    }
    s
}
