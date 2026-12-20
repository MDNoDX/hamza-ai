//! HAMZA task engine (ARCHITECTURE §4.5).
//!
//! - [`TaskStore`]: stateless SQLite persistence for tasks, task dependencies (DAG) and plan
//!   steps (DAG inside one task), with enforced state transitions and startup recovery.
//! - [`TaskRuntime`] / [`TaskHandle`]: live cancellation tokens (child tokens per step),
//!   pause/resume, [`TaskEvent`] broadcast for the UI.
//! - [`run_with_retry`]: per-attempt timeout, cancellation, retries with backoff only for
//!   retry-safe work.
//! - [`HeavyModelLock`]: one GPU/RAM-heavy job at a time.

mod model;
pub mod reminders;
mod runtime;
mod store;

pub use model::{
    NewStep, NewTask, RISK_NAMES, RecoveryReport, Step, StepStatus, Task, TaskErrorInfo, TaskStatus,
};
pub use runtime::{
    HeavyModelLock, HeavyModelPermit, LockError, RetryPolicy, RunError, RuntimeError, TaskEvent,
    TaskHandle, TaskRuntime, run_with_retry, wait_unpaused,
};
pub use store::{TaskStore, TaskStoreError, dependents_of, validate_plan};
