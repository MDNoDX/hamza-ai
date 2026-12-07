//! The `AgentHost` trait: everything the agent needs from the application (implemented by
//! hamza-core). Keeps hamza-agent free of a runtime database / audit-log dependency.

use async_trait::async_trait;
use hamza_policy::{Grant, GrantScope, RiskLevel};
use hamza_providers::Usage;
use hamza_tasks::{NewStep, NewTask, StepStatus, TaskErrorInfo, TaskStatus};
use serde::Serialize;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

use crate::event::AgentEvent;
use crate::tool::ToolPreview;

/// A request for the user's decision on one tool call.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRequest {
    pub approval_id: String,
    pub call_id: String,
    pub tool: String,
    pub capability: String,
    /// Effective risk (after target escalation).
    pub risk: RiskLevel,
    pub preview: ToolPreview,
    pub reasons: Vec<String>,
    /// False for HIGH_IMPACT (never pre-approvable).
    pub can_always_allow: bool,
    /// What "always allow" would create (the host builds the grants with
    /// `GrantOrigin::UserApproval`). Empty when `can_always_allow` is false.
    pub grant_proposals: Vec<GrantProposal>,
    pub task_id: Option<i64>,
    pub step_idx: Option<u32>,
}

/// A grant the user may create by choosing "always allow".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantProposal {
    pub capability: String,
    pub scope: GrantScope,
    pub max_risk: RiskLevel,
}

/// The user's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    Approve { always_allow: bool },
    Deny,
}

/// Mirrors `hamza_audit::AuditDecision`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditDecisionKind {
    /// Allowed by policy without asking.
    Auto,
    /// The user was asked (outcome pending).
    Asked,
    Approved,
    Denied,
}

impl AuditDecisionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AuditDecisionKind::Auto => "auto",
            AuditDecisionKind::Asked => "asked",
            AuditDecisionKind::Approved => "approved",
            AuditDecisionKind::Denied => "denied",
        }
    }
}

/// One audit record, as the agent reports it. The host adds the timestamp, redacts again and
/// appends it to the hash-chained audit log (`hamza_audit::AuditEntry`).
///
/// Records per tool call:
/// - policy deny: `denied` / outcome `policy_denied`
/// - ask: `asked` / `pending`, then either `denied` (approved_by `user`) / `approval_denied`, or
///   the execution records below with decision `approved`
/// - execution: `auto|approved` / `started` (written **before** the tool runs; if this append
///   fails the tool does not run), then `auto|approved` / `ok` or `error:<code>`
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAuditEvent {
    pub task_id: Option<i64>,
    /// `agent:<profile name>`.
    pub actor: String,
    pub capability: String,
    /// Canonical targets (resolved paths, identifiers).
    pub targets: Vec<String>,
    pub risk: RiskLevel,
    pub decision: AuditDecisionKind,
    pub approved_by: Option<String>,
    pub outcome: String,
    /// Redacted detail (reason, summary, error message).
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageOutcome {
    Ok,
    Error,
    Cancelled,
}

impl UsageOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            UsageOutcome::Ok => "ok",
            UsageOutcome::Error => "error",
            UsageOutcome::Cancelled => "cancelled",
        }
    }
}

/// One model request, for the usage ledger (`usage_ledger` table). Reported for successful,
/// failed and cancelled requests alike.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRecord {
    pub provider: String,
    pub model: String,
    pub task_class: String,
    pub usage: Usage,
    pub duration_ms: u64,
    pub first_token_ms: Option<u64>,
    pub outcome: UsageOutcome,
    pub error_code: Option<String>,
    pub task_id: Option<i64>,
}

/// A step status change to persist (`TaskStore::set_step_status` + `add_step_attempts`).
#[derive(Debug, Clone, PartialEq)]
pub struct StepUpdate {
    pub status: StepStatus,
    /// Redacted output (on `succeeded`).
    pub output: Option<serde_json::Value>,
    /// Redacted error (on `failed` / `skipped` / `cancelled`).
    pub error: Option<TaskErrorInfo>,
    /// Retries made inside one `running` phase beyond the first attempt.
    pub extra_attempts: u32,
}

impl StepUpdate {
    pub fn status(status: StepStatus) -> Self {
        Self {
            status,
            output: None,
            error: None,
            extra_attempts: 0,
        }
    }
}

/// Host failure (database, audit log, channel). The message must not contain secrets.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
#[error("host error: {0}")]
pub struct HostError(pub String);

/// Implemented by hamza-core. Object-safe: use as `Arc<dyn AgentHost>`.
#[async_trait]
pub trait AgentHost: Send + Sync {
    /// The user's current grants (Permissions screen + earlier "always allow").
    fn grants(&self) -> Vec<Grant>;

    /// Unix seconds for grant expiry checks.
    fn now_unix(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
    }

    /// Show the approval dialog and wait for the user. Must return promptly when `cancel` fires
    /// (the agent also stops waiting on cancellation and treats it as `cancelled`).
    async fn request_approval(
        &self,
        request: ApprovalRequest,
        cancel: CancellationToken,
    ) -> ApprovalDecision;

    /// The user chose "always allow": create and persist the grant with
    /// `hamza_policy::Grant::new(.., GrantOrigin::UserApproval)` (which refuses HIGH_IMPACT).
    /// The agent never creates grants itself.
    fn create_grant_from_approval(
        &self,
        approval_id: &str,
        proposal: &GrantProposal,
    ) -> Result<(), HostError>;

    /// Append an audit record (redact, hash-chain). An error before execution stops the tool.
    fn audit(&self, event: AgentAuditEvent) -> Result<(), HostError>;

    /// Forward an event to the UI.
    fn emit(&self, event: AgentEvent);

    /// Record one model request in the usage ledger.
    fn record_usage(&self, record: UsageRecord);

    /// Persist a new task (`TaskStore::create`), returning its id.
    fn create_task(&self, task: NewTask) -> Result<i64, HostError>;

    /// Persist a validated plan (`TaskStore::save_plan`).
    fn save_plan(&self, task_id: i64, steps: Vec<NewStep>) -> Result<(), HostError>;

    /// `TaskStore::set_status`.
    fn set_task_status(
        &self,
        task_id: i64,
        status: TaskStatus,
        error: Option<TaskErrorInfo>,
    ) -> Result<(), HostError>;

    /// `TaskStore::set_step_status` (+ `add_step_attempts` when `extra_attempts > 0`).
    fn set_step_status(&self, task_id: i64, idx: u32, update: StepUpdate) -> Result<(), HostError>;
}
