//! `memory_remember` (capability `memory.manage`, LOW): HAMZA proposes something to remember.
//! The policy gate shows the exact text on an approval card (or a grant the user made covers
//! it); approved, it is saved marked as HAMZA's, visible and editable in Settings → Xotira.
//! Secrets are refused. Does nothing while memory is turned off.

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use hamza_db::Database;
use hamza_memory::{MemoryKind, MemoryOptions, MemoryStore};
use hamza_policy::{Origin, RiskLevel, Target};
use serde_json::{Value, json};

use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

pub struct MemoryRememberTool {
    descriptor: ToolDescriptor,
    db_path: PathBuf,
}

impl MemoryRememberTool {
    /// `db_path`: HAMZA's SQLite file (a second connection; WAL allows it).
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "memory_remember".into(),
                capability: "memory.manage".into(),
                description: "Remember one short thing about the user for later \
                              conversations (a preference, a fact, a project or a working \
                              convention). Use only when the user states something lasting \
                              about themselves or asks you to remember it. The user approves \
                              the exact text first. Never store passwords, keys, card numbers \
                              or health, money or other sensitive details."
                    .into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["kind", "text"],
                    "additionalProperties": false,
                    "properties": {
                        "kind": {"type": "string",
                                 "enum": ["preference", "fact", "project", "convention"]},
                        "text": {"type": "string", "minLength": 1,
                                 "maxLength": hamza_memory::MAX_TEXT_CHARS,
                                 "description": "One sentence, in the user's language."}
                    }
                }),
                risk: RiskLevel::Low,
                timeout: Duration::from_secs(10),
                retry_safe: true,
                cancellable: true,
                heavy: false,
            },
            db_path: db_path.into(),
        }
    }
}

fn fields(input: &Value) -> Result<(MemoryKind, String), ToolError> {
    let kind = input
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::InvalidInput("missing kind".into()))?;
    let kind = MemoryKind::parse(kind).map_err(|e| ToolError::InvalidInput(e.to_string()))?;
    let text = input
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::InvalidInput("missing text".into()))?;
    Ok((kind, text.to_owned()))
}

#[async_trait]
impl Tool for MemoryRememberTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    /// Store exactly what the approval card shows: the text is normalized (and secrets refused)
    /// before the policy decision, not after.
    fn prepare(&self, mut input: Value) -> Result<Value, ToolError> {
        let (_, text) = fields(&input)?;
        let clean =
            hamza_memory::clean_text(&text).map_err(|e| ToolError::InvalidInput(e.to_string()))?;
        input
            .as_object_mut()
            .ok_or_else(|| ToolError::InvalidInput("expected an object".into()))?
            .insert("text".into(), Value::String(clean));
        Ok(input)
    }

    fn targets(&self, _input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(vec![Target::Identifier("memory".into())])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        // The full text (at most MAX_TEXT_CHARS after `prepare`): what is approved is stored.
        let text = input
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let kind = input
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or_default();
        ToolPreview {
            summary: "Remember this about the user (editable later in Settings → Xotira).".into(),
            details: vec![format!("({kind}) {text}")],
            targets: vec!["memory".into()],
        }
    }

    async fn execute(&self, input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        let (kind, text) = fields(&input)?;
        // `prepare` already normalized it; anything else was not what the user approved.
        if hamza_memory::clean_text(&text).ok().as_deref() != Some(text.as_str()) {
            return Err(ToolError::InvalidInput("input was not prepared".into()));
        }
        let path = self.db_path.clone();
        let id = tokio::task::spawn_blocking(move || -> Result<i64, ToolError> {
            let db = Database::open(&path).map_err(|e| ToolError::Failed(e.to_string()))?;
            if !MemoryOptions::load(&db).enabled {
                return Err(ToolError::Failed(
                    "memory is turned off by the user; nothing was saved".into(),
                ));
            }
            MemoryStore::new(db.conn())
                .remember(kind, &text)
                .map_err(|e| match e {
                    hamza_memory::MemoryError::Sensitive(_)
                    | hamza_memory::MemoryError::TooLong
                    | hamza_memory::MemoryError::Empty => ToolError::InvalidInput(e.to_string()),
                    _ => ToolError::Failed(e.to_string()),
                })
        })
        .await
        .map_err(|e| ToolError::Failed(e.to_string()))??;
        Ok(ToolOutput {
            content: json!({
                "id": id,
                "status": "saved",
                "note": "Saved. The user can edit or delete it in Settings → Xotira.",
            }),
            origin: Origin::ToolTrusted,
            summary: format!("Remembered #{id} ({})", kind.as_str()),
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        match output.content.get("id").and_then(Value::as_i64) {
            Some(id) if id > 0 => Ok(()),
            _ => Err(ToolError::VerifyFailed("no memory id in output".into())),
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

    #[tokio::test]
    async fn approved_memories_are_saved_as_hamzas_and_secrets_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hamza.db");
        let t = MemoryRememberTool::new(&path);
        // The card shows the whole normalized text, however long; that exact text is stored.
        let long = format!("Qisqa   javoblarni yoqtiradi. {}", "Batafsil. ".repeat(40));
        let input = t
            .prepare(json!({"kind": "preference", "text": long}))
            .unwrap();
        let shown = &t.preview(&input).details[0];
        let stored_text = input["text"].as_str().unwrap().to_owned();
        assert!(stored_text.chars().count() > 300 && !stored_text.contains("  "));
        assert_eq!(shown, &format!("(preference) {stored_text}"));
        assert!(matches!(
            t.execute(json!({"kind": "fact", "text": " not prepared "}), &ctx())
                .await,
            Err(ToolError::InvalidInput(_))
        ));
        assert!(matches!(
            t.prepare(json!({"kind": "fact", "text": "parolim: abc12345"})),
            Err(ToolError::InvalidInput(_))
        ));
        let out = t.execute(input.clone(), &ctx()).await.unwrap();
        t.verify(&input, &out).unwrap();
        assert_eq!(out.content["status"], "saved");

        let db = Database::open(&path).unwrap();
        let s = MemoryStore::new(db.conn());
        let all = s.list(None).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].text, stored_text);
        assert!(all[0].approved && all[0].from_assistant);
        assert_eq!(s.for_context("javob").unwrap().len(), 1);

        let secret = json!({"kind": "fact", "text": "Uning paroli: abc12345"});
        assert!(matches!(
            t.execute(secret, &ctx()).await,
            Err(ToolError::InvalidInput(_))
        ));

        MemoryOptions {
            enabled: false,
            cloud: false,
        }
        .save(&db)
        .unwrap();
        let off = json!({"kind": "fact", "text": "Toshkentda yashaydi"});
        assert!(matches!(
            t.execute(off, &ctx()).await,
            Err(ToolError::Failed(_))
        ));
        assert_eq!(s.list(None).unwrap().len(), 1);
        assert_eq!(
            t.targets(&input).unwrap(),
            vec![Target::Identifier("memory".into())]
        );
    }
}
