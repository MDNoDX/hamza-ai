//! Instant local commands (research 07, P1; DECISIONS P-42).
//!
//! `chat_send` first asks [`hamza_agent::parse_instant`] whether the message is one of a few
//! fixed phrases (time, date, open an app). If so, the matching tool runs through the same
//! [`PolicyGate`] as a model's tool call (policy, approval card, audit) and the answer is built
//! here from the tool's output, with no model, network or provider key. A message that only
//! looks like a command (an app name that matches no installed app) goes to the model as usual.

use std::sync::Arc;

use hamza_agent::{GateCall, InstantCommand, PolicyGate, codes, history_has_external};
use hamza_policy::{Origin, redact_secrets};
use hamza_providers::Message;
use hamza_tasks::{TaskErrorInfo, TaskStatus};
use serde_json::{Value, json};

use crate::chat::EventSink;
use crate::host::CoreHost;
use crate::ipc::{ChatEventView, ChatRunSummary, ChatSendRequest, InstalledAppView};
use crate::{AppCore, CoreError};

/// Provider / model names shown for an instant answer (the UI labels them itself).
pub(crate) const INSTANT_PROVIDER: &str = "hamza";
pub(crate) const INSTANT_MODEL: &str = "instant";

/// The tool call one command needs.
struct Planned {
    tool: &'static str,
    input: Value,
    /// Display name of the app to open.
    app: Option<String>,
}

fn english(locale: &str) -> bool {
    locale.starts_with("en")
}

/// Lower-case with apostrophes unified (as the parser does).
fn norm(s: &str) -> String {
    s.to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '\u{02BB}', '\u{02BC}', '`'], "'")
}

/// The one installed app `name` means: an exact name, else a unique name prefix, else a unique
/// whole-word match ("chrome" → "Google Chrome"). Ambiguous or unknown → `None`.
pub(crate) fn find_app<'a>(
    apps: &'a [InstalledAppView],
    name: &str,
) -> Option<&'a InstalledAppView> {
    let unique = |hits: Vec<&'a InstalledAppView>| -> Option<Option<&'a InstalledAppView>> {
        let first = *hits.first()?;
        Some(
            hits.iter()
                .all(|a| a.bundle_id == first.bundle_id)
                .then_some(first),
        )
    };
    let stages: [&dyn Fn(&str) -> bool; 3] = [
        &|n| n == name,
        &|n| name.chars().count() >= 3 && n.starts_with(name),
        &|n| {
            name.chars().count() >= 3
                && n.split(' ')
                    .collect::<Vec<_>>()
                    .windows(name.split(' ').count())
                    .any(|w| w.join(" ") == name)
        },
    ];
    for stage in stages {
        let hits: Vec<&InstalledAppView> = apps.iter().filter(|a| stage(&norm(&a.name))).collect();
        if let Some(found) = unique(hits) {
            return found;
        }
    }
    None
}

/// The answer text, from the tool's (trusted, local) output.
pub(crate) fn answer(
    cmd: &InstantCommand,
    output: &Value,
    app: Option<&str>,
    en: bool,
) -> Option<String> {
    let s = |k: &str| output.get(k).and_then(Value::as_str);
    match cmd {
        InstantCommand::Time => {
            let hm: String = s("time")?.chars().take(5).collect();
            Some(if en {
                format!("It's {hm}.")
            } else {
                format!("Soat {hm}.")
            })
        }
        InstantCommand::Date => Some(if en {
            format!("Today is {}, {}.", s("weekday")?, s("date")?)
        } else {
            format!("Bugun {}.", s("dateUz")?)
        }),
        InstantCommand::OpenApp { .. } => {
            let app = app?;
            Some(if en {
                format!("Opened {app}.")
            } else {
                format!("{app} ochildi.")
            })
        }
    }
}

