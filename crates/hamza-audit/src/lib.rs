//! Append-only audit log (SECURITY_ARCHITECTURE §9).
//!
//! Rows live in the `audit_log` table created by `hamza-db` migrations, where SQL triggers
//! reject UPDATE and DELETE. Each row also carries `hash = sha256(prev_hash || record)`, so
//! tampering that bypasses the triggers (e.g. editing the file directly) is detected by
//! [`AuditLog::verify_chain`]. This crate exposes no update or delete operation.
//!
//! Callers must redact entries (`hamza_policy::redact_secrets`) before appending.

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Error)]
pub enum AuditError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("could not encode targets: {0}")]
    Encode(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, AuditError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditDecision {
    /// Allowed by policy without asking.
    Auto,
    /// User was asked; outcome pending or recorded separately.
    Asked,
    Approved,
    Denied,
}

impl AuditDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            AuditDecision::Auto => "auto",
            AuditDecision::Asked => "asked",
            AuditDecision::Approved => "approved",
            AuditDecision::Denied => "denied",
        }
    }
}

/// A record to append. `risk` uses the policy names (`READ_ONLY` … `HIGH_IMPACT`); the schema
/// rejects anything else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub ts: i64,
    pub task_id: Option<i64>,
    pub actor: String,
    pub capability: String,
    pub targets: Vec<String>,
    pub risk: String,
    pub decision: AuditDecision,
    pub approved_by: Option<String>,
    pub outcome: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AuditRecord {
    pub seq: i64,
    pub ts: i64,
    pub actor: String,
    pub capability: String,
    pub risk: String,
    pub decision: String,
    pub outcome: String,
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum ChainStatus {
    Valid {
        records: u64,
    },
    /// First sequence number whose hash or link does not verify.
    Broken {
        at_seq: i64,
    },
}

pub struct AuditLog<'c> {
    conn: &'c Connection,
}

impl<'c> AuditLog<'c> {
    pub fn new(conn: &'c Connection) -> Self {
        Self { conn }
    }

