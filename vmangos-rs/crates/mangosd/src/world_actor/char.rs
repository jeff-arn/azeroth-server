//! Character create/rename/delete handlers: `impl World` blocks, same
//! owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Character-enum reply: builds the packet from the async rows and sends
    /// it to the session.
    pub(super) fn on_char_enum_ready(
        &mut self,
        account_id: u32,
        rows: Result<Vec<CharEnumRow>, DbError>,
    ) {
        let Some(id) = self.by_account.get(&account_id).copied() else {
            return;
        };
        let rows = match rows {
            Ok(rows) => rows,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("char enum query failed: {e}"));
                Vec::new()
            }
        };
        let built = build_char_enum(&rows, &self.deps.enum_stores);
        let Some(entry) = self.sessions.get_mut(&id) else {
            return;
        };
        entry.characters_count = built.count;
        entry.character_max_level = entry.character_max_level.max(built.max_level);
        if !send_packet(entry, built.packet) {
            self.disconnect(id);
        }
    }

    /// One-byte character-create result.
    /// One-byte character-rename failure result.
    fn send_char_rename_result(&mut self, id: SessionId, code: u8) {
        let mut writer = PacketWriter::new();
        writer.write_u8(code);
        let mut packet = WorldPacket::new(opcode_id::SMSG_CHAR_RENAME);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    /// Character-rename handler: normalize + name check + reserved gate,
    /// then the forced-rename DB gate; success replies success + guid +
    /// name and invalidates the player on every client. The async two-step
    /// collapses to one actor call (single-writer); name queries read the
    /// DB directly (no name cache).
    pub(super) fn on_char_rename(&mut self, id: SessionId, packet: &WorldPacket) {
        const CREATE_ERROR: u8 = 47;
        const NAME_NO_NAME: u8 = 69;
        const NAME_RESERVED: u8 = 75;
        const RESPONSE_SUCCESS: u8 = 0;

        let mut reader = packet.reader();
        let Ok(raw_guid) = reader.read_u64_le() else {
            self.bad_packet(id, opcode_id::CMSG_CHAR_RENAME);
            return;
        };
        let guid = ObjectGuid::from_raw(raw_guid);
        let raw_name = reader.read_cstring();
        let Some((account_id, security_level)) = self
            .sessions
            .get(&id)
            .map(|entry| (entry.account_id, entry.auth.security))
        else {
            return;
        };
        let Some(name) = normalize_player_name(&raw_name) else {
            self.send_char_rename_result(id, NAME_NO_NAME);
            return;
        };
        let name_code = check_player_name(
            &name,
            self.config.min_player_name,
            self.config.strict_player_names,
            self.config.realm_zone,
        );
        if name_code != CHAR_NAME_SUCCESS {
            self.send_char_rename_result(id, name_code);
            return;
        }
        if security_level == security::PLAYER {
            match self.deps.petition.is_reserved_name(&name) {
                Ok(true) => {
                    self.send_char_rename_result(id, NAME_RESERVED);
                    return;
                }
                Ok(false) => {}
                Err(e) => self
                    .log
                    .out(Level::Error, &format!("reserved name check failed: {e}")),
            }
        }
        let guid_low = guid.counter();
        match self
            .deps
            .char_queries
            .rename_character(guid_low, account_id, &name)
        {
            Ok(Some(old_name)) => {
                self.log.out(
                    Level::Basic,
                    &format!(
                        "Account: {account_id} Character:[{old_name}] (guid:{guid_low}) Changed name to: {name}"
                    ),
                );
                let mut writer = PacketWriter::new();
                writer.write_u8(RESPONSE_SUCCESS);
                writer.write_u64_le(guid.raw());
                writer.write_cstring(&name);
                let mut packet = WorldPacket::new(opcode_id::SMSG_CHAR_RENAME);
                packet.take_writer(writer);
                self.reply_packet(id, packet);
                // Invalidate the player on all clients.
                let sessions: Vec<SessionId> = self.sessions.keys().copied().collect();
                for session in sessions {
                    let mut writer = PacketWriter::new();
                    writer.write_u64_le(guid.raw());
                    let mut packet = WorldPacket::new(opcode_id::SMSG_INVALIDATE_PLAYER);
                    packet.take_writer(writer);
                    self.reply_packet(session, packet);
                }
            }
            Ok(None) => self.send_char_rename_result(id, CREATE_ERROR),
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("character rename failed: {e}"));
                self.send_char_rename_result(id, CREATE_ERROR);
            }
        }
    }

    fn send_char_create_result(&mut self, id: SessionId, code: u8) {
        let mut writer = PacketWriter::new();
        writer.write_u8(code);
        let mut packet = WorldPacket::new(opcode_id::SMSG_CHAR_CREATE);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    /// One-byte character-delete result.
    fn send_char_delete_result(&mut self, id: SessionId, code: u8) {
        let mut writer = PacketWriter::new();
        writer.write_u8(code);
        let mut packet = WorldPacket::new(opcode_id::SMSG_CHAR_DELETE);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    /// Character-create handler: synchronous. Unmodeled: the appearance
    /// section gate and the profane/reserved name DBC checks (no stores
    /// loaded; the `reserved_name` DB table gate below is live).
    #[allow(clippy::too_many_lines)]
    pub(super) fn on_char_create(&mut self, id: SessionId, packet: &WorldPacket) {
        use mangos_db::characters::NewCharacter;
        // Response codes.
        const SUCCESS: u8 = 46;
        const ERROR: u8 = 47;
        const FAILED: u8 = 48;
        const NAME_IN_USE: u8 = 49;
        const DISABLED: u8 = 50;
        const PVP_TEAMS_VIOLATION: u8 = 51;
        const SERVER_LIMIT: u8 = 52;
        const NAME_NO_NAME: u8 = 69;
        const NAME_RESERVED: u8 = 75;

        let mut reader = packet.reader();
        let raw_name = reader.read_cstring();
        let (Ok(race), Ok(class)) = (reader.read_u8(), reader.read_u8()) else {
            self.bad_packet(id, opcode_id::CMSG_CHAR_CREATE);
            return;
        };
        let fields = (
            reader.read_u8(),
            reader.read_u8(),
            reader.read_u8(),
            reader.read_u8(),
            reader.read_u8(),
            reader.read_u8(),
            reader.read_u8(),
        );
        let (
            Ok(gender),
            Ok(skin),
            Ok(face),
            Ok(hair_style),
            Ok(hair_color),
            Ok(facial_hair),
            Ok(_outfit),
        ) = fields
        else {
            self.bad_packet(id, opcode_id::CMSG_CHAR_CREATE);
            return;
        };
        let Some((account_id, security_level, characters_count)) =
            self.sessions.get(&id).map(|entry| {
                (
                    entry.account_id,
                    entry.auth.security,
                    entry.characters_count,
                )
            })
        else {
            return;
        };
        let race_dbc = self.deps.race_class_dbc.races.get(&u32::from(race));

        if security_level == security::PLAYER && self.config.characters_creating_disabled != 0 {
            let mask = self.config.characters_creating_disabled;
            let disabled = match race_dbc.map(|r| r.team_id) {
                Some(7) => mask & (1 << 0) != 0,
                Some(1) => mask & (1 << 1) != 0,
                _ => false,
            };
            if disabled {
                self.send_char_create_result(id, DISABLED);
                return;
            }
        }
        if race_dbc.is_none() || !self.deps.race_class_dbc.classes.contains(&u32::from(class)) {
            self.log.out(
                Level::Error,
                &format!("Attempt to create character of invalid Class ({class}) or Race ({race})"),
            );
            self.send_char_create_result(id, FAILED);
            return;
        }
        // CHRRACES_FLAGS_NOT_PLAYABLE = 0x01.
        if self
            .deps
            .race_class_dbc
            .race_flags
            .get(&u32::from(race))
            .is_some_and(|flags| flags & 0x01 != 0)
        {
            self.send_char_create_result(id, DISABLED);
            return;
        }
        let Some(name) = normalize_player_name(&raw_name) else {
            self.send_char_create_result(id, NAME_NO_NAME);
            return;
        };
        let name_code = check_player_name(
            &name,
            self.config.min_player_name,
            self.config.strict_player_names,
            self.config.realm_zone,
        );
        if name_code != CHAR_NAME_SUCCESS {
            self.send_char_create_result(id, name_code);
            return;
        }
        if security_level == security::PLAYER {
            match self.deps.petition.is_reserved_name(&name) {
                Ok(true) => {
                    self.send_char_create_result(id, NAME_RESERVED);
                    return;
                }
                Ok(false) => {}
                Err(e) => self
                    .log
                    .out(Level::Error, &format!("reserved name check failed: {e}")),
            }
        }
        match self.deps.char_queries.name_in_use(&name) {
            Ok(true) => {
                self.send_char_create_result(id, NAME_IN_USE);
                return;
            }
            Ok(false) => {}
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("name-in-use check failed: {e}"));
                self.send_char_create_result(id, ERROR);
                return;
            }
        }
        if u32::from(characters_count) >= self.config.characters_per_realm {
            self.send_char_create_result(id, SERVER_LIMIT);
            return;
        }
        let is_pvp_realm = matches!(self.config.game_type, 1 | 8 | 16);
        let allow_two_side = !is_pvp_realm
            || self.config.allow_two_side_accounts
            || security_level > security::PLAYER;
        if !allow_two_side {
            let rows = self
                .deps
                .char_queries
                .char_enum(account_id)
                .unwrap_or_default();
            if let Some(first) = rows.first() {
                let new_team = race_dbc.map_or(0, |r| r.team_id);
                let acc_team = self
                    .deps
                    .race_class_dbc
                    .races
                    .get(&u32::from(first.race))
                    .map_or(0, |r| r.team_id);
                if first.race == 0 || acc_team != new_team {
                    self.send_char_create_result(id, PVP_TEAMS_VIOLATION);
                    return;
                }
            }
        }
        // `SaveNewPlayer` gates: create-info pair and
        // single-bit gender, both plain `false` in the fork.
        let infos = &self.deps.world_stores.player_infos;
        let Some(info) = infos
            .create_info(u32::from(race), u32::from(class))
            .copied()
        else {
            self.send_char_create_result(id, ERROR);
            return;
        };
        if gender > 1 {
            self.send_char_create_result(id, ERROR);
            return;
        }
        let level = if security_level >= security::MODERATOR {
            self.config.start_gm_level
        } else {
            self.config.start_player_level
        }
        .min(infos.max_player_level().max(1));
        let class_info = infos.class_level_info(u32::from(class), level);
        let level_stats = infos.level_info(u32::from(race), u32::from(class), level);
        let (base_health, base_mana) = class_info.map_or((0, 0), |c| (c.basehealth, c.basemana));
        let stats = level_stats.map_or([0u8; 5], |s| s.stats);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let health = (f32::from(base_health)
            + mangos_entities::player::health_bonus_from_stamina(f32::from(stats[2])))
            as u32;
        let power_type = self
            .deps
            .race_class_dbc
            .class_power
            .get(&u32::from(class))
            .copied()
            .unwrap_or(0);
        let mut powers = [0u32; 5];
        if power_type == 0 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                powers[0] = (f32::from(base_mana)
                    + mangos_entities::player::mana_bonus_from_intellect(f32::from(stats[3])))
                    as u32;
            }
        } else if power_type == 3 {
            powers[3] = 100;
        }
        // Equipment cache + ammo (`SaveNewPlayer` starter
        // pass): every empty allowed slot takes the item,
        // fork included; slot indices cap at the cache
        // width (the fork writes past its 20-wide array
        // for extra bag slots — not replicated).
        let prototypes = &self.deps.world_stores.item_prototypes;
        let mut cache = [0u32; 20];
        let mut ammo_id = 0u32;
        for item in infos.create_items(u32::from(race), u32::from(class)) {
            let Some(proto) = prototypes.get(item.item_id) else {
                continue;
            };
            for slot in mangos_world_data::item_prototype::allowed_equip_slots(
                proto,
                u32::from(class),
                false,
            )
            .into_iter()
            .flatten()
            {
                let slot = usize::from(slot);
                if slot < cache.len() && cache[slot] == 0 {
                    cache[slot] = item.item_id;
                }
            }
            if proto.inventory_type == 24 {
                ammo_id = item.item_id;
            }
        }
        let mut equipment_cache = String::new();
        for item_id in cache {
            equipment_cache.push_str(&item_id.to_string());
            equipment_cache.push_str(" 0 ");
        }
        let spells = &self.deps.world_stores.spells;
        let actions: Vec<(u8, u32, u8)> = infos
            .create_actions(u32::from(race), u32::from(class))
            .iter()
            .filter(|a| {
                is_action_button_data_valid(
                    a.button,
                    a.action,
                    a.action_type,
                    |spell| spells.spells.contains_key(&spell),
                    |item| prototypes.get(item).is_some(),
                )
            })
            .map(|a| (a.button, a.action, a.action_type))
            .collect();
        let taxi_words = {
            let mut words = [0u32; 8];
            words[0] = self
                .deps
                .race_class_dbc
                .starting_taxi_mask
                .get(&u32::from(race))
                .copied()
                .unwrap_or(0);
            let mut text = String::new();
            for word in words {
                text.push_str(&word.to_string());
                text.push(' ');
            }
            text
        };
        // Starting skills: the trained-skill grants of learning
        // the race/class default spells (`LearnDefaultSpells` /
        // `UpdateSpellTrainedSkills` shape), written to
        // `character_skills` in the create transaction.
        let stores = &self.deps.world_stores;
        let skills = mangos_entities::player::Player::starting_skill_rows(
            infos.default_spells(u32::from(race), u32::from(class)),
            u32::from(race),
            u32::from(class),
            level,
            &stores.spells,
            Some(&stores.skills),
        )
        .into_iter()
        .map(|row| (row.skill, row.value, row.max))
        .collect();
        let new = NewCharacter {
            account_id,
            name,
            race,
            class,
            gender,
            skin,
            face,
            hair_style,
            hair_color,
            facial_hair,
            level,
            money: self.config.start_player_money.min(MAX_MONEY_AMOUNT),
            map_id: info.map_id,
            position_x: info.position_x,
            position_y: info.position_y,
            position_z: info.position_z,
            orientation: info.orientation,
            taxi_mask: taxi_words,
            extra_flags: if security_level > security::PLAYER {
                0x0002 // PLAYER_EXTRA_GM_ACCEPT_TICKETS
            } else {
                0x0004 // PLAYER_EXTRA_ACCEPT_WHISPERS
            },
            health,
            powers,
            equipment_cache,
            ammo_id,
            actions,
            skills,
            now: unix_now(),
        };
        match self.deps.char_queries.create_character(&new) {
            Ok(guid) => {
                let count = if let Some(entry) = self.sessions.get_mut(&id) {
                    entry.characters_count = entry.characters_count.saturating_add(1);
                    u32::from(entry.characters_count)
                } else {
                    return;
                };
                if let Err(e) = self
                    .deps
                    .char_queries
                    .sync_realm_char_count(account_id, count)
                {
                    self.log
                        .out(Level::Error, &format!("realm char count sync failed: {e}"));
                }
                self.log.out(
                    Level::Basic,
                    &format!(
                        "Account {account_id} created character {} guid {guid}",
                        new.name
                    ),
                );
                // Tutorials persist with character creation, like the
                // C++ `SaveTutorialsData` call in `Player::SaveNewPlayer`.
                self.save_tutorials(id);
                self.send_char_create_result(id, SUCCESS);
            }
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("character create failed: {e}"));
                self.send_char_create_result(id, ERROR);
            }
        }
    }

    /// Character-delete handler.
    pub(super) fn on_char_delete(&mut self, id: SessionId, packet: &WorldPacket) {
        const SUCCESS: u8 = 57;
        const FAILED: u8 = 58;
        let mut reader = packet.reader();
        let Ok(raw_guid) = reader.read_u64_le() else {
            self.bad_packet(id, opcode_id::CMSG_CHAR_DELETE);
            return;
        };
        let guid_low = ObjectGuid::from_raw(raw_guid).counter();
        // Can't delete a loaded (still loading) character.
        if self
            .sessions
            .values()
            .any(|entry| entry.player_loading && entry.loading_guid == Some(guid_low))
        {
            return;
        }
        if self
            .guilds
            .values()
            .any(|guild| guild.leader_low() == guid_low)
        {
            self.send_char_delete_result(id, FAILED);
            return;
        }
        let Ok(Some(owner)) = self.deps.char_queries.character_owner(guid_low) else {
            return;
        };
        let Some(account_id) = self.sessions.get(&id).map(|entry| entry.account_id) else {
            return;
        };
        if owner.account_id != account_id {
            return;
        }
        self.log.out(
            Level::Basic,
            &format!(
                "Account {account_id} deleted character {} guid {guid_low}",
                owner.name
            ),
        );
        // Online (ALT-F4 residue): log the character out first.
        if let Some(online_id) = self.player_session.get(&guid_low).copied() {
            self.on_logout_request(online_id);
        }
        let mut method = self.config.char_delete_method;
        if owner.level < self.config.char_delete_min_level {
            method = 0;
        }
        self.perform_character_delete(guid_low, account_id, method);
        self.send_char_delete_result(id, SUCCESS);
    }

    /// Character deletion: live half + DB call + realm recount (guild
    /// removal, group removal, petition purge, then the resolved DB
    /// plan). Corpse-to-bones conversion is unmodeled until the corpse
    /// system exists.
    fn perform_character_delete(&mut self, guid_low: u32, account_id: u32, method: u32) {
        if let Some(guild_id) = self.player_guild.get(&guid_low).copied() {
            let result = self
                .guilds
                .get_mut(&guild_id)
                .map(|guild| guild.del_member(guid_low, false));
            if let Some((fx, need_disband)) = result {
                self.player_guild.remove(&guid_low);
                self.apply_guild_fx(fx);
                if need_disband {
                    self.guild_disband_now(guild_id);
                }
            }
        }
        if let Some(key) = self.player_group.get(&guid_low).copied() {
            self.remove_from_group(key, guid_low, crate::group::remove_method::LEAVE);
        }
        self.remove_petitions_and_signs(guid_low, 0);
        // `ObjectAccessor::ConvertCorpseForPlayer`:
        // the character's corpse becomes bones (or is
        // removed) and its persisted row dies with it.
        let owner_guid = player_guid(guid_low);
        let corpse_keys: Vec<MapKey> = self
            .maps
            .iter()
            .filter(|(_, map)| map.corpse_for_player(owner_guid).is_some())
            .map(|(key, _)| *key)
            .collect();
        for key in corpse_keys {
            if let Some(map) = self.maps.get_mut(&key) {
                map.spawn_corpse_bones_for(owner_guid);
            }
        }
        self.drain_map_events();
        let plan = mangos_db::characters::DeletePlan {
            method: u8::try_from(method).unwrap_or(0),
            account_id,
            mail_delivery_delay_secs: self.config.mail_delivery_delay_secs,
            now: unix_now(),
        };
        if let Err(e) = self.deps.char_queries.delete_character(guid_low, &plan) {
            self.log
                .out(Level::Error, &format!("character delete failed: {e}"));
            return;
        }
        if account_id != 0 {
            match self.deps.char_queries.character_count(account_id) {
                Ok(count) => {
                    if let Err(e) = self
                        .deps
                        .char_queries
                        .sync_realm_char_count(account_id, count)
                    {
                        self.log.out(
                            Level::Error,
                            &format!("realm char recount sync failed: {e}"),
                        );
                    }
                }
                Err(e) => self
                    .log
                    .out(Level::Error, &format!("realm char recount failed: {e}")),
            }
        }
    }

    /// `Player::DeleteOldCharacters` startup sweep: up
    /// to two soft-deleted rows past `CharDelete.KeepDays`
    /// (fork `LIMIT 0,2`), each fully deleted with the
    /// live side effects above.
    pub(super) fn delete_old_characters(&mut self) {
        let keep_days = self.config.char_delete_keep_days;
        if keep_days == 0 {
            return;
        }
        let stale = self
            .deps
            .char_queries
            .old_deleted_characters(keep_days, unix_now())
            .unwrap_or_default();
        for (guid_low, deleted_account) in stale {
            self.perform_character_delete(guid_low, deleted_account, 0);
        }
    }
}
