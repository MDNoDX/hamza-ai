//! Native Ollama adapter (`POST /api/chat`, NDJSON streaming).
//!
//! - `think: false` when `ReasoningMode::Off`; thinking text (if any) → `ReasoningDelta`.
//! - `format` carries `response_schema`; `options.num_predict` / `options.temperature`.
//! - Usage from `prompt_eval_count` / `eval_count` (no prompt-cache counts are reported).
//! - `keep_alive` defaults to [`DEFAULT_KEEP_ALIVE`] so a model does not stay resident on a
//!   16 GB Mac; [`OllamaProvider::unload`] evicts a model immediately.

use std::collections::VecDeque;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Decoder, LineBuffer, bad_response, cut_short, drive, host_of, join_url, send};
use crate::error::{ProviderError, ProviderErrorKind};
use crate::provider::Provider;
use crate::registry::ProviderEntry;
use crate::types::{
    ChatEvent, ChatRequest, ChatStream, ContentPart, ReasoningMode, Role, StopReason, ToolCall,
    Usage,
};

/// Default `keep_alive` for chat requests.
pub const DEFAULT_KEEP_ALIVE: &str = "5m";

/// Largest context window (`options.num_ctx`) asked for by default. Without `num_ctx` Ollama may
/// use 4096 tokens and silently drop the start of the prompt (the system prompt and the user's
/// request) once a tool result such as a web page is added.
pub const DEFAULT_NUM_CTX: u32 = 16_384;

/// Context for ordinary chats. The KV cache grows with the context (about 1 GB more for an 8B
/// model at 16K), so the large size is used only when the request needs it. Ollama reloads the
/// model when `num_ctx` changes, so there are just two sizes.
pub const SMALL_NUM_CTX: u32 = 8_192;

/// Longest answer when the request names no limit. A small model can repeat itself without end
/// (seen with qwen3:8b in Uzbek), which would keep the Mac busy until someone cancels.
pub const DEFAULT_NUM_PREDICT: u32 = 2_048;

/// Mild penalty for repeated tokens; qwen3 ships with none (1.0). Measured 2026-12-24: at 1.0 a
/// plain Uzbek question ended in one word repeated to the limit, at 1.1 it was answered.
const REPEAT_PENALTY: f32 = 1.1;

/// The smallest of the two sizes that holds this request and its answer. Conversation text is
/// counted as one token per 2 bytes (measured: Uzbek Latin web text is about 2 bytes a token for
/// qwen3), the English system prompt and tool list as one per 4 (measured: 4.5). Both over-count
/// a little, so the prompt is never cut.
fn context_for(body: &Value, max_output: Option<u32>, max: u32) -> u32 {
    let bytes = |v: Option<&Value>| {
        v.map_or(0, |v| {
            serde_json::to_string(v).map_or(usize::MAX, |s| s.len())
        })
    };
    let system = body
        .pointer("/messages/0")
        .filter(|m| m["role"] == "system");
    let english = bytes(body.get("tools")).saturating_add(bytes(system));
    let all = bytes(Some(body));
    let prompt = english / 4 + all.saturating_sub(english) / 2;
    let answer = max_output.unwrap_or(DEFAULT_NUM_PREDICT) as usize;
    if prompt.saturating_add(answer) + 256 <= SMALL_NUM_CTX as usize {
        SMALL_NUM_CTX.min(max)
    } else {
        max
    }
}

/// Ollama can also pass requests on to models that run on ollama.com. They come through the same
/// address on this computer, but the conversation leaves it, so HAMZA's "local" never includes
/// them. Ollama marks them by the tag (`gemma4:cloud`, `gpt-oss:120b-cloud`).
fn is_cloud_name(model: &str) -> bool {
    model.rsplit_once(':').is_some_and(|(_, tag)| {
        let tag = tag.trim().to_ascii_lowercase();
        tag == "cloud" || tag.ends_with("-cloud")
    })
}

/// A row of `/api/tags` that runs elsewhere: by its name, or (a renamed copy) by its remote.
fn runs_remotely(row: &Value) -> bool {
    let filled = |k: &str| {
        row.get(k)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty())
    };
    let cloud = |k: &str| {
        row.get(k)
            .and_then(Value::as_str)
            .is_some_and(is_cloud_name)
    };
    filled("remote_host") || filled("remote_model") || cloud("name") || cloud("model")
}

