//! Ollama adapter against a wiremock server.

mod common;

use std::time::Duration;

use common::{collect, entry_at, hanging_stream_server, provider_at, text_of};
use futures_util::StreamExt;
use hamza_providers::{
    ChatEvent, ChatRequest, Message, OllamaProvider, ProviderErrorKind, StopReason, ToolSpec,
    Usage, new_http_client,
};
use serde_json::json;
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn ndjson(lines: &[serde_json::Value]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

fn req() -> ChatRequest {
    ChatRequest::new("qwen3:8b", vec![Message::user("Salom")])
}

#[tokio::test]
async fn streams_text_reasoning_and_usage_with_think_false() {
    let server = MockServer::start().await;
    let body = ndjson(&[
        json!({"model":"qwen3:8b","message":{"role":"assistant","content":"","thinking":"hmm"},"done":false}),
        json!({"model":"qwen3:8b","message":{"role":"assistant","content":"Va alaykum"},"done":false}),
        json!({"model":"qwen3:8b","message":{"role":"assistant","content":" assalom"},"done":false}),
        json!({"model":"qwen3:8b","message":{"role":"assistant","content":""},"done":true,"done_reason":"stop","prompt_eval_count":12,"eval_count":5}),
    ]);
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(
            json!({"model":"qwen3:8b","stream":true,"think":false,"keep_alive":"5m"}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "application/x-ndjson"))
        .expect(1)
        .mount(&server)
        .await;
    let p = provider_at("ollama", &server.uri(), None);
    let items = collect(p.chat(req()).await.unwrap()).await;
    assert_eq!(
        items[0].as_ref().unwrap(),
        &ChatEvent::ReasoningDelta("hmm".into())
    );
    assert_eq!(text_of(&items), "Va alaykum assalom");
    let n = items.len();
    assert_eq!(
        items[n - 2].as_ref().unwrap(),
        &ChatEvent::Usage(Usage {
            input_tokens: Some(12),
            output_tokens: Some(5),
            cached_input_tokens: None,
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
async fn tool_calls_get_synthesized_ids() {
    let server = MockServer::start().await;
    let body = ndjson(&[
        json!({"message":{"role":"assistant","content":"","tool_calls":[{"function":{"name":"get_time","arguments":{"tz":"Asia/Tashkent"}}}]},"done":false}),
        json!({"message":{"role":"assistant","content":""},"done":true,"done_reason":"stop","prompt_eval_count":30,"eval_count":9}),
    ]);
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(
            json!({"tools":[{"type":"function","function":{"name":"get_time"}}]}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "application/x-ndjson"))
        .mount(&server)
        .await;
    let mut r = req();
    r.tools.push(ToolSpec {
        name: "get_time".into(),
        description: "time".into(),
        input_schema: json!({"type":"object","properties":{"tz":{"type":"string"}}}),
    });
    let p = provider_at("ollama", &server.uri(), None);
    let items = collect(p.chat(r).await.unwrap()).await;
    let call = items
        .iter()
        .find_map(|i| match i {
            Ok(ChatEvent::ToolCall(c)) => Some(c.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(call.id, "ollama_call_1");
    assert_eq!(call.name, "get_time");
    assert_eq!(call.arguments, json!({"tz":"Asia/Tashkent"}));
    assert!(matches!(
        items.last().unwrap(),
        Ok(ChatEvent::Done {
            stop_reason: StopReason::ToolUse
        })
    ));
}

#[tokio::test]
async fn errors_model_not_found_midstream_and_connection_refused() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(
            ResponseTemplate::new(404)
                .set_body_json(json!({"error":"model \"nope\" not found, try pulling it first"})),
        )
        .mount(&server)
        .await;
    let p = provider_at("ollama", &server.uri(), None);
    let err = p.chat(req()).await.err().unwrap();
    assert_eq!(err.kind, ProviderErrorKind::ModelNotFound);
    assert!(err.message.contains("not found"));

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            ndjson(&[json!({"error":"llama runner process has terminated"})]),
            "application/x-ndjson",
        ))
        .mount(&server)
        .await;
    let p = provider_at("ollama", &server.uri(), None);
    let items = collect(p.chat(req()).await.unwrap()).await;
    assert_eq!(
        items[0].as_ref().unwrap_err().kind,
        ProviderErrorKind::Unavailable
    );

    // Nothing listens on port 9 on loopback.
    let p = provider_at("ollama", "http://127.0.0.1:9", None);
    let err = p.chat(req()).await.err().unwrap();
    assert_eq!(err.kind, ProviderErrorKind::Network);
    assert!(
        err.message.contains("Ollama is not reachable"),
        "{}",
        err.message
    );
}

#[tokio::test]
async fn list_models_loaded_models_and_unload() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "models":[{"name":"qwen3:8b","model":"qwen3:8b","capabilities":["completion","tools","thinking"]}]
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/ps"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "models":[{"name":"qwen3:8b","model":"qwen3:8b","size":6000000000u64,"size_vram":6000000000u64,"expires_at":"2026-12-07T10:00:00Z"}]
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(
            json!({"model":"qwen3:8b","messages":[],"keep_alive":0}),
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"model":"qwen3:8b","done":true,"done_reason":"unload"})),
        )
        .expect(1)
        .mount(&server)
        .await;

    let ollama = OllamaProvider::new(
        entry_at("ollama", &server.uri()),
        new_http_client().unwrap(),
    )
    .with_keep_alive("30s");
    use hamza_providers::Provider;
    assert_eq!(ollama.list_models().await.unwrap(), vec!["qwen3:8b"]);
    let loaded = ollama.loaded_models().await.unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].name, "qwen3:8b");
    assert_eq!(loaded[0].size_vram_bytes, Some(6_000_000_000));
    ollama.unload("qwen3:8b").await.unwrap();
    assert_eq!(ollama.build_body(&req())["keep_alive"], "30s");
}

