//! The `Provider` trait (ARCHITECTURE §4.3).

use async_trait::async_trait;

use crate::error::{ProviderError, ProviderErrorKind};
use crate::types::{ChatRequest, ChatStream, Speech, SpeechRequest, TranscribeRequest, Transcript};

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

    /// Transcribe a short speech clip with a model that takes audio input (registry
    /// `input_modalities` contains `audio`). Adapters without audio support refuse.
    async fn transcribe(&self, req: TranscribeRequest) -> Result<Transcript, ProviderError> {
        let _ = req;
        Err(ProviderError::new(
            ProviderErrorKind::InvalidRequest,
            self.id(),
            "this provider cannot transcribe audio",
        ))
    }

    /// Generate speech with a model whose registry `output_modalities` contains `audio`.
    /// Adapters without speech generation refuse.
    async fn synthesize(&self, req: SpeechRequest) -> Result<Speech, ProviderError> {
        let _ = req;
        Err(ProviderError::new(
            ProviderErrorKind::InvalidRequest,
            self.id(),
            "this provider cannot generate speech",
        ))
    }
}
