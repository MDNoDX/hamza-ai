//! `notes_create` (capability `notes.create`, MODIFYING): write a new Markdown note into the
//! app's workspace notes folder. Never overwrites; publishes atomically.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use chrono::Local;
use hamza_policy::{Access, LinkMode, Origin, RiskLevel, Target};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

/// Field added by `prepare` (the model cannot supply it: the schema forbids extra fields).
const FILE_NAME: &str = "_file_name";
const MAX_SLUG_CHARS: usize = 60;
const PREVIEW_LINES: usize = 6;

pub struct NotesCreateTool {
    descriptor: ToolDescriptor,
    notes_dir: PathBuf,
}

impl NotesCreateTool {
    /// `notes_dir` must be absolute, e.g. `<app data>/workspace/notes`. It is created on first
    /// use.
    pub fn new(notes_dir: impl Into<PathBuf>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "notes_create".into(),
                capability: "notes.create".into(),
                description: "Create a new Markdown note in HAMZA's notes folder. Needs the \
                              user's approval unless they allowed it before. Never overwrites \
                              an existing note."
                    .into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["title", "body"],
                    "additionalProperties": false,
                    "properties": {
                        "title": {"type": "string", "minLength": 1, "maxLength": 200,
                                  "description": "Note title (also used for the file name)."},
                        "body": {"type": "string", "maxLength": 100000,
                                 "description": "Markdown content of the note."}
                    }
                }),
                risk: RiskLevel::Modifying,
                timeout: Duration::from_secs(10),
                retry_safe: false,
                cancellable: true,
                heavy: false,
            },
            notes_dir: notes_dir.into(),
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
        Ok(self.notes_dir.join(name))
    }
}

fn str_field<'a>(input: &'a Value, key: &str) -> Result<&'a str, ToolError> {
    input
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::InvalidInput(format!("missing {key}")))
}

/// File-name-safe slug: letters/digits (any script) kept, everything else → `-`.
pub(crate) fn slugify(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
        if out.chars().count() >= MAX_SLUG_CHARS {
            break;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "note".into()
    } else {
        trimmed.to_owned()
    }
}

