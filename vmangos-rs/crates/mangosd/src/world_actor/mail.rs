//! Mail handlers (`MailHandler.cpp`; S-57A).
//! Behavior-neutral S-57A move from `world_actor.rs`: `impl World`
//! blocks, same owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Mail opcode dispatch (`MailHandler.cpp`).
    pub(super) fn on_mail_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        match packet.opcode() {
            opcode_id::CMSG_GET_MAIL_LIST => self.on_get_mail_list(id, packet),
            opcode_id::CMSG_ITEM_TEXT_QUERY => self.on_item_text_query(id, packet),
            opcode_id::MSG_QUERY_NEXT_MAIL_TIME => self.on_query_next_mail_time(id),
            _ => {
                let Some(actor_low) = self.actor_low(id) else {
                    return;
                };
                match packet.opcode() {
                    opcode_id::CMSG_SEND_MAIL => self.on_send_mail(id, actor_low, packet),
                    opcode_id::CMSG_MAIL_TAKE_MONEY => {
                        self.on_mail_take_money(id, actor_low, packet);
                    }
                    opcode_id::CMSG_MAIL_TAKE_ITEM => self.on_mail_take_item(id, actor_low, packet),
                    opcode_id::CMSG_MAIL_MARK_AS_READ => {
                        self.on_mail_mark_as_read(id, actor_low, packet);
                    }
                    opcode_id::CMSG_MAIL_RETURN_TO_SENDER => {
                        self.on_mail_return(id, actor_low, packet);
                    }
                    opcode_id::CMSG_MAIL_DELETE => self.on_mail_delete(id, actor_low, packet),
                    opcode_id::CMSG_MAIL_CREATE_TEXT_ITEM => {
                        self.on_mail_create_text_item(id, actor_low, packet);
                    }
                    _ => {}
                }
            }
        }
    }

    /// `HandleQueryNextMailTime`.
    fn on_query_next_mail_time(&mut self, id: SessionId) {
        if self.actor_low(id).is_none() {
            return;
        }
        let has_unread = self
            .sessions
            .get(&id)
            .is_some_and(|entry| entry.mail_tracker.has_unread());
        self.reply_packet(id, next_mail_time_packet(has_unread));
    }

    /// `HandleItemTextQuery`.
    fn on_item_text_query(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(item_text_id) = reader.read_u32_le() else {
            return;
        };
        let text = match self.deps.mail.item_text(item_text_id) {
            Ok(text) => text,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("item text read failed: {e}"));
                String::new()
            }
        };
        let mut writer = PacketWriter::new();
        writer.write_u32_le(item_text_id);
        writer.write_cstring(&text);
        let mut reply = WorldPacket::new(opcode_id::SMSG_ITEM_TEXT_QUERY_RESPONSE);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }

    /// `HandleGetMailList`.
    fn on_get_mail_list(&mut self, id: SessionId, packet: &WorldPacket) {
        use mangos_db::character_load::{MailRow, MailedItemRow};
        let Some(actor_low) = self.actor_low(id) else {
            return;
        };
        let Ok(mailbox) = packet.reader().read_u64_le().map(ObjectGuid::from_wire_raw) else {
            return;
        };
        if !self.mailbox_ok(actor_low, mailbox) {
            return;
        }
        let now = unix_now_i64();
        let snapshot: Vec<(MailRow, Option<MailedItemRow>)> = self
            .with_mail_deferred(actor_low, |mails, items| {
                mails
                    .iter()
                    .filter(|mail| mail_is_visible(mail, now))
                    .map(|mail| {
                        let item = items.iter().find(|item| item.mail_id == mail.id).cloned();
                        (mail.clone(), item)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let rows: Vec<(&MailRow, Option<MailListItem>)> = snapshot
            .iter()
            .map(|(mail, item)| {
                let block = item.as_ref().map(|mailed| {
                    let proto = self
                        .deps
                        .world_stores
                        .item_prototypes
                        .get(mailed.item.item_id);
                    MailListItem {
                        entry: mailed.item.item_id,
                        perm_enchant: perm_enchant_id(&mailed.item.enchantments),
                        random_property_id: i32::from(mailed.item.random_property_id),
                        count: mailed.item.count as u8,
                        charges: spell_charges(&mailed.item.charges),
                        max_durability: proto.map_or(0, |proto| proto.max_durability),
                        durability: u32::from(mailed.item.durability),
                    }
                });
                (mail, block)
            })
            .collect();
        self.reply_packet(id, mail_list_packet(&rows, now));
        // Recompute pending delivery + unreads.
        let tracker = self
            .with_mail_deferred(actor_low, |mails, _| MailTracker::recompute(mails, now))
            .unwrap_or_default();
        if let Some(entry) = self.sessions.get_mut(&id) {
            entry.mail_tracker = tracker;
        }
    }

    /// Receiver resolution for send-mail (online name
    /// cache, then the DB); sends
    /// `RECIPIENT_NOT_FOUND` itself on a miss.
    fn resolve_mail_receiver(
        &mut self,
        id: SessionId,
        receiver_name: &str,
    ) -> Option<MailReceiver> {
        use response_result as err;
        let normalized = crate::social::normalize_player_name(receiver_name);
        if let Some((low, session, race)) = normalized
            .as_deref()
            .and_then(|name| self.find_online_player_by_name(name))
        {
            let account = self
                .sessions
                .get(&session)
                .map_or(0, |entry| entry.auth.account_id);
            return Some(MailReceiver {
                low,
                session: Some(session),
                race,
                account,
            });
        }
        if let Some(name) = normalized.as_deref() {
            match self.deps.mail.receiver_by_name(name) {
                Ok(Some(info)) => {
                    return Some(MailReceiver {
                        low: info.guid_low,
                        session: None,
                        race: info.race,
                        account: info.account_id,
                    });
                }
                Ok(None) => {}
                Err(e) => {
                    self.log
                        .out(Level::Error, &format!("mail receiver lookup failed: {e}"));
                }
            }
        }
        self.send_mail_result(id, 0, response_type::SEND, err::RECIPIENT_NOT_FOUND);
        None
    }

    /// Attachment validation for send-mail (the
    /// row-level `CanBeTraded` subset; `None` = the
    /// internal-error reply already applies).
    fn check_mail_attachment(
        &mut self,
        actor_low: u32,
        item_low: u32,
    ) -> Option<mangos_db::mail::StoredInventoryItem> {
        let stored = match self.deps.mail.inventory_item(actor_low, item_low) {
            Ok(stored) => stored?,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("mail item read failed: {e}"));
                return None;
            }
        };
        let proto = self
            .deps
            .world_stores
            .item_prototypes
            .get(stored.item_id)
            .cloned()?;
        let is_bag_pos = stored.bag == 0 && (19..23).contains(&stored.slot);
        let is_bank_pos = stored.bag == 0 && stored.slot >= 39;
        let untradeable = stored.flags & 0x1 != 0 // soulbound
            || self.item_loot_blocks_trade(actor_low, item_low, stored.generated_loot)
            || (proto.class == 1 && (is_bag_pos || stored.items_in_bag > 0))
            || proto.flags & 0x2 != 0 // ITEM_FLAG_CONJURED
            || stored.duration != 0;
        if is_bank_pos || untradeable {
            return None;
        }
        Some(stored)
    }

    /// Spam gates, body text, and delivery for a
    /// validated send (the tail of the fork's mail
    /// callback).
    fn deliver_send_mail(
        &mut self,
        id: SessionId,
        actor_low: u32,
        receiver: &MailReceiver,
        req: SendMailRequest,
        required: u32,
        attached: Option<&mangos_db::mail::StoredInventoryItem>,
    ) {
        use response_result as err;
        let SendMailRequest {
            subject,
            body: mail_body,
            money,
            mut cod,
            ..
        } = req;
        let (receiver_low, receiver_account) = (receiver.low, receiver.account);
        // Mail-spam heuristics.
        let level = self
            .player_map
            .get(&actor_low)
            .and_then(|map_id| self.maps.get(map_id))
            .and_then(|map| map.player(player_guid(actor_low)))
            .map_or(0, |player| player.unit.level());
        if level < self.config.mailspam_level
            && money < self.config.mailspam_money
            && self.config.mailspam_item
            && attached.is_none()
        {
            self.send_mail_result(id, 0, response_type::SEND, err::INTERNAL_ERROR);
            return;
        }
        let sender_account = self
            .sessions
            .get(&id)
            .map_or(0, |entry| entry.auth.account_id);
        let now = unix_now_i64();
        if !self.mail_spam.can_mail(
            sender_account,
            receiver_account,
            now,
            self.config.mailspam_expire_secs,
            self.config.mailspam_max_mails,
        ) {
            // Silent drop behind an OK (fork behavior).
            self.send_mail_result(id, 0, response_type::SEND, err::OK);
            return;
        }
        self.mail_spam
            .just_mailed(sender_account, receiver_account, now);
        let item_text_id = if mail_body.is_empty() {
            0
        } else {
            match self.deps.mail.create_item_text(&mail_body) {
                Ok(text_id) => text_id,
                Err(e) => {
                    self.log
                        .out(Level::Error, &format!("item text create failed: {e}"));
                    self.send_mail_result(id, 0, response_type::SEND, err::INTERNAL_ERROR);
                    return;
                }
            }
        };
        let deliver_delay = if attached.is_none() && money == 0 {
            0
        } else {
            self.config.mail_delivery_delay_secs
        };
        if attached.is_none() {
            cod = 0;
        }
        let checked = if mail_body.is_empty() {
            check_mask::COPIED
        } else {
            check_mask::HAS_BODY
        };
        let sent = self.send_mail_to(
            actor_low,
            receiver_low,
            OutgoingMail {
                subject,
                item_text_id,
                mail_template_id: 0,
                stationery: crate::mail::stationery::DEFAULT,
                message_type: message_type::NORMAL,
                money,
                cod,
                checked,
                deliver_delay_secs: deliver_delay,
            },
            attached,
        );
        if sent.is_none() {
            self.send_mail_result(id, 0, response_type::SEND, err::INTERNAL_ERROR);
            return;
        }
        if let Some(item) = &attached {
            self.apply_mail_write(MailWrite::MoveItemToMail {
                owner_low: actor_low,
                item_low: item.item_guid,
                new_owner_low: receiver_low,
            });
        }
        self.modify_money(actor_low, -i64::from(required));
        self.send_mail_result(id, 0, response_type::SEND, err::OK);
    }

    /// The gate + delivery half of `HandleSendMail`
    /// (the fork's async callback body).
    fn finish_send_mail(
        &mut self,
        id: SessionId,
        actor_low: u32,
        security: u8,
        receiver: &MailReceiver,
        req: SendMailRequest,
    ) {
        use response_result as err;
        let SendMailRequest {
            subject,
            body: mail_body,
            money,
            cod,
            item_raw,
        } = req;
        let (receiver_low, receiver_session, receiver_race, receiver_account) = (
            receiver.low,
            receiver.session,
            receiver.race,
            receiver.account,
        );
        if receiver_low == actor_low {
            self.send_mail_result(id, 0, response_type::SEND, err::CANNOT_SEND_TO_SELF);
            return;
        }
        if security == crate::security::PLAYER {
            let receiver_trial = if let Some(session) = receiver_session {
                self.has_trial_restrictions(session)
            } else {
                self.config.restrict_unverified_accounts
                    && matches!(
                        self.deps.mail.account_email_verified(receiver_account),
                        Ok(Some(false))
                    )
            };
            if receiver_trial {
                self.send_mail_result(id, 0, response_type::SEND, err::DISABLED_FOR_TRIAL_ACC);
                return;
            }
        }
        let Some(required) = money.checked_add(POSTAGE) else {
            self.send_mail_result(id, 0, response_type::SEND, err::NOT_ENOUGH_MONEY);
            return;
        };
        if self.player_money(actor_low).unwrap_or(0) < required {
            self.send_mail_result(id, 0, response_type::SEND, err::NOT_ENOUGH_MONEY);
            return;
        }
        // Mailbox count as the fork's uint8 (wraps).
        let mails_count = if receiver_session.is_some() {
            self.live_mail_count(receiver_low) as u8
        } else {
            match self.deps.mail.mail_count(receiver_low) {
                Ok(count) => count as u8,
                Err(e) => {
                    self.log
                        .out(Level::Error, &format!("mail count failed: {e}"));
                    0xFF
                }
            }
        };
        if mails_count > MAILBOX_CAP {
            self.send_mail_result(id, 0, response_type::SEND, err::RECIPIENT_CAP_REACHED);
            return;
        }
        if !self.config.allow_two_side_interaction_mail && security == crate::security::PLAYER {
            let actor_team = self
                .player_name_race_of(actor_low)
                .map(|(_, race)| self.team_id_for_race(race));
            if actor_team.is_some() && actor_team != Some(self.team_id_for_race(receiver_race)) {
                self.send_mail_result(id, 0, response_type::SEND, err::NOT_YOUR_TEAM);
                return;
            }
        }
        // Attachment checks (see `mail` module note
        // for the row-level CanBeTraded subset).
        let mut attached = None;
        if item_raw != 0 {
            let Some(stored) = self.check_mail_attachment(actor_low, item_raw as u32) else {
                self.send_mail_result(id, 0, response_type::SEND, err::INTERNAL_ERROR);
                return;
            };
            attached = Some(stored);
        }
        self.deliver_send_mail(
            id,
            actor_low,
            receiver,
            SendMailRequest {
                subject,
                body: mail_body,
                money,
                cod,
                item_raw,
            },
            required,
            attached.as_ref(),
        );
    }

    /// `HandleSendMail` + request/callback flattened
    /// onto the actor (the async mailbox-count query
    /// resolves synchronously here).
    fn on_send_mail(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use response_result as err;
        let body = packet.body();
        let Ok(mailbox_raw) = mangos_protocol::buffer::PacketReader::new(body).read_u64_le() else {
            return;
        };
        let mailbox = ObjectGuid::from_wire_raw(mailbox_raw);
        if !self.mailbox_ok(actor_low, mailbox) {
            self.send_mail_result(id, 0, response_type::SEND, err::INTERNAL_ERROR);
            return;
        }
        if self.has_trial_restrictions(id) {
            self.send_mail_result(id, 0, response_type::SEND, err::DISABLED_FOR_TRIAL_ACC);
            return;
        }
        let mut reader = mangos_protocol::buffer::PacketReader::new(body.get(8..).unwrap_or(&[]));
        let receiver_name = reader.read_cstring();
        let mut subject = reader.read_cstring();
        let mail_body = reader.read_cstring();
        let _ = reader.read_u32_le();
        let _ = reader.read_u32_le();
        // Item guid is a full (unpacked) guid on the wire.
        let item_raw = reader.read_u64_le().unwrap_or(0);
        let money = reader.read_u32_le().unwrap_or(0);
        let cod = reader.read_u32_le().unwrap_or(0);
        if subject.len() > SUBJECT_MAX_BYTES || mail_body.len() > BODY_MAX_BYTES {
            return;
        }
        if cod > COD_MAX {
            return;
        }
        let security = self
            .sessions
            .get(&id)
            .map_or(0, |entry| entry.auth.security);
        if cod != 0
            && self.config.cod_force_tag_max_level > 0
            && self.config.cod_force_tag_max_level
                > self
                    .sessions
                    .get(&id)
                    .map_or(0, |entry| entry.character_max_level)
        {
            subject = format!("(COD) {subject}");
        }
        if !self.config.gm_allow_trades
            && security > crate::security::PLAYER
            && (item_raw != 0 || money != 0)
        {
            return;
        }
        if receiver_name.is_empty() {
            return;
        }
        let Some(receiver) = self.resolve_mail_receiver(id, &receiver_name) else {
            return;
        };
        self.finish_send_mail(
            id,
            actor_low,
            security,
            &receiver,
            SendMailRequest {
                subject,
                body: mail_body,
                money,
                cod,
                item_raw,
            },
        );
    }

    /// `HandleMailTakeMoney`.
    fn on_mail_take_money(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use response_result as err;
        let Some((mailbox, mail_id)) = Self::mail_packet_head(packet) else {
            return;
        };
        if !self.mailbox_ok(actor_low, mailbox) {
            return;
        }
        let now = unix_now_i64();
        let taken = self.with_mail_deferred(actor_low, |mails, _| {
            let index = Self::find_delivered_mail(mails, mail_id, now)?;
            let mail = &mut mails[index];
            let amount = mail.money.max(0) as u32;
            mail.money = 0;
            Some((amount, mail_update(mail)))
        });
        let Some(Some((amount, update))) = taken else {
            self.send_mail_result(id, mail_id, response_type::MONEY_TAKEN, err::INTERNAL_ERROR);
            return;
        };
        // Gold-cap guard (checked against the live
        // coinage + the entity max).
        let current = self.player_money(actor_low).unwrap_or(0);
        if u64::from(current) + u64::from(amount)
            > u64::from(mangos_entities::player::MAX_MONEY_AMOUNT)
        {
            // Restore the amount on the mail.
            if let Some(restore) = self.with_mail_deferred(actor_low, |mails, _| {
                let index = Self::find_delivered_mail(mails, mail_id, now)?;
                mails[index].money = money_as_i32(amount);
                Some(())
            }) {
                let _ = restore;
            }
            self.send_mail_result(id, mail_id, response_type::MONEY_TAKEN, err::INTERNAL_ERROR);
            return;
        }
        self.send_mail_result(id, mail_id, response_type::MONEY_TAKEN, err::OK);
        self.modify_money(actor_low, i64::from(amount));
        self.apply_mail_write(MailWrite::Update(update));
    }

    /// `HandleMailTakeItem`.
    fn on_mail_take_item(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use mangos_db::character_load::MailedItemRow;
        use response_result as err;
        let Some((mailbox, mail_id)) = Self::mail_packet_head(packet) else {
            return;
        };
        if !self.mailbox_ok(actor_low, mailbox) {
            return;
        }
        let now = unix_now_i64();
        let found: Option<Option<(mangos_db::character_load::MailRow, Option<MailedItemRow>)>> =
            self.with_mail_deferred(actor_low, |mails, items| {
                let mail = mails
                    .iter()
                    .find(|mail| mail.id == mail_id && mail.deliver_time <= now)?
                    .clone();
                let item = items.iter().find(|item| item.mail_id == mail_id).cloned();
                Some((mail, item))
            });
        let Some(Some((mail_snapshot, mailed))) = found else {
            self.send_mail_result(id, mail_id, response_type::ITEM_TAKEN, err::INTERNAL_ERROR);
            return;
        };
        let Some(mailed) = mailed else {
            self.send_mail_result(id, mail_id, response_type::ITEM_TAKEN, err::INTERNAL_ERROR);
            return;
        };
        let cod = mail_snapshot.cod.max(0) as u32;
        if self.player_money(actor_low).unwrap_or(0) < cod {
            self.send_mail_result(
                id,
                mail_id,
                response_type::ITEM_TAKEN,
                err::NOT_ENOUGH_MONEY,
            );
            return;
        }
        let security = self
            .sessions
            .get(&id)
            .map_or(0, |entry| entry.auth.security);
        if !self.config.gm_allow_trades && security > crate::security::PLAYER && cod > 0 {
            self.send_mail_result(
                id,
                mail_id,
                response_type::ITEM_TAKEN,
                err::NOT_ENOUGH_MONEY,
            );
            return;
        }
        self.complete_mail_take_item(id, actor_low, mail_id, &mail_snapshot, cod, &mailed);
    }

    /// `HandleMailMarkAsRead`.
    fn on_mail_mark_as_read(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let Some((mailbox, mail_id)) = Self::mail_packet_head(packet) else {
            return;
        };
        if !self.mailbox_ok(actor_low, mailbox) {
            return;
        }
        let now = unix_now_i64();
        let update = self.with_mail_deferred(actor_low, |mails, _| {
            let mail = mails.iter_mut().find(|mail| mail.id == mail_id)?;
            mail.checked |= check_mask::READ as u8;
            if mail.expire_time - now > 3 * 86_400 {
                mail.expire_time = now + 3 * 86_400;
            }
            Some(mail_update(mail))
        });
        if let Some(Some(update)) = update {
            if let Some(entry) = self.sessions.get_mut(&id) {
                entry.mail_tracker.decrease_unread();
            }
            self.apply_mail_write(MailWrite::Update(update));
        }
    }

    /// `HandleMailDelete`.
    fn on_mail_delete(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use response_result as err;
        let Some((mailbox, mail_id)) = Self::mail_packet_head(packet) else {
            return;
        };
        if !self.mailbox_ok(actor_low, mailbox) {
            return;
        }
        let removed = self.with_mail_deferred(actor_low, |mails, items| {
            let index = mails.iter().position(|mail| mail.id == mail_id)?;
            if mails[index].cod != 0 {
                return None;
            }
            let mail = mails.remove(index);
            let item_lows: Vec<u32> = items
                .iter()
                .filter(|item| item.mail_id == mail_id)
                .map(|item| item.item.item_guid)
                .collect();
            items.retain(|item| item.mail_id != mail_id);
            Some((mail, item_lows))
        });
        match removed {
            Some(Some((mail, item_lows))) => {
                self.apply_mail_write(MailWrite::DeleteFull {
                    mail_id,
                    item_lows,
                    item_text_id: mail.item_text_id,
                    stationery: mail.stationery,
                });
                self.send_mail_result(id, mail_id, response_type::DELETED, err::OK);
            }
            _ => {
                self.send_mail_result(id, mail_id, response_type::DELETED, err::INTERNAL_ERROR);
            }
        }
    }

    /// The return draft half of
    /// `HandleMailReturnToSender` (rows already
    /// deleted by the caller).
    fn forward_returned_mail(
        &mut self,
        id: SessionId,
        actor_low: u32,
        mail: &mangos_db::character_load::MailRow,
        mailed: &[mangos_db::character_load::MailedItemRow],
    ) {
        if mail.message_type == message_type::NORMAL && mail.sender_guid != 0 {
            let return_to = mail.sender_guid;
            let sender_account = if let Some(session) = self.player_session.get(&return_to).copied()
            {
                self.sessions
                    .get(&session)
                    .map(|entry| entry.auth.account_id)
            } else {
                match self.deps.mail.account_id_by_guid(return_to) {
                    Ok(account) => account,
                    Err(e) => {
                        self.log.out(
                            Level::Error,
                            &format!("mail return account lookup failed: {e}"),
                        );
                        None
                    }
                }
            };
            if let Some(return_account) = sender_account {
                for item in mailed {
                    self.apply_mail_write(MailWrite::SetItemOwner {
                        item_low: item.item.item_guid,
                        new_owner_low: return_to,
                    });
                }
                let actor_account = self
                    .sessions
                    .get(&id)
                    .map_or(0, |entry| entry.auth.account_id);
                let deliver_delay = if !mailed.is_empty() && actor_account != return_account {
                    self.config.mail_delivery_delay_secs
                } else {
                    0
                };
                // A normal mail carries at most one
                // item at 5875; forward the first.
                let first = mailed
                    .first()
                    .map(|item| mangos_db::mail::StoredInventoryItem {
                        bag: 0,
                        slot: 0,
                        item_guid: item.item.item_guid,
                        item_id: item.item.item_id,
                        count: item.item.count,
                        duration: item.item.duration,
                        charges: item.item.charges.clone(),
                        flags: item.item.flags,
                        enchantments: item.item.enchantments.clone(),
                        random_property_id: item.item.random_property_id,
                        durability: item.item.durability,
                        text: item.item.text,
                        creator_guid: item.item.creator_guid,
                        gift_creator_guid: item.item.gift_creator_guid,
                        generated_loot: item.item.generated_loot,
                        items_in_bag: 0,
                    });
                let _ = self.send_mail_to(
                    actor_low,
                    return_to,
                    OutgoingMail {
                        subject: if mail.mail_template_id != 0 {
                            String::new()
                        } else {
                            mail.subject.clone()
                        },
                        item_text_id: mail.item_text_id,
                        mail_template_id: mail.mail_template_id as u16,
                        stationery: crate::mail::stationery::DEFAULT,
                        message_type: message_type::NORMAL,
                        money: mail.money.max(0) as u32,
                        cod: 0,
                        checked: check_mask::RETURNED,
                        deliver_delay_secs: deliver_delay,
                    },
                    first.as_ref(),
                );
            } else {
                for item in mailed {
                    self.apply_mail_write(MailWrite::DeleteItemInstance {
                        item_low: item.item.item_guid,
                    });
                }
            }
        }
    }

    /// `HandleMailReturnToSender`.
    fn on_mail_return(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use response_result as err;
        let Some((mailbox, mail_id)) = Self::mail_packet_head(packet) else {
            return;
        };
        if !self.mailbox_ok(actor_low, mailbox) {
            return;
        }
        let now = unix_now_i64();
        let removed = self.with_mail_deferred(actor_low, |mails, items| {
            let index = Self::find_delivered_mail(mails, mail_id, now)?;
            let mail = mails.remove(index);
            let mailed: Vec<_> = items
                .iter()
                .filter(|item| item.mail_id == mail_id)
                .cloned()
                .collect();
            items.retain(|item| item.mail_id != mail_id);
            Some((mail, mailed))
        });
        let Some(Some((mail, mailed))) = removed else {
            self.send_mail_result(
                id,
                mail_id,
                response_type::RETURNED_TO_SENDER,
                err::INTERNAL_ERROR,
            );
            return;
        };
        self.apply_mail_write(MailWrite::DeleteRows { mail_id });
        self.forward_returned_mail(id, actor_low, &mail, &mailed);
        self.send_mail_result(id, mail_id, response_type::RETURNED_TO_SENDER, err::OK);
    }

    /// `HandleMailCreateTextItem`.
    fn on_mail_create_text_item(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use response_result as err;
        let Some((mailbox, mail_id)) = Self::mail_packet_head(packet) else {
            return;
        };
        if !self.mailbox_ok(actor_low, mailbox) {
            return;
        }
        let now = unix_now_i64();
        let snapshot = self.with_mail_deferred(actor_low, |mails, _| {
            mails
                .iter()
                .find(|mail| {
                    mail.id == mail_id
                        && mail.deliver_time <= now
                        && (mail.item_text_id != 0 || mail.mail_template_id != 0)
                        && mail.checked & (check_mask::COPIED as u8) == 0
                })
                .cloned()
        });
        let Some(Some(mail)) = snapshot else {
            self.send_mail_result(
                id,
                mail_id,
                response_type::MADE_PERMANENT,
                err::INTERNAL_ERROR,
            );
            return;
        };
        match self
            .deps
            .mail
            .create_text_item(actor_low, mail.sender_guid, mail.item_text_id)
        {
            Ok(true) => {
                let update = self.with_mail_deferred(actor_low, |mails, _| {
                    let mail = mails.iter_mut().find(|mail| mail.id == mail_id)?;
                    mail.checked |= check_mask::COPIED as u8;
                    Some(mail_update(mail))
                });
                if let Some(Some(update)) = update {
                    self.apply_mail_write(MailWrite::Update(update));
                }
                self.send_mail_result(id, mail_id, response_type::MADE_PERMANENT, err::OK);
            }
            Ok(false) => {
                self.reply_packet(
                    id,
                    mail_result_packet(
                        mail_id,
                        response_type::MADE_PERMANENT,
                        err::EQUIP_ERROR,
                        50,
                        0,
                        0,
                    ),
                );
            }
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("mail text item failed: {e}"));
                self.reply_packet(
                    id,
                    mail_result_packet(
                        mail_id,
                        response_type::MADE_PERMANENT,
                        err::EQUIP_ERROR,
                        50,
                        0,
                        0,
                    ),
                );
            }
        }
    }
}
