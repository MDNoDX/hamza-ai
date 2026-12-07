//! Persistence of user grants (SECURITY_ARCHITECTURE §4.1). Grants are created only from a
//! user action (Settings or "always allow" in an approval); the model never creates one.

use std::path::PathBuf;

use hamza_db::rusqlite::{self, Connection, params};
use hamza_policy::{Grant, GrantOrigin, GrantScope, RiskLevel};

fn risk_from(s: &str) -> Option<RiskLevel> {
    match s {
        "READ_ONLY" => Some(RiskLevel::ReadOnly),
        "LOW" => Some(RiskLevel::Low),
        "MODIFYING" => Some(RiskLevel::Modifying),
        // HIGH_IMPACT is refused by the schema and by Grant::new.
        _ => None,
    }
}

/// Active (not revoked, not expired) grants. Rows that no longer validate are skipped.
pub fn load_active(conn: &Connection, now: i64) -> rusqlite::Result<Vec<Grant>> {
    let mut stmt = conn.prepare(
        "SELECT capability, scope_kind, scope_value, max_risk, expires_at, origin
         FROM grants
         WHERE revoked_at IS NULL AND (expires_at IS NULL OR expires_at > ?1)
         ORDER BY id",
    )?;
    let rows = stmt.query_map([now], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<i64>>(4)?,
            r.get::<_, String>(5)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (cap, kind, value, risk, expires, origin) = row?;
        let scope = match (kind.as_str(), value) {
            ("any", None) => GrantScope::Any,
            ("path_tree", Some(v)) => GrantScope::PathTree(PathBuf::from(v)),
            ("identifier", Some(v)) => GrantScope::Identifier(v),
            _ => continue,
        };
        let origin = match origin.as_str() {
            "user_settings" => GrantOrigin::UserSettings,
            "user_approval" => GrantOrigin::UserApproval,
            _ => continue,
        };
        let Some(risk) = risk_from(&risk) else {
            continue;
        };
        if let Ok(g) = Grant::new(cap, scope, risk, expires, origin) {
            out.push(g);
        }
    }
    Ok(out)
}

pub fn insert(conn: &Connection, grant: &Grant, now: i64) -> rusqlite::Result<i64> {
    let (kind, value) = match grant.scope() {
        GrantScope::Any => ("any", None),
        GrantScope::PathTree(p) => ("path_tree", Some(p.display().to_string())),
        GrantScope::Identifier(i) => ("identifier", Some(i.clone())),
    };
    let origin = match grant.origin() {
        GrantOrigin::UserSettings => "user_settings",
        GrantOrigin::UserApproval => "user_approval",
    };
    conn.execute(
        "INSERT INTO grants (capability, scope_kind, scope_value, max_risk, expires_at, origin,
                             created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            grant.capability(),
            kind,
            value,
            grant.max_risk().as_str(),
            grant.expires_at(),
            origin,
            now
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hamza_db::Database;

    #[test]
    fn round_trips_and_skips_expired() {
        let db = Database::open_in_memory().unwrap();
        let g = Grant::new(
            "notes.create",
            GrantScope::PathTree("/tmp/x".into()),
            RiskLevel::Modifying,
            None,
            GrantOrigin::UserApproval,
        )
        .unwrap();
        insert(db.conn(), &g, 1).unwrap();
        let expired = Grant::new(
            "system.time",
            GrantScope::Any,
            RiskLevel::ReadOnly,
            Some(5),
            GrantOrigin::UserSettings,
        )
        .unwrap();
        insert(db.conn(), &expired, 1).unwrap();
        assert_eq!(load_active(db.conn(), 10).unwrap(), vec![g]);
    }
}
