//! World-DB saved variables (`variables` table): the `ObjectMgr`
//! `m_SavedVariables` store behind `Get/Set/InitSavedVariable`
//! (`ObjectMgr.cpp:530-660`). The map layer keeps the live copy and
//! pushes every set through `save_saved_variable`; boot seeds the
//! live copy with `load_saved_variables`.
//!
//! Recorded deviation from the oracle: `SetSavedVariable` defaults to
//! `autoSave=false` with a periodic `WUPDATE_SAVE_VAR`-timer flush
//! (`World.cpp:2070-2075`); the Rust actor has no world timer, so
//! every map-side set persists immediately (autosave-equivalent).
//! Write volume is tiny (event-script counters), so the extra writes
//! are cheaper than a flush timer with dirty tracking.

use std::collections::HashMap;

use mysql::prelude::Queryable;

use crate::DbError;

/// One saved-variable row: `(index, value)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SavedVariable {
    /// `variables.index`.
    pub index: u32,
    /// `variables.value`.
    pub value: u32,
}

/// Load every saved variable (`ObjectMgr::LoadSavedVariable`:
/// `SELECT index, value FROM variables`).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn load_saved_variables(conn: &mut mysql::Conn) -> Result<Vec<SavedVariable>, DbError> {
    let rows: Vec<(u32, u32)> = conn
        .query("SELECT `index`, `value` FROM `variables`")
        .map_err(DbError::Driver)?;
    Ok(rows
        .into_iter()
        .map(|(index, value)| SavedVariable { index, value })
        .collect())
}

/// Fold loaded rows into a live store, first row wins on duplicate
/// index (the loader inserts in row order; later duplicates never
/// occur on a clean table).
#[must_use]
pub fn fold_saved_variables(rows: &[SavedVariable]) -> HashMap<u32, u32> {
    let mut out = HashMap::with_capacity(rows.len());
    for row in rows {
        out.entry(row.index).or_insert(row.value);
    }
    out
}

/// Persist one variable (`ObjectMgr::_SaveVariable`: `DELETE` the old
/// row, then `INSERT` the new value).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn save_saved_variable(conn: &mut mysql::Conn, index: u32, value: u32) -> Result<(), DbError> {
    conn.exec_drop("DELETE FROM `variables` WHERE `index` = ?", (index,))?;
    conn.exec_drop(
        "INSERT INTO `variables` (`index`, `value`) VALUES (?, ?)",
        (index, value),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_first_row_wins() {
        let rows = vec![
            SavedVariable {
                index: 30056,
                value: 1,
            },
            SavedVariable {
                index: 2206,
                value: 7,
            },
            SavedVariable {
                index: 30056,
                value: 2,
            },
        ];
        let folded = fold_saved_variables(&rows);
        assert_eq!(folded.get(&30056), Some(&1));
        assert_eq!(folded.get(&2206), Some(&7));
        assert_eq!(folded.len(), 2);
    }

    #[test]
    fn fold_empty_stays_empty() {
        assert!(fold_saved_variables(&[]).is_empty());
    }
}
