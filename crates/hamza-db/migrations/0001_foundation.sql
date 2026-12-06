-- 0001: settings, grants, tasks, audit log.
-- Secrets are never stored here (Keychain only).

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,          -- JSON
    updated_at INTEGER NOT NULL        -- unix seconds
) STRICT;

-- User-created standing grants. HIGH_IMPACT can never be pre-approved (enforced here too).
CREATE TABLE grants (
    id          INTEGER PRIMARY KEY,
    capability  TEXT NOT NULL CHECK (length(trim(capability)) > 0),
    scope_kind  TEXT NOT NULL CHECK (scope_kind IN ('any', 'path_tree', 'identifier')),
    scope_value TEXT,
    max_risk    TEXT NOT NULL CHECK (max_risk IN ('READ_ONLY', 'LOW', 'MODIFYING')),
    expires_at  INTEGER,
    origin      TEXT NOT NULL CHECK (origin IN ('user_settings', 'user_approval')),
    created_at  INTEGER NOT NULL,
    revoked_at  INTEGER,
    CHECK ((scope_kind = 'any') = (scope_value IS NULL))
) STRICT;

CREATE TABLE tasks (
    id          INTEGER PRIMARY KEY,
    parent_id   INTEGER REFERENCES tasks (id),
    kind        TEXT NOT NULL,
    status      TEXT NOT NULL
                CHECK (status IN ('queued', 'running', 'succeeded', 'failed', 'cancelled')),
    priority    INTEGER NOT NULL DEFAULT 0,
    payload     TEXT NOT NULL DEFAULT '{}',   -- JSON
    progress    REAL CHECK (progress IS NULL OR (progress >= 0 AND progress <= 1)),
    error       TEXT,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    started_at  INTEGER,
    finished_at INTEGER
) STRICT;

CREATE INDEX tasks_status_priority ON tasks (status, priority DESC, id);

-- Append-only audit log with a SHA-256 hash chain (hash = sha256(prev_hash || record)).
CREATE TABLE audit_log (
    seq         INTEGER PRIMARY KEY,
    ts          INTEGER NOT NULL,
    task_id     INTEGER,
    actor       TEXT NOT NULL,
    capability  TEXT NOT NULL,
    targets     TEXT NOT NULL,                -- JSON array of canonical targets (redacted)
    risk        TEXT NOT NULL
                CHECK (risk IN ('READ_ONLY', 'LOW', 'MODIFYING', 'HIGH_IMPACT')),
    decision    TEXT NOT NULL
                CHECK (decision IN ('auto', 'asked', 'approved', 'denied')),
    approved_by TEXT,
    outcome     TEXT NOT NULL,
    detail      TEXT,
    prev_hash   TEXT NOT NULL,
    hash        TEXT NOT NULL UNIQUE
) STRICT;

CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log
BEGIN
    SELECT RAISE(ABORT, 'audit_log is append-only');
END;

CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log
BEGIN
    SELECT RAISE(ABORT, 'audit_log is append-only');
END;
