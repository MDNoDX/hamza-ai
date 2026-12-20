//! Built-in tools: Phase 4 demos (one READ_ONLY, one MODIFYING) Phase 5 Mac metrics and Phase 7 storage.

mod apps;
mod document_create;
mod documents;
mod files;
mod media;
mod memory;
mod notes;
mod reminders;
mod storage;
mod system_metrics;
mod system_time;
mod web;
mod web_search;

pub use apps::{AppOpenTool, AppQuitTool, AppsInstalledTool, AppsListTool, processes_json};
pub use document_create::{DocumentCreateTool, documents_dir};
pub use documents::DocumentReadTool;
pub use files::FilesFindTool;
pub use media::{AudioNormalizeTool, GifMakeTool, MediaInfoTool, media_dir};
pub use memory::MemoryRememberTool;
pub use notes::NotesCreateTool;
pub use reminders::ReminderCreateTool;
pub use storage::{StorageScanTool, StorageTrashTool, storage_json};
pub use system_metrics::{SystemMetricsTool, metrics_json};
pub use system_time::SystemTimeTool;
pub use web::WebFetchTool;
pub use web_search::{SearchAccount, SearchUsage, WebSearchTool};
