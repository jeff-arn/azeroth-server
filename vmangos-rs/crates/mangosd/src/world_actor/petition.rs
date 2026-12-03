//! Petition / charter packet handlers (`PetitionHandler.cpp`;
//! S-57B). Behavior-neutral S-57B move from `world_actor.rs`:
//! `impl World` blocks, same owner; dispatch order unchanged.
//! Shared money/guild-name/member-stats helpers stay with
//! their owner (this seam moves the cluster, not the core).

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Applies one petition persistence intent.
    fn apply_petition_write(&mut self, write: PetitionWrite) {
        if let Err(e) = self.deps.petition.apply_petition_write(write) {
            self.log
                .out(Level::Error, &format!("petition write failed: {e}"));
        }
    }

    /// `Player::RemovePetitionsAndSigns`: DB purge plus
    /// the in-memory signature sweep (the owned
    /// petition object itself stays registered, as in
    /// the fork).
    pub(super) fn remove_petitions_and_signs(&mut self, guid_low: u32, except_petition_id: u32) {
        self.petitions
            .delete_signatures_by_player(guid_low, except_petition_id);
        self.apply_petition_write(PetitionWrite::PurgePlayer {
            player_low: guid_low,
        });
    }

    /// The shared `IsReservedName ||
    /// !IsValidCharterName` verdict for buy/rename.
    fn charter_name_invalid(&self, name: &str) -> bool {
        if !is_valid_charter_name(
            name,
            self.config.min_charter_name,
            self.config.strict_charter_names,
        ) {
            return true;
        }
        match self.deps.petition.is_reserved_name(name) {
            Ok(reserved) => reserved,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("reserved name check failed: {e}"));
                false
            }
        }
    }
    /// `GetNPCIfCanInteractWith` reduced to the checks
    /// the petition handlers depend on: creature
    /// exists in the actor's map, carries the
    /// petitioner flag (plus tabard designer when
    /// buying), is alive, and is inside interaction
    /// distance. The reaction/reputation/combat gates
    /// join when general NPC interaction is ported.
    fn petition_npc_ok(&self, actor_low: u32, npc_guid: ObjectGuid, need_tabard: bool) -> bool {
        use mangos_protocol::update_field_table::offsets;
        let Some(map) = self
            .player_map
            .get(&actor_low)
            .and_then(|map_id| self.maps.get(map_id))
        else {
            return false;
        };
        let Some(creature) = map.creature(npc_guid) else {
            return false;
        };
        // UNIT_NPC_FLAG_PETITIONER / TABARDDESIGNER.
        let flags = creature
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::UNIT_NPC_FLAGS);
        if flags & 0x0200 == 0 || (need_tabard && flags & 0x0400 == 0) {
            return false;
        }
        if !creature.unit.is_alive() {
            return false;
        }
        let Some(player) = map.player(player_guid(actor_low)) else {
            return false;
        };
        let actor_pos = player.unit.world.position();
        let npc_pos = creature.unit.world.position();
        let dx = actor_pos.x - npc_pos.x;
        let dy = actor_pos.y - npc_pos.y;
        let dz = actor_pos.z - npc_pos.z;
        // INTERACTION_DISTANCE (5.0) plus object sizes.
        dx * dx + dy * dy + dz * dz <= 6.0 * 6.0
    }
    /// `SendPetitionShowList`.
    pub(super) fn on_petition_showlist(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let Ok(npc_guid) = packet.reader().read_u64_le().map(ObjectGuid::from_wire_raw) else {
            return;
        };
        if !self.petition_npc_ok(actor_low, npc_guid, false) {
            return;
        }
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

    /// `HandlePetitionBuyOpcode`. The charter is
    /// persisted as item/inventory rows (see
    /// `mangos_db::petition`); the client-side item
    /// push (`SendNewItem`) joins with the runtime
    /// item system.
    pub(super) fn on_petition_buy(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let body = packet.body();
        let Ok(npc_raw) = mangos_protocol::buffer::PacketReader::new(body).read_u64_le() else {
            return;
        };
        let npc_guid = ObjectGuid::from_wire_raw(npc_raw);
        let mut reader = mangos_protocol::buffer::PacketReader::new(body.get(8..).unwrap_or(&[]));
        // Skipped in C++: uint32 + uint64 before the name.
        if reader.skip(12).is_err() {
            return;
        }
        let name = reader.read_cstring();
        if !self.petition_npc_ok(actor_low, npc_guid, true) {
            return;
        }
        if self.has_trial_restrictions(id) {
            self.send_trial_notification(id);
            return;
        }
        if self.player_guild.contains_key(&actor_low)
            || self.petitions.by_owner(actor_low).is_some()
        {
            return;
        }
        if self.guild_name_taken(&name) {
            self.send_guild_result(
                id,
                type_command::CREATE,
                &name,
                command_error::NAME_EXISTS_S,
            );
            return;
        }
        if self.charter_name_invalid(&name) {
            self.send_guild_result(id, type_command::CREATE, &name, command_error::NAME_INVALID);
            return;
        }
        if self
            .deps
            .world_stores
            .items
            .get(mangos_db::petition::GUILD_CHARTER_ENTRY)
            .is_none()
        {
            // BUY_ERR_CANT_FIND_ITEM with an empty guid.
            self.reply_packet(id, buy_failed_packet(ObjectGuid::EMPTY, 0));
            return;
        }
        if self.player_money(actor_low).unwrap_or(0) < CHARTER_COST {
            // BUY_ERR_NOT_ENOUGHT_MONEY.
            self.reply_packet(id, buy_failed_packet(npc_guid, 2));
            return;
        }
        let petition_id = self.petitions.peek_next_id();
        let charter_low = match self
            .deps
            .petition
            .create_charter_item(actor_low, petition_id)
        {
            Ok(Some(low)) => low,
            Ok(None) => {
                // CanStoreNewItem: EQUIP_ERR_INVENTORY_FULL.
                self.reply_packet(id, inventory_full_packet());
                return;
            }
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("charter item create failed: {e}"));
                return;
            }
        };
        self.modify_money(actor_low, -i64::from(CHARTER_COST));
        let owner_horde = self
            .player_name_race_of(actor_low)
            .is_some_and(|(_, race)| self.team_id_for_race(race) == 1);
        let write = self
            .petitions
            .create(petition_id, actor_low, charter_low, name, owner_horde);
        self.apply_petition_write(write);
    }

    /// `HandlePetitionShowSignOpcode` (owner side).
    pub(super) fn on_petition_show_signatures(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let Ok(item_raw) = packet.reader().read_u64_le() else {
            return;
        };
        if self.player_guild.contains_key(&actor_low) {
            return;
        }
        let item_low = item_raw as u32;
        if !self.actor_has_item(actor_low, item_low) {
            return;
        }
        let Some(petition) = self.petitions.by_charter(item_low) else {
            return;
        };
        let packet =
            show_signatures_packet(petition.charter_guid(), player_guid(actor_low), petition);
        self.reply_packet(id, packet);
    }

    /// `HandlePetitionQueryOpcode`.
    pub(super) fn on_petition_query(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(petition_id) = reader.read_u32_le() else {
            return;
        };
        let Some(petition) = self.petitions.by_id(petition_id) else {
            return;
        };
        let mut writer = PacketWriter::new();
        writer.write_u32_le(petition.id);
        write_guid(&mut writer, petition.owner_guid());
        writer.write_cstring(&petition.name);
        writer.write_u8(0);
        writer.write_u32_le(1); // flags
        writer.write_u32_le(9); // min signatures (hardcoded in C++)
        writer.write_u32_le(9); // max signatures
        for _ in 0..5 {
            writer.write_u32_le(0);
        }
        writer.write_u16_le(0);
        writer.write_u32_le(0);
        writer.write_u32_le(0);
        writer.write_u32_le(0);
        writer.write_u32_le(0);
        let mut reply = WorldPacket::new(opcode_id::SMSG_PETITION_QUERY_RESPONSE);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }

    /// `HandlePetitionRenameOpcode`.
    pub(super) fn on_petition_rename(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let body = packet.body();
        let Ok(item_raw) = mangos_protocol::buffer::PacketReader::new(body).read_u64_le() else {
            return;
        };
        let mut reader = mangos_protocol::buffer::PacketReader::new(body.get(8..).unwrap_or(&[]));
        let new_name = reader.read_cstring();
        let item_low = item_raw as u32;
        if !self.actor_has_item(actor_low, item_low) {
            return;
        }
        if self.guild_name_taken(&new_name) {
            self.send_guild_result(
                id,
                type_command::CREATE,
                &new_name,
                command_error::NAME_EXISTS_S,
            );
            return;
        }
        if self.charter_name_invalid(&new_name) {
            self.send_guild_result(
                id,
                type_command::CREATE,
                &new_name,
                command_error::NAME_INVALID,
            );
            return;
        }
        let Some(petition_id) = self.petitions.by_charter(item_low).map(|p| p.id) else {
            return;
        };
        let Some(write) = self.petitions.rename(petition_id, new_name.clone()) else {
            return;
        };
        self.apply_petition_write(write);
        let mut writer = PacketWriter::new();
        write_guid(&mut writer, ObjectGuid::from_raw(item_raw));
        writer.write_cstring(&new_name);
        let mut reply = WorldPacket::new(opcode_id::MSG_PETITION_RENAME);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }

    /// `HandlePetitionSignOpcode`.
    pub(super) fn on_petition_sign(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        let Ok(item_raw) = packet.reader().read_u64_le() else {
            return;
        };
        let min_signatures = self.config.min_petition_signs;
        let Some(snapshot) = self.petitions.by_charter(item_raw as u32).cloned() else {
            return;
        };
        if snapshot.is_complete(min_signatures) {
            return;
        }
        let actor_guid = player_guid(actor_low);
        if snapshot.owner_low == actor_low {
            self.reply_packet(
                id,
                sign_results_packet(
                    snapshot.charter_guid(),
                    actor_guid,
                    sign_result::CANT_SIGN_OWN,
                ),
            );
            return;
        }
        if self.has_trial_restrictions(id) {
            self.send_trial_notification(id);
            return;
        }
        if !self.config.allow_two_side_interaction_guild {
            let actor_horde = self
                .player_name_race_of(actor_low)
                .is_some_and(|(_, race)| self.team_id_for_race(race) == 1);
            if actor_horde != snapshot.horde {
                self.send_guild_result(id, type_command::CREATE, "", command_error::NOT_ALLIED);
                return;
            }
        }
        let actor_name = self
            .player_name_race_of(actor_low)
            .map_or_else(String::new, |(name, _)| name);
        if self.player_guild.contains_key(&actor_low) {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &actor_name,
                command_error::ALREADY_IN_GUILD_S,
            );
            return;
        }
        if self.player_guild_invite.contains_key(&actor_low) {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &actor_name,
                command_error::ALREADY_INVITED_TO_GUILD_S,
            );
            return;
        }
        if snapshot.signature_count() >= SIGNATURES_HARD_LIMIT {
            return;
        }
        let account_id = self
            .sessions
            .get(&id)
            .map_or(0, |entry| entry.auth.account_id);
        if snapshot.signature_for_player(actor_low, account_id) {
            self.reply_packet(
                id,
                sign_results_packet(
                    snapshot.charter_guid(),
                    actor_guid,
                    sign_result::ALREADY_SIGNED,
                ),
            );
            if let Some(owner_session) = self.player_session.get(&snapshot.owner_low).copied() {
                self.send_guild_result(
                    owner_session,
                    type_command::INVITE,
                    &actor_name,
                    command_error::ALREADY_INVITED_TO_GUILD_S,
                );
            }
            return;
        }
        let Some(write) =
            self.petitions
                .add_signature(snapshot.id, actor_low, account_id, min_signatures)
        else {
            return;
        };
        self.apply_petition_write(write);
        let results = sign_results_packet(snapshot.charter_guid(), actor_guid, sign_result::OK);
        self.reply_packet(id, results.clone());
        if let Some(owner_session) = self.player_session.get(&snapshot.owner_low).copied() {
            self.reply_packet(owner_session, results);
        }
    }

    /// `HandlePetitionDeclineOpcode`.
    pub(super) fn on_petition_decline(&mut self, actor_low: u32, packet: &WorldPacket) {
        let Ok(item_raw) = packet.reader().read_u64_le() else {
            return;
        };
        let Some(owner_low) = self
            .petitions
            .by_charter(item_raw as u32)
            .map(|petition| petition.owner_low)
        else {
            return;
        };
        let Some(owner_session) = self.player_session.get(&owner_low).copied() else {
            return;
        };
        let mut writer = PacketWriter::new();
        write_guid(&mut writer, player_guid(actor_low));
        let mut reply = WorldPacket::new(opcode_id::MSG_PETITION_DECLINE);
        reply.take_writer(writer);
        self.reply_packet(owner_session, reply);
    }

    /// `HandleOfferPetitionOpcode`.
    pub(super) fn on_offer_petition(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let body = packet.body();
        let Ok(item_raw) = mangos_protocol::buffer::PacketReader::new(body).read_u64_le() else {
            return;
        };
        let Ok(target_guid) =
            mangos_protocol::buffer::PacketReader::new(body.get(8..).unwrap_or(&[]))
                .read_u64_le()
                .map(ObjectGuid::from_wire_raw)
        else {
            return;
        };
        let target_low = target_guid.counter();
        let Some(target_session) = self.player_session.get(&target_low).copied() else {
            return;
        };
        if !self.config.allow_two_side_interaction_guild {
            let actor_team = self
                .player_name_race_of(actor_low)
                .map(|(_, race)| self.team_id_for_race(race));
            let target_team = self
                .player_name_race_of(target_low)
                .map(|(_, race)| self.team_id_for_race(race));
            if actor_team.is_some() && actor_team != target_team {
                self.send_guild_result(id, type_command::CREATE, "", command_error::NOT_ALLIED);
                return;
            }
        }
        // C++ reports the offerer's own name in these
        // two results (faithful quirk).
        let actor_name = self
            .player_name_race_of(actor_low)
            .map_or_else(String::new, |(name, _)| name);
        if self.player_guild.contains_key(&target_low) {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &actor_name,
                command_error::ALREADY_IN_GUILD_S,
            );
            return;
        }
        if self.player_guild_invite.contains_key(&target_low) {
            self.send_guild_result(
                id,
                type_command::INVITE,
                &actor_name,
                command_error::ALREADY_INVITED_TO_GUILD_S,
            );
            return;
        }
        if self.has_trial_restrictions(target_session) {
            self.send_trial_notification(id);
            return;
        }
        let item_low = item_raw as u32;
        if !self.actor_has_item(actor_low, item_low) {
            return;
        }
        let Some(petition) = self.petitions.by_charter(item_low) else {
            return;
        };
        let packet =
            show_signatures_packet(petition.charter_guid(), player_guid(actor_low), petition);
        self.reply_packet(target_session, packet);
    }

    /// `HandleTurnInPetitionOpcode`: create the guild
    /// from the completed charter (`Guild::Create`
    /// petition overload), delete the petition and
    /// the charter item.
    pub(super) fn on_turn_in_petition(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let Ok(item_raw) = packet.reader().read_u64_le() else {
            return;
        };
        let item_low = item_raw as u32;
        if !self.actor_has_item(actor_low, item_low) {
            return;
        }
        let Some(snapshot) = self.petitions.by_charter(item_low).cloned() else {
            return;
        };
        if self.has_trial_restrictions(id) {
            self.send_trial_notification(id);
            return;
        }
        if self.player_guild.contains_key(&actor_low) {
            self.reply_packet(id, turn_in_results_packet(sign_result::ALREADY_IN_GUILD));
            return;
        }
        if snapshot.owner_low != actor_low {
            return;
        }
        if !snapshot.is_complete(self.config.min_petition_signs) {
            self.reply_packet(id, turn_in_results_packet(sign_result::NEED_MORE));
            return;
        }
        if self.guild_name_taken(&snapshot.name) {
            self.send_guild_result(
                id,
                type_command::CREATE,
                &snapshot.name,
                command_error::NAME_EXISTS_S,
            );
            return;
        }
        let Some(leader) = self.guild_stats_of(actor_low) else {
            return;
        };
        let locale = self.sessions.get(&id).map_or(0, |entry| entry.auth.locale);
        let rank_names = default_guild_rank_names(&self.strings, locale);
        let guild_id = self.next_guild_id;
        self.next_guild_id = self.next_guild_id.saturating_add(1);
        let now = unix_now();
        let (guild, fx) =
            Guild::create_fresh(guild_id, snapshot.name.clone(), leader, now, &rank_names);
        self.guilds.insert(guild_id, guild);
        self.player_guild.insert(actor_low, guild_id);
        self.player_guild_invite.remove(&actor_low);
        self.apply_guild_fx(fx);
        // AddMember(leader) inside Guild::Create purges
        // with no exception.
        self.remove_petitions_and_signs(actor_low, 0);
        for signature in &snapshot.signatures {
            let signer_low = signature.player_low;
            if signer_low == 0 || self.player_guild.contains_key(&signer_low) {
                continue;
            }
            let Some(stats) = self.member_stats_for(signer_low) else {
                continue;
            };
            let added = self.guilds.get_mut(&guild_id).and_then(|guild| {
                let rank = guild.lowest_rank();
                guild.add_member(stats, rank, now)
            });
            let Some(fx) = added else {
                continue;
            };
            self.player_guild.insert(signer_low, guild_id);
            self.player_guild_invite.remove(&signer_low);
            self.apply_guild_fx(fx);
            self.remove_petitions_and_signs(signer_low, snapshot.id);
        }
        if let Some(write) = self.petitions.delete(snapshot.id) {
            self.apply_petition_write(write);
        }
        if let Err(e) = self
            .deps
            .petition
            .delete_charter_item(actor_low, snapshot.charter_low)
        {
            self.log
                .out(Level::Error, &format!("charter item delete failed: {e}"));
        }
        self.reply_packet(id, turn_in_results_packet(sign_result::OK));
    }
}
