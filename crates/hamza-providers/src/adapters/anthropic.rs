//! Native Anthropic Messages API adapter (`POST /v1/messages`, SSE streaming).
//!
//! - `anthropic-version: 2026-10-21`. On this version `temperature`/`top_p`/`top_k` are
//!   rejected, so `ChatRequest::temperature` is not sent.
//! - `ReasoningMode` is not mapped: current models cannot disable thinking (effort is the
//!   control); omitting `thinking` runs the model default. Thinking deltas become
//!   `ReasoningDelta` (empty by default because thinking display defaults to "omitted").
//! - `response_schema` → `output_config.format` (`json_schema`).
//! - Usage: `input_tokens` (excludes cache), `cache_read_input_tokens`,
//!   `cache_creation_input_tokens`, `output_tokens`; merged from `message_start` and
//!   `message_delta`.

use std::collections::{BTreeMap, VecDeque};

use async_trait::async_trait;
use serde_json::{Value, json};

use super::{
    Decoder, SseParser, apply_auth, bad_response, cut_short, drive, join_url, parse_tool_args, send,
};
use crate::error::{ProviderError, ProviderErrorKind};
use crate::provider::Provider;
use crate::registry::ProviderEntry;
use crate::types::{
    ApiKey, ChatEvent, ChatRequest, ChatStream, ContentPart, Role, StopReason, ToolCall,
    ToolChoice, Usage,
};

/// `provider` tag of the opaque blocks this adapter emits and accepts.
pub const PROVIDER_BLOCK_TAG: &str = "anthropic";

/// API version header value.
pub const ANTHROPIC_VERSION: &str = "2026-10-21";
/// `max_tokens` when the request does not set one (the API requires it).
pub const DEFAULT_MAX_TOKENS: u32 = 16_000;

/// Anthropic Messages adapter. Holds the key; `Debug` is not derived.
pub struct AnthropicProvider {
    entry: ProviderEntry,
    key: Option<ApiKey>,
    client: reqwest::Client,
}

impl AnthropicProvider {
    pub fn new(entry: ProviderEntry, key: Option<ApiKey>, client: reqwest::Client) -> Self {
        Self { entry, key, client }
    }

    fn request(
        &self,
        method: reqwest::Method,
        path: &str,
    ) -> Result<reqwest::RequestBuilder, ProviderError> {
        let rb = self
            .client
            .request(method, join_url(&self.entry.base_url, path))
            .header("anthropic-version", ANTHROPIC_VERSION);
        apply_auth(rb, &self.entry.id, self.entry.auth, self.key.as_ref())
    }
}

/// Build the Messages API request body (exposed for tests).
pub fn build_body(req: &ChatRequest) -> Value {
    let mut messages: Vec<Value> = Vec::new();
    for m in &req.messages {
        let role = match m.role {
            Role::Assistant => "assistant",
            Role::User | Role::Tool => "user",
        };
        let content: Vec<Value> = m
            .content
            .iter()
            .filter_map(|p| match p {
                ContentPart::Text { text } => Some(json!({"type": "text", "text": text})),
                ContentPart::ToolCall(c) => Some(json!({
                    "type": "tool_use", "id": c.id, "name": c.name, "input": c.arguments
                })),
                ContentPart::ToolResult {
                    call_id,
                    content,
                    is_error,
                } => Some(json!({
                    "type": "tool_result", "tool_use_id": call_id,
                    "content": content, "is_error": is_error
                })),
                // Our own opaque blocks (thinking + signature) go back verbatim, in place;
                // other providers' blocks are never sent.
                ContentPart::ProviderBlock { provider, block }
                    if provider == PROVIDER_BLOCK_TAG && m.role == Role::Assistant =>
                {
                    Some(block.clone())
                }
                ContentPart::ProviderBlock { .. } => None,
            })
            .collect();
        if content.is_empty() {
            continue;
        }
        messages.push(json!({"role": role, "content": content}));
    }
    let mut body = json!({
        "model": req.model,
        "max_tokens": req.max_output_tokens.unwrap_or(DEFAULT_MAX_TOKENS),
        "messages": messages,
        "stream": true,
    });
    if let Some(system) = req.system.as_deref().filter(|s| !s.is_empty()) {
        body["system"] = json!(system);
    }
    if !req.tools.is_empty() {
        body["tools"] = Value::Array(
            req.tools
                .iter()
                .map(|t| {
                    json!({"name": t.name, "description": t.description, "input_schema": t.input_schema})
                })
                .collect(),
        );
        body["tool_choice"] = match &req.tool_choice {
            ToolChoice::Auto => json!({"type": "auto"}),
            ToolChoice::None => json!({"type": "none"}),
            ToolChoice::Required => json!({"type": "any"}),
            ToolChoice::Tool(name) => json!({"type": "tool", "name": name}),
        };
    }
    if let Some(schema) = &req.response_schema {
        body["output_config"] = json!({"format": {"type": "json_schema", "schema": schema}});
    }
    body
}

