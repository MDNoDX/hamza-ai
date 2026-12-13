//! Background mode (Phase 6a): keep running in the menu bar when the window closes, and start
//! at login through a per-user LaunchAgent plist (`~/Library/LaunchAgents`), the documented
//! mechanism launchd reads at login. Nothing runs as root; removing the plist undoes it.

use std::path::{Path, PathBuf};

use crate::ipc::ShellView;
use crate::{AppCore, CoreError};

/// Settings key: keep running in the menu bar when the window closes (default on).
const BACKGROUND_KEY: &str = "shell.background";
/// launchd label (and plist file name) of the login item.
pub const LOGIN_LABEL: &str = "ai.hamza.desktop.login";
/// Command-line flag: start hidden in the menu bar (used by the login item).
pub const BACKGROUND_ARG: &str = "--background";

fn login_plist(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents")
        .join(format!("{LOGIN_LABEL}.plist"))
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The LaunchAgent that starts HAMZA hidden at login.
pub(crate) fn login_plist_xml(exe: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LOGIN_LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
    <string>{BACKGROUND_ARG}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>ProcessType</key>
  <string>Interactive</string>
</dict>
</plist>
"#,
        xml_escape(&exe.display().to_string())
    )
}

/// Only an installed app bundle may be registered (never a development build).
fn bundled(exe: &Path) -> bool {
    exe.is_absolute()
        && exe.to_string_lossy().contains(".app/Contents/MacOS/")
        && !exe.to_string_lossy().contains("/target/")
}

/// How often the sleep watcher looks at the clocks.
const POWER_TICK: std::time::Duration = std::time::Duration::from_secs(5);
/// Wall-clock time that passed beyond the awake (monotonic) time and counts as a sleep.
const SLEEP_GAP: std::time::Duration = std::time::Duration::from_secs(15);

/// True when the wall clock moved `SLEEP_GAP` further than the awake clock, i.e. the Mac slept
/// in between (on macOS `Instant` does not advance during sleep).
pub fn slept(wall: std::time::Duration, awake: std::time::Duration) -> bool {
    wall.saturating_sub(awake) > SLEEP_GAP
}

impl AppCore {
    /// Watch for the Mac waking from sleep and reopen the microphone (and hands-free) the owner
    /// left on. Runs for the life of the app on its own thread.
    pub fn watch_power(&self) {
        let core = std::sync::Arc::downgrade(&self.shared());
        let _ = std::thread::Builder::new()
            .name("hamza-power".into())
            .spawn(move || {
                loop {
                    let wall = std::time::SystemTime::now();
                    let awake = std::time::Instant::now();
                    std::thread::sleep(POWER_TICK);
                    let Some(inner) = core.upgrade() else { return };
                    let wall = wall.elapsed().unwrap_or_default();
                    if slept(wall, awake.elapsed()) {
                        let core = AppCore { inner };
                        if let Err(e) = core.voice_resume("the Mac woke from sleep") {
                            eprintln!("hamza: mic not reopened after wake: {e}");
                        }
                    }
                }
            });
    }

    pub fn shell_options(&self) -> Result<ShellView, CoreError> {
        let background = self.db()?.get_setting(BACKGROUND_KEY)?.as_deref() != Some("false");
        Ok(ShellView {
            background,
            launch_at_login: login_plist(&self.home).is_file(),
        })
    }

    pub fn shell_set_background(&self, on: bool) -> Result<ShellView, CoreError> {
        self.db()?
            .set_setting(BACKGROUND_KEY, if on { "true" } else { "false" })?;
        let outcome = if on {
            "keeps running in the menu bar when the window closes"
        } else {
            "quits when the window closes"
        };
        self.audit_settings_change("shell.background", "app", outcome);
        self.shell_options()
    }

    /// Register or remove the login item for the app binary `exe`.
    pub fn shell_set_launch_at_login(&self, on: bool, exe: &Path) -> Result<ShellView, CoreError> {
        let path = login_plist(&self.home);
        if on {
            if !bundled(exe) {
                return Err(CoreError::coded(
                    "not_bundled",
                    "start at login works only for the installed HAMZA.app",
                ));
            }
            let dir = path
                .parent()
                .ok_or_else(|| CoreError::coded("internal", "no LaunchAgents folder"))?;
            std::fs::create_dir_all(dir)
                .and_then(|()| std::fs::write(&path, login_plist_xml(exe)))
                .map_err(|e| CoreError::coded("internal", e.to_string()))?;
            self.audit_settings_change("shell.login_item", LOGIN_LABEL, "start at login on");
        } else if path.is_file() {
            // Our own file, written above; not user data.
            std::fs::remove_file(&path).map_err(|e| CoreError::coded("internal", e.to_string()))?;
            self.audit_settings_change("shell.login_item", LOGIN_LABEL, "start at login off");
        }
        self.shell_options()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_clock_jump_beyond_the_awake_time_is_a_sleep() {
        use std::time::Duration;
        assert!(!slept(Duration::from_secs(5), Duration::from_secs(5)));
        assert!(
            !slept(Duration::from_secs(12), Duration::from_secs(5)),
            "busy, not asleep"
        );
        assert!(slept(Duration::from_secs(600), Duration::from_secs(5)));
        assert!(
            !slept(Duration::from_secs(0), Duration::from_secs(5)),
            "clock set back"
        );
    }
    use crate::keychain::MemorySecretStore;
    use std::sync::Arc;

    #[test]
    fn background_is_on_by_default_and_the_login_item_needs_the_installed_app() {
        let tmp = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            &tmp.path().join("d"),
            tmp.path(),
            Arc::new(MemorySecretStore::new()),
        )
        .unwrap();
        let v = core.shell_options().unwrap();
        assert!(v.background && !v.launch_at_login);
        assert!(!core.shell_set_background(false).unwrap().background);

        let dev = Path::new(
            "/Users/x/hamza-ai/target/release/bundle/macos/HAMZA.app/Contents/MacOS/hamza-desktop",
        );
        assert_eq!(
            core.shell_set_launch_at_login(true, dev)
                .unwrap_err()
                .code(),
            "not_bundled"
        );
        let exe = Path::new("/Applications/HAMZA & Co.app/Contents/MacOS/hamza-desktop");
        assert!(
            core.shell_set_launch_at_login(true, exe)
                .unwrap()
                .launch_at_login
        );
        let xml = std::fs::read_to_string(login_plist(tmp.path())).unwrap();
        assert!(xml.contains(
            "<string>/Applications/HAMZA &amp; Co.app/Contents/MacOS/hamza-desktop</string>"
        ));
        assert!(xml.contains("<string>--background</string>"));
        assert!(xml.contains("<key>RunAtLoad</key>"));
        assert!(
            !core
                .shell_set_launch_at_login(false, exe)
                .unwrap()
                .launch_at_login
        );
        assert!(!login_plist(tmp.path()).exists());
    }
}
