//! Long-term memory: short notes the user asked HAMZA to keep (preferences, facts, projects,
//! conventions). Two states are kept apart:
//! - `active`: written by the user, or proposed by HAMZA in a chat and approved by the user on
//!   the approval card (`from_assistant` keeps the two apart); may be given to the model.
//! - `suggested`: proposed without the user looking (reserved for background extraction);
//!   never used until the user approves it in Settings.
//!
//! Passwords, keys, tokens and card numbers are refused, never stored (spec §38–40).

use hamza_db::{Database, now_unix};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// One memory is a sentence or two, not a document.
pub const MAX_TEXT_CHARS: usize = 500;
/// At most this many memories are given to the model per turn.
pub const CONTEXT_LIMIT: usize = 12;
/// …and at most this much text.
pub const CONTEXT_CHARS: usize = 3_000;

#[derive(Debug, Error)]
pub enum MemoryError {
    #[error("memory text is empty")]
    Empty,
    #[error("memory text is longer than {MAX_TEXT_CHARS} characters")]
    TooLong,
    /// The text looks like a password, key, token or card number.
    #[error("memory looks like a secret ({0}); secrets are never stored")]
    Sensitive(&'static str),
    #[error("unknown memory kind {0:?}")]
    UnknownKind(String),
    #[error("no memory with id {0}")]
    NotFound(i64),
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
}

impl MemoryError {
    pub fn code(&self) -> &'static str {
        match self {
            MemoryError::Empty | MemoryError::TooLong | MemoryError::UnknownKind(_) => {
                "invalid_request"
            }
            MemoryError::Sensitive(_) => "memory_sensitive",
            MemoryError::NotFound(_) => "not_found",
            MemoryError::Db(_) => "internal",
        }
    }
}

pub type Result<T> = std::result::Result<T, MemoryError>;

const SETTING_ENABLED: &str = "memory.enabled";
const SETTING_CLOUD: &str = "memory.cloud";

/// The user's memory switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryOptions {
    /// Off: nothing is given to the model and HAMZA cannot suggest memories. Default on.
    pub enabled: bool,
    /// Memories may go to cloud models too. Default off: the memory store is local-only data
    /// (privacy tier P0) and is given only to models running on this Mac.
    pub cloud: bool,
}

impl MemoryOptions {
    pub fn load(db: &Database) -> Self {
        let flag = |key: &str, default: bool| {
            db.get_setting(key)
                .ok()
                .flatten()
                .and_then(|v| v.parse::<bool>().ok())
                .unwrap_or(default)
        };
        Self {
            enabled: flag(SETTING_ENABLED, true),
            cloud: flag(SETTING_CLOUD, false),
        }
    }

