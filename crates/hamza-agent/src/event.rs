//! Events streamed to the UI (over a Tauri channel, via [`crate::AgentHost::emit`]).

use hamza_policy::RiskLevel;
use hamza_providers::Usage;
use hamza_tasks::StepStatus;
use serde::Serialize;

use crate::tool::ToolPreview;

/// One plan step as shown in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanStepView {
    pub idx: u32,
    pub title: String,
    pub tool: String,
    pub risk: RiskLevel,
    pub depends_on: Vec<u32>,
}

/// Agent run events. JSON: `{"event": "<snake_case>", "data": {<camelCase fields>}}`.
/// `done` is always the last event of a run.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "event",
    content = "data",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum AgentEvent {
    TextDelta {
        text: String,
    },
    /// The model asked for a tool call (before policy evaluation).
    ToolProposed {
        call_id: String,
        tool: String,
        capability: String,
        /// Declared risk.
        risk: RiskLevel,
        task_id: Option<i64>,
        step_idx: Option<u32>,
    },
    ApprovalRequested {
        approval_id: String,
        call_id: String,
        tool: String,
        capability: String,
        /// Effective risk after target escalation.
        risk: RiskLevel,
        preview: ToolPreview,
        reasons: Vec<String>,
        /// False for HIGH_IMPACT: the UI must not offer "always allow".
        can_always_allow: bool,
        task_id: Option<i64>,
        step_idx: Option<u32>,
    },
    ApprovalResolved {
        approval_id: String,
        approved: bool,
        always_allow: bool,
    },
    ToolStarted {
        call_id: String,
        tool: String,
    },
    ToolFinished {
        call_id: String,
        tool: String,
        ok: bool,
        summary: String,
        /// `errors.<code>` key when `ok` is false.
        error_code: Option<String>,
    },
    PlanCreated {
        task_id: i64,
        goal: String,
        steps: Vec<PlanStepView>,
    },
    StepStatus {
        task_id: i64,
        idx: u32,
        status: StepStatus,
    },
    /// A mid-run user instruction was received; it enters the model context at the next safe
    /// point (before the next model call).
    InstructionReceived {
        text: String,
    },
    Usage {
        provider: String,
        model: String,
        input_tokens: Option<u64>,
        output_tokens: Option<u64>,
        cached_input_tokens: Option<u64>,
        cache_write_tokens: Option<u64>,
    },
    Error {
        code: String,
        message: String,
    },
    /// `stop_reason`: `end_turn`, `max_tokens`, `refusal`, `other`, `cancelled`, `error`.
    Done {
        stop_reason: String,
    },
}

impl AgentEvent {
    pub(crate) fn usage(provider: &str, model: &str, u: &Usage) -> Self {
        AgentEvent::Usage {
            provider: provider.to_owned(),
            model: model.to_owned(),
            input_tokens: u.input_tokens,
            output_tokens: u.output_tokens,
            cached_input_tokens: u.cached_input_tokens,
            cache_write_tokens: u.cache_write_tokens,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_shapes_are_ui_friendly() {
        let e = AgentEvent::ApprovalRequested {
            approval_id: "a1".into(),
            call_id: "c1".into(),
            tool: "notes_create".into(),
            capability: "notes.create".into(),
            risk: RiskLevel::Modifying,
            preview: ToolPreview {
                summary: "Create note".into(),
                details: vec!["# T".into()],
                targets: vec!["/w/n.md".into()],
            },
            reasons: vec!["no grant".into()],
            can_always_allow: true,
            task_id: None,
            step_idx: None,
        };
        assert_eq!(
            serde_json::to_value(&e).unwrap(),
            json!({"event": "approval_requested", "data": {
                "approvalId": "a1", "callId": "c1", "tool": "notes_create",
                "capability": "notes.create", "risk": "MODIFYING",
                "preview": {"summary": "Create note", "details": ["# T"], "targets": ["/w/n.md"]},
                "reasons": ["no grant"], "canAlwaysAllow": true, "taskId": null, "stepIdx": null
            }})
        );
        let d = AgentEvent::Done {
            stop_reason: "end_turn".into(),
        };
        assert_eq!(
            serde_json::to_value(&d).unwrap(),
            json!({"event": "done", "data": {"stopReason": "end_turn"}})
        );
        let s = AgentEvent::StepStatus {
            task_id: 1,
            idx: 0,
            status: StepStatus::Succeeded,
        };
        assert_eq!(
            serde_json::to_value(&s).unwrap(),
            json!({"event": "step_status", "data": {"taskId": 1, "idx": 0, "status": "succeeded"}})
        );
    }
}
