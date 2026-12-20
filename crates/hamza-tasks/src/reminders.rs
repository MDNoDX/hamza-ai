//! Phase 12a reminders: when they fire (local calendar time) and where they are kept.
//!
//! A reminder has a first time and a repeat rule. Repeats keep the first time's local time of day
//! (and its weekday for `weekly`), so "every day at 09:00" stays at 09:00 across time-zone
//! offsets. Times are Unix seconds; the calendar is the Mac's local time zone.

use chrono::{Datelike, Duration, LocalResult, NaiveDate, TimeZone, Weekday};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use thiserror::Error;

/// Longest title.
pub const MAX_TITLE_CHARS: usize = 200;
/// Most reminders kept (a runaway loop cannot fill the database).
pub const MAX_REMINDERS: i64 = 500;
/// Furthest first time accepted.
pub const MAX_AHEAD_SECS: i64 = 366 * 24 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    Once,
    Daily,
    Weekdays,
    Weekly,
}

impl Repeat {
    pub fn as_str(self) -> &'static str {
        match self {
            Repeat::Once => "once",
            Repeat::Daily => "daily",
            Repeat::Weekdays => "weekdays",
            Repeat::Weekly => "weekly",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "once" => Some(Repeat::Once),
            "daily" => Some(Repeat::Daily),
            "weekdays" => Some(Repeat::Weekdays),
            "weekly" => Some(Repeat::Weekly),
            _ => None,
        }
    }
}

#[derive(Debug, Error)]
pub enum ReminderError {
    #[error("the reminder text is empty")]
    EmptyTitle,
    #[error("the reminder text is longer than {MAX_TITLE_CHARS} characters")]
    LongTitle,
    #[error("that time has already passed")]
    InPast,
    #[error("that time is more than a year away")]
    TooFar,
    #[error("there are already {MAX_REMINDERS} reminders; delete some first")]
    TooMany,
    #[error("the reminder text looks like it carries a password, code or key")]
    Secret,
    #[error("no such reminder")]
    NotFound,
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
}

