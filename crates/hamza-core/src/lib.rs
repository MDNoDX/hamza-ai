//! HAMZA core: owns the database, capability registry, policy engine and audit log, and
//! exposes the read-only queries the UI is allowed to make in Phase 2.

pub mod ipc;
pub mod keychain;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use hamza_audit::{
    AnchorStore, AnchorUpdate, AnchoredChainStatus, AuditDecision, AuditEntry, AuditError, AuditLog,
};
use hamza_db::Database;
use hamza_policy::{PathGuard, PolicyEngine, RiskLevel, redact_secrets};
use hamza_tools::{CapabilityRegistry, CapabilityStatus, NetworkNeed, RegistryError, SystemProbe};
use thiserror::Error;

use crate::ipc::{
    AppInfo, AuditRecordView, AuditSummary, CapabilityStatusView, CapabilityView, ChainView,
    DependencyView, IpcError, NetworkNeedView, RiskLevelView,
};
use crate::keychain::{KeychainStore, SecretAnchorStore, SecretStore};

pub const APP_NAME: &str = "HAMZA";
pub const DB_FILE: &str = "hamza.db";
/// Non-secret marker: set once the audit chain has been anchored in the Keychain, so a later
/// missing anchor is reported as suspicious instead of silently re-initialized (K12).
const ANCHORED_SINCE_SETTING: &str = "audit.anchored_since";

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
            code: "internal".into(),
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
    secrets: Arc<dyn SecretStore>,
    anchors: Box<dyn AnchorStore>,
}

impl AppCore {
    /// Open HAMZA's state in `data_dir` (created with mode 0700 if missing), using the macOS
    /// login Keychain for secrets and the audit anchor, and record the start in the audit log.
    pub fn open(data_dir: &Path, home: &Path) -> Result<Self, CoreError> {
        Self::open_with(data_dir, home, Arc::new(KeychainStore::hamza()))
    }

    /// Like [`AppCore::open`] with an explicit secret store (tests use `MemorySecretStore`).
    pub fn open_with(
        data_dir: &Path,
        home: &Path,
        secrets: Arc<dyn SecretStore>,
    ) -> Result<Self, CoreError> {
        create_private_dir(data_dir)?;
        let db = Database::open(&data_dir.join(DB_FILE))?;
        let core = Self {
            db: Mutex::new(db),
            registry: CapabilityRegistry::with_builtins()?,
            policy: PolicyEngine::new(PathGuard::macos_defaults(home)),
            probe: SystemProbe::from_env(),
            data_dir: data_dir.to_path_buf(),
            anchors: Box::new(SecretAnchorStore::new(secrets.clone())),
            secrets,
        };
        let integrity = core.startup_integrity()?;
        if integrity != ChainView::Valid {
            core.record(AuditEntry {
                ts: hamza_db::now_unix(),
                task_id: None,
                actor: "hamza-core".into(),
                capability: "core.audit_integrity".into(),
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
            outcome: format!("started {APP_NAME} {}", env!("CARGO_PKG_VERSION")),
            detail: None,
        })?;
        Ok(core)
    }

    pub fn policy(&self) -> &PolicyEngine {
        &self.policy
    }

    pub fn secrets(&self) -> &Arc<dyn SecretStore> {
        &self.secrets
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
        let chain = self.integrity()?;
        let db = self.db()?;
        let log = AuditLog::new(db.conn());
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

    fn db(&self) -> Result<MutexGuard<'_, Database>, CoreError> {
        self.db.lock().map_err(|_| CoreError::Poisoned)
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
    use std::os::unix::fs::PermissionsExt;

    fn open_test(data: &Path, home: &Path) -> AppCore {
        AppCore::open_with(data, home, Arc::new(MemorySecretStore::new())).unwrap()
    }

    #[test]
    fn open_creates_private_dir_migrates_and_audits_start() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("ai.hamza.desktop");
        let core = open_test(&data, tmp.path());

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
        let secrets: Arc<dyn SecretStore> = Arc::new(MemorySecretStore::new());
        drop(AppCore::open_with(&data, tmp.path(), secrets.clone()).unwrap());
        let core = AppCore::open_with(&data, tmp.path(), secrets.clone()).unwrap();
        let audit = core.audit_summary(10).unwrap();
        assert_eq!(audit.records, 2);
        assert_eq!(audit.chain, ChainView::Valid);
    }

    #[test]
    fn capabilities_come_from_the_registry_and_nothing_planned_is_available() {
        let tmp = tempfile::tempdir().unwrap();
        let core = open_test(&tmp.path().join("d"), tmp.path());
        let caps = core.capabilities();
        let audit = caps.iter().find(|c| c.id == "core.audit").unwrap();
        assert_eq!(audit.status, CapabilityStatusView::Available);
        let cloud = caps.iter().find(|c| c.id == "chat.cloud").unwrap();
        assert!(matches!(
            &cloud.status,
            CapabilityStatusView::Planned { phase: 4, missing }
                if missing == &[DependencyView::ApiKey { provider: "anthropic".into() }]
        ));
        let available: Vec<_> = caps
            .iter()
            .filter(|c| c.status == CapabilityStatusView::Available)
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(available, vec!["core.audit"]);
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
