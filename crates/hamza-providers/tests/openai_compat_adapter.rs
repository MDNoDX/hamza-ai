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
        (402, None, ProviderErrorKind::Billing),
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

fn wav16(rate: u32, samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut w = Vec::new();
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&rate.to_le_bytes());
    w.extend_from_slice(&(rate * 2).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

/// The registry's Gemini entry (with the native-speech quirk) pointed at the mock server.
fn gemini_speech_provider(server: &MockServer) -> std::sync::Arc<dyn hamza_providers::Provider> {
    provider_at(
        "gemini",
        &format!("{}/v1beta/openai", server.uri()),
        Some(KEY),
    )
}

#[tokio::test]
async fn gemini_speech_uses_the_native_endpoint_and_decodes_wav() {
    use base64::Engine as _;
    use hamza_providers::SpeechRequest;
    use wiremock::matchers::header;
    let server = MockServer::start().await;
    let audio =
        base64::engine::general_purpose::STANDARD.encode(wav16(24_000, &[0, 16384, -16384, 0]));
    Mock::given(method("POST"))
        .and(path("/v1beta/models/gemini-3.8-flash-tts:generateContent"))
        .and(header("x-goog-api-key", KEY))
        .and(body_partial_json(json!({
            "contents": [{"role": "user", "parts": [{"text": "Salom!"}]}],
            "generationConfig": {
                "responseModalities": ["AUDIO"],
                "speechConfig": {"voiceConfig": {"prebuiltVoiceConfig": {"voiceName": "Kore"}}}
            }
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "candidates": [{"content": {"parts": [{"inlineData": {"mimeType": "audio/wav", "data": audio}}]}}],
            "usageMetadata": {"promptTokenCount": 3, "candidatesTokenCount": 25}
        })))
        .expect(1)
        .mount(&server)
        .await;
    let p = gemini_speech_provider(&server);
    let s = p
        .synthesize(SpeechRequest {
            model: "gemini-3.8-flash-tts".into(),
            text: "Salom!".into(),
            voice: Some("Kore".into()),
        })
        .await
        .unwrap();
    assert_eq!(s.sample_rate, 24_000);
    assert_eq!(s.samples, vec![0.0, 0.5, -0.5, 0.0]);
    assert_eq!(s.usage.output_tokens, Some(25));
}

#[tokio::test]
async fn speech_is_refused_without_the_quirk_and_errors_hide_the_key() {
    use hamza_providers::SpeechRequest;
    let server = MockServer::start().await;
    let req = || SpeechRequest {
        model: "m".into(),
        text: "x".into(),
        voice: None,
    };
    let plain = provider_at("groq", &server.uri(), Some(KEY));
    assert_eq!(
        plain.synthesize(req()).await.unwrap_err().kind,
        ProviderErrorKind::InvalidRequest
    );

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(403).set_body_string(format!("denied {KEY}")))
        .mount(&server)
        .await;
    let e = gemini_speech_provider(&server)
        .synthesize(req())
        .await
        .unwrap_err();
    assert_eq!(e.kind, ProviderErrorKind::Auth);
    assert!(!e.to_string().contains(KEY));
}

#[test]
fn pcm16_decoder_handles_raw_stereo_and_rejects_non_pcm() {
    use hamza_providers::adapters::openai_compat::decode_pcm16;
    // Headerless audio/l16.
    let raw: Vec<u8> = [16384i16, -16384]
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    assert_eq!(decode_pcm16(&raw, 24_000), Some((vec![0.5, -0.5], 24_000)));
    // Stereo WAV is mixed to mono.
    let mut stereo = wav16(48_000, &[16384, 0, -16384, -16384]);
    stereo[22] = 2; // channels
    let (mono, rate) = decode_pcm16(&stereo, 24_000).unwrap();
    assert_eq!((mono, rate), (vec![0.25, -0.5], 48_000));
    // 8-bit WAV is not accepted.
    let mut eight = wav16(8_000, &[0, 0]);
    eight[34] = 8;
    assert_eq!(decode_pcm16(&eight, 24_000), None);
    // A header claiming 1 Hz (or 10 MHz) would make resampling allocate without bound.
    assert_eq!(decode_pcm16(&wav16(1, &[0, 0]), 24_000), None);
    assert_eq!(decode_pcm16(&wav16(10_000_000, &[0, 0]), 24_000), None);
}
