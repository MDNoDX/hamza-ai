//! Tauri shell. Holds no logic of its own: every command delegates to `hamza-core`, and the
//! frontend can call only the commands listed in `build.rs` and allowed by the capability file.

use std::sync::Arc;

mod shell;

use hamza_core::ipc::{
    AppInfo, AuditSummary, CapabilityView, ChatEventView, ChatRunSummary, ChatSendRequest,
    GifRequest, GrantView, InstalledAppView, IpcError, ListenEventView, MacMetricsView,
    MediaInfoView, MediaResultView, MemoryOverviewView, MemorySaveRequest, MemoryView,
    MicEventView, MicInfoView, PermissionsView, PrivacyPaneView, ProcessesView, ProviderTestResult,
    ProviderView, ReminderCreateRequest, ReminderFiredView, ReminderView, RoutingView, ShellView,
    SpeakView, SpeechEventView, StorageAreaView, SummonKeyView, TaskView, TranscribeProgressView,
    TranscriptFilesView, TranscriptView, TrayLabels, UsageRowView, VoiceChoiceView,
    VoiceSettingsView,
};
use hamza_core::{AppCore, EventSink, ListenSink, MicSink, SpeechSink};
use tauri::ipc::Channel;
use tauri::{Manager, State};

const RECENT_AUDIT_RECORDS: u32 = 8;

type IpcResult<T> = Result<T, IpcError>;

fn ipc<T>(r: Result<T, hamza_core::CoreError>) -> IpcResult<T> {
    r.map_err(Into::into)
}

#[tauri::command]
fn app_info(core: State<'_, AppCore>) -> IpcResult<AppInfo> {
    ipc(core.app_info())
}

/// Re-checks local runtimes (Ollama) before reporting, so "Available" is real.
#[tauri::command]
async fn capabilities(core: State<'_, AppCore>) -> IpcResult<Vec<CapabilityView>> {
    let core = core.inner().clone();
    Ok(core.capabilities().await)
}

/// The activity history (audited actions), filtered; read-only.
#[tauri::command]
fn activity_list(
    core: State<'_, AppCore>,
    query: hamza_core::ipc::ActivityQueryView,
) -> IpcResult<hamza_core::ipc::ActivityView> {
    ipc(core.activity(&query))
}

#[tauri::command]
fn audit_summary(core: State<'_, AppCore>) -> IpcResult<AuditSummary> {
    ipc(core.audit_summary(RECENT_AUDIT_RECORDS))
}

/// Runs one chat turn; events stream over `on_event`, the summary is returned at the end.
#[tauri::command]
async fn chat_send(
    core: State<'_, AppCore>,
    request: ChatSendRequest,
    on_event: Channel<ChatEventView>,
) -> IpcResult<ChatRunSummary> {
    let core = core.inner().clone();
    let sink: EventSink = Arc::new(move |event| {
        // The window may be gone; the run continues and is recorded either way.
        let _ = on_event.send(event);
    });
    ipc(core.chat_send(request, sink).await)
}

/// Loads the local model before a live conversation; `false` when a cloud model will answer.
#[tauri::command]
async fn chat_warm(core: State<'_, AppCore>, locale: String, local_only: bool) -> IpcResult<bool> {
    let core = core.inner().clone();
    ipc(core.chat_warm(&locale, local_only).await)
}

/// Opens the default microphone; levels stream over `on_level` until `mic_stop`.
#[tauri::command]
fn mic_start(core: State<'_, AppCore>, on_level: Channel<MicEventView>) -> IpcResult<MicInfoView> {
    let sink: MicSink = Arc::new(move |event| {
        let _ = on_level.send(event);
    });
    ipc(core.mic_start(sink))
}

#[tauri::command]
fn mic_stop(core: State<'_, AppCore>) -> bool {
    core.mic_stop()
}

#[tauri::command]
fn voice_settings(core: State<'_, AppCore>) -> IpcResult<VoiceSettingsView> {
    ipc(core.voice_settings())
}

