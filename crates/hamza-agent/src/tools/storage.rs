//! `storage_scan` (capability `storage.scan`, READ_ONLY) and `storage_trash` (capability
//! `storage.cleanup`, MODIFYING): find what uses disk space in a fixed set of areas, and move one
//! approved item to the Trash. Nothing is ever deleted permanently; Finder can put it back.

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use hamza_policy::{Access, LinkMode, Origin, RiskLevel, Target};
use hamza_system::storage::{self, Budget, StorageArea};
use serde_json::{Value, json};

use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

fn gb(bytes: u64) -> f64 {
    (bytes as f64 / 1e9 * 100.0).round() / 100.0
}

/// The model-facing JSON: GB values, largest items first.
pub fn storage_json(areas: &[StorageArea]) -> Value {
    Value::Array(
        areas
            .iter()
            .map(|a| {
                json!({
                    "area": a.id,
                    "path": a.path,
                    "sizeGb": a.bytes.map(gb),
                    "canMoveItemsToTrash": a.cleanable,
                    "incomplete": a.partial,
                    "largest": a.top.iter().take(8).map(|i| json!({
                        "path": i.path,
                        "sizeGb": gb(i.bytes),
                        "folder": i.is_dir,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

pub struct StorageScanTool {
    descriptor: ToolDescriptor,
    home: PathBuf,
}

impl StorageScanTool {
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "storage_scan".into(),
                capability: "storage.scan".into(),
                description: "Find what uses disk space on the user's Mac: Downloads, app \
                              caches, Xcode build data, simulator caches, logs and the Trash, \
                              with the largest items of each. Sizes in GB (base 1000). A null \
                              size means the folder is missing or macOS did not allow reading \
                              it. Read-only; takes a few seconds."
                    .into(),
                input_schema: json!({"type": "object", "properties": {},
                                     "additionalProperties": false}),
                risk: RiskLevel::ReadOnly,
                timeout: Duration::from_secs(20),
                retry_safe: true,
                cancellable: true,
                heavy: false,
            },
            home: home.into(),
        }
    }
}

#[async_trait]
impl Tool for StorageScanTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, _input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(Vec::new())
    }

    fn preview(&self, _input: &Value) -> ToolPreview {
        ToolPreview {
            summary: "Measure Downloads, caches and the Trash (nothing is changed).".into(),
            details: Vec::new(),
            targets: Vec::new(),
        }
    }

    async fn execute(&self, _input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        let home = self.home.clone();
        let areas = tokio::task::spawn_blocking(move || storage::scan(&home, Budget::default()))
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        let total: u64 = areas.iter().filter_map(|a| a.bytes).sum();
        Ok(ToolOutput {
            content: storage_json(&areas),
            // File and folder names come from downloads and other apps: they are data, and a
            // trash request that follows a scan must count as externally influenced.
            origin: Origin::External,
            summary: format!("Measured {} areas, {:.1} GB in all", areas.len(), gb(total)),
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        match output.content.as_array() {
            Some(a) if !a.is_empty() => Ok(()),
            _ => Err(ToolError::VerifyFailed("no areas in output".into())),
        }
    }
}

pub struct StorageTrashTool {
    descriptor: ToolDescriptor,
    home: PathBuf,
}

impl StorageTrashTool {
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "storage_trash".into(),
                capability: "storage.cleanup".into(),
                description: "Move one item to the Trash to free space. Only a top-level item \
                              of Downloads, Library/Caches, Xcode DerivedData, simulator caches \
                              or Library/Logs, exactly as storage_scan listed it. Always needs \
                              the user's approval; the user can put it back from the Trash. The \
                              space is freed only when the user empties the Trash."
                    .into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["path"],
                    "additionalProperties": false,
                    "properties": {
                        "path": {"type": "string", "minLength": 2, "maxLength": 4096,
                                 "description": "Absolute path from storage_scan."}
                    }
                }),
                risk: RiskLevel::Modifying,
                timeout: Duration::from_secs(60),
                retry_safe: false,
                cancellable: false,
                heavy: false,
            },
            home: home.into(),
        }
    }

    fn path(&self, input: &Value) -> Result<PathBuf, ToolError> {
        let raw = input
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("missing path".into()))?;
        let path = PathBuf::from(raw);
        if storage::cleanable_item(&self.home, &path).is_none() {
            return Err(ToolError::InvalidInput(
                "only a top-level item of Downloads, caches, DerivedData or logs can go to the \
                 Trash"
                    .into(),
            ));
        }
        Ok(path)
    }
}

fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

#[async_trait]
impl Tool for StorageTrashTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(vec![Target::Path {
            path: self.path(input)?,
            access: Access::Write,
            // Trash a link itself, never what it points to.
            link_mode: LinkMode::OnLink,
        }])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        let path = input
            .get("path")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        ToolPreview {
            summary: format!("Move to the Trash (you can put it back): {path}"),
            details: Vec::new(),
            targets: vec![path],
        }
    }

    async fn execute(&self, _input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        // Act on the canonical path the policy decision was made for.
        let path = ctx
            .resolved_paths()
            .first()
            .map(|r| r.path.clone())
            .ok_or_else(|| ToolError::Failed("no authorized target path".into()))?;
        let home = self.home.clone();
        let moved = path.clone();
        tokio::task::spawn_blocking(move || storage::move_to_trash(&home, &moved))
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(ToolOutput {
            content: json!({"path": path.display().to_string(), "movedToTrash": true}),
            origin: Origin::ToolTrusted,
            summary: format!(
                "Moved {} to the Trash",
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ),
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        let path = output
            .content
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::VerifyFailed("no path in output".into()))?;
        if exists(Path::new(path)) {
            return Err(ToolError::VerifyFailed("the item is still in place".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_tool_targets_only_cleanable_items_and_acts_on_links_themselves() {
        let h = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(h.path().join("Downloads/old")).unwrap();
        std::fs::create_dir_all(h.path().join("Documents/thesis")).unwrap();
        let t = StorageTrashTool::new(h.path());
        assert_eq!(t.descriptor().risk, RiskLevel::Modifying);
        let ok = json!({"path": h.path().join("Downloads/old").display().to_string()});
        match &t.targets(&ok).unwrap()[0] {
            Target::Path {
                access, link_mode, ..
            } => {
                assert_eq!(*access, Access::Write);
                assert_eq!(*link_mode, LinkMode::OnLink);
            }
            other => panic!("unexpected target {other:?}"),
        }
        let docs = json!({"path": h.path().join("Documents/thesis").display().to_string()});
        assert!(t.targets(&docs).is_err());
        assert!(t.targets(&json!({"path": "Downloads/old"})).is_err());
        assert!(t.preview(&ok).summary.contains("Trash"));
    }

    #[tokio::test]
    async fn scan_tool_reports_areas_in_gb() {
        let h = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(h.path().join("Downloads")).unwrap();
        std::fs::write(h.path().join("Downloads/a.bin"), vec![1u8; 4096]).unwrap();
        let areas = storage::scan(h.path(), Budget::default());
        let v = storage_json(&areas);
        let dl = v
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["area"] == "downloads")
            .unwrap();
        assert_eq!(dl["canMoveItemsToTrash"], true);
        assert_eq!(dl["largest"][0]["folder"], false);
        let t = StorageScanTool::new(h.path());
        assert_eq!(t.descriptor().risk, RiskLevel::ReadOnly);
        let out = t
            .execute(
                json!({}),
                &ToolContext::new(
                    crate::gate::Authorized::for_tests(),
                    tokio_util::sync::CancellationToken::new(),
                    Vec::new(),
                    "c".into(),
                    None,
                ),
            )
            .await
            .unwrap();
        assert_eq!(
            out.origin,
            Origin::External,
            "file names are untrusted data"
        );
    }
}
