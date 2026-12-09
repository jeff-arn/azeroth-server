//! WNL session behaviour: greeting hook, push gate, and `.wnl`
//! dispatch (design §3, §6).
//!
//! S1 owns transport only: `HI` greeting, `.wnl hi` promotion, silent
//! drop of every not-yet-implemented command, and the `tm`/`wf`/`gm`
//! second hellos (silence = off; the `gm` security gate still lands so
//! S2 cannot get it wrong).

#[allow(clippy::wildcard_imports)]
use super::*;
use crate::wnl::{
    WnlCarrier, build_addon_packet, build_system_packet, encode_wnl, gm_hello_granted,
};
use mangos_protocol::wnl as codec;

impl World {
    /// Master switch (design §3.1, §5).
    pub(super) fn wnl_enabled(&self) -> bool {
        self.config.openvanilla_enable
    }

    /// Greet once per world entry (design §3.1): after the login packet
    /// train is queued, human sessions only, never the character screen
    /// (no player GUID there), never bots, never while disabled. Sends
    /// `HI 1 <caps>` on the configured carrier; S1 advertises no caps
    /// (transport only, design §4). Idempotent: re-greeting on map
    /// transfer only refreshes version/caps client-side.
    ///
    /// PZ note (design §8.2, decision 6): this realm has no hearthstone /
    /// blessing overrides (no such keys in `ServerConfig`; stock 1.12.1
    /// is 3600 s / 300 s per `Pace.lua`), so no `PZ` line is emitted.
    pub(super) fn maybe_greet_wnl(&mut self, id: SessionId) {
        if !self.wnl_enabled() || self.bot_sessions.contains_key(&id) {
            return;
        }
        let Some(guid_low) = self.sessions.get(&id).and_then(|entry| entry.player_guid) else {
            return;
        };
        let recipient = player_guid(guid_low);
        let carrier = WnlCarrier::from_config(&self.config.openvanilla_carrier);
        // The body is the version plus `caps.join(",")`, the `HI` tag
        // comes from the encoder (design §4). S1 shipped transport
        // only (bare version); S3 appends the first caps.
        let version = self.config.openvanilla_hi_version.clone();
        if let Some(entry) = self.sessions.get_mut(&id) {
            entry.wnl.greeted = true;
        }
        // One logical line, one carrier, never duplicated (design §3.2).
        // Capabilities advertise exactly the landed families (design
        // §4): S3 adds `Quests,CP`, S4 adds `Threat,VG`, S5 adds
        // `Prices,LG`, S6 adds `Plates,VS`, S7 adds `Achievements,AC`,
        // S8 `Talents,RS,SP`, S9 `Loot,AL`, S10 `Essentials,NP`,
        // S11 `Casting,CL`, each only when its family is enabled.
        let mut caps: Vec<&str> = Vec::new();
        if self.config.openvanilla_quests_enable {
            caps.extend(["Quests", "CP"]);
        }
        if self.config.openvanilla_threat_enable {
            caps.extend(["Threat", "VG"]);
        }
        if self.config.openvanilla_prices_enable {
            caps.extend(["Prices", "LG"]);
        }
        if self.config.openvanilla_plates_enable {
            caps.extend(["Plates", "VS"]);
        }
        if self.config.openvanilla_achievements_enable {
            caps.extend(["Achievements", "AC"]);
        }
        if self.config.openvanilla_talents_enable {
            caps.extend(["Talents", "RS", "SP"]);
        }
        if self.config.openvanilla_loot_enable {
            caps.extend(["Loot", "AL"]);
        }
        if self.config.openvanilla_quests_enable {
            caps.extend(["Essentials", "NP"]);
        }
        if self.config.openvanilla_casting_enable {
            caps.extend(["Casting", "CL"]);
        }
        let body = if caps.is_empty() {
            version
        } else {
            format!("{version} {}", caps.join(","))
        };
        let parts = {
            let Some(entry) = self.sessions.get_mut(&id) else {
                return;
            };
            encode_wnl("HI", &body, &mut entry.wnl)
        };
        for part in parts {
            let packet = match carrier {
                WnlCarrier::Addon => build_addon_packet(recipient, &part),
                WnlCarrier::System => build_system_packet(&part),
            };
            self.reply_packet(id, packet);
        }
        self.log.out(
            Level::Detail,
            &format!("WNL greeted session for account guid {guid_low}"),
        );
    }

