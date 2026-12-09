//! WMO area lookup: `(root, adt, group)` triple to
//! `AreaTable` area id (`WMOAreaTable.dbc`,
//! `sWMOAreaInfoByTripple`).

use std::collections::HashMap;

/// One `WMOAreaTable.dbc` row (`WMOAreaTableEntry`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WmoAreaEntry {
    /// `m_WMOID used in root WMO`.
    pub root_id: i32,
    /// `m_NameSetID used in adt file`.
    pub adt_id: i32,
    /// `m_WMOGroupID used in group WMO`.
    pub group_id: i32,
    /// `m_AreaTableID (AreaTable.dbc)`.
    pub area_id: u32,
}

/// `(root, adt, group)` triple to area id
/// (`GetWMOAreaTableEntryByTripple`).
#[derive(Clone, Debug, Default)]
pub struct WmoAreaStore {
    by_triple: HashMap<(i32, i32, i32), u32>,
}

impl WmoAreaStore {
    /// Area id for a vmap area-info triple (0 when the
    /// triple is unknown, like a null table hit).
    #[must_use]
    pub fn area_for_triple(&self, root_id: i32, adt_id: i32, group_id: i32) -> u32 {
        self.by_triple
            .get(&(root_id, adt_id, group_id))
            .copied()
            .unwrap_or(0)
    }

    /// Row count (boot log parity).
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_triple.len()
    }

    /// Whether the table holds no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_triple.is_empty()
    }

    /// Builds the store from DBC rows.
    #[must_use]
    pub fn from_entries(entries: Vec<WmoAreaEntry>) -> Self {
        Self {
            by_triple: entries
                .into_iter()
                .map(|entry| ((entry.root_id, entry.adt_id, entry.group_id), entry.area_id))
                .collect(),
        }
    }

    /// Test-fixture constructor (no DBC read).
    #[must_use]
    pub fn from_entries_for_tests(entries: Vec<WmoAreaEntry>) -> Self {
        Self::from_entries(entries)
    }
}
