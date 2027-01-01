//! HAMZA core: owns the database, capability registry, policy engine, audit log, provider
//! service and agent runs. The Tauri shell is a thin wrapper around [`AppCore`].

mod apps;
mod chat;
mod documents;
mod files;
mod grants;
mod host;
mod instant;
pub mod ipc;
pub mod keychain;
#[cfg(target_os = "macos")]
mod keychain_macos;
#[cfg(windows)]
mod keychain_windows;
mod ledger;
mod media;
mod memory;
mod providers;
pub mod reminders;
pub mod search;
pub mod shell;
mod skills;
pub mod storage;
mod voice;
pub mod wake;
mod web;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use hamza_agent::ToolRegistry;
use hamza_agent::tools::{
    AppOpenTool, AppQuitTool, AppsInstalledTool, AppsListTool, AudioNormalizeTool,
    DocumentCreateTool, DocumentReadTool, FilesFindTool, GifMakeTool, MediaInfoTool,
    MemoryRememberTool, NotesCreateTool, ReminderCreateTool, StorageScanTool, StorageTrashTool,
    SystemMetricsTool, SystemTimeTool, WebFetchTool, WebSearchTool,
};
use hamza_audit::{
    Anchor, AnchorStore, AnchorUpdate, AnchoredChainStatus, AuditDecision, AuditEntry, AuditError,
    AuditLog,
};
use hamza_db::Database;
use hamza_policy::{PathGuard, PolicyEngine, RiskLevel};
use hamza_tools::{
    CLOUD_PROVIDER, CapabilityRegistry, CapabilityStatus, Dependency, DependencyProbe, LOCAL_MODEL,
    NetworkNeed, RegistryError, SystemProbe,
};
use thiserror::Error;

use crate::chat::ChatState;
use crate::ipc::{
    AppInfo, AuditRecordView, AuditSummary, CapabilityStatusView, CapabilityView, ChainView,
    DependencyView, IpcError, NetworkNeedView, RiskLevelView,
};
use crate::keychain::{SecretAnchorStore, SecretStore, system_store};
use crate::providers::{ProviderService, ProviderSettings};
pub use crate::voice::{DetectorFactory, ListenSink, MicSink, SpeechSink};

pub use crate::chat::EventSink;

/// Opens web pages, folders and settings pages with the system's own opener.
pub use hamza_policy::redact_secrets;
pub use hamza_system::alert;

pub mod launch {
    pub use hamza_system::SystemError;
    pub use hamza_system::launch::{open_path, open_url, reveal};
}

