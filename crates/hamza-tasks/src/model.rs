//! Task and step state machines and row types.

use serde::{Deserialize, Serialize};

/// Lifecycle of a task (`tasks.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Queued,
    Running,
    Paused,
    WaitingApproval,
    Succeeded,
    Failed,
    Cancelled,
}

impl TaskStatus {
    pub const ALL: [TaskStatus; 7] = [
        TaskStatus::Queued,
        TaskStatus::Running,
        TaskStatus::Paused,
        TaskStatus::WaitingApproval,
        TaskStatus::Succeeded,
        TaskStatus::Failed,
        TaskStatus::Cancelled,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            TaskStatus::Queued => "queued",
            TaskStatus::Running => "running",
            TaskStatus::Paused => "paused",
            TaskStatus::WaitingApproval => "waiting_approval",
            TaskStatus::Succeeded => "succeeded",
            TaskStatus::Failed => "failed",
            TaskStatus::Cancelled => "cancelled",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == s)
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            TaskStatus::Succeeded | TaskStatus::Failed | TaskStatus::Cancelled
        )
    }

    /// Valid transitions. Terminal states never change; a status never "transitions" to itself.
    ///
    /// - `queued → running | failed | cancelled`
    /// - `running → paused | waiting_approval | succeeded | failed | cancelled | queued` (requeue
    ///   for a retry)
    /// - `paused → running | failed | cancelled`
    /// - `waiting_approval → running | failed | cancelled`
    pub fn can_transition_to(self, next: TaskStatus) -> bool {
        use TaskStatus::*;
        matches!(
            (self, next),
            (Queued, Running | Failed | Cancelled)
                | (
                    Running,
                    Paused | WaitingApproval | Succeeded | Failed | Cancelled | Queued
                )
                | (Paused, Running | Failed | Cancelled)
                | (WaitingApproval, Running | Failed | Cancelled)
        )
    }
}

/// Lifecycle of a plan step (`task_steps.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Running,
    WaitingApproval,
    Succeeded,
    Failed,
    Skipped,
    Cancelled,
}

impl StepStatus {
    pub const ALL: [StepStatus; 7] = [
        StepStatus::Pending,
        StepStatus::Running,
        StepStatus::WaitingApproval,
        StepStatus::Succeeded,
        StepStatus::Failed,
        StepStatus::Skipped,
        StepStatus::Cancelled,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            StepStatus::Pending => "pending",
            StepStatus::Running => "running",
            StepStatus::WaitingApproval => "waiting_approval",
            StepStatus::Succeeded => "succeeded",
            StepStatus::Failed => "failed",
            StepStatus::Skipped => "skipped",
            StepStatus::Cancelled => "cancelled",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == s)
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            StepStatus::Succeeded
                | StepStatus::Failed
                | StepStatus::Skipped
                | StepStatus::Cancelled
        )
    }

    /// Valid transitions:
    ///
    /// - `pending → running | waiting_approval | failed | skipped | cancelled`
    /// - `running → waiting_approval | succeeded | failed | cancelled`
    /// - `waiting_approval → running | failed | cancelled`
    pub fn can_transition_to(self, next: StepStatus) -> bool {
        use StepStatus::*;
        matches!(
            (self, next),
            (
                Pending,
                Running | WaitingApproval | Failed | Skipped | Cancelled
            ) | (Running, WaitingApproval | Succeeded | Failed | Cancelled)
                | (WaitingApproval, Running | Failed | Cancelled)
        )
    }
}

/// Typed error stored as JSON `{code, message}` in `tasks.error` / `task_steps.error`.
///
/// `code` is a stable machine-readable class (the UI's `errors.<code>` key); `message` must
/// already be redacted by the caller (this crate does not see tool output semantics).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskErrorInfo {
    pub code: String,
    pub message: String,
}

impl TaskErrorInfo {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Input for [`crate::TaskStore::create`].
#[derive(Debug, Clone, PartialEq)]
pub struct NewTask {
    /// `chat`, `plan`, `subagent`, ...
    pub kind: String,
    pub title: String,
    pub priority: i64,
    pub payload: serde_json::Value,
    pub parent_id: Option<i64>,
    pub max_attempts: u32,
    pub timeout_ms: Option<u64>,
}

impl NewTask {
    pub fn new(kind: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            title: title.into(),
            priority: 0,
            payload: serde_json::Value::Object(serde_json::Map::new()),
            parent_id: None,
            max_attempts: 1,
            timeout_ms: None,
        }
    }
}

/// A persisted task.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub kind: String,
    pub title: String,
    pub status: TaskStatus,
    pub priority: i64,
    pub payload: serde_json::Value,
    pub progress: Option<f64>,
    pub error: Option<TaskErrorInfo>,
    pub attempts: u32,
    pub max_attempts: u32,
    pub timeout_ms: Option<u64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

/// One step of a plan, as submitted to [`crate::TaskStore::save_plan`]. `idx` is the position in
/// the submitted slice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewStep {
    pub title: String,
    /// Tool name; `None` = model-only step.
    pub tool: Option<String>,
    pub inputs: serde_json::Value,
    /// Risk level name: `READ_ONLY`, `LOW`, `MODIFYING` or `HIGH_IMPACT`.
    pub risk: String,
    /// Indexes of steps that must succeed first.
    pub depends_on: Vec<u32>,
    pub retry_safe: bool,
}

/// A persisted plan step.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: i64,
    pub task_id: i64,
    pub idx: u32,
    pub title: String,
    pub tool: Option<String>,
    pub inputs: serde_json::Value,
    pub risk: String,
    pub depends_on: Vec<u32>,
    pub status: StepStatus,
    pub retry_safe: bool,
    pub attempts: u32,
    pub output: Option<serde_json::Value>,
    pub error: Option<TaskErrorInfo>,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

/// What [`crate::TaskStore::recover_interrupted`] changed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryReport {
    /// Tasks moved to `failed` with code `interrupted`.
    pub tasks_failed: Vec<i64>,
    /// Steps of those tasks that were running / waiting for approval (now `failed`).
    pub steps_failed: usize,
    /// Pending steps of those tasks (now `skipped`).
    pub steps_skipped: usize,
}

/// Risk names accepted in `task_steps.risk` (mirrors `hamza_policy::RiskLevel::as_str`).
pub const RISK_NAMES: [&str; 4] = ["READ_ONLY", "LOW", "MODIFYING", "HIGH_IMPACT"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_match_schema() {
        for s in TaskStatus::ALL {
            assert_eq!(TaskStatus::parse(s.as_str()), Some(s));
            assert_eq!(
                serde_json::to_string(&s).unwrap(),
                format!("\"{}\"", s.as_str())
            );
        }
        for s in StepStatus::ALL {
            assert_eq!(StepStatus::parse(s.as_str()), Some(s));
        }
        assert_eq!(TaskStatus::parse("bogus"), None);
    }

    #[test]
    fn terminal_states_never_transition() {
        for from in TaskStatus::ALL.into_iter().filter(|s| s.is_terminal()) {
            for to in TaskStatus::ALL {
                assert!(!from.can_transition_to(to), "{from:?} -> {to:?}");
            }
        }
        for from in StepStatus::ALL.into_iter().filter(|s| s.is_terminal()) {
            for to in StepStatus::ALL {
                assert!(!from.can_transition_to(to), "{from:?} -> {to:?}");
            }
        }
    }

    #[test]
    fn no_self_transitions() {
        for s in TaskStatus::ALL {
            assert!(!s.can_transition_to(s));
        }
        for s in StepStatus::ALL {
            assert!(!s.can_transition_to(s));
        }
    }
}
