//! Whether the network costs money (Images "Only on Wi-Fi",
//! docs/decisions/2026-12-07-setelan-via.md §5.5; iOS `NetworkCost`): a metered or constrained
//! connection, as the system marks it. Read at each navigation.

/// e2e: 0 the system's answer, 1 not expensive, 2 expensive.
#[cfg(feature = "e2e")]
static FORCED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// e2e: `Some` stands in for the system's answer, `None` gives it back.
#[cfg(feature = "e2e")]
pub fn set(expensive: Option<bool>) {
    let value = match expensive {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    };
    FORCED.store(value, std::sync::atomic::Ordering::Relaxed);
}

pub fn expensive() -> bool {
    #[cfg(feature = "e2e")]
    match FORCED.load(std::sync::atomic::Ordering::Relaxed) {
        1 => return false,
        2 => return true,
        _ => {}
    }
    os::expensive()
}

/// Starts watching the network where the system tells of changes (macOS, which keeps the answer;
/// Windows, where the open tabs take or drop the data saver's script); Linux is asked each time.
pub fn start() {
    os::start();
}

#[cfg(target_os = "macos")]
mod os {
    use std::ffi::c_void;
    use std::sync::Once;
    use std::sync::atomic::{AtomicBool, Ordering};

    use block2::{DynBlock, RcBlock};

    static EXPENSIVE: AtomicBool = AtomicBool::new(false);

    // Network.framework's path monitor: a C interface, so no binding crate.
    #[link(name = "Network", kind = "framework")]
    unsafe extern "C" {
        fn nw_path_monitor_create() -> *mut c_void;
        fn nw_path_monitor_set_queue(monitor: *mut c_void, queue: *mut c_void);
        fn nw_path_monitor_set_update_handler(
            monitor: *mut c_void,
            handler: &DynBlock<dyn Fn(*mut c_void)>,
        );
        fn nw_path_monitor_start(monitor: *mut c_void);
        fn nw_path_is_expensive(path: *mut c_void) -> bool;
        fn nw_path_is_constrained(path: *mut c_void) -> bool;
    }

    unsafe extern "C" {
        fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut c_void;
    }

    pub fn start() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| unsafe {
            let monitor = nw_path_monitor_create();
            if monitor.is_null() {
                return;
            }
            let changed = RcBlock::new(|path: *mut c_void| {
                let costly =
                    !path.is_null() && (nw_path_is_expensive(path) || nw_path_is_constrained(path));
                EXPENSIVE.store(costly, Ordering::Relaxed);
            });
            nw_path_monitor_set_queue(monitor, dispatch_get_global_queue(0, 0));
            nw_path_monitor_set_update_handler(monitor, &changed);
            // The monitor lives as long as the app.
            nw_path_monitor_start(monitor);
        });
    }

    pub fn expensive() -> bool {
        EXPENSIVE.load(Ordering::Relaxed)
    }
}

#[cfg(target_os = "linux")]
mod os {
    use gtk::gio::NetworkMonitor;
    use gtk::gio::prelude::NetworkMonitorExt;

    pub fn start() {}

    pub fn expensive() -> bool {
        NetworkMonitor::default().is_network_metered()
    }
}

#[cfg(windows)]
mod os {
    use windows::Networking::Connectivity::{
        NetworkCostType, NetworkInformation, NetworkStatusChangedEventHandler,
    };

    pub fn start() {
        let changed = NetworkStatusChangedEventHandler::new(|_| {
            crate::tabs::network_changed();
            Ok(())
        });
        // The watch lives as long as the app.
        if let Err(e) = NetworkInformation::NetworkStatusChanged(&changed) {
            eprintln!("network: {e}");
        }
    }

    pub fn expensive() -> bool {
        let Ok(cost) = NetworkInformation::GetInternetConnectionProfile()
            .and_then(|profile| profile.GetConnectionCost())
        else {
            return false;
        };
        let metered = cost
            .NetworkCostType()
            .is_ok_and(|kind| kind == NetworkCostType::Fixed || kind == NetworkCostType::Variable);
        metered || cost.Roaming().unwrap_or(false)
    }
}
