//! Trade packet handlers (`TradeHandler.cpp`; S-57B).
//! Behavior-neutral S-57B move from `world_actor.rs`: `impl World`
//! blocks, same owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Trade opcode dispatch (`TradeHandler.cpp`).
    /// The stun/taxi and logging-out gates are not
    /// ported (those states live outside the actor);
    /// alive/distance/team/trial gates are.
    pub(super) fn on_trade_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some(actor_low) = self.actor_low(id) else {
            return;
        };
        match packet.opcode() {
            opcode_id::CMSG_INITIATE_TRADE => self.on_initiate_trade(id, actor_low, packet),
            opcode_id::CMSG_BEGIN_TRADE => self.on_begin_trade(id, actor_low),
            opcode_id::CMSG_BUSY_TRADE => {
                self.trade_cancel(actor_low, true, crate::trade::status::BUSY);
            }
            opcode_id::CMSG_IGNORE_TRADE => {
                self.trade_cancel(actor_low, true, crate::trade::status::IGNORE_YOU);
            }
            opcode_id::CMSG_CANCEL_TRADE => {
                self.trade_cancel(actor_low, true, crate::trade::status::TRADE_CANCELED);
            }
            opcode_id::CMSG_SET_TRADE_GOLD => self.on_set_trade_gold(actor_low, packet),
            opcode_id::CMSG_SET_TRADE_ITEM => self.on_set_trade_item(id, actor_low, packet),
            opcode_id::CMSG_CLEAR_TRADE_ITEM => self.on_clear_trade_item(actor_low, packet),
            opcode_id::CMSG_UNACCEPT_TRADE => {
                if self.trades.contains_key(&actor_low) {
                    self.trade_set_accepted(actor_low, false, true);
                }
            }
            opcode_id::CMSG_ACCEPT_TRADE => self.on_accept_trade(id, actor_low, packet),
            _ => {}
        }
    }

    /// Partner guid low of a live trade side.
    fn trade_partner_low(&self, owner_low: u32) -> Option<u32> {
        self.trades
            .get(&owner_low)
            .map(|trade| ObjectGuid::from_raw(trade.partner_guid).counter())
    }

    /// `SendTradeStatus` to one session.
    fn send_trade_status(&mut self, id: SessionId, status: u32) {
        self.reply_packet(id, crate::trade::status_packet(status));
    }

    /// `TradeData::SetAccepted`.
    fn trade_set_accepted(&mut self, owner_low: u32, state: bool, crosssend: bool) {
        let Some(trade) = self.trades.get_mut(&owner_low) else {
            return;
        };
        trade.accepted = state;
        if state {
            return;
        }
        let partner_low = ObjectGuid::from_raw(trade.partner_guid).counter();
        let target_low = if crosssend { partner_low } else { owner_low };
        if let Some(target) = self.player_session.get(&target_low).copied() {
            self.send_trade_status(target, crate::trade::status::BACK_TO_TRADE);
        }
    }

    /// `TradeData::Update(for_trader = true)`: the
    /// owner's window state to the partner.
    fn trade_send_update(&mut self, owner_low: u32) {
        let Some(trade) = self.trades.get(&owner_low).cloned() else {
            return;
        };
        let partner_low = ObjectGuid::from_raw(trade.partner_guid).counter();
        let Some(partner_session) = self.player_session.get(&partner_low).copied() else {
            return;
        };
        let mut views: [Option<crate::trade::TradeItemView>; crate::trade::TRADE_SLOT_COUNT] =
            std::array::from_fn(|_| None);
        for (index, offered) in trade.items.iter().enumerate() {
            let Some(offered) = offered else { continue };
            match self.deps.trade.inventory_item(owner_low, offered.item_low) {
                Ok(Some(row)) => {
                    if let Some(proto) = self
                        .deps
                        .world_stores
                        .item_prototypes
                        .get(row.item_id)
                        .cloned()
                    {
                        views[index] = Some(crate::trade::TradeItemView::from_stored(&row, &proto));
                    }
                }
                Ok(None) => {}
                Err(e) => self
                    .log
                    .out(Level::Error, &format!("trade item read failed: {e}")),
            }
        }
        self.reply_packet(
            partner_session,
            crate::trade::extended_packet(true, trade.money, &views),
        );
    }

    /// The modification prelude shared by set-item /
    /// clear-item / set-gold: partner un-accepts and
    /// both modification stamps refresh.
    fn trade_touch(&mut self, actor_low: u32, partner_low: u32, now: i64) {
        self.trade_set_accepted(partner_low, false, false);
        if let Some(trade) = self.trades.get_mut(&partner_low) {
            trade.last_modification = now;
        }
        if let Some(trade) = self.trades.get_mut(&actor_low) {
            trade.last_modification = now;
        }
    }

    /// `TradeData::SetItem` (spell clears are no-ops
    /// while trade spells are unported).
    fn trade_set_item(
        &mut self,
        actor_low: u32,
        partner_low: u32,
        slot: usize,
        item: Option<crate::trade::TradeItem>,
    ) {
        {
            let Some(trade) = self.trades.get_mut(&actor_low) else {
                return;
            };
            if trade.items[slot] == item {
                return;
            }
            trade.items[slot] = item;
        }
        self.trade_set_accepted(actor_low, false, false);
        self.trade_set_accepted(partner_low, false, false);
        self.trade_send_update(actor_low);
    }

    /// `Player::TradeCancel`.
    pub(super) fn trade_cancel(&mut self, actor_low: u32, sendback: bool, status: u32) {
        let Some(trade) = self.trades.remove(&actor_low) else {
            return;
        };
        let partner_low = ObjectGuid::from_raw(trade.partner_guid).counter();
        self.trades.remove(&partner_low);
        if sendback && let Some(actor_session) = self.player_session.get(&actor_low).copied() {
            self.send_trade_status(actor_session, status);
        }
        if let Some(partner_session) = self.player_session.get(&partner_low).copied() {
            self.send_trade_status(partner_session, status);
        }
    }

    /// 3D distance between two live players (`None`
    /// when either is missing or on another map).
    fn players_distance(&self, a_low: u32, b_low: u32) -> Option<f32> {
        let map = self.maps.get(self.player_map.get(&a_low)?)?;
        if self.player_map.get(&b_low) != self.player_map.get(&a_low) {
            return None;
        }
        let a = map.player(player_guid(a_low))?.unit.world.position();
        let b = map.player(player_guid(b_low))?.unit.world.position();
        let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
        Some((dx * dx + dy * dy + dz * dz).sqrt())
    }

    /// Whether a live player is alive.
    fn player_alive(&self, guid_low: u32) -> bool {
        self.player_map
            .get(&guid_low)
            .and_then(|map_id| self.maps.get(map_id))
            .and_then(|map| map.player(player_guid(guid_low)))
            .is_some_and(|player| player.unit.is_alive())
    }

    /// `SendNotification(lang_id)`.
    fn send_notification(&mut self, id: SessionId, lang_id: u32) {
        let locale = self.sessions.get(&id).map_or(0, |entry| entry.auth.locale);
        let text = self
            .strings
            .get(money_as_i32(lang_id))
            .map_or("", |entry| entry.text(locale));
        let mut writer = PacketWriter::new();
        writer.write_cstring(text);
        let mut packet = WorldPacket::new(opcode_id::SMSG_NOTIFICATION);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    /// `HandleInitiateTradeOpcode`.
    #[allow(clippy::too_many_lines)]
    fn on_initiate_trade(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use crate::trade::status;
        if self.trades.contains_key(&actor_low) {
            return;
        }
        let mut reader = packet.reader();
        let Ok(raw) = reader.read_u64_le() else {
            return;
        };
        let other_guid = ObjectGuid::from_wire_raw(raw);
        if !self.player_alive(actor_low) {
            self.send_trade_status(id, status::YOU_DEAD);
            return;
        }
        // `IsLogingOut` has no actor state yet.
        let Some(&map_id) = self.player_map.get(&actor_low) else {
            self.send_trade_status(id, status::TARGET_TO_FAR);
            return;
        };
        let other = self
            .maps
            .get(&map_id)
            .and_then(|map| map.player(other_guid))
            .map(|player| (player.unit.is_alive(), player.unit.race()));
        let Some((other_alive, other_race)) = other else {
            self.send_trade_status(id, status::NO_TARGET);
            return;
        };
        let other_low = other_guid.counter();
        if other_low == actor_low || self.trades.contains_key(&other_low) {
            self.send_trade_status(id, status::BUSY);
            return;
        }
        if !other_alive {
            self.send_trade_status(id, status::TARGET_DEAD);
            return;
        }
        let Some(other_session) = self.player_session.get(&other_low).copied() else {
            self.send_trade_status(id, status::NO_TARGET);
            return;
        };
        if !self.config.allow_two_side_interaction_trade {
            let my_team = self
                .player_name_race_of(actor_low)
                .map_or(0, |(_, race)| self.team_id_for_race(race));
            if self.team_id_for_race(other_race) != my_team {
                self.send_trade_status(id, status::WRONG_FACTION);
                return;
            }
        }
        match self.players_distance(actor_low, other_low) {
            Some(distance) if distance <= crate::trade::TRADE_DISTANCE => {}
            _ => {
                self.send_trade_status(id, status::TARGET_TO_FAR);
                return;
            }
        }
        if self.has_trial_restrictions(id) || self.has_trial_restrictions(other_session) {
            self.send_trade_status(id, status::TRIAL_ACCOUNT);
            return;
        }
        self.trades.insert(
            actor_low,
            crate::trade::TradeData::new(player_guid(other_low).raw()),
        );
        self.trades.insert(
            other_low,
            crate::trade::TradeData::new(player_guid(actor_low).raw()),
        );
        self.reply_packet(
            other_session,
            crate::trade::begin_trade_packet(player_guid(actor_low).raw()),
        );
        // Bot trade auto-flow (`OnTradeRequested`):
        // service-backed requests begin + accept.
        if self.bots.contains_key(&other_low) {
            let now_s = u64::try_from(unix_now_i64()).unwrap_or(0);
            if self.bot_services.should_accept_trade(
                player_guid(other_low),
                player_guid(actor_low),
                now_s,
            ) {
                self.send_trade_status(id, status::OPEN_WINDOW);
                self.trade_set_accepted(other_low, true, false);
            }
        }
    }

    /// `HandleBeginTradeOpcode`.
    fn on_begin_trade(&mut self, id: SessionId, actor_low: u32) {
        let Some(partner_low) = self.trade_partner_low(actor_low) else {
            return;
        };
        if let Some(partner_session) = self.player_session.get(&partner_low).copied() {
            self.send_trade_status(partner_session, crate::trade::status::OPEN_WINDOW);
        }
        self.send_trade_status(id, crate::trade::status::OPEN_WINDOW);
    }

    /// Both trade sides exist (`GetTradeData` +
    /// trader's data checks in the set handlers).
    fn trade_pair(&self, actor_low: u32) -> Option<u32> {
        let partner_low = self.trade_partner_low(actor_low)?;
        self.trades
            .contains_key(&partner_low)
            .then_some(partner_low)
    }

    /// `HandleSetTradeGoldOpcode`.
    fn on_set_trade_gold(&mut self, actor_low: u32, packet: &WorldPacket) {
        let Some(partner_low) = self.trade_pair(actor_low) else {
            return;
        };
        let mut reader = packet.reader();
        let Ok(gold) = reader.read_u32_le() else {
            return;
        };
        if self
            .player_money(actor_low)
            .is_some_and(|money| gold > money)
        {
            return;
        }
        let now = unix_now_i64();
        self.trade_touch(actor_low, partner_low, now);
        // `TradeData::SetMoney`.
        {
            let Some(trade) = self.trades.get_mut(&actor_low) else {
                return;
            };
            if trade.money == gold {
                return;
            }
            trade.money = gold;
        }
        self.trade_set_accepted(actor_low, false, false);
        self.trade_set_accepted(partner_low, false, false);
        self.trade_send_update(actor_low);
    }

    /// `HandleSetTradeItemOpcode`.
    fn on_set_trade_item(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use crate::trade::status;
        let Some(partner_low) = self.trade_pair(actor_low) else {
            return;
        };
        let mut reader = packet.reader();
        let (Ok(trade_slot), Ok(bag), Ok(slot)) =
            (reader.read_u8(), reader.read_u8(), reader.read_u8())
        else {
            return;
        };
        if usize::from(trade_slot) >= crate::trade::TRADE_SLOT_COUNT {
            self.send_trade_status(id, status::TRADE_CANCELED);
            return;
        }
        let row = match self
            .deps
            .trade
            .item_at_pos(actor_low, u32::from(bag), u32::from(slot))
        {
            Ok(row) => row,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("trade item read failed: {e}"));
                None
            }
        };
        let Some(row) = row else {
            self.send_trade_status(id, status::TRADE_CANCELED);
            return;
        };
        if usize::from(trade_slot) != crate::trade::TRADE_SLOT_NONTRADED {
            let tradeable = self
                .deps
                .world_stores
                .item_prototypes
                .get(row.item_id)
                .cloned()
                .is_some_and(|proto| crate::trade::can_be_traded(&row, &proto));
            if !tradeable
                || self.item_loot_blocks_trade(actor_low, row.item_guid, row.generated_loot)
            {
                self.send_trade_status(id, status::TRADE_CANCELED);
                return;
            }
        }
        if crate::trade::is_bank_pos(u32::from(bag), u32::from(slot)) {
            self.send_trade_status(id, status::TRADE_CANCELED);
            return;
        }
        if self
            .trades
            .get(&actor_low)
            .is_some_and(|trade| trade.has_item(row.item_guid))
        {
            self.send_trade_status(id, status::TRADE_CANCELED);
            return;
        }
        let now = unix_now_i64();
        self.trade_touch(actor_low, partner_low, now);
        self.trade_set_item(
            actor_low,
            partner_low,
            usize::from(trade_slot),
            Some(crate::trade::TradeItem {
                item_low: row.item_guid,
                bag: row.bag,
                slot: row.slot,
            }),
        );
    }

    /// `HandleClearTradeItemOpcode`.
    fn on_clear_trade_item(&mut self, actor_low: u32, packet: &WorldPacket) {
        let Some(partner_low) = self.trade_pair(actor_low) else {
            return;
        };
        let mut reader = packet.reader();
        let Ok(trade_slot) = reader.read_u8() else {
            return;
        };
        if usize::from(trade_slot) >= crate::trade::TRADE_SLOT_COUNT {
            return;
        }
        let now = unix_now_i64();
        self.trade_touch(actor_low, partner_low, now);
        self.trade_set_item(actor_low, partner_low, usize::from(trade_slot), None);
    }

    /// `HandleAcceptTradeOpcode` (trade spells and
    /// the bot-service hook unported; see the module
    /// docs in `trade.rs`).
    #[allow(clippy::too_many_lines)]
    fn on_accept_trade(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use crate::trade::status;
        if packet.reader().read_u32_le().is_err() {
            return;
        }
        let Some(my_trade) = self.trades.get(&actor_low).cloned() else {
            return;
        };
        let now = unix_now_i64();
        // `time_t` seconds granularity: the delay
        // compares whole seconds times 1000, exactly
        // like the fork's `difftime` expression.
        if (now - my_trade.last_modification).saturating_mul(1000)
            < crate::trade::SCAM_PREVENTION_DELAY_MS
        {
            self.send_trade_status(id, status::BACK_TO_TRADE);
            return;
        }
        if let Some(trade) = self.trades.get_mut(&actor_low) {
            trade.last_modification = now;
        }
        let partner_low = ObjectGuid::from_raw(my_trade.partner_guid).counter();
        let Some(his_trade) = self.trades.get(&partner_low).cloned() else {
            return;
        };
        let Some(partner_session) = self.player_session.get(&partner_low).copied() else {
            return;
        };
        self.trade_set_accepted(actor_low, true, false);
        match self.players_distance(actor_low, partner_low) {
            Some(distance) if distance <= crate::trade::TRADE_DISTANCE => {}
            _ => {
                self.send_trade_status(id, status::TARGET_TO_FAR);
                return;
            }
        }
        let my_money = self.player_money(actor_low).unwrap_or(0);
        let his_money = self.player_money(partner_low).unwrap_or(0);
        if my_trade.money > my_money {
            self.send_notification(id, crate::trade::LANG_NOT_ENOUGH_GOLD);
            self.trade_set_accepted(actor_low, false, true);
            return;
        }
        if his_trade.money > his_money {
            self.send_notification(partner_session, crate::trade::LANG_NOT_ENOUGH_GOLD);
            self.trade_set_accepted(partner_low, false, true);
            return;
        }
        let max_money = i64::from(MAX_MONEY_AMOUNT);
        if (i64::from(my_money) + i64::from(his_trade.money) - i64::from(my_trade.money)
            > max_money)
            || (i64::from(his_money) + i64::from(my_trade.money) - i64::from(his_trade.money)
                > max_money)
        {
            self.send_trade_status(id, status::TRADE_CANCELED);
            return;
        }
        if !self.config.gm_allow_trades {
            let is_gm = |session: SessionId| {
                self.sessions
                    .get(&session)
                    .is_some_and(|entry| entry.auth.security > security::PLAYER)
            };
            if is_gm(id) || is_gm(partner_session) {
                self.send_trade_status(id, status::TRADE_CANCELED);
                return;
            }
        }
        for (owner_low, trade) in [(actor_low, &my_trade), (partner_low, &his_trade)] {
            for offered in trade.traded_items() {
                let row = match self.deps.trade.inventory_item(owner_low, offered.item_low) {
                    Ok(row) => row,
                    Err(e) => {
                        self.log
                            .out(Level::Error, &format!("trade item read failed: {e}"));
                        None
                    }
                };
                let Some(row) = row else { continue };
                let tradeable = self
                    .deps
                    .world_stores
                    .item_prototypes
                    .get(row.item_id)
                    .cloned()
                    .is_some_and(|proto| crate::trade::can_be_traded(&row, &proto));
                if !tradeable
                    || self.item_loot_blocks_trade(owner_low, row.item_guid, row.generated_loot)
                {
                    self.send_trade_status(id, status::TRADE_CANCELED);
                    return;
                }
            }
        }
        if !his_trade.accepted {
            self.send_trade_status(partner_session, status::TRADE_ACCEPT);
            return;
        }
        self.complete_trade(id, actor_low, partner_low, partner_session, now);
    }

    /// The both-accepted tail of the accept handler:
    /// capacity test, item swap, money swap, cleanup.
    fn complete_trade(
        &mut self,
        id: SessionId,
        actor_low: u32,
        partner_low: u32,
        partner_session: SessionId,
        now: i64,
    ) {
        use crate::trade::status;
        let (Some(my_trade), Some(his_trade)) = (
            self.trades.get(&actor_low).cloned(),
            self.trades.get(&partner_low).cloned(),
        ) else {
            return;
        };
        self.send_trade_status(partner_session, status::TRADE_ACCEPT);
        let free_slots = |world: &Self, owner: u32| {
            world
                .deps
                .trade
                .free_backpack_slots(owner)
                .unwrap_or_else(|e| {
                    world
                        .log
                        .out(Level::Error, &format!("trade capacity read failed: {e}"));
                    0
                })
        };
        let my_capacity = free_slots(self, actor_low) + my_trade.traded_count();
        let his_capacity = free_slots(self, partner_low) + his_trade.traded_count();
        if his_trade.traded_count() > my_capacity {
            self.send_notification(id, crate::trade::LANG_NOT_FREE_TRADE_SLOTS);
            self.send_notification(
                partner_session,
                crate::trade::LANG_NOT_PARTNER_FREE_TRADE_SLOTS,
            );
            self.trade_reset_accepts(actor_low, partner_low, now);
            return;
        }
        if my_trade.traded_count() > his_capacity {
            self.send_notification(id, crate::trade::LANG_NOT_PARTNER_FREE_TRADE_SLOTS);
            self.send_notification(partner_session, crate::trade::LANG_NOT_FREE_TRADE_SLOTS);
            self.trade_reset_accepts(actor_low, partner_low, now);
            return;
        }
        // `MoveItems`, pairwise per slot.
        for slot in 0..crate::trade::TRADE_SLOT_TRADED_COUNT {
            self.move_traded_item(actor_low, partner_low, my_trade.items[slot]);
            self.move_traded_item(partner_low, actor_low, his_trade.items[slot]);
        }
        self.modify_money(actor_low, -i64::from(my_trade.money));
        self.modify_money(actor_low, i64::from(his_trade.money));
        self.modify_money(partner_low, -i64::from(his_trade.money));
        self.modify_money(partner_low, i64::from(my_trade.money));
        self.trades.remove(&actor_low);
        self.trades.remove(&partner_low);
        self.send_trade_status(partner_session, status::TRADE_COMPLETE);
        self.send_trade_status(id, status::TRADE_COMPLETE);
        self.bot_service_trade_completed(actor_low, partner_low, &my_trade, &his_trade);
    }

    /// `BotServiceMgr::OnTradeCompleted` delivery:
    /// portal casts triggered; enchant/transmute/
    /// mooncloth resolve to the fork's whisper +
    /// log (item application lands with item saves).
    fn bot_service_trade_completed(
        &mut self,
        actor_low: u32,
        partner_low: u32,
        my_trade: &crate::trade::TradeData,
        his_trade: &crate::trade::TradeData,
    ) {
        use mangos_bots::services::ServiceType;
        use mangos_spells::SpellRng as _;
        let (bot_low, player_low, gold_received) = if self.bots.contains_key(&partner_low) {
            (partner_low, actor_low, my_trade.money)
        } else if self.bots.contains_key(&actor_low) {
            (actor_low, partner_low, his_trade.money)
        } else {
            return;
        };
        let now_s = u64::try_from(unix_now_i64()).unwrap_or(0);
        let mut rng = WorldRng::from_entropy();
        let mut pick = |lo: u32, hi: u32| {
            #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
            {
                rng.irand(lo as i32, hi as i32) as u32
            }
        };
        let (actions, delivered) = self.bot_services.on_trade_completed(
            player_guid(bot_low),
            player_guid(player_low),
            gold_received,
            now_s,
            &mut pick,
        );
        self.apply_chat_actions(actions);
        let Some(req) = delivered else {
            return;
        };
        match req.service {
            ServiceType::Portal if req.spell_id != 0 => {
                if let Some(map) = self
                    .player_map
                    .get(&bot_low)
                    .copied()
                    .and_then(|id| self.maps.get_mut(&id))
                {
                    map.cast_spell(
                        player_guid(bot_low),
                        req.spell_id,
                        mangos_map::spells::CastTarget::SelfCast,
                        mangos_map::spells::CastOptions {
                            triggered: true,
                            triggered_by_aura: false,
                            skip_known: true,
                            cast_item: None,
                            custom_base_points: [None; 3],
                            triggered_by_aura_spell: 0,
                            triggered_by_spell: 0,
                        },
                    );
                }
                self.drain_map_events();
            }
            ServiceType::Enchant | ServiceType::Transmute | ServiceType::Mooncloth => {
                self.log.out(
                    Level::Detail,
                    &format!(
                        "BotServiceMgr: {:?} delivered by bot {bot_low} (spell {})",
                        req.service, req.spell_id
                    ),
                );
            }
            _ => {}
        }
    }

    /// The capacity-failure reset: both sides
    /// un-accept, partner's stamp refreshes.
    fn trade_reset_accepts(&mut self, actor_low: u32, partner_low: u32, now: i64) {
        self.trade_set_accepted(actor_low, false, false);
        self.trade_set_accepted(partner_low, false, false);
        if let Some(trade) = self.trades.get_mut(&partner_low) {
            trade.last_modification = now;
        }
    }

    /// One `MoveItems` transfer; failures only log,
    /// like the fork's store fallbacks.
    fn move_traded_item(
        &mut self,
        from_low: u32,
        to_low: u32,
        offered: Option<crate::trade::TradeItem>,
    ) {
        let Some(offered) = offered else {
            return;
        };
        let row = match self.deps.trade.inventory_item(from_low, offered.item_low) {
            Ok(Some(row)) => row,
            Ok(None) => return,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("trade item read failed: {e}"));
                return;
            }
        };
        let slot = match self.deps.trade.first_free_backpack_slot(to_low) {
            Ok(Some(slot)) => slot,
            Ok(None) => {
                self.log.out(
                    Level::Error,
                    &format!("trade: no backpack slot storing item {}", offered.item_low),
                );
                return;
            }
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("trade slot read failed: {e}"));
                return;
            }
        };
        let gift_creator = (row.gift_creator_guid != 0).then_some(from_low);
        if let Err(e) = self.deps.trade.move_item(
            from_low,
            to_low,
            offered.item_low,
            row.item_id,
            slot,
            gift_creator,
        ) {
            self.log
                .out(Level::Error, &format!("trade item move failed: {e}"));
        }
    }
}
