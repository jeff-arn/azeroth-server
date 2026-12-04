//! S8 (JEF-219): RS free resets + SP dual specs (design §7.6).
//!
//! The server is the truth for stored builds; the client owns the
//! planner (saved builds/share codes stay fully local) and the
//! switch progress bar. Every push and answer goes through the
//! gated [`World::wnl_send`] (full WNL sessions only); silent
//! clients keep the planner plus trainer respec and never see a line.
//!
//! Sacred-data care: resets and switches go through the existing
//! `Map::reset_talents` (free arm) / `apply_talent_build`
//! (`learn_spell_full` per rank spell) paths and the character save
//! — there is no parallel talent storage. The hook tables hold only
//! stored builds plus the active slot. Free WNL resets never touch
//! the trainer price curve (`reset_talents` with `no_cost` skips the
//! multiplier/time update, so the stock gossip path is untouched).
//!
//! Chosen switch restrictions (design §7.6 leaves the exact list to
//! the slice; decision 13.2 picks anti-spam only over a real reset
//! cooldown): reset refuses in combat, while dead, inside an
//! instance, with no spent points, and within 5 s of the previous
//! reset attempt (anti-spam, not a cooldown). Switch refuses in
//! combat and while dead, and is allowed inside instances out of
//! combat (the dual-spec use case, matching the client which only
//! gates reset on instances). Refusals re-send the unchanged `SP`
//! plus a normal system-chat line — never an invented `SP` error
//! form, and `RS err` only answers `respec`.
//!
//! Serialization (design §10: in-flight switch ⇒ drop) holds by
//! construction: the world actor handles one command at a time, so
//! two switches can never interleave on a character.
//!
//! `LL` is wire-ready in the codec but has no emission call today:
//! the level-up path (`give_level`) grants no spells in this model,
//! and announcing trainer purchases at the next ding would mislabel
//! them (design §7.6: "not trainer purchases later"). The push hooks
//! in at `PlayerLeveled` the moment a ding grants spells. `PG` is
//! waived in this slice: never sent (the client default keeps the
//! pet bar).

#[allow(clippy::wildcard_imports)]
use super::*;

use std::time::{Duration, Instant};

use mangos_protocol::wnl as codec;

/// `RS` anti-spam gap per character (decision 13.2: anti-spam only).
/// The wire still supports a real cooldown via `cooldown`; this
/// realm does not use it — "free resets" is the feature.
const RS_RESPEC_GAP: Duration = Duration::from_secs(5);

/// A character's live talent posture for gating, read in one map
/// lookup so combat/dead/instance/spent never disagree mid-command.
struct LiveGate {
    in_combat: bool,
    alive: bool,
    instance: bool,
    used_points: u32,
}

/// `respec` refusal reason (`None` = free reset allowed). Pure so
/// the enforcement matrix is unit-tested below; the handler only
/// reads the posture.
fn respec_refusal(gate: &LiveGate) -> Option<&'static str> {
    if !gate.alive {
        Some("dead")
    } else if gate.in_combat {
        Some("combat")
    } else if gate.instance {
        Some("instance")
    } else if gate.used_points == 0 {
        Some("nopoints")
    } else {
        None
    }
}

/// `spec` refusal prose (`None` = switch allowed). Switches mirror
/// reset except instances: out of combat, dual-spec is the use
/// case, so no instance gate (design §7.6).
fn switch_refusal(gate: &LiveGate) -> Option<&'static str> {
    if !gate.alive {
        Some("you're dead")
    } else if gate.in_combat {
        Some("you're in combat")
    } else {
        None
    }
}

impl World {
    /// Family gate: hook master plus the per-family toggle. Off
    /// answers nothing (not even `disabled`): silence is the
    /// stock-client rule, like every other family.
    fn wnl_talents_enabled(&self) -> bool {
        self.wnl_enabled() && self.config.openvanilla_talents_enable
    }

    /// One-lookup live posture for gating (combat/dead/instance
    /// from the authoritative map + unit state, spent points from
    /// the maintained `used_talent_count` recount).
    fn talent_gate(&self, actor_low: u32) -> Option<LiveGate> {
        let map_key = *self.player_map.get(&actor_low)?;
        let map = self.maps.get(&map_key)?;
        let player = map.player(player_guid(actor_low))?;
        Some(LiveGate {
            in_combat: player.unit.is_in_combat(),
            alive: player.unit.is_alive(),
            instance: self.deps.world_stores.maps.is_instance_map(map_key.map_id),
            used_points: player.used_talent_count,
        })
    }

