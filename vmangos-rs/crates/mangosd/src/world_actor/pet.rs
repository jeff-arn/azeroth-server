//! Pet packet handlers (`PetHandler.cpp`; S-57B).
//! Behavior-neutral S-57B move from `world_actor.rs`: `impl World`
//! blocks, same owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Map + owner guid for pet handlers.
    fn pet_context(&mut self, actor_low: u32) -> Option<(&mut mangos_map::map::Map, ObjectGuid)> {
        let map_key = self.player_map.get(&actor_low).copied()?;
        let map = self.maps.get_mut(&map_key)?;
        Some((map, player_guid(actor_low)))
    }

    /// `HandlePetAction` (command / reaction / spell
    /// arms; charmed-player arm unmodeled with charm).
    pub(super) fn on_pet_action(&mut self, actor_low: u32, packet: &WorldPacket) {
        use mangos_map::pets::{ACT_COMMAND, ACT_REACTION};
        let mut reader = packet.reader();
        let (Ok(pet_raw), Ok(data), Ok(target_raw)) = (
            reader.read_u64_le(),
            reader.read_u32_le(),
            reader.read_u64_le(),
        ) else {
            return;
        };
        let pet = ObjectGuid::from_wire_raw(pet_raw);
        let target = ObjectGuid::from_wire_raw(target_raw);
        let action = data & 0x00FF_FFFF;
        let flag = data >> 24;
        let Some((map, owner)) = self.pet_context(actor_low) else {
            return;
        };
        if map.pet_owner(pet).is_none() {
            return;
        }
        match flag {
            ACT_COMMAND => {
                #[allow(clippy::cast_possible_truncation)]
                map.pet_command(
                    owner,
                    pet,
                    action as u8,
                    (target != ObjectGuid::EMPTY).then_some(target),
                );
            }
            ACT_REACTION => {
                #[allow(clippy::cast_possible_truncation)]
                map.pet_set_react(owner, pet, action as u8);
            }
            // ACT_DISABLED / ACT_PASSIVE / ACT_ENABLED:
            // spell cast through the bar.
            _ => {
                map.pet_cast_spell(
                    owner,
                    pet,
                    action,
                    (target != ObjectGuid::EMPTY).then_some(target),
                );
            }
        }
        self.drain_map_events();
    }

    /// `HandlePetAbandon`: hunter pets are deleted,
    /// summoned pets dismissed (kept `NOT_IN_SLOT`).
    pub(super) fn on_pet_abandon(&mut self, actor_low: u32, packet: &WorldPacket) {
        let Ok(guid_raw) = packet.reader().read_u64_le() else {
            return;
        };
        let pet = ObjectGuid::from_wire_raw(guid_raw);
        let Some((map, owner)) = self.pet_context(actor_low) else {
            return;
        };
        map.pet_abandon(owner, pet);
        self.drain_map_events();
    }

    /// Pet-rename handler (validation subset: length/alphabetic;
    /// reserved/profane lists and strict-language masks unmodeled — the
    /// invalid-name reply body is empty).
    pub(super) fn on_pet_rename(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(guid_raw) = reader.read_u64_le() else {
            return;
        };
        let name = reader.read_cstring();
        let pet = ObjectGuid::from_wire_raw(guid_raw);
        let valid =
            (1..=12).contains(&name.chars().count()) && name.chars().all(char::is_alphabetic);
        if !valid {
            self.reply_packet(
                id,
                WorldPacket::with_body(opcode_id::SMSG_PET_NAME_INVALID, Vec::new()),
            );
            return;
        }
        let Some((map, owner)) = self.pet_context(actor_low) else {
            return;
        };
        map.pet_rename(owner, pet, name);
        self.drain_map_events();
    }

    /// Pet-name-query handler.
    pub(super) fn on_pet_name_query(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let mut reader = packet.reader();
        let (Ok(pet_number), Ok(guid_raw)) = (reader.read_u32_le(), reader.read_u64_le()) else {
            return;
        };
        let pet = ObjectGuid::from_wire_raw(guid_raw);
        let Some(map_key) = self.player_map.get(&actor_low).copied() else {
            return;
        };
        let Some(map) = self.maps.get(&map_key) else {
            return;
        };
        let Some((name, timestamp, number)) = map.pet_name_query(pet) else {
            return;
        };
        if number != pet_number {
            return;
        }
        let mut payload = mangos_protocol::buffer::PacketWriter::new();
        payload.write_u32_le(pet_number);
        payload.write_cstring(&name);
        payload.write_u32_le(timestamp);
        self.reply_packet(
            id,
            WorldPacket::with_body(opcode_id::SMSG_PET_NAME_QUERY_RESPONSE, payload.into_vec()),
        );
    }

    /// `HandlePetSetAction` (1-2 position/data pairs;
    /// the fork derives the count from packet size).
    pub(super) fn on_pet_set_action(&mut self, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(guid_raw) = reader.read_u64_le() else {
            return;
        };
        let pet = ObjectGuid::from_wire_raw(guid_raw);
        let count = if packet.body().len() == 24 { 2 } else { 1 };
        let mut updates: Vec<(u32, u32)> = Vec::new();
        for _ in 0..count {
            let (Ok(position), Ok(data)) = (reader.read_u32_le(), reader.read_u32_le()) else {
                return;
            };
            updates.push((position, data));
        }
        let Some((map, owner)) = self.pet_context(actor_low) else {
            return;
        };
        map.pet_set_action(owner, pet, &updates);
        self.drain_map_events();
    }

    /// Pet-cast-spell handler (unit-target subset of spell-cast targets,
    /// same layout as the player cast path).
    pub(super) fn on_pet_cast_spell(&mut self, actor_low: u32, packet: &WorldPacket) {
        let body = packet.body();
        if body.len() < 14 {
            return;
        }
        let pet =
            ObjectGuid::from_wire_raw(u64::from_le_bytes(body[0..8].try_into().unwrap_or([0; 8])));
        let spell_id = u32::from_le_bytes([body[8], body[9], body[10], body[11]]);
        let mask = u16::from_le_bytes([body[12], body[13]]);
        let target = if mask & 0x0002 != 0 {
            ObjectGuid::read_packed(&body[14..]).ok().map(|(g, _)| g)
        } else {
            None
        };
        let Some((map, owner)) = self.pet_context(actor_low) else {
            return;
        };
        map.pet_cast_spell(owner, pet, spell_id, target);
        self.drain_map_events();
    }

    /// Pet-stop-attack handler.
    pub(super) fn on_pet_stop_attack(&mut self, actor_low: u32, packet: &WorldPacket) {
        let Ok(guid_raw) = packet.reader().read_u64_le() else {
            return;
        };
        let pet = ObjectGuid::from_wire_raw(guid_raw);
        let Some((map, owner)) = self.pet_context(actor_low) else {
            return;
        };
        map.pet_stop_attack(owner, pet);
        self.drain_map_events();
    }

    /// Pet-spell-autocast handler.
    pub(super) fn on_pet_spell_autocast(&mut self, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let (Ok(guid_raw), Ok(spell_id), Ok(state)) =
            (reader.read_u64_le(), reader.read_u32_le(), reader.read_u8())
        else {
            return;
        };
        let pet = ObjectGuid::from_wire_raw(guid_raw);
        let Some((map, owner)) = self.pet_context(actor_low) else {
            return;
        };
        map.pet_set_autocast(owner, pet, spell_id, state != 0);
        self.drain_map_events();
    }

    /// `HandlePetCancelAura` (guid + spell): the oracle
    /// removal is ungated (`SpellHandler.cpp:476`), so
    /// this rides the ungated primitive, not the
    /// handler-gated `cancel_aura`.
    pub(super) fn on_pet_cancel_aura(&mut self, actor_low: u32, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let (Ok(guid_raw), Ok(spell_id)) = (reader.read_u64_le(), reader.read_u32_le()) else {
            return;
        };
        let pet = ObjectGuid::from_wire_raw(guid_raw);
        let Some((map, owner)) = self.pet_context(actor_low) else {
            return;
        };
        if map.pet_owner(pet) == Some(owner) {
            map.remove_auras_due_to_spell(pet, spell_id);
        }
        self.drain_map_events();
    }
}
