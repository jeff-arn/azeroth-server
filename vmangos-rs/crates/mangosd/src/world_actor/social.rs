//! Friend/ignore handlers: `impl World` blocks, same owner;
//! dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Friend/ignore mutation.
    /// The session must have a player in world; the opcode
    /// table's logged-in status gate has already run.
    pub(super) fn on_social_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        match packet.opcode() {
            opcode_id::CMSG_ADD_FRIEND => self.on_add_social(id, packet, false),
            opcode_id::CMSG_ADD_IGNORE => self.on_add_social(id, packet, true),
            opcode_id::CMSG_DEL_FRIEND => self.on_del_social(id, packet, false),
            opcode_id::CMSG_DEL_IGNORE => self.on_del_social(id, packet, true),
            opcode_id::CMSG_FRIEND_LIST => self.on_friend_list(id),
            _ => {}
        }
    }

    fn on_add_social(&mut self, id: SessionId, packet: &WorldPacket, ignore: bool) {
        let mut reader = packet.reader();
        let raw_name = reader.read_cstring();
        // Unnormalizable or unknown names return silently —
        // no friend-not-found packet is sent.
        let Some(name) = normalize_player_name(&raw_name) else {
            return;
        };
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let my_guid = guid.counter();
        let Some(my_race) = self
            .maps
            .get(&map_key)
            .and_then(|map| map.player(guid))
            .map(|player| player.unit.race())
        else {
            return;
        };
        let my_security = self
            .sessions
            .get(&id)
            .map_or(security::PLAYER, |entry| entry.auth.security);
        let data = match self.deps.social.player_data_by_name(&name) {
            Ok(Some(data)) => data,
            Ok(None) => return,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("player data lookup failed: {e}"));
                return;
            }
        };
        let friend_low = data.guid_low;
        let flag = if ignore {
            SOCIAL_FLAG_IGNORED
        } else {
            SOCIAL_FLAG_FRIEND
        };

        let already = self
            .maps
            .get(&map_key)
            .and_then(|map| map.player(guid))
            .is_some_and(|player| has_flag(&player.deferred.social, friend_low, flag));

        let is_enemy = !ignore
            && self.team_id_for_race(my_race) != self.team_id_for_race(data.race)
            && !self.config.allow_two_side_add_friend
            && my_security < security::MODERATOR;
        if let Some(result) = early_add_result(ignore, friend_low == my_guid, is_enemy, already) {
            self.reply_packet(id, build_friend_status(result, friend_low, None));
            return;
        }

        let online = if ignore {
            None
        } else {
            self.online_friend_info(friend_low, self.team_id_for_race(my_race), my_security)
        };
        let mut result = if ignore {
            FriendsResult::IgnoreAdded
        } else if online.is_some() {
            FriendsResult::AddedOnline
        } else {
            FriendsResult::AddedOffline
        };
        let write = self
            .maps
            .get_mut(&map_key)
            .and_then(|map| map.player_mut(guid))
            .and_then(|player| add_to_social_list(&mut player.deferred.social, friend_low, ignore));
        match write {
            Some(write) => self.apply_social_write(my_guid, friend_low, write),
            None => {
                result = if ignore {
                    FriendsResult::IgnoreFull
                } else {
                    FriendsResult::ListFull
                };
            }
        }
        let online = if result == FriendsResult::AddedOnline {
            online
        } else {
            None
        };
        self.reply_packet(id, build_friend_status(result, friend_low, online));
    }

    fn on_del_social(&mut self, id: SessionId, packet: &WorldPacket, ignore: bool) {
        let mut reader = packet.reader();
        let Ok(raw_guid) = reader.read_u64_le() else {
            self.bad_packet(id, packet.opcode());
            return;
        };
        let friend_low = ObjectGuid::from_raw(raw_guid).counter();
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let my_guid = guid.counter();
        let write = self
            .maps
            .get_mut(&map_key)
            .and_then(|map| map.player_mut(guid))
            .and_then(|player| {
                remove_from_social_list(&mut player.deferred.social, friend_low, ignore)
            });
        if let Some(write) = write {
            self.apply_social_write(my_guid, friend_low, write);
        }
        let result = if ignore {
            FriendsResult::IgnoreRemoved
        } else {
            FriendsResult::Removed
        };
        self.reply_packet(id, build_friend_status(result, friend_low, None));
    }

    /// Applies one social DB write; a failure only logs
    /// (the write is queued and unobservable).
    fn apply_social_write(&mut self, guid_low: u32, friend_low: u32, write: SocialWrite) {
        if let Err(e) = self
            .deps
            .social
            .apply_social_write(guid_low, friend_low, write)
        {
            self.log
                .out(Level::Error, &format!("character_social write failed: {e}"));
        }
    }

    /// Friend-list reply: one entry per friend row, online tail when the
    /// friend is visible-online (`SocialMgr.cpp` `SendFriendList`). The
    /// global-visibility gate is unmodeled (no visibility runtime), so
    /// visibility reads as visible; team, GM-level, and AFK/DND follow the
    /// oracle.
    pub(super) fn on_friend_list(&mut self, id: SessionId) {
        let Some((map_key, _)) = self.player_map_guid(id) else {
            return;
        };
        let Some(viewer) = self.maps.get(&map_key).and_then(|map| {
            self.sessions
                .get(&id)
                .and_then(|entry| entry.player_guid)
                .and_then(|low| {
                    map.player(player_guid(low)).map(|player| {
                        (
                            self.team_id_for_race(player.unit.race()),
                            self.sessions
                                .get(&id)
                                .map_or(security::PLAYER, |e| e.auth.security),
                        )
                    })
                })
        }) else {
            return;
        };
        let (viewer_team, viewer_security) = viewer;
        let friends: Vec<(u32, Option<FriendOnlineInfo>)> = self
            .maps
            .get(&map_key)
            .and_then(|map| {
                self.sessions
                    .get(&id)
                    .and_then(|entry| entry.player_guid)
                    .and_then(|low| {
                        map.player(player_guid(low))
                            .map(|player| player.deferred.social.clone())
                    })
            })
            .unwrap_or_default()
            .iter()
            .filter(|row| row.flags & SOCIAL_FLAG_FRIEND != 0)
            .map(|row| {
                (
                    row.friend,
                    self.online_friend_info(row.friend, viewer_team, viewer_security),
                )
            })
            .collect();
        self.reply_packet(id, build_friend_list_full(&friends));
    }

    /// Friend-info online arm (`SocialMgr.cpp` `GetFriendInfo`), minus
    /// the global-visibility gate that has no Rust runtime yet: online
    /// means a live player in a map on the viewer's team (or two-side
    /// list when configured) at or below the who-list GM level, with
    /// AFK/DND read from the friend's session chat tag.
    fn online_friend_info(
        &self,
        friend_low: u32,
        viewer_team: u32,
        viewer_security: u8,
    ) -> Option<FriendOnlineInfo> {
        let guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, friend_low);
        let map_key = self.player_map.get(&friend_low)?;
        let map = self.maps.get(map_key)?;
        let player = map.player(guid)?;
        if self.team_id_for_race(player.unit.race()) != viewer_team
            && !self.config.allow_two_side_who_list
        {
            return None;
        }
        let friend_security = self
            .player_session
            .get(&friend_low)
            .and_then(|session_id| self.sessions.get(session_id))
            .map_or(security::PLAYER, |entry| entry.auth.security);
        if viewer_security == security::PLAYER && friend_security > self.config.gm_level_in_who_list
        {
            return None;
        }
        let status = self
            .player_session
            .get(&friend_low)
            .and_then(|session_id| self.sessions.get(session_id))
            .map_or(FRIEND_STATUS_ONLINE, |entry| match entry.chat_tag {
                1 => FRIEND_STATUS_AFK,
                2 => FRIEND_STATUS_DND,
                _ => FRIEND_STATUS_ONLINE,
            });
        Some(FriendOnlineInfo {
            status,
            area: map.player_zone_id(guid),
            level: player.unit.level(),
            class: u32::from(player.unit.class()),
        })
    }
}
