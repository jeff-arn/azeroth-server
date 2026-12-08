//! `spell_threat` loader: per-spell threat rows
//! (`SpellMgr.h:94` `SpellThreatEntry`: `Threat`,
//! `multiplier`, `ap_bonus`).

use std::collections::HashMap;

use mangos_db::DbError;
use mangos_db::row::Fields;
use mangos_spells::entry::SpellThreatEntry;
use mysql::prelude::Queryable;

/// Loads all `spell_threat` rows.
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
#[allow(clippy::cast_precision_loss)] // threat values are small integers
pub fn load_spell_threats(
    conn: &mut mysql::Conn,
) -> Result<HashMap<u32, SpellThreatEntry>, DbError> {
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT `entry`, `Threat`, `multiplier`, `ap_bonus` FROM `spell_threat`",
        (),
    )?;
    let mut threats: HashMap<u32, SpellThreatEntry> = HashMap::with_capacity(rows.len());
    for row in rows {
        let f = Fields::from_row(row);
        threats.insert(
            f.u32(0),
            SpellThreatEntry {
                threat: f.u32(1) as f32,
                multiplier: f.f32(2),
                ap_bonus: f.f32(3),
            },
        );
    }
    Ok(threats)
}