#[tauri::command]
fn voice_set_asr(
    core: State<'_, AppCore>,
    choice: Option<VoiceChoiceView>,
) -> IpcResult<VoiceSettingsView> {
    ipc(core.voice_set_asr(choice))
}

#[tauri::command]
fn voice_set_tts(
    core: State<'_, AppCore>,
    choice: Option<VoiceChoiceView>,
) -> IpcResult<VoiceSettingsView> {
    ipc(core.voice_set_tts(choice))
}

/// Reads `text` aloud with the chosen model; playback events stream over `on_event`.
#[tauri::command]
async fn voice_speak(
    core: State<'_, AppCore>,
    text: String,
    local_only: bool,
    open: Option<bool>,
    on_event: Channel<SpeechEventView>,
) -> IpcResult<SpeakView> {
    let core = core.inner().clone();
    let sink: SpeechSink = Arc::new(move |event| {
        let _ = on_event.send(event);
    });
    ipc(core
        .voice_speak(&text, local_only, open.unwrap_or(false), sink)
        .await)
}

/// More text for an open reading (a reply still streaming); `false` if none is open.
#[tauri::command]
fn voice_speak_append(core: State<'_, AppCore>, text: String, close: bool) -> bool {
    core.voice_speak_append(&text, close)
}

#[tauri::command]
fn voice_speak_stop(core: State<'_, AppCore>) -> bool {
    core.voice_speak_stop()
}

/// Hands-free listening on the open mic; each finished turn's text arrives on `on_event`.
/// Async so the core can start its transcription task on the runtime.
#[tauri::command]
async fn voice_listen_start(
    core: State<'_, AppCore>,
    local_only: bool,
    conversation: bool,
    on_event: Channel<ListenEventView>,
) -> IpcResult<()> {
    let sink: ListenSink = Arc::new(move |event| {
        let _ = on_event.send(event);
    });
    ipc(if conversation {
        core.voice_converse_start(local_only, sink)
    } else {
        core.voice_listen_start(local_only, sink)
    })
}

#[tauri::command]
fn voice_listen_stop(core: State<'_, AppCore>) -> bool {
    core.voice_listen_stop()
}

#[tauri::command]
fn memory_overview(
    core: State<'_, AppCore>,
    query: Option<String>,
) -> IpcResult<MemoryOverviewView> {
    ipc(core.memory_overview(query.as_deref()))
}

#[tauri::command]
fn memory_save(core: State<'_, AppCore>, req: MemorySaveRequest) -> IpcResult<MemoryView> {
    ipc(core.memory_save(req))
}

#[tauri::command]
fn memory_delete(core: State<'_, AppCore>, id: i64) -> IpcResult<()> {
    ipc(core.memory_delete(id))
}

#[tauri::command]
fn reminders_list(core: State<'_, AppCore>) -> IpcResult<Vec<ReminderView>> {
    ipc(core.reminders_list())
}

#[tauri::command]
fn reminder_create(
    core: State<'_, AppCore>,
    request: ReminderCreateRequest,
) -> IpcResult<ReminderView> {
    ipc(core.reminder_create(request))
}

#[tauri::command]
fn reminder_set_enabled(
    core: State<'_, AppCore>,
    id: i64,
    enabled: bool,
) -> IpcResult<ReminderView> {
    ipc(core.reminder_set_enabled(id, enabled))
}

#[tauri::command]
fn reminder_delete(core: State<'_, AppCore>, id: i64) -> IpcResult<()> {
    ipc(core.reminder_delete(id))
}

/// Fired reminders stream over `on_fire` (the window shows them even when macOS
/// notifications are off). The latest window's channel replaces the previous one.
#[tauri::command]
fn reminders_watch(core: State<'_, AppCore>, on_fire: Channel<ReminderFiredView>) {
    core.reminders_set_sink(Arc::new(move |event| {
        let _ = on_fire.send(event);
    }));
}

