//! Anthropic adapter against a wiremock server (no real API calls).

mod common;

use std::time::Duration;

use common::{collect, hanging_stream_server, provider_at, sse, text_of};
use futures_util::StreamExt;
use hamza_providers::{
    ChatEvent, ChatRequest, Message, ProviderErrorKind, StopReason, ToolSpec, Usage,
};
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "sk-ant-test-SECRETKEY-123456";

fn req() -> ChatRequest {
    ChatRequest::new("claude-haiku-5-5", vec![Message::user("Salom")])
}

#[tokio::test]
async fn streams_text_with_usage_including_cache_tokens() {
    let server = MockServer::start().await;
    let body = sse(&[
        (
            "message_start",
            r#"{"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","content":[],"model":"claude-haiku-5-5","usage":{"input_tokens":25,"cache_creation_input_tokens":50,"cache_read_input_tokens":100,"output_tokens":1}}}"#,
        ),
        (
            "content_block_start",
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        ),
        ("ping", r#"{"type":"ping"}"#),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Va alaykum"}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":" assalom!"}}"#,
        ),
        (
            "content_block_stop",
            r#"{"type":"content_block_stop","index":0}"#,
        ),
        (
            "message_delta",
            r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":12}}"#,
        ),
        ("message_stop", r#"{"type":"message_stop"}"#),
    ]);
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", KEY))
        .and(header("anthropic-version", "2026-10-21"))
        .and(body_partial_json(
            json!({"model": "claude-haiku-5-5", "stream": true, "max_tokens": 16000}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "text/event-stream"))
        .expect(1)
        .mount(&server)
        .await;

    let p = provider_at("anthropic", &server.uri(), Some(KEY));
    let items = collect(p.chat(req()).await.unwrap()).await;
    assert_eq!(text_of(&items), "Va alaykum assalom!");
    let n = items.len();
    assert_eq!(
        items[n - 2].as_ref().unwrap(),
        &ChatEvent::Usage(Usage {
            input_tokens: Some(25),
            output_tokens: Some(12),
            cached_input_tokens: Some(100),
            cache_write_tokens: Some(50),
        })
    );
    assert_eq!(
        items[n - 1].as_ref().unwrap(),
        &ChatEvent::Done {
            stop_reason: StopReason::EndTurn
        }
    );
}

#[tokio::test]
async fn assembles_tool_use_from_input_json_deltas() {
    let server = MockServer::start().await;
    let body = sse(&[
        (
            "message_start",
            r#"{"type":"message_start","message":{"usage":{"input_tokens":10,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":1}}}"#,
        ),
        (
            "content_block_start",
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Tekshiraman."}}"#,
        ),
        (
            "content_block_stop",
            r#"{"type":"content_block_stop","index":0}"#,
        ),
        (
            "content_block_start",
            r#"{"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"toolu_01","name":"get_weather","input":{}}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":""}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"city\": \"Tosh"}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"kent\", \"unit\": \"c\"}"}}"#,
        ),
        (
            "content_block_stop",
            r#"{"type":"content_block_stop","index":1}"#,
        ),
        (
            "content_block_start",
            r#"{"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"toolu_02","name":"now","input":{}}}"#,
        ),
        (
            "content_block_stop",
            r#"{"type":"content_block_stop","index":2}"#,
        ),
        (
            "message_delta",
            r#"{"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":40}}"#,
        ),
        ("message_stop", r#"{"type":"message_stop"}"#),
    ]);
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(body_partial_json(
            json!({"tools": [{"name": "get_weather"}], "tool_choice": {"type": "auto"}}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "text/event-stream"))
        .mount(&server)
        .await;

    let mut r = req();
    r.tools.push(ToolSpec {
        name: "get_weather".into(),
        description: "weather".into(),
        input_schema: json!({"type": "object"}),
    });
    let p = provider_at("anthropic", &server.uri(), Some(KEY));
    let items = collect(p.chat(r).await.unwrap()).await;
    let calls: Vec<_> = items
        .iter()
        .filter_map(|i| match i {
            Ok(ChatEvent::ToolCall(c)) => Some(c.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].id, "toolu_01");
    assert_eq!(calls[0].name, "get_weather");
    assert_eq!(calls[0].arguments, json!({"city": "Toshkent", "unit": "c"}));
    assert_eq!(calls[1].arguments, json!({}), "empty input becomes {{}}");
    assert!(matches!(
        items.last().unwrap(),
        Ok(ChatEvent::Done {
            stop_reason: StopReason::ToolUse
        })
    ));
}

#[tokio::test]
async fn http_errors_are_typed_and_never_leak_the_key() {
    let cases: Vec<(u16, Option<&str>, ProviderErrorKind)> = vec![
        (401, None, ProviderErrorKind::Auth),
        (403, None, ProviderErrorKind::Auth),
        (402, None, ProviderErrorKind::Billing),
        (404, None, ProviderErrorKind::ModelNotFound),
        (400, None, ProviderErrorKind::InvalidRequest),
        (
            429,
            Some("7"),
            ProviderErrorKind::RateLimited {
                retry_after: Some(Duration::from_secs(7)),
            },
        ),
        (500, None, ProviderErrorKind::Unavailable),
        (529, None, ProviderErrorKind::Unavailable),
    ];
    for (status, retry_after, kind) in cases {
        let server = MockServer::start().await;
        let long = "z".repeat(2000);
        let body =
            json!({"type":"error","error":{"type":"x","message": format!("echo {KEY} {long}")}});
        let mut tpl = ResponseTemplate::new(status).set_body_json(body);
        if let Some(ra) = retry_after {
            tpl = tpl.insert_header("retry-after", ra);
        }
        Mock::given(method("POST"))
            .respond_with(tpl)
            .mount(&server)
            .await;
        let p = provider_at("anthropic", &server.uri(), Some(KEY));
        let err = p.chat(req()).await.err().unwrap();
        assert_eq!(err.kind, kind, "status {status}");
        assert_eq!(err.http_status, Some(status));
        let shown = format!("{err} {err:?}");
        assert!(!shown.contains("SECRETKEY"), "key leaked: {shown}");
        assert!(err.message.chars().count() < 400, "body not truncated");
    }
}

#[tokio::test]
async fn mid_stream_error_event_and_truncated_stream() {
    let server = MockServer::start().await;
    let body = sse(&[
        (
            "message_start",
            r#"{"type":"message_start","message":{"usage":{"input_tokens":1}}}"#,
        ),
        (
            "content_block_start",
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}"#,
        ),
        (
            "error",
            r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
        ),
    ]);
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "text/event-stream"))
        .mount(&server)
        .await;
    let p = provider_at("anthropic", &server.uri(), Some(KEY));
    let items = collect(p.chat(req()).await.unwrap()).await;
    assert_eq!(text_of(&items), "Hi");
    let err = items.last().unwrap().as_ref().unwrap_err();
    assert_eq!(err.kind, ProviderErrorKind::Unavailable);

    // stream ends without message_stop -> Network error, not a silent success
    let server = MockServer::start().await;
    let body = sse(&[(
        "content_block_delta",
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}"#,
    )]);
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "text/event-stream"))
        .mount(&server)
        .await;
    let p = provider_at("anthropic", &server.uri(), Some(KEY));
    let items = collect(p.chat(req()).await.unwrap()).await;
    assert_eq!(
        items.last().unwrap().as_ref().unwrap_err().kind,
        ProviderErrorKind::Network
    );
}

