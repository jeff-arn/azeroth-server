//! Misc interaction + logout packet handlers:
//! emote/area-trigger/gameobject-use arms + logout + the audited
//! miscellaneous opcode arm (S18 stub audit);
//! `impl World` blocks, same owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;
use mangos_protocol::update_field_table::offsets;

/// Stand states (`UnitDefines.h`).
const UNIT_STAND_STATE_STAND: u8 = 0;
const UNIT_STAND_STATE_SIT: u8 = 1;
const UNIT_STAND_STATE_SLEEP: u8 = 2;
const UNIT_STAND_STATE_KNEEL: u8 = 3;
/// `UNIT_FLAG_PREVENT_ANIM` (`UnitDefines.h`).
const UNIT_FLAG_PREVENT_ANIM: u32 = 0x2000_0000;
/// `MAX_SHEATH_STATE` (`UnitDefines.h`).
const MAX_SHEATH_STATE: u32 = 3;
/// `PLAYER_FLAGS` bits (`Player.h`).
const PLAYER_FLAG_PVP_DESIRED: u32 = 0x0000_0200;
const PLAYER_FLAG_HIDE_HELM: u32 = 0x0000_0400;
const PLAYER_FLAG_HIDE_CLOAK: u32 = 0x0000_0800;
/// `INSPECT_DISTANCE` (`ObjectDefines.h`).
const INSPECT_DISTANCE: f32 = 10.0;

/// Position builder for the GM same-map teleport.
fn position_of(x: f32, y: f32, z: f32, o: f32) -> mangos_movement::movement_info::Position {
    mangos_movement::movement_info::Position::new(x, y, z, o)
}

/// Owning lane for a deferred stub opcode (log attribution for the
/// `note_stub_deferred` catch-all in `on_stub_packet`).
fn deferred_lane(opcode: u16) -> &'static str {
    use mangos_protocol::opcode_table::opcode_id;
    match opcode {
        opcode_id::CMSG_BATTLEFIELD_JOIN
        | opcode_id::CMSG_BATTLEFIELD_LIST
        | opcode_id::CMSG_BATTLEFIELD_PORT
        | opcode_id::CMSG_BATTLEFIELD_STATUS
        | opcode_id::CMSG_BATTLEMASTER_HELLO
        | opcode_id::CMSG_BATTLEMASTER_JOIN
        | opcode_id::CMSG_LEAVE_BATTLEFIELD
        | opcode_id::MSG_BATTLEGROUND_PLAYER_POSITIONS
        | opcode_id::CMSG_AREA_SPIRIT_HEALER_QUERY
        | opcode_id::CMSG_AREA_SPIRIT_HEALER_QUEUE => "JEF-286 battleground-queue lane",
        opcode_id::CMSG_REQUEST_PET_INFO | opcode_id::CMSG_PET_UNLEARN => {
            "pet lane (S13 transfer only; save/unsummon D56/D57 open)"
        }
        opcode_id::CMSG_READ_ITEM | opcode_id::CMSG_WRAP_ITEM => {
            "data lane (page-text store / gifts writes absent)"
        }
        opcode_id::CMSG_UPDATE_ACCOUNT_DATA => "persistence save path (write side)",
        opcode_id::CMSG_WARDEN_DATA => "owner-held Warden module (waived D8)",
        opcode_id::CMSG_MOVE_NOT_ACTIVE_MOVER
        | opcode_id::CMSG_MOVE_TIME_SKIPPED
        | opcode_id::CMSG_FAR_SIGHT => "movement lane (mover/camera runtime absent)",
        opcode_id::CMSG_SUMMON_RESPONSE | opcode_id::CMSG_SELF_RES => {
            "spell lane (summon/self-res state absent)"
        }
        opcode_id::CMSG_MEETINGSTONE_JOIN | opcode_id::CMSG_MEETINGSTONE_LEAVE => {
            "LFG queue lane (no queue runtime)"
        }
        opcode_id::CMSG_PUSHQUESTTOPARTY
        | opcode_id::CMSG_QUEST_CONFIRM_ACCEPT
        | opcode_id::MSG_QUEST_PUSH_RESULT => "quest lane (share-info state absent)",
        opcode_id::CMSG_RESET_INSTANCES | opcode_id::CMSG_BINDER_ACTIVATE => {
            "instance/bind lane (binding reset / bind-point runtime absent)"
        }
        opcode_id::CMSG_DUEL_ACCEPTED | opcode_id::CMSG_DUEL_CANCELLED => {
            "no duel system (duels cannot complete)"
        }
        opcode_id::CMSG_WHOIS => "auth lane (LoginDatabase account lookup absent)",
        opcode_id::CMSG_COMPLETE_CINEMATIC => {
            "no cinematic runtime (server never triggers cinematics)"
        }
        opcode_id::CMSG_CANCEL_AUTO_REPEAT_SPELL => {
            "spell lane (autorepeat interrupt unmodeled, no autorepeat runtime)"
        }
        _ => "unowned runtime (see on_stub_packet docs)",
    }
}

