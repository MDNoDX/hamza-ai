//! Protocol adapters (Anthropic Messages, Ollama native, OpenAI-compatible) and the factory.
//!
//! Shared rules: one shared `reqwest::Client` with connect/read timeouts and no redirects;
//! streams are driven by the caller's polling (no spawned tasks), so dropping a
//! [`ChatStream`] drops the HTTP response and cancels the request; error messages never contain
//! headers or keys and bodies are truncated to ~300 chars.

pub mod anthropic;
pub mod local_voice;
pub mod ollama;
pub mod openai_compat;

use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures_util::{Stream, StreamExt};
use reqwest::header::HeaderMap;

use crate::error::{ProviderError, ProviderErrorKind};
use crate::provider::Provider;
use crate::registry::{AuthStyle, ProviderEntry, ProviderKind};
use crate::types::{ApiKey, ChatEvent, ChatStream};

pub use anthropic::AnthropicProvider;
pub use ollama::{LoadedModel, OllamaProvider};
pub use openai_compat::OpenAiCompatProvider;

/// Connect timeout for all providers.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Per-read timeout (resets after each chunk). Generous so a local model can load.
pub const READ_TIMEOUT: Duration = Duration::from_secs(180);
/// Maximum characters of a provider error body kept in a message.
pub const MAX_ERROR_BODY_CHARS: usize = 300;

static SHARED_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

/// Build a new HTTP client with HAMZA's defaults (timeouts, no redirects).
pub fn new_http_client() -> Result<reqwest::Client, ProviderError> {
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("hamza/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| {
            ProviderError::new(
                ProviderErrorKind::Network,
                "http",
                format!(
                    "could not build HTTP client: {}",
                    truncate(&e.without_url().to_string())
                ),
            )
        })
}

/// The process-wide shared client (built on first use).
pub fn shared_http_client() -> Result<reqwest::Client, ProviderError> {
    if let Some(c) = SHARED_CLIENT.get() {
        return Ok(c.clone());
    }
    let c = new_http_client()?;
    // Another thread may have won the race; either client is fine.
    let _ = SHARED_CLIENT.set(c.clone());
    Ok(c)
}

/// Build an adapter for a registry entry. Fails with `Auth` when the entry requires a key and
/// none was given. Uses the shared HTTP client.
pub fn build_provider(
    entry: &ProviderEntry,
    key: Option<ApiKey>,
) -> Result<Arc<dyn Provider>, ProviderError> {
    build_provider_with_client(entry, key, shared_http_client()?)
}

/// [`build_provider`] with an explicit HTTP client.
pub fn build_provider_with_client(
    entry: &ProviderEntry,
    key: Option<ApiKey>,
    client: reqwest::Client,
) -> Result<Arc<dyn Provider>, ProviderError> {
    let key = check_key(entry, key)?;
    Ok(match entry.kind {
        ProviderKind::Anthropic => Arc::new(AnthropicProvider::new(entry.clone(), key, client)),
        ProviderKind::Ollama => Arc::new(OllamaProvider::new(entry.clone(), client)),
        ProviderKind::LocalVoice => {
            Arc::new(local_voice::LocalVoiceProvider::new(entry.clone(), client))
        }
        ProviderKind::OpenaiCompatible => {
            Arc::new(OpenAiCompatProvider::new(entry.clone(), key, client))
        }
    })
}

fn check_key(entry: &ProviderEntry, key: Option<ApiKey>) -> Result<Option<ApiKey>, ProviderError> {
    let key = key.filter(|k| !k.expose().trim().is_empty());
    if entry.requires_key && key.is_none() {
        return Err(ProviderError::new(
            ProviderErrorKind::Auth,
            &entry.id,
            format!("an API key is required for {}", entry.display_name),
        ));
    }
    Ok(key)
}

/// Join `base_url` and an endpoint path.
pub(crate) fn join_url(base: &str, path: &str) -> String {
    format!("{}{}", base.trim_end_matches('/'), path)
}

/// Apply the provider's auth style. A key with characters invalid in a header is an Auth error.
pub(crate) fn apply_auth(
    rb: reqwest::RequestBuilder,
    provider: &str,
    auth: AuthStyle,
    key: Option<&ApiKey>,
) -> Result<reqwest::RequestBuilder, ProviderError> {
    let Some(key) = key else {
        return Ok(rb);
    };
    let bad = || {
        ProviderError::new(
            ProviderErrorKind::Auth,
            provider,
            "the API key contains characters that are not allowed in an HTTP header",
        )
    };
    let raw = key.expose().trim();
    Ok(match auth {
        AuthStyle::None => rb,
        AuthStyle::XApiKey => {
            let mut v = reqwest::header::HeaderValue::from_str(raw).map_err(|_| bad())?;
            v.set_sensitive(true);
            rb.header("x-api-key", v)
        }
        AuthStyle::Bearer => {
            let mut v = reqwest::header::HeaderValue::from_str(&format!("Bearer {raw}"))
                .map_err(|_| bad())?;
            v.set_sensitive(true);
            rb.header(reqwest::header::AUTHORIZATION, v)
        }
    })
}

