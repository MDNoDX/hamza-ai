//! Append-only audit log (SECURITY_ARCHITECTURE §9).
//!
//! Rows live in the `audit_log` table created by `hamza-db` migrations, where SQL triggers
//! reject UPDATE and DELETE. Each row also carries `hash = sha256(prev_hash || record)`, so
//! tampering that bypasses the triggers (e.g. editing the file directly) is detected by
//! [`AuditLog::verify_chain`]. This crate exposes no update or delete operation.
//!
//! The chain alone cannot see the newest rows being cut off or the file being swapped for an
//! older copy (K12). [`AuditLog::append_anchored`] therefore also writes the chain head to an
//! [`AnchorStore`] outside SQLite (the core uses the Keychain), and
//! [`AuditLog::verify_chain_anchored`] checks the database against it.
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
    #[error(transparent)]
    Anchor(#[from] AnchorError),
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

/// Filters for [`AuditLog::search`]; every field narrows the result.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuditQuery {
    /// Only records older than this (paging: pass the last `seq` seen).
    pub before_seq: Option<i64>,
    /// Only records at or after this Unix time.
    pub since_ts: Option<i64>,
    /// Capability starts with any of these (e.g. `"media."`); empty = all.
    pub capability_prefixes: Vec<String>,
    /// Substring of the outcome, targets or capability (case-insensitive for ASCII).
    pub text: Option<String>,
    pub limit: u32,
}

/// One record with its targets, for the activity history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AuditRow {
    pub seq: i64,
    pub ts: i64,
    pub actor: String,
    pub capability: String,
    pub targets: Vec<String>,
    pub risk: String,
    pub decision: String,
    pub approved_by: Option<String>,
    pub outcome: String,
}

/// Escape LIKE wildcards so user text matches literally (`\` is the escape character).
fn like_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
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

/// Chain status including the external anchor check (K12). Superset of [`ChainStatus`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum AnchoredChainStatus {
    /// Chain verifies and matches the anchor. `anchored_seq < records` means the anchor lags
    /// (crash or anchor-store failure after a commit); records after it are hash-linked but
    /// not externally anchored.
    Valid { records: u64, anchored_seq: i64 },
    /// First sequence number whose hash or link does not verify.
    Broken { at_seq: i64 },
    /// The anchor names a record beyond the current head: newest rows were cut off, or the
    /// database was replaced by an older copy.
    Truncated { anchored_seq: i64, last_seq: i64 },
    /// The record at the anchored seq has a different hash: the database was replaced or
    /// rewritten and re-hashed.
    AnchorMismatch { at_seq: i64 },
    /// The chain verifies but has never been anchored (log created before K12). Call
    /// [`AuditLog::initialize_anchor`] once to anchor the verified head.
    Unanchored { records: u64 },
}

impl AnchoredChainStatus {
    pub fn is_valid(&self) -> bool {
        matches!(self, AnchoredChainStatus::Valid { .. })
    }
}

/// Chain head stored outside SQLite (the core keeps it in the macOS Keychain) so that a
/// rollback or truncation of the database file cannot roll it back too.
///
/// `seq = 0` with [`GENESIS_HASH`] anchors an empty log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub seq: i64,
    pub hash: String,
}

impl Anchor {
    pub fn genesis() -> Self {
        Anchor {
            seq: 0,
            hash: GENESIS_HASH.to_owned(),
        }
    }

    /// Storage encoding: `<seq>:<hash>`.
    pub fn encode(&self) -> String {
        format!("{}:{}", self.seq, self.hash)
    }

    /// Parse `<seq>:<hash>`; `seq` must be non-negative and `hash` 64 lowercase hex chars.
    pub fn decode(s: &str) -> std::result::Result<Self, AnchorError> {
        let (seq, hash) = s.split_once(':').ok_or(AnchorError::Malformed)?;
        let seq: i64 = seq.parse().map_err(|_| AnchorError::Malformed)?;
        let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
        if seq < 0 || hash.len() != 64 || !hash.chars().all(hex) {
            return Err(AnchorError::Malformed);
        }
        Ok(Anchor {
            seq,
            hash: hash.to_owned(),
        })
    }
}

#[derive(Debug, Error)]
pub enum AnchorError {
    /// The backing store could not be read or written. The message must never contain
    /// secret material.
    #[error("anchor store unavailable: {0}")]
    Unavailable(String),
    #[error("stored audit anchor is malformed")]
    Malformed,
}