/// The key that calls HAMZA from any app; refused when another app already uses it.
#[tauri::command]
fn shell_set_summon(
    app: tauri::AppHandle,
    core: State<'_, AppCore>,
    key: SummonKeyView,
) -> IpcResult<ShellView> {
    shell::set_summon_key(&app, key).map_err(|e| IpcError {
        code: "shortcut_taken".into(),
        message: e,
    })?;
    ipc(core.shell_set_summon(key))
}

/// Keep the Ask conversation in memory (never on disk) for a window that is opened again.
#[tauri::command]
fn ui_session_save(ui: State<'_, shell::UiState>, json: String) {
    ui.save_session(json);
}

#[tauri::command]
fn ui_session_load(ui: State<'_, shell::UiState>) -> Option<String> {
    ui.session.lock().ok().and_then(|s| s.clone())
}

/// The page waits for a long operation: its window must not be released.
#[tauri::command]
fn ui_busy(ui: State<'_, shell::UiState>, busy: bool) {
    ui.busy.store(busy, std::sync::atomic::Ordering::SeqCst);
}

/// The UI's channel for "call HAMZA"; returns whether a call is already waiting.
#[tauri::command]
fn summon_watch(summon: State<'_, shell::Summon>, on_summon: Channel<()>) -> bool {
    summon.watch(on_summon)
}

#[tauri::command]
fn voice_set_wake(core: State<'_, AppCore>, on: bool) -> IpcResult<VoiceSettingsView> {
    ipc(core.voice_set_wake(on))
}

#[tauri::command]
fn shell_options(core: State<'_, AppCore>) -> IpcResult<ShellView> {
    ipc(core.shell_options())
}

#[tauri::command]
fn shell_set_background(core: State<'_, AppCore>, on: bool) -> IpcResult<ShellView> {
    ipc(core.shell_set_background(on))
}

/// Registers this installed app (never a development build) as a login item.
#[tauri::command]
fn shell_set_launch_at_login(core: State<'_, AppCore>, on: bool) -> IpcResult<ShellView> {
    let exe = std::env::current_exe().map_err(|e| IpcError {
        code: "internal".into(),
        message: e.to_string(),
    })?;
    ipc(core.shell_set_launch_at_login(on, &exe))
}

/// Creates or relabels the menu bar icon (labels in the UI language).
#[tauri::command]
fn shell_set_tray(app: tauri::AppHandle, labels: TrayLabels) -> IpcResult<()> {
    shell::set_tray(&app, &labels).map_err(|e| IpcError {
        code: "internal".into(),
        message: e.to_string(),
    })
}

#[tauri::command]
fn routing_options(core: State<'_, AppCore>) -> IpcResult<RoutingView> {
    ipc(core.routing_options())
}

#[tauri::command]
fn routing_set_free_only(core: State<'_, AppCore>, on: bool) -> IpcResult<RoutingView> {
    ipc(core
        .routing_set_free_only(on)
        .and_then(|()| core.routing_options()))
}

#[tauri::command]
fn memory_set_options(
    core: State<'_, AppCore>,
    enabled: bool,
    cloud: bool,
) -> IpcResult<MemoryOverviewView> {
    ipc(core.memory_set_options(enabled, cloud))
}

/// Writes a new JSON file to ~/Downloads and returns its path.
#[tauri::command]
fn memory_export(core: State<'_, AppCore>) -> IpcResult<String> {
    ipc(core.memory_export())
}

/// Apps in the Applications folders; runs on a blocking thread.
#[tauri::command]
async fn apps_installed(core: State<'_, AppCore>) -> IpcResult<Vec<InstalledAppView>> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.installed_apps())
        .await
        .map_err(|e| IpcError {
            code: "internal".into(),
            message: e.to_string(),
        })
}

/// Open one installed app the owner clicked (macOS's own `open -b`).
#[tauri::command]
async fn app_open(core: State<'_, AppCore>, bundle_id: String) -> IpcResult<()> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.app_open(&bundle_id))
        .await
        .map_err(|e| IpcError {
            code: "internal".into(),
            message: e.to_string(),
        })
        .and_then(ipc)
}

/// macOS privacy permissions HAMZA can check without a prompt.
#[tauri::command]
fn permissions_status(core: State<'_, AppCore>) -> PermissionsView {
    core.permissions()
}

