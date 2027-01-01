//! A system message box, for the one case when HAMZA has no window to say something in: it could
//! not start. The calling thread waits for the owner to close it, and its event loop must NOT run
//! meanwhile: a half-started webview would be served by an app that is not there (seen in the
//! release build: a second panic closed the box at once).

/// Show `text` under `title`. False when no box could be shown (the caller still prints it).
pub fn show(title: &str, text: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        // A process of its own shows the box. The texts are arguments, never part of the script.
        std::process::Command::new("/usr/bin/osascript")
            .args(["-e", "on run argv"])
            .args([
                "-e",
                "display alert (item 1 of argv) message (item 2 of argv) as critical",
            ])
            .args(["-e", "end run", "--", title, text])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(windows)]
    {
        let (title, text) = (title.to_owned(), text.to_owned());
        // On a thread of its own, so the box does not pump the main thread's messages.
        std::thread::spawn(move || {
            let _ = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title(title)
                .set_description(text)
                .show();
        })
        .join()
        .is_ok()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (title, text);
        false
    }
}
