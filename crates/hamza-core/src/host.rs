//! `AgentHost` implementation (grants, approvals, audit, UI events, usage ledger, tasks) and
//! `RoutedProvider` (router plan + fallback behind the agent's single `Provider`).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use hamza_agent::{
    AgentAuditEvent, AgentEvent, AgentHost, ApprovalDecision, ApprovalRequest, AuditDecisionKind,
    GrantProposal, HostError, StepUpdate, UsageRecord,
};
use hamza_audit::{AuditDecision, AuditEntry};
use hamza_policy::{
    Grant, GrantOrigin, redact_for_cloud, redact_secrets, redact_values, sensitive_env_values,
};
use hamza_providers::{
    Attempt, ChatRequest, ChatStream, ContentPart, FallbackPolicy, Locality, ModelRef, Provider,
    ProviderError, ProviderErrorKind, Role, RoutePlan, ToolChoice, estimate_cost,
    run_with_fallback,
};
use hamza_tasks::{NewStep, NewTask, TaskErrorInfo, TaskStatus, TaskStore};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::chat::EventSink;
use crate::ipc::{ChainView, ChatEventView};
use crate::ledger::{self, LedgerEntry};
use crate::{CoreError, Inner, grants};

/// Strip secrets from everything in `req` that did not come from the user's own words (the
/// system prompt with memory, tool results, earlier assistant replies) before a cloud model
/// sees it (research 07 P4). The user's own messages are sent as typed: they chose to send them.
pub(crate) fn redact_request_for_cloud(req: &mut ChatRequest) {
    let env = sensitive_env_values();
    let clean = |s: &mut String| {
        let red = redact_for_cloud(s);
        let red = redact_values(&red, env).into_owned();
        if red != *s {
            *s = red;
        }
    };
    if let Some(system) = req.system.as_mut() {
        clean(system);
    }
    for m in req.messages.iter_mut() {
        // In a user message only the last part is the user's; notes in front are HAMZA's own.
        let own = match m.role {
            Role::User => m.content.len().saturating_sub(1),
            _ => m.content.len(),
        };
        for part in m.content.iter_mut().take(own) {
            match part {
                ContentPart::Text { text } => clean(text),
                ContentPart::ToolResult { content, .. } => clean(content),
                // Arguments may repeat a value from an earlier (local) tool result.
                ContentPart::ToolCall(call) => clean_json(&mut call.arguments, &clean),
                // Signed provider blocks (thinking) go back only to the provider that made them;
                // changing them would break the signature.
                ContentPart::ProviderBlock { .. } => {}
            }
        }
    }
}

/// Apply `clean` to every string (keys stay) inside a JSON value.
fn clean_json(v: &mut serde_json::Value, clean: &impl Fn(&mut String)) {
    match v {
        serde_json::Value::String(s) => clean(s),
        serde_json::Value::Array(items) => items.iter_mut().for_each(|i| clean_json(i, clean)),
        serde_json::Value::Object(map) => map.values_mut().for_each(|i| clean_json(i, clean)),
        _ => {}
    }
}

fn host_err(e: impl std::fmt::Display) -> HostError {
    HostError(redact_secrets(&e.to_string()).into_owned())
}

/// Which model actually served the last request, and how it got there.
#[derive(Debug, Clone)]
pub(crate) struct Served {
    pub served_by: Option<ModelRef>,
    pub attempts: Vec<Attempt>,
    pub retries: u32,
}

/// The agent sees one provider; behind it the router's plan is tried in order (primary, then
/// fallbacks of the same or a stricter privacy tier — the router never offers a less private
/// one). Budgets are re-checked before every request, and the UI is told when a different
/// model than the one announced answers.
pub(crate) struct RoutedProvider {
    plan: RoutePlan,
    /// Models that can answer without tools, used only when every model of `plan` failed
    /// because its key or account is unusable (then the turn is answered as plain text).
    backup: Option<RoutePlan>,
    inner: Arc<Inner>,
    sink: EventSink,
    last: Mutex<Option<Served>>,
    /// The model the UI currently shows for this run.
    shown: Mutex<ModelRef>,
}