fn internal(e: impl std::fmt::Display) -> IpcError {
    IpcError {
        code: "internal".into(),
        message: e.to_string(),
    }
}

/// The macOS open panel (on the main thread), then what ffprobe reads from the chosen file.
/// `None` when the owner cancels.
#[tauri::command]
async fn media_pick(
    app: tauri::AppHandle,
    core: State<'_, AppCore>,
    message: String,
) -> IpcResult<Option<MediaInfoView>> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(AppCore::pick_file(&message));
    })
    .map_err(internal)?;
    let picked = tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(internal)?
        .map_err(internal)?;
    match ipc(picked)? {
        None => Ok(None),
        Some(path) => ipc(core.media_info(&path).await).map(Some),
    }
}

/// The macOS open panel (main thread), then the chosen document's text.
#[tauri::command]
async fn document_pick(
    app: tauri::AppHandle,
    core: State<'_, AppCore>,
    message: String,
) -> IpcResult<Option<hamza_core::ipc::DocumentView>> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(AppCore::pick_file(&message));
    })
    .map_err(internal)?;
    let picked = tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(internal)?
        .map_err(internal)?;
    match ipc(picked)? {
        None => Ok(None),
        Some(path) => ipc(core.document_open(&path).await).map(Some),
    }
}

#[tauri::command]
fn skills_list(core: State<'_, AppCore>) -> IpcResult<Vec<hamza_core::ipc::SkillView>> {
    ipc(core.skills_list())
}

#[tauri::command]
fn skill_set_enabled(
    core: State<'_, AppCore>,
    name: String,
    enabled: bool,
    hash: String,
) -> IpcResult<Vec<hamza_core::ipc::SkillView>> {
    ipc(core.skill_set_enabled(&name, enabled, &hash))
}

#[tauri::command]
fn skill_save(
    core: State<'_, AppCore>,
    req: hamza_core::ipc::SkillSaveRequest,
) -> IpcResult<Vec<hamza_core::ipc::SkillView>> {
    ipc(core.skill_save(req))
}

/// The macOS open panel (main thread), then a copy of the chosen SKILL.md. `None` when cancelled.
#[tauri::command]
async fn skill_import(
    app: tauri::AppHandle,
    core: State<'_, AppCore>,
    message: String,
) -> IpcResult<Option<Vec<hamza_core::ipc::SkillView>>> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(AppCore::pick_file(&message));
    })
    .map_err(internal)?;
    let picked = tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(internal)?
        .map_err(internal)?;
    match ipc(picked)? {
        None => Ok(None),
        Some(path) => ipc(core.skill_import(&path)).map(Some),
    }
}

#[tauri::command]
fn skill_delete(
    core: State<'_, AppCore>,
    name: String,
) -> IpcResult<Vec<hamza_core::ipc::SkillView>> {
    ipc(core.skill_delete(&name))
}

/// Read a document again (e.g. after it changed on disk).
#[tauri::command]
async fn document_open(
    core: State<'_, AppCore>,
    path: String,
) -> IpcResult<hamza_core::ipc::DocumentView> {
    ipc(core.document_open(std::path::Path::new(&path)).await)
}

/// The macOS folder panel (main thread), then the folder report (blocking thread).
#[tauri::command]
async fn files_pick(
    app: tauri::AppHandle,
    core: State<'_, AppCore>,
    message: String,
) -> IpcResult<Option<hamza_core::ipc::FileReportView>> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(AppCore::pick_folder(&message));
    })
    .map_err(internal)?;
    let picked = tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(internal)?
        .map_err(internal)?;
    let Some(path) = ipc(picked)? else {
        return Ok(None);
    };
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.files_scan(&path))
        .await
        .map_err(internal)
        .and_then(ipc)
        .map(Some)
}

/// Scan a folder again (after a removal).
#[tauri::command]
async fn files_scan(
    core: State<'_, AppCore>,
    path: String,
) -> IpcResult<hamza_core::ipc::FileReportView> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.files_scan(std::path::Path::new(&path)))
        .await
        .map_err(internal)
        .and_then(ipc)
}