fn render(title: &str, body: &str) -> String {
    let title = title.replace(['\r', '\n'], " ");
    let body = body.trim_end();
    if body.is_empty() {
        format!("# {}\n", title.trim())
    } else {
        format!("# {}\n\n{body}\n", title.trim())
    }
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Write `content` to a temp file next to `path`, then hard-link it into place (fails if
/// `path` exists, so nothing is ever overwritten) and drop the temp name.
pub(crate) fn create_atomically(path: &Path, content: &[u8]) -> Result<(), ToolError> {
    let parent = path
        .parent()
        .ok_or_else(|| ToolError::Failed("the path has no parent folder".into()))?;
    fs::create_dir_all(parent)
        .map_err(|e| ToolError::Failed(format!("cannot create the folder: {}", e.kind())))?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let tmp = parent.join(format!(".hamza-{}-{nanos}.tmp", std::process::id()));
    let write = || -> std::io::Result<()> {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(content)?;
        f.sync_all()
    };
    if let Err(e) = write() {
        let _ = fs::remove_file(&tmp);
        return Err(ToolError::Failed(format!(
            "cannot write the file: {}",
            e.kind()
        )));
    }
    let linked = fs::hard_link(&tmp, path);
    // The temp name is ours; removing it never touches user data.
    let _ = fs::remove_file(&tmp);
    match linked {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(ToolError::Failed(
            "a file with this name already exists; nothing was overwritten".into(),
        )),
        Err(e) => Err(ToolError::Failed(format!(
            "cannot create the file: {}",
            e.kind()
        ))),
    }
}

#[async_trait]
impl Tool for NotesCreateTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    /// Fix the file name (timestamp + slug of the title) once, so the approved target and the
    /// written file are the same.
    fn prepare(&self, mut input: Value) -> Result<Value, ToolError> {
        let title = str_field(&input, "title")?.to_owned();
        let name = format!(
            "{}-{}.md",
            Local::now().format("%Y%m%d-%H%M%S"),
            slugify(&title)
        );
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
        let content = render(
            input
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            input
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        );
        let total = content.lines().count();
        let mut details: Vec<String> = content
            .lines()
            .take(PREVIEW_LINES)
            .map(str::to_owned)
            .collect();
        if total > PREVIEW_LINES {
            details.push(format!("… (+{} more lines)", total - PREVIEW_LINES));
        }
        ToolPreview {
            summary: format!("Create a new note file ({} bytes): {path}", content.len()),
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
        let content = render(str_field(&input, "title")?, str_field(&input, "body")?);
        create_atomically(&path, content.as_bytes())?;
        Ok(ToolOutput {
            content: json!({
                "path": path.display().to_string(),
                "bytes": content.len(),
                "sha256": sha256_hex(content.as_bytes()),
            }),
            origin: Origin::ToolTrusted,
            summary: format!(
                "Created note {}",
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ),
        })
    }

    fn verify(&self, input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        let path = output
            .content
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::VerifyFailed("no path in output".into()))?;
        let expected = render(str_field(input, "title")?, str_field(input, "body")?);
        let actual = fs::read(path)
            .map_err(|e| ToolError::VerifyFailed(format!("note not readable: {}", e.kind())))?;
        let hash = sha256_hex(&actual);
        if Some(hash.as_str()) != output.content.get("sha256").and_then(Value::as_str)
            || hash != sha256_hex(expected.as_bytes())
        {
            return Err(ToolError::VerifyFailed("note content hash mismatch".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::Authorized;
    use hamza_policy::ResolvedPath;
    use tokio_util::sync::CancellationToken;

    #[test]
    fn slugs_are_safe_and_keep_uzbek_letters() {
        assert_eq!(
            slugify("Xarid ro'yxati: sut, non"),
            "xarid-ro-yxati-sut-non"
        );
        assert_eq!(slugify("../../etc/passwd"), "etc-passwd");
        assert_eq!(slugify("Ўзбекча Сарлавҳа"), "ўзбекча-сарлавҳа");
        assert_eq!(slugify("///"), "note");
        assert!(slugify(&"a".repeat(500)).chars().count() <= MAX_SLUG_CHARS);
    }

    #[tokio::test]
    async fn creates_verifies_and_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let notes = dunce::canonicalize(dir.path()).unwrap().join("notes");
        let tool = NotesCreateTool::new(&notes);
        let input = tool
            .prepare(json!({"title": "Salom dunyo", "body": "Birinchi qator\nIkkinchi"}))
            .unwrap();
        let target = tool.targets(&input).unwrap();
        let Target::Path { path, .. } = &target[0] else {
            panic!()
        };
        assert!(path.starts_with(&notes));
        let preview = tool.preview(&input);
        assert_eq!(preview.targets, vec![path.display().to_string()]);
        assert_eq!(preview.details[0], "# Salom dunyo");
        let ctx = || {
            ToolContext::new(
                Authorized::for_tests(),
                CancellationToken::new(),
                vec![ResolvedPath {
                    path: path.clone(),
                    exists: false,
                    is_symlink: false,
                }],
                "c".into(),
                None,
            )
        };
        let out = tool.execute(input.clone(), &ctx()).await.unwrap();
        tool.verify(&input, &out).unwrap();
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "# Salom dunyo\n\nBirinchi qator\nIkkinchi\n"
        );
        let err = tool.execute(input.clone(), &ctx()).await.unwrap_err();
        assert!(err.to_string().contains("already exists"));
        // No temp files left behind.
        assert_eq!(fs::read_dir(&notes).unwrap().count(), 1);
        // Tampering is detected.
        fs::write(path, "changed").unwrap();
        assert!(tool.verify(&input, &out).is_err());
    }

    #[test]
    fn unprepared_input_has_no_target() {
        let tool = NotesCreateTool::new("/tmp/notes");
        assert!(tool.targets(&json!({"title": "x", "body": ""})).is_err());
    }
}
