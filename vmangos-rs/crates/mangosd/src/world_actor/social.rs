//! Friend/ignore handlers (`MiscHandler.cpp` social; S-57A).
//! Behavior-neutral S-57A move from `world_actor.rs`: `impl World`
//! blocks, same owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Friend/ignore mutation (`MiscHandler.cpp:488-599`).
    /// The session must have a player in world; the opcode
    /// table's logged-in status gate has already run.
    pub(super) fn on_social_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        match packet.opcode() {
            opcode_id::CMSG_ADD_FRIEND => self.on_add_social(id, packet, false),
            opcode_id::CMSG_ADD_IGNORE => self.on_add_social(id, packet, true),
            opcode_id::CMSG_DEL_FRIEND => self.on_del_social(id, packet, false),
            opcode_id::CMSG_DEL_IGNORE => self.on_del_social(id, packet, true),
            _ => {}
        }
    }

    fn on_add_social(&mut self, id: SessionId, packet: &WorldPacket, ignore: bool) {
        let mut reader = packet.reader();
        let raw_name = reader.read_cstring();
        // C++: unnormalizable or unknown names return
        // silently — no FRIEND_NOT_FOUND packet is sent.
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
            self.online_friend_info(friend_low)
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
    /// (C++ `PExecute` is queued and unobservable).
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

    /// `SocialMgr::GetFriendInfo` online arm, minus the
    /// visibility/GM gates that have no Rust session state
    /// yet: online means a live session with a player in a
    /// map; AFK/DND are not modeled.
    fn online_friend_info(&self, friend_low: u32) -> Option<FriendOnlineInfo> {
        let guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, friend_low);
        let map = self.maps.get(self.player_map.get(&friend_low)?)?;
        let player = map.player(guid)?;
        Some(FriendOnlineInfo {
            status: FRIEND_STATUS_ONLINE,
            area: map.player_zone_id(guid),
            level: player.unit.level(),
            class: u32::from(player.unit.class()),
        })
    }
}
