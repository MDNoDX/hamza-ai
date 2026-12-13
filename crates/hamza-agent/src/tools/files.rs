//! `files_find` (capability `files.find`, READ_ONLY): the biggest files and exact duplicates
//! under one folder. Removing a duplicate is left to the owner's own click on the Files page.

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use hamza_policy::{Access, LinkMode, Origin, RiskLevel, Target};
use hamza_system::files::{self, FileBudget};
use serde_json::{Value, json};

use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

fn mb(bytes: u64) -> f64 {
    (bytes as f64 / 1e6 * 10.0).round() / 10.0
}

pub struct FilesFindTool {
    descriptor: ToolDescriptor,
}

impl Default for FilesFindTool {
    fn default() -> Self {
        Self::new()
    }
}

impl FilesFindTool {
    pub fn new() -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "files_find".into(),
                capability: "files.find".into(),
                description: "List the biggest files and the groups of exact duplicates (same \
                              SHA-256) under one folder, e.g. ~/Documents. Sizes in MB (base \
                              1000). Hidden folders, app bundles, node_modules and target are \
                              skipped; links are not followed. Read-only; up to ~20 s. Path \
                              must be absolute."
                    .into(),
                input_schema: json!({
                    "type": "object", "required": ["path"], "additionalProperties": false,
                    "properties": {"path": {"type": "string", "minLength": 1, "maxLength": 4096}}
                }),
                risk: RiskLevel::ReadOnly,
                timeout: Duration::from_secs(40),
                retry_safe: true,
                cancellable: true,
                heavy: true,
            },
        }
    }
}

fn folder(input: &Value) -> Result<PathBuf, ToolError> {
    let p = input
        .get("path")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .ok_or_else(|| ToolError::InvalidInput("missing path".into()))?;
    if p.is_absolute() {
        Ok(p)
    } else {
        Err(ToolError::InvalidInput("path must be absolute".into()))
    }
}

#[async_trait]
impl Tool for FilesFindTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(vec![Target::Path {
            path: folder(input)?,
            access: Access::Read,
            link_mode: LinkMode::FollowFinal,
        }])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        let p = folder(input)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        ToolPreview {
            summary: format!("Find big and duplicate files in {p} (nothing is changed)."),
            details: Vec::new(),
            targets: vec![p],
        }
    }

    async fn execute(&self, _input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let root = ctx
            .resolved_paths()
            .first()
            .map(|r| r.path.clone())
            .ok_or_else(|| ToolError::Failed("no authorized path".into()))?;
        let job = tokio::task::spawn_blocking(move || files::scan(&root, FileBudget::default()));
        let report = tokio::select! {
            r = job => r.map_err(|e| ToolError::Failed(e.to_string()))?
                .map_err(|e| ToolError::Failed(e.to_string()))?,
            () = ctx.cancel_token().cancelled() => return Err(ToolError::Cancelled),
        };
        let content = json!({
            "folder": report.root,
            "files": report.files,
            "totalMb": mb(report.bytes),
            "incomplete": report.partial,
            "largest": report.largest.iter().take(15).map(|f| json!({
                "path": f.path, "sizeMb": mb(f.bytes)
            })).collect::<Vec<_>>(),
            "duplicates": report.duplicates.iter().take(15).map(|g| json!({
                "sizeMb": mb(g.bytes),
                "copies": g.files.iter().map(|f| &f.path).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        });
        let waste: u64 = report
            .duplicates
            .iter()
            .map(|g| g.bytes * (g.files.len() as u64 - 1))
            .sum();
        Ok(ToolOutput {
            content,
            // File names are data written by whoever made the files.
            origin: Origin::External,
            summary: format!(
                "{} files, {} duplicate groups ({:.1} MB in extra copies)",
                report.files,
                report.duplicates.len(),
                mb(waste)
            ),
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        if output.content.get("files").is_some() {
            Ok(())
        } else {
            Err(ToolError::VerifyFailed("no report".into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn finds_duplicates_in_the_authorized_folder() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        std::fs::write(root.join("a.bin"), vec![9u8; 80_000]).unwrap();
        std::fs::write(root.join("b.bin"), vec![9u8; 80_000]).unwrap();
        let t = FilesFindTool::new();
        assert!(t.targets(&json!({"path": "rel"})).is_err());
        let resolved = hamza_policy::PathGuard::new()
            .resolve(&root, LinkMode::FollowFinal)
            .unwrap();
        let ctx = ToolContext::new(
            crate::gate::Authorized::for_tests(),
            tokio_util::sync::CancellationToken::new(),
            vec![resolved],
            "c".into(),
            None,
        );
        let out = t.execute(json!({"path": root}), &ctx).await.unwrap();
        assert_eq!(out.origin, Origin::External);
        assert_eq!(
            out.content["duplicates"][0]["copies"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        t.verify(&json!({}), &out).unwrap();
    }
}
