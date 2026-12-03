//! Group packet handlers (`GroupHandler.cpp`; S-57B).
//! Behavior-neutral S-57B move from `world_actor.rs`: `impl World`
//! blocks, same owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Group opcodes (`GroupHandler.cpp`). The session
    /// must have a player in world; the opcode table's
    /// logged-in status gate has already run. Deviations:
    /// `IsGameMaster()` reads as account security above
    /// player (no GM-mode flag yet), and the guild-bot
    /// presence-conversion invite hook lands in Slice E.
    pub(super) fn on_group_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some(actor_low) = self.actor_low(id) else {
            return;
        };
        match packet.opcode() {
            opcode_id::CMSG_GROUP_INVITE => self.on_group_invite(id, actor_low, packet),
            opcode_id::CMSG_GROUP_ACCEPT => self.on_group_accept(id, actor_low),
            opcode_id::CMSG_GROUP_DECLINE => self.on_group_decline(actor_low),
            opcode_id::CMSG_GROUP_UNINVITE_GUID => {
                self.on_group_uninvite_guid(id, actor_low, packet);
            }
            opcode_id::CMSG_GROUP_UNINVITE => self.on_group_uninvite(id, actor_low, packet),
            opcode_id::CMSG_GROUP_SET_LEADER => self.on_group_set_leader(id, actor_low, packet),
            opcode_id::CMSG_GROUP_DISBAND => self.on_group_disband(id, actor_low),
            opcode_id::CMSG_LOOT_METHOD => self.on_loot_method(id, actor_low, packet),
            opcode_id::CMSG_LOOT_ROLL => self.on_loot_roll(id, actor_low, packet),
            opcode_id::CMSG_GROUP_RAID_CONVERT => self.on_group_raid_convert(id, actor_low),
            opcode_id::CMSG_GROUP_CHANGE_SUB_GROUP => {
                self.on_group_change_sub_group(actor_low, packet);
            }
            opcode_id::CMSG_GROUP_SWAP_SUB_GROUP => {
                self.on_group_swap_sub_group(actor_low, packet);
            }
            opcode_id::CMSG_GROUP_ASSISTANT_LEADER => {
                self.on_group_assistant(id, actor_low, packet);
            }
            opcode_id::MSG_RAID_TARGET_UPDATE => self.on_raid_target_update(id, actor_low, packet),
            opcode_id::MSG_RAID_READY_CHECK => self.on_raid_ready_check(actor_low, packet),
            opcode_id::MSG_MINIMAP_PING => self.on_minimap_ping(id, actor_low, packet),
            opcode_id::MSG_RANDOM_ROLL => self.on_random_roll(id, actor_low, packet),
            opcode_id::CMSG_REQUEST_PARTY_MEMBER_STATS => {
                self.on_request_party_member_stats(id, actor_low, packet);
            }
            _ => {}
        }
    }

    /// `HandleGroupInviteOpcode`.
    fn on_group_invite(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let membername = reader.read_cstring();
        let Some(name) = normalize_player_name(&membername) else {
            self.send_party_result(
                id,
                party_op::INVITE,
                &membername,
                party_result::BAD_PLAYER_NAME_S,
            );
            return;
        };
        let Some((target_low, target_session, target_race)) =
            self.find_online_player_by_name(&name)
        else {
            self.send_party_result(id, party_op::INVITE, &name, party_result::BAD_PLAYER_NAME_S);
            return;
        };
        let actor_security = self
            .sessions
            .get(&id)
            .map_or(security::PLAYER, |entry| entry.auth.security);
        let Some((actor_name, actor_race)) = self.player_name_race_of(actor_low) else {
            return;
        };
        if actor_security == security::PLAYER
            && !self.config.allow_two_side_interaction_group
            && self.team_id_for_race(actor_race) != self.team_id_for_race(target_race)
        {
            self.send_party_result(
                id,
                party_op::INVITE,
                &name,
                party_result::PLAYER_WRONG_FACTION,
            );
            return;
        }
        if self.player_ignores(target_low, actor_low) {
            self.send_party_result(id, party_op::INVITE, &name, party_result::IGNORING_YOU_S);
            return;
        }
        if self.player_group.contains_key(&target_low)
            || self.player_group_invite.contains_key(&target_low)
        {
            self.send_party_result(
                id,
                party_op::INVITE,
                &name,
                party_result::ALREADY_IN_GROUP_S,
            );
            return;
        }
        let key = if let Some(key) = self.player_group.get(&actor_low).copied() {
            let Some(group) = self.groups.get(&key) else {
                return;
            };
            if !group.is_leader(actor_low) && !group.is_assistant(actor_low) {
                self.send_party_result(id, party_op::INVITE, "", party_result::NOT_LEADER);
                return;
            }
            if group.is_full() {
                self.send_party_result(id, party_op::INVITE, "", party_result::GROUP_FULL);
                return;
            }
            key
        } else {
            let key = self.alloc_group_key();
            let shell = Group::new_invite_shell(actor_low, actor_name.clone());
            self.groups.insert(key, shell);
            self.player_group_invite.insert(actor_low, key);
            self.refresh_leader_flag(actor_low);
            key
        };
        let invited = self
            .groups
            .get_mut(&key)
            .is_some_and(|group| group.add_invite(target_low));
        if !invited {
            if !self.groups.get(&key).is_some_and(Group::is_created) {
                self.destroy_group(key);
                self.refresh_leader_flag(actor_low);
            }
            return;
        }
        self.player_group_invite.insert(target_low, key);
        self.reply_packet(target_session, group_invite_packet(&actor_name));
        self.send_party_result(id, party_op::INVITE, &name, party_result::OK);
        // Bots accept group invites (party glue).
        self.bot_accept_invite(target_low, actor_low);
    }

    /// Bot invite acceptance; guild bots convert
    /// presence -> party with their roster role
    /// (`ConvertPresenceToParty`, unified engine:
    /// no despawn/respawn cycle).
    fn bot_accept_invite(&mut self, target_low: u32, actor_low: u32) {
        if !self.bots.contains_key(&target_low) {
            return;
        }
        if let Some(info) = self.guild_bots.bot_info(target_low) {
            let role = mangos_bots::guild_bots::behavior_role(info);
            let name = info.name.clone();
            if let Some(bot) = self.bots.get_mut(&target_low) {
                bot.role = role;
                bot.role_locked = true;
                Self::bot_build_sets(bot);
            }
            let leader_name = self
                .player_name_race_of(actor_low)
                .map(|(name, _)| name)
                .unwrap_or_default();
            self.log.out(
                Level::Minimal,
                &format!("[GuildBotMgr] {name} converted to PartyBot for {leader_name}"),
            );
        }
        if let Some(bot_session) = self.player_session.get(&target_low).copied() {
            self.on_group_accept(bot_session, target_low);
            if self.player_group.contains_key(&target_low) {
                self.bot_party_greet(target_low);
            }
        }
        self.bot_follow_master(target_low, actor_low);
    }

    /// `HandleGroupAcceptOpcode`.
    pub(super) fn on_group_accept(&mut self, id: SessionId, actor_low: u32) {
        let Some(key) = self.player_group_invite.get(&actor_low).copied() else {
            return;
        };
        let (leader_low, is_created, is_full) = {
            let Some(group) = self.groups.get(&key) else {
                return;
            };
            (group.leader_low(), group.is_created(), group.is_full())
        };
        if leader_low == actor_low {
            self.log.out(
                Level::Error,
                &format!("HandleGroupAcceptOpcode: guid {actor_low} tried to accept an invite to his own group"),
            );
            return;
        }
        if let Some(group) = self.groups.get_mut(&key) {
            group.remove_invite(actor_low);
        }
        self.player_group_invite.remove(&actor_low);
        if is_full {
            self.send_party_result(id, party_op::INVITE, "", party_result::GROUP_FULL);
            return;
        }
        if !is_created {
            if self.player_group_invite.get(&leader_low) == Some(&key) {
                self.player_group_invite.remove(&leader_low);
            }
            let db_id = self.next_group_db_id;
            self.next_group_db_id = self.next_group_db_id.saturating_add(1);
            let statuses = self.statuses_for_group(key, &[actor_low, leader_low]);
            let view = |low: u32| statuses.get(&low).copied();
            let Some(group) = self.groups.get_mut(&key) else {
                return;
            };
            group.remove_invite(leader_low);
            let Some(fx) = group.create(db_id, &view) else {
                self.destroy_group(key);
                return;
            };
            self.group_by_db_id.insert(db_id, key);
            self.player_group.insert(leader_low, key);
            self.sync_entity_group(leader_low);
            self.apply_group_fx(fx);
        }
        let Some((actor_name, _)) = self.player_name_race_of(actor_low) else {
            return;
        };
        let statuses = self.statuses_for_group(key, &[actor_low]);
        let view = |low: u32| statuses.get(&low).copied();
        let Some(group) = self.groups.get_mut(&key) else {
            return;
        };
        if let Some(fx) = group.add_member(actor_low, &actor_name, &view) {
            self.player_group.insert(actor_low, key);
            self.sync_entity_group(actor_low);
            self.apply_group_fx(fx);
        }
    }

    /// `HandleGroupDeclineOpcode`.
    fn on_group_decline(&mut self, actor_low: u32) {
        let Some(key) = self.player_group_invite.get(&actor_low).copied() else {
            return;
        };
        let leader_low = self.groups.get(&key).map(Group::leader_low);
        let Some((actor_name, _)) = self.player_name_race_of(actor_low) else {
            return;
        };
        self.uninvite_from_group(actor_low);
        if let Some(leader_session) =
            leader_low.and_then(|low| self.player_session.get(&low).copied())
        {
            self.reply_packet(leader_session, group_decline_packet(&actor_name));
        }
    }

    /// `HandleGroupUninviteGuidOpcode`.
    fn on_group_uninvite_guid(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(raw) = reader.read_u64_le() else {
            self.bad_packet(id, opcode_id::CMSG_GROUP_UNINVITE_GUID);
            return;
        };
        let target_low = ObjectGuid::from_raw(raw).counter();
        if target_low == actor_low {
            return;
        }
        let result = self.can_uninvite(actor_low, target_low);
        if result != party_result::OK {
            self.send_party_result(id, party_op::LEAVE, "", result);
            return;
        }
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        if self
            .groups
            .get(&key)
            .is_some_and(|group| group.is_member(target_low))
        {
            self.remove_from_group(key, target_low, remove_method::LEAVE);
        } else if self.player_group_invite.get(&target_low) == Some(&key) {
            self.uninvite_from_group(target_low);
        } else {
            self.send_party_result(id, party_op::LEAVE, "", party_result::TARGET_NOT_IN_GROUP_S);
        }
    }

    /// `HandleGroupUninviteOpcode`.
    fn on_group_uninvite(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let membername = reader.read_cstring();
        let Some(name) = normalize_player_name(&membername) else {
            return;
        };
        let Some((actor_name, _)) = self.player_name_race_of(actor_low) else {
            return;
        };
        if normalize_player_name(&actor_name).as_deref() == Some(&name) {
            return;
        }
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        let member_low = self
            .groups
            .get(&key)
            .and_then(|group| group.member_low_by_name(&name));
        if let Some(target_low) = member_low {
            let result = self.can_uninvite(actor_low, target_low);
            if result != party_result::OK {
                self.send_party_result(id, party_op::LEAVE, "", result);
                return;
            }
            self.remove_from_group(key, target_low, remove_method::LEAVE);
            return;
        }
        let invited_low = self.groups.get(&key).and_then(|group| {
            group.invitees().iter().copied().find(|low| {
                self.player_name_race_of(*low)
                    .and_then(|(candidate, _)| normalize_player_name(&candidate))
                    .as_deref()
                    == Some(&name)
            })
        });
        if let Some(target_low) = invited_low {
            let result = self.can_uninvite(actor_low, target_low);
            if result != party_result::OK {
                self.send_party_result(id, party_op::LEAVE, "", result);
                return;
            }
            self.uninvite_from_group(target_low);
            return;
        }
        self.send_party_result(
            id,
            party_op::LEAVE,
            &name,
            party_result::TARGET_NOT_IN_GROUP_S,
        );
    }

    /// `HandleGroupSetLeaderOpcode` (1.12 guid form).
    fn on_group_set_leader(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(raw) = reader.read_u64_le() else {
            self.bad_packet(id, opcode_id::CMSG_GROUP_SET_LEADER);
            return;
        };
        let target_low = ObjectGuid::from_raw(raw).counter();
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        let eligible = target_low != actor_low
            && self.player_map.contains_key(&target_low)
            && self
                .groups
                .get(&key)
                .is_some_and(|group| group.is_leader(actor_low))
            && self.player_group.get(&target_low) == Some(&key);
        if !eligible {
            return;
        }
        let statuses = self.statuses_for_group(key, &[]);
        let view = |low: u32| statuses.get(&low).copied();
        if let Some(group) = self.groups.get_mut(&key) {
            let fx = group.change_leader(target_low, &view);
            self.apply_group_fx(fx);
        }
    }

    /// `HandleGroupDisbandOpcode` (leave party).
    fn on_group_disband(&mut self, id: SessionId, actor_low: u32) {
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        let Some((actor_name, _)) = self.player_name_race_of(actor_low) else {
            return;
        };
        self.send_party_result(id, party_op::LEAVE, &actor_name, party_result::OK);
        self.remove_from_group(key, actor_low, remove_method::LEAVE);
    }

    /// `HandleLootMethodOpcode`.
    fn on_loot_method(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let parsed = (|| -> Result<(u32, u64, u32), mangos_protocol::buffer::ReadError> {
            Ok((
                reader.read_u32_le()?,
                reader.read_u64_le()?,
                reader.read_u32_le()?,
            ))
        })();
        let Ok((method, looter_raw, threshold)) = parsed else {
            self.bad_packet(id, opcode_id::CMSG_LOOT_METHOD);
            return;
        };
        if method > u32::from(loot_method::NEED_BEFORE_GREED) {
            return;
        }
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        if !self
            .groups
            .get(&key)
            .is_some_and(|group| group.is_leader(actor_low))
        {
            return;
        }
        let statuses = self.statuses_for_group(key, &[]);
        let view = |low: u32| statuses.get(&low).copied();
        if let Some(group) = self.groups.get_mut(&key) {
            #[allow(clippy::cast_possible_truncation)]
            let fx = group.set_loot(method as u8, looter_raw, threshold as u8, &view);
            self.apply_group_fx(fx);
        }
        // Loot settings are mirrored into the map
        // players for loot view computations.
        let members: Vec<u32> = self
            .player_group
            .iter()
            .filter(|(_, k)| **k == key)
            .map(|(guid, _)| *guid)
            .collect();
        for low in members {
            self.sync_entity_group(low);
        }
    }

    /// `HandleLootRoll`: parses and validates; no rolls
    /// exist until group loot lands, so the vote count is
    /// the C++ no-roll no-op.
    fn on_loot_roll(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let parsed = (|| -> Result<u8, mangos_protocol::buffer::ReadError> {
            let _target = reader.read_u64_le()?;
            let _slot = reader.read_u32_le()?;
            reader.read_u8()
        })();
        let Ok(roll_type) = parsed else {
            self.bad_packet(id, opcode_id::CMSG_LOOT_ROLL);
            return;
        };
        let _valid = roll_type < 3 && self.player_group.contains_key(&actor_low);
    }

    /// `HandleGroupRaidConvertOpcode`.
    fn on_group_raid_convert(&mut self, id: SessionId, actor_low: u32) {
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        let eligible = self
            .groups
            .get(&key)
            .is_some_and(|group| group.is_leader(actor_low) && group.members_count() >= 2);
        if !eligible {
            return;
        }
        self.send_party_result(id, party_op::INVITE, "", party_result::OK);
        let statuses = self.statuses_for_group(key, &[]);
        let view = |low: u32| statuses.get(&low).copied();
        if let Some(group) = self.groups.get_mut(&key) {
            let fx = group.convert_to_raid(&view);
            self.apply_group_fx(fx);
        }
    }

    /// `ObjectMgr::GetPlayerGuidByName` for offline
    /// subgroup targets (characters table via the social
    /// store's by-name lookup).
    fn guid_low_by_name_offline(&self, name: &str) -> Option<u32> {
        match self.deps.social.player_data_by_name(name) {
            Ok(row) => row.map(|row| row.guid_low),
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("group name lookup failed: {e}"));
                None
            }
        }
    }

    /// `HandleGroupChangeSubGroupOpcode`.
    fn on_group_change_sub_group(&mut self, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let name = reader.read_cstring();
        let Ok(subgroup) = reader.read_u8() else {
            return;
        };
        if subgroup >= crate::group::MAX_RAID_SUBGROUPS {
            return;
        }
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        let eligible = self.groups.get(&key).is_some_and(|group| {
            (group.is_leader(actor_low) || group.is_assistant(actor_low))
                && group.has_free_slot_subgroup(subgroup)
        });
        if !eligible {
            return;
        }
        let normalized = normalize_player_name(&name).unwrap_or(name);
        let target_low = match self.find_online_player_by_name(&normalized) {
            Some((guid_low, ..)) => Some(guid_low),
            None => self.guid_low_by_name_offline(&normalized),
        };
        let Some(target_low) = target_low else {
            return;
        };
        let statuses = self.statuses_for_group(key, &[target_low]);
        let view = |low: u32| statuses.get(&low).copied();
        if let Some(group) = self.groups.get_mut(&key) {
            let fx = group.change_member_subgroup(target_low, subgroup, &view);
            self.apply_group_fx(fx);
        }
    }

    /// `HandleGroupSwapSubGroupOpcode`.
    fn on_group_swap_sub_group(&mut self, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let name = reader.read_cstring();
        let name_swap = reader.read_cstring();
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        let eligible = self
            .groups
            .get(&key)
            .is_some_and(|group| group.is_leader(actor_low) || group.is_assistant(actor_low));
        if !eligible {
            return;
        }
        let resolve = |raw: &str, this: &Self| -> Option<u32> {
            let normalized = normalize_player_name(raw).unwrap_or_else(|| raw.to_owned());
            match this.find_online_player_by_name(&normalized) {
                Some((guid_low, ..)) => Some(guid_low),
                None => this.guid_low_by_name_offline(&normalized),
            }
        };
        let (Some(first_low), Some(second_low)) = (resolve(&name, self), resolve(&name_swap, self))
        else {
            return;
        };
        let statuses = self.statuses_for_group(key, &[first_low, second_low]);
        let view = |low: u32| statuses.get(&low).copied();
        if let Some(group) = self.groups.get_mut(&key) {
            let fx = group.swap_member_subgroups(first_low, second_low, &view);
            self.apply_group_fx(fx);
        }
    }

    /// `HandleGroupAssistantLeaderOpcode` (1.12 guid form).
    fn on_group_assistant(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let parsed = (|| -> Result<(u64, u8), mangos_protocol::buffer::ReadError> {
            Ok((reader.read_u64_le()?, reader.read_u8()?))
        })();
        let Ok((raw, flag)) = parsed else {
            self.bad_packet(id, opcode_id::CMSG_GROUP_ASSISTANT_LEADER);
            return;
        };
        let target_low = ObjectGuid::from_raw(raw).counter();
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        if !self
            .groups
            .get(&key)
            .is_some_and(|group| group.is_leader(actor_low))
        {
            return;
        }
        let statuses = self.statuses_for_group(key, &[target_low]);
        let view = |low: u32| statuses.get(&low).copied();
        if let Some(group) = self.groups.get_mut(&key) {
            let fx = group.set_assistant(target_low, flag != 0, &view);
            self.apply_group_fx(fx);
        }
    }

    /// `HandleRaidTargetUpdateOpcode`.
    fn on_raid_target_update(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(icon) = reader.read_u8() else {
            self.bad_packet(id, opcode_id::MSG_RAID_TARGET_UPDATE);
            return;
        };
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        if icon == 0xFF {
            if let Some(group) = self.groups.get(&key) {
                let packet = group.target_icon_list_packet();
                self.reply_packet(id, packet);
            }
            return;
        }
        let eligible = self
            .groups
            .get(&key)
            .is_some_and(|group| group.is_leader(actor_low) || group.is_assistant(actor_low));
        if !eligible {
            return;
        }
        let Ok(target_raw) = reader.read_u64_le() else {
            self.bad_packet(id, opcode_id::MSG_RAID_TARGET_UPDATE);
            return;
        };
        if let Some(group) = self.groups.get_mut(&key) {
            let fx = group.set_target_icon(usize::from(icon), target_raw);
            self.apply_group_fx(fx);
        }
    }

    /// `HandleRaidReadyCheckOpcode`: empty body is the
    /// leader/assistant request broadcast; a state byte is
    /// a member answer relayed to the leader. The fork's
    /// `OfflineReadyCheck` is commented out (no-op).
    fn on_raid_ready_check(&mut self, actor_low: u32, packet: &WorldPacket) {
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        if packet.body().is_empty() {
            let eligible = self
                .groups
                .get(&key)
                .is_some_and(|group| group.is_leader(actor_low) || group.is_assistant(actor_low));
            if !eligible {
                return;
            }
            let request = WorldPacket::new(opcode_id::MSG_RAID_READY_CHECK);
            if let Some(group) = self.groups.get(&key) {
                for (guid_low, packet) in group.broadcast(&request, None, None) {
                    if let Some(session_id) = self.player_session.get(&guid_low).copied() {
                        self.reply_packet(session_id, packet);
                    }
                }
            }
            return;
        }
        let state = packet.body()[0];
        let leader_low = self.groups.get(&key).map(Group::leader_low);
        if let Some(leader_session) =
            leader_low.and_then(|low| self.player_session.get(&low).copied())
        {
            let mut writer = PacketWriter::new();
            writer.write_u64_le(player_guid(actor_low).raw());
            writer.write_u8(state);
            let mut packet = WorldPacket::new(opcode_id::MSG_RAID_READY_CHECK);
            packet.take_writer(writer);
            self.reply_packet(leader_session, packet);
        }
    }

    /// `HandleMinimapPingOpcode`.
    fn on_minimap_ping(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let parsed = (|| -> Result<(f32, f32), mangos_protocol::buffer::ReadError> {
            Ok((reader.read_f32_le()?, reader.read_f32_le()?))
        })();
        let Ok((x, y)) = parsed else {
            self.bad_packet(id, opcode_id::MSG_MINIMAP_PING);
            return;
        };
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        let mut writer = PacketWriter::new();
        writer.write_u64_le(player_guid(actor_low).raw());
        writer.write_f32_le(x);
        writer.write_f32_le(y);
        let mut ping = WorldPacket::new(opcode_id::MSG_MINIMAP_PING);
        ping.take_writer(writer);
        if let Some(group) = self.groups.get(&key) {
            for (guid_low, packet) in group.broadcast(&ping, None, Some(actor_low)) {
                if let Some(session_id) = self.player_session.get(&guid_low).copied() {
                    self.reply_packet(session_id, packet);
                }
            }
        }
    }

    /// `HandleRandomRollOpcode` (patch-1.7 group
    /// broadcast arm).
    fn on_random_roll(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let parsed = (|| -> Result<(u32, u32), mangos_protocol::buffer::ReadError> {
            Ok((reader.read_u32_le()?, reader.read_u32_le()?))
        })();
        let Ok((minimum, maximum)) = parsed else {
            self.bad_packet(id, opcode_id::MSG_RANDOM_ROLL);
            return;
        };
        if minimum > maximum || maximum > 10_000 {
            return;
        }
        #[allow(clippy::cast_possible_wrap)]
        let roll =
            mangos_spells::SpellRng::irand(&mut self.roll_rng, minimum as i32, maximum as i32);
        let mut writer = PacketWriter::new();
        writer.write_u32_le(minimum);
        writer.write_u32_le(maximum);
        #[allow(clippy::cast_sign_loss)]
        writer.write_u32_le(roll as u32);
        writer.write_u64_le(player_guid(actor_low).raw());
        let mut roll_packet = WorldPacket::new(opcode_id::MSG_RANDOM_ROLL);
        roll_packet.take_writer(writer);
        match self.player_group.get(&actor_low).copied() {
            Some(key) => {
                if let Some(group) = self.groups.get(&key) {
                    for (guid_low, packet) in group.broadcast(&roll_packet, None, None) {
                        if let Some(session_id) = self.player_session.get(&guid_low).copied() {
                            self.reply_packet(session_id, packet);
                        }
                    }
                }
            }
            None => self.reply_packet(id, roll_packet),
        }
    }

    /// `HandleRequestPartyMemberStatsOpcode` with
    /// `BuildPartyMemberStatsPacket(GROUP_UPDATE_FULL)`.
    /// Pet fields are zero: the Rust player has no pet
    /// aggregate yet (C++ writes the same zeros when
    /// `GetPet()` is null).
    #[allow(clippy::too_many_lines)] // one packet builder, mirrors BuildPartyMemberStatsPacket
    fn on_request_party_member_stats(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        use mangos_protocol::update_field_table::offsets;
        let mut reader = packet.reader();
        let Ok(raw) = reader.read_u64_le() else {
            self.bad_packet(id, opcode_id::CMSG_REQUEST_PARTY_MEMBER_STATS);
            return;
        };
        let target_guid = ObjectGuid::from_raw(raw);
        let target_low = target_guid.counter();
        let same_raid = self.player_group.contains_key(&actor_low)
            && self.player_group.get(&actor_low) == self.player_group.get(&target_low);
        let mut writer = PacketWriter::new();
        let mut packed_guid = Vec::new();
        target_guid.write_packed(&mut packed_guid);
        writer.write_bytes(&packed_guid);
        let snapshot = if same_raid {
            self.player_map.get(&target_low).and_then(|map_id| {
                let map = self.maps.get(map_id)?;
                let player = map.player(target_guid)?;
                let values = player.unit.world.object.values();
                let mut aura_mask: u32 = 0;
                let mut auras: Vec<u16> = Vec::new();
                for slot in 0..u32::from(mangos_entities::aura::MAX_POSITIVE_AURAS) {
                    #[allow(clippy::cast_possible_truncation)]
                    let spell = values.get_u32(offsets::UNIT_FIELD_AURA + slot as u16);
                    if spell != 0 {
                        aura_mask |= 1 << slot;
                        #[allow(clippy::cast_possible_truncation)]
                        auras.push(spell as u16);
                    }
                }
                let mut negative_mask: u16 = 0;
                let mut negative: Vec<u16> = Vec::new();
                for slot in u32::from(mangos_entities::aura::MAX_POSITIVE_AURAS)
                    ..u32::from(mangos_entities::aura::MAX_AURAS)
                {
                    #[allow(clippy::cast_possible_truncation)]
                    let spell = values.get_u32(offsets::UNIT_FIELD_AURA + slot as u16);
                    if spell != 0 {
                        negative_mask |=
                            1 << (slot - u32::from(mangos_entities::aura::MAX_POSITIVE_AURAS));
                        #[allow(clippy::cast_possible_truncation)]
                        negative.push(spell as u16);
                    }
                }
                let power_type = player.unit.power_type();
                let position = player.unit.world.position();
                Some((
                    self.member_status_of(target_low)
                        .unwrap_or(member_status::OFFLINE),
                    player.unit.health(),
                    player.unit.max_health(),
                    power_type,
                    player.unit.power(usize::from(power_type)),
                    player.unit.max_power(usize::from(power_type)),
                    player.unit.level(),
                    map.player_zone_id(target_guid),
                    position.x,
                    position.y,
                    aura_mask,
                    auras,
                    negative_mask,
                    negative,
                ))
            })
        } else {
            None
        };
        if let Some((
            status,
            health,
            max_health,
            power_type,
            power,
            max_power,
            level,
            zone,
            x,
            y,
            aura_mask,
            auras,
            negative_mask,
            negative,
        )) = snapshot
        {
            writer.write_u32_le(0x001F_FFFF); // GROUP_UPDATE_FULL
            writer.write_u8(status);
            #[allow(clippy::cast_possible_truncation)]
            {
                writer.write_u16_le(health as u16);
                writer.write_u16_le(max_health as u16);
            }
            writer.write_u8(power_type);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                writer.write_u16_le(power as u16);
                writer.write_u16_le(max_power as u16);
                writer.write_u16_le(level as u16);
                writer.write_u16_le(zone as u16);
                writer.write_u16_le((x as i16) as u16);
                writer.write_u16_le((y as i16) as u16);
            }
            writer.write_u32_le(aura_mask);
            for spell in auras {
                writer.write_u16_le(spell);
            }
            writer.write_u16_le(negative_mask);
            for spell in negative {
                writer.write_u16_le(spell);
            }
            writer.write_u64_le(0); // pet guid
            writer.write_u8(0); // pet name
            writer.write_u16_le(0); // pet model
            writer.write_u16_le(0); // pet cur hp
            writer.write_u16_le(0); // pet max hp
            writer.write_u8(0); // pet power type
            writer.write_u16_le(0); // pet cur power
            writer.write_u16_le(0); // pet max power
            writer.write_u32_le(0); // pet auras
            writer.write_u16_le(0); // pet negative auras
        } else {
            writer.write_u32_le(0x0000_0001); // GROUP_UPDATE_FLAG_STATUS
            writer.write_u8(member_status::OFFLINE);
        }
        let mut reply = WorldPacket::new(opcode_id::SMSG_PARTY_MEMBER_STATS_FULL);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }
}
