//! `ItemSet.dbc` threshold spells: set id → bonus spells by piece count.
//!
//! The 1.12 client wears set pieces for their stats; the server grants the
//! set bonuses as equip spells once enough pieces of one set are equipped
//! (C++ `AddItemsSetItem` / `RemoveItemsSetItem`, `Item.cpp:32-137`). Each
//! set row carries 8 `(spell, pieces)` pairs plus an optional skill gate.
//! Only the spell/threshold/skill columns are kept — names and member-item
//! lists stay in the DBC (DBC `ItemSetEntry`, `DBCStructure.h:430-442`).
//!
//! Like the other DBC mirrors in this crate, this store stays free of the
//! DBC file format: the binary maps rows into [`ItemSetEntry`] (the set id
//! is a `d` column, so the load reads raw record fields) and the equip path
//! queries through [`ItemSets::get`].

use std::collections::HashMap;

/// Threshold spells per set (`m_setSpellID` / `m_setThreshold`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemSetEntry {
    /// Set id (`m_ID`, the `ItemPrototype.item_set` key).
    pub id: u32,
    /// Bonus spells (`m_setSpellID[8]`); 0 slots are empty.
    pub spells: [u32; 8],
    /// Pieces required per bonus spell (`m_setThreshold[8]`).
    pub thresholds: [u32; 8],
    /// Skill gate (`m_requiredSkill`); 0 means no gate.
    pub required_skill: u32,
    /// Skill value required (`m_requiredSkillRank`).
    pub required_skill_rank: u32,
}

/// Loaded set rows by set id.
#[derive(Clone, Debug, Default)]
pub struct ItemSets {
    by_id: HashMap<u32, ItemSetEntry>,
}

impl ItemSets {
    /// Builds the store from entries. Callers map DBC rows into this
    /// shape so this crate stays free of the DBC file format. Later
    /// rows win on duplicate ids.
    #[must_use]
    pub fn from_entries(entries: impl IntoIterator<Item = ItemSetEntry>) -> Self {
        Self {
            by_id: entries.into_iter().map(|entry| (entry.id, entry)).collect(),
        }
    }

    /// Test-fixture alias for [`Self::from_entries`].
    #[must_use]
    pub fn from_entries_for_tests(entries: impl IntoIterator<Item = ItemSetEntry>) -> Self {
        Self::from_entries(entries)
    }

    /// Test fixture mutation (mirrors
    /// `from_entries_for_tests` for single rows).
    pub fn insert_for_tests(&mut self, entry: ItemSetEntry) {
        self.by_id.insert(entry.id, entry);
    }

    /// Set row by id, if the DBC knew it.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&ItemSetEntry> {
        self.by_id.get(&id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_resolves_threshold_rows() {
        let sets = ItemSets::from_entries_for_tests([ItemSetEntry {
            id: 99,
            spells: [424, 0, 0, 0, 0, 0, 0, 0],
            thresholds: [2, 0, 0, 0, 0, 0, 0, 0],
            required_skill: 0,
            required_skill_rank: 0,
        }]);
        let entry = sets.get(99).expect("set row");
        assert_eq!(entry.spells[0], 424);
        assert_eq!(entry.thresholds[0], 2);
        assert!(sets.get(100).is_none());
    }
}
