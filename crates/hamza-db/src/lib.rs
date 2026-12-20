//! HAMZA's SQLite database: connection setup (WAL, foreign keys) and in-repo migrations
//! tracked with `PRAGMA user_version`.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use thiserror::Error;

pub use rusqlite;

/// Ordered migrations. Never edit a released migration; append a new one.
const MIGRATIONS: &[(u32, &str)] = &[
    (1, include_str!("../migrations/0001_foundation.sql")),
    (2, include_str!("../migrations/0002_intelligence.sql")),
    (3, include_str!("../migrations/0003_memory.sql")),
    (4, include_str!("../migrations/0004_reminders.sql")),
];

#[derive(Debug, Error)]
pub enum DbError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("database schema version {found} is newer than this build supports ({supported})")]
    SchemaTooNew { found: u32, supported: u32 },
    #[error("refusing to store a secret-like setting key {0:?}; secrets belong in the Keychain")]
    SecretLikeKey(String),
    #[error("journal mode is {0}, expected wal")]
    NotWal(String),
}

pub type Result<T> = std::result::Result<T, DbError>;

pub struct Database {
    conn: Connection,
}

impl Database {
    /// Open (or create) the database file, enable WAL and apply pending migrations.
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        let mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(DbError::NotWal(mode));
        }
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        Self::init(conn)
    }

    /// In-memory database (tests). WAL does not apply to in-memory databases.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    pub fn schema_version(&self) -> Result<u32> {
        user_version(&self.conn)
    }

    pub fn journal_mode(&self) -> Result<String> {
        Ok(self
            .conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))?)
    }

    /// Store a JSON setting value. Secret-like keys are rejected.
    pub fn set_setting(&self, key: &str, json_value: &str) -> Result<()> {
        if is_secret_like_key(key) {
            return Err(DbError::SecretLikeKey(key.to_owned()));
        }
        self.conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value,
                                             updated_at = excluded.updated_at",
            params![key, json_value, now_unix()],
        )?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }
}

/// Latest schema version this build knows.
pub fn latest_version() -> u32 {
    MIGRATIONS.last().map_or(0, |(v, _)| *v)
}

