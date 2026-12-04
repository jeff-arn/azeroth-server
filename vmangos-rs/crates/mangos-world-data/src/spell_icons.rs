//! `SpellIcon.dbc` texture paths: spell icon id → texture file name.
//!
//! The 1.12 client keys nameplate debuff timers (`VS`, design §7.4) and
//! enemy cast bars (`CL`, design §7.9) by the lower-cased base name of
//! the aura/cast icon texture (e.g. `Spell_Shadow_ShadowWordPain` from
//! `Interface\\Icons\\Spell_Shadow_ShadowWordPain`). The server only
//! knows the numeric `SpellIconID` from the spell row, so this store
//! resolves the id to the DBC texture path at boot. Both families share
//! it: VS resolves the debuff icon per aura holder, CL (S11) will
//! resolve the cast icon per cast.
//!
//! The DBC row layout is `(id, texturePath)` (`ns` in
//! `mangos-dbc` `formats::SPELL_ICON`). Like `WorldMapArea.dbc`, an
//! absent file is a warning, not a boot error — VS then skips icon-less
//! records instead of guessing, and everything else ignores this table.

use std::collections::HashMap;

/// Spell icon textures by `SpellIconID`.
#[derive(Clone, Debug, Default)]
pub struct SpellIcons {
    by_id: HashMap<u32, String>,
}

impl SpellIcons {
    /// Builds the store from `(icon_id, texture_path)` rows. Callers map
    /// DBC rows into this shape so this crate stays free of the DBC file
    /// format. Later rows win on duplicate ids.
    #[must_use]
    pub fn from_entries(entries: impl IntoIterator<Item = (u32, String)>) -> Self {
        Self {
            by_id: entries.into_iter().collect(),
        }
    }

    /// Test-fixture alias for [`Self::from_entries`].
    #[must_use]
    pub fn from_entries_for_tests(entries: impl IntoIterator<Item = (u32, String)>) -> Self {
        Self::from_entries(entries)
    }

    /// Full texture path for an icon id, if the DBC knew it.
    #[must_use]
    pub fn get(&self, icon_id: u32) -> Option<&str> {
        self.by_id.get(&icon_id).map(String::as_str)
    }

    /// Icon base name for an icon id (the `VS`/`CL` wire key), if the
    /// DBC knew it: the path suffix after the last `\`.
    #[must_use]
    pub fn base_name(&self, icon_id: u32) -> Option<&str> {
        self.get(icon_id).map(icon_base_name)
    }
}

/// Icon base name from a texture path: the suffix after the last `\`
/// (`Interface\\Icons\\Spell_Fire_Fireball02` →
/// `Spell_Fire_Fireball02`). A path without `\` is already a base name
/// and is returned whole; empty input returns empty. Pure helper shared
/// by VS (S6) and CL (S11): both send base names and the client matches
/// them case-insensitively against its plate/cast icons.
#[must_use]
pub fn icon_base_name(path: &str) -> &str {
    match path.rfind('\\') {
        Some(index) => &path[index + 1..],
        None => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_name_strips_directory_prefix() {
        assert_eq!(
            icon_base_name("Interface\\Icons\\Spell_Shadow_ShadowWordPain"),
            "Spell_Shadow_ShadowWordPain"
        );
        assert_eq!(
            icon_base_name("Spell_Fire_Fireball02"),
            "Spell_Fire_Fireball02"
        );
        assert_eq!(icon_base_name(""), "");
    }

    #[test]
    fn store_resolves_base_names() {
        let icons = SpellIcons::from_entries_for_tests([(
            136,
            "Interface\\Icons\\Spell_Shadow_ShadowWordPain".to_string(),
        )]);
        assert_eq!(icons.base_name(136), Some("Spell_Shadow_ShadowWordPain"));
        assert_eq!(icons.base_name(999), None);
    }
}
