//! Lookup/state/faction/flags + instance/group/event + aura-query helper family (S6).
//!
//! One home for the map-level lookup and state-write primitives the
//! scripted content (`cai_*`) calls through, ported from the C++ oracle
//! (cited per helper). The S4 family (`target_select.rs`) owns
//! hostility/targetability/accessibility and the map-scan selectors;
//! the S5 family (`motion.rs`) owns movement and summon/teleport motion.
//! This family owns everything else those two do not:
//!
//! - typed same-map lookups (`Map::GetPlayer`/`GetUnit`/
//!   `GetAnyTypeCreature`/`GetGameObject`, `FindNearestCreature`/
//!   `FindNearestGameObject`)
//! - power reads/writes (`unit_power`/`unit_max_power`/
//!   `unit_set_power`, `spells/cooldown.rs`) plus the script-local
//!   mana-percent gate built on them
//! - faction-template writes, temporary-faction stage/restore, and
//!   `RestoreFaction` (player arm via the recorded original, see below)
//! - corpse-delay staging (the kill path already seeds the decay timer
//!   from it)
//! - aura-spell presence/stack reads (the write side already lives on
//!   the aura store)
//! - delayed pet unsummon (`Pet::DelayedUnsummon`)
//!
//! Flags need no new code: `object_add_flag`/`object_remove_flag`
//! (`scripts.rs`) already implement `SetFlag`/`RemoveFlag`
//! read-modify-write, and call sites use them directly.
//! Group/event quest credit needs no new code either:
//! `group_event_happens`, `group_event_fail_happens`, and
//! `area_explored_or_event_happens` (`xp.rs`) already implement the
//! `GroupEventHappens`/`GroupEventFailHappens`/
//! `AreaExploredOrEventHappens` arms, and call sites use them directly.
//!
//! Recorded subset deviations (all arms below are explicit, not open
//! markers):
//! - temporary-faction flags are staged but unread: no Rust system
//!   consumes the ally/passive/restore variants yet (the C++
//!   `m_temporaryFactionFlags` arms in `IsHostileTo`/
//!   `RestoreFaction` have no counterpart); the template write itself
//!   is exact.
//! - `ClearTemporaryFaction`'s charm guard rides pet-map membership:
//!   charmed units persist there, mind-control auras with no pet-map
//!   entry read uncharmed.
//! - `RestoreFaction`'s player arm restores the template recorded by
//!   `set_faction_temporary` when one exists; with no recorded
//!   original it is a no-op. The oracle always resolves the race
//!   faction (`Player::GetFactionForRace`, `Player.cpp:6321`, from
//!   `ChrRaces.dbc`), but that table is caller-supplied load data,
//!   not Map state, so the race-faction value is unavailable here.
//!   Route charm/possess paths through `set_faction_temporary` and
//!   the arm becomes exact (S9 charm owner named in the remainder).
//! - `Unit::SetFactionTemplateId`'s move-in-LOS unit-state arms
//!   (`UNIT_STATE_NO_BROADCAST_TO_OTHERS`/
//!   `NO_SEARCH_FOR_OTHERS`) are unmodeled: no Rust unit state exists
//!   for them.
//! - `unit_power_percent` guards zero max power to 100.0, matching
//!   `Unit::GetPowerPercent` (`Unit.h:413`); the script-local
//!   `GetManaPercent` it also serves (`silithus.cpp:961`) divides
//!   unguarded.
//! - power indexes at or above `MAX_POWERS` read 0 / write nothing;
//!   the oracle indexes the fixed `POWER_*` range only.
//! - lookups return live-or-dead guids with no visibility or phase
//!   screen: callers apply their own alive/targetability gates, as in
//!   the oracle.
//! - the nearest-by-entry scans include dead creatures; callers filter
//!   alive, matching `GetCreatureListWithEntryInGrid` shape (same as
//!   `creatures_with_entry_in_radius`).

use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_spells::defines::power;

use crate::map::Map;
use crate::visibility;

