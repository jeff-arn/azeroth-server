//! Query/who handlers (`QueryHandler.cpp`, `MiscHandler.cpp` who; S-57A).
//! Behavior-neutral S-57A move from `world_actor.rs`: `impl World`
//! blocks, same owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// The static cache queries (`QueryHandler.cpp` and
    /// the item-template query in `ItemHandler.cpp`), plus the
    /// single-shot query-time / page-text / item-name queries.
    pub(super) fn on_query_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        match packet.opcode() {
            opcode_id::CMSG_CREATURE_QUERY => self.on_creature_query(id, packet),
            opcode_id::CMSG_GAMEOBJECT_QUERY => self.on_gameobject_query(id, packet),
            opcode_id::CMSG_ITEM_QUERY_SINGLE => self.on_item_query(id, packet),
            opcode_id::CMSG_NAME_QUERY => self.on_name_query(id, packet),
            opcode_id::CMSG_NPC_TEXT_QUERY => self.on_npc_text_query(id, packet),
            opcode_id::MSG_CORPSE_QUERY => self.on_corpse_query(id),
            opcode_id::CMSG_QUERY_TIME => self.on_query_time(id),
            opcode_id::CMSG_PAGE_TEXT_QUERY => self.on_page_text_query(id, packet),
            opcode_id::CMSG_ITEM_NAME_QUERY => self.on_item_name_query(id, packet),
            _ => {}
        }
    }

    /// Query-time reply: the server unix time, always answered
    /// (`QueryHandler.cpp` `SendQueryTimeResponse`).
    fn on_query_time(&mut self, id: SessionId) {
        self.reply_packet(
            id,
            build_query_time_response(u32::try_from(unix_now()).unwrap_or(u32::MAX)),
        );
    }

    /// Page-text chain: the oracle walks `next_page` until 0. With no
    /// page-text store every page misses, so a single missing-page reply
    /// is the whole chain (`QueryHandler.cpp`). A zero page id never runs
    /// the loop, so it stays silent there too.
    fn on_page_text_query(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(page_id) = reader.read_u32_le() else {
            self.bad_packet(id, opcode_id::CMSG_PAGE_TEXT_QUERY);
            return;
        };
        if page_id == 0 {
            return;
        }
        self.reply_packet(id, build_page_text_missing(page_id));
    }

    /// Item-name query: entry plus locale-or-base name; silent when the
    /// prototype is missing (`ItemHandler.cpp`). The trailing guid is
    /// read and ignored like the oracle's `read_skip`.
    fn on_item_name_query(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let parsed = reader
            .read_u32_le()
            .and_then(|entry| reader.read_u64_le().map(|_| entry));
        let Ok(entry) = parsed else {
            self.bad_packet(id, opcode_id::CMSG_ITEM_NAME_QUERY);
            return;
        };
        let locale = self.session_locale(id);
        let proto = self.deps.world_stores.item_prototypes.get(entry);
        let localized = self.deps.world_stores.item_locales.get(&entry);
        if let Some(reply) = build_item_name_response(proto, locale, localized) {
            self.reply_packet(id, reply);
        }
    }

    /// Who list gathered from every player currently in a map, in guid
    /// order (the client re-sorts). Guild names are empty until the guild
    /// service lands.
    pub(super) fn on_who_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let request = match parse_who_request(&mut reader) {
            Ok(Some(request)) => request,
            Ok(None) => return,
            Err(_) => {
                self.bad_packet(id, opcode_id::CMSG_WHO);
                return;
            }
        };
        let Some((viewer_map_id, viewer_guid)) = self.player_map_guid(id) else {
            return;
        };
        let Some((viewer_zone, viewer_instance, viewer_team)) =
            self.maps.get(&viewer_map_id).and_then(|map| {
                map.player(viewer_guid).map(|player| {
                    (
                        map.player_zone_id(viewer_guid),
                        map.instance_id(),
                        self.team_id_for_race(player.unit.race()),
                    )
                })
            })
        else {
            return;
        };
        let viewer = WhoViewer {
            team_id: viewer_team,
            zone: viewer_zone,
            instance_id: viewer_instance,
            security: self
                .sessions
                .get(&id)
                .map_or(security::PLAYER, |entry| entry.auth.security),
            allow_two_side: self.config.allow_two_side_who_list,
            gm_level_in_who_list: self.config.gm_level_in_who_list,
        };

        let mut guid_lows: Vec<u32> = self.player_map.keys().copied().collect();
        guid_lows.sort_unstable();
        let total_online = guid_lows.len();
        let mut candidates = Vec::with_capacity(total_online);
        for guid_low in guid_lows {
            let Some(map) = self
                .player_map
                .get(&guid_low)
                .and_then(|map_id| self.maps.get(map_id))
            else {
                continue;
            };
            let guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, guid_low);
            let Some(player) = map.player(guid) else {
                continue;
            };
            let zone = map.player_zone_id(guid);
            let security = self
                .player_session
                .get(&guid_low)
                .and_then(|session_id| self.sessions.get(session_id))
                .map_or(security::PLAYER, |entry| entry.auth.security);
            candidates.push(WhoCandidate {
                name: player.unit.world.name.clone(),
                guild_name: self
                    .player_guild
                    .get(&guid_low)
                    .and_then(|guild_id| self.guilds.get(guild_id))
                    .map_or_else(String::new, |guild| guild.name().to_owned()),
                level: player.unit.level(),
                class: player.unit.class(),
                race: player.unit.race(),
                zone,
                zone_name: self.deps.world_stores.areas.name(zone).to_owned(),
                team_id: self.team_id_for_race(player.unit.race()),
                security,
                instance_id: map.instance_id(),
            });
        }
        let entries = filter_who(&request, &viewer, candidates);
        self.reply_packet(id, build_who_response(&entries, total_online));
    }

    fn on_creature_query(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let parsed = reader
            .read_u32_le()
            .and_then(|entry| reader.read_u64_le().map(|guid| (entry, guid)));
        let Ok((entry, raw_guid)) = parsed else {
            self.bad_packet(id, opcode_id::CMSG_CREATURE_QUERY);
            return;
        };
        let info = self.deps.world_stores.creature_templates.get(entry);
        if info.is_none() {
            self.log.out(
                Level::Debug,
                &format!(
                    "WORLD: CMSG_CREATURE_QUERY - Guid: {} Entry: {entry} NO CREATURE INFO!",
                    ObjectGuid::from_wire_raw(raw_guid)
                ),
            );
        }
        let locale = self.session_locale(id);
        let localized = self.deps.world_stores.creature_locales.get(&entry);
        self.reply_packet(
            id,
            build_creature_query_response(entry, info, locale, localized),
        );
    }

    fn on_gameobject_query(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let parsed = reader
            .read_u32_le()
            .and_then(|entry| reader.read_u64_le().map(|guid| (entry, guid)));
        let Ok((entry, raw_guid)) = parsed else {
            self.bad_packet(id, opcode_id::CMSG_GAMEOBJECT_QUERY);
            return;
        };
        let info = self.deps.world_stores.gameobject_templates.get(entry);
        if info.is_none() {
            self.log.out(
                Level::Debug,
                &format!(
                    "WORLD: CMSG_GAMEOBJECT_QUERY - Guid: {} Entry: {entry} Missing gameobject info!",
                    ObjectGuid::from_wire_raw(raw_guid)
                ),
            );
        }
        let locale = self.session_locale(id);
        let localized = self.deps.world_stores.gameobject_locales.get(&entry);
        self.reply_packet(
            id,
            build_gameobject_query_response(entry, info, locale, localized),
        );
    }

    fn on_item_query(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let parsed = reader
            .read_u32_le()
            .and_then(|entry| reader.read_u64_le().map(|guid| (entry, guid)));
        let Ok((entry, _raw_guid)) = parsed else {
            self.bad_packet(id, opcode_id::CMSG_ITEM_QUERY_SINGLE);
            return;
        };
        let allow_datamined = self
            .sessions
            .get(&id)
            .is_some_and(|entry| entry.auth.security > security::PLAYER);
        let proto = self.deps.world_stores.item_prototypes.get(entry);
        let locale = self.session_locale(id);
        let localized = self.deps.world_stores.item_locales.get(&entry);
        self.reply_packet(
            id,
            build_item_query_response(
                entry,
                proto,
                allow_datamined,
                &self.deps.world_stores.spells.spells,
                locale,
                localized,
            ),
        );
    }

    /// NPC-text-query handler: the client asks for an uncached gossip text
    /// while the gossip menu that referenced it is pending, and fires the
    /// gossip-show update only once this arrives. The npc guid after the
    /// text id is read and ignored.
    fn on_npc_text_query(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let parsed = reader
            .read_u32_le()
            .and_then(|text_id| reader.read_u64_le().map(|guid| (text_id, guid)));
        let Ok((text_id, _raw_guid)) = parsed else {
            self.bad_packet(id, opcode_id::CMSG_NPC_TEXT_QUERY);
            return;
        };
        let stores = &self.deps.world_stores.scripts;
        self.reply_packet(
            id,
            build_npc_text_update(
                text_id,
                stores.npc_texts.get(&text_id),
                &stores.broadcast_texts,
            ),
        );
    }

    /// Corpse-query handler: the player's resurrectable corpse on any
    /// loaded map, displayed at the dungeon ghost entrance when the
    /// corpse lies in a dungeon on another map. The entrance arm only
    /// fires when that map is already loaded (otherwise the corpse
    /// position answers).
    fn on_corpse_query(&mut self, id: SessionId) {
        let Some((map_key, guid)) = self.player_map_guid(id) else {
            return;
        };
        let mut found: Option<(u32, mangos_movement::movement_info::Position)> = None;
        let keys: Vec<MapKey> = self.maps.keys().copied().collect();
        for key in keys {
            let hit = self
                .maps
                .get_mut(&key)
                .and_then(|map| map.corpse_location_for(guid));
            if let Some((pos, _zone, _area)) = hit {
                found = Some((key.map_id, pos));
                break;
            }
        }
        let hit = found.map(|(corpse_map, pos)| {
            #[allow(clippy::cast_possible_wrap)]
            let (mut display_map, mut x, mut y, mut z) = (corpse_map as i32, pos.x, pos.y, pos.z);
            if corpse_map != map_key.map_id
                && let Some(entry) = self.deps.world_stores.maps.get(corpse_map)
                && entry.is_dungeon()
                && entry.ghost_entrance_map >= 0
            {
                #[allow(clippy::cast_sign_loss)]
                let entrance_map = entry.ghost_entrance_map as u32;
                let (ex, ey) = (entry.ghost_entrance_x, entry.ghost_entrance_y);
                if let Some(key) = self
                    .maps
                    .keys()
                    .copied()
                    .find(|key| key.map_id == entrance_map)
                    && let Some(map) = self.maps.get_mut(&key)
                {
                    // Fork `GetHeightStatic(x, y, MAX_HEIGHT)`.
                    z = map.ground_z(ex, ey, 10_000.0);
                    display_map = entry.ghost_entrance_map;
                    x = ex;
                    y = ey;
                }
            }
            (display_map, x, y, z, corpse_map)
        });
        self.reply_packet(id, build_corpse_query_response(hit));
    }

    fn on_name_query(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(raw_guid) = reader.read_u64_le() else {
            self.bad_packet(id, opcode_id::CMSG_NAME_QUERY);
            return;
        };
        let guid = ObjectGuid::from_wire_raw(raw_guid);
        let guid_low = guid.counter();
        if let Some(row) = self.live_name_query_row(guid) {
            self.reply_packet(id, build_name_query_response(guid_low, &row));
            return;
        }

        let Some(tx) = self.self_tx.clone() else {
            return;
        };
        let queries = Arc::clone(&self.deps.char_queries);
        tokio::task::spawn_blocking(move || {
            let row = queries.name_query(guid_low);
            let _ = tx.blocking_send(WorldMessage::NameQueryReady { id, guid_low, row });
        });
    }

    pub(super) fn on_name_query_ready(
        &mut self,
        id: SessionId,
        guid_low: u32,
        row: Result<Option<NameQueryRow>, DbError>,
    ) {
        match row {
            Ok(Some(row)) => {
                self.reply_packet(id, build_name_query_response(guid_low, &row));
            }
            Ok(None) => {}
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("name query failed: {e}"));
            }
        }
    }
}
