//! SQLite persistence for tasks, task dependencies and plan steps (schema: migration 0002).

use std::collections::{HashMap, HashSet, VecDeque};

use hamza_db::now_unix;
use hamza_db::rusqlite::{self, Connection, OptionalExtension, Row, params};
use thiserror::Error;

use crate::model::{
    NewStep, NewTask, RISK_NAMES, RecoveryReport, Step, StepStatus, Task, TaskErrorInfo, TaskStatus,
};

/// Errors from [`TaskStore`]. Messages never contain payloads or tool output.
#[derive(Debug, Error)]
pub enum TaskStoreError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("task {0} not found")]
    TaskNotFound(i64),
    #[error("step {idx} of task {task_id} not found")]
    StepNotFound { task_id: i64, idx: u32 },
    #[error("illegal task transition {from} -> {to} for task {task_id}")]
    IllegalTaskTransition {
        task_id: i64,
        from: &'static str,
        to: &'static str,
    },
    #[error("illegal step transition {from} -> {to} for step {idx} of task {task_id}")]
    IllegalStepTransition {
        task_id: i64,
        idx: u32,
        from: &'static str,
        to: &'static str,
    },
    #[error("dependency {task_id} -> {depends_on} would create a cycle")]
    DependencyCycle { task_id: i64, depends_on: i64 },
    #[error("invalid plan: {0}")]
    InvalidPlan(String),
    #[error("invalid value: {0}")]
    InvalidValue(String),
    #[error("corrupt row: {0}")]
    Corrupt(String),
}

impl TaskStoreError {
    /// Stable machine-readable class.
    pub fn code(&self) -> &'static str {
        match self {
            TaskStoreError::InvalidPlan(_) | TaskStoreError::DependencyCycle { .. } => {
                "invalid_plan"
            }
            _ => "internal",
        }
    }
}

pub type Result<T> = std::result::Result<T, TaskStoreError>;

/// Stateless task store over a borrowed connection (like `hamza_audit::AuditLog`). The caller
/// owns the connection and its locking.
pub struct TaskStore<'c> {
    conn: &'c Connection,
}

const TASK_COLUMNS: &str = "id, parent_id, kind, title, status, priority, payload, progress, \
     error, attempts, max_attempts, timeout_ms, created_at, updated_at, started_at, finished_at";

const STEP_COLUMNS: &str = "id, task_id, idx, title, tool, inputs, risk, depends_on, status, \
     retry_safe, attempts, output, error, started_at, finished_at";

impl<'c> TaskStore<'c> {
    pub fn new(conn: &'c Connection) -> Self {
        Self { conn }
    }

    // ---------------------------------------------------------------- tasks

