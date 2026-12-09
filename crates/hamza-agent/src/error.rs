//! Typed agent errors. `code()` strings are the UI's localized message keys (`errors.<code>`).

use hamza_providers::{ProviderError, ProviderErrorKind};
use thiserror::Error;

/// Every error code the agent can report, besides the provider codes passed through from
/// [`ProviderError::code`].
pub mod codes {
    pub const POLICY_DENIED: &str = "policy_denied";
    pub const APPROVAL_DENIED: &str = "approval_denied";
    pub const TOOL_FAILED: &str = "tool_failed";
    pub const TOOL_TIMEOUT: &str = "tool_timeout";
    pub const INVALID_PLAN: &str = "invalid_plan";
    pub const BUDGET_EXCEEDED: &str = "budget_exceeded";
    pub const CANCELLED: &str = "cancelled";
    pub const INTERNAL: &str = "internal";
}

/// Errors that end an agent run, and the error classes reported for individual tool calls.
/// Messages must not contain secrets (tool output is passed through
/// `hamza_policy::redact_secrets` before it reaches an error).
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum AgentError {
    #[error(transparent)]
    Provider(#[from] ProviderError),
    #[error("denied by policy: {0}")]
    PolicyDenied(String),
    #[error("the user denied the action: {0}")]
    ApprovalDenied(String),
    #[error("tool {tool} failed: {message}")]
    ToolFailed { tool: String, message: String },
    #[error("tool {tool} timed out")]
    ToolTimeout { tool: String },
    #[error("invalid plan: {0}")]
    InvalidPlan(String),
    #[error("budget exceeded: {0}")]
    BudgetExceeded(String),
    #[error("cancelled")]
    Cancelled,
    #[error("internal error: {0}")]
    Internal(String),
}

impl AgentError {
    /// Stable machine-readable class. Provider errors keep their own code (`provider_auth`,
    /// `rate_limited`, `network`, `timeout`, `cancelled`, `invalid_request`, `model_not_found`,
    /// `provider_unavailable`, `bad_response`).
    pub fn code(&self) -> &'static str {
        match self {
            AgentError::Provider(e) => e.code(),
            AgentError::PolicyDenied(_) => codes::POLICY_DENIED,
            AgentError::ApprovalDenied(_) => codes::APPROVAL_DENIED,
            AgentError::ToolFailed { .. } => codes::TOOL_FAILED,
            AgentError::ToolTimeout { .. } => codes::TOOL_TIMEOUT,
            AgentError::InvalidPlan(_) => codes::INVALID_PLAN,
            AgentError::BudgetExceeded(_) => codes::BUDGET_EXCEEDED,
            AgentError::Cancelled => codes::CANCELLED,
            AgentError::Internal(_) => codes::INTERNAL,
        }
    }

    /// True for user/host cancellation, including a provider stream reporting cancellation.
    pub fn is_cancelled(&self) -> bool {
        match self {
            AgentError::Cancelled => true,
            AgentError::Provider(e) => e.kind == ProviderErrorKind::Cancelled,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_codes_pass_through() {
        let cases = [
            (ProviderErrorKind::Auth, "provider_auth"),
            (ProviderErrorKind::Billing, "provider_billing"),
            (
                ProviderErrorKind::RateLimited { retry_after: None },
                "rate_limited",
            ),
            (ProviderErrorKind::Network, "network"),
            (ProviderErrorKind::Timeout, "timeout"),
            (ProviderErrorKind::Cancelled, "cancelled"),
            (ProviderErrorKind::InvalidRequest, "invalid_request"),
            (ProviderErrorKind::ModelNotFound, "model_not_found"),
            (ProviderErrorKind::Unavailable, "provider_unavailable"),
            (ProviderErrorKind::BadResponse, "bad_response"),
        ];
        for (kind, code) in cases {
            let e = AgentError::from(ProviderError::new(kind, "p", "m"));
            assert_eq!(e.code(), code);
        }
    }

    #[test]
    fn agent_codes_are_stable() {
        let t = || "t".to_string();
        assert_eq!(AgentError::PolicyDenied(t()).code(), "policy_denied");
        assert_eq!(AgentError::ApprovalDenied(t()).code(), "approval_denied");
        assert_eq!(
            AgentError::ToolFailed {
                tool: t(),
                message: t()
            }
            .code(),
            "tool_failed"
        );
        assert_eq!(AgentError::ToolTimeout { tool: t() }.code(), "tool_timeout");
        assert_eq!(AgentError::InvalidPlan(t()).code(), "invalid_plan");
        assert_eq!(AgentError::BudgetExceeded(t()).code(), "budget_exceeded");
        assert_eq!(AgentError::Cancelled.code(), "cancelled");
        assert_eq!(AgentError::Internal(t()).code(), "internal");
        assert!(AgentError::Cancelled.is_cancelled());
    }
}