    /// Gated push for families (design §3.6): greeted + answered only.
    /// Every family slice sends through here so the gate cannot drift;
    /// in S1 the only caller is the `.wnl selftest` acceptance hook.
    pub(super) fn wnl_send(&mut self, id: SessionId, tag: &str, body: &str) {
        if !self.wnl_enabled() || self.bot_sessions.contains_key(&id) {
            return;
        }
        let session = self.sessions.get(&id).map(|entry| {
            (
                entry.player_guid,
                entry.wnl.is_session(),
                WnlCarrier::from_config(&self.config.openvanilla_carrier),
            )
        });
        let Some((Some(guid_low), true, carrier)) = session else {
            return;
        };
        let recipient = player_guid(guid_low);
        let parts = {
            let Some(entry) = self.sessions.get_mut(&id) else {
                return;
            };
            encode_wnl(tag, body, &mut entry.wnl)
        };
        for part in parts {
            let packet = match carrier {
                WnlCarrier::Addon => build_addon_packet(recipient, &part),
                WnlCarrier::System => build_system_packet(&part),
            };
            self.reply_packet(id, packet);
        }
    }

    /// `.wnl` SAY interception (design §3.4). Always consumes: never
    /// delivered as SAY, never reaches dot commands, bot hooks, or chat
    /// logging of argument text (arguments can carry report bodies; at
    /// most `cmd` + account + outcome is logged).
    pub(super) fn on_wnl_command(&mut self, id: SessionId, text: &str) {
        let Some((cmd, args)) = codec::parse_command(text) else {
            return;
        };
        let (account_id, security) = self
            .sessions
            .get(&id)
            .map_or((0, crate::security::PLAYER), |entry| {
                (entry.account_id, entry.auth.security)
            });
        if !self.wnl_enabled() {
            self.log.out(
                Level::Detail,
                &format!("WNL cmd={cmd} account={account_id} outcome=disabled"),
            );
            return;
        }
        if self.bot_sessions.contains_key(&id) {
            return;
        }
        let greeted = self
            .sessions
            .get(&id)
            .is_some_and(|entry| entry.wnl.greeted);
        if !greeted {
            // The server greets first by definition: even `hi` from an
            // ungreeted session drops (design §3.4.3).
            self.log.out(
                Level::Detail,
                &format!("WNL cmd={cmd} account={account_id} outcome=ungreeted"),
            );
            return;
        }
        let admitted = self
            .sessions
            .get_mut(&id)
            .is_some_and(|entry| entry.wnl.try_consume());
        if !admitted {
            self.log.out(
                Level::Detail,
                &format!("WNL cmd={cmd} account={account_id} outcome=rate-limited"),
            );
            return;
        }
        match codec::classify(cmd.as_str(), args.as_str()) {
            codec::WnlCmd::Empty | codec::WnlCmd::Unknown(..) => {
                self.log.out(
                    Level::Detail,
                    &format!("WNL cmd={cmd} account={account_id} outcome=silent-drop"),
                );
            }
            codec::WnlCmd::Hi => {
                if let Some(entry) = self.sessions.get_mut(&id) {
                    let mut version = args.clone();
                    version.truncate(32);
                    entry.wnl.client_version = version;
                    entry.wnl.answered_hi = true;
                }
                self.log.out(
                    Level::Detail,
                    &format!("WNL cmd=hi account={account_id} outcome=session"),
                );
            }
            codec::WnlCmd::Tm(_) | codec::WnlCmd::Wf(_) => {
                // Silence means off; the suites stay dark (design §3.5).
                self.promote_implied(id);
                self.log.out(
                    Level::Detail,
                    &format!("WNL cmd={cmd} account={account_id} outcome=silent-off"),
                );
            }
            codec::WnlCmd::Gm(rest) => {
                self.on_wnl_gm(id, account_id, security, rest);
            }
            codec::WnlCmd::Family(verb, args) => {
                // Known verb: proves the suite (§6). `qz`/`qm`/`np`,
                // `lg`, `ac`, `specs`/`respec`/`spec`/`specname` are
                // answered by their handlers; `qundo` stays silent (no
                // snapshots). Every suite has landed, so the catchall
                // below only fires for unknown verbs, which silent-drop
                // (the addon shows no answer for an unknown verb).
                self.promote_implied(id);
                let actor_low = self.sessions.get(&id).and_then(|entry| entry.player_guid);
                match (verb, actor_low) {
                    ("qz", Some(actor_low)) => self.on_wnl_qz(id, actor_low),
                    ("qm", Some(actor_low)) => self.on_wnl_qm(id, actor_low),
                    ("np", Some(actor_low)) => self.on_wnl_np(id, actor_low),
                    ("qundo", _) => self.on_wnl_qundo(account_id, args),
                    ("lg", Some(_)) => self.on_wnl_lg(id, account_id, args),
                    ("ac", Some(actor_low)) => self.on_wnl_ac(id, actor_low, account_id, args),
                    ("specs", Some(actor_low)) => self.on_wnl_specs(id, actor_low, account_id),
                    ("respec", Some(actor_low)) => self.on_wnl_respec(id, actor_low, account_id),
                    ("spec", Some(actor_low)) => self.on_wnl_spec(id, actor_low, account_id, args),
                    ("specname", Some(actor_low)) => {
                        self.on_wnl_specname(id, actor_low, account_id, args);
                    }
                    _ => {
                        self.log.out(
                            Level::Detail,
                            &format!("WNL cmd={verb} account={account_id} outcome=silent-drop"),
                        );
                    }
                }
            }
        }
    }