impl RoutedProvider {
    pub fn new(plan: RoutePlan, inner: Arc<Inner>, sink: EventSink) -> Self {
        let shown = Mutex::new(plan.primary.clone());
        Self {
            plan,
            backup: None,
            inner,
            sink,
            last: Mutex::new(None),
            shown,
        }
    }

    pub fn with_backup(mut self, backup: Option<RoutePlan>) -> Self {
        self.backup = backup;
        self
    }

    /// The backup chain minus models already tried and providers that are paused or over budget.
    fn usable_backup(&self, tried: &[Attempt]) -> Option<RoutePlan> {
        let backup = self.backup.as_ref()?;
        let benched = self.inner.benched();
        let over = self.inner.over_budget().ok()?;
        let mut chain = backup.chain().filter(|m| {
            !benched.contains_key(&m.provider)
                && !over.contains(&m.provider)
                && !tried
                    .iter()
                    .any(|a| a.provider == m.provider && a.model == m.model)
        });
        let primary = chain.next()?.clone();
        Some(RoutePlan {
            primary,
            fallbacks: chain.cloned().collect(),
            reason: format!("{}; tools dropped after key failures", backup.reason),
        })
    }

    fn take_last(&self) -> Option<Served> {
        self.last.lock().ok().and_then(|mut l| l.take())
    }

    fn set_last(&self, served: Served) {
        if let Ok(mut l) = self.last.lock() {
            *l = Some(served);
        }
    }

    /// The plan without providers whose monthly budget is used up (checked per request, so a
    /// long run or parallel runs stop at the limit).
    fn affordable_plan(&self) -> Result<RoutePlan, ProviderError> {
        let over = self.inner.over_budget().map_err(|e| {
            ProviderError::new(
                ProviderErrorKind::Unavailable,
                &self.plan.primary.provider,
                e.to_string(),
            )
        })?;
        let mut chain = self.plan.chain().filter(|m| !over.contains(&m.provider));
        let Some(primary) = chain.next().cloned() else {
            (self.sink)(ChatEventView::Notice {
                code: "budget_exceeded".into(),
                provider: Some(self.plan.primary.provider.clone()),
            });
            return Err(ProviderError::new(
                ProviderErrorKind::Unavailable,
                &self.plan.primary.provider,
                "monthly budget exceeded",
            ));
        };
        Ok(RoutePlan {
            primary,
            fallbacks: chain.cloned().collect(),
            reason: self.plan.reason.clone(),
        })
    }

    /// A provider whose key was rejected or whose account has no credit is skipped for a while
    /// (the next provider, i.e. another key, serves instead); the user is told once.
    fn bench_failed_keys(&self, attempts: &[hamza_providers::Attempt]) {
        for a in attempts {
            let Some(code) = a.error_code.as_deref() else {
                continue;
            };
            if code != "provider_auth" && code != "provider_billing" {
                continue;
            }
            let already = self.inner.benched().contains_key(&a.provider);
            self.inner.bench(&a.provider, code);
            if !already {
                (self.sink)(ChatEventView::Notice {
                    code: if code == "provider_auth" {
                        "provider_key_failed"
                    } else {
                        "provider_no_credit"
                    }
                    .into(),
                    provider: Some(a.provider.clone()),
                });
            }
        }
    }

    fn announce(&self, served: &ModelRef) {
        let Ok(mut shown) = self.shown.lock() else {
            return;
        };
        if *shown == *served {
            return;
        }
        *shown = served.clone();
        let local = self
            .inner
            .providers
            .entry(&served.provider)
            .is_some_and(|e| e.locality == Locality::Local);
        (self.sink)(ChatEventView::ModelServed {
            provider: served.provider.clone(),
            model: served.model.clone(),
            local,
        });
    }
}

