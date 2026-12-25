//! The system's open panel: the owner picks one file or folder. Must run on the main thread
//! (on macOS a `MainThreadMarker` proves it); it blocks until the owner chooses or cancels.

use std::path::PathBuf;

#[cfg(target_os = "macos")]
pub use mac::{pick_file, pick_folder};

#[cfg(not(target_os = "macos"))]
pub fn pick_file(message: &str) -> Result<Option<PathBuf>, &'static str> {
    pick(message, false)
}

#[cfg(not(target_os = "macos"))]
pub fn pick_folder(message: &str) -> Result<Option<PathBuf>, &'static str> {
    pick(message, true)
}

#[cfg(windows)]
fn pick(message: &str, folder: bool) -> Result<Option<PathBuf>, &'static str> {
    let dialog = rfd::FileDialog::new().set_title(message);
    Ok(if folder {
        dialog.pick_folder()
    } else {
        dialog.pick_file()
    })
}

#[cfg(not(any(target_os = "macos", windows)))]
fn pick(_: &str, _: bool) -> Result<Option<PathBuf>, &'static str> {
    Err("no open panel on this system")
}

#[cfg(target_os = "macos")]
mod mac {
    use super::PathBuf;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::NSString;

    /// Show the panel with `message` above the file list. `Ok(None)` when cancelled; an error when
    /// called off the main thread (AppKit panels live there only).
    pub fn pick_file(message: &str) -> Result<Option<PathBuf>, &'static str> {
        let mtm = MainThreadMarker::new().ok_or("the open panel must run on the main thread")?;
        Ok(show(mtm, message, false))
    }

    /// Like [`pick_file`], for one folder.
    pub fn pick_folder(message: &str) -> Result<Option<PathBuf>, &'static str> {
        let mtm = MainThreadMarker::new().ok_or("the open panel must run on the main thread")?;
        Ok(show(mtm, message, true))
    }

    fn show(mtm: MainThreadMarker, message: &str, folder: bool) -> Option<PathBuf> {
        let panel = NSOpenPanel::openPanel(mtm);
        panel.setCanChooseFiles(!folder);
        panel.setCanChooseDirectories(folder);
        panel.setAllowsMultipleSelection(false);
        panel.setResolvesAliases(true);
        panel.setMessage(Some(&NSString::from_str(message)));
        if panel.runModal() != NSModalResponseOK {
            return None;
        }
        panel
            .URLs()
            .to_vec()
            .into_iter()
            .next()
            .and_then(|u| u.path())
            .map(|p| PathBuf::from(p.to_string()))
    }
}
