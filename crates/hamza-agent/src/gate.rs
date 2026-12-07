//! The policy gate: the only way to execute a tool (SECURITY_ARCHITECTURE §4.3).
//!
//! schema validation → prepare → real targets → `PolicyEngine::evaluate` (risk, grants, taint)
//! → allow | ask (preview → host approval) | deny → TOCTOU re-check of resolved paths → audit
//! `started` → execute (timeout, cancellation, retries only when retry-safe, heavy-model lock)
//! → verify → audit outcome → result for the model (external output wrapped as data).
//!
//! Bypass is structurally impossible: [`crate::Tool::execute`] needs a [`crate::ToolContext`],
//! which needs an [`Authorized`] proof, whose only constructor is private to this module and is
//! called only after an allow/approve decision and a successful `started` audit append.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Next approval id (see `Decision::Ask`).
static APPROVAL_SEQ: AtomicU64 = AtomicU64::new(1);

use hamza_policy::{
    ActionRequest, Decision, GrantScope, Origin, PolicyEngine, ResolvedPath, RiskLevel, Target,
    redact_secrets,
};
use hamza_providers::Message;
use hamza_tasks::{HeavyModelLock, RetryPolicy, RunError, StepStatus, TaskStatus, run_with_retry};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::error::{AgentError, codes};
use crate::event::AgentEvent;
use crate::host::{
    AgentAuditEvent, AgentHost, ApprovalDecision, ApprovalRequest, AuditDecisionKind,
    GrantProposal, StepUpdate,
};
use crate::schema;
use crate::taint;
use crate::tool::{Tool, ToolContext, ToolError, ToolOutput, ToolRegistry};

/// Proof that the gate authorized one execution. Cannot be constructed outside this module.
pub struct Authorized {
    _private: (),
}

impl Authorized {
    fn new() -> Self {
        Self { _private: () }
    }

    /// Unit tests of individual tools inside this crate.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self::new()
    }
}

/// One proposed tool call.
pub struct GateCall<'a> {
    pub call_id: &'a str,
    pub tool: &'a str,
    pub input: Value,
    /// Taint of the turn that proposed the call.
    pub intent_origin: Origin,
    /// Conversation so far (for `targets_confirmed_by_user`).
    pub messages: &'a [Message],
    /// When set, ONLY these texts count as user-authored for target confirmation (used when
    /// the conversation's `user` messages were written by a model, e.g. a subagent task).
    pub confirmed_user_texts: Option<&'a [String]>,
    pub task_id: Option<i64>,
    pub step_idx: Option<u32>,
}

/// Outcome of one gated tool call (success or a typed failure fed back to the model).
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCallResult {
    pub call_id: String,
    pub tool: String,
    pub ok: bool,
    /// Text for the model's `ToolResult` (external output already wrapped).
    pub content: String,
    pub error_code: Option<&'static str>,
    /// Redacted human-readable summary / error message.
    pub summary: String,
    /// Redacted output for persistence (`task_steps.output`).
    pub output: Option<Value>,
    pub origin: Origin,
    pub attempts: u32,
}

impl ToolCallResult {
    /// A typed failure (also used by the loop for calls it refuses itself).
    pub(crate) fn failure(call_id: &str, tool: &str, code: &'static str, message: &str) -> Self {
        let message = redact_secrets(message).into_owned();
        Self {
            call_id: call_id.to_owned(),
            tool: tool.to_owned(),
            ok: false,
            content: json!({"error": {"code": code, "message": message}}).to_string(),
            error_code: Some(code),
            summary: message,
            output: None,
            origin: Origin::ToolTrusted,
            attempts: 0,
        }
    }
}

/// Gate configuration and dependencies.
pub struct PolicyGate {
    policy: Arc<PolicyEngine>,
    host: Arc<dyn AgentHost>,
    tools: Arc<ToolRegistry>,
    actor: String,
    heavy: Option<HeavyModelLock>,
    retry: RetryPolicy,
}

