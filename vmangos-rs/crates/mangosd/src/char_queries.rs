//! The character-DB seam for session handlers. Methods are
//! blocking (they run inside `spawn_blocking` jobs); the `mangos-db`
//! adapter lives in the binary, tests use in-memory fakes.

use mangos_db::DbError;
use mangos_db::character_load::CharacterLoad;
use mangos_db::characters::{
    AccountDataEntry, CharEnumRow, CharacterOwner, DeletePlan, NameQueryRow, NewCharacter,
};

/// AC earned rows: `(achievement id, earned unix)`.
pub type AcEarnedRows = Vec<(u32, u32)>;
/// AC progress rows: `(kind, id, value, goal)`.
pub type AcProgressRows = Vec<(u8, u32, u32, u32)>;
/// AC realm-first rows: `(achievement id, winner guid, name, earned unix)`.
pub type AcFirstRows = Vec<(u32, u32, String, u32)>;

pub trait CharQueries: Send + Sync {
    /// The character-enum rows for one account.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn char_enum(&self, account_id: u32) -> Result<Vec<CharEnumRow>, DbError>;

    /// The full 21-query read-only character load;
    /// `Ok(None)` = no such character.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn load_character(&self, guid_low: u32) -> Result<Option<CharacterLoad>, DbError>;

    /// The name-query fallback identity row; `Ok(None)` = no such character.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn name_query(&self, guid_low: u32) -> Result<Option<NameQueryRow>, DbError>;

    /// Global `account_data` rows (loaded at world auth).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn global_account_data(&self, account_id: u32) -> Result<Vec<AccountDataEntry>, DbError>;

    /// Tutorial flags; `None` = no row yet.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn tutorials(&self, account_id: u32) -> Result<Option<[u32; 8]>, DbError>;

    /// Name-in-use existence (`GetPlayerGuidByName`
    /// create gate).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn name_in_use(&self, name: &str) -> Result<bool, DbError>;

    /// Live character count for an account
    /// (`_UpdateRealmCharCount` recount).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn character_count(&self, account_id: u32) -> Result<u32, DbError>;

    /// Delete-time identity (account, name, level);
    /// `Ok(None)` = no such character.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn character_owner(&self, guid_low: u32) -> Result<Option<CharacterOwner>, DbError>;

    /// `Player::SaveNewPlayer` insert; returns the new
    /// low guid.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn create_character(&self, new: &NewCharacter) -> Result<u32, DbError>;

    /// `Player::DeleteFromDB` DB half for a resolved
    /// plan (live side effects already applied).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn delete_character(&self, guid_low: u32, plan: &DeletePlan) -> Result<(), DbError>;

    /// Forced-rename gate + update; `Ok(None)` = gate
    /// miss, `Ok(Some(old))` = renamed.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn rename_character(
        &self,
        guid_low: u32,
        account_id: u32,
        new_name: &str,
    ) -> Result<Option<String>, DbError>;

    /// `Player::DeleteOldCharacters` candidates:
    /// `(guid, deleted_account)` pairs, at most two.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn old_deleted_characters(&self, keep_days: u32, now: u64) -> Result<Vec<(u32, u32)>, DbError>;

    /// `REPLACE INTO realmcharacters` on the login DB
    /// (create handler + `_UpdateRealmCharCount`).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn sync_realm_char_count(&self, account_id: u32, count: u32) -> Result<(), DbError>;

    /// Persist a resurrectable corpse
    /// (`Corpse::SaveToDB`).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn save_corpse(&self, row: &mangos_db::corpse::CorpseRow) -> Result<(), DbError>;

    /// Delete a player's persisted corpse rows
    /// (`Corpse::DeleteFromDB`).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn delete_corpse(&self, player_low: u32) -> Result<(), DbError>;

    /// Boot corpse load with owner appearance
    /// (`ObjectMgr::LoadCorpses`).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn load_corpses(&self) -> Result<Vec<mangos_db::corpse::LoadedCorpse>, DbError>;

    /// Highest persisted corpse guid
    /// (`GenerateCorpseLowGuid` seed).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn max_corpse_guid(&self) -> Result<u32, DbError>;

    /// AC earned + progress rows for one character
    /// (`(id, earned unix)`, `(kind, id, value, goal)`).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn ac_load(&self, guid_low: u32) -> Result<(AcEarnedRows, AcProgressRows), DbError>;

    /// AC idempotent earn record (first write wins, replays no-op).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn ac_record_earn(
        &self,
        guid_low: u32,
        achievement_id: u32,
        earned_at: u32,
    ) -> Result<(), DbError>;

    /// AC progress upsert.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn ac_save_progress(
        &self,
        guid_low: u32,
        kind: u8,
        id: u32,
        value: u32,
        goal: u32,
    ) -> Result<(), DbError>;

    /// AC progress delete (achievement earned: bars go away).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn ac_delete_progress(&self, guid_low: u32, kind: u8, id: u32) -> Result<(), DbError>;

    /// AC realm-first snapshot: `(achievement id, guid, name, unix)`.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn ac_load_firsts(&self) -> Result<AcFirstRows, DbError>;

    /// AC first-writer-wins realm-first claim; returns the winner
    /// `(guid, name, unix)` either way.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn ac_claim_first(
        &self,
        achievement_id: u32,
        guid_low: u32,
        name: &str,
        earned_at: u32,
    ) -> Result<(u32, String, u32), DbError>;

    /// AC compare target: live-character `(guid, name, class)` plus
    /// its earned set; `Ok(None)` = nobody by that name.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn ac_inspect(&self, name: &str) -> Result<Option<(u32, String, u8, AcEarnedRows)>, DbError>;

    /// RS/SP stored slots for one character:
    /// `(slot index 1-based, name, talents blob)`, in slot order.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn spec_load(&self, guid_low: u32) -> Result<Vec<(u8, String, String)>, DbError>;

    /// RS/SP active slot (`None` = never initialized).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn spec_load_active(&self, guid_low: u32) -> Result<Option<u8>, DbError>;

    /// RS/SP slot upsert (saving the live distribution into the
    /// active slot is the normal switch path).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn spec_save(&self, guid_low: u32, index: u8, name: &str, talents: &str)
    -> Result<(), DbError>;

    /// RS/SP active-slot upsert.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn spec_save_active(&self, guid_low: u32, active: u8) -> Result<(), DbError>;
}
