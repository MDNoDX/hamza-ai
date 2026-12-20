-- 0004: Phase 12a reminders. Every reminder is listed, can be paused and deleted; nothing runs
-- hidden. `first_at` fixes the local time of day (and weekday for weekly); `next_at` is the
-- next time it fires (NULL once a one-time reminder has fired).

CREATE TABLE reminders (
    id            INTEGER PRIMARY KEY,
    title         TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    repeat        TEXT NOT NULL CHECK (repeat IN ('once', 'daily', 'weekdays', 'weekly')),
    first_at      INTEGER NOT NULL,
    next_at       INTEGER,
    enabled       INTEGER NOT NULL CHECK (enabled IN (0, 1)) DEFAULT 1,
    created_by    TEXT NOT NULL CHECK (created_by IN ('user', 'agent')),
    created_at    INTEGER NOT NULL,
    last_fired_at INTEGER
) STRICT;

CREATE INDEX reminders_due ON reminders (enabled, next_at);
