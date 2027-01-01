//! Menu bar icon and background mode (Phase 6a). Labels come from the UI (i18n); the menu
//! exists once the UI has sent them.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use hamza_core::AppCore;
use hamza_core::ipc::{SummonKeyView, TrayLabels};
use tauri::ipc::Channel;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const OPEN: &str = "hamza.open";
const STOP_VOICE: &str = "hamza.stop_voice";
const QUIT: &str = "hamza.quit";

#[derive(Default)]
pub struct Tray(pub Mutex<Option<TrayIcon>>);

/// Show the main window and the Dock icon. A window that was closed to save memory is created
/// again from the app's configuration (returns true then).
pub fn show_main<R: Runtime>(app: &AppHandle<R>) -> bool {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return false;
    }
    let Some(config) = app.config().app.windows.iter().find(|w| w.label == "main") else {
        return false;
    };
    match tauri::WebviewWindowBuilder::from_config(app, config).and_then(|b| b.build()) {
        Ok(w) => {
            let _ = w.set_focus();
            true
        }
        Err(e) => {
            eprintln!("hamza: window not reopened: {e}");
            false
        }
    }
}

/// "Call HAMZA" from any app: the key the owner chose opens the window, and the UI then goes to
/// Ask and starts listening. A window built anew picks the call up when it asks (`take`).
#[derive(Default)]
pub struct Summon {
    pending: AtomicBool,
    channel: Mutex<Option<Channel<()>>>,
    key: Mutex<Option<&'static str>>,
}

impl Summon {
    /// The UI's channel for calls; returns whether a call is waiting (and clears it).
    pub fn watch(&self, channel: Channel<()>) -> bool {
        if let Ok(mut c) = self.channel.lock() {
            *c = Some(channel);
        }
        self.pending.swap(false, Ordering::SeqCst)
    }
}

pub fn summon<R: Runtime>(app: &AppHandle<R>) {
    let created = show_main(app);
    let state = app.state::<Summon>();
    let mut channel = state.channel.lock().unwrap_or_else(|p| p.into_inner());
    if created {
        // The old page is gone with its channel.
        *channel = None;
    } else if channel.as_ref().is_some_and(|c| c.send(()).is_ok()) {
        return;
    }
    state.pending.store(true, Ordering::SeqCst);
}

/// Register the key that calls HAMZA (and drop the previous one). On failure (another app owns
/// the combination) the previous key stays.
pub fn set_summon_key<R: Runtime>(app: &AppHandle<R>, key: SummonKeyView) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    let state = app.state::<Summon>();
    let mut current = state.key.lock().unwrap_or_else(|p| p.into_inner());
    let next = key.accelerator();
    if *current == next {
        return Ok(());
    }
    if let Some(old) = *current {
        let _ = shortcuts.unregister(old);
    }
    let Some(accel) = next else {
        *current = None;
        return Ok(());
    };
    let handler =
        |app: &AppHandle<R>, _: &_, event: tauri_plugin_global_shortcut::ShortcutEvent| {
            if event.state == ShortcutState::Pressed {
                summon(app);
            }
        };
    match shortcuts.on_shortcut(accel, handler) {
        Ok(()) => {
            *current = Some(accel);
            Ok(())
        }
        Err(e) => {
            if let Some(old) = *current
                && shortcuts.on_shortcut(old, handler).is_err()
            {
                *current = None;
            }
            Err(e.to_string())
        }
    }
}

/// Whether the chosen key is really registered (at the start another app may already own it).
pub fn summon_key_works<R: Runtime>(app: &AppHandle<R>, chosen: SummonKeyView) -> bool {
    let state = app.state::<Summon>();
    let current = state.key.lock().unwrap_or_else(|p| p.into_inner());
    *current == chosen.accelerator()
}

/// Close the main window for good: its web view and the memory it holds (about 350 MB with
/// WebKit's GPU process) are released. HAMZA stays in the menu bar; `show_main` builds a new one.
pub fn release_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.destroy();
    }
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
}

/// How long the closed (hidden) window is kept, so that reopening it soon is instant.
const RELEASE_AFTER: Duration = Duration::from_secs(60);

/// What must outlive the window: the Ask conversation (in memory only, never on disk) and
/// whether the page waits for a long operation.
#[derive(Default)]
pub struct UiState {
    pub session: Mutex<Option<String>>,
    pub busy: AtomicBool,
    releasing: AtomicBool,
}

