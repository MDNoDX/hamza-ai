/**
 * The only place the UI talks to the Rust core. Every command here must also be listed in
 * `src-tauri/build.rs` (AppManifest) and allowed in `src-tauri/capabilities/main.json`.
 * Types come from Rust via ts-rs (`@hamza/ipc-types`).
 */
import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  AppInfo,
  VoiceChoiceView,
  VoiceModelView,
  AuditSummary,
  CapabilityView,
  ChatEventView,
  ChatRunSummary,
  ChatSendRequest,
  GrantView,
  IpcError,
  ListenEventView,
  MacMetricsView,
  MemoryKindView,
  MemoryOverviewView,
  MemorySaveRequest,
  SkillSaveRequest,
  SkillView,
  MemoryView,
  ReminderCreateRequest,
  ReminderFiredView,
  ReminderView,
  MicEventView,
  MicInfoView,
  ProviderTestResult,
  RoutingView,
  ShellView,
  SummonKeyView,
  StorageAreaView,
  ProcessesView,
  InstalledAppView,
  MediaInfoView,
  DocumentView,
  WebPageView,
  WebSearchStatusView,
  WebSearchView,
  MediaResultView,
  GifRequest,
  ActivityQueryView,
  FileReportView,
  ActivityView,
  TranscribeProgressView,
  TranscriptFilesView,
  PermissionsView,
  PrivacyPaneView,
  TrayLabels,
  SpeakView,
  SpeechEventView,
  ProviderView,
  TaskView,
  TranscriptView,
  UsageRowView,
  VoiceSettingsView,
} from "@hamza/ipc-types";

export type {
  AppInfo,
  VoiceChoiceView,
  VoiceModelView,
  AuditSummary,
  CapabilityView,
  ChatEventView,
  ChatRunSummary,
  ChatSendRequest,
  GrantView,
  IpcError,
  ListenEventView,
  MacMetricsView,
  MemoryKindView,
  MemoryOverviewView,
  MemorySaveRequest,
  SkillSaveRequest,
  SkillView,
  MemoryView,
  MicEventView,
  MicInfoView,
  ProviderTestResult,
  SpeakView,
  SpeechEventView,
  ProviderView,
  TaskView,
  TranscriptView,
  UsageRowView,
  VoiceSettingsView,
};

/** True when running inside the Tauri webview (false in a plain browser or tests). */
export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function isIpcError(error: unknown): error is IpcError {
  return (
    typeof error === "object" &&
    error !== null &&
    typeof (error as IpcError).message === "string" &&
    typeof (error as IpcError).code === "string"
  );
}

/** Error thrown by every command: `code` selects the localized text, `message` is detail only. */
function toError(error: unknown): Error & { code: string } {
  if (isIpcError(error)) return Object.assign(new Error(error.message), { code: error.code });
  const message = error instanceof Error ? error.message : String(error);
  return Object.assign(new Error(message), { code: "unknown" });
}

/** Commands that have been running for a while; the core keeps the closed window alive for them. */
let longCalls = 0;
const LONG_CALL_MS = 1000;
function longCall(delta: 1 | -1): void {
  const before = longCalls > 0;
  longCalls += delta;
  const busy = longCalls > 0;
  if (busy !== before) void invoke("ui_busy", { busy }).catch(() => undefined);
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  let long = false;
  const timer = setTimeout(() => {
    long = true;
    longCall(1);
  }, LONG_CALL_MS);
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toError(error);
  } finally {
    clearTimeout(timer);
    if (long) longCall(-1);
  }
}

/** Run one chat turn. Events arrive in order on `onEvent`; resolves when the run ends. */
function chatSend(request: ChatSendRequest, onEvent: (event: ChatEventView) => void): Promise<ChatRunSummary> {
  const channel = new Channel<ChatEventView>();
  channel.onmessage = onEvent;
  return call<ChatRunSummary>("chat_send", { request, onEvent: channel });
}

/** Open the native microphone; ~30 level events per second arrive on `onEvent` until `micStop`. */
function micStart(onEvent: (event: MicEventView) => void): Promise<MicInfoView> {
  const channel = new Channel<MicEventView>();
  channel.onmessage = onEvent;
  return call<MicInfoView>("mic_start", { onLevel: channel });
}

