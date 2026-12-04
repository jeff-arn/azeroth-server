//! S5 (JEF-216): LG price medians + vendor prices (design §7.3).
//!
//! Request/response only, no push loop: `.wnl lg <itemId>` from every
//! tooltip hook (bursts on bag open) is answered with one
//! `LG itemId,median,vendor,samples` record through the gated
//! [`World::wnl_send`] (greeted + answered sessions only), so silent
//! clients stay byte-identical and the local fallback (seen auction
//! prices + learned/shipped vendor prices) is preserved by
//! construction — the server only fills the `server` source the
//! tooltip prefers.
//!
//! S5 ships vendor-only (decision 13.1, option (c)): `vendor` is the
//! live `item_template.SellPrice` per unit, `median`/`samples` are
//! always 0, unknown ids answer all zeros so the client's `asked` set
//! settles instead of re-asking. The median history (`wnl_price_sample`,
//! design §9) is a named follow-up; the grammar already carries the
//! full shape so it needs no wire change. No DDL in this slice.

#[allow(clippy::wildcard_imports)]
use super::*;

use std::collections::HashSet;
use std::time::{Duration, Instant};

use mangos_protocol::wnl as codec;

/// Distinct item ids answered per session per window (design §7.3
/// slice choice: the global token bucket meters bursts; this cap
/// blunts id-scanning — bag-open bursts repeat ids and never grow the
/// set). Over-limit asks drop silently.
pub(super) const LG_MAX_DISTINCT_IDS: usize = 120;
/// Sliding window for the distinct-id cap.
pub(super) const LG_WINDOW: Duration = Duration::from_secs(60);

/// Per-session distinct-id window for `lg` asks.
#[derive(Clone, Debug)]
pub(super) struct LgWindow {
    start: Instant,
    ids: HashSet<u32>,
}

impl LgWindow {
    fn fresh(now: Instant) -> Self {
        Self {
            start: now,
            ids: HashSet::new(),
        }
    }

    /// Admits one ask, resetting the window once it lapses. Returns
    /// `true` when the id may be answered (a repeat, or a new id under
    /// the cap).
    fn admit(&mut self, item_id: u32, now: Instant) -> bool {
        if now.duration_since(self.start) >= LG_WINDOW {
            *self = Self::fresh(now);
        }
        if self.ids.contains(&item_id) {
            return true;
        }
        if self.ids.len() >= LG_MAX_DISTINCT_IDS {
            return false;
        }
        self.ids.insert(item_id);
        true
    }
}

impl World {
    /// Family gate: hook master plus the per-family toggle.
    fn wnl_prices_enabled(&self) -> bool {
        self.wnl_enabled() && self.config.openvanilla_prices_enable
    }

    /// `.wnl lg <itemId>`: answers one `LG` record for the asked item,
    /// always (even unknown) so the client's `asked` set settles.
    /// Non-numeric args and over-limit distinct ids drop silently;
    /// delivery is gated on WNL sessions inside [`Self::wnl_send`].
    pub(super) fn on_wnl_lg(&mut self, id: SessionId, account_id: u32, args: &str) {
        if !self.wnl_prices_enabled() {
            return;
        }
        let Some(item_id) = codec::parse_lg_item_id(args) else {
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=lg account={account_id} outcome=silent-drop"),
            );
            return;
        };
        let admitted = self
            .wnl_lg_windows
            .entry(id)
            .or_insert_with(|| LgWindow::fresh(Instant::now()))
            .admit(item_id, Instant::now());
        if !admitted {
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=lg account={account_id} outcome=rate-limited"),
            );
            return;
        }
        let vendor = self
            .deps
            .world_stores
            .item_prototypes
            .get(item_id)
            .map_or(0, |proto| proto.sell_price);
        let body = codec::format_lg(&[codec::LgRecord {
            item_id,
            median: 0,
            vendor,
            samples: 0,
        }]);
        self.wnl_send(id, "LG", &body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lg_window_repeats_never_fill_the_cap() {
        let start = Instant::now();
        let mut window = LgWindow::fresh(start);
        for _ in 0..LG_MAX_DISTINCT_IDS + 10 {
            assert!(window.admit(2589, start));
        }
        assert!(window.admit(25, start));
    }

    #[test]
    fn lg_window_drops_past_cap() {
        let start = Instant::now();
        let mut window = LgWindow::fresh(start);
        for id in 0..LG_MAX_DISTINCT_IDS as u32 {
            assert!(window.admit(id, start));
        }
        assert!(!window.admit(LG_MAX_DISTINCT_IDS as u32, start));
        // Repeats of admitted ids still answer while over the cap.
        assert!(window.admit(0, start));
    }

    #[test]
    fn lg_window_resets_after_lapse() {
        let start = Instant::now();
        let mut window = LgWindow::fresh(start);
        for id in 0..LG_MAX_DISTINCT_IDS as u32 {
            assert!(window.admit(id, start));
        }
        assert!(!window.admit(LG_MAX_DISTINCT_IDS as u32, start));
        let later = start + LG_WINDOW;
        assert!(window.admit(LG_MAX_DISTINCT_IDS as u32, later));
        // Old ids were forgotten with the window.
        assert!(window.admit(0, later));
    }
}
