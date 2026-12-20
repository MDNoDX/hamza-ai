//! Phase 12a reminders (`reminders.manage`): list, create, pause and delete from the Tasks page,
//! and the watcher thread that fires due reminders as a macOS notification plus an in-app
//! event. A reminder only notifies; nothing runs unattended. Every change and every firing is
//! audited.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hamza_audit::{AuditDecision, AuditEntry};
use hamza_policy::RiskLevel;
use hamza_system::notify::{self, Notified};
use hamza_tasks::reminders::{Reminder, ReminderError, ReminderStore, Repeat};

use crate::ipc::{ReminderCreateRequest, ReminderFiredView, ReminderRepeatView, ReminderView};
use crate::{AppCore, CoreError};

/// Receives each fired reminder (the window shows it even when macOS notifications are off).
pub type ReminderSink = Arc<dyn Fn(ReminderFiredView) + Send + Sync>;

/// How often due reminders are checked.
const TICK: Duration = Duration::from_secs(15);

#[derive(Default)]
pub struct ReminderState {
    sink: Mutex<Option<ReminderSink>>,
    started: AtomicBool,
}

fn coded(e: ReminderError) -> CoreError {
    CoreError::coded(e.code(), e.to_string())
}

fn repeat_view(r: Repeat) -> ReminderRepeatView {
    match r {
        Repeat::Once => ReminderRepeatView::Once,
        Repeat::Daily => ReminderRepeatView::Daily,
        Repeat::Weekdays => ReminderRepeatView::Weekdays,
        Repeat::Weekly => ReminderRepeatView::Weekly,
    }
}

fn repeat_of(r: ReminderRepeatView) -> Repeat {
    match r {
        ReminderRepeatView::Once => Repeat::Once,
        ReminderRepeatView::Daily => Repeat::Daily,
        ReminderRepeatView::Weekdays => Repeat::Weekdays,
        ReminderRepeatView::Weekly => Repeat::Weekly,
    }
}

fn view(r: Reminder) -> ReminderView {
    ReminderView {
        id: r.id,
        title: r.title,
        repeat: repeat_view(r.repeat),
        first_at: r.first_at,
        next_at: r.next_at,
        enabled: r.enabled,
        from_assistant: r.created_by == "agent",
        last_fired_at: r.last_fired_at,
    }
}

fn notified_str(n: Notified) -> &'static str {
    match n {
        Notified::Shown => "shown",
        Notified::NotBundled => "not_bundled",
        Notified::Denied => "denied",
        Notified::Failed => "failed",
    }
}

impl AppCore {
    pub fn reminders_list(&self) -> Result<Vec<ReminderView>, CoreError> {
        let db = self.db()?;
        let list = ReminderStore::local(db.conn()).list().map_err(coded)?;
        Ok(list.into_iter().map(view).collect())
    }

    pub fn reminder_create(&self, req: ReminderCreateRequest) -> Result<ReminderView, CoreError> {
        let saved = {
            let db = self.db()?;
            ReminderStore::local(db.conn())
                .insert(
                    &req.title,
                    req.at,
                    repeat_of(req.repeat),
                    "user",
                    hamza_db::now_unix(),
                )
                .map_err(coded)?
        };
        self.audit_reminder(saved.id, "user", "reminder created");
        Ok(view(saved))
    }

    /// Pause or resume. A resumed repeating reminder skips the times it missed.
    pub fn reminder_set_enabled(&self, id: i64, enabled: bool) -> Result<ReminderView, CoreError> {
        let saved = {
            let db = self.db()?;
            ReminderStore::local(db.conn())
                .set_enabled(id, enabled, hamza_db::now_unix())
                .map_err(coded)?
        };
        let outcome = if enabled {
            "reminder resumed"
        } else {
            "reminder paused"
        };
        self.audit_reminder(id, "user", outcome);
        Ok(view(saved))
    }

    pub fn reminder_delete(&self, id: i64) -> Result<(), CoreError> {
        {
            let db = self.db()?;
            ReminderStore::local(db.conn()).delete(id).map_err(coded)?;
        }
        self.audit_reminder(id, "user", "reminder deleted");
        Ok(())
    }

    /// Where fired reminders go in the app (the latest window wins).
    pub fn reminders_set_sink(&self, sink: ReminderSink) {
        if let Ok(mut s) = self.reminders.sink.lock() {
            *s = Some(sink);
        }
    }