/// A model currently loaded in memory (`/api/ps`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadedModel {
    pub name: String,
    /// Total bytes in memory.
    pub size_bytes: Option<u64>,
    /// Bytes in GPU (unified) memory.
    pub size_vram_bytes: Option<u64>,
    /// Context window it was loaded with.
    pub context_length: Option<u64>,
    /// When Ollama will unload it (RFC 3339), if reported.
    pub expires_at: Option<String>,
}

/// Ollama native API adapter.
#[derive(Debug, Clone)]
pub struct OllamaProvider {
    entry: ProviderEntry,
    client: reqwest::Client,
    keep_alive: String,
    num_ctx: u32,
}

impl OllamaProvider {
    pub fn new(entry: ProviderEntry, client: reqwest::Client) -> Self {
        Self {
            entry,
            client,
            keep_alive: DEFAULT_KEEP_ALIVE.to_string(),
            num_ctx: DEFAULT_NUM_CTX,
        }
    }

    /// Set the context window in tokens (`options.num_ctx`).
    pub fn with_num_ctx(mut self, num_ctx: u32) -> Self {
        self.num_ctx = num_ctx.max(2048);
        self
    }

    /// Set `keep_alive` (Ollama duration string such as `"30s"`, `"5m"`, or `"0"`).
    pub fn with_keep_alive(mut self, keep_alive: impl Into<String>) -> Self {
        self.keep_alive = keep_alive.into();
        self
    }

    fn not_running(&self) -> ProviderError {
        ProviderError::new(
            ProviderErrorKind::Network,
            &self.entry.id,
            format!(
                "Ollama is not reachable at {}; is it running?",
                host_of(&self.entry.base_url)
            ),
        )
    }

    async fn send(&self, rb: reqwest::RequestBuilder) -> Result<reqwest::Response, ProviderError> {
        match send(rb, &self.entry.id, &self.entry.base_url, None).await {
            Err(e) if e.kind == ProviderErrorKind::Network && e.http_status.is_none() => {
                Err(self.not_running())
            }
            other => other,
        }
    }

    /// Unload a model from memory now (`keep_alive: 0`).
    pub async fn unload(&self, model: &str) -> Result<(), ProviderError> {
        let rb = self
            .client
            .post(join_url(&self.entry.base_url, "/api/chat"))
            .json(&json!({"model": model, "messages": [], "keep_alive": 0, "stream": false}));
        self.send(rb).await?;
        Ok(())
    }