pub const APP_NAME: &str = "HAMZA";
pub const DB_FILE: &str = "hamza.db";
/// Folder (inside the data dir) where tools may write, e.g. `workspace/notes`.
pub const WORKSPACE_DIR: &str = "workspace";
/// Non-secret marker: set once the audit chain has been anchored in the Keychain, so a later
/// missing anchor is reported as suspicious instead of silently re-initialized (K12).
const ANCHORED_SINCE_SETTING: &str = "audit.anchored_since";
/// Recorded when a start finds the audit log damaged or unlike its anchor.
const INTEGRITY_CAPABILITY: &str = "core.audit_integrity";

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("could not prepare data directory {path}: {source}")]
    DataDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Db(#[from] hamza_db::DbError),
    #[error(transparent)]
    Sqlite(#[from] hamza_db::rusqlite::Error),
    #[error(transparent)]
    Audit(#[from] hamza_audit::AuditError),
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error(transparent)]
    Providers(#[from] hamza_providers::RegistryError),
    #[error(transparent)]
    Tools(#[from] hamza_agent::RegistryError),
    #[error(transparent)]
    Keychain(#[from] keychain::KeychainError),
    /// A typed, user-facing failure (`code` is the UI's `errors.<code>` key).
    #[error("{code}: {message}")]
    Coded { code: &'static str, message: String },
    #[error("internal lock poisoned")]
    Poisoned,
}

impl CoreError {
    pub fn coded(code: &'static str, message: impl Into<String>) -> Self {
        CoreError::Coded {
            code,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            CoreError::Coded { code, .. } => code,
            CoreError::Keychain(_) => "keychain",
            _ => "internal",
        }
    }
}

impl From<CoreError> for IpcError {
    fn from(e: CoreError) -> Self {
        IpcError {
            code: e.code().into(),
            message: redact_secrets(&e.to_string()).into_owned(),
        }
    }
}

/// Shared state behind [`AppCore`] (also used by agent hosts running on other tasks). Its
/// fields are private; it is public only because `AppCore` derefs to it.
pub struct Inner {
    db: Mutex<Database>,
    registry: CapabilityRegistry,
    policy: Arc<PolicyEngine>,
    probe: SystemProbe,
    data_dir: PathBuf,
    /// The user's home folder (memory export goes to ~/Downloads).
    home: PathBuf,
    secrets: Arc<dyn SecretStore>,
    anchors: Box<dyn AnchorStore>,
    providers: ProviderService,
    tools: Arc<ToolRegistry>,
    chat: ChatState,
    /// Last verified audit head, when the last full check ran and SQLite's `data_version`
    /// at that time (K18).
    integrity_cache: Mutex<Option<IntegrityCache>>,
    voice: voice::VoiceState,
    /// `None` only if the OS refused system readings at startup.
    metrics: Option<Arc<hamza_system::MetricsReader>>,
    /// `None` only if the OS refused the process list at startup.
    process_reader: Option<Arc<hamza_system::processes::ProcessReader>>,
    /// Cancels the running video transcript, if any.
    media_cancel: Mutex<Option<tokio_util::sync::CancellationToken>>,
    /// Brave key and the monthly search count (shared with the `web_search` tool).
    search: Arc<search::CoreSearchAccount>,
    /// Where fired reminders go, and whether the watcher thread runs.
    reminders: reminders::ReminderState,
}

#[derive(Debug, Clone)]
struct IntegrityCache {
    head: Anchor,
    full_at: std::time::Instant,
    data_version: i64,
}

/// Live integrity checks re-verify only new records; a full check runs at least this often.
const FULL_INTEGRITY_INTERVAL: std::time::Duration = std::time::Duration::from_secs(300);

/// The application core. Cheap to clone (shared state).
#[derive(Clone)]
pub struct AppCore {
    inner: Arc<Inner>,
}

impl std::ops::Deref for AppCore {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.inner
    }
}

impl AppCore {
    /// Open HAMZA's state in `data_dir` (created with mode 0700 if missing), using the system's
    /// secret store (macOS Keychain, Windows Credential Manager) for secrets and the audit anchor, and record the start in the audit log.
    pub fn open(data_dir: &Path, home: &Path) -> Result<Self, CoreError> {
        Self::open_with(data_dir, home, system_store())
    }

    /// Like [`AppCore::open`] with an explicit secret store (tests use `MemorySecretStore`).
    pub fn open_with(
        data_dir: &Path,
        home: &Path,
        secrets: Arc<dyn SecretStore>,
    ) -> Result<Self, CoreError> {
        create_private_dir(data_dir)?;
        let workspace = data_dir.join(WORKSPACE_DIR);
        create_private_dir(&workspace)?;
        let db = Database::open(&data_dir.join(DB_FILE))?;
        let recovered = hamza_tasks::TaskStore::new(db.conn())
            .recover_interrupted()
            .map_err(|e| CoreError::coded("internal", e.to_string()))?;
        let custom = providers::load_custom_entries(db.conn())?;
        // Tools may write only inside the workspace; the rest of HAMZA's data dir (database,
        // WAL) is a protected root for them.
        let guard = PathGuard::system_defaults(home)
            .protect(data_dir)
            .except(&workspace);
        let mut tools = ToolRegistry::new();
        tools.register(Arc::new(SystemTimeTool::new(
            APP_NAME,
            env!("CARGO_PKG_VERSION"),
        )))?;
        tools.register(Arc::new(NotesCreateTool::new(workspace.join("notes"))))?;
        tools.register(Arc::new(MemoryRememberTool::new(data_dir.join(DB_FILE))))?;
        tools.register(Arc::new(ReminderCreateTool::new(data_dir.join(DB_FILE))))?;
        tools.register(Arc::new(StorageScanTool::new(home)))?;
        tools.register(Arc::new(StorageTrashTool::new(home)))?;
        let metrics = hamza_system::MetricsReader::new().ok().map(Arc::new);
        let process_reader = hamza_system::processes::ProcessReader::new()
            .ok()
            .map(Arc::new);
        if let Some(reader) = &process_reader {
            tools.register(Arc::new(AppsListTool::new(reader.clone())))?;
        }
        tools.register(Arc::new(AppQuitTool::new()))?;
        tools.register(Arc::new(AppsInstalledTool::new(home)))?;
        tools.register(Arc::new(AppOpenTool::new(home)))?;
        tools.register(Arc::new(FilesFindTool::new()))?;
        tools.register(Arc::new(DocumentReadTool::new()))?;
        tools.register(Arc::new(MediaInfoTool::new()))?;
        tools.register(Arc::new(GifMakeTool::new(home)))?;
        tools.register(Arc::new(DocumentCreateTool::new(home)))?;
        tools.register(Arc::new(WebFetchTool::new(hamza_web::Fetcher::new())))?;
        let search = Arc::new(search::CoreSearchAccount::new(secrets.clone(), data_dir));
        tools.register(Arc::new(WebSearchTool::new(
            search.clone(),
            hamza_web::BraveSearch::new(),
        )))?;
        tools.register(Arc::new(AudioNormalizeTool::new(home)))?;
        if let Some(reader) = &metrics {
            tools.register(Arc::new(SystemMetricsTool::new(reader.clone())))?;
        }
        let core = Self {
            inner: Arc::new(Inner {
                db: Mutex::new(db),
                registry: CapabilityRegistry::with_builtins()?,
                policy: Arc::new(PolicyEngine::new(guard)),
                probe: SystemProbe::from_env(),
                data_dir: data_dir.to_path_buf(),
                home: home.to_path_buf(),
                anchors: Box::new(SecretAnchorStore::new(secrets.clone())),
                secrets,
                providers: ProviderService::new(custom)?,
                tools: Arc::new(tools),
                chat: ChatState::default(),
                integrity_cache: Mutex::new(None),
                voice: voice::VoiceState::default(),
                metrics,
                process_reader,
                media_cancel: Mutex::new(None),
                search,
                reminders: reminders::ReminderState::default(),
            }),
        };
        let integrity = core.startup_integrity()?;
        if integrity != ChainView::Valid {
            core.record(AuditEntry {
                ts: hamza_db::now_unix(),
                task_id: None,
                actor: "hamza-core".into(),
                capability: INTEGRITY_CAPABILITY.into(),
                targets: vec![],
                risk: RiskLevel::ReadOnly.as_str().into(),
                decision: AuditDecision::Auto,
                approved_by: None,
                outcome: format!("integrity check failed: {integrity:?}"),
                detail: None,
            })?;
        }
        core.record(AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "hamza-core".into(),
            capability: "core.start".into(),
            targets: vec![],
            risk: RiskLevel::ReadOnly.as_str().into(),
            decision: AuditDecision::Auto,
            approved_by: None,
            outcome: format!(
                "started {APP_NAME} {}; recovered {} interrupted task(s)",
                env!("CARGO_PKG_VERSION"),
                recovered.tasks_failed.len()
            ),
            detail: None,
        })?;
        Ok(core)
    }

    pub(crate) fn shared(&self) -> Arc<Inner> {
        self.inner.clone()
    }

    pub fn app_info(&self) -> Result<AppInfo, CoreError> {
        let db = self.db()?;
        Ok(AppInfo {
            name: APP_NAME.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            schema_version: db.schema_version()?,
            journal_mode: db.journal_mode()?,
            fts5: hamza_db::fts5_available(db.conn())?,
            data_dir: self.data_dir.display().to_string(),
        })
    }

    /// Capability statuses. Re-checks local runtimes first so "Local chat" is only Available
    /// when Ollama really answers with an installed model.
    pub async fn capabilities(&self) -> Vec<CapabilityView> {
        self.providers.refresh_local().await;
        self.capabilities_cached()
    }

    /// Capability statuses from the last local-runtime check (no network).
    pub fn capabilities_cached(&self) -> Vec<CapabilityView> {
        let settings = self.provider_settings().unwrap_or_default();
        let probe = CoreProbe {
            system: &self.probe,
            cloud_key: self.providers.any_cloud_key(&*self.secrets, &settings),
            local_ready: self.providers.local_ready(),
            core: self,
        };
        self.registry
            .statuses(&probe)
            .into_iter()
            .map(|(cap, status)| CapabilityView {
                id: cap.id.clone(),
                title: cap.title.clone(),
                description: cap.description.clone(),
                risk: risk_view(cap.risk),
                network: match cap.network {
                    NetworkNeed::Offline => NetworkNeedView::Offline,
                    NetworkNeed::Optional => NetworkNeedView::Optional,
                    NetworkNeed::Required => NetworkNeedView::Required,
                },
                status: status_view(status),
            })
            .collect()
    }

    /// One live reading of CPU, memory, pressure, disk and battery. Blocks briefly (pmset,
    /// sysctl): call it off the UI thread. Not audited: it is the user's own read-only view;
    /// the agent's `system_metrics` tool goes through the policy gate and the audit log.
    pub fn system_metrics(&self) -> Result<ipc::MacMetricsView, CoreError> {
        let reader = self
            .metrics
            .as_ref()
            .ok_or_else(|| CoreError::coded("metrics_unavailable", "system readings refused"))?;
        reader
            .read()
            .map(Into::into)
            .map_err(|e| CoreError::coded("metrics_unavailable", e.to_string()))
    }

    /// The activity history: audited actions filtered by group, time and text. Read-only.
    pub fn activity(&self, q: &ipc::ActivityQueryView) -> Result<ipc::ActivityView, CoreError> {
        use ipc::ActivityGroupView as G;
        const PAGE: u32 = 50;
        let prefixes: &[&str] = match q.group {
            G::All => &[],
            G::Mac => &["mac.", "system.", "storage.", "fs."],
            G::Studio => &["media.", "audio.", "video.", "image.", "documents."],
            G::Voice => &["voice."],
            G::Memory => &["memory."],
        };
        let db = self.db()?;
        let rows = AuditLog::new(db.conn()).search(&hamza_audit::AuditQuery {
            before_seq: q.before_seq,
            since_ts: q.since_ts,
            capability_prefixes: prefixes.iter().map(|p| (*p).to_owned()).collect(),
            text: q.text.as_ref().map(|t| t.chars().take(200).collect()),
            limit: PAGE + 1,
        })?;
        let more = rows.len() > PAGE as usize;
        Ok(ipc::ActivityView {
            items: rows
                .into_iter()
                .take(PAGE as usize)
                .map(|r| ipc::ActivityItemView {
                    seq: r.seq,
                    ts: r.ts,
                    actor: r.actor,
                    capability: r.capability,
                    targets: r.targets,
                    risk: r.risk,
                    decision: r.decision,
                    outcome: r.outcome,
                })
                .collect(),
            more,
        })
    }

    pub fn audit_summary(&self, recent: u32) -> Result<AuditSummary, CoreError> {
        let chain = self.integrity()?;
        let can_restart = self.is_new_installation(&chain)?;
        let db = self.db()?;
        let log = AuditLog::new(db.conn());
        Ok(AuditSummary {
            records: log.count()?,
            chain,
            can_restart,
            recent: log
                .recent(recent)?
                .into_iter()
                .map(|r| AuditRecordView {
                    seq: r.seq,
                    ts: r.ts,
                    capability: r.capability,
                    risk: r.risk,
                    decision: r.decision,
                    outcome: r.outcome,
                })
                .collect(),
        })
    }
}

impl AppCore {
    /// The owner confirmed that HAMZA was installed again after its data was removed: this log
    /// becomes the anchored one. Refused for a log that was in use before (cut, rolled back or
    /// edited), which stays blocked.
    pub fn audit_restart(&self) -> Result<(), CoreError> {
        let chain = self.integrity()?;
        if !self.is_new_installation(&chain)? {
            return Err(CoreError::coded(
                "audit_not_new",
                "this audit log was in use before and cannot be started again",
            ));
        }
        {
            let db = self.db()?;
            let status = AuditLog::new(db.conn()).adopt_anchor(&*self.anchors)?;
            if !status.is_valid() {
                return Err(CoreError::coded(
                    "audit_not_new",
                    "the audit chain is damaged",
                ));
            }
            db.set_setting(ANCHORED_SINCE_SETTING, &hamza_db::now_unix().to_string())?;
        }
        self.record(AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: "core.audit_restart".into(),
            targets: vec![],
            risk: RiskLevel::HighImpact.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome: format!("new audit log started; the earlier one is missing ({chain:?})"),
            detail: None,
        })
    }
}

impl Inner {
    /// True when the Keychain anchor names a log this database never was, as after removing the
    /// app's data and installing HAMZA again: it was never anchored itself, its very first record
    /// is the failed check of such a start (a log that was in use begins with `core.start`), and
    /// it never held a permission, not even a revoked one.
    fn is_new_installation(&self, chain: &ChainView) -> Result<bool, CoreError> {
        if !matches!(
            chain,
            ChainView::Truncated { .. } | ChainView::AnchorMismatch { .. }
        ) {
            return Ok(false);
        }
        let db = self.db()?;
        let born_blocked: bool = db.conn().query_row(
            "SELECT EXISTS (SELECT 1 FROM audit_log WHERE seq = 1 AND capability = ?1)
                AND NOT EXISTS (SELECT 1 FROM grants)",
            [INTEGRITY_CAPABILITY],
            |r| r.get(0),
        )?;
        Ok(born_blocked && db.get_setting(ANCHORED_SINCE_SETTING)?.is_none())
    }

    /// Verify the audit chain against the Keychain anchor at startup. A never-anchored log is
    /// anchored once (first run after upgrade); every other problem is reported, never repaired.
    fn startup_integrity(&self) -> Result<ChainView, CoreError> {
        let db = self.db()?;
        let log = AuditLog::new(db.conn());
        let anchored_before = db.get_setting(ANCHORED_SINCE_SETTING)?.is_some();
        let status = match log.verify_chain_anchored(&*self.anchors) {
            Ok(AnchoredChainStatus::Unanchored { .. }) if !anchored_before => {
                match log.initialize_anchor(&*self.anchors) {
                    Ok(s) => s,
                    Err(AuditError::Anchor(_)) => return Ok(ChainView::AnchorUnavailable),
                    Err(e) => return Err(e.into()),
                }
            }
            Ok(s) => s,
            Err(AuditError::Anchor(_)) => return Ok(ChainView::AnchorUnavailable),
            Err(e) => return Err(e.into()),
        };
        if status.is_valid() && !anchored_before {
            db.set_setting(ANCHORED_SINCE_SETTING, &hamza_db::now_unix().to_string())?;
        }
        Ok(chain_view(&status))
    }

    /// Current audit integrity (hash chain + Keychain anchor).
    pub fn integrity(&self) -> Result<ChainView, CoreError> {
        let db = self.db()?;
        Ok(
            match AuditLog::new(db.conn()).verify_chain_anchored(&*self.anchors) {
                Ok(s) => chain_view(&s),
                Err(AuditError::Anchor(_)) => ChainView::AnchorUnavailable,
                Err(e) => return Err(e.into()),
            },
        )
    }

    /// Integrity for the per-tool-call gate (P-21), without an O(n) scan on every call (K18).
    ///
    /// A full check runs at startup, at least every [`FULL_INTEGRITY_INTERVAL`], and whenever
    /// SQLite's `data_version` changed, i.e. another connection or process wrote to the
    /// database (HAMZA writes only through this connection, which does not change it). In
    /// between, only records after the last verified head are re-verified. Approvals and grant
    /// creation use [`Inner::integrity`] (always full).
    pub(crate) fn integrity_live(&self) -> Result<ChainView, CoreError> {
        let mut cache = self
            .integrity_cache
            .lock()
            .map_err(|_| CoreError::Poisoned)?;
        let db = self.db()?;
        let data_version: i64 = db
            .conn()
            .query_row("PRAGMA data_version", [], |r| r.get(0))?;
        let since = cache
            .as_ref()
            .filter(|c| {
                c.full_at.elapsed() < FULL_INTEGRITY_INTERVAL && c.data_version == data_version
            })
            .cloned();
        let result = AuditLog::new(db.conn())
            .verify_chain_anchored_since(&*self.anchors, since.as_ref().map(|c| &c.head));
        let (status, head) = match result {
            Ok(r) => r,
            Err(AuditError::Anchor(_)) => {
                *cache = None;
                return Ok(ChainView::AnchorUnavailable);
            }
            Err(e) => {
                *cache = None;
                return Err(e.into());
            }
        };
        *cache = head.map(|head| IntegrityCache {
            head,
            full_at: since
                .as_ref()
                .map_or_else(std::time::Instant::now, |c| c.full_at),
            data_version,
        });
        Ok(chain_view(&status))
    }

    /// Redact and append an audit entry. The only write path to the audit log.
    pub(crate) fn record(&self, mut entry: AuditEntry) -> Result<(), CoreError> {
        let r = |s: &str| redact_secrets(s).into_owned();
        entry.outcome = r(&entry.outcome);
        entry.detail = entry.detail.as_deref().map(r);
        entry.targets = entry.targets.iter().map(|t| r(t)).collect();
        let db = self.db()?;
        let appended = AuditLog::new(db.conn()).append_anchored(&entry, &*self.anchors)?;
        match appended.anchor {
            AnchorUpdate::Advanced => {}
            // The record is kept either way; the integrity status reports the problem.
            AnchorUpdate::Withheld => {
                eprintln!("hamza: audit anchor withheld (chain inconsistent)")
            }
            AnchorUpdate::Failed(e) => eprintln!("hamza: audit anchor not updated: {e}"),
        }
        Ok(())
    }

    pub(crate) fn db(&self) -> Result<MutexGuard<'_, Database>, CoreError> {
        self.db.lock().map_err(|_| CoreError::Poisoned)
    }

    pub(crate) fn provider_settings(
        &self,
    ) -> Result<BTreeMap<String, ProviderSettings>, CoreError> {
        Ok(providers::load_settings(self.db()?.conn())?)
    }
}

/// Dependency probe with the core's knowledge: Keychain keys and local runtimes.
struct CoreProbe<'a> {
    system: &'a SystemProbe,
    cloud_key: bool,
    local_ready: bool,
    core: &'a Inner,
}