/** Read text aloud with the chosen model; playback events arrive on `onEvent`. */
/** Read `text` aloud. With `open`, more text follows through `voiceSpeakAppend` (a streaming reply). */
function voiceSpeak(
  text: string,
  localOnly: boolean,
  onEvent: (event: SpeechEventView) => void,
  open = false,
): Promise<SpeakView> {
  const channel = new Channel<SpeechEventView>();
  channel.onmessage = onEvent;
  return call<SpeakView>("voice_speak", { text, localOnly, open, onEvent: channel });
}

/** "Call HAMZA" from any app (the chosen key); resolves true when a call is already waiting. */
function summonWatch(onSummon: () => void): Promise<boolean> {
  const channel = new Channel<null>();
  channel.onmessage = () => onSummon();
  return call<boolean>("summon_watch", { onSummon: channel });
}

/** Receive reminders as they fire (the latest window's channel replaces the previous one). */
function remindersWatch(onFire: (event: ReminderFiredView) => void): Promise<null> {
  const channel = new Channel<ReminderFiredView>();
  channel.onmessage = onFire;
  return call<null>("reminders_watch", { onFire: channel });
}

/** `conversation`: a live conversation the owner opened; no wake phrase is needed. */
function voiceListenStart(
  localOnly: boolean,
  onEvent: (event: ListenEventView) => void,
  conversation = false,
): Promise<null> {
  const channel = new Channel<ListenEventView>();
  channel.onmessage = onEvent;
  return call<null>("voice_listen_start", { localOnly, conversation, onEvent: channel });
}