    /// Start the watcher thread (once). It holds only a weak reference to the core.
    pub fn watch_reminders(&self) {
        if self.reminders.started.swap(true, Ordering::SeqCst) {
            return;
        }
        let core = Arc::downgrade(&self.shared());
        let _ = std::thread::Builder::new()
            .name("hamza-reminders".into())
            .spawn(move || {
                loop {
                    let Some(inner) = core.upgrade() else { return };
                    let app = AppCore { inner };
                    if let Err(e) = app.fire_due_reminders(hamza_db::now_unix()) {
                        eprintln!("hamza: reminders not checked: {e}");
                    }
                    drop(app);
                    std::thread::sleep(TICK);
                }
            });
    }

    /// Fire every reminder due at `now`: move it to its next time first (so a crash never fires
    /// it twice), then notify and tell the window.
    pub fn fire_due_reminders(&self, now: i64) -> Result<Vec<ReminderFiredView>, CoreError> {
        let fired: Vec<Reminder> = {
            let db = self.db()?;
            let store = ReminderStore::local(db.conn());
            let due = store.due(now).map_err(coded)?;
            due.into_iter()
                .map(|r| store.mark_fired(r.id, now).map(|_| r))
                .collect::<Result<_, _>>()
                .map_err(coded)?
        };
        let sink = self.reminders.sink.lock().ok().and_then(|s| s.clone());
        let mut out = Vec::with_capacity(fired.len());
        for r in fired {
            let shown = notify::notify(&format!("hamza-reminder-{}", r.id), "HAMZA", &r.title);
            let event = ReminderFiredView {
                id: r.id,
                title: r.title,
                fired_at: now,
                notified: notified_str(shown).into(),
            };
            self.audit_reminder(
                r.id,
                "scheduler",
                &format!("reminder fired: notification {}", event.notified),
            );
            if let Some(sink) = &sink {
                sink(event.clone());
            }
            out.push(event);
        }
        Ok(out)
    }

    fn audit_reminder(&self, id: i64, actor: &str, outcome: &str) {
        let entry = AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: actor.into(),
            capability: "reminders.manage".into(),
            targets: vec![format!("reminder:{id}")],
            risk: RiskLevel::Low.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome: outcome.into(),
            detail: None,
        };
        if let Err(e) = self.record(entry) {
            eprintln!("hamza: audit write failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keychain::MemorySecretStore;

    #[test]
    fn reminders_are_managed_fired_once_and_audited() {
        let dir = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            &dir.path().join("d"),
            dir.path(),
            Arc::new(MemorySecretStore::new()),
        )
        .unwrap();
        let events: Arc<Mutex<Vec<ReminderFiredView>>> = Arc::default();
        let e = events.clone();
        core.reminders_set_sink(Arc::new(move |ev| e.lock().unwrap().push(ev)));

        let now = hamza_db::now_unix();
        let bad = core.reminder_create(ReminderCreateRequest {
            title: "x".into(),
            at: now - 3600,
            repeat: ReminderRepeatView::Once,
        });
        assert_eq!(bad.unwrap_err().code(), "reminder_past");
        let once = core
            .reminder_create(ReminderCreateRequest {
                title: "Suv ichish".into(),
                at: now + 60,
                repeat: ReminderRepeatView::Once,
            })
            .unwrap();
        assert_eq!(once.next_at, Some(now + 60));
        assert!(!once.from_assistant);

        assert!(core.fire_due_reminders(now).unwrap().is_empty());
        let fired = core.fire_due_reminders(now + 61).unwrap();
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].title, "Suv ichish");
        // The test binary is not an app bundle: macOS is never called.
        assert_eq!(fired[0].notified, "not_bundled");
        assert_eq!(events.lock().unwrap().len(), 1);
        // Fired once only.
        assert!(core.fire_due_reminders(now + 3600).unwrap().is_empty());
        assert_eq!(core.reminders_list().unwrap()[0].next_at, None);

        let paused = core.reminder_set_enabled(once.id, false).unwrap();
        assert!(!paused.enabled);
        core.reminder_delete(once.id).unwrap();
        assert_eq!(
            core.reminder_delete(once.id).unwrap_err().code(),
            "reminder_not_found"
        );
        assert!(core.reminders_list().unwrap().is_empty());
        let audit = core.audit_summary(20).unwrap();
        let reminder_rows = audit
            .recent
            .iter()
            .filter(|r| r.capability == "reminders.manage")
            .count();
        assert_eq!(reminder_rows, 4);
    }
}