    /// Live point distribution snapshot for storage.
    fn live_points(&self, actor_low: u32) -> Option<Vec<(u32, u32)>> {
        let map_key = *self.player_map.get(&actor_low)?;
        let map = self.maps.get(&map_key)?;
        Some(map.talent_build_points(player_guid(actor_low)))
    }

    /// Applies a stored distribution through the existing learn
    /// paths. Returns the learned count (`None` = player/map gone).
    fn apply_points(&mut self, actor_low: u32, points: &[(u32, u32)]) -> Option<usize> {
        let map_key = *self.player_map.get(&actor_low)?;
        let map = self.maps.get_mut(&map_key)?;
        Some(map.apply_talent_build(player_guid(actor_low), points))
    }

    /// Loads slots + active, initializing slot 1 from live talents
    /// and slot 2 empty on first `specs` (design §7.6). Returns
    /// `(active, [(name, blob); 2])`. DB failures fall back to the
    /// live snapshot with slot 2 empty: the `SP` answer always
    /// reflects session truth, and the failure is logged.
    fn spec_slots(&mut self, actor_low: u32) -> Option<(u8, Vec<(String, String)>)> {
        let mut names = vec![String::new(), String::new()];
        let mut blobs = vec![String::new(), String::new()];
        let mut active: u8 = 0;
        let mut initialized = false;
        match (
            self.deps.char_queries.spec_load(actor_low),
            self.deps.char_queries.spec_load_active(actor_low),
        ) {
            (Ok(rows), Ok(stored)) => {
                initialized = !rows.is_empty();
                for (index, name, talents) in rows {
                    if (1..=codec::SPEC_COUNT).contains(&index) {
                        let slot = usize::from(index - 1);
                        names[slot] = name;
                        blobs[slot] = talents;
                    }
                }
                if let Some(stored) = stored {
                    active = stored;
                }
            }
            (Err(e), _) | (_, Err(e)) => {
                self.log
                    .out(Level::Detail, &format!("WNL specs load failed: {e}"));
            }
        }
        if !(1..=codec::SPEC_COUNT).contains(&active) {
            active = 1;
        }
        if !initialized {
            let live = self.live_points(actor_low)?;
            blobs[0] = codec::encode_spec_blob(&live);
            if let Err(e) = self
                .deps
                .char_queries
                .spec_save(actor_low, 1, &names[0], &blobs[0])
            {
                self.log
                    .out(Level::Detail, &format!("WNL specs init slot 1 failed: {e}"));
            }
            if let Err(e) = self
                .deps
                .char_queries
                .spec_save(actor_low, 2, &names[1], &blobs[1])
            {
                self.log
                    .out(Level::Detail, &format!("WNL specs init slot 2 failed: {e}"));
            }
            if let Err(e) = self.deps.char_queries.spec_save_active(actor_low, active) {
                self.log
                    .out(Level::Detail, &format!("WNL specs init active failed: {e}"));
            }
        }
        Some((active, names.into_iter().zip(blobs).collect()))
    }

    /// Replies with the current `SP` (switch time 0: switches apply
    /// synchronously, so they are instant — design §7.6).
    fn send_sp(&mut self, id: SessionId, active: u8, slots: &[(String, String)]) {
        let names: Vec<String> = slots.iter().map(|(name, _)| name.clone()).collect();
        let body = codec::format_sp(active, codec::SPEC_COUNT, 0, &names);
        self.wnl_send(id, "SP", &body);
    }

