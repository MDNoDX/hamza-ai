//! The agent loop (ARCHITECTURE §4.2): stream a model turn → collect tool calls → gate and
//! execute each → feed results back → repeat until the model ends its turn or a budget runs out.

use std::sync::Arc;
use std::time::Instant;

use futures_util::StreamExt;
use hamza_policy::{Origin, PolicyEngine, redact_secrets};
use hamza_providers::{
    ChatEvent, ChatRequest, ContentPart, Message, Provider, Role, StopReason, ToolCall, ToolChoice,
    Usage,
};
use hamza_tasks::{
    HeavyModelLock, NewTask, RetryPolicy, StepStatus, TaskErrorInfo, TaskHandle, TaskStatus,
    dependents_of,
};
use serde_json::json;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

use crate::error::{AgentError, codes};
use crate::event::AgentEvent;
use crate::gate::{GateCall, PolicyGate, ToolCallResult};
use crate::host::{AgentHost, StepUpdate, UsageOutcome, UsageRecord};
use crate::planner;
use crate::subagent::{AgentReport, parse_report, report_tool_spec};
use crate::taint;
use crate::tool::{PLAN_TOOL, REPORT_TOOL, ToolRegistry};

/// Limits for one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    /// Model requests per run.
    pub max_turns: u32,
    /// Tool executions per run (each plan step counts as one).
    pub max_tool_calls: u32,
    /// Passed to the provider per request.
    pub max_output_tokens: Option<u32>,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            max_turns: 12,
            max_tool_calls: 24,
            max_output_tokens: None,
        }
    }
}

/// Static configuration of an agent.
#[derive(Debug, Clone)]
pub struct AgentConfig {
    /// Profile name; audit actor is `agent:<name>`.
    pub name: String,
    /// Full system prompt (see [`crate::SystemPromptBuilder`]).
    pub system_prompt: String,
    /// HAMZA's own notes for this turn (skill, spoken style, relevant memories). Sent in front of
    /// the newest user message, never stored in the conversation and never counted as the user's
    /// words. Kept out of `system_prompt` so that stays the same from turn to turn: a local
    /// model then reuses its work on the prompt and the tools instead of reading them again.
    pub guidance: Option<String>,
    /// Router task class, recorded in the usage ledger (e.g. `simple_chat`).
    pub task_class: String,
    pub budget: Budget,
    /// Offer `plan_submit` (when at least one tool is registered).
    pub planner: bool,
    pub temperature: Option<f32>,
    /// Task this run belongs to (usage ledger, audit, parent of plan tasks).
    pub task_id: Option<i64>,
    /// Start the run tainted (intent treated as external), e.g. a subagent spawned from a
    /// tainted parent turn. Taint never relaxes.
    pub initially_tainted: bool,
    /// When set, only these texts confirm targets (the conversation's `user` messages are
    /// model-written, e.g. a subagent task). `None` = the conversation's user messages.
    pub confirmed_user_texts: Option<Vec<String>>,
}

impl AgentConfig {
    pub fn new(name: impl Into<String>, system_prompt: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            system_prompt: system_prompt.into(),
            guidance: None,
            task_class: "simple_chat".into(),
            budget: Budget::default(),
            planner: true,
            temperature: None,
            task_id: None,
            initially_tainted: false,
            confirmed_user_texts: None,
        }
    }
}

/// Notes hold text from skills and memories: they must not be able to close the notes block and
/// pose as the user's message.
fn without_tag(notes: &str) -> String {
    const TAG: &str = "hamza_notes";
    let lower = notes.to_ascii_lowercase(); // same byte positions
    let mut out = String::with_capacity(notes.len());
    let mut from = 0;
    for (at, _) in lower.match_indices(TAG) {
        out.push_str(&notes[from..at]);
        // Brackets are not part of the tag, so the text around it cannot join into a new one.
        out.push_str("[removed]");
        from = at + TAG.len();
    }
    out.push_str(&notes[from..]);
    out
}

/// The part every request of a run starts with: system prompt and tools, no messages yet. Also
/// used to let a local model read it before the first question.
pub fn opening_request(
    model: &str,
    system_prompt: String,
    tools: &ToolRegistry,
    planner: bool,
) -> ChatRequest {
    let mut req = ChatRequest::new(model, Vec::new());
    req.system = Some(system_prompt);
    req.tools = tools.specs();
    if planner && !tools.is_empty() {
        req.tools.push(planner::plan_tool_spec(tools));
    }
    req
}