impl DependencyProbe for CoreProbe<'_> {
    fn is_satisfied(&self, dep: &Dependency) -> bool {
        match dep {
            Dependency::ApiKey { provider } if provider == CLOUD_PROVIDER => self.cloud_key,
            Dependency::ApiKey { provider } => self
                .core
                .providers
                .key_present(provider, &*self.core.secrets),
            Dependency::Model { id } if id == LOCAL_MODEL => self.local_ready,
            other => self.system.is_satisfied(other),
        }
    }
}

fn chain_view(s: &AnchoredChainStatus) -> ChainView {
    match *s {
        AnchoredChainStatus::Valid { .. } => ChainView::Valid,
        AnchoredChainStatus::Broken { at_seq } => ChainView::Broken { at_seq },
        AnchoredChainStatus::Truncated {
            anchored_seq,
            last_seq,
        } => ChainView::Truncated {
            anchored_seq,
            last_seq,
        },
        AnchoredChainStatus::AnchorMismatch { at_seq } => ChainView::AnchorMismatch { at_seq },
        // Startup anchors a never-anchored log, so an unanchored log here means the anchor
        // was lost (or anchoring failed) — never "fine".
        AnchoredChainStatus::Unanchored { records } => ChainView::AnchorMissing { records },
    }
}

fn risk_view(r: RiskLevel) -> RiskLevelView {
    match r {
        RiskLevel::ReadOnly => RiskLevelView::ReadOnly,
        RiskLevel::Low => RiskLevelView::Low,
        RiskLevel::Modifying => RiskLevelView::Modifying,
        RiskLevel::HighImpact => RiskLevelView::HighImpact,
    }
}

