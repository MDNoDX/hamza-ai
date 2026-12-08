//! Generic OpenAI Chat Completions compatible adapter (`POST {base}/chat/completions`, SSE).
//!
//! One adapter for every OpenAI-compatible provider; differences come from the registry entry
//! (base URL, auth style, [`Quirks`](crate::registry::Quirks)).
//!
//! - `stream_options.include_usage` (unless the quirk disables it).
//! - Tool-call deltas are assembled by `index`; arguments are parsed when the choice finishes.
//! - Cached tokens are read from `usage.prompt_tokens_details.cached_tokens`, top-level
//!   `usage.cached_tokens` (Together) or `usage.prompt_cache_hit_tokens` (DeepSeek);
//!   cache writes from `prompt_tokens_details.cache_write_tokens` (OpenRouter).
//!   `Usage::input_tokens` = `prompt_tokens` minus cache reads/writes (see `usage.rs`).
//! - Reasoning text from `delta.reasoning_content` / `delta.reasoning` → `ReasoningDelta`.
//! - `response_schema` → `response_format: {type: json_schema}`; refused up front when the
//!   registry says the model has no structured output (never silently ignored).

use std::collections::{BTreeMap, VecDeque};

use async_trait::async_trait;
use serde_json::{Value, json};

use super::{
    Decoder, SseParser, apply_auth, bad_response, cut_short, drive, join_url, parse_tool_args, send,
};
use crate::error::{ProviderError, ProviderErrorKind};
use crate::provider::Provider;
use crate::registry::{MaxTokensField, ProviderEntry};
use crate::types::{
    ApiKey, ChatEvent, ChatRequest, ChatStream, ContentPart, Role, Speech, SpeechRequest,
    StopReason, ToolCall, ToolChoice, TranscribeRequest, Transcript, Usage,
};

/// OpenAI-compatible adapter. Holds the key; `Debug` is not derived.
pub struct OpenAiCompatProvider {
    entry: ProviderEntry,
    key: Option<ApiKey>,
    client: reqwest::Client,
}

impl OpenAiCompatProvider {
    pub fn new(entry: ProviderEntry, key: Option<ApiKey>, client: reqwest::Client) -> Self {
        Self { entry, key, client }
    }

    /// Build the request body (exposed for tests).
    pub fn build_body(&self, req: &ChatRequest) -> Result<Value, ProviderError> {
        build_body(&self.entry, req)
    }
}

fn build_body(entry: &ProviderEntry, req: &ChatRequest) -> Result<Value, ProviderError> {
    let mut messages: Vec<Value> = Vec::new();
    if let Some(system) = req.system.as_deref().filter(|s| !s.is_empty()) {
        messages.push(json!({"role": "system", "content": system}));
    }
    for m in &req.messages {
        match m.role {
            Role::User => messages.push(json!({"role": "user", "content": m.text()})),
            Role::Assistant => {
                let calls: Vec<Value> = m
                    .content
                    .iter()
                    .filter_map(|p| match p {
                        ContentPart::ToolCall(c) => Some(json!({
                            "id": c.id, "type": "function",
                            "function": {"name": c.name, "arguments": c.arguments.to_string()}
                        })),
                        _ => None,
                    })
                    .collect();
                let text = m.text();
                let mut msg = json!({"role": "assistant"});
                msg["content"] = if text.is_empty() && !calls.is_empty() {
                    Value::Null
                } else {
                    json!(text)
                };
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
                        messages.push(
                            json!({"role": "tool", "tool_call_id": call_id, "content": content}),
                        );
                    }
                }
            }
        }
    }
    let mut body = json!({"model": req.model, "messages": messages, "stream": true});
    if entry.quirks.stream_usage {
        body["stream_options"] = json!({"include_usage": true});
    }
    if let Some(n) = req.max_output_tokens {
        let field = match entry.quirks.max_tokens_field {
            MaxTokensField::MaxTokens => "max_tokens",
            MaxTokensField::MaxCompletionTokens => "max_completion_tokens",
        };
        body[field] = json!(n);
    }
    if let Some(t) = req.temperature {
        body["temperature"] = json!(t);
    }
    if !req.tools.is_empty() {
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
        body["tool_choice"] = match &req.tool_choice {
            ToolChoice::Auto => json!("auto"),
            ToolChoice::None => json!("none"),
            ToolChoice::Required => json!("required"),
            ToolChoice::Tool(name) => json!({"type": "function", "function": {"name": name}}),
        };
    }
    if let Some(schema) = &req.response_schema {
        if entry
            .model(&req.model)
            .is_some_and(|m| !m.structured_output)
        {
            return Err(ProviderError::new(
                ProviderErrorKind::InvalidRequest,
                &entry.id,
                format!(
                    "model {} does not support structured output; use a forced tool instead",
                    req.model
                ),
            ));
        }
        body["response_format"] = json!({
            "type": "json_schema",
            "json_schema": {"name": "response", "schema": schema, "strict": true}
        });
    }
    Ok(body)
}

