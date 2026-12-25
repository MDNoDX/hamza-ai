//! HAMZA permission engine.
//!
//! Every tool call is evaluated here before it runs (see `docs/architecture/SECURITY_ARCHITECTURE.md` §4–5).
//! This crate has no internal dependencies and performs no I/O except reading filesystem
//! metadata to canonicalize paths.

mod engine;
mod grant;
mod path_guard;
mod redact;
mod risk;

pub use engine::{Access, ActionRequest, Decision, Evaluation, PolicyEngine, Target};
pub use grant::{Grant, GrantError, GrantOrigin, GrantScope};
pub use path_guard::{LinkMode, PathError, PathGuard, ResolvedPath};
pub use redact::{redact_for_cloud, redact_secrets, redact_values, sensitive_env_values};
pub use risk::{Origin, RiskLevel};
