//! Generic OpenAI-compatible adapter against a wiremock server.

mod common;

use std::time::Duration;

use common::{collect, provider_at, sse, text_of};
use hamza_providers::{
    ChatEvent, ChatRequest, Message, ProviderErrorKind, StopReason, ToolSpec, Usage,
};
use serde_json::json;
use wiremock::matchers::{bearer_token, body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "gsk-test-SECRETKEY-987654";

fn req(model: &str) -> ChatRequest {
    ChatRequest::new(model, vec![Message::user("Salom")])
}

fn chunk(delta: serde_json::Value, finish: Option<&str>) -> String {
    json!({"id":"c1","object":"chat.completion.chunk","choices":[{"index":0,"delta":delta,"finish_reason":finish}]}).to_string()
}

#[tokio::test]
async fn streams_text_and_usage_with_cached_tokens() {
    let server = MockServer::start().await;
    let c1 = chunk(json!({"role":"assistant","content":""}), None);
    let c2 = chunk(json!({"content":"Va alaykum"}), None);
    let c3 = chunk(json!({"content":" assalom"}), None);
    let c4 = chunk(json!({}), Some("stop"));
    let usage = json!({"id":"c1","choices":[],"usage":{"prompt_tokens":1200,"completion_tokens":7,"prompt_tokens_details":{"cached_tokens":1024}}}).to_string();
    let body = sse(&[
        ("", &c1),
        ("", &c2),
        ("", &c3),
        ("", &c4),
        ("", &usage),
        ("", "[DONE]"),
    ]);
    Mock::given(method("POST"))
        .and(path("/openai/v1/chat/completions"))
        .and(bearer_token(KEY))
        .and(body_partial_json(json!({"model":"openai/gpt-oss-20b","stream":true,"stream_options":{"include_usage":true}})))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "text/event-stream"))
        .expect(1)
        .mount(&server)
        .await;
    let p = provider_at("groq", &format!("{}/openai/v1", server.uri()), Some(KEY));
    let items = collect(p.chat(req("openai/gpt-oss-20b")).await.unwrap()).await;
    assert_eq!(text_of(&items), "Va alaykum assalom");
    let n = items.len();
    assert_eq!(
        items[n - 2].as_ref().unwrap(),
        &ChatEvent::Usage(Usage {
            input_tokens: Some(176),
            output_tokens: Some(7),
            cached_input_tokens: Some(1024),
            cache_write_tokens: None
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
async fn assembles_parallel_tool_calls_by_index() {
    let server = MockServer::start().await;
    let chunks = [
        chunk(
            json!({"role":"assistant","content":null,"tool_calls":[{"index":0,"id":"call_a","type":"function","function":{"name":"get_weather","arguments":""}}]}),
            None,
        ),
        chunk(
            json!({"tool_calls":[{"index":1,"id":"call_b","type":"function","function":{"name":"get_time","arguments":"{\"tz\":"}}]}),
            None,
        ),
        chunk(
            json!({"tool_calls":[{"index":0,"function":{"arguments":"{\"city\":\"Sam"}}]}),
            None,
        ),
        chunk(
            json!({"tool_calls":[{"index":0,"function":{"arguments":"arqand\"}"}}]}),
            None,
        ),
        chunk(
            json!({"tool_calls":[{"index":1,"function":{"arguments":"\"UTC\"}"}}]}),
            None,
        ),
        chunk(json!({}), Some("tool_calls")),
    ];
    let mut events: Vec<(&str, &str)> = chunks.iter().map(|c| ("", c.as_str())).collect();
    events.push(("", "[DONE]"));
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(body_partial_json(json!({"tool_choice":"auto","tools":[{"type":"function","function":{"name":"get_weather"}}]})))
        .respond_with(ResponseTemplate::new(200).set_body_raw(sse(&events), "text/event-stream"))
        .mount(&server)
        .await;
    let mut r = req("deepseek-flash");
    for name in ["get_weather", "get_time"] {
        r.tools.push(ToolSpec {
            name: name.into(),
            description: "d".into(),
            input_schema: json!({"type":"object"}),
        });
    }
    let p = provider_at("deepseek", &server.uri(), Some(KEY));
    let items = collect(p.chat(r).await.unwrap()).await;
    let calls: Vec<_> = items
        .iter()
        .filter_map(|i| match i {
            Ok(ChatEvent::ToolCall(c)) => Some(c.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        (calls[0].id.as_str(), calls[0].name.as_str()),
        ("call_a", "get_weather")
    );
    assert_eq!(calls[0].arguments, json!({"city":"Samarqand"}));
    assert_eq!(calls[1].arguments, json!({"tz":"UTC"}));
    assert!(matches!(
        items.last().unwrap(),
        Ok(ChatEvent::Done {
            stop_reason: StopReason::ToolUse
        })
    ));
}

#[tokio::test]
async fn invalid_tool_json_is_bad_response_not_success() {
    let server = MockServer::start().await;
    let c1 = chunk(
        json!({"tool_calls":[{"index":0,"id":"x","function":{"name":"f","arguments":"{\"a\":"}}]}),
        None,
    );
    let c2 = chunk(json!({}), Some("tool_calls"));
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            sse(&[("", &c1), ("", &c2), ("", "[DONE]")]),
            "text/event-stream",
        ))
        .mount(&server)
        .await;
    let p = provider_at("deepseek", &server.uri(), Some(KEY));
    let items = collect(p.chat(req("deepseek-flash")).await.unwrap()).await;
    assert_eq!(
        items.last().unwrap().as_ref().unwrap_err().kind,
        ProviderErrorKind::BadResponse
    );
    assert!(
        !items
            .iter()
            .any(|i| matches!(i, Ok(ChatEvent::Done { .. })))
    );
}

#[tokio::test]
async fn reasoning_content_and_deepseek_cache_hits() {
    let server = MockServer::start().await;
    let c1 = chunk(json!({"reasoning_content":"o'ylayapman"}), None);
    let c2 = chunk(json!({"content":"Javob"}), Some("stop"));
    let usage = json!({"choices":[],"usage":{"prompt_tokens":100,"completion_tokens":3,"prompt_cache_hit_tokens":64,"prompt_cache_miss_tokens":36}}).to_string();
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            sse(&[("", &c1), ("", &c2), ("", &usage), ("", "[DONE]")]),
            "text/event-stream",
        ))
        .mount(&server)
        .await;
    let p = provider_at("deepseek", &server.uri(), Some(KEY));
    let items = collect(p.chat(req("deepseek-flash")).await.unwrap()).await;
    assert_eq!(
        items[0].as_ref().unwrap(),
        &ChatEvent::ReasoningDelta("o'ylayapman".into())
    );
    let usage = items.iter().find_map(|i| match i {
        Ok(ChatEvent::Usage(u)) => Some(*u),
        _ => None,
    });
    assert_eq!(usage.unwrap().cached_input_tokens, Some(64));
    assert_eq!(usage.unwrap().input_tokens, Some(36));
}

#[tokio::test]
async fn http_errors_are_typed_and_never_leak_the_key() {
    let cases: Vec<(u16, Option<&str>, ProviderErrorKind)> = vec![
        (401, None, ProviderErrorKind::Auth),
        (403, None, ProviderErrorKind::Auth),
        (404, None, ProviderErrorKind::ModelNotFound),
        (400, None, ProviderErrorKind::InvalidRequest),
        (
            429,
            Some("2"),
            ProviderErrorKind::RateLimited {
                retry_after: Some(Duration::from_secs(2)),
            },
        ),
        (500, None, ProviderErrorKind::Unavailable),
        (503, None, ProviderErrorKind::Unavailable),
    ];
    for (status, ra, kind) in cases {
        let server = MockServer::start().await;
        let mut tpl = ResponseTemplate::new(status)
            .set_body_json(json!({"error":{"message": format!("Incorrect API key provided: {KEY}"),"type":"invalid_request_error"}}));
        if let Some(ra) = ra {
            tpl = tpl.insert_header("retry-after", ra);
        }
        Mock::given(method("POST"))
            .respond_with(tpl)
            .mount(&server)
            .await;
        let p = provider_at("openai", &server.uri(), Some(KEY));
        let err = p.chat(req("gpt-6-luna")).await.err().unwrap();
        assert_eq!(err.kind, kind, "status {status}");
        assert!(!format!("{err} {err:?}").contains("SECRETKEY"));
    }
}

#[tokio::test]
async fn mid_stream_error_and_cut_short_stream() {
    let server = MockServer::start().await;
    let c1 = chunk(json!({"content":"Hi"}), None);
    let e = json!({"error":{"message":"Rate limit reached","type":"rate_limit_exceeded","code":"rate_limit_exceeded"}}).to_string();
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw(sse(&[("", &c1), ("", &e)]), "text/event-stream"),
        )
        .mount(&server)
        .await;
    let p = provider_at("openai", &server.uri(), Some(KEY));
    let items = collect(p.chat(req("gpt-6-luna")).await.unwrap()).await;
    assert!(matches!(
        items.last().unwrap().as_ref().unwrap_err().kind,
        ProviderErrorKind::RateLimited { .. }
    ));

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200).set_body_raw(sse(&[("", &c1)]), "text/event-stream"),
        )
        .mount(&server)
        .await;
    let p = provider_at("openai", &server.uri(), Some(KEY));
    let items = collect(p.chat(req("gpt-6-luna")).await.unwrap()).await;
    assert_eq!(
        items.last().unwrap().as_ref().unwrap_err().kind,
        ProviderErrorKind::Network
    );
}

