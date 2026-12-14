//! Tabs kept in memory (P4 Task 6, docs/09 §2.3; Android `TabStore.liveLimit`): past the limit,
//! the least recently used background tab loses its webview and loads again when picked.

/// How many tabs keep a webview: the setting when it is above 0, else from the device's memory
/// (≤ 3 GB: 3, ≤ 6 GB: 5, more: 8).
pub fn limit(setting: u32, ram_mb: u32) -> usize {
    if setting > 0 {
        return setting as usize;
    }
    match ram_mb {
        0..=3072 => 3,
        3073..=6144 => 5,
        _ => 8,
    }
}

/// A tab with a webview: when it was last shown, and whether it must keep its webview (the
/// active tab of a window, incognito, playing sound, a sheet, a page that guards its form).
#[derive(Clone, Copy, Debug)]
pub struct Live {
    pub id: u32,
    pub used_ms: i64,
    pub kept: bool,
}

/// The tabs whose webviews go so that `limit` stay: the oldest first, never a kept one.
pub fn to_drop(live: &[Live], limit: usize) -> Vec<u32> {
    let over = live.len().saturating_sub(limit);
    let mut free: Vec<&Live> = live.iter().filter(|l| !l.kept).collect();
    free.sort_by_key(|l| l.used_ms);
    free.into_iter().take(over).map(|l| l.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(id: u32, used_ms: i64, kept: bool) -> Live {
        Live { id, used_ms, kept }
    }

    #[test]
    fn automatic_follows_memory() {
        assert_eq!(
            (
                limit(0, 3072),
                limit(0, 6144),
                limit(0, 16384),
                limit(4, 16384)
            ),
            (3, 5, 8, 4)
        );
    }

    #[test]
    fn oldest_unkept_go_first() {
        let l = [
            live(1, 10, false),
            live(2, 5, false),
            live(3, 1, true),
            live(4, 20, false),
        ];
        assert_eq!(to_drop(&l, 2), vec![2, 1]);
    }

    #[test]
    fn protected_tabs_stay_over_the_limit() {
        let l = [
            live(1, 1, true),
            live(2, 2, true),
            live(3, 3, true),
            live(4, 4, true),
            live(5, 5, true),
        ];
        assert!(to_drop(&l, 2).is_empty());
    }

    #[test]
    fn under_the_limit_nothing_goes() {
        assert!(to_drop(&[live(1, 1, false)], 3).is_empty());
    }
}
