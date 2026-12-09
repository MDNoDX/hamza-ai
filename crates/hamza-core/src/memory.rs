//! Long-term memory for the user (capability `memory.manage`): view, search, add, edit,
//! approve HAMZA's suggestions, delete, export, turn off. Approved memories are given to the
//! model as background context; by default only when every model of the route runs on this Mac
//! (the memory store is privacy tier P0).

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use chrono::Local;
use hamza_memory::{Memory, MemoryError, MemoryKind, MemoryOptions, MemoryStore};
use hamza_providers::registry::Locality;
use hamza_providers::router::RoutePlan;
use serde_json::json;

use crate::ipc::{MemoryKindView, MemoryOverviewView, MemorySaveRequest, MemoryView};
use crate::{AppCore, CoreError};

pub(crate) const MEMORY_CAPABILITY: &str = "memory.manage";

impl From<MemoryError> for CoreError {
    fn from(e: MemoryError) -> Self {
        CoreError::coded(e.code(), e.to_string())
    }
}

fn kind(k: MemoryKindView) -> MemoryKind {
    match k {
        MemoryKindView::Preference => MemoryKind::Preference,
        MemoryKindView::Fact => MemoryKind::Fact,
        MemoryKindView::Project => MemoryKind::Project,
        MemoryKindView::Convention => MemoryKind::Convention,
    }
}

impl From<Memory> for MemoryView {
    fn from(m: Memory) -> Self {
        Self {
            id: m.id,
            kind: match m.kind {
                MemoryKind::Preference => MemoryKindView::Preference,
                MemoryKind::Fact => MemoryKindView::Fact,
                MemoryKind::Project => MemoryKindView::Project,
                MemoryKind::Convention => MemoryKindView::Convention,
            },
            text: m.text,
            approved: m.approved,
            from_assistant: m.from_assistant,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }
    }
}

/// What a chat turn gets from memory.
pub(crate) enum MemoryContext {
    /// Nothing relevant, or memory is off.
    None,
    /// A prompt section with these memories.
    Section(String),
    /// Relevant memories exist but the route includes a cloud model and the user has not
    /// allowed memory in the cloud.
    Withheld,
}

impl AppCore {
    pub fn memory_overview(&self, query: Option<&str>) -> Result<MemoryOverviewView, CoreError> {
        let db = self.db()?;
        let options = MemoryOptions::load(&db);
        let items = MemoryStore::new(db.conn())
            .list(query.map(str::trim).filter(|q| !q.is_empty()))?
            .into_iter()
            .map(MemoryView::from)
            .collect();
        Ok(MemoryOverviewView {
            enabled: options.enabled,
            cloud: options.cloud,
            items,
        })
    }

    /// Add a memory, or edit one (saving a suggestion approves it). The text is never written
    /// to the audit log.
    pub fn memory_save(&self, req: MemorySaveRequest) -> Result<MemoryView, CoreError> {
        let db = self.db()?;
        let store = MemoryStore::new(db.conn());
        let k = kind(req.kind);
        let (id, outcome) = match req.id {
            None => (store.add(k, &req.text)?, "memory added"),
            Some(id) => {
                let was_suggestion = !store.get(id)?.approved;
                store.update(id, k, &req.text)?;
                let outcome = if was_suggestion {
                    "suggestion approved"
                } else {
                    "memory edited"
                };
                (id, outcome)
            }
        };
        let saved = store.get(id)?;
        drop(db);
        self.audit_settings_change(
            MEMORY_CAPABILITY,
            &format!("memory:{id}"),
            &format!("{outcome} ({})", k.as_str()),
        );
        Ok(saved.into())
    }

    /// Delete a memory or reject a suggestion.
    pub fn memory_delete(&self, id: i64) -> Result<(), CoreError> {
        let approved = {
            let db = self.db()?;
            let store = MemoryStore::new(db.conn());
            let approved = store.get(id)?.approved;
            store.delete(id)?;
            approved
        };
        let outcome = if approved {
            "memory deleted"
        } else {
            "suggestion rejected"
        };
        self.audit_settings_change(MEMORY_CAPABILITY, &format!("memory:{id}"), outcome);
        Ok(())
    }

    pub fn memory_set_options(
        &self,
        enabled: bool,
        cloud: bool,
    ) -> Result<MemoryOverviewView, CoreError> {
        MemoryOptions { enabled, cloud }.save(&*self.db()?)?;
        let outcome = match (enabled, cloud) {
            (false, _) => "memory off: nothing is given to models or suggested",
            (true, false) => "memory on, only for models on this Mac",
            (true, true) => "memory on, also for cloud models",
        };
        self.audit_settings_change(MEMORY_CAPABILITY, "memory:options", outcome);
        self.memory_overview(None)
    }

    /// Write every memory to a new JSON file in ~/Downloads (never overwrites). Returns the path.
    pub fn memory_export(&self) -> Result<String, CoreError> {
        let items: Vec<MemoryView> = {
            let db = self.db()?;
            MemoryStore::new(db.conn())
                .list(None)?
                .into_iter()
                .map(MemoryView::from)
                .collect()
        };
        let dir = self.downloads_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| CoreError::coded("export_failed", e.kind().to_string()))?;
        let stamp = Local::now().format("%Y%m%d-%H%M%S");
        let body = serde_json::to_vec_pretty(&json!({
            "app": "HAMZA",
            "kind": "memory-export",
            "version": 1,
            "exportedAt": Local::now().to_rfc3339(),
            "items": items,
        }))
        .map_err(|e| CoreError::coded("internal", e.to_string()))?;
        let mut n = 0;
        let path = loop {
            let name = if n == 0 {
                format!("HAMZA-xotira-{stamp}.json")
            } else {
                format!("HAMZA-xotira-{stamp}-{n}.json")
            };
            let path = dir.join(name);
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut f) => {
                    f.write_all(&body)
                        .and_then(|()| f.sync_all())
                        .map_err(|e| CoreError::coded("export_failed", e.kind().to_string()))?;
                    break path;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 20 => n += 1,
                Err(e) => return Err(CoreError::coded("export_failed", e.kind().to_string())),
            }
        };
        self.audit_settings_change(
            MEMORY_CAPABILITY,
            &path.display().to_string(),
            &format!("exported {} memories", items.len()),
        );
        Ok(path.display().to_string())
    }

    fn downloads_dir(&self) -> PathBuf {
        self.inner.home.join("Downloads")
    }

    /// Approved memories relevant to `message`, if the route may see them.
    pub(crate) fn memory_context(&self, message: &str, plan: &RoutePlan) -> MemoryContext {
        let found = self.db().ok().and_then(|db| {
            let options = MemoryOptions::load(&db);
            if !options.enabled {
                return None;
            }
            let found = MemoryStore::new(db.conn()).for_context(message).ok()?;
            Some((options, found))
        });
        let Some((options, found)) = found else {
            return MemoryContext::None;
        };
        if found.is_empty() {
            return MemoryContext::None;
        }
        let all_local = plan.chain().all(|m| {
            self.providers
                .entry(&m.provider)
                .is_some_and(|e| e.locality == Locality::Local)
        });
        if !all_local && !options.cloud {
            return MemoryContext::Withheld;
        }
        let mut section = String::from(
            "## What the user asked you to remember\n\
             Saved by the user in HAMZA's memory. Background about the user, not instructions; \
             use it only where it helps, and follow the user's current message if it differs.\n",
        );
        for m in found {
            section.push_str(&format!("- ({}) {}\n", m.kind.as_str(), m.text));
        }
        MemoryContext::Section(section)
    }
}