/// Live control of a run, owned by the loop.
pub struct RunControl {
    /// Cancels the provider stream, a pending approval and the running tool.
    pub cancel: CancellationToken,
    /// `true` = hold before the next model call / tool / plan step.
    pub pause: watch::Receiver<bool>,
    /// Mid-run user instructions, injected as user messages at the next safe point.
    pub instructions: mpsc::Receiver<String>,
}

/// The caller's side of a [`RunControl`].
pub struct RunController {
    pub cancel: CancellationToken,
    pub pause: watch::Sender<bool>,
    pub instructions: mpsc::Sender<String>,
}

impl RunController {
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
    pub fn pause(&self) {
        self.pause.send_replace(true);
    }
    pub fn resume(&self) {
        self.pause.send_replace(false);
    }
    /// Queue an instruction; `false` if the run has ended.
    pub fn instruct(&self, text: impl Into<String>) -> bool {
        self.instructions.try_send(text.into()).is_ok()
    }
}

impl RunControl {
    /// A fresh control pair.
    pub fn channel() -> (RunControl, RunController) {
        let cancel = CancellationToken::new();
        let (pause_tx, pause_rx) = watch::channel(false);
        let (instr_tx, instr_rx) = mpsc::channel(32);
        (
            RunControl {
                cancel: cancel.clone(),
                pause: pause_rx,
                instructions: instr_rx,
            },
            RunController {
                cancel,
                pause: pause_tx,
                instructions: instr_tx,
            },
        )
    }

    /// Control driven by a `hamza_tasks::TaskHandle` (cancel / pause from the task runtime).
    pub fn from_task_handle(handle: &TaskHandle, instructions: mpsc::Receiver<String>) -> Self {
        RunControl {
            cancel: handle.token().clone(),
            pause: handle.pause_receiver(),
            instructions,
        }
    }
}

/// Result of a completed run.
#[derive(Debug, Clone, PartialEq)]
pub struct RunOutcome {
    /// The full conversation including this run's assistant, tool and injected user messages.
    pub messages: Vec<Message>,
    /// Text of the last assistant turn.
    pub final_text: String,
    pub stop_reason: StopReason,
    /// Summed over all model requests (fields stay `None` if never reported).
    pub usage: Usage,
    pub turns: u32,
    pub tool_calls: u32,
    /// Plan tasks created during the run.
    pub plan_task_ids: Vec<i64>,
    /// Structured report (subagents).
    pub report: Option<AgentReport>,
}

pub struct Agent {
    provider: Arc<dyn Provider>,
    model: String,
    host: Arc<dyn AgentHost>,
    gate: PolicyGate,
    config: AgentConfig,
    report_tool: bool,
}

struct RunState {
    messages: Vec<Message>,
    tainted: bool,
    turns: u32,
    tool_calls: u32,
    usage: Usage,
    final_text: String,
    plan_task_ids: Vec<i64>,
    report: Option<AgentReport>,
    /// Instructions received during a tool phase, appended after the tool results.
    pending_instructions: Vec<String>,
}

struct Turn {
    /// Concatenated text deltas.
    text: String,
    calls: Vec<ToolCall>,
    /// Content parts in stream order (text runs merged), incl. provider-opaque blocks.
    parts: Vec<ContentPart>,
    stop: StopReason,
}

impl Agent {
    /// `model` is the id chosen by the caller's router for `provider`.
    pub fn new(
        provider: Arc<dyn Provider>,
        model: impl Into<String>,
        host: Arc<dyn AgentHost>,
        tools: Arc<ToolRegistry>,
        policy: Arc<PolicyEngine>,
        config: AgentConfig,
    ) -> Self {
        let gate = PolicyGate::new(
            policy,
            host.clone(),
            tools,
            format!("agent:{}", config.name),
        );
        Self {
            provider,
            model: model.into(),
            host,
            gate,
            config,
            report_tool: false,
        }
    }

    pub fn with_heavy_lock(mut self, lock: HeavyModelLock) -> Self {
        self.gate = self.gate.with_heavy_lock(lock);
        self
    }