#[async_trait]
impl Provider for OpenAiCompatProvider {
    fn id(&self) -> &str {
        &self.entry.id
    }

    async fn chat(&self, req: ChatRequest) -> Result<ChatStream, ProviderError> {
        let body = build_body(&self.entry, &req)?;
        let rb = self
            .client
            .post(join_url(&self.entry.base_url, "/chat/completions"))
            .header(reqwest::header::ACCEPT, "text/event-stream")
            .json(&body);
        let rb = apply_auth(rb, &self.entry.id, self.entry.auth, self.key.as_ref())?;
        let resp = send(rb, &self.entry.id, &self.entry.base_url, self.key.as_ref()).await?;
        Ok(drive(
            resp,
            OpenAiDecoder::new(&self.entry.id),
            &self.entry.id,
            &self.entry.base_url,
        ))
    }

    /// Chat Completions with an `input_audio` part (Gemini's OpenAI-compatible endpoint
    /// documents this shape), non-streaming.
    async fn transcribe(&self, req: TranscribeRequest) -> Result<Transcript, ProviderError> {
        let body = transcribe_body(&req);
        let rb = self
            .client
            .post(join_url(&self.entry.base_url, "/chat/completions"))
            .json(&body);
        let rb = apply_auth(rb, &self.entry.id, self.entry.auth, self.key.as_ref())?;
        let v: Value = send(rb, &self.entry.id, &self.entry.base_url, self.key.as_ref())
            .await?
            .json()
            .await
            .map_err(|_| bad_response(&self.entry.id, "transcription is not valid JSON"))?;
        let text = v
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| bad_response(&self.entry.id, "transcription has no message content"))?;
        Ok(Transcript {
            text: text.trim().to_string(),
            usage: v.get("usage").map(parse_usage).unwrap_or_default(),
        })
    }

    /// Gemini speech generation (native `generateContent`, documented for `gemini-3.8-flash-tts`);
    /// only for entries with the `gemini_native_speech` quirk.
    async fn synthesize(&self, req: SpeechRequest) -> Result<Speech, ProviderError> {
        let id = &self.entry.id;
        if !self.entry.quirks.gemini_native_speech {
            return Err(ProviderError::new(
                ProviderErrorKind::InvalidRequest,
                id.as_str(),
                "this provider cannot generate speech",
            ));
        }
        let root = self.entry.base_url.trim_end_matches('/');
        let root = root.strip_suffix("/openai").unwrap_or(root);
        let url = format!("{root}/models/{}:generateContent", req.model);
        let mut rb = self.client.post(url).json(&speech_body(&req));
        if let Some(key) = self.key.as_ref() {
            let mut v =
                reqwest::header::HeaderValue::from_str(key.expose().trim()).map_err(|_| {
                    ProviderError::new(
                        ProviderErrorKind::Auth,
                        id.as_str(),
                        "the API key contains characters that are not allowed in an HTTP header",
                    )
                })?;
            v.set_sensitive(true);
            rb = rb.header("x-goog-api-key", v);
        }
        let v: Value = send(rb, id, &self.entry.base_url, self.key.as_ref())
            .await?
            .json()
            .await
            .map_err(|_| bad_response(id, "speech response is not valid JSON"))?;
        let data = v
            .pointer("/candidates/0/content/parts")
            .and_then(Value::as_array)
            .and_then(|parts| {
                parts.iter().find_map(|p| {
                    p.get("inlineData")
                        .or_else(|| p.get("inline_data"))
                        .and_then(|d| d.get("data"))
                        .and_then(Value::as_str)
                })
            })
            .ok_or_else(|| bad_response(id, "speech response has no audio"))?;
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|_| bad_response(id, "speech audio is not valid base64"))?;
        let (samples, sample_rate) = decode_pcm16(&bytes, GEMINI_SPEECH_RATE)
            .ok_or_else(|| bad_response(id, "speech audio is not 16-bit PCM"))?;
        let usage = v.get("usageMetadata").map(gemini_usage).unwrap_or_default();
        Ok(Speech {
            samples,
            sample_rate,
            usage,
        })
    }

    async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let Some(path) = self.entry.models_endpoint.as_deref() else {
            return Ok(Vec::new());
        };
        let rb = self.client.get(join_url(&self.entry.base_url, path));
        let rb = apply_auth(rb, &self.entry.id, self.entry.auth, self.key.as_ref())?;
        let v: Value = send(rb, &self.entry.id, &self.entry.base_url, self.key.as_ref())
            .await?
            .json()
            .await
            .map_err(|_| bad_response(&self.entry.id, "model list is not valid JSON"))?;
        let data = v
            .get("data")
            .and_then(Value::as_array)
            .ok_or_else(|| bad_response(&self.entry.id, "model list has no data array"))?;
        let strip = self.entry.quirks.strip_models_prefix;
        Ok(data
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_str))
            .map(|id| {
                if strip {
                    id.strip_prefix("models/").unwrap_or(id).to_string()
                } else {
                    id.to_string()
                }
            })
            .collect())
    }
}