/// Move one duplicate copy to the Trash after the owner confirmed (an identical copy stays).
#[tauri::command]
async fn files_trash_duplicate(
    core: State<'_, AppCore>,
    remove: String,
    keep: String,
    hash: String,
) -> IpcResult<()> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.files_trash_duplicate(
            std::path::Path::new(&remove),
            std::path::Path::new(&keep),
            &hash,
        )
    })
    .await
    .map_err(internal)
    .and_then(ipc)
}

/// Make a GIF from a picked video into ~/Movies/HAMZA.
#[tauri::command]
async fn media_gif(
    core: State<'_, AppCore>,
    path: String,
    request: GifRequest,
) -> IpcResult<MediaResultView> {
    ipc(core.media_gif(std::path::Path::new(&path), &request).await)
}

/// Even out loudness into a new m4a/mp3/wav file in ~/Movies/HAMZA.
#[tauri::command]
async fn media_normalize(
    core: State<'_, AppCore>,
    path: String,
    format: String,
) -> IpcResult<MediaResultView> {
    ipc(core
        .media_normalize(std::path::Path::new(&path), &format)
        .await)
}

/// Transcribe a picked video/audio file part by part; progress on `on_progress`.
#[tauri::command]
async fn media_transcribe(
    core: State<'_, AppCore>,
    path: String,
    local_only: bool,
    add_track: bool,
    on_progress: Channel<TranscribeProgressView>,
) -> IpcResult<TranscriptFilesView> {
    ipc(core
        .media_transcribe(std::path::Path::new(&path), local_only, add_track, |p| {
            let _ = on_progress.send(p);
        })
        .await)
}

/// Stop the running transcript.
#[tauri::command]
fn media_transcribe_cancel(core: State<'_, AppCore>) -> bool {
    core.media_transcribe_cancel()
}

/// Show a Studio output in the Finder (only files in ~/Movies/HAMZA).
#[tauri::command]
fn media_reveal(core: State<'_, AppCore>, path: String) -> IpcResult<()> {
    let p = ipc(core.media_output_path(std::path::Path::new(&path)))?;
    let ok = std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(&p)
        .status()
        .map_err(|e| IpcError {
            code: "reveal_failed".into(),
            message: e.to_string(),
        })?
        .success();
    if ok {
        Ok(())
    } else {
        Err(IpcError {
            code: "reveal_failed".into(),
            message: "the Finder did not open".into(),
        })
    }
}

/// Read one public web page for the Research page (URL checks, no private networks, audited).
#[tauri::command]
async fn web_open(
    core: State<'_, AppCore>,
    url: String,
) -> IpcResult<hamza_core::ipc::WebPageView> {
    ipc(core.web_open(&url).await)
}

/// One Brave web search for the Research page (the owner's key from the Keychain; counted
/// against the monthly limit; audited).
#[tauri::command]
async fn web_search(
    core: State<'_, AppCore>,
    query: String,
) -> IpcResult<hamza_core::ipc::WebSearchView> {
    ipc(core.web_search(&query).await)
}

#[tauri::command]
fn web_search_status(core: State<'_, AppCore>) -> hamza_core::ipc::WebSearchStatusView {
    core.web_search_status()
}

/// Save the Brave Search key in the Keychain (never returned or logged).
#[tauri::command]
fn web_search_set_key(
    core: State<'_, AppCore>,
    key: String,
) -> IpcResult<hamza_core::ipc::WebSearchStatusView> {
    ipc(core.web_search_set_key(&key))
}

#[tauri::command]
fn web_search_remove_key(
    core: State<'_, AppCore>,
) -> IpcResult<hamza_core::ipc::WebSearchStatusView> {
    ipc(core.web_search_remove_key())
}

