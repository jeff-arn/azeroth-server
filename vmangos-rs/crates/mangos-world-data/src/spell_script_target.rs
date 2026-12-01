//! `spell_script_target` loader (`SpellMgr::LoadSpellScriptTarget`,
//! `SpellMgr.cpp:1926`): per-spell bounds rows for script-target
//! selection. The target-collection path consumes them in the
//! script-AoE filter (`Spell.cpp:2447-2494` src, `:2495-2560`
//! dest, `:2789-2839` cone); the single-select path
//! (`CheckScriptTargeting`, `Spell.cpp:650`) stays unmodeled.
//! Validation mirrors the fork: build gate in SQL, unknown
//! spell / unknown condition / no script implicit target /
//! bad type / unknown template all skip the row.

use std::collections::{HashMap, HashSet};

use mangos_db::DbError;
use mangos_db::row::Fields;
use mangos_spells::entry::SpellEntry;
use mysql::prelude::Queryable;

use crate::load_report::LoadReport;

/// `SpellTargetType` (`SpellMgr.h:109-114`).
pub mod target_type {
    /// `SPELL_TARGET_TYPE_GAMEOBJECT`.
    pub const GAMEOBJECT: u8 = 0;
    /// `SPELL_TARGET_TYPE_CREATURE`.
    pub const CREATURE: u8 = 1;
    /// `SPELL_TARGET_TYPE_DEAD` (creature corpse).
    pub const DEAD: u8 = 2;
    /// `SPELL_TARGET_TYPE_PLAYER`.
    pub const PLAYER: u8 = 3;
}

/// `MAX_SPELL_TARGET_TYPE` (`SpellMgr.h:116`).
pub const MAX_SPELL_TARGET_TYPE: u8 = 4;

/// One `spell_script_target` row (`SpellTargetEntry`,
/// `SpellMgr.h:118-127`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpellScriptTargetEntry {
    /// `SpellTargetType` value.
    pub target_type: u8,
    /// Creature entry, gameobject entry, or 0 (player rows).
    pub target_entry: u32,
    /// `conditions` id (0 = none).
    pub condition_id: u32,
    /// `inverseEffectMask`: bit `i` set skips effect `i`.
    pub inverse_effect_mask: u32,
}

impl SpellScriptTargetEntry {
    /// `SpellTargetEntry::CanNotHitWithSpellEffect`
    /// (`SpellMgr.h:126`).
    #[must_use]
    pub fn masked_out(&self, eff_index: usize) -> bool {
        eff_index < 32 && (self.inverse_effect_mask & (1 << eff_index)) != 0
    }
}

/// `SpellScriptTarget` multimap keyed by spell id; each key
/// holds its rows in load order (the fork's `equal_range`
/// preserves insertion order per key).
#[derive(Debug, Clone, Default)]
pub struct SpellScriptTargets {
    rows: HashMap<u32, Vec<SpellScriptTargetEntry>>,
}

impl SpellScriptTargets {
    /// `SpellMgr::GetSpellScriptTargetBounds` (`SpellMgr.h:584`).
    #[must_use]
    pub fn get(&self, spell_id: u32) -> &[SpellScriptTargetEntry] {
        self.rows.get(&spell_id).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.values().map(Vec::len).sum()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.values().all(Vec::is_empty)
    }

    /// Hand-built bounds for tests (row order = bound order).
    #[must_use]
    pub fn from_entries_for_tests(rows: Vec<(u32, SpellScriptTargetEntry)>) -> Self {
        let mut out = Self::default();
        for (spell_id, row) in rows {
            out.rows.entry(spell_id).or_default().push(row);
        }
        out
    }
}

/// Implicit targets that consult `spell_script_target`
/// (the `targetfound` check in `LoadSpellScriptTarget`,
/// `SpellMgr.cpp:1993-2002`).
fn is_script_implicit_target(mode: u32) -> bool {
    use mangos_spells::defines::target;
    matches!(
        mode,
        target::ENEMY_AOE_AT_SRC_LOC_SCRIPT
            | target::ENUM_UNITS_SCRIPT_AOE_AT_DEST_LOC
            | target::UNIT_SCRIPT_NEAR_CASTER
            | target::GAMEOBJECT_SCRIPT_NEAR_CASTER
            | target::LOCATION_SCRIPT_NEAR_CASTER
            | target::ENUM_GAMEOBJECTS_SCRIPT_AOE_AT_SRC_LOC
            | target::ENUM_GAMEOBJECTS_SCRIPT_AOE_AT_DEST_LOC
            | target::ENUM_UNITS_SCRIPT_IN_CONE_60
    )
}