/// Raw `audio/l16` from Gemini speech generation is 24 kHz mono.
const GEMINI_SPEECH_RATE: u32 = 24_000;

fn speech_body(req: &SpeechRequest) -> Value {
    let mut body = json!({
        "contents": [{"role": "user", "parts": [{"text": req.text}]}],
        "generationConfig": {"responseModalities": ["AUDIO"]}
    });
    if let Some(voice) = &req.voice {
        body["generationConfig"]["speechConfig"] =
            json!({"voiceConfig": {"prebuiltVoiceConfig": {"voiceName": voice}}});
    }
    body
}

fn gemini_usage(u: &Value) -> Usage {
    let n = |k: &str| u.get(k).and_then(Value::as_u64);
    Usage {
        input_tokens: n("promptTokenCount"),
        output_tokens: n("candidatesTokenCount"),
        cached_input_tokens: None,
        cache_write_tokens: None,
    }
}

/// A RIFF/WAVE 16-bit PCM file (any channel count → mono) or headerless 16-bit LE mono PCM
/// at `raw_rate`.
/// Sample rates accepted from a provider's WAV header. Anything else is a broken or hostile
/// response: a tiny rate would make resampling to the device rate allocate without bound.
pub const SPEECH_RATES: std::ops::RangeInclusive<u32> = 8_000..=96_000;

