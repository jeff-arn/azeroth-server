//! Item/loot/vendor/death packet handlers: vendor/trainer/taxi/
//! stable arms plus death flow; `impl World` blocks, same owner;
//! dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Inventory slot packets (all work map-local in
    /// `mangos_map::inventory`).
    #[allow(clippy::too_many_lines)] // one item-opcode relay
    pub(super) fn on_item_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        use mangos_map::inventory::InvPos;
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let mut reader = packet.reader();
        let read_u8 = |reader: &mut mangos_protocol::buffer::PacketReader<'_>| reader.read_u8();
        match packet.opcode() {
            opcode_id::CMSG_SWAP_INV_ITEM => {
                let (Ok(src_slot), Ok(dst_slot)) = (read_u8(&mut reader), read_u8(&mut reader))
                else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.swap_inv_item(guid, src_slot, dst_slot);
                }
            }
            opcode_id::CMSG_SWAP_ITEM => {
                let (Ok(dst_bag), Ok(dst_slot), Ok(src_bag), Ok(src_slot)) = (
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                ) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.swap_item_packet(
                        guid,
                        InvPos::new(src_bag, src_slot),
                        InvPos::new(dst_bag, dst_slot),
                    );
                }
            }
            opcode_id::CMSG_AUTOEQUIP_ITEM => {
                let (Ok(src_bag), Ok(src_slot)) = (read_u8(&mut reader), read_u8(&mut reader))
                else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.auto_equip_item(guid, InvPos::new(src_bag, src_slot));
                }
            }
            opcode_id::CMSG_AUTOEQUIP_ITEM_SLOT => {
                let (Ok(raw), Ok(dst_slot)) = (reader.read_u64_le(), read_u8(&mut reader)) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.auto_equip_item_slot(guid, ObjectGuid::from_raw(raw), dst_slot);
                }
            }
            opcode_id::CMSG_SPLIT_ITEM => {
                let (Ok(src_bag), Ok(src_slot), Ok(dst_bag), Ok(dst_slot), Ok(count)) = (
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                ) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.split_item(
                        guid,
                        InvPos::new(src_bag, src_slot),
                        InvPos::new(dst_bag, dst_slot),
                        count,
                    );
                }
            }
            opcode_id::CMSG_DESTROYITEM => {
                let (Ok(bag), Ok(slot), Ok(count)) = (
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                ) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                // data1..3 ignored.
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.destroy_item(guid, InvPos::new(bag, slot), count);
                }
            }
            opcode_id::CMSG_AUTOBANK_ITEM => {
                let (Ok(src_bag), Ok(src_slot)) = (read_u8(&mut reader), read_u8(&mut reader))
                else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.auto_bank_item(guid, InvPos::new(src_bag, src_slot));
                }
            }
            opcode_id::CMSG_AUTOSTORE_BAG_ITEM => {
                let (Ok(src_bag), Ok(src_slot), Ok(dst_bag)) = (
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                    read_u8(&mut reader),
                ) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.auto_store_bag_item(guid, InvPos::new(src_bag, src_slot), dst_bag);
                }
            }
            opcode_id::CMSG_AUTOSTORE_BANK_ITEM => {
                let (Ok(src_bag), Ok(src_slot)) = (read_u8(&mut reader), read_u8(&mut reader))
                else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.auto_store_bank_item(guid, InvPos::new(src_bag, src_slot));
                }
            }
            opcode_id::CMSG_SET_AMMO => {
                let Ok(ammo) = reader.read_u32_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.set_ammo(guid, ammo);
                }
            }
            // Read-item and wrap-item (`ItemHandler.cpp:441/1152`,
            // F4): map-local arms; replies and equip errors arrive
            // as map events. The page *content* stays the query
            // arm's missing-page deviation (data lane owns the
            // page-text store); the wrap while-casting gate stays
            // a recorded narrowing (no cast-state read map-side).
            opcode_id::CMSG_READ_ITEM => {
                let body = packet.body();
                if body.len() < 2 {
                    self.bad_packet(id, packet.opcode());
                    return;
                }
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.read_item(guid, body[0], body[1]);
                }
            }
            opcode_id::CMSG_WRAP_ITEM => {
                let body = packet.body();
                if body.len() < 4 {
                    self.bad_packet(id, packet.opcode());
                    return;
                }
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.wrap_item(guid, body[0], body[1], body[2], body[3]);
                }
            }
            _ => return,
        }
        self.drain_map_events();
    }

    /// Loot packets (creature arms; all work map-local in
    /// `mangos_map::loot`).
    pub(super) fn on_loot_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let mut reader = packet.reader();
        let guid_of = ObjectGuid::from_raw;
        match packet.opcode() {
            opcode_id::CMSG_LOOT => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                // S9: a creature open on a full WNL session with the
                // loot family on may merge nearby corpses; the map
                // reports the merged window and one gated `AL` line
                // announces it. Every other open takes the stock path.
                self.on_loot_open_maybe_merged(id, map_key, guid, raw);
            }
            opcode_id::CMSG_LOOT_RELEASE => {
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.handle_loot_release(guid);
                }
            }
            opcode_id::CMSG_LOOT_MONEY => {
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.handle_loot_money(guid);
                }
            }
            opcode_id::CMSG_AUTOSTORE_LOOT_ITEM => {
                let Ok(slot) = reader.read_u8() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.handle_autostore_loot_item(guid, slot);
                }
            }
            opcode_id::CMSG_OPEN_ITEM => {
                let (Ok(bag), Ok(slot)) = (reader.read_u8(), reader.read_u8()) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                let quest_reward = Arc::clone(&self.deps.quest_reward);
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.handle_open_item(guid, bag, slot, &mut |item_low| {
                        quest_reward.gift_unwrap(item_low)
                    });
                }
            }
            opcode_id::CMSG_LOOT_MASTER_GIVE => {
                let (Ok(loot), Ok(slot), Ok(target)) =
                    (reader.read_u64_le(), reader.read_u8(), reader.read_u64_le())
                else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.handle_loot_master_give(guid, guid_of(loot), slot, guid_of(target));
                }
            }
            opcode_id::CMSG_LOOT_ROLL => {
                let (Ok(target), Ok(slot), Ok(choice)) =
                    (reader.read_u64_le(), reader.read_u32_le(), reader.read_u8())
                else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.handle_loot_roll(guid, guid_of(target), slot, choice);
                }
            }
            _ => {}
        }
    }

    /// Vendor packets (all work map-local in
    /// `mangos_map::vendor`).
    #[allow(clippy::too_many_lines)]
    pub(super) fn on_vendor_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        use mangos_map::inventory::{BAG_MAIN, NULL_SLOT};
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let mut reader = packet.reader();
        let guid_of = |raw: u64| ObjectGuid::from_raw(raw);
        match packet.opcode() {
            opcode_id::CMSG_LIST_INVENTORY => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.send_list_inventory(guid, guid_of(raw));
                }
            }
            opcode_id::CMSG_BUY_ITEM => {
                let (Ok(vendor), Ok(item), Ok(count), Ok(_in_backpack)) = (
                    reader.read_u64_le(),
                    reader.read_u32_le(),
                    reader.read_u8(),
                    reader.read_u8(),
                ) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.buy_item_from_vendor(
                        guid,
                        guid_of(vendor),
                        item,
                        count,
                        BAG_MAIN,
                        NULL_SLOT,
                    );
                }
            }
            opcode_id::CMSG_BUY_ITEM_IN_SLOT => {
                let (Ok(vendor), Ok(item), Ok(bag), Ok(bag_slot), Ok(count)) = (
                    reader.read_u64_le(),
                    reader.read_u32_le(),
                    reader.read_u64_le(),
                    reader.read_u8(),
                    reader.read_u8(),
                ) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.buy_item_in_slot(
                        guid,
                        guid_of(vendor),
                        item,
                        guid_of(bag),
                        bag_slot,
                        count,
                    );
                }
            }
            opcode_id::CMSG_SELL_ITEM => {
                let (Ok(vendor), Ok(item), Ok(count)) =
                    (reader.read_u64_le(), reader.read_u64_le(), reader.read_u8())
                else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.sell_item(guid, guid_of(vendor), guid_of(item), count);
                }
            }
            opcode_id::CMSG_BUYBACK_ITEM => {
                let (Ok(vendor), Ok(slot)) = (reader.read_u64_le(), reader.read_u32_le()) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.buyback_item(guid, guid_of(vendor), slot);
                }
            }
            opcode_id::CMSG_BANKER_ACTIVATE => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.banker_activate(guid, guid_of(raw));
                }
            }
            opcode_id::CMSG_BUY_BANK_SLOT => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.buy_bank_slot(guid, guid_of(raw));
                }
            }
            opcode_id::MSG_LIST_STABLED_PETS => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.list_stabled_pets(guid, guid_of(raw));
                }
            }
            opcode_id::CMSG_STABLE_PET => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.stable_pet(guid, guid_of(raw));
                }
            }
            opcode_id::CMSG_UNSTABLE_PET => {
                let (Ok(raw), Ok(pet_number)) = (reader.read_u64_le(), reader.read_u32_le()) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.unstable_pet(guid, guid_of(raw), pet_number);
                }
            }
            opcode_id::CMSG_BUY_STABLE_SLOT => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.buy_stable_slot(guid, guid_of(raw));
                }
            }
            opcode_id::CMSG_STABLE_REVIVE_PET => {
                // No-op handler: empty.
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.stable_revive_pet(guid);
                }
            }
            opcode_id::CMSG_STABLE_SWAP_PET => {
                let (Ok(raw), Ok(pet_number)) = (reader.read_u64_le(), reader.read_u32_le()) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.stable_swap_pet(guid, guid_of(raw), pet_number);
                }
            }
            opcode_id::CMSG_REPAIR_ITEM => {
                let (Ok(vendor), Ok(item)) = (reader.read_u64_le(), reader.read_u64_le()) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.repair_item(guid, guid_of(vendor), guid_of(item));
                }
            }
            opcode_id::CMSG_TRAINER_LIST => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                // Trainer-hello string (51), default locale.
                let default_title = self
                    .strings
                    .get(51)
                    .map_or("", |entry| entry.text(0))
                    .to_owned();
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.send_trainer_list(guid, guid_of(raw), &default_title);
                }
            }
            opcode_id::CMSG_TRAINER_BUY_SPELL => {
                let (Ok(trainer), Ok(spell_id)) = (reader.read_u64_le(), reader.read_u32_le())
                else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.trainer_buy_spell(guid, guid_of(trainer), spell_id);
                }
            }
            opcode_id::CMSG_LEARN_TALENT => {
                let (Ok(talent_id), Ok(rank)) = (reader.read_u32_le(), reader.read_u32_le()) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.learn_talent(guid, talent_id, rank);
                }
            }
            opcode_id::MSG_TALENT_WIPE_CONFIRM => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.handle_talent_wipe_confirm(guid, guid_of(raw));
                }
            }
            opcode_id::CMSG_TAXINODE_STATUS_QUERY => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.send_taxi_status(guid, guid_of(raw));
                }
            }
            opcode_id::CMSG_TAXIQUERYAVAILABLENODES => {
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.taxi_query_available_nodes(guid, guid_of(raw));
                }
            }
            opcode_id::CMSG_ACTIVATETAXI => {
                let (Ok(npc), Ok(from), Ok(to)) = (
                    reader.read_u64_le(),
                    reader.read_u32_le(),
                    reader.read_u32_le(),
                ) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.activate_taxi_from_npc(guid, &[from, to], guid_of(npc));
                }
            }
            opcode_id::CMSG_ACTIVATETAXIEXPRESS => {
                let (Ok(npc), Ok(_total_cost), Ok(node_count)) = (
                    reader.read_u64_le(),
                    reader.read_u32_le(),
                    reader.read_u32_le(),
                ) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                let mut nodes = Vec::new();
                for _ in 0..node_count {
                    let Ok(node) = reader.read_u32_le() else {
                        self.bad_packet(id, packet.opcode());
                        return;
                    };
                    nodes.push(node);
                }
                if nodes.is_empty() {
                    return;
                }
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.activate_taxi_from_npc(guid, &nodes, guid_of(npc));
                }
            }
            _ => return,
        }
        self.drain_map_events();
    }

    /// Death-flow packets: repop request, reclaim corpse, spirit-healer
    /// activate (map-local work in `mangos_map::death`; the spirit
    /// resurrect's cross-map graveyard compare runs here).
    pub(super) fn on_death_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        match packet.opcode() {
            opcode_id::CMSG_REPOP_REQUEST => {
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.repop_request(guid);
                }
            }
            opcode_id::CMSG_RECLAIM_CORPSE => {
                let mut reader = packet.reader();
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                let corpse_guid = ObjectGuid::from_raw(raw);
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.reclaim_corpse(guid, corpse_guid);
                }
            }
            opcode_id::CMSG_RESURRECT_RESPONSE => {
                // Full guid + status byte; an empty resurrector guid is the
                // anticheat case and is dropped here.
                let mut reader = packet.reader();
                let (Ok(raw), Ok(status)) = (reader.read_u64_le(), reader.read_u8()) else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.resurrect_response(guid, ObjectGuid::from_raw(raw), status != 0);
                }
            }
            opcode_id::CMSG_SPIRIT_HEALER_ACTIVATE => {
                let mut reader = packet.reader();
                let Ok(raw) = reader.read_u64_le() else {
                    self.bad_packet(id, packet.opcode());
                    return;
                };
                self.on_spirit_healer_activate(id, map_key, guid, ObjectGuid::from_raw(raw));
            }
            _ => return,
        }
        self.drain_map_events();
    }

    /// `SendSpiritResurrect`: validate the healer,
    /// resurrect with sickness, spawn bones wherever
    /// the corpse lives, and teleport to the corpse's
    /// graveyard when it differs from the ghost's.
    fn on_spirit_healer_activate(
        &mut self,
        id: SessionId,
        map_key: MapKey,
        guid: ObjectGuid,
        npc_guid: ObjectGuid,
    ) {
        let healer_ok = self
            .maps
            .get(&map_key)
            .and_then(|map| map.spirit_healer_position(guid, npc_guid))
            .is_some();
        if !healer_ok {
            return;
        }
        let team = self
            .maps
            .get(&map_key)
            .and_then(|map| map.player_team_of(guid));
        // Corpse graveyard (corpse may live on another
        // map, e.g. the instance the player died in).
        let mut corpse_key: Option<MapKey> = None;
        let mut corpse_grave = None;
        if let Some(team) = team {
            let keys: Vec<MapKey> = self.maps.keys().copied().collect();
            for key in keys {
                let found = self
                    .maps
                    .get_mut(&key)
                    .and_then(|map| map.corpse_location_for(guid));
                if let Some((pos, zone, area)) = found {
                    corpse_key = Some(key);
                    corpse_grave = self
                        .maps
                        .get_mut(&key)
                        .and_then(|map| map.graveyard_for(pos, team, zone, area));
                    break;
                }
            }
        }
        let ghost_grave = self
            .maps
            .get_mut(&map_key)
            .and_then(|map| map.player_graveyard(guid));
        if let Some(map) = self.maps.get_mut(&map_key) {
            map.spirit_healer_resurrect(guid);
        }
        if let Some(key) = corpse_key
            && let Some(map) = self.maps.get_mut(&key)
        {
            map.spawn_corpse_bones_for(guid);
        }
        self.drain_map_events();
        if let Some(gy) = corpse_grave
            && corpse_grave != ghost_grave
        {
            let dest =
                mangos_movement::movement_info::Position::new(gy.x, gy.y, gy.z, gy.orientation);
            self.teleport_player(id, gy.map_id, dest);
        }
    }
}