/// Open Brave's API dashboard (a compiled-in https address) in the default browser.
#[tauri::command]
fn web_search_open_key_page() -> IpcResult<()> {
    std::process::Command::new("/usr/bin/open")
        .arg(hamza_core::search::KEY_PAGE)
        .status()
        .ok()
        .filter(std::process::ExitStatus::success)
        .map(|_| ())
        .ok_or_else(|| IpcError {
            code: "open_failed".into(),
            message: "could not open the browser".into(),
        })
}

/// Open ~/Documents/HAMZA (where HAMZA saves the Word/Excel files it creates) in the Finder.
#[tauri::command]
fn documents_reveal(core: State<'_, AppCore>) -> IpcResult<()> {
    let dir = ipc(core.documents_output_dir())?;
    let ok = std::process::Command::new("/usr/bin/open")
        .arg(&dir)
        .status()
        .map_err(|e| IpcError {
            code: "reveal_failed".into(),
            message: e.to_string(),
        })?
        .success();
    if ok {
        Ok(())
    } else {
        Err(IpcError {
            code: "reveal_failed".into(),
            message: "the Finder did not open".into(),
        })
    }
}

/// Open one fixed System Settings privacy pane (the owner changes the permission there).
#[tauri::command]
fn permissions_open(pane: PrivacyPaneView) -> IpcResult<()> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg(AppCore::privacy_pane_url(pane))
        .status()
        .map_err(|e| IpcError {
            code: "open_failed".into(),
            message: e.to_string(),
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(IpcError {
            code: "open_failed".into(),
            message: "System Settings did not open".into(),
        })
    }
}

/// Running apps and the busiest processes; runs on a blocking thread (~0.3 s).
#[tauri::command]
async fn processes_list(core: State<'_, AppCore>) -> IpcResult<ProcessesView> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.processes())
        .await
        .map_err(|e| IpcError {
            code: "internal".into(),
            message: e.to_string(),
        })
        .and_then(ipc)
}

/// Politely ask one app to quit (like Cmd-Q) after the owner confirmed it in the UI.
#[tauri::command]
fn app_quit(core: State<'_, AppCore>, pid: u32, bundle_id: String) -> IpcResult<bool> {
    ipc(core.app_quit(pid, &bundle_id))
}

/// Sizes of Downloads, caches, logs and the Trash; runs on a blocking thread (a few seconds).
#[tauri::command]
async fn storage_scan(core: State<'_, AppCore>) -> IpcResult<Vec<StorageAreaView>> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.storage_scan())
        .await
        .map_err(|e| IpcError {
            code: "internal".into(),
            message: e.to_string(),
        })
}

/// Move one top-level item of a cleanable area to the Trash (the owner confirmed it in the UI).
#[tauri::command]
async fn storage_trash(core: State<'_, AppCore>, path: String) -> IpcResult<()> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.storage_trash(std::path::Path::new(&path)))
        .await
        .map_err(|e| IpcError {
            code: "internal".into(),
            message: e.to_string(),
        })
        .and_then(ipc)
}

/// One live Mac reading; runs on a blocking thread (it shells out to pmset/sysctl).
#[tauri::command]
async fn system_metrics(core: State<'_, AppCore>) -> IpcResult<MacMetricsView> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.system_metrics())
        .await
        .map_err(|e| IpcError {
            code: "metrics_unavailable".into(),
            message: e.to_string(),
        })
        .and_then(ipc)
}

#[tauri::command]
fn voice_ptt_start(core: State<'_, AppCore>) -> IpcResult<()> {
    ipc(core.voice_ptt_start())
}

/// Push-to-talk released: speech-to-text with the chosen model (refused in local-only mode
/// when that model is in the cloud).
#[tauri::command]
async fn voice_ptt_stop(core: State<'_, AppCore>, local_only: bool) -> IpcResult<TranscriptView> {
    let core = core.inner().clone();
    ipc(core.voice_ptt_stop(local_only).await)
}

#[tauri::command]
fn chat_cancel(core: State<'_, AppCore>, run_id: String) -> bool {
    core.chat_cancel(&run_id)
}

#[tauri::command]
fn chat_pause(core: State<'_, AppCore>, run_id: String, paused: bool) -> bool {
    core.chat_pause(&run_id, paused)
}