/// Faction flag flip over one reputation row list
/// (`ReputationMgr.cpp` `SetAtWar` / `SetInactive`). Unknown factions
/// stay silent; the combat gate is unmodeled (no combat state yet).
fn set_faction_flag(
    rows: &mut [mangos_db::character_load::ReputationRow],
    faction: u32,
    on: bool,
    at_war: bool,
) {
    use mangos_map::reputation::{REP_HATED, reputation_to_rank};
    use mangos_world_data::reputations::{
        FACTION_FLAG_AT_WAR, FACTION_FLAG_HIDDEN, FACTION_FLAG_INACTIVE,
        FACTION_FLAG_INVISIBLE_FORCED, FACTION_FLAG_PEACE_FORCED, FACTION_FLAG_VISIBLE,
    };
    let Some(row) = rows.iter_mut().find(|row| row.faction == faction) else {
        return;
    };
    let mut flags = u32::try_from(row.flags).unwrap_or(0);
    if at_war {
        if flags & (FACTION_FLAG_INVISIBLE_FORCED | FACTION_FLAG_HIDDEN) != 0 {
            return;
        }
        if (flags & FACTION_FLAG_AT_WAR != 0) == on {
            return;
        }
        if on
            && flags & FACTION_FLAG_PEACE_FORCED != 0
            && reputation_to_rank(row.standing) > REP_HATED
        {
            return;
        }
        if on {
            flags |= FACTION_FLAG_AT_WAR;
        } else {
            flags &= !FACTION_FLAG_AT_WAR;
        }
    } else {
        if on
            && (flags & (FACTION_FLAG_INVISIBLE_FORCED | FACTION_FLAG_HIDDEN) != 0
                || flags & FACTION_FLAG_VISIBLE == 0)
        {
            return;
        }
        if (flags & FACTION_FLAG_INACTIVE != 0) == on {
            return;
        }
        if on {
            flags |= FACTION_FLAG_INACTIVE;
        } else {
            flags &= !FACTION_FLAG_INACTIVE;
        }
    }
    row.flags = i32::try_from(flags).unwrap_or(i32::MAX);
}

impl World {
    /// Emote handler: only the hardcoded client emotes (0 = none, 3 =
    /// oneshot wave) pass; mute/anim-cancel gates are not modeled.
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

    /// Text-emote handler: textEmote + emoteNum + target guid.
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

    /// Gameobject-use handler: one gameobject guid.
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

    /// Outdoor-PvP text fan-out. Non-defense is a Silithus zone text (system
    /// chat to players in the zone); defense is an Eastern Plaguelands
    /// defense message to every player on the map, positive entries
    /// resolved as broadcast texts by gender.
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

