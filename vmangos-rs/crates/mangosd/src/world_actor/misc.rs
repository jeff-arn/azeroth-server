//! Misc interaction + logout packet handlers
//! (`MiscHandler.cpp` emote/area-trigger/gameobject-use
//! arms + logout; S-57B). Behavior-neutral S-57B move from
//! `world_actor.rs`: `impl World` blocks, same owner;
//! dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// `HandleEmoteOpcode`: only the hardcoded client
    /// emotes (0 = none, 3 = oneshot wave) pass, as in
    /// C++; mute/anim-cancel gates are not modeled.
    pub(super) fn on_emote(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let body = packet.body();
        if body.len() < 4 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let emote = u32::from_le_bytes(body[..4].try_into().expect("4 bytes"));
        if emote != 0 && emote != 3 {
            return;
        }
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        map.handle_emote_command(guid, emote);
        self.drain_map_events();
    }

    /// `HandleTextEmoteOpcode`: textEmote + emoteNum +
    /// target guid.
    pub(super) fn on_text_emote(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let body = packet.body();
        if body.len() < 16 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let text_emote = u32::from_le_bytes(body[..4].try_into().expect("4 bytes"));
        let emote_num = u32::from_le_bytes(body[4..8].try_into().expect("4 bytes"));
        let target =
            ObjectGuid::from_raw(u64::from_le_bytes(body[8..16].try_into().expect("8 bytes")));
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        map.player_text_emote(guid, text_emote, emote_num, target);
        self.drain_map_events();
    }

    /// `HandleGameObjectUseOpcode`: one gameobject guid.
    pub(super) fn on_gameobj_use(&mut self, id: SessionId, packet: &WorldPacket) {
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
        map.gameobject_use(guid, target);
        self.drain_map_events();
    }

    /// `WorldSession::SendAreaTriggerMessage`.
    fn send_area_trigger_message(&mut self, id: SessionId, text: &str) {
        self.reply_packet(id, crate::player_login::build_area_trigger_message(text));
    }

    /// `OutdoorPvP` text fan-out. Non-defense is
    /// Silithus `World::SendZoneText`
    /// (`OutdoorPvPSI.cpp:185/220`, `CHAT_MSG_SYSTEM`
    /// to players in the zone); defense is Eastern
    /// Plaguelands `Map::SendDefenseMessage`
    /// (`Map.cpp:1818`, `SMSG_DEFENSE_MESSAGE` to
    /// every player on the map, positive entries
    /// resolved as broadcast texts by gender).
    pub(super) fn outdoor_send_zone_text(
        &mut self,
        key: MapKey,
        zone_id: u32,
        entry: i32,
        defense: bool,
    ) {
        if defense {
            let targets: Vec<u32> = self
                .player_map
                .iter()
                .filter(|(_, k)| **k == key)
                .map(|(guid_low, _)| *guid_low)
                .collect();
            for guid_low in targets {
                let Some(id) = self.player_session.get(&guid_low).copied() else {
                    continue;
                };
                let guid = player_guid(guid_low);
                let gender = self
                    .maps
                    .get(&key)
                    .and_then(|map| map.player(guid))
                    .map_or(0, |player| player.unit.gender());
                let text = self.defense_text(entry, gender);
                self.reply_packet(id, build_defense_message_packet(zone_id, &text));
            }
            return;
        }
        let fallback = if entry == 10049 {
            "[Silithus] Under Horde control"
        } else {
            "[Silithus] Under Alliance control"
        };
        let text = self
            .strings
            .get(entry)
            .map_or_else(|| fallback.to_string(), |row| row.text(0).to_string());
        let packet = mangos_map::battlegrounds::build_bg_chat_packet(
            mangos_map::battlegrounds::CHAT_MSG_SYSTEM as u8,
            &text,
            None,
        );
        let targets: Vec<u32> = self
            .player_map
            .iter()
            .filter(|(_, k)| **k == key)
            .map(|(guid_low, _)| *guid_low)
            .collect();
        for guid_low in targets {
            let in_zone = self
                .maps
                .get(&key)
                .is_some_and(|map| map.player_zone_id(player_guid(guid_low)) == zone_id);
            if in_zone && let Some(id) = self.player_session.get(&guid_low).copied() {
                self.reply_packet(id, packet.clone());
            }
        }
    }

    /// `ObjectMgr::GetBroadcastText` / `GetMangosString`
    /// for `Map::SendDefenseMessage`: positive ids are
    /// broadcast texts (female text only when present),
    /// non-positive ids are language strings.
    fn defense_text(&self, entry: i32, gender: u8) -> String {
        if entry > 0 {
            let Some(bct) = self
                .deps
                .world_stores
                .scripts
                .broadcast_texts
                .get(&(entry as u32))
            else {
                return "<error>".to_string();
            };
            if gender == 1 && !bct.female_text.is_empty() {
                bct.female_text.clone()
            } else {
                bct.male_text.clone()
            }
        } else {
            self.strings
                .get(entry)
                .map_or_else(|| "<error>".to_string(), |row| row.text(0).to_string())
        }
    }

    /// `HandleAreaTriggerOpcode` (`MiscHandler.cpp:675-851`)
    /// subset: trigger-script execution (C++
    /// `pAreaTrigger` by name, then DB
    /// `areatrigger_scripts`), quest-explore credit,
    /// tavern rest flag
    /// (rest-type/bonus-rate distinction lands with
    /// rest accrual), ghost-dungeon message (fork
    /// teleports the ghost in when the corpse lies in
    /// the dungeon chain; corpse tracking is unported,
    /// so all ghosts are refused), level/condition
    /// gates, teleport. Unported fork branches whose
    /// state does not exist yet: cheat-option and
    /// taxi-flight early-outs, battleground entrance /
    /// in-BG / zone-script handling (no BG subsystem),
    /// localized teleport messages.
    #[allow(clippy::too_many_lines)]
    pub(super) fn on_area_trigger(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(trigger_id) = reader.read_u32_le() else {
            self.bad_packet(id, opcode_id::CMSG_AREATRIGGER);
            return;
        };
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let guid_low = guid.counter();
        let stores = std::sync::Arc::clone(&self.deps.world_stores);
        let Some(trigger) = stores.area_triggers.get(trigger_id).cloned() else {
            return;
        };
        let Some((alive, level, position, is_gm)) = self.maps.get(&map_key).and_then(|map| {
            map.player(guid).map(|player| {
                (
                    player.unit.is_alive(),
                    player.unit.level(),
                    player.unit.world.position(),
                    player.extra_flags & 0x0000_0001 != 0,
                )
            })
        }) else {
            return;
        };
        if !trigger.contains(map_key.map_id, position.x, position.y, position.z, 5.0) {
            return;
        }
        // Script execution (`StartAreaTriggerScript`,
        // before the fork's quest/tavern/teleport arms):
        // condition + per-map cooldown gates, then the
        // C++ `pAreaTrigger` by script name; on `false`,
        // the DB `areatrigger_scripts` arm.
        if trigger.has_script() {
            let condition_ok = trigger.condition_id == 0
                || self.maps.get(&map_key).is_some_and(|map| {
                    map.condition_satisfied(trigger.condition_id, Some(guid), Some(guid))
                });
            if condition_ok {
                let now = unix_now_i64();
                let cooling = trigger.cooldown != 0
                    && self
                        .area_trigger_cooldowns
                        .get(&(map_key, trigger_id))
                        .is_some_and(|until| *until > now);
                if !cooling {
                    if trigger.cooldown != 0 {
                        self.area_trigger_cooldowns.insert(
                            (map_key, trigger_id),
                            now.saturating_add(i64::from(trigger.cooldown)),
                        );
                    }
                    let handled = self.maps.get_mut(&map_key).is_some_and(|map| {
                        map.area_trigger_script(guid, trigger_id, &trigger.script_name)
                    });
                    self.drain_map_events();
                    if !handled && trigger.script_id != 0 {
                        if let Some(map) = self.maps.get_mut(&map_key) {
                            map.scripts_start_area_trigger(trigger.script_id, guid);
                        }
                        self.drain_map_events();
                    }
                }
            }
        }
        // Quest explore credit
        // (`HandleAreaTrigger` quest arm +
        // `SetQuestExplored`): mark explored, then
        // complete if that was the last objective.
        let quest_id = stores.area_triggers.quest_for_trigger(trigger_id);
        if quest_id != 0
            && alive
            && let Some(q) = stores.quest_templates.get(quest_id).cloned()
            && let Some(map) = self.maps.get_mut(&map_key)
            && let Some(player) = map.player_mut(guid)
            && player.quest_status(quest_id) == 3
            && player.quest_row(quest_id).is_some_and(|r| r.explored == 0)
        {
            if let Some(row) = player
                .deferred
                .quest_status
                .iter_mut()
                .find(|r| r.quest == quest_id)
            {
                row.explored = 1;
            }
            if let Some(slot) = player.find_quest_slot(quest_id) {
                player.set_quest_slot_state(slot, 0x01, true);
            }
            if player.can_complete_quest(&q) && player.complete_quest(quest_id) {
                let mut writer = PacketWriter::new();
                writer.write_u32_le(quest_id);
                let mut reply = WorldPacket::new(opcode_id::SMSG_QUESTUPDATE_COMPLETE);
                reply.take_writer(writer);
                self.reply_packet(id, reply);
            }
        }
        // Tavern triggers (`areatrigger_tavern`): the fork
        // puts the player into tavern rest and stops
        // (`HandleAreaTriggerOpcode`).
        if stores.tavern_triggers.contains(&trigger_id) {
            if let Some(map) = self.maps.get_mut(&map_key) {
                map.set_player_rest_tavern(guid, trigger_id);
            }
            return;
        }
        // Tavern rest: flag only (rested-XP accrual
        // lands with character save).
        if stores.area_triggers.is_tavern(trigger_id) {
            if let Some(map) = self.maps.get_mut(&map_key)
                && let Some(player) = map.player_mut(guid)
            {
                use mangos_protocol::update_field_table::offsets;
                player
                    .unit
                    .world
                    .object
                    .values_mut()
                    .set_flag(offsets::PLAYER_FLAGS, 0x0000_0020);
            }
            return;
        }
        // BG entrance triggers (`areatrigger_bg_entrance`):
        // level/team gate, entry-point snapshot, list.
        if let Some(entrance) = stores.bg_entrances.get(trigger_id) {
            let Some(template) = stores.battlegrounds.get(entrance.bg_type_id) else {
                return;
            };
            let (min_level, max_level) = (template.min_level, template.max_level);
            let player_team = self
                .maps
                .get(&map_key)
                .and_then(|m| m.player(guid))
                .map(|p| p.team);
            let wrong = level < min_level
                || level > max_level
                || player_team.is_some_and(|t| {
                    mangos_entities::battleground::team_db_value(t) != entrance.team
                });
            if wrong {
                // Fork names the *opposite* of the
                // player's team (verbatim quirk).
                let faction = if player_team == Some(Team::Alliance) {
                    "Horde"
                } else {
                    "Alliance"
                };
                let suffix = if min_level % 2 == 1 { "st" } else { "th" };
                let text = format!(
                    "You must be in the {faction} and at least {min_level}{suffix} level to enter."
                );
                self.send_area_trigger_message(id, &text);
                return;
            }
            if let Some(map) = self.maps.get_mut(&map_key)
                && let Some(player) = map.player_mut(guid)
            {
                player.battleground.set_entry_point(
                    entrance.exit_map_id,
                    entrance.exit_x,
                    entrance.exit_y,
                    entrance.exit_z,
                    entrance.exit_o,
                );
            }
            self.bg_send_list(guid_low, guid, entrance.bg_type_id);
            return;
        }
        // In-BG areatrigger rules (`BattleGround::HandleAreaTrigger`).
        if self.maps.get(&map_key).is_some_and(|m| m.bg.is_some()) {
            let handled = self
                .maps
                .get_mut(&map_key)
                .is_some_and(|map| map.bg_handle_area_trigger(guid, trigger_id));
            self.drain_map_events();
            if handled {
                return;
            }
        }
        // Silithus turn-ins (`OutdoorPvPSI::HandleAreaTrigger`):
        // the zone-script arm runs on the trigger id +
        // flag-aura state, independent of any script name,
        // after the BG arm and before the teleport arm
        // (`MiscHandler.cpp:751-754` zone-script lookup).
        if matches!(trigger_id, 4162 | 4168)
            && let Some(map) = self.maps.get_mut(&map_key)
            && map.si_handle_area_trigger(guid, trigger_id)
        {
            self.drain_map_events();
            return;
        }
        let Some(teleport) = stores.area_triggers.teleport(trigger_id).cloned() else {
            return;
        };
        let Some(target_entry) = stores.maps.get(teleport.dest_map_id) else {
            return;
        };
        if !alive && target_entry.is_dungeon() {
            let text = format!(
                "You cannot enter {} while in ghost form.",
                target_entry.name
            );
            self.send_area_trigger_message(id, &text);
            return;
        }
        if !is_gm {
            let level_check = level < u32::from(teleport.required_level)
                && !self.config.instance_ignore_level
                // `WOW_PATCH_104` = 2 on the 0..10 patch scale.
                && self.config.wow_patch >= 2;
            let condition_check = teleport.required_condition != 0
                && !self.maps.get(&map_key).is_some_and(|map| {
                    map.condition_satisfied(teleport.required_condition, Some(guid), Some(guid))
                });
            if level_check || condition_check {
                if teleport.message.is_empty() {
                    if level_check {
                        let template = self
                            .strings
                            .get(49)
                            .map_or("You must be level %u to enter.", |entry| entry.text(0));
                        let text = template.replacen("%u", &teleport.required_level.to_string(), 1);
                        self.send_area_trigger_message(id, &text);
                    }
                } else {
                    self.send_area_trigger_message(id, &teleport.message.clone());
                }
                return;
            }
        }
        let _ = guid_low;
        self.teleport_player(
            id,
            teleport.dest_map_id,
            mangos_movement::movement_info::Position::new(
                teleport.dest_x,
                teleport.dest_y,
                teleport.dest_z,
                teleport.dest_o,
            ),
        );
    }

    /// `HandleLogoutRequestOpcode` immediate path (combat
    /// and duels do not exist yet): logout complete +
    /// leave map + back to character screen state.
    pub(super) fn on_logout_request(&mut self, id: SessionId) {
        let guid_low = self.sessions.get(&id).and_then(|e| e.player_guid);
        let Some(guid_low) = guid_low else {
            return;
        };
        self.leave_map(guid_low);
        if let Some(entry) = self.sessions.get_mut(&id) {
            entry.player_guid = None;
            entry.character_load = None;
            entry.core.set_player_state(false, false);
            entry.core.set_recently_logged_out(true);
            let packet = WorldPacket::new(opcode::SMSG_LOGOUT_COMPLETE);
            if !send_packet(entry, packet) {
                self.disconnect(id);
            }
        }
    }
}