/// Truncate to [`MAX_ERROR_BODY_CHARS`] on a char boundary.
pub(crate) fn truncate(s: &str) -> String {
    let s = s.trim();
    match s.char_indices().nth(MAX_ERROR_BODY_CHARS) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// Remove the key from a message if a provider echoed it back.
pub(crate) fn scrub(msg: String, key: Option<&ApiKey>) -> String {
    match key {
        Some(k) if k.expose().trim().len() >= 8 => msg.replace(k.expose().trim(), "[REDACTED]"),
        _ => msg,
    }
}

/// Extract a human message from a JSON error body (`{"error":{"message"}}`,
/// `{"error":"..."}`, `{"message":"..."}`), else the raw body.
pub(crate) fn error_body_message(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        let msg = v
            .pointer("/error/message")
            .and_then(|m| m.as_str())
            .or_else(|| v.get("error").and_then(|m| m.as_str()))
            .or_else(|| v.get("message").and_then(|m| m.as_str()));
        if let Some(m) = msg {
            return m.to_string();
        }
    }
    body.to_string()
}

/// `retry-after-ms` or `retry-after` (seconds). HTTP-date values are ignored.
pub(crate) fn parse_retry_after(headers: &HeaderMap) -> Option<Duration> {
    if let Some(ms) = headers
        .get("retry-after-ms")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
    {
        return Some(Duration::from_millis(ms as u64));
    }
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0 && *v < 86_400.0)
        .map(Duration::from_secs_f64)
}

/// Map an HTTP error status to a typed error.
pub(crate) fn map_status(
    provider: &str,
    status: u16,
    retry_after: Option<Duration>,
    body: &str,
    key: Option<&ApiKey>,
) -> ProviderError {
    let kind = match status {
        401 | 403 => ProviderErrorKind::Auth,
        402 => ProviderErrorKind::Billing,
        404 => ProviderErrorKind::ModelNotFound,
        408 => ProviderErrorKind::Timeout,
        429 => ProviderErrorKind::RateLimited { retry_after },
        500..=599 => ProviderErrorKind::Unavailable,
        _ => ProviderErrorKind::InvalidRequest,
    };
    let detail = truncate(&scrub(error_body_message(body), key));
    let message = if detail.is_empty() {
        format!("HTTP {status}")
    } else {
        format!("HTTP {status}: {detail}")
    };
    ProviderError::new(kind, provider, message).with_status(status)
}

/// Map a transport error. Never includes the URL or headers.
pub(crate) fn map_transport(provider: &str, e: &reqwest::Error, base_url: &str) -> ProviderError {
    if e.is_timeout() {
        ProviderError::new(ProviderErrorKind::Timeout, provider, "request timed out")
    } else if e.is_connect() {
        ProviderError::new(
            ProviderErrorKind::Network,
            provider,
            format!("could not connect to {}", host_of(base_url)),
        )
    } else if e.is_body() || e.is_decode() {
        ProviderError::new(
            ProviderErrorKind::Network,
            provider,
            "connection interrupted while reading the response",
        )
    } else {
        ProviderError::new(
            ProviderErrorKind::Network,
            provider,
            format!("network error: {}", truncate(&strip_url(e))),
        )
    }
}

fn strip_url(e: &reqwest::Error) -> String {
    // `without_url` needs ownership; rebuild the text from the error chain instead.
    use std::error::Error as _;
    let mut out = String::new();
    let mut cur: Option<&dyn std::error::Error> = e.source();
    while let Some(err) = cur {
        if !out.is_empty() {
            out.push_str(": ");
        }
        out.push_str(&err.to_string());
        cur = err.source();
    }
    if out.is_empty() {
        "request failed".to_string()
    } else {
        out
    }
}

pub(crate) fn host_of(base_url: &str) -> String {
    reqwest::Url::parse(base_url)
        .ok()
        .and_then(|u| {
            u.host_str().map(|h| {
                format!(
                    "{h}{}",
                    u.port().map(|p| format!(":{p}")).unwrap_or_default()
                )
            })
        })
        .unwrap_or_else(|| "the provider".to_string())
}

/// Send a request; non-2xx statuses become typed errors.
pub(crate) async fn send(
    rb: reqwest::RequestBuilder,
    provider: &str,
    base_url: &str,
    key: Option<&ApiKey>,
) -> Result<reqwest::Response, ProviderError> {
    let resp = rb
        .send()
        .await
        .map_err(|e| map_transport(provider, &e, base_url))?;
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let retry_after = parse_retry_after(resp.headers());
    let body = resp.text().await.unwrap_or_default();
    Err(map_status(
        provider,
        status.as_u16(),
        retry_after,
        &body,
        key,
    ))
}