#[async_trait]
impl Provider for AnthropicProvider {
    fn id(&self) -> &str {
        &self.entry.id
    }

    async fn chat(&self, req: ChatRequest) -> Result<ChatStream, ProviderError> {
        let rb = self
            .request(reqwest::Method::POST, "/v1/messages")?
            .header(reqwest::header::ACCEPT, "text/event-stream")
            .json(&build_body(&req));
        let resp = send(rb, &self.entry.id, &self.entry.base_url, self.key.as_ref()).await?;
        Ok(drive(
            resp,
            AnthropicDecoder::new(&self.entry.id),
            &self.entry.id,
            &self.entry.base_url,
        ))
    }

    async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let Some(path) = self.entry.models_endpoint.clone() else {
            return Ok(Vec::new());
        };
        let mut ids = Vec::new();
        let mut after: Option<String> = None;
        for _page in 0..10 {
            // Ids are `[A-Za-z0-9_.-]`; anything else is not sent as a cursor.
            let cursor = after
                .as_deref()
                .filter(|a| {
                    a.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
                })
                .map(|a| format!("&after_id={a}"))
                .unwrap_or_default();
            let rb = self.request(reqwest::Method::GET, &format!("{path}?limit=1000{cursor}"))?;
            let resp = send(rb, &self.entry.id, &self.entry.base_url, self.key.as_ref()).await?;
            let v: Value = resp
                .json()
                .await
                .map_err(|_| bad_response(&self.entry.id, "model list is not valid JSON"))?;
            let data = v
                .get("data")
                .and_then(Value::as_array)
                .ok_or_else(|| bad_response(&self.entry.id, "model list has no data array"))?;
            ids.extend(
                data.iter()
                    .filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_string)),
            );
            let more = v.get("has_more").and_then(Value::as_bool).unwrap_or(false);
            after = v.get("last_id").and_then(Value::as_str).map(str::to_string);
            if !more || after.is_none() {
                break;
            }
        }
        Ok(ids)
    }
}

enum Block {
    Text,
    /// A thinking block being assembled (`thinking` + `signature` from deltas).
    Thinking(Value),
    /// A block that arrives complete in `content_block_start` (e.g. `redacted_thinking`).
    Opaque(Value),
    ToolUse {
        id: String,
        name: String,
        json: String,
    },
    Other,
}

/// SSE decoder for Messages API streams.
pub(crate) struct AnthropicDecoder {
    provider: String,
    sse: SseParser,
    blocks: BTreeMap<u64, Block>,
    usage: Usage,
    stop: Option<StopReason>,
    saw_tool_use: bool,
    done: bool,
}

impl AnthropicDecoder {
    pub(crate) fn new(provider: &str) -> Self {
        Self {
            provider: provider.to_string(),
            sse: SseParser::default(),
            blocks: BTreeMap::new(),
            usage: Usage::default(),
            stop: None,
            saw_tool_use: false,
            done: false,
        }
    }

    fn merge_usage(&mut self, u: &Value) {
        let get = |k: &str| u.get(k).and_then(Value::as_u64);
        if let Some(v) = get("input_tokens") {
            self.usage.input_tokens = Some(v);
        }
        if let Some(v) = get("output_tokens") {
            self.usage.output_tokens = Some(v);
        }
        if let Some(v) = get("cache_read_input_tokens") {
            self.usage.cached_input_tokens = Some(v);
        }
        if let Some(v) = get("cache_creation_input_tokens") {
            self.usage.cache_write_tokens = Some(v);
        }
    }