/// `UNIT_FLAG_IMMUNE_TO_PLAYER` (`UnitDefines.h:549`; same value as
/// `target_select.rs`, which owns the targetability read arm).
pub(crate) const UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x0000_0100;
/// `CONTACT_DISTANCE` (`ObjectDefines.h:23`): melee-contact range for
/// the engineer shield-GO pick (`scourge_invasion.cpp:802`).
pub(crate) const CONTACT_DISTANCE: f32 = 0.5;

impl Map {
    /// `Map::GetPlayer` (`Map.cpp:2619`): the same-map player for a
    /// player guid, else `None`. `Map::player` already holds
    /// same-map players only, so the kind guard is the whole check.
    pub(crate) fn lookup_player(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        if !guid.is_player() {
            return None;
        }
        self.players.contains_key(&guid).then_some(guid)
    }

    /// `Map::GetUnit` (`Map.cpp:2666`): the same-map unit (player,
    /// creature, or pet) for a unit guid, else `None`. Pets ride the
    /// creature map, so one map covers the `GetAnyTypeCreature`
    /// (`Map.cpp:2645`) arm too. No alive gate: callers check death
    /// themselves, as in the oracle.
    pub(crate) fn lookup_unit(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        if guid.is_player() {
            return self.lookup_player(guid);
        }
        if !guid.is_creature_or_pet() {
            return None;
        }
        self.creatures.contains_key(&guid).then_some(guid)
    }

    /// `Map::GetCreature` kind-guarded form: the same-map creature
    /// (pets included, per `GetAnyTypeCreature`) for a
    /// creature-or-pet guid, else `None`.
    /// Staged S6 family API: no in-slice content caller yet;
    /// kept for the `zg_stv`/`tirisfal` lookup remainder and the S16
    /// encounter-tail slices (exercised by `state_tests`).
    #[allow(dead_code)]
    pub(crate) fn lookup_creature(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        if !guid.is_creature_or_pet() {
            return None;
        }
        self.creatures.contains_key(&guid).then_some(guid)
    }

    /// `Map::GetGameObject` (`Map.cpp`): the same-map gameobject for
    /// a gameobject guid, else `None`.
    /// Staged S6 family API: no in-slice content caller yet;
    /// kept for the naxx combat-gate GO remainder (S12 owns the
    /// GO-state write arm) and S16 (exercised by `state_tests`).
    #[allow(dead_code)]
    pub(crate) fn lookup_gameobject(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        if !guid.is_game_object() {
            return None;
        }
        self.gameobjects.contains_key(&guid).then_some(guid)
    }