/// Largest conversation kept for a reopened window.
const MAX_SESSION_BYTES: usize = 4 * 1024 * 1024;

impl UiState {
    /// Keep the conversation and the local-only choice. The page drops a long conversation itself,
    /// so an oversized text is a bug: the last good one stays, never "nothing was chosen".
    pub fn save_session(&self, json: String) {
        if json.len() <= MAX_SESSION_BYTES
            && let Ok(mut s) = self.session.lock()
        {
            *s = Some(json);
        }
    }
}

/// Closed by the owner: hidden, and not just minimized to the Dock.
fn is_put_away(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .is_some_and(|w| !w.is_visible().unwrap_or(true) && !w.is_minimized().unwrap_or(true))
}

fn may_release(app: &AppHandle) -> bool {
    has_tray(app)
        && is_put_away(app)
        && !app.state::<UiState>().busy.load(Ordering::SeqCst)
        && !app.state::<AppCore>().background_busy()
}

/// After the window was hidden: release it once nothing has needed it for a while.
pub fn release_when_idle(app: &AppHandle) {
    if app
        .state::<UiState>()
        .releasing
        .swap(true, Ordering::SeqCst)
    {
        return;
    }
    let handle = app.clone();
    let spawned = std::thread::Builder::new()
        .name("hamza-window-release".into())
        .spawn(move || {
            const STEP: Duration = Duration::from_secs(5);
            let mut idle = Duration::ZERO;
            loop {
                std::thread::sleep(STEP);
                if !is_put_away(&handle) {
                    break; // shown again, or already gone
                }
                idle = if may_release(&handle) {
                    idle + STEP
                } else {
                    Duration::ZERO
                };
                if idle >= RELEASE_AFTER {
                    let app = handle.clone();
                    let _ = handle.run_on_main_thread(move || {
                        if may_release(&app) {
                            release_main(&app);
                        }
                    });
                    idle = Duration::ZERO;
                }
            }
            handle
                .state::<UiState>()
                .releasing
                .store(false, Ordering::SeqCst);
        });
    if spawned.is_err() {
        app.state::<UiState>()
            .releasing
            .store(false, Ordering::SeqCst);
    }
}

/// Whether the menu bar icon exists (so HAMZA can be reopened without a window).
pub fn has_tray<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<Tray>()
        .0
        .lock()
        .map(|t| t.is_some())
        .unwrap_or(false)
}

/// Hide the main window and the Dock icon; HAMZA stays in the menu bar.
pub fn hide_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
}

/// Stop reading aloud, hands-free listening and the microphone.
pub fn stop_voice(core: &AppCore) {
    core.voice_speak_stop();
    core.voice_listen_stop();
    core.mic_stop();
}

fn menu<R: Runtime>(app: &AppHandle<R>, labels: &TrayLabels) -> tauri::Result<Menu<R>> {
    let open = MenuItem::with_id(app, OPEN, &labels.open, true, None::<&str>)?;
    let stop = MenuItem::with_id(app, STOP_VOICE, &labels.stop_voice, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, QUIT, &labels.quit, true, None::<&str>)?;
    Menu::with_items(app, &[&open, &stop, &sep, &quit])
}

/// Create the menu bar icon, or update its labels. The labels are remembered so the icon can be
/// built at the next start before any window exists.
pub fn set_tray(app: &AppHandle, labels: &TrayLabels) -> tauri::Result<()> {
    if let Err(e) = app.state::<AppCore>().shell_save_tray_labels(labels) {
        eprintln!("hamza: menu labels not saved: {e}");
    }
    let tray = app.state::<Tray>();
    let mut slot = tray.0.lock().unwrap_or_else(|p| p.into_inner());
    let menu = menu(app, labels)?;
    if let Some(icon) = slot.as_ref() {
        return icon.set_menu(Some(menu));
    }
    let mut builder = TrayIconBuilder::with_id("hamza")
        .tooltip("HAMZA")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            OPEN => {
                show_main(app);
            }
            STOP_VOICE => stop_voice(&app.state::<AppCore>()),
            QUIT => {
                stop_voice(&app.state::<AppCore>());
                app.exit(0);
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    *slot = Some(builder.build(app)?);
    Ok(())
}
