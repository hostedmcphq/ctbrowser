//! Ask before downloading (docs/superpowers/plans/2026-12-09-desktop-screens.md, Task 8): the OS's
//! own save panel, with the file's name and the downloads folder, so the person can rename it, pick
//! another folder or cancel. Modal, on the main thread: the engine asks for the destination there
//! and waits for the answer (wry's download handler is synchronous).
use std::path::{Path, PathBuf};

/// Where to save `name`, starting in `folder`; None when the person cancels.
pub fn ask(folder: &Path, name: &str) -> Option<PathBuf> {
    // e2e: the panel cannot be clicked in a hidden window; the check answers for it.
    #[cfg(feature = "e2e")]
    if let Ok(answer) = std::env::var("CT_DESKTOP_SAVE_AS") {
        return (answer != "cancel").then(|| folder.join(answer));
    }
    os::ask(folder, name)
}

#[cfg(target_os = "macos")]
mod os {
    use std::path::{Path, PathBuf};

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseOK, NSSavePanel};
    use objc2_foundation::{NSString, NSURL};

    pub fn ask(folder: &Path, name: &str) -> Option<PathBuf> {
        let mtm = MainThreadMarker::new()?;
        let panel = NSSavePanel::savePanel(mtm);
        let dir = NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()));
        panel.setDirectoryURL(Some(&dir));
        panel.setNameFieldStringValue(&NSString::from_str(name));
        if panel.runModal() != NSModalResponseOK {
            return None;
        }
        panel
            .URL()
            .and_then(|u| u.path())
            .map(|p| PathBuf::from(p.to_string()))
    }
}

#[cfg(target_os = "linux")]
mod os {
    use std::path::{Path, PathBuf};

    use gtk::prelude::*;

    pub fn ask(folder: &Path, name: &str) -> Option<PathBuf> {
        let dialog = gtk::FileChooserNative::new(
            None,
            None::<&gtk::Window>,
            gtk::FileChooserAction::Save,
            None,
            None,
        );
        dialog.set_do_overwrite_confirmation(true);
        let _ = dialog.set_current_folder(folder);
        dialog.set_current_name(name);
        let answer = (dialog.run() == gtk::ResponseType::Accept)
            .then(|| dialog.filename())
            .flatten();
        dialog.destroy();
        answer
    }
}

#[cfg(windows)]
mod os {
    use std::path::{Path, PathBuf};

    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree,
    };
    use windows::Win32::UI::Shell::{
        FileSaveDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    use windows::core::HSTRING;

    pub fn ask(folder: &Path, name: &str) -> Option<PathBuf> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dialog: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            if let Ok(dir) =
                SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(folder), None)
            {
                let _ = dialog.SetFolder(&dir);
            }
            let _ = dialog.SetFileName(&HSTRING::from(name));
            dialog.Show(None).ok()?;
            let item = dialog.GetResult().ok()?;
            let path = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let out = path.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(path.0 as _));
            out
        }
    }
}
