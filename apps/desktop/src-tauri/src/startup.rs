//! Until HAMZA is up there is no window to report a problem in, and the release build has no
//! console: a damaged database or a missing WebView2 would look like an icon that does nothing.
//! Tauri turns a failed start into a panic, so a panic before [`ready`] is shown in a system
//! message box and ends the program. Nothing is deleted or repaired here.

use std::sync::atomic::{AtomicBool, Ordering};

use hamza_core::redact_secrets;

static READY: AtomicBool = AtomicBool::new(false);
static REPORTED: AtomicBool = AtomicBool::new(false);

const TITLE: &str = "HAMZA ishga tushmadi · HAMZA could not start";

/// The interface language is not known yet, so the text is in both.
fn text(reason: &str) -> String {
    let (uz, en) = if reason.contains("is newer than this build supports") {
        (
            "Maʼlumotlar HAMZAʼning yangiroq versiyasida yaratilgan. Eng yangi versiyani oʻrnating.",
            "The data was written by a newer HAMZA. Install the newest version.",
        )
    } else if reason.to_ascii_lowercase().contains("webview") {
        (
            "Microsoft Edge WebView2 topilmadi yoki ishlamadi. Uni Microsoft saytidan oʻrnating.",
            "Microsoft Edge WebView2 is missing or did not start. Install it from Microsoft's site.",
        )
    } else {
        (
            "Maʼlumotlaringiz oʻchirilmadi. Kompyuterni qayta yoqib koʻring; takrorlansa, quyidagi sababni GitHubʼda yozing.",
            "Your data was not deleted. Restart the computer; if it happens again, report the reason below on GitHub.",
        )
    };
    let reason: String = redact_secrets(reason).chars().take(400).collect();
    format!("{uz}\n\n{en}\n\n{reason}")
}

/// Show why HAMZA did not start, once.
pub fn report(reason: &str) {
    if REPORTED.swap(true, Ordering::SeqCst) {
        return;
    }
    eprintln!("HAMZA failed to start: {}", redact_secrets(reason));
    hamza_core::alert::show(TITLE, &text(reason));
}

/// From here to [`ready`], a panic on the main thread is a failed start.
pub fn watch() {
    let main = std::thread::current().id();
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        if READY.load(Ordering::SeqCst) || std::thread::current().id() != main {
            return;
        }
        let reason = info.payload_as_str().unwrap_or("unknown error");
        report(reason);
        std::process::exit(1);
    }));
}

/// HAMZA is up: later problems are shown in its window.
pub fn ready() {
    READY.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::text;

    #[test]
    fn says_what_to_do_in_both_languages_without_secrets() {
        let newer = text("database schema version 9 is newer than this build supports (4)");
        assert!(newer.contains("yangi versiyani") && newer.contains("newest version"));
        let web = text("failed to create webview: WebView2 error");
        assert!(web.contains("WebView2 topilmadi") && web.contains("is missing"));
        let other = text("file is not a database; key sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUV");
        assert!(other.contains("oʻchirilmadi") && other.contains("not a database"));
        assert!(!other.contains("ABCDEFGHIJKLMNOP"));
    }
}
