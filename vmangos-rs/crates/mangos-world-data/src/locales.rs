//! `locales_*` loaders: per-entry localized names for the query
//! replies (`ObjectMgr.cpp` locale loads: `locales_creature` :956,
//! `locales_item` :4194, `locales_gameobject` :7648). Slots are 1..=8
//! (`name_loc1` .. `name_loc8`); an empty string means no localization
//! and falls back to the template base text, exactly like the
//! oracle's empty-`il->Name[loc_idx]` check (`ItemHandler.cpp`: the
//! `GetItemLocale` branch only replaces the name when the slot is
//! non-empty).
//!
//! Load 0 is the default client locale: builders use the base text and
//! never consult these maps. Slot `locale` 1..=8 indexes `slot - 1`.

use std::collections::HashMap;

use mangos_db::DbError;
use mangos_db::row::Fields;
use mysql::prelude::Queryable;

/// Localized creature names (`locales_creature`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreatureLocale {
    /// `name_loc1` .. `name_loc8`.
    pub names: [Option<String>; 8],
    /// `subname_loc1` .. `subname_loc8`.
    pub subnames: [Option<String>; 8],
}

/// Localized gameobject names (`locales_gameobject`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameObjectLocale {
    /// `name_loc1` .. `name_loc8`.
    pub names: [Option<String>; 8],
}

/// Localized item names (`locales_item`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemLocale {
    /// `name_loc1` .. `name_loc8`.
    pub names: [Option<String>; 8],
    /// `description_loc1` .. `description_loc8`.
    pub descriptions: [Option<String>; 8],
}

/// Non-empty cell or `None` (the oracle treats empty locale cells as
/// missing and falls back to the base text).
fn present(value: String) -> Option<String> {
    if value.is_empty() { None } else { Some(value) }
}

/// Localized name for session `locale` (0 = default): the slot value
/// when present, else `base`. Out-of-range locales use the base text.
#[must_use]
pub fn localized_name<'a>(locale: u8, slots: &'a [Option<String>; 8], base: &'a str) -> &'a str {
    if locale == 0 {
        return base;
    }
    let index = usize::from(locale) - 1;
    if index >= slots.len() {
        return base;
    }
    slots[index].as_deref().unwrap_or(base)
}

/// Loads all `locales_creature` rows.
///
/// # Errors
///
/// Returns [`DbError`] on driver failure (missing table included; the
/// caller decides whether that is fatal).
pub fn load_creature_locales(
    conn: &mut mysql::Conn,
) -> Result<HashMap<u32, CreatureLocale>, DbError> {
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT `entry`, \
            `name_loc1`, `subname_loc1`, `name_loc2`, `subname_loc2`, \
            `name_loc3`, `subname_loc3`, `name_loc4`, `subname_loc4`, \
            `name_loc5`, `subname_loc5`, `name_loc6`, `subname_loc6`, \
            `name_loc7`, `subname_loc7`, `name_loc8`, `subname_loc8` \
         FROM `locales_creature`",
        (),
    )?;
    let mut out: HashMap<u32, CreatureLocale> = HashMap::with_capacity(rows.len());
    for row in rows {
        let f = Fields::from_row(row);
        let mut locale = CreatureLocale::default();
        for slot in 0..8 {
            locale.names[slot] = present(f.string(1 + slot * 2));
            locale.subnames[slot] = present(f.string(2 + slot * 2));
        }
        out.insert(f.u32(0), locale);
    }
    Ok(out)
}

/// Loads all `locales_gameobject` rows.
///
/// # Errors
///
/// Returns [`DbError`] on driver failure (missing table included; the
/// caller decides whether that is fatal).
pub fn load_gameobject_locales(
    conn: &mut mysql::Conn,
) -> Result<HashMap<u32, GameObjectLocale>, DbError> {
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT `entry`, `name_loc1`, `name_loc2`, `name_loc3`, `name_loc4`, \
            `name_loc5`, `name_loc6`, `name_loc7`, `name_loc8` \
         FROM `locales_gameobject`",
        (),
    )?;
    let mut out: HashMap<u32, GameObjectLocale> = HashMap::with_capacity(rows.len());
    for row in rows {
        let f = Fields::from_row(row);
        let mut locale = GameObjectLocale::default();
        for slot in 0..8 {
            locale.names[slot] = present(f.string(1 + slot));
        }
        out.insert(f.u32(0), locale);
    }
    Ok(out)
}

/// Loads all `locales_item` rows.
///
/// # Errors
///
/// Returns [`DbError`] on driver failure (missing table included; the
/// caller decides whether that is fatal).
pub fn load_item_locales(conn: &mut mysql::Conn) -> Result<HashMap<u32, ItemLocale>, DbError> {
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT `entry`, \
            `name_loc1`, `description_loc1`, `name_loc2`, `description_loc2`, \
            `name_loc3`, `description_loc3`, `name_loc4`, `description_loc4`, \
            `name_loc5`, `description_loc5`, `name_loc6`, `description_loc6`, \
            `name_loc7`, `description_loc7`, `name_loc8`, `description_loc8` \
         FROM `locales_item`",
        (),
    )?;
    let mut out: HashMap<u32, ItemLocale> = HashMap::with_capacity(rows.len());
    for row in rows {
        let f = Fields::from_row(row);
        let mut locale = ItemLocale::default();
        for slot in 0..8 {
            locale.names[slot] = present(f.string(1 + slot * 2));
            locale.descriptions[slot] = present(f.string(2 + slot * 2));
        }
        out.insert(f.u32(0), locale);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_zero_and_missing_slots_use_base() {
        let slots: [Option<String>; 8] = Default::default();
        assert_eq!(localized_name(0, &slots, "Boar"), "Boar");
        assert_eq!(localized_name(3, &slots, "Boar"), "Boar");
        assert_eq!(localized_name(9, &slots, "Boar"), "Boar");
        assert_eq!(localized_name(u8::MAX, &slots, "Boar"), "Boar");
    }

    #[test]
    fn present_slot_replaces_base() {
        let mut slots: [Option<String>; 8] = Default::default();
        slots[1] = Some("Sanglier".to_string());
        assert_eq!(localized_name(2, &slots, "Boar"), "Sanglier");
        assert_eq!(localized_name(1, &slots, "Boar"), "Boar");
        assert_eq!(localized_name(4, &slots, "Boar"), "Boar");
    }

    #[test]
    fn present_filters_empty_cells() {
        assert_eq!(present(String::new()), None);
        assert_eq!(present("x".to_string()), Some("x".to_string()));
    }
}