#[async_trait]
impl Provider for RoutedProvider {
    fn id(&self) -> &str {
        &self.plan.primary.provider
    }

    async fn chat(&self, mut req: ChatRequest) -> Result<ChatStream, ProviderError> {
        let plan = self.affordable_plan()?;
        // One request serves the whole chain, so it is redacted if any model in it is in the
        // cloud. A provider missing from the registry counts as cloud.
        let reaches_cloud = plan
            .chain()
            .chain(self.backup.iter().flat_map(|b| b.chain()))
            .any(|m| {
                self.inner
                    .providers
                    .entry(&m.provider)
                    .is_none_or(|e| e.locality != Locality::Local)
            });
        if reaches_cloud {
            redact_request_for_cloud(&mut req);
        }
        let inner = self.inner.clone();
        let get = move |id: &str| inner.build_provider(id);
        let mut result = run_with_fallback(&plan, &get, &req, FallbackPolicy::default()).await;
        if let Err(e) = &result {
            self.bench_failed_keys(&e.attempts);
            // Every tool-capable key failed: answer this turn as text with another provider.
            if e.last.switches_provider()
                && let Some(backup) = self.usable_backup(&e.attempts)
            {
                (self.sink)(ChatEventView::Notice {
                    code: "tools_unavailable".into(),
                    provider: Some(backup.primary.provider.clone()),
                });
                let mut plain = req.clone();
                plain.tools.clear();
                plain.tool_choice = ToolChoice::Auto;
                let (mut attempts, retries) = (e.attempts.clone(), e.retries);
                result = run_with_fallback(&backup, &get, &plain, FallbackPolicy::default())
                    .await
                    .map(|mut o| {
                        attempts.append(&mut o.attempts);
                        o.attempts = attempts.clone();
                        o.retries += retries;
                        o
                    })
                    .map_err(|mut b| {
                        attempts.append(&mut b.attempts);
                        b.attempts = attempts.clone();
                        b.retries += retries;
                        b
                    });
            }
        }
        let attempts = match &result {
            Ok(o) => &o.attempts,
            Err(e) => &e.attempts,
        };
        self.bench_failed_keys(attempts);
        match result {
            Ok(o) => {
                self.announce(&o.served_by);
                self.set_last(Served {
                    served_by: Some(o.served_by),
                    attempts: o.attempts,
                    retries: o.retries,
                });
                Ok(o.stream)
            }
            Err(e) => {
                self.set_last(Served {
                    served_by: None,
                    attempts: e.attempts,
                    retries: e.retries,
                });
                Err(e.last)
            }
        }
    }

    async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        Ok(Vec::new())
    }
}

/// The host of one chat run.
pub(crate) struct CoreHost {
    inner: Arc<Inner>,
    sink: EventSink,
    /// `None` for a run answered without a model (instant commands).
    routed: Option<Arc<RoutedProvider>>,
    run_id: String,
}

impl CoreHost {
    pub fn new(
        inner: Arc<Inner>,
        sink: EventSink,
        routed: Arc<RoutedProvider>,
        run_id: String,
    ) -> Self {
        Self {
            inner,
            sink,
            routed: Some(routed),
            run_id,
        }
    }

    /// Host of a run that uses tools but no model (instant commands).
    pub fn without_model(inner: Arc<Inner>, sink: EventSink, run_id: String) -> Self {
        Self {
            inner,
            sink,
            routed: None,
            run_id,
        }
    }

    /// Fail closed (P-21): checked live before every grant lookup, approval and grant
    /// creation, so a chain or anchor that breaks mid-run stops pre-approvals at once.
    /// Full O(n) check, for rare user-driven security decisions (approvals, new grants).
    fn integrity_full_ok(&self) -> bool {
        self.inner.integrity().is_ok_and(|c| c == ChainView::Valid)
    }

