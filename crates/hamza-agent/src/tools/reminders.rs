//! `reminder_create` (capability `reminders.manage`, LOW): HAMZA sets a local reminder the user
//! asked for. The approval card shows the exact text, the local time and the repeat rule; once
//! approved it is stored marked as HAMZA's and listed on the Vazifalar → Eslatmalar page, where
//! the user can pause or delete it. A reminder only notifies; it never runs a tool.

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{Local, NaiveDateTime, TimeZone};
use hamza_db::Database;
use hamza_policy::{Origin, RiskLevel, Target};
use hamza_tasks::reminders::{self, ReminderStore, Repeat};
use serde_json::{Value, json};

use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

/// The form `at` is normalized to (local wall-clock time).
const AT_FORMAT: &str = "%Y-%m-%d %H:%M";

pub struct ReminderCreateTool {
    descriptor: ToolDescriptor,
    db_path: PathBuf,
}

impl ReminderCreateTool {
    /// `db_path`: HAMZA's SQLite file (a second connection; WAL allows it).
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "reminder_create".into(),
                capability: "reminders.manage".into(),
                description: "Set a reminder on this Mac when the user asks to be reminded of \
                              something at a time. `at` is the local date and time \
                              (YYYY-MM-DD HH:MM, 24-hour); call `system_time` first if you do \
                              not know today's date. `repeat`: once, daily, weekdays (Mon–Fri) \
                              or weekly (same weekday). The user approves it first. A reminder \
                              only shows a notification; it never runs anything."
                    .into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["title", "at"],
                    "additionalProperties": false,
                    "properties": {
                        "title": {"type": "string", "minLength": 1,
                                  "maxLength": reminders::MAX_TITLE_CHARS,
                                  "description": "What to remind about, in the user's language."},
                        "at": {"type": "string",
                               "description": "Local time, YYYY-MM-DD HH:MM (24-hour)."},
                        "repeat": {"type": "string",
                                   "enum": ["once", "daily", "weekdays", "weekly"],
                                   "default": "once"}
                    }
                }),
                risk: RiskLevel::Low,
                timeout: Duration::from_secs(10),
                retry_safe: false,
                cancellable: true,
                heavy: false,
            },
            db_path: db_path.into(),
        }
    }
}

struct Fields {
    title: String,
    at: i64,
    at_text: String,
    repeat: Repeat,
}

fn invalid(e: impl ToString) -> ToolError {
    ToolError::InvalidInput(e.to_string())
}

/// Local wall-clock text → Unix seconds (the earlier instant when a clock change repeats it).
fn parse_at(raw: &str) -> Result<(i64, String), ToolError> {
    let text = raw.trim().replace('T', " ");
    let text = text.get(..16).unwrap_or(&text);
    let naive = NaiveDateTime::parse_from_str(text, AT_FORMAT)
        .map_err(|_| invalid("`at` must be a local time like 2026-12-21 09:00"))?;
    let at = Local
        .from_local_datetime(&naive)
        .earliest()
        .ok_or_else(|| invalid("that local time does not exist (clock change)"))?;
    Ok((at.timestamp(), naive.format(AT_FORMAT).to_string()))
}

fn fields(input: &Value) -> Result<Fields, ToolError> {
    let title = input
        .get("title")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("missing title"))?;
    let title = reminders::clean_title(title).map_err(invalid)?;
    let (at, at_text) = parse_at(
        input
            .get("at")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("missing at"))?,
    )?;
    let repeat = match input.get("repeat").and_then(Value::as_str) {
        None => Repeat::Once,
        Some(r) => Repeat::parse(r).ok_or_else(|| invalid("unknown repeat"))?,
    };
    Ok(Fields {
        title,
        at,
        at_text,
        repeat,
    })
}