fn failure_text(code: Option<&str>, en: bool) -> String {
    let denied =
        matches!(code, Some(c) if c == codes::APPROVAL_DENIED || c == codes::POLICY_DENIED);
    match (denied, en) {
        (true, true) => "OK, I didn't do that.".into(),
        (true, false) => "Mayli, bajarmadim.".into(),
        (false, true) => "I couldn't do that.".into(),
        (false, false) => "Buni bajara olmadim.".into(),
    }
}

impl AppCore {
    async fn plan_instant(&self, cmd: &InstantCommand) -> Option<Planned> {
        let planned = match cmd {
            InstantCommand::Time | InstantCommand::Date => Planned {
                tool: "system_time",
                input: json!({}),
                app: None,
            },
            InstantCommand::OpenApp { name } => {
                let core = self.clone();
                let apps = tokio::task::spawn_blocking(move || core.installed_apps())
                    .await
                    .ok()?;
                let app = find_app(&apps, name)?;
                Planned {
                    tool: "app_open",
                    input: json!({"bundleId": app.bundle_id}),
                    app: Some(app.name.clone()),
                }
            }
        };
        self.tools.get(planned.tool).is_some().then_some(planned)
    }

    /// Answer an instant command. `Ok(None)` means "not instant after all": the caller sends the
    /// message to the model instead (nothing was registered or emitted yet).
    pub(crate) async fn chat_instant(
        &self,
        req: &ChatSendRequest,
        text: &str,
        cmd: InstantCommand,
        sink: &EventSink,
    ) -> Result<Option<ChatRunSummary>, CoreError> {
        let Some(planned) = self.plan_instant(&cmd).await else {
            return Ok(None);
        };
        let (_control, cancel, mut guard) = self.register_run(req)?;
        let task_id = self.create_chat_task(text)?;
        guard.task_id = Some(task_id);
        sink(ChatEventView::RunStarted {
            run_id: req.run_id.clone(),
            provider: INSTANT_PROVIDER.into(),
            model: INSTANT_MODEL.into(),
            local: true,
            task_id: Some(task_id),
        });

        let mut messages = self.conversation(&req.conversation_id)?;
        messages.push(Message::user(text));
        // Same taint rule as the agent loop: external data already in the conversation makes
        // the call ask, grants notwithstanding.
        let intent_origin = if history_has_external(&messages) {
            Origin::External
        } else {
            Origin::User
        };
        let host = Arc::new(CoreHost::without_model(
            self.shared(),
            sink.clone(),
            req.run_id.clone(),
        ));
        let gate = PolicyGate::new(self.policy.clone(), host, self.tools.clone(), "hamza");
        let call = GateCall {
            call_id: "instant-1",
            tool: planned.tool,
            input: planned.input,
            intent_origin,
            messages: &messages,
            confirmed_user_texts: None,
            task_id: Some(task_id),
            step_idx: None,
        };
        let en = english(&req.locale);
        let result = gate.run_tool(call, &cancel).await;
        guard.finished = true;
        match result {
            Ok(r) => {
                let reply = if r.ok {
                    // Only a trusted local tool's own JSON is read; external output never
                    // shapes an instant answer.
                    let output = if r.origin == Origin::ToolTrusted {
                        serde_json::from_str(&r.content).unwrap_or(Value::Null)
                    } else {
                        Value::Null
                    };
                    answer(&cmd, &output, planned.app.as_deref(), en)
                        .unwrap_or_else(|| failure_text(None, en))
                } else {
                    failure_text(r.error_code, en)
                };
                sink(ChatEventView::TextDelta {
                    text: reply.clone(),
                });
                sink(ChatEventView::Done {
                    stop_reason: "end_turn".into(),
                });
                messages.push(Message::assistant(reply));
                self.save_conversation(&req.conversation_id, messages);
                self.set_task_status(task_id, TaskStatus::Succeeded, None);
                Ok(Some(ChatRunSummary {
                    run_id: req.run_id.clone(),
                    outcome: "ok".into(),
                    error_code: None,
                }))
            }
            Err(e) => {
                let cancelled = e.is_cancelled() || cancel.is_cancelled();
                let code = if cancelled {
                    codes::CANCELLED
                } else {
                    e.code()
                };
                sink(ChatEventView::Error {
                    code: code.into(),
                    message: redact_secrets(&e.to_string()).into_owned(),
                });
                sink(ChatEventView::Done {
                    stop_reason: if cancelled { "cancelled" } else { "error" }.into(),
                });
                messages.push(Message::assistant(format!(
                    "[This turn ended without a complete answer ({code}). No result was produced.]"
                )));
                self.save_conversation(&req.conversation_id, messages);
                let status = if cancelled {
                    TaskStatus::Cancelled
                } else {
                    TaskStatus::Failed
                };
                let info = TaskErrorInfo::new(code, redact_secrets(&e.to_string()).into_owned());
                self.set_task_status(task_id, status, Some(info));
                Ok(Some(ChatRunSummary {
                    run_id: req.run_id.clone(),
                    outcome: if cancelled { "cancelled" } else { "error" }.into(),
                    error_code: Some(code.into()),
                }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, id: &str) -> InstalledAppView {
        InstalledAppView {
            name: name.into(),
            bundle_id: id.into(),
            version: None,
        }
    }

    #[test]
    fn finds_one_app_by_name_prefix_or_word_and_refuses_ambiguity() {
        let apps = vec![
            app("Safari", "com.apple.Safari"),
            app("Google Chrome", "com.google.Chrome"),
            app("Notes", "com.apple.Notes"),
            app("Notion", "notion.id"),
            app("Visual Studio Code", "com.microsoft.VSCode"),
        ];
        let id = |n: &str| find_app(&apps, n).map(|a| a.bundle_id.as_str());
        assert_eq!(id("safari"), Some("com.apple.Safari"));
        assert_eq!(id("chrome"), Some("com.google.Chrome"));
        assert_eq!(id("google chrome"), Some("com.google.Chrome"));
        assert_eq!(id("notes"), Some("com.apple.Notes"));
        assert_eq!(id("visual studio"), Some("com.microsoft.VSCode"));
        assert_eq!(id("studio code"), Some("com.microsoft.VSCode"));
        assert_eq!(id("not"), None, "Notes and Notion are ambiguous");
        assert_eq!(id("sa"), None, "too short for a prefix");
        assert_eq!(id("telegram"), None);
    }

    #[test]
    fn answers_come_from_the_tool_output_in_both_languages() {
        let out = json!({
            "time": "14:05:09",
            "date": "2026-12-15",
            "weekday": "Tuesday",
            "dateUz": "2026-yil 15-dekabr, seshanba",
        });
        assert_eq!(
            answer(&InstantCommand::Time, &out, None, false).unwrap(),
            "Soat 14:05."
        );
        assert_eq!(
            answer(&InstantCommand::Time, &out, None, true).unwrap(),
            "It's 14:05."
        );
        assert_eq!(
            answer(&InstantCommand::Date, &out, None, false).unwrap(),
            "Bugun 2026-yil 15-dekabr, seshanba."
        );
        assert_eq!(
            answer(&InstantCommand::Date, &out, None, true).unwrap(),
            "Today is Tuesday, 2026-12-15."
        );
        let open = InstantCommand::OpenApp {
            name: "safari".into(),
        };
        assert_eq!(
            answer(&open, &json!({}), Some("Safari"), false).unwrap(),
            "Safari ochildi."
        );
        assert!(answer(&InstantCommand::Time, &json!({}), None, false).is_none());
        assert_eq!(
            failure_text(Some(codes::APPROVAL_DENIED), false),
            "Mayli, bajarmadim."
        );
        assert_eq!(
            failure_text(Some(codes::TOOL_FAILED), true),
            "I couldn't do that."
        );
    }
}
