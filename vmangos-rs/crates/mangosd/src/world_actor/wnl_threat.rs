//! S4 (JEF-215): VG threat feed (design §7.2).
//!
//! Pure push, no upward command. Every 500 ms (every 10th 50 ms world
//! tick) each in-combat creature with a non-empty threat list yields
//! one body per recipient, sent through the gated [`World::wnl_send`]
//! (greeted + answered sessions only), plus an immediate refresh when
//! a victim changes and one `VG -` on transition out.
//!
//! Target choice (design §7.2: "the player's current target ...;
//! else the creature currently attacking the player ..."): player
//! selection (`CMSG_SET_SELECTION`) is unhandled server-wide, so the
//! current-target arm is unimplementable here. The service implements
//! the second arm — the creature attacking the recipient with the
//! largest list — with a group fallback so a zero-threat groupmate
//! (a healer not yet aggroed) still sees the fight with an `S,0,0`
//! record instead of nothing.

#[allow(clippy::wildcard_imports)]
use super::*;

use mangos_protocol::wnl as codec;

/// VG push cadence in world ticks (10 × 50 ms = 500 ms, design §7.2).
const VG_TICK_PERIOD: u64 = 10;

impl World {
    /// Family gate: hook master plus the per-family toggle.
    fn wnl_threat_enabled(&self) -> bool {
        self.wnl_enabled() && self.config.openvanilla_threat_enable
    }

    /// Whether any human session could receive a push (cheap
    /// early-out before scanning threat tables every tick).
    fn wnl_any_session(&self) -> bool {
        self.sessions.values().any(|entry| entry.wnl.is_session())
    }

    /// Per-tick VG driver, called after `update_maps` in the world
    /// tick: a full refresh every 500 ms, an immediate full refresh
    /// when any combat victim changed since the last tick (design
    /// §7.2 "immediately on victim change"), and one `VG -` per
    /// recipient on transition out. Read-only against the threat
    /// managers; delivery rides the gated `wnl_send`.
    pub(super) fn update_wnl_threat(&mut self) {
        if !self.wnl_threat_enabled() || !self.wnl_any_session() {
            return;
        }
        let mut overview: Vec<(MapKey, ObjectGuid, Option<ObjectGuid>)> = Vec::new();
        for (key, map) in &self.maps {
            overview.extend(
                map.vg_combat_overview()
                    .into_iter()
                    .map(|(creature, victim)| (*key, creature, victim)),
            );
        }
        let changed = overview.iter().any(|(_, creature, victim)| {
            self.wnl_vg_victims.get(&creature.raw()).copied() != victim.map(ObjectGuid::raw)
        });
        // Refresh the victim memory every tick so the next tick's
        // comparison sees transitions, even on non-push ticks.
        self.wnl_vg_victims.clear();
        for (_, creature, victim) in &overview {
            self.wnl_vg_victims
                .insert(creature.raw(), victim.map_or(0, ObjectGuid::raw));
        }
        // Victim changes push immediately; otherwise the 500 ms beat
        // doubles as the heartbeat against the client's 6 s stale-hide.
        let due = changed || self.wnl_vg_ticks % VG_TICK_PERIOD == 0;
        self.wnl_vg_ticks += 1;
        if due {
            self.wnl_push_threat_tables();
        }
    }

