//! Chat + channel packet handlers: `impl World` blocks, same owner;
//! dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Player chat for the types routed so far; see `chat.rs` for the
    /// contract and deviations. Guild/battleground types drop here.
    #[allow(clippy::too_many_lines)] // one message-chat handler
    pub(super) fn on_message_chat(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let request = match parse_message_chat(&mut reader) {
            Ok(Some(request)) => request,
            Ok(None) => return,
            Err(_) => {
                self.bad_packet(id, opcode_id::CMSG_MESSAGECHAT);
                return;
            }
        };
        if !language_allowed(request.lang, request.msg_type) {
            return;
        }
        if request.lang == language::ADDON && !self.config.addon_channel {
            return;
        }
        // Addon-language traffic: channels, group types,
        // and guild types carry it.
        if request.lang == language::ADDON
            && !matches!(
                request.msg_type,
                chat_msg::CHANNEL
                    | chat_msg::PARTY
                    | chat_msg::RAID
                    | chat_msg::RAID_LEADER
                    | chat_msg::RAID_WARNING
                    | chat_msg::GUILD
                    | chat_msg::OFFICER
            )
        {
            return;
        }
        // WNL transport interception (design §3.4): a `.wnl` SAY line is
        // protocol, never speech. Always consumed here — before dot
        // commands and before any broadcast — even from ungreeted
        // sessions and while the hook is disabled.
        if request.msg_type == chat_msg::SAY
            && mangos_protocol::wnl::parse_command(&request.text).is_some()
        {
            self.on_wnl_command(id, &request.text);
            return;
        }
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if request.lang != language::UNIVERSAL
            && request.lang != language::ADDON
            && !self.knows_language(map_key, guid, request.lang)
        {
            // `ChatHandler.cpp`: the speaker gets
            // `LANG_NOT_LEARNED_LANGUAGE`, the line never sends.
            self.send_lang_notification(id, 806);
            return;
        }
        let mut lang = request.lang;
        if self.config.allow_two_side_interaction_chat
            && matches!(lang, language::COMMON | language::ORCISH)
        {
            lang = language::UNIVERSAL;
        }
        // Two-side group interaction universalizes the
        // group chat family.
        if self.config.allow_two_side_interaction_group
            && matches!(
                request.msg_type,
                chat_msg::PARTY | chat_msg::RAID | chat_msg::RAID_LEADER | chat_msg::RAID_WARNING
            )
            && matches!(lang, language::COMMON | language::ORCISH)
        {
            lang = language::UNIVERSAL;
        }
        // Dot commands are consumed before chat delivery for
        // the text types with command parsing.
        if matches!(
            request.msg_type,
            chat_msg::CHANNEL
                | chat_msg::WHISPER
                | chat_msg::SAY
                | chat_msg::EMOTE
                | chat_msg::YELL
                | chat_msg::PARTY
                | chat_msg::GUILD
                | chat_msg::OFFICER
                | chat_msg::RAID
                | chat_msg::RAID_LEADER
                | chat_msg::RAID_WARNING
        ) && self.parse_commands(id, &request.text)
        {
            return;
        }
        // Session mute (`ChatHandler.cpp:231`, F4): every
        // non-whisper, non-addon line refuses with the wait
        // notice. Whispers keep their own gate below (muted
        // players may still whisper GMs).
        if request.msg_type != chat_msg::WHISPER
            && request.lang != language::ADDON
            && let Some(remaining) = self.mute_remaining_secs(id)
        {
            self.send_mute_wait_notice(id, remaining);
            return;
        }
        let chat_tag = self.sessions.get(&id).map_or(0, |entry| entry.chat_tag);
        match request.msg_type {
            chat_msg::SAY | chat_msg::YELL | chat_msg::EMOTE => {
                if request.text.is_empty() {
                    return;
                }
                let Some((alive, level)) = self.maps.get(&map_key).and_then(|map| {
                    map.player(guid)
                        .map(|player| (player.unit.is_alive(), player.unit.level()))
                }) else {
                    return;
                };
                if !alive {
                    return;
                }
                let yr = yell_range(
                    self.config.listen_range_yell,
                    level,
                    self.config.yell_range_linear_scale_max_level,
                    self.config.yell_range_quadratic_scale_max_level,
                    self.config.yell_range_min,
                );
                let (out_lang, range, own_team_only) = match request.msg_type {
                    chat_msg::SAY => (lang, self.config.listen_range_say.min(yr), false),
                    chat_msg::YELL => (lang, yr, false),
                    _ => (
                        language::UNIVERSAL,
                        self.config.listen_range_text_emote,
                        !self.config.allow_two_side_interaction_chat,
                    ),
                };
                let packet =
                    build_chat_packet(request.msg_type, &request.text, out_lang, chat_tag, guid);
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.broadcast_packet_in_range(guid, range, own_team_only, &packet);
                }
                self.drain_map_events();
            }
            chat_msg::CHANNEL => {
                if !request.text.is_empty() {
                    self.on_channel_say(id, chat_tag, &request, lang);
                }
            }
            chat_msg::WHISPER => {
                if !request.text.is_empty() {
                    self.on_whisper(id, map_key, guid, chat_tag, &request);
                }
            }
            chat_msg::PARTY | chat_msg::RAID | chat_msg::RAID_LEADER | chat_msg::RAID_WARNING => {
                if !request.text.is_empty() {
                    self.on_group_chat(guid, chat_tag, &request, lang);
                }
            }
            chat_msg::GUILD | chat_msg::OFFICER => {
                if !request.text.is_empty() {
                    self.on_guild_chat(guid, chat_tag, &request);
                }
            }
            chat_msg::AFK => self.on_afk_dnd(id, true, &request.text),
            chat_msg::DND => self.on_afk_dnd(id, false, &request.text),
            _ => {}
        }
    }

    /// Party/raid chat delivery: party goes to the sender's
    /// subgroup, raid types to the whole raid, leader/warning
    /// gated on leader resp. leader-or-assistant.
    fn on_group_chat(
        &mut self,
        sender_guid: ObjectGuid,
        chat_tag: u8,
        request: &crate::chat::ChatRequest,
        lang: u32,
    ) {
        let sender_low = sender_guid.counter();
        let Some(key) = self.player_group.get(&sender_low).copied() else {
            return;
        };
        let Some(group) = self.groups.get(&key) else {
            return;
        };
        let subgroup = match request.msg_type {
            chat_msg::PARTY => Some(group.member_subgroup(sender_low)),
            chat_msg::RAID => {
                if !group.is_raid() {
                    return;
                }
                None
            }
            chat_msg::RAID_LEADER => {
                if !group.is_raid() || !group.is_leader(sender_low) {
                    return;
                }
                None
            }
            chat_msg::RAID_WARNING => {
                if !group.is_raid()
                    || !(group.is_leader(sender_low) || group.is_assistant(sender_low))
                {
                    return;
                }
                None
            }
            _ => return,
        };
        let packet =
            build_chat_packet(request.msg_type, &request.text, lang, chat_tag, sender_guid);
        for (guid_low, packet) in group.broadcast(&packet, subgroup, None) {
            if let Some(session_id) = self.player_session.get(&guid_low).copied() {
                self.reply_packet(session_id, packet);
            }
        }
    }

    /// `Player::KnowsLanguage`: the mask is built from
    /// known language spells — stored active spells plus
    /// the race/class defaults merged at login.
    fn knows_language(&self, map_key: MapKey, guid: ObjectGuid, lang: u32) -> bool {
        let Some(spell) = language_spell(lang) else {
            return false;
        };
        let Some(player) = self.maps.get(&map_key).and_then(|map| map.player(guid)) else {
            return false;
        };
        if player
            .deferred
            .spells
            .iter()
            .any(|row| row.spell == spell && row.active != 0 && row.disabled == 0)
        {
            return true;
        }
        self.deps
            .world_stores
            .player_infos
            .default_spells(
                u32::from(player.unit.race()),
                u32::from(player.unit.class()),
            )
            .contains(&spell)
    }

    /// `SendNotification` with a localized `MangosString` id
    /// (the `LANG_*` notification family: 804 permission,
    /// 806 unlearned language, 807-809 whois failures).
    pub(super) fn send_lang_notification(&mut self, id: SessionId, string_id: i32) {
        let locale = self.session_locale(id);
        let text = self
            .strings
            .get(string_id)
            .map_or("", |entry| entry.text(locale));
        let mut writer = PacketWriter::new();
        writer.write_cstring(text);
        let mut packet = WorldPacket::new(opcode_id::SMSG_NOTIFICATION);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    /// Remaining session mute (`WorldSession::m_muteTime`):
    /// seconds until speech returns, or `None` when unmuted.
    pub(super) fn mute_remaining_secs(&self, id: SessionId) -> Option<u64> {
        let mute = self.sessions.get(&id)?.auth.mutetime;
        (mute > unix_now()).then(|| mute - unix_now())
    }

    /// Mute wait notice (`ChatHandler.cpp:231/486`):
    /// `LANG_WAIT_BEFORE_SPEAKING` (705) formatted with the
    /// `secsToTimeString` remainder (`Util.cpp:227`).
    pub(super) fn send_mute_wait_notice(&mut self, id: SessionId, remaining: u64) {
        const LANG_WAIT_BEFORE_SPEAKING: i32 = 705;
        let locale = self.session_locale(id);
        let template = self
            .strings
            .get(LANG_WAIT_BEFORE_SPEAKING)
            .map_or(String::new(), |entry| entry.text(locale).to_string());
        let text = template.replacen("%s", &secs_to_time_string(remaining), 1);
        let mut writer = PacketWriter::new();
        writer.write_cstring(&text);
        let mut packet = WorldPacket::new(opcode_id::SMSG_NOTIFICATION);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    /// Ignored-chat notice (`ChatHandler.cpp` `HandleChatIgnoredOpcode`):
    /// the server looks up the ignored player by guid and delivers them a
    /// `CHAT_MSG_IGNORED` packet carrying the requester's name and guid;
    /// nothing goes back to the sender, and an offline guid stays silent.
    pub(super) fn on_chat_ignored(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(raw_guid) = reader.read_u64_le() else {
            self.bad_packet(id, opcode_id::CMSG_CHAT_IGNORED);
            return;
        };
        let ignored_low = ObjectGuid::from_raw(raw_guid).counter();
        let Some(&target_session) = self.player_session.get(&ignored_low) else {
            return;
        };
        let Some((map_key, sender_guid)) = self.player_map_guid(id) else {
            return;
        };
        let Some(name) = self
            .maps
            .get(&map_key)
            .and_then(|map| map.player(sender_guid))
            .map(|player| player.unit.world.name.clone())
        else {
            return;
        };
        let notice = build_chat_packet(
            chat_msg::IGNORED,
            &name,
            language::UNIVERSAL,
            0,
            sender_guid,
        );
        self.reply_packet(target_session, notice);
    }

    /// `ObjectAccessor::FindMasterPlayer`: online lookup
    /// by normalized name, yielding (guid low, session,
    /// race) in guid order.
    pub(super) fn find_online_player_by_name(&self, name: &str) -> Option<(u32, SessionId, u8)> {
        let mut guid_lows: Vec<u32> = self.player_map.keys().copied().collect();
        guid_lows.sort_unstable();
        for guid_low in guid_lows {
            let Some(map) = self
                .player_map
                .get(&guid_low)
                .and_then(|mid| self.maps.get(mid))
            else {
                continue;
            };
            let guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, guid_low);
            let Some(player) = map.player(guid) else {
                continue;
            };
            if normalize_player_name(&player.unit.world.name).as_deref() == Some(name)
                && let Some(&session_id) = self.player_session.get(&guid_low)
            {
                return Some((guid_low, session_id, player.unit.race()));
            }
        }
        None
    }

    /// Whisper delivery under the default chat configs.
    fn on_whisper(
        &mut self,
        id: SessionId,
        map_key: MapKey,
        sender_guid: ObjectGuid,
        sender_tag: u8,
        request: &crate::chat::ChatRequest,
    ) {
        let Some(name) = normalize_player_name(&request.target) else {
            self.reply_packet(id, build_player_not_found(&request.target));
            return;
        };
        let sender_security = self
            .sessions
            .get(&id)
            .map_or(security::PLAYER, |entry| entry.auth.security);
        let Some(sender_race) = self
            .maps
            .get(&map_key)
            .and_then(|map| map.player(sender_guid))
            .map(|player| player.unit.race())
        else {
            return;
        };
        let Some((target_low, target_session, target_race)) =
            self.find_online_player_by_name(&name)
        else {
            self.reply_packet(id, build_player_not_found(&name));
            return;
        };
        let Some((target_security, target_tag, target_afk, target_dnd, target_accepts)) =
            self.sessions.get(&target_session).map(|entry| {
                (
                    entry.auth.security,
                    entry.chat_tag,
                    entry.afk_msg.clone(),
                    entry.dnd_msg.clone(),
                    entry.accept_whispers
                        || entry.allowed_whisperers.contains(&sender_guid.counter()),
                )
            })
        else {
            self.reply_packet(id, build_player_not_found(&name));
            return;
        };
        if sender_security == security::PLAYER
            && target_security > security::PLAYER
            && !target_accepts
        {
            self.reply_packet(id, build_player_not_found(&name));
            return;
        }
        // Muted players may only whisper GMs (`ChatHandler.cpp:486`).
        if target_security == security::PLAYER
            && let Some(remaining) = self.mute_remaining_secs(id)
        {
            self.send_mute_wait_notice(id, remaining);
            return;
        }
        if sender_security == security::PLAYER
            && target_security == security::PLAYER
            && !self.config.allow_two_side_interaction_chat
            && self.team_id_for_race(sender_race) != self.team_id_for_race(target_race)
        {
            self.reply_packet(id, build_wrong_faction());
            return;
        }
        let target_guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, target_low);
        let auto_reply = match target_tag {
            2 => Some((chat_msg::DND, target_dnd.as_str())),
            1 => Some((chat_msg::AFK, target_afk.as_str())),
            _ => None,
        };
        self.deliver_whisper(
            id,
            target_session,
            (sender_guid, target_guid),
            (sender_tag, target_tag),
            &request.text,
        );
        if let Some((reply_type, reply_text)) = auto_reply {
            self.reply_packet(
                id,
                build_chat_packet(reply_type, reply_text, language::UNIVERSAL, 0, target_guid),
            );
        }
        if let Some(entry) = self.sessions.get_mut(&id)
            && !entry.accept_whispers
        {
            entry.allowed_whisperers.insert(target_low);
        }
        // Bot whisper routing (`OnWhisperReceived`).
        if self.bots.contains_key(&target_low) {
            let sender_low = sender_guid.counter();
            let text = request.text.clone();
            self.route_bot_whisper(sender_low, target_low, &text);
        }
    }

    /// `MasterPlayer::Whisper` packet pair: the whisper to
    /// the receiver, then the inform echo to the sender,
    /// both forced to universal language.
    fn deliver_whisper(
        &mut self,
        sender_id: SessionId,
        target_session: SessionId,
        guids: (ObjectGuid, ObjectGuid),
        tags: (u8, u8),
        text: &str,
    ) {
        let (sender_guid, target_guid) = guids;
        let (sender_tag, target_tag) = tags;
        self.reply_packet(
            target_session,
            build_chat_packet(
                chat_msg::WHISPER,
                text,
                language::UNIVERSAL,
                sender_tag,
                sender_guid,
            ),
        );
        self.reply_packet(
            sender_id,
            build_chat_packet(
                chat_msg::WHISPER_INFORM,
                text,
                language::UNIVERSAL,
                target_tag,
                target_guid,
            ),
        );
    }

    /// AFK/DND toggles over the single chat-tag state, minus
    /// the AFK in-combat guard. A message updates the
    /// stored reply without
    /// untoggling; an empty message toggles.
    fn on_afk_dnd(&mut self, id: SessionId, afk: bool, text: &str) {
        let Some(entry) = self.sessions.get_mut(&id) else {
            return;
        };
        let tag = if afk { 1 } else { 2 };
        let is_set = entry.chat_tag == tag;
        if !text.is_empty() || !is_set {
            if afk {
                text.clone_into(&mut entry.afk_msg);
            } else {
                text.clone_into(&mut entry.dnd_msg);
            }
        }
        if text.is_empty() || !is_set {
            entry.chat_tag = if entry.chat_tag == tag { 0 } else { tag };
        }
    }

    /// The team's channel manager.
    fn channel_mgr(&self, team: mangos_entities::unit::Team) -> Option<&ChannelMgr> {
        use mangos_entities::unit::Team;
        if self.config.allow_two_side_interaction_channel {
            return Some(&self.channels_alliance);
        }
        match team {
            Team::Alliance => Some(&self.channels_alliance),
            Team::Horde => Some(&self.channels_horde),
            Team::None => None,
        }
    }

    pub(super) fn channel_mgr_mut(
        &mut self,
        team: mangos_entities::unit::Team,
    ) -> Option<&mut ChannelMgr> {
        use mangos_entities::unit::Team;
        if self.config.allow_two_side_interaction_channel {
            return Some(&mut self.channels_alliance);
        }
        match team {
            Team::Alliance => Some(&mut self.channels_alliance),
            Team::Horde => Some(&mut self.channels_horde),
            Team::None => None,
        }
    }

    /// The channel view of the session's player, plus
    /// level/guild/team for handler gates.
    fn channel_actor_for(
        &self,
        id: SessionId,
    ) -> Option<(ChannelActor, u32, u32, mangos_entities::unit::Team)> {
        let (map_id, guid) = self.player_map_guid(id)?;
        let entry = self.sessions.get(&id)?;
        let player = self.maps.get(&map_id)?.player(guid)?;
        let actor = ChannelActor {
            guid_low: guid.counter(),
            security: entry.auth.security,
            team_id: self.team_id_for_race(player.unit.race()),
        };
        Some((actor, player.unit.level(), player.guild_id, player.team))
    }

    /// The channel view of an online player by guid low
    /// (moderation targets).
    fn channel_actor_by_guid_low(&self, guid_low: u32) -> Option<ChannelActor> {
        let session_id = *self.player_session.get(&guid_low)?;
        let (actor, ..) = self.channel_actor_for(session_id)?;
        Some(actor)
    }

    /// Online target resolution by normalized name
    /// (`sObjectMgr.GetPlayer(name)`).
    fn channel_target_by_name(&self, normalized_name: &str) -> Option<ChannelActor> {
        let (guid_low, ..) = self.find_online_player_by_name(normalized_name)?;
        self.channel_actor_by_guid_low(guid_low)
    }

    /// Social ignore check for a recipient.
    pub(super) fn player_ignores(&self, who_low: u32, source_low: u32) -> bool {
        let Some(map) = self
            .player_map
            .get(&who_low)
            .and_then(|mid| self.maps.get(mid))
        else {
            return false;
        };
        let guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, who_low);
        map.player(guid).is_some_and(|player| {
            crate::social::has_flag(
                &player.deferred.social,
                source_low,
                crate::social::SOCIAL_FLAG_IGNORED,
            )
        })
    }

    /// Deliver `Channel` output packets (`SendToOne` /
    /// `SendToAll` with the recipient ignore filter).
    pub(super) fn deliver_channel_outs(&mut self, outs: Vec<ChannelOut>) {
        for out in outs {
            match out {
                ChannelOut::ToOne { guid_low, packet } => {
                    if let Some(session_id) = self.player_session.get(&guid_low).copied() {
                        self.reply_packet(session_id, packet);
                    }
                }
                ChannelOut::ToAll {
                    recipients,
                    packet,
                    ignore_source,
                } => {
                    for guid_low in recipients {
                        if let Some(source) = ignore_source
                            && self.player_ignores(guid_low, source)
                        {
                            continue;
                        }
                        if let Some(session_id) = self.player_session.get(&guid_low).copied() {
                            self.reply_packet(session_id, packet.clone());
                        }
                    }
                }
            }
        }
    }

    /// Channel not-found behavior: not-member notify with the raw name.
    fn channel_not_found(&mut self, id: SessionId, name: &str) {
        self.reply_packet(id, not_on_packet(name));
    }

    /// Run `op` on an existing channel, delivering its
    /// output; missing channel answers not-member.
    fn with_channel(
        &mut self,
        id: SessionId,
        team: mangos_entities::unit::Team,
        name: &str,
        op: impl FnOnce(&mut crate::channels::Channel) -> Vec<ChannelOut>,
    ) {
        let Some(outs) = self
            .channel_mgr_mut(team)
            .and_then(|mgr| mgr.get_channel(name).map(op))
        else {
            self.channel_not_found(id, name);
            return;
        };
        self.deliver_channel_outs(outs);
    }

    /// Channel packets: join, leave, list, and the
    /// moderation family.
    pub(super) fn on_channel_packet(&mut self, id: SessionId, opcode: u16, packet: &WorldPacket) {
        let Some((actor, level, guild_id, team)) = self.channel_actor_for(id) else {
            return;
        };
        let mut reader = packet.reader();
        let channelname = reader.read_cstring();
        let second = reader.read_cstring();
        match opcode {
            opcode_id::CMSG_JOIN_CHANNEL => {
                self.on_join_channel(id, actor, guild_id, team, &channelname, &second);
            }
            opcode_id::CMSG_LEAVE_CHANNEL => {
                if channelname.is_empty() {
                    return;
                }
                self.on_leave_channel(id, actor, team, &channelname);
            }
            opcode_id::CMSG_CHANNEL_LIST => {
                let viewer_security = actor.security;
                let visible: std::collections::HashSet<u32> = self
                    .channel_mgr(team)
                    .map(|mgr| mgr.member_guids(&channelname))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|low| {
                        self.channel_actor_by_guid_low(*low).is_some_and(|member| {
                            viewer_security > security::PLAYER
                                || member.security <= self.config.gm_level_in_who_list
                        })
                    })
                    .collect();
                self.with_channel(id, team, &channelname, |channel| {
                    channel.list(actor, &|g| visible.contains(&g))
                });
            }
            opcode_id::CMSG_CHANNEL_PASSWORD => {
                self.with_channel(id, team, &channelname, |channel| {
                    channel.password(actor, &second)
                });
            }
            opcode_id::CMSG_CHANNEL_OWNER => {
                let owner_name = self.channel_owner_name(team, &channelname);
                let Some(outs) = self.channel_mgr(team).and_then(|mgr| {
                    mgr.channel(&channelname)
                        .map(|channel| channel.send_who_owner(actor, owner_name.as_deref()))
                }) else {
                    return self.channel_not_found(id, &channelname);
                };
                self.deliver_channel_outs(outs);
            }
            opcode_id::CMSG_CHANNEL_ANNOUNCEMENTS => {
                self.with_channel(id, team, &channelname, |channel| {
                    channel.toggle_announce(actor)
                });
            }
            opcode_id::CMSG_CHANNEL_MODERATE => {
                self.with_channel(id, team, &channelname, |channel| {
                    channel.toggle_moderate(actor)
                });
            }
            _ => self.on_channel_target_packet(
                id,
                opcode,
                (actor, level, team),
                &channelname,
                &second,
            ),
        }
    }

    /// Online name of a channel's owner guid
    /// (`GetPlayerNameByGUID`, online arm).
    fn channel_owner_name(
        &self,
        team: mangos_entities::unit::Team,
        channelname: &str,
    ) -> Option<String> {
        let owner_low = self.channel_mgr(team)?.channel(channelname)?.owner_guid()?;
        let map = self
            .player_map
            .get(&owner_low)
            .and_then(|mid| self.maps.get(mid))?;
        let guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, owner_low);
        map.player(guid)
            .map(|player| player.unit.world.name.clone())
    }

    /// Targeted channel opcodes (owner/moderator/mute/
    /// invite/kick/ban/unban).
    fn on_channel_target_packet(
        &mut self,
        id: SessionId,
        opcode: u16,
        who: (ChannelActor, u32, mangos_entities::unit::Team),
        channelname: &str,
        raw_target: &str,
    ) {
        let (actor, level, team) = who;
        let Some(target_name) = normalize_player_name(raw_target) else {
            return;
        };
        if opcode == opcode_id::CMSG_CHANNEL_INVITE && level < self.config.channel_invite_min_level
        {
            return;
        }
        let target = self.channel_target_by_name(&target_name);
        let two_side = self.config.allow_two_side_interaction_channel;
        let target_ignores =
            target.is_some_and(|t| self.player_ignores(t.guid_low, actor.guid_low));
        let Some(mgr) = self.channel_mgr_mut(team) else {
            return;
        };
        let Some(channel) = mgr.get_channel(channelname) else {
            self.channel_not_found(id, channelname);
            return;
        };
        let outs = match opcode {
            opcode_id::CMSG_CHANNEL_SET_OWNER => {
                channel.set_owner_named(actor, target, &target_name, two_side)
            }
            opcode_id::CMSG_CHANNEL_MODERATOR => {
                channel.set_mode(actor, target, &target_name, true, true, two_side)
            }
            opcode_id::CMSG_CHANNEL_UNMODERATOR => {
                channel.set_mode(actor, target, &target_name, true, false, two_side)
            }
            opcode_id::CMSG_CHANNEL_MUTE => {
                channel.set_mode(actor, target, &target_name, false, true, two_side)
            }
            opcode_id::CMSG_CHANNEL_UNMUTE => {
                channel.set_mode(actor, target, &target_name, false, false, two_side)
            }
            opcode_id::CMSG_CHANNEL_INVITE => {
                channel.invite(actor, target, &target_name, two_side, target_ignores)
            }
            opcode_id::CMSG_CHANNEL_KICK => channel.kick_or_ban(actor, target, &target_name, false),
            opcode_id::CMSG_CHANNEL_BAN => channel.kick_or_ban(actor, target, &target_name, true),
            opcode_id::CMSG_CHANNEL_UNBAN => channel.unban(actor, target, &target_name),
            _ => return,
        };
        self.deliver_channel_outs(outs);
    }

    /// Join-channel handler (+ GM opposite-faction mirror join).
    fn on_join_channel(
        &mut self,
        id: SessionId,
        actor: ChannelActor,
        guild_id: u32,
        team: mangos_entities::unit::Team,
        channelname: &str,
        password: &str,
    ) {
        use mangos_entities::unit::Team;
        let first = channelname.as_bytes().first().copied();
        if first.is_none_or(|b| b <= 127 && !b.is_ascii_alphabetic()) {
            let mut writer = mangos_protocol::buffer::PacketWriter::new();
            writer.write_u8(notify::INVALID_NAME);
            writer.write_cstring(channelname);
            let mut packet = WorldPacket::new(opcode_id::SMSG_CHANNEL_NOTIFY);
            packet.take_writer(writer);
            self.reply_packet(id, packet);
            return;
        }
        let silently = self.config.channel_silently_gm_join;
        let stores = Arc::clone(&self.deps.world_stores);
        let mut outs = Vec::new();
        if let Some(mgr) = self.channel_mgr_mut(team) {
            outs = mgr
                .get_join_channel(channelname, &stores.chat_channels)
                .join(actor, guild_id, password, silently);
        }
        self.deliver_channel_outs(outs);
        if actor.security > security::PLAYER && self.config.gm_join_opposite_faction_channels {
            let other = match team {
                Team::Alliance => Team::Horde,
                Team::Horde => Team::Alliance,
                Team::None => Team::None,
            };
            if let Some(mgr) = self.channel_mgr_mut(other) {
                let channel = mgr.get_join_channel(channelname, &stores.chat_channels);
                if channel.security_level() == 0 {
                    let outs = channel.join(actor, guild_id, password, silently);
                    self.deliver_channel_outs(outs);
                }
            }
        }
    }

    /// Leave-channel handler (+ GM mirror leave).
    fn on_leave_channel(
        &mut self,
        id: SessionId,
        actor: ChannelActor,
        team: mangos_entities::unit::Team,
        channelname: &str,
    ) {
        use mangos_entities::unit::Team;
        let silently = self.config.channel_silently_gm_join;
        let leave_one = |world: &mut Self, which: Team| {
            let outs = world.channel_mgr_mut(which).and_then(|mgr| {
                mgr.get_channel(channelname)
                    .map(|channel| channel.leave(actor, true, silently))
            });
            let Some(outs) = outs else {
                world.channel_not_found(id, channelname);
                if let Some(mgr) = world.channel_mgr_mut(which) {
                    mgr.left_channel(channelname);
                }
                return;
            };
            world.deliver_channel_outs(outs);
            if let Some(mgr) = world.channel_mgr_mut(which) {
                mgr.left_channel(channelname);
            }
        };
        // (borrow-friendly two-step: closure over &mut self)
        leave_one(self, team);
        if actor.security > security::PLAYER && self.config.gm_join_opposite_faction_channels {
            let other = match team {
                Team::Alliance => Team::Horde,
                Team::Horde => Team::Alliance,
                Team::None => Team::None,
            };
            leave_one(self, other);
        }
    }

    /// Channel-message apply arm: level restriction, then
    /// channel say. The antispam/trial/cooldown family is not
    /// handled yet (see `chat.rs`); account max level is
    /// approximated by the player level for the vanish-level
    /// arm.
    fn on_channel_say(
        &mut self,
        id: SessionId,
        chat_tag: u8,
        request: &crate::chat::ChatRequest,
        lang: u32,
    ) {
        let Some((actor, level, _guild_id, team)) = self.channel_actor_for(id) else {
            return;
        };
        let min_level = self.config.world_chan_min_level;
        let two_side = self.config.allow_two_side_interaction_channel;
        let Some(mgr) = self.channel_mgr_mut(team) else {
            return;
        };
        let Some(channel) = mgr.get_channel(&request.target) else {
            self.channel_not_found(id, &request.target);
            return;
        };
        if channel.is_level_restricted() && level < min_level {
            self.reply_packet(
                id,
                build_chat_packet(
                    chat_msg::SYSTEM,
                    "You cannot use this channel yet.",
                    language::UNIVERSAL,
                    0,
                    ObjectGuid::default(),
                ),
            );
            return;
        }
        let outs = channel.say(actor, &request.text, lang, chat_tag, 0, two_side);
        self.deliver_channel_outs(outs);
    }
}

/// `secsToTimeString` (`Util.cpp:227`, long form):
/// `3 Days 2 Hours 1 Minute 5 Seconds.` — the muted remainder
/// the wait notice carries.
fn secs_to_time_string(total: u64) -> String {
    use std::fmt::Write as _;
    const MINUTE: u64 = 60;
    const HOUR: u64 = 3_600;
    const DAY: u64 = 86_400;
    let secs = total % MINUTE;
    let minutes = total % HOUR / MINUTE;
    let hours = total % DAY / HOUR;
    let days = total / DAY;
    let mut out = String::new();
    if days != 0 {
        let _ = write!(out, "{} Day{} ", days, if days == 1 { "" } else { "s" });
    }
    if hours != 0 {
        let _ = write!(out, "{} Hour{} ", hours, if hours == 1 { "" } else { "s" });
    }
    if minutes != 0 {
        let _ = write!(
            out,
            "{} Minute{} ",
            minutes,
            if minutes == 1 { "" } else { "s" }
        );
    }
    if secs != 0 || (days == 0 && hours == 0 && minutes == 0) {
        let _ = write!(out, "{} Second{}.", secs, if secs == 1 { "" } else { "s" });
    }
    out
}
