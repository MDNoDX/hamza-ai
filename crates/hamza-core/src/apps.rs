//! Phase 7 running apps: the owner's own view and "Quit" button. The agent's `apps_list` /
//! `app_quit` tools go through the policy gate and the approval card instead.

use hamza_audit::{AuditDecision, AuditEntry};
use hamza_policy::RiskLevel;
use hamza_system::processes;

use crate::ipc::ProcessesView;
use crate::{AppCore, CoreError};

impl AppCore {
    /// Running apps and the busiest processes. May block ~0.3 s: call it off the UI thread.
    pub fn processes(&self) -> Result<ProcessesView, CoreError> {
        let reader = self
            .process_reader
            .as_ref()
            .ok_or_else(|| CoreError::coded("metrics_unavailable", "process list refused"))?;
        reader
            .snapshot(processes::TOP_PROCESSES)
            .map(Into::into)
            .map_err(|e| CoreError::coded("metrics_unavailable", e.to_string()))
    }

    /// Ask one app to quit after the owner pressed Quit and confirmed. Audited.
    pub fn app_quit(&self, pid: u32, bundle_id: &str) -> Result<bool, CoreError> {
        if !processes::quittable(Some(bundle_id)) {
            return Err(CoreError::coded("app_protected", "this app is protected"));
        }
        let result = processes::request_quit(pid, bundle_id);
        let outcome = match &result {
            Ok(true) => "asked to quit".to_owned(),
            Ok(false) => "the app did not accept the quit request".to_owned(),
            Err(e) => format!("not asked: {e}"),
        };
        self.record(AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: "mac.apps".into(),
            targets: vec![bundle_id.to_owned()],
            risk: RiskLevel::Modifying.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome,
            detail: None,
        })?;
        result.map_err(|e| CoreError::coded("app_quit_failed", e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use crate::AppCore;
    use crate::keychain::MemorySecretStore;
    use std::sync::Arc;

    #[test]
    fn lists_processes_and_refuses_protected_apps() {
        let data = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            data.path(),
            home.path(),
            Arc::new(MemorySecretStore::default()),
        )
        .unwrap();
        let v = core.processes().unwrap();
        assert!(v.total_processes > 1);
        assert_eq!(
            core.app_quit(1, "com.apple.dock").unwrap_err().code(),
            "app_protected"
        );
        // A pid that is not the named app is refused, and the attempt is audited.
        assert_eq!(
            core.app_quit(1, "com.example.not-launchd")
                .unwrap_err()
                .code(),
            "app_quit_failed"
        );
        assert!(core.tools.get("apps_list").is_some());
        assert!(core.tools.get("app_quit").is_some());
    }
}
