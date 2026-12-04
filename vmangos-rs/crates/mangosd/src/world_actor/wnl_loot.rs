//! S9 (JEF-220): AL merged area loot (design §7.7).
//!
//! Up: none — the stock loot flow drives it. Down: one `AL` line per
//! merged loot open, sent through the gated [`World::wnl_send`]
//! (full WNL sessions only). The merge itself lives in
//! `mangos-map` (`arm_area_loot` / `area_loot_merges`); this arm only
//! decides *whether* the open may merge (WNL session + family on),
//! arms the map, and announces the merged window the map built.
//!
//! Silent clients keep single-window loot: an unarmed open takes the
//! stock single-corpse path in the map and no `AL` line is ever sent.
//! With `OpenVanilla.Loot.Enable` off (the kill-switch) nothing arms
//! and no loot caps are advertised.

#[allow(clippy::wildcard_imports)]
use super::*;

use mangos_guid::ObjectGuid;
use mangos_protocol::wnl as codec;

impl World {
    /// Family gate: hook master plus the per-family toggle.
    fn wnl_loot_enabled(&self) -> bool {
        self.wnl_enabled() && self.config.openvanilla_loot_enable
    }

    /// Whether this loot open may merge: a full WNL session
    /// (greeted and answered, design §3.6) on a non-bot session with
    /// the loot family enabled. Everything else opens single-corpse
    /// windows.
    fn wnl_loot_merge_for(&self, id: SessionId) -> bool {
        if !self.wnl_loot_enabled() || self.bot_sessions.contains_key(&id) {
            return false;
        }
        self.sessions
            .get(&id)
            .is_some_and(|entry| entry.wnl.is_session())
    }

    /// Arms the map for a possible merge and runs the stock loot open,
    /// then announces the merged window (if the map built one) with a
    /// single gated `AL` line. Called from the `CMSG_LOOT` creature
    /// arm; every other guid kind takes the stock path unarmed.
    pub(super) fn on_loot_open_maybe_merged(
        &mut self,
        id: SessionId,
        map_key: MapKey,
        player: ObjectGuid,
        raw: u64,
    ) {
        let target = ObjectGuid::from_raw(raw);
        let engage = target.is_creature() && self.wnl_loot_merge_for(id);
        if engage {
            if let Some(map) = self.maps.get_mut(&map_key) {
                map.arm_area_loot(player);
                map.handle_loot(player, target);
            }
            let announce = self
                .maps
                .get(&map_key)
                .and_then(|map| map.area_loot_announce(player));
            if let Some(announce) = announce {
                let slots: Vec<codec::AlSlot> = announce
                    .slots
                    .iter()
                    .map(|(slot, source)| codec::AlSlot {
                        slot: *slot,
                        source: *source,
                    })
                    .collect();
                let body = codec::format_al(announce.corpses, announce.copper, &slots);
                self.wnl_send(id, "AL", &body);
            }
            return;
        }
        if let Some(map) = self.maps.get_mut(&map_key) {
            map.handle_loot(player, target);
        }
    }
}
