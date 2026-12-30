//! `SpellItemEnchantment.dbc` stat/spell effects: enchant id → 3 effects.
//!
//! Weapons and armor carry enchant ids in the row text; the equip refresh
//! resolves each id here and applies the stat, resistance, and equip-spell
//! effects (C++ `Player::ApplyEnchantment`, `Player.cpp:11671-11815`).
//! Only the effect columns plus the `m_flags` slot column (23)
//! are kept — names stay in the DBC (DBC
//! `SpellItemEnchantmentEntry`, `DBCStructure.h:631-642`).
//!
//! Like the other DBC mirrors in this crate, this store stays free of the
//! DBC file format: the binary maps rows into [`ItemEnchantmentEntry`]
//! (the load reads raw record fields, skipping the unused amount-max
//! columns) and the equip path queries through [`ItemEnchantments::get`].

use std::collections::HashMap;

/// Effects per enchantment (`type/amount/spellid[3]`).
pub const MAX_ENCHANTMENT_EFFECTS: usize = 3;
/// `ITEM_ENCHANTMENT_TYPE_NONE` (`DBCEnums.h:164`): empty effect.
pub const ITEM_ENCHANTMENT_TYPE_NONE: u32 = 0;
/// `ITEM_ENCHANTMENT_TYPE_COMBAT_SPELL` (`DBCEnums.h:165`): weapon proc,
/// handled by the combat-proc path, not the equip refresh.
pub const ITEM_ENCHANTMENT_TYPE_COMBAT_SPELL: u32 = 1;
/// `ITEM_ENCHANTMENT_TYPE_DAMAGE` (`DBCEnums.h:166`): flat weapon damage
/// (DRV-18 owns the damage-group arms; the refresh skips this type).
pub const ITEM_ENCHANTMENT_TYPE_DAMAGE: u32 = 2;
/// `ITEM_ENCHANTMENT_TYPE_EQUIP_SPELL` (`DBCEnums.h:167`): aura spell id.
pub const ITEM_ENCHANTMENT_TYPE_EQUIP_SPELL: u32 = 3;
/// `ITEM_ENCHANTMENT_TYPE_RESISTANCE` (`DBCEnums.h:168`): school in the
/// spell-id slot (0 armor, 1..6 the magic schools).
pub const ITEM_ENCHANTMENT_TYPE_RESISTANCE: u32 = 4;
/// `ITEM_ENCHANTMENT_TYPE_STAT` (`DBCEnums.h:169`): item-mod type in the
/// spell-id slot (0 mana, 1 health, 3..7 the five stats).
pub const ITEM_ENCHANTMENT_TYPE_STAT: u32 = 5;
/// `ITEM_ENCHANTMENT_TYPE_TOTEM` (`DBCEnums.h:170`): shaman Rockbiter
/// delay-scaled damage (DRV-18 owns the damage-group arms; the refresh
/// skips this type).
pub const ITEM_ENCHANTMENT_TYPE_TOTEM: u32 = 6;

/// One enchantment effect (`m_effect` / `m_effectPointsMin` /
/// `m_effectArg` at one index).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemEnchantmentEffect {
    /// Display/effect type (`type[3]`).
    pub effect_type: u32,
    /// Flat amount (`amount[3]`).
    pub amount: u32,
    /// Spell id, resist school, or item-mod type (`spellid[3]`,
    /// meaning depends on [`Self::effect_type`]).
    pub spell_id: u32,
}

/// Stat/spell effects per enchantment id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemEnchantmentEntry {
    /// Enchant id (`m_ID`, the row-text enchant key).
    pub id: u32,
    /// The three effects (`type/amount/spellid[3]`).
    pub effects: [ItemEnchantmentEffect; MAX_ENCHANTMENT_EFFECTS],
    /// Enchant flags (`slot`, `m_flags`, DBC column 23;
    /// `DBCStructure.h:641`). Bit 0 (`ENCHANTMENT_CAN_SOULBOUND`,
    /// `ItemDefines.h:173`) marks enchants that bind the item and
    /// is read by the enchant gate (`Spell.cpp:7414-7415`,
    /// `:7435-7436`). Zero where the source row carried no flags.
    pub slot: u32,
}

/// Loaded enchantment rows by enchant id.
#[derive(Clone, Debug, Default)]
pub struct ItemEnchantments {
    by_id: HashMap<u32, ItemEnchantmentEntry>,
}

impl ItemEnchantments {
    /// Builds the store from entries. Callers map DBC rows into this
    /// shape so this crate stays free of the DBC file format. Later
    /// rows win on duplicate ids.
    #[must_use]
    pub fn from_entries(entries: impl IntoIterator<Item = ItemEnchantmentEntry>) -> Self {
        Self {
            by_id: entries.into_iter().map(|entry| (entry.id, entry)).collect(),
        }
    }

    /// Test-fixture alias for [`Self::from_entries`].
    #[must_use]
    pub fn from_entries_for_tests(entries: impl IntoIterator<Item = ItemEnchantmentEntry>) -> Self {
        Self::from_entries(entries)
    }

    /// Test fixture mutation (mirrors
    /// `from_entries_for_tests` for single rows).
    pub fn insert_for_tests(&mut self, entry: ItemEnchantmentEntry) {
        self.by_id.insert(entry.id, entry);
    }

    /// Enchantment row by id, if the DBC knew it.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&ItemEnchantmentEntry> {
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
    fn store_resolves_enchant_rows() {
        let stores = ItemEnchantments::from_entries_for_tests([ItemEnchantmentEntry {
            id: 1,
            slot: 0,
            effects: [
                ItemEnchantmentEffect {
                    effect_type: ITEM_ENCHANTMENT_TYPE_STAT,
                    amount: 7,
                    spell_id: 4,
                },
                ItemEnchantmentEffect::default(),
                ItemEnchantmentEffect::default(),
            ],
        }]);
        let entry = stores.get(1).expect("enchant row");
        assert_eq!(entry.effects[0].amount, 7);
        assert_eq!(entry.effects[0].spell_id, 4);
        assert!(stores.get(2).is_none());
    }
}
