//! Tool trait and registry (ARCHITECTURE §4.1/§4.2).
//!
//! A tool never runs on its own: [`Tool::execute`] needs a [`ToolContext`], and a context can
//! only be built by the policy gate (`crate::gate`) after an allow / approve decision, so there
//! is no code path that executes a tool without a policy evaluation and an audit record.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use hamza_policy::{Origin, ResolvedPath, RiskLevel, Target};
use hamza_providers::ToolSpec;
use serde::Serialize;
use serde_json::Value;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

use crate::gate::Authorized;

/// Names reserved for the agent's own structured-output pseudo-tools.
pub const PLAN_TOOL: &str = "plan_submit";
pub const REPORT_TOOL: &str = "report_submit";

/// Static description of a tool.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolDescriptor {
    /// Model-facing name, `^[a-zA-Z0-9_-]{1,64}$` (Anthropic/OpenAI reject dots).
    pub name: String,
    /// Dotted capability id used by grants and audit, e.g. `notes.create`.
    pub capability: String,
    pub description: String,
    /// JSON Schema (object) for the arguments.
    pub input_schema: Value,
    /// Declared risk; the policy engine may only raise it.
    pub risk: RiskLevel,
    /// Per-attempt timeout.
    pub timeout: Duration,
    /// Safe to run again after a failure or timeout (idempotent / no partial side effects).
    pub retry_safe: bool,
    /// Stops promptly when the context's cancellation token fires.
    pub cancellable: bool,
    /// Needs the heavy-model lock (GPU/RAM-heavy job).
    pub heavy: bool,
}

/// Exact human-readable preview shown in the approval dialog.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolPreview {
    /// One sentence: what will happen.
    pub summary: String,
    /// Extra lines (e.g. the first lines of a file to be written).
    pub details: Vec<String>,
    /// Targets as the user should read them (paths, identifiers).
    pub targets: Vec<String>,
}

/// Result of a successful execution.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    /// Structured result returned to the model (JSON-encoded).
    pub content: Value,
    /// Where the content came from. `External` content is wrapped in a data block and taints
    /// later turns.
    pub origin: Origin,
    /// Short human-readable summary for the UI and audit (no secrets).
    pub summary: String,
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum ToolError {
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("{0}")]
    Failed(String),
    #[error("verification failed: {0}")]
    VerifyFailed(String),
    #[error("cancelled")]
    Cancelled,
}

/// Execution context. Only the policy gate can build one (it holds an [`Authorized`] proof).
pub struct ToolContext {
    cancel: CancellationToken,
    resolved: Vec<ResolvedPath>,
    call_id: String,
    task_id: Option<i64>,
    _auth: Authorized,
}

impl ToolContext {
    pub(crate) fn new(
        auth: Authorized,
        cancel: CancellationToken,
        resolved: Vec<ResolvedPath>,
        call_id: String,
        task_id: Option<i64>,
    ) -> Self {
        Self {
            cancel,
            resolved,
            call_id,
            task_id,
            _auth: auth,
        }
    }

    /// Fires when the run, task or step is cancelled. Long-running tools must observe it.
    pub fn cancel_token(&self) -> &CancellationToken {
        &self.cancel
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// Canonical paths the policy decision was made for (re-checked right before execution),
    /// in the order of the tool's `Target::Path` targets. Act on these, not on raw input.
    pub fn resolved_paths(&self) -> &[ResolvedPath] {
        &self.resolved
    }

    pub fn call_id(&self) -> &str {
        &self.call_id
    }

    pub fn task_id(&self) -> Option<i64> {
        self.task_id
    }
}

#[async_trait]
pub trait Tool: Send + Sync {
    fn descriptor(&self) -> &ToolDescriptor;

    /// Normalize validated input before targets/preview/execute (e.g. fix a generated file name
    /// so the approved target and the executed target are identical). Runs after schema
    /// validation, so it may add fields the model could not supply.
    fn prepare(&self, input: Value) -> Result<Value, ToolError> {
        Ok(input)
    }

    /// Real targets for the policy engine (paths with access mode, identifiers).
    fn targets(&self, input: &Value) -> Result<Vec<Target>, ToolError>;

    /// Exact preview of what `execute` will do with this input.
    fn preview(&self, input: &Value) -> ToolPreview;

    /// Perform the action. Only callable through the policy gate.
    async fn execute(&self, input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError>;

    /// Post-condition check after a successful execution.
    fn verify(&self, input: &Value, output: &ToolOutput) -> Result<(), ToolError>;
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum RegistryError {
    #[error("invalid tool name {0:?}: must match ^[a-zA-Z0-9_-]{{1,64}}$")]
    InvalidName(String),
    #[error("tool name {0:?} is reserved")]
    Reserved(String),
    #[error("tool {0:?} is already registered")]
    Duplicate(String),
    #[error("tool {0:?} has an empty capability id")]
    EmptyCapability(String),
    #[error("tool {0:?} input schema must be a JSON object schema")]
    BadSchema(String),
    #[error("unknown tool {0:?}")]
    Unknown(String),
}

/// `^[a-zA-Z0-9_-]{1,64}$`
pub fn is_valid_tool_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The set of tools offered to the model.
#[derive(Clone, Default)]
pub struct ToolRegistry {
    tools: Vec<Arc<dyn Tool>>,
    by_name: HashMap<String, usize>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, tool: Arc<dyn Tool>) -> Result<(), RegistryError> {
        let d = tool.descriptor();
        if !is_valid_tool_name(&d.name) {
            return Err(RegistryError::InvalidName(d.name.clone()));
        }
        if d.name == PLAN_TOOL || d.name == REPORT_TOOL {
            return Err(RegistryError::Reserved(d.name.clone()));
        }
        if self.by_name.contains_key(&d.name) {
            return Err(RegistryError::Duplicate(d.name.clone()));
        }
        if d.capability.trim().is_empty() {
            return Err(RegistryError::EmptyCapability(d.name.clone()));
        }
        if d.input_schema.get("type").and_then(Value::as_str) != Some("object") {
            return Err(RegistryError::BadSchema(d.name.clone()));
        }
        self.by_name.insert(d.name.clone(), self.tools.len());
        self.tools.push(tool);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Arc<dyn Tool>> {
        self.by_name.get(name).and_then(|&i| self.tools.get(i))
    }

    pub fn names(&self) -> Vec<String> {
        self.tools
            .iter()
            .map(|t| t.descriptor().name.clone())
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    pub fn len(&self) -> usize {
        self.tools.len()
    }

    /// Provider-facing specs.
    pub fn specs(&self) -> Vec<ToolSpec> {
        self.tools
            .iter()
            .map(|t| {
                let d = t.descriptor();
                ToolSpec {
                    name: d.name.clone(),
                    description: d.description.clone(),
                    input_schema: d.input_schema.clone(),
                }
            })
            .collect()
    }

    /// A registry with only the named tools (subagent tool subsets).
    pub fn subset(&self, names: &[String]) -> Result<ToolRegistry, RegistryError> {
        let mut out = ToolRegistry::new();
        for name in names {
            let tool = self
                .get(name)
                .ok_or_else(|| RegistryError::Unknown(name.clone()))?;
            out.register(tool.clone())?;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_follow_provider_rules() {
        for ok in ["notes_create", "system-time", "a", &"x".repeat(64)] {
            assert!(is_valid_tool_name(ok), "{ok}");
        }
        for bad in ["", "notes.create", "has space", "ü", &"x".repeat(65)] {
            assert!(!is_valid_tool_name(bad), "{bad}");
        }
    }
}
