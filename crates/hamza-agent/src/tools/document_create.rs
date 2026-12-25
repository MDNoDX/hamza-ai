//! `document_create` (Phase 11c, capability `documents.office`, LOW): write a NEW Word (DOCX)
//! or Excel (XLSX) file into `~/Documents/HAMZA`. Never overwrites; the bytes are deterministic,
//! so `verify` rebuilds them and compares hashes. Spreadsheet text is never stored as a formula.

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use chrono::Local;
use hamza_docs::{Cell, Sheet};
use hamza_policy::{Access, LinkMode, Origin, RiskLevel, Target};
use serde_json::{Value, json};

use super::notes::{create_atomically, sha256_hex, slugify};
use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

/// Field added by `prepare` (the model cannot supply it: the schema forbids extra fields).
const FILE_NAME: &str = "_file_name";
const PREVIEW_LINES: usize = 6;

/// Where created documents go: `~/Documents/HAMZA`.
pub fn documents_dir(home: &Path) -> PathBuf {
    home.join("Documents").join("HAMZA")
}

pub struct DocumentCreateTool {
    descriptor: ToolDescriptor,
    dir: PathBuf,
}

impl DocumentCreateTool {
    pub fn new(home: impl AsRef<Path>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "document_create".into(),
                capability: "documents.office".into(),
                description: "Create a NEW Word (docx) or Excel (xlsx) file in ~/Documents/HAMZA \
                              (never overwrites; needs the user's approval unless allowed \
                              before). docx: give `body` in light Markdown — `#`, `##`, `###` \
                              headings, `- ` bullets, blank lines between paragraphs, \
                              `**bold**`. xlsx: give `sheets`, each with a name and rows of \
                              cells (string, number, boolean or null); text is always stored as \
                              text, never as a formula; `boldFirstRow` (default true) makes the \
                              first row a header."
                    .into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["format", "title"],
                    "additionalProperties": false,
                    "properties": {
                        "format": {"type": "string", "enum": ["docx", "xlsx"]},
                        "title": {"type": "string", "minLength": 1, "maxLength": 200,
                                  "description": "Document title (also used for the file name)."},
                        "body": {"type": "string", "maxLength": hamza_docs::MAX_BODY_CHARS,
                                 "description": "docx only: the text in light Markdown."},
                        "sheets": {
                            "type": "array", "minItems": 1, "maxItems": hamza_docs::MAX_SHEETS,
                            "description": "xlsx only.",
                            "items": {
                                "type": "object", "required": ["name", "rows"],
                                "additionalProperties": false,
                                "properties": {
                                    "name": {"type": "string", "maxLength": 100},
                                    "rows": {"type": "array", "maxItems": 10000, "items": {
                                        "type": "array", "maxItems": hamza_docs::MAX_COLUMNS,
                                        "items": {"type": ["string", "number", "boolean", "null"],
                                                  "maxLength": 32767}
                                    }}
                                }
                            }
                        },
                        "boldFirstRow": {"type": "boolean"}
                    }
                }),
                risk: RiskLevel::Low,
                timeout: Duration::from_secs(30),
                retry_safe: false,
                cancellable: true,
                heavy: false,
            },
            dir: documents_dir(home.as_ref()),
        }
    }

    fn path_for(&self, input: &Value) -> Result<PathBuf, ToolError> {
        let name = input
            .get(FILE_NAME)
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("input was not prepared".into()))?;
        if name.is_empty() || name.contains(['/', '\\', '\0']) || name.starts_with('.') {
            return Err(ToolError::InvalidInput("bad file name".into()));
        }
        Ok(self.dir.join(name))
    }
}

fn format_of(input: &Value) -> Result<&str, ToolError> {
    match input.get("format").and_then(Value::as_str) {
        Some(f @ ("docx" | "xlsx")) => Ok(f),
        _ => Err(ToolError::InvalidInput(
            "format must be docx or xlsx".into(),
        )),
    }
}