#[async_trait]
impl Tool for ReminderCreateTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    /// The card shows exactly what is stored: clean text, normalized time and repeat rule. A
    /// time in the past or over a year away is refused before anyone is asked.
    fn prepare(&self, input: Value) -> Result<Value, ToolError> {
        let f = fields(&input)?;
        reminders::check_new(&Local, &f.title, f.at, f.repeat, hamza_db::now_unix())
            .map_err(invalid)?;
        Ok(json!({"title": f.title, "at": f.at_text, "repeat": f.repeat.as_str()}))
    }

    fn targets(&self, _input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(vec![Target::Identifier("reminders".into())])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        let text = |k: &str| {
            input
                .get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        ToolPreview {
            summary: "Set a reminder on this Mac (pause or delete it any time in Vazifalar → \
                      Eslatmalar)."
                .into(),
            details: vec![
                text("title"),
                format!("{} ({})", text("at"), text("repeat")),
            ],
            targets: vec!["reminders".into()],
        }
    }

    async fn execute(&self, input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        let f = fields(&input)?;
        // `prepare` already normalized it; anything else was not what the user approved.
        if input.get("at").and_then(Value::as_str) != Some(f.at_text.as_str()) {
            return Err(invalid("input was not prepared"));
        }
        let path = self.db_path.clone();
        let saved = tokio::task::spawn_blocking(move || {
            let db = Database::open(&path).map_err(|e| ToolError::Failed(e.to_string()))?;
            ReminderStore::local(db.conn())
                .insert(&f.title, f.at, f.repeat, "agent", hamza_db::now_unix())
                .map_err(|e| match e {
                    reminders::ReminderError::Db(e) => ToolError::Failed(e.to_string()),
                    other => invalid(other),
                })
        })
        .await
        .map_err(|e| ToolError::Failed(e.to_string()))??;
        let next = saved
            .next_at
            .and_then(|t| Local.timestamp_opt(t, 0).single())
            .map(|t| t.format(AT_FORMAT).to_string());
        Ok(ToolOutput {
            content: json!({
                "id": saved.id,
                "title": saved.title,
                "repeat": saved.repeat.as_str(),
                "next": next,
                "note": "Saved. The user can pause or delete it in Vazifalar → Eslatmalar.",
            }),
            origin: Origin::ToolTrusted,
            summary: format!("Reminder #{} set", saved.id),
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        match output.content.get("id").and_then(Value::as_i64) {
            Some(id) if id > 0 => Ok(()),
            _ => Err(ToolError::VerifyFailed("no reminder id in output".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::Authorized;
    use tokio_util::sync::CancellationToken;

    fn ctx() -> ToolContext {
        ToolContext::new(
            Authorized::for_tests(),
            CancellationToken::new(),
            Vec::new(),
            "c".into(),
            None,
        )
    }

    fn local_text(offset_secs: i64) -> String {
        Local
            .timestamp_opt(hamza_db::now_unix() + offset_secs, 0)
            .single()
            .unwrap()
            .format(AT_FORMAT)
            .to_string()
    }

    #[tokio::test]
    async fn approved_reminders_are_stored_as_shown_and_bad_ones_never_reach_approval() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hamza.db");
        let t = ReminderCreateTool::new(&path);
        let tomorrow = local_text(24 * 3600);
        let input = t
            .prepare(json!({"title": "  Dori   ichish ", "at": format!("{}:00", tomorrow.replace(' ', "T")), "repeat": "daily"}))
            .unwrap();
        assert_eq!(
            input,
            json!({"title": "Dori ichish", "at": tomorrow, "repeat": "daily"})
        );
        let card = t.preview(&input);
        assert_eq!(
            card.details,
            ["Dori ichish".to_owned(), format!("{tomorrow} (daily)")]
        );

        for bad in [
            json!({"title": "x", "at": local_text(-2 * 3600)}),
            json!({"title": "x", "at": local_text(400 * 24 * 3600)}),
            json!({"title": "x", "at": "ertaga soat 9"}),
            json!({"title": "", "at": tomorrow}),
            json!({"title": "x", "at": tomorrow, "repeat": "hourly"}),
            json!({"title": "kalit sk-proj-abcdefghijklmnopqrstuvwxyz0123456789", "at": tomorrow}),
        ] {
            assert!(
                matches!(t.prepare(bad.clone()), Err(ToolError::InvalidInput(_))),
                "{bad}"
            );
        }
        assert!(matches!(
            t.execute(
                json!({"title": "x", "at": format!("{tomorrow}:59")}),
                &ctx()
            )
            .await,
            Err(ToolError::InvalidInput(_))
        ));

        let out = t.execute(input.clone(), &ctx()).await.unwrap();
        t.verify(&input, &out).unwrap();
        assert_eq!(out.content["next"], tomorrow);
        let db = Database::open(&path).unwrap();
        let all = ReminderStore::local(db.conn()).list().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].title, "Dori ichish");
        assert_eq!(all[0].repeat, Repeat::Daily);
        assert_eq!(all[0].created_by, "agent");
    }
}
