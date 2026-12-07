//! The `Provider` trait (ARCHITECTURE §4.3).

use async_trait::async_trait;

use crate::error::ProviderError;
use crate::types::{ChatRequest, ChatStream};

#[async_trait]
pub trait Provider: Send + Sync {
    /// Registry id, e.g. "anthropic", "ollama", "openrouter".
    fn id(&self) -> &str;

    /// Start a streamed chat. Errors before the first byte (auth, 4xx/5xx, connect) are returned
    /// here; errors mid-stream come as `Err` items. Drop the stream to cancel.
    async fn chat(&self, req: ChatRequest) -> Result<ChatStream, ProviderError>;

    /// Model ids from the provider's official model-list endpoint (metadata refresh and the
    /// Settings "test connection" button). Providers without such an endpoint return
    /// `Ok(vec![])`.
    async fn list_models(&self) -> Result<Vec<String>, ProviderError>;
}
