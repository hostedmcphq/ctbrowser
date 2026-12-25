//! Windows and Linux have no menu bar (as Chrome there): the menu's keys (`menu::keys_on`) and
//! Chrome's other keys there are caught before the page or the chrome sees them, and run the
//! menu item (`menu::run`). macOS keeps its menu bar, whose items carry the keys themselves.
#![cfg_attr(target_os = "macos", allow(dead_code))]

use tauri::{AppHandle, Manager};

/// A key as pressed: its name (`T`, `1`, `=`, `-`, `,`, `Left`, `Right`, `Tab`, `PageUp`,
/// `PageDown`, `Home`, `F1` to `F12`, `NumAdd`, `NumSubtract`, `Num0`) and the modifiers held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press<'a> {
    pub key: &'a str,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// What a press does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The menu item with this id.
    Item(&'static str),
    /// F11: the window into full screen, or out of it.
    FullScreen,
}

/// Chrome's keys on Windows and Linux besides the menu's own.
const MORE: &[(&str, &str)] = &[
    ("F5", "reload"),
    ("Ctrl+F5", "reload"),
    ("Shift+F5", "reload"),
    ("F6", "focus-omnibox"),
    ("Alt+D", "focus-omnibox"),
    ("Ctrl+F4", "close-tab"),
    ("Alt+F4", "close-window"),
    ("Ctrl+PageDown", "next-tab"),
    ("Ctrl+PageUp", "prev-tab"),
    ("Alt+Home", "home"),
    ("F3", "find-next"),
    ("Shift+F3", "find-previous"),
    ("Ctrl+Shift+=", "zoom-in"),
    ("Ctrl+NumAdd", "zoom-in"),
    ("Ctrl+NumSubtract", "zoom-out"),
    ("Ctrl+Num0", "zoom-reset"),
];

/// Whether `keys` (as the menu writes them: `CmdOrCtrl+Shift+T`) is `press`.
fn matches(keys: &str, press: &Press) -> bool {
    let mut parts: Vec<&str> = keys.split('+').collect();
    let Some(key) = parts.pop() else {
        return false;
    };
    let (mut ctrl, mut shift, mut alt) = (false, false, false);
    for m in parts {
        match m {
            "CmdOrCtrl" | "CommandOrControl" | "Ctrl" | "Control" => ctrl = true,
            "Shift" => shift = true,
            "Alt" | "Option" => alt = true,
            _ => return false,
        }
    }
    key.eq_ignore_ascii_case(press.key)
        && (ctrl, shift, alt) == (press.ctrl, press.shift, press.alt)
}

/// What `press` does on Windows and Linux; None leaves the key to the page or the chrome.
pub fn hit(press: Press) -> Option<Hit> {
    if press
        == (Press {
            key: "F11",
            ctrl: false,
            shift: false,
            alt: false,
        })
    {
        return Some(Hit::FullScreen);
    }
    crate::menu::IDS
        .iter()
        .filter_map(|&id| Some((crate::menu::keys_on(id, false)?, id)))
        .chain(MORE.iter().copied())
        .find(|(keys, _)| matches(keys, &press))
        .map(|(_, id)| Hit::Item(id))
}

/// Runs `hit` in the window items act on (the one with the keyboard).
fn run(app: &AppHandle, hit: Hit) {
    match hit {
        Hit::Item(id) => crate::menu::run(app, id),
        Hit::FullScreen => {
            let tabs = app.state::<crate::tabs::Tabs>();
            if let Some(w) = tabs
                .focused()
                .and_then(|n| app.get_window(&crate::window::label(n)))
            {
                let on = w.is_fullscreen().unwrap_or(false);
                let _ = w.set_fullscreen(!on);
            }
        }
    }
}

