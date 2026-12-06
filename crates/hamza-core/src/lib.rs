//! HAMZA core: owns the database, capability registry, policy engine and audit log, and
//! exposes the read-only queries the UI is allowed to make in Phase 2.

pub mod ipc;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use hamza_audit::{AuditDecision, AuditEntry, AuditLog, ChainStatus};
use hamza_db::Database;
use hamza_policy::{PathGuard, PolicyEngine, RiskLevel, redact_secrets};
use hamza_tools::{CapabilityRegistry, CapabilityStatus, NetworkNeed, RegistryError, SystemProbe};
use thiserror::Error;

use crate::ipc::{
    AppInfo, AuditRecordView, AuditSummary, CapabilityStatusView, CapabilityView, ChainView,
    IpcError, NetworkNeedView, RiskLevelView,
};

pub const APP_NAME: &str = "HAMZA";
pub const DB_FILE: &str = "hamza.db";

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
    Audit(#[from] hamza_audit::AuditError),
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error("internal lock poisoned")]
    Poisoned,
}

impl From<CoreError> for IpcError {
    fn from(e: CoreError) -> Self {
        IpcError {
            message: redact_secrets(&e.to_string()).into_owned(),
        }
    }
}

pub struct AppCore {
    db: Mutex<Database>,
    registry: CapabilityRegistry,
    policy: PolicyEngine,
    probe: SystemProbe,
    data_dir: PathBuf,
}

impl AppCore {
    /// Open HAMZA's state in `data_dir` (created with mode 0700 if missing) and record the
    /// start in the audit log.
    pub fn open(data_dir: &Path, home: &Path) -> Result<Self, CoreError> {
        create_private_dir(data_dir)?;
        let db = Database::open(&data_dir.join(DB_FILE))?;
        let core = Self {
            db: Mutex::new(db),
            registry: CapabilityRegistry::with_builtins()?,
            policy: PolicyEngine::new(PathGuard::macos_defaults(home)),
            probe: SystemProbe::from_env(),
            data_dir: data_dir.to_path_buf(),
        };
        core.record(AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "hamza-core".into(),
            capability: "core.start".into(),
            targets: vec![],
            risk: RiskLevel::ReadOnly.as_str().into(),
            decision: AuditDecision::Auto,
            approved_by: None,
            outcome: format!("started {APP_NAME} {}", env!("CARGO_PKG_VERSION")),
            detail: None,
        })?;
        Ok(core)
    }

    pub fn policy(&self) -> &PolicyEngine {
        &self.policy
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

    pub fn capabilities(&self) -> Vec<CapabilityView> {
        self.registry
            .statuses(&self.probe)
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

    pub fn audit_summary(&self, recent: u32) -> Result<AuditSummary, CoreError> {
        let db = self.db()?;
        let log = AuditLog::new(db.conn());
        let chain = match log.verify_chain()? {
            ChainStatus::Valid { .. } => ChainView::Valid,
            ChainStatus::Broken { at_seq } => ChainView::Broken { at_seq },
        };
        Ok(AuditSummary {
            records: log.count()?,
            chain,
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

    /// Redact and append an audit entry. The only write path to the audit log.
    fn record(&self, mut entry: AuditEntry) -> Result<(), CoreError> {
        let r = |s: &str| redact_secrets(s).into_owned();
        entry.outcome = r(&entry.outcome);
        entry.detail = entry.detail.as_deref().map(r);
        entry.targets = entry.targets.iter().map(|t| r(t)).collect();
        let db = self.db()?;
        AuditLog::new(db.conn()).append(&entry)?;
        Ok(())
    }

    fn db(&self) -> Result<MutexGuard<'_, Database>, CoreError> {
        self.db.lock().map_err(|_| CoreError::Poisoned)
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
    let labels = |deps: Vec<hamza_tools::Dependency>| deps.iter().map(|d| d.label()).collect();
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
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn open_creates_private_dir_migrates_and_audits_start() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("ai.hamza.desktop");
        let core = AppCore::open(&data, tmp.path()).unwrap();

        let mode = std::fs::metadata(&data).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);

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
        drop(AppCore::open(&data, tmp.path()).unwrap());
        let core = AppCore::open(&data, tmp.path()).unwrap();
        let audit = core.audit_summary(10).unwrap();
        assert_eq!(audit.records, 2);
        assert_eq!(audit.chain, ChainView::Valid);
    }

    #[test]
    fn capabilities_come_from_the_registry_and_nothing_planned_is_available() {
        let tmp = tempfile::tempdir().unwrap();
        let core = AppCore::open(&tmp.path().join("d"), tmp.path()).unwrap();
        let caps = core.capabilities();
        let audit = caps.iter().find(|c| c.id == "core.audit").unwrap();
        assert_eq!(audit.status, CapabilityStatusView::Available);
        let cloud = caps.iter().find(|c| c.id == "chat.cloud").unwrap();
        assert!(matches!(
            &cloud.status,
            CapabilityStatusView::Planned { phase: 4, missing } if missing == &["anthropic API key"]
        ));
        let available: Vec<_> = caps
            .iter()
            .filter(|c| c.status == CapabilityStatusView::Available)
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(available, vec!["core.audit"]);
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