    pub fn save(self, db: &Database) -> std::result::Result<(), hamza_db::DbError> {
        db.set_setting(SETTING_ENABLED, &self.enabled.to_string())?;
        db.set_setting(SETTING_CLOUD, &self.cloud.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    Preference,
    Fact,
    Project,
    Convention,
}

impl MemoryKind {
    pub const ALL: [MemoryKind; 4] = [
        MemoryKind::Preference,
        MemoryKind::Fact,
        MemoryKind::Project,
        MemoryKind::Convention,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            MemoryKind::Preference => "preference",
            MemoryKind::Fact => "fact",
            MemoryKind::Project => "project",
            MemoryKind::Convention => "convention",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|k| k.as_str() == s)
            .ok_or_else(|| MemoryError::UnknownKind(s.to_owned()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Memory {
    pub id: i64,
    pub kind: MemoryKind,
    pub text: String,
    /// `false`: a suggestion from HAMZA, waiting for the user.
    pub approved: bool,
    /// `true` when HAMZA proposed it (even if the user later approved it).
    pub from_assistant: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Trim and check a memory's text: non-empty, short, and not a secret.
pub fn clean_text(text: &str) -> Result<String> {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        return Err(MemoryError::Empty);
    }
    if t.chars().count() > MAX_TEXT_CHARS {
        return Err(MemoryError::TooLong);
    }
    if let Some(why) = sensitive(&t) {
        return Err(MemoryError::Sensitive(why));
    }
    Ok(t)
}

/// Why `text` must not be stored, if it looks sensitive.
fn sensitive(text: &str) -> Option<&'static str> {
    if hamza_policy::redact_secrets(text) != text {
        return Some("key or token");
    }
    let lower = text.to_lowercase();
    const WORDS: [&str; 8] = [
        "password",
        "passcode",
        "parol",
        "пароль",
        "pin code",
        "pin kod",
        "cvv",
        "seed phrase",
    ];
    if WORDS.iter().any(|w| lower.contains(w)) {
        return Some("password");
    }
    // 13–19 digits in a row (spaces/dashes allowed): a card or account number.
    let mut digits = 0;
    for c in text.chars() {
        if c.is_ascii_digit() {
            digits += 1;
            if digits >= 13 {
                return Some("card or account number");
            }
        } else if !matches!(c, ' ' | '-') {
            digits = 0;
        }
    }
    None
}

/// Memory rows in one SQLite connection.
pub struct MemoryStore<'c> {
    conn: &'c Connection,
}

const COLUMNS: &str = "id, kind, text, status, origin, created_at, updated_at";

fn row(r: &Row<'_>) -> rusqlite::Result<(i64, String, String, String, String, i64, i64)> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
    ))
}

fn to_memory(
    (id, kind, text, status, origin, created_at, updated_at): (
        i64,
        String,
        String,
        String,
        String,
        i64,
        i64,
    ),
) -> Result<Memory> {
    Ok(Memory {
        id,
        kind: MemoryKind::parse(&kind)?,
        text,
        approved: status == "active",
        from_assistant: origin == "assistant",
        created_at,
        updated_at,
    })
}

impl<'c> MemoryStore<'c> {
    pub fn new(conn: &'c Connection) -> Self {
        Self { conn }
    }

    /// The user writes a memory: active at once.
    pub fn add(&self, kind: MemoryKind, text: &str) -> Result<i64> {
        self.insert(kind, text, "active", "user")
    }

    /// HAMZA proposed a memory and the user approved it (approval card): active, marked as
    /// HAMZA's. An identical text is not added twice (a pending suggestion becomes active).
    pub fn remember(&self, kind: MemoryKind, text: &str) -> Result<i64> {
        let text = clean_text(text)?;
        match self.find_same(&text)? {
            Some(id) => {
                self.conn.execute(
                    "UPDATE memories SET status = 'active', updated_at = ?2 WHERE id = ?1",
                    params![id, now_unix()],
                )?;
                Ok(id)
            }
            None => self.insert(kind, &text, "active", "assistant"),
        }
    }

    fn find_same(&self, text: &str) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM memories WHERE lower(text) = lower(?1)",
                [text],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Store a suggestion the user has not seen: unused until approved. An identical text
    /// that already exists is not added twice.
    pub fn suggest(&self, kind: MemoryKind, text: &str) -> Result<i64> {
        let text = clean_text(text)?;
        match self.find_same(&text)? {
            Some(id) => Ok(id),
            None => self.insert(kind, &text, "suggested", "assistant"),
        }
    }

    fn insert(&self, kind: MemoryKind, text: &str, status: &str, origin: &str) -> Result<i64> {
        let text = clean_text(text)?;
        let now = now_unix();
        self.conn.execute(
            "INSERT INTO memories (kind, text, status, origin, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![kind.as_str(), text, status, origin, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// The user edits a memory; saving a suggestion approves it.
    pub fn update(&self, id: i64, kind: MemoryKind, text: &str) -> Result<()> {
        let text = clean_text(text)?;
        let n = self.conn.execute(
            "UPDATE memories SET kind = ?2, text = ?3, status = 'active', updated_at = ?4
             WHERE id = ?1",
            params![id, kind.as_str(), text, now_unix()],
        )?;
        if n == 0 {
            return Err(MemoryError::NotFound(id));
        }
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let n = self
            .conn
            .execute("DELETE FROM memories WHERE id = ?1", [id])?;
        if n == 0 {
            return Err(MemoryError::NotFound(id));
        }
        Ok(())
    }

    pub fn get(&self, id: i64) -> Result<Memory> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM memories WHERE id = ?1"),
                [id],
                row,
            )
            .optional()?
            .ok_or(MemoryError::NotFound(id))
            .and_then(to_memory)
    }