impl ReminderError {
    pub fn code(&self) -> &'static str {
        match self {
            ReminderError::EmptyTitle | ReminderError::LongTitle => "reminder_title",
            ReminderError::InPast => "reminder_past",
            ReminderError::TooFar => "reminder_far",
            ReminderError::TooMany => "reminder_too_many",
            ReminderError::Secret => "reminder_secret",
            ReminderError::NotFound => "reminder_not_found",
            ReminderError::Db(_) => "internal",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: i64,
    pub title: String,
    pub repeat: Repeat,
    pub first_at: i64,
    /// Next time it fires; `None` when a one-time reminder is done.
    pub next_at: Option<i64>,
    pub enabled: bool,
    /// "user" (Tasks page) or "agent" (approved `reminder_create`).
    pub created_by: String,
    pub created_at: i64,
    pub last_fired_at: Option<i64>,
}

/// One line of text: whitespace collapsed, control characters refused.
pub fn clean_title(raw: &str) -> Result<String, ReminderError> {
    let t = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() || t.chars().any(char::is_control) {
        return Err(ReminderError::EmptyTitle);
    }
    if t.chars().count() > MAX_TITLE_CHARS {
        return Err(ReminderError::LongTitle);
    }
    // Secrets belong in the Keychain, never in SQLite.
    if hamza_policy::redact_secrets(&t) != t {
        return Err(ReminderError::Secret);
    }
    Ok(t)
}

fn matches(repeat: Repeat, day: Weekday, first_day: Weekday) -> bool {
    match repeat {
        Repeat::Once | Repeat::Daily => true,
        Repeat::Weekdays => !matches!(day, Weekday::Sat | Weekday::Sun),
        Repeat::Weekly => day == first_day,
    }
}

/// The first firing strictly after `after`, in time zone `tz`. A time that does not exist on a
/// day (a daylight-saving gap) moves to the next day that has it.
pub fn next_after<Tz: TimeZone>(tz: &Tz, first_at: i64, repeat: Repeat, after: i64) -> Option<i64> {
    if repeat == Repeat::Once {
        return (first_at > after).then_some(first_at);
    }
    let first = tz.timestamp_opt(first_at, 0).single()?;
    let time = first.time();
    let first_day = first.weekday();
    let start: NaiveDate = tz
        .timestamp_opt(after.max(first_at), 0)
        .single()?
        .date_naive();
    // A weekly rule needs at most 8 days; a DST gap can push it one more week.
    for offset in 0..16 {
        let day = start + Duration::days(offset);
        if !matches(repeat, day.weekday(), first_day) {
            continue;
        }
        let at = match tz.from_local_datetime(&day.and_time(time)) {
            LocalResult::Single(t) => t,
            LocalResult::Ambiguous(early, _) => early,
            LocalResult::None => continue,
        };
        let ts = at.timestamp();
        if ts > after && ts >= first_at {
            return Some(ts);
        }
    }
    None
}

/// The first firing at or after `first_at` itself (for a new or re-enabled reminder).
fn first_firing<Tz: TimeZone>(tz: &Tz, first_at: i64, repeat: Repeat, now: i64) -> Option<i64> {
    next_after(tz, first_at, repeat, (first_at - 1).max(now))
}

/// Check a new reminder (no database needed): the clean title and its first firing.
pub fn check_new<Tz: TimeZone>(
    tz: &Tz,
    title: &str,
    at: i64,
    repeat: Repeat,
    now: i64,
) -> Result<(String, i64), ReminderError> {
    let title = clean_title(title)?;
    if at > now + MAX_AHEAD_SECS {
        return Err(ReminderError::TooFar);
    }
    // A one-time reminder a few seconds late (the approval took a moment) still fires.
    if repeat == Repeat::Once && at < now - 120 {
        return Err(ReminderError::InPast);
    }
    let next = if repeat == Repeat::Once {
        at.max(now)
    } else {
        first_firing(tz, at, repeat, now).ok_or(ReminderError::InPast)?
    };
    Ok((title, next))
}

const COLUMNS: &str =
    "id, title, repeat, first_at, next_at, enabled, created_by, created_at, last_fired_at";

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Reminder> {
    let repeat: String = r.get(2)?;
    Ok(Reminder {
        id: r.get(0)?,
        title: r.get(1)?,
        repeat: Repeat::parse(&repeat).unwrap_or(Repeat::Once),
        first_at: r.get(3)?,
        next_at: r.get(4)?,
        enabled: r.get::<_, i64>(5)? == 1,
        created_by: r.get(6)?,
        created_at: r.get(7)?,
        last_fired_at: r.get(8)?,
    })
}

/// Stateless access to the `reminders` table.
pub struct ReminderStore<'c, Tz: TimeZone> {
    conn: &'c Connection,
    tz: Tz,
}

impl<'c> ReminderStore<'c, chrono::Local> {
    /// In the Mac's local time zone.
    pub fn local(conn: &'c Connection) -> Self {
        Self {
            conn,
            tz: chrono::Local,
        }
    }
}

impl<'c, Tz: TimeZone> ReminderStore<'c, Tz> {
    pub fn with_zone(conn: &'c Connection, tz: Tz) -> Self {
        Self { conn, tz }
    }

    /// Check a new reminder without saving it; returns the clean title and its first firing.
    pub fn check(
        &self,
        title: &str,
        at: i64,
        repeat: Repeat,
        now: i64,
    ) -> Result<(String, i64), ReminderError> {
        check_new(&self.tz, title, at, repeat, now)
    }

