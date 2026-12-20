//! Phase 11a documents for the owner's own clicks: open a document and read its text on screen.
//! The agent reads documents through the `document_read` tool (policy gate, audit) instead.

use std::path::{Path, PathBuf};

use hamza_docs::{DocKind, DocReader};
use hamza_policy::LinkMode;

use crate::ipc::DocumentView;
use crate::{AppCore, CoreError};

/// Characters shown on the Documents page (the agent can read further in parts).
pub const SHOWN_CHARS: usize = 50_000;

impl AppCore {
    /// A readable document: resolved, not secret, not in a protected system folder.
    fn document_input(&self, path: &Path) -> Result<PathBuf, CoreError> {
        let guard = self.policy.guard();
        let resolved = guard
            .resolve(path, LinkMode::FollowFinal)
            .map_err(|e| CoreError::coded("policy_denied", e.to_string()))?;
        if guard.is_sensitive(&resolved.path) || guard.protected_root(&resolved.path).is_some() {
            return Err(CoreError::coded(
                "policy_denied",
                "HAMZA does not open files in secret or system folders",
            ));
        }
        if !resolved.path.is_file() {
            return Err(CoreError::coded("not_found", "not a file"));
        }
        Ok(resolved.path)
    }

    /// `~/Documents/HAMZA`, where `document_create` saves files, once it exists.
    pub fn documents_output_dir(&self) -> Result<PathBuf, CoreError> {
        std::fs::canonicalize(hamza_agent::tools::documents_dir(&self.home))
            .ok()
            .filter(|p| p.is_dir())
            .ok_or_else(|| CoreError::coded("documents_none", "no documents created yet"))
    }

    /// The text of a document the owner picked. Read-only; not audited (a view the owner
    /// opened themself, like the Files page).
    pub async fn document_open(&self, path: &Path) -> Result<DocumentView, CoreError> {
        let path = self.document_input(path)?;
        let doc = DocReader::locate()
            .read(&path, SHOWN_CHARS)
            .await
            .map_err(|e| CoreError::coded(e.code(), e.to_string()))?;
        Ok(DocumentView {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: path.display().to_string(),
            kind: match doc.kind {
                DocKind::Pdf => "pdf",
                DocKind::Rich => "rich",
                DocKind::Sheet => "sheet",
                DocKind::Slides => "slides",
                DocKind::Text => "text",
            }
            .into(),
            pages: doc.pages,
            chars: u32::try_from(doc.chars).unwrap_or(u32::MAX),
            truncated: doc.truncated,
            text: doc.text,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::AppCore;
    use crate::keychain::MemorySecretStore;
    use std::sync::Arc;

    fn open_core() -> (tempfile::TempDir, AppCore) {
        let tmp = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            &tmp.path().join("data"),
            tmp.path(),
            Arc::new(MemorySecretStore::new()),
        )
        .unwrap();
        (tmp, core)
    }

    #[tokio::test]
    async fn opens_a_text_document_and_refuses_secret_folders() {
        let (tmp, core) = open_core();
        let p = tmp.path().join("notes.md");
        std::fs::write(&p, "# Reja\n\nBirinchi qadam").unwrap();
        let d = core.document_open(&p).await.unwrap();
        assert_eq!(d.name, "notes.md");
        assert_eq!(d.kind, "text");
        assert_eq!(d.text, "# Reja\n\nBirinchi qadam");
        assert!(!d.truncated);

        let ssh = tmp.path().join(".ssh");
        std::fs::create_dir_all(&ssh).unwrap();
        let key = ssh.join("notes.txt");
        std::fs::write(&key, "x").unwrap();
        assert_eq!(
            core.document_open(&key).await.unwrap_err().code(),
            "policy_denied"
        );

        let sheet = tmp.path().join("a.numbers");
        std::fs::write(&sheet, "x").unwrap();
        assert_eq!(
            core.document_open(&sheet).await.unwrap_err().code(),
            "document_unsupported"
        );
    }
}