    fn handle(&mut self, data: &str, out: &mut VecDeque<Result<ChatEvent, ProviderError>>) {
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            out.push_back(Err(bad_response(
                &self.provider,
                "unparseable stream event",
            )));
            return;
        };
        let ty = v.get("type").and_then(Value::as_str).unwrap_or_default();
        let index = v.get("index").and_then(Value::as_u64).unwrap_or(0);
        match ty {
            "message_start" => {
                if let Some(u) = v.pointer("/message/usage") {
                    self.merge_usage(u);
                }
            }
            "content_block_start" => {
                let cb = v.get("content_block").cloned().unwrap_or(Value::Null);
                let block = match cb.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        if let Some(t) = cb
                            .get("text")
                            .and_then(Value::as_str)
                            .filter(|t| !t.is_empty())
                        {
                            out.push_back(Ok(ChatEvent::TextDelta(t.to_string())));
                        }
                        Block::Text
                    }
                    Some("thinking") => {
                        let mut b = cb.clone();
                        for k in ["thinking", "signature"] {
                            if !b.get(k).is_some_and(Value::is_string) {
                                b[k] = json!("");
                            }
                        }
                        Block::Thinking(b)
                    }
                    Some("redacted_thinking") => Block::Opaque(cb.clone()),
                    Some("tool_use") => Block::ToolUse {
                        id: cb
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        name: cb
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        json: String::new(),
                    },
                    _ => Block::Other,
                };
                self.blocks.insert(index, block);
            }
            "content_block_delta" => {
                let delta = v.get("delta").cloned().unwrap_or(Value::Null);
                match delta.get("type").and_then(Value::as_str) {
                    Some("text_delta") => {
                        if let Some(t) = delta
                            .get("text")
                            .and_then(Value::as_str)
                            .filter(|t| !t.is_empty())
                        {
                            out.push_back(Ok(ChatEvent::TextDelta(t.to_string())));
                        }
                    }
                    Some("thinking_delta") => {
                        if let Some(t) = delta
                            .get("thinking")
                            .and_then(Value::as_str)
                            .filter(|t| !t.is_empty())
                        {
                            if let Some(Block::Thinking(b)) = self.blocks.get_mut(&index) {
                                append_str(b, "thinking", t);
                            }
                            out.push_back(Ok(ChatEvent::ReasoningDelta(t.to_string())));
                        }
                    }
                    Some("signature_delta") => {
                        if let (Some(sig), Some(Block::Thinking(b))) = (
                            delta.get("signature").and_then(Value::as_str),
                            self.blocks.get_mut(&index),
                        ) {
                            append_str(b, "signature", sig);
                        }
                    }
                    Some("input_json_delta") => {
                        if let Some(Block::ToolUse { json, .. }) = self.blocks.get_mut(&index) {
                            json.push_str(
                                delta
                                    .get("partial_json")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default(),
                            );
                        }
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                let block = self.blocks.remove(&index);
                if let Some(Block::Thinking(b) | Block::Opaque(b)) = block {
                    out.push_back(Ok(ChatEvent::ProviderBlock {
                        provider: PROVIDER_BLOCK_TAG.to_string(),
                        block: b,
                    }));
                } else if let Some(Block::ToolUse { id, name, json }) = block {
                    match parse_tool_args(&self.provider, &json) {
                        Ok(arguments) => {
                            self.saw_tool_use = true;
                            out.push_back(Ok(ChatEvent::ToolCall(ToolCall {
                                id,
                                name,
                                arguments,
                            })));
                        }
                        Err(e) => out.push_back(Err(e)),
                    }
                }
            }
            "message_delta" => {
                if let Some(u) = v.get("usage") {
                    self.merge_usage(u);
                }
                if let Some(s) = v.pointer("/delta/stop_reason").and_then(Value::as_str) {
                    self.stop = Some(map_stop_reason(s));
                }
            }
            "message_stop" => {
                out.push_back(Ok(ChatEvent::Usage(self.usage)));
                let stop = self.stop.take().unwrap_or(if self.saw_tool_use {
                    StopReason::ToolUse
                } else {
                    StopReason::EndTurn
                });
                out.push_back(Ok(ChatEvent::Done { stop_reason: stop }));
                self.done = true;
            }
            "error" => {
                let ety = v
                    .pointer("/error/type")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let msg = v
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .unwrap_or("stream error");
                out.push_back(Err(map_stream_error(&self.provider, ety, msg)));
            }
            _ => {} // ping and future event types
        }
    }
}

fn append_str(b: &mut Value, key: &str, more: &str) {
    match b.get_mut(key) {
        Some(Value::String(cur)) => cur.push_str(more),
        _ => b[key] = Value::String(more.to_string()),
    }
}