pub fn decode_pcm16(bytes: &[u8], raw_rate: u32) -> Option<(Vec<f32>, u32)> {
    let to_f32 = |b: &[u8]| -> Vec<f32> {
        b.as_chunks::<2>()
            .0
            .iter()
            .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
            .collect()
    };
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Some((to_f32(bytes), raw_rate));
    }
    let mut pos = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
        let body = bytes.get(pos + 8..(pos + 8 + len).min(bytes.len()))?;
        if id == b"fmt " && body.len() >= 16 {
            let u16_at = |i: usize| u16::from_le_bytes([body[i], body[i + 1]]);
            let rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
            fmt = Some((u16_at(0), u16_at(2), rate, u16_at(14)));
        } else if id == b"data" {
            let (format, channels, rate, bits) = fmt?;
            // 1 = PCM, 0xFFFE = extensible (PCM subformat assumed at 16 bits).
            if !(format == 1 || format == 0xFFFE)
                || bits != 16
                || channels == 0
                || !SPEECH_RATES.contains(&rate)
            {
                return None;
            }
            let all = to_f32(body);
            let ch = usize::from(channels);
            let mono = all
                .chunks(ch)
                .map(|f| f.iter().sum::<f32>() / f.len() as f32)
                .collect();
            return Some((mono, rate));
        }
        pos += 8 + len + (len & 1);
    }
    None
}

fn transcribe_body(req: &TranscribeRequest) -> Value {
    use base64::Engine as _;
    let data = base64::engine::general_purpose::STANDARD.encode(&req.wav);
    json!({
        "model": req.model,
        "stream": false,
        "messages": [{
            "role": "user",
            "content": [
                {"type": "text", "text": req.instruction},
                {"type": "input_audio", "input_audio": {"data": data, "format": "wav"}}
            ]
        }]
    })
}

#[derive(Default)]
struct PartialCall {
    id: String,
    name: String,
    args: String,
}

/// SSE decoder for Chat Completions streams.
pub(crate) struct OpenAiDecoder {
    provider: String,
    sse: SseParser,
    calls: BTreeMap<u64, PartialCall>,
    usage: Option<Usage>,
    finish: Option<StopReason>,
    calls_flushed: bool,
    done: bool,
}

impl OpenAiDecoder {
    pub(crate) fn new(provider: &str) -> Self {
        Self {
            provider: provider.to_string(),
            sse: SseParser::default(),
            calls: BTreeMap::new(),
            usage: None,
            finish: None,
            calls_flushed: false,
            done: false,
        }
    }

    fn flush_calls(&mut self, out: &mut VecDeque<Result<ChatEvent, ProviderError>>) -> bool {
        if self.calls_flushed {
            return true;
        }
        self.calls_flushed = true;
        for (i, c) in std::mem::take(&mut self.calls) {
            if c.name.is_empty() {
                out.push_back(Err(bad_response(
                    &self.provider,
                    "tool call without a name",
                )));
                return false;
            }
            match parse_tool_args(&self.provider, &c.args) {
                Ok(arguments) => out.push_back(Ok(ChatEvent::ToolCall(ToolCall {
                    id: if c.id.is_empty() {
                        format!("call_{i}")
                    } else {
                        c.id
                    },
                    name: c.name,
                    arguments,
                }))),
                Err(e) => {
                    out.push_back(Err(e));
                    return false;
                }
            }
        }
        true
    }

    fn complete(&mut self, out: &mut VecDeque<Result<ChatEvent, ProviderError>>) {
        if !self.flush_calls(out) {
            self.done = true;
            return;
        }
        if let Some(u) = self.usage {
            out.push_back(Ok(ChatEvent::Usage(u)));
        }
        let stop = self.finish.take().unwrap_or(StopReason::EndTurn);
        out.push_back(Ok(ChatEvent::Done { stop_reason: stop }));
        self.done = true;
    }

