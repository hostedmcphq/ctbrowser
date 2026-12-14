use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `yyyymmdd` of `ms` shifted by the device's UTC offset (CoreConfig.utc_offset_minutes).
pub fn day_key(ms: i64, utc_offset_minutes: i32) -> u32 {
    let days = (ms + utc_offset_minutes as i64 * 60_000).div_euclid(86_400_000);
    // Civil-from-days (Howard Hinnant), proleptic Gregorian.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y * 10_000 + m * 100 + d) as u32
}

#[cfg(test)]
mod tests {
    #[test]
    fn day_key_handles_offset_and_leap_day() {
        assert_eq!(super::day_key(0, 0), 19700101);
        assert_eq!(super::day_key(951_782_400_000, 0), 20000229);
        // 2026-11-03 23:30 UTC is already 2026-11-04 in Jakarta (UTC+7).
        assert_eq!(super::day_key(1_793_748_600_000, 0), 20261103);
        assert_eq!(super::day_key(1_793_748_600_000, 420), 20261104);
    }
}
