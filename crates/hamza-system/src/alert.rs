//! A system message box, for the one case when HAMZA has no window to say something in: it could
//! not start. Must run on the main thread on macOS; it waits for the owner to close it.

/// Show `text` under `title`. False when no box could be shown (the caller still prints it).
pub fn show(title: &str, text: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSAlert, NSAlertStyle};
        use objc2_foundation::NSString;

        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let alert = NSAlert::new(mtm);
        alert.setAlertStyle(NSAlertStyle::Critical);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(text));
        alert.runModal();
        true
    }
    #[cfg(windows)]
    {
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(title)
            .set_description(text)
            .show();
        true
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (title, text);
        false
    }
}