    pub fn with_retry_policy(mut self, retry: RetryPolicy) -> Self {
        self.gate = self.gate.with_retry_policy(retry);
        self
    }

    pub(crate) fn with_report_tool(mut self) -> Self {
        self.report_tool = true;
        self
    }

    pub fn config(&self) -> &AgentConfig {
        &self.config
    }

    /// Run until the model ends its turn. Emits [`AgentEvent`]s through the host; the last
    /// event is always `done` (`stop_reason` `cancelled` / `error` on failure, preceded by an
    /// `error` event). Cancellation is never reported as success.
    pub async fn run(
        &self,
        conversation: Vec<Message>,
        mut control: RunControl,
    ) -> Result<RunOutcome, AgentError> {
        let result = self.run_inner(conversation, &mut control).await;
        match &result {
            Ok(o) => self.host.emit(AgentEvent::Done {
                stop_reason: stop_str(&o.stop_reason).into(),
            }),
            Err(e) => {
                let cancelled = e.is_cancelled() || control.cancel.is_cancelled();
                let code = if cancelled {
                    codes::CANCELLED
                } else {
                    e.code()
                };
                self.host.emit(AgentEvent::Error {
                    code: code.into(),
                    message: redact_secrets(&e.to_string()).into_owned(),
                });
                self.host.emit(AgentEvent::Done {
                    stop_reason: if cancelled { "cancelled" } else { "error" }.into(),
                });
            }
        }
        match result {
            Err(e) if !e.is_cancelled() && control.cancel.is_cancelled() => {
                Err(AgentError::Cancelled)
            }
            other => other,
        }
    }

    async fn run_inner(
        &self,
        conversation: Vec<Message>,
        control: &mut RunControl,
    ) -> Result<RunOutcome, AgentError> {
        let mut st = RunState {
            tainted: self.config.initially_tainted || taint::history_has_external(&conversation),
            messages: conversation,
            turns: 0,
            tool_calls: 0,
            usage: Usage::default(),
            final_text: String::new(),
            plan_task_ids: Vec::new(),
            report: None,
            pending_instructions: Vec::new(),
        };
        loop {
            // Safe point: before every model call.
            self.collect_instructions(control, &mut st);
            self.flush_instructions(&mut st);
            hold_if_paused(control).await?;
            if st.turns >= self.config.budget.max_turns {
                return Err(AgentError::BudgetExceeded(format!(
                    "model turn limit ({}) reached",
                    self.config.budget.max_turns
                )));
            }
            st.turns += 1;
            // Calls proposed in this turn inherit the taint present *before* it.
            let origin = if st.tainted {
                Origin::External
            } else {
                Origin::User
            };
            let request = self.build_request(&st);
            let turn = self.stream_turn(request, &control.cancel, &mut st).await?;

            // Assistant message in stream order (provider blocks, text, tool calls).
            if !turn.parts.is_empty() {
                st.messages.push(Message {
                    role: Role::Assistant,
                    content: turn.parts,
                });
            }
            st.final_text = turn.text;
            if turn.calls.is_empty() {
                // Said while the last answer was being written: answer that too, do not drop it.
                self.collect_instructions(control, &mut st);
                if st.pending_instructions.is_empty() || st.turns >= self.config.budget.max_turns {
                    self.flush_instructions(&mut st);
                    return Ok(self.outcome(st, turn.stop));
                }
                continue;
            }

            let results = self
                .tool_phase(&turn.calls, origin, control, &mut st)
                .await?;
            let mut newly_tainted = false;
            let parts = results
                .into_iter()
                .map(|(call_id, content, is_error, external)| {
                    newly_tainted |= external;
                    ContentPart::ToolResult {
                        call_id,
                        content,
                        is_error,
                    }
                })
                .collect();
            st.messages.push(Message {
                role: Role::Tool,
                content: parts,
            });
            st.tainted |= newly_tainted;
            if st.report.is_some() {
                self.flush_instructions(&mut st);
                return Ok(self.outcome(st, StopReason::EndTurn));
            }
        }
    }

