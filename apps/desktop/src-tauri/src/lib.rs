//! Tauri shell. Holds no logic of its own: every command delegates to `hamza-core`, and the
//! frontend can call only the commands listed in `build.rs` and allowed by the capability file.

use hamza_core::AppCore;
use hamza_core::ipc::{AppInfo, AuditSummary, CapabilityView, IpcError};
use tauri::{Manager, State};

const RECENT_AUDIT_RECORDS: u32 = 8;

#[tauri::command]
fn app_info(core: State<'_, AppCore>) -> Result<AppInfo, IpcError> {
    core.app_info().map_err(Into::into)
}

#[tauri::command]
fn capabilities(core: State<'_, AppCore>) -> Vec<CapabilityView> {
    core.capabilities()
}

#[tauri::command]
fn audit_summary(core: State<'_, AppCore>) -> Result<AuditSummary, IpcError> {
    core.audit_summary(RECENT_AUDIT_RECORDS).map_err(Into::into)
}

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            let paths = app.path();
            let core = AppCore::open(&paths.app_data_dir()?, &paths.home_dir()?)?;
            app.manage(core);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            capabilities,
            audit_summary
        ])
        .run(tauri::generate_context!())
}