fn status_view(s: CapabilityStatus) -> CapabilityStatusView {
    use hamza_tools::Dependency as D;
    let labels = |deps: Vec<D>| {
        deps.into_iter()
            .map(|d| match d {
                D::Binary { name } => DependencyView::Binary { name },
                D::ApiKey { provider } => DependencyView::ApiKey { provider },
                D::Worker { name } => DependencyView::Worker { name },
                D::Permission { name } => DependencyView::Permission { name },
                D::Model { id } => DependencyView::Model { id },
            })
            .collect()
    };
    match s {
        CapabilityStatus::Available => CapabilityStatusView::Available,
        CapabilityStatus::Missing { missing } => CapabilityStatusView::Missing {
            missing: labels(missing),
        },
        CapabilityStatus::Planned { phase, missing } => CapabilityStatusView::Planned {
            phase,
            missing: labels(missing),
        },
        CapabilityStatus::Blocked { reason } => CapabilityStatusView::Blocked { reason },
    }
}

/// On Windows the folder is inside the user's AppData, which only that user (and
/// administrators) can open.
#[cfg(not(unix))]
fn create_private_dir(dir: &Path) -> Result<(), CoreError> {
    std::fs::create_dir_all(dir).map_err(|source| CoreError::DataDir {
        path: dir.to_path_buf(),
        source,
    })
}