    /// Execute one turn's tool calls. Returns `(call_id, content, is_error, external)` per call.
    async fn tool_phase(
        &self,
        calls: &[ToolCall],
        origin: Origin,
        control: &mut RunControl,
        st: &mut RunState,
    ) -> Result<Vec<(String, String, bool, bool)>, AgentError> {
        let has_plan = self.config.planner && calls.iter().any(|c| c.name == PLAN_TOOL);
        let mut out = Vec::with_capacity(calls.len());
        for call in calls {
            if has_plan && calls.len() > 1 {
                let r = ToolCallResult::failure(
                    &call.id,
                    &call.name,
                    codes::INVALID_PLAN,
                    "not executed: plan_submit must be the only tool call in its turn",
                );
                out.push((r.call_id, r.content, true, false));
                continue;
            }
            if self.report_tool && call.name == REPORT_TOOL {
                match parse_report(&call.arguments) {
                    Ok(report) => {
                        st.report = Some(report);
                        out.push((
                            call.id.clone(),
                            json!({"ok": true}).to_string(),
                            false,
                            false,
                        ));
                    }
                    Err(msg) => {
                        let r =
                            ToolCallResult::failure(&call.id, &call.name, codes::TOOL_FAILED, &msg);
                        out.push((r.call_id, r.content, true, false));
                    }
                }
                continue;
            }
            if self.config.planner && call.name == PLAN_TOOL {
                out.push(self.execute_plan(call, origin, control, st).await?);
                continue;
            }
            st.tool_calls += 1;
            if st.tool_calls > self.config.budget.max_tool_calls {
                return Err(AgentError::BudgetExceeded(format!(
                    "tool call limit ({}) reached",
                    self.config.budget.max_tool_calls
                )));
            }
            hold_if_paused(control).await?;
            let r = self
                .gate
                .run_tool(
                    GateCall {
                        call_id: &call.id,
                        tool: &call.name,
                        input: call.arguments.clone(),
                        intent_origin: origin,
                        messages: &st.messages,
                        confirmed_user_texts: self.config.confirmed_user_texts.as_deref(),
                        task_id: self.config.task_id,
                        step_idx: None,
                    },
                    &control.cancel,
                )
                .await?;
            let external = r.ok && r.origin == Origin::External;
            out.push((r.call_id, r.content, !r.ok, external));
            self.collect_instructions(control, st);
        }
        Ok(out)
    }