    /// Everything, newest first; suggestions first. With `query`, only matching memories.
    pub fn list(&self, query: Option<&str>) -> Result<Vec<Memory>> {
        let order = "ORDER BY (status = 'suggested') DESC, updated_at DESC, id DESC";
        let rows = match query.map(match_expr).filter(|q| !q.is_empty()) {
            None => {
                let mut stmt = self
                    .conn
                    .prepare(&format!("SELECT {COLUMNS} FROM memories {order}"))?;
                stmt.query_map([], row)?
                    .collect::<rusqlite::Result<Vec<_>>>()?
            }
            Some(q) => {
                let mut stmt = self.conn.prepare(&format!(
                    "SELECT {COLUMNS} FROM memories WHERE id IN
                       (SELECT rowid FROM memories_fts WHERE memories_fts MATCH ?1) {order}"
                ))?;
                stmt.query_map([q], row)?
                    .collect::<rusqlite::Result<Vec<_>>>()?
            }
        };
        rows.into_iter().map(to_memory).collect()
    }

    /// Approved memories for a chat turn: preferences always (newest first), then the ones
    /// that best match `message`, within [`CONTEXT_LIMIT`] and [`CONTEXT_CHARS`].
    pub fn for_context(&self, message: &str) -> Result<Vec<Memory>> {
        let mut picked: Vec<Memory> = Vec::new();
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM memories WHERE status = 'active' AND kind = 'preference'
             ORDER BY updated_at DESC, id DESC LIMIT ?1"
        ))?;
        let prefs = stmt
            .query_map([CONTEXT_LIMIT as i64], row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for r in prefs {
            picked.push(to_memory(r)?);
        }
        let q = match_expr(message);
        if !q.is_empty() {
            let mut stmt = self.conn.prepare(&format!(
                "SELECT {} FROM memories_fts f JOIN memories m ON m.id = f.rowid
                 WHERE memories_fts MATCH ?1 AND m.status = 'active' AND m.kind != 'preference'
                 ORDER BY bm25(memories_fts) LIMIT ?2",
                COLUMNS
                    .split(", ")
                    .map(|c| format!("m.{c}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ))?;
            let found = stmt
                .query_map(params![q, CONTEXT_LIMIT as i64], row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for r in found {
                picked.push(to_memory(r)?);
            }
        }
        let mut chars = 0;
        let mut out = Vec::new();
        for m in picked {
            let len = m.text.chars().count();
            if out.len() >= CONTEXT_LIMIT || chars + len > CONTEXT_CHARS {
                break;
            }
            chars += len;
            out.push(m);
        }
        Ok(out)
    }
}

/// An FTS5 query from free text: each word of 3+ letters as a prefix (Uzbek adds suffixes:
/// "kitoblarim" should find "kitob"), joined with OR. Only letters and digits reach FTS5, so
/// user text cannot inject query syntax.
pub fn match_expr(text: &str) -> String {
    let mut terms: Vec<String> = Vec::new();
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        let chars: Vec<char> = word.chars().collect();
        if chars.len() < 3 {
            continue;
        }
        let stem: String = chars.iter().take(5).collect::<String>().to_lowercase();
        let term = format!("\"{stem}\"*");
        if !terms.contains(&term) {
            terms.push(term);
        }
        if terms.len() >= 24 {
            break;
        }
    }
    terms.join(" OR ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use hamza_db::Database;

    #[test]
    fn user_memories_are_active_and_suggestions_wait_for_approval() {
        let db = Database::open_in_memory().unwrap();
        let s = MemoryStore::new(db.conn());
        let a = s
            .add(MemoryKind::Preference, "  Javoblarni   o'zbek tilida yoz ")
            .unwrap();
        let b = s
            .suggest(MemoryKind::Project, "HAMZA loyihasi Tauri 2 da yozilgan")
            .unwrap();
        assert_eq!(
            s.suggest(MemoryKind::Project, "hamza loyihasi tauri 2 da yozilgan")
                .unwrap(),
            b,
            "no duplicate suggestion"
        );
        let all = s.list(None).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, b, "suggestions first");
        assert!(!all[0].approved && all[0].from_assistant);
        assert_eq!(all[1].text, "Javoblarni o'zbek tilida yoz");
        assert!(all[1].approved && !all[1].from_assistant);

        // A suggestion is never context until approved.
        let ctx = s.for_context("Tauri loyihasi haqida").unwrap();
        assert_eq!(ctx.iter().map(|m| m.id).collect::<Vec<_>>(), vec![a]);
        s.update(b, MemoryKind::Project, "HAMZA loyihasi Tauri 2 da")
            .unwrap();
        let ctx = s.for_context("Tauri loyihasi haqida").unwrap();
        assert_eq!(ctx.iter().map(|m| m.id).collect::<Vec<_>>(), vec![a, b]);
        assert!(s.get(b).unwrap().approved);

        let c = s.remember(MemoryKind::Fact, "Mashinasi oq").unwrap();
        assert_eq!(s.remember(MemoryKind::Fact, "mashinasi OQ").unwrap(), c);
        let m = s.get(c).unwrap();
        assert!(m.approved && m.from_assistant);
        s.delete(b).unwrap();
        assert!(matches!(s.delete(b), Err(MemoryError::NotFound(_))));
        assert!(
            s.list(Some("Tauri")).unwrap().is_empty(),
            "FTS follows delete"
        );
    }

    #[test]
    fn search_matches_word_stems_and_ignores_query_syntax() {
        let db = Database::open_in_memory().unwrap();
        let s = MemoryStore::new(db.conn());
        let k = s
            .add(MemoryKind::Fact, "Kitoblarim javonning yuqori qismida")
            .unwrap();
        s.add(MemoryKind::Fact, "Mashinam oq rangda").unwrap();
        let ids = |q: &str| {
            s.list(Some(q))
                .unwrap()
                .into_iter()
                .map(|m| m.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("kitob qayerda?"), vec![k]);
        assert_eq!(ids("KITOBLAR"), vec![k]);
        assert_eq!(ids("\"kitob\" OR NEAR(*) -- ;"), vec![k]);
        assert!(ids("a b").len() == 2, "short words: no filter");
        assert_eq!(match_expr("ab, kitoblarim kitob"), "\"kitob\"*");
    }

    #[test]
    fn secrets_and_card_numbers_are_refused() {
        let db = Database::open_in_memory().unwrap();
        let s = MemoryStore::new(db.conn());
        for bad in [
            "Mening parolim: qwerty123",
            "my password is hunter2",
            "kartam 8600 1234 5678 9012",
            "key sk-ant-api03-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        ] {
            let e = s.add(MemoryKind::Fact, bad).unwrap_err();
            assert_eq!(e.code(), "memory_sensitive", "{bad}");
            assert_eq!(
                s.suggest(MemoryKind::Fact, bad).unwrap_err().code(),
                "memory_sensitive"
            );
        }
        assert!(s.list(None).unwrap().is_empty());
        assert_eq!(
            s.add(MemoryKind::Fact, " ").unwrap_err().code(),
            "invalid_request"
        );
        assert_eq!(
            s.add(MemoryKind::Fact, &"x".repeat(501))
                .unwrap_err()
                .code(),
            "invalid_request"
        );
        // Phone-length numbers and years are fine.
        s.add(
            MemoryKind::Fact,
            "Tug'ilgan yilim 1995, telefon +998 90 123 45 67",
        )
        .unwrap();
    }

    #[test]
    fn options_default_to_on_and_local_only() {
        let db = Database::open_in_memory().unwrap();
        let o = MemoryOptions::load(&db);
        assert!(o.enabled && !o.cloud);
        MemoryOptions {
            enabled: false,
            cloud: true,
        }
        .save(&db)
        .unwrap();
        assert_eq!(
            MemoryOptions::load(&db),
            MemoryOptions {
                enabled: false,
                cloud: true
            }
        );
    }

    #[test]
    fn context_is_capped() {
        let db = Database::open_in_memory().unwrap();
        let s = MemoryStore::new(db.conn());
        for i in 0..20 {
            s.add(MemoryKind::Preference, &format!("Afzallik raqami {i}"))
                .unwrap();
        }
        assert_eq!(s.for_context("salom").unwrap().len(), CONTEXT_LIMIT);
        assert_eq!(
            MemoryKind::parse("nope").unwrap_err().code(),
            "invalid_request"
        );
    }
}
