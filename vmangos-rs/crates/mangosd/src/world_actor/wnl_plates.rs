//! S6 (JEF-217): VS nameplate debuff timers (design §7.4).
//!
//! Pure push, no upward command. The map marks aura-changed victims
//! dirty on apply/refresh/stack-change/removal; this service drains
//! the dirty set every world tick and sends one
//! `VS <unit>;<icon>,<remainMs>` body per caster through the gated
//! [`World::wnl_send`] (greeted + answered sessions only), filtered to
//! the recipient's own live harmful auras with known icons. A 5 s
//! heartbeat resends live tables so long debuffs track real expiry
//! after pauses. Removal needs no packet: the icon vanishes
//! stock-side and the stale client entry stops rendering past its
//! deadline (`updateDebuffs` requires `exp > now`).
//!
//! Same-name creatures share the client's per-unit timer table (last
//! writer wins) — accepted client limit, recorded in design §7.4, not
//! resolved server-side.

#[allow(clippy::wildcard_imports)]
use super::*;

use mangos_guid::ObjectGuid;
use mangos_protocol::wnl as codec;

/// VS heartbeat cadence in world ticks (100 × 50 ms = 5 s, the
/// drift-correction resend of design §7.4).
const VS_HEARTBEAT_TICKS: u64 = 100;

impl World {
    /// Family gate: hook master plus the per-family toggle.
    fn wnl_plates_enabled(&self) -> bool {
        self.wnl_enabled() && self.config.openvanilla_plates_enable
    }

    /// Whether any human session could receive a push (cheap
    /// early-out before draining map dirty sets every tick).
    fn wnl_vs_any_session(&self) -> bool {
        self.sessions.values().any(|entry| entry.wnl.is_session())
    }

    /// Per-tick VS driver, called after `update_maps` in the world
    /// tick: drains each map's aura-dirty victims and pushes fresh
    /// per-caster bodies, plus a 5 s heartbeat resend for live tables.
    /// Read-only against the aura holders; delivery rides the gated
    /// `wnl_send`, so silent clients and non-WNL sessions observe
    /// nothing.
    pub(super) fn update_wnl_vs(&mut self) {
        if !self.wnl_plates_enabled() || !self.wnl_vs_any_session() {
            return;
        }
        // Phase 1: drain dirty victims per map (mutable borrow ends
        // here; snapshots below reborrow immutably).
        let mut dirty: Vec<(MapKey, ObjectGuid)> = Vec::new();
        for (key, map) in &mut self.maps {
            dirty.extend(map.take_vs_dirty().into_iter().map(|victim| (*key, victim)));
        }
        // Phase 2: rebuild per-caster bodies for WNL sessions.
        // (victim, body) fully built before any send (`wnl_send`
        // needs `&mut self`).
        let mut pushes: Vec<(SessionId, String)> = Vec::new();
        for (key, victim) in &dirty {
            let Some(map) = self.maps.get(key) else {
                continue;
            };
            for caster_low in map.vs_caster_lows(*victim) {
                let Some(id) = self.player_session.get(&caster_low).copied() else {
                    self.wnl_vs_last.remove(&(caster_low, victim.raw()));
                    continue;
                };
                // Same-map recipients only: the caster applied the aura
                // in this map's combat.
                if self.player_map.get(&caster_low) != Some(key) {
                    continue;
                }
                let caster = player_guid(caster_low);
                match map.vs_snapshot_for(*victim, caster) {
                    Some(snapshot) => {
                        let body = codec::format_vs(
                            &snapshot.unit_name,
                            &snapshot
                                .entries
                                .iter()
                                .map(|entry| codec::VsRecord {
                                    icon: entry.icon.clone(),
                                    remain_ms: entry.remain_ms,
                                })
                                .collect::<Vec<_>>(),
                        );
                        self.wnl_vs_last.insert(
                            (caster_low, victim.raw()),
                            (*key, body.clone(), self.wnl_vs_ticks),
                        );
                        pushes.push((id, body));
                    }
                    None => {
                        self.wnl_vs_last.remove(&(caster_low, victim.raw()));
                    }
                }
            }
        }
        for (id, body) in pushes {
            self.wnl_send(id, "VS", &body);
        }
        // Phase 3: 5 s heartbeat — resend live tables with fresh
        // remaining times; drop entries whose auras expired or whose
        // recipient left. The tick counter advances every run so the
        // heartbeat stays on a 5 s grid from service start.
        if self.wnl_vs_ticks % VS_HEARTBEAT_TICKS == 0 {
            self.wnl_vs_heartbeat();
        }
        self.wnl_vs_ticks += 1;
    }

    /// Heartbeat resend for tracked per-caster tables (design §7.4
    /// drift correction). Recomputes every entry from the live holder
    /// so the countdown stays in sync with actual expiry; silent when
    /// nothing is live.
    fn wnl_vs_heartbeat(&mut self) {
        let mut resends: Vec<(SessionId, String)> = Vec::new();
        let mut drops: Vec<(u32, u64)> = Vec::new();
        let mut stamps: Vec<((u32, u64), String)> = Vec::new();
        for ((caster_low, victim_raw), (key, _, _)) in &self.wnl_vs_last {
            let victim = ObjectGuid::from_raw(*victim_raw);
            let live = self
                .player_session
                .get(caster_low)
                .copied()
                .filter(|_| self.player_map.get(caster_low) == Some(key))
                .and_then(|id| {
                    self.maps
                        .get(key)
                        .and_then(|map| map.vs_snapshot_for(victim, player_guid(*caster_low)))
                        .map(|snapshot| (id, snapshot))
                });
            match live {
                Some((id, snapshot)) => {
                    let body = codec::format_vs(
                        &snapshot.unit_name,
                        &snapshot
                            .entries
                            .iter()
                            .map(|entry| codec::VsRecord {
                                icon: entry.icon.clone(),
                                remain_ms: entry.remain_ms,
                            })
                            .collect::<Vec<_>>(),
                    );
                    resends.push((id, body.clone()));
                    stamps.push(((*caster_low, *victim_raw), body));
                }
                None => drops.push((*caster_low, *victim_raw)),
            }
        }
        for (key, body) in stamps {
            if let Some(entry) = self.wnl_vs_last.get_mut(&key) {
                entry.1 = body;
                entry.2 = self.wnl_vs_ticks;
            }
        }
        for key in drops {
            self.wnl_vs_last.remove(&key);
        }
        for (id, body) in resends {
            self.wnl_send(id, "VS", &body);
        }
    }
}
