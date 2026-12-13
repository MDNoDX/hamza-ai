//! Phase 7 running apps: the owner's own view and "Quit" button. The agent's `apps_list` /
//! `app_quit` tools go through the policy gate and the approval card instead.

use hamza_audit::{AuditDecision, AuditEntry};
use hamza_policy::RiskLevel;
use hamza_system::processes;

use crate::ipc::{AccessView, InstalledAppView, PermissionsView, PrivacyPaneView, ProcessesView};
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

    /// Apps in the Applications folders, sorted by name. Reads ~200 small files: call it off the
    /// UI thread.
    pub fn installed_apps(&self) -> Vec<InstalledAppView> {
        use hamza_system::installed;
        installed::installed_apps(&installed::app_roots(&self.home))
            .into_iter()
            .map(|a| InstalledAppView {
                name: a.name,
                bundle_id: a.bundle_id,
                version: a.version,
            })
            .collect()
    }

    /// Open an installed app the owner clicked. Audited.
    pub fn app_open(&self, bundle_id: &str) -> Result<(), CoreError> {
        use hamza_system::installed;
        let apps = installed::installed_apps(&installed::app_roots(&self.home));
        let result = installed::open_app(bundle_id, &apps);
        self.record(AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: "mac.apps".into(),
            targets: vec![bundle_id.to_owned()],
            risk: RiskLevel::Low.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome: match &result {
                Ok(()) => "opened".to_owned(),
                Err(e) => format!("not opened: {e}"),
            },
            detail: None,
        })?;
        result.map_err(|e| CoreError::coded("app_open_failed", e.to_string()))
    }

    /// Privacy permissions HAMZA can check without a prompt.
    pub fn permissions(&self) -> PermissionsView {
        use hamza_system::permissions;
        let microphone = if self
            .voice
            .mic_refused
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            AccessView::NotGranted
        } else if self
            .voice
            .mic_heard
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            AccessView::Granted
        } else {
            AccessView::Unknown
        };
        PermissionsView {
            microphone,
            screen_recording: permissions::screen_recording().into(),
            full_disk_access: permissions::full_disk_access(&self.home).into(),
        }
    }

    /// The fixed System Settings URL for a privacy pane.
    pub fn privacy_pane_url(pane: PrivacyPaneView) -> &'static str {
        hamza_system::permissions::pane_url(pane.into())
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
        assert!(core.tools.get("apps_installed").is_some());
        assert!(core.tools.get("app_open").is_some());
        assert!(
            core.installed_apps()
                .iter()
                .any(|a| a.bundle_id.eq_ignore_ascii_case("com.apple.calculator"))
        );
        assert_eq!(
            core.app_open("com.example.not-installed")
                .unwrap_err()
                .code(),
            "app_open_failed"
        );
        let p = core.permissions();
        assert_eq!(
            p.microphone,
            crate::ipc::AccessView::Unknown,
            "mic not used yet"
        );
        // A test home has none of the protected folders: inconclusive, never granted.
        assert_eq!(p.full_disk_access, crate::ipc::AccessView::Unknown);
        assert!(
            AppCore::privacy_pane_url(crate::ipc::PrivacyPaneView::Accessibility)
                .ends_with("Privacy_Accessibility")
        );
        assert!(core.tools.get("app_quit").is_some());
    }
}
