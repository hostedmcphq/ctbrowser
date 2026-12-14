//! Writing the system clipboard (P2): text for the page menu's Copy rows and Linux's Share, an
//! image for Copy image. Main thread. In the e2e build nothing reaches the owner's clipboard: the
//! text, or the image's type, is recorded instead.

/// Puts `text` on the clipboard.
pub fn set_text(text: &str) {
    #[cfg(feature = "e2e")]
    crate::e2e::record("clipboard", text);
    #[cfg(not(feature = "e2e"))]
    os_set_text(text);
}

/// Puts an image (`fetch::image`'s bytes and type) on the clipboard.
pub fn set_image(bytes: &[u8], mime: &str) -> Result<(), String> {
    #[cfg(feature = "e2e")]
    {
        let _ = bytes;
        crate::e2e::record("clipboard-image", mime);
        Ok(())
    }
    #[cfg(not(feature = "e2e"))]
    os_set_image(bytes, mime)
}

#[cfg(all(target_os = "macos", not(feature = "e2e")))]
fn os_set_image(bytes: &[u8], mime: &str) -> Result<(), String> {
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::{NSData, NSString};
    let uti = match mime {
        "image/png" => "public.png",
        "image/jpeg" => "public.jpeg",
        "image/gif" => "com.compuserve.gif",
        "image/webp" => "org.webmproject.webp",
        _ => return Err(format!("{mime}: not an image type")),
    };
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    let data = NSData::with_bytes(bytes);
    if board.setData_forType(Some(&data), &NSString::from_str(uti)) {
        Ok(())
    } else {
        Err("the clipboard took no image".into())
    }
}

#[cfg(all(target_os = "linux", not(feature = "e2e")))]
fn os_set_image(bytes: &[u8], _mime: &str) -> Result<(), String> {
    use gtk::gdk_pixbuf::prelude::*;
    let loader = gtk::gdk_pixbuf::PixbufLoader::new();
    loader.write(bytes).map_err(|e| e.to_string())?;
    loader.close().map_err(|e| e.to_string())?;
    let image = loader.pixbuf().ok_or("not an image")?;
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_image(&image);
    Ok(())
}

/// Windows: the registered formats browsers use for the raw bytes (`PNG`, `JFIF`, `GIF`).
#[cfg(all(windows, not(feature = "e2e")))]
fn os_set_image(bytes: &[u8], mime: &str) -> Result<(), String> {
    use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
    use windows::core::w;
    let name = match mime {
        "image/png" => w!("PNG"),
        "image/jpeg" => w!("JFIF"),
        "image/gif" => w!("GIF"),
        _ => return Err(format!("{mime}: no Windows clipboard format")),
    };
    let format = unsafe { RegisterClipboardFormatW(name) };
    if format == 0 {
        return Err("RegisterClipboardFormatW failed".into());
    }
    put(format, bytes)
}

#[cfg(all(target_os = "macos", not(feature = "e2e")))]
fn os_set_text(text: &str) {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    use objc2_foundation::NSString;
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    unsafe { board.setString_forType(&NSString::from_str(text), NSPasteboardTypeString) };
}

#[cfg(all(target_os = "linux", not(feature = "e2e")))]
fn os_set_text(text: &str) {
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(text);
}

#[cfg(all(windows, not(feature = "e2e")))]
fn os_set_text(text: &str) {
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u8> = text
        .encode_utf16()
        .chain(Some(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    let _ = put(CF_UNICODETEXT, &wide);
}

/// Replaces the clipboard with `bytes` in `format`.
#[cfg(all(windows, not(feature = "e2e")))]
fn put(format: u32, bytes: &[u8]) -> Result<(), String> {
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    unsafe {
        OpenClipboard(None).map_err(|e| e.to_string())?;
        let _ = EmptyClipboard();
        let result = (|| {
            let global = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|e| e.to_string())?;
            let p = GlobalLock(global) as *mut u8;
            if p.is_null() {
                let _ = GlobalFree(Some(global));
                return Err("GlobalLock failed".to_string());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            let _ = GlobalUnlock(global);
            // The clipboard owns the memory once SetClipboardData succeeds.
            if let Err(e) = SetClipboardData(format, Some(HANDLE(global.0))) {
                let _ = GlobalFree(Some(global));
                return Err(e.to_string());
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        result
    }
}