#[tokio::test]
async fn list_models_paginates() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .and(wiremock::matchers::query_param(
            "after_id",
            "claude-sonnet-5-5",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"id": "claude-haiku-5-5"}], "has_more": false, "last_id": "claude-haiku-5-5"
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .and(header("x-api-key", KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"id": "claude-opus-5-5", "max_input_tokens": 1000000}, {"id": "claude-sonnet-5-5"}],
            "has_more": true, "first_id": "claude-opus-5-5", "last_id": "claude-sonnet-5-5"
        })))
        .mount(&server)
        .await;
    let p = provider_at("anthropic", &server.uri(), Some(KEY));
    assert_eq!(
        p.list_models().await.unwrap(),
        vec!["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"]
    );
}

#[tokio::test]
async fn dropping_the_stream_cancels_the_http_request() {
    let first = sse(&[
        (
            "message_start",
            r#"{"type":"message_start","message":{"usage":{"input_tokens":1}}}"#,
        ),
        (
            "content_block_start",
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}"#,
        ),
    ]);
    let filler = sse(&[("ping", r#"{"type":"ping"}"#)]);
    let (base, disconnected) = hanging_stream_server("text/event-stream", first, filler);
    let p = provider_at("anthropic", &base, Some(KEY));
    let mut s = p.chat(req()).await.unwrap();
    assert_eq!(
        s.next().await.unwrap().unwrap(),
        ChatEvent::TextDelta("Hi".into())
    );
    let t0 = std::time::Instant::now();
    drop(s);
    tokio::task::spawn_blocking(move || disconnected.recv_timeout(Duration::from_secs(5)))
        .await
        .unwrap()
        .expect("server did not see the client disconnect");
    assert!(
        t0.elapsed() < Duration::from_secs(2),
        "cancel took {:?}",
        t0.elapsed()
    );
}

#[tokio::test]
async fn thinking_blocks_are_captured_with_signature_and_resent_unchanged() {
    use hamza_providers::{ContentPart, Role, ToolCall};
    let server = MockServer::start().await;
    let body = sse(&[
        (
            "message_start",
            r#"{"type":"message_start","message":{"usage":{"input_tokens":10,"output_tokens":1}}}"#,
        ),
        (
            "content_block_start",
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Vaqtni "}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"bilish kerak."}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"EqQBCgIYAhIM"}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"1gbcDXo=="}}"#,
        ),
        (
            "content_block_stop",
            r#"{"type":"content_block_stop","index":0}"#,
        ),
        (
            "content_block_start",
            r#"{"type":"content_block_start","index":1,"content_block":{"type":"redacted_thinking","data":"EmwKAhgBEgy3va=="}}"#,
        ),
        (
            "content_block_stop",
            r#"{"type":"content_block_stop","index":1}"#,
        ),
        (
            "content_block_start",
            r#"{"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"toolu_9","name":"now","input":{}}}"#,
        ),
        (
            "content_block_delta",
            r#"{"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{}"}}"#,
        ),
        (
            "content_block_stop",
            r#"{"type":"content_block_stop","index":2}"#,
        ),
        (
            "message_delta",
            r#"{"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":30}}"#,
        ),
        ("message_stop", r#"{"type":"message_stop"}"#),
    ]);
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "text/event-stream"))
        .mount(&server)
        .await;
    let p = provider_at("anthropic", &server.uri(), Some(KEY));
    let items = collect(p.chat(req()).await.unwrap()).await;
    let events: Vec<ChatEvent> = items.into_iter().map(Result::unwrap).collect();

    let thinking = json!({"type":"thinking","thinking":"Vaqtni bilish kerak.","signature":"EqQBCgIYAhIM1gbcDXo=="});
    let redacted = json!({"type":"redacted_thinking","data":"EmwKAhgBEgy3va=="});
    // Stream order: reasoning deltas, thinking block, redacted block, tool call, usage, done.
    let blocks: Vec<&serde_json::Value> = events
        .iter()
        .filter_map(|e| match e {
            ChatEvent::ProviderBlock { provider, block } if provider == "anthropic" => Some(block),
            _ => None,
        })
        .collect();
    assert_eq!(blocks, vec![&thinking, &redacted]);
    let pos = |pred: &dyn Fn(&ChatEvent) -> bool| events.iter().position(pred).unwrap();
    assert!(
        pos(&|e| matches!(e, ChatEvent::ProviderBlock { .. }))
            < pos(&|e| matches!(e, ChatEvent::ToolCall(_)))
    );

    // The agent appends events to the assistant message in order, then sends the tool result.
    let mut assistant = Message {
        role: Role::Assistant,
        content: vec![],
    };
    for e in &events {
        match e {
            ChatEvent::ProviderBlock { provider, block } => {
                assistant.content.push(ContentPart::ProviderBlock {
                    provider: provider.clone(),
                    block: block.clone(),
                })
            }
            ChatEvent::ToolCall(c) => assistant.content.push(ContentPart::ToolCall(c.clone())),
            _ => {}
        }
    }
    let call_id = match &assistant.content[2] {
        ContentPart::ToolCall(ToolCall { id, .. }) => id.clone(),
        other => panic!("unexpected {other:?}"),
    };
    let mut next = req();
    next.messages.push(assistant);
    next.messages.push(Message {
        role: Role::Tool,
        content: vec![ContentPart::ToolResult {
            call_id,
            content: "14:05".into(),
            is_error: false,
        }],
    });
    let _ = collect(p.chat(next).await.unwrap()).await;

    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 2);
    let sent: serde_json::Value = serde_json::from_slice(&reqs[1].body).unwrap();
    let content = &sent["messages"][1]["content"];
    assert_eq!(sent["messages"][1]["role"], "assistant");
    assert_eq!(content[0], thinking, "thinking block re-sent byte-for-byte");
    assert_eq!(content[1], redacted);
    assert_eq!(content[2]["type"], "tool_use");
    assert_eq!(sent["messages"][2]["content"][0]["type"], "tool_result");
}