export const ipc = {
  appInfo: () => call<AppInfo>("app_info"),
  capabilities: () => call<CapabilityView[]>("capabilities"),
  auditSummary: () => call<AuditSummary>("audit_summary"),
  auditRestart: () => call<null>("audit_restart"),
  /** Activity history: audited actions filtered by group, time and text, 50 per page. */
  activityList: (query: ActivityQueryView) => call<ActivityView>("activity_list", { query }),
  chatSend,
  chatCancel: (runId: string) => call<boolean>("chat_cancel", { runId }),
  chatPause: (runId: string, paused: boolean) => call<boolean>("chat_pause", { runId, paused }),
  chatInstruct: (runId: string, text: string) => call<boolean>("chat_instruct", { runId, text }),
  /** Load the local model before a live conversation; false when a cloud model will answer. */
  chatWarm: (locale: string, localOnly: boolean) => call<boolean>("chat_warm", { locale, localOnly }),
  chatReset: (conversationId: string) => call<null>("chat_reset", { conversationId }),
  /** Answers only an approval of the given run. */
  approvalRespond: (runId: string, approvalId: string, approve: boolean, alwaysAllow: boolean) =>
    call<boolean>("approval_respond", { runId, approvalId, approve, alwaysAllow }),
  providersList: () => call<ProviderView[]>("providers_list"),
  /** The key goes to the Keychain and is never sent back to the UI. */
  providerSetKey: (providerId: string, key: string) => call<null>("provider_set_key", { providerId, key }),
  providerRemoveKey: (providerId: string) => call<null>("provider_remove_key", { providerId }),
  providerTest: (providerId: string) => call<ProviderTestResult>("provider_test", { providerId }),
  grantsList: () => call<GrantView[]>("grants_list"),
  micStart,
  micStop: () => call<boolean>("mic_stop"),
  voiceSettings: () => call<VoiceSettingsView>("voice_settings"),
  /** `null` turns speech-to-text off. */
  voiceSetAsr: (choice: VoiceChoiceView | null) => call<VoiceSettingsView>("voice_set_asr", { choice }),
  /** Push-to-talk pressed: the open mic starts keeping this clip in memory. */
  voicePttStart: () => call<null>("voice_ptt_start"),
  /** Push-to-talk released: the clip is turned into text by the chosen model. */
  voicePttStop: (localOnly: boolean) => call<TranscriptView>("voice_ptt_stop", { localOnly }),
  /** `null` turns read-aloud off. */
  voiceSetTts: (choice: VoiceChoiceView | null) => call<VoiceSettingsView>("voice_set_tts", { choice }),
  voiceSpeak,
  voiceSpeakStop: () => call<boolean>("voice_speak_stop"),
  /** More text for the open reading; `close` when the reply is complete. `false`: nothing open. */
  voiceSpeakAppend: (text: string, close: boolean) => call<boolean>("voice_speak_append", { text, close }),
  /** One live reading of CPU, memory, disk and battery (read-only). */
  systemMetrics: () => call<MacMetricsView>("system_metrics"),
  /** Apps in the Applications folders, sorted by name. */
  appsInstalled: () => call<InstalledAppView[]>("apps_installed"),
  /** macOS folder panel, then the biggest files and exact duplicates there; null on cancel. */
  filesPick: (message: string) => call<FileReportView | null>("files_pick", { message }),
  /** Scan a folder again. */
  filesScan: (path: string) => call<FileReportView>("files_scan", { path }),
  /** Move one duplicate copy to the Trash (an identical copy stays). */
  filesTrashDuplicate: (remove: string, keep: string, hash: string) =>
    call<null>("files_trash_duplicate", { remove, keep, hash }),
  /** macOS open panel, then the chosen file's media details; null when cancelled. */
  mediaPick: (message: string) => call<MediaInfoView | null>("media_pick", { message }),
  /** macOS open panel, then the chosen document's text; null when cancelled. */
  documentPick: (message: string) => call<DocumentView | null>("document_pick", { message }),
  /** Read a document's text again. */
  documentOpen: (path: string) => call<DocumentView>("document_open", { path }),
  documentsReveal: () => call<null>("documents_reveal"),
  webOpen: (url: string) => call<WebPageView>("web_open", { url }),
  webSearch: (query: string) => call<WebSearchView>("web_search", { query }),
  webSearchStatus: () => call<WebSearchStatusView>("web_search_status"),
  webSearchSetKey: (key: string) => call<WebSearchStatusView>("web_search_set_key", { key }),
  webSearchRemoveKey: () => call<WebSearchStatusView>("web_search_remove_key"),
  webSearchOpenKeyPage: () => call<null>("web_search_open_key_page"),
  /** Make a GIF from part of a video into ~/Movies/HAMZA. */
  mediaGif: (path: string, request: GifRequest) => call<MediaResultView>("media_gif", { path, request }),
  /** Even out loudness into a new audio file in ~/Movies/HAMZA. */
  mediaNormalize: (path: string, format: string) => call<MediaResultView>("media_normalize", { path, format }),
  /** Transcribe a picked file into SRT + text (+ subtitled MP4); progress per part. */
  mediaTranscribe: (path: string, localOnly: boolean, addTrack: boolean, onProgress: (p: TranscribeProgressView) => void) => {
    const channel = new Channel<TranscribeProgressView>();
    channel.onmessage = onProgress;
    return call<TranscriptFilesView>("media_transcribe", { path, localOnly, addTrack, onProgress: channel });
  },
  /** Stop the running transcript. */
  mediaTranscribeCancel: () => call<boolean>("media_transcribe_cancel"),
  /** Show a Studio file in the Finder. */
  mediaReveal: (path: string) => call<null>("media_reveal", { path }),
  /** Open one installed app. */
  appOpen: (bundleId: string) => call<null>("app_open", { bundleId }),
  /** macOS privacy permissions HAMZA can check without a prompt. */
  permissionsStatus: () => call<PermissionsView>("permissions_status"),
  /** Open one System Settings privacy pane. */
  permissionsOpen: (pane: PrivacyPaneView) => call<null>("permissions_open", { pane }),
  /** Running apps and the busiest processes (read-only). */
  processesList: () => call<ProcessesView>("processes_list"),
  /** Politely ask one app to quit (like Cmd-Q); `true` when the app accepted the request. */
  appQuit: (pid: number, bundleId: string) => call<boolean>("app_quit", { pid, bundleId }),
  /** Measure Downloads, caches, logs and the Trash (read-only, a few seconds). */
  storageScan: () => call<StorageAreaView[]>("storage_scan"),
  /** Move one top-level item of a cleanable area to the Trash (Finder can put it back). */
  storageTrash: (path: string) => call<null>("storage_trash", { path }),
  /** Hands-free: the end of each spoken turn is detected on the Mac; its text arrives as an event. */
  voiceListenStart,
  voiceListenStop: () => call<boolean>("voice_listen_stop"),
  /** What HAMZA remembers; `query` filters by words (prefix match). */
  memoryOverview: (query: string | null) => call<MemoryOverviewView>("memory_overview", { query }),
  /** Add (`id` null) or edit a memory; saving a suggestion approves it. Secrets are refused. */
  memorySave: (req: MemorySaveRequest) => call<MemoryView>("memory_save", { req }),
  /** Skills: own ones first, then the built-in ones; each change returns the new list. */
  skillsList: () => call<SkillView[]>("skills_list"),
  /** `hash`: of the text the owner saw; a file changed since then is refused. */
  skillSetEnabled: (name: string, enabled: boolean, hash: string) =>
    call<SkillView[]>("skill_set_enabled", { name, enabled, hash }),
  skillSave: (req: SkillSaveRequest) => call<SkillView[]>("skill_save", { req }),
  /** macOS open panel, then a copy that stays off until reviewed; null when cancelled. */
  skillImport: (message: string) => call<SkillView[] | null>("skill_import", { message }),
  skillDelete: (name: string) => call<SkillView[]>("skill_delete", { name }),
  memoryDelete: (id: number) => call<null>("memory_delete", { id }),
  remindersList: () => call<ReminderView[]>("reminders_list"),
  reminderCreate: (request: ReminderCreateRequest) => call<ReminderView>("reminder_create", { request }),
  reminderSetEnabled: (id: number, enabled: boolean) =>
    call<ReminderView>("reminder_set_enabled", { id, enabled }),
  reminderDelete: (id: number) => call<null>("reminder_delete", { id }),
  remindersWatch,
  summonWatch,
  uiSessionSave: (json: string) => call<null>("ui_session_save", { json }),
  uiSessionLoad: () => call<string | null>("ui_session_load"),
  shellSetSummon: (key: SummonKeyView) => call<ShellView>("shell_set_summon", { key }),
  voiceSetWake: (on: boolean) => call<VoiceSettingsView>("voice_set_wake", { on }),
  memorySetOptions: (enabled: boolean, cloud: boolean) =>
    call<MemoryOverviewView>("memory_set_options", { enabled, cloud }),
  /** Writes a new JSON file to ~/Downloads; returns its path. */
  memoryExport: () => call<string>("memory_export"),
  grantRevoke: (grantId: number) => call<null>("grant_revoke", { grantId }),
  /** Opens the built-in provider's official API-key page in the default browser (URL from the core registry). */
  providerOpenKeyPage: (providerId: string) => call<null>("provider_open_key_page", { providerId }),
  providerSetBudget: (providerId: string, monthlyUsdMicros: number | null) =>
    call<null>("provider_set_budget", { providerId, monthlyUsdMicros }),
  providerSetEnabled: (providerId: string, enabled: boolean) =>
    call<null>("provider_set_enabled", { providerId, enabled }),
  routingOptions: () => call<RoutingView>("routing_options"),
  shellOptions: () => call<ShellView>("shell_options"),
  /** On: closing the window keeps HAMZA in the menu bar. */
  shellSetBackground: (on: boolean) => call<ShellView>("shell_set_background", { on }),
  /** On: a per-user login item starts HAMZA hidden at login (installed app only). */
  shellSetLaunchAtLogin: (on: boolean) => call<ShellView>("shell_set_launch_at_login", { on }),
  /** Creates or relabels the menu bar icon. */
  shellSetTray: (labels: TrayLabels) => call<null>("shell_set_tray", { labels }),
  /** On: automatic routing uses only free models (local, free tiers). */
  routingSetFreeOnly: (on: boolean) => call<RoutingView>("routing_set_free_only", { on }),
  usageRecent: (limit: number) => call<UsageRowView[]>("usage_recent", { limit }),
  tasksRecent: (limit: number) => call<TaskView[]>("tasks_recent", { limit }),
};
