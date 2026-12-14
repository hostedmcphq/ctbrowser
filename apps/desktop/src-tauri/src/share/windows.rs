//! Windows's share UI for a window (`IDataTransferManagerInterop`). Each window keeps one
//! `DataRequested` handler, swapped for the page being shared.
use std::cell::RefCell;
use std::collections::HashMap;

use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::IDataTransferManagerInterop;
use windows_core::HSTRING;

thread_local! {
    /// Per window: its manager and the handler's token, removed before the next share. Main
    /// thread only: WinRT objects stay on the thread that made them.
    static HANDLERS: RefCell<HashMap<isize, (DataTransferManager, i64)>> = RefCell::new(HashMap::new());
}

/// What a window shares: a page's address, or text with its title.
pub enum Content {
    Link(String),
    Text { text: String, subject: String },
}

pub fn show(hwnd: isize, content: Content) -> Result<(), String> {
    let window = HWND(hwnd as *mut core::ffi::c_void);
    let interop = windows_core::factory::<DataTransferManager, IDataTransferManagerInterop>()
        .map_err(|e| e.to_string())?;
    let manager: DataTransferManager =
        unsafe { interop.GetForWindow(window) }.map_err(|e| e.to_string())?;
    if let Some((old, token)) = HANDLERS.with(|h| h.borrow_mut().remove(&hwnd)) {
        let _ = old.RemoveDataRequested(token);
    }
    let token = manager
        .DataRequested(&TypedEventHandler::new(
            move |_, args: windows_core::Ref<DataRequestedEventArgs>| {
                if let Some(args) = args.as_ref() {
                    let data = args.Request()?.Data()?;
                    match &content {
                        Content::Link(link) => {
                            data.Properties()?.SetTitle(&HSTRING::from(link.as_str()))?;
                            data.SetWebLink(&Uri::CreateUri(&HSTRING::from(link.as_str()))?)?;
                        }
                        Content::Text { text, subject } => {
                            data.Properties()?
                                .SetTitle(&HSTRING::from(subject.as_str()))?;
                            data.SetText(&HSTRING::from(text.as_str()))?;
                        }
                    }
                }
                Ok(())
            },
        ))
        .map_err(|e| e.to_string())?;
    HANDLERS.with(|h| h.borrow_mut().insert(hwnd, (manager, token)));
    unsafe { interop.ShowShareUIForWindow(window) }.map_err(|e| e.to_string())
}
