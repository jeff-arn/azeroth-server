//! Server truth for AC achievements (DESIGN.md §7.5, §9): per-character
//! earned/progress rows plus the realm-wide first-claim table.
//!
//! Points only, never power: these tables record recognition (ids,
//! timestamps, counters). Nothing here grants items, spells, or stats.
//!
//! [`EARNED_KIND`] marks achievement rows in
//! `wnl_achievement_progress`; [`CRITERION_KIND`] marks sub-criterion
//! rows (no mapped criteria in this slice, so criterion rows are
//! never written — the read path stays for the future mapping).

use mysql::prelude::Queryable;

use crate::DbError;
use crate::row::Fields;

/// One positional query: `?` params, rows as [`Fields`].
fn fetch<P>(conn: &mut mysql::Conn, sql: &str, params: P) -> Result<Vec<Fields>, DbError>
where
    P: Into<mysql::Params>,
{
    let rows: Vec<mysql::Row> = conn.exec(sql, params).map_err(DbError::Driver)?;
    Ok(rows.into_iter().map(Fields::from_row).collect())
}

/// Progress-row kind for whole achievements.
pub const EARNED_KIND: u8 = 0;
/// Progress-row kind for sub-criteria.
pub const CRITERION_KIND: u8 = 1;

/// One earned row: `(achievement id, earned unix seconds)`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EarnedRow {
    pub achievement_id: u32,
    pub earned_at: u32,
}

/// One progress row: `(kind, id, value, goal)`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProgressRow {
    pub kind: u8,
    pub id: u32,
    pub value: u32,
    pub goal: u32,
}

/// One realm-first claim: `(achievement id, guid, name, earned unix)`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FirstRow {
    pub achievement_id: u32,
    pub guid: u32,
    pub name: String,
    pub earned_at: u32,
}

/// Loads the earned set for one character, positional
/// `(achievement_id, earned_at)` in row order (callers sort).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn load_earned(conn: &mut mysql::Conn, guid_low: u32) -> Result<Vec<EarnedRow>, DbError> {
    fetch(
        conn,
        "SELECT `achievement_id`, `earned_at` FROM `wnl_achievement_earned` \
         WHERE `guid` = ? ORDER BY `achievement_id`",
        (guid_low,),
    )
    .map(|rows| {
        rows.iter()
            .map(|f| EarnedRow {
                achievement_id: f.u32(0),
                earned_at: f.u32(1),
            })
            .collect()
    })
}

/// Loads the progress rows for one character.
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn load_progress(conn: &mut mysql::Conn, guid_low: u32) -> Result<Vec<ProgressRow>, DbError> {
    fetch(
        conn,
        "SELECT `kind`, `id`, `value`, `goal` FROM `wnl_achievement_progress` \
         WHERE `guid` = ? ORDER BY `kind`, `id`",
        (guid_low,),
    )
    .map(|rows| {
        rows.iter()
            .map(|f| ProgressRow {
                kind: u8::try_from(f.u32(0)).unwrap_or(EARNED_KIND),
                id: f.u32(1),
                value: f.u32(2),
                goal: f.u32(3),
            })
            .collect()
    })
}

/// Records one earn, idempotent (`INSERT IGNORE`: the first writer
/// wins, replays are no-ops).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn record_earn(
    conn: &mut mysql::Conn,
    guid_low: u32,
    achievement_id: u32,
    earned_at: u32,
) -> Result<(), DbError> {
    conn.exec_drop(
        "INSERT IGNORE INTO `wnl_achievement_earned` (`guid`, `achievement_id`, `earned_at`) \
         VALUES (?, ?, ?)",
        (guid_low, achievement_id, earned_at),
    )
    .map_err(DbError::Driver)
}

/// Upserts one progress row.
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn save_progress(
    conn: &mut mysql::Conn,
    guid_low: u32,
    kind: u8,
    id: u32,
    value: u32,
    goal: u32,
) -> Result<(), DbError> {
    conn.exec_drop(
        "REPLACE INTO `wnl_achievement_progress` (`guid`, `kind`, `id`, `value`, `goal`) \
         VALUES (?, ?, ?, ?, ?)",
        (guid_low, kind, id, value, goal),
    )
    .map_err(DbError::Driver)
}

