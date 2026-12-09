//! Menu bar icon and background mode (Phase 6a). Labels come from the UI (i18n); the menu
//! exists once the UI has sent them.

use std::sync::Mutex;

use hamza_core::AppCore;
use hamza_core::ipc::TrayLabels;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Runtime};

const OPEN: &str = "hamza.open";
const STOP_VOICE: &str = "hamza.stop_voice";
const QUIT: &str = "hamza.quit";

#[derive(Default)]
pub struct Tray(pub Mutex<Option<TrayIcon>>);

/// Show the main window and the Dock icon.
pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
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

/// Create the menu bar icon, or update its labels.
pub fn set_tray(app: &AppHandle, labels: &TrayLabels) -> tauri::Result<()> {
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
            OPEN => show_main(app),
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