    /// `FindNearestCreature(entry, range)`: nearest creature of one
    /// entry within 3D range of a point (dead ones included; callers
    /// filter alive). The engineer shard pick
    /// (`scourge_invasion.cpp:800`) does its own min-by inline; this
    /// is the shared shape.
    /// Staged S6 family API: no in-slice content caller yet;
    /// kept for the shard/minion remainder and S16
    /// (exercised by `state_tests`).
    #[allow(dead_code)]
    pub(crate) fn nearest_creature_by_entry(
        &self,
        entry: u32,
        center: Position,
        radius: f32,
    ) -> Option<ObjectGuid> {
        let mut best: Option<(ObjectGuid, f32)> = None;
        for (guid, creature) in &self.creatures {
            if creature.info.entry != entry {
                continue;
            }
            let p = creature.unit.world.position();
            let d = visibility::dist3d(center, p);
            if d > radius {
                continue;
            }
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((*guid, d));
            }
        }
        best.map(|(g, _)| g)
    }

    /// `FindNearestGameObject(entry, range)`: nearest gameobject of
    /// one entry within 3D range of a point. The engineer shield-GO
    /// pick (`scourge_invasion.cpp:802`, `CONTACT_DISTANCE`) and the
    /// combat-gate GO lookup ride this shape.
    pub(crate) fn nearest_gameobject_by_entry(
        &self,
        entry: u32,
        center: Position,
        radius: f32,
    ) -> Option<ObjectGuid> {
        let mut best: Option<(ObjectGuid, f32)> = None;
        for (guid, go) in &self.gameobjects {
            if go.info.id != entry {
                continue;
            }
            let Some(p) = self.object_position(*guid) else {
                continue;
            };
            let d = visibility::dist3d(center, p);
            if d > radius {
                continue;
            }
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((*guid, d));
            }
        }
        best.map(|(g, _)| g)
    }

    /// Mana-percent gate shape: the Romankhan script-local
    /// `GetManaPercent` (`silithus.cpp:961`) over the shared
    /// `unit_power`/`unit_max_power` reads (`spells/cooldown.rs`,
    /// `Unit.h`), with the `Unit::GetPowerPercent` zero-max guard
    /// (`Unit.h:413`, reads 100.0 when max power is 0).
    /// The precision-loss allow covers the `u32`-to-`f32` percent
    /// ratio all such gates compute.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn unit_mana_percent(&self, guid: ObjectGuid) -> f32 {
        let max = self.unit_max_power(guid, power::MANA);
        if max == 0 {
            return 100.0;
        }
        self.unit_power(guid, power::MANA) as f32 * 100.0 / max as f32
    }

    /// `Unit::SetFactionTemplateId` (`Unit.cpp:5105`): writes
    /// `UNIT_FIELD_FACTIONTEMPLATE`. The move-in-LOS unit-state arms
    /// are unmodeled (module docs).
    pub(crate) fn set_faction_template_id(&mut self, guid: ObjectGuid, faction: u32) {
        if let Some(u) = self.unit_base_mut(guid) {
            u.set_faction_template(faction);
        }
    }

    /// `Creature::SetFactionTemporary` (`Creature.cpp:3372`):
    /// records the pre-change template plus the caller's temporary
    /// flags, then sets the template. Unknown units are a no-op.
    /// Players are covered too (extension beyond the oracle's
    /// `Creature` method): the player arm of `restore_faction`
    /// needs a recorded original, and mind-control-style flows
    /// stage through here.
    /// Staged S6 family API: no in-slice content caller yet;
    /// kept for the `brd`/`ek`/`dire_maul`/`stratholme` faction
    /// remainder and S16 (exercised by `state_tests`).
    #[allow(dead_code)]
    pub(crate) fn set_faction_temporary(&mut self, guid: ObjectGuid, faction: u32, flags: u32) {
        if self.unit_base(guid).is_none() {
            return;
        }
        let current = self.unit_faction_template_id(guid);
        self.temp_faction_flags.insert(guid, flags);
        self.temp_faction_original.insert(guid, current);
        self.set_faction_template_id(guid, faction);
    }

    /// Staged temporary-faction flags (`m_temporaryFactionFlags`,
    /// `Creature.h`); `None` when no temporary faction is staged.
    /// No Rust system consumes the flag variants yet (module docs).
    /// Staged S6 family API (same remainder as
    /// `set_faction_temporary`; exercised by `state_tests`).
    #[allow(dead_code)]
    pub(crate) fn temp_faction_flags_of(&self, guid: ObjectGuid) -> Option<u32> {
        self.temp_faction_flags.get(&guid).copied()
    }

    /// `Creature::ClearTemporaryFaction` (`Creature.cpp:3378`):
    /// restores the faction unless charmed. The charm guard rides
    /// pet-map membership (charmed units persist there;
    /// mind-control auras with no pet-map entry read uncharmed).
    /// A recorded original (staged by `set_faction_temporary`) wins
    /// over the template faction; with no record a creature falls
    /// back to its template faction (the oracle arm) and a player
    /// keeps the current template (module docs).
    /// Staged S6 family API (same remainder as
    /// `set_faction_temporary`; exercised by `state_tests`).
    #[allow(dead_code)]
    pub(crate) fn clear_temporary_faction(&mut self, guid: ObjectGuid) {
        if self.is_pet(guid) {
            return;
        }
        let original = self.temp_faction_original.remove(&guid);
        self.temp_faction_flags.remove(&guid);
        if let Some(original) = original {
            self.set_faction_template_id(guid, original);
        } else if let Some(c) = self.creatures.get(&guid) {
            let faction = c.info.faction;
            self.set_faction_template_id(guid, faction);
        }
    }

    /// `Unit::RestoreFaction` (`Unit.cpp:5126`): the creature arm
    /// restores the template faction. The player arm restores the
    /// template recorded by `set_faction_temporary` when one exists;
    /// with no recorded original it is a no-op (module docs: the
    /// oracle resolves the race faction from `ChrRaces.dbc`, which is
    /// not Map state).
    /// Staged S6 family API (same remainder as
    /// `set_faction_temporary`; exercised by `state_tests`).
    #[allow(dead_code)]
    pub(crate) fn restore_faction(&mut self, guid: ObjectGuid) {
        if guid.is_player() {
            if let Some(original) = self.temp_faction_original.remove(&guid) {
                self.temp_faction_flags.remove(&guid);
                self.set_faction_template_id(guid, original);
            }
            return;
        }
        self.clear_temporary_faction(guid);
    }

    /// `Creature::SetCorpseDelay` (`Creature.h:154`): stages the
    /// corpse-decay delay in seconds (default 60, `Creature.cpp:195`).
    /// The kill path seeds `corpse_decay_timer` from it
    /// (`spells/damage.rs`), so staging before death is the whole
    /// call (the oracle sets `m_corpseDelay`, consumed the same way
    /// at `Creature.cpp:2120`).
    pub(crate) fn set_corpse_delay(&mut self, guid: ObjectGuid, secs: u32) {
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.corpse_delay = secs;
        }
    }

    /// Max stack across the unit's live holders of one spell id (0
    /// when absent). Read side of `set_aura_stack_amount`
    /// (`spells/aura.rs`); presence itself rides the shared
    /// `unit_has_aura_spell` (`spell_scripts.rs`, `Unit::HasAura`).
    /// Staged S6 family API: no in-slice content caller yet;
    /// kept for the naxx aura-stack remainder (`:2510`) and S16
    /// (exercised by `state_tests`).
    #[allow(dead_code)]
    pub(crate) fn unit_aura_stack_count(&self, guid: ObjectGuid, spell_id: u32) -> u32 {
        self.aura_holders(guid)
            .iter()
            .filter(|h| h.spell_id == spell_id)
            .map(|h| h.stack)
            .max()
            .unwrap_or(0)
    }

    /// `Pet::DelayedUnsummon` (`Pet.cpp:1118`): a zero delay
    /// unsummons now (`Unsummon(mode)`); otherwise the
    /// (map-ms due, mode) pair stages for the tick drain
    /// (`UnsummonPetDelayEvent`), which unsummons the same way.
    /// `mode` is the pet-save slot (`PET_SAVE_AS_DELETED_MODE` for
    /// the bomb/sheep wipe, `pets.rs`).
    pub(crate) fn delayed_unsummon_pet(&mut self, guid: ObjectGuid, delay_ms: u32, mode: u32) {
        if delay_ms == 0 {
            self.unsummon_pet(guid, mode);
            return;
        }
        if !self.is_pet(guid) {
            return;
        }
        let at = u64::from(self.now_ms) + u64::from(delay_ms);
        self.pet_unsummons_due.insert(guid, (at, mode));
    }

    /// Tick drain for `delayed_unsummon_pet`: due pairs unsummon;
    /// vanished pets no-op inside `unsummon_pet`, matching the event
    /// firing on a gone pet. Runs beside `process_despawns_due` in
    /// `tick`.
    pub(crate) fn process_pet_unsummons_due(&mut self) {
        if self.pet_unsummons_due.is_empty() {
            return;
        }
        let now = u64::from(self.now_ms);
        let due: Vec<(ObjectGuid, u32)> = self
            .pet_unsummons_due
            .iter()
            .filter(|(_, (at, _))| *at <= now)
            .map(|(guid, (_, mode))| (*guid, *mode))
            .collect();
        for (guid, mode) in due {
            self.pet_unsummons_due.remove(&guid);
            self.unsummon_pet(guid, mode);
        }
    }
}