#[cfg(unix)]
fn create_private_dir(dir: &Path) -> Result<(), CoreError> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let err = |source| CoreError::DataDir {
        path: dir.to_path_buf(),
        source,
    };
    if !dir.exists() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(err)?;
    }
    // Tighten an existing directory too; never loosen.
    let mode = std::fs::metadata(dir).map_err(err)?.permissions().mode();
    if mode & 0o077 != 0 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode & 0o700))
            .map_err(err)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keychain::MemorySecretStore;

    fn open_test(data: &Path, home: &Path) -> AppCore {
        AppCore::open_with(data, home, Arc::new(MemorySecretStore::new())).unwrap()
    }

    #[test]
    fn open_creates_private_dir_migrates_and_audits_start() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("ai.hamza.desktop");
        let core = open_test(&data, tmp.path());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&data).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }

        let info = core.app_info().unwrap();
        assert_eq!(info.name, "HAMZA");
        assert_eq!(info.schema_version, hamza_db::latest_version());
        assert_eq!(info.journal_mode.to_lowercase(), "wal");
        assert!(info.fts5);

        let audit = core.audit_summary(10).unwrap();
        assert_eq!(audit.records, 1);
        assert_eq!(audit.chain, ChainView::Valid);
        assert_eq!(audit.recent[0].capability, "core.start");
    }

    #[test]
    fn each_start_appends_to_the_same_chain() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("d");
        let secrets: Arc<dyn SecretStore> = Arc::new(MemorySecretStore::new());
        drop(AppCore::open_with(&data, tmp.path(), secrets.clone()).unwrap());
        let core = AppCore::open_with(&data, tmp.path(), secrets.clone()).unwrap();
        let audit = core.audit_summary(10).unwrap();
        assert_eq!(audit.records, 2);
        assert_eq!(audit.chain, ChainView::Valid);
    }

    #[test]
    fn activity_history_filters_by_group_time_and_text_and_pages() {
        use crate::ipc::{ActivityGroupView, ActivityQueryView};
        let tmp = tempfile::tempdir().unwrap();
        let core = open_test(&tmp.path().join("d"), tmp.path());
        for n in 0..60 {
            let (cap, outcome) = if n % 2 == 0 {
                ("media.gif", "created")
            } else {
                ("mac.open", "opened")
            };
            core.record(AuditEntry {
                ts: 1_800_000_000 + n,
                task_id: None,
                actor: "user".into(),
                capability: cap.into(),
                targets: vec![format!("/Users/me/Movies/clip-{n}.mov")],
                risk: RiskLevel::Low.as_str().into(),
                decision: hamza_audit::AuditDecision::Approved,
                approved_by: Some("user".into()),
                outcome: outcome.into(),
                detail: None,
            })
            .unwrap();
        }
        let q = |group, since_ts, text: Option<&str>, before_seq| ActivityQueryView {
            group,
            since_ts,
            text: text.map(str::to_owned),
            before_seq,
        };
        let all = core
            .activity(&q(ActivityGroupView::All, None, None, None))
            .unwrap();
        assert_eq!(all.items.len(), 50);
        assert!(all.more);
        let rest = core
            .activity(&q(
                ActivityGroupView::All,
                None,
                None,
                Some(all.items[49].seq),
            ))
            .unwrap();
        assert!(!rest.more);
        assert!(rest.items.iter().all(|i| i.seq < all.items[49].seq));
        let studio = core
            .activity(&q(ActivityGroupView::Studio, None, None, None))
            .unwrap();
        assert_eq!(studio.items.len(), 30);
        assert!(studio.items.iter().all(|i| i.capability == "media.gif"));
        let mac = core
            .activity(&q(ActivityGroupView::Mac, Some(1_800_000_050), None, None))
            .unwrap();
        assert_eq!(mac.items.len(), 5);
        let hit = core
            .activity(&q(ActivityGroupView::All, None, Some("clip-17."), None))
            .unwrap();
        assert_eq!(hit.items.len(), 1);
        assert_eq!(
            hit.items[0].targets,
            vec!["/Users/me/Movies/clip-17.mov".to_owned()]
        );
    }

    #[test]
    fn capabilities_come_from_the_registry_and_need_real_dependencies() {
        let tmp = tempfile::tempdir().unwrap();
        let core = open_test(&tmp.path().join("d"), tmp.path());
        // No refresh has run: no local runtime is known to be reachable.
        let caps = core.capabilities_cached();
        let audit = caps.iter().find(|c| c.id == "core.audit").unwrap();
        assert_eq!(audit.status, CapabilityStatusView::Available);
        let cloud = caps.iter().find(|c| c.id == "chat.cloud").unwrap();
        assert!(matches!(
            &cloud.status,
            CapabilityStatusView::Missing { missing }
                if missing == &[DependencyView::ApiKey { provider: CLOUD_PROVIDER.into() }]
        ));
        let local = caps.iter().find(|c| c.id == "chat.local").unwrap();
        assert_ne!(local.status, CapabilityStatusView::Available);
        let available: Vec<_> = caps
            .iter()
            .filter(|c| c.status == CapabilityStatusView::Available)
            .map(|c| c.id.as_str())
            .collect();
        // The Studio needs the owner's ffmpeg: available exactly when it is installed (CI has none).
        const NEEDS_FFMPEG: [&str; 3] = ["audio.process", "media.gif", "video.subtitles"];
        let has_ffmpeg = SystemProbe::from_env().find_binary("ffmpeg").is_some();
        for id in NEEDS_FFMPEG {
            assert_eq!(available.contains(&id), has_ffmpeg, "{id}");
        }
        // PDFs need the owner's Poppler pdftotext.
        let has_pdftotext = SystemProbe::from_env().find_binary("pdftotext").is_some();
        assert_eq!(available.contains(&"documents.pdf"), has_pdftotext);
        let available: Vec<_> = available
            .into_iter()
            .filter(|id| !NEEDS_FFMPEG.contains(id) && *id != "documents.pdf")
            .collect();
        assert_eq!(
            available,
            vec![
                "core.audit",
                "documents.office",
                "documents.read",
                "files.dedupe",
                "files.find",
                "mac.apps",
                "mac.open",
                "memory.manage",
                "notes.create",
                "reminders.manage",
                "skills.manage",
                "storage.cleanup",
                "storage.scan",
                "system.metrics",
                "system.permissions",
                "system.processes",
                "system.time",
                "tasks.queue",
                "voice.live",
                "voice.mic",
                "web.read"
            ]
        );
    }

    #[test]
    fn system_metrics_reads_this_mac_and_the_agent_has_the_tool() {
        let tmp = tempfile::tempdir().unwrap();
        let core = open_test(&tmp.path().join("d"), tmp.path());
        let m = core.system_metrics().unwrap();
        assert!(m.memory_total_bytes > 0 && m.cpu_cores > 0);
        assert!(m.memory_available_bytes <= m.memory_total_bytes);
        assert!(core.tools.get("system_metrics").is_some());
    }

    #[test]
    fn lost_keychain_anchor_is_reported_not_reinitialized() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("d");
        drop(open_test(&data, tmp.path()));
        // Same database, but the Keychain anchor is gone (fresh store).
        let core = open_test(&data, tmp.path());
        let audit = core.audit_summary(10).unwrap();
        assert!(matches!(audit.chain, ChainView::AnchorMissing { .. }));
        assert!(
            audit
                .recent
                .iter()
                .any(|r| r.capability == "core.audit_integrity")
        );
    }

    #[test]
    fn a_new_installation_over_an_old_anchor_is_started_again_only_by_the_owner() {
        let tmp = tempfile::tempdir().unwrap();
        let secrets: Arc<dyn SecretStore> = Arc::new(MemorySecretStore::new());
        let open = |dir: &str| {
            AppCore::open_with(&tmp.path().join(dir), tmp.path(), secrets.clone()).unwrap()
        };
        for _ in 0..3 {
            drop(open("old"));
        }
        // The data folder is gone, the Keychain item stayed.
        drop(open("new"));
        let core = open("new");
        let audit = core.audit_summary(10).unwrap();
        assert_ne!(audit.chain, ChainView::Valid, "never accepted silently");
        assert!(audit.can_restart);
        assert_ne!(core.integrity_live().unwrap(), ChainView::Valid);

        core.audit_restart().unwrap();
        // The gate of grants and approvals opens without a restart of the app.
        assert_eq!(core.integrity_live().unwrap(), ChainView::Valid);
        let audit = core.audit_summary(10).unwrap();
        assert_eq!(audit.chain, ChainView::Valid);
        assert!(!audit.can_restart);
        assert_eq!(audit.recent[0].capability, "core.audit_restart");
        assert_eq!(
            core.audit_restart().unwrap_err().code(),
            "audit_not_new",
            "once"
        );
        drop(core);
        assert_eq!(
            open("new").audit_summary(1).unwrap().chain,
            ChainView::Valid
        );

        // The first log was in use: with a foreign anchor it stays blocked.
        let old = open("old");
        let audit = old.audit_summary(1).unwrap();
        assert_ne!(audit.chain, ChainView::Valid);
        assert!(!audit.can_restart);
        assert_eq!(old.audit_restart().unwrap_err().code(), "audit_not_new");
        // Hiding that in the settings table does not make it a new installation.
        old.db()
            .unwrap()
            .conn()
            .execute(
                "DELETE FROM settings WHERE key = ?1",
                [ANCHORED_SINCE_SETTING],
            )
            .unwrap();
        assert!(!old.audit_summary(1).unwrap().can_restart);
        assert_eq!(old.audit_restart().unwrap_err().code(), "audit_not_new");
    }

    #[test]
    fn a_log_that_ever_held_a_permission_is_not_a_new_installation() {
        let tmp = tempfile::tempdir().unwrap();
        let secrets: Arc<dyn SecretStore> = Arc::new(MemorySecretStore::new());
        let open = |dir: &str| {
            AppCore::open_with(&tmp.path().join(dir), tmp.path(), secrets.clone()).unwrap()
        };
        for _ in 0..3 {
            drop(open("old"));
        }
        let core = open("new");
        assert!(core.audit_summary(1).unwrap().can_restart);
        core.db()
            .unwrap()
            .conn()
            .execute(
                "INSERT INTO grants (capability, scope_kind, max_risk, origin, created_at, revoked_at)
                 VALUES ('mac.open', 'any', 'LOW', 'user_settings', 1, 2)",
                [],
            )
            .unwrap();
        assert!(!core.audit_summary(1).unwrap().can_restart);
        assert_eq!(core.audit_restart().unwrap_err().code(), "audit_not_new");
    }

    #[test]
    fn ipc_errors_are_redacted() {
        let e = CoreError::DataDir {
            path: PathBuf::from("/tmp/sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUV"),
            source: std::io::Error::other("boom"),
        };
        let ipc: IpcError = e.into();
        assert!(!ipc.message.contains("ABCDEFGHIJKLMNOP"));
        assert!(ipc.message.contains("[REDACTED]"));
    }
}