    /// Models currently loaded in memory (`GET /api/ps`).
    pub async fn loaded_models(&self) -> Result<Vec<LoadedModel>, ProviderError> {
        let rb = self
            .client
            .get(join_url(&self.entry.base_url, "/api/ps"))
            .timeout(std::time::Duration::from_secs(2));
        let v: Value = self
            .send(rb)
            .await?
            .json()
            .await
            .map_err(|_| bad_response(&self.entry.id, "/api/ps is not valid JSON"))?;
        Ok(v.get("models")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        Some(LoadedModel {
                            name: m
                                .get("name")
                                .or_else(|| m.get("model"))
                                .and_then(Value::as_str)?
                                .to_string(),
                            size_bytes: m.get("size").and_then(Value::as_u64),
                            context_length: m.get("context_length").and_then(Value::as_u64),
                            size_vram_bytes: m.get("size_vram").and_then(Value::as_u64),
                            expires_at: m
                                .get("expires_at")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Build the `/api/chat` body (exposed for tests).
    pub fn build_body(&self, req: &ChatRequest) -> Value {
        build_body(req, &self.keep_alive, self.num_ctx)
    }
}

fn build_body(req: &ChatRequest, keep_alive: &str, num_ctx: u32) -> Value {
    let mut messages: Vec<Value> = Vec::new();
    if let Some(system) = req.system.as_deref().filter(|s| !s.is_empty()) {
        messages.push(json!({"role": "system", "content": system}));
    }
    // call id -> tool name, for tool-result messages (Ollama keys results by tool name).
    let mut names: Vec<(String, String)> = Vec::new();
    for m in &req.messages {
        match m.role {
            Role::User => messages.push(json!({"role": "user", "content": m.text()})),
            Role::Assistant => {
                let calls: Vec<Value> = m
                    .content
                    .iter()
                    .filter_map(|p| match p {
                        ContentPart::ToolCall(c) => {
                            names.push((c.id.clone(), c.name.clone()));
                            Some(json!({"function": {"name": c.name, "arguments": c.arguments}}))
                        }
                        _ => None,
                    })
                    .collect();
                let mut msg = json!({"role": "assistant", "content": m.text()});
                if !calls.is_empty() {
                    msg["tool_calls"] = Value::Array(calls);
                }
                messages.push(msg);
            }
            Role::Tool => {
                for p in &m.content {
                    if let ContentPart::ToolResult {
                        call_id, content, ..
                    } = p
                    {
                        let mut msg = json!({"role": "tool", "content": content});
                        if let Some((_, name)) = names.iter().find(|(id, _)| id == call_id) {
                            msg["tool_name"] = json!(name);
                        }
                        messages.push(msg);
                    }
                }
            }
        }
    }
    let mut body = json!({
        "model": req.model,
        "messages": messages,
        "stream": true,
        "keep_alive": keep_alive,
    });
    if req.reasoning == ReasoningMode::Off {
        body["think"] = json!(false);
    }
    if !req.tools.is_empty() && req.tool_choice != crate::types::ToolChoice::None {
        body["tools"] = Value::Array(
            req.tools
                .iter()
                .map(|t| {
                    json!({"type": "function", "function": {
                        "name": t.name, "description": t.description, "parameters": t.input_schema
                    }})
                })
                .collect(),
        );
    }
    if let Some(schema) = &req.response_schema {
        body["format"] = schema.clone();
    }
    let mut options = serde_json::Map::new();
    options.insert(
        "num_ctx".into(),
        json!(context_for(&body, req.max_output_tokens, num_ctx)),
    );
    let limit = req.max_output_tokens.unwrap_or(DEFAULT_NUM_PREDICT);
    options.insert("num_predict".into(), json!(limit));
    options.insert("repeat_penalty".into(), json!(REPEAT_PENALTY));
    if let Some(t) = req.temperature {
        options.insert("temperature".into(), json!(t));
    }
    body["options"] = Value::Object(options);
    body
}

#[async_trait]
impl Provider for OllamaProvider {
    fn id(&self) -> &str {
        &self.entry.id
    }

    async fn chat(&self, req: ChatRequest) -> Result<ChatStream, ProviderError> {
        if is_cloud_name(&req.model) {
            return Err(ProviderError::new(
                ProviderErrorKind::ModelNotFound,
                &self.entry.id,
                "this Ollama model runs in the cloud, not on this computer",
            ));
        }
        let mut body = build_body(&req, &self.keep_alive, self.num_ctx);
        // Another context size makes Ollama load the model again and read the whole prompt from
        // the start (about 20 s): a model that is already loaded with the large one keeps it.
        if body["options"]["num_ctx"] != self.num_ctx
            && let Ok(loaded) = self.loaded_models().await
            && loaded
                .iter()
                .any(|m| m.name == req.model && m.context_length == Some(u64::from(self.num_ctx)))
        {
            body["options"]["num_ctx"] = json!(self.num_ctx);
        }
        let rb = self
            .client
            .post(join_url(&self.entry.base_url, "/api/chat"))
            .json(&body);
        let resp = self.send(rb).await?;
        Ok(drive(
            resp,
            OllamaDecoder::new(&self.entry.id),
            &self.entry.id,
            &self.entry.base_url,
        ))
    }

    async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let path = self
            .entry
            .models_endpoint
            .clone()
            .unwrap_or_else(|| "/api/tags".to_string());
        let rb = self.client.get(join_url(&self.entry.base_url, &path));
        let v: Value = self
            .send(rb)
            .await?
            .json()
            .await
            .map_err(|_| bad_response(&self.entry.id, "model list is not valid JSON"))?;
        Ok(v.get("models")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter(|m| !runs_remotely(m))
                    .filter_map(|m| {
                        m.get("name")
                            .or_else(|| m.get("model"))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
}

/// NDJSON decoder for `/api/chat` streams.
pub(crate) struct OllamaDecoder {
    provider: String,
    lines: LineBuffer,
    calls: u32,
    done: bool,
}

impl OllamaDecoder {
    pub(crate) fn new(provider: &str) -> Self {
        Self {
            provider: provider.to_string(),
            lines: LineBuffer::default(),
            calls: 0,
            done: false,
        }
    }

    fn handle(&mut self, line: &str, out: &mut VecDeque<Result<ChatEvent, ProviderError>>) {
        if line.trim().is_empty() {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            out.push_back(Err(bad_response(&self.provider, "unparseable stream line")));
            return;
        };
        if let Some(err) = v.get("error").and_then(Value::as_str) {
            let lower = err.to_ascii_lowercase();
            let kind = if lower.contains("not found") {
                ProviderErrorKind::ModelNotFound
            } else {
                ProviderErrorKind::Unavailable
            };
            out.push_back(Err(ProviderError::new(
                kind,
                &self.provider,
                super::truncate(err),
            )));
            return;
        }
        let msg = v.get("message");
        if let Some(t) = msg
            .and_then(|m| m.get("thinking"))
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
        {
            out.push_back(Ok(ChatEvent::ReasoningDelta(t.to_string())));
        }
        if let Some(t) = msg
            .and_then(|m| m.get("content"))
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
        {
            out.push_back(Ok(ChatEvent::TextDelta(t.to_string())));
        }
        if let Some(calls) = msg
            .and_then(|m| m.get("tool_calls"))
            .and_then(Value::as_array)
        {
            for c in calls {
                let f = c.get("function").cloned().unwrap_or(Value::Null);
                let Some(name) = f.get("name").and_then(Value::as_str) else {
                    out.push_back(Err(bad_response(
                        &self.provider,
                        "tool call without a name",
                    )));
                    return;
                };
                let arguments = match f.get("arguments") {
                    Some(Value::String(s)) => match super::parse_tool_args(&self.provider, s) {
                        Ok(v) => v,
                        Err(e) => {
                            out.push_back(Err(e));
                            return;
                        }
                    },
                    Some(v @ Value::Object(_)) => v.clone(),
                    _ => Value::Object(serde_json::Map::new()),
                };
                self.calls += 1;
                let id = c
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("ollama_call_{}", self.calls));
                out.push_back(Ok(ChatEvent::ToolCall(ToolCall {
                    id,
                    name: name.to_string(),
                    arguments,
                })));
            }
        }
        if v.get("done").and_then(Value::as_bool) == Some(true) {
            out.push_back(Ok(ChatEvent::Usage(Usage {
                input_tokens: v.get("prompt_eval_count").and_then(Value::as_u64),
                output_tokens: v.get("eval_count").and_then(Value::as_u64),
                cached_input_tokens: None,
                cache_write_tokens: None,
            })));
            let stop = match v.get("done_reason").and_then(Value::as_str) {
                _ if self.calls > 0 => StopReason::ToolUse,
                Some("length") => StopReason::MaxTokens,
                Some("stop") | None => StopReason::EndTurn,
                Some(other) => StopReason::Other(other.to_string()),
            };
            out.push_back(Ok(ChatEvent::Done { stop_reason: stop }));
            self.done = true;
        }
    }
}

impl Decoder for OllamaDecoder {
    fn feed(&mut self, chunk: &[u8], out: &mut VecDeque<Result<ChatEvent, ProviderError>>) {
        self.lines.push(chunk);
        while !self.done {
            let Some(line) = self.lines.next_line() else {
                break;
            };
            self.handle(&line, out);
        }
    }

    fn finish(&mut self, out: &mut VecDeque<Result<ChatEvent, ProviderError>>) {
        if !self.done
            && let Some(rest) = self.lines.take_rest()
        {
            self.handle(&rest, out);
        }
        if !self.done {
            out.push_back(Err(cut_short(&self.provider)));
        }
    }

    fn is_done(&self) -> bool {
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Message, ToolSpec};

    #[test]
    fn long_requests_get_the_large_context_and_short_ones_the_small() {
        let short = ChatRequest::new("qwen3:8b", vec![Message::user("salom")]);
        assert_eq!(
            build_body(&short, "5m", DEFAULT_NUM_CTX)["options"]["num_ctx"],
            SMALL_NUM_CTX
        );
        // A web page in the history (15 000 characters of Uzbek text).
        let page = "Toshkent shahri tarixi. ".repeat(625);
        let long = ChatRequest::new("qwen3:8b", vec![Message::user(page)]);
        assert_eq!(
            build_body(&long, "5m", DEFAULT_NUM_CTX)["options"]["num_ctx"],
            DEFAULT_NUM_CTX
        );
        // An answer always has a limit, and repeating is discouraged.
        let options = build_body(&short, "5m", DEFAULT_NUM_CTX)["options"].clone();
        assert_eq!(options["num_predict"], DEFAULT_NUM_PREDICT);
        assert!(options["repeat_penalty"].as_f64().unwrap() > 1.0);
        // A lower maximum is never exceeded.
        assert_eq!(build_body(&short, "5m", 4_096)["options"]["num_ctx"], 4_096);
    }

    #[test]
    fn body_has_think_false_keep_alive_tools_and_format() {
        let mut req = ChatRequest::new(
            "qwen3:8b",
            vec![
                Message::user("salom"),
                Message {
                    role: Role::Assistant,
                    content: vec![ContentPart::ToolCall(ToolCall {
                        id: "c1".into(),
                        name: "time".into(),
                        arguments: json!({"tz": "Asia/Tashkent"}),
                    })],
                },
                Message {
                    role: Role::Tool,
                    content: vec![ContentPart::ToolResult {
                        call_id: "c1".into(),
                        content: "12:00".into(),
                        is_error: false,
                    }],
                },
            ],
        );
        req.system = Some("sys".into());
        req.max_output_tokens = Some(64);
        req.tools.push(ToolSpec {
            name: "time".into(),
            description: "d".into(),
            input_schema: json!({"type": "object"}),
        });
        req.response_schema = Some(json!({"type": "object"}));
        let b = build_body(&req, "5m", DEFAULT_NUM_CTX);
        assert_eq!(b["think"], false);
        assert_eq!(b["keep_alive"], "5m");
        assert_eq!(b["options"]["num_ctx"], SMALL_NUM_CTX);
        assert_eq!(b["messages"][0]["role"], "system");
        assert_eq!(
            b["messages"][2]["tool_calls"][0]["function"]["arguments"]["tz"],
            "Asia/Tashkent"
        );
        assert_eq!(b["messages"][3]["role"], "tool");
        assert_eq!(b["messages"][3]["tool_name"], "time");
        assert_eq!(b["tools"][0]["function"]["name"], "time");
        assert_eq!(b["format"]["type"], "object");
        assert_eq!(b["options"]["num_predict"], 64);

        req.reasoning = ReasoningMode::Default;
        assert!(
            build_body(&req, "5m", DEFAULT_NUM_CTX)
                .get("think")
                .is_none()
        );
    }

    #[test]
    fn provider_blocks_are_never_sent() {
        let req = ChatRequest::new(
            "qwen3:8b",
            vec![
                Message::user("hi"),
                Message {
                    role: Role::Assistant,
                    content: vec![
                        ContentPart::ProviderBlock {
                            provider: "anthropic".into(),
                            block: json!({"type": "thinking", "thinking": "secret plan", "signature": "sig"}),
                        },
                        ContentPart::Text {
                            text: "Javob".into(),
                        },
                        ContentPart::ProviderBlock {
                            provider: "other".into(),
                            block: json!({"type": "x"}),
                        },
                    ],
                },
            ],
        );
        let b = build_body(&req, "5m", DEFAULT_NUM_CTX);
        let s = b.to_string();
        assert!(
            !s.contains("secret plan") && !s.contains("signature"),
            "{s}"
        );
        assert_eq!(b["messages"][1]["content"], "Javob");
    }
}