    fn integrity_ok(&self) -> bool {
        self.inner
            .integrity_live()
            .is_ok_and(|c| c == ChainView::Valid)
    }

    fn with_tasks<T>(
        &self,
        f: impl FnOnce(&TaskStore<'_>) -> Result<T, hamza_tasks::TaskStoreError>,
    ) -> Result<T, HostError> {
        let db = self.inner.db().map_err(host_err)?;
        f(&TaskStore::new(db.conn())).map_err(host_err)
    }
}

/// `AgentEvent` → `ChatEventView` (same JSON shape; the view adds TS bindings).
pub(crate) fn to_view(event: &AgentEvent) -> ChatEventView {
    serde_json::to_value(event)
        .and_then(serde_json::from_value)
        .unwrap_or_else(|e| ChatEventView::Error {
            code: "internal".into(),
            message: format!("event conversion failed: {e}"),
        })
}

fn decision(kind: AuditDecisionKind) -> AuditDecision {
    match kind {
        AuditDecisionKind::Auto => AuditDecision::Auto,
        AuditDecisionKind::Asked => AuditDecision::Asked,
        AuditDecisionKind::Approved => AuditDecision::Approved,
        AuditDecisionKind::Denied => AuditDecision::Denied,
    }
}

#[async_trait]
impl AgentHost for CoreHost {
    fn grants(&self) -> Vec<Grant> {
        if !self.integrity_ok() {
            return Vec::new();
        }
        let now = self.now_unix();
        match self.inner.db() {
            Ok(db) => grants::load_active(db.conn(), now).unwrap_or_else(|e| {
                eprintln!("hamza: could not load grants: {e}");
                Vec::new()
            }),
            Err(_) => Vec::new(),
        }
    }

    async fn request_approval(
        &self,
        request: ApprovalRequest,
        cancel: CancellationToken,
    ) -> ApprovalDecision {
        if !self.integrity_full_ok() {
            return ApprovalDecision::Deny;
        }
        let (tx, rx) = oneshot::channel();
        let id = request.approval_id.clone();
        if !self.inner.chat.add_approval(&self.run_id, &id, tx) {
            return ApprovalDecision::Deny;
        }
        let decision = tokio::select! {
            d = rx => d.unwrap_or(ApprovalDecision::Deny),
            () = cancel.cancelled() => ApprovalDecision::Deny,
        };
        self.inner.chat.remove_approval(&id);
        decision
    }

    fn create_grant_from_approval(
        &self,
        approval_id: &str,
        proposal: &GrantProposal,
    ) -> Result<(), HostError> {
        if !self.integrity_full_ok() {
            return Err(HostError("audit integrity check failed".into()));
        }
        let grant = Grant::new(
            proposal.capability.clone(),
            proposal.scope.clone(),
            proposal.max_risk,
            None,
            GrantOrigin::UserApproval,
        )
        .map_err(host_err)?;
        let now = self.now_unix();
        let entry = |outcome: String| AuditEntry {
            ts: now,
            task_id: None,
            actor: "user".into(),
            capability: "policy.grant_create".into(),
            targets: vec![proposal.capability.clone()],
            risk: proposal.max_risk.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome,
            detail: Some(format!("{:?}", proposal.scope)),
        };
        // Audit first: a grant must never exist without its record.
        self.inner
            .record(entry(format!(
                "grant requested from approval {approval_id}"
            )))
            .map_err(host_err)?;
        let inserted = self
            .inner
            .db()
            .and_then(|db| grants::insert(db.conn(), &grant, now).map_err(CoreError::from));
        match inserted {
            Ok(_) => Ok(()),
            Err(e) => {
                let _ = self.inner.record(entry(format!("grant not saved: {e}")));
                Err(host_err(e))
            }
        }
    }