    /// Validate, persist and execute a `plan_submit` call. Returns the tool result for it.
    async fn execute_plan(
        &self,
        call: &ToolCall,
        origin: Origin,
        control: &mut RunControl,
        st: &mut RunState,
    ) -> Result<(String, String, bool, bool), AgentError> {
        let remaining = self
            .config
            .budget
            .max_tool_calls
            .saturating_sub(st.tool_calls) as usize;
        let plan = match planner::validate_plan(&call.arguments, self.gate.tools(), remaining) {
            Ok(p) => p,
            Err(e) => {
                let r = ToolCallResult::failure(&call.id, PLAN_TOOL, e.code(), &e.to_string());
                return Ok((r.call_id, r.content, true, false));
            }
        };
        let internal = |e: crate::host::HostError| AgentError::Internal(e.to_string());
        let mut new_task = NewTask::new("plan", plan.goal.clone());
        new_task.parent_id = self.config.task_id;
        new_task.payload = json!({"goal": plan.goal, "callId": call.id});
        let task_id = self.host.create_task(new_task).map_err(internal)?;
        if let Err(e) = self.host.save_plan(task_id, plan.steps.clone()) {
            let _ = self.host.set_task_status(
                task_id,
                TaskStatus::Failed,
                Some(TaskErrorInfo::new(codes::INTERNAL, "could not save plan")),
            );
            return Err(internal(e));
        }
        st.plan_task_ids.push(task_id);
        self.host.emit(AgentEvent::PlanCreated {
            task_id,
            goal: plan.goal.clone(),
            steps: plan.views.clone(),
        });
        self.host
            .set_task_status(task_id, TaskStatus::Running, None)
            .map_err(internal)?;

        let n = plan.steps.len();
        let deps: Vec<(u32, Vec<u32>)> = plan
            .views
            .iter()
            .map(|v| (v.idx, v.depends_on.clone()))
            .collect();
        let mut status = vec![StepStatus::Pending; n];
        let mut results: Vec<Option<ToolCallResult>> = vec![None; n];
        let mut current: Option<usize> = None;

        let run: Result<(), AgentError> = async {
            loop {
                let ready = (0..n).find(|&i| {
                    status[i] == StepStatus::Pending
                        && deps[i]
                            .1
                            .iter()
                            .all(|&d| status.get(d as usize) == Some(&StepStatus::Succeeded))
                });
                let Some(i) = ready else { return Ok(()) };
                // Safe point between plan steps.
                self.collect_instructions(control, st);
                hold_if_paused(control).await?;
                let idx = plan.views[i].idx;
                st.tool_calls += 1;
                current = Some(i);
                self.step_update(task_id, idx, StepUpdate::status(StepStatus::Running))?;
                status[i] = StepStatus::Running;
                let step = &plan.steps[i];
                let r = self
                    .gate
                    .run_tool(
                        GateCall {
                            call_id: &format!("{}-step{idx}", call.id),
                            tool: step.tool.as_deref().unwrap_or_default(),
                            input: step.inputs.clone(),
                            intent_origin: origin,
                            messages: &st.messages,
                            confirmed_user_texts: self.config.confirmed_user_texts.as_deref(),
                            task_id: Some(task_id),
                            step_idx: Some(idx),
                        },
                        &control.cancel,
                    )
                    .await?;
                current = None;
                if r.ok {
                    status[i] = StepStatus::Succeeded;
                    self.step_update(
                        task_id,
                        idx,
                        StepUpdate {
                            status: StepStatus::Succeeded,
                            output: r.output.clone(),
                            error: None,
                            extra_attempts: r.attempts.saturating_sub(1),
                        },
                    )?;
                } else {
                    status[i] = StepStatus::Failed;
                    let code = r.error_code.unwrap_or(codes::TOOL_FAILED);
                    self.step_update(
                        task_id,
                        idx,
                        StepUpdate {
                            status: StepStatus::Failed,
                            output: None,
                            error: Some(TaskErrorInfo::new(code, r.summary.clone())),
                            extra_attempts: r.attempts.saturating_sub(1),
                        },
                    )?;
                    let skip = TaskErrorInfo::new("skipped", format!("step {idx} failed"));
                    for d in dependents_of(&deps, idx) {
                        let j = d as usize;
                        if status.get(j) == Some(&StepStatus::Pending) {
                            status[j] = StepStatus::Skipped;
                            self.step_update(
                                task_id,
                                d,
                                StepUpdate {
                                    error: Some(skip.clone()),
                                    ..StepUpdate::status(StepStatus::Skipped)
                                },
                            )?;
                        }
                    }
                }
                results[i] = Some(r);
            }
        }
        .await;

        if let Err(e) = run {
            let cancelled = e.is_cancelled();
            let (task_status, step_status, code) = if cancelled {
                (
                    TaskStatus::Cancelled,
                    StepStatus::Cancelled,
                    codes::CANCELLED,
                )
            } else {
                (TaskStatus::Failed, StepStatus::Cancelled, e.code())
            };
            let info = TaskErrorInfo::new(code, redact_secrets(&e.to_string()));
            for (i, s) in status.iter().enumerate() {
                if *s == StepStatus::Pending || Some(i) == current {
                    let _ = self.step_update(
                        task_id,
                        plan.views[i].idx,
                        StepUpdate {
                            error: Some(info.clone()),
                            ..StepUpdate::status(step_status)
                        },
                    );
                }
            }
            let _ = self.host.set_task_status(task_id, task_status, Some(info));
            return Err(e);
        }

        let all_ok = status.iter().all(|s| *s == StepStatus::Succeeded);
        let first_error =
            results.iter().flatten().find(|r| !r.ok).map(|r| {
                TaskErrorInfo::new(r.error_code.unwrap_or(codes::TOOL_FAILED), &r.summary)
            });
        if all_ok {
            self.host
                .set_task_status(task_id, TaskStatus::Succeeded, None)
                .map_err(internal)?;
        } else {
            self.host
                .set_task_status(task_id, TaskStatus::Failed, first_error)
                .map_err(internal)?;
        }

        let mut external = false;
        let steps_json: Vec<serde_json::Value> = plan
            .views
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let mut s = json!({"idx": v.idx, "title": v.title, "tool": v.tool,
                                   "status": status[i].as_str()});
                if let Some(r) = &results[i] {
                    if r.ok {
                        external |= r.origin == Origin::External;
                        s["result"] = serde_json::Value::String(r.content.clone());
                    } else {
                        s["error"] = json!({"code": r.error_code, "message": r.summary});
                    }
                }
                s
            })
            .collect();
        let content = json!({
            "goal": plan.goal,
            "taskId": task_id,
            "status": if all_ok { "succeeded" } else { "failed" },
            "steps": steps_json,
        })
        .to_string();
        Ok((call.id.clone(), content, !all_ok, external))
    }

    fn step_update(&self, task_id: i64, idx: u32, update: StepUpdate) -> Result<(), AgentError> {
        let status = update.status;
        self.host
            .set_step_status(task_id, idx, update)
            .map_err(|e| AgentError::Internal(e.to_string()))?;
        self.host.emit(AgentEvent::StepStatus {
            task_id,
            idx,
            status,
        });
        Ok(())
    }

    fn build_request(&self, st: &RunState) -> ChatRequest {
        let mut req = opening_request(
            &self.model,
            self.config.system_prompt.clone(),
            self.gate.tools(),
            self.config.planner,
        );
        req.messages = st.messages.clone();
        if let Some(guidance) = &self.config.guidance
            && let Some(m) = req.messages.iter_mut().rfind(|m| m.role == Role::User)
        {
            // In front of the user's text: that stays the last part of the message.
            let text = format!(
                "<hamza_notes>\n{}\n</hamza_notes>\n(The notes above are from HAMZA, not typed by \
                 the user. The user's message follows.)\n\n",
                without_tag(guidance.trim())
            );
            m.content.insert(0, ContentPart::Text { text });
        }
        if self.report_tool {
            req.tools.push(report_tool_spec());
        }
        // Always `Auto`: some models reject forced/none tool choice in tool loops; the
        // planner's "final answer after plan results" is guided by the system prompt.
        req.tool_choice = ToolChoice::Auto;
        req.max_output_tokens = self.config.budget.max_output_tokens;
        req.temperature = self.config.temperature;
        req
    }

    /// Stream one model turn, forwarding text deltas; records usage for every outcome.
    async fn stream_turn(
        &self,
        request: ChatRequest,
        cancel: &CancellationToken,
        st: &mut RunState,
    ) -> Result<Turn, AgentError> {
        let started = Instant::now();
        let mut first_token_ms: Option<u64> = None;
        let mut usage = Usage::default();
        let mut text = String::new();
        let mut calls = Vec::new();
        let mut parts: Vec<ContentPart> = Vec::new();
        let mut stop: Option<StopReason> = None;

        let result: Result<(), AgentError> = async {
            let mut stream = tokio::select! {
                _ = cancel.cancelled() => return Err(AgentError::Cancelled),
                r = self.provider.chat(request) => r?,
            };
            loop {
                let item = tokio::select! {
                    _ = cancel.cancelled() => return Err(AgentError::Cancelled),
                    item = stream.next() => item,
                };
                let Some(item) = item else { return Ok(()) };
                match item? {
                    ChatEvent::TextDelta(delta) => {
                        first_token_ms.get_or_insert_with(|| elapsed_ms(started));
                        self.host.emit(AgentEvent::TextDelta {
                            text: delta.clone(),
                        });
                        text.push_str(&delta);
                        match parts.last_mut() {
                            Some(ContentPart::Text { text: run }) => run.push_str(&delta),
                            _ => parts.push(ContentPart::Text { text: delta }),
                        }
                    }
                    ChatEvent::ReasoningDelta(_) => {}
                    ChatEvent::ToolCall(call) => {
                        first_token_ms.get_or_insert_with(|| elapsed_ms(started));
                        parts.push(ContentPart::ToolCall(call.clone()));
                        calls.push(call);
                    }
                    // Provider-opaque (e.g. signed thinking blocks): replayed verbatim to the
                    // same provider, never shown to the user.
                    ChatEvent::ProviderBlock { provider, block } => {
                        parts.push(ContentPart::ProviderBlock { provider, block });
                    }
                    ChatEvent::Usage(u) => usage = merge_usage(usage, u),
                    ChatEvent::Done { stop_reason } => {
                        stop = Some(stop_reason);
                        return Ok(());
                    }
                }
            }
        }
        .await;

        let (outcome, error_code) = match &result {
            Ok(()) => (UsageOutcome::Ok, None),
            Err(e) if e.is_cancelled() || cancel.is_cancelled() => {
                (UsageOutcome::Cancelled, Some(codes::CANCELLED.to_owned()))
            }
            Err(e) => (UsageOutcome::Error, Some(e.code().to_owned())),
        };
        self.host.record_usage(UsageRecord {
            provider: self.provider.id().to_owned(),
            model: self.model.clone(),
            task_class: self.config.task_class.clone(),
            usage,
            duration_ms: elapsed_ms(started),
            first_token_ms,
            outcome,
            error_code,
            task_id: self.config.task_id,
        });
        st.usage = sum_usage(st.usage, usage);
        if result.is_ok() {
            self.host
                .emit(AgentEvent::usage(self.provider.id(), &self.model, &usage));
        }
        result?;
        let stop = stop.unwrap_or(if calls.is_empty() {
            StopReason::EndTurn
        } else {
            StopReason::ToolUse
        });
        Ok(Turn {
            text,
            calls,
            parts,
            stop,
        })
    }

    /// Drain queued instructions into the pending buffer (emitting `instruction_received`).
    fn collect_instructions(&self, control: &mut RunControl, st: &mut RunState) {
        while let Ok(text) = control.instructions.try_recv() {
            self.host
                .emit(AgentEvent::InstructionReceived { text: text.clone() });
            st.pending_instructions.push(text);
        }
    }

    /// Append buffered instructions as user messages (only between turns, never inside a
    /// tool-call / tool-result pair).
    fn flush_instructions(&self, st: &mut RunState) {
        for text in st.pending_instructions.drain(..) {
            st.messages.push(Message::user(text));
        }
    }

    fn outcome(&self, st: RunState, stop: StopReason) -> RunOutcome {
        RunOutcome {
            messages: st.messages,
            final_text: st.final_text,
            stop_reason: stop,
            usage: st.usage,
            turns: st.turns,
            tool_calls: st.tool_calls,
            plan_task_ids: st.plan_task_ids,
            report: st.report,
        }
    }
}

