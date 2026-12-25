//! Native notifications: `UNUserNotificationCenter` on macOS, a toast on Windows.
//!
//! The framework only works inside a bundled `.app` (a bare `cargo run` / `tauri dev` binary
//! would make it throw), so outside a bundle [`notify`] reports [`Notified::NotBundled`] and
//! the caller shows the reminder in the window instead. macOS asks the user once for
//! permission; if they say no, notifications are dropped by the system and we report
//! [`Notified::Denied`].

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Notified {
    /// Handed to macOS Notification Center.
    Shown,
    /// Not running from an app bundle (development build).
    NotBundled,
    /// The user has not allowed HAMZA's notifications.
    Denied,
    /// The system refused the request or did not answer in time.
    Failed,
}

/// Ask macOS for permission to show notifications (asks the user only the first time).
/// Returns whether notifications are allowed; `None` outside a bundle or on timeout.
pub fn request_permission() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        mac::request_permission()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Show a notification now. `id` replaces an earlier notification with the same id.
pub fn notify(id: &str, title: &str, body: &str) -> Notified {
    #[cfg(target_os = "macos")]
    {
        mac::notify(id, title, body)
    }
    #[cfg(windows)]
    {
        let _ = id;
        toast(title, body)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (id, title, body);
        Notified::NotBundled
    }
}

/// Windows shows toasts only for an app with a Start menu shortcut that carries its id; the
/// installer makes it. A development build has none.
#[cfg(windows)]
fn toast(title: &str, body: &str) -> Notified {
    use tauri_winrt_notification::Toast;
    let installed = std::env::current_exe()
        .is_ok_and(|exe| !exe.components().any(|c| c.as_os_str() == "target"));
    if !installed {
        return Notified::NotBundled;
    }
    match Toast::new("ai.hamza.desktop")
        .title(title)
        .text1(body)
        .show()
    {
        Ok(()) => Notified::Shown,
        Err(_) => Notified::Failed,
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::mpsc;
    use std::time::Duration;

    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSBundle, NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest,
        UNNotificationSound, UNUserNotificationCenter,
    };

    use super::Notified;

    const WAIT: Duration = Duration::from_secs(5);

    fn bundled() -> bool {
        let bundle = NSBundle::mainBundle();
        bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app")
    }

    pub fn request_permission() -> Option<bool> {
        if !bundled() {
            return None;
        }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let (tx, rx) = mpsc::channel::<bool>();
        let done = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
            let _ = tx.send(granted.as_bool());
        });
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &done,
        );
        // The first time this waits for the user's answer; later answers come at once.
        rx.recv_timeout(Duration::from_secs(120)).ok()
    }

    pub fn notify(id: &str, title: &str, body: &str) -> Notified {
        if !bundled() {
            return Notified::NotBundled;
        }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(id),
            &content,
            None,
        );
        // Whether macOS allows HAMZA's notifications (answers at once after the first time).
        if request_permission() == Some(false) {
            return Notified::Denied;
        }
        let (tx, rx) = mpsc::channel::<bool>();
        let done = RcBlock::new(move |error: *mut NSError| {
            let _ = tx.send(error.is_null());
        });
        center.addNotificationRequest_withCompletionHandler(&request, Some(&done));
        match rx.recv_timeout(WAIT) {
            Ok(true) => Notified::Shown,
            Ok(false) | Err(_) => Notified::Failed,
        }
    }
}
