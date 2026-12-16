//! `spell_group` + `spell_group_stack_rules` loaders: group
//! membership rows (load-ordered) and stack rules
//! (`LoadSpellGroups` + `LoadSpellGroupStackRules`,
//! `SpellMgr.cpp:488-618`). Returns raw rows; the store
//! builds the maps (`SpellStore::install_spell_groups`),
//! which also drops rows whose spell has no entry, nested
//! refs to unknown groups, out-of-range rules, and rules
//! for groups left with no rows.

use mangos_db::DbError;
use mysql::prelude::Queryable;

/// Loads all `spell_group` rows in load order
/// (`group_id`, `group_spell_id`, `spell_id`).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn load_spell_group_rows(
    conn: &mut mysql::Conn,
    client_build: u32,
) -> Result<Vec<(u32, i32)>, DbError> {
    let rows: Vec<(u32, i32)> = conn.query_map(
        format!(
            "SELECT `group_id`, `spell_id` FROM `spell_group` \
             WHERE {client_build} BETWEEN `build_min` AND `build_max` \
             ORDER BY `group_id`, `group_spell_id`, `spell_id`"
        ),
        |(group_id, spell_id)| (group_id, spell_id),
    )?;
    Ok(rows)
}

/// Loads all `spell_group_stack_rules` rows (per-group max
/// build at or below the client build).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn load_spell_group_stack_rules(
    conn: &mut mysql::Conn,
    client_build: u32,
) -> Result<Vec<(u32, u32)>, DbError> {
    let rows: Vec<(u32, u32)> = conn.query_map(
        format!(
            "SELECT `group_id`, `stack_rule` FROM `spell_group_stack_rules` t1 \
             WHERE `build` = (SELECT max(`build`) FROM `spell_group_stack_rules` t2 \
             WHERE t1.`group_id` = t2.`group_id` && `build` <= {client_build})"
        ),
        |(group_id, stack_rule)| (group_id, stack_rule),
    )?;
    Ok(rows)
}
