//! macOS privacy permissions HAMZA can check without asking (no prompt is ever shown here) and
//! the System Settings panes where the owner changes them.

use std::path::Path;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Granted,
    NotGranted,
    /// macOS gives no way to check without asking, or the check was inconclusive.
    Unknown,
}

/// System Settings → Privacy & Security panes HAMZA may open (fixed URLs only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Microphone,
    ScreenRecording,
    FullDiskAccess,
    FilesAndFolders,
    Accessibility,
}

pub fn pane_url(pane: Pane) -> &'static str {
    if cfg!(windows) {
        return match pane {
            Pane::Microphone => "ms-settings:privacy-microphone",
            Pane::ScreenRecording | Pane::Accessibility => "ms-settings:privacy",
            Pane::FullDiskAccess | Pane::FilesAndFolders => {
                "ms-settings:privacy-broadfilesystemaccess"
            }
        };
    }
    match pane {
        Pane::Microphone => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        }
        Pane::ScreenRecording => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
        }
        Pane::FullDiskAccess => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
        }
        Pane::FilesAndFolders => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders"
        }
        Pane::Accessibility => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
    }
}

/// Screen recording (needed later for screen understanding). Never prompts.
#[cfg(target_os = "macos")]
pub fn screen_recording() -> Access {
    if objc2_core_graphics::CGPreflightScreenCaptureAccess() {
        Access::Granted
    } else {
        Access::NotGranted
    }
}

#[cfg(not(target_os = "macos"))]
pub fn screen_recording() -> Access {
    Access::Unknown
}

/// Full Disk Access: these folders can be listed only with it. Only the listing is attempted
/// (nothing inside is read) and macOS does not prompt for this. The first folder that exists
/// decides.
pub fn full_disk_access(home: &Path) -> Access {
    [
        "Library/Safari",
        "Library/Mail",
        "Library/Messages",
        "Library/Application Support/com.apple.TCC",
    ]
    .iter()
    .map(|rel| probe(&home.join(rel)))
    .find(|a| *a != Access::Unknown)
    .unwrap_or(Access::Unknown)
}

fn probe(dir: &Path) -> Access {
    match std::fs::read_dir(dir) {
        Ok(_) => Access::Granted,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Access::NotGranted,
        Err(_) => Access::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_maps_open_results() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(probe(dir.path()), Access::Granted);
        assert_eq!(probe(&dir.path().join("missing")), Access::Unknown);
        assert!(pane_url(Pane::Microphone).starts_with(if cfg!(windows) {
            "ms-settings:"
        } else {
            "x-apple.systempreferences:"
        }));
        // A home with none of the folders is inconclusive, never "granted".
        assert_eq!(full_disk_access(dir.path()), Access::Unknown);
        std::fs::create_dir_all(dir.path().join("Library/Mail")).unwrap();
        assert_eq!(full_disk_access(dir.path()), Access::Granted);
    }

    /// Manual: `cargo test -p hamza-system permissions_on_this_mac -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads this Mac's privacy state"]
    fn permissions_on_this_mac() {
        let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
        println!("screen recording: {:?}", screen_recording());
        println!("full disk access: {:?}", full_disk_access(&home));
    }
}