// ---------------------------------------------------------------------------------------------
// Incremental decoding

/// Splits a byte stream into lines (`\n`, optional `\r`), decoding each full line as UTF-8.
#[derive(Debug, Default)]
pub(crate) struct LineBuffer {
    buf: Vec<u8>,
}

impl LineBuffer {
    pub(crate) fn push(&mut self, chunk: &[u8]) {
        self.buf.extend_from_slice(chunk);
    }

    pub(crate) fn next_line(&mut self) -> Option<String> {
        let pos = self.buf.iter().position(|b| *b == b'\n')?;
        let mut line: Vec<u8> = self.buf.drain(..=pos).collect();
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        Some(String::from_utf8_lossy(&line).into_owned())
    }

    /// Remaining bytes without a trailing newline.
    pub(crate) fn take_rest(&mut self) -> Option<String> {
        if self.buf.is_empty() {
            return None;
        }
        let rest = std::mem::take(&mut self.buf);
        let s = String::from_utf8_lossy(&rest)
            .trim_end_matches('\r')
            .to_string();
        Some(s)
    }
}

/// One server-sent event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

/// Minimal SSE parser (event/data fields, comments ignored).
#[derive(Debug, Default)]
pub(crate) struct SseParser {
    lines: LineBuffer,
    event: Option<String>,
    data: Vec<String>,
}

impl SseParser {
    pub(crate) fn push(&mut self, chunk: &[u8]) {
        self.lines.push(chunk);
    }

    pub(crate) fn next_event(&mut self) -> Option<SseEvent> {
        while let Some(line) = self.lines.next_line() {
            if let Some(ev) = self.handle_line(line) {
                return Some(ev);
            }
        }
        None
    }

    /// Flush a final event that was not terminated by a blank line.
    pub(crate) fn finish(&mut self) -> Option<SseEvent> {
        if let Some(rest) = self.lines.take_rest()
            && let Some(ev) = self.handle_line(rest)
        {
            return Some(ev);
        }
        self.dispatch()
    }

    fn handle_line(&mut self, line: String) -> Option<SseEvent> {
        if line.is_empty() {
            return self.dispatch();
        }
        if line.starts_with(':') {
            return None;
        }
        let (field, value) = match line.split_once(':') {
            Some((f, v)) => (f.to_string(), v.strip_prefix(' ').unwrap_or(v).to_string()),
            None => (line, String::new()),
        };
        match field.as_str() {
            "event" => self.event = Some(value),
            "data" => self.data.push(value),
            _ => {}
        }
        None
    }

    fn dispatch(&mut self) -> Option<SseEvent> {
        if self.data.is_empty() {
            self.event = None;
            return None;
        }
        let data = std::mem::take(&mut self.data).join("\n");
        Some(SseEvent {
            event: self.event.take(),
            data,
        })
    }
}

/// Protocol-specific decoder turning body bytes into chat events.
pub(crate) trait Decoder: Send + 'static {
    /// Feed a body chunk; push produced items to `out`.
    fn feed(&mut self, chunk: &[u8], out: &mut VecDeque<Result<ChatEvent, ProviderError>>);
    /// The body ended; push remaining items (or an error if the stream was cut short).
    fn finish(&mut self, out: &mut VecDeque<Result<ChatEvent, ProviderError>>);
    /// True once `Done` was produced (nothing more will be emitted).
    fn is_done(&self) -> bool;
}

type ByteStream = Pin<Box<dyn Stream<Item = Result<Vec<u8>, reqwest::Error>> + Send>>;

struct Drive<D> {
    body: ByteStream,
    decoder: D,
    queue: VecDeque<Result<ChatEvent, ProviderError>>,
    finished: bool,
    provider: String,
    base_url: String,
}

/// Turn a successful streaming response into a [`ChatStream`]. No task is spawned: the HTTP
/// body is only read while the caller polls, and dropping the stream drops the response.
pub(crate) fn drive<D: Decoder>(
    resp: reqwest::Response,
    decoder: D,
    provider: &str,
    base_url: &str,
) -> ChatStream {
    let body: ByteStream = Box::pin(resp.bytes_stream().map(|r| r.map(|b| b.to_vec())));
    let state = Drive {
        body,
        decoder,
        queue: VecDeque::new(),
        finished: false,
        provider: provider.to_string(),
        base_url: base_url.to_string(),
    };
    Box::pin(futures_util::stream::unfold(state, |mut st| async move {
        loop {
            if let Some(item) = st.queue.pop_front() {
                if item.is_err() {
                    // An error ends the stream.
                    st.finished = true;
                    st.queue.clear();
                }
                return Some((item, st));
            }
            if st.finished || st.decoder.is_done() {
                return None;
            }
            match st.body.next().await {
                Some(Ok(chunk)) => st.decoder.feed(&chunk, &mut st.queue),
                Some(Err(e)) => {
                    st.queue
                        .push_back(Err(map_transport(&st.provider, &e, &st.base_url)));
                }
                None => {
                    st.decoder.finish(&mut st.queue);
                    st.finished = true;
                }
            }
        }
    }))
}

