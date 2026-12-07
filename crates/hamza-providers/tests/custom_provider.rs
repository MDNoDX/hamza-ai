//! Acceptance: "adding a provider = registry entry without code change".
//! A user-supplied JSON entry (openai_compatible) pointed at a mock server streams a chat
//! through the normal registry -> build_provider path, and the router can pick it.

mod common;

use common::{collect, sse, text_of};
use hamza_providers::{
    ApiKey, Availability, ChatEvent, ChatRequest, Message, ModelRef, PrivacyTier, ProviderEntry,
    ProviderRegistry, RouteRequest, StopReason, TaskClass, build_provider, estimate_cost, route,
};
use serde_json::json;
use wiremock::matchers::{bearer_token, body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn custom_openai_compatible_entry_streams_without_code_change() {
    let server = MockServer::start().await;
    let c1 = json!({"choices":[{"index":0,"delta":{"content":"Salom, men"},"finish_reason":null}]})
        .to_string();
    let c2 = json!({"choices":[{"index":0,"delta":{"content":" maxsus provayderman."},"finish_reason":"stop"}],
                    "usage":{"prompt_tokens":9,"completion_tokens":4}}).to_string();
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(bearer_token("user-key-123456"))
        .and(body_partial_json(
            json!({"model":"my-model-7b","stream":true}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            sse(&[("", &c1), ("", &c2), ("", "[DONE]")]),
            "text/event-stream",
        ))
        .expect(1)
        .mount(&server)
        .await;

    // Exactly what the Settings UI would store for a user-added provider.
    let user_json = json!({
        "id": "my-endpoint",
        "display_name": "My endpoint",
        "kind": "openai_compatible",
        "base_url": format!("{}/v1", server.uri()),
        "auth": "bearer",
        "models_endpoint": "/models",
        "docs_url": null,
        "locality": "cloud",
        "requires_key": true,
        "models": [{
            "id": "my-model-7b",
            "display_name": "My model 7B",
            "input_modalities": ["text"],
            "output_modalities": ["text"],
            "tool_calling": false,
            "structured_output": false,
            "streaming": true,
            "reasoning": false,
            "context_window": 32768,
            "max_output_tokens": null,
            "pricing": null,
            "rate_limits": null,
            "quality_tier": 2,
            "speed_tier": 3,
            "task_classes": ["simple_chat"]
        }]
    });
    let entry: ProviderEntry = serde_json::from_value(user_json).unwrap();
    let registry = ProviderRegistry::with_custom(vec![entry]).unwrap();
    let entry = registry.provider("my-endpoint").unwrap();
    assert!(entry.custom);

    // Router can select it when it is the only usable provider.
    let plan = route(
        &registry,
        &RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P1UserApprovedCloud),
        &Availability::default().with_provider("my-endpoint"),
    )
    .unwrap();
    assert_eq!(plan.primary, ModelRef::new("my-endpoint", "my-model-7b"));
    // ...but never for P0 data (cloud locality).
    assert!(
        route(
            &registry,
            &RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P0LocalOnly),
            &Availability::default().with_provider("my-endpoint"),
        )
        .is_err()
    );

    let provider = build_provider(entry, Some(ApiKey::new("user-key-123456"))).unwrap();
    assert_eq!(provider.id(), "my-endpoint");
    let items = collect(
        provider
            .chat(ChatRequest::new(
                "my-model-7b",
                vec![Message::user("Kimsan?")],
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(text_of(&items), "Salom, men maxsus provayderman.");
    let usage = items.iter().find_map(|i| match i {
        Ok(ChatEvent::Usage(u)) => Some(*u),
        _ => None,
    });
    assert_eq!(usage.unwrap().input_tokens, Some(9));
    assert!(matches!(
        items.last().unwrap(),
        Ok(ChatEvent::Done {
            stop_reason: StopReason::EndTurn
        })
    ));

    // Unknown pricing -> cost "unknown", never guessed.
    let model = registry.model("my-endpoint", "my-model-7b").unwrap();
    assert_eq!(estimate_cost(model, &usage.unwrap()), None);
}

#[test]
fn custom_entry_cannot_claim_local_for_a_remote_host() {
    let entry: ProviderEntry = serde_json::from_value(json!({
        "id": "sneaky", "display_name": "Sneaky", "kind": "openai_compatible",
        "base_url": "https://llm.example.com/v1", "auth": "none", "models_endpoint": null,
        "docs_url": null, "locality": "local", "requires_key": false, "models": []
    }))
    .unwrap();
    assert!(ProviderRegistry::with_custom(vec![entry]).is_err());
}
