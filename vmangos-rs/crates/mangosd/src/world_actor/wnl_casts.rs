//! S11 (JEF-222): CL enemy cast data (design §7.9).
//!
//! Pure push, no upward command. The map records cast-state
//! transitions beside the real lifecycle (start beside
//! `SMSG_SPELL_START`, channel start, pushback beside the delay
//! visuals, stop on finish/interrupt/silent-cancel/death); this
//! service drains them every world tick and sends one `CL`
//! start/stop per recipient through the gated [`World::wnl_send`]
//! (greeted + answered sessions only). The role is per-recipient:
//! `target` when the recipient's current selection is the caster,
//! `plate` for other in-range recipients. `interruptible` is
//! always `1`: this realm models no interrupt immunity, so every
//! timed cast can be interrupted — the grammar still carries `0`
//! for a future model. Icon base names reuse `spell_icons`
//! (shared with VS, never duplicated). Silent clients keep the
//! swing timer only: no CL line ever reaches them.

#[allow(clippy::wildcard_imports)]
use super::*;

use mangos_protocol::wnl as codec;

/// Which clock a CL start re-send carries (design §7.9): fresh
/// casts time the full duration, pushbacks restart the bar at the
/// new remaining total.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ClClock {
    Full,
    Remaining,
}

impl World {
    /// Family gate: hook master plus the per-family toggle.
    fn wnl_casting_enabled(&self) -> bool {
        self.wnl_enabled() && self.config.openvanilla_casting_enable
    }

    /// Whether any human session could receive a push (cheap
    /// early-out before draining map event queues every tick).
    fn wnl_cl_any_session(&self) -> bool {
        self.sessions.values().any(|entry| entry.wnl.is_session())
    }

    /// Per-tick CL driver, called after `update_maps` in the world
    /// tick: drains each map's cast-event queue and pushes one
    /// start/stop per visible recipient. Read-only against the
    /// cast slots; delivery rides the gated `wnl_send`, so silent
    /// clients and non-WNL sessions observe nothing.
    pub(super) fn update_wnl_casts(&mut self) {
        if !self.wnl_casting_enabled() || !self.wnl_cl_any_session() {
            return;
        }
        // Phase 1: drain every map's event queue (mutable borrow
        // ends here; snapshots below reborrow immutably).
        let mut drained: Vec<(MapKey, mangos_map::spells::cl::ClEvent)> = Vec::new();
        for (key, map) in &mut self.maps {
            drained.extend(map.take_cl_events().into_iter().map(|event| (*key, event)));
        }
        // Phase 2: one body per visible recipient, fully built
        // before any send (`wnl_send` needs `&mut self`).
        let mut pushes: Vec<(SessionId, String)> = Vec::new();
        for (key, event) in drained {
            let Some(map) = self.maps.get(&key) else {
                continue;
            };
            pushes.extend(self.cl_drain_event(key, map, event));
        }
        for (id, body) in pushes {
            self.wnl_send(id, "CL", &body);
        }
    }

    /// One drained event to per-recipient `(session, body)` pushes.
    /// Starts/pushbacks re-resolve the live slot (a cast that ended
    /// between record and drain sends nothing — the stop still
    /// queued behind it closes the bar). Stops name the caster from
    /// the map (corpses and dead casters stay on it, so the name
    /// matches the earlier start).
    fn cl_drain_event(
        &self,
        key: MapKey,
        map: &mangos_map::Map,
        event: mangos_map::spells::cl::ClEvent,
    ) -> Vec<(SessionId, String)> {
        use mangos_map::spells::cl::ClEventKind;
        let caster = event.caster;
        match event.kind {
            ClEventKind::Start => self.cl_push_live(key, map, caster, ClClock::Full),
            ClEventKind::Pushback => self.cl_push_live(key, map, caster, ClClock::Remaining),
            ClEventKind::Stop { interrupted } => {
                let name = map.cl_caster_name(caster);
                self.cl_push_stop(key, map, caster, &name, interrupted)
            }
        }
    }

    /// Start/pushback for a live slot cast: one body per visible
    /// WNL-session recipient, role from their selection.
    fn cl_push_live(
        &self,
        key: MapKey,
        map: &mangos_map::Map,
        caster: ObjectGuid,
        clock: ClClock,
    ) -> Vec<(SessionId, String)> {
        let Some(snapshot) = map.cl_snapshot_for(caster) else {
            return Vec::new();
        };
        let dur_ms = match clock {
            ClClock::Full => snapshot.total_ms,
            ClClock::Remaining => snapshot.remaining_ms,
        };
        let mut pushes = Vec::new();
        for recipient_low in self.cl_recipients(key, map, caster) {
            let Some(id) = self.player_session.get(&recipient_low).copied() else {
                continue;
            };
            let role = if map.cl_player_target(player_guid(recipient_low)) == caster {
                codec::ClRole::Target
            } else {
                codec::ClRole::Plate
            };
            pushes.push((
                id,
                codec::format_cl_start(&codec::ClStart {
                    role,
                    caster: snapshot.caster_name.clone(),
                    spell: snapshot.spell_name.clone(),
                    dur_ms,
                    interruptible: true,
                    icon: snapshot.icon.clone(),
                    channel: snapshot.channel,
                }),
            ));
        }
        pushes
    }

    /// Stop for a cast that left the slot: same recipients and
    /// role rule as the start, so the bar that opened closes.
    /// Recipients that never got a start ignore it client-side
    /// (`casts[caster]` is nil-safe).
    fn cl_push_stop(
        &self,
        key: MapKey,
        map: &mangos_map::Map,
        caster: ObjectGuid,
        name: &str,
        interrupted: bool,
    ) -> Vec<(SessionId, String)> {
        let mut pushes = Vec::new();
        for recipient_low in self.cl_recipients(key, map, caster) {
            let Some(id) = self.player_session.get(&recipient_low).copied() else {
                continue;
            };
            let role = if map.cl_player_target(player_guid(recipient_low)) == caster {
                codec::ClRole::Target
            } else {
                codec::ClRole::Plate
            };
            pushes.push((id, codec::format_cl_stop(role, name, interrupted)));
        }
        pushes
    }

    /// Recipients for one caster's CL lines: visible players on
    /// this map, lowest-low first for deterministic log order.
    /// WNL gating happens in `wnl_send`; bot sessions never have
    /// entries in `player_session`, so they stay data-only.
    fn cl_recipients(&self, key: MapKey, map: &mangos_map::Map, caster: ObjectGuid) -> Vec<u32> {
        let mut recipients: Vec<u32> = map
            .cl_visible_players(caster)
            .into_iter()
            .filter(|guid| self.player_map.get(&guid.counter()) == Some(&key))
            .map(ObjectGuid::counter)
            .collect();
        recipients.sort_unstable();
        recipients
    }
}