    /// Records an implied `hi` from a known family verb (design §6: a
    /// request proves the suite as surely as `hi` does).
    fn promote_implied(&mut self, id: SessionId) {
        if let Some(entry) = self.sessions.get_mut(&id) {
            if entry.wnl.client_version.is_empty() {
                entry.wnl.client_version = "implied".to_string();
            }
            entry.wnl.answered_hi = true;
        }
    }

    /// `gm` second hello + roster/bugs verbs (design §3.5). S1 stays
    /// silent on every path — even for moderators, opening an empty
    /// console is worse than silence — but the security gate and the
    /// per-session flag land here so S2's payloads inherit them.
    fn on_wnl_gm(&mut self, id: SessionId, account_id: u32, security: u8, rest: &str) {
        let verb = rest.split(' ').next().unwrap_or("");
        match verb {
            "hi" => {
                if gm_hello_granted(security) {
                    if let Some(entry) = self.sessions.get_mut(&id) {
                        entry.wnl.gm_ok = true;
                    }
                    self.log.out(
                        Level::Detail,
                        &format!("WNL cmd=gm account={account_id} outcome=gm-ok-silent"),
                    );
                } else {
                    self.log.out(
                        Level::Detail,
                        &format!("WNL cmd=gm account={account_id} outcome=gm-denied"),
                    );
                }
            }
            "roster" | "bugs" => {
                // No roster/bugs payload runtime exists: granted
                // requests stay silent (supported behavior), denied
                // ones log denied. The gate is re-checked here, on
                // every command, not once at hello.
                let granted = self
                    .sessions
                    .get(&id)
                    .is_some_and(|entry| entry.wnl.gm_ok && gm_hello_granted(entry.auth.security));
                self.log.out(
                    Level::Detail,
                    &format!(
                        "WNL cmd=gm account={account_id} outcome={}",
                        if granted {
                            "silent-deferred"
                        } else {
                            "gm-denied"
                        }
                    ),
                );
            }
            _ => {
                self.log.out(
                    Level::Detail,
                    &format!("WNL cmd=gm account={account_id} outcome=silent-drop"),
                );
            }
        }
        self.promote_implied(id);
    }
}