/// True when the linked SQLite was compiled with FTS5.
pub fn fts5_available(conn: &Connection) -> Result<bool> {
    Ok(
        conn.query_row("SELECT sqlite_compileoption_used('ENABLE_FTS5')", [], |r| {
            r.get::<_, i64>(0)
        })? == 1,
    )
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn user_version(conn: &Connection) -> Result<u32> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let current = user_version(conn)?;
    let supported = latest_version();
    if current > supported {
        return Err(DbError::SchemaTooNew {
            found: current,
            supported,
        });
    }
    for (version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v > current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}

fn is_secret_like_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    [
        "secret",
        "password",
        "token",
        "api_key",
        "apikey",
        "private_key",
    ]
    .iter()
    .any(|w| k.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables(db: &Database) -> Vec<String> {
        let mut stmt = db
            .conn()
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap()
    }

    #[test]
    fn fresh_database_is_migrated_to_latest() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), latest_version());
        let t = tables(&db);
        for name in [
            "audit_log",
            "grants",
            "settings",
            "tasks",
            "task_deps",
            "task_steps",
            "usage_ledger",
            "provider_settings",
            "memories",
            "memories_fts",
        ] {
            assert!(t.iter().any(|x| x == name), "missing table {name}: {t:?}");
        }
    }

    #[test]
    fn file_database_uses_wal_and_reopens_idempotently() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hamza.db");
        {
            let db = Database::open(&path).unwrap();
            assert_eq!(db.journal_mode().unwrap().to_lowercase(), "wal");
            db.set_setting("ui.theme", "\"dark\"").unwrap();
        }
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), latest_version());
        assert_eq!(
            db.get_setting("ui.theme").unwrap().as_deref(),
            Some("\"dark\"")
        );
    }

    #[test]
    fn newer_schema_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hamza.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.pragma_update(None, "user_version", latest_version() + 1)
                .unwrap();
        }
        assert!(matches!(
            Database::open(&path),
            Err(DbError::SchemaTooNew { .. })
        ));
    }

    #[test]
    fn fts5_is_compiled_in_and_usable() {
        let db = Database::open_in_memory().unwrap();
        assert!(fts5_available(db.conn()).unwrap());
        db.conn()
            .execute_batch(
                "CREATE VIRTUAL TABLE t USING fts5(body);
                 INSERT INTO t (body) VALUES ('hamza local companion');",
            )
            .unwrap();
        let n: i64 = db
            .conn()
            .query_row(
                "SELECT count(*) FROM t WHERE t MATCH 'companion'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn settings_upsert_and_reject_secret_keys() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.get_setting("missing").unwrap(), None);
        db.set_setting("a", "1").unwrap();
        db.set_setting("a", "2").unwrap();
        assert_eq!(db.get_setting("a").unwrap().as_deref(), Some("2"));
        for key in ["anthropic_api_key", "github.token", "Password"] {
            assert!(matches!(
                db.set_setting(key, "\"x\""),
                Err(DbError::SecretLikeKey(_))
            ));
        }
    }

    #[test]
    fn grants_table_refuses_high_impact() {
        let db = Database::open_in_memory().unwrap();
        let insert = |risk: &str| {
            db.conn().execute(
                "INSERT INTO grants (capability, scope_kind, scope_value, max_risk, origin,
                                     created_at)
                 VALUES ('fs.write', 'any', NULL, ?1, 'user_settings', 0)",
                [risk],
            )
        };
        assert!(insert("MODIFYING").is_ok());
        assert!(insert("HIGH_IMPACT").is_err());
    }

    #[test]
    fn foreign_keys_are_enforced() {
        let db = Database::open_in_memory().unwrap();
        let err = db.conn().execute(
            "INSERT INTO tasks (parent_id, kind, status, created_at, updated_at)
             VALUES (999, 'x', 'queued', 0, 0)",
            [],
        );
        assert!(err.is_err());
    }

    #[test]
    fn v1_database_upgrades_to_v2_and_keeps_tasks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hamza.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(MIGRATIONS[0].1).unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
            conn.execute_batch(
                "INSERT INTO tasks (id, kind, status, created_at, updated_at)
                 VALUES (1, 'old', 'queued', 0, 0);
                 INSERT INTO tasks (id, parent_id, kind, status, created_at, updated_at)
                 VALUES (2, 1, 'child', 'succeeded', 0, 0);",
            )
            .unwrap();
        }
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), latest_version());
        let n: i64 = db
            .conn()
            .query_row("SELECT count(*) FROM tasks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 2);
        // New states and the self-reference survive the rebuild.
        db.conn()
            .execute(
                "INSERT INTO tasks (parent_id, kind, status, created_at, updated_at)
                 VALUES (1, 'plan', 'waiting_approval', 0, 0)",
                [],
            )
            .unwrap();
        assert!(
            db.conn()
                .execute(
                    "INSERT INTO tasks (parent_id, kind, status, created_at, updated_at)
                     VALUES (999, 'x', 'queued', 0, 0)",
                    [],
                )
                .is_err()
        );
        let fk: Vec<String> = db
            .conn()
            .prepare("SELECT \"table\" FROM pragma_foreign_key_list('tasks')")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert_eq!(fk, vec!["tasks".to_string()]);
    }

    #[test]
    fn usage_ledger_and_steps_constraints() {
        let db = Database::open_in_memory().unwrap();
        let c = db.conn();
        c.execute(
            "INSERT INTO usage_ledger (ts, provider, model, task_class, duration_ms, outcome)
             VALUES (0, 'ollama', 'qwen3:8b', 'simple_chat', 10, 'ok')",
            [],
        )
        .unwrap();
        assert!(
            c.execute(
                "INSERT INTO usage_ledger (ts, provider, model, task_class, duration_ms, outcome)
                 VALUES (0, 'x', 'y', 'z', 1, 'success')",
                [],
            )
            .is_err()
        );
        c.execute(
            "INSERT INTO tasks (id, kind, status, created_at, updated_at)
             VALUES (1, 'plan', 'running', 0, 0)",
            [],
        )
        .unwrap();
        let step = |idx: i64, risk: &str| {
            c.execute(
                "INSERT INTO task_steps (task_id, idx, title, risk, status)
                 VALUES (1, ?1, 's', ?2, 'pending')",
                rusqlite::params![idx, risk],
            )
        };
        assert!(step(0, "MODIFYING").is_ok());
        assert!(step(0, "LOW").is_err(), "duplicate idx");
        assert!(step(1, "SUPER").is_err(), "bad risk");
    }

    #[test]
    fn audit_log_rejects_update_and_delete() {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .execute(
                "INSERT INTO audit_log (ts, actor, capability, targets, risk, decision, outcome,
                                        prev_hash, hash)
                 VALUES (0, 'test', 'x', '[]', 'LOW', 'auto', 'ok', 'p', 'h')",
                [],
            )
            .unwrap();
        let upd = db
            .conn()
            .execute("UPDATE audit_log SET outcome = 'tampered'", []);
        assert!(upd.unwrap_err().to_string().contains("append-only"));
        let del = db.conn().execute("DELETE FROM audit_log", []);
        assert!(del.unwrap_err().to_string().contains("append-only"));
    }
}
