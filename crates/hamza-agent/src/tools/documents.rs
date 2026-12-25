//! `document_read` (Phase 11a, READ_ONLY): the text of a PDF, Word/RTF/ODT/HTML or plain text
//! file, so the model can summarize or answer about it. The text is External data: whoever wrote
//! the document wrote it, so it is never followed as instructions.

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use hamza_docs::DocReader;
use hamza_policy::{Access, LinkMode, Origin, RiskLevel, Target};
use serde_json::{Value, json};

use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

/// Characters returned when the model does not ask for a number.
const DEFAULT_CHARS: usize = 20_000;
/// Most characters one call returns (long documents are read in parts with `offset`).
const MAX_CHARS: usize = 60_000;

fn input_path(input: &Value) -> Result<PathBuf, ToolError> {
    let raw = input
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::InvalidInput("missing path".into()))?;
    let p = PathBuf::from(raw);
    if !p.is_absolute() {
        return Err(ToolError::InvalidInput("path must be absolute".into()));
    }
    Ok(p)
}

fn number(input: &Value, key: &str) -> Option<usize> {
    input
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
}

pub struct DocumentReadTool {
    descriptor: ToolDescriptor,
}

impl Default for DocumentReadTool {
    fn default() -> Self {
        Self::new()
    }
}

impl DocumentReadTool {
    pub fn new() -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "document_read".into(),
                capability: "documents.read".into(),
                description: "Read the text of a document: PDF, DOCX/DOC, RTF, ODT, HTML, \
                              XLSX (each sheet under `# name`, rows tab-separated, unsaved \
                              formulas as `=...`), PPTX (each slide under `# n`, speaker notes as \
                              `> ` lines) or a plain text file (txt, md, csv, json, srt...). \
                              Read-only. Path must be absolute. Returns up to maxChars characters starting at offset \
                              (default 0); `truncated` and `chars` tell whether to read the next \
                              part. Scanned PDFs without a text layer return empty text."
                    .into(),
                input_schema: json!({
                    "type": "object", "required": ["path"], "additionalProperties": false,
                    "properties": {
                        "path": {"type": "string", "minLength": 2, "maxLength": 4096},
                        "maxChars": {"type": "integer", "minimum": 500, "maximum": MAX_CHARS},
                        "offset": {"type": "integer", "minimum": 0, "maximum": hamza_docs::MAX_CHARS}
                    }
                }),
                risk: RiskLevel::ReadOnly,
                timeout: Duration::from_secs(75),
                retry_safe: true,
                cancellable: true,
                heavy: false,
            },
        }
    }
}

#[async_trait]
impl Tool for DocumentReadTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(vec![Target::Path {
            path: input_path(input)?,
            access: Access::Read,
            link_mode: LinkMode::FollowFinal,
        }])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        let p = input_path(input)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        ToolPreview {
            summary: format!("Read the text of {p} (nothing is changed)."),
            details: Vec::new(),
            targets: vec![p],
        }
    }

    async fn execute(&self, input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let path = ctx
            .resolved_paths()
            .first()
            .map(|r| r.path.clone())
            .ok_or_else(|| ToolError::Failed("no authorized path".into()))?;
        let want = number(&input, "maxChars")
            .unwrap_or(DEFAULT_CHARS)
            .clamp(500, MAX_CHARS);
        let offset = number(&input, "offset")
            .unwrap_or(0)
            .min(hamza_docs::MAX_CHARS);
        let reader = DocReader::locate();
        // Dropping the read on cancel kills pdftotext/textutil (kill_on_drop).
        let doc = tokio::select! {
            r = reader.read(&path, offset.saturating_add(want)) => {
                r.map_err(|e| ToolError::Failed(format!("{} ({})", e, e.code())))?
            }
            () = ctx.cancel_token().cancelled() => return Err(ToolError::Cancelled),
        };
        let text: String = doc.text.chars().skip(offset).collect();
        let returned = text.chars().count();
        let more = doc.truncated || offset + returned < doc.chars;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(ToolOutput {
            summary: format!(
                "{name}: {} characters{}{}",
                doc.chars,
                doc.pages
                    .map(|p| format!(
                        ", {p} {}",
                        match doc.kind {
                            hamza_docs::DocKind::Sheet => "sheets",
                            hamza_docs::DocKind::Slides => "slides",
                            _ => "pages",
                        }
                    ))
                    .unwrap_or_default(),
                if more { " (more remains)" } else { "" }
            ),
            content: json!({
                "name": name,
                "kind": doc.kind,
                "pages": doc.pages,
                "chars": doc.chars,
                "offset": offset,
                "truncated": more,
                "text": text,
            }),
            origin: Origin::External,
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        if output.content.get("text").is_some_and(Value::is_string) {
            Ok(())
        } else {
            Err(ToolError::VerifyFailed("no document text".into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PDF: &str = if cfg!(windows) {
        "C:/x/a.pdf"
    } else {
        "/Users/x/a.pdf"
    };

    #[test]
    fn schema_requires_an_absolute_path_and_reads_only() {
        let t = DocumentReadTool::new();
        assert_eq!(t.descriptor().risk, RiskLevel::ReadOnly);
        assert!(t.targets(&json!({"path": "rel.pdf"})).is_err());
        let targets = t.targets(&json!({"path": PDF})).unwrap();
        assert!(matches!(
            &targets[0],
            Target::Path {
                access: Access::Read,
                ..
            }
        ));
        assert!(t.preview(&json!({"path": PDF})).summary.contains("a.pdf"));
    }
}
