//! Hand something to the system's own opener: a web page, a folder, or a file shown in its
//! folder. No shell is involved, and only fixed kinds of addresses are accepted.

use std::path::Path;
use std::process::Command;

use crate::SystemError;

/// Addresses HAMZA opens: https pages and the system's settings pages.
const SCHEMES: &[&str] = if cfg!(windows) {
    &["https://", "ms-settings:"]
} else {
    &["https://", "x-apple.systempreferences:"]
};

/// An absolute path on a drive of this computer; false for a Windows network share, a device
/// path, or a rooted path without a drive (`\??\UNC\server` is a share to the kernel). Only looking at a share signs in to its
/// server with the owner's Windows account, so such paths are refused before any disk access.
pub fn on_this_computer(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    match path.components().next() {
        Some(Component::Prefix(p)) => {
            path.is_absolute() && matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        }
        _ => cfg!(not(windows)) && path.is_absolute(),
    }
}

fn run(mut command: Command) -> Result<(), SystemError> {
    let status = command
        .status()
        .map_err(|e| SystemError::Unavailable(e.to_string()))?;
    // Explorer answers 1 even when it opened the window.
    if status.success() || cfg!(windows) {
        Ok(())
    } else {
        Err(SystemError::Unavailable(
            "the system did not open it".into(),
        ))
    }
}

/// A program in the Windows folder (never looked up through PATH).
#[cfg(windows)]
pub(crate) fn windows_program(relative: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut command = Command::new(Path::new(&root).join(relative));
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// Starts a console program without flashing a console window.
#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Open an https page in the default browser, or a system settings page.
pub fn open_url(url: &str) -> Result<(), SystemError> {
    if !SCHEMES.iter().any(|s| url.starts_with(s)) || url.contains(char::is_control) {
        return Err(SystemError::Unavailable("not an address to open".into()));
    }
    open_address(url)
}

#[cfg(not(windows))]
pub(crate) fn open_address(url: &str) -> Result<(), SystemError> {
    let mut command = Command::new("/usr/bin/open");
    command.arg(url);
    run(command)
}

#[cfg(windows)]
pub(crate) fn open_address(url: &str) -> Result<(), SystemError> {
    let mut command = windows_program(r"System32\rundll32.exe");
    command.arg("url.dll,FileProtocolHandler").arg(url);
    run(command)
}

/// Open a folder (or a Start menu shortcut) with the file manager.
pub fn open_path(path: &Path) -> Result<(), SystemError> {
    if !path.is_absolute() || !on_this_computer(path) || !path.exists() {
        return Err(SystemError::Unavailable("not found".into()));
    }
    #[cfg(windows)]
    let mut command = windows_program("explorer.exe");
    #[cfg(not(windows))]
    let mut command = Command::new("/usr/bin/open");
    command.arg(path);
    run(command)
}

/// Show a file selected in its folder.
pub fn reveal(path: &Path) -> Result<(), SystemError> {
    if !path.is_absolute() || !on_this_computer(path) || !path.exists() {
        return Err(SystemError::Unavailable("not found".into()));
    }
    #[cfg(windows)]
    let command = {
        use std::os::windows::process::CommandExt;
        let mut command = windows_program("explorer.exe");
        // Explorer reads this argument itself; a Windows path cannot hold a quote.
        command.raw_arg(format!("/select,\"{}\"", path.display()));
        command
    };
    #[cfg(not(windows))]
    let command = {
        let mut command = Command::new("/usr/bin/open");
        command.arg("-R").arg(path);
        command
    };
    run(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_addresses_and_existing_paths_are_opened() {
        for bad in [
            "http://x.uz",
            "file:///etc/passwd",
            "-a Calculator",
            "https://x\n",
            "",
        ] {
            assert!(open_url(bad).is_err(), "{bad:?}");
        }
        assert!(open_path(Path::new("relative")).is_err());
        assert!(reveal(&std::env::temp_dir().join("hamza-no-such-file")).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn shares_are_told_from_drives() {
        for share in [
            r"\\server\share\a",
            r"\\?\UNC\server\share\a",
            r"\\.\pipe\x",
            r"\??\UNC\server\share\a",
            r"\Users\a",
            r"C:a",
            "//server/share/a",
        ] {
            assert!(!on_this_computer(Path::new(share)), "{share}");
        }
        assert!(on_this_computer(Path::new(r"C:\Users")));
        assert!(on_this_computer(Path::new(r"\\?\C:\Users")));
    }
}