/// Map an Anthropic `stop_reason`.
pub fn map_stop_reason(s: &str) -> StopReason {
    match s {
        "end_turn" | "stop_sequence" => StopReason::EndTurn,
        "tool_use" => StopReason::ToolUse,
        "max_tokens" => StopReason::MaxTokens,
        "refusal" => StopReason::Refusal,
        other => StopReason::Other(other.to_string()),
    }
}

fn map_stream_error(provider: &str, ety: &str, msg: &str) -> ProviderError {
    let kind = match ety {
        "overloaded_error" | "api_error" => ProviderErrorKind::Unavailable,
        "rate_limit_error" => ProviderErrorKind::RateLimited { retry_after: None },
        "authentication_error" | "permission_error" => ProviderErrorKind::Auth,
        "not_found_error" => ProviderErrorKind::ModelNotFound,
        "timeout_error" => ProviderErrorKind::Timeout,
        "invalid_request_error" | "request_too_large" => ProviderErrorKind::InvalidRequest,
        _ => ProviderErrorKind::Unavailable,
    };
    ProviderError::new(kind, provider, super::truncate(msg))
}

impl Decoder for AnthropicDecoder {
    fn feed(&mut self, chunk: &[u8], out: &mut VecDeque<Result<ChatEvent, ProviderError>>) {
        self.sse.push(chunk);
        while !self.done {
            let Some(ev) = self.sse.next_event() else {
                break;
            };
            self.handle(&ev.data, out);
        }
    }

    fn finish(&mut self, out: &mut VecDeque<Result<ChatEvent, ProviderError>>) {
        if !self.done
            && let Some(ev) = self.sse.finish()
        {
            self.handle(&ev.data, out);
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
    fn body_maps_roles_tools_and_schema() {
        let mut req = ChatRequest::new(
            "claude-haiku-5-5",
            vec![
                Message::user("salom"),
                Message {
                    role: Role::Assistant,
                    content: vec![ContentPart::ToolCall(ToolCall {
                        id: "toolu_1".into(),
                        name: "time".into(),
                        arguments: json!({}),
                    })],
                },
                Message {
                    role: Role::Tool,
                    content: vec![ContentPart::ToolResult {
                        call_id: "toolu_1".into(),
                        content: "12:00".into(),
                        is_error: false,
                    }],
                },
            ],
        );
        req.system = Some("Sen HAMZA".into());
        req.temperature = Some(0.2);
        req.tools.push(ToolSpec {
            name: "time".into(),
            description: "current time".into(),
            input_schema: json!({"type": "object"}),
        });
        req.response_schema = Some(json!({"type": "object"}));
        let b = build_body(&req);
        assert_eq!(b["max_tokens"], 16_000);
        assert_eq!(b["stream"], true);
        assert_eq!(b["system"], "Sen HAMZA");
        assert!(
            b.get("temperature").is_none(),
            "sampling params are rejected on 2026-10-21"
        );
        assert_eq!(b["messages"][1]["content"][0]["type"], "tool_use");
        assert_eq!(b["messages"][2]["role"], "user");
        assert_eq!(b["messages"][2]["content"][0]["tool_use_id"], "toolu_1");
        assert_eq!(b["tool_choice"]["type"], "auto");
        assert_eq!(b["output_config"]["format"]["type"], "json_schema");
    }

    #[test]
    fn stop_reasons() {
        assert_eq!(map_stop_reason("end_turn"), StopReason::EndTurn);
        assert_eq!(map_stop_reason("tool_use"), StopReason::ToolUse);
        assert_eq!(map_stop_reason("max_tokens"), StopReason::MaxTokens);
        assert_eq!(map_stop_reason("refusal"), StopReason::Refusal);
        assert_eq!(
            map_stop_reason("pause_turn"),
            StopReason::Other("pause_turn".into())
        );
    }

    #[test]
    fn provider_blocks_round_trip_in_place_and_foreign_blocks_are_dropped() {
        let req = ChatRequest::new(
            "claude-sonnet-5-5",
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
        let b = build_body(&req);
        let content = b["messages"][1]["content"].as_array().unwrap();
        assert_eq!(content.len(), 2);
        assert_eq!(
            content[0],
            json!({"type": "thinking", "thinking": "secret plan", "signature": "sig"})
        );
        assert_eq!(content[1]["type"], "text");
    }
}