    /// Append one record atomically and return it with its sequence number and hash.
    pub fn append(&self, entry: &AuditEntry) -> Result<AuditRecord> {
        let targets = serde_json::to_string(&entry.targets)?;
        // IMMEDIATE: take the write lock before reading the chain head.
        let tx = Transaction::new_unchecked(self.conn, TransactionBehavior::Immediate)?;
        let head: Option<(i64, String)> = tx
            .query_row(
                "SELECT seq, hash FROM audit_log ORDER BY seq DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (seq, prev_hash) = match head {
            Some((s, h)) => (s + 1, h),
            None => (1, GENESIS_HASH.to_owned()),
        };
        let row = Row {
            seq,
            ts: entry.ts,
            task_id: entry.task_id,
            actor: entry.actor.clone(),
            capability: entry.capability.clone(),
            targets,
            risk: entry.risk.clone(),
            decision: entry.decision.as_str().to_owned(),
            approved_by: entry.approved_by.clone(),
            outcome: entry.outcome.clone(),
            detail: entry.detail.clone(),
        };
        let hash = row.hash(&prev_hash);
        tx.execute(
            "INSERT INTO audit_log (seq, ts, task_id, actor, capability, targets, risk, decision,
                                    approved_by, outcome, detail, prev_hash, hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                row.seq,
                row.ts,
                row.task_id,
                row.actor,
                row.capability,
                row.targets,
                row.risk,
                row.decision,
                row.approved_by,
                row.outcome,
                row.detail,
                prev_hash,
                hash
            ],
        )?;
        tx.commit()?;
        Ok(AuditRecord {
            seq,
            ts: row.ts,
            actor: row.actor,
            capability: row.capability,
            risk: row.risk,
            decision: row.decision,
            outcome: row.outcome,
            hash,
        })
    }

    pub fn count(&self) -> Result<u64> {
        let n: i64 = self
            .conn
            .query_row("SELECT count(*) FROM audit_log", [], |r| r.get(0))?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    /// Most recent records first.
    pub fn recent(&self, limit: u32) -> Result<Vec<AuditRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT seq, ts, actor, capability, risk, decision, outcome, hash
             FROM audit_log ORDER BY seq DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            Ok(AuditRecord {
                seq: r.get(0)?,
                ts: r.get(1)?,
                actor: r.get(2)?,
                capability: r.get(3)?,
                risk: r.get(4)?,
                decision: r.get(5)?,
                outcome: r.get(6)?,
                hash: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Recompute every hash and link from the genesis record.
    pub fn verify_chain(&self) -> Result<ChainStatus> {
        let mut stmt = self.conn.prepare(
            "SELECT seq, ts, task_id, actor, capability, targets, risk, decision, approved_by,
                    outcome, detail, prev_hash, hash
             FROM audit_log ORDER BY seq ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut expected_prev = GENESIS_HASH.to_owned();
        let mut expected_seq = 1_i64;
        let mut records = 0_u64;
        while let Some(r) = rows.next()? {
            let row = Row {
                seq: r.get(0)?,
                ts: r.get(1)?,
                task_id: r.get(2)?,
                actor: r.get(3)?,
                capability: r.get(4)?,
                targets: r.get(5)?,
                risk: r.get(6)?,
                decision: r.get(7)?,
                approved_by: r.get(8)?,
                outcome: r.get(9)?,
                detail: r.get(10)?,
            };
            let prev_hash: String = r.get(11)?;
            let hash: String = r.get(12)?;
            if row.seq != expected_seq || prev_hash != expected_prev || row.hash(&prev_hash) != hash
            {
                return Ok(ChainStatus::Broken { at_seq: row.seq });
            }
            expected_prev = hash;
            expected_seq += 1;
            records += 1;
        }
        Ok(ChainStatus::Valid { records })
    }
}

struct Row {
    seq: i64,
    ts: i64,
    task_id: Option<i64>,
    actor: String,
    capability: String,
    targets: String,
    risk: String,
    decision: String,
    approved_by: Option<String>,
    outcome: String,
    detail: Option<String>,
}

impl Row {
    /// sha256 over prev_hash and a length-prefixed encoding of every field, so field
    /// boundaries cannot be shifted to forge a collision.
    fn hash(&self, prev_hash: &str) -> String {
        let mut h = Sha256::new();
        let mut field = |s: &str| {
            h.update((s.len() as u64).to_le_bytes());
            h.update(s.as_bytes());
        };
        field(prev_hash);
        field(&self.seq.to_string());
        field(&self.ts.to_string());
        field(&opt_i64(self.task_id));
        field(&self.actor);
        field(&self.capability);
        field(&self.targets);
        field(&self.risk);
        field(&self.decision);
        field(&opt_str(&self.approved_by));
        field(&self.outcome);
        field(&opt_str(&self.detail));
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
}

fn opt_i64(v: Option<i64>) -> String {
    v.map_or_else(|| "\u{0}none".to_owned(), |n| n.to_string())
}

fn opt_str(v: &Option<String>) -> String {
    v.clone().unwrap_or_else(|| "\u{0}none".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hamza_db::Database;

    fn entry(n: i64) -> AuditEntry {
        AuditEntry {
            ts: 1_700_000_000 + n,
            task_id: Some(n),
            actor: "hamza-core".into(),
            capability: "storage.scan".into(),
            targets: vec![format!("/Users/test/Downloads/{n}")],
            risk: "READ_ONLY".into(),
            decision: AuditDecision::Auto,
            approved_by: None,
            outcome: "ok".into(),
            detail: None,
        }
    }

    #[test]
    fn append_assigns_sequence_and_links_hashes() {
        let db = Database::open_in_memory().unwrap();
        let log = AuditLog::new(db.conn());
        let a = log.append(&entry(1)).unwrap();
        let b = log.append(&entry(2)).unwrap();
        assert_eq!((a.seq, b.seq), (1, 2));
        assert_ne!(a.hash, b.hash);
        assert_eq!(a.hash.len(), 64);
        let prev: String = db
            .conn()
            .query_row("SELECT prev_hash FROM audit_log WHERE seq = 2", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(prev, a.hash);
        assert_eq!(log.count().unwrap(), 2);
        assert_eq!(
            log.verify_chain().unwrap(),
            ChainStatus::Valid { records: 2 }
        );
    }

    #[test]
    fn empty_log_verifies() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(
            AuditLog::new(db.conn()).verify_chain().unwrap(),
            ChainStatus::Valid { records: 0 }
        );
    }

    #[test]
    fn recent_returns_newest_first() {
        let db = Database::open_in_memory().unwrap();
        let log = AuditLog::new(db.conn());
        for n in 1..=5 {
            log.append(&entry(n)).unwrap();
        }
        let recent = log.recent(2).unwrap();
        assert_eq!(recent.iter().map(|r| r.seq).collect::<Vec<_>>(), vec![5, 4]);
    }

    #[test]
    fn update_and_delete_are_blocked_by_triggers() {
        let db = Database::open_in_memory().unwrap();
        let log = AuditLog::new(db.conn());
        log.append(&entry(1)).unwrap();
        assert!(
            db.conn()
                .execute("UPDATE audit_log SET outcome = 'x'", [])
                .is_err()
        );
        assert!(db.conn().execute("DELETE FROM audit_log", []).is_err());
        assert_eq!(log.count().unwrap(), 1);
        assert_eq!(
            log.verify_chain().unwrap(),
            ChainStatus::Valid { records: 1 }
        );
    }

    #[test]
    fn tampering_that_bypasses_triggers_is_detected() {
        let db = Database::open_in_memory().unwrap();
        let log = AuditLog::new(db.conn());
        for n in 1..=3 {
            log.append(&entry(n)).unwrap();
        }
        // Simulate an attacker with raw file access: drop the guard and rewrite history.
        db.conn()
            .execute_batch(
                "DROP TRIGGER audit_log_no_update;
                 UPDATE audit_log SET outcome = 'nothing happened' WHERE seq = 2;",
            )
            .unwrap();
        assert_eq!(
            log.verify_chain().unwrap(),
            ChainStatus::Broken { at_seq: 2 }
        );
    }

    #[test]
    fn deleting_a_middle_record_is_detected() {
        let db = Database::open_in_memory().unwrap();
        let log = AuditLog::new(db.conn());
        for n in 1..=3 {
            log.append(&entry(n)).unwrap();
        }
        db.conn()
            .execute_batch(
                "DROP TRIGGER audit_log_no_delete;
                 DELETE FROM audit_log WHERE seq = 2;",
            )
            .unwrap();
        assert_eq!(
            log.verify_chain().unwrap(),
            ChainStatus::Broken { at_seq: 3 }
        );
    }

    #[test]
    fn schema_rejects_unknown_risk_names() {
        let db = Database::open_in_memory().unwrap();
        let mut e = entry(1);
        e.risk = "TRUST_ME".into();
        assert!(AuditLog::new(db.conn()).append(&e).is_err());
    }
}