    fn handle(&mut self, data: &str, out: &mut VecDeque<Result<ChatEvent, ProviderError>>) {
        if data.trim() == "[DONE]" {
            if self.finish.is_none() && self.calls.is_empty() && self.usage.is_none() {
                out.push_back(Err(cut_short(&self.provider)));
                self.done = true;
                return;
            }
            self.complete(out);
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            out.push_back(Err(bad_response(
                &self.provider,
                "unparseable stream event",
            )));
            return;
        };
        if let Some(err) = v.get("error") {
            out.push_back(Err(map_stream_error(&self.provider, err)));
            return;
        }
        if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
            self.usage = Some(parse_usage(u));
        }
        let Some(choices) = v.get("choices").and_then(Value::as_array) else {
            return;
        };
        // HAMZA requests one choice (n = 1); only index 0 is used.
        let Some(choice) = choices
            .iter()
            .find(|c| c.get("index").and_then(Value::as_u64).unwrap_or(0) == 0)
        else {
            return;
        };
        if let Some(delta) = choice.get("delta") {
            for key in ["reasoning_content", "reasoning"] {
                if let Some(t) = delta
                    .get(key)
                    .and_then(Value::as_str)
                    .filter(|t| !t.is_empty())
                {
                    out.push_back(Ok(ChatEvent::ReasoningDelta(t.to_string())));
                }
            }
            if let Some(t) = delta
                .get("content")
                .and_then(Value::as_str)
                .filter(|t| !t.is_empty())
            {
                out.push_back(Ok(ChatEvent::TextDelta(t.to_string())));
            }
            if let Some(tcs) = delta.get("tool_calls").and_then(Value::as_array) {
                for (pos, tc) in tcs.iter().enumerate() {
                    let idx = tc
                        .get("index")
                        .and_then(Value::as_u64)
                        .unwrap_or(pos as u64);
                    let entry = self.calls.entry(idx).or_default();
                    if let Some(id) = tc
                        .get("id")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                    {
                        entry.id = id.to_string();
                    }
                    if let Some(f) = tc.get("function") {
                        if let Some(n) = f
                            .get("name")
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                        {
                            entry.name = n.to_string();
                        }
                        if let Some(a) = f.get("arguments").and_then(Value::as_str) {
                            entry.args.push_str(a);
                        }
                    }
                }
            }
        }
        if let Some(fr) = choice.get("finish_reason").and_then(Value::as_str) {
            self.finish = Some(map_finish_reason(fr));
            // Emit tool calls as soon as the choice is finished; usage/Done follow at [DONE].
            if !self.flush_calls(out) {
                self.done = true;
            }
        }
    }
}

/// Map an OpenAI `finish_reason`.
pub fn map_finish_reason(s: &str) -> StopReason {
    match s {
        "stop" => StopReason::EndTurn,
        "tool_calls" | "function_call" => StopReason::ToolUse,
        "length" => StopReason::MaxTokens,
        "content_filter" => StopReason::Refusal,
        other => StopReason::Other(other.to_string()),
    }
}

/// Parse an OpenAI-style `usage` object into normalized [`Usage`].
pub fn parse_usage(u: &Value) -> Usage {
    let get = |p: &str| u.pointer(p).and_then(Value::as_u64);
    let prompt = get("/prompt_tokens");
    let cached = get("/prompt_tokens_details/cached_tokens")
        .or_else(|| get("/cached_tokens"))
        .or_else(|| get("/prompt_cache_hit_tokens"));
    let cache_write = get("/prompt_tokens_details/cache_write_tokens");
    Usage {
        input_tokens: prompt.map(|p| {
            p.saturating_sub(cached.unwrap_or(0))
                .saturating_sub(cache_write.unwrap_or(0))
        }),
        output_tokens: get("/completion_tokens"),
        cached_input_tokens: cached,
        cache_write_tokens: cache_write,
    }
}

fn map_stream_error(provider: &str, err: &Value) -> ProviderError {
    let msg = err
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| err.as_str())
        .unwrap_or("stream error");
    let code = err.get("code");
    let ty = err.get("type").and_then(Value::as_str).unwrap_or_default();
    let is_rate = code.and_then(Value::as_u64) == Some(429)
        || code
            .and_then(Value::as_str)
            .is_some_and(|c| c.contains("rate_limit"))
        || ty.contains("rate_limit");
    let kind = if is_rate {
        ProviderErrorKind::RateLimited { retry_after: None }
    } else {
        ProviderErrorKind::Unavailable
    };
    ProviderError::new(kind, provider, super::truncate(msg))
}

