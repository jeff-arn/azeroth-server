//! Server truth for RS/SP dual specs (DESIGN.md §7.6, §9): one row
//! per character per spec slot plus the active-slot row.
//!
//! `wnl_character_spec` holds the stored point distribution as a
//! version-prefixed blob (`v1:<talentId>:<rank>,…`, empty string =
//! unspent spec; see `mangos_protocol::wnl` blob helpers). The wire
//! never carries blobs. `wnl_character_state` holds the active slot.
//! Both tables are hook-private: the live talents stay in the
//! character save, and every reset/switch goes through the existing
//! `Map::reset_talents` / `learn_spell_full` paths.

use mysql::prelude::Queryable;

use crate::DbError;
use crate::row::Fields;

/// One stored spec slot: `(slot index 1-based, name, talents blob)`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpecRow {
    pub index: u8,
    pub name: String,
    pub talents: String,
}

/// One positional query: `?` params, rows as [`Fields`].
fn fetch<P>(conn: &mut mysql::Conn, sql: &str, params: P) -> Result<Vec<Fields>, DbError>
where
    P: Into<mysql::Params>,
{
    let rows: Vec<mysql::Row> = conn.exec(sql, params).map_err(DbError::Driver)?;
    Ok(rows.into_iter().map(Fields::from_row).collect())
}

/// Loads every stored slot for one character, in slot order.
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn load_specs(conn: &mut mysql::Conn, guid_low: u32) -> Result<Vec<SpecRow>, DbError> {
    fetch(
        conn,
        "SELECT `spec_index`, `name`, `talents` FROM `wnl_character_spec` \
         WHERE `guid` = ? ORDER BY `spec_index`",
        (guid_low,),
    )
    .map(|rows| {
        rows.iter()
            .map(|f| SpecRow {
                index: u8::try_from(f.u32(0)).unwrap_or(0),
                name: f.string(1),
                talents: f.string(2),
            })
            .collect()
    })
}

/// Loads the active slot (`None` = never initialized).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn load_active(conn: &mut mysql::Conn, guid_low: u32) -> Result<Option<u8>, DbError> {
    let rows = fetch(
        conn,
        "SELECT `active_spec` FROM `wnl_character_state` WHERE `guid` = ?",
        (guid_low,),
    )?;
    Ok(rows
        .first()
        .map(|f| u8::try_from(f.u32(0)).unwrap_or(0))
        .filter(|active| *active > 0))
}

/// Stores one slot (upsert: re-saving the live distribution into
/// the active slot is the normal switch path).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn save_spec(
    conn: &mut mysql::Conn,
    guid_low: u32,
    index: u8,
    name: &str,
    talents: &str,
) -> Result<(), DbError> {
    conn.exec_drop(
        "REPLACE INTO `wnl_character_spec` (`guid`, `spec_index`, `name`, `talents`) \
         VALUES (?, ?, ?, ?)",
        (guid_low, index, name, talents),
    )
    .map_err(DbError::Driver)
}

/// Records the active slot (upsert).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn save_active(conn: &mut mysql::Conn, guid_low: u32, active: u8) -> Result<(), DbError> {
    conn.exec_drop(
        "REPLACE INTO `wnl_character_state` (`guid`, `active_spec`) VALUES (?, ?)",
        (guid_low, active),
    )
    .map_err(DbError::Driver)
}

/// Deletes every spec row for a character (character-delete
/// cleanup: no `wnl_*` per-character row may orphan, DESIGN.md §9).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn delete_character_rows(conn: &mut mysql::Conn, guid_low: u32) -> Result<(), DbError> {
    conn.exec_drop(
        "DELETE FROM `wnl_character_spec` WHERE `guid` = ?",
        (guid_low,),
    )
    .map_err(DbError::Driver)?;
    conn.exec_drop(
        "DELETE FROM `wnl_character_state` WHERE `guid` = ?",
        (guid_low,),
    )
    .map_err(DbError::Driver)
}
