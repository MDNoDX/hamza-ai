//! Scripted provider for tests in this and other crates (agent loop, core). Not registered in
//! the app; it never appears in the UI.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::stream;

use crate::error::{ProviderError, ProviderErrorKind};
use crate::provider::Provider;
use crate::types::{ChatEvent, ChatRequest, ChatStream};

/// One scripted reply: either an error before streaming, or a list of stream items.
#[derive(Debug, Clone)]
pub enum MockTurn {
    Fail(ProviderError),
    Stream(Vec<Result<ChatEvent, ProviderError>>),
}

pub struct MockProvider {
    id: String,
    turns: Mutex<VecDeque<MockTurn>>,
    /// Requests received, for assertions.
    requests: Mutex<Vec<ChatRequest>>,
    /// Delay between streamed items (to test cancellation / progress).
    delay: Duration,
}

impl MockProvider {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            turns: Mutex::new(VecDeque::new()),
            requests: Mutex::new(Vec::new()),
            delay: Duration::ZERO,
        }
    }

    pub fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn push(&self, turn: MockTurn) -> &Self {
        if let Ok(mut t) = self.turns.lock() {
            t.push_back(turn);
        }
        self
    }

    /// Convenience: a successful turn from events (a `Done` is not added automatically).
    pub fn push_events(&self, events: Vec<ChatEvent>) -> &Self {
        self.push(MockTurn::Stream(events.into_iter().map(Ok).collect()))
    }

    pub fn requests(&self) -> Vec<ChatRequest> {
        self.requests.lock().map(|r| r.clone()).unwrap_or_default()
    }
}

#[async_trait]
impl Provider for MockProvider {
    fn id(&self) -> &str {
        &self.id
    }

    async fn chat(&self, req: ChatRequest) -> Result<ChatStream, ProviderError> {
        if let Ok(mut r) = self.requests.lock() {
            r.push(req);
        }
        let turn = self.turns.lock().ok().and_then(|mut t| t.pop_front());
        match turn {
            None => Err(ProviderError::new(
                ProviderErrorKind::BadResponse,
                &self.id,
                "mock: no scripted turn left",
            )),
            Some(MockTurn::Fail(e)) => Err(e),
            Some(MockTurn::Stream(items)) => {
                let delay = self.delay;
                Ok(Box::pin(stream::unfold(
                    items.into_iter(),
                    move |mut it| async move {
                        let next = it.next()?;
                        if !delay.is_zero() {
                            tokio::time::sleep(delay).await;
                        }
                        Some((next, it))
                    },
                )))
            }
        }
    }

    async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        Ok(vec!["mock-model".into()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Message, StopReason};
    use futures_util::StreamExt;

    #[tokio::test]
    async fn replays_scripted_turns_in_order() {
        let p = MockProvider::new("mock");
        p.push_events(vec![
            ChatEvent::TextDelta("Salom".into()),
            ChatEvent::Done {
                stop_reason: StopReason::EndTurn,
            },
        ]);
        let mut s = p
            .chat(ChatRequest::new("m", vec![Message::user("hi")]))
            .await
            .unwrap();
        assert_eq!(
            s.next().await.unwrap().unwrap(),
            ChatEvent::TextDelta("Salom".into())
        );
        assert!(matches!(
            s.next().await.unwrap().unwrap(),
            ChatEvent::Done { .. }
        ));
        assert!(s.next().await.is_none());
        assert_eq!(p.requests().len(), 1);
        assert!(
            p.chat(ChatRequest::new("m", vec![])).await.is_err(),
            "no turns left"
        );
    }
}