pub(crate) fn bad_response(provider: &str, msg: impl Into<String>) -> ProviderError {
    ProviderError::new(ProviderErrorKind::BadResponse, provider, msg)
}

pub(crate) fn cut_short(provider: &str) -> ProviderError {
    ProviderError::new(
        ProviderErrorKind::Network,
        provider,
        "the response stream ended before it was complete",
    )
}

/// Parse assembled tool-call arguments (empty → `{}`).
pub(crate) fn parse_tool_args(
    provider: &str,
    raw: &str,
) -> Result<serde_json::Value, ProviderError> {
    if raw.trim().is_empty() {
        return Ok(serde_json::Value::Object(serde_json::Map::new()));
    }
    serde_json::from_str(raw).map_err(|_| {
        bad_response(
            provider,
            "the model produced tool-call arguments that are not valid JSON",
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sse_parser_handles_split_chunks_and_crlf() {
        let mut p = SseParser::default();
        p.push(b"event: a\r\ndata: {\"x\"");
        assert!(p.next_event().is_none());
        p.push(b":1}\r\n\r\n: comment\n\ndata: line1\ndata: line2\n\n");
        assert_eq!(
            p.next_event(),
            Some(SseEvent {
                event: Some("a".into()),
                data: "{\"x\":1}".into()
            })
        );
        assert_eq!(
            p.next_event(),
            Some(SseEvent {
                event: None,
                data: "line1\nline2".into()
            })
        );
        assert!(p.next_event().is_none());
        p.push(b"data: tail");
        assert!(p.next_event().is_none());
        assert_eq!(p.finish().map(|e| e.data), Some("tail".into()));
    }

    #[test]
    fn line_buffer_keeps_multibyte_chars_across_chunks() {
        let mut lb = LineBuffer::default();
        let s = "o'zbekcha ✓\n".as_bytes();
        lb.push(&s[..12]);
        assert!(lb.next_line().is_none());
        lb.push(&s[12..]);
        assert_eq!(lb.next_line().as_deref(), Some("o'zbekcha ✓"));
    }

    #[test]
    fn truncation_and_scrubbing() {
        let long = "x".repeat(1000);
        assert!(truncate(&long).chars().count() <= MAX_ERROR_BODY_CHARS + 1);
        let key = ApiKey::new("sk-secret-12345678");
        let m = scrub("bad key sk-secret-12345678 given".into(), Some(&key));
        assert!(!m.contains("sk-secret"));
    }

    #[test]
    fn status_mapping() {
        let k = |s| map_status("p", s, None, "{}", None).kind;
        assert_eq!(k(401), ProviderErrorKind::Auth);
        assert_eq!(k(403), ProviderErrorKind::Auth);
        assert_eq!(k(404), ProviderErrorKind::ModelNotFound);
        assert_eq!(k(400), ProviderErrorKind::InvalidRequest);
        assert_eq!(k(413), ProviderErrorKind::InvalidRequest);
        assert_eq!(k(500), ProviderErrorKind::Unavailable);
        assert_eq!(k(529), ProviderErrorKind::Unavailable);
        assert_eq!(
            map_status("p", 429, Some(Duration::from_secs(3)), "", None).kind,
            ProviderErrorKind::RateLimited {
                retry_after: Some(Duration::from_secs(3))
            }
        );
        let e = map_status(
            "p",
            400,
            None,
            r#"{"error":{"type":"invalid_request_error","message":"bad thing"}}"#,
            None,
        );
        assert_eq!(e.message, "HTTP 400: bad thing");
        assert_eq!(e.http_status, Some(400));
    }

    #[test]
    fn missing_key_is_auth_error() {
        let reg = crate::registry::ProviderRegistry::builtin().unwrap();
        let entry = reg.provider("anthropic").unwrap();
        let err = build_provider(entry, None).err().unwrap();
        assert_eq!(err.kind, ProviderErrorKind::Auth);
        let err = build_provider(entry, Some(ApiKey::new("  ")))
            .err()
            .unwrap();
        assert_eq!(err.kind, ProviderErrorKind::Auth);
        assert!(build_provider(reg.provider("ollama").unwrap(), None).is_ok());
    }
}