/// Ollama also lists models that run on ollama.com; they must never count as local.
#[tokio::test]
async fn cloud_models_are_not_listed_as_local_and_get_no_request() {
    use hamza_providers::Provider;
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"models":[
            {"name":"qwen3:8b","model":"qwen3:8b"},
            {"name":"gemma4:cloud","model":"gemma4:cloud"},
            {"name":"gpt-oss:120b-Cloud","model":"gpt-oss:120b-Cloud"},
            {"name":"my-alias:latest","model":"my-alias:latest",
             "remote_model":"gpt-oss:120b","remote_host":"https://ollama.com:443"},
            {"name":"cloud-notes:7b","model":"cloud-notes:7b","remote_host":""}
        ]})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    let ollama = OllamaProvider::new(
        entry_at("ollama", &server.uri()),
        new_http_client().unwrap(),
    );
    assert_eq!(
        ollama.list_models().await.unwrap(),
        vec!["qwen3:8b", "cloud-notes:7b"]
    );
    let mut request = req();
    request.model = "gemma4:cloud".into();
    let Err(e) = ollama.chat(request).await else {
        panic!("a cloud model must be refused");
    };
    assert_eq!(e.kind, ProviderErrorKind::ModelNotFound);
}

#[tokio::test]
async fn a_loaded_model_keeps_its_large_context() {
    use hamza_providers::Provider;
    for (loaded, asked) in [(16_384, 16_384), (8_192, 8_192), (4_096, 8_192)] {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/ps"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "models":[{"name":"qwen3:8b","size":1,"context_length":loaded}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(body_partial_json(json!({"options":{"num_ctx":asked}})))
            .respond_with(ResponseTemplate::new(200).set_body_string("{\"done\":true}\n"))
            .expect(1)
            .mount(&server)
            .await;
        let ollama = OllamaProvider::new(
            entry_at("ollama", &server.uri()),
            new_http_client().unwrap(),
        );
        let request = ChatRequest::new("qwen3:8b", vec![Message::user("salom")]);
        assert!(ollama.chat(request).await.is_ok(), "{loaded}");
    }
}

#[tokio::test]
async fn dropping_the_stream_cancels_the_http_request() {
    let first = format!(
        "{}\n",
        json!({"message":{"role":"assistant","content":"Hi"},"done":false})
    );
    let filler = format!(
        "{}\n",
        json!({"message":{"role":"assistant","content":""},"done":false})
    );
    let (base, disconnected) = hanging_stream_server("application/x-ndjson", first, filler);
    // The server takes one connection; at the smallest context no `/api/ps` check is made.
    let p = OllamaProvider::new(entry_at("ollama", &base), new_http_client().unwrap())
        .with_num_ctx(2_048);
    use hamza_providers::Provider;
    let mut s = p.chat(req()).await.unwrap();
    assert_eq!(
        s.next().await.unwrap().unwrap(),
        ChatEvent::TextDelta("Hi".into())
    );
    drop(s);
    tokio::task::spawn_blocking(move || disconnected.recv_timeout(Duration::from_secs(5)))
        .await
        .unwrap()
        .expect("server did not see the client disconnect");
}