    fn audit(&self, event: AgentAuditEvent) -> Result<(), HostError> {
        self.inner
            .record(AuditEntry {
                ts: self.now_unix(),
                task_id: event.task_id,
                actor: event.actor,
                capability: event.capability,
                targets: event.targets,
                risk: event.risk.as_str().into(),
                decision: decision(event.decision),
                approved_by: event.approved_by,
                outcome: event.outcome,
                detail: event.detail,
            })
            .map_err(host_err)
    }

    fn emit(&self, event: AgentEvent) {
        (self.sink)(to_view(&event));
    }

    fn record_usage(&self, record: UsageRecord) {
        let served = self.routed.as_ref().and_then(|r| r.take_last());
        let (provider, model) = match served.as_ref().and_then(|s| s.served_by.clone()) {
            Some(m) => (m.provider, m.model),
            None => {
                // Failed before any model answered: attribute to the last model tried.
                match served.as_ref().and_then(|s| s.attempts.last()) {
                    Some(a) => (a.provider.clone(), a.model.clone()),
                    None => (record.provider.clone(), record.model.clone()),
                }
            }
        };
        let cost = self
            .inner
            .providers
            .with_registry(|r| {
                r.model(&provider, &model)
                    .and_then(|m| estimate_cost(m, &record.usage))
            })
            .flatten();
        let entry = LedgerEntry {
            ts: self.now_unix(),
            task_id: record.task_id,
            provider,
            model,
            task_class: record.task_class,
            usage: record.usage,
            cost_usd_micros: cost.as_ref().map(|c| c.usd_micros),
            pricing_source: cost.map(|c| c.pricing_source),
            duration_ms: record.duration_ms,
            first_token_ms: record.first_token_ms,
            retries: served.as_ref().map_or(0, |s| s.retries),
            fallback_history: served.map(|s| s.attempts).unwrap_or_default(),
            outcome: record.outcome.as_str(),
            error_code: record.error_code,
        };
        let result = self
            .inner
            .db()
            .and_then(|db| ledger::insert(db.conn(), &entry).map_err(CoreError::from));
        if let Err(e) = result {
            eprintln!("hamza: usage ledger write failed: {e}");
        }
    }

    fn create_task(&self, task: NewTask) -> Result<i64, HostError> {
        self.with_tasks(|s| s.create(&task))
    }

    fn save_plan(&self, task_id: i64, steps: Vec<NewStep>) -> Result<(), HostError> {
        self.with_tasks(|s| s.save_plan(task_id, &steps))
    }

    fn set_task_status(
        &self,
        task_id: i64,
        status: TaskStatus,
        error: Option<TaskErrorInfo>,
    ) -> Result<(), HostError> {
        self.with_tasks(|s| s.set_status(task_id, status, error.as_ref()))
    }

    fn set_step_status(&self, task_id: i64, idx: u32, update: StepUpdate) -> Result<(), HostError> {
        self.with_tasks(|s| {
            s.set_step_status(
                task_id,
                idx,
                update.status,
                update.output.as_ref(),
                update.error.as_ref(),
            )?;
            if update.extra_attempts > 0 {
                s.add_step_attempts(task_id, idx, update.extra_attempts)?;
            }
            Ok(())
        })
    }
}

/// How long `provider_test` may take.
pub(crate) const PROVIDER_TEST_TIMEOUT: Duration = Duration::from_secs(15);

#[cfg(test)]
mod tests {
    use super::*;
    use hamza_agent::{PlanStepView, ToolPreview};
    use hamza_policy::RiskLevel;
    use hamza_tasks::StepStatus;

