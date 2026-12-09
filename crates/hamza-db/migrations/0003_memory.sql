-- 0003: Phase 5 long-term memory. What the user asked HAMZA to remember ('active') is kept
-- apart from what HAMZA suggested ('suggested', never used until the user approves it).
-- Passwords, keys and tokens are refused before they reach this table (hamza-memory).

CREATE TABLE memories (
    id         INTEGER PRIMARY KEY,
    kind       TEXT NOT NULL CHECK (kind IN ('preference', 'fact', 'project', 'convention')),
    text       TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 500),
    status     TEXT NOT NULL CHECK (status IN ('active', 'suggested')),
    origin     TEXT NOT NULL CHECK (origin IN ('user', 'assistant')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE INDEX memories_status ON memories (status, updated_at);

-- Full-text search over the text (external content: no second copy of the data).
CREATE VIRTUAL TABLE memories_fts USING fts5(
    text,
    content = 'memories',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER memories_ai AFTER INSERT ON memories BEGIN
    INSERT INTO memories_fts (rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER memories_ad AFTER DELETE ON memories BEGIN
    INSERT INTO memories_fts (memories_fts, rowid, text) VALUES ('delete', old.id, old.text);
END;
CREATE TRIGGER memories_au AFTER UPDATE OF text ON memories BEGIN
    INSERT INTO memories_fts (memories_fts, rowid, text) VALUES ('delete', old.id, old.text);
    INSERT INTO memories_fts (rowid, text) VALUES (new.id, new.text);
END;
