//! Fallback runner (PHASE_04_PLAN deliverable 2): try the plan's primary, then its fallbacks,
//! on retryable errors that happen **before the first stream event**. Once any event has been
//! produced the stream is handed to the caller as-is: a later error is never "fixed" by
//! switching models (that would mix two answers).
//!
//! A rejected key, blocked account or missing credit (`Auth`, `Billing`) skips the rest of that
//! provider's models and moves to the next provider, i.e. another key.
//!
//! `RateLimited` is retried on the same model with bounded backoff (honouring `retry_after`
//! when it fits the budget), then the next model is tried. Non-retryable errors (auth, invalid
//! request, model not found, bad response, cancelled) stop the run.

use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

use crate::error::{ProviderError, ProviderErrorKind};
use crate::provider::Provider;
use crate::router::{ModelRef, RoutePlan};
use crate::types::{ChatRequest, ChatStream};

/// Retry/backoff limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FallbackPolicy {
    /// Extra attempts on the same model after `RateLimited`.
    pub max_rate_limit_retries: u32,
    /// First backoff when the provider gave no `retry_after`; doubles per retry.
    pub base_backoff: Duration,
    /// Longest single wait. A `retry_after` above this moves on to the next model instead.
    pub max_backoff: Duration,
}

impl Default for FallbackPolicy {
    fn default() -> Self {
        Self {
            max_rate_limit_retries: 2,
            base_backoff: Duration::from_millis(500),
            max_backoff: Duration::from_secs(8),
        }
    }
}

/// One attempt, for the usage ledger. `error_code` is `None` for the attempt that served.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attempt {
    pub provider: String,
    pub model: String,
    pub error_code: Option<String>,
}

/// A successful run: the stream (first event already validated) plus history.
pub struct FallbackOutcome {
    pub stream: ChatStream,
    pub served_by: ModelRef,
    pub attempts: Vec<Attempt>,
    /// Same-model retries after rate limiting.
    pub retries: u32,
}

/// All attempts failed (or a non-retryable error stopped the run).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{last}")]
pub struct FallbackError {
    pub last: ProviderError,
    pub attempts: Vec<Attempt>,
    pub retries: u32,
}

/// Run `template` against the plan's chain. `get_provider` maps a provider id to an adapter
/// (an error there is recorded as an attempt and, if retryable, the next model is tried).
pub async fn run_with_fallback<F>(
    plan: &RoutePlan,
    get_provider: F,
    template: &ChatRequest,
    policy: FallbackPolicy,
) -> Result<FallbackOutcome, FallbackError>
where
    F: Fn(&str) -> Result<Arc<dyn Provider>, ProviderError>,
{
    let mut attempts = Vec::new();
    let mut retries = 0u32;
    let mut last: Option<ProviderError> = None;
    // Providers whose key or account failed in this run.
    let mut dead: Vec<String> = Vec::new();

    for target in plan.chain() {
        if dead.contains(&target.provider) {
            continue;
        }
        let provider = match get_provider(&target.provider) {
            Ok(p) => p,
            Err(e) => {
                attempts.push(attempt(target, Some(&e)));
                if e.switches_provider() {
                    dead.push(target.provider.clone());
                    last = Some(e);
                    continue;
                }
                let stop = !e.is_retryable();
                last = Some(e);
                if stop {
                    break;
                }
                continue;
            }
        };
        let mut rl_retries = 0u32;
        loop {
            let mut req = template.clone();
            req.model = target.model.clone();
            match first_event(provider.as_ref(), req).await {
                Ok(stream) => {
                    attempts.push(attempt(target, None));
                    return Ok(FallbackOutcome {
                        stream,
                        served_by: target.clone(),
                        attempts,
                        retries,
                    });
                }
                Err(e) => {
                    attempts.push(attempt(target, Some(&e)));
                    if let ProviderErrorKind::RateLimited { retry_after } = e.kind
                        && rl_retries < policy.max_rate_limit_retries
                        && let Some(wait) = backoff(&policy, retry_after, rl_retries)
                    {
                        rl_retries += 1;
                        retries += 1;
                        tokio::time::sleep(wait).await;
                        continue;
                    }
                    if e.switches_provider() {
                        dead.push(target.provider.clone());
                        last = Some(e);
                        break; // next provider
                    }
                    if !e.is_retryable() {
                        return Err(FallbackError {
                            last: e,
                            attempts,
                            retries,
                        });
                    }
                    last = Some(e);
                    break; // next model
                }
            }
        }
    }
    Err(FallbackError {
        last: last.unwrap_or_else(no_model_error),
        attempts,
        retries,
    })
}