/// Runs `hit` once the OS's key event is over: from that event the main thread would run it at
/// once, inside the webview's own callback, and Close tab closes that very webview.
fn later(app: &AppHandle, hit: Hit) {
    let app = app.clone();
    std::thread::spawn(move || {
        let inner = app.clone();
        let _ = app.run_on_main_thread(move || run(&inner, hit));
    });
}

/// The key's name for a Windows virtual-key code.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn vk_name(vk: u32) -> Option<String> {
    Some(match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk)?.to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        0x09 => "Tab".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x27 => "Right".into(),
        0x60 => "Num0".into(),
        0x6B => "NumAdd".into(),
        0x6D => "NumSubtract".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        _ => return None,
    })
}

/// The key's name for a GDK key name (`t`, `Page_Up`, `equal`, `KP_Add`, `F5`).
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn gdk_name(name: &str) -> Option<String> {
    Some(match name {
        "Left" | "Right" | "Tab" | "Home" => name.into(),
        "ISO_Left_Tab" => "Tab".into(),
        "Page_Up" => "PageUp".into(),
        "Page_Down" => "PageDown".into(),
        "equal" | "plus" => "=".into(),
        "minus" | "underscore" => "-".into(),
        "comma" => ",".into(),
        "KP_Add" => "NumAdd".into(),
        "KP_Subtract" => "NumSubtract".into(),
        "KP_0" | "KP_Insert" => "Num0".into(),
        n if n.len() == 1 && n.chars().all(|c| c.is_ascii_alphanumeric()) => n.to_ascii_uppercase(),
        n if n
            .strip_prefix('F')
            .and_then(|f| f.parse::<u8>().ok())
            .is_some_and(|f| (1..=12).contains(&f)) =>
        {
            n.into()
        }
        _ => return None,
    })
}

/// Windows: the keys of `webview` (a chrome, an overlay or a page), from WebView2 before the page
/// or WebView2's own keys (its find bar, its print) get them.
#[cfg(windows)]
pub fn watch(webview: &tauri::Webview) {
    use webview2_com::AcceleratorKeyPressedEventHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
        COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
    };
    let app = webview.app_handle().clone();
    let _ = webview.with_webview(move |platform| unsafe {
        let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            args.KeyEventKind(&mut kind)?;
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
            {
                return Ok(());
            }
            let mut vk = 0u32;
            args.VirtualKey(&mut vk)?;
            let Some(key) = vk_name(vk) else {
                return Ok(());
            };
            let held = |k: VIRTUAL_KEY| GetKeyState(i32::from(k.0)) < 0;
            let press = Press {
                key: &key,
                ctrl: held(VK_CONTROL),
                shift: held(VK_SHIFT),
                alt: held(VK_MENU),
            };
            if let Some(hit) = hit(press) {
                args.SetHandled(true)?;
                later(&app, hit);
            }
            Ok(())
        }));
        let mut token = 0i64;
        if let Err(e) = platform
            .controller()
            .add_AcceleratorKeyPressed(&handler, &mut token)
        {
            eprintln!("keys: {e}");
        }
    });
}

