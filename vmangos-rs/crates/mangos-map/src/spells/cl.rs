//! S11 (JEF-222): CL enemy cast data over the real cast lifecycle.
//!
//! The map records one [`ClEvent`] per cast-state transition at the
//! exact point the stock visual is emitted (or the cast otherwise
//! ends): start beside `SMSG_SPELL_START`, channel start beside
//! `MSG_CHANNEL_START`, pushback beside `SMSG_SPELL_DELAYED`, stop
//! on finish/interrupt/cancel/death. The `mangosd` CL service
//! drains the queue every world tick and builds per-recipient
//! bodies through the gated `wnl_send` (greeted + answered
//! sessions only), so silent clients and non-WNL sessions observe
//! nothing. Instant casts, triggered timed casts, and gameobject
//! casts never take a visible slot and record nothing. Swing
//! timers stay local: no wire interaction by design (§7.9).

#[allow(clippy::wildcard_imports)]
use super::*;

/// One cast-state transition the CL service may need to push.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClEvent {
    /// The caster whose cast changed.
    pub caster: ObjectGuid,
    /// What changed (stop carries the interrupt flag resolved at
    /// record time, so logout/despawn quiet closes still name the
    /// bar the recipients were shown).
    pub kind: ClEventKind,
}

/// Cast-state transitions with a client-visible bar change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClEventKind {
    /// Timed prepare or channel began (mirrors the stock start
    /// visual).
    Start,
    /// Pushback grew (preparing) or shrank (channel) the
    /// remaining time: re-send a start with the new total.
    Pushback,
    /// The cast left the slot: `interrupted` flashes the red
    /// "Interrupted" bar client-side, `false` closes quietly on
    /// finish, silent cancel, logout, despawn, or death.
    Stop { interrupted: bool },
}

/// Live CL snapshot for one caster (design §7.9): the cast the
/// service times for recipients. Read-only: the service never
/// touches the slot through it. Plain data: the `format_cl_*`
/// codec owns the wire shape.
#[derive(Clone, Debug)]
pub struct ClSnapshot {
    /// The caster.
    pub caster: ObjectGuid,
    /// Caster display name (the client's per-caster timer key).
    pub caster_name: String,
    /// Spell display name.
    pub spell_name: String,
    /// Spell id (icon lookup key).
    pub spell_id: u32,
    /// Full/channel duration in ms at send time.
    pub total_ms: u32,
    /// Milliseconds until expiry at snapshot time (pushback
    /// re-sends carry this instead of the full duration).
    pub remaining_ms: u32,
    /// Texture base name, if the DBC knew the spell's icon.
    pub icon: Option<String>,
    /// Countdown-style (channel) rendering.
    pub channel: bool,
}

impl Map {
    /// Drains the CL event queue: cast-state transitions since the
    /// last drain, in record order. The world actor's CL service
    /// drains this every tick and pushes per-recipient bodies.
    pub fn take_cl_events(&mut self) -> Vec<ClEvent> {
        std::mem::take(&mut self.cl_events)
    }

    /// Records one CL transition. Called only beside a real
    /// lifecycle change (start/pushback/stop); never synthesized.
    pub(crate) fn push_cl_event(&mut self, caster: ObjectGuid, kind: ClEventKind) {
        self.cl_events.push(ClEvent { caster, kind });
    }

    /// Live CL snapshot for one caster: the slot cast behind the
    /// client's bar. `None` when the caster has no visible cast
    /// (instant, triggered non-channeled, finished, or unknown
    /// spell): the service then sends nothing for start/pushback
    /// events, and stop events resolve the name separately.
    #[must_use]
    pub fn cl_snapshot_for(&self, caster: ObjectGuid) -> Option<ClSnapshot> {
        let cast = self.casts.get(&caster)?;
        // Only casts with a client-visible bar: timed
        // non-triggered prepares and channels. Instant casts run
        // inline, triggered timed casts tick on the pending list
        // with no `SMSG_SPELL_START`, and gameobject casts are
        // triggered by construction — none ever showed a bar.
        if cast.triggered && !cast.channeling {
            return None;
        }
        if cast.total_ms == 0 {
            return None;
        }
        let spell = self.stores.spells.get(cast.spell_id)?;
        #[allow(clippy::cast_sign_loss)]
        let remaining_ms = cast.remaining_ms.max(0) as u32;
        Some(ClSnapshot {
            caster,
            caster_name: self.cl_caster_name(caster),
            spell_name: spell.name.clone(),
            spell_id: spell.id,
            total_ms: cast.total_ms,
            remaining_ms,
            icon: self
                .stores
                .spell_icons
                .base_name(spell.spell_icon_id)
                .map(str::to_string),
            channel: cast.channeling,
        })
    }

    /// Display name for a CL start/stop line: players and
    /// creatures by unit name, creatures without one by template
    /// name, anything else by guid (never empty, never a
    /// separator — the codec still sanitizes per §7 hygiene).
    /// Same accepted client limit as VS: same-name casters share
    /// one bar (last writer wins), never resolved server-side.
    #[must_use]
    pub fn cl_caster_name(&self, caster: ObjectGuid) -> String {
        if let Some(entry) = self.players.get(&caster) {
            let name = &entry.player.unit.world.name;
            if !name.is_empty() {
                return name.clone();
            }
        }
        if let Some(creature) = self.creatures.get(&caster) {
            if !creature.unit.world.name.is_empty() {
                return creature.unit.world.name.clone();
            }
            if !creature.info.name.is_empty() {
                return creature.info.name.clone();
            }
        }
        format!("unit {}", caster.counter())
    }

    /// Recipients for one caster's CL lines: players who see the
    /// caster (the same set that receives the stock cast visual),
    /// plus the caster itself when it is a player. Sorted for
    /// deterministic service order. WNL gating happens in the
    /// service (`wnl_send`); this is visibility only.
    #[must_use]
    pub fn cl_visible_players(&self, caster: ObjectGuid) -> Vec<ObjectGuid> {
        let mut out: Vec<ObjectGuid> = self
            .players
            .iter()
            .filter(|(guid, entry)| **guid == caster || entry.visible.contains(&caster))
            .map(|(guid, _)| *guid)
            .collect();
        out.sort_by_key(|guid| guid.raw());
        out
    }

    /// One recipient's current selection (`UNIT_FIELD_TARGET`,
    /// tracked from `CMSG_SET_SELECTION`): the CL `target` role
    /// goes to recipients whose selection is the caster, `plate`
    /// to everyone else in range.
    #[must_use]
    pub fn cl_player_target(&self, player: ObjectGuid) -> ObjectGuid {
        self.players
            .get(&player)
            .map_or(ObjectGuid::EMPTY, |entry| {
                entry
                    .player
                    .unit
                    .world
                    .object
                    .values()
                    .get_guid(offsets::UNIT_FIELD_TARGET)
            })
    }
}