impl PolicyGate {
    pub fn new(
        policy: Arc<PolicyEngine>,
        host: Arc<dyn AgentHost>,
        tools: Arc<ToolRegistry>,
        actor: impl Into<String>,
    ) -> Self {
        Self {
            policy,
            host,
            tools,
            actor: actor.into(),
            heavy: None,
            retry: RetryPolicy::default(),
        }
    }

    pub fn with_heavy_lock(mut self, lock: HeavyModelLock) -> Self {
        self.heavy = Some(lock);
        self
    }

    pub fn with_retry_policy(mut self, retry: RetryPolicy) -> Self {
        self.retry = retry;
        self
    }

    pub fn tools(&self) -> &ToolRegistry {
        &self.tools
    }

    /// Evaluate and (if allowed / approved) execute one call. Typed failures (unknown tool,
    /// invalid arguments, policy/approval denial, tool error, timeout, verification failure)
    /// come back as `Ok` with `ok == false` so the model sees them as tool errors. `Err` is
    /// returned only for cancellation and host failures, which end the run.
    pub async fn run_tool(
        &self,
        call: GateCall<'_>,
        cancel: &CancellationToken,
    ) -> Result<ToolCallResult, AgentError> {
        if cancel.is_cancelled() {
            return Err(AgentError::Cancelled);
        }
        let Some(tool) = self.tools.get(call.tool).cloned() else {
            let r = ToolCallResult::failure(
                call.call_id,
                call.tool,
                codes::TOOL_FAILED,
                &format!("unknown tool {:?}", call.tool),
            );
            self.emit_finished(&r);
            return Ok(r);
        };
        let d = tool.descriptor().clone();
        self.host.emit(AgentEvent::ToolProposed {
            call_id: call.call_id.to_owned(),
            tool: d.name.clone(),
            capability: d.capability.clone(),
            risk: d.risk,
            task_id: call.task_id,
            step_idx: call.step_idx,
        });

        // 1. Schema validation, normalization, real targets.
        let prepared = schema::validate(&d.input_schema, &call.input)
            .map_err(|e| format!("invalid arguments: {e}"))
            .and_then(|()| tool.prepare(call.input.clone()).map_err(|e| e.to_string()))
            .and_then(|input| {
                tool.targets(&input)
                    .map(|t| (input, t))
                    .map_err(|e| e.to_string())
            });
        let (input, targets) = match prepared {
            Ok(v) => v,
            Err(msg) => {
                let r = ToolCallResult::failure(call.call_id, &d.name, codes::TOOL_FAILED, &msg);
                self.emit_finished(&r);
                return Ok(r);
            }
        };

        // 2. Policy evaluation.
        let request = ActionRequest {
            capability: d.capability.clone(),
            declared_risk: d.risk,
            targets: targets.clone(),
            intent_origin: call.intent_origin,
            targets_confirmed_by_user: match call.confirmed_user_texts {
                Some(texts) => taint::targets_confirmed_by_user(&targets, texts),
                None => {
                    taint::targets_confirmed_by_user(&targets, &taint::user_texts(call.messages))
                }
            },
        };
        let eval = self
            .policy
            .evaluate(&request, &self.host.grants(), self.host.now_unix());
        let risk = eval.effective_risk;
        let canonical = canonical_targets(&targets, &eval.resolved_paths);
        let audit = |decision, approved_by: Option<&str>, outcome: &str, detail: Option<&str>| {
            self.host
                .audit(AgentAuditEvent {
                    task_id: call.task_id,
                    actor: self.actor.clone(),
                    capability: d.capability.clone(),
                    targets: canonical.clone(),
                    risk,
                    decision,
                    approved_by: approved_by.map(str::to_owned),
                    outcome: outcome.to_owned(),
                    detail: detail.map(|s| redact_secrets(s).into_owned()),
                })
                .map_err(|e| AgentError::Internal(e.to_string()))
        };

        let (decision_kind, approved_by) = match eval.decision {
            Decision::Deny { reason } => {
                audit(
                    AuditDecisionKind::Denied,
                    None,
                    codes::POLICY_DENIED,
                    Some(&reason),
                )?;
                let r = ToolCallResult::failure(
                    call.call_id,
                    &d.name,
                    codes::POLICY_DENIED,
                    &format!("denied by policy: {reason}"),
                );
                self.emit_finished(&r);
                return Ok(r);
            }
            Decision::Allow => (AuditDecisionKind::Auto, None),
            Decision::Ask { reasons } => {
                let can_always_allow = risk.is_pre_approvable();
                let proposals = if can_always_allow {
                    grant_proposals(&d.capability, &targets, &eval.resolved_paths, risk)
                } else {
                    Vec::new()
                };
                // Process-wide sequence: unique across runs and never derived from model output
                // (call ids come from the model/adapter and repeat between runs).
                let approval_id =
                    format!("approval-{}", APPROVAL_SEQ.fetch_add(1, Ordering::Relaxed));
                let preview = tool.preview(&input);
                audit(
                    AuditDecisionKind::Asked,
                    None,
                    "pending",
                    Some(&reasons.join("; ")),
                )?;
                self.set_waiting(&call, true)?;
                self.host.emit(AgentEvent::ApprovalRequested {
                    approval_id: approval_id.clone(),
                    call_id: call.call_id.to_owned(),
                    tool: d.name.clone(),
                    capability: d.capability.clone(),
                    risk,
                    preview: preview.clone(),
                    reasons: reasons.clone(),
                    can_always_allow,
                    task_id: call.task_id,
                    step_idx: call.step_idx,
                });
                let request = ApprovalRequest {
                    approval_id: approval_id.clone(),
                    call_id: call.call_id.to_owned(),
                    tool: d.name.clone(),
                    capability: d.capability.clone(),
                    risk,
                    preview,
                    reasons,
                    can_always_allow,
                    grant_proposals: proposals.clone(),
                    task_id: call.task_id,
                    step_idx: call.step_idx,
                };
                let decision = tokio::select! {
                    biased;
                    _ = cancel.cancelled() => None,
                    d = self.host.request_approval(request, cancel.child_token()) => Some(d),
                };
                // A host that answers because the run was cancelled must not turn the
                // cancellation into a user decision.
                let decision = decision.filter(|_| !cancel.is_cancelled());
                let Some(decision) = decision else {
                    audit(AuditDecisionKind::Asked, None, codes::CANCELLED, None)?;
                    return Err(AgentError::Cancelled);
                };
                let (approved, always) = match decision {
                    ApprovalDecision::Approve { always_allow } => (true, always_allow),
                    ApprovalDecision::Deny => (false, false),
                };
                self.host.emit(AgentEvent::ApprovalResolved {
                    approval_id: approval_id.clone(),
                    approved,
                    always_allow: approved && always && can_always_allow,
                });
                if !approved {
                    audit(
                        AuditDecisionKind::Denied,
                        Some("user"),
                        codes::APPROVAL_DENIED,
                        None,
                    )?;
                    self.set_waiting(&call, false)?;
                    let r = ToolCallResult::failure(
                        call.call_id,
                        &d.name,
                        codes::APPROVAL_DENIED,
                        "the user denied this action",
                    );
                    self.emit_finished(&r);
                    return Ok(r);
                }
                if always && can_always_allow {
                    for p in &proposals {
                        if let Err(e) = self.host.create_grant_from_approval(&approval_id, p) {
                            // The one-time approval still stands; report the failed grant.
                            self.host.emit(AgentEvent::Error {
                                code: codes::INTERNAL.into(),
                                message: redact_secrets(&e.to_string()).into_owned(),
                            });
                        }
                    }
                }
                self.set_waiting(&call, false)?;
                (AuditDecisionKind::Approved, Some("user"))
            }
        };

        // 3. TOCTOU: the paths must still resolve to what was evaluated / approved.
        if let Err(reason) = self.recheck(&targets, &eval.resolved_paths) {
            audit(
                AuditDecisionKind::Denied,
                approved_by,
                codes::POLICY_DENIED,
                Some(&reason),
            )?;
            let r = ToolCallResult::failure(
                call.call_id,
                &d.name,
                codes::POLICY_DENIED,
                &format!("denied by policy: {reason}"),
            );
            self.emit_finished(&r);
            return Ok(r);
        }

        // 4. Audit before execution; no record, no execution.
        audit(decision_kind, approved_by, "started", None)?;

        let _heavy = match &self.heavy {
            Some(lock) if d.heavy => match lock.acquire(&d.name, cancel).await {
                Ok(p) => Some(p),
                Err(_) => {
                    audit(decision_kind, approved_by, codes::CANCELLED, None)?;
                    return Err(AgentError::Cancelled);
                }
            },
            _ => None,
        };

        // 5. Execute.
        self.host.emit(AgentEvent::ToolStarted {
            call_id: call.call_id.to_owned(),
            tool: d.name.clone(),
        });
        let resolved = eval.resolved_paths.clone();
        let exec = run_with_retry(
            self.retry,
            d.retry_safe,
            Some(d.timeout),
            cancel,
            |_attempt| {
                let tool: Arc<dyn Tool> = tool.clone();
                let input = input.clone();
                let ctx = ToolContext::new(
                    Authorized::new(),
                    cancel.child_token(),
                    resolved.clone(),
                    call.call_id.to_owned(),
                    call.task_id,
                );
                async move { tool.execute(input, &ctx).await }
            },
        )
        .await;

        let fail = |code: &'static str, message: String, attempts: u32| {
            let mut r = ToolCallResult::failure(call.call_id, &d.name, code, &message);
            r.attempts = attempts;
            r
        };
        let result = match exec {
            Err(RunError::Cancelled)
            | Err(RunError::Failed {
                error: ToolError::Cancelled,
                ..
            }) if cancel.is_cancelled() => {
                audit(decision_kind, approved_by, codes::CANCELLED, None)?;
                let r = fail(codes::CANCELLED, "cancelled".into(), 0);
                self.emit_finished(&r);
                return Err(AgentError::Cancelled);
            }
            Err(RunError::Cancelled) => fail(codes::CANCELLED, "cancelled".into(), 0),
            Err(RunError::TimedOut { attempts }) => fail(
                codes::TOOL_TIMEOUT,
                format!("timed out after {} ms", d.timeout.as_millis()),
                attempts,
            ),
            Err(RunError::Failed { error, attempts }) => {
                fail(codes::TOOL_FAILED, error.to_string(), attempts)
            }
            Ok((output, attempts)) => match tool.verify(&input, &output) {
                Err(e) => fail(codes::TOOL_FAILED, e.to_string(), attempts),
                Ok(()) => success(call.call_id, &d.name, &output, attempts),
            },
        };
        let outcome = match result.error_code {
            None => "ok".to_owned(),
            Some(code) => format!("error:{code}"),
        };
        audit(decision_kind, approved_by, &outcome, Some(&result.summary))?;
        self.emit_finished(&result);
        Ok(result)
    }

    fn emit_finished(&self, r: &ToolCallResult) {
        self.host.emit(AgentEvent::ToolFinished {
            call_id: r.call_id.clone(),
            tool: r.tool.clone(),
            ok: r.ok,
            summary: r.summary.clone(),
            error_code: r.error_code.map(str::to_owned),
        });
    }

    /// Mirror an approval wait in plan task / step state (plan steps only; a plain chat-level
    /// call does not touch task state).
    fn set_waiting(&self, call: &GateCall<'_>, waiting: bool) -> Result<(), AgentError> {
        let (Some(task_id), Some(idx)) = (call.task_id, call.step_idx) else {
            return Ok(());
        };
        let internal = |e: crate::host::HostError| AgentError::Internal(e.to_string());
        {
            let status = if waiting {
                StepStatus::WaitingApproval
            } else {
                StepStatus::Running
            };
            self.host
                .set_step_status(task_id, idx, StepUpdate::status(status))
                .map_err(internal)?;
            self.host.emit(AgentEvent::StepStatus {
                task_id,
                idx,
                status,
            });
        }
        let status = if waiting {
            TaskStatus::WaitingApproval
        } else {
            TaskStatus::Running
        };
        self.host
            .set_task_status(task_id, status, None)
            .map_err(internal)
    }

    fn recheck(&self, targets: &[Target], resolved: &[ResolvedPath]) -> Result<(), String> {
        let paths = targets.iter().filter_map(|t| match t {
            Target::Path {
                path, link_mode, ..
            } => Some((path, *link_mode)),
            Target::Identifier(_) => None,
        });
        for ((path, mode), expected) in paths.zip(resolved) {
            self.policy
                .guard()
                .recheck(path, mode, expected)
                .map_err(|e| format!("target changed between check and use: {e}"))?;
        }
        Ok(())
    }
}

