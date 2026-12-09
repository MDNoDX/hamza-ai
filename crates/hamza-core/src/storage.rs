//! Phase 7 storage: the user's own scan view and "move to Trash" button. The agent's
//! `storage_scan` / `storage_trash` tools go through the policy gate and approval card instead.

use std::path::Path;

use hamza_audit::{AuditDecision, AuditEntry};
use hamza_policy::{LinkMode, RiskLevel};
use hamza_system::storage::{self, Budget};

use crate::ipc::StorageAreaView;
use crate::{AppCore, CoreError};

impl AppCore {
    /// Measure the known areas. Takes a few seconds: call it off the UI thread. Not audited: a
    /// read-only view the user opened themself.
    pub fn storage_scan(&self) -> Vec<StorageAreaView> {
        storage::scan(&self.home, Budget::default())
            .into_iter()
            .map(Into::into)
            .collect()
    }

    /// Move one top-level item of a cleanable area to the Trash after the user confirmed it in
    /// the UI. The path guard still applies (protected roots, links acted on themselves).
    pub fn storage_trash(&self, path: &Path) -> Result<(), CoreError> {
        if storage::cleanable_item(&self.home, path).is_none() {
            return Err(CoreError::coded(
                "not_cleanable",
                "only a top-level item of Downloads, caches, DerivedData or logs",
            ));
        }
        let resolved = self
            .policy
            .guard()
            .check_modify(path, LinkMode::OnLink)
            .map_err(|e| CoreError::coded("policy_denied", e.to_string()))?;
        let result = storage::move_to_trash(&self.home, &resolved.path);
        let outcome = match &result {
            Ok(()) => "moved to the Trash".to_owned(),
            Err(e) => format!("not moved: {e}"),
        };
        let entry = AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: "storage.cleanup".into(),
            targets: vec![resolved.path.display().to_string()],
            risk: RiskLevel::Modifying.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome,
            detail: None,
        };
        self.record(entry)?;
        result.map_err(|e| CoreError::coded("trash_failed", e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use crate::AppCore;
    use crate::keychain::MemorySecretStore;
    use std::sync::Arc;

    #[test]
    fn the_scan_lists_areas_and_only_cleanable_items_may_be_trashed() {
        let data = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("Downloads/old")).unwrap();
        std::fs::create_dir_all(home.path().join("Documents/thesis")).unwrap();
        let core = AppCore::open_with(
            data.path(),
            home.path(),
            Arc::new(MemorySecretStore::default()),
        )
        .unwrap();
        let areas = core.storage_scan();
        assert!(
            areas
                .iter()
                .any(|a| a.id == "downloads" && a.bytes.is_some())
        );
        let err = core
            .storage_trash(&home.path().join("Documents/thesis"))
            .unwrap_err();
        assert_eq!(err.code(), "not_cleanable");
        assert!(home.path().join("Documents/thesis").exists());
        assert!(core.tools.get("storage_scan").is_some());
        assert!(core.tools.get("storage_trash").is_some());
    }
}
