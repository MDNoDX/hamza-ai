//! Subagents as configurations (ARCHITECTURE §4.4): system prompt + tool subset + model policy +
//! budget, run with an isolated context, returning a structured [`AgentReport`].

use std::sync::Arc;

use hamza_policy::{PolicyEngine, redact_secrets};
use hamza_providers::{Message, PrivacyTier, Provider, ToolSpec};
use hamza_tasks::{NewTask, TaskErrorInfo, TaskStatus};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent::{Agent, AgentConfig, Budget, RunControl};
use crate::error::{AgentError, codes};
use crate::host::AgentHost;
use crate::prompt::SystemPromptBuilder;
use crate::schema;
use crate::tool::{REPORT_TOOL, ToolRegistry};

/// How the caller's router should pick the model for a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPolicy {
    /// Router task class (`coding`, `research`, `local_confidential`, ...).
    pub task_class: String,
    /// Most permissive privacy tier the subagent's data may go to.
    pub privacy_tier: PrivacyTier,
}

/// A subagent definition.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentProfile {
    pub name: String,
    /// Role-specific instructions, appended to HAMZA's base prompt.
    pub system_prompt: String,
    /// Names of the tools this subagent may use (subset of the registry).
    pub tools: Vec<String>,
    pub model_policy: ModelPolicy,
    pub budget: Budget,
}

/// Structured result of a subagent run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentReport {
    pub summary: String,
    #[serde(default)]
    pub artifacts: Vec<String>,
    #[serde(default, alias = "files_changed")]
    pub files_changed: Vec<String>,
    #[serde(default, alias = "tests_run")]
    pub tests_run: Vec<String>,
    #[serde(default)]
    pub unresolved: Vec<String>,
}

fn report_schema() -> Value {
    let list = json!({"type": "array", "items": {"type": "string"}});
    json!({
        "type": "object",
        "required": ["summary"],
        "additionalProperties": false,
        "properties": {
            "summary": {"type": "string", "minLength": 1},
            "artifacts": list,
            "files_changed": list,
            "tests_run": list,
            "unresolved": list
        }
    })
}

/// The `report_submit` pseudo-tool offered to subagents.
pub fn report_tool_spec() -> ToolSpec {
    ToolSpec {
        name: REPORT_TOOL.into(),
        description: "Submit the final structured report of this task. Call it once, when done \
                      or when you cannot continue."
            .into(),
        input_schema: report_schema(),
    }
}

/// Parse `report_submit` arguments (error message never echoes values).
pub fn parse_report(args: &Value) -> Result<AgentReport, String> {
    schema::validate(&report_schema(), args).map_err(|e| format!("invalid report: {e}"))?;
    let mut report: AgentReport =
        serde_json::from_value(args.clone()).map_err(|_| "invalid report".to_owned())?;
    report.summary = redact_secrets(&report.summary).into_owned();
    Ok(report)
}

/// Everything a subagent run needs besides its profile.
#[derive(Clone)]
pub struct SubagentContext {
    /// Chosen by the caller's router according to `profile.model_policy`.
    pub provider: Arc<dyn Provider>,
    pub model: String,
    pub host: Arc<dyn AgentHost>,
    /// The full registry; the profile selects a subset.
    pub tools: Arc<ToolRegistry>,
    pub policy: Arc<PolicyEngine>,
    pub ui_locale: String,
    /// Parent task (the subagent's task becomes its child).
    pub parent_task_id: Option<i64>,
    /// Whether the parent turn that spawned the subagent was tainted by external content; the
    /// subagent then starts tainted (its tool calls ask). Taint is never laundered.
    pub parent_tainted: bool,
    /// The parent conversation's real user texts. The subagent's task text is model-written and
    /// never confirms a target; only these do (HIGH_IMPACT targets must come from the user).
    pub user_texts: Vec<String>,
}

/// Run `task` with an isolated context (only the task text; no parent conversation). Creates a
/// `subagent` task (child of `parent_task_id`) and moves it to succeeded / failed / cancelled.
/// If the model finishes without `report_submit`, the report's summary is its final text and
/// `unresolved` says no structured report was produced.
pub async fn run_subagent(
    ctx: &SubagentContext,
    profile: &AgentProfile,
    task: &str,
    control: RunControl,
) -> Result<AgentReport, AgentError> {
    let tools = ctx
        .tools
        .subset(&profile.tools)
        .map_err(|e| AgentError::Internal(format!("profile {}: {e}", profile.name)))?;
    let internal = |e: crate::host::HostError| AgentError::Internal(e.to_string());
    let mut new_task = NewTask::new("subagent", profile.name.clone());
    new_task.parent_id = ctx.parent_task_id;
    new_task.payload = json!({
        "profile": profile.name,
        "taskClass": profile.model_policy.task_class,
        "privacyTier": profile.model_policy.privacy_tier,
    });
    let task_id = ctx.host.create_task(new_task).map_err(internal)?;
    ctx.host
        .set_task_status(task_id, TaskStatus::Running, None)
        .map_err(internal)?;

    let system_prompt = SystemPromptBuilder::new(&ctx.ui_locale)
        .with_report(true)
        .section(profile.system_prompt.clone())
        .build();
    let config = AgentConfig {
        name: profile.name.clone(),
        system_prompt,
        guidance: None,
        task_class: profile.model_policy.task_class.clone(),
        budget: profile.budget,
        planner: false,
        temperature: None,
        task_id: Some(task_id),
        initially_tainted: ctx.parent_tainted,
        confirmed_user_texts: Some(ctx.user_texts.clone()),
    };
    let agent = Agent::new(
        ctx.provider.clone(),
        ctx.model.clone(),
        ctx.host.clone(),
        Arc::new(tools),
        ctx.policy.clone(),
        config,
    )
    .with_report_tool();

    match agent.run(vec![Message::user(task)], control).await {
        Ok(outcome) => {
            let report = outcome.report.unwrap_or_else(|| AgentReport {
                summary: redact_secrets(&outcome.final_text).into_owned(),
                unresolved: vec!["subagent ended without a structured report".into()],
                ..AgentReport::default()
            });
            ctx.host
                .set_task_status(task_id, TaskStatus::Succeeded, None)
                .map_err(internal)?;
            Ok(report)
        }
        Err(e) => {
            let (status, code) = if e.is_cancelled() {
                (TaskStatus::Cancelled, codes::CANCELLED)
            } else {
                (TaskStatus::Failed, e.code())
            };
            let _ = ctx.host.set_task_status(
                task_id,
                status,
                Some(TaskErrorInfo::new(code, redact_secrets(&e.to_string()))),
            );
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_parsing() {
        let r = parse_report(&json!({"summary": "done", "files_changed": ["a.rs"],
                                     "tests_run": ["cargo test"]}))
        .unwrap();
        assert_eq!(r.files_changed, vec!["a.rs"]);
        assert_eq!(r.tests_run, vec!["cargo test"]);
        assert!(parse_report(&json!({"artifacts": []})).is_err());
        assert!(parse_report(&json!({"summary": "x", "extra": 1})).is_err());
        assert_eq!(
            serde_json::to_value(&r).unwrap()["filesChanged"],
            json!(["a.rs"])
        );
    }
}