/// Deletes one progress row (called when its achievement earns:
/// earned achievements carry no bars).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn delete_progress(
    conn: &mut mysql::Conn,
    guid_low: u32,
    kind: u8,
    id: u32,
) -> Result<(), DbError> {
    conn.exec_drop(
        "DELETE FROM `wnl_achievement_progress` WHERE `guid` = ? AND `kind` = ? AND `id` = ?",
        (guid_low, kind, id),
    )
    .map_err(DbError::Driver)
}

/// Loads every realm-first claim (small table, one scan per process:
/// callers cache it and apply their own claims on top).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn load_realm_firsts(conn: &mut mysql::Conn) -> Result<Vec<FirstRow>, DbError> {
    fetch(
        conn,
        "SELECT `achievement_id`, `guid`, `name`, `earned_at` FROM `wnl_realm_first` \
         ORDER BY `achievement_id`",
        (),
    )
    .map(|rows| {
        rows.iter()
            .map(|f| FirstRow {
                achievement_id: f.u32(0),
                guid: f.u32(1),
                name: f.string(2),
                earned_at: f.u32(3),
            })
            .collect()
    })
}

/// Attempts one realm-first claim. First writer wins (`INSERT
/// IGNORE` on the achievement PK); the loser reads back the winner.
/// Returns the winning row either way.
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn claim_realm_first(
    conn: &mut mysql::Conn,
    achievement_id: u32,
    guid_low: u32,
    name: &str,
    earned_at: u32,
) -> Result<FirstRow, DbError> {
    conn.exec_drop(
        "INSERT IGNORE INTO `wnl_realm_first` (`achievement_id`, `guid`, `name`, `earned_at`) \
         VALUES (?, ?, ?, ?)",
        (achievement_id, guid_low, name, earned_at),
    )
    .map_err(DbError::Driver)?;
    let rows: Vec<Fields> = fetch(
        conn,
        "SELECT `achievement_id`, `guid`, `name`, `earned_at` FROM `wnl_realm_first` \
         WHERE `achievement_id` = ?",
        (achievement_id,),
    )?;
    rows.first().map_or(Err(DbError::NoRow), |f| {
        Ok(FirstRow {
            achievement_id: f.u32(0),
            guid: f.u32(1),
            name: f.string(2),
            earned_at: f.u32(3),
        })
    })
}

/// Live-character identity for `ac inspect`: `(guid, name, class)`.
/// Exact match first, then a case-insensitive scan (the client
/// pre-normalizes, the server does not trust it).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn inspect_identity(
    conn: &mut mysql::Conn,
    name: &str,
) -> Result<Option<(u32, String, u8)>, DbError> {
    let rows: Vec<Fields> = fetch(
        conn,
        "SELECT `guid`, `name`, `class` FROM `characters` WHERE `name` = ? LIMIT 1",
        (name,),
    )?;
    if let Some(f) = rows.first() {
        return Ok(Some((
            f.u32(0),
            f.string(1),
            u8::try_from(f.u32(2)).unwrap_or(0),
        )));
    }
    let rows: Vec<Fields> = fetch(
        conn,
        "SELECT `guid`, `name`, `class` FROM `characters` WHERE LOWER(`name`) = LOWER(?) LIMIT 1",
        (name,),
    )?;
    Ok(rows
        .first()
        .map(|f| (f.u32(0), f.string(1), u8::try_from(f.u32(2)).unwrap_or(0))))
}

/// Deletes every AC row for a character (character-delete cleanup:
/// no `wnl_*` per-character row may orphan, DESIGN.md §9).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn delete_character_rows(conn: &mut mysql::Conn, guid_low: u32) -> Result<(), DbError> {
    conn.exec_drop(
        "DELETE FROM `wnl_achievement_earned` WHERE `guid` = ?",
        (guid_low,),
    )
    .map_err(DbError::Driver)?;
    conn.exec_drop(
        "DELETE FROM `wnl_achievement_progress` WHERE `guid` = ?",
        (guid_low,),
    )
    .map_err(DbError::Driver)
}