/// Linux: the keys of `window`, on its GTK window before the webview with the focus gets them.
#[cfg(target_os = "linux")]
pub fn watch_window(window: &tauri::Window) {
    use gtk::glib::Propagation;
    use gtk::prelude::*;
    let Ok(gtk_window) = window.gtk_window() else {
        return;
    };
    let app = window.app_handle().clone();
    gtk_window.connect_key_press_event(move |_, event| {
        let state = event.state();
        // A layout without Latin letters: the key in the first layout, as GTK's own keys do.
        let name = event
            .keyval()
            .name()
            .and_then(|n| gdk_name(&n))
            .or_else(|| {
                let keymap = gtk::gdk::Keymap::for_display(&gtk::gdk::Display::default()?)?;
                let (keyval, ..) = keymap.translate_keyboard_state(
                    u32::from(event.hardware_keycode()),
                    state,
                    0,
                )?;
                gdk_name(&gtk::gdk::keys::Key::from(keyval).name()?)
            });
        let Some(key) = name else {
            return Propagation::Proceed;
        };
        let press = Press {
            key: &key,
            ctrl: state.contains(gtk::gdk::ModifierType::CONTROL_MASK),
            shift: state.contains(gtk::gdk::ModifierType::SHIFT_MASK),
            alt: state.contains(gtk::gdk::ModifierType::MOD1_MASK),
        };
        match hit(press) {
            Some(hit) => {
                later(&app, hit);
                Propagation::Stop
            }
            None => Propagation::Proceed,
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: &str, ctrl: bool, shift: bool, alt: bool) -> Option<Hit> {
        hit(Press {
            key,
            ctrl,
            shift,
            alt,
        })
    }

    #[test]
    fn the_menus_keys_run_their_items() {
        assert_eq!(press("T", true, false, false), Some(Hit::Item("new-tab")));
        assert_eq!(press("T", true, true, false), Some(Hit::Item("reopen-tab")));
        assert_eq!(press("W", true, false, false), Some(Hit::Item("close-tab")));
        assert_eq!(press("Left", false, false, true), Some(Hit::Item("back")));
        assert_eq!(press("Tab", true, true, false), Some(Hit::Item("prev-tab")));
        assert_eq!(press("1", true, false, false), Some(Hit::Item("tab-1")));
        assert_eq!(press("9", true, false, false), Some(Hit::Item("tab-last")));
        assert_eq!(press("=", true, false, false), Some(Hit::Item("zoom-in")));
        assert_eq!(press("-", true, false, false), Some(Hit::Item("zoom-out")));
        assert_eq!(press("H", true, false, false), Some(Hit::Item("history")));
        assert_eq!(press("J", true, false, false), Some(Hit::Item("downloads")));
    }

    #[test]
    fn chromes_other_keys_work_too() {
        assert_eq!(press("F5", false, false, false), Some(Hit::Item("reload")));
        assert_eq!(
            press("D", false, false, true),
            Some(Hit::Item("focus-omnibox"))
        );
        assert_eq!(
            press("F4", false, false, true),
            Some(Hit::Item("close-window"))
        );
        assert_eq!(press("=", true, true, false), Some(Hit::Item("zoom-in")));
        assert_eq!(
            press("PageDown", true, false, false),
            Some(Hit::Item("next-tab"))
        );
        assert_eq!(press("F11", false, false, false), Some(Hit::FullScreen));
    }

    #[test]
    fn other_keys_stay_with_the_page() {
        // Copy, paste, select all, Escape and plain letters are the page's.
        for (key, ctrl) in [
            ("C", true),
            ("V", true),
            ("A", true),
            ("T", false),
            ("Escape", false),
        ] {
            assert_eq!(press(key, ctrl, false, false), None, "{key}");
        }
        // A modifier more than the menu's is another key.
        assert_eq!(press("T", true, false, true), None);
    }

    #[test]
    fn os_key_names_read_as_the_menus() {
        assert_eq!(vk_name(0x54).as_deref(), Some("T"));
        assert_eq!(vk_name(0x31).as_deref(), Some("1"));
        assert_eq!(vk_name(0x74).as_deref(), Some("F5"));
        assert_eq!(vk_name(0xBB).as_deref(), Some("="));
        assert_eq!(vk_name(0x22).as_deref(), Some("PageDown"));
        assert_eq!(vk_name(0x10), None);
        assert_eq!(gdk_name("t").as_deref(), Some("T"));
        assert_eq!(gdk_name("ISO_Left_Tab").as_deref(), Some("Tab"));
        assert_eq!(gdk_name("plus").as_deref(), Some("="));
        assert_eq!(gdk_name("Page_Up").as_deref(), Some("PageUp"));
        assert_eq!(gdk_name("F11").as_deref(), Some("F11"));
        assert_eq!(gdk_name("Cyrillic_ie"), None);
    }
}
