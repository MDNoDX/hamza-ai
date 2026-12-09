//! Typed provider errors. `code()` is the stable class the UI localizes (`errors.<code>`).

use std::time::Duration;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderErrorKind {
    /// 401/403 or missing key.
    Auth,
    /// 402: the account has no credit / needs a paid plan.
    Billing,
    /// 429. `retry_after` from the provider when given.
    RateLimited {
        retry_after: Option<Duration>,
    },
    /// DNS, connect, TLS, connection reset, local runtime not running.
    Network,
    Timeout,
    /// The caller dropped / cancelled the request.
    Cancelled,
    /// 400-class request problems (bad schema, context too long, ...).
    InvalidRequest,
    ModelNotFound,
    /// 5xx / 529 overloaded / provider down.
    Unavailable,
    /// The provider answered with something we could not parse.
    BadResponse,
}

/// A provider error. `message` must already be free of secrets (adapters never include
/// request headers or keys; the core redacts again before anything leaves it).
#[derive(Debug, Clone, Error, PartialEq, Eq)]
#[error("{provider}: {message}")]
pub struct ProviderError {
    pub kind: ProviderErrorKind,
    pub provider: String,
    pub message: String,
    pub http_status: Option<u16>,
}

impl ProviderError {
    pub fn new(
        kind: ProviderErrorKind,
        provider: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            provider: provider.into(),
            message: message.into(),
            http_status: None,
        }
    }

    pub fn with_status(mut self, status: u16) -> Self {
        self.http_status = Some(status);
        self
    }

    /// Stable machine-readable class, mirrored in the UI catalog as `errors.<code>`.
    pub fn code(&self) -> &'static str {
        match self.kind {
            ProviderErrorKind::Auth => "provider_auth",
            ProviderErrorKind::Billing => "provider_billing",
            ProviderErrorKind::RateLimited { .. } => "rate_limited",
            ProviderErrorKind::Network => "network",
            ProviderErrorKind::Timeout => "timeout",
            ProviderErrorKind::Cancelled => "cancelled",
            ProviderErrorKind::InvalidRequest => "invalid_request",
            ProviderErrorKind::ModelNotFound => "model_not_found",
            ProviderErrorKind::Unavailable => "provider_unavailable",
            ProviderErrorKind::BadResponse => "bad_response",
        }
    }

    /// Whether the key or account of this provider is unusable (rejected key, blocked account,
    /// no credit). The same request may go to *another* provider (another key), never again to
    /// this one.
    pub fn switches_provider(&self) -> bool {
        matches!(
            self.kind,
            ProviderErrorKind::Auth | ProviderErrorKind::Billing
        )
    }

    /// Whether the same request may be retried / sent to a fallback model.
    /// Auth, invalid request and cancellation are never retried.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self.kind,
            ProviderErrorKind::RateLimited { .. }
                | ProviderErrorKind::Network
                | ProviderErrorKind::Timeout
                | ProviderErrorKind::Unavailable
        )
    }
}