/// Where the chain anchor lives. Object-safe; implementations must be thread-safe because
/// the core shares one store across IPC handlers.
pub trait AnchorStore: Send + Sync {
    fn load(&self) -> std::result::Result<Option<Anchor>, AnchorError>;
    fn store(&self, anchor: &Anchor) -> std::result::Result<(), AnchorError>;
}

/// In-memory anchor store for tests.
#[derive(Debug, Default)]
pub struct MemoryAnchorStore {
    inner: std::sync::Mutex<Option<Anchor>>,
}

impl MemoryAnchorStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(anchor: Anchor) -> Self {
        Self {
            inner: std::sync::Mutex::new(Some(anchor)),
        }
    }
}

impl AnchorStore for MemoryAnchorStore {
    fn load(&self) -> std::result::Result<Option<Anchor>, AnchorError> {
        self.inner
            .lock()
            .map(|g| g.clone())
            .map_err(|_| AnchorError::Unavailable("lock poisoned".into()))
    }

    fn store(&self, anchor: &Anchor) -> std::result::Result<(), AnchorError> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| AnchorError::Unavailable("lock poisoned".into()))?;
        *g = Some(anchor.clone());
        Ok(())
    }
}

/// Result of [`AuditLog::append_anchored`]. The record is always committed.
#[derive(Debug)]
pub struct AnchoredAppend {
    pub record: AuditRecord,
    pub anchor: AnchorUpdate,
}

#[derive(Debug)]
pub enum AnchorUpdate {
    /// The anchor now names the new record.
    Advanced,
    /// The head before this append did not match the anchor (truncation, replaced DB) or
    /// the log was never anchored; the anchor was left untouched. Run
    /// [`AuditLog::verify_chain_anchored`] and surface the result.
    Withheld,
    /// Reading or writing the anchor failed; the anchor lags the head.
    Failed(AnchorError),
}

pub struct AuditLog<'c> {
    conn: &'c Connection,
}

impl<'c> AuditLog<'c> {
    pub fn new(conn: &'c Connection) -> Self {
        Self { conn }
    }

    /// Append one record atomically and return it with its sequence number and hash.
    ///
    /// Does not touch the chain anchor; production callers use [`AuditLog::append_anchored`].
    pub fn append(&self, entry: &AuditEntry) -> Result<AuditRecord> {
        // IMMEDIATE: take the write lock before reading the chain head.
        let tx = Transaction::new_unchecked(self.conn, TransactionBehavior::Immediate)?;
        let (record, _) = insert_next(&tx, entry)?;
        tx.commit()?;
        Ok(record)
    }