    /// Insert a task in `queued` state and return its id.
    pub fn create(&self, task: &NewTask) -> Result<i64> {
        if task.kind.trim().is_empty() {
            return Err(TaskStoreError::InvalidValue("task kind is empty".into()));
        }
        if task.max_attempts == 0 {
            return Err(TaskStoreError::InvalidValue(
                "max_attempts must be >= 1".into(),
            ));
        }
        if let Some(parent) = task.parent_id {
            self.require_task(parent)?;
        }
        let timeout = task.timeout_ms.map(to_i64).transpose()?;
        let now = now_unix();
        self.conn.execute(
            "INSERT INTO tasks (parent_id, kind, title, status, priority, payload, max_attempts,
                                timeout_ms, created_at, updated_at)
             VALUES (?1, ?2, ?3, 'queued', ?4, ?5, ?6, ?7, ?8, ?8)",
            params![
                task.parent_id,
                task.kind,
                task.title,
                task.priority,
                serde_json::to_string(&task.payload)?,
                i64::from(task.max_attempts),
                timeout,
                now
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn get(&self, id: i64) -> Result<Option<Task>> {
        self.conn
            .query_row(
                &format!("SELECT {TASK_COLUMNS} FROM tasks WHERE id = ?1"),
                [id],
                raw_task,
            )
            .optional()?
            .map(RawTask::into_task)
            .transpose()
    }

    /// Tasks ordered by priority (high first) then id; optionally filtered by status.
    pub fn list(&self, status: Option<TaskStatus>, limit: u32) -> Result<Vec<Task>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {TASK_COLUMNS} FROM tasks
             WHERE (?1 IS NULL OR status = ?1)
             ORDER BY priority DESC, id LIMIT ?2"
        ))?;
        let rows = stmt.query_map(
            params![status.map(TaskStatus::as_str), i64::from(limit)],
            raw_task,
        )?;
        rows.map(|r| r.map_err(TaskStoreError::from)?.into_task())
            .collect()
    }

    /// Most recently created tasks first (for history views, not scheduling).
    pub fn recent(&self, limit: u32) -> Result<Vec<Task>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {TASK_COLUMNS} FROM tasks ORDER BY id DESC LIMIT ?1"
        ))?;
        let rows = stmt.query_map([i64::from(limit)], raw_task)?;
        rows.map(|r| r.map_err(TaskStoreError::from)?.into_task())
            .collect()
    }

    /// Children of a task (subagents, sub-plans).
    pub fn children(&self, parent_id: i64) -> Result<Vec<Task>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {TASK_COLUMNS} FROM tasks WHERE parent_id = ?1 ORDER BY id"
        ))?;
        let rows = stmt.query_map([parent_id], raw_task)?;
        rows.map(|r| r.map_err(TaskStoreError::from)?.into_task())
            .collect()
    }

    /// Move a task to `next`, enforcing [`TaskStatus::can_transition_to`]. `error` is stored for
    /// `failed`/`cancelled` (and cleared otherwise). Sets `started_at` on the first `running` and
    /// `finished_at` on terminal states.
    pub fn set_status(
        &self,
        id: i64,
        next: TaskStatus,
        error: Option<&TaskErrorInfo>,
    ) -> Result<()> {
        let current = self.require_task(id)?.status;
        if !current.can_transition_to(next) {
            return Err(TaskStoreError::IllegalTaskTransition {
                task_id: id,
                from: current.as_str(),
                to: next.as_str(),
            });
        }
        let error_json = match (next, error) {
            (TaskStatus::Failed | TaskStatus::Cancelled, Some(e)) => {
                Some(serde_json::to_string(e)?)
            }
            _ => None,
        };
        let now = now_unix();
        let started = next == TaskStatus::Running;
        let finished = next.is_terminal();
        self.conn.execute(
            "UPDATE tasks SET status = ?2, error = ?3, updated_at = ?4,
                    started_at = CASE WHEN ?5 AND started_at IS NULL THEN ?4 ELSE started_at END,
                    finished_at = CASE WHEN ?6 THEN ?4 ELSE finished_at END,
                    progress = CASE WHEN ?2 = 'succeeded' THEN 1.0 ELSE progress END
             WHERE id = ?1",
            params![id, next.as_str(), error_json, now, started, finished],
        )?;
        Ok(())
    }

    /// Progress in `[0, 1]`.
    pub fn set_progress(&self, id: i64, progress: f64) -> Result<()> {
        if !(0.0..=1.0).contains(&progress) || progress.is_nan() {
            return Err(TaskStoreError::InvalidValue(format!(
                "progress {progress} not in [0, 1]"
            )));
        }
        let n = self.conn.execute(
            "UPDATE tasks SET progress = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, progress, now_unix()],
        )?;
        if n == 0 {
            return Err(TaskStoreError::TaskNotFound(id));
        }
        Ok(())
    }

    /// Count one more attempt; returns the new count.
    pub fn increment_attempts(&self, id: i64) -> Result<u32> {
        let n = self.conn.execute(
            "UPDATE tasks SET attempts = attempts + 1, updated_at = ?2 WHERE id = ?1",
            params![id, now_unix()],
        )?;
        if n == 0 {
            return Err(TaskStoreError::TaskNotFound(id));
        }
        Ok(self.require_task(id)?.attempts)
    }

    /// Highest-priority queued task whose dependencies have all succeeded.
    pub fn next_queued(&self) -> Result<Option<Task>> {
        let id: Option<i64> = self
            .conn
            .query_row(
                "SELECT t.id FROM tasks t
                 WHERE t.status = 'queued'
                   AND NOT EXISTS (SELECT 1 FROM task_deps d JOIN tasks p ON p.id = d.depends_on
                                   WHERE d.task_id = t.id AND p.status <> 'succeeded')
                 ORDER BY t.priority DESC, t.id LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        id.map(|id| self.require_task(id)).transpose()
    }

    // ---------------------------------------------------------------- deps

    /// Record that `task_id` depends on `depends_on`. Rejects self-dependencies and cycles.
    /// Adding an existing edge is a no-op.
    pub fn add_dependency(&self, task_id: i64, depends_on: i64) -> Result<()> {
        self.require_task(task_id)?;
        self.require_task(depends_on)?;
        if task_id == depends_on || self.reaches(depends_on, task_id)? {
            return Err(TaskStoreError::DependencyCycle {
                task_id,
                depends_on,
            });
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO task_deps (task_id, depends_on) VALUES (?1, ?2)",
            params![task_id, depends_on],
        )?;
        Ok(())
    }

    pub fn dependencies(&self, task_id: i64) -> Result<Vec<i64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT depends_on FROM task_deps WHERE task_id = ?1 ORDER BY depends_on")?;
        let rows = stmt.query_map([task_id], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// True when every dependency of `task_id` has succeeded.
    pub fn dependencies_met(&self, task_id: i64) -> Result<bool> {
        let unmet: i64 = self.conn.query_row(
            "SELECT count(*) FROM task_deps d JOIN tasks p ON p.id = d.depends_on
             WHERE d.task_id = ?1 AND p.status <> 'succeeded'",
            [task_id],
            |r| r.get(0),
        )?;
        Ok(unmet == 0)
    }

    /// Is `to` reachable from `from` following "depends on" edges?
    fn reaches(&self, from: i64, to: i64) -> Result<bool> {
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([from]);
        while let Some(node) = queue.pop_front() {
            if node == to {
                return Ok(true);
            }
            if seen.insert(node) {
                queue.extend(self.dependencies(node)?);
            }
        }
        Ok(false)
    }

    // ---------------------------------------------------------------- plans

    /// Validate a plan (non-empty, known risk names, dependency indexes in range, no self or
    /// duplicate dependencies, acyclic) and persist it as `task_steps` in one transaction. All
    /// steps start `pending`. A task can hold only one plan.
    pub fn save_plan(&self, task_id: i64, steps: &[NewStep]) -> Result<()> {
        self.require_task(task_id)?;
        validate_plan(steps)?;
        let existing: i64 = self.conn.query_row(
            "SELECT count(*) FROM task_steps WHERE task_id = ?1",
            [task_id],
            |r| r.get(0),
        )?;
        if existing > 0 {
            return Err(TaskStoreError::InvalidPlan(format!(
                "task {task_id} already has a plan"
            )));
        }
        let tx = self.conn.unchecked_transaction()?;
        for (idx, step) in steps.iter().enumerate() {
            tx.execute(
                "INSERT INTO task_steps (task_id, idx, title, tool, inputs, risk, depends_on,
                                         status, retry_safe)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', ?8)",
                params![
                    task_id,
                    to_i64(idx as u64)?,
                    step.title,
                    step.tool,
                    serde_json::to_string(&step.inputs)?,
                    step.risk,
                    serde_json::to_string(&step.depends_on)?,
                    step.retry_safe
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// All steps of a task in `idx` order.
    pub fn steps(&self, task_id: i64) -> Result<Vec<Step>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {STEP_COLUMNS} FROM task_steps WHERE task_id = ?1 ORDER BY idx"
        ))?;
        let rows = stmt.query_map([task_id], raw_step)?;
        rows.map(|r| r.map_err(TaskStoreError::from)?.into_step())
            .collect()
    }

    pub fn step(&self, task_id: i64, idx: u32) -> Result<Step> {
        self.conn
            .query_row(
                &format!("SELECT {STEP_COLUMNS} FROM task_steps WHERE task_id = ?1 AND idx = ?2"),
                params![task_id, i64::from(idx)],
                raw_step,
            )
            .optional()?
            .ok_or(TaskStoreError::StepNotFound { task_id, idx })?
            .into_step()
    }

    /// Move a step to `next`, enforcing [`StepStatus::can_transition_to`]. The first
    /// entry into `running` counts one attempt and sets `started_at` (returning from
    /// `waiting_approval` does not; retries are added with [`Self::add_step_attempts`]); terminal
    /// states set
    /// `finished_at`. `output` is stored on `succeeded`, `error` on `failed`/`cancelled`/
    /// `skipped`. Both must already be redacted.
    pub fn set_step_status(
        &self,
        task_id: i64,
        idx: u32,
        next: StepStatus,
        output: Option<&serde_json::Value>,
        error: Option<&TaskErrorInfo>,
    ) -> Result<()> {
        let current = self.step(task_id, idx)?.status;
        if !current.can_transition_to(next) {
            return Err(TaskStoreError::IllegalStepTransition {
                task_id,
                idx,
                from: current.as_str(),
                to: next.as_str(),
            });
        }
        let output_json = match (next, output) {
            (StepStatus::Succeeded, Some(o)) => Some(serde_json::to_string(o)?),
            _ => None,
        };
        let error_json = match (next, error) {
            (StepStatus::Failed | StepStatus::Cancelled | StepStatus::Skipped, Some(e)) => {
                Some(serde_json::to_string(e)?)
            }
            _ => None,
        };
        let now = now_unix();
        let running = next == StepStatus::Running;
        self.conn.execute(
            "UPDATE task_steps SET status = ?3,
                    output = COALESCE(?4, output),
                    error = ?5,
                    attempts = attempts + CASE WHEN ?6 AND started_at IS NULL THEN 1 ELSE 0 END,
                    started_at = CASE WHEN ?6 AND started_at IS NULL THEN ?7 ELSE started_at END,
                    finished_at = CASE WHEN ?8 THEN ?7 ELSE finished_at END
             WHERE task_id = ?1 AND idx = ?2",
            params![
                task_id,
                i64::from(idx),
                next.as_str(),
                output_json,
                error_json,
                running,
                now,
                next.is_terminal()
            ],
        )?;
        Ok(())
    }

    /// Record extra attempts made inside one `running` phase (retries of a retry-safe step).
    pub fn add_step_attempts(&self, task_id: i64, idx: u32, extra: u32) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE task_steps SET attempts = attempts + ?3 WHERE task_id = ?1 AND idx = ?2",
            params![task_id, i64::from(idx), i64::from(extra)],
        )?;
        if n == 0 {
            return Err(TaskStoreError::StepNotFound { task_id, idx });
        }
        Ok(())
    }

    /// Pending steps whose dependencies have all succeeded, in `idx` order.
    pub fn next_ready_steps(&self, task_id: i64) -> Result<Vec<Step>> {
        let steps = self.steps(task_id)?;
        let status: HashMap<u32, StepStatus> = steps.iter().map(|s| (s.idx, s.status)).collect();
        Ok(steps
            .into_iter()
            .filter(|s| {
                s.status == StepStatus::Pending
                    && s.depends_on
                        .iter()
                        .all(|d| status.get(d) == Some(&StepStatus::Succeeded))
            })
            .collect())
    }

    /// Mark every pending step that (transitively) depends on `idx` as `skipped` with `error`.
    /// Returns the skipped indexes in ascending order.
    pub fn skip_dependents(
        &self,
        task_id: i64,
        idx: u32,
        error: &TaskErrorInfo,
    ) -> Result<Vec<u32>> {
        let steps = self.steps(task_id)?;
        let deps: Vec<(u32, Vec<u32>)> = steps
            .iter()
            .map(|s| (s.idx, s.depends_on.clone()))
            .collect();
        let mut skipped = Vec::new();
        for dependent in dependents_of(&deps, idx) {
            if steps
                .iter()
                .any(|s| s.idx == dependent && s.status == StepStatus::Pending)
            {
                self.set_step_status(task_id, dependent, StepStatus::Skipped, None, Some(error))?;
                skipped.push(dependent);
            }
        }
        Ok(skipped)
    }

    // ---------------------------------------------------------------- recovery

    /// Startup recovery. Tasks left `running`, `waiting_approval` or `paused` by a previous
    /// process have lost their in-memory execution context (cancellation token, pending
    /// approval, conversation state), so they cannot be resumed safely: they become `failed`
    /// with code `interrupted`. Their running / waiting steps become `failed` (`interrupted`)
    /// and their pending steps `skipped`. `queued` tasks are left alone (nothing started).
    pub fn recover_interrupted(&self) -> Result<RecoveryReport> {
        let error = TaskErrorInfo::new(
            "interrupted",
            "HAMZA was closed while this task was running",
        );
        let error_json = serde_json::to_string(&error)?;
        let now = now_unix();
        let tx = self.conn.unchecked_transaction()?;
        let ids: Vec<i64> = {
            let mut stmt = tx.prepare(
                "SELECT id FROM tasks WHERE status IN ('running', 'waiting_approval', 'paused')
                 ORDER BY id",
            )?;
            let rows = stmt.query_map([], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut report = RecoveryReport::default();
        for id in &ids {
            tx.execute(
                "UPDATE tasks SET status = 'failed', error = ?2, updated_at = ?3,
                        finished_at = ?3 WHERE id = ?1",
                params![id, error_json, now],
            )?;
            report.steps_failed += tx.execute(
                "UPDATE task_steps SET status = 'failed', error = ?2, finished_at = ?3
                 WHERE task_id = ?1 AND status IN ('running', 'waiting_approval')",
                params![id, error_json, now],
            )?;
            report.steps_skipped += tx.execute(
                "UPDATE task_steps SET status = 'skipped', error = ?2, finished_at = ?3
                 WHERE task_id = ?1 AND status = 'pending'",
                params![id, error_json, now],
            )?;
        }
        tx.commit()?;
        report.tasks_failed = ids;
        Ok(report)
    }

    fn require_task(&self, id: i64) -> Result<Task> {
        self.get(id)?.ok_or(TaskStoreError::TaskNotFound(id))
    }
}

/// Validate a plan without persisting it (also used by callers before creating a task).
pub fn validate_plan(steps: &[NewStep]) -> Result<()> {
    if steps.is_empty() {
        return Err(TaskStoreError::InvalidPlan("plan has no steps".into()));
    }
    let n = steps.len();
    for (idx, step) in steps.iter().enumerate() {
        if step.title.trim().is_empty() {
            return Err(TaskStoreError::InvalidPlan(format!(
                "step {idx} has an empty title"
            )));
        }
        if !RISK_NAMES.contains(&step.risk.as_str()) {
            return Err(TaskStoreError::InvalidPlan(format!(
                "step {idx} has unknown risk {:?}",
                step.risk
            )));
        }
        let mut seen = HashSet::new();
        for &d in &step.depends_on {
            if d as usize >= n {
                return Err(TaskStoreError::InvalidPlan(format!(
                    "step {idx} depends on missing step {d}"
                )));
            }
            if d as usize == idx {
                return Err(TaskStoreError::InvalidPlan(format!(
                    "step {idx} depends on itself"
                )));
            }
            if !seen.insert(d) {
                return Err(TaskStoreError::InvalidPlan(format!(
                    "step {idx} lists dependency {d} twice"
                )));
            }
        }
    }
    // Kahn's algorithm: every node must be removable.
    let mut indegree: Vec<usize> = steps.iter().map(|s| s.depends_on.len()).collect();
    let mut queue: VecDeque<usize> = (0..n).filter(|&i| indegree[i] == 0).collect();
    let mut visited = 0;
    while let Some(i) = queue.pop_front() {
        visited += 1;
        for (j, step) in steps.iter().enumerate() {
            if step.depends_on.iter().any(|&d| d as usize == i) {
                indegree[j] -= 1;
                if indegree[j] == 0 {
                    queue.push_back(j);
                }
            }
        }
    }
    if visited != n {
        return Err(TaskStoreError::InvalidPlan(
            "plan dependencies contain a cycle".into(),
        ));
    }
    Ok(())
}

/// Indexes that transitively depend on `idx`, ascending.
pub fn dependents_of(deps: &[(u32, Vec<u32>)], idx: u32) -> Vec<u32> {
    let mut out: HashSet<u32> = HashSet::new();
    let mut queue = VecDeque::from([idx]);
    while let Some(cur) = queue.pop_front() {
        for (i, d) in deps {
            if d.contains(&cur) && out.insert(*i) {
                queue.push_back(*i);
            }
        }
    }
    let mut v: Vec<u32> = out.into_iter().collect();
    v.sort_unstable();
    v
}

fn to_i64(v: u64) -> Result<i64> {
    i64::try_from(v).map_err(|_| TaskStoreError::InvalidValue(format!("{v} out of range")))
}

fn to_u32(v: i64, what: &str) -> Result<u32> {
    u32::try_from(v).map_err(|_| TaskStoreError::Corrupt(format!("{what} = {v}")))
}

fn parse_json(s: &str, what: &str) -> Result<serde_json::Value> {
    serde_json::from_str(s).map_err(|_| TaskStoreError::Corrupt(format!("{what} is not JSON")))
}

fn parse_error(s: Option<String>) -> Result<Option<TaskErrorInfo>> {
    s.map(|s| {
        serde_json::from_str(&s).map_err(|_| TaskStoreError::Corrupt("error is not JSON".into()))
    })
    .transpose()
}

struct RawTask {
    id: i64,
    parent_id: Option<i64>,
    kind: String,
    title: String,
    status: String,
    priority: i64,
    payload: String,
    progress: Option<f64>,
    error: Option<String>,
    attempts: i64,
    max_attempts: i64,
    timeout_ms: Option<i64>,
    created_at: i64,
    updated_at: i64,
    started_at: Option<i64>,
    finished_at: Option<i64>,
}

fn raw_task(r: &Row<'_>) -> rusqlite::Result<RawTask> {
    Ok(RawTask {
        id: r.get(0)?,
        parent_id: r.get(1)?,
        kind: r.get(2)?,
        title: r.get(3)?,
        status: r.get(4)?,
        priority: r.get(5)?,
        payload: r.get(6)?,
        progress: r.get(7)?,
        error: r.get(8)?,
        attempts: r.get(9)?,
        max_attempts: r.get(10)?,
        timeout_ms: r.get(11)?,
        created_at: r.get(12)?,
        updated_at: r.get(13)?,
        started_at: r.get(14)?,
        finished_at: r.get(15)?,
    })
}

impl RawTask {
    fn into_task(self) -> Result<Task> {
        Ok(Task {
            id: self.id,
            parent_id: self.parent_id,
            status: TaskStatus::parse(&self.status)
                .ok_or_else(|| TaskStoreError::Corrupt(format!("task status {}", self.status)))?,
            kind: self.kind,
            title: self.title,
            priority: self.priority,
            payload: parse_json(&self.payload, "payload")?,
            progress: self.progress,
            error: parse_error(self.error)?,
            attempts: to_u32(self.attempts, "attempts")?,
            max_attempts: to_u32(self.max_attempts, "max_attempts")?,
            timeout_ms: self
                .timeout_ms
                .map(|t| u64::try_from(t).map_err(|_| TaskStoreError::Corrupt("timeout".into())))
                .transpose()?,
            created_at: self.created_at,
            updated_at: self.updated_at,
            started_at: self.started_at,
            finished_at: self.finished_at,
        })
    }
}

struct RawStep {
    id: i64,
    task_id: i64,
    idx: i64,
    title: String,
    tool: Option<String>,
    inputs: String,
    risk: String,
    depends_on: String,
    status: String,
    retry_safe: bool,
    attempts: i64,
    output: Option<String>,
    error: Option<String>,
    started_at: Option<i64>,
    finished_at: Option<i64>,
}

fn raw_step(r: &Row<'_>) -> rusqlite::Result<RawStep> {
    Ok(RawStep {
        id: r.get(0)?,
        task_id: r.get(1)?,
        idx: r.get(2)?,
        title: r.get(3)?,
        tool: r.get(4)?,
        inputs: r.get(5)?,
        risk: r.get(6)?,
        depends_on: r.get(7)?,
        status: r.get(8)?,
        retry_safe: r.get(9)?,
        attempts: r.get(10)?,
        output: r.get(11)?,
        error: r.get(12)?,
        started_at: r.get(13)?,
        finished_at: r.get(14)?,
    })
}

impl RawStep {
    fn into_step(self) -> Result<Step> {
        Ok(Step {
            id: self.id,
            task_id: self.task_id,
            idx: to_u32(self.idx, "idx")?,
            title: self.title,
            tool: self.tool,
            inputs: parse_json(&self.inputs, "inputs")?,
            risk: self.risk,
            depends_on: serde_json::from_str(&self.depends_on)
                .map_err(|_| TaskStoreError::Corrupt("depends_on".into()))?,
            status: StepStatus::parse(&self.status)
                .ok_or_else(|| TaskStoreError::Corrupt(format!("step status {}", self.status)))?,
            retry_safe: self.retry_safe,
            attempts: to_u32(self.attempts, "attempts")?,
            output: self.output.map(|o| parse_json(&o, "output")).transpose()?,
            error: parse_error(self.error)?,
            started_at: self.started_at,
            finished_at: self.finished_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hamza_db::Database;
    use serde_json::json;

    fn db() -> Database {
        Database::open_in_memory().unwrap()
    }

    fn step(title: &str, deps: &[u32]) -> NewStep {
        NewStep {
            title: title.into(),
            tool: Some("notes_create".into()),
            inputs: json!({"title": title}),
            risk: "MODIFYING".into(),
            depends_on: deps.to_vec(),
            retry_safe: false,
        }
    }

    #[test]
    fn create_get_and_list_by_priority() {
        let db = db();
        let s = TaskStore::new(db.conn());
        let mut low = NewTask::new("chat", "low");
        low.payload = json!({"q": "salom"});
        let a = s.create(&low).unwrap();
        let mut high = NewTask::new("plan", "high");
        high.priority = 5;
        high.max_attempts = 3;
        high.timeout_ms = Some(30_000);
        let b = s.create(&high).unwrap();
        let t = s.get(a).unwrap().unwrap();
        assert_eq!(t.status, TaskStatus::Queued);
        assert_eq!(t.payload, json!({"q": "salom"}));
        assert_eq!(t.attempts, 0);
        let all = s.list(None, 10).unwrap();
        assert_eq!(all.iter().map(|t| t.id).collect::<Vec<_>>(), vec![b, a]);
        assert_eq!(all[0].max_attempts, 3);
        assert_eq!(all[0].timeout_ms, Some(30_000));
        assert!(s.list(Some(TaskStatus::Running), 10).unwrap().is_empty());
        assert!(s.get(999).unwrap().is_none());
        // History view: newest first, regardless of priority, and the limit keeps the newest.
        let c = s.create(&NewTask::new("chat", "newest")).unwrap();
        let recent = s.recent(2).unwrap();
        assert_eq!(recent.iter().map(|t| t.id).collect::<Vec<_>>(), vec![c, b]);
    }

    #[test]
    fn create_validates_input() {
        let db = db();
        let s = TaskStore::new(db.conn());
        assert!(s.create(&NewTask::new(" ", "x")).is_err());
        let mut t = NewTask::new("chat", "x");
        t.max_attempts = 0;
        assert!(s.create(&t).is_err());
        let mut t = NewTask::new("chat", "x");
        t.parent_id = Some(42);
        assert!(matches!(
            s.create(&t),
            Err(TaskStoreError::TaskNotFound(42))
        ));
    }

    #[test]
    fn status_transitions_are_enforced_and_timestamped() {
        let db = db();
        let s = TaskStore::new(db.conn());
        let id = s.create(&NewTask::new("chat", "t")).unwrap();
        let err = s.set_status(id, TaskStatus::Succeeded, None).unwrap_err();
        assert!(matches!(err, TaskStoreError::IllegalTaskTransition { .. }));
        s.set_status(id, TaskStatus::Running, None).unwrap();
        assert!(s.get(id).unwrap().unwrap().started_at.is_some());
        s.set_status(id, TaskStatus::Paused, None).unwrap();
        s.set_status(id, TaskStatus::Running, None).unwrap();
        s.set_status(id, TaskStatus::WaitingApproval, None).unwrap();
        s.set_status(id, TaskStatus::Running, None).unwrap();
        let e = TaskErrorInfo::new("tool_failed", "boom");
        s.set_status(id, TaskStatus::Failed, Some(&e)).unwrap();
        let t = s.get(id).unwrap().unwrap();
        assert_eq!(t.status, TaskStatus::Failed);
        assert_eq!(t.error, Some(e));
        assert!(t.finished_at.is_some());
        assert!(s.set_status(id, TaskStatus::Running, None).is_err());
    }

    #[test]
    fn progress_and_attempts() {
        let db = db();
        let s = TaskStore::new(db.conn());
        let id = s.create(&NewTask::new("chat", "t")).unwrap();
        s.set_progress(id, 0.5).unwrap();
        assert_eq!(s.get(id).unwrap().unwrap().progress, Some(0.5));
        assert!(s.set_progress(id, 1.5).is_err());
        assert!(s.set_progress(id, f64::NAN).is_err());
        assert!(s.set_progress(999, 0.1).is_err());
        assert_eq!(s.increment_attempts(id).unwrap(), 1);
        assert_eq!(s.increment_attempts(id).unwrap(), 2);
        s.set_status(id, TaskStatus::Running, None).unwrap();
        s.set_status(id, TaskStatus::Succeeded, None).unwrap();
        assert_eq!(s.get(id).unwrap().unwrap().progress, Some(1.0));
    }

    #[test]
    fn dependencies_reject_cycles_and_gate_next_queued() {
        let db = db();
        let s = TaskStore::new(db.conn());
        let a = s.create(&NewTask::new("x", "a")).unwrap();
        let b = s.create(&NewTask::new("x", "b")).unwrap();
        let c = s.create(&NewTask::new("x", "c")).unwrap();
        s.add_dependency(b, a).unwrap();
        s.add_dependency(c, b).unwrap();
        s.add_dependency(c, b).unwrap(); // idempotent
        assert!(matches!(
            s.add_dependency(a, c),
            Err(TaskStoreError::DependencyCycle { .. })
        ));
        assert!(s.add_dependency(a, a).is_err());
        assert_eq!(s.dependencies(c).unwrap(), vec![b]);
        assert!(!s.dependencies_met(b).unwrap());
        assert_eq!(s.next_queued().unwrap().unwrap().id, a);
        s.set_status(a, TaskStatus::Running, None).unwrap();
        s.set_status(a, TaskStatus::Succeeded, None).unwrap();
        assert!(s.dependencies_met(b).unwrap());
        assert_eq!(s.next_queued().unwrap().unwrap().id, b);
    }

    #[test]
    fn plan_validation() {
        assert!(validate_plan(&[]).is_err());
        assert!(validate_plan(&[step("a", &[1])]).is_err(), "missing dep");
        assert!(validate_plan(&[step("a", &[0])]).is_err(), "self dep");
        assert!(
            validate_plan(&[step("a", &[1]), step("b", &[0])]).is_err(),
            "cycle"
        );
        assert!(
            validate_plan(&[step("a", &[]), step("b", &[0, 0])]).is_err(),
            "duplicate"
        );
        let mut bad = step("a", &[]);
        bad.risk = "SUPER".into();
        assert!(validate_plan(&[bad]).is_err());
        assert!(validate_plan(&[step(" ", &[])]).is_err());
        assert!(validate_plan(&[step("a", &[]), step("b", &[0]), step("c", &[0, 1])]).is_ok());
    }

    #[test]
    fn save_plan_and_ready_steps_follow_the_dag() {
        let db = db();
        let s = TaskStore::new(db.conn());
        let id = s.create(&NewTask::new("plan", "p")).unwrap();
        s.save_plan(
            id,
            &[
                step("a", &[]),
                step("b", &[0]),
                step("c", &[]),
                step("d", &[1, 2]),
            ],
        )
        .unwrap();
        assert!(s.save_plan(id, &[step("x", &[])]).is_err(), "one plan only");
        let ready: Vec<u32> = s
            .next_ready_steps(id)
            .unwrap()
            .iter()
            .map(|s| s.idx)
            .collect();
        assert_eq!(ready, vec![0, 2]);
        s.set_step_status(id, 0, StepStatus::Running, None, None)
            .unwrap();
        s.set_step_status(id, 0, StepStatus::Succeeded, Some(&json!({"ok": 1})), None)
            .unwrap();
        let st = s.step(id, 0).unwrap();
        assert_eq!(st.attempts, 1);
        assert_eq!(st.output, Some(json!({"ok": 1})));
        assert!(st.finished_at.is_some());
        let ready: Vec<u32> = s
            .next_ready_steps(id)
            .unwrap()
            .iter()
            .map(|s| s.idx)
            .collect();
        assert_eq!(ready, vec![1, 2]);
        assert!(matches!(
            s.set_step_status(id, 0, StepStatus::Running, None, None),
            Err(TaskStoreError::IllegalStepTransition { .. })
        ));
        assert!(matches!(
            s.step(id, 9),
            Err(TaskStoreError::StepNotFound { .. })
        ));
    }

    #[test]
    fn failed_step_skips_transitive_dependents() {
        let db = db();
        let s = TaskStore::new(db.conn());
        let id = s.create(&NewTask::new("plan", "p")).unwrap();
        s.save_plan(
            id,
            &[
                step("a", &[]),
                step("b", &[0]),
                step("c", &[1]),
                step("d", &[]),
            ],
        )
        .unwrap();
        s.set_step_status(id, 0, StepStatus::Running, None, None)
            .unwrap();
        let e = TaskErrorInfo::new("tool_failed", "x");
        s.set_step_status(id, 0, StepStatus::Failed, None, Some(&e))
            .unwrap();
        let skipped = s
            .skip_dependents(id, 0, &TaskErrorInfo::new("skipped", "dependency failed"))
            .unwrap();
        assert_eq!(skipped, vec![1, 2]);
        let ready: Vec<u32> = s
            .next_ready_steps(id)
            .unwrap()
            .iter()
            .map(|s| s.idx)
            .collect();
        assert_eq!(ready, vec![3]);
        assert_eq!(s.step(id, 2).unwrap().status, StepStatus::Skipped);
    }

    #[test]
    fn step_attempts_count_retries() {
        let db = db();
        let s = TaskStore::new(db.conn());
        let id = s.create(&NewTask::new("plan", "p")).unwrap();
        s.save_plan(id, &[step("a", &[])]).unwrap();
        s.set_step_status(id, 0, StepStatus::Running, None, None)
            .unwrap();
        s.add_step_attempts(id, 0, 2).unwrap();
        assert_eq!(s.step(id, 0).unwrap().attempts, 3);
        assert!(s.add_step_attempts(id, 7, 1).is_err());
    }

    #[test]
    fn recovery_fails_interrupted_tasks_only() {
        let db = db();
        let s = TaskStore::new(db.conn());
        let running = s.create(&NewTask::new("plan", "r")).unwrap();
        let waiting = s.create(&NewTask::new("plan", "w")).unwrap();
        let queued = s.create(&NewTask::new("plan", "q")).unwrap();
        let done = s.create(&NewTask::new("plan", "d")).unwrap();
        s.save_plan(running, &[step("a", &[]), step("b", &[0])])
            .unwrap();
        s.set_status(running, TaskStatus::Running, None).unwrap();
        s.set_step_status(running, 0, StepStatus::Running, None, None)
            .unwrap();
        s.set_status(waiting, TaskStatus::Running, None).unwrap();
        s.set_status(waiting, TaskStatus::WaitingApproval, None)
            .unwrap();
        s.set_status(done, TaskStatus::Running, None).unwrap();
        s.set_status(done, TaskStatus::Succeeded, None).unwrap();

        let report = s.recover_interrupted().unwrap();
        assert_eq!(report.tasks_failed, vec![running, waiting]);
        assert_eq!(report.steps_failed, 1);
        assert_eq!(report.steps_skipped, 1);
        let r = s.get(running).unwrap().unwrap();
        assert_eq!(r.status, TaskStatus::Failed);
        assert_eq!(r.error.unwrap().code, "interrupted");
        assert_eq!(s.get(queued).unwrap().unwrap().status, TaskStatus::Queued);
        assert_eq!(s.get(done).unwrap().unwrap().status, TaskStatus::Succeeded);
        assert_eq!(s.step(running, 1).unwrap().status, StepStatus::Skipped);
        // Idempotent.
        assert!(s.recover_interrupted().unwrap().tasks_failed.is_empty());
    }

    #[test]
    fn children_are_listed() {
        let db = db();
        let s = TaskStore::new(db.conn());
        let p = s.create(&NewTask::new("chat", "p")).unwrap();
        let mut c = NewTask::new("subagent", "c");
        c.parent_id = Some(p);
        let cid = s.create(&c).unwrap();
        assert_eq!(s.children(p).unwrap()[0].id, cid);
    }

    #[test]
    fn dependents_helper() {
        let deps = vec![(0, vec![]), (1, vec![0]), (2, vec![1]), (3, vec![])];
        assert_eq!(dependents_of(&deps, 0), vec![1, 2]);
        assert!(dependents_of(&deps, 3).is_empty());
    }
}