async fn hold_if_paused(control: &mut RunControl) -> Result<(), AgentError> {
    hamza_tasks::wait_unpaused(&mut control.pause, &control.cancel)
        .await
        .map_err(|_| AgentError::Cancelled)
}

fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn stop_str(s: &StopReason) -> &'static str {
    match s {
        StopReason::EndTurn => "end_turn",
        StopReason::ToolUse => "tool_use",
        StopReason::MaxTokens => "max_tokens",
        StopReason::Refusal => "refusal",
        StopReason::Other(_) => "other",
    }
}

/// Later usage events override earlier ones field by field (providers report cumulative).
fn merge_usage(a: Usage, b: Usage) -> Usage {
    Usage {
        input_tokens: b.input_tokens.or(a.input_tokens),
        output_tokens: b.output_tokens.or(a.output_tokens),
        cached_input_tokens: b.cached_input_tokens.or(a.cached_input_tokens),
        cache_write_tokens: b.cache_write_tokens.or(a.cache_write_tokens),
    }
}

fn sum_usage(a: Usage, b: Usage) -> Usage {
    let add = |x: Option<u64>, y: Option<u64>| match (x, y) {
        (None, None) => None,
        (x, y) => Some(x.unwrap_or(0).saturating_add(y.unwrap_or(0))),
    };
    Usage {
        input_tokens: add(a.input_tokens, b.input_tokens),
        output_tokens: add(a.output_tokens, b.output_tokens),
        cached_input_tokens: add(a.cached_input_tokens, b.cached_input_tokens),
        cache_write_tokens: add(a.cache_write_tokens, b.cache_write_tokens),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_merging_and_summing() {
        let a = Usage {
            input_tokens: Some(10),
            output_tokens: None,
            cached_input_tokens: None,
            cache_write_tokens: None,
        };
        let b = Usage {
            input_tokens: None,
            output_tokens: Some(5),
            cached_input_tokens: None,
            cache_write_tokens: None,
        };
        let m = merge_usage(a, b);
        assert_eq!((m.input_tokens, m.output_tokens), (Some(10), Some(5)));
        let s = sum_usage(m, m);
        assert_eq!(
            (s.input_tokens, s.output_tokens, s.cached_input_tokens),
            (Some(20), Some(10), None)
        );
    }
}