#[tauri::command]
fn chat_instruct(core: State<'_, AppCore>, run_id: String, text: String) -> IpcResult<bool> {
    ipc(core.chat_instruct(&run_id, &text))
}

#[tauri::command]
fn chat_reset(core: State<'_, AppCore>, conversation_id: String) -> IpcResult<()> {
    ipc(core.chat_reset(&conversation_id))
}

#[tauri::command]
fn approval_respond(
    core: State<'_, AppCore>,
    run_id: String,
    approval_id: String,
    approve: bool,
    always_allow: bool,
) -> bool {
    core.approval_respond(&run_id, &approval_id, approve, always_allow)
}

#[tauri::command]
async fn providers_list(core: State<'_, AppCore>) -> IpcResult<Vec<ProviderView>> {
    let core = core.inner().clone();
    ipc(core.providers_list().await)
}

/// The key goes straight to the Keychain; it is never returned or logged.
#[tauri::command]
fn provider_set_key(core: State<'_, AppCore>, provider_id: String, key: String) -> IpcResult<()> {
    ipc(core.provider_set_key(&provider_id, &key))
}

#[tauri::command]
fn provider_remove_key(core: State<'_, AppCore>, provider_id: String) -> IpcResult<()> {
    ipc(core.provider_remove_key(&provider_id))
}

#[tauri::command]
fn grants_list(core: State<'_, AppCore>) -> IpcResult<Vec<GrantView>> {
    ipc(core.grants_list())
}

#[tauri::command]
fn grant_revoke(core: State<'_, AppCore>, grant_id: i64) -> IpcResult<()> {
    ipc(core.grant_revoke(grant_id))
}

/// Open a built-in provider's official API-key page in the default browser. The URL comes
/// from the compiled-in registry (validated https), never from the frontend.
#[tauri::command]
fn provider_open_key_page(core: State<'_, AppCore>, provider_id: String) -> IpcResult<()> {
    let url = ipc(core.provider_key_url(&provider_id))?;
    std::process::Command::new("/usr/bin/open")
        .arg(&url)
        .status()
        .ok()
        .filter(std::process::ExitStatus::success)
        .map(|_| ())
        .ok_or_else(|| IpcError {
            code: "open_failed".into(),
            message: "could not open the browser".into(),
        })
}

#[tauri::command]
async fn provider_test(
    core: State<'_, AppCore>,
    provider_id: String,
) -> IpcResult<ProviderTestResult> {
    let core = core.inner().clone();
    ipc(core.provider_test(&provider_id).await)
}

#[tauri::command]
fn provider_set_budget(
    core: State<'_, AppCore>,
    provider_id: String,
    monthly_usd_micros: Option<u64>,
) -> IpcResult<()> {
    ipc(core.provider_set_budget(&provider_id, monthly_usd_micros))
}

#[tauri::command]
fn provider_set_enabled(
    core: State<'_, AppCore>,
    provider_id: String,
    enabled: bool,
) -> IpcResult<()> {
    ipc(core.provider_set_enabled(&provider_id, enabled))
}

#[tauri::command]
fn usage_recent(core: State<'_, AppCore>, limit: u32) -> IpcResult<Vec<UsageRowView>> {
    ipc(core.usage_recent(limit))
}

