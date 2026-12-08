//! Built-in tools: Phase 4 demos (one READ_ONLY, one MODIFYING) and Phase 5 Mac metrics.

mod notes;
mod system_metrics;
mod system_time;

pub use notes::NotesCreateTool;
pub use system_metrics::{SystemMetricsTool, metrics_json};
pub use system_time::SystemTimeTool;
