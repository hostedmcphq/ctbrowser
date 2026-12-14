//! The Dock icon's menu (macOS, P4 Task 13; docs/superpowers/specs/2026-12-14-desktop-p4-design.md):
//! New tab and New incognito tab, run as the app menu runs them (menu::run): in the front window,
//! or in a new window when none is open. tao's application delegate gets `applicationDockMenu:` at
//! run time, and the items' target is an object of this file.
use std::cell::OnceCell;
use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::{NSObject, NSString};
use tauri::{AppHandle, Manager};

use crate::i18n::tr;

static APP: OnceLock<AppHandle> = OnceLock::new();

thread_local! {
    /// The items' target: a menu item holds its target weakly.
    static TARGET: OnceCell<Retained<CtDockTarget>> = const { OnceCell::new() };
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "CtDockTarget"]
    struct CtDockTarget;

    impl CtDockTarget {
        #[unsafe(method(newTab:))]
        fn new_tab(&self, _sender: Option<&AnyObject>) {
            run("new-tab");
        }

        #[unsafe(method(newIncognitoTab:))]
        fn new_incognito_tab(&self, _sender: Option<&AnyObject>) {
            run("new-incognito-tab");
        }
    }
);

impl CtDockTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

/// The app menu's item `id`; the window it acted in comes forward, as after the Dock's own items.
/// A hidden window (e2e) stays hidden.
fn run(id: &str) {
    let Some(app) = APP.get() else {
        return;
    };
    crate::menu::run(app, id);
    if let Some(w) = app.state::<crate::tabs::Tabs>().focused()
        && let Some(win) = app.get_window(&crate::window::label(w))
        && win.is_visible().unwrap_or(false)
    {
        let _ = win.set_focus();
    }
}

/// The menu, built at each ask so a new language shows.
fn build(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let target = TARGET.with(|t| t.get_or_init(|| CtDockTarget::new(mtm)).clone());
    let menu = NSMenu::new(mtm);
    for (title, action) in [
        (tr("new_tab"), sel!(newTab:)),
        (tr("new_incognito_tab"), sel!(newIncognitoTab:)),
    ] {
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str(&title),
                Some(action),
                &NSString::from_str(""),
            )
        };
        unsafe { item.setTarget(Some(&target)) };
        menu.addItem(&item);
    }
    menu
}

/// `- (NSMenu *)applicationDockMenu:(NSApplication *)sender`, added to the delegate's class.
unsafe extern "C-unwind" fn dock_menu(
    _this: &AnyObject,
    _cmd: Sel,
    _sender: Option<&AnyObject>,
) -> *mut NSMenu {
    match MainThreadMarker::new() {
        Some(mtm) => Retained::autorelease_return(build(mtm)),
        None => std::ptr::null_mut(),
    }
}

/// Gives tao's application delegate the Dock menu. Main thread, once the delegate is set (setup).
pub fn install(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let ns_app = NSApplication::sharedApplication(mtm);
    let Some(delegate) = ns_app.delegate() else {
        eprintln!("dock menu: no application delegate");
        return;
    };
    let object: &AnyObject = (*delegate).as_ref();
    let class: *const AnyClass = object.class();
    type DockMenu = unsafe extern "C-unwind" fn(&AnyObject, Sel, Option<&AnyObject>) -> *mut NSMenu;
    let imp = dock_menu as DockMenu;
    // SAFETY: the function has the method's signature, "@@:@": an object back from self, _cmd and
    // an object.
    let added = unsafe {
        objc2::ffi::class_addMethod(
            class.cast_mut(),
            sel!(applicationDockMenu:),
            std::mem::transmute::<DockMenu, Imp>(imp),
            c"@@:@".as_ptr(),
        )
    };
    if !added.as_bool() {
        eprintln!("dock menu: the delegate has applicationDockMenu: already");
    }
    // AppKit reads what a delegate answers when it is set: set it again so it sees the new method.
    ns_app.setDelegate(Some(&delegate));
}