    /// Area-trigger handler: trigger-script execution, quest-explore
    /// credit, tavern rest flag (rest-type/bonus-rate distinction lands
    /// with rest accrual), ghost-dungeon message (all ghosts are refused;
    /// corpse tracking is not handled yet), level/condition gates, teleport.
    /// Unmodeled branches whose state does not exist yet: cheat-option
    /// and taxi-flight early-outs, battleground entrance / in-BG /
    /// zone-script handling (no BG subsystem), localized teleport
    /// messages.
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
        // Script execution (before the quest/tavern/teleport
        // arms): condition + per-map cooldown gates, then the
        // area-trigger lookup by script name; on `false`,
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
                // S3 (JEF-214): explore completed the quest; the
                // player borrow above has ended, so the CP push runs.
                self.wnl_push_quest_pins(guid_low);
            }
        }
        // Tavern triggers (`areatrigger_tavern`): put the player into
        // tavern rest and stop.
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
                // Names the *opposite* of the player's team
                // (verbatim quirk).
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
        // (zone-script lookup).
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

    /// Logout-request handler immediate path (combat and duels do not
    /// exist yet): logout complete + leave map + back to character
    /// screen state.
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

    /// Audited-opcode arm (S18): every admitted opcode without a service
    /// handler lands here instead of the old silent `execute_stub`. Each
    /// arm is an oracle-cited decision — implement, oracle-silent no-op,
    /// or an explicit deviation/deferral naming the supported behavior.
    /// Battleground-queue arms stay deferred to the JEF-286 lane (no BG
    /// queue runtime exists here); pet arms stay with the pet lane; the
    /// account-data write stays with the persistence save path.
    #[allow(clippy::too_many_lines)] // one audited-opcode relay
    pub(super) fn on_stub_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        match packet.opcode() {
            opcode_id::CMSG_LOGOUT_CANCEL => self.on_logout_cancel(id),
            opcode_id::CMSG_MEETINGSTONE_INFO => self.on_meetingstone_info(id),
            opcode_id::MSG_LOOKING_FOR_GROUP => self.on_lfg(id),
            opcode_id::CMSG_MOUNTSPECIAL_ANIM => self.on_mount_special(id),
            opcode_id::CMSG_SETSHEATHED => self.on_set_sheathed(id, packet),
            opcode_id::CMSG_STANDSTATECHANGE => self.on_stand_state(id, packet),
            opcode_id::CMSG_TOGGLE_PVP => self.on_toggle_pvp(id, packet),
            opcode_id::CMSG_TOGGLE_HELM => self.on_toggle_player_flag(id, PLAYER_FLAG_HIDE_HELM),
            opcode_id::CMSG_TOGGLE_CLOAK => self.on_toggle_player_flag(id, PLAYER_FLAG_HIDE_CLOAK),
            opcode_id::CMSG_SET_FACTION_ATWAR => self.on_set_faction_flag(id, packet, true),
            opcode_id::CMSG_SET_FACTION_INACTIVE => self.on_set_faction_flag(id, packet, false),
            opcode_id::CMSG_SET_WATCHED_FACTION => self.on_set_watched_faction(id, packet),
            opcode_id::CMSG_ZONEUPDATE => self.on_zone_update(id, packet),
            opcode_id::CMSG_WORLD_TELEPORT => self.on_world_teleport(id, packet),
            opcode_id::CMSG_MOVE_SET_RAW_POSITION => self.on_raw_position(id, packet),
            opcode_id::CMSG_TELEPORT_TO_UNIT => self.on_teleport_to_unit(id, packet),
            opcode_id::CMSG_INSPECT => self.on_inspect(id, packet),
            opcode_id::MSG_INSPECT_HONOR_STATS => self.on_inspect_honor(id, packet),
            opcode_id::MSG_TABARDVENDOR_ACTIVATE => self.on_tabard_activate(id, packet),
            opcode_id::CMSG_REQUEST_RAID_INFO => self.on_raid_info(id),
            opcode_id::CMSG_CHAT_IGNORED => self.on_chat_ignored(id, packet),
            opcode_id::CMSG_UNLEARN_SKILL => self.on_unlearn_skill(id, packet),
            opcode_id::CMSG_QUESTGIVER_CANCEL => {
                self.reply_packet(id, WorldPacket::new(opcode_id::SMSG_GOSSIP_COMPLETE));
            }
            // The oracle sends nothing and changes nothing for these.
            opcode_id::CMSG_NEXT_CINEMATIC_CAMERA
            | opcode_id::CMSG_CANCEL_GROWTH_AURA
            | opcode_id::CMSG_PLAYER_LOGOUT
            | opcode_id::CMSG_QUESTGIVER_QUEST_AUTOLAUNCH => {
                self.note_oracle_silent(packet.opcode());
            }
            // `Handle_NULL`: the oracle logs an unimplemented-opcode
            // error and does nothing else
            // (`Server/WorldSession.cpp:847`).
            opcode_id::CMSG_GROUP_CANCEL => self.note_oracle_error(packet.opcode()),
            // `CancelAutoRepeat` interrupts the autorepeat spell
            // (`SpellHandler.cpp:484`); with no autorepeat runtime the
            // interrupt is vacuous, but the oracle is not silent, so
            // this is a recorded deviation, not an equivalence.
            opcode_id::CMSG_CANCEL_AUTO_REPEAT_SPELL => {
                self.note_stub_deferred(id, packet.opcode());
            }
            opcode => self.note_stub_deferred(id, opcode),
        }
    }

    /// Oracle-silent no-op: the handler neither replies nor changes
    /// state (`MiscHandler.cpp:977`, `SpellHandler.cpp:479`,
    /// `MiscHandler.cpp:356`, `QuestHandler.cpp:595`).
    fn note_oracle_silent(&self, opcode: u16) {
        self.log.out(
            Level::Debug,
            &format!("SESSION: opcode 0x{opcode:04X} reached audited no-op (oracle silent)"),
        );
    }

    /// Oracle-error no-op: the handler logs an unimplemented-opcode
    /// error and does nothing else (`Server/WorldSession.cpp:847`
    /// `Handle_NULL` arm). Mirrored at error level.
    fn note_oracle_error(&self, opcode: u16) {
        self.log.out(
            Level::Error,
            &format!("SESSION: received unimplemented opcode 0x{opcode:04X} (oracle Handle_NULL)"),
        );
    }

    /// Explicit deviation/deferral: admitted but unhandled here. Logs at
    /// debug with the owning lane instead of pretending success.
    fn note_stub_deferred(&self, id: SessionId, opcode: u16) {
        let entry = self.sessions.get(&id).map_or(0, |entry| entry.account_id);
        self.log.out(
            Level::Debug,
            &format!(
                "SESSION: opcode 0x{opcode:04X} from account {entry} deferred to {}",
                deferred_lane(opcode),
            ),
        );
    }

    /// Logout-cancel: the request path completes logout immediately, so
    /// there is no pending logout to cancel; the ACK + stand-if-sit are
    /// the observable arms (`MiscHandler.cpp:358`). Root/stun clearing
    /// is unmodeled (no rooted/stun state yet).
    fn on_logout_cancel(&mut self, id: SessionId) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        self.reply_packet(id, WorldPacket::new(opcode_id::SMSG_LOGOUT_CANCEL_ACK));
        if let Some(map) = self.maps.get_mut(&map_key) {
            if let Some(player) = map.player_mut(guid) {
                if player.unit.stand_state() == UNIT_STAND_STATE_SIT {
                    player.unit.values().set_byte(
                        mangos_protocol::update_field_table::offsets::UNIT_FIELD_BYTES_1,
                        0,
                        UNIT_STAND_STATE_STAND,
                    );
                }
            }
        }
        self.drain_map_events();
    }

    /// LFG stub: fixed `uint32 0` (`MiscHandler.cpp:295`).
    fn on_lfg(&mut self, id: SessionId) {
        let mut writer = PacketWriter::new();
        writer.write_u32_le(0);
        let mut packet = WorldPacket::new(opcode_id::MSG_LOOKING_FOR_GROUP);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    /// Meeting-stone info: solo sessions stay silent; grouped sessions
    /// get `(0, NONE)` because no LFG queue runtime can report JOINED
    /// (`LFGHandler.cpp:99`; `MEETINGSTONE_STATUS_NONE` = 5).
    fn on_meetingstone_info(&mut self, id: SessionId) {
        let Some(guid_low) = self.sessions.get(&id).and_then(|entry| entry.player_guid) else {
            return;
        };
        if !self.player_group.contains_key(&guid_low) {
            return;
        }
        let mut writer = PacketWriter::new();
        writer.write_u32_le(0);
        writer.write_u8(5);
        let mut packet = WorldPacket::new(opcode_id::SMSG_MEETINGSTONE_SETQUEUE);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    /// Mount-special broadcast: guid-only packet to the visibility set
    /// (`MovementHandler.cpp:1001`). Range matches the say-range
    /// broadcast used elsewhere on this side.
    fn on_mount_special(&mut self, id: SessionId) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let mut writer = PacketWriter::new();
        writer.write_u64_le(guid.raw());
        let mut packet = WorldPacket::new(opcode_id::SMSG_MOUNTSPECIAL_ANIM);
        packet.take_writer(writer);
        if let Some(map) = self.maps.get_mut(&map_key) {
            map.broadcast_packet_in_range(guid, self.config.listen_range_say, false, &packet);
        }
        self.drain_map_events();
    }

    /// Sheath select: range-checked set plus the sheathing-cancel aura
    /// interrupt (`CombatHandler.cpp:83`). The aura arm is unmodeled (no
    /// interrupt-flag runtime), so only the state set lands.
    fn on_set_sheathed(&mut self, id: SessionId, packet: &WorldPacket) {
        let body = packet.body();
        if body.len() < 4 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let sheathed = u32::from_le_bytes(body[..4].try_into().expect("4 bytes"));
        if sheathed >= MAX_SHEATH_STATE {
            return;
        }
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if let Some(map) = self.maps.get_mut(&map_key) {
            if let Some(player) = map.player_mut(guid) {
                player.unit.values().set_byte(
                    mangos_protocol::update_field_table::offsets::UNIT_FIELD_BYTES_2,
                    0,
                    u8::try_from(sheathed).unwrap_or(u8::MAX),
                );
            }
        }
        self.drain_map_events();
    }

    /// Stand-state select: only stand/sit/sleep/kneel pass, and the
    /// prevent-anim flag blocks (`MiscHandler.cpp:458`). The
    /// anim-cancel aura interrupt is unmodeled (no interrupt-flag
    /// runtime), so only the state set lands.
    fn on_stand_state(&mut self, id: SessionId, packet: &WorldPacket) {
        let body = packet.body();
        if body.len() < 4 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let raw = u32::from_le_bytes(body[..4].try_into().expect("4 bytes"));
        let Ok(state) = u8::try_from(raw) else {
            return;
        };
        if !matches!(
            state,
            UNIT_STAND_STATE_STAND
                | UNIT_STAND_STATE_SIT
                | UNIT_STAND_STATE_SLEEP
                | UNIT_STAND_STATE_KNEEL
        ) {
            return;
        }
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if let Some(map) = self.maps.get_mut(&map_key) {
            if let Some(player) = map.player_mut(guid) {
                let flags = player
                    .unit
                    .world
                    .object
                    .values()
                    .get_u32(mangos_protocol::update_field_table::offsets::UNIT_FIELD_FLAGS);
                if flags & UNIT_FLAG_PREVENT_ANIM != 0 {
                    return;
                }
                player.unit.values().set_byte(
                    mangos_protocol::update_field_table::offsets::UNIT_FIELD_BYTES_1,
                    0,
                    state,
                );
            }
        }
        self.drain_map_events();
    }

    /// `PvP`-desired flip: explicit 1-byte set or toggle, then the desired
    /// branch (`MiscHandler.cpp:382`). The `UpdatePvP` re-check is
    /// unmodeled (no area-timer `PvP` runtime), so the flag set lands.
    fn on_toggle_pvp(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let body = packet.body();
        if let Some(map) = self.maps.get_mut(&map_key) {
            if let Some(player) = map.player_mut(guid) {
                let values = player.unit.values();
                if body.len() == 1 {
                    if body[0] != 0 {
                        values.set_flag(
                            mangos_protocol::update_field_table::offsets::PLAYER_FLAGS,
                            PLAYER_FLAG_PVP_DESIRED,
                        );
                    } else {
                        values.remove_flag(
                            mangos_protocol::update_field_table::offsets::PLAYER_FLAGS,
                            PLAYER_FLAG_PVP_DESIRED,
                        );
                    }
                } else {
                    values.toggle_flag(
                        mangos_protocol::update_field_table::offsets::PLAYER_FLAGS,
                        PLAYER_FLAG_PVP_DESIRED,
                    );
                }
            }
        }
        self.drain_map_events();
    }

    /// Helm/cloak visibility toggles: unconditional player-flag flips
    /// (`CharacterHandler.cpp:795`).
    fn on_toggle_player_flag(&mut self, id: SessionId, flag: u32) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if let Some(map) = self.maps.get_mut(&map_key) {
            if let Some(player) = map.player_mut(guid) {
                player.unit.values().toggle_flag(
                    mangos_protocol::update_field_table::offsets::PLAYER_FLAGS,
                    flag,
                );
            }
        }
        self.drain_map_events();
    }

    /// Faction at-war / inactive flips over the deferred reputation rows
    /// (`CharacterHandler.cpp:733`, `:786`; `ReputationMgr.cpp:332`,
    /// `:366`). The combat gate is unmodeled (no combat state yet), and
    /// nothing is sent: the standing packet only piggybacks the next rep
    /// change, while the save diff persists the rows.
    fn on_set_faction_flag(&mut self, id: SessionId, packet: &WorldPacket, at_war: bool) {
        let body = packet.body();
        if body.len() < 5 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let faction = u32::from_le_bytes(body[..4].try_into().expect("4 bytes"));
        let on = body[4] != 0;
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if let Some(map) = self.maps.get_mut(&map_key) {
            if let Some(player) = map.player_mut(guid) {
                set_faction_flag(&mut player.deferred.reputation, faction, on, at_war);
            }
        }
        self.drain_map_events();
    }

    /// Watched faction index: direct update-field write (build 5875 is
    /// past the 1.9.4 gate, so the write always applies;
    /// `CharacterHandler.cpp:777`).
    fn on_set_watched_faction(&mut self, id: SessionId, packet: &WorldPacket) {
        let body = packet.body();
        if body.len() < 4 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let rep_id = u32::from_le_bytes(body[..4].try_into().expect("4 bytes"));
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if let Some(map) = self.maps.get_mut(&map_key) {
            if let Some(player) = map.player_mut(guid) {
                player.unit.values().set_u32(
                    mangos_protocol::update_field_table::offsets::PLAYER_FIELD_WATCHED_FACTION_INDEX,
                    rep_id,
                );
            }
        }
        self.drain_map_events();
    }

    /// Zone update: the client value is read and discarded; the server
    /// zone/area wins (`MiscHandler.cpp:400`). The Mac-on-transport
    /// standstate echo is unmodeled (no client-OS tracking).
    fn on_zone_update(&mut self, id: SessionId, packet: &WorldPacket) {
        if packet.body().len() < 4 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if let Some(map) = self.maps.get_mut(&map_key) {
            map.update_player_zone(guid, false);
        }
        self.drain_map_events();
    }

    /// GM world teleport: administrator-gated full teleport, permission
    /// notification otherwise, taxi-flight silent
    /// (`MiscHandler.cpp:1127`). The security scale matches the oracle
    /// 1:1 (`Common.h:144`), so the gate is `>= security::ADMINISTRATOR`.
    fn on_world_teleport(&mut self, id: SessionId, packet: &WorldPacket) {
        let body = packet.body();
        if body.len() < 24 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if self.is_taxi_flying(map_key, guid) {
            return;
        }
        let security = self
            .sessions
            .get(&id)
            .map_or(security::PLAYER, |entry| entry.auth.security);
        if security < security::ADMINISTRATOR {
            self.send_lang_notification(id, 804);
            return;
        }
        let map_id = u32::from_le_bytes(body[4..8].try_into().expect("4 bytes"));
        let x = f32::from_le_bytes(body[8..12].try_into().expect("4 bytes"));
        let y = f32::from_le_bytes(body[12..16].try_into().expect("4 bytes"));
        let z = f32::from_le_bytes(body[16..20].try_into().expect("4 bytes"));
        let o = f32::from_le_bytes(body[20..24].try_into().expect("4 bytes"));
        self.teleport_player(
            id,
            map_id,
            mangos_movement::movement_info::Position::new(x, y, z, o),
        );
    }

    /// GM same-map teleport: administrator-gated near teleport, permission
    /// notification otherwise, not-in-world/taxi silent
    /// (`MiscHandler.cpp:1163`). Same 1:1 security scale as above.
    fn on_raw_position(&mut self, id: SessionId, packet: &WorldPacket) {
        let body = packet.body();
        if body.len() < 16 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        if self.is_taxi_flying(map_key, guid) {
            return;
        }
        let security = self
            .sessions
            .get(&id)
            .map_or(security::PLAYER, |entry| entry.auth.security);
        if security < security::ADMINISTRATOR {
            self.send_lang_notification(id, 804);
            return;
        }
        let x = f32::from_le_bytes(body[0..4].try_into().expect("4 bytes"));
        let y = f32::from_le_bytes(body[4..8].try_into().expect("4 bytes"));
        let z = f32::from_le_bytes(body[8..12].try_into().expect("4 bytes"));
        let o = f32::from_le_bytes(body[12..16].try_into().expect("4 bytes"));
        if let Some(map) = self.maps.get_mut(&map_key) {
            map.teleport_player_in_map(guid, position_of(x, y, z, o));
        }
        self.drain_map_events();
    }

    /// Oracle taxi-flight check (`IsTaxiFlying`): live taxi path nodes
    /// present on the map player (`taxi.rs` flight tracking).
    fn is_taxi_flying(&self, map_key: MapKey, guid: ObjectGuid) -> bool {
        self.maps.get(&map_key).is_some_and(|map| {
            map.player(guid)
                .is_some_and(|player| !player.taxi_path_nodes.is_empty())
        })
    }

    /// Teleport-to-unit: the `.goname <name>` effect
    /// (`MiscHandler.cpp:1115`). Names over 12 bytes stay silent; the
    /// requester needs the `goname` table security
    /// (`commands_table.rs:6345`, ticket-master band). The target is an
    /// online normalized-name lookup, and the requester teleports to the
    /// target's map and position — the wire effect of the oracle's chat
    /// inject, without routing through the not-yet-landed command
    /// effect handler.
    fn on_teleport_to_unit(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let name = reader.read_cstring();
        if name.len() > 12 {
            return;
        }
        let security = self
            .sessions
            .get(&id)
            .map_or(security::PLAYER, |entry| entry.auth.security);
        if security < security::TICKETMASTER {
            return;
        }
        let Some(normalized) = normalize_player_name(&name) else {
            return;
        };
        let Some((target_low, _, _)) = self.find_online_player_by_name(&normalized) else {
            return;
        };
        let Some(&target_key) = self.player_map.get(&target_low) else {
            return;
        };
        let target_guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, target_low);
        let Some(dest_pos) = self.maps.get(&target_key).and_then(|map| {
            map.player(target_guid)
                .map(|player| player.unit.world.position())
        }) else {
            return;
        };
        self.teleport_player(id, target_key.map_id, dest_pos);
    }

    /// Inspect: selection set plus the guid-only `SMSG_INSPECT` reply;
    /// silent on missing/out-of-range/attackable targets
    /// (`MiscHandler.cpp:1002`, `INSPECT_DISTANCE` 10.0).
    fn on_inspect(&mut self, id: SessionId, packet: &WorldPacket) {
        let body = packet.body();
        if body.len() < 8 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let target =
            ObjectGuid::from_raw(u64::from_le_bytes(body[..8].try_into().expect("8 bytes")));
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let ok = self.maps.get(&map_key).is_some_and(|map| {
            let (Some(me), Some(target_player)) = (map.player(guid), map.player(target)) else {
                return false;
            };
            if !target_player.unit.is_alive() {
                return false;
            }
            if self.team_id_for_race(me.unit.race())
                != self.team_id_for_race(target_player.unit.race())
            {
                return false;
            }
            let a = me.unit.world.position();
            let b = target_player.unit.world.position();
            let dx = a.x - b.x;
            let dy = a.y - b.y;
            let dz = a.z - b.z;
            dx * dx + dy * dy + dz * dz <= INSPECT_DISTANCE * INSPECT_DISTANCE
        });
        if !ok {
            return;
        }
        if let Some(map) = self.maps.get_mut(&map_key) {
            if let Some(player) = map.player_mut(guid) {
                player.unit.values().set_guid(
                    mangos_protocol::update_field_table::offsets::UNIT_FIELD_TARGET,
                    target,
                );
            }
        }
        let mut writer = PacketWriter::new();
        writer.write_u64_le(target.raw());
        let mut reply = WorldPacket::new(opcode_id::SMSG_INSPECT);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
        self.drain_map_events();
    }

    /// Honor-stats inspect: same guards, then the full honor packet
    /// (`MiscHandler.cpp:1024`; 1.12.1 build, so the 1.6.1 this-week
    /// fields and rank bar are included).
    fn on_inspect_honor(&mut self, id: SessionId, packet: &WorldPacket) {
        let body = packet.body();
        if body.len() < 8 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let target =
            ObjectGuid::from_raw(u64::from_le_bytes(body[..8].try_into().expect("8 bytes")));
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let reply = self.maps.get(&map_key).and_then(|map| {
            let (me, target_player) = (map.player(guid)?, map.player(target)?);
            if !target_player.unit.is_alive() {
                return None;
            }
            if self.team_id_for_race(me.unit.race())
                != self.team_id_for_race(target_player.unit.race())
            {
                return None;
            }
            let a = me.unit.world.position();
            let b = target_player.unit.world.position();
            let dx = a.x - b.x;
            let dy = a.y - b.y;
            let dz = a.z - b.z;
            if dx * dx + dy * dy + dz * dz > INSPECT_DISTANCE * INSPECT_DISTANCE {
                return None;
            }
            let values = target_player.unit.world.object.values();
            let mut writer = PacketWriter::new();
            writer.write_u64_le(target.raw());
            writer.write_u8(values.get_byte(offsets::PLAYER_FIELD_BYTES, 3));
            writer.write_u32_le(values.get_u32(offsets::PLAYER_FIELD_SESSION_KILLS));
            writer.write_u16_le(values.get_u16(offsets::PLAYER_FIELD_YESTERDAY_KILLS, 0));
            writer.write_u16_le(0);
            writer.write_u16_le(values.get_u16(offsets::PLAYER_FIELD_LAST_WEEK_KILLS, 0));
            writer.write_u16_le(0);
            writer.write_u16_le(values.get_u16(offsets::PLAYER_FIELD_THIS_WEEK_KILLS, 0));
            writer.write_u16_le(0);
            writer.write_u32_le(values.get_u32(offsets::PLAYER_FIELD_LIFETIME_HONORBALE_KILLS));
            writer.write_u32_le(values.get_u32(offsets::PLAYER_FIELD_LIFETIME_DISHONORBALE_KILLS));
            writer.write_u32_le(values.get_u32(offsets::PLAYER_FIELD_YESTERDAY_CONTRIBUTION));
            writer.write_u32_le(values.get_u32(offsets::PLAYER_FIELD_LAST_WEEK_CONTRIBUTION));
            writer.write_u32_le(values.get_u32(offsets::PLAYER_FIELD_THIS_WEEK_CONTRIBUTION));
            writer.write_u32_le(values.get_u32(offsets::PLAYER_FIELD_LAST_WEEK_RANK));
            writer.write_u8(values.get_byte(offsets::PLAYER_FIELD_BYTES2, 0));
            let mut reply = WorldPacket::new(opcode_id::MSG_INSPECT_HONOR_STATS);
            reply.take_writer(writer);
            Some(reply)
        });
        if let Some(reply) = reply {
            self.reply_packet(id, reply);
        }
    }

    /// Skill unlearn: the race/class unlearnable gate
    /// (`SKILL_FLAG_UNLEARNABLE` = 0x20, `SkillHandler.cpp:68`), then
    /// the skill-row removal (`SetSkill(id, 0, 0)` erase arm). The
    /// anticheat-log arm is unmodeled (no passive-anticheat sink on
    /// this path); the spell/bonus cascade is unmodeled too, so the
    /// removal lands and the cascade stays future work.
    fn on_unlearn_skill(&mut self, id: SessionId, packet: &WorldPacket) {
        let body = packet.body();
        if body.len() < 4 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let skill_id = u32::from_le_bytes(body[..4].try_into().expect("4 bytes"));
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let unlearnable = self.maps.get(&map_key).is_some_and(|map| {
            map.player(guid).is_some_and(|player| {
                let race = u32::from(player.unit.race());
                let class = u32::from(player.unit.class());
                self.deps
                    .world_stores
                    .skills
                    .race_class_info(skill_id, race, class)
                    .is_some_and(|entry| entry.flags & 0x20 != 0)
            })
        });
        if !unlearnable {
            return;
        }
        if let Some(map) = self.maps.get_mut(&map_key) {
            if let Some(player) = map.player_mut(guid) {
                player.deferred.skills.retain(|row| row.skill != skill_id);
            }
        }
        self.drain_map_events();
    }

    /// Tabard-vendor activate: the shaped vendor reply
    /// (`NPCHandler.cpp:49`). The designer-flag interact check is
    /// unmodeled (no NPC-flag interact runtime on this path), so any
    /// guid answers.
    fn on_tabard_activate(&mut self, id: SessionId, packet: &WorldPacket) {
        let body = packet.body();
        if body.len() < 8 {
            self.bad_packet(id, packet.opcode());
            return;
        }
        let vendor =
            ObjectGuid::from_raw(u64::from_le_bytes(body[..8].try_into().expect("8 bytes")));
        self.clear_gossip_menu(id);
        let mut writer = PacketWriter::new();
        write_guid(&mut writer, vendor);
        let mut reply = WorldPacket::new(opcode_id::MSG_TABARDVENDOR_ACTIVATE);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }

    /// Raid-instance info: permanent binds only, with the scheduled
    /// time-to-reset (`GroupHandler.cpp:897`, `Player.cpp:15852`). No
    /// binds means an empty count, never silence.
    fn on_raid_info(&mut self, id: SessionId) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let now = unix_now();
        let mut writer = PacketWriter::new();
        let binds: Vec<(u32, u32, u32)> = self
            .maps
            .get(&map_key)
            .and_then(|map| map.player(guid))
            .map(|player| {
                player
                    .deferred
                    .bound_instances
                    .iter()
                    .filter(|row| row.permanent != 0)
                    .filter_map(|row| {
                        Some((
                            row.map?,
                            row.reset_time.map_or(0, |reset| {
                                u32::try_from(reset.saturating_sub(now).min(u32::MAX as u64))
                                    .unwrap_or(u32::MAX)
                            }),
                            row.id?,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        writer.write_u32_le(binds.len() as u32);
        for (map_id, reset_in, instance_id) in binds {
            writer.write_u32_le(map_id);
            writer.write_u32_le(reset_in);
            writer.write_u32_le(instance_id);
        }
        let mut reply = WorldPacket::new(opcode_id::SMSG_RAID_INSTANCE_INFO);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }
}