#[tokio::test]
async fn list_models_with_prefix_quirk() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/models"))
        .and(bearer_token(KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "object":"list","data":[{"id":"models/gemini-4-neon","object":"model"},{"id":"gemini-4-carbon","object":"model"}]
        })))
        .mount(&server)
        .await;
    let p = provider_at("gemini", &server.uri(), Some(KEY));
    assert_eq!(
        p.list_models().await.unwrap(),
        vec!["gemini-4-neon", "gemini-4-carbon"]
    );
}

#[tokio::test]
async fn foreign_provider_blocks_are_not_sent() {
    use hamza_providers::{ContentPart, Role};
    let server = MockServer::start().await;
    let c = chunk(json!({"content":"ok"}), Some("stop"));
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw(sse(&[("", &c), ("", "[DONE]")]), "text/event-stream"),
        )
        .mount(&server)
        .await;
    let mut r = req("gpt-6-luna");
    r.messages.push(Message {
        role: Role::Assistant,
        content: vec![
            ContentPart::ProviderBlock {
                provider: "anthropic".into(),
                block: json!({"type":"thinking","thinking":"private reasoning","signature":"SIG123"}),
            },
            ContentPart::Text { text: "oldingi javob".into() },
        ],
    });
    r.messages.push(Message::user("davom et"));
    let p = provider_at("openai", &server.uri(), Some(KEY));
    let _ = collect(p.chat(r).await.unwrap()).await;
    let reqs = server.received_requests().await.unwrap();
    let body = String::from_utf8_lossy(&reqs[0].body).to_string();
    assert!(
        !body.contains("private reasoning") && !body.contains("SIG123"),
        "{body}"
    );
    assert!(body.contains("oldingi javob"));
}

