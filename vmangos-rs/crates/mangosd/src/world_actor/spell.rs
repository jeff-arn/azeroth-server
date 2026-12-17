//! Spell/combat packet handlers: `impl World` blocks, same
//! owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Cast-spell target parse: spell id + targets (u16 mask; SELF=0 or
    /// UNIT packed guid). Unknown/unsupported target forms drop silently
    /// like the unknown-spell arm: u16 mask, unit packed GUID, then
    /// source/destination locations in field order (GO GUIDs
    /// are skipped over; string targets are unsupported). A destination
    /// wins over the unit target when both are present; corpse and
    /// item targets follow in that order.
    fn parse_cast_target(body: &[u8], offset: usize) -> Option<mangos_map::spells::CastTarget> {
        use mangos_map::spells::CastTarget;
        let mask = u16::from_le_bytes([*body.get(offset)?, *body.get(offset + 1)?]);
        let mut pos = offset + 2;
        let mut unit = None;
        let mut dest = None;
        let read_guid = |body: &[u8], pos: &mut usize| -> Option<ObjectGuid> {
            let (guid, taken) = ObjectGuid::read_packed(body.get(*pos..)?).ok()?;
            *pos += taken;
            Some(guid)
        };
        if mask & 0x0002 != 0 {
            unit = Some(read_guid(body, &mut pos)?);
        }
        if mask & 0x0800 != 0 {
            read_guid(body, &mut pos)?; // gameobject
        }
        let mut corpse = None;
        if mask & (0x0200 | 0x8000) != 0 {
            corpse = Some(read_guid(body, &mut pos)?);
        }
        // `TARGET_FLAG_ITEM` (0x10) / `TARGET_FLAG_TRADE_ITEM`
        // (0x1000): the spell's item target (`getItemTarget`,
        // e.g. Heavy Armor Kit 2833). F2/D47: carried as
        // `CastTarget::Item`, resolved against the caster's
        // inventory at check time.
        let mut item = None;
        if mask & (0x0010 | 0x1000) != 0 {
            item = Some(read_guid(body, &mut pos)?);
        }
        if mask & 0x0020 != 0 {
            pos = pos.checked_add(12).filter(|p| *p <= body.len())?;
        }
        if mask & 0x0040 != 0 {
            let read_f32 = |at: usize| -> Option<f32> {
                body.get(at..at + 4)
                    .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            };
            dest = Some(mangos_movement::movement_info::Position::new(
                read_f32(pos)?,
                read_f32(pos + 4)?,
                read_f32(pos + 8)?,
                0.0,
            ));
        }
        if mask & 0x2000 != 0 {
            return None; // string targets unsupported
        }
        if let Some(pos) = dest {
            Some(CastTarget::Dest(pos))
        } else if let Some(guid) = unit {
            Some(CastTarget::Unit(guid))
        } else if let Some(guid) = corpse {
            Some(CastTarget::Corpse(guid))
        } else if let Some(guid) = item {
            Some(CastTarget::Item(guid))
        } else if mask == 0 {
            Some(CastTarget::SelfCast)
        } else {
            None
        }
    }

    pub(super) fn on_cast_spell(&mut self, id: SessionId, packet: &WorldPacket) {
        use mangos_map::spells::CastOptions;
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let body = packet.body();
        if body.len() < 6 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let spell_id = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
        let Some(target) = Self::parse_cast_target(body, 4) else {
            self.bad_packet(id, packet.opcode());
            return;
        };
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        map.cast_spell(guid, spell_id, target, CastOptions::default());
        self.drain_map_events();
    }

    /// Self-resurrect (`SpellHandler.cpp:508`, F4): the
    /// `PLAYER_SELF_RES_SPELL` field casts on the player (normal
    /// non-triggered cast like the oracle), then clears. Only
    /// the 1.6.1+ field arm exists at this build; the setter
    /// (soulstone-style resurrection spells) lands with the
    /// aura/spell lane that grants it. Skips the handler-only
    /// known check (EXC-GAT-10): C++ casts direct, bypassing
    /// `HandleCastSpellOpcode`, so an untaught soulstone victim
    /// still resurrects instead of silent-dropping.
    pub(super) fn on_self_res(&mut self, id: SessionId) {
        use mangos_map::spells::{CastOptions, CastTarget};
        use mangos_protocol::update_field_table::offsets;
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let spell = self
            .maps
            .get(&map_key)
            .and_then(|map| map.player(guid))
            .map_or(0, |player| {
                player
                    .unit
                    .world
                    .object
                    .values()
                    .get_u32(offsets::PLAYER_SELF_RES_SPELL)
            });
        if spell == 0 {
            return;
        }
        if let Some(map) = self.maps.get_mut(&map_key) {
            map.cast_spell(
                guid,
                spell,
                CastTarget::SelfCast,
                CastOptions {
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(player) = map.player_mut(guid) {
                player
                    .unit
                    .values()
                    .set_u32(offsets::PLAYER_SELF_RES_SPELL, 0);
            }
        }
        self.drain_map_events();
    }

    /// Use-item handler: gates over the inventory baseline, then every
    /// `ON_USE` prototype spell cast through the map with a cast item
    /// (first non-triggered). Recorded subsets: trade state, shapeshift
    /// form gate, honor rank, proficiency-skill arm, the
    /// required-target table (no store loaded), item-use aura interrupts,
    /// and item/GO/location cast targets are unmodeled.
    #[allow(clippy::too_many_lines)] // one use-item handler
    pub(super) fn on_use_item(&mut self, id: SessionId, packet: &WorldPacket) {
        use mangos_map::spells::{CastItemCtx, CastOptions};
        // Inventory-result subset.
        const EQUIP_ERR_CANT_EQUIP_LEVEL: u8 = 1;
        const EQUIP_ERR_CANT_EQUIP_SKILL: u8 = 2;
        const EQUIP_ERR_NO_PROFICIENCY: u8 = 8;
        const EQUIP_ERR_NEVER_USE: u8 = 10;
        const EQUIP_ERR_ITEM_NOT_FOUND: u8 = 23;
        const EQUIP_ERR_YOU_ARE_DEAD: u8 = 38;
        const EQUIP_ERR_NOT_IN_COMBAT: u8 = 60;
        const EQUIP_ERR_CANT_EQUIP_REPUTATION: u8 = 64;

        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let body = packet.body();
        if body.len() < 5 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let (bag_index, slot, spell_slot) = (body[0], body[1], body[2]);
        let actor_low = guid.counter();
        let fail = |this: &mut Self, result: u8, item: ObjectGuid, required_level: u32| {
            this.reply_packet(id, equip_error_packet(result, item, required_level));
        };

        // Resolve the item and player facts in one
        // baseline snapshot (`GetItemByPos`).
        let snapshot = {
            let Some(player) = self
                .maps
                .get(&map_key)
                .and_then(|map| map.player(player_guid(actor_low)))
            else {
                return;
            };
            let inv = &player.deferred.inventory;
            let row = if bag_index == 255 {
                inv.iter().find(|r| r.bag == 0 && r.slot == slot)
            } else {
                inv.iter()
                    .find(|r| r.bag == 0 && r.slot == bag_index)
                    .and_then(|bag_row| {
                        inv.iter()
                            .find(|r| r.bag == bag_row.item.item_guid && r.slot == slot)
                    })
            }
            .cloned();
            (
                row,
                player.unit.is_alive(),
                player.unit.level(),
                player.unit.class(),
                player.unit.race(),
                player.unit.is_in_combat(),
            )
        };
        let (row, alive, level, class, race, in_combat) = snapshot;
        let Some(row) = row else {
            fail(self, EQUIP_ERR_ITEM_NOT_FOUND, ObjectGuid::EMPTY, 0);
            return;
        };
        let item_guid = ObjectGuid::with_entry(mangos_guid::HighGuid::ITEM, 0, row.item.item_guid);
        let Some(proto) = self
            .deps
            .world_stores
            .item_prototypes
            .get(row.item.item_id)
            .cloned()
        else {
            fail(self, EQUIP_ERR_ITEM_NOT_FOUND, item_guid, 0);
            return;
        };
        if usize::from(spell_slot) >= proto.spells.len()
            || proto.spells[usize::from(spell_slot)].spell_id == 0
            || proto.spells[usize::from(spell_slot)].trigger != 0
        {
            fail(self, EQUIP_ERR_ITEM_NOT_FOUND, item_guid, 0);
            return;
        }
        let equipped = row.bag == 0 && row.slot < 19;
        if proto.inventory_type != 0 && !equipped {
            fail(self, EQUIP_ERR_ITEM_NOT_FOUND, item_guid, 0);
            return;
        }
        // `CanUseItem` subset.
        if !alive {
            fail(self, EQUIP_ERR_YOU_ARE_DEAD, item_guid, 0);
            return;
        }
        let class_mask = 1u32 << u32::from(class.saturating_sub(1));
        let race_mask = 1u32 << u32::from(race.saturating_sub(1));
        if proto.allowable_class & class_mask == 0 || proto.allowable_race & race_mask == 0 {
            fail(self, EQUIP_ERR_NEVER_USE, item_guid, 0);
            return;
        }
        let (skill_ok, has_required_spell, rep_rank) = {
            let Some(player) = self
                .maps
                .get(&map_key)
                .and_then(|map| map.player(player_guid(actor_low)))
            else {
                return;
            };
            let skill_value = if proto.required_skill == 0 {
                None
            } else {
                Some(
                    player
                        .deferred
                        .skills
                        .iter()
                        .find(|s| s.skill == proto.required_skill)
                        .map_or(0, |s| s.value),
                )
            };
            let has_spell = proto.required_spell == 0
                || player
                    .deferred
                    .spells
                    .iter()
                    .any(|s| s.spell == proto.required_spell);
            let rank = if proto.required_reputation_faction != 0 {
                reputation_rank(
                    player,
                    &self.deps.world_stores.factions,
                    proto.required_reputation_faction,
                )
            } else {
                0
            };
            (skill_value, has_spell, rank)
        };
        if let Some(value) = skill_ok {
            if value == 0 {
                fail(self, EQUIP_ERR_NO_PROFICIENCY, item_guid, 0);
                return;
            }
            if value < proto.required_skill_rank {
                fail(self, EQUIP_ERR_CANT_EQUIP_SKILL, item_guid, 0);
                return;
            }
        }
        if !has_required_spell {
            fail(self, EQUIP_ERR_NO_PROFICIENCY, item_guid, 0);
            return;
        }
        if level < proto.required_level {
            fail(
                self,
                EQUIP_ERR_CANT_EQUIP_LEVEL,
                item_guid,
                proto.required_level,
            );
            return;
        }
        if proto.required_reputation_faction != 0 && rep_rank < proto.required_reputation_rank {
            fail(self, EQUIP_ERR_CANT_EQUIP_REPUTATION, item_guid, 0);
            return;
        }
        if in_combat {
            let non_combat = proto.spells.iter().any(|spell_row| {
                spell_row.spell_id != 0
                    && self
                        .deps
                        .world_stores
                        .spells
                        .get(spell_row.spell_id)
                        .is_some_and(|entry| entry.attributes & 0x1000_0000 != 0)
            });
            if non_combat {
                fail(self, EQUIP_ERR_NOT_IN_COMBAT, item_guid, 0);
                return;
            }
        }
        // Bind-on-use family binding
        // (`ITEM_DYNFLAG_BOUND`, flags bit 0).
        if matches!(proto.bonding, 1 | 3 | 4) && row.item.flags & 1 == 0 {
            let new_flags = row.item.flags | 1;
            if let Some(player) = self
                .maps
                .get_mut(&map_key)
                .and_then(|map| map.player_mut(player_guid(actor_low)))
                && let Some(baseline) = player
                    .saved
                    .inventory
                    .iter_mut()
                    .find(|r| r.item.item_guid == row.item.item_guid)
            {
                baseline.item.flags = new_flags;
            }
            if let Err(e) = self
                .deps
                .quest_reward
                .set_item_flags(row.item.item_guid, new_flags)
            {
                self.log
                    .out(Level::Error, &format!("item bind write failed: {e}"));
            }
        }
        // `SpellCastTargets::ReadForCaster`, same wire
        // as `on_cast_spell` after the header.
        let Some(target) = Self::parse_cast_target(body, 3) else {
            self.bad_packet(id, packet.opcode());
            return;
        };
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        let mut count = 0;
        for spell_row in &proto.spells {
            if spell_row.spell_id == 0 || spell_row.trigger != 0 {
                continue;
            }
            map.cast_spell(
                guid,
                spell_row.spell_id,
                target,
                CastOptions {
                    triggered: count > 0,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: Some(CastItemCtx {
                        item_guid: row.item.item_guid,
                        item_entry: row.item.item_id,
                    }),
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
            count += 1;
        }
        self.drain_map_events();
    }

    /// Cancel-cast handler: the spell id gates the slot, so a mismatched
    /// id leaves the cast alone and the interrupt emits
    /// `FAILED_INTERRUPTED`. The melee-swing arm has no slot —
    /// recorded.
    pub(super) fn on_cancel_cast(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if packet.body().len() < 4 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let body = packet.body();
        let spell_id = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        map.interrupt_non_melee_spells(guid, false, spell_id);
        self.drain_map_events();
    }

    /// Cancel-channeling: the spell id is read and unused; the
    /// current channeled spell (unless triggered) ends. The
    /// remote-control mover arm has no slot.
    pub(super) fn on_cancel_channelling(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if packet.body().len() < 4 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        map.interrupt_channeling(guid);
        self.drain_map_events();
    }

    /// Cancel-aura handler.
    pub(super) fn on_cancel_aura(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let body = packet.body();
        if body.len() < 4 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let spell_id = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        map.cancel_aura(guid, spell_id);
        self.drain_map_events();
    }

    /// Attack-swing handler: raw target guid; the map starts melee when
    /// the target is attackable.
    pub(super) fn on_attack_swing(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let body = packet.body();
        if body.len() < 8 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let target =
            ObjectGuid::from_raw(u64::from_le_bytes(body[..8].try_into().expect("8 bytes")));
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        map.attack_start(guid, target);
        self.drain_map_events();
    }

    /// Attack-stop handler (empty body).
    pub(super) fn on_attack_stop(&mut self, id: SessionId) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        map.attack_stop(guid);
        self.drain_map_events();
    }

    fn on_set_action_bar_toggles(&mut self, id: SessionId, packet: &WorldPacket) {
        let body = packet.body();
        if body.is_empty() {
            self.bad_packet(id, packet.opcode());
            return;
        }
        if let Some((map_key, guid)) = self.player_map_guid(id)
            && let Some(player) = self
                .maps
                .get_mut(&map_key)
                .and_then(|map| map.player_mut(guid))
        {
            player.unit.world.object.values_mut().set_byte(
                mangos_protocol::update_field_table::offsets::PLAYER_FIELD_BYTES,
                2,
                body[0],
            );
        }
    }

    fn on_played_time(&mut self, id: SessionId) {
        let Some(guid_low) = self.sessions.get(&id).and_then(|e| e.player_guid) else {
            return;
        };
        self.advance_played_time(guid_low);
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let Some((total, level)) = self.maps.get(&map_key).and_then(|map| {
            map.player(guid)
                .map(|player| (player.played_time_total, player.played_time_level))
        }) else {
            return;
        };
        let mut writer = PacketWriter::new();
        writer.write_u32_le(total);
        writer.write_u32_le(level);
        let mut response = WorldPacket::new(opcode_id::SMSG_PLAYED_TIME);
        response.take_writer(writer);
        if let Some(entry) = self.sessions.get(&id)
            && !send_packet(entry, response)
        {
            self.disconnect(id);
        }
    }

    /// Set-action-button handler: updates the live action rows;
    /// persistence happens at logout through the action-save path.
    pub(super) fn on_set_action_button(&mut self, id: SessionId, packet: &WorldPacket) {
        match packet.opcode() {
            opcode_id::CMSG_SET_ACTIONBAR_TOGGLES => {
                return self.on_set_action_bar_toggles(id, packet);
            }
            opcode_id::CMSG_PLAYED_TIME => return self.on_played_time(id),
            _ => {}
        }
        let body = packet.body();
        if body.len() < 5 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let button = body[0];
        let packet_data = u32::from_le_bytes(body[1..5].try_into().expect("4 bytes"));
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        let Some(player) = map.player_mut(guid) else {
            return;
        };
        if packet_data == 0 {
            player.deferred.actions.retain(|row| row.button != button);
            return;
        }
        let action = packet_data & 0x00FF_FFFF;
        #[allow(clippy::cast_possible_truncation)]
        let kind = (packet_data >> 24) as u8;
        if !matches!(kind, 0x00 | 0x40 | 0x41 | 0x80) || button >= 120 {
            return;
        }
        let valid = match kind {
            0x00 => self
                .deps
                .world_stores
                .spells
                .get(action)
                .is_some_and(|spell| {
                    spell.attributes & 0x0000_0040 == 0
                        && player.deferred.spells.iter().any(|row| row.spell == action)
                }),
            0x80 => self.deps.world_stores.item_prototypes.get(action).is_some(),
            _ => true,
        };
        if !valid {
            return;
        }
        if let Some(row) = player
            .deferred
            .actions
            .iter_mut()
            .find(|row| row.button == button)
        {
            row.action = action;
            row.kind = kind;
        } else {
            let pos = player
                .deferred
                .actions
                .partition_point(|row| row.button < button);
            player.deferred.actions.insert(
                pos,
                ActionRow {
                    button,
                    action,
                    kind,
                },
            );
        }
    }

    /// Set-selection handler: raw guid into the target field.
    pub(super) fn on_set_selection(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let body = packet.body();
        if body.len() < 8 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let target =
            ObjectGuid::from_raw(u64::from_le_bytes(body[..8].try_into().expect("8 bytes")));
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        if let Some(player) = map.player_mut(guid) {
            player.unit.values().set_guid(
                mangos_protocol::update_field_table::offsets::UNIT_FIELD_TARGET,
                target,
            );
        }
        self.drain_map_events();
    }
}
