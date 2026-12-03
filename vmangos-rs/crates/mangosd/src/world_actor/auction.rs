//! Auction-house packet handlers (`AuctionHouseHandler.cpp`; S-57B).
//! Behavior-neutral S-57B move from `world_actor.rs`: `impl World`
//! blocks, same owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Auction opcode dispatch
    /// (`AuctionHouseHandler.cpp`). The GM self-guid
    /// auctioneer case returns no house (auction
    /// access modes are Slice C), and list queries
    /// answer synchronously.
    pub(super) fn on_auction_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some(actor_low) = self.actor_low(id) else {
            return;
        };
        match packet.opcode() {
            opcode_id::MSG_AUCTION_HELLO => self.on_auction_hello(id, actor_low, packet),
            opcode_id::CMSG_AUCTION_SELL_ITEM => self.on_auction_sell(id, actor_low, packet),
            opcode_id::CMSG_AUCTION_PLACE_BID => self.on_auction_bid(id, actor_low, packet),
            opcode_id::CMSG_AUCTION_REMOVE_ITEM => {
                self.on_auction_remove(id, actor_low, packet);
            }
            opcode_id::CMSG_AUCTION_LIST_ITEMS => self.on_auction_list(id, actor_low, packet),
            opcode_id::CMSG_AUCTION_LIST_OWNER_ITEMS => {
                self.on_auction_list_owner(id, actor_low, packet);
            }
            opcode_id::CMSG_AUCTION_LIST_BIDDER_ITEMS => {
                self.on_auction_list_bidder(id, actor_low, packet);
            }
            _ => {}
        }
    }

    /// `GetCheckedAuctionHouseForAuctioneer` reduced
    /// like the petition gate: creature exists with
    /// the auctioneer flag, alive, in interaction
    /// distance. Returns the DBC house entry and the
    /// house object index.
    pub(super) fn checked_auction_house(
        &self,
        actor_low: u32,
        auctioneer_guid: ObjectGuid,
    ) -> Option<(mangos_world_data::auction_house::AuctionHouseEntry, usize)> {
        use mangos_protocol::update_field_table::offsets;
        if auctioneer_guid == player_guid(actor_low) {
            return None;
        }
        let map = self
            .player_map
            .get(&actor_low)
            .and_then(|map_id| self.maps.get(map_id))?;
        let creature = map.creature(auctioneer_guid)?;
        let flags = creature
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::UNIT_NPC_FLAGS);
        if flags & crate::auction::NPC_FLAG_AUCTIONEER == 0 || !creature.unit.is_alive() {
            return None;
        }
        let player = map.player(player_guid(actor_low))?;
        let a = player.unit.world.position();
        let b = creature.unit.world.position();
        let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
        if dx * dx + dy * dy + dz * dz > 6.0 * 6.0 {
            return None;
        }
        let house_id = if self.config.allow_two_side_interaction_auction {
            1
        } else {
            let faction_template = self
                .deps
                .world_stores
                .creature_templates
                .get(creature.original_entry)
                .map_or(0, |template| template.faction);
            crate::auction::house_id_for_faction_template(faction_template)
        };
        let house = self.deps.world_stores.auction_houses.get(house_id)?;
        let index = *self.auction_house_map.get(&house_id)?;
        Some((house, index))
    }

    /// One auction system mail (`MailDraft::SendMailTo`
    /// with an `AuctionEntry` sender): instant
    /// delivery, 30-day expiry, COPIED check mask.
    /// Skips receivers with no account, like the
    /// fork's existence checks; item mails re-own or
    /// destroy the item per the caller's `won` arm —
    /// housekeeping stays with the caller.
    fn send_auction_mail(
        &mut self,
        receiver_low: u32,
        house_id: u32,
        subject: String,
        body: Option<&str>,
        money: u32,
        item: Option<mangos_db::character_load::ItemInstanceRow>,
    ) -> bool {
        let account = match self.deps.auction.account_id_by_guid(receiver_low) {
            Ok(account) => account,
            Err(e) => {
                self.log.out(
                    Level::Error,
                    &format!("auction mail account read failed: {e}"),
                );
                None
            }
        };
        if account.is_none() && !self.player_session.contains_key(&receiver_low) {
            return false;
        }
        let item_text_id = match body {
            Some(text) if !text.is_empty() => match self.deps.mail.create_item_text(text) {
                Ok(id) => id,
                Err(e) => {
                    self.log
                        .out(Level::Error, &format!("auction mail text failed: {e}"));
                    0
                }
            },
            _ => 0,
        };
        let now = unix_now_i64();
        let new_mail = mangos_db::mail::NewMail {
            message_type: crate::mail::message_type::AUCTION,
            stationery: 62,
            mail_template_id: 0,
            sender_low: house_id,
            receiver_low,
            subject: subject.clone(),
            item_text_id,
            expire_time: now + 30 * 86_400,
            deliver_time: now,
            money,
            cod: 0,
            checked: crate::mail::check_mask::COPIED,
            item: item.as_ref().map(|row| (row.item_guid, row.item_id)),
        };
        let mail_id = match self.deps.mail.insert_mail(new_mail) {
            Ok(id) => id,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("auction mail insert failed: {e}"));
                return false;
            }
        };
        let row = mangos_db::character_load::MailRow {
            id: mail_id,
            message_type: crate::mail::message_type::AUCTION,
            sender_guid: house_id,
            receiver_guid: receiver_low,
            subject,
            item_text_id,
            expire_time: now + 30 * 86_400,
            deliver_time: now,
            money: money_as_i32(money),
            cod: 0,
            checked: 4,
            stationery: 62,
            mail_template_id: 0,
            has_items: u8::from(item.is_some()),
        };
        let mailed =
            item.map(|row| mangos_db::character_load::MailedItemRow { mail_id, item: row });
        self.deliver_mail_online(receiver_low, row, mailed);
        true
    }

    /// Outbid refund + notification
    /// (`SendAuctionOutbiddedMail`).
    fn send_auction_outbid_mail(&mut self, auction: &crate::auction::AuctionEntry) {
        if let Some(session) = self.player_session.get(&auction.bidder).copied() {
            let random_id = self
                .auction_items
                .get(&auction.item_guid_low)
                .map_or(0, crate::auction::random_property_of);
            self.reply_packet(
                session,
                crate::auction::bidder_notification_packet(auction, false, random_id),
            );
        }
        self.send_auction_mail(
            auction.bidder,
            auction.house.house_id,
            crate::auction::mail_subject(
                auction.item_template,
                crate::auction::mail_answer::OUTBIDDED,
            ),
            None,
            auction.bid,
            None,
        );
    }

    /// Cancel-to-bidder refund
    /// (`SendAuctionCancelledToBidderMail`).
    fn send_auction_cancelled_bidder_mail(&mut self, auction: &crate::auction::AuctionEntry) {
        if let Some(session) = self.player_session.get(&auction.bidder).copied() {
            let random_id = self
                .auction_items
                .get(&auction.item_guid_low)
                .map_or(0, crate::auction::random_property_of);
            self.reply_packet(
                session,
                crate::auction::removed_notification_packet(auction, random_id),
            );
        }
        self.send_auction_mail(
            auction.bidder,
            auction.house.house_id,
            crate::auction::mail_subject(
                auction.item_template,
                crate::auction::mail_answer::CANCELLED_TO_BIDDER,
            ),
            None,
            auction.bid,
            None,
        );
    }

    /// `SendAuctionSuccessfulMail`: profit to the
    /// seller (bid + deposit - cut).
    pub(super) fn send_auction_successful_mail(&mut self, auction: &crate::auction::AuctionEntry) {
        if let Some(session) = self.player_session.get(&auction.owner).copied() {
            let random_id = self
                .auction_items
                .get(&auction.item_guid_low)
                .map_or(0, crate::auction::random_property_of);
            self.reply_packet(
                session,
                crate::auction::owner_notification_packet(auction, true, random_id),
            );
        }
        let cut = auction.auction_cut(self.config.rate_auction_cut);
        let profit = auction
            .bid
            .saturating_add(auction.deposit)
            .saturating_sub(cut);
        let body = crate::auction::successful_body(
            auction.bidder,
            auction.bid,
            auction.buyout,
            auction.deposit,
            cut,
        );
        self.send_auction_mail(
            auction.owner,
            auction.house.house_id,
            crate::auction::mail_subject(
                auction.item_template,
                crate::auction::mail_answer::SUCCESSFUL,
            ),
            Some(&body),
            profit,
            None,
        );
    }

    /// `SendAuctionWonMail`: the item to the winner.
    /// Removes the item from the auction item map;
    /// destroys it if the winner no longer exists.
    pub(super) fn send_auction_won_mail(&mut self, auction: &crate::auction::AuctionEntry) {
        let Some(item) = self.auction_items.get(&auction.item_guid_low).cloned() else {
            return;
        };
        if let Err(e) = self
            .deps
            .auction
            .set_item_owner(auction.item_guid_low, auction.bidder)
        {
            self.log
                .out(Level::Error, &format!("auction won re-own failed: {e}"));
        }
        if let Some(session) = self.player_session.get(&auction.bidder).copied() {
            let random_id = crate::auction::random_property_of(&item);
            self.reply_packet(
                session,
                crate::auction::bidder_notification_packet(auction, true, random_id),
            );
        }
        let body = crate::auction::won_body(auction.owner, auction.bid, auction.buyout);
        let sent = self.send_auction_mail(
            auction.bidder,
            auction.house.house_id,
            crate::auction::mail_subject(auction.item_template, crate::auction::mail_answer::WON),
            Some(&body),
            0,
            Some(item),
        );
        self.auction_items.remove(&auction.item_guid_low);
        if !sent
            && let Err(e) = self
                .deps
                .auction
                .delete_item_instance(auction.item_guid_low)
        {
            self.log.out(
                Level::Error,
                &format!("auction won item delete failed: {e}"),
            );
        }
    }

    /// `SendAuctionExpiredMail`: the item back to the
    /// seller. Removes the item from the auction map.
    pub(super) fn send_auction_expired_mail(&mut self, auction: &crate::auction::AuctionEntry) {
        let Some(item) = self.auction_items.get(&auction.item_guid_low).cloned() else {
            self.log.out(
                Level::Error,
                &format!("auction item {} not found, and lost", auction.item_guid_low),
            );
            return;
        };
        if let Some(session) = self.player_session.get(&auction.owner).copied() {
            let random_id = crate::auction::random_property_of(&item);
            self.reply_packet(
                session,
                crate::auction::owner_notification_packet(auction, false, random_id),
            );
        }
        let sent = self.send_auction_mail(
            auction.owner,
            auction.house.house_id,
            crate::auction::mail_subject(
                auction.item_template,
                crate::auction::mail_answer::EXPIRED,
            ),
            None,
            0,
            Some(item),
        );
        self.auction_items.remove(&auction.item_guid_low);
        if !sent
            && let Err(e) = self
                .deps
                .auction
                .delete_item_instance(auction.item_guid_low)
        {
            self.log.out(
                Level::Error,
                &format!("auction expired item delete failed: {e}"),
            );
        }
    }

    /// `HandleAuctionHelloOpcode`.
    fn on_auction_hello(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(raw) = reader.read_u64_le() else {
            return;
        };
        let guid = ObjectGuid::from_raw(raw);
        let Some((house, _)) = self.checked_auction_house(actor_low, guid) else {
            return;
        };
        self.reply_packet(id, crate::auction::hello_packet(guid, house.house_id));
    }

    /// `SendAuctionCommandResult` to one session.
    fn send_auction_result(
        &mut self,
        id: SessionId,
        auction: Option<&crate::auction::AuctionEntry>,
        action_id: u32,
        error_code: u32,
        inv_error: u32,
    ) {
        self.reply_packet(
            id,
            crate::auction::command_result_packet(auction, action_id, error_code, inv_error),
        );
    }

    /// `HandleAuctionSellItem`.
    #[allow(clippy::too_many_lines)]
    fn on_auction_sell(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use crate::auction::{action, error};
        let mut reader = packet.reader();
        let (Ok(auctioneer_raw), Ok(item_raw), Ok(bid), Ok(buyout), Ok(etime)) = (
            reader.read_u64_le(),
            reader.read_u64_le(),
            reader.read_u32_le(),
            reader.read_u32_le(),
            reader.read_u32_le(),
        ) else {
            return;
        };
        if bid == 0 || etime == 0 {
            return;
        }
        if bid > crate::auction::MAX_AUCTION_PRICE || buyout > crate::auction::MAX_AUCTION_PRICE {
            self.send_auction_result(id, None, action::STARTED, error::NOT_ENOUGH_MONEY, 0);
            return;
        }
        if buyout != 0 && bid > buyout {
            self.send_auction_result(id, None, action::STARTED, error::HIGHER_BID, 0);
            return;
        }
        let security = self
            .sessions
            .get(&id)
            .map_or(security::PLAYER, |entry| entry.auth.security);
        if !self.config.gm_allow_trades && security > security::PLAYER {
            self.send_auction_result(id, None, action::STARTED, error::RESTRICTED_ACCOUNT, 0);
            return;
        }
        if self.has_trial_restrictions(id) {
            self.send_auction_result(id, None, action::STARTED, error::RESTRICTED_ACCOUNT, 0);
            return;
        }
        let Some((house, house_index)) =
            self.checked_auction_house(actor_low, ObjectGuid::from_raw(auctioneer_raw))
        else {
            self.send_auction_result(id, None, action::STARTED, error::DATABASE, 0);
            return;
        };
        let account_id = self.sessions.get(&id).map_or(0, |entry| entry.account_id);
        let limit = self.config.auction_account_concurrent_limit;
        if limit != 0
            && self.auction_houses[house_index]
                .values()
                .filter(|entry| entry.owner_account == account_id)
                .count()
                >= limit as usize
        {
            self.reply_packet(
                id,
                build_sys_message("You have reached the limit of active auctions on your account."),
            );
            self.send_auction_result(id, None, action::STARTED, error::DATABASE, 0);
            return;
        }
        let etime_secs = etime.saturating_mul(60);
        if !matches!(
            etime_secs,
            crate::auction::MIN_AUCTION_TIME | 28_800 | 86_400
        ) {
            self.send_auction_result(id, None, action::STARTED, error::DATABASE, 0);
            return;
        }
        let item_guid = ObjectGuid::from_raw(item_raw);
        if item_raw == 0 {
            self.send_auction_result(id, None, action::STARTED, error::ITEM_NOT_FOUND, 0);
            return;
        }
        let item_low = item_guid.counter();
        if self.auction_items.contains_key(&item_low) {
            self.send_auction_result(
                id,
                None,
                action::STARTED,
                error::INVENTORY,
                crate::auction::EQUIP_ERR_ITEM_NOT_FOUND,
            );
            return;
        }
        let stored = match self.deps.trade.inventory_item(actor_low, item_low) {
            Ok(stored) => stored,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("auction sell item read failed: {e}"));
                None
            }
        };
        let Some(stored) = stored else {
            self.send_auction_result(
                id,
                None,
                action::STARTED,
                error::INVENTORY,
                crate::auction::EQUIP_ERR_ITEM_NOT_FOUND,
            );
            return;
        };
        let is_bank_pos = stored.bag == 0 && stored.slot >= 39;
        let proto = self
            .deps
            .world_stores
            .item_prototypes
            .get(stored.item_id)
            .cloned();
        let tradeable = proto
            .as_ref()
            .is_some_and(|proto| crate::trade::can_be_traded(&stored, proto));
        let conjured = proto.as_ref().is_some_and(|proto| proto.flags & 0x2 != 0);
        let loot_blocked = self.item_loot_blocks_trade(actor_low, item_low, stored.generated_loot);
        if is_bank_pos || !tradeable || loot_blocked || conjured || stored.duration != 0 {
            self.send_auction_result(
                id,
                None,
                action::STARTED,
                error::INVENTORY,
                crate::auction::EQUIP_ERR_ITEM_NOT_FOUND,
            );
            return;
        }
        let Some(proto) = proto else {
            return;
        };
        let deposit = crate::auction::auction_deposit(
            &house,
            etime_secs,
            proto.sell_price,
            stored.count,
            self.config.auction_deposit_min,
            self.config.rate_auction_deposit,
        );
        if self.player_money(actor_low).unwrap_or(0) < deposit {
            self.send_auction_result(id, None, action::STARTED, error::NOT_ENOUGH_MONEY, 0);
            return;
        }
        self.modify_money(actor_low, -i64::from(deposit));
        #[allow(clippy::cast_precision_loss)]
        let auction_time = (etime_secs as f32 * self.config.rate_auction_time) as u32;
        let now = unix_now_i64();
        let entry = crate::auction::AuctionEntry {
            id: self.next_auction_id,
            item_guid_low: item_low,
            item_template: stored.item_id,
            owner: actor_low,
            owner_account: account_id,
            start_bid: bid,
            bid: 0,
            buyout,
            locked_ip: self
                .sessions
                .get(&id)
                .map_or_else(String::new, |entry| entry.remote_ip.clone()),
            deposit_time: now,
            expire_time: now + i64::from(auction_time),
            bidder: 0,
            deposit,
            house,
        };
        self.next_auction_id = self.next_auction_id.saturating_add(1);
        let item_row = mangos_db::character_load::ItemInstanceRow {
            creator_guid: stored.creator_guid,
            gift_creator_guid: stored.gift_creator_guid,
            count: stored.count,
            duration: stored.duration,
            charges: stored.charges.clone(),
            flags: stored.flags,
            enchantments: stored.enchantments.clone(),
            random_property_id: stored.random_property_id,
            durability: stored.durability,
            text: stored.text,
            item_guid: stored.item_guid,
            item_id: stored.item_id,
            generated_loot: stored.generated_loot,
        };
        if let Err(e) = self.deps.auction.detach_inventory_item(actor_low, item_low) {
            self.log
                .out(Level::Error, &format!("auction detach failed: {e}"));
        }
        if let Err(e) = self.deps.auction.insert_auction(entry.to_stored()) {
            self.log
                .out(Level::Error, &format!("auction insert failed: {e}"));
        }
        self.auction_items.insert(item_low, item_row);
        self.auction_houses[house_index].insert(entry.id, entry.clone());
        self.send_auction_result(id, Some(&entry), action::STARTED, error::OK, 0);
    }

    /// `HandleAuctionPlaceBid`.
    #[allow(clippy::too_many_lines)]
    fn on_auction_bid(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use crate::auction::{action, error};
        let mut reader = packet.reader();
        let (Ok(auctioneer_raw), Ok(auction_id), Ok(price)) = (
            reader.read_u64_le(),
            reader.read_u32_le(),
            reader.read_u32_le(),
        ) else {
            return;
        };
        let security = self
            .sessions
            .get(&id)
            .map_or(security::PLAYER, |entry| entry.auth.security);
        if !self.config.gm_allow_trades && security > security::PLAYER {
            self.send_auction_result(id, None, action::BID_PLACED, error::RESTRICTED_ACCOUNT, 0);
            return;
        }
        if self.has_trial_restrictions(id) {
            self.send_auction_result(id, None, action::BID_PLACED, error::RESTRICTED_ACCOUNT, 0);
            return;
        }
        if auction_id == 0 || price == 0 {
            self.send_auction_result(id, None, action::BID_PLACED, error::ITEM_NOT_FOUND, 0);
            return;
        }
        let Some((_house, house_index)) =
            self.checked_auction_house(actor_low, ObjectGuid::from_raw(auctioneer_raw))
        else {
            self.send_auction_result(id, None, action::BID_PLACED, error::ITEM_NOT_FOUND, 0);
            return;
        };
        let Some(auction) = self.auction_houses[house_index].get(&auction_id).cloned() else {
            self.send_auction_result(id, None, action::BID_PLACED, error::ITEM_NOT_FOUND, 0);
            return;
        };
        if auction.owner == actor_low {
            self.send_auction_result(id, None, action::BID_PLACED, error::BID_OWN, 0);
            return;
        }
        let account_id = self.sessions.get(&id).map_or(0, |entry| entry.account_id);
        if !self.player_session.contains_key(&auction.owner) && auction.owner_account == account_id
        {
            self.send_auction_result(id, None, action::BID_PLACED, error::BID_OWN, 0);
            return;
        }
        if price < auction.start_bid {
            self.send_auction_result(id, None, action::BID_PLACED, error::BID_INCREMENT, 0);
            return;
        }
        if price <= auction.bid {
            self.send_auction_result(id, Some(&auction), action::BID_PLACED, error::HIGHER_BID, 0);
            return;
        }
        if (price < auction.buyout || auction.buyout == 0)
            && price < auction.bid.saturating_add(auction.out_bid())
        {
            self.send_auction_result(
                id,
                Some(&auction),
                action::BID_PLACED,
                error::BID_INCREMENT,
                0,
            );
            return;
        }
        if price > self.player_money(actor_low).unwrap_or(0) {
            return;
        }
        let is_buyout = !(price < auction.buyout || auction.buyout == 0);
        // Charge (difference only when raising an own
        // bid), refund the outbid bidder by mail.
        if is_buyout {
            if actor_low == auction.bidder {
                self.modify_money(
                    actor_low,
                    -i64::from(auction.buyout.saturating_sub(auction.bid)),
                );
            } else {
                self.modify_money(actor_low, -i64::from(auction.buyout));
                if auction.bidder != 0 {
                    self.send_auction_outbid_mail(&auction);
                }
            }
        } else if actor_low == auction.bidder {
            self.modify_money(actor_low, -i64::from(price.saturating_sub(auction.bid)));
        } else {
            self.modify_money(actor_low, -i64::from(price));
            if auction.bidder != 0 {
                self.send_auction_outbid_mail(&auction);
            }
        }
        if is_buyout {
            let mut won = auction.clone();
            won.bidder = actor_low;
            won.bid = auction.buyout;
            self.send_auction_successful_mail(&won);
            self.send_auction_won_mail(&won);
            self.send_auction_result(id, Some(&won), action::BID_PLACED, error::OK, 0);
            self.auction_houses[house_index].remove(&auction_id);
            if let Err(e) = self.deps.auction.delete_auction(auction_id) {
                self.log
                    .out(Level::Error, &format!("auction delete failed: {e}"));
            }
            return;
        }
        let updated = {
            let Some(entry) = self.auction_houses[house_index].get_mut(&auction_id) else {
                return;
            };
            entry.bidder = actor_low;
            entry.bid = price;
            entry.clone()
        };
        if let Some(owner_session) = self.player_session.get(&auction.owner).copied() {
            let random_id = self
                .auction_items
                .get(&auction.item_guid_low)
                .map_or(0, crate::auction::random_property_of);
            self.reply_packet(
                owner_session,
                crate::auction::owner_notification_packet(&updated, false, random_id),
            );
        }
        if let Err(e) = self.deps.auction.update_bid(auction_id, actor_low, price) {
            self.log
                .out(Level::Error, &format!("auction bid update failed: {e}"));
        }
        self.send_auction_result(id, Some(&updated), action::BID_PLACED, error::OK, 0);
    }

    /// `HandleAuctionRemoveItem`.
    fn on_auction_remove(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use crate::auction::{action, error};
        let mut reader = packet.reader();
        let (Ok(auctioneer_raw), Ok(auction_id)) = (reader.read_u64_le(), reader.read_u32_le())
        else {
            return;
        };
        let Some((_house, house_index)) =
            self.checked_auction_house(actor_low, ObjectGuid::from_raw(auctioneer_raw))
        else {
            return;
        };
        let auction = self.auction_houses[house_index].get(&auction_id).cloned();
        let Some(auction) = auction.filter(|entry| entry.owner == actor_low) else {
            self.send_auction_result(id, None, action::REMOVED, error::DATABASE, 0);
            return;
        };
        let Some(item) = self.auction_items.get(&auction.item_guid_low).cloned() else {
            self.send_auction_result(
                id,
                None,
                action::REMOVED,
                error::INVENTORY,
                crate::auction::EQUIP_ERR_ITEM_NOT_FOUND,
            );
            return;
        };
        if auction.bidder > 0 {
            let cut = auction.auction_cut(self.config.rate_auction_cut);
            if self.player_money(actor_low).unwrap_or(0) < cut {
                return;
            }
            self.send_auction_cancelled_bidder_mail(&auction);
            self.modify_money(actor_low, -i64::from(cut));
        }
        self.send_auction_mail(
            actor_low,
            auction.house.house_id,
            crate::auction::mail_subject(
                auction.item_template,
                crate::auction::mail_answer::CANCELED,
            ),
            None,
            0,
            Some(item),
        );
        self.send_auction_result(id, Some(&auction), action::REMOVED, error::OK, 0);
        if let Err(e) = self.deps.auction.delete_auction(auction_id) {
            self.log
                .out(Level::Error, &format!("auction delete failed: {e}"));
        }
        self.auction_items.remove(&auction.item_guid_low);
        self.auction_houses[house_index].remove(&auction_id);
    }

    /// House entries in `OrderedAuctionMap` order
    /// (buyout, then insertion ≈ auction id).
    fn ordered_auctions(&self, house_index: usize) -> Vec<crate::auction::AuctionEntry> {
        let mut ordered: Vec<crate::auction::AuctionEntry> =
            self.auction_houses[house_index].values().cloned().collect();
        ordered.sort_by_key(|entry| (entry.buyout, entry.id));
        ordered
    }

    /// Sends one auction list result packet.
    fn send_auction_list(
        &mut self,
        id: SessionId,
        opcode: u16,
        infos: &[Vec<u8>],
        count: u32,
        total: u32,
    ) {
        let mut writer = PacketWriter::new();
        writer.write_u32_le(count);
        for info in infos {
            writer.write_bytes(info);
        }
        writer.write_u32_le(total);
        let mut packet = WorldPacket::new(opcode);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    /// One `BuildAuctionInfo` block, if the item row
    /// exists.
    fn auction_info_bytes(
        &self,
        entry: &crate::auction::AuctionEntry,
        now: i64,
    ) -> Option<Vec<u8>> {
        let item = self.auction_items.get(&entry.item_guid_low)?;
        let mut writer = PacketWriter::new();
        crate::auction::write_auction_info(&mut writer, entry, item, now);
        Some(writer.into_vec())
    }

    /// `HandleAuctionListItems` (synchronous; see the
    /// auction module docs).
    fn on_auction_list(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(auctioneer_raw) = reader.read_u64_le() else {
            return;
        };
        let Ok(list_from) = reader.read_u32_le() else {
            return;
        };
        let searched = reader.read_cstring();
        let (Ok(level_min), Ok(level_max)) = (reader.read_u8(), reader.read_u8()) else {
            return;
        };
        let (Ok(slot_id), Ok(main), Ok(sub), Ok(quality)) = (
            reader.read_u32_le(),
            reader.read_u32_le(),
            reader.read_u32_le(),
            reader.read_u32_le(),
        ) else {
            return;
        };
        let Ok(usable) = reader.read_u8() else {
            return;
        };
        let Some((_house, house_index)) =
            self.checked_auction_house(actor_low, ObjectGuid::from_raw(auctioneer_raw))
        else {
            return;
        };
        let query = crate::auction::ListQuery {
            list_from,
            searched_name: searched,
            level_min,
            level_max,
            slot_id,
            main_category: main,
            sub_category: sub,
            quality,
            usable,
        };
        let remote_ip = self
            .sessions
            .get(&id)
            .map_or_else(String::new, |entry| entry.remote_ip.clone());
        let now = unix_now_i64();
        let ordered = self.ordered_auctions(house_index);
        let mut infos: Vec<Vec<u8>> = Vec::new();
        let (mut count, mut total) = (0u32, 0u32);
        if query.is_unfiltered() {
            total = u32::try_from(ordered.len()).unwrap_or(u32::MAX);
            for entry in ordered.iter().skip(list_from as usize) {
                if !entry.is_available_for(&remote_ip) {
                    continue;
                }
                if let Some(bytes) = self.auction_info_bytes(entry, now) {
                    infos.push(bytes);
                }
                count += 1;
                if count >= 50 {
                    break;
                }
            }
        } else {
            for entry in &ordered {
                let Some(item) = self.auction_items.get(&entry.item_guid_low) else {
                    continue;
                };
                let Some(proto) = self
                    .deps
                    .world_stores
                    .item_prototypes
                    .get(item.item_id)
                    .cloned()
                else {
                    continue;
                };
                if !query.matches(&proto) || !entry.is_available_for(&remote_ip) {
                    continue;
                }
                if count < 50 && total >= list_from {
                    count += 1;
                    let mut writer = PacketWriter::new();
                    crate::auction::write_auction_info(&mut writer, entry, item, now);
                    infos.push(writer.into_vec());
                }
                total += 1;
            }
        }
        self.send_auction_list(
            id,
            opcode_id::SMSG_AUCTION_LIST_RESULT,
            &infos,
            count,
            total,
        );
    }

    /// `HandleAuctionListOwnerItems`.
    fn on_auction_list_owner(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let (Ok(auctioneer_raw), Ok(list_from)) = (reader.read_u64_le(), reader.read_u32_le())
        else {
            return;
        };
        let Some((_house, house_index)) =
            self.checked_auction_house(actor_low, ObjectGuid::from_raw(auctioneer_raw))
        else {
            return;
        };
        let account_id = self.sessions.get(&id).map_or(0, |entry| entry.account_id);
        let now = unix_now_i64();
        let mut infos: Vec<Vec<u8>> = Vec::new();
        let (mut count, mut total) = (0u32, 0u32);
        let entries: Vec<crate::auction::AuctionEntry> = self.auction_houses[house_index]
            .values()
            .filter(|entry| entry.owner_account == account_id && entry.owner == actor_low)
            .cloned()
            .collect();
        for entry in &entries {
            total += 1;
            if count < 50 && total > list_from {
                if let Some(bytes) = self.auction_info_bytes(entry, now) {
                    infos.push(bytes);
                    count += 1;
                }
            }
        }
        self.send_auction_list(
            id,
            opcode_id::SMSG_AUCTION_OWNER_LIST_RESULT,
            &infos,
            count,
            total,
        );
    }

    /// `HandleAuctionListBidderItems`.
    fn on_auction_list_bidder(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let (Ok(auctioneer_raw), Ok(list_from), Ok(outbidded_count)) = (
            reader.read_u64_le(),
            reader.read_u32_le(),
            reader.read_u32_le(),
        ) else {
            return;
        };
        let mut outbidded_ids: Vec<u32> = Vec::new();
        let expected = 16usize.saturating_add((outbidded_count as usize).saturating_mul(4));
        if packet.body().len() == expected {
            for _ in 0..outbidded_count {
                match reader.read_u32_le() {
                    Ok(auction_id) => outbidded_ids.push(auction_id),
                    Err(_) => break,
                }
            }
        }
        let Some((_house, house_index)) =
            self.checked_auction_house(actor_low, ObjectGuid::from_raw(auctioneer_raw))
        else {
            return;
        };
        let now = unix_now_i64();
        let mut infos: Vec<Vec<u8>> = Vec::new();
        let (mut count, mut total) = (0u32, 0u32);
        for auction_id in &outbidded_ids {
            if let Some(entry) = self.auction_houses[house_index].get(auction_id).cloned() {
                total += 1;
                if count < 50 && total > list_from {
                    if let Some(bytes) = self.auction_info_bytes(&entry, now) {
                        infos.push(bytes);
                        count += 1;
                    }
                }
            }
        }
        let entries: Vec<crate::auction::AuctionEntry> = self.auction_houses[house_index]
            .values()
            .filter(|entry| entry.bidder == actor_low)
            .cloned()
            .collect();
        for entry in &entries {
            total += 1;
            if count < 50 && total > list_from {
                if let Some(bytes) = self.auction_info_bytes(entry, now) {
                    infos.push(bytes);
                    count += 1;
                }
            }
        }
        self.send_auction_list(
            id,
            opcode_id::SMSG_AUCTION_BIDDER_LIST_RESULT,
            &infos,
            count,
            total,
        );
    }
}
