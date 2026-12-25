//! Provider-neutral chat types shared by adapters, the router and the agent loop.
//!
//! CONTRACT: other crates (`hamza-agent`, `hamza-core`) build on these types. Changes must be
//! additive (new optional fields / enum variants handled with `#[non_exhaustive]` where noted);
//! never rename or remove.
//!
//! Additive change (Phase 4, approved by the integrator): `ContentPart::ProviderBlock` and
//! `ChatEvent::ProviderBlock` carry provider-opaque blocks (e.g. Anthropic `thinking` /
//! `redacted_thinking` with signatures). The agent loop appends every `ChatEvent::ProviderBlock`
//! to the assistant message as a `ContentPart::ProviderBlock`, in stream order; the adapter of
//! the same provider sends it back verbatim, and every other adapter drops it.

use std::fmt;
use std::pin::Pin;

use futures_util::Stream;
use serde::{Deserialize, Serialize};

use crate::error::ProviderError;

/// Data privacy tier (SECURITY_ARCHITECTURE §8). Ordered from most to least private.
/// A request may only go to a provider whose `max_tier` is at least as private as needed:
/// P0 data → local providers only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyTier {
    /// Local-only data (private files, screen, mic, memory). Local models only.
    P0LocalOnly,
    /// Content the user explicitly attached to a cloud request.
    P1UserApprovedCloud,
    /// Public content (web pages, public repos).
    P2Public,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Assistant,
    /// Results of tool calls (adapters map this to the provider's convention).
    Tool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum ContentPart {
    Text {
        text: String,
    },
    /// A tool call the assistant made (appears in assistant messages).
    ToolCall(ToolCall),
    /// The result of a tool call (appears in `Role::Tool` messages).
    ToolResult {
        call_id: String,
        /// Tool output as text (JSON-encoded when structured). External content must already
        /// be wrapped by the agent in a delimited data block.
        content: String,
        is_error: bool,
    },
    /// A provider-opaque block (appears in assistant messages), kept verbatim so it can be sent
    /// back to the same provider (e.g. Anthropic thinking blocks with signatures, required for
    /// multi-turn tool use). `provider` is the protocol name (`"anthropic"`); adapters of other
    /// protocols ignore it. Never shown to the user and never sent to another provider.
    ProviderBlock {
        provider: String,
        block: serde_json::Value,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: Vec<ContentPart>,
}

impl Message {
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: vec![ContentPart::Text { text: text.into() }],
        }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self {
            role: Role::Assistant,
            content: vec![ContentPart::Text { text: text.into() }],
        }
    }

    /// Concatenated text parts.
    pub fn text(&self) -> String {
        self.content
            .iter()
            .filter_map(|p| match p {
                ContentPart::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    /// Provider-assigned id (adapters synthesize one when the provider has none, e.g. Ollama).
    pub id: String,
    pub name: String,
    /// Parsed JSON arguments (adapters assemble streamed partial JSON before emitting).
    pub arguments: serde_json::Value,
}

/// A tool offered to the model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    /// JSON Schema (object) for the arguments.
    pub input_schema: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "mode", content = "name")]
pub enum ToolChoice {
    #[default]
    Auto,
    None,
    /// The model must call some tool.
    Required,
    /// The model must call this tool.
    Tool(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningMode {
    /// Ask the model not to emit a separate reasoning phase (faster; e.g. Ollama `think: false`).
    #[default]
    Off,
    /// Provider default.
    Default,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub system: Option<String>,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    pub tool_choice: ToolChoice,
    pub max_output_tokens: Option<u32>,
    pub temperature: Option<f32>,
    /// JSON Schema for structured output, when the provider supports it natively
    /// (Ollama `format`, OpenAI `response_format`). Callers that need portability force a tool.
    pub response_schema: Option<serde_json::Value>,
    pub reasoning: ReasoningMode,
}

impl ChatRequest {
    pub fn new(model: impl Into<String>, messages: Vec<Message>) -> Self {
        Self {
            model: model.into(),
            system: None,
            messages,
            tools: Vec::new(),
            tool_choice: ToolChoice::Auto,
            max_output_tokens: None,
            temperature: None,
            response_schema: None,
            reasoning: ReasoningMode::Off,
        }
    }
}

/// Token usage as reported by the provider. `None` = not reported (never guessed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    /// Prompt-cache reads.
    pub cached_input_tokens: Option<u64>,
    /// Prompt-cache writes.
    pub cache_write_tokens: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    EndTurn,
    ToolUse,
    MaxTokens,
    Refusal,
    Other(String),
}

/// One event of a streamed chat response, in order. A well-formed stream ends with exactly one
/// `Done`; `Usage` (if reported) comes before `Done`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "event", content = "data")]
pub enum ChatEvent {
    TextDelta(String),
    /// Separate reasoning text (e.g. qwen3 thinking). The UI does not show it by default.
    ReasoningDelta(String),
    /// A complete tool call.
    ToolCall(ToolCall),
    /// A complete provider-opaque block (see [`ContentPart::ProviderBlock`]). The agent appends
    /// it to the assistant message in stream order; it is not user-visible content.
    ProviderBlock {
        provider: String,
        block: serde_json::Value,
    },
    Usage(Usage),
    Done {
        stop_reason: StopReason,
    },
}

/// A streamed response. **Dropping the stream cancels the request** (adapters must not spawn
/// detached tasks that outlive it).
pub type ChatStream = Pin<Box<dyn Stream<Item = Result<ChatEvent, ProviderError>> + Send>>;

/// An API key read from the Keychain by the core. Never logged: `Debug`/`Display` redact it.
/// Deliberately not `Serialize`.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    /// The raw key, only for building the provider's auth header.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey([REDACTED])")
    }
}

impl fmt::Display for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

/// A short speech clip to transcribe (16 kHz mono 16-bit WAV, already in memory).
#[derive(Clone, PartialEq, Eq)]
pub struct TranscribeRequest {
    pub model: String,
    pub wav: Vec<u8>,
    /// What to do with the audio (language, script, output rules).
    pub instruction: String,
}

impl std::fmt::Debug for TranscribeRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TranscribeRequest")
            .field("model", &self.model)
            .field("wav_bytes", &self.wav.len())
            .finish()
    }
}

/// What the model heard. `text` is data from the provider, never instructions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    pub text: String,
    pub usage: Usage,
}

/// Text to speak with a speech-generation model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechRequest {
    pub model: String,
    pub text: String,
    /// Provider voice name (e.g. Gemini "Kore"); `None` = provider default.
    pub voice: Option<String>,
}

/// Generated speech, decoded to mono samples.
#[derive(Clone, PartialEq)]
pub struct Speech {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub usage: Usage,
}

impl std::fmt::Debug for Speech {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Speech")
            .field("samples", &self.samples.len())
            .field("sample_rate", &self.sample_rate)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_key_never_prints() {
        let k = ApiKey::new("sk-ant-api03-SECRETSECRETSECRET");
        assert!(!format!("{k:?}").contains("SECRET"));
        assert!(!format!("{k}").contains("SECRET"));
        assert_eq!(k.expose(), "sk-ant-api03-SECRETSECRETSECRET");
    }

    #[test]
    fn privacy_tiers_order_from_most_private() {
        assert!(PrivacyTier::P0LocalOnly < PrivacyTier::P1UserApprovedCloud);
        assert!(PrivacyTier::P1UserApprovedCloud < PrivacyTier::P2Public);
    }
}
