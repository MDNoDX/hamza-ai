//! Background mode (Phase 6a): keep running in the menu bar when the window closes, and start
//! at login through a per-user LaunchAgent plist (`~/Library/LaunchAgents`), the documented
//! mechanism launchd reads at login. On Windows it is a value in the user's own "Run" registry
//! key. Nothing runs as root; removing the plist or the value undoes it.

use std::path::{Path, PathBuf};

use crate::ipc::{ShellView, SummonKeyView, TrayLabels};
use crate::{AppCore, CoreError};

/// Settings key: keep running in the menu bar when the window closes (default on).
const BACKGROUND_KEY: &str = "shell.background";
/// Last menu labels the UI sent, so the menu bar icon can be built before any window exists.
const TRAY_LABELS_KEY: &str = "shell.tray_labels";
const SUMMON_KEY: &str = "shell.summon";
/// launchd label (and plist file name) of the login item.
pub const LOGIN_LABEL: &str = "ai.hamza.desktop.login";
/// Command-line flag: start hidden in the menu bar (used by the login item).
pub const BACKGROUND_ARG: &str = "--background";

#[cfg_attr(windows, allow(dead_code))]
fn login_plist(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents")
        .join(format!("{LOGIN_LABEL}.plist"))
}

#[cfg_attr(windows, allow(dead_code))]
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The LaunchAgent that starts HAMZA hidden at login.
#[cfg_attr(windows, allow(dead_code))]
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

/// Only an installed app may be registered (never a development build).
fn bundled(exe: &Path) -> bool {
    if cfg!(windows) {
        return exe.is_absolute()
            && exe
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            && !exe.components().any(|c| c.as_os_str() == "target");
    }
    exe.is_absolute()
        && exe.to_string_lossy().contains(".app/Contents/MacOS/")
        && !exe.to_string_lossy().contains("/target/")
}

#[cfg(not(windows))]
mod login_item {
    use std::io;
    use std::path::Path;

    use super::{login_plist, login_plist_xml};

    pub fn is_on(home: &Path) -> bool {
        login_plist(home).is_file()
    }

    pub fn add(home: &Path, exe: &Path) -> io::Result<()> {
        let path = login_plist(home);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, login_plist_xml(exe))
    }

    /// Removes our own file, written by [`add`]; not user data.
    pub fn remove(home: &Path) -> io::Result<()> {
        std::fs::remove_file(login_plist(home))
    }
}

#[cfg(windows)]
mod login_item {
    use std::io;
    use std::path::Path;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

    use super::BACKGROUND_ARG;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "HAMZA";

    pub fn is_on(_home: &Path) -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN, KEY_READ)
            .is_ok_and(|k| k.get_value::<String, _>(NAME).is_ok())
    }

    pub fn add(_home: &Path, exe: &Path) -> io::Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
        key.set_value(NAME, &format!("\"{}\" {BACKGROUND_ARG}", exe.display()))
    }

    pub fn remove(_home: &Path) -> io::Result<()> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN, KEY_SET_VALUE)?
            .delete_value(NAME)
    }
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
                    // Windows' `Instant` runs on during sleep: compare with the wait asked for.
                    let awake = if cfg!(windows) {
                        POWER_TICK
                    } else {
                        awake.elapsed()
                    };
                    if slept(wall, awake) {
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
        let summon = self
            .db()?
            .get_setting(SUMMON_KEY)?
            .and_then(|s| SummonKeyView::parse(&s))
            .unwrap_or(SummonKeyView::AltSpace);
        Ok(ShellView {
            background,
            launch_at_login: login_item::is_on(&self.home),
            summon,
            // Known only to the desktop shell, which fills it in.
            summon_failed: false,
        })
    }

    /// Remember the menu labels (current UI language) for the next start without a window.
    pub fn shell_save_tray_labels(&self, labels: &TrayLabels) -> Result<(), CoreError> {
        let json = serde_json::to_string(labels)
            .map_err(|e| CoreError::coded("internal", e.to_string()))?;
        self.db()?.set_setting(TRAY_LABELS_KEY, &json)?;
        Ok(())
    }

    pub fn shell_tray_labels(&self) -> Option<TrayLabels> {
        let json = self.db().ok()?.get_setting(TRAY_LABELS_KEY).ok()??;
        serde_json::from_str(&json).ok()
    }

    /// Save the key that calls HAMZA from any app (the app registers it first).
    pub fn shell_set_summon(&self, key: SummonKeyView) -> Result<ShellView, CoreError> {
        self.db()?.set_setting(SUMMON_KEY, key.as_str())?;
        self.audit_settings_change("shell.summon", "app", key.as_str());
        self.shell_options()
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
        let failed = |e: std::io::Error| CoreError::coded("internal", e.to_string());
        if on {
            if !bundled(exe) {
                return Err(CoreError::coded(
                    "not_bundled",
                    "start at login works only for the installed HAMZA",
                ));
            }
            login_item::add(&self.home, exe).map_err(failed)?;
            self.audit_settings_change("shell.login_item", LOGIN_LABEL, "start at login on");
        } else if login_item::is_on(&self.home) {
            login_item::remove(&self.home).map_err(failed)?;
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
        assert_eq!(core.shell_tray_labels(), None);
        let labels = TrayLabels {
            open: "HAMZAni ochish".into(),
            stop_voice: "Ovozni toʻxtatish".into(),
            quit: "Chiqish".into(),
        };
        core.shell_save_tray_labels(&labels).unwrap();
        assert_eq!(core.shell_tray_labels(), Some(labels));
        assert!(!core.shell_set_background(false).unwrap().background);
        assert_eq!(v.summon, SummonKeyView::AltSpace);
        assert_eq!(
            core.shell_set_summon(SummonKeyView::Off).unwrap().summon,
            SummonKeyView::Off
        );

        let dev = Path::new(
            "/Users/x/hamza-ai/target/release/bundle/macos/HAMZA.app/Contents/MacOS/hamza-desktop",
        );
        assert_eq!(
            core.shell_set_launch_at_login(true, dev)
                .unwrap_err()
                .code(),
            "not_bundled"
        );
        // On Windows this would change the registry of whoever runs the tests.
        if cfg!(windows) {
            return;
        }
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
