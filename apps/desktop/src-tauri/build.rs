// Only these app commands exist for the frontend; each must also be allowed in
// capabilities/main.json. Keep this list in sync with `generate_handler!` in lib.rs.
const COMMANDS: &[&str] = &[
    "app_info",
    "capabilities",
    "audit_summary",
    "chat_send",
    "chat_cancel",
    "chat_pause",
    "chat_instruct",
    "chat_reset",
    "approval_respond",
    "providers_list",
    "provider_set_key",
    "provider_remove_key",
    "provider_test",
    "provider_open_key_page",
    "provider_set_budget",
    "provider_set_enabled",
    "usage_recent",
    "tasks_recent",
    "grants_list",
    "grant_revoke",
    "mic_start",
    "mic_stop",
    "voice_settings",
    "voice_set_asr",
    "voice_ptt_start",
    "voice_ptt_stop",
    "voice_set_tts",
    "voice_speak",
    "voice_speak_stop",
    "voice_speak_append",
    "system_metrics",
    "storage_scan",
    "storage_trash",
    "voice_listen_start",
    "voice_listen_stop",
    "memory_overview",
    "memory_save",
    "memory_delete",
    "memory_set_options",
    "routing_options",
    "routing_set_free_only",
    "shell_options",
    "shell_set_background",
    "shell_set_launch_at_login",
    "shell_set_tray",
    "memory_export",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .unwrap_or_else(|e| panic!("tauri build failed: {e:#}"));
}
