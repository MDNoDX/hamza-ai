//! HAMZA LLM providers (ARCHITECTURE §4.3, TECHNOLOGY_DECISIONS D5–D7).
//!
//! - [`types`]: provider-neutral chat types (shared contract with `hamza-agent`/`hamza-core`).
//! - [`Provider`]: the adapter trait. Adapters never read secrets themselves; the core passes an
//!   [`ApiKey`] read from the Keychain.
//! - [`MockProvider`]: scripted provider for tests.
//! - [`registry`]: data-driven provider/model capability registry (`registry/providers.json`).
//! - [`adapters`]: Anthropic, Ollama and generic OpenAI-compatible adapters + [`build_provider`].
//! - [`router`]: privacy-first model routing; [`fallback`]: fallback runner; [`usage`]: cost.
//!
//! This crate depends on no other hamza-* crate and performs no disk I/O.

pub mod adapters;
mod error;
pub mod fallback;
mod mock;
mod provider;
pub mod registry;
pub mod router;
pub mod types;
pub mod usage;

pub use adapters::{
    AnthropicProvider, LoadedModel, OllamaProvider, OpenAiCompatProvider, build_provider,
    build_provider_with_client, new_http_client, shared_http_client,
};
pub use error::{ProviderError, ProviderErrorKind};
pub use fallback::{Attempt, FallbackError, FallbackOutcome, FallbackPolicy, run_with_fallback};
pub use mock::{MockProvider, MockTurn};
pub use provider::Provider;
pub use registry::{
    AuthStyle, FreeTier, FreeTierKind, Locality, Modality, ModelEntry, ModelSource, Pricing,
    ProviderEntry, ProviderKind, ProviderRegistry, RegistryError,
};
pub use router::{
    Availability, ModelRef, OverrideRejection, RouteError, RoutePlan, RouteRequest, TaskClass,
    is_free, route,
};
pub use types::{
    ApiKey, ChatEvent, ChatRequest, ChatStream, ContentPart, Message, PrivacyTier, ReasoningMode,
    Role, Speech, SpeechRequest, StopReason, ToolCall, ToolChoice, ToolSpec, TranscribeRequest,
    Transcript, Usage,
};
pub use usage::{CostEstimate, estimate_cost};
