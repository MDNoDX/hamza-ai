//! In-memory task runtime: cancellation tokens, pause/resume, progress events, timeouts,
//! retries for retry-safe work and the heavy-model lock. Persistence stays in
//! [`crate::TaskStore`]; the host (hamza-core) owns both and keeps them in step.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use thiserror::Error;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, TryAcquireError, broadcast, watch};
use tokio_util::sync::CancellationToken;

use crate::model::{StepStatus, TaskStatus};

/// Progress events for the UI. JSON: `{"event": "task_status", "data": {"taskId": 1, ...}}`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "event",
    content = "data",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum TaskEvent {
    TaskStatus {
        task_id: i64,
        status: TaskStatus,
    },
    StepStatus {
        task_id: i64,
        idx: u32,
        status: StepStatus,
    },
    Progress {
        task_id: i64,
        /// `[0, 1]`.
        progress: f64,
        message: Option<String>,
    },
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RuntimeError {
    #[error("cancelled")]
    Cancelled,
    #[error("task {0} is already registered")]
    AlreadyRegistered(i64),
}

/// Live control handle for one running task. Cheap to clone.
#[derive(Clone)]
pub struct TaskHandle {
    task_id: i64,
    cancel: CancellationToken,
    pause_tx: Arc<watch::Sender<bool>>,
    events: broadcast::Sender<TaskEvent>,
}

impl TaskHandle {
    pub fn task_id(&self) -> i64 {
        self.task_id
    }

    /// The task's cancellation token.
    pub fn token(&self) -> &CancellationToken {
        &self.cancel
    }

    /// A child token for one step: cancelled with the task, cancellable on its own.
    pub fn step_token(&self) -> CancellationToken {
        self.cancel.child_token()
    }

    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    pub fn pause(&self) {
        self.pause_tx.send_replace(true);
    }

    pub fn resume(&self) {
        self.pause_tx.send_replace(false);
    }

    pub fn is_paused(&self) -> bool {
        *self.pause_tx.borrow()
    }

    /// A receiver for the pause flag (`true` = paused), e.g. for `hamza_agent::RunControl`.
    pub fn pause_receiver(&self) -> watch::Receiver<bool> {
        self.pause_tx.subscribe()
    }

    /// Return once the task is not paused; `Err(Cancelled)` if it is cancelled meanwhile.
    pub async fn wait_if_paused(&self) -> Result<(), RuntimeError> {
        let mut rx = self.pause_receiver();
        wait_unpaused(&mut rx, &self.cancel).await
    }

    /// Broadcast an event (ignored when nobody listens).
    pub fn emit(&self, event: TaskEvent) {
        let _ = self.events.send(event);
    }

    pub fn emit_progress(&self, progress: f64, message: Option<String>) {
        self.emit(TaskEvent::Progress {
            task_id: self.task_id,
            progress: progress.clamp(0.0, 1.0),
            message,
        });
    }
}

/// Wait until `pause` is `false`. Returns `Err(Cancelled)` when `cancel` fires first, or when
/// the pause sender is dropped while paused (nobody can resume any more).
pub async fn wait_unpaused(
    pause: &mut watch::Receiver<bool>,
    cancel: &CancellationToken,
) -> Result<(), RuntimeError> {
    loop {
        if cancel.is_cancelled() {
            return Err(RuntimeError::Cancelled);
        }
        if !*pause.borrow_and_update() {
            return Ok(());
        }
        tokio::select! {
            _ = cancel.cancelled() => return Err(RuntimeError::Cancelled),
            changed = pause.changed() => {
                if changed.is_err() {
                    return Err(RuntimeError::Cancelled);
                }
            }
        }
    }
}

/// Registry of live tasks plus the shared event channel and heavy-model lock.
pub struct TaskRuntime {
    events: broadcast::Sender<TaskEvent>,
    handles: Mutex<HashMap<i64, TaskHandle>>,
    heavy: HeavyModelLock,
}

impl TaskRuntime {
    /// `capacity` = broadcast buffer; slow subscribers lose the oldest events (they re-read
    /// state from the store).
    pub fn new(capacity: usize) -> Self {
        let (events, _) = broadcast::channel(capacity.max(1));
        Self {
            events,
            handles: Mutex::new(HashMap::new()),
            heavy: HeavyModelLock::new(),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TaskEvent> {
        self.events.subscribe()
    }

    pub fn emit(&self, event: TaskEvent) {
        let _ = self.events.send(event);
    }

    /// Create the live handle for a task (call after `TaskStore::create`).
    pub fn register(&self, task_id: i64) -> Result<TaskHandle, RuntimeError> {
        self.register_with_parent(task_id, None)
    }

    /// Like [`Self::register`], but the task's token is a child of `parent` (cancelling the
    /// parent task cancels this one).
    pub fn register_with_parent(
        &self,
        task_id: i64,
        parent: Option<&TaskHandle>,
    ) -> Result<TaskHandle, RuntimeError> {
        let mut map = self.lock();
        if map.contains_key(&task_id) {
            return Err(RuntimeError::AlreadyRegistered(task_id));
        }
        let (pause_tx, _) = watch::channel(false);
        let handle = TaskHandle {
            task_id,
            cancel: parent.map_or_else(CancellationToken::new, |p| p.cancel.child_token()),
            pause_tx: Arc::new(pause_tx),
            events: self.events.clone(),
        };
        map.insert(task_id, handle.clone());
        Ok(handle)
    }

    pub fn handle(&self, task_id: i64) -> Option<TaskHandle> {
        self.lock().get(&task_id).cloned()
    }

    /// Cancel a live task. Returns `false` when it is not registered.
    pub fn cancel(&self, task_id: i64) -> bool {
        self.handle(task_id).map(|h| h.cancel()).is_some()
    }

    pub fn set_paused(&self, task_id: i64, paused: bool) -> bool {
        self.handle(task_id)
            .map(|h| if paused { h.pause() } else { h.resume() })
            .is_some()
    }

    /// Forget a finished task.
    pub fn finish(&self, task_id: i64) {
        self.lock().remove(&task_id);
    }

    pub fn live_tasks(&self) -> Vec<i64> {
        let mut ids: Vec<i64> = self.lock().keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// Cancel every live task (app shutdown).
    pub fn cancel_all(&self) {
        for h in self.lock().values() {
            h.cancel();
        }
    }

    pub fn heavy_lock(&self) -> &HeavyModelLock {
        &self.heavy
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, TaskHandle>> {
        // A poisoned map only means another thread panicked mid-insert; the data is still a
        // valid map, so keep going.
        self.handles
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Default for TaskRuntime {
    fn default() -> Self {
        Self::new(256)
    }
}

// ------------------------------------------------------------------ retries & timeouts

/// Backoff policy for retry-safe work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Total attempts including the first (>= 1).
    pub max_attempts: u32,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            initial_backoff: Duration::from_millis(200),
            max_backoff: Duration::from_secs(5),
        }
    }
}

impl RetryPolicy {
    pub fn no_retry() -> Self {
        Self {
            max_attempts: 1,
            ..Self::default()
        }
    }

    /// Backoff before attempt `attempt + 1` (exponential, doubling, capped).
    pub fn backoff(&self, attempt: u32) -> Duration {
        let factor = 1u32
            .checked_shl(attempt.saturating_sub(1))
            .unwrap_or(u32::MAX);
        self.initial_backoff
            .saturating_mul(factor)
            .min(self.max_backoff)
    }
}

/// Why [`run_with_retry`] gave up.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RunError<E> {
    #[error("cancelled")]
    Cancelled,
    #[error("timed out after {attempts} attempt(s)")]
    TimedOut { attempts: u32 },
    #[error("failed after {attempts} attempt(s)")]
    Failed { error: E, attempts: u32 },
}

/// Run `op` with a per-attempt `timeout` under `cancel`. Only when `retry_safe` is true is a
/// failed or timed-out attempt retried (up to `policy.max_attempts`, with backoff). `op`
/// receives the 1-based attempt number. Returns the value and the number of attempts used.
///
/// Cancellation drops the in-flight attempt future immediately.
pub async fn run_with_retry<T, E, F, Fut>(
    policy: RetryPolicy,
    retry_safe: bool,
    timeout: Option<Duration>,
    cancel: &CancellationToken,
    mut op: F,
) -> Result<(T, u32), RunError<E>>
where
    F: FnMut(u32) -> Fut,
    Fut: Future<Output = Result<T, E>>,
{
    let max = if retry_safe {
        policy.max_attempts.max(1)
    } else {
        1
    };
    let mut attempt = 0;
    loop {
        attempt += 1;
        let fut = op(attempt);
        let outcome = tokio::select! {
            _ = cancel.cancelled() => return Err(RunError::Cancelled),
            r = with_timeout(timeout, fut) => r,
        };
        let err = match outcome {
            Some(Ok(v)) => return Ok((v, attempt)),
            Some(Err(e)) => RunError::Failed {
                error: e,
                attempts: attempt,
            },
            None => RunError::TimedOut { attempts: attempt },
        };
        if attempt >= max {
            return Err(err);
        }
        tokio::select! {
            _ = cancel.cancelled() => return Err(RunError::Cancelled),
            _ = tokio::time::sleep(policy.backoff(attempt)) => {}
        }
    }
}

/// `None` on timeout.
async fn with_timeout<F: Future>(timeout: Option<Duration>, fut: F) -> Option<F::Output> {
    match timeout {
        Some(t) => tokio::time::timeout(t, fut).await.ok(),
        None => Some(fut.await),
    }
}

// ------------------------------------------------------------------ heavy-model lock

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LockError {
    #[error("cancelled while waiting for the heavy-model lock")]
    Cancelled,
    #[error("heavy-model lock is held by {0}")]
    Busy(String),
    #[error("heavy-model lock is closed")]
    Closed,
}

/// One GPU/RAM-heavy job at a time (16 GB Mac). Cloning shares the same lock.
#[derive(Clone)]
pub struct HeavyModelLock {
    sem: Arc<Semaphore>,
    holder: Arc<Mutex<Option<String>>>,
}

/// Held while a heavy job runs; dropping it releases the lock.
pub struct HeavyModelPermit {
    _permit: OwnedSemaphorePermit,
    holder: Arc<Mutex<Option<String>>>,
}

impl Drop for HeavyModelPermit {
    fn drop(&mut self) {
        if let Ok(mut h) = self.holder.lock() {
            *h = None;
        }
    }
}

impl HeavyModelLock {
    pub fn new() -> Self {
        Self {
            sem: Arc::new(Semaphore::new(1)),
            holder: Arc::new(Mutex::new(None)),
        }
    }

    /// Wait for the lock; gives up when `cancel` fires.
    pub async fn acquire(
        &self,
        job: &str,
        cancel: &CancellationToken,
    ) -> Result<HeavyModelPermit, LockError> {
        let permit = tokio::select! {
            _ = cancel.cancelled() => return Err(LockError::Cancelled),
            p = self.sem.clone().acquire_owned() => p.map_err(|_| LockError::Closed)?,
        };
        Ok(self.permit(permit, job))
    }

    /// Take the lock only if it is free.
    pub fn try_acquire(&self, job: &str) -> Result<HeavyModelPermit, LockError> {
        match self.sem.clone().try_acquire_owned() {
            Ok(p) => Ok(self.permit(p, job)),
            Err(TryAcquireError::NoPermits) => {
                Err(LockError::Busy(self.holder().unwrap_or_default()))
            }
            Err(TryAcquireError::Closed) => Err(LockError::Closed),
        }
    }

    /// Name of the job holding the lock.
    pub fn holder(&self) -> Option<String> {
        self.holder.lock().ok().and_then(|h| h.clone())
    }

    fn permit(&self, permit: OwnedSemaphorePermit, job: &str) -> HeavyModelPermit {
        if let Ok(mut h) = self.holder.lock() {
            *h = Some(job.to_owned());
        }
        HeavyModelPermit {
            _permit: permit,
            holder: self.holder.clone(),
        }
    }
}

impl Default for HeavyModelLock {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Instant;

    #[test]
    fn events_serialize_for_the_ui() {
        let e = TaskEvent::StepStatus {
            task_id: 3,
            idx: 1,
            status: StepStatus::WaitingApproval,
        };
        assert_eq!(
            serde_json::to_value(&e).unwrap(),
            serde_json::json!({"event": "step_status",
                               "data": {"taskId": 3, "idx": 1, "status": "waiting_approval"}})
        );
    }

    #[tokio::test]
    async fn register_cancel_and_child_tokens() {
        let rt = TaskRuntime::new(16);
        let mut rx = rt.subscribe();
        let parent = rt.register(1).unwrap();
        assert_eq!(
            rt.register(1).err(),
            Some(RuntimeError::AlreadyRegistered(1))
        );
        let child = rt.register_with_parent(2, Some(&parent)).unwrap();
        let step = child.step_token();
        assert_eq!(rt.live_tasks(), vec![1, 2]);
        parent.emit(TaskEvent::TaskStatus {
            task_id: 1,
            status: TaskStatus::Running,
        });
        assert!(matches!(
            rx.recv().await.unwrap(),
            TaskEvent::TaskStatus { task_id: 1, .. }
        ));
        assert!(rt.cancel(1));
        assert!(child.is_cancelled() && step.is_cancelled());
        rt.finish(1);
        assert!(!rt.cancel(1));
        rt.cancel_all();
    }

    #[tokio::test]
    async fn pause_blocks_until_resume_or_cancel() {
        let rt = TaskRuntime::default();
        let h = rt.register(1).unwrap();
        h.wait_if_paused().await.unwrap();
        assert!(rt.set_paused(1, true));
        assert!(h.is_paused());
        let h2 = h.clone();
        let waiter = tokio::spawn(async move { h2.wait_if_paused().await });
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(!waiter.is_finished());
        h.resume();
        waiter.await.unwrap().unwrap();

        h.pause();
        let h3 = h.clone();
        let waiter = tokio::spawn(async move { h3.wait_if_paused().await });
        tokio::time::sleep(Duration::from_millis(20)).await;
        h.cancel();
        assert_eq!(waiter.await.unwrap(), Err(RuntimeError::Cancelled));
    }

    #[tokio::test]
    async fn retry_only_when_retry_safe() {
        let cancel = CancellationToken::new();
        let policy = RetryPolicy {
            max_attempts: 3,
            initial_backoff: Duration::from_millis(1),
            max_backoff: Duration::from_millis(2),
        };
        let calls = AtomicU32::new(0);
        let r: Result<((), u32), _> = run_with_retry(policy, false, None, &cancel, |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            async { Err::<(), _>("boom") }
        })
        .await;
        assert_eq!(
            r,
            Err(RunError::Failed {
                error: "boom",
                attempts: 1
            })
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let r = run_with_retry(policy, true, None, &cancel, |attempt| async move {
            if attempt < 3 {
                Err("flaky")
            } else {
                Ok(attempt)
            }
        })
        .await;
        assert_eq!(r, Ok((3, 3)));
    }

    #[tokio::test]
    async fn attempt_timeout_and_cancellation() {
        let cancel = CancellationToken::new();
        let r: Result<((), u32), RunError<()>> = run_with_retry(
            RetryPolicy::no_retry(),
            true,
            Some(Duration::from_millis(10)),
            &cancel,
            |_| async {
                tokio::time::sleep(Duration::from_secs(10)).await;
                Ok(())
            },
        )
        .await;
        assert_eq!(r, Err(RunError::TimedOut { attempts: 1 }));

        let c2 = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(30)).await;
            c2.cancel();
        });
        let start = Instant::now();
        let r: Result<((), u32), RunError<()>> =
            run_with_retry(RetryPolicy::default(), true, None, &cancel, |_| async {
                tokio::time::sleep(Duration::from_secs(10)).await;
                Ok(())
            })
            .await;
        assert_eq!(r, Err(RunError::Cancelled));
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn backoff_doubles_and_caps() {
        let p = RetryPolicy {
            max_attempts: 10,
            initial_backoff: Duration::from_millis(100),
            max_backoff: Duration::from_millis(500),
        };
        assert_eq!(p.backoff(1), Duration::from_millis(100));
        assert_eq!(p.backoff(2), Duration::from_millis(200));
        assert_eq!(p.backoff(3), Duration::from_millis(400));
        assert_eq!(p.backoff(4), Duration::from_millis(500));
        assert_eq!(p.backoff(60), Duration::from_millis(500));
    }

    #[tokio::test]
    async fn heavy_lock_is_exclusive_and_cancellable() {
        let lock = HeavyModelLock::new();
        let cancel = CancellationToken::new();
        let permit = lock.acquire("whisper", &cancel).await.unwrap();
        assert_eq!(lock.holder().as_deref(), Some("whisper"));
        assert_eq!(
            lock.try_acquire("llm").err(),
            Some(LockError::Busy("whisper".into()))
        );
        let l2 = lock.clone();
        let c2 = cancel.clone();
        let waiter = tokio::spawn(async move { l2.acquire("llm", &c2).await.map(|_| ()) });
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(!waiter.is_finished());
        cancel.cancel();
        assert_eq!(waiter.await.unwrap(), Err(LockError::Cancelled));
        drop(permit);
        assert_eq!(lock.holder(), None);
        let _p = lock.try_acquire("llm").unwrap();
        assert_eq!(lock.holder().as_deref(), Some("llm"));
    }
}