#[tokio::test]
async fn transcribes_audio_with_an_input_audio_part() {
    use hamza_providers::TranscribeRequest;
    let server = MockServer::start().await;
    let wav = b"RIFF\x00\x00\x00\x00WAVEfmt ".to_vec();
    Mock::given(method("POST"))
        .and(path("/v1beta/openai/chat/completions"))
        .and(bearer_token(KEY))
        .and(body_partial_json(json!({
            "model": "gemini-3.8-flash",
            "stream": false,
            "messages": [{"role": "user", "content": [
                {"type": "text", "text": "Transcribe."},
                {"type": "input_audio", "input_audio": {"data": "UklGRgAAAABXQVZFZm10IA==", "format": "wav"}}
            ]}]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{"index": 0, "message": {"role": "assistant", "content": "  Salom, Hamza!\n"}}],
            "usage": {"prompt_tokens": 40, "completion_tokens": 4}
        })))
        .expect(1)
        .mount(&server)
        .await;
    let p = provider_at(
        "gemini",
        &format!("{}/v1beta/openai", server.uri()),
        Some(KEY),
    );
    let t = p
        .transcribe(TranscribeRequest {
            model: "gemini-3.8-flash".into(),
            wav,
            instruction: "Transcribe.".into(),
        })
        .await
        .unwrap();
    assert_eq!(t.text, "Salom, Hamza!");
    assert_eq!(t.usage.output_tokens, Some(4));
}

#[tokio::test]
async fn transcription_errors_are_typed_and_never_leak_the_key() {
    use hamza_providers::TranscribeRequest;
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401).set_body_string(format!("bad key {KEY}")))
        .mount(&server)
        .await;
    let p = provider_at("gemini", &server.uri(), Some(KEY));
    let e = p
        .transcribe(TranscribeRequest {
            model: "m".into(),
            wav: vec![0; 8],
            instruction: "x".into(),
        })
        .await
        .unwrap_err();
    assert_eq!(e.kind, ProviderErrorKind::Auth);
    assert!(!e.to_string().contains(KEY));
}