    pub fn insert(
        &self,
        title: &str,
        at: i64,
        repeat: Repeat,
        created_by: &str,
        now: i64,
    ) -> Result<Reminder, ReminderError> {
        let (title, next) = self.check(title, at, repeat, now)?;
        let count: i64 = self
            .conn
            .query_row("SELECT count(*) FROM reminders", [], |r| r.get(0))?;
        if count >= MAX_REMINDERS {
            return Err(ReminderError::TooMany);
        }
        let by = if created_by == "agent" {
            "agent"
        } else {
            "user"
        };
        self.conn.execute(
            "INSERT INTO reminders (title, repeat, first_at, next_at, enabled, created_by, created_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6)",
            params![title, repeat.as_str(), at, next, by, now],
        )?;
        self.get(self.conn.last_insert_rowid())
    }

    pub fn get(&self, id: i64) -> Result<Reminder, ReminderError> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM reminders WHERE id = ?1"),
                [id],
                row,
            )
            .optional()?
            .ok_or(ReminderError::NotFound)
    }

    /// Active reminders by next time, then paused and finished ones.
    pub fn list(&self) -> Result<Vec<Reminder>, ReminderError> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM reminders
             ORDER BY (enabled = 1 AND next_at IS NOT NULL) DESC, next_at, id"
        ))?;
        let rows = stmt.query_map([], row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Pause or resume. Resuming a repeating reminder skips the times it missed while paused.
    pub fn set_enabled(&self, id: i64, enabled: bool, now: i64) -> Result<Reminder, ReminderError> {
        let r = self.get(id)?;
        let next = if enabled {
            match r.repeat {
                Repeat::Once => r.next_at.filter(|_| r.last_fired_at.is_none()),
                rep => next_after(&self.tz, r.first_at, rep, now),
            }
        } else {
            r.next_at
        };
        self.conn.execute(
            "UPDATE reminders SET enabled = ?2, next_at = ?3 WHERE id = ?1",
            params![id, i64::from(enabled), next],
        )?;
        self.get(id)
    }

    pub fn delete(&self, id: i64) -> Result<(), ReminderError> {
        if self
            .conn
            .execute("DELETE FROM reminders WHERE id = ?1", [id])?
            == 0
        {
            return Err(ReminderError::NotFound);
        }
        Ok(())
    }

    /// Enabled reminders whose time has come.
    pub fn due(&self, now: i64) -> Result<Vec<Reminder>, ReminderError> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM reminders
             WHERE enabled = 1 AND next_at IS NOT NULL AND next_at <= ?1 ORDER BY next_at"
        ))?;
        let rows = stmt.query_map([now], row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Record a firing and move to the next time after `now` (missed repeats while the Mac
    /// slept fire once, not once per missed day).
    pub fn mark_fired(&self, id: i64, now: i64) -> Result<Reminder, ReminderError> {
        let r = self.get(id)?;
        let next = match r.repeat {
            Repeat::Once => None,
            rep => next_after(&self.tz, r.first_at, rep, now),
        };
        self.conn.execute(
            "UPDATE reminders SET next_at = ?2, last_fired_at = ?3 WHERE id = ?1",
            params![id, next, now],
        )?;
        self.get(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    fn tashkent() -> FixedOffset {
        FixedOffset::east_opt(5 * 3600).unwrap()
    }

    /// Unix time of a Tashkent wall-clock time.
    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> i64 {
        tashkent()
            .with_ymd_and_hms(y, m, d, h, min, 0)
            .single()
            .unwrap()
            .timestamp()
    }

    #[test]
    fn repeats_keep_the_local_time_and_skip_to_the_next_matching_day() {
        let tz = tashkent();
        // Sunday 2026-12-20 09:00.
        let first = at(2026, 12, 20, 9, 0);
        assert_eq!(next_after(&tz, first, Repeat::Once, first - 1), Some(first));
        assert_eq!(next_after(&tz, first, Repeat::Once, first), None);
        assert_eq!(
            next_after(&tz, first, Repeat::Daily, first),
            Some(at(2026, 12, 21, 9, 0))
        );
        // Weekdays from Sunday: Monday.
        assert_eq!(
            next_after(&tz, first, Repeat::Weekdays, first - 1),
            Some(at(2026, 12, 21, 9, 0))
        );
        // Friday 10:00 → Monday 09:00.
        assert_eq!(
            next_after(&tz, first, Repeat::Weekdays, at(2026, 12, 25, 10, 0)),
            Some(at(2026, 12, 28, 9, 0))
        );
        assert_eq!(
            next_after(&tz, first, Repeat::Weekly, first),
            Some(at(2026, 12, 27, 9, 0))
        );
        // After a long sleep: the next one after now, not the missed ones.
        assert_eq!(
            next_after(&tz, first, Repeat::Daily, at(2027, 1, 3, 12, 0)),
            Some(at(2027, 1, 4, 9, 0))
        );
    }

    fn store(conn: &Connection) -> ReminderStore<'_, FixedOffset> {
        ReminderStore::with_zone(conn, tashkent())
    }

    #[test]
    fn stored_reminders_fire_pause_resume_and_delete() {
        let db = hamza_db::Database::open_in_memory().unwrap();
        let s = store(db.conn());
        let now = at(2026, 12, 20, 8, 0);
        assert!(matches!(
            s.insert("  ", now + 60, Repeat::Once, "user", now),
            Err(ReminderError::EmptyTitle)
        ));
        assert!(matches!(
            s.insert("x", now - 3600, Repeat::Once, "user", now),
            Err(ReminderError::InPast)
        ));
        assert!(matches!(
            s.insert("x", now + MAX_AHEAD_SECS + 1, Repeat::Once, "user", now),
            Err(ReminderError::TooFar)
        ));
        assert!(matches!(
            s.insert(
                "token sk-proj-abcdefghijklmnopqrstuvwxyz0123456789",
                now + 60,
                Repeat::Once,
                "user",
                now
            ),
            Err(ReminderError::Secret)
        ));
        let once = s
            .insert(
                "Dori  ichish\t",
                at(2026, 12, 20, 9, 0),
                Repeat::Once,
                "agent",
                now,
            )
            .unwrap();
        assert_eq!(once.title, "Dori ichish");
        assert_eq!(once.created_by, "agent");
        // A daily reminder whose first time has passed today starts tomorrow.
        let daily = s
            .insert("Sport", at(2026, 12, 20, 7, 0), Repeat::Daily, "user", now)
            .unwrap();
        assert_eq!(daily.next_at, Some(at(2026, 12, 21, 7, 0)));

        assert!(s.due(at(2026, 12, 20, 8, 59)).unwrap().is_empty());
        let due = s.due(at(2026, 12, 20, 9, 0)).unwrap();
        assert_eq!(due.iter().map(|r| r.id).collect::<Vec<_>>(), [once.id]);
        let fired = s.mark_fired(once.id, at(2026, 12, 20, 9, 0)).unwrap();
        assert_eq!(fired.next_at, None);
        assert!(s.due(at(2026, 12, 20, 23, 0)).unwrap().is_empty());

        let fired = s.mark_fired(daily.id, at(2026, 12, 21, 7, 0)).unwrap();
        assert_eq!(fired.next_at, Some(at(2026, 12, 22, 7, 0)));
        // Paused through two days, resumed: no backlog.
        s.set_enabled(daily.id, false, at(2026, 12, 21, 8, 0))
            .unwrap();
        assert!(s.due(at(2026, 12, 23, 8, 0)).unwrap().is_empty());
        let resumed = s
            .set_enabled(daily.id, true, at(2026, 12, 23, 8, 0))
            .unwrap();
        assert_eq!(resumed.next_at, Some(at(2026, 12, 24, 7, 0)));
        // A finished one-time reminder stays finished when resumed.
        assert_eq!(s.set_enabled(once.id, true, now).unwrap().next_at, None);

        let list = s.list().unwrap();
        assert_eq!(list[0].id, daily.id);
        s.delete(once.id).unwrap();
        assert!(matches!(s.delete(once.id), Err(ReminderError::NotFound)));
        assert_eq!(s.list().unwrap().len(), 1);
    }
}