/// Loads build-visible `spell_script_target` rows, dropping
/// rows the fork rejects: unknown spell, unknown condition,
/// spell without a script implicit target, bad type, and
/// unknown GO/creature template (player rows need no
/// template check).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
#[allow(clippy::too_many_arguments)] // one fork loader, one call site
pub fn load_spell_script_targets<S: std::hash::BuildHasher>(
    conn: &mut mysql::Conn,
    supported_build: u32,
    spells: &HashMap<u32, SpellEntry, S>,
    condition_ids: &HashSet<u32, S>,
    creature_template_ids: &HashSet<u32, S>,
    gameobject_template_ids: &HashSet<u32, S>,
    report: &mut LoadReport,
) -> Result<SpellScriptTargets, DbError> {
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT `entry`, `type`, `targetEntry`, `conditionId`, `inverseEffectMask` \
         FROM `spell_script_target` WHERE ? BETWEEN `build_min` AND `build_max`",
        (supported_build,),
    )?;
    let mut out = SpellScriptTargets::default();
    for row in rows {
        let f = Fields::from_row(row);
        let spell_id = f.u32(0);
        let target_type = f.u8(1);
        let target_entry = f.u32(2);
        let condition_id = f.u32(3);
        let effect_mask = f.u32(4);
        let Some(spell) = spells.get(&spell_id) else {
            report.error(format!(
                "Table `spell_script_target`: spellId {spell_id} listed for TargetEntry \
                 {target_entry} does not exist."
            ));
            continue;
        };
        if condition_id != 0 && !condition_ids.contains(&condition_id) {
            report.error(format!(
                "Table `spell_script_target`: conditionId {condition_id} listed for spell \
                 {spell_id} does not exist."
            ));
            continue;
        }
        let has_script_target = spell.effects.iter().any(|eff| {
            is_script_implicit_target(eff.implicit_target_a)
                || is_script_implicit_target(eff.implicit_target_b)
        });
        if !has_script_target {
            report.error(format!(
                "Table `spell_script_target`: spellId {spell_id} listed for TargetEntry \
                 {target_entry} does not have any script implicit target."
            ));
            continue;
        }
        if target_type >= MAX_SPELL_TARGET_TYPE {
            report.error(format!(
                "Table `spell_script_target`: target type {target_type} for TargetEntry \
                 {target_entry} is incorrect."
            ));
            continue;
        }
        if target_type == target_type::GAMEOBJECT {
            if target_entry != 0 && !gameobject_template_ids.contains(&target_entry) {
                report.error(format!(
                    "Table `spell_script_target`: gameobject template entry {target_entry} \
                     does not exist."
                ));
                continue;
            }
        } else {
            if target_entry == 0 && target_type != target_type::PLAYER {
                report.error(format!(
                    "Table `spell_script_target`: target entry == 0 for not GO target type \
                     ({target_type})."
                ));
                continue;
            }
            if target_type != target_type::PLAYER && !creature_template_ids.contains(&target_entry)
            {
                report.error(format!(
                    "Table `spell_script_target`: creature template entry {target_entry} does \
                     not exist."
                ));
                continue;
            }
        }
        out.rows
            .entry(spell_id)
            .or_default()
            .push(SpellScriptTargetEntry {
                target_type,
                target_entry,
                condition_id,
                inverse_effect_mask: effect_mask,
            });
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn empty_store_misses() {
        let store = SpellScriptTargets::default();
        assert!(store.is_empty());
        assert_eq!(store.get(32061), &[]);
    }

    #[test]
    fn mask_bit_skips_its_effect_only() {
        let row = SpellScriptTargetEntry {
            target_type: target_type::CREATURE,
            target_entry: 15_892,
            condition_id: 0,
            inverse_effect_mask: 1,
        };
        assert!(row.masked_out(0));
        assert!(!row.masked_out(1));
        assert!(!row.masked_out(2));
    }

    #[test]
    fn test_store_preserves_row_order() {
        let store = SpellScriptTargets::from_entries_for_tests(vec![
            (
                32061,
                SpellScriptTargetEntry {
                    target_type: target_type::CREATURE,
                    target_entry: 17_690,
                    condition_id: 0,
                    inverse_effect_mask: 0,
                },
            ),
            (
                32061,
                SpellScriptTargetEntry {
                    target_type: target_type::CREATURE,
                    target_entry: 17_689,
                    condition_id: 0,
                    inverse_effect_mask: 0,
                },
            ),
        ]);
        let bounds = store.get(32061);
        assert_eq!(bounds.len(), 2);
        assert_eq!(bounds[0].target_entry, 17_690);
        assert_eq!(bounds[1].target_entry, 17_689);
        assert_eq!(store.len(), 2);
    }
}