    /// `.wnl specs`: answers the two stored builds (initializing
    /// from live talents on first ask). Read-only: never refused.
    pub(super) fn on_wnl_specs(&mut self, id: SessionId, actor_low: u32, account_id: u32) {
        if !self.wnl_talents_enabled() {
            return;
        }
        let Some((active, slots)) = self.spec_slots(actor_low) else {
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=specs account={account_id} outcome=no-player"),
            );
            return;
        };
        self.send_sp(id, active, &slots);
        self.log.out(
            Level::Detail,
            &format!("WNL cmd=specs account={account_id} outcome=answered"),
        );
    }

    /// `.wnl respec`: free reset of the active spec only. The live
    /// reset runs first through the existing path; the stored active
    /// slot is then re-saved from live (empty on success) so the
    /// build and the talents never disagree.
    pub(super) fn on_wnl_respec(&mut self, id: SessionId, actor_low: u32, account_id: u32) {
        if !self.wnl_talents_enabled() {
            return;
        }
        let now = Instant::now();
        if self
            .wnl_rs_last
            .get(&actor_low)
            .is_some_and(|last| now.duration_since(*last) < RS_RESPEC_GAP)
        {
            self.wnl_send(id, "RS", &codec::format_rs_err("cooldown"));
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=respec account={account_id} outcome=rate-limited"),
            );
            return;
        }
        self.wnl_rs_last.insert(actor_low, now);
        let gate = self.talent_gate(actor_low);
        let reason = gate.as_ref().and_then(respec_refusal);
        if reason.is_none() && gate.is_none() {
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=respec account={account_id} outcome=no-player"),
            );
            return;
        }
        if let Some(reason) = reason {
            self.wnl_send(id, "RS", &codec::format_rs_err(reason));
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=respec account={account_id} outcome=refused-{reason}"),
            );
            return;
        }
        let reset = {
            let map_key = self.player_map.get(&actor_low).copied();
            map_key
                .and_then(|map_key| self.maps.get_mut(&map_key))
                .is_some_and(|map| map.reset_talents(player_guid(actor_low), true))
        };
        if !reset {
            // Live state refused (nothing spent after all): say so
            // honestly rather than claiming a reset.
            self.wnl_send(id, "RS", &codec::format_rs_err("nopoints"));
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=respec account={account_id} outcome=noop"),
            );
            return;
        }
        // Re-save the active slot from live (empty after a real
        // reset). A persist failure is logged but the `RS ok` still
        // goes out: it describes the live talents, which did reset.
        if let Some((active, slots)) = self.spec_slots(actor_low) {
            let live = self.live_points(actor_low).unwrap_or_default();
            let blob = codec::encode_spec_blob(&live);
            let name = slots
                .get(usize::from(active - 1))
                .map_or("", |(name, _)| name.as_str());
            if let Err(e) = self
                .deps
                .char_queries
                .spec_save(actor_low, active, name, &blob)
            {
                self.log
                    .out(Level::Detail, &format!("WNL respec persist failed: {e}"));
            }
        }
        self.wnl_send(id, "RS", &codec::format_rs_ok());
        self.log.out(
            Level::Detail,
            &format!("WNL cmd=respec account={account_id} outcome=ok"),
        );
    }

    /// `.wnl spec <n>`: save live into the active slot, clear,
    /// apply slot `n`, reply fresh `SP` (the reply is how the client
    /// ends its switching state — always sent). Refusals re-send
    /// the unchanged `SP` plus a plain system-chat line (design
    /// §7.6: the client has no `SP` error form).
    pub(super) fn on_wnl_spec(
        &mut self,
        id: SessionId,
        actor_low: u32,
        account_id: u32,
        args: &str,
    ) {
        if !self.wnl_talents_enabled() {
            return;
        }
        let Some((active, mut slots)) = self.spec_slots(actor_low) else {
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=spec account={account_id} outcome=no-player"),
            );
            return;
        };
        let target = codec::parse_spec_num(args).unwrap_or(0);
        if !(1..=codec::SPEC_COUNT).contains(&target) {
            self.send_sp(id, active, &slots);
            self.send_sys_text(
                id,
                "Couldn't switch specs: there are only two specs (1 and 2).",
            );
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=spec account={account_id} outcome=bad-slot"),
            );
            return;
        }
        if target == active {
            self.send_sp(id, active, &slots);
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=spec account={account_id} outcome=noop"),
            );
            return;
        }
        let gate = self.talent_gate(actor_low);
        let refusal = match gate.as_ref() {
            None => Some("no-player"),
            Some(gate) => switch_refusal(gate),
        };
        if let Some(why) = refusal {
            self.send_sp(id, active, &slots);
            if why != "no-player" {
                self.send_sys_text(id, &format!("Couldn't switch specs: {why}."));
            }
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=spec account={account_id} outcome=refused-{why}"),
            );
            return;
        }
        // Snapshot live into the outgoing slot first: a store
        // failure here aborts before any live change, so no build
        // is ever silently lost.
        let live = self.live_points(actor_low).unwrap_or_default();
        let live_blob = codec::encode_spec_blob(&live);
        if let Err(e) = self.deps.char_queries.spec_save(
            actor_low,
            active,
            slots
                .get(usize::from(active - 1))
                .map_or("", |(name, _)| name.as_str()),
            &live_blob,
        ) {
            self.log.out(
                Level::Detail,
                &format!("WNL spec save-outgoing failed: {e}"),
            );
            self.send_sp(id, active, &slots);
            self.send_sys_text(id, "Couldn't switch specs: the realm store is unavailable.");
            return;
        }
        slots[usize::from(active - 1)].1.clone_from(&live_blob);
        let target_blob = slots[usize::from(target - 1)].1.clone();
        let points = codec::decode_spec_blob(&target_blob).unwrap_or_default();
        let applied = self.apply_points(actor_low, &points).unwrap_or(0);
        if applied != points.len() {
            self.log.out(
                Level::Detail,
                &format!(
                    "WNL cmd=spec account={account_id} outcome=partial-apply {applied}/{}",
                    points.len()
                ),
            );
        }
        if let Err(e) = self.deps.char_queries.spec_save_active(actor_low, target) {
            self.log
                .out(Level::Detail, &format!("WNL spec save-active failed: {e}"));
        }
        self.send_sp(id, target, &slots);
        self.log.out(
            Level::Detail,
            &format!("WNL cmd=spec account={account_id} outcome=ok-{active}-{target}"),
        );
    }

    /// `.wnl specname <n> <name…>`: renames a slot, replies fresh
    /// `SP`. Metadata-only: allowed in combat.
    pub(super) fn on_wnl_specname(
        &mut self,
        id: SessionId,
        actor_low: u32,
        account_id: u32,
        args: &str,
    ) {
        if !self.wnl_talents_enabled() {
            return;
        }
        let Some((active, mut slots)) = self.spec_slots(actor_low) else {
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=specname account={account_id} outcome=no-player"),
            );
            return;
        };
        let (slot, name) = match codec::parse_specname(args) {
            Some((slot, name)) if (1..=codec::SPEC_COUNT).contains(&slot) => (slot, name),
            _ => {
                self.log.out(
                    Level::Detail,
                    &format!("WNL cmd=specname account={account_id} outcome=silent-drop"),
                );
                return;
            }
        };
        let clean = codec::sanitize_spec_name(&name);
        if clean.is_empty() {
            self.log.out(
                Level::Detail,
                &format!("WNL cmd=specname account={account_id} outcome=silent-drop"),
            );
            return;
        }
        let entry = &mut slots[usize::from(slot - 1)];
        entry.0.clone_from(&clean);
        if let Err(e) = self
            .deps
            .char_queries
            .spec_save(actor_low, slot, &clean, &entry.1)
        {
            self.log
                .out(Level::Detail, &format!("WNL specname persist failed: {e}"));
            return;
        }
        self.send_sp(id, active, &slots);
        self.log.out(
            Level::Detail,
            &format!("WNL cmd=specname account={account_id} outcome=ok-{slot}"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(in_combat: bool, alive: bool, instance: bool, used_points: u32) -> LiveGate {
        LiveGate {
            in_combat,
            alive,
            instance,
            used_points,
        }
    }

    #[test]
    fn respec_refusal_matrix() {
        // Free reset allowed: standing in the open world, points spent.
        assert_eq!(respec_refusal(&gate(false, true, false, 3)), None);
        // Dead first (a corpse cannot reset), then combat, then
        // instance, then nothing spent — fixed priority so the
        // client maps one stable reason.
        assert_eq!(respec_refusal(&gate(false, false, false, 3)), Some("dead"));
        assert_eq!(respec_refusal(&gate(false, false, true, 0)), Some("dead"));
        assert_eq!(respec_refusal(&gate(true, true, false, 3)), Some("combat"));
        assert_eq!(respec_refusal(&gate(true, true, true, 3)), Some("combat"));
        assert_eq!(
            respec_refusal(&gate(false, true, true, 3)),
            Some("instance")
        );
        assert_eq!(
            respec_refusal(&gate(false, true, true, 0)),
            Some("instance")
        );
        assert_eq!(
            respec_refusal(&gate(false, true, false, 0)),
            Some("nopoints")
        );
    }

    #[test]
    fn switch_refusal_matrix() {
        // Out of combat the switch is allowed — including inside an
        // instance (the dual-spec use case) and with nothing spent.
        assert_eq!(switch_refusal(&gate(false, true, false, 3)), None);
        assert_eq!(switch_refusal(&gate(false, true, true, 2)), None);
        assert_eq!(switch_refusal(&gate(false, true, true, 0)), None);
        // Dead and combat refuse with plain chat prose (the client
        // has no `SP` error form).
        assert_eq!(
            switch_refusal(&gate(false, false, false, 3)),
            Some("you're dead")
        );
        assert_eq!(
            switch_refusal(&gate(true, true, false, 3)),
            Some("you're in combat")
        );
        assert_eq!(
            switch_refusal(&gate(true, false, true, 3)),
            Some("you're dead")
        );
    }

    #[test]
    fn switch_seconds_are_zero_for_instant_switches() {
        // The `SP` answer always carries the third head field (0 =
        // instant): once switches take time the field carries it,
        // never omitted (design §7.6).
        let body = codec::format_sp(1, codec::SPEC_COUNT, 0, &[]);
        assert_eq!(body, "1,2,0;;");
        assert_eq!(codec::parse_sp(&body).expect("parses").switch_secs, Some(0));
    }
}