    /// Append one record and then move the chain anchor to it (K12).
    ///
    /// The record is committed to SQLite first; the anchor is written after the commit, so a
    /// crash in between leaves the anchor one record behind, which verification accepts.
    ///
    /// The anchor only advances when the head before this append is consistent with the
    /// stored anchor (or the log is empty and was never anchored). Otherwise the record is
    /// still appended, so evidence is never dropped, but the anchor is left untouched
    /// ([`AnchorUpdate::Withheld`]) and [`AuditLog::verify_chain_anchored`] keeps reporting
    /// the problem. A broken or truncated chain is never re-anchored here.
    ///
    /// Callers must serialise appends (the core holds the connection behind a mutex);
    /// concurrent appenders could otherwise store anchors out of order.
    pub fn append_anchored(
        &self,
        entry: &AuditEntry,
        anchors: &dyn AnchorStore,
    ) -> Result<AnchoredAppend> {
        let tx = Transaction::new_unchecked(self.conn, TransactionBehavior::Immediate)?;
        // An unreadable anchor must not drop the record: append first, report afterwards.
        let loaded = anchors.load();
        let (record, prev_head) = insert_next(&tx, entry)?;
        let consistent = match &loaded {
            Err(_) => false,
            Ok(None) => prev_head.is_none(),
            Ok(Some(a)) => {
                let head_seq = prev_head.as_ref().map_or(0, |(s, _)| *s);
                (0..=head_seq).contains(&a.seq) && anchored_hash_matches(&tx, a)?
            }
        };
        tx.commit()?;
        let anchor = match loaded {
            Err(e) => AnchorUpdate::Failed(e),
            Ok(_) if !consistent => AnchorUpdate::Withheld,
            Ok(_) => match anchors.store(&Anchor {
                seq: record.seq,
                hash: record.hash.clone(),
            }) {
                Ok(()) => AnchorUpdate::Advanced,
                Err(e) => AnchorUpdate::Failed(e),
            },
        };
        Ok(AnchoredAppend { record, anchor })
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

    /// Records matching `q`, newest first, at most `q.limit` (1..=200). Read-only.
    pub fn search(&self, q: &AuditQuery) -> Result<Vec<AuditRow>> {
        let mut sql = String::from(
            "SELECT seq, ts, actor, capability, targets, risk, decision, approved_by, outcome
             FROM audit_log WHERE 1 = 1",
        );
        let mut args: Vec<rusqlite::types::Value> = Vec::new();
        if let Some(before) = q.before_seq {
            sql.push_str(" AND seq < ?");
            args.push(before.into());
        }
        if let Some(since) = q.since_ts {
            sql.push_str(" AND ts >= ?");
            args.push(since.into());
        }
        if !q.capability_prefixes.is_empty() {
            let ors: Vec<&str> = q
                .capability_prefixes
                .iter()
                .map(|_| "capability LIKE ? ESCAPE '\\'")
                .collect();
            sql.push_str(&format!(" AND ({})", ors.join(" OR ")));
            for p in &q.capability_prefixes {
                args.push(format!("{}%", like_escape(p)).into());
            }
        }
        if let Some(text) = q.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            sql.push_str(
                " AND (outcome LIKE ? ESCAPE '\\' OR targets LIKE ? ESCAPE '\\' \
                 OR capability LIKE ? ESCAPE '\\')",
            );
            let pat = format!("%{}%", like_escape(text));
            args.extend([pat.clone().into(), pat.clone().into(), pat.into()]);
        }
        sql.push_str(" ORDER BY seq DESC LIMIT ?");
        args.push(i64::from(q.limit.clamp(1, 200)).into());
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args), |r| {
            let targets: String = r.get(4)?;
            Ok(AuditRow {
                seq: r.get(0)?,
                ts: r.get(1)?,
                actor: r.get(2)?,
                capability: r.get(3)?,
                targets: serde_json::from_str(&targets).unwrap_or_default(),
                risk: r.get(5)?,
                decision: r.get(6)?,
                approved_by: r.get(7)?,
                outcome: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Recompute every hash and link from the genesis record.
    pub fn verify_chain(&self) -> Result<ChainStatus> {
        Ok(self.verify_chain_since(None)?.0)
    }

    /// Verify the records after `since` (a head verified earlier), linking from its hash, and
    /// confirm the record at `since.seq` still carries that hash. `None` verifies everything.
    /// Returns the status (record count = head seq) and the new head when valid.
    ///
    /// Incremental checks detect appends that do not link, a rewritten tail and anything that
    /// changes the hash at `since.seq` (any re-hashed rewrite of earlier rows does), but not an
    /// in-place edit of an earlier row that leaves later hashes alone: callers must still run
    /// a full check from time to time.
    pub fn verify_chain_since(
        &self,
        since: Option<&Anchor>,
    ) -> Result<(ChainStatus, Option<Anchor>)> {
        let (from_seq, from_hash) = match since {
            Some(a) if a.seq > 0 => {
                if !anchored_hash_matches(self.conn, a)? {
                    return Ok((ChainStatus::Broken { at_seq: a.seq }, None));
                }
                (a.seq, a.hash.clone())
            }
            _ => (0, GENESIS_HASH.to_owned()),
        };
        let mut stmt = self.conn.prepare(
            "SELECT seq, ts, task_id, actor, capability, targets, risk, decision, approved_by,
                    outcome, detail, prev_hash, hash
             FROM audit_log WHERE seq > ?1 ORDER BY seq ASC",
        )?;
        let mut rows = stmt.query([from_seq])?;
        let mut expected_prev = from_hash;
        let mut expected_seq = from_seq + 1;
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
                return Ok((ChainStatus::Broken { at_seq: row.seq }, None));
            }
            expected_prev = hash;
            expected_seq += 1;
        }
        let last_seq = expected_seq - 1;
        // A row at or below `from_seq` that vanished shows up as a hash mismatch above; a
        // shorter table than `from_seq` means the verified head itself is gone.
        let records = u64::try_from(last_seq).unwrap_or(0);
        Ok((
            ChainStatus::Valid { records },
            Some(Anchor {
                seq: last_seq,
                hash: expected_prev,
            }),
        ))
    }

    /// Like [`AuditLog::verify_chain_anchored`], but only re-verifies records after `since`
    /// (see [`AuditLog::verify_chain_since`] for what this does not detect). Returns the
    /// status and the verified head to pass next time.
    pub fn verify_chain_anchored_since(
        &self,
        anchors: &dyn AnchorStore,
        since: Option<&Anchor>,
    ) -> Result<(AnchoredChainStatus, Option<Anchor>)> {
        let anchor = anchors.load()?;
        let (chain, head) = self.verify_chain_since(since)?;
        let status = self.compare_anchor(chain, anchor.as_ref())?;
        let head = matches!(status, AnchoredChainStatus::Valid { .. })
            .then_some(head)
            .flatten();
        Ok((status, head))
    }

    /// Verify the hash chain and check it against the externally stored anchor (K12).
    ///
    /// Detects, in addition to [`AuditLog::verify_chain`]: tail truncation (head below the
    /// anchor) and replacement of the database with an older or rewritten copy (record at
    /// the anchored seq has a different hash). An anchor that lags the head is accepted as
    /// long as the record it names still carries the anchored hash.
    pub fn verify_chain_anchored(&self, anchors: &dyn AnchorStore) -> Result<AnchoredChainStatus> {
        let anchor = anchors.load()?;
        self.check_against(anchor.as_ref())
    }

    /// Anchor the current head of an existing, never-anchored log (first run after the
    /// upgrade that introduced K12), but only if the chain verifies.
    ///
    /// Returns the status after the call: `Valid` if the anchor was written or was already
    /// in place. Any other status (`Broken`, `Truncated`, `AnchorMismatch`) is returned
    /// unchanged and nothing is written: a damaged chain is never silently re-anchored.
    pub fn initialize_anchor(&self, anchors: &dyn AnchorStore) -> Result<AnchoredChainStatus> {
        // Hold the write lock so the verified head cannot move before it is anchored.
        let tx = Transaction::new_unchecked(self.conn, TransactionBehavior::Immediate)?;
        let status = self.check_against(anchors.load()?.as_ref())?;
        let AnchoredChainStatus::Unanchored { records } = status else {
            tx.commit()?;
            return Ok(status);
        };
        let anchor = head(&tx)?.map_or_else(Anchor::genesis, |(seq, hash)| Anchor { seq, hash });
        anchors.store(&anchor)?;
        tx.commit()?;
        Ok(AnchoredChainStatus::Valid {
            records,
            anchored_seq: anchor.seq,
        })
    }

    /// Point the anchor at this log's head although it named another log (the app's data was
    /// removed and HAMZA was installed again). Only for an explicit decision of the owner: the
    /// caller decides when it is allowed and records it. A chain that does not verify is
    /// returned as `Broken` and nothing is written.
    pub fn adopt_anchor(&self, anchors: &dyn AnchorStore) -> Result<AnchoredChainStatus> {
        let tx = Transaction::new_unchecked(self.conn, TransactionBehavior::Immediate)?;
        let records = match self.verify_chain()? {
            ChainStatus::Broken { at_seq } => return Ok(AnchoredChainStatus::Broken { at_seq }),
            ChainStatus::Valid { records } => records,
        };
        let anchor = head(&tx)?.map_or_else(Anchor::genesis, |(seq, hash)| Anchor { seq, hash });
        anchors.store(&anchor)?;
        tx.commit()?;
        Ok(AnchoredChainStatus::Valid {
            records,
            anchored_seq: anchor.seq,
        })
    }

    fn check_against(&self, anchor: Option<&Anchor>) -> Result<AnchoredChainStatus> {
        let chain = self.verify_chain()?;
        self.compare_anchor(chain, anchor)
    }

    fn compare_anchor(
        &self,
        chain: ChainStatus,
        anchor: Option<&Anchor>,
    ) -> Result<AnchoredChainStatus> {
        let records = match chain {
            ChainStatus::Broken { at_seq } => return Ok(AnchoredChainStatus::Broken { at_seq }),
            ChainStatus::Valid { records } => records,
        };
        let Some(anchor) = anchor else {
            return Ok(AnchoredChainStatus::Unanchored { records });
        };
        // A valid chain is contiguous from seq 1, so the head seq equals the record count.
        let last_seq = i64::try_from(records).unwrap_or(i64::MAX);
        if anchor.seq < 0 {
            return Ok(AnchoredChainStatus::AnchorMismatch { at_seq: anchor.seq });
        }
        if anchor.seq > last_seq {
            return Ok(AnchoredChainStatus::Truncated {
                anchored_seq: anchor.seq,
                last_seq,
            });
        }
        if !anchored_hash_matches(self.conn, anchor)? {
            return Ok(AnchoredChainStatus::AnchorMismatch { at_seq: anchor.seq });
        }
        Ok(AnchoredChainStatus::Valid {
            records,
            anchored_seq: anchor.seq,
        })
    }
}

/// Insert the next record inside `tx`; returns it and the head it was linked to.
fn insert_next(
    tx: &Connection,
    entry: &AuditEntry,
) -> Result<(AuditRecord, Option<(i64, String)>)> {
    let targets = serde_json::to_string(&entry.targets)?;
    let prev_head = head(tx)?;
    let (seq, prev_hash) = match &prev_head {
        Some((s, h)) => (s + 1, h.clone()),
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
    let record = AuditRecord {
        seq,
        ts: row.ts,
        actor: row.actor,
        capability: row.capability,
        risk: row.risk,
        decision: row.decision,
        outcome: row.outcome,
        hash,
    };
    Ok((record, prev_head))
}

fn head(conn: &Connection) -> Result<Option<(i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT seq, hash FROM audit_log ORDER BY seq DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

/// Does the record at `anchor.seq` carry `anchor.hash`? Seq 0 is the genesis anchor of an
/// empty log.
fn anchored_hash_matches(conn: &Connection, anchor: &Anchor) -> Result<bool> {
    if anchor.seq == 0 {
        return Ok(anchor.hash == GENESIS_HASH);
    }
    let stored: Option<String> = conn
        .query_row(
            "SELECT hash FROM audit_log WHERE seq = ?1",
            [anchor.seq],
            |r| r.get(0),
        )
        .optional()?;
    Ok(stored.as_deref() == Some(anchor.hash.as_str()))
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
    fn search_filters_pages_and_matches_text_literally() {
        let db = Database::open_in_memory().unwrap();
        let log = AuditLog::new(db.conn());
        for (n, cap, outcome) in [
            (1, "storage.scan", "ok"),
            (2, "media.gif", "created"),
            (3, "audio.process", "created 100%"),
            (4, "media.gif", "not created: media_failed"),
            (5, "voice.asr", "transcribed"),
        ] {
            log.append(&AuditEntry {
                capability: cap.into(),
                outcome: outcome.into(),
                ..entry(n)
            })
            .unwrap();
        }
        let seqs = |q: AuditQuery| -> Vec<i64> {
            log.search(&AuditQuery { limit: 50, ..q })
                .unwrap()
                .iter()
                .map(|r| r.seq)
                .collect()
        };
        assert_eq!(seqs(AuditQuery::default()), vec![5, 4, 3, 2, 1]);
        let studio = vec!["media.".to_owned(), "audio.".to_owned()];
        assert_eq!(
            seqs(AuditQuery {
                capability_prefixes: studio.clone(),
                ..Default::default()
            }),
            vec![4, 3, 2]
        );
        assert_eq!(
            seqs(AuditQuery {
                capability_prefixes: studio,
                before_seq: Some(4),
                ..Default::default()
            }),
            vec![3, 2]
        );
        assert_eq!(
            seqs(AuditQuery {
                since_ts: Some(1_700_000_004),
                ..Default::default()
            }),
            vec![5, 4]
        );
        // `%` and `_` are literal, not wildcards.
        assert_eq!(
            seqs(AuditQuery {
                text: Some("100%".into()),
                ..Default::default()
            }),
            vec![3]
        );
        assert_eq!(
            seqs(AuditQuery {
                text: Some("media_".into()),
                ..Default::default()
            }),
            vec![4]
        );
        assert_eq!(
            seqs(AuditQuery {
                text: Some("Downloads/2".into()),
                ..Default::default()
            }),
            vec![2]
        );
        let row = &log
            .search(&AuditQuery {
                limit: 1,
                ..Default::default()
            })
            .unwrap()[0];
        assert_eq!(row.targets, vec!["/Users/test/Downloads/5".to_owned()]);
        assert_eq!(
            log.search(&AuditQuery {
                limit: 0,
                ..Default::default()
            })
            .unwrap()
            .len(),
            1
        );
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

    // ---- K12: external chain anchor ----

    fn anchored(n: i64) -> (Database, MemoryAnchorStore) {
        let db = Database::open_in_memory().unwrap();
        let store = MemoryAnchorStore::new();
        let log = AuditLog::new(db.conn());
        for i in 1..=n {
            let r = log.append_anchored(&entry(i), &store).unwrap();
            assert!(matches!(r.anchor, AnchorUpdate::Advanced));
        }
        (db, store)
    }

    struct FailingStore;
    impl AnchorStore for FailingStore {
        fn load(&self) -> std::result::Result<Option<Anchor>, AnchorError> {
            Ok(None)
        }
        fn store(&self, _: &Anchor) -> std::result::Result<(), AnchorError> {
            Err(AnchorError::Unavailable("keychain locked".into()))
        }
    }

    struct UnreadableStore;
    impl AnchorStore for UnreadableStore {
        fn load(&self) -> std::result::Result<Option<Anchor>, AnchorError> {
            Err(AnchorError::Unavailable("keychain locked".into()))
        }
        fn store(&self, _: &Anchor) -> std::result::Result<(), AnchorError> {
            Err(AnchorError::Unavailable("keychain locked".into()))
        }
    }

    fn truncate_tail(db: &Database, keep: i64) {
        // Simulate file-level tampering: drop the guard, cut the newest rows.
        db.conn()
            .execute_batch(&format!(
                "DROP TRIGGER audit_log_no_delete; DELETE FROM audit_log WHERE seq > {keep};"
            ))
            .unwrap();
    }

    #[test]
    fn incremental_check_follows_appends_and_catches_tail_rewrites() {
        let (db, store) = anchored(3);
        let log = AuditLog::new(db.conn());
        let (st, head) = log.verify_chain_anchored_since(&store, None).unwrap();
        assert!(matches!(st, AnchoredChainStatus::Valid { records: 3, .. }));
        let head = head.unwrap();
        assert_eq!(head.seq, 3);
        for i in 4..=5 {
            log.append_anchored(&entry(i), &store).unwrap();
        }
        let (st, head2) = log
            .verify_chain_anchored_since(&store, Some(&head))
            .unwrap();
        assert!(matches!(st, AnchoredChainStatus::Valid { records: 5, .. }));
        assert_eq!(head2.as_ref().unwrap().seq, 5);
        // Rewrite a record after the verified head without re-hashing: caught.
        db.conn()
            .execute_batch(
                "DROP TRIGGER audit_log_no_update;
                 UPDATE audit_log SET outcome = 'nothing happened' WHERE seq = 4;",
            )
            .unwrap();
        let (st, h) = log
            .verify_chain_anchored_since(&store, Some(&head))
            .unwrap();
        assert!(matches!(st, AnchoredChainStatus::Broken { at_seq: 4 }));
        assert!(h.is_none());
    }

    #[test]
    fn incremental_check_catches_a_changed_or_missing_verified_head() {
        let (db, store) = anchored(3);
        let log = AuditLog::new(db.conn());
        let (_, head) = log.verify_chain_anchored_since(&store, None).unwrap();
        let head = head.unwrap();
        db.conn()
            .execute_batch(
                "DROP TRIGGER audit_log_no_delete;
                 DELETE FROM audit_log WHERE seq >= 3;",
            )
            .unwrap();
        let (st, h) = log
            .verify_chain_anchored_since(&store, Some(&head))
            .unwrap();
        assert!(!matches!(st, AnchoredChainStatus::Valid { .. }));
        assert!(h.is_none());
    }

    #[test]
    fn anchored_appends_keep_anchor_in_step() {
        let (db, store) = anchored(4);
        let log = AuditLog::new(db.conn());
        let head = log.recent(1).unwrap().remove(0);
        assert_eq!(
            store.load().unwrap(),
            Some(Anchor {
                seq: 4,
                hash: head.hash
            })
        );
        assert_eq!(
            log.verify_chain_anchored(&store).unwrap(),
            AnchoredChainStatus::Valid {
                records: 4,
                anchored_seq: 4
            }
        );
        // The plain verifier is unchanged.
        assert_eq!(
            log.verify_chain().unwrap(),
            ChainStatus::Valid { records: 4 }
        );
    }

    #[test]
    fn fresh_empty_log_is_unanchored_until_first_anchored_append() {
        let db = Database::open_in_memory().unwrap();
        let store = MemoryAnchorStore::new();
        let log = AuditLog::new(db.conn());
        assert_eq!(
            log.verify_chain_anchored(&store).unwrap(),
            AnchoredChainStatus::Unanchored { records: 0 }
        );
        let r = log.append_anchored(&entry(1), &store).unwrap();
        assert!(matches!(r.anchor, AnchorUpdate::Advanced));
        assert!(log.verify_chain_anchored(&store).unwrap().is_valid());
    }

    #[test]
    fn tail_truncation_is_detected() {
        let (db, store) = anchored(5);
        truncate_tail(&db, 3);
        let log = AuditLog::new(db.conn());
        // The bare chain still looks fine: this is exactly the K12 gap.
        assert_eq!(
            log.verify_chain().unwrap(),
            ChainStatus::Valid { records: 3 }
        );
        assert_eq!(
            log.verify_chain_anchored(&store).unwrap(),
            AnchoredChainStatus::Truncated {
                anchored_seq: 5,
                last_seq: 3
            }
        );
    }

    #[test]
    fn truncation_to_empty_is_detected() {
        let (db, store) = anchored(2);
        truncate_tail(&db, 0);
        assert_eq!(
            AuditLog::new(db.conn())
                .verify_chain_anchored(&store)
                .unwrap(),
            AnchoredChainStatus::Truncated {
                anchored_seq: 2,
                last_seq: 0
            }
        );
    }

    #[test]
    fn appending_after_truncation_does_not_reanchor() {
        let (db, store) = anchored(5);
        let before = store.load().unwrap();
        truncate_tail(&db, 3);
        let log = AuditLog::new(db.conn());
        let r = log.append_anchored(&entry(10), &store).unwrap();
        assert_eq!(r.record.seq, 4);
        assert!(matches!(r.anchor, AnchorUpdate::Withheld));
        assert_eq!(store.load().unwrap(), before);
        assert_eq!(
            log.verify_chain_anchored(&store).unwrap(),
            AnchoredChainStatus::Truncated {
                anchored_seq: 5,
                last_seq: 4
            }
        );
        // Growing past the anchored seq with different records is still caught.
        for i in 11..=12 {
            let r = log.append_anchored(&entry(i), &store).unwrap();
            assert!(matches!(r.anchor, AnchorUpdate::Withheld));
        }
        assert_eq!(
            log.verify_chain_anchored(&store).unwrap(),
            AnchoredChainStatus::AnchorMismatch { at_seq: 5 }
        );
        assert_eq!(store.load().unwrap(), before);
    }

    #[test]
    fn database_replaced_by_older_copy_is_detected() {
        let (_live, store) = anchored(5);
        // An older copy of the same database: identical first three records.
        let old = Database::open_in_memory().unwrap();
        let old_log = AuditLog::new(old.conn());
        for i in 1..=3 {
            old_log.append(&entry(i)).unwrap();
        }
        assert_eq!(
            old_log.verify_chain_anchored(&store).unwrap(),
            AnchoredChainStatus::Truncated {
                anchored_seq: 5,
                last_seq: 3
            }
        );
    }

    #[test]
    fn database_replaced_by_rewritten_chain_is_detected() {
        let (_live, store) = anchored(5);
        // A forged database with the same length and a valid (re-hashed) chain.
        let forged = Database::open_in_memory().unwrap();
        let forged_log = AuditLog::new(forged.conn());
        for i in 1..=6 {
            let mut e = entry(i);
            e.outcome = "nothing happened".into();
            forged_log.append(&e).unwrap();
        }
        assert_eq!(
            forged_log.verify_chain().unwrap(),
            ChainStatus::Valid { records: 6 }
        );
        assert_eq!(
            forged_log.verify_chain_anchored(&store).unwrap(),
            AnchoredChainStatus::AnchorMismatch { at_seq: 5 }
        );
    }

    #[test]
    fn anchor_lagging_by_one_after_crash_still_verifies() {
        let (db, store) = anchored(3);
        let log = AuditLog::new(db.conn());
        // Crash between SQLite commit and anchor write == plain append.
        log.append(&entry(4)).unwrap();
        assert_eq!(
            log.verify_chain_anchored(&store).unwrap(),
            AnchoredChainStatus::Valid {
                records: 4,
                anchored_seq: 3
            }
        );
        // The next anchored append catches the anchor up.
        let r = log.append_anchored(&entry(5), &store).unwrap();
        assert!(matches!(r.anchor, AnchorUpdate::Advanced));
        assert_eq!(
            log.verify_chain_anchored(&store).unwrap(),
            AnchoredChainStatus::Valid {
                records: 5,
                anchored_seq: 5
            }
        );
    }

    #[test]
    fn anchor_store_failure_keeps_the_record() {
        let db = Database::open_in_memory().unwrap();
        let log = AuditLog::new(db.conn());
        let r = log.append_anchored(&entry(1), &FailingStore).unwrap();
        assert!(matches!(r.anchor, AnchorUpdate::Failed(_)));
        let r = log.append_anchored(&entry(2), &UnreadableStore).unwrap();
        assert!(matches!(r.anchor, AnchorUpdate::Failed(_)));
        assert_eq!(log.count().unwrap(), 2);
        assert!(log.verify_chain_anchored(&UnreadableStore).is_err());
    }

    #[test]
    fn unanchored_legacy_log_is_reported_and_initialized() {
        let db = Database::open_in_memory().unwrap();
        let store = MemoryAnchorStore::new();
        let log = AuditLog::new(db.conn());
        for i in 1..=3 {
            log.append(&entry(i)).unwrap();
        }
        assert_eq!(
            log.verify_chain_anchored(&store).unwrap(),
            AnchoredChainStatus::Unanchored { records: 3 }
        );
        // An anchored append does not silently adopt an unverified legacy head.
        let r = log.append_anchored(&entry(4), &store).unwrap();
        assert!(matches!(r.anchor, AnchorUpdate::Withheld));
        assert_eq!(store.load().unwrap(), None);

        assert_eq!(
            log.initialize_anchor(&store).unwrap(),
            AnchoredChainStatus::Valid {
                records: 4,
                anchored_seq: 4
            }
        );
        assert_eq!(store.load().unwrap().map(|a| a.seq), Some(4));
        // Idempotent once anchored.
        assert_eq!(
            log.initialize_anchor(&store).unwrap(),
            AnchoredChainStatus::Valid {
                records: 4,
                anchored_seq: 4
            }
        );
        let r = log.append_anchored(&entry(5), &store).unwrap();
        assert!(matches!(r.anchor, AnchorUpdate::Advanced));
    }

    #[test]
    fn initializing_an_empty_log_anchors_genesis() {
        let db = Database::open_in_memory().unwrap();
        let store = MemoryAnchorStore::new();
        let log = AuditLog::new(db.conn());
        assert_eq!(
            log.initialize_anchor(&store).unwrap(),
            AnchoredChainStatus::Valid {
                records: 0,
                anchored_seq: 0
            }
        );
        assert_eq!(store.load().unwrap(), Some(Anchor::genesis()));
        let r = log.append_anchored(&entry(1), &store).unwrap();
        assert!(matches!(r.anchor, AnchorUpdate::Advanced));
    }

    #[test]
    fn broken_chain_is_not_reanchored() {
        let db = Database::open_in_memory().unwrap();
        let store = MemoryAnchorStore::new();
        let log = AuditLog::new(db.conn());
        for i in 1..=3 {
            log.append(&entry(i)).unwrap();
        }
        db.conn()
            .execute_batch(
                "DROP TRIGGER audit_log_no_update;
                 UPDATE audit_log SET outcome = 'nothing happened' WHERE seq = 2;",
            )
            .unwrap();
        assert_eq!(
            log.initialize_anchor(&store).unwrap(),
            AnchoredChainStatus::Broken { at_seq: 2 }
        );
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn truncated_chain_is_not_reanchored() {
        let (db, store) = anchored(5);
        let before = store.load().unwrap();
        truncate_tail(&db, 2);
        assert_eq!(
            AuditLog::new(db.conn()).initialize_anchor(&store).unwrap(),
            AnchoredChainStatus::Truncated {
                anchored_seq: 5,
                last_seq: 2
            }
        );
        assert_eq!(store.load().unwrap(), before);
    }

    #[test]
    fn anchor_encoding_round_trips_and_rejects_garbage() {
        let a = Anchor {
            seq: 42,
            hash: "ab".repeat(32),
        };
        assert_eq!(Anchor::decode(&a.encode()).unwrap(), a);
        assert_eq!(
            Anchor::decode(&Anchor::genesis().encode()).unwrap(),
            Anchor::genesis()
        );
        for bad in [
            "",
            "42",
            "x:".to_owned().as_str(),
            &format!("-1:{}", "ab".repeat(32)),
            &format!("1:{}", "AB".repeat(32)),
            &format!("1:{}", "ab".repeat(31)),
            &format!("1:{}:", "ab".repeat(32)),
        ] {
            assert!(Anchor::decode(bad).is_err(), "{bad:?}");
        }
    }
}