    #[test]
    fn cloud_redaction_touches_tool_results_and_system_but_not_user_words() {
        use hamza_providers::Message;
        let mut req = ChatRequest::new(
            "m",
            vec![
                Message {
                    role: Role::User,
                    content: [
                        "memory: wifi password: Zxcv!2026",
                        "my password: kept-as-typed",
                    ]
                    .map(|text| ContentPart::Text { text: text.into() })
                    .into(),
                },
                Message {
                    role: Role::Tool,
                    content: vec![ContentPart::ToolResult {
                        call_id: "c".into(),
                        content: r#"{"body":"Your verification code is 482913"}"#.into(),
                        is_error: false,
                    }],
                },
            ],
        );
        req.messages.push(Message {
            role: Role::Assistant,
            content: vec![ContentPart::ToolCall(hamza_providers::ToolCall {
                id: "c2".into(),
                name: "notes_create".into(),
                arguments: serde_json::json!({"title": "SMS", "body": ["kod: 731904"]}),
            })],
        });
        req.system = Some("Remembered: wifi password: Qwerty!2026".into());
        redact_request_for_cloud(&mut req);
        let sent = serde_json::to_string(&req).unwrap();
        assert!(!sent.contains("482913"), "{sent}");
        assert!(!sent.contains("Qwerty!2026"), "{sent}");
        assert!(!sent.contains("Zxcv!2026"), "HAMZA's notes: {sent}");
        assert!(!sent.contains("731904"), "tool-call arguments: {sent}");
        assert!(sent.contains("notes_create") && sent.contains("\"c2\""));
        assert!(sent.contains("kept-as-typed"), "{sent}");
    }

    #[test]
    fn every_agent_event_converts_to_its_view() {
        let events = vec![
            AgentEvent::TextDelta {
                text: "Salom".into(),
            },
            AgentEvent::ToolProposed {
                call_id: "c".into(),
                tool: "system_time".into(),
                capability: "system.time".into(),
                risk: RiskLevel::ReadOnly,
                task_id: Some(1),
                step_idx: Some(0),
            },
            AgentEvent::ApprovalRequested {
                approval_id: "a".into(),
                call_id: "c".into(),
                tool: "notes_create".into(),
                capability: "notes.create".into(),
                risk: RiskLevel::HighImpact,
                preview: ToolPreview {
                    summary: "s".into(),
                    details: vec!["d".into()],
                    targets: vec!["/t".into()],
                },
                reasons: vec!["r".into()],
                can_always_allow: false,
                task_id: None,
                step_idx: None,
            },
            AgentEvent::ApprovalResolved {
                approval_id: "a".into(),
                approved: true,
                always_allow: false,
            },
            AgentEvent::ToolStarted {
                call_id: "c".into(),
                tool: "t".into(),
            },
            AgentEvent::ToolFinished {
                call_id: "c".into(),
                tool: "t".into(),
                ok: false,
                summary: "x".into(),
                error_code: Some("tool_failed".into()),
            },
            AgentEvent::PlanCreated {
                task_id: 3,
                goal: "g".into(),
                steps: vec![PlanStepView {
                    idx: 0,
                    title: "t".into(),
                    tool: "system_time".into(),
                    risk: RiskLevel::Modifying,
                    depends_on: vec![],
                }],
            },
            AgentEvent::StepStatus {
                task_id: 3,
                idx: 0,
                status: StepStatus::WaitingApproval,
            },
            AgentEvent::InstructionReceived { text: "i".into() },
            AgentEvent::Usage {
                provider: "p".into(),
                model: "m".into(),
                input_tokens: Some(1),
                output_tokens: None,
                cached_input_tokens: Some(2),
                cache_write_tokens: None,
            },
            AgentEvent::Error {
                code: "network".into(),
                message: "m".into(),
            },
            AgentEvent::Done {
                stop_reason: "end_turn".into(),
            },
        ];
        for e in &events {
            let view = to_view(e);
            assert!(
                !matches!(&view, ChatEventView::Error { code, .. } if code == "internal"),
                "{e:?} did not convert"
            );
            // Same JSON both ways (the UI relies on the agent's shape).
            assert_eq!(
                serde_json::to_value(e).unwrap(),
                serde_json::to_value(&view).unwrap()
            );
        }
    }
}
