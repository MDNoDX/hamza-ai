-- 0002: Phase 4 intelligence foundation — task engine v2 (plans/steps), usage ledger,
-- provider settings. Secrets are never stored here (Keychain only).

-- Rebuild `tasks` to add paused / waiting_approval states and engine columns.
-- (SQLite cannot alter a CHECK constraint in place.)
CREATE TABLE tasks_v2 (
    id           INTEGER PRIMARY KEY,
    parent_id    INTEGER REFERENCES tasks_v2 (id),
    kind         TEXT NOT NULL,                 -- 'chat', 'plan', 'subagent', ...
    title        TEXT NOT NULL DEFAULT '',
    status       TEXT NOT NULL
                 CHECK (status IN ('queued', 'running', 'paused', 'waiting_approval',
                                   'succeeded', 'failed', 'cancelled')),
    priority     INTEGER NOT NULL DEFAULT 0,
    payload      TEXT NOT NULL DEFAULT '{}',    -- JSON
    progress     REAL CHECK (progress IS NULL OR (progress >= 0 AND progress <= 1)),
    error        TEXT,                          -- JSON {code, message} (redacted)
    attempts     INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 1 CHECK (max_attempts >= 1),
    timeout_ms   INTEGER,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL,
    started_at   INTEGER,
    finished_at  INTEGER
) STRICT;

INSERT INTO tasks_v2 (id, parent_id, kind, status, priority, payload, progress, error,
                      created_at, updated_at, started_at, finished_at)
SELECT id, parent_id, kind, status, priority, payload, progress, error,
       created_at, updated_at, started_at, finished_at
FROM tasks;

DROP TABLE tasks;
ALTER TABLE tasks_v2 RENAME TO tasks;
CREATE INDEX tasks_status_priority ON tasks (status, priority DESC, id);

-- Dependencies between tasks (DAG). The engine rejects cycles before insert.
CREATE TABLE task_deps (
    task_id    INTEGER NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    depends_on INTEGER NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, depends_on),
    CHECK (task_id <> depends_on)
) STRICT;

-- Steps of a structured plan (a DAG inside one task).
CREATE TABLE task_steps (
    id          INTEGER PRIMARY KEY,
    task_id     INTEGER NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    idx         INTEGER NOT NULL CHECK (idx >= 0),   -- position in the plan, 0-based
    title       TEXT NOT NULL,
    tool        TEXT,                                -- tool name; NULL = model-only step
    inputs      TEXT NOT NULL DEFAULT '{}',          -- JSON
    risk        TEXT NOT NULL
                CHECK (risk IN ('READ_ONLY', 'LOW', 'MODIFYING', 'HIGH_IMPACT')),
    depends_on  TEXT NOT NULL DEFAULT '[]',          -- JSON array of step idx
    status      TEXT NOT NULL
                CHECK (status IN ('pending', 'running', 'waiting_approval', 'succeeded',
                                  'failed', 'skipped', 'cancelled')),
    retry_safe  INTEGER NOT NULL DEFAULT 0 CHECK (retry_safe IN (0, 1)),
    attempts    INTEGER NOT NULL DEFAULT 0,
    output      TEXT,                                -- JSON (redacted)
    error       TEXT,                                -- JSON {code, message} (redacted)
    started_at  INTEGER,
    finished_at INTEGER,
    UNIQUE (task_id, idx)
) STRICT;

-- One row per model request (including failed and cancelled ones).
CREATE TABLE usage_ledger (
    id                  INTEGER PRIMARY KEY,
    ts                  INTEGER NOT NULL,             -- unix seconds (request start)
    task_id             INTEGER,
    provider            TEXT NOT NULL,
    model               TEXT NOT NULL,
    task_class          TEXT NOT NULL,
    input_tokens        INTEGER,                      -- NULL = provider did not report
    output_tokens       INTEGER,
    cached_input_tokens INTEGER,                      -- cache reads
    cache_write_tokens  INTEGER,
    cost_usd_micros     INTEGER,                      -- NULL = unknown (never invented)
    pricing_source      TEXT,                         -- e.g. 'registry:anthropic@2026-12-07'
    duration_ms         INTEGER NOT NULL,
    first_token_ms      INTEGER,
    retries             INTEGER NOT NULL DEFAULT 0,
    fallback_history    TEXT NOT NULL DEFAULT '[]',   -- JSON array of {provider, model, error}
    outcome             TEXT NOT NULL CHECK (outcome IN ('ok', 'error', 'cancelled')),
    error_code          TEXT
) STRICT;

CREATE INDEX usage_ledger_ts ON usage_ledger (ts);
CREATE INDEX usage_ledger_provider_ts ON usage_ledger (provider, ts);

-- Per-provider user settings. Whether a key exists is checked in the Keychain, never here.
CREATE TABLE provider_settings (
    provider_id             TEXT PRIMARY KEY CHECK (length(trim(provider_id)) > 0),
    enabled                 INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    default_model           TEXT,
    monthly_budget_usd_micros INTEGER CHECK (monthly_budget_usd_micros IS NULL
                                             OR monthly_budget_usd_micros >= 0),
    custom_entry            TEXT,          -- JSON registry entry for user-added providers
    updated_at              INTEGER NOT NULL
) STRICT;
