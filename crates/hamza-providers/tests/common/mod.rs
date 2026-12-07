//! Shared helpers for adapter integration tests.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use futures_util::StreamExt;
use hamza_providers::{
    ApiKey, ChatEvent, ChatStream, Provider, ProviderEntry, ProviderError, ProviderRegistry,
    build_provider_with_client, new_http_client,
};

/// A builtin registry entry re-pointed at a mock server.
pub fn entry_at(provider: &str, base_url: &str) -> ProviderEntry {
    let reg = ProviderRegistry::builtin().unwrap();
    let mut e = reg.provider(provider).unwrap().clone();
    e.base_url = base_url.trim_end_matches('/').to_string();
    e
}

pub fn provider_at(provider: &str, base_url: &str, key: Option<&str>) -> Arc<dyn Provider> {
    build_provider_with_client(
        &entry_at(provider, base_url),
        key.map(ApiKey::new),
        new_http_client().unwrap(),
    )
    .unwrap()
}

/// Collect every item of a stream.
pub async fn collect(mut s: ChatStream) -> Vec<Result<ChatEvent, ProviderError>> {
    let mut out = Vec::new();
    while let Some(item) = s.next().await {
        out.push(item);
    }
    out
}

pub fn text_of(items: &[Result<ChatEvent, ProviderError>]) -> String {
    items
        .iter()
        .filter_map(|i| match i {
            Ok(ChatEvent::TextDelta(t)) => Some(t.as_str()),
            _ => None,
        })
        .collect()
}

/// Build an SSE body from (event, data) pairs.
pub fn sse(events: &[(&str, &str)]) -> String {
    events
        .iter()
        .map(|(ev, data)| {
            if ev.is_empty() {
                format!("data: {data}\n\n")
            } else {
                format!("event: {ev}\ndata: {data}\n\n")
            }
        })
        .collect()
}

/// A raw HTTP server (std thread) that streams one chunk, then keeps sending `filler` chunks
/// every 20 ms until the client disconnects. Returns (base_url, receiver signalled on disconnect).
pub fn hanging_stream_server(
    content_type: &'static str,
    first_chunk: String,
    filler: String,
) -> (String, std::sync::mpsc::Receiver<()>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let Ok((mut sock, _)) = listener.accept() else {
            return;
        };
        let mut buf = [0u8; 65536];
        let mut req = Vec::new();
        // read until end of headers + body (Content-Length) — good enough for tests
        loop {
            let n = sock.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break;
            }
            req.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&req);
            if let Some(h) = text.find("\r\n\r\n") {
                let len = text[..h]
                    .lines()
                    .find_map(|l| {
                        let l = l.to_ascii_lowercase();
                        l.strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                    })
                    .unwrap_or(0);
                if req.len() >= h + 4 + len {
                    break;
                }
            }
        }
        let head = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: {content_type}\r\ntransfer-encoding: chunked\r\n\r\n"
        );
        let chunk = |s: &str| format!("{:x}\r\n{s}\r\n", s.len());
        if sock.write_all(head.as_bytes()).is_err()
            || sock.write_all(chunk(&first_chunk).as_bytes()).is_err()
        {
            return;
        }
        for _ in 0..500 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            if sock.write_all(chunk(&filler).as_bytes()).is_err() || sock.flush().is_err() {
                let _ = tx.send(());
                return;
            }
        }
    });
    (format!("http://{addr}"), rx)
}
