//! Usage ledger (PHASE_04_PLAN deliverable 3): one row per model request, including failed
//! and cancelled ones. Costs are estimates from registry prices; `None` = unknown, never guessed.

use hamza_db::rusqlite::{self, Connection, params};
use hamza_providers::Usage;
use hamza_providers::fallback::Attempt;

use crate::ipc::UsageRowView;

#[derive(Debug, Clone)]
pub struct LedgerEntry {
    pub ts: i64,
    pub task_id: Option<i64>,
    pub provider: String,
    pub model: String,
    pub task_class: String,
    pub usage: Usage,
    pub cost_usd_micros: Option<u64>,
    pub pricing_source: Option<String>,
    pub duration_ms: u64,
    pub first_token_ms: Option<u64>,
    pub retries: u32,
    pub fallback_history: Vec<Attempt>,
    pub outcome: &'static str,
    pub error_code: Option<String>,
}

fn to_i64(v: Option<u64>) -> Option<i64> {
    v.and_then(|x| i64::try_from(x).ok())
}

pub fn insert(conn: &Connection, e: &LedgerEntry) -> rusqlite::Result<i64> {
    let history = serde_json::to_string(&e.fallback_history).unwrap_or_else(|_| "[]".into());
    conn.execute(
        "INSERT INTO usage_ledger (ts, task_id, provider, model, task_class, input_tokens,
             output_tokens, cached_input_tokens, cache_write_tokens, cost_usd_micros,
             pricing_source, duration_ms, first_token_ms, retries, fallback_history, outcome,
             error_code)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        params![
            e.ts,
            e.task_id,
            e.provider,
            e.model,
            e.task_class,
            to_i64(e.usage.input_tokens),
            to_i64(e.usage.output_tokens),
            to_i64(e.usage.cached_input_tokens),
            to_i64(e.usage.cache_write_tokens),
            to_i64(e.cost_usd_micros),
            e.pricing_source,
            to_i64(Some(e.duration_ms)),
            to_i64(e.first_token_ms),
            e.retries,
            history,
            e.outcome,
            e.error_code
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Spend in the current calendar month (UTC) for `provider`: (known cost in micro-USD,
/// number of requests whose cost is unknown).
pub fn month_spend(conn: &Connection, provider: &str) -> rusqlite::Result<(u64, u64)> {
    conn.query_row(
        "SELECT COALESCE(SUM(cost_usd_micros), 0),
                COALESCE(SUM(CASE WHEN cost_usd_micros IS NULL AND outcome = 'ok' THEN 1 END), 0)
         FROM usage_ledger
         WHERE provider = ?1 AND ts >= CAST(strftime('%s', 'now', 'start of month') AS INTEGER)",
        [provider],
        |r| {
            Ok((
                u64::try_from(r.get::<_, i64>(0)?).unwrap_or(0),
                u64::try_from(r.get::<_, i64>(1)?).unwrap_or(0),
            ))
        },
    )
}

pub fn recent(conn: &Connection, limit: u32) -> rusqlite::Result<Vec<UsageRowView>> {
    let mut stmt = conn.prepare(
        "SELECT id, ts, provider, model, task_class, input_tokens, output_tokens,
                cached_input_tokens, cache_write_tokens, cost_usd_micros, duration_ms,
                first_token_ms, retries, fallback_history, outcome, error_code, task_id
         FROM usage_ledger ORDER BY id DESC LIMIT ?1",
    )?;
    let u = |v: Option<i64>| v.and_then(|x| u64::try_from(x).ok());
    let rows = stmt.query_map([limit], |r| {
        let history: String = r.get(13)?;
        // Failed attempts before the one that served the answer (fallbacks + retries).
        let fallback_count = serde_json::from_str::<Vec<Attempt>>(&history)
            .map(|v| v.iter().filter(|a| a.error_code.is_some()).count())
            .unwrap_or(0);
        Ok(UsageRowView {
            id: r.get(0)?,
            ts: r.get(1)?,
            provider: r.get(2)?,
            model: r.get(3)?,
            task_class: r.get(4)?,
            input_tokens: u(r.get(5)?),
            output_tokens: u(r.get(6)?),
            cached_input_tokens: u(r.get(7)?),
            cache_write_tokens: u(r.get(8)?),
            cost_usd_micros: u(r.get(9)?),
            duration_ms: u(r.get(10)?).unwrap_or(0),
            first_token_ms: u(r.get(11)?),
            retries: r.get(12)?,
            fallback_count: u32::try_from(fallback_count).unwrap_or(u32::MAX),
            outcome: r.get(14)?,
            error_code: r.get(15)?,
            task_id: r.get(16)?,
        })
    })?;
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hamza_db::Database;

    #[test]
    fn rows_round_trip_with_unknown_cost() {
        let db = Database::open_in_memory().unwrap();
        let now = hamza_db::now_unix();
        let mut e = LedgerEntry {
            ts: now,
            task_id: None,
            provider: "ollama".into(),
            model: "qwen3:8b".into(),
            task_class: "simple_chat".into(),
            usage: Usage {
                input_tokens: Some(10),
                output_tokens: Some(5),
                cached_input_tokens: Some(0),
                cache_write_tokens: None,
            },
            cost_usd_micros: Some(0),
            pricing_source: Some("local".into()),
            duration_ms: 1200,
            first_token_ms: Some(300),
            retries: 0,
            fallback_history: vec![],
            outcome: "ok",
            error_code: None,
        };
        insert(db.conn(), &e).unwrap();
        e.provider = "anthropic".into();
        e.cost_usd_micros = None;
        insert(db.conn(), &e).unwrap();
        e.cost_usd_micros = Some(1500);
        insert(db.conn(), &e).unwrap();
        let rows = recent(db.conn(), 10).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].cached_input_tokens, Some(0));
        assert_eq!(rows[2].cache_write_tokens, None);
        assert_eq!(rows[1].cost_usd_micros, None);
        assert_eq!(month_spend(db.conn(), "anthropic").unwrap(), (1500, 1));
        assert_eq!(month_spend(db.conn(), "ollama").unwrap(), (0, 0));
    }
}
