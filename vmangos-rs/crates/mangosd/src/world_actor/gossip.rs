//! Gossip packet handlers: `impl World` blocks, same owner; dispatch
//! order unchanged. Quest handlers stay for the later quest seam;
//! gossip arms call across to them.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Gossip-hello handler: a creature script may take over with its own
    /// menu; otherwise the default menu is prepared and sent. The interact
    /// gate runs inside the default arm (the script arm keeps its
    /// pre-existing ungated subset).
    pub(super) fn on_gossip_hello(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let Ok(npc_guid) = packet.reader().read_u64_le().map(ObjectGuid::from_wire_raw) else {
            self.log.out(
                Level::Debug,
                &format!("WORLD: CMSG_GOSSIP_HELLO actor {actor_low} unreadable npc guid"),
            );
            return;
        };
        let player = player_guid(actor_low);
        let menu = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.gossip_script_on_hello(player, npc_guid));
        if let Some(menu) = menu {
            // `PrepareQuestMenu` coverage: the oracle script hellos show
            // quest rows alongside the script menu whenever the creature
            // is a quest giver (dying archaeologist, nagmara, vael,
            // kromcrush, windsor, Krug, AQ collectors — each cited at
            // its gossip site). The quest rows ride the gossip message
            // instead of a second packet, same as the default arm.
            // `UNIT_NPC_FLAG_QUESTGIVER` (`UnitDefines.h`).
            const UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x2;
            let mut quests: Vec<(u32, u8)> = Vec::new();
            if let Some(map_id) = self.player_map.get(&actor_low).copied()
                && let Some(map) = self.maps.get(&map_id)
                && map.creature_npc_flags(npc_guid) & UNIT_NPC_FLAG_QUESTGIVER != 0
                && let Some(player) = map.player(player)
                && let Some(creature) = map.creature(npc_guid)
            {
                let entry = creature.original_entry;
                let stores = &self.deps.world_stores;
                let starts = quest_rel_starts(&stores.quest_relations, entry, false);
                let ends = quest_rel_ends(&stores.quest_relations, entry, false);
                quests = quest_prepare_menu(player, starts, ends, &stores.quest_templates);
            }
            self.send_gossip_menu_with_quests(id, npc_guid, &menu, &quests);
            return;
        }
        let Some(menu) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.gossip_default_hello(player, npc_guid))
        else {
            // Silent-miss diagnostic: covers the map-side interact gate
            // (`gossip_default_hello` None, e.g. out of range / dead /
            // missing creature) with entry, npc flags, and menu id.
            self.log_gossip_hello_miss(actor_low, npc_guid);
            return;
        };
        self.send_default_gossip_menu(id, actor_low, npc_guid, &menu);
    }

    /// Diagnostic for the silent default-hello miss: creature entry,
    /// npc flags, and gossip menu id when the creature resolves.
    fn log_gossip_hello_miss(&self, actor_low: u32, npc_guid: ObjectGuid) {
        use mangos_protocol::update_field_table::offsets;
        let detail = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.creature(npc_guid))
            .map_or_else(
                || "no creature".to_string(),
                |creature| {
                    let flags = creature
                        .unit
                        .world
                        .object
                        .values()
                        .get_u32(offsets::UNIT_NPC_FLAGS);
                    format!(
                        "entry {} npc_flags {flags:#x} menu {}",
                        creature.original_entry, creature.gossip_menu_id
                    )
                },
            );
        self.log.out(
            Level::Debug,
            &format!(
                "WORLD: CMSG_GOSSIP_HELLO actor {actor_low} npc {npc_guid} no menu ({detail})"
            ),
        );
    }

    /// Default-prepared menu gossip: assemble the quest menu
    /// actor-side, apply the send branches, store items for
    /// select.
    fn send_default_gossip_menu(
        &mut self,
        id: SessionId,
        actor_low: u32,
        npc_guid: ObjectGuid,
        menu: &mangos_map::gossip::DefaultGossipMenu,
    ) {
        let stores = &self.deps.world_stores;
        let mut quests: Vec<(u32, u8)> = Vec::new();
        if menu.can_see_quests
            && let Some(map) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get(&map_id))
            && let Some(player) = map.player(player_guid(actor_low))
            && let Some(creature) = map.creature(npc_guid)
        {
            let entry = creature.original_entry;
            let starts = quest_rel_starts(&stores.quest_relations, entry, false);
            let ends = quest_rel_ends(&stores.quest_relations, entry, false);
            quests = quest_prepare_menu(player, starts, ends, &stores.quest_templates);
        }
        if menu.just_discovered_node && quests.is_empty() {
            self.clear_gossip_menu(id);
            return;
        }
        // No gossip flag + quests + not a vendor: the
        // client expects the quest list instead (gossip redirect).
        if menu.npc_flags & 0x1 == 0 && !quests.is_empty() && menu.npc_flags & 0x4 == 0 {
            self.send_quest_list(id, actor_low, npc_guid);
            return;
        }
        if let Some(entry) = self.sessions.get_mut(&id) {
            entry.gossip_menu = Some((
                npc_guid,
                menu.items
                    .iter()
                    .cloned()
                    .map(StoredGossipItem::Default)
                    .collect(),
            ));
        }
        let mut writer = PacketWriter::new();
        write_guid(&mut writer, npc_guid);
        writer.write_u32_le(menu.text_id);
        writer.write_u32_le(u32::try_from(menu.items.len()).unwrap_or(0));
        for (index, item) in menu.items.iter().enumerate() {
            writer.write_u32_le(u32::try_from(index).unwrap_or(0));
            writer.write_u8(item.icon);
            writer.write_u8(u8::from(item.coded));
            writer.write_cstring(&item.text);
        }
        let quest_rows: Vec<_> = quests
            .iter()
            .filter_map(|(quest_id, icon)| {
                stores
                    .quest_templates
                    .get(*quest_id)
                    .map(|q| (*quest_id, *icon, q.quest_level, &q.title))
            })
            .collect();
        writer.write_u32_le(u32::try_from(quest_rows.len()).unwrap_or(0));
        for (quest_id, icon, quest_level, title) in &quest_rows {
            writer.write_u32_le(*quest_id);
            writer.write_u32_le(u32::from(*icon));
            writer.write_u32_le(*quest_level);
            writer.write_cstring(title);
        }
        let mut reply = WorldPacket::new(opcode_id::SMSG_GOSSIP_MESSAGE);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }

    /// Gossip-select handler: options index into the menu stored by
    /// `on_gossip_hello` (script select or the default select arm).
    pub(super) fn on_gossip_select_option(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let mut reader = packet.reader();
        let (Ok(npc_raw), Ok(option)) = (reader.read_u64_le(), reader.read_u32_le()) else {
            return;
        };
        let npc_guid = ObjectGuid::from_wire_raw(npc_raw);
        let Some(stored) = self
            .sessions
            .get(&id)
            .and_then(|e| e.gossip_menu.as_ref())
            .filter(|(guid, _)| *guid == npc_guid)
            .and_then(|(_, items)| items.get(option as usize).cloned())
        else {
            return;
        };
        let player = player_guid(actor_low);
        match stored {
            StoredGossipItem::Script { sender, action } => {
                let outcome = self
                    .player_map
                    .get(&actor_low)
                    .copied()
                    .and_then(|map_id| self.maps.get_mut(&map_id))
                    .and_then(|map| map.gossip_script_on_select(player, npc_guid, sender, action));
                match outcome {
                    Some(mangos_map::gossip::GossipSelectOutcome::ShowMenu(menu)) => {
                        self.send_gossip_menu(id, npc_guid, &menu);
                    }
                    Some(mangos_map::gossip::GossipSelectOutcome::Close) | None => {
                        self.clear_gossip_menu(id);
                        self.reply_packet(id, WorldPacket::new(opcode_id::SMSG_GOSSIP_COMPLETE));
                    }
                }
            }
            StoredGossipItem::Default(item) => {
                self.on_gossip_select_default(id, actor_low, npc_guid, &item);
            }
        }
    }

    /// Default-menu select outcomes (actor-side
    /// service packets for `Player::OnGossipSelect`).
    fn on_gossip_select_default(
        &mut self,
        id: SessionId,
        actor_low: u32,
        npc_guid: ObjectGuid,
        item: &mangos_map::gossip::DefaultGossipItem,
    ) {
        use mangos_map::gossip::DefaultGossipSelect as Sel;
        let player = player_guid(actor_low);
        let outcome = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .map(|map| map.gossip_default_select(player, npc_guid, item));
        let Some(outcome) = outcome else {
            return;
        };
        match outcome {
            Sel::Close => {
                self.clear_gossip_menu(id);
                self.reply_packet(id, WorldPacket::new(opcode_id::SMSG_GOSSIP_COMPLETE));
            }
            Sel::ShowMenu(menu) => {
                self.send_default_gossip_menu(id, actor_low, npc_guid, &menu);
            }
            Sel::QuestList => {
                self.clear_gossip_menu(id);
                self.send_quest_list(id, actor_low, npc_guid);
            }
            Sel::TrainerList => {
                self.clear_gossip_menu(id);
                let default_title = self
                    .strings
                    .get(51)
                    .map_or("", |entry| entry.text(0))
                    .to_owned();
                if let Some(map) = self
                    .player_map
                    .get(&actor_low)
                    .copied()
                    .and_then(|map_id| self.maps.get_mut(&map_id))
                {
                    map.send_trainer_list(player, npc_guid, &default_title);
                }
            }
            Sel::PetitionShowList => {
                self.clear_gossip_menu(id);
                self.reply_packet(id, WorldPacket::new(opcode_id::SMSG_GOSSIP_COMPLETE));
                let mut writer = PacketWriter::new();
                write_guid(&mut writer, npc_guid);
                writer.write_u8(1);
                writer.write_u32_le(1);
                writer.write_u32_le(mangos_db::petition::GUILD_CHARTER_ENTRY);
                writer.write_u32_le(CHARTER_DISPLAY_ID);
                writer.write_u32_le(CHARTER_COST);
                writer.write_u32_le(1);
                let mut reply = WorldPacket::new(opcode_id::SMSG_PETITION_SHOWLIST);
                reply.take_writer(writer);
                self.reply_packet(id, reply);
            }
            Sel::TabardActivate => {
                self.clear_gossip_menu(id);
                self.reply_packet(id, WorldPacket::new(opcode_id::SMSG_GOSSIP_COMPLETE));
                let mut writer = PacketWriter::new();
                write_guid(&mut writer, npc_guid);
                let mut reply = WorldPacket::new(opcode_id::MSG_TABARDVENDOR_ACTIVATE);
                reply.take_writer(writer);
                self.reply_packet(id, reply);
            }
            Sel::AuctionHello => {
                self.clear_gossip_menu(id);
                if let Some((house, _)) = self.checked_auction_house(actor_low, npc_guid) {
                    self.reply_packet(id, crate::auction::hello_packet(npc_guid, house.house_id));
                }
            }
            Sel::BattlefieldList(bg_type_id) => {
                self.clear_gossip_menu(id);
                self.bg_send_list(actor_low, npc_guid, bg_type_id);
            }
            Sel::BinderConfirm => {
                self.clear_gossip_menu(id);
                self.reply_packet(id, WorldPacket::new(opcode_id::SMSG_GOSSIP_COMPLETE));
                let mut writer = PacketWriter::new();
                write_guid(&mut writer, npc_guid);
                let mut reply = WorldPacket::new(opcode_id::SMSG_BINDER_CONFIRM);
                reply.take_writer(writer);
                self.reply_packet(id, reply);
            }
            Sel::Done => {}
        }
    }

    /// Gossip-menu wire shape (select follow-ups carry no quest rows —
    /// the oracle select arms clear the menus first) + menu state store.
    fn send_gossip_menu(
        &mut self,
        id: SessionId,
        npc_guid: ObjectGuid,
        menu: &mangos_map::gossip::GossipMenuData,
    ) {
        self.send_gossip_menu_with_quests(id, npc_guid, menu, &[]);
    }

    /// Script-hello menu send with quest rows (`PrepareQuestMenu`
    /// coverage — see `on_gossip_hello`).
    fn send_gossip_menu_with_quests(
        &mut self,
        id: SessionId,
        npc_guid: ObjectGuid,
        menu: &mangos_map::gossip::GossipMenuData,
        quests: &[(u32, u8)],
    ) {
        if let Some(entry) = self.sessions.get_mut(&id) {
            entry.gossip_menu = Some((
                npc_guid,
                menu.items
                    .iter()
                    .map(|i| StoredGossipItem::Script {
                        sender: i.sender,
                        action: i.action,
                    })
                    .collect(),
            ));
        }
        let mut writer = PacketWriter::new();
        write_guid(&mut writer, npc_guid);
        writer.write_u32_le(menu.text_id);
        writer.write_u32_le(u32::try_from(menu.items.len()).unwrap_or(0));
        for (index, item) in menu.items.iter().enumerate() {
            writer.write_u32_le(u32::try_from(index).unwrap_or(0));
            writer.write_u8(item.icon);
            writer.write_u8(0);
            writer.write_cstring(&item.text);
        }
        let quest_rows: Vec<_> = quests
            .iter()
            .filter_map(|(quest_id, icon)| {
                self.deps
                    .world_stores
                    .quest_templates
                    .get(*quest_id)
                    .map(|q| (*quest_id, *icon, q.quest_level, &q.title))
            })
            .collect();
        writer.write_u32_le(u32::try_from(quest_rows.len()).unwrap_or(0));
        for (quest_id, icon, quest_level, title) in &quest_rows {
            writer.write_u32_le(*quest_id);
            writer.write_u32_le(u32::from(*icon));
            writer.write_u32_le(*quest_level);
            writer.write_cstring(title);
        }
        let mut reply = WorldPacket::new(opcode_id::SMSG_GOSSIP_MESSAGE);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }

    pub(super) fn clear_gossip_menu(&mut self, id: SessionId) {
        if let Some(entry) = self.sessions.get_mut(&id) {
            entry.gossip_menu = None;
        }
    }
}
