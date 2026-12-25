//! Phase 7 file intelligence for the owner's own clicks: the biggest files and exact duplicates
//! in a folder they picked, and moving one duplicate copy to the Trash (never the last copy).

use std::path::{Path, PathBuf};

use hamza_audit::{AuditDecision, AuditEntry};
use hamza_policy::{LinkMode, RiskLevel};
use hamza_system::files::{self, FileBudget};

use crate::ipc::FileReportView;
use crate::{AppCore, CoreError};

impl AppCore {
    /// The system's open panel for one folder. MUST run on the main thread; `Ok(None)` on cancel.
    pub fn pick_folder(message: &str) -> Result<Option<PathBuf>, CoreError> {
        let message: String = message.chars().take(200).collect();
        hamza_system::picker::pick_folder(&message).map_err(|e| CoreError::coded("internal", e))
    }

    /// A folder HAMZA may look into: resolved, not secret, not a protected system folder.
    fn scan_root(&self, path: &Path) -> Result<PathBuf, CoreError> {
        let guard = self.policy.guard();
        let resolved = guard
            .resolve(path, LinkMode::FollowFinal)
            .map_err(|e| CoreError::coded("policy_denied", e.to_string()))?;
        if guard.is_sensitive(&resolved.path) || guard.protected_root(&resolved.path).is_some() {
            return Err(CoreError::coded(
                "policy_denied",
                "HAMZA does not look into secret or system folders",
            ));
        }
        if !resolved.path.is_dir() {
            return Err(CoreError::coded("not_found", "not a folder"));
        }
        Ok(resolved.path)
    }

    /// The biggest files and exact duplicates under `path` (up to ~20 s). Read-only; call it
    /// off the UI thread. Not audited: a view the owner opened themself.
    pub fn files_scan(&self, path: &Path) -> Result<FileReportView, CoreError> {
        let root = self.scan_root(path)?;
        files::scan(&root, FileBudget::default())
            .map(Into::into)
            .map_err(|e| CoreError::coded("not_found", e.to_string()))
    }

    /// Move one copy of a duplicate group to the Trash after the owner confirmed it. Both files
    /// are re-hashed now; `keep` must still hold the same content. Audited.
    pub fn files_trash_duplicate(
        &self,
        remove: &Path,
        keep: &Path,
        hash: &str,
    ) -> Result<(), CoreError> {
        let guard = self.policy.guard();
        let target = guard
            .check_modify(remove, LinkMode::OnLink)
            .map_err(|e| CoreError::coded("policy_denied", e.to_string()))?;
        if guard.is_sensitive(&target.path) {
            return Err(CoreError::coded("policy_denied", "a secret folder"));
        }
        let keep = guard
            .resolve(keep, LinkMode::OnLink)
            .map_err(|e| CoreError::coded("policy_denied", e.to_string()))?
            .path;
        if guard.is_sensitive(&keep) {
            return Err(CoreError::coded("policy_denied", "a secret folder"));
        }
        let result = files::trash_duplicate(&target.path, &keep, hash);
        self.record(AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: "files.dedupe".into(),
            targets: vec![
                target.path.display().to_string(),
                keep.display().to_string(),
            ],
            risk: RiskLevel::Modifying.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome: match &result {
                Ok(()) => "duplicate moved to the Trash; the kept copy is identical".to_owned(),
                Err(e) => format!("not moved: {e}"),
            },
            detail: None,
        })?;
        result.map_err(|e| match e {
            files::DedupeError::Trash(m) => CoreError::coded("trash_failed", m),
            other => CoreError::coded("dedupe_refused", other.to_string()),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::AppCore;
    use crate::keychain::MemorySecretStore;
    use std::sync::Arc;

    #[test]
    fn scans_a_folder_and_refuses_secret_ones_and_unsafe_removals() {
        let data = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            data.path(),
            home.path(),
            Arc::new(MemorySecretStore::default()),
        )
        .unwrap();
        let docs = home.path().join("Documents");
        std::fs::create_dir_all(docs.join("old")).unwrap();
        std::fs::write(docs.join("report.pdf"), vec![5u8; 100_000]).unwrap();
        std::fs::write(docs.join("old/report.pdf"), vec![5u8; 100_000]).unwrap();
        std::fs::create_dir_all(home.path().join(".ssh")).unwrap();

        let r = core.files_scan(&docs).unwrap();
        assert_eq!(r.files, 2);
        assert_eq!(r.duplicates.len(), 1);
        let g = &r.duplicates[0];
        assert_eq!(
            core.files_scan(&home.path().join(".ssh"))
                .unwrap_err()
                .code(),
            "policy_denied"
        );
        assert_eq!(
            core.files_scan(&docs.join("report.pdf"))
                .unwrap_err()
                .code(),
            "not_found"
        );
        // Keeping and removing the same file is refused.
        let one = std::path::Path::new(&g.files[0].path);
        assert_eq!(
            core.files_trash_duplicate(one, one, &g.hash)
                .unwrap_err()
                .code(),
            "dedupe_refused"
        );
        assert_eq!(
            core.files_trash_duplicate(one, &docs.join("missing.pdf"), &g.hash)
                .unwrap_err()
                .code(),
            "dedupe_refused"
        );
        let recent = core.audit_summary(10).unwrap().recent;
        let dedupe = recent
            .iter()
            .filter(|e| e.capability == "files.dedupe")
            .count();
        assert_eq!(dedupe, 2, "refusals are audited too");
    }
}