fn success(call_id: &str, tool: &str, output: &ToolOutput, attempts: u32) -> ToolCallResult {
    let raw = match &output.content {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let content = if output.origin == Origin::External {
        taint::wrap_external(&format!("tool:{tool}"), &raw)
    } else {
        raw.clone()
    };
    let summary = redact_secrets(&output.summary).into_owned();
    ToolCallResult {
        call_id: call_id.to_owned(),
        tool: tool.to_owned(),
        ok: true,
        content,
        error_code: None,
        output: Some(json!({
            "summary": summary,
            "result": redact_secrets(&raw),
            "origin": output.origin,
        })),
        summary,
        origin: output.origin,
        attempts,
    }
}

/// Canonical target strings for audit: resolved paths in order, identifiers as given.
fn canonical_targets(targets: &[Target], resolved: &[ResolvedPath]) -> Vec<String> {
    let mut paths = resolved.iter();
    targets
        .iter()
        .map(|t| match t {
            Target::Path { path, .. } => paths.next().map_or_else(
                || path.display().to_string(),
                |r| r.path.display().to_string(),
            ),
            Target::Identifier(id) => id.clone(),
        })
        .collect()
}

/// What "always allow" would grant: the parent directory of each written/read path, each
/// identifier exactly, or `Any` for untargeted capabilities. Never offered for HIGH_IMPACT.
fn grant_proposals(
    capability: &str,
    targets: &[Target],
    resolved: &[ResolvedPath],
    risk: RiskLevel,
) -> Vec<GrantProposal> {
    let mut scopes: Vec<GrantScope> = Vec::new();
    if targets.is_empty() {
        scopes.push(GrantScope::Any);
    }
    let mut paths = resolved.iter();
    for t in targets {
        let scope = match t {
            Target::Path { .. } => paths
                .next()
                .and_then(|r| r.path.parent())
                .map(|p| GrantScope::PathTree(p.to_path_buf())),
            Target::Identifier(id) => Some(GrantScope::Identifier(id.clone())),
        };
        if let Some(s) = scope
            && !scopes.contains(&s)
        {
            scopes.push(s);
        }
    }
    scopes
        .into_iter()
        .map(|scope| GrantProposal {
            capability: capability.to_owned(),
            scope,
            max_risk: risk,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hamza_policy::{Access, LinkMode};
    use std::path::PathBuf;

    #[test]
    fn proposals_scope_to_parent_dirs_and_identifiers() {
        let targets = vec![
            Target::Path {
                path: "/w/notes/a.md".into(),
                access: Access::Write,
                link_mode: LinkMode::FollowFinal,
            },
            Target::Identifier("com.apple.Safari".into()),
        ];
        let resolved = vec![ResolvedPath {
            path: PathBuf::from("/w/notes/a.md"),
            exists: false,
            is_symlink: false,
        }];
        let p = grant_proposals("x.y", &targets, &resolved, RiskLevel::Modifying);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].scope, GrantScope::PathTree("/w/notes".into()));
        assert_eq!(
            p[1].scope,
            GrantScope::Identifier("com.apple.Safari".into())
        );
        let any = grant_proposals("system.time", &[], &[], RiskLevel::ReadOnly);
        assert_eq!(any[0].scope, GrantScope::Any);
        assert_eq!(
            canonical_targets(&targets, &resolved),
            vec!["/w/notes/a.md".to_string(), "com.apple.Safari".to_string()]
        );
    }
}