    /// Full VG refresh: one body per recipient over every combat
    /// creature, `VG -` once per recipient with no target left.
    fn wnl_push_threat_tables(&mut self) {
        // (recipient low, creature raw, body), fully built before any
        // send (sends need `&mut self`).
        let mut pushes: Vec<(u32, u64, String)> = Vec::new();
        // Recipients with no qualifying target that previously had
        // one: they get one `VG -`.
        let mut hides: Vec<u32> = Vec::new();
        {
            let mut bodies: std::collections::HashMap<u32, (u64, String)> =
                std::collections::HashMap::new();
            for (key, map) in self.maps.iter().map(|(key, map)| (*key, map)) {
                // Lowest guid first: equal-size tie-breaks and group
                // fallbacks resolve deterministically, independent of
                // map iteration order.
                let mut snaps: Vec<mangos_map::ai::VgThreatSnapshot> = map
                    .vg_combat_overview()
                    .into_iter()
                    .filter_map(|(creature, _)| map.vg_threat_snapshot(creature))
                    .filter(|snap| !snap.creature_name.is_empty())
                    .collect();
                snaps.sort_by_key(|snap| snap.creature.raw());
                for snap in &snaps {
                    let creature = snap.creature;
                    for recipient_low in self.vg_recipients(key, snap) {
                        let recipient = player_guid(recipient_low);
                        // One creature per recipient: the creature
                        // attacking them with the largest list (entry
                        // count); ties break on lowest guid for
                        // determinism.
                        let challenger = (snap.entries.len(), snap.creature.raw());
                        let keep = bodies.get(&recipient_low).is_none_or(|(held_raw, _)| {
                            let held_len = self.vg_list_len(key, *held_raw).unwrap_or(0);
                            challenger.0 > held_len
                                || (challenger.0 == held_len && challenger.1 < *held_raw)
                        });
                        if !keep || snap.entries.iter().all(|row| row.target != recipient) {
                            // Recipient not on this table: only a
                            // group fallback when they have no
                            // on-list creature yet.
                            if bodies.contains_key(&recipient_low) {
                                continue;
                            }
                        }
                        let rows: Vec<codec::VgRow> = snap
                            .entries
                            .iter()
                            .map(|row| codec::VgRow {
                                name: row.name.clone(),
                                threat: row.threat,
                                is_self: row.target == recipient,
                                is_victim: Some(row.target) == snap.victim,
                            })
                            .collect();
                        let self_in_melee = snap
                            .entries
                            .iter()
                            .find(|row| row.target == recipient)
                            .map_or_else(
                                || map.vg_in_melee(creature, recipient),
                                |row| row.in_melee,
                            );
                        bodies.insert(
                            recipient_low,
                            (
                                creature.raw(),
                                codec::format_vg(&snap.creature_name, &rows, self_in_melee),
                            ),
                        );
                    }
                }
            }
            for (recipient_low, (creature_raw, body)) in bodies {
                pushes.push((recipient_low, creature_raw, body));
            }
            for low in self.wnl_vg_last.keys().copied().collect::<Vec<_>>() {
                if pushes.iter().all(|(pushed, _, _)| *pushed != low) {
                    hides.push(low);
                }
            }
        }
        for (recipient_low, creature_raw, body) in pushes {
            if let Some(id) = self.player_session.get(&recipient_low).copied() {
                self.wnl_send(id, "VG", &body);
                self.wnl_vg_last.insert(recipient_low, (creature_raw, body));
            } else {
                self.wnl_vg_last.remove(&recipient_low);
            }
        }
        for recipient_low in hides {
            if let Some(id) = self.player_session.get(&recipient_low).copied() {
                self.wnl_send(id, "VG", codec::VG_HIDE);
            }
            self.wnl_vg_last.remove(&recipient_low);
        }
    }

    /// Entry count for the tie-break (threat-list size of a combat
    /// creature on a map, if it still qualifies).
    fn vg_list_len(&self, key: MapKey, creature_raw: u64) -> Option<usize> {
        self.maps.get(&key).and_then(|map| {
            map.vg_threat_snapshot(ObjectGuid::from_raw(creature_raw))
                .filter(|snap| snap.in_combat && !snap.entries.is_empty())
                .map(|snap| snap.entries.len())
        })
    }

    /// Recipients for one combat creature: listed players plus their
    /// same-map group members (design §7.2 "combat group/visibility",
    /// never world-broadcast). Bots stay in the data (a bot tank
    /// appears by name) but never receive: `wnl_send` skips them.
    fn vg_recipients(&self, key: MapKey, snap: &mangos_map::ai::VgThreatSnapshot) -> Vec<u32> {
        use std::collections::HashSet;
        let mut out: HashSet<u32> = HashSet::new();
        for row in &snap.entries {
            if !row.target.is_player() {
                continue;
            }
            let low = row.target.counter();
            if self.player_map.get(&low) != Some(&key) {
                continue;
            }
            out.insert(low);
            if let Some(group_key) = self.player_group.get(&low).copied()
                && let Some(group) = self.groups.get(&group_key)
            {
                for member in group.members() {
                    if self.player_map.get(&member.guid_low) == Some(&key) {
                        out.insert(member.guid_low);
                    }
                }
            }
        }
        let mut recipients: Vec<u32> = out.into_iter().collect();
        recipients.sort_unstable();
        recipients
    }
}
