//! Structured planner: the `plan_submit` pseudo-tool (portable across providers: a plain tool
//! call, no provider-specific structured output needed) and plan validation.
//!
//! Contract (offered to the model when the planner is enabled):
//! `plan_submit({goal: string, steps: [{title: string, tool: <registered tool name>,
//! inputs: object, depends_on: [step index]}]})`. The plan is accepted only when every tool
//! exists, every `inputs` object validates against that tool's schema, dependency indexes exist
//! and the graph is acyclic. A rejected plan is returned to the model as an `invalid_plan` tool
//! error (it may resubmit). Step inputs are static (no references to earlier step outputs).

use hamza_providers::ToolSpec;
use hamza_tasks::NewStep;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::AgentError;
use crate::event::PlanStepView;
use crate::schema;
use crate::tool::{PLAN_TOOL, ToolRegistry};

/// Hard cap on plan length (also bounded by the remaining tool-call budget).
pub const MAX_PLAN_STEPS: usize = 20;

#[derive(Debug, Deserialize)]
struct RawPlan {
    goal: String,
    steps: Vec<RawStep>,
}

#[derive(Debug, Deserialize)]
struct RawStep {
    title: String,
    tool: String,
    inputs: Value,
    #[serde(default)]
    depends_on: Vec<u32>,
}

/// A plan that passed validation.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedPlan {
    pub goal: String,
    /// Ready for `TaskStore::save_plan` (risk and retry_safe come from the tool descriptors).
    pub steps: Vec<NewStep>,
    pub views: Vec<PlanStepView>,
}

/// The `plan_submit` tool spec; `tool` is restricted to the registered tool names.
pub fn plan_tool_spec(tools: &ToolRegistry) -> ToolSpec {
    ToolSpec {
        name: PLAN_TOOL.into(),
        description: "Submit a multi-step plan when the request needs two or more tool \
                      actions. Call it alone; the steps run in dependency order, each with \
                      its own permission check, and you then receive all step results."
            .into(),
        input_schema: plan_schema(&tools.names()),
    }
}

fn plan_schema(tool_names: &[String]) -> Value {
    json!({
        "type": "object",
        "required": ["goal", "steps"],
        "additionalProperties": false,
        "properties": {
            "goal": {"type": "string", "minLength": 1, "maxLength": 500,
                     "description": "What the plan achieves, in the user's language."},
            "steps": {
                "type": "array", "minItems": 1, "maxItems": MAX_PLAN_STEPS,
                "items": {
                    "type": "object",
                    "required": ["title", "tool", "inputs"],
                    "additionalProperties": false,
                    "properties": {
                        "title": {"type": "string", "minLength": 1, "maxLength": 200},
                        "tool": {"type": "string", "enum": tool_names},
                        "inputs": {"type": "object"},
                        "depends_on": {"type": "array", "items": {"type": "integer", "minimum": 0}}
                    }
                }
            }
        }
    })
}

/// Parse and validate `plan_submit` arguments. `max_steps` is the remaining tool-call budget
/// (capped at [`MAX_PLAN_STEPS`]).
pub fn validate_plan(
    args: &Value,
    tools: &ToolRegistry,
    max_steps: usize,
) -> Result<ValidatedPlan, AgentError> {
    let invalid = |m: String| AgentError::InvalidPlan(m);
    schema::validate(&plan_schema(&tools.names()), args).map_err(invalid)?;
    let raw: RawPlan = serde_json::from_value(args.clone())
        .map_err(|e| invalid(format!("malformed plan: {e}")))?;
    if raw.goal.trim().is_empty() {
        return Err(invalid("goal is empty".into()));
    }
    let limit = max_steps.min(MAX_PLAN_STEPS);
    if raw.steps.len() > limit {
        return Err(invalid(format!(
            "plan has {} steps; at most {limit} are allowed by the remaining budget",
            raw.steps.len()
        )));
    }
    let mut steps = Vec::with_capacity(raw.steps.len());
    let mut views = Vec::with_capacity(raw.steps.len());
    for (idx, s) in raw.steps.into_iter().enumerate() {
        let tool = tools
            .get(&s.tool)
            .ok_or_else(|| invalid(format!("step {idx}: unknown tool {:?}", s.tool)))?;
        let d = tool.descriptor();
        schema::validate(&d.input_schema, &s.inputs)
            .map_err(|e| invalid(format!("step {idx} ({}): invalid inputs: {e}", s.tool)))?;
        let idx = u32::try_from(idx).map_err(|_| invalid("too many steps".into()))?;
        views.push(PlanStepView {
            idx,
            title: s.title.clone(),
            tool: d.name.clone(),
            risk: d.risk,
            depends_on: s.depends_on.clone(),
        });
        steps.push(NewStep {
            title: s.title,
            tool: Some(d.name.clone()),
            inputs: s.inputs,
            risk: d.risk.as_str().to_owned(),
            depends_on: s.depends_on,
            retry_safe: d.retry_safe,
        });
    }
    hamza_tasks::validate_plan(&steps).map_err(|e| match e {
        hamza_tasks::TaskStoreError::InvalidPlan(m) => invalid(m),
        other => invalid(other.to_string()),
    })?;
    Ok(ValidatedPlan {
        goal: raw.goal,
        steps,
        views,
    })
}
