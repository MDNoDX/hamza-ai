//! HAMZA agent loop (ARCHITECTURE §4.2, §4.4).
//!
//! - [`Agent`]: streams model turns from an `Arc<dyn Provider>`, executes tool calls through the
//!   [`PolicyGate`] (the only execution path), runs structured plans (`plan_submit`), honours
//!   [`RunControl`] (cancel / pause / mid-run instructions) and budgets.
//! - [`AgentHost`]: what the application (hamza-core) provides — grants, approvals, grant
//!   creation, audit, UI events, usage ledger, task persistence.
//! - [`Tool`] / [`ToolRegistry`]: tool contract; [`tools`] holds the Phase 4 demo tools.
//! - [`run_subagent`]: subagents as configurations returning an [`AgentReport`].

mod agent;
mod error;
mod event;
mod gate;
mod host;
mod instant;
mod planner;
mod prompt;
mod schema;
mod subagent;
mod taint;
mod tool;
pub mod tools;

pub use agent::{
    Agent, AgentConfig, Budget, RunControl, RunController, RunOutcome, opening_request,
};
pub use error::{AgentError, codes};
pub use event::{AgentEvent, PlanStepView};
pub use gate::{Authorized, GateCall, PolicyGate, ToolCallResult};
pub use host::{
    AgentAuditEvent, AgentHost, ApprovalDecision, ApprovalRequest, AuditDecisionKind,
    GrantProposal, HostError, StepUpdate, UsageOutcome, UsageRecord,
};
pub use instant::{InstantCommand, parse as parse_instant};
pub use planner::{MAX_PLAN_STEPS, ValidatedPlan, plan_tool_spec, validate_plan};
pub use prompt::{SPOKEN_STYLE, SystemPromptBuilder, UiLocale};
pub use schema::validate as validate_schema;
pub use subagent::{
    AgentProfile, AgentReport, ModelPolicy, SubagentContext, parse_report, report_tool_spec,
    run_subagent,
};
pub use taint::{
    EXTERNAL_CLOSE, EXTERNAL_OPEN, history_has_external, targets_confirmed_by_user, wrap_external,
};
pub use tool::{
    PLAN_TOOL, REPORT_TOOL, RegistryError, Tool, ToolContext, ToolDescriptor, ToolError,
    ToolOutput, ToolPreview, ToolRegistry, is_valid_tool_name,
};