#[tauri::command]
fn tasks_recent(core: State<'_, AppCore>, limit: u32) -> IpcResult<Vec<TaskView>> {
    ipc(core.tasks_recent(limit))
}

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .manage(shell::Tray::default())
        .manage(shell::Summon::default())
        .manage(shell::UiState::default())
        .setup(|app| {
            let paths = app.path();
            let core = AppCore::open(&paths.app_data_dir()?, &paths.home_dir()?)?;
            // Reopen a mic the owner left on after the Mac wakes from sleep.
            core.watch_power();
            // Fires due reminders (macOS notification + the window, if open).
            core.watch_reminders();
            let labels = core.shell_tray_labels();
            let summon_key = core.shell_options().map(|o| o.summon).ok();
            app.manage(core);
            // The key that calls HAMZA from any app (registered from Rust only).
            app.handle()
                .plugin(tauri_plugin_global_shortcut::Builder::new().build())?;
            if let Some(key) = summon_key
                && let Err(e) = shell::set_summon_key(app.handle(), key)
            {
                eprintln!("hamza: call key not registered: {e}");
            }
            // The menu bar icon in the language the UI last used (built later by the UI on the
            // very first start).
            if let Some(labels) = labels
                && let Err(e) = shell::set_tray(app.handle(), &labels)
            {
                eprintln!("hamza: menu bar icon not created: {e}");
            }
            // Started by the login item: stay in the menu bar, with no window in memory.
            if std::env::args().any(|a| a == hamza_core::shell::BACKGROUND_ARG) {
                if shell::has_tray(app.handle()) {
                    shell::release_main(app.handle());
                } else {
                    // The very first start: the hidden page still has to send the labels.
                    shell::hide_main(app.handle());
                    shell::release_when_idle(app.handle());
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps HAMZA in the menu bar when background mode is on.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
            {
                let app = window.app_handle();
                let background = app
                    .state::<AppCore>()
                    .shell_options()
                    .map(|o| o.background)
                    .unwrap_or(false);
                if background && shell::has_tray(app) {
                    // Hidden now; its memory is released once nothing needs it.
                    api.prevent_close();
                    shell::hide_main(app);
                    shell::release_when_idle(app);
                } else {
                    shell::stop_voice(&app.state::<AppCore>());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            capabilities,
            activity_list,
            audit_summary,
            chat_send,
            chat_cancel,
            chat_pause,
            chat_instruct,
            chat_reset,
            chat_warm,
            approval_respond,
            providers_list,
            provider_set_key,
            provider_remove_key,
            provider_test,
            provider_open_key_page,
            provider_set_budget,
            provider_set_enabled,
            usage_recent,
            tasks_recent,
            grants_list,
            grant_revoke,
            mic_start,
            mic_stop,
            voice_settings,
            voice_set_asr,
            voice_ptt_start,
            voice_ptt_stop,
            voice_set_tts,
            voice_speak,
            voice_speak_stop,
            voice_speak_append,
            system_metrics,
            apps_installed,
            files_pick,
            files_scan,
            files_trash_duplicate,
            media_pick,
            document_pick,
            document_open,
            documents_reveal,
            web_open,
            web_search,
            web_search_status,
            web_search_set_key,
            web_search_remove_key,
            web_search_open_key_page,
            media_gif,
            media_normalize,
            media_reveal,
            media_transcribe,
            media_transcribe_cancel,
            app_open,
            permissions_status,
            permissions_open,
            processes_list,
            app_quit,
            storage_scan,
            storage_trash,
            voice_listen_start,
            voice_listen_stop,
            memory_overview,
            memory_save,
            memory_delete,
            skills_list,
            skill_set_enabled,
            skill_save,
            skill_import,
            skill_delete,
            reminders_list,
            reminder_create,
            reminder_set_enabled,
            reminder_delete,
            reminders_watch,
            memory_set_options,
            routing_options,
            routing_set_free_only,
            shell_options,
            shell_set_background,
            shell_set_launch_at_login,
            shell_set_tray,
            shell_set_summon,
            summon_watch,
            ui_session_save,
            ui_session_load,
            ui_busy,
            voice_set_wake,
            memory_export
        ])
        .build(tauri::generate_context!())?
        .run(|app, event| match event {
            // The hidden window was released in background mode: stay in the menu bar.
            // `app.exit` (menu → Quit) carries a code and is never stopped.
            tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } => {
                let background = app
                    .state::<AppCore>()
                    .shell_options()
                    .map(|o| o.background)
                    .unwrap_or(false);
                if background && shell::has_tray(app) {
                    api.prevent_exit();
                }
            }
            // Dock icon clicked while the window is hidden or closed.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => {
                shell::show_main(app);
            }
            _ => {}
        });
    Ok(())
}