impl Decoder for OpenAiDecoder {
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
        if self.done {
            return;
        }
        // Some servers omit `[DONE]`; a finished choice is still a complete answer.
        if self.finish.is_some() {
            self.complete(out);
        } else {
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
    use crate::registry::ProviderRegistry;
    use crate::types::{Message, ToolSpec};

    #[test]
    fn usage_cache_locations() {
        let u = parse_usage(&json!({
            "prompt_tokens": 1000, "completion_tokens": 50,
            "prompt_tokens_details": {"cached_tokens": 800}
        }));
        assert_eq!(u.input_tokens, Some(200));
        assert_eq!(u.cached_input_tokens, Some(800));
        assert_eq!(u.output_tokens, Some(50));

        let together =
            parse_usage(&json!({"prompt_tokens": 10, "completion_tokens": 1, "cached_tokens": 4}));
        assert_eq!(together.cached_input_tokens, Some(4));
        assert_eq!(together.input_tokens, Some(6));

        let deepseek = parse_usage(&json!({
            "prompt_tokens": 10, "completion_tokens": 1,
            "prompt_cache_hit_tokens": 7, "prompt_cache_miss_tokens": 3
        }));
        assert_eq!(deepseek.cached_input_tokens, Some(7));
        assert_eq!(deepseek.input_tokens, Some(3));

        let openrouter = parse_usage(&json!({
            "prompt_tokens": 100, "completion_tokens": 1,
            "prompt_tokens_details": {"cached_tokens": 10, "cache_write_tokens": 20}
        }));
        assert_eq!(openrouter.input_tokens, Some(70));
        assert_eq!(openrouter.cache_write_tokens, Some(20));

        let plain = parse_usage(&json!({"prompt_tokens": 5, "completion_tokens": 2}));
        assert_eq!(plain.cached_input_tokens, None);
        assert_eq!(plain.input_tokens, Some(5));
    }

    #[test]
    fn body_quirks_and_structured_output_guard() {
        let reg = ProviderRegistry::builtin().unwrap();
        let openai = reg.provider("openai").unwrap();
        let mut req = ChatRequest::new("gpt-6-luna", vec![Message::user("hi")]);
        req.max_output_tokens = Some(100);
        req.tools.push(ToolSpec {
            name: "t".into(),
            description: "d".into(),
            input_schema: json!({"type": "object"}),
        });
        req.tool_choice = ToolChoice::Required;
        let b = build_body(openai, &req).unwrap();
        assert_eq!(b["max_completion_tokens"], 100);
        assert!(b.get("max_tokens").is_none());
        assert_eq!(b["stream_options"]["include_usage"], true);
        assert_eq!(b["tool_choice"], "required");

        req.response_schema = Some(json!({"type": "object"}));
        let err = build_body(openai, &req).unwrap_err();
        assert_eq!(err.kind, ProviderErrorKind::InvalidRequest);

        // unknown model: sent as-is
        req.model = "some-new-model".into();
        let b = build_body(openai, &req).unwrap();
        assert_eq!(b["response_format"]["type"], "json_schema");
    }

    #[test]
    fn finish_reasons() {
        assert_eq!(map_finish_reason("stop"), StopReason::EndTurn);
        assert_eq!(map_finish_reason("tool_calls"), StopReason::ToolUse);
        assert_eq!(map_finish_reason("length"), StopReason::MaxTokens);
        assert_eq!(map_finish_reason("content_filter"), StopReason::Refusal);
    }

    #[test]
    fn provider_blocks_are_never_sent() {
        let reg = ProviderRegistry::builtin().unwrap();
        let req = ChatRequest::new(
            "gpt-6-luna",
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
        let b = build_body(reg.provider("openai").unwrap(), &req).unwrap();
        let s = b.to_string();
        assert!(
            !s.contains("secret plan") && !s.contains("signature"),
            "{s}"
        );
        assert_eq!(b["messages"][1]["content"], "Javob");
    }
}
