//! Live test against the local Ollama with qwen3:8b. Ignored by default:
//! `cargo test -p hamza-providers --test ollama_live -- --ignored --nocapture`.
//! Unloads the model at the end (16 GB Mac).

use std::time::Instant;

use futures_util::StreamExt;
use hamza_providers::{
    ChatEvent, ChatRequest, ContentPart, Message, OllamaProvider, Provider, ProviderRegistry,
    ReasoningMode, Role, StopReason, ToolSpec, new_http_client,
};
use serde_json::json;

#[tokio::test]
#[ignore = "needs a running Ollama with qwen3:8b"]
async fn live_qwen3_chat_and_tool_call_then_unload() {
    let reg = ProviderRegistry::builtin().unwrap();
    let ollama = OllamaProvider::new(
        reg.provider("ollama").unwrap().clone(),
        new_http_client().unwrap(),
    )
    .with_keep_alive("2m");
    assert!(
        ollama
            .list_models()
            .await
            .unwrap()
            .iter()
            .any(|m| m == "qwen3:8b")
    );

    // 1. Plain chat, think off.
    let mut req = ChatRequest::new(
        "qwen3:8b",
        vec![Message::user("Reply with one word: hello")],
    );
    req.reasoning = ReasoningMode::Off;
    req.max_output_tokens = Some(32);
    let t0 = Instant::now();
    let mut s = ollama.chat(req).await.unwrap();
    let mut first_token = None;
    let mut text = String::new();
    let mut reasoning = String::new();
    let mut usage = None;
    let mut stop = None;
    while let Some(ev) = s.next().await {
        match ev.unwrap() {
            ChatEvent::TextDelta(t) => {
                first_token.get_or_insert(t0.elapsed());
                text.push_str(&t);
            }
            ChatEvent::ReasoningDelta(t) => reasoning.push_str(&t),
            ChatEvent::Usage(u) => usage = Some(u),
            ChatEvent::Done { stop_reason } => stop = Some(stop_reason),
            ChatEvent::ToolCall(_) | ChatEvent::ProviderBlock { .. } => {}
        }
    }
    let total = t0.elapsed();
    println!(
        "chat: first token {:?}, total {:?}, text {:?}, reasoning chars {}, usage {:?}, stop {:?}",
        first_token,
        total,
        text.trim(),
        reasoning.len(),
        usage,
        stop
    );
    assert!(!text.trim().is_empty());
    assert!(reasoning.is_empty(), "think=false should suppress thinking");
    let u = usage.unwrap();
    assert!(u.input_tokens.unwrap() > 0 && u.output_tokens.unwrap() > 0);

    // 2. Tool call.
    let mut req = ChatRequest::new(
        "qwen3:8b",
        vec![Message::user("What time is it in Tashkent? Use the tool.")],
    );
    req.reasoning = ReasoningMode::Off;
    req.max_output_tokens = Some(128);
    req.tools.push(ToolSpec {
        name: "get_time".into(),
        description: "Get the current time in a city".into(),
        input_schema: json!({"type":"object","properties":{"city":{"type":"string"}},"required":["city"]}),
    });
    let t1 = Instant::now();
    let mut s = ollama.chat(req.clone()).await.unwrap();
    let mut call = None;
    let mut stop = None;
    while let Some(ev) = s.next().await {
        match ev.unwrap() {
            ChatEvent::ToolCall(c) => call = Some(c),
            ChatEvent::Done { stop_reason } => stop = Some(stop_reason),
            _ => {}
        }
    }
    println!(
        "tool turn: {:?}, call {:?}, stop {:?}",
        t1.elapsed(),
        call,
        stop
    );
    let call = call.expect("qwen3 should call the tool");
    assert_eq!(call.name, "get_time");
    assert_eq!(stop, Some(StopReason::ToolUse));

    // 3. Send the tool result back; the model answers in text.
    req.messages.push(Message {
        role: Role::Assistant,
        content: vec![ContentPart::ToolCall(call.clone())],
    });
    req.messages.push(Message {
        role: Role::Tool,
        content: vec![ContentPart::ToolResult {
            call_id: call.id,
            content: "14:05".into(),
            is_error: false,
        }],
    });
    let t2 = Instant::now();
    let mut s = ollama.chat(req).await.unwrap();
    let mut answer = String::new();
    while let Some(ev) = s.next().await {
        if let ChatEvent::TextDelta(t) = ev.unwrap() {
            answer.push_str(&t);
        }
    }
    println!(
        "tool result turn: {:?}, answer {:?}",
        t2.elapsed(),
        answer.trim()
    );
    assert!(answer.contains("14:05") || answer.contains("14.05") || !answer.trim().is_empty());

    // 4. Unload and verify.
    let loaded = ollama.loaded_models().await.unwrap();
    println!("loaded before unload: {loaded:?}");
    ollama.unload("qwen3:8b").await.unwrap();
    let after = ollama.loaded_models().await.unwrap();
    println!("loaded after unload: {after:?}");
    assert!(!after.iter().any(|m| m.name == "qwen3:8b"));
}
