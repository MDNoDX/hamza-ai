// Only these app commands exist for the frontend; each must also be allowed in
// capabilities/main.json. Keep this list in sync with `generate_handler!` in lib.rs.
const COMMANDS: &[&str] = &["app_info", "capabilities", "audit_summary"];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .unwrap_or_else(|e| panic!("tauri build failed: {e:#}"));
}