fn title_of(input: &Value) -> &str {
    input
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn sheets_of(input: &Value) -> Result<Vec<Sheet>, ToolError> {
    let raw = input
        .get("sheets")
        .and_then(Value::as_array)
        .ok_or_else(|| ToolError::InvalidInput("xlsx needs `sheets`".into()))?;
    raw.iter()
        .map(|s| {
            let rows = s
                .get("rows")
                .and_then(Value::as_array)
                .ok_or_else(|| ToolError::InvalidInput("each sheet needs `rows`".into()))?;
            Ok(Sheet {
                name: s
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                rows: rows
                    .iter()
                    .map(|r| {
                        r.as_array()
                            .map(|cells| {
                                cells
                                    .iter()
                                    .map(|c| match c {
                                        Value::String(t) => Cell::Text(t.clone()),
                                        Value::Bool(b) => Cell::Bool(*b),
                                        Value::Number(n) => {
                                            n.as_f64().map_or(Cell::Empty, Cell::Number)
                                        }
                                        _ => Cell::Empty,
                                    })
                                    .collect()
                            })
                            .unwrap_or_default()
                    })
                    .collect(),
            })
        })
        .collect()
}

/// The file's bytes. Same input → same bytes.
fn build(input: &Value) -> Result<Vec<u8>, ToolError> {
    let fail = |e: hamza_docs::DocError| ToolError::InvalidInput(e.to_string());
    match format_of(input)? {
        "docx" => {
            let body = input
                .get("body")
                .and_then(Value::as_str)
                .ok_or_else(|| ToolError::InvalidInput("docx needs `body`".into()))?;
            hamza_docs::docx_bytes(title_of(input), body).map_err(fail)
        }
        _ => {
            let bold = input
                .get("boldFirstRow")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            hamza_docs::xlsx_bytes(title_of(input), &sheets_of(input)?, bold).map_err(fail)
        }
    }
}

#[async_trait]
impl Tool for DocumentCreateTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    /// Check the content once and fix the file name, so the approved target and the written
    /// file are the same.
    fn prepare(&self, mut input: Value) -> Result<Value, ToolError> {
        let ext = format_of(&input)?.to_owned();
        build(&input)?;
        let slug = match slugify(title_of(&input)) {
            s if s == "note" && !title_of(&input).to_lowercase().contains("note") => {
                "document".to_owned()
            }
            s => s,
        };
        let name = format!("{}-{slug}.{ext}", Local::now().format("%Y%m%d-%H%M%S"));
        input
            .as_object_mut()
            .ok_or_else(|| ToolError::InvalidInput("expected an object".into()))?
            .insert(FILE_NAME.into(), Value::String(name));
        Ok(input)
    }

    fn targets(&self, input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(vec![Target::Path {
            path: self.path_for(input)?,
            access: Access::Write,
            link_mode: LinkMode::FollowFinal,
        }])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        let path = self
            .path_for(input)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let (kind, mut details) = if format_of(input) == Ok("xlsx") {
            let details = sheets_of(input)
                .unwrap_or_default()
                .iter()
                .map(|s| format!("Sheet «{}»: {} rows", s.name, s.rows.len()))
                .collect();
            ("Excel workbook", details)
        } else {
            let body = input
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let total = body.lines().count();
            let mut details: Vec<String> = body
                .lines()
                .take(PREVIEW_LINES)
                .map(str::to_owned)
                .collect();
            if total > PREVIEW_LINES {
                details.push(format!("… (+{} more lines)", total - PREVIEW_LINES));
            }
            ("Word document", details)
        };
        details.insert(0, format!("Title: {}", title_of(input)));
        ToolPreview {
            summary: format!("Create a new {kind}: {path}"),
            details,
            targets: vec![path],
        }
    }

    async fn execute(&self, input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        // Act on the canonical path the policy decision was made for.
        let path = ctx
            .resolved_paths()
            .first()
            .map(|r| r.path.clone())
            .ok_or_else(|| ToolError::Failed("no authorized target path".into()))?;
        let bytes = build(&input)?;
        create_atomically(&path, &bytes)?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(ToolOutput {
            content: json!({
                "path": path.display().to_string(),
                "format": format_of(&input)?,
                "bytes": bytes.len(),
                "sha256": sha256_hex(&bytes),
            }),
            origin: Origin::ToolTrusted,
            summary: format!("Created {name} in ~/Documents/HAMZA"),
        })
    }

    fn verify(&self, input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        let path = output
            .content
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::VerifyFailed("no path in output".into()))?;
        let expected = build(input).map_err(|e| ToolError::VerifyFailed(e.to_string()))?;
        let actual = std::fs::read(path)
            .map_err(|e| ToolError::VerifyFailed(format!("file not readable: {}", e.kind())))?;
        let hash = sha256_hex(&actual);
        if Some(hash.as_str()) != output.content.get("sha256").and_then(Value::as_str)
            || hash != sha256_hex(&expected)
        {
            return Err(ToolError::VerifyFailed("file content hash mismatch".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::Authorized;
    use crate::schema::validate;
    use hamza_policy::ResolvedPath;
    use tokio_util::sync::CancellationToken;

    fn ctx(path: &Path) -> ToolContext {
        ToolContext::new(
            Authorized::for_tests(),
            CancellationToken::new(),
            vec![ResolvedPath {
                path: path.to_path_buf(),
                exists: false,
                is_symlink: false,
            }],
            "c".into(),
            None,
        )
    }

    #[tokio::test]
    async fn creates_a_workbook_verifies_it_and_never_overwrites() {
        let home = tempfile::tempdir().unwrap();
        let home = dunce::canonicalize(home.path()).unwrap();
        let tool = DocumentCreateTool::new(&home);
        let raw = json!({"format": "xlsx", "title": "Oylik byudjet", "sheets": [
            {"name": "Byudjet", "rows": [["Oy", "Summa"], ["Yanvar", 100], ["=1+1", true, null]]}
        ]});
        validate(&tool.descriptor().input_schema, &raw).unwrap();
        let input = tool.prepare(raw).unwrap();
        let Target::Path { path, access, .. } = &tool.targets(&input).unwrap()[0] else {
            panic!()
        };
        assert_eq!(*access, Access::Write);
        assert!(path.starts_with(home.join("Documents/HAMZA")));
        assert!(path.to_string_lossy().ends_with("-oylik-byudjet.xlsx"));
        let preview = tool.preview(&input);
        assert!(preview.summary.contains("Excel workbook"));
        assert_eq!(preview.details[1], "Sheet «Byudjet»: 3 rows");

        let out = tool.execute(input.clone(), &ctx(path)).await.unwrap();
        tool.verify(&input, &out).unwrap();
        let text = hamza_docs::DocReader::locate()
            .read(path, 10_000)
            .await
            .unwrap()
            .text;
        assert!(text.contains("Yanvar\t100"), "{text}");
        assert!(text.contains("=1+1\tTRUE"), "{text}");

        let again = tool.execute(input.clone(), &ctx(path)).await.unwrap_err();
        assert!(again.to_string().contains("already exists"));
        std::fs::write(path, b"changed").unwrap();
        assert!(tool.verify(&input, &out).is_err());
    }

    #[tokio::test]
    async fn creates_a_word_document() {
        let home = tempfile::tempdir().unwrap();
        let home = dunce::canonicalize(home.path()).unwrap();
        let tool = DocumentCreateTool::new(&home);
        let input = tool
            .prepare(json!({"format": "docx", "title": "!!!", "body": "# Reja\n- bir"}))
            .unwrap();
        let Target::Path { path, .. } = &tool.targets(&input).unwrap()[0] else {
            panic!()
        };
        assert!(path.to_string_lossy().ends_with("-document.docx"));
        assert_eq!(tool.preview(&input).details[1], "# Reja");
        let out = tool.execute(input.clone(), &ctx(path)).await.unwrap();
        tool.verify(&input, &out).unwrap();
        assert_eq!(out.content["format"], "docx");
    }

    #[test]
    fn content_is_checked_before_approval() {
        let tool = DocumentCreateTool::new("/Users/x");
        assert!(
            tool.prepare(json!({"format": "docx", "title": "a"}))
                .is_err()
        );
        assert!(
            tool.prepare(json!({"format": "xlsx", "title": "a"}))
                .is_err()
        );
        assert!(
            tool.prepare(json!({"format": "pptx", "title": "a", "body": ""}))
                .is_err()
        );
        let schema = &tool.descriptor().input_schema;
        assert!(
            validate(
                schema,
                &json!({"format": "docx", "title": "a", "_file_name": "x"})
            )
            .is_err()
        );
        assert!(
            tool.targets(&json!({"format": "docx", "title": "a"}))
                .is_err()
        );
    }
}