fn no_model_error() -> ProviderError {
    ProviderError::new(
        ProviderErrorKind::Unavailable,
        "router",
        "no model in the route plan could be used",
    )
}

fn attempt(target: &ModelRef, err: Option<&ProviderError>) -> Attempt {
    Attempt {
        provider: target.provider.clone(),
        model: target.model.clone(),
        error_code: err.map(|e| e.code().to_string()),
    }
}

fn backoff(policy: &FallbackPolicy, retry_after: Option<Duration>, n: u32) -> Option<Duration> {
    match retry_after {
        Some(d) if d > policy.max_backoff => None,
        Some(d) => Some(d),
        None => {
            let factor = 1u32.checked_shl(n).unwrap_or(u32::MAX);
            Some(
                policy
                    .base_backoff
                    .saturating_mul(factor)
                    .min(policy.max_backoff),
            )
        }
    }
}

/// Start a chat and wait for its first item. An `Err` first item counts as a failure before
/// any output; an `Ok` first item is put back in front of the stream.
async fn first_event(
    provider: &dyn Provider,
    req: ChatRequest,
) -> Result<ChatStream, ProviderError> {
    let mut stream = provider.chat(req).await?;
    match stream.next().await {
        Some(Ok(ev)) => Ok(Box::pin(
            futures_util::stream::once(async move { Ok(ev) }).chain(stream),
        )),
        Some(Err(e)) => Err(e),
        None => Err(ProviderError::new(
            ProviderErrorKind::BadResponse,
            provider.id(),
            "the provider returned an empty stream",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::{MockProvider, MockTurn};
    use crate::types::{ChatEvent, Message, StopReason};
    use std::collections::HashMap;

    fn plan(chain: &[(&str, &str)]) -> RoutePlan {
        let mut it = chain.iter().map(|(p, m)| ModelRef::new(*p, *m));
        RoutePlan {
            primary: it.next().unwrap(),
            fallbacks: it.collect(),
            reason: "test".into(),
        }
    }

    fn ok_turn(text: &str) -> Vec<ChatEvent> {
        vec![
            ChatEvent::TextDelta(text.into()),
            ChatEvent::Done {
                stop_reason: StopReason::EndTurn,
            },
        ]
    }

    fn err(kind: ProviderErrorKind, p: &str) -> ProviderError {
        ProviderError::new(kind, p, "x")
    }

    fn providers(list: Vec<Arc<MockProvider>>) -> HashMap<String, Arc<MockProvider>> {
        list.into_iter().map(|p| (p.id().to_string(), p)).collect()
    }

    fn getter(
        map: &HashMap<String, Arc<MockProvider>>,
    ) -> impl Fn(&str) -> Result<Arc<dyn Provider>, ProviderError> + '_ {
        move |id| {
            map.get(id)
                .map(|p| p.clone() as Arc<dyn Provider>)
                .ok_or_else(|| err(ProviderErrorKind::Auth, id))
        }
    }

    async fn collect_text(mut s: ChatStream) -> String {
        let mut out = String::new();
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::TextDelta(t)) = ev {
                out.push_str(&t);
            }
        }
        out
    }

    fn template() -> ChatRequest {
        ChatRequest::new("ignored", vec![Message::user("salom")])
    }

    #[tokio::test]
    async fn primary_success() {
        let a = Arc::new(MockProvider::new("a"));
        a.push_events(ok_turn("hi"));
        let map = providers(vec![a.clone()]);
        let out = run_with_fallback(
            &plan(&[("a", "m1")]),
            getter(&map),
            &template(),
            FallbackPolicy::default(),
        )
        .await
        .unwrap();
        assert_eq!(out.served_by, ModelRef::new("a", "m1"));
        assert_eq!(out.attempts.len(), 1);
        assert_eq!(out.attempts[0].error_code, None);
        assert_eq!(
            a.requests()[0].model,
            "m1",
            "model from the plan is applied"
        );
        assert_eq!(collect_text(out.stream).await, "hi");
    }

    #[tokio::test]
    async fn falls_back_on_unavailable_and_network_before_output() {
        let a = Arc::new(MockProvider::new("a"));
        a.push(MockTurn::Fail(err(ProviderErrorKind::Unavailable, "a")));
        let b = Arc::new(MockProvider::new("b"));
        // error as the first stream item also counts as "before output"
        b.push(MockTurn::Stream(vec![Err(err(
            ProviderErrorKind::Network,
            "b",
        ))]));
        let c = Arc::new(MockProvider::new("c"));
        c.push_events(ok_turn("from c"));
        let map = providers(vec![a, b, c]);
        let out = run_with_fallback(
            &plan(&[("a", "m"), ("b", "m"), ("c", "m")]),
            getter(&map),
            &template(),
            FallbackPolicy::default(),
        )
        .await
        .unwrap();
        assert_eq!(out.served_by.provider, "c");
        let codes: Vec<_> = out.attempts.iter().map(|a| a.error_code.clone()).collect();
        assert_eq!(
            codes,
            vec![
                Some("provider_unavailable".into()),
                Some("network".into()),
                None
            ]
        );
        assert_eq!(collect_text(out.stream).await, "from c");
    }

    #[tokio::test]
    async fn never_switches_after_output_started() {
        let a = Arc::new(MockProvider::new("a"));
        a.push(MockTurn::Stream(vec![
            Ok(ChatEvent::TextDelta("partial".into())),
            Err(err(ProviderErrorKind::Network, "a")),
        ]));
        let b = Arc::new(MockProvider::new("b"));
        b.push_events(ok_turn("other"));
        let map = providers(vec![a, b.clone()]);
        let out = run_with_fallback(
            &plan(&[("a", "m"), ("b", "m")]),
            getter(&map),
            &template(),
            FallbackPolicy::default(),
        )
        .await
        .unwrap();
        assert_eq!(out.served_by.provider, "a");
        let mut s = out.stream;
        assert_eq!(
            s.next().await.unwrap().unwrap(),
            ChatEvent::TextDelta("partial".into())
        );
        assert!(
            s.next().await.unwrap().is_err(),
            "mid-stream error is passed through"
        );
        assert!(b.requests().is_empty(), "fallback never called");
    }

    #[tokio::test]
    async fn non_retryable_stops_immediately() {
        for kind in [
            ProviderErrorKind::InvalidRequest,
            ProviderErrorKind::Cancelled,
        ] {
            let a = Arc::new(MockProvider::new("a"));
            a.push(MockTurn::Fail(err(kind.clone(), "a")));
            let b = Arc::new(MockProvider::new("b"));
            b.push_events(ok_turn("never"));
            let map = providers(vec![a, b.clone()]);
            let e = run_with_fallback(
                &plan(&[("a", "m"), ("b", "m")]),
                getter(&map),
                &template(),
                FallbackPolicy::default(),
            )
            .await
            .err()
            .unwrap();
            assert_eq!(e.last.kind, kind);
            assert_eq!(e.attempts.len(), 1);
            assert!(b.requests().is_empty());
        }
    }

    #[tokio::test]
    async fn a_rejected_key_or_empty_account_moves_to_another_provider() {
        for kind in [ProviderErrorKind::Auth, ProviderErrorKind::Billing] {
            let a = Arc::new(MockProvider::new("a"));
            a.push(MockTurn::Fail(err(kind.clone(), "a")));
            a.push_events(ok_turn("never: same dead key"));
            let b = Arc::new(MockProvider::new("b"));
            b.push_events(ok_turn("hi"));
            let map = providers(vec![a.clone(), b.clone()]);
            let out = run_with_fallback(
                &plan(&[("a", "m1"), ("a", "m2"), ("b", "m")]),
                getter(&map),
                &template(),
                FallbackPolicy::default(),
            )
            .await
            .ok()
            .unwrap();
            assert_eq!(out.served_by.provider, "b");
            assert_eq!(out.attempts.len(), 2, "a's second model is skipped");
            assert_eq!(a.requests().len(), 1);
            assert_eq!(
                out.attempts[0].error_code.as_deref(),
                Some(ProviderError::new(kind, "a", "").code())
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn rate_limit_retries_same_model_with_backoff_then_falls_back() {
        let a = Arc::new(MockProvider::new("a"));
        for _ in 0..3 {
            a.push(MockTurn::Fail(err(
                ProviderErrorKind::RateLimited {
                    retry_after: Some(Duration::from_secs(1)),
                },
                "a",
            )));
        }
        let b = Arc::new(MockProvider::new("b"));
        b.push_events(ok_turn("b"));
        let map = providers(vec![a.clone(), b]);
        let started = tokio::time::Instant::now();
        let out = run_with_fallback(
            &plan(&[("a", "m"), ("b", "m")]),
            getter(&map),
            &template(),
            FallbackPolicy::default(),
        )
        .await
        .unwrap();
        assert_eq!(out.served_by.provider, "b");
        assert_eq!(out.retries, 2);
        assert_eq!(a.requests().len(), 3);
        assert_eq!(out.attempts.len(), 4);
        assert!(started.elapsed() >= Duration::from_secs(2));
    }

    #[tokio::test(start_paused = true)]
    async fn rate_limit_then_success_on_same_model() {
        let a = Arc::new(MockProvider::new("a"));
        a.push(MockTurn::Fail(err(
            ProviderErrorKind::RateLimited { retry_after: None },
            "a",
        )));
        a.push_events(ok_turn("ok"));
        let map = providers(vec![a]);
        let out = run_with_fallback(
            &plan(&[("a", "m")]),
            getter(&map),
            &template(),
            FallbackPolicy::default(),
        )
        .await
        .unwrap();
        assert_eq!(out.retries, 1);
        assert_eq!(out.served_by.provider, "a");
        assert_eq!(out.attempts[0].error_code.as_deref(), Some("rate_limited"));
    }

    #[tokio::test(start_paused = true)]
    async fn long_retry_after_skips_to_next_model_without_waiting() {
        let a = Arc::new(MockProvider::new("a"));
        a.push(MockTurn::Fail(err(
            ProviderErrorKind::RateLimited {
                retry_after: Some(Duration::from_secs(120)),
            },
            "a",
        )));
        let b = Arc::new(MockProvider::new("b"));
        b.push_events(ok_turn("b"));
        let map = providers(vec![a, b]);
        let started = tokio::time::Instant::now();
        let out = run_with_fallback(
            &plan(&[("a", "m"), ("b", "m")]),
            getter(&map),
            &template(),
            FallbackPolicy::default(),
        )
        .await
        .unwrap();
        assert_eq!(out.retries, 0);
        assert_eq!(out.served_by.provider, "b");
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[tokio::test]
    async fn all_fail_returns_history() {
        let a = Arc::new(MockProvider::new("a"));
        a.push(MockTurn::Fail(err(ProviderErrorKind::Timeout, "a")));
        let b = Arc::new(MockProvider::new("b"));
        b.push(MockTurn::Stream(vec![])); // empty stream = bad response, not retryable
        let map = providers(vec![a, b]);
        let e = run_with_fallback(
            &plan(&[("a", "m"), ("b", "m")]),
            getter(&map),
            &template(),
            FallbackPolicy::default(),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(e.attempts.len(), 2);
        assert_eq!(e.last.kind, ProviderErrorKind::BadResponse);
    }

    #[test]
    fn backoff_is_bounded() {
        let p = FallbackPolicy::default();
        assert_eq!(backoff(&p, None, 0), Some(Duration::from_millis(500)));
        assert_eq!(backoff(&p, None, 1), Some(Duration::from_secs(1)));
        assert_eq!(backoff(&p, None, 40), Some(p.max_backoff));
        assert_eq!(backoff(&p, Some(Duration::from_secs(60)), 0), None);
    }
}
