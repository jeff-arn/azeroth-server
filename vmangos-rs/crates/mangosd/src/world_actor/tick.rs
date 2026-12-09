//! World tick sequencing shell (50 ms fan-out + lane drivers).
//! `impl World` blocks, same owner; order and cadences preserved.
//! Stays with its owner: `update_bots` internals (C4 borrow),
//! bot bodies, `Map::tick`, anticheat verdict/policy, shared core.

#[allow(clippy::wildcard_imports)]
use super::*;
use mangos_protocol::opcodes::opcode_meta;

impl World {
    pub(super) async fn run(mut self, mut rx: mpsc::Receiver<WorldMessage>) {
        // `World::SetInitialWorldSettings` retention sweep.
        self.delete_old_characters();
        self.load_persisted_corpses();
        let mut tick = tokio::time::interval(WORLD_TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                message = rx.recv() => {
                    if let Some(message) = message {
                        self.handle(message);
                    } else {
                        self.save_all_players();
                        break;
                    }
                }
                _ = tick.tick() => {
                    self.health.stamp_tick();
                    self.update_sessions();
                    self.update_auctions();
                    self.update_ah_bot(false);
                    self.update_bots();
                    self.update_maps();
                    self.update_wnl_threat();
                    self.update_wnl_vs();
                    self.update_wnl_casts();
                    self.update_player_saves();
                    self.check_honor_maintenance_day();
                    self.check_game_events();
                }
            }
        }
    }
    /// `AuctionHouseMgr::Update`: IP-lock aging and
    /// expiry settlement, per house object.
    /// `AuctionHouseBotMgr::Update`.
    pub(super) fn update_ah_bot(&mut self, force: bool) {
        use mangos_spells::SpellRng as _;
        if !self.ah_bot.loaded {
            return;
        }
        if !(self.ah_bot.config.enable || force) {
            return;
        }
        if !self.ah_bot.ready() {
            if force {
                self.log.out(
                    Level::Error,
                    "AHBot::Update() : No items or sellers configured.",
                );
            }
            return;
        }
        let Some((house, house_index)) = self.ah_bot_house else {
            self.log.out(
                Level::Error,
                &format!(
                    "AHBot::Update() : No auction house for faction {}.",
                    self.ah_bot.config.ah_fid
                ),
            );
            return;
        };
        let now = unix_now_i64();
        let mut rng = WorldRng::from_entropy();
        let mut pick = |lo: u32, hi: u32| {
            #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
            {
                rng.irand(lo as i32, hi as i32) as u32
            }
        };
        if self.ah_bot.needs_refresh(now, force) {
            self.log
                .out(Level::Minimal, "AHBot: Performing full AH refresh...");
            self.ah_bot_wipe(house_index);
            self.ah_bot_populate(house, house_index, &mut pick);
            self.ah_bot.mark_refreshed(now);
            if let Err(e) = self.deps.ah_bot.save_refresh_time(now) {
                self.log
                    .out(Level::Error, &format!("ahbot state save failed: {e}"));
            }
            self.log.out(
                Level::Minimal,
                &format!(
                    "AHBot: Refresh complete. AH now has {} listings.",
                    self.auction_houses[house_index].len()
                ),
            );
        } else {
            let current = u32::try_from(self.auction_houses[house_index].len()).unwrap_or(u32::MAX);
            if self.ah_bot.needs_restock(current) {
                self.log.out(
                    Level::Minimal,
                    &format!(
                        "AHBot: Restocking {} items (current: {current}, target: {}).",
                        self.ah_bot.config.item_count - current,
                        self.ah_bot.config.item_count
                    ),
                );
                self.ah_bot_populate(house, house_index, &mut pick);
            }
        }
        if self.ah_bot.buyer_due(now) {
            self.ah_bot_buyers(house_index, &mut pick);
            self.ah_bot.mark_buyer_run(now);
        }
    }
    fn update_auctions(&mut self) {
        if self
            .auction_houses
            .iter()
            .all(std::collections::BTreeMap::is_empty)
        {
            return;
        }
        let now = unix_now_i64();
        for house_index in 0..self.auction_houses.len() {
            let expired: Vec<crate::auction::AuctionEntry> = {
                let house = &mut self.auction_houses[house_index];
                for entry in house.values_mut() {
                    if entry.deposit_time + crate::auction::IP_LOCK_SECS < now {
                        entry.locked_ip.clear();
                    }
                }
                house
                    .values()
                    .filter(|entry| now > entry.expire_time)
                    .cloned()
                    .collect()
            };
            for entry in expired {
                if entry.bidder == 0 {
                    self.send_auction_expired_mail(&entry);
                } else {
                    self.send_auction_successful_mail(&entry);
                    self.send_auction_won_mail(&entry);
                }
                if let Err(e) = self.deps.auction.delete_auction(entry.id) {
                    self.log
                        .out(Level::Error, &format!("auction delete failed: {e}"));
                }
                self.auction_items.remove(&entry.item_guid_low);
                self.auction_houses[house_index].remove(&entry.id);
            }
        }
    }
    /// Honor-maintenance check: on reaching the next maintenance
    /// day, set the marker (the recompute itself runs at next
    /// boot). Gated to a minute cadence.
    ///
    /// Recorded deviation S19g: marker + log only, no shutdown scheduling;
    /// no shutdown service exists yet (`AutoHonorRestart` in `mangosd.conf`
    /// only), so the operator restarts manually.
    fn check_honor_maintenance_day(&mut self) {
        if self.honor_marker_set {
            return;
        }
        let now = Instant::now();
        if self
            .honor_last_check
            .is_some_and(|t| now.duration_since(t) < Duration::from_secs(60))
        {
            return;
        }
        self.honor_last_check = Some(now);
        let day = mangos_db::honor::game_day(
            unix_now(),
            i64::from(self.config.time_zone_offset_hours) * 3600,
        );
        if day < self.honor_next_day {
            return;
        }
        match self.deps.honor_marker.set_honor_maintenance_marker(true) {
            Ok(()) => {
                self.honor_marker_set = true;
                self.log.out(
                    Level::Basic,
                    "[MAINTENANCE] Honor maintenance needed: marker set,                      maintenance will run at next restart.",
                );
                if self.config.auto_honor_restart {
                    self.log.out(
                        Level::Basic,
                        "[MAINTENANCE] AutoHonorRestart is on; automatic                          restart scheduling is not modeled — restart the                          server to run honor maintenance.",
                    );
                }
            }
            Err(e) => self.log.out(
                Level::Error,
                &format!("[MAINTENANCE] failed to set honor marker: {e}"),
            ),
        }
    }
    /// Game-event update driver: first call initializes (the
    /// shutdown set was read and the table truncated at boot);
    /// afterwards the own next-check delay schedules
    /// re-evaluation. Recorded deviation S19g: schedule events only, no
    /// hardcoded content and no event mails; hardcoded rows are skipped and
    /// the `game_event_mail` table is empty in the world-content database
    /// this server runs.
    fn check_game_events(&mut self) {
        if self.game_events_initialized
            && self
                .game_events_next_check
                .is_some_and(|next| Instant::now() < next)
        {
            return;
        }
        self.update_game_events();
    }

    fn update_game_events(&mut self) {
        use mangos_world_data::game_events::{is_event_active_at, next_check_delay};
        let now_unix = unix_now();
        let events = &self.deps.world_stores.game_events;
        let mut now_active: HashSet<u16> = HashSet::new();
        for (id, data) in events.entries() {
            if data.disabled || data.hardcoded {
                continue;
            }
            if is_event_active_at(data, now_unix) {
                now_active.insert(id);
            }
        }
        let delay = next_check_delay(events, now_unix);
        self.game_events_next_check = Some(Instant::now() + Duration::from_secs(delay + 1));
        self.log.out(
            Level::Basic,
            &format!("Next game event check in {} seconds.", delay + 1),
        );
        let started: Vec<u16> = now_active
            .difference(&self.game_events_active)
            .copied()
            .collect();
        let ended: Vec<u16> = self
            .game_events_active
            .difference(&now_active)
            .copied()
            .collect();
        self.game_events_initialized = true;
        if started.is_empty() && ended.is_empty() {
            return;
        }
        let describe = |ids: &[u16]| -> Vec<(u16, String)> {
            ids.iter()
                .map(|id| {
                    (
                        *id,
                        events
                            .get(*id)
                            .map(|d| d.description.clone())
                            .unwrap_or_default(),
                    )
                })
                .collect()
        };
        let started = describe(&started);
        let ended = describe(&ended);
        self.game_events_active = now_active;
        for (id, description) in &started {
            if let Err(e) = self.deps.game_event_status.game_event_started(*id) {
                self.log.out(
                    Level::Error,
                    &format!("game_event_status insert for {id} failed: {e}"),
                );
            }
            // `resume` (was active at shutdown) only suppresses
            // event mails; mails are unmodeled (empty table).
            let _resume = self.game_events_shutdown.contains(id);
            if self.config.event_announce {
                if let Some(text) = self.bg_format_lang(4, &[description]) {
                    self.bg_send_world_text(&text);
                }
            }
            self.log.out(
                Level::Basic,
                &format!("GameEvent {id} \"{description}\" started."),
            );
        }
        for (id, description) in &ended {
            if let Err(e) = self.deps.game_event_status.game_event_ended(*id) {
                self.log.out(
                    Level::Error,
                    &format!("game_event_status delete for {id} failed: {e}"),
                );
            }
            self.log.out(
                Level::Basic,
                &format!("GameEvent {id} \"{description}\" removed."),
            );
        }
        let active = self.game_events_active.clone();
        for map in self.maps.values_mut() {
            map.set_active_game_events(active.clone(), &self.deps.respawn_times);
        }
    }
    fn update_player_saves(&mut self) {
        let now = Instant::now();
        let players: Vec<(SessionId, u32, bool)> = self
            .sessions
            .iter()
            .filter_map(|(id, entry)| {
                entry.player_guid.map(|guid_low| {
                    (
                        *id,
                        guid_low,
                        entry.next_player_save.is_some_and(|next| next <= now),
                    )
                })
            })
            .collect();
        for (_id, guid_low, due) in players {
            self.advance_played_time(guid_low);
            if due {
                self.save_player(guid_low, true, false);
            }
        }
    }
    /// Map ticks with real elapsed diff (tick contract).
    fn update_maps(&mut self) {
        // `BattleGroundMgr::Update` (World::Update order:
        // manager before map updates).
        self.bg_update_manager();
        let now = Instant::now();
        let diff = u32::try_from(now.saturating_duration_since(self.last_tick).as_millis())
            .unwrap_or(u32::MAX);
        self.last_tick = now;
        let now_ms = self.server_ms();
        let now_unix = unix_now();
        for map in self.maps.values_mut() {
            map.tick(diff, now_ms, now_unix);
        }
        self.drain_map_events();
    }
    #[allow(clippy::too_many_lines)] // session pump: dispatch + periodic work
    fn update_sessions(&mut self) {
        self.anticheat_tick();
        // Undelivered-mail due notices
        // (`MasterPlayer::Update`).
        let now_unix = unix_now_i64();
        let due: Vec<SessionId> = self
            .sessions
            .iter_mut()
            .filter_map(|(id, entry)| {
                (entry.player_guid.is_some() && entry.mail_tracker.poll_delivery(now_unix))
                    .then_some(*id)
            })
            .collect();
        for id in due {
            self.reply_packet(id, received_mail_packet());
        }
        let now = Instant::now();
        let idle_limit = self.config.character_screen_max_idle_secs;
        let mut kicked: Vec<SessionId> = Vec::new();
        let mut enum_requests: Vec<u32> = Vec::new();
        let mut create_requests: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut delete_requests: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut rename_requests: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut login_requests: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut query_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut social_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut who_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut chat_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut channel_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut group_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut guild_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut mail_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut ticket_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut trade_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut auction_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut account_data_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut tutorial_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut movement_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut ack_packets: Vec<(SessionId, WorldPacket, AckKind)> = Vec::new();
        let mut cast_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut use_item_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut cancel_cast_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut cancel_channel_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut cancel_aura_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut attack_swing_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut attack_stop_packets: Vec<SessionId> = Vec::new();
        let mut set_selection_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut action_button_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut death_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut item_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut vendor_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut loot_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut emote_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut text_emote_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut gameobj_use_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut areatrigger_packets: Vec<(SessionId, WorldPacket)> = Vec::new();
        let mut worldport_packets: Vec<SessionId> = Vec::new();
        let mut logout_requests: Vec<SessionId> = Vec::new();
        // S18 audited-opcode arm: every other admitted opcode lands here
        // (see `on_stub_packet` for the per-opcode disposition).
        let mut stub_packets: Vec<(SessionId, WorldPacket)> = Vec::new();

        for (id, entry) in &mut self.sessions {
            if idle_limit > 0
                && now.saturating_duration_since(entry.created)
                    >= Duration::from_secs(u64::from(idle_limit))
            {
                self.log.out(
                    Level::Debug,
                    &format!(
                        "SESSION: Kicking session [{}] from character selection",
                        entry.remote_ip
                    ),
                );
                kicked.push(*id);
                continue;
            }
            if entry.queue.is_empty() {
                continue;
            }
            entry.core.begin_update();
            while let Some(packet) = entry.queue.pop_front() {
                let opcode = packet.opcode();
                let Some(meta) = opcode_meta(opcode) else {
                    continue; // socket layer already rejects >= 828
                };
                match entry.core.process(meta, opcode) {
                    Dispatch::Execute if opcode == opcode::CMSG_CHAR_ENUM => {
                        enum_requests.push(entry.account_id);
                    }
                    Dispatch::Execute if opcode == opcode_id::CMSG_CHAR_CREATE => {
                        create_requests.push((*id, packet));
                    }
                    Dispatch::Execute if opcode == opcode_id::CMSG_CHAR_DELETE => {
                        delete_requests.push((*id, packet));
                    }
                    Dispatch::Execute if opcode == opcode_id::CMSG_CHAR_RENAME => {
                        rename_requests.push((*id, packet));
                    }
                    Dispatch::Execute if opcode == opcode::CMSG_PLAYER_LOGIN => {
                        login_requests.push((*id, packet));
                    }
                    Dispatch::Execute if opcode == opcode::CMSG_LOGOUT_REQUEST => {
                        logout_requests.push(*id);
                    }
                    Dispatch::Execute if opcode == opcode_id::CMSG_REQUEST_ACCOUNT_DATA => {
                        account_data_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_TUTORIAL_FLAG
                                | opcode_id::CMSG_TUTORIAL_CLEAR
                                | opcode_id::CMSG_TUTORIAL_RESET
                        ) =>
                    {
                        tutorial_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_CREATURE_QUERY
                                | opcode_id::CMSG_GAMEOBJECT_QUERY
                                | opcode_id::CMSG_ITEM_QUERY_SINGLE
                                | opcode_id::CMSG_NAME_QUERY
                                | opcode_id::CMSG_NPC_TEXT_QUERY
                                | opcode_id::MSG_CORPSE_QUERY
                                | opcode_id::CMSG_QUERY_TIME
                                | opcode_id::CMSG_PAGE_TEXT_QUERY
                                | opcode_id::CMSG_ITEM_NAME_QUERY
                        ) =>
                    {
                        query_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_ADD_FRIEND
                                | opcode_id::CMSG_DEL_FRIEND
                                | opcode_id::CMSG_ADD_IGNORE
                                | opcode_id::CMSG_DEL_IGNORE
                                | opcode_id::CMSG_FRIEND_LIST
                        ) =>
                    {
                        social_packets.push((*id, packet));
                    }
                    Dispatch::Execute if opcode == opcode_id::CMSG_WHO => {
                        who_packets.push((*id, packet));
                    }
                    Dispatch::Execute if opcode == opcode_id::CMSG_MESSAGECHAT => {
                        chat_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_JOIN_CHANNEL
                                | opcode_id::CMSG_LEAVE_CHANNEL
                                | opcode_id::CMSG_CHANNEL_LIST
                                | opcode_id::CMSG_CHANNEL_PASSWORD
                                | opcode_id::CMSG_CHANNEL_SET_OWNER
                                | opcode_id::CMSG_CHANNEL_OWNER
                                | opcode_id::CMSG_CHANNEL_MODERATOR
                                | opcode_id::CMSG_CHANNEL_UNMODERATOR
                                | opcode_id::CMSG_CHANNEL_MUTE
                                | opcode_id::CMSG_CHANNEL_UNMUTE
                                | opcode_id::CMSG_CHANNEL_INVITE
                                | opcode_id::CMSG_CHANNEL_KICK
                                | opcode_id::CMSG_CHANNEL_BAN
                                | opcode_id::CMSG_CHANNEL_UNBAN
                                | opcode_id::CMSG_CHANNEL_ANNOUNCEMENTS
                                | opcode_id::CMSG_CHANNEL_MODERATE
                        ) =>
                    {
                        channel_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_GUILD_QUERY
                                | opcode_id::CMSG_GUILD_CREATE
                                | opcode_id::CMSG_GUILD_INVITE
                                | opcode_id::CMSG_GUILD_ACCEPT
                                | opcode_id::CMSG_GUILD_DECLINE
                                | opcode_id::CMSG_GUILD_INFO
                                | opcode_id::CMSG_GUILD_ROSTER
                                | opcode_id::CMSG_GUILD_PROMOTE
                                | opcode_id::CMSG_GUILD_DEMOTE
                                | opcode_id::CMSG_GUILD_LEAVE
                                | opcode_id::CMSG_GUILD_REMOVE
                                | opcode_id::CMSG_GUILD_DISBAND
                                | opcode_id::CMSG_GUILD_LEADER
                                | opcode_id::CMSG_GUILD_MOTD
                                | opcode_id::CMSG_GUILD_SET_PUBLIC_NOTE
                                | opcode_id::CMSG_GUILD_SET_OFFICER_NOTE
                                | opcode_id::CMSG_GUILD_RANK
                                | opcode_id::CMSG_GUILD_ADD_RANK
                                | opcode_id::CMSG_GUILD_DEL_RANK
                                | opcode_id::CMSG_GUILD_INFO_TEXT
                                | opcode_id::MSG_SAVE_GUILD_EMBLEM
                                | opcode_id::CMSG_PETITION_SHOWLIST
                                | opcode_id::CMSG_PETITION_BUY
                                | opcode_id::CMSG_PETITION_SHOW_SIGNATURES
                                | opcode_id::CMSG_PETITION_QUERY
                                | opcode_id::MSG_PETITION_RENAME
                                | opcode_id::CMSG_PETITION_SIGN
                                | opcode_id::MSG_PETITION_DECLINE
                                | opcode_id::CMSG_OFFER_PETITION
                                | opcode_id::CMSG_TURN_IN_PETITION
                                | opcode_id::CMSG_QUESTGIVER_STATUS_QUERY
                                | opcode_id::CMSG_GOSSIP_HELLO
                                | opcode_id::CMSG_GOSSIP_SELECT_OPTION
                                | opcode_id::CMSG_QUESTGIVER_HELLO
                                | opcode_id::CMSG_QUESTGIVER_QUERY_QUEST
                                | opcode_id::CMSG_QUEST_QUERY
                                | opcode_id::CMSG_QUESTGIVER_ACCEPT_QUEST
                                | opcode_id::CMSG_QUESTGIVER_COMPLETE_QUEST
                                | opcode_id::CMSG_QUESTGIVER_REQUEST_REWARD
                                | opcode_id::CMSG_QUESTGIVER_CHOOSE_REWARD
                                | opcode_id::CMSG_QUESTLOG_REMOVE_QUEST
                                | opcode_id::CMSG_QUESTLOG_SWAP_QUEST
                                | opcode_id::CMSG_PUSHQUESTTOPARTY
                                | opcode_id::CMSG_QUEST_CONFIRM_ACCEPT
                                | opcode_id::MSG_QUEST_PUSH_RESULT
                                | opcode_id::CMSG_PET_ACTION
                                | opcode_id::CMSG_PET_ABANDON
                                | opcode_id::CMSG_PET_RENAME
                                | opcode_id::CMSG_PET_NAME_QUERY
                                | opcode_id::CMSG_PET_SET_ACTION
                                | opcode_id::CMSG_PET_CAST_SPELL
                                | opcode_id::CMSG_PET_STOP_ATTACK
                                | opcode_id::CMSG_PET_SPELL_AUTOCAST
                                | opcode_id::CMSG_PET_CANCEL_AURA
                        ) =>
                    {
                        guild_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_GROUP_INVITE
                                | opcode_id::CMSG_GROUP_ACCEPT
                                | opcode_id::CMSG_GROUP_DECLINE
                                | opcode_id::CMSG_GROUP_UNINVITE
                                | opcode_id::CMSG_GROUP_UNINVITE_GUID
                                | opcode_id::CMSG_GROUP_SET_LEADER
                                | opcode_id::CMSG_GROUP_DISBAND
                                | opcode_id::CMSG_LOOT_METHOD
                                | opcode_id::CMSG_LOOT_ROLL
                                | opcode_id::CMSG_GROUP_RAID_CONVERT
                                | opcode_id::CMSG_GROUP_CHANGE_SUB_GROUP
                                | opcode_id::CMSG_GROUP_SWAP_SUB_GROUP
                                | opcode_id::CMSG_GROUP_ASSISTANT_LEADER
                                | opcode_id::MSG_RAID_TARGET_UPDATE
                                | opcode_id::MSG_RAID_READY_CHECK
                                | opcode_id::MSG_MINIMAP_PING
                                | opcode_id::MSG_RANDOM_ROLL
                                | opcode_id::CMSG_REQUEST_PARTY_MEMBER_STATS
                        ) =>
                    {
                        group_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_SEND_MAIL
                                | opcode_id::CMSG_GET_MAIL_LIST
                                | opcode_id::CMSG_ITEM_TEXT_QUERY
                                | opcode_id::CMSG_MAIL_TAKE_MONEY
                                | opcode_id::CMSG_MAIL_TAKE_ITEM
                                | opcode_id::CMSG_MAIL_MARK_AS_READ
                                | opcode_id::CMSG_MAIL_RETURN_TO_SENDER
                                | opcode_id::CMSG_MAIL_DELETE
                                | opcode_id::CMSG_MAIL_CREATE_TEXT_ITEM
                                | opcode_id::MSG_QUERY_NEXT_MAIL_TIME
                        ) =>
                    {
                        mail_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_GMTICKET_CREATE
                                | opcode_id::CMSG_GMTICKET_UPDATETEXT
                                | opcode_id::CMSG_GMTICKET_GETTICKET
                                | opcode_id::CMSG_GMTICKET_DELETETICKET
                                | opcode_id::CMSG_GMTICKET_SYSTEMSTATUS
                                | opcode_id::CMSG_GMSURVEY_SUBMIT
                        ) =>
                    {
                        ticket_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_INITIATE_TRADE
                                | opcode_id::CMSG_BEGIN_TRADE
                                | opcode_id::CMSG_BUSY_TRADE
                                | opcode_id::CMSG_IGNORE_TRADE
                                | opcode_id::CMSG_ACCEPT_TRADE
                                | opcode_id::CMSG_UNACCEPT_TRADE
                                | opcode_id::CMSG_CANCEL_TRADE
                                | opcode_id::CMSG_SET_TRADE_ITEM
                                | opcode_id::CMSG_CLEAR_TRADE_ITEM
                                | opcode_id::CMSG_SET_TRADE_GOLD
                        ) =>
                    {
                        trade_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::MSG_AUCTION_HELLO
                                | opcode_id::CMSG_AUCTION_SELL_ITEM
                                | opcode_id::CMSG_AUCTION_REMOVE_ITEM
                                | opcode_id::CMSG_AUCTION_LIST_ITEMS
                                | opcode_id::CMSG_AUCTION_LIST_OWNER_ITEMS
                                | opcode_id::CMSG_AUCTION_PLACE_BID
                                | opcode_id::CMSG_AUCTION_LIST_BIDDER_ITEMS
                        ) =>
                    {
                        auction_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if meta.handler_name == "HandleMovementOpcodes"
                            || meta.handler_name == "HandleSetActiveMoverOpcode" =>
                    {
                        movement_packets.push((*id, packet));
                    }
                    Dispatch::Execute if ack_kind(meta.handler_name).is_some() => {
                        let kind = ack_kind(meta.handler_name).expect("checked");
                        ack_packets.push((*id, packet, kind));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleCastSpellOpcode" => {
                        cast_packets.push((*id, packet));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleUseItemOpcode" => {
                        use_item_packets.push((*id, packet));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleCancelCastOpcode" => {
                        cancel_cast_packets.push((*id, packet));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleCancelChanneling" => {
                        cancel_channel_packets.push((*id, packet));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleCancelAuraOpcode" => {
                        cancel_aura_packets.push((*id, packet));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleAttackSwingOpcode" => {
                        attack_swing_packets.push((*id, packet));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleAttackStopOpcode" => {
                        attack_stop_packets.push(*id);
                    }
                    Dispatch::Execute if meta.handler_name == "HandleSetSelectionOpcode" => {
                        set_selection_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            meta.handler_name,
                            "HandleSetActionButtonOpcode"
                                | "HandleSetActionBarTogglesOpcode"
                                | "HandlePlayedTime"
                        ) =>
                    {
                        action_button_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_REPOP_REQUEST
                                | opcode_id::CMSG_RECLAIM_CORPSE
                                | opcode_id::CMSG_RESURRECT_RESPONSE
                                | opcode_id::CMSG_SPIRIT_HEALER_ACTIVATE
                        ) =>
                    {
                        death_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_SWAP_INV_ITEM
                                | opcode_id::CMSG_SWAP_ITEM
                                | opcode_id::CMSG_AUTOEQUIP_ITEM
                                | opcode_id::CMSG_AUTOEQUIP_ITEM_SLOT
                                | opcode_id::CMSG_SPLIT_ITEM
                                | opcode_id::CMSG_DESTROYITEM
                                | opcode_id::CMSG_AUTOBANK_ITEM
                                | opcode_id::CMSG_AUTOSTORE_BAG_ITEM
                                | opcode_id::CMSG_AUTOSTORE_BANK_ITEM
                                | opcode_id::CMSG_READ_ITEM
                                | opcode_id::CMSG_WRAP_ITEM
                                | opcode_id::CMSG_SET_AMMO
                        ) =>
                    {
                        item_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_LIST_INVENTORY
                                | opcode_id::CMSG_SELL_ITEM
                                | opcode_id::CMSG_BUY_ITEM
                                | opcode_id::CMSG_BUY_ITEM_IN_SLOT
                                | opcode_id::CMSG_BUYBACK_ITEM
                                | opcode_id::CMSG_BANKER_ACTIVATE
                                | opcode_id::CMSG_BUY_BANK_SLOT
                                | opcode_id::CMSG_REPAIR_ITEM
                                | opcode_id::CMSG_TRAINER_LIST
                                | opcode_id::CMSG_TRAINER_BUY_SPELL
                                | opcode_id::CMSG_TAXINODE_STATUS_QUERY
                                | opcode_id::CMSG_TAXIQUERYAVAILABLENODES
                                | opcode_id::CMSG_ACTIVATETAXI
                                | opcode_id::CMSG_ACTIVATETAXIEXPRESS
                                | opcode_id::CMSG_LEARN_TALENT
                                | opcode_id::MSG_TALENT_WIPE_CONFIRM
                                | opcode_id::MSG_LIST_STABLED_PETS
                                | opcode_id::CMSG_STABLE_PET
                                | opcode_id::CMSG_UNSTABLE_PET
                                | opcode_id::CMSG_BUY_STABLE_SLOT
                                | opcode_id::CMSG_STABLE_REVIVE_PET
                                | opcode_id::CMSG_STABLE_SWAP_PET
                        ) =>
                    {
                        vendor_packets.push((*id, packet));
                    }
                    Dispatch::Execute
                        if matches!(
                            opcode,
                            opcode_id::CMSG_LOOT
                                | opcode_id::CMSG_LOOT_RELEASE
                                | opcode_id::CMSG_LOOT_MONEY
                                | opcode_id::CMSG_AUTOSTORE_LOOT_ITEM
                                | opcode_id::CMSG_OPEN_ITEM
                                | opcode_id::CMSG_LOOT_MASTER_GIVE
                                | opcode_id::CMSG_LOOT_ROLL
                        ) =>
                    {
                        loot_packets.push((*id, packet));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleEmoteOpcode" => {
                        emote_packets.push((*id, packet));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleTextEmoteOpcode" => {
                        text_emote_packets.push((*id, packet));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleAreaTriggerOpcode" => {
                        areatrigger_packets.push((*id, packet));
                    }
                    Dispatch::Execute if meta.handler_name == "HandleMoveWorldportAckOpcode" => {
                        worldport_packets.push(*id);
                    }
                    Dispatch::Execute if meta.handler_name == "HandleGameObjectUseOpcode" => {
                        gameobj_use_packets.push((*id, packet));
                    }
                    // Every remaining admitted opcode has an audited
                    // disposition in `on_stub_packet` (implement,
                    // oracle-silent no-op, or explicit deferral).
                    Dispatch::Execute => stub_packets.push((*id, packet)),
                    Dispatch::DropUnexpected(reason) => self.log.out(
                        Level::Debug,
                        &format!(
                            "SESSION: received unexpected opcode {} (0x{opcode:04X}) {reason}",
                            meta.name
                        ),
                    ),
                    Dispatch::DropSilent => {}
                    Dispatch::DropNotAllowed => self.log.out(
                        Level::Error,
                        &format!(
                            "SESSION: received not allowed opcode {} (0x{opcode:04X})",
                            meta.name
                        ),
                    ),
                    Dispatch::DropUnhandled => self.log.out(
                        Level::Debug,
                        &format!(
                            "SESSION: received not handled opcode {} (0x{opcode:04X})",
                            meta.name
                        ),
                    ),
                    Dispatch::DropWrongStatus => self.log.out(
                        Level::Error,
                        &format!(
                            "SESSION: received wrong-status-req opcode {} (0x{opcode:04X})",
                            meta.name
                        ),
                    ),
                    Dispatch::FloodBreak => {
                        let flood = entry.core.flood_counters();
                        self.log.out(
                            Level::Error,
                            &format!(
                                "AntiFlood: account {} on {} sent {} packets ({} slow, {} very slow) in one update ({})",
                                entry.account_id,
                                entry.remote_ip,
                                flood.total,
                                flood.slow,
                                flood.very_slow,
                                meta.name
                            ),
                        );
                        if self.config.antiflood_sanction & SANCTION_KICK != 0 {
                            kicked.push(*id);
                        }
                        break;
                    }
                }
            }
        }
        for id in kicked {
            self.disconnect(id);
        }
        for account_id in enum_requests {
            self.start_char_enum(account_id);
        }
        for (id, packet) in create_requests {
            self.on_char_create(id, &packet);
        }
        for (id, packet) in delete_requests {
            self.on_char_delete(id, &packet);
        }
        for (id, packet) in rename_requests {
            self.on_char_rename(id, &packet);
        }
        for (id, packet) in login_requests {
            self.on_player_login_opcode(id, &packet);
        }
        for (id, packet) in query_packets {
            self.on_query_packet(id, &packet);
        }
        for (id, packet) in social_packets {
            self.on_social_packet(id, &packet);
        }
        for (id, packet) in who_packets {
            self.on_who_packet(id, &packet);
        }
        for (id, packet) in chat_packets {
            self.on_message_chat(id, &packet);
        }
        for (id, packet) in channel_packets {
            let opcode = packet.opcode();
            self.on_channel_packet(id, opcode, &packet);
        }
        for (id, packet) in group_packets {
            self.on_group_packet(id, &packet);
        }
        for (id, packet) in guild_packets {
            self.on_guild_packet(id, &packet);
        }
        for (id, packet) in mail_packets {
            self.on_mail_packet(id, &packet);
        }
        for (id, packet) in ticket_packets {
            self.on_ticket_packet(id, &packet);
        }
        for (id, packet) in trade_packets {
            self.on_trade_packet(id, &packet);
        }
        for (id, packet) in auction_packets {
            self.on_auction_packet(id, &packet);
        }
        for (id, packet) in account_data_packets {
            self.on_request_account_data(id, &packet);
        }
        for (id, packet) in tutorial_packets {
            self.on_tutorial_packet(id, &packet);
        }
        for (id, packet) in movement_packets {
            self.on_movement_packet(id, &packet);
        }
        for (id, packet, kind) in ack_packets {
            self.on_movement_ack(id, &packet, kind);
        }
        for (id, packet) in cast_packets {
            self.on_cast_spell(id, &packet);
        }
        for (id, packet) in use_item_packets {
            self.on_use_item(id, &packet);
        }
        for (id, packet) in cancel_cast_packets {
            self.on_cancel_cast(id, &packet);
        }
        for (id, packet) in cancel_channel_packets {
            self.on_cancel_channelling(id, &packet);
        }
        for (id, packet) in cancel_aura_packets {
            self.on_cancel_aura(id, &packet);
        }
        for (id, packet) in attack_swing_packets {
            self.on_attack_swing(id, &packet);
        }
        for id in attack_stop_packets {
            self.on_attack_stop(id);
        }
        for (id, packet) in set_selection_packets {
            self.on_set_selection(id, &packet);
        }
        for (id, packet) in action_button_packets {
            self.on_set_action_button(id, &packet);
        }
        for (id, packet) in death_packets {
            self.on_death_packet(id, &packet);
        }
        for (id, packet) in item_packets {
            self.on_item_packet(id, &packet);
        }
        for (id, packet) in vendor_packets {
            self.on_vendor_packet(id, &packet);
        }
        for (id, packet) in loot_packets {
            self.on_loot_packet(id, &packet);
        }
        for (id, packet) in emote_packets {
            self.on_emote(id, &packet);
        }
        for (id, packet) in text_emote_packets {
            self.on_text_emote(id, &packet);
        }
        for (id, packet) in areatrigger_packets {
            self.on_area_trigger(id, &packet);
        }
        for id in worldport_packets {
            self.finish_teleport(id);
        }
        for (id, packet) in gameobj_use_packets {
            self.on_gameobj_use(id, &packet);
        }
        for (id, packet) in stub_packets {
            self.on_stub_packet(id, &packet);
        }
        for id in logout_requests {
            self.on_logout_request(id);
        }
    }
}
