//! Device memory, per OS, without a dependency (kept apart from core.rs so wincheck can check it).

/// Device memory: max live tabs and the default filter preset (docs/09 §3.2).
pub fn total_ram_mb() -> u32 {
    // In process: the Mac App Store build runs in the App Sandbox.
    #[cfg(target_os = "macos")]
    let bytes = Some(objc2_foundation::NSProcessInfo::processInfo().physicalMemory());
    #[cfg(target_os = "linux")]
    let bytes = std::fs::read_to_string("/proc/meminfo").ok().and_then(|m| {
        m.lines()
            .find_map(|l| l.strip_prefix("MemTotal:"))
            .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
            .map(|kb| kb * 1024)
    });
    #[cfg(windows)]
    let bytes = unsafe {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        GlobalMemoryStatusEx(&mut status)
            .ok()
            .map(|_| status.ullTotalPhys)
    };
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    let bytes: Option<u64> = None;
    bytes.map_or(4096, |b| (b / 1_048_576).min(u32::MAX as u64) as u32)
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(target_os = "macos")]
    fn physical_memory_is_read_in_process() {
        // The App Sandbox build cannot rely on starting a system tool (Mac App Store spec).
        assert!(super::total_ram_mb() > 1024);
        assert!(!include_str!("ram.rs").contains(concat!("/usr/sbin/", "sysctl")));
    }
}
