//! Guild packet handlers (`GuildHandler.cpp`; S-57B).
//! Behavior-neutral S-57B move from `world_actor.rs`: `impl World`
//! blocks, same owner; dispatch order unchanged. Helpers +
//! dispatcher stay for a later seam (trial/money helpers
//! are shared CORE, not guild-owned).

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// `HandleGuildQueryOpcode`.
    pub(super) fn on_guild_query(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(guild_id) = reader.read_u32_le() else {
            self.bad_packet(id, opcode_id::CMSG_GUILD_QUERY);
            return;
        };
        if self.guilds.contains_key(&guild_id) {
            self.guild_query_to(guild_id, id);
        } else {
            self.send_guild_result(
                id,
                type_command::CREATE,
                "",
                command_error::PLAYER_NOT_IN_GUILD,
            );
        }
    }

    /// `HandleGuildCreateOpcode`.
    pub(super) fn on_guild_create(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let name = reader.read_cstring();
        if self.player_guild.contains_key(&actor_low) {
            return;
        }
        if self.has_trial_restrictions(id) {
            self.send_trial_notification(id);
            return;
        }
        if name.chars().count() > crate::guild::NAME_MAX_LENGTH {
            return;
        }
        if self.guilds.values().any(|guild| guild.name() == name) {
            return; // Guild::Create fails silently on duplicates
        }
        let Some(leader) = self.guild_stats_of(actor_low) else {
            return;
        };
        let locale = self.sessions.get(&id).map_or(0, |entry| entry.auth.locale);
        let rank_names = default_guild_rank_names(&self.strings, locale);
        let guild_id = self.next_guild_id;
        self.next_guild_id = self.next_guild_id.saturating_add(1);
        let (guild, fx) = Guild::create_fresh(guild_id, name, leader, unix_now(), &rank_names);
        self.guilds.insert(guild_id, guild);
        self.player_guild.insert(actor_low, guild_id);
        self.apply_guild_fx(fx);
        // `AddMember`(leader) inside `Guild::Create`
        // purges with no exception.
        self.remove_petitions_and_signs(actor_low, 0);
    }

    /// `HandleGuildInviteOpcode`.
    pub(super) fn on_guild_invite(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let invited_name = reader.read_cstring();
        let normalized = normalize_player_name(&invited_name);
        let target = normalized
            .as_deref()
            .and_then(|name| self.find_online_player_by_name(name));
        let Some((target_low, target_session, target_race)) = target else {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &invited_name,
                command_error::PLAYER_NOT_FOUND_S,
            );
            return;
        };
        let name = normalized.unwrap_or(invited_name);
        let Some((guild_id, actor_rank)) = self.actor_guild_or_result(id, actor_low) else {
            return;
        };
        if self.has_trial_restrictions(target_session) {
            self.send_trial_notification(id);
            return;
        }
        if self.player_ignores(target_low, actor_low) {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &name,
                command_error::IGNORING_YOU_S,
            );
            return;
        }
        let Some((actor_name, actor_race)) = self.player_name_race_of(actor_low) else {
            return;
        };
        if !self.config.allow_two_side_interaction_guild
            && self.team_id_for_race(actor_race) != self.team_id_for_race(target_race)
        {
            self.send_guild_result(id, type_command::INVITE, &name, command_error::NOT_ALLIED);
            return;
        }
        if self.player_guild.contains_key(&target_low) {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &name,
                command_error::ALREADY_IN_GUILD_S,
            );
            return;
        }
        if self.player_guild_invite.contains_key(&target_low) {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &name,
                command_error::ALREADY_INVITED_TO_GUILD_S,
            );
            return;
        }
        let (guild_name, allowed) = {
            let Some(guild) = self.guilds.get(&guild_id) else {
                return;
            };
            (
                guild.name().to_owned(),
                guild.has_rank_right(actor_rank, rights::INVITE),
            )
        };
        if !allowed {
            self.send_guild_result(id, type_command::INVITE, "", command_error::PERMISSIONS);
            return;
        }
        self.player_guild_invite.insert(target_low, guild_id);
        self.log_guild_event(guild_id, event_log::INVITE_PLAYER, actor_low, target_low, 0);
        self.reply_packet(
            target_session,
            guild_invite_notice(&actor_name, &guild_name),
        );
    }

    /// `HandleGuildAcceptOpcode`.
    pub(super) fn on_guild_accept(&mut self, actor_low: u32) {
        let Some(guild_id) = self.player_guild_invite.get(&actor_low).copied() else {
            return;
        };
        if self.player_guild.contains_key(&actor_low) || !self.guilds.contains_key(&guild_id) {
            return;
        }
        if !self.config.allow_two_side_interaction_guild {
            let leader_race = self.guilds.get(&guild_id).and_then(|guild| {
                let leader = guild.leader_low();
                guild
                    .members()
                    .get(&leader)
                    .map(|member| member.name.clone())
            });
            let leader_team = leader_race.and_then(|leader_name| {
                match self.deps.social.player_data_by_name(&leader_name) {
                    Ok(row) => row.map(|row| self.team_id_for_race(row.race)),
                    Err(e) => {
                        self.log.out(
                            Level::Error,
                            &format!("guild accept leader lookup failed: {e}"),
                        );
                        None
                    }
                }
            });
            let actor_team = self
                .player_name_race_of(actor_low)
                .map(|(_, race)| self.team_id_for_race(race));
            if let (Some(leader_team), Some(actor_team)) = (leader_team, actor_team)
                && leader_team != actor_team
            {
                return;
            }
        }
        let stats = match self.deps.guild.guild_candidate(actor_low) {
            Ok(Some(candidate)) => Some(NewMemberStats {
                guid_low: actor_low,
                account_id: candidate.account_id,
                name: candidate.name,
                level: candidate.level,
                class: candidate.class,
                zone_id: candidate.zone_id,
            }),
            Ok(None) => self.guild_stats_of(actor_low),
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("guild candidate read failed: {e}"));
                self.guild_stats_of(actor_low)
            }
        };
        let Some(stats) = stats else {
            return;
        };
        let actor_name = stats.name.clone();
        let added = self.guilds.get_mut(&guild_id).and_then(|guild| {
            let rank = guild.lowest_rank();
            guild.add_member(stats, rank, unix_now())
        });
        let Some(fx) = added else {
            return;
        };
        self.player_guild_invite.remove(&actor_low);
        self.player_guild.insert(actor_low, guild_id);
        self.apply_guild_fx(fx);
        // `AddMember` purges the joiner's petitions/signs.
        self.remove_petitions_and_signs(actor_low, 0);
        self.log_guild_event(guild_id, event_log::JOIN_GUILD, actor_low, 0, 0);
        if let Some(guild) = self.guilds.get(&guild_id) {
            let fx = guild.broadcast_event(guild_event::JOINED, Some(actor_low), &[&actor_name]);
            self.apply_guild_fx(fx);
        }
    }

    /// `HandleGuildDeclineOpcode`.
    pub(super) fn on_guild_decline(&mut self, actor_low: u32) {
        if self.player_guild.contains_key(&actor_low) {
            return;
        }
        let Some(guild_id) = self.player_guild_invite.get(&actor_low).copied() else {
            return;
        };
        let inviter = self
            .guilds
            .get(&guild_id)
            .and_then(|guild| guild.inviter_of(actor_low));
        self.player_guild_invite.remove(&actor_low);
        if let Some(inviter_session) =
            inviter.and_then(|low| self.player_session.get(&low).copied())
            && let Some((actor_name, _)) = self.player_name_race_of(actor_low)
        {
            self.reply_packet(inviter_session, guild_decline_notice(&actor_name));
        }
    }

    /// `HandleGuildInfoOpcode`.
    pub(super) fn on_guild_info(&mut self, id: SessionId, actor_low: u32) {
        let Some((guild_id, _rank)) = self.actor_guild_or_result(id, actor_low) else {
            return;
        };
        if let Some(guild) = self.guilds.get(&guild_id) {
            let packet = guild_info_packet(guild);
            self.reply_packet(id, packet);
        }
    }

    /// `HandleGuildRosterOpcode`.
    pub(super) fn on_guild_roster(&mut self, id: SessionId, actor_low: u32) {
        if let Some(guild_id) = self.player_guild.get(&actor_low).copied()
            && let Some(rank) = self
                .guilds
                .get(&guild_id)
                .and_then(|guild| guild.rank_of(actor_low))
        {
            self.guild_roster_to(guild_id, id, rank);
        }
    }

    /// `HandleGuildPromoteOpcode` / `HandleGuildDemoteOpcode`.
    pub(super) fn on_guild_promote(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
        promote: bool,
    ) {
        let mut reader = packet.reader();
        let raw_name = reader.read_cstring();
        let Some(name) = normalize_player_name(&raw_name) else {
            return;
        };
        let Some((guild_id, actor_rank)) = self.actor_guild_or_result(id, actor_low) else {
            return;
        };
        let right = if promote {
            rights::PROMOTE
        } else {
            rights::DEMOTE
        };
        // Permission check happens before the slot lookup
        // in C++; one snapshot keeps that result order.
        let snapshot = self.guilds.get(&guild_id).map(|guild| {
            (
                guild.has_rank_right(actor_rank, right),
                guild
                    .member_low_by_name(&name)
                    .map(|low| (low, guild.rank_of(low).unwrap_or(0))),
                guild.lowest_rank(),
            )
        });
        let Some((allowed, slot, lowest)) = snapshot else {
            return;
        };
        if !allowed {
            self.send_guild_result(id, type_command::INVITE, "", command_error::PERMISSIONS);
            return;
        }
        let Some((target_low, target_rank)) = slot else {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &name,
                command_error::PLAYER_NOT_IN_GUILD_S,
            );
            return;
        };
        if target_low == actor_low {
            self.send_guild_result(id, type_command::INVITE, "", command_error::NAME_INVALID);
            return;
        }
        let new_rank = if promote {
            if actor_rank + 1 >= target_rank {
                self.send_guild_result(
                    id,
                    type_command::INVITE,
                    &name,
                    command_error::RANK_TOO_HIGH_S,
                );
                return;
            }
            target_rank - 1
        } else {
            if actor_rank >= target_rank {
                self.send_guild_result(
                    id,
                    type_command::INVITE,
                    &name,
                    command_error::RANK_TOO_HIGH_S,
                );
                return;
            }
            if target_rank >= lowest {
                self.send_guild_result(
                    id,
                    type_command::INVITE,
                    &name,
                    command_error::RANK_TOO_LOW_S,
                );
                return;
            }
            target_rank + 1
        };
        self.guild_apply_rank_change(guild_id, actor_low, target_low, &name, new_rank, promote);
    }

    /// Promote/demote tail: rank write, event-log row,
    /// and the promotion/demotion broadcast.
    #[allow(clippy::too_many_arguments)]
    fn guild_apply_rank_change(
        &mut self,
        guild_id: u32,
        actor_low: u32,
        target_low: u32,
        target_name: &str,
        new_rank: u32,
        promote: bool,
    ) {
        let Some((actor_name, _)) = self.player_name_race_of(actor_low) else {
            return;
        };
        let (fx, new_rank_name) = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            let fx = guild.change_rank(target_low, new_rank);
            (fx, guild.rank_name(new_rank))
        };
        self.apply_guild_fx(fx);
        #[allow(clippy::cast_possible_truncation)]
        self.log_guild_event(
            guild_id,
            if promote {
                event_log::PROMOTE_PLAYER
            } else {
                event_log::DEMOTE_PLAYER
            },
            actor_low,
            target_low,
            new_rank as u8,
        );
        if let Some(guild) = self.guilds.get(&guild_id) {
            let fx = guild.broadcast_event(
                if promote {
                    guild_event::PROMOTION
                } else {
                    guild_event::DEMOTION
                },
                None,
                &[&actor_name, target_name, &new_rank_name],
            );
            self.apply_guild_fx(fx);
        }
    }

    /// `HandleGuildLeaveOpcode`.
    pub(super) fn on_guild_leave(&mut self, id: SessionId, actor_low: u32) {
        let Some((guild_id, _rank)) = self.actor_guild_or_result(id, actor_low) else {
            return;
        };
        let (is_leader, member_count, guild_name) = {
            let Some(guild) = self.guilds.get(&guild_id) else {
                return;
            };
            (
                guild.leader_low() == actor_low,
                guild.member_count(),
                guild.name().to_owned(),
            )
        };
        if is_leader && member_count > 1 {
            self.send_guild_result(id, type_command::QUIT, "", command_error::LEADER_LEAVE);
            return;
        }
        if is_leader {
            self.guild_disband_now(guild_id);
            return;
        }
        self.send_guild_result(
            id,
            type_command::QUIT,
            &guild_name,
            command_error::PLAYER_NO_MORE_IN_GUILD,
        );
        let Some((actor_name, _)) = self.player_name_race_of(actor_low) else {
            return;
        };
        let (fx, need_disband) = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            guild.del_member(actor_low, false)
        };
        self.player_guild.remove(&actor_low);
        self.apply_guild_fx(fx);
        if need_disband {
            self.guild_disband_now(guild_id);
            return;
        }
        self.log_guild_event(guild_id, event_log::LEAVE_GUILD, actor_low, 0, 0);
        if let Some(guild) = self.guilds.get(&guild_id) {
            let fx = guild.broadcast_event(guild_event::LEFT, Some(actor_low), &[&actor_name]);
            self.apply_guild_fx(fx);
        }
    }

    /// `Guild::Disband` + `GuildMgr` removal.
    pub(super) fn guild_disband_now(&mut self, guild_id: u32) {
        let fx = self
            .guilds
            .get_mut(&guild_id)
            .map(Guild::disband)
            .unwrap_or_default();
        self.destroy_guild_entry(guild_id);
        self.apply_guild_fx(fx);
    }

    /// `HandleGuildRemoveOpcode`.
    pub(super) fn on_guild_remove(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let raw_name = reader.read_cstring();
        let Some(name) = normalize_player_name(&raw_name) else {
            return;
        };
        let Some((guild_id, actor_rank)) = self.actor_guild_or_result(id, actor_low) else {
            return;
        };
        let snapshot = self.guilds.get(&guild_id).map(|guild| {
            (
                guild.has_rank_right(actor_rank, rights::REMOVE),
                guild
                    .member_low_by_name(&name)
                    .map(|low| (low, guild.rank_of(low).unwrap_or(0))),
            )
        });
        let Some((allowed, slot)) = snapshot else {
            return;
        };
        if !allowed {
            self.send_guild_result(id, type_command::INVITE, "", command_error::PERMISSIONS);
            return;
        }
        let Some((target_low, target_rank)) = slot else {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &name,
                command_error::PLAYER_NOT_IN_GUILD_S,
            );
            return;
        };
        if target_rank == crate::guild::RANK_GUILDMASTER {
            self.send_guild_result(id, type_command::QUIT, "", command_error::LEADER_LEAVE);
            return;
        }
        if actor_rank >= target_rank {
            self.send_guild_result(
                id,
                type_command::QUIT,
                &name,
                command_error::RANK_TOO_HIGH_S,
            );
            return;
        }
        let Some((actor_name, _)) = self.player_name_race_of(actor_low) else {
            return;
        };
        let (fx, need_disband) = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            guild.del_member(target_low, false)
        };
        self.player_guild.remove(&target_low);
        self.apply_guild_fx(fx);
        if need_disband {
            self.guild_disband_now(guild_id);
            return;
        }
        self.log_guild_event(
            guild_id,
            event_log::UNINVITE_PLAYER,
            actor_low,
            target_low,
            0,
        );
        if let Some(guild) = self.guilds.get(&guild_id) {
            let fx = guild.broadcast_event(guild_event::REMOVED, None, &[&name, &actor_name]);
            self.apply_guild_fx(fx);
        }
    }

    /// `HandleGuildDisbandOpcode`.
    pub(super) fn on_guild_disband(&mut self, id: SessionId, actor_low: u32) {
        let Some((guild_id, _rank)) = self.actor_guild_or_result(id, actor_low) else {
            return;
        };
        let is_leader = self
            .guilds
            .get(&guild_id)
            .is_some_and(|guild| guild.leader_low() == actor_low);
        if !is_leader {
            self.send_guild_result(id, type_command::INVITE, "", command_error::PERMISSIONS);
            return;
        }
        self.guild_disband_now(guild_id);
    }

    /// `HandleGuildLeaderOpcode`.
    pub(super) fn on_guild_leader(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let raw_name = reader.read_cstring();
        let Some(name) = normalize_player_name(&raw_name) else {
            return;
        };
        let Some((guild_id, _rank)) = self.actor_guild_or_result(id, actor_low) else {
            return;
        };
        let snapshot = self.guilds.get(&guild_id).map(|guild| {
            (
                guild.leader_low() == actor_low,
                guild.member_low_by_name(&name),
            )
        });
        let Some((is_leader, target_low)) = snapshot else {
            return;
        };
        if !is_leader {
            self.send_guild_result(id, type_command::INVITE, "", command_error::PERMISSIONS);
            return;
        }
        let Some(target_low) = target_low else {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &name,
                command_error::PLAYER_NOT_IN_GUILD_S,
            );
            return;
        };
        let Some((actor_name, _)) = self.player_name_race_of(actor_low) else {
            return;
        };
        let fx = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            let mut fx = guild.set_leader(target_low);
            fx.sends.clear();
            let demote = guild.change_rank(actor_low, crate::guild::RANK_OFFICER);
            fx.writes.extend(demote.writes);
            fx.fields.extend(demote.fields);
            fx
        };
        self.apply_guild_fx(fx);
        if let Some(guild) = self.guilds.get(&guild_id) {
            let fx =
                guild.broadcast_event(guild_event::LEADER_CHANGED, None, &[&actor_name, &name]);
            self.apply_guild_fx(fx);
        }
    }

    /// `HandleGuildMOTDOpcode`.
    pub(super) fn on_guild_motd(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let motd = if packet.body().is_empty() {
            String::new()
        } else {
            reader.read_cstring()
        };
        if motd.chars().count() > crate::guild::MOTD_MAX_LENGTH {
            return;
        }
        let Some((guild_id, actor_rank)) = self.actor_guild_or_result(id, actor_low) else {
            return;
        };
        let allowed = self
            .guilds
            .get(&guild_id)
            .is_some_and(|guild| guild.has_rank_right(actor_rank, rights::SETMOTD));
        if !allowed {
            self.send_guild_result(id, type_command::INVITE, "", command_error::PERMISSIONS);
            return;
        }
        let fx = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            guild.set_motd(motd.clone())
        };
        self.apply_guild_fx(fx);
        if let Some(guild) = self.guilds.get(&guild_id) {
            let fx = guild.broadcast_event(guild_event::MOTD, None, &[&motd]);
            self.apply_guild_fx(fx);
        }
    }

    /// `HandleGuildSetPublicNoteOpcode` /
    /// `HandleGuildSetOfficerNoteOpcode`.
    pub(super) fn on_guild_note(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
        public: bool,
    ) {
        let mut reader = packet.reader();
        let raw_name = reader.read_cstring();
        let Some(name) = normalize_player_name(&raw_name) else {
            return;
        };
        let Some((guild_id, actor_rank)) = self.actor_guild_or_result(id, actor_low) else {
            return;
        };
        let right = if public {
            rights::EPNOTE
        } else {
            rights::EOFFNOTE
        };
        let snapshot = self.guilds.get(&guild_id).map(|guild| {
            (
                guild.has_rank_right(actor_rank, right),
                guild.member_low_by_name(&name),
            )
        });
        let Some((allowed, target_low)) = snapshot else {
            return;
        };
        if !allowed {
            self.send_guild_result(id, type_command::INVITE, "", command_error::PERMISSIONS);
            return;
        }
        let Some(target_low) = target_low else {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &name,
                command_error::PLAYER_NOT_IN_GUILD_S,
            );
            return;
        };
        let note = reader.read_cstring();
        if note.chars().count() > crate::guild::NOTE_MAX_LENGTH {
            return;
        }
        let fx = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            if public {
                guild.set_pnote(target_low, note)
            } else {
                guild.set_offnote(target_low, note)
            }
        };
        self.apply_guild_fx(fx);
        self.guild_roster_to(guild_id, id, actor_rank);
    }

    /// The leader gate shared by the rank handlers
    /// (`GUILD_CREATE_S` then `GUILD_INVITE_S` results).
    fn guild_leader_or_result(&mut self, id: SessionId, actor_low: u32) -> Option<u32> {
        let (guild_id, _rank) = self.actor_guild_or_result(id, actor_low)?;
        let is_leader = self
            .guilds
            .get(&guild_id)
            .is_some_and(|guild| guild.leader_low() == actor_low);
        if !is_leader {
            self.send_guild_result(id, type_command::INVITE, "", command_error::PERMISSIONS);
            return None;
        }
        Some(guild_id)
    }

    /// `HandleGuildRankOpcode` (set rank name + rights).
    pub(super) fn on_guild_rank(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let Some(guild_id) = self.guild_leader_or_result(id, actor_low) else {
            return;
        };
        let mut reader = packet.reader();
        let parsed = (|| -> Result<(u32, u32), mangos_protocol::buffer::ReadError> {
            Ok((reader.read_u32_le()?, reader.read_u32_le()?))
        })();
        let Ok((rank_id, mut row_rights)) = parsed else {
            self.bad_packet(id, opcode_id::CMSG_GUILD_RANK);
            return;
        };
        let rank_name = reader.read_cstring();
        if rank_name.chars().count() > crate::guild::RANK_NAME_MAX_LENGTH {
            return;
        }
        if rank_id == crate::guild::RANK_GUILDMASTER {
            row_rights = rights::ALL;
        }
        let fx = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            let mut fx = guild.set_rank_name(rank_id, rank_name);
            let rights_fx = guild.set_rank_rights(rank_id, row_rights);
            fx.writes.extend(rights_fx.writes);
            fx
        };
        self.apply_guild_fx(fx);
        self.guild_query_to(guild_id, id);
        self.guild_roster_broadcast(guild_id);
    }

    /// `HandleGuildAddRankOpcode`.
    pub(super) fn on_guild_add_rank(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let mut reader = packet.reader();
        let rank_name = reader.read_cstring();
        if rank_name.chars().count() > crate::guild::RANK_NAME_MAX_LENGTH {
            return;
        }
        let Some(guild_id) = self.guild_leader_or_result(id, actor_low) else {
            return;
        };
        if self
            .guilds
            .get(&guild_id)
            .is_some_and(|guild| guild.ranks_len() >= crate::guild::RANKS_MAX_COUNT)
        {
            return;
        }
        let fx = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            guild.create_rank(rank_name, rights::GCHATLISTEN | rights::GCHATSPEAK)
        };
        self.apply_guild_fx(fx);
        self.guild_query_to(guild_id, id);
        self.guild_roster_broadcast(guild_id);
    }

    /// `HandleGuildDelRankOpcode`.
    pub(super) fn on_guild_del_rank(&mut self, id: SessionId, actor_low: u32) {
        let Some(guild_id) = self.guild_leader_or_result(id, actor_low) else {
            return;
        };
        let fx = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            guild.del_rank()
        };
        self.apply_guild_fx(fx);
        self.guild_query_to(guild_id, id);
        self.guild_roster_broadcast(guild_id);
    }

    /// `HandleGuildChangeInfoTextOpcode` (note the
    /// `GUILD_CREATE_S` permissions quirk).
    pub(super) fn on_guild_info_text(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let mut reader = packet.reader();
        let info = reader.read_cstring();
        if info.chars().count() > crate::guild::INFO_MAX_LENGTH {
            return;
        }
        let Some((guild_id, actor_rank)) = self.actor_guild_or_result(id, actor_low) else {
            return;
        };
        let allowed = self
            .guilds
            .get(&guild_id)
            .is_some_and(|guild| guild.has_rank_right(actor_rank, rights::MODIFY_GUILD_INFO));
        if !allowed {
            self.send_guild_result(id, type_command::CREATE, "", command_error::PERMISSIONS);
            return;
        }
        let fx = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            guild.set_ginfo(info)
        };
        self.apply_guild_fx(fx);
    }

    /// `HandleSaveGuildEmblemOpcode`. The tabard-designer
    /// NPC proximity check is skipped (see the guild
    /// module deviations); guild/leader/money gates and
    /// the 10-gold charge (`PLAYER_FIELD_COINAGE`) are
    /// kept.
    pub(super) fn on_guild_emblem(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        const EMBLEM_COST: u32 = 10 * 10_000; // 10 * GOLD
        use mangos_protocol::update_field_table::offsets;
        let mut reader = packet.reader();
        let parsed = (|| -> Result<[i32; 5], mangos_protocol::buffer::ReadError> {
            let _vendor = reader.read_u64_le()?;
            let mut emblem = [0i32; 5];
            for slot in &mut emblem {
                #[allow(clippy::cast_possible_wrap)]
                {
                    *slot = reader.read_u32_le()? as i32;
                }
            }
            Ok(emblem)
        })();
        let Ok(emblem) = parsed else {
            self.bad_packet(id, opcode_id::MSG_SAVE_GUILD_EMBLEM);
            return;
        };
        let reply = |world: &mut Self, result: u32| {
            let mut writer = PacketWriter::new();
            writer.write_u32_le(result);
            let mut packet = WorldPacket::new(opcode_id::MSG_SAVE_GUILD_EMBLEM);
            packet.take_writer(writer);
            world.reply_packet(id, packet);
        };
        let Some(guild_id) = self.player_guild.get(&actor_low).copied() else {
            reply(self, emblem_result::NOGUILD);
            return;
        };
        let is_leader = self
            .guilds
            .get(&guild_id)
            .is_some_and(|guild| guild.leader_low() == actor_low);
        if !is_leader {
            reply(self, emblem_result::NOTGUILDMASTER);
            return;
        }
        let Some(map_id) = self.player_map.get(&actor_low).copied() else {
            reply(self, emblem_result::FAIL_NO_MESSAGE);
            return;
        };
        let paid = self
            .maps
            .get_mut(&map_id)
            .and_then(|map| map.player_mut(player_guid(actor_low)))
            .is_some_and(|player| {
                let values = player.unit.values();
                let money = values.get_u32(offsets::PLAYER_FIELD_COINAGE);
                if money < EMBLEM_COST {
                    false
                } else {
                    values.set_u32(offsets::PLAYER_FIELD_COINAGE, money - EMBLEM_COST);
                    true
                }
            });
        if !paid {
            reply(self, emblem_result::NOTENOUGHMONEY);
            return;
        }
        let fx = {
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            guild.set_emblem(emblem)
        };
        self.apply_guild_fx(fx);
        reply(self, emblem_result::SUCCESS);
        self.guild_query_to(guild_id, id);
    }

    /// Guild/officer chat delivery (`BroadcastToGuild` /
    /// `BroadcastToOfficers`): speak right on the sender,
    /// listen right plus ignore filter on recipients,
    /// language forced universal (addon stays addon).
    pub(super) fn on_guild_chat(
        &mut self,
        sender_guid: ObjectGuid,
        chat_tag: u8,
        request: &crate::chat::ChatRequest,
    ) {
        let sender_low = sender_guid.counter();
        let Some(guild_id) = self.player_guild.get(&sender_low).copied() else {
            return;
        };
        let Some(guild) = self.guilds.get(&guild_id) else {
            return;
        };
        let Some(sender_rank) = guild.rank_of(sender_low) else {
            return;
        };
        let (speak_right, listen_right) = if request.msg_type == chat_msg::OFFICER {
            (rights::OFFCHATSPEAK, rights::OFFCHATLISTEN)
        } else {
            (rights::GCHATSPEAK, rights::GCHATLISTEN)
        };
        if !guild.has_rank_right(sender_rank, speak_right) {
            return;
        }
        let lang = if request.lang == language::ADDON {
            language::ADDON
        } else {
            language::UNIVERSAL
        };
        let packet =
            build_chat_packet(request.msg_type, &request.text, lang, chat_tag, sender_guid);
        let recipients: Vec<u32> = guild
            .members()
            .values()
            .filter(|member| guild.has_rank_right(member.rank_id, listen_right))
            .map(|member| member.guid_low)
            .collect();
        for low in recipients {
            if low != sender_low && self.player_ignores(low, sender_low) {
                continue;
            }
            if let Some(session_id) = self.player_session.get(&low).copied() {
                self.reply_packet(session_id, packet.clone());
            }
        }
    }
}
