//! Quest packet handlers: `impl World` blocks, same owner;
//! dispatch order unchanged.

use super::helpers::DIALOG_STATUS_NONE;
#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Creature questgiver resolution: exists on the player's
    /// map, alive, within interaction reach (interaction
    /// distance + radii; a flat 10 yd bound here). Returns the
    /// creature entry + template name.
    /// Resolve a questgiver object (creature or gameobject)
    /// for the quest handlers: entry, display name, and whether
    /// it is a gameobject. Alive creature within 10yd;
    /// gameobjects have no alive concept (distance gate only).
    /// The 10 yd gate is intentional hardening, not oracle fidelity: the oracle
    /// gates accept (`QuestHandler.cpp:128-133` via `CanInteractWithQuestGiver`) but
    /// leaves details (:219-235), choose-reward (:419-466) and request-reward (:468-498)
    /// ungated (`GetObjectByTypeMask` only), which would allow remote reward collection
    /// via forged packets. Legit clients always satisfy the gate post-hello, so nothing is lost.
    fn quest_object(&self, actor_low: u32, obj_guid: ObjectGuid) -> Option<(u32, String, bool)> {
        let Some(map) = self
            .player_map
            .get(&actor_low)
            .and_then(|map_id| self.maps.get(map_id))
        else {
            self.log.out(
                Level::Debug,
                &format!("WORLD: quest_object actor {actor_low} npc {obj_guid} no map"),
            );
            return None;
        };
        let Some(player) = map.player(player_guid(actor_low)) else {
            self.log.out(
                Level::Debug,
                &format!("WORLD: quest_object actor {actor_low} npc {obj_guid} no player"),
            );
            return None;
        };
        let a = player.unit.world.position();
        if obj_guid.is_game_object() {
            let Some(go) = map.gameobject(obj_guid) else {
                self.log.out(
                    Level::Debug,
                    &format!("WORLD: quest_object actor {actor_low} npc {obj_guid} no gameobject"),
                );
                return None;
            };
            let b = go.world.position();
            let dist_sq = (a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2);
            if dist_sq > 100.0 {
                self.log.out(
                    Level::Debug,
                    &format!(
                        "WORLD: quest_object actor {actor_low} npc {obj_guid} gameobject out of range ({:.2} yd)",
                        dist_sq.sqrt()
                    ),
                );
                return None;
            }
            return Some((go.info.id, go.info.name.clone(), true));
        }
        let Some(creature) = map.creature(obj_guid) else {
            self.log.out(
                Level::Debug,
                &format!("WORLD: quest_object actor {actor_low} npc {obj_guid} no creature"),
            );
            return None;
        };
        if !creature.unit.is_alive() {
            self.log.out(
                Level::Debug,
                &format!(
                    "WORLD: quest_object actor {actor_low} npc {obj_guid} entry {} dead",
                    creature.original_entry
                ),
            );
            return None;
        }
        let b = creature.unit.world.position();
        let dist_sq = (a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2);
        if dist_sq > 100.0 {
            self.log.out(
                Level::Debug,
                &format!(
                    "WORLD: quest_object actor {actor_low} npc {obj_guid} entry {} out of range ({:.2} yd)",
                    creature.original_entry,
                    dist_sq.sqrt()
                ),
            );
            return None;
        }
        Some((creature.original_entry, creature.info.name.clone(), false))
    }

    /// Status-query questgiver resolution: identical to
    /// `quest_object` except with NO distance gate. The oracle
    /// (`WorldSession::HandleQuestgiverStatusQueryOpcode`,
    /// `vmangos/src/game/Handlers/QuestHandler.cpp:36`) resolves by
    /// type mask only and answers at any distance; the interact
    /// distance gate lives on the hello path instead
    /// (`GetNPCIfCanInteractWith`). All other checks (map, player,
    /// existence, creature alive) and all `WORLD:` diagnostics match
    /// `quest_object` exactly.
    fn quest_status_object(
        &self,
        actor_low: u32,
        obj_guid: ObjectGuid,
    ) -> Option<(u32, String, bool)> {
        let Some(map) = self
            .player_map
            .get(&actor_low)
            .and_then(|map_id| self.maps.get(map_id))
        else {
            self.log.out(
                Level::Debug,
                &format!("WORLD: quest_object actor {actor_low} npc {obj_guid} no map"),
            );
            return None;
        };
        if map.player(player_guid(actor_low)).is_none() {
            self.log.out(
                Level::Debug,
                &format!("WORLD: quest_object actor {actor_low} npc {obj_guid} no player"),
            );
            return None;
        }
        if obj_guid.is_game_object() {
            let Some(go) = map.gameobject(obj_guid) else {
                self.log.out(
                    Level::Debug,
                    &format!("WORLD: quest_object actor {actor_low} npc {obj_guid} no gameobject"),
                );
                return None;
            };
            return Some((go.info.id, go.info.name.clone(), true));
        }
        let Some(creature) = map.creature(obj_guid) else {
            self.log.out(
                Level::Debug,
                &format!("WORLD: quest_object actor {actor_low} npc {obj_guid} no creature"),
            );
            return None;
        };
        if !creature.unit.is_alive() {
            self.log.out(
                Level::Debug,
                &format!(
                    "WORLD: quest_object actor {actor_low} npc {obj_guid} entry {} dead",
                    creature.original_entry
                ),
            );
            return None;
        }
        Some((creature.original_entry, creature.info.name.clone(), false))
    }

    pub(super) fn on_questgiver_status_query(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let Ok(npc_guid) = packet.reader().read_u64_le().map(ObjectGuid::from_wire_raw) else {
            self.log.out(
                Level::Debug,
                &format!(
                    "WORLD: CMSG_QUESTGIVER_STATUS_QUERY actor {actor_low} unreadable npc guid"
                ),
            );
            return;
        };
        let Some((entry, _name, is_go)) = self.quest_status_object(actor_low, npc_guid) else {
            return;
        };
        let stores = &self.deps.world_stores;
        let starts = quest_rel_starts(&stores.quest_relations, entry, is_go);
        let ends = quest_rel_ends(&stores.quest_relations, entry, is_go);
        let Some(map) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
        else {
            self.log.out(
                Level::Debug,
                &format!(
                    "WORLD: CMSG_QUESTGIVER_STATUS_QUERY actor {actor_low} npc {npc_guid} no map"
                ),
            );
            return;
        };
        let Some(player) = map.player(player_guid(actor_low)) else {
            self.log.out(
                Level::Debug,
                &format!(
                    "WORLD: CMSG_QUESTGIVER_STATUS_QUERY actor {actor_low} npc {npc_guid} no player"
                ),
            );
            return;
        };
        // Oracle (`WorldSession::HandleQuestgiverStatusQueryOpcode`,
        // `vmangos/src/game/Handlers/QuestHandler.cpp:55`) shows no quest
        // status to enemies: a hostile creature reads as
        // `DIALOG_STATUS_NONE`, with the reply still sent. Gameobjects
        // have no hostility arm. Hostility is the full creature-to-player
        // reaction (`IsHostileTo` = `GetReactionTo <= REP_HOSTILE`):
        // a GM querier reads non-hostile, then contested guards, the
        // player's reputation rank when the giver's faction can have
        // reputation (at-war caps at neutral), else the
        // faction-template check (forced-reaction stays unmodeled:
        // no map-side forced-rank state). The WNL quest
        // list keeps its own faction-template gate
        // (`creature_giver_usable`): it is a custom out-of-band
        // feature with no oracle counterpart, and its design pins
        // the template check, so per-player standing stays out.
        let hostile = if is_go {
            false
        } else {
            map.creature_hostile_to_player(npc_guid, player_guid(actor_low))
        };
        let status = if hostile {
            DIALOG_STATUS_NONE
        } else {
            quest_dialog_status(
                player,
                starts,
                ends,
                &stores.quest_templates,
                self.config.quest_low_level_hide_diff,
                self.config.quest_high_level_hide_diff,
            )
        };
        self.log.out(
            Level::Debug,
            &format!(
                "WORLD: questgiver status actor {actor_low} npc {npc_guid} entry {entry} starts {starts:?} ends {ends:?} status {status}"
            ),
        );
        let mut writer = PacketWriter::new();
        write_guid(&mut writer, npc_guid);
        // Questgiver-status write: a u32.
        writer.write_u32_le(u32::from(status));
        let mut reply = WorldPacket::new(opcode_id::SMSG_QUESTGIVER_STATUS);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }

    pub(super) fn on_questgiver_hello(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let Ok(npc_guid) = packet.reader().read_u64_le().map(ObjectGuid::from_wire_raw) else {
            return;
        };
        self.send_quest_list(id, actor_low, npc_guid);
    }

    /// Shared quest-list send for questgiver-hello and the questgiver-GO
    /// `Use` arm.
    pub(super) fn send_quest_list(&mut self, id: SessionId, actor_low: u32, npc_guid: ObjectGuid) {
        let Some((entry, name, is_go)) = self.quest_object(actor_low, npc_guid) else {
            return;
        };
        let stores = &self.deps.world_stores;
        let starts = quest_rel_starts(&stores.quest_relations, entry, is_go);
        let ends = quest_rel_ends(&stores.quest_relations, entry, is_go);
        let Some(map) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
        else {
            self.log.out(
                Level::Debug,
                &format!("WORLD: CMSG_QUESTGIVER_HELLO actor {actor_low} npc {npc_guid} no map"),
            );
            return;
        };
        let Some(player) = map.player(player_guid(actor_low)) else {
            self.log.out(
                Level::Debug,
                &format!("WORLD: CMSG_QUESTGIVER_HELLO actor {actor_low} npc {npc_guid} no player"),
            );
            return;
        };
        // Oracle hello gate (`WorldSession::HandleQuestgiverHelloOpcode`,
        // `vmangos/src/game/Handlers/QuestHandler.cpp:86` via
        // `GetNPCIfCanInteractWith` -> `CanInteractWithNPC`,
        // `vmangos/src/game/Objects/Player.cpp:2545-2547`): enemies
        // get no reply at all — the handler returns before any
        // gossip/quest-list send. Same full-reaction helper as the
        // status path; gameobject `Use` shares this sender but the
        // oracle hello path is creature-only, so GOs stay ungated.
        if !is_go && map.creature_hostile_to_player(npc_guid, player_guid(actor_low)) {
            self.log.out(
                Level::Debug,
                &format!(
                    "WORLD: CMSG_QUESTGIVER_HELLO actor {actor_low} npc {npc_guid} hostile, no list"
                ),
            );
            return;
        }
        // No gossip system: HELLO goes straight to the quest list.
        // Title = creature name (npc_text greetings unmodeled).
        let menu = quest_prepare_menu(player, starts, ends, &stores.quest_templates);
        self.log.out(
            Level::Debug,
            &format!(
                "WORLD: questgiver hello actor {actor_low} npc {npc_guid} entry {entry} starts {starts:?} ends {ends:?} menu {menu:?}"
            ),
        );
        let reply = build_quest_list(npc_guid, &name, &menu, &stores.quest_templates);
        self.reply_packet(id, reply);
    }

    /// Quest-invalid reply: the reason code.
    /// `Player::SendQuestFailedAtTaker(questId, reason)`
    /// (`Player.cpp:14273-14280`): `SMSG_QUESTGIVER_QUEST_FAILED` with the
    /// quest id and the `INVALIDREASON_*` code.
    fn quest_failed_at_taker(&mut self, id: SessionId, quest_id: u32, reason: u32) {
        let mut writer = PacketWriter::new();
        writer.write_u32_le(quest_id);
        writer.write_u32_le(reason);
        let mut packet = WorldPacket::new(opcode_id::SMSG_QUESTGIVER_QUEST_FAILED);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    fn quest_invalid(&mut self, id: SessionId, reason: u32) {
        let mut writer = PacketWriter::new();
        writer.write_u32_le(reason);
        let mut reply = WorldPacket::new(opcode_id::SMSG_QUESTGIVER_QUEST_INVALID);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }

    pub(super) fn on_questgiver_query_quest(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let mut reader = packet.reader();
        let (Ok(npc_raw), Ok(quest_id)) = (reader.read_u64_le(), reader.read_u32_le()) else {
            return;
        };
        let npc_guid = ObjectGuid::from_wire_raw(npc_raw);
        // The object must start or end the quest, else gossip
        // closes (item questgivers unmodeled).
        let stores = &self.deps.world_stores;
        let involved = self
            .quest_object(actor_low, npc_guid)
            .is_some_and(|(entry, _, is_go)| {
                quest_rel_starts(&stores.quest_relations, entry, is_go).contains(&quest_id)
                    || quest_rel_ends(&stores.quest_relations, entry, is_go).contains(&quest_id)
            });
        if !involved {
            self.reply_packet(id, WorldPacket::new(opcode_id::SMSG_GOSSIP_COMPLETE));
            return;
        }
        let Some(q) = stores.quest_templates.get(quest_id) else {
            return;
        };
        let reply = build_quest_details(
            npc_guid,
            q,
            true,
            &stores.item_prototypes,
            self.config.rate_drop_money,
        );
        self.reply_packet(id, reply);
    }

    /// First free inventory position in store order: backpack
    /// slots 23..39, then each equipped bag (slots 19..23) in
    /// order up to its prototype capacity. Stack-merging onto
    /// partial stacks is unmodeled.
    fn quest_free_slot(&self, actor_low: u32) -> Option<(u32, u32)> {
        let player = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.player(player_guid(actor_low)))?;
        let inv = &player.deferred.inventory;
        for slot in 23..39u8 {
            if !inv.iter().any(|row| row.bag == 0 && row.slot == slot) {
                return Some((0, u32::from(slot)));
            }
        }
        let prototypes = &self.deps.world_stores.item_prototypes;
        for bag_slot in 19..23u8 {
            let Some(bag_row) = inv.iter().find(|row| row.bag == 0 && row.slot == bag_slot) else {
                continue;
            };
            let capacity = prototypes
                .get(bag_row.item.item_id)
                .map_or(0, |proto| proto.container_slots);
            for slot in 0..capacity {
                #[allow(clippy::cast_possible_truncation)]
                if !inv
                    .iter()
                    .any(|row| row.bag == bag_row.item.item_guid && row.slot == slot as u8)
                {
                    return Some((bag_row.item.item_guid, slot));
                }
            }
        }
        None
    }

    /// DB-row item grant for quest src/reward
    /// items: the DB write is immediate
    /// (`create_reward_item`), so the live rows and
    /// the save baseline move together and the
    /// client gets its `SendNewItem` push (a
    /// baseline-only append left the item invisible
    /// in-world, and the next save diff then deleted
    /// its DB rows).
    fn quest_grant_item(&mut self, actor_low: u32, item_id: u32, count: u32) -> bool {
        let Some((bag, slot)) = self.quest_free_slot(actor_low) else {
            return false;
        };
        let prototypes = &self.deps.world_stores.item_prototypes;
        let durability = prototypes
            .get(item_id)
            .map_or(0, |proto| proto.max_durability);
        let charges = prototypes.get(item_id).map_or(
            "0 0 0 0 0 ".to_string(),
            mangos_world_data::item_prototype::ItemPrototype::fresh_charges_text,
        );
        let item_guid = match self.deps.quest_reward.create_reward_item(
            actor_low, item_id, count, bag, slot, 0, durability, &charges,
        ) {
            Ok(guid) => {
                self.deps.world_stores.observe_item_guid(guid);
                guid
            }
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("quest item grant failed: {e}"));
                return false;
            }
        };
        let row = mangos_db::character_load::InventoryRow {
            item: mangos_db::character_load::ItemInstanceRow {
                creator_guid: 0,
                gift_creator_guid: 0,
                count,
                duration: 0,
                charges: charges.clone(),
                flags: 0,
                enchantments: "0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0".to_string(),
                random_property_id: 0,
                #[allow(clippy::cast_possible_truncation)]
                durability: durability as u16,
                text: 0,
                item_guid,
                item_id,
                generated_loot: 0,
            },
            bag,
            #[allow(clippy::cast_possible_truncation)]
            slot: slot as u8,
        };
        let bag_slot = {
            let Some(player) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get_mut(&map_id))
                .and_then(|map| map.player_mut(player_guid(actor_low)))
            else {
                return false;
            };
            // Bag-slot byte for `SendNewItem`
            // (255 = backpack).
            let bag_slot = if bag == 0 {
                255
            } else {
                player
                    .deferred
                    .inventory
                    .iter()
                    .find(|r| r.item.item_guid == bag)
                    .map_or(255, |r| r.slot)
            };
            player.deferred.inventory.push(row.clone());
            player.saved.inventory.push(row);
            bag_slot
        };
        if let Some(session_id) = self.player_session.get(&actor_low).copied() {
            self.reply_packet(
                session_id,
                new_item_packet(player_guid(actor_low), bag_slot, slot, item_id, count),
            );
        }
        if let Some(map) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
        {
            map.item_added_quest_check(player_guid(actor_low), item_id, count);
        }
        true
    }

    /// Spell-created-item store half (item-creation consumer):
    /// plan over the baseline, DB writes, baseline mutation
    /// in lockstep, then the new-item notice. Overflow past
    /// the plan is silently dropped, exactly as the
    /// `numToAdd -= noSpace` arm.
    #[allow(clippy::too_many_lines)] // one item-store block
    pub(super) fn store_created_item(&mut self, actor_low: u32, item_id: u32, count: u32) {
        let prototypes = &self.deps.world_stores.item_prototypes;
        let Some(proto) = prototypes.get(item_id) else {
            return;
        };
        // `ItemPrototype::HasSignature`: the
        // "Crafted by ..." creator stamp.
        let creator_low = if proto.stackable == 1
            && proto.class != 0
            && proto.class != 12
            && proto.flags & 0x0002_0000 == 0
            && item_id != 6948
        {
            actor_low
        } else {
            0
        };
        let snapshot = {
            let Some(player) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get(&map_id))
                .and_then(|map| map.player(player_guid(actor_low)))
            else {
                return;
            };
            player.deferred.inventory.clone()
        };
        let plan = plan_store_new_item(&snapshot, proto, count, prototypes);
        if plan.is_empty() {
            return;
        }
        // Bag-slot byte for `SendNewItem` from the
        // first destination (255 = backpack).
        let bag_slot_of = |bag_key: u32| -> u8 {
            if bag_key == 0 {
                return 255;
            }
            snapshot
                .iter()
                .find(|row| row.item.item_guid == bag_key)
                .map_or(255, |row| row.slot)
        };
        let mut granted = 0u32;
        let mut merges: Vec<(u32, u32)> = Vec::new();
        let mut new_rows: Vec<mangos_db::character_load::InventoryRow> = Vec::new();
        let mut first: Option<(u8, u32)> = None;
        for dest in &plan {
            match *dest {
                StoreDest::Merge {
                    item_guid,
                    add,
                    new_count,
                } => {
                    if let Err(e) = self.deps.quest_reward.set_item_count(item_guid, new_count) {
                        self.log
                            .out(Level::Error, &format!("created item merge failed: {e}"));
                        continue;
                    }
                    if first.is_none() {
                        let bag_key = snapshot
                            .iter()
                            .find(|row| row.item.item_guid == item_guid)
                            .map_or(0, |row| row.bag);
                        first = Some((bag_slot_of(bag_key), u32::MAX));
                    }
                    merges.push((item_guid, new_count));
                    granted += add;
                }
                StoreDest::New { bag, slot, count } => {
                    let charges = proto.fresh_charges_text();
                    let item_guid = match self.deps.quest_reward.create_reward_item(
                        actor_low,
                        item_id,
                        count,
                        bag,
                        slot,
                        creator_low,
                        proto.max_durability,
                        &charges,
                    ) {
                        Ok(guid) => {
                            self.deps.world_stores.observe_item_guid(guid);
                            guid
                        }
                        Err(e) => {
                            self.log
                                .out(Level::Error, &format!("created item grant failed: {e}"));
                            continue;
                        }
                    };
                    if first.is_none() {
                        first = Some((bag_slot_of(bag), slot));
                    }
                    new_rows.push(mangos_db::character_load::InventoryRow {
                        item: mangos_db::character_load::ItemInstanceRow {
                            creator_guid: creator_low,
                            gift_creator_guid: 0,
                            count,
                            duration: 0,
                            charges,
                            flags: 0,
                            enchantments: "0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0".to_string(),
                            random_property_id: 0,
                            #[allow(clippy::cast_possible_truncation)]
                            durability: proto.max_durability as u16,
                            text: 0,
                            item_guid,
                            item_id,
                            generated_loot: 0,
                        },
                        bag,
                        #[allow(clippy::cast_possible_truncation)]
                        slot: slot as u8,
                    });
                    granted += count;
                }
            }
        }
        if granted == 0 {
            return;
        }
        if let Some(player) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(actor_low)))
        {
            // Grant writes are DB-immediate
            // (`create_reward_item`/`set_item_count`),
            // so live rows and the save baseline move
            // together (no save-diff churn).
            for (item_guid, new_count) in merges {
                for rows in [&mut player.deferred.inventory, &mut player.saved.inventory] {
                    if let Some(row) = rows.iter_mut().find(|row| row.item.item_guid == item_guid) {
                        row.item.count = new_count;
                    }
                }
            }
            player.deferred.inventory.extend(new_rows.iter().cloned());
            player.saved.inventory.extend(new_rows);
        }
        // Client-sync diff against the planning
        // snapshot (the pre-mutation rows): emits the
        // create/values blocks for the stored stacks.
        if let Some(map) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
        {
            map.sync_inventory(player_guid(actor_low), &snapshot);
        }
        // The real slot is written only when the first
        // destination item holds the whole grant.
        let (bag_slot, slot_field) = match (first, plan.first()) {
            (Some((bag_slot, slot)), Some(StoreDest::New { count, .. })) if *count == granted => {
                (bag_slot, slot)
            }
            (Some((bag_slot, _)), _) => (bag_slot, u32::MAX),
            _ => (255, u32::MAX),
        };
        if let Some(session_id) = self.player_session.get(&actor_low).copied() {
            self.reply_packet(
                session_id,
                new_item_packet(
                    player_guid(actor_low),
                    bag_slot,
                    slot_field,
                    item_id,
                    granted,
                ),
            );
        }
        if let Some(map) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
        {
            map.item_added_quest_check(player_guid(actor_low), item_id, granted);
        }
    }

    /// `DestroyItemCount` over the DB-row inventory
    /// (stack walk; DB writes + baseline mutation
    /// in lockstep).
    fn quest_destroy_item_count(&mut self, actor_low: u32, item_id: u32, mut count: u32) {
        // Plan the stack walk off a snapshot, then
        // apply DB writes, then the in-memory edits.
        let plan: Vec<(u32, u32)> = {
            let Some(player) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get(&map_id))
                .and_then(|map| map.player(player_guid(actor_low)))
            else {
                return;
            };
            // Walk order/scope (backpack, keyring, inventory
            // bags; never bank or equipped rows).
            let mut plan = Vec::new();
            for (item_guid, stack) in player.quest_destroy_candidates(item_id) {
                if count == 0 {
                    break;
                }
                let take = stack.min(count);
                plan.push((item_guid, stack - take));
                count -= take;
            }
            plan
        };
        for (item_guid, new_count) in &plan {
            if let Err(e) = self
                .deps
                .quest_reward
                .set_item_count(*item_guid, *new_count)
            {
                self.log
                    .out(Level::Error, &format!("quest item destroy failed: {e}"));
            }
        }
        if let Some(player) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(actor_low)))
        {
            for (item_guid, new_count) in &plan {
                for rows in [&mut player.deferred.inventory, &mut player.saved.inventory] {
                    if let Some(inv) = rows.iter_mut().find(|inv| inv.item.item_guid == *item_guid)
                    {
                        inv.item.count = *new_count;
                    }
                }
            }
            player.deferred.inventory.retain(|inv| inv.item.count != 0);
            player.saved.inventory.retain(|inv| inv.item.count != 0);
        }
    }

    /// `CompleteQuest` transition + client packet.
    fn quest_complete_and_notify(&mut self, id: SessionId, actor_low: u32, quest_id: u32) {
        let transitioned = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(actor_low)))
            .is_some_and(|player| player.complete_quest(quest_id));
        if transitioned {
            let mut writer = PacketWriter::new();
            writer.write_u32_le(quest_id);
            let mut reply = WorldPacket::new(opcode_id::SMSG_QUESTUPDATE_COMPLETE);
            reply.take_writer(writer);
            self.reply_packet(id, reply);
        }
    }

    /// Quest-add: script hooks, announce, and group-share arms
    /// unmodeled.
    #[allow(clippy::too_many_lines)] // one quest-add block
    pub(super) fn quest_add(&mut self, id: SessionId, actor_low: u32, q: &QuestTemplate) -> bool {
        use mangos_protocol::update_field_table::offsets as uoff;
        let stores_templates = &self.deps.world_stores.quest_templates;
        // Free log slot first (CanAddQuest).
        let free_slot = {
            let Some(player) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get(&map_id))
                .and_then(|map| map.player(player_guid(actor_low)))
            else {
                return false;
            };
            let v = player.unit.world.object.values();
            (0..20u16).find(|&slot| v.get_u32(uoff::PLAYER_QUEST_LOG_1_1 + slot * 3) == 0)
        };
        let Some(slot) = free_slot else {
            let reply = WorldPacket::new(opcode_id::SMSG_QUESTLOG_FULL);
            self.reply_packet(id, reply);
            return false;
        };
        // Exclusive group: others become UNAVAILABLE.
        if q.exclusive_group != 0
            && let Some(player) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get_mut(&map_id))
                .and_then(|map| map.player_mut(player_guid(actor_low)))
        {
            let others: Vec<u32> = stores_templates
                .iter()
                .filter(|o| o.exclusive_group == q.exclusive_group && o.entry != q.entry)
                .map(|o| o.entry)
                .collect();
            for other in others {
                player.set_quest_status(other, 2);
            }
        }
        // Source item / spell.
        if q.src_item_id != 0 {
            self.quest_grant_item(actor_low, q.src_item_id, q.src_item_count.max(1));
        }
        let Some(player) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(actor_low)))
        else {
            return false;
        };
        {
            let row = player.quest_row_or_insert(q.entry);
            row.status = QUEST_STATUS_INCOMPLETE;
            row.rewarded = 0;
            row.explored = 0;
            row.mob_count = [0; 4];
            row.item_count = [0; 4];
        }
        if q.limit_time != 0 {
            player.quest_timers.insert(
                q.entry,
                mangos_entities::player::QuestTimerState {
                    remaining_ms_at_load: q.limit_time.saturating_mul(1000),
                    timed_active: true,
                },
            );
        }
        player.set_quest_slot(slot, q.entry, q.limit_time);
        player.adjust_quest_item_counts(q);
        if q.src_spell != 0 {
            let caster = player_guid(actor_low);
            if let Some(map) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get_mut(&map_id))
            {
                map.cast_spell(
                    caster,
                    q.src_spell,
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
        }
        // Autocomplete/objective-met quests complete at accept.
        let completable = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(actor_low)))
            .is_some_and(|player| player.can_complete_quest(q));
        if completable {
            self.quest_complete_and_notify(id, actor_low, q.entry);
        }
        // S3 (JEF-214): quest-log change recomputes the zone's CP pins.
        self.wnl_push_quest_pins(actor_low);
        true
    }

    pub(super) fn on_questgiver_accept_quest(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let mut reader = packet.reader();
        let (Ok(npc_raw), Ok(quest_id)) = (reader.read_u64_le(), reader.read_u32_le()) else {
            return;
        };
        let npc_guid = ObjectGuid::from_wire_raw(npc_raw);
        let Some((entry, _name, is_go)) = self.quest_object(actor_low, npc_guid) else {
            return;
        };
        // Oracle accept gate (`WorldSession::HandleQuestgiverAcceptQuestOpcode`,
        // `vmangos/src/game/Handlers/QuestHandler.cpp:128-133` via
        // `CanInteractWithQuestGiver` -> `CanInteractWithNPC`,
        // `vmangos/src/game/Objects/Player.cpp:2509-2569`): a hostile
        // (`:2545-2547`), reputation-unfriendly (`:2558-2562`) or
        // in-combat (`:2550-2551`) giver closes the gossip with no
        // reply — the silent return below is that close. The alive +
        // distance arms already live in `quest_object` (the 10 yd span
        // is the JEF-245 intentional hardening over the oracle 5 yd
        // `INTERACTION_DISTANCE`); the questgiver-flag arm is subsumed
        // by the relation check below (the oracle `HasQuest` gate at
        // `QuestHandler.cpp:121`); the taxi / control-state / charmer /
        // NOT_SELECTABLE / ghost arms have no port driver on this path
        // and stay unmodeled. Gameobjects have no hostility arm, so
        // GOs keep the `quest_object` resolution only.
        if !is_go
            && self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get(&map_id))
                .is_some_and(|map| {
                    map.creature_hostile_to_player(npc_guid, player_guid(actor_low))
                        || map.creature(npc_guid).is_some_and(|creature| {
                            creature.unit.is_in_combat()
                                || map.player(player_guid(actor_low)).is_some_and(|player| {
                                    let factions = &self.deps.world_stores.factions;
                                    let faction = factions
                                        .faction_id_for_template(creature.unit.faction_template());
                                    faction != 0
                                        && factions
                                            .get(faction)
                                            .is_some_and(|entry| entry.reputation_index >= 0)
                                        && reputation_rank(player, factions, faction) <= 2
                                })
                        })
                })
        {
            self.log.out(
                Level::Debug,
                &format!(
                    "WORLD: CMSG_QUESTGIVER_ACCEPT_QUEST actor {actor_low} npc {npc_guid} interact-blocked"
                ),
            );
            return;
        }
        let stores = &self.deps.world_stores;
        let Some(q) = stores.quest_templates.get(quest_id).cloned() else {
            return;
        };
        if !quest_rel_starts(&stores.quest_relations, entry, is_go).contains(&quest_id) {
            return;
        }
        // Event quests leave the relation set while their event
        // is inactive.
        if !stores
            .game_events
            .quest_takeable(quest_id, &self.game_events_active)
        {
            return;
        }
        let mut reason = 0u32;
        let can_take = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.player(player_guid(actor_low)))
            .is_some_and(|player| {
                quest_can_take(player, &q, &stores.quest_templates, false, &mut reason)
            });
        if !can_take {
            let mut writer = PacketWriter::new();
            writer.write_u32_le(reason);
            let mut reply = WorldPacket::new(opcode_id::SMSG_QUESTGIVER_QUEST_INVALID);
            reply.take_writer(writer);
            self.reply_packet(id, reply);
            return;
        }
        if self.quest_add(id, actor_low, &q) {
            // Accept-script seam (runs after the quest add,
            // `Player::AddQuest`,
            // `vmangos/src/game/Objects/Player.cpp:12790-12806`): the
            // `OnQuestAccept` hook fires first and its return is
            // discarded by the oracle, then a nonzero `StartScript`
            // starts the DB quest-start script with the giver as source
            // and the player as target. Only creature/GO reach the seam
            // (`quest_object`), so the oracle `ToWorldObject` arm is
            // trivially satisfied.
            let player = player_guid(actor_low);
            if let Some(map) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get_mut(&map_id))
            {
                if is_go {
                    map.go_quest_script_on_accept(player, npc_guid, quest_id);
                } else {
                    map.quest_script_on_accept(player, npc_guid, quest_id);
                }
                if q.start_script != 0 {
                    map.scripts_start_quest_start(q.start_script, npc_guid, player);
                }
            }
            // Party-accept broadcast (`QuestHandler.cpp:150-172`, F4):
            // same-map group members who can take the quest get
            // share-info, a gossip close, and the confirm-accept
            // packet. The `CanTakeQuest` failure notification to
            // the member stays silent (no member invalid packet
            // on this path).
            self.broadcast_party_accept(id, actor_low, &q);
        }
    }

    /// Party-accept broadcast for one accepted quest
    /// (`QuestHandler.cpp:150-172`, F4).
    fn broadcast_party_accept(&mut self, _id: SessionId, actor_low: u32, q: &QuestTemplate) {
        if q.quest_flags & QUEST_FLAGS_PARTY_ACCEPT == 0 {
            return;
        }
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        let member_lows: Vec<u32> = self
            .groups
            .get(&key)
            .map(|group| group.members().iter().map(|slot| slot.guid_low).collect())
            .unwrap_or_default();
        for member_low in member_lows {
            if member_low == actor_low {
                continue;
            }
            let same_map = self.player_map.get(&member_low).copied()
                == self.player_map.get(&actor_low).copied();
            if !same_map {
                continue;
            }
            let takeable = self
                .player_map
                .get(&member_low)
                .copied()
                .and_then(|map_key| self.maps.get(&map_key))
                .and_then(|map| map.player(player_guid(member_low)))
                .is_some_and(|player| {
                    let mut reason = 0u32;
                    quest_can_take(
                        player,
                        q,
                        &self.deps.world_stores.quest_templates,
                        false,
                        &mut reason,
                    )
                });
            if !takeable {
                continue;
            }
            if let Some(member_session) = self.player_session.get(&member_low).copied() {
                self.clear_gossip_menu(member_session);
                self.reply_packet(
                    member_session,
                    confirm_accept_packet(player_guid(actor_low), q),
                );
            }
            if let Some(map_key) = self.player_map.get(&member_low).copied()
                && let Some(map) = self.maps.get_mut(&map_key)
                && let Some(player) = map.player_mut(player_guid(member_low))
            {
                player.quest_share = Some(QuestShareInfo {
                    sharer: player_guid(actor_low),
                    quest: q.entry,
                });
            }
        }
        self.drain_map_events();
    }

    /// Questgiver-complete: no NPC is resolved here — the guid
    /// is echoed into the reply unverified. Completable is
    /// reward validation (or completable-repeatable validation
    /// for a repeatable quest not yet COMPLETE);
    /// `CloseOnCancel = false`.
    pub(super) fn on_questgiver_complete_quest(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let mut reader = packet.reader();
        let (Ok(npc_raw), Ok(quest_id)) = (reader.read_u64_le(), reader.read_u32_le()) else {
            return;
        };
        let npc_guid = ObjectGuid::from_wire_raw(npc_raw);
        let stores = self.deps.world_stores.clone();
        let Some(q) = stores.quest_templates.get(quest_id).cloned() else {
            return;
        };
        let mut reason = 0u32;
        let completable = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.player(player_guid(actor_low)))
            .is_some_and(|player| {
                if player.quest_status(quest_id) != QUEST_STATUS_COMPLETE && q.is_repeatable() {
                    quest_can_complete_repeatable(player, &q, &stores.quest_templates, &mut reason)
                } else {
                    quest_can_reward(player, &q, &stores.quest_templates, &mut reason)
                }
            });
        if reason != 0 {
            self.quest_invalid(id, reason);
        }
        let items = &stores.item_prototypes;
        let rate = self.config.rate_drop_money;
        let reply = build_quest_request_items(npc_guid, &q, completable, false, items, rate)
            .unwrap_or_else(|| build_quest_offer_reward(npc_guid, &q, true, items, rate));
        self.reply_packet(id, reply);
    }

    /// Request-reward handler: complete the quest if completable, then
    /// require COMPLETE and offer the reward. The dead-player arm (quest
    /// enders visible only to the dead) is unmodeled: a dead player is
    /// refused outright.
    pub(super) fn on_questgiver_request_reward(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let mut reader = packet.reader();
        let (Ok(npc_raw), Ok(quest_id)) = (reader.read_u64_le(), reader.read_u32_le()) else {
            return;
        };
        let npc_guid = ObjectGuid::from_wire_raw(npc_raw);
        let Some((entry, _name, is_go)) = self.quest_object(actor_low, npc_guid) else {
            return;
        };
        let stores = self.deps.world_stores.clone();
        if !quest_rel_ends(&stores.quest_relations, entry, is_go).contains(&quest_id) {
            return;
        }
        let alive = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.player(player_guid(actor_low)))
            .is_some_and(|player| player.unit.is_alive());
        if !alive {
            return;
        }
        let Some(q) = stores.quest_templates.get(quest_id).cloned() else {
            return;
        };
        let can_complete = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(actor_low)))
            .is_some_and(|player| player.can_complete_quest(&q));
        if can_complete {
            self.quest_complete_and_notify(id, actor_low, quest_id);
            // AUTO_REWARDED pays inside the complete-quest step
            // (announce=false); here it pays on this transition
            // only — map-layer completions pay at their next
            // request-reward instead.
            if q.quest_flags & 0x0400 != 0 {
                self.quest_reward(id, actor_low, npc_guid, &q, 0, false);
                return;
            }
        }
        let status = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.player(player_guid(actor_low)))
            .map_or(0, |player| player.quest_status(quest_id));
        if status != QUEST_STATUS_COMPLETE {
            return;
        }
        let reply = build_quest_offer_reward(
            npc_guid,
            &q,
            true,
            &stores.item_prototypes,
            self.config.rate_drop_money,
        );
        self.reply_packet(id, reply);
    }

    /// Choose-reward handler: on quest-reward success pay out and chain
    /// the next quest's details; on failure resend the offer (after the
    /// unconditional not-enough-money packet when that arm failed).
    pub(super) fn on_questgiver_choose_reward(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let mut reader = packet.reader();
        let (Ok(npc_raw), Ok(quest_id), Ok(choice)) = (
            reader.read_u64_le(),
            reader.read_u32_le(),
            reader.read_u32_le(),
        ) else {
            return;
        };
        if choice >= 6 {
            return;
        }
        let npc_guid = ObjectGuid::from_wire_raw(npc_raw);
        let Some((entry, _name, is_go)) = self.quest_object(actor_low, npc_guid) else {
            return;
        };
        let stores = self.deps.world_stores.clone();
        if !quest_rel_ends(&stores.quest_relations, entry, is_go).contains(&quest_id) {
            return;
        }
        let alive = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.player(player_guid(actor_low)))
            .is_some_and(|player| player.unit.is_alive());
        if !alive {
            return;
        }
        let Some(q) = stores.quest_templates.get(quest_id).cloned() else {
            return;
        };
        // `CanRewardQuest(pQuest, reward, true)` with the full-bag check
        // (`QuestHandler.cpp:434-449`): each failure signal goes out, then
        // the offer is re-sent.
        let mut reason = 0u32;
        let space = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.player(player_guid(actor_low)))
            .map_or(QuestRewardSpace::Silent, |player| {
                quest_can_reward_choice(
                    player,
                    &q,
                    &stores.quest_templates,
                    &stores.item_prototypes,
                    choice,
                    &mut reason,
                )
            });
        let items = &stores.item_prototypes;
        let rate = self.config.rate_drop_money;
        if space != QuestRewardSpace::Fits {
            match space {
                // `Fits` is excluded by the guard above; both arms
                // re-send the offer with no error packet.
                QuestRewardSpace::Fits | QuestRewardSpace::Silent => {}
                QuestRewardSpace::InvalidReason(code) => self.quest_invalid(id, code),
                QuestRewardSpace::QuestFailed(code) => {
                    self.quest_failed_at_taker(id, quest_id, code);
                }
                QuestRewardSpace::EquipError(code) => {
                    // Empty item guid mirrors the oracle NULL item
                    // (`SendEquipError` writes zero guids for it); the
                    // deliver-missing item has no inventory guid to send.
                    self.reply_packet(id, equip_error_packet(code, ObjectGuid::EMPTY, 0));
                }
            }
            let reply = build_quest_offer_reward(npc_guid, &q, true, items, rate);
            self.reply_packet(id, reply);
            return;
        }
        self.quest_reward(id, actor_low, npc_guid, &q, choice, true);
        // GetNextQuest: the chain successor, only
        // when this NPC also starts it.
        let next_id = q.next_quest_in_chain;
        if next_id != 0
            && stores
                .quest_relations
                .creature_starts(entry)
                .contains(&next_id)
            && let Some(next) = stores.quest_templates.get(next_id)
        {
            let reply = build_quest_details(npc_guid, next, true, items, rate);
            self.reply_packet(id, reply);
        }
    }

    /// `Player::RewardQuest` payout body (callers
    /// gate with `quest_can_reward`; mail hooks
    /// unmodeled; item space pre-check
    /// folded into the grant's full-backpack drop).
    /// `announce` follows the flag: the quest-complete packet
    /// is suppressed for the `AUTO_REWARDED` completion path.
    #[allow(clippy::too_many_lines)]
    pub(super) fn quest_reward(
        &mut self,
        id: SessionId,
        actor_low: u32,
        npc_guid: ObjectGuid,
        q: &QuestTemplate,
        choice: u32,
        announce: bool,
    ) {
        // Client-sync pre-image: the destroys and
        // grants below mutate the live rows, and the
        // diff sync after the grants emits the
        // matching create/values/destroy blocks (the
        // push-result alone leaves the live client
        // stale).
        let pre = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .map(|map| map.snapshot(player_guid(actor_low)))
            .unwrap_or_default();
        // Destroy required items.
        for i in 0..4 {
            if q.req_item_ids[i] != 0 && q.req_item_counts[i] != 0 {
                self.quest_destroy_item_count(actor_low, q.req_item_ids[i], q.req_item_counts[i]);
            }
        }
        // `Player::RewardQuest` AV hook
        // (`HandleQuestComplete`, creature enders only).
        if npc_guid.is_creature()
            && let Some(map) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get_mut(&map_id))
            && map.bg.as_ref().is_some_and(|b| b.bg_type_id == 1)
        {
            map.av_handle_quest_complete(npc_guid, q.entry, player_guid(actor_low));
        }
        // Choice + fixed reward items (an empty choice slot
        // grants nothing).
        if q.rew_choice_items_count() > 0 && q.rew_choice_item_ids[choice as usize] != 0 {
            self.quest_grant_item(
                actor_low,
                q.rew_choice_item_ids[choice as usize],
                q.rew_choice_item_counts[choice as usize].max(1),
            );
        }
        for i in 0..4 {
            if q.rew_item_ids[i] != 0 {
                self.quest_grant_item(actor_low, q.rew_item_ids[i], q.rew_item_counts[i].max(1));
            }
        }
        if let Some(map) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
        {
            map.sync_inventory(player_guid(actor_low), &pre);
        }
        let player_guid = player_guid(actor_low);
        let mut xp_shown = 0u32;
        let mut money_given: i64 = 0;
        let level = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.player(player_guid))
            .map_or(0, |player| player.unit.level());
        // Reputation rows (client fields refresh on
        // relog; no runtime reputation manager).
        if let Some(player) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid))
        {
            for i in 0..5 {
                if q.rew_rep_factions[i] != 0 && q.rew_rep_values[i] != 0 {
                    match player
                        .deferred
                        .reputation
                        .iter_mut()
                        .find(|r| r.faction == q.rew_rep_factions[i])
                    {
                        Some(row) => row.standing += q.rew_rep_values[i],
                        None => player.deferred.reputation.push(
                            mangos_db::character_load::ReputationRow {
                                faction: q.rew_rep_factions[i],
                                standing: q.rew_rep_values[i],
                                flags: 0,
                            },
                        ),
                    }
                }
            }
            // Log slot + timers + status.
            if let Some(slot) = player.find_quest_slot(q.entry) {
                player.set_quest_slot(slot, 0, 0);
            }
            player.quest_timers.remove(&q.entry);
            let row = player.quest_row_or_insert(q.entry);
            row.rewarded = 1;
            // Stores the chosen item id, not the choice index
            // (`m_reward_choice`).
            #[allow(clippy::cast_possible_wrap)]
            {
                row.reward_choice = q.rew_choice_item_ids[choice as usize] as i32;
            }
            row.status = if q.is_repeatable() {
                0
            } else {
                QUEST_STATUS_COMPLETE
            };
        }
        // XP or XP-to-money at level cap (60).
        if level >= 60 {
            #[allow(clippy::cast_precision_loss)]
            let converted = (q.rew_money_max_level as f32 * self.config.rate_drop_money) as i64;
            money_given += converted;
        } else {
            let raw = q.xp_value(level);
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let scaled = (raw as f32 * self.config.rate_xp_quest) as u32;
            xp_shown = scaled;
            if let Some(map) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get_mut(&map_id))
            {
                map.reward_quest_xp(player_guid, scaled);
            }
        }
        let money_reward = i64::from(q.rew_or_req_money(self.config.rate_drop_money));
        money_given += money_reward;
        self.modify_money(actor_low, money_given);
        // Quest-reward packet (layout: quest, 0x03, XP, money,
        // fixed-reward count, then that many leading (id, count)
        // slots — zero slots among them are written as 0,0).
        if announce {
            let mut writer = PacketWriter::new();
            writer.write_u32_le(q.entry);
            writer.write_u32_le(0x03);
            writer.write_u32_le(xp_shown);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            writer.write_u32_le(money_given as u32);
            #[allow(clippy::cast_possible_truncation)]
            writer.write_u32_le(q.rew_items_count() as u32);
            for i in 0..q.rew_items_count() {
                writer.write_u32_le(q.rew_item_ids[i]);
                writer.write_u32_le(q.rew_item_counts[i]);
            }
            let mut reply = WorldPacket::new(opcode_id::SMSG_QUESTGIVER_QUEST_COMPLETE);
            reply.take_writer(writer);
            self.reply_packet(id, reply);
        }
        // Rewarded-script seam runs before the reward spell
        // (`Player::RewardQuest`, `Player.cpp:13102-13108`): the hook
        // return gates the `quest_end_scripts` run — unhandled (false)
        // plus a nonzero `CompleteScript` starts the DB quest-end script
        // with the ender as source and the player as target.
        if let Some(map) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
        {
            let handled = if npc_guid.is_game_object() {
                map.go_quest_script_on_rewarded(player_guid, npc_guid, q.entry)
            } else {
                map.quest_script_on_rewarded(player_guid, npc_guid, q.entry)
            };
            if !handled && q.complete_script != 0 {
                map.scripts_start_quest_end(q.complete_script, npc_guid, player_guid);
            }
        }
        // Reward spell (questgiver-cast variant when
        // RewSpellCast is set, else self-cast).
        if q.rew_spell_cast != 0 {
            if let Some(map) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get_mut(&map_id))
            {
                map.cast_spell(
                    npc_guid,
                    q.rew_spell_cast,
                    mangos_map::spells::CastTarget::Unit(player_guid),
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
        } else if q.rew_spell != 0
            && let Some(map) = self
                .player_map
                .get(&actor_low)
                .copied()
                .and_then(|map_id| self.maps.get_mut(&map_id))
        {
            map.cast_spell(
                player_guid,
                q.rew_spell,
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
        // Next-quest chaining lives in the choose handler
        // (`GetNextQuest`).
        // S3 (JEF-214): turn-in recomputes the zone's CP pins (the
        // turn-in usually unlocks the chain's next quest in QZ).
        self.wnl_push_quest_pins(actor_low);
    }

    pub(super) fn on_questlog_remove_quest(
        &mut self,
        _id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        use mangos_protocol::update_field_table::offsets as uoff;
        let Ok(slot) = packet.reader().read_u8() else {
            return;
        };
        let Some(player) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(actor_low)))
        else {
            return;
        };
        if slot >= 20 {
            return;
        }
        let quest_id = player
            .unit
            .world
            .object
            .values()
            .get_u32(uoff::PLAYER_QUEST_LOG_1_1 + u16::from(slot) * 3);
        if quest_id == 0 {
            return;
        }
        // AbandonQuest subset: status cleared, timer
        // dropped, slot cleared (quest source-item
        // cleanup unmodeled; no S3 snapshot is written,
        // so QU stays silent).
        player.set_quest_status(quest_id, 0);
        player.quest_timers.remove(&quest_id);
        if let Some(row) = player
            .deferred
            .quest_status
            .iter_mut()
            .find(|r| r.quest == quest_id)
        {
            row.mob_count = [0; 4];
            row.item_count = [0; 4];
            row.explored = 0;
        }
        player.set_quest_slot(u16::from(slot), 0, 0);
        // S3 (JEF-214): abandon recomputes the zone's CP pins (the
        // player borrow above has ended, so the push can run here).
        self.wnl_push_quest_pins(actor_low);
    }

    pub(super) fn on_questlog_swap_quest(
        &mut self,
        _id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        use mangos_protocol::update_field_table::offsets as uoff;
        let mut reader = packet.reader();
        let (Ok(slot1), Ok(slot2)) = (reader.read_u8(), reader.read_u8()) else {
            return;
        };
        if slot1 >= 20 || slot2 >= 20 || slot1 == slot2 {
            return;
        }
        let Some(player) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(actor_low)))
        else {
            return;
        };
        let base1 = uoff::PLAYER_QUEST_LOG_1_1 + u16::from(slot1) * 3;
        let base2 = uoff::PLAYER_QUEST_LOG_1_1 + u16::from(slot2) * 3;
        let v = player.unit.world.object.values_mut();
        for off in 0..3u16 {
            let a = v.get_u32(base1 + off);
            let b = v.get_u32(base2 + off);
            v.set_u32(base1 + off, b);
            v.set_u32(base2 + off, a);
        }
    }

    pub(super) fn on_quest_query(&mut self, id: SessionId, _actor_low: u32, packet: &WorldPacket) {
        let Ok(quest_id) = packet.reader().read_u32_le() else {
            return;
        };
        let stores = &self.deps.world_stores;
        let Some(q) = stores.quest_templates.get(quest_id) else {
            return;
        };
        let reply = build_quest_query_response(q);
        self.reply_packet(id, reply);
    }

    /// Quest-share push (`QuestHandler.cpp:597`, F4): every other
    /// group member first gets `SHARING_QUEST`, then the ladder —
    /// too far, finished, have, can't-take, log-full, busy — and
    /// eligible members get the details packet plus share-info.
    /// Offline members stay silent (`GetFirstMember` null arm).
    /// `SHARING_QUEST` mirrors the oracle even for members who
    /// then fail a gate (the client shows sharing, then the
    /// failure).
    pub(super) fn on_push_quest_to_party(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let Ok(quest_id) = packet.reader().read_u32_le() else {
            return;
        };
        let stores = Arc::clone(&self.deps.world_stores);
        let Some(q) = stores.quest_templates.get(quest_id).cloned() else {
            return;
        };
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            return;
        };
        let member_lows: Vec<u32> = self
            .groups
            .get(&key)
            .map(|group| group.members().iter().map(|slot| slot.guid_low).collect())
            .unwrap_or_default();
        let sharer_guid = player_guid(actor_low);
        for member_low in member_lows {
            if member_low == actor_low {
                continue;
            }
            // Offline members stay silent (`GetFirstMember`
            // null arm runs before any response).
            if !self.player_map.contains_key(&member_low) {
                continue;
            }
            self.send_push_response(id, member_low, push_msg::SHARING_QUEST);
            if !self.push_member_eligible(id, actor_low, member_low, &q) {
                continue;
            }
            if let Some(member_session) = self.player_session.get(&member_low).copied() {
                let reply = build_quest_details(
                    sharer_guid,
                    &q,
                    true,
                    &stores.item_prototypes,
                    self.config.rate_drop_money,
                );
                self.clear_gossip_menu(member_session);
                self.reply_packet(member_session, reply);
            }
            if let Some(map_key) = self.player_map.get(&member_low).copied()
                && let Some(map) = self.maps.get_mut(&map_key)
                && let Some(player) = map.player_mut(player_guid(member_low))
            {
                player.quest_share = Some(QuestShareInfo {
                    sharer: sharer_guid,
                    quest: quest_id,
                });
            }
        }
        self.drain_map_events();
    }

    /// Push status gate (`QuestHandler.cpp:603-649` +
    /// `SatisfyQuestStatus`, `Player.cpp:13442`, F4): `COMPLETE`
    /// reads `FINISH_QUEST`, any other live (non-`NONE`) status
    /// reads `HAVE_QUEST`, and `NONE`/absent passes the gate
    /// (abandoned rows read as satisfied).
    fn push_status_gate(status: i32) -> Option<u8> {
        if status == QUEST_STATUS_COMPLETE {
            return Some(push_msg::FINISH_QUEST);
        }
        if status != QUEST_STATUS_NONE {
            return Some(push_msg::HAVE_QUEST);
        }
        None
    }

    /// Push eligibility ladder for one member, sending the
    /// failure response to the sharer (`QuestHandler.cpp:603-649`).
    /// Same-map 14 yd mirrors `QUEST_SHARE_DISTANCE`
    /// (`Object.h:72`); the rewarded-quest edge rides
    /// `quest_can_take` like `CanTakeQuest`.
    fn push_member_eligible(
        &mut self,
        sharer_session: SessionId,
        sharer_low: u32,
        member_low: u32,
        q: &QuestTemplate,
    ) -> bool {
        let member_key = self.player_map.get(&member_low).copied();
        let sharer_key = self.player_map.get(&sharer_low).copied();
        let (Some(member_key), Some(sharer_key)) = (member_key, sharer_key) else {
            return false;
        };
        if member_key != sharer_key {
            self.send_push_response(sharer_session, member_low, push_msg::TOO_FAR);
            return false;
        }
        let in_range = self.maps.get(&member_key).is_some_and(|map| {
            let (Some(a), Some(b)) = (
                map.player(player_guid(sharer_low)),
                map.player(player_guid(member_low)),
            ) else {
                return false;
            };
            let pa = a.unit.world.position();
            let pb = b.unit.world.position();
            let dx = pa.x - pb.x;
            let dy = pa.y - pb.y;
            let dz = pa.z - pb.z;
            dx * dx + dy * dy + dz * dz <= QUEST_SHARE_DISTANCE * QUEST_SHARE_DISTANCE
        });
        if !in_range {
            self.send_push_response(sharer_session, member_low, push_msg::TOO_FAR);
            return false;
        }
        // `SatisfyQuestStatus` (`Player.cpp:13442`, F4): HAVE fires
        // only for a live (non-`NONE`) status — abandoned rows read
        // as satisfied, so a re-push proceeds to the take/log gates.
        let (status, busy) = self
            .maps
            .get(&member_key)
            .and_then(|map| map.player(player_guid(member_low)))
            .map_or((0, false), |player| {
                (player.quest_status(q.entry), player.quest_share.is_some())
            });
        if let Some(response) = Self::push_status_gate(status) {
            self.send_push_response(sharer_session, member_low, response);
            return false;
        }
        let takeable = self
            .maps
            .get(&member_key)
            .and_then(|map| map.player(player_guid(member_low)))
            .is_some_and(|player| {
                let mut reason = 0u32;
                quest_can_take(
                    player,
                    q,
                    &self.deps.world_stores.quest_templates,
                    false,
                    &mut reason,
                )
            });
        if !takeable {
            self.send_push_response(sharer_session, member_low, push_msg::CANT_TAKE_QUEST);
            return false;
        }
        if !self.has_free_quest_slot(member_low) {
            self.send_push_response(sharer_session, member_low, push_msg::LOG_FULL);
            return false;
        }
        if busy {
            self.send_push_response(sharer_session, member_low, push_msg::BUSY);
            return false;
        }
        true
    }

    /// Free quest-log slot (`CanAddQuest` log arm): any of the 20
    /// slots unset.
    fn has_free_quest_slot(&self, guid_low: u32) -> bool {
        use mangos_protocol::update_field_table::offsets as uoff;
        self.player_map
            .get(&guid_low)
            .copied()
            .and_then(|map_key| self.maps.get(&map_key))
            .and_then(|map| map.player(player_guid(guid_low)))
            .is_some_and(|player| {
                let values = player.unit.world.object.values();
                (0..20u16).any(|slot| values.get_u32(uoff::PLAYER_QUEST_LOG_1_1 + slot * 3) == 0)
            })
    }

    /// Quest confirm-accept (`QuestHandler.cpp:521`, F4): the
    /// `PARTY_ACCEPT` + share-info + same-group/raid + `SHARABLE`
    /// gates, then the quest add with no giver (nullptr, so no
    /// duplicate DB-script run) and share-info clear. Silent on
    /// every failed gate like the oracle.
    pub(super) fn on_quest_confirm_accept(
        &mut self,
        id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let Ok(quest_id) = packet.reader().read_u32_le() else {
            return;
        };
        let stores = Arc::clone(&self.deps.world_stores);
        let Some(q) = stores.quest_templates.get(quest_id).cloned() else {
            return;
        };
        if q.quest_flags & QUEST_FLAGS_PARTY_ACCEPT == 0 {
            return;
        }
        let Some(share) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_key| self.maps.get(&map_key))
            .and_then(|map| map.player(player_guid(actor_low)))
            .and_then(|player| player.quest_share)
        else {
            return;
        };
        if share.quest != quest_id {
            return;
        }
        let sharer_low = share.sharer.counter();
        if !self.player_map.contains_key(&sharer_low) {
            self.clear_quest_share(actor_low);
            return;
        }
        let same_group = self.player_group.get(&actor_low).copied().and_then(|key| {
            self.player_group
                .get(&sharer_low)
                .copied()
                .filter(|sharer_key| *sharer_key == key)
                .and_then(|_| self.groups.get(&key))
        });
        let Some(group) = same_group else {
            return;
        };
        if q.is_allowed_in_raid() != group.is_raid() {
            return;
        }
        if q.quest_flags & QUEST_FLAGS_SHARABLE != 0 {
            let sharer_current = self
                .player_map
                .get(&sharer_low)
                .copied()
                .and_then(|map_key| self.maps.get(&map_key))
                .and_then(|map| map.player(player_guid(sharer_low)))
                .is_some_and(|player| player.quest_row(quest_id).is_some());
            if !sharer_current {
                return;
            }
        }
        // (`QuestHandler.cpp:521`: the combined
        // `SHARABLE|PARTY_ACCEPT` re-check is dead — `PARTY_ACCEPT`
        // was already required above — so it is not mirrored.)
        let takeable = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_key| self.maps.get(&map_key))
            .and_then(|map| map.player(player_guid(actor_low)))
            .is_some_and(|player| {
                let mut reason = 0u32;
                quest_can_take(player, &q, &stores.quest_templates, false, &mut reason)
            });
        if !takeable || !self.has_free_quest_slot(actor_low) {
            return;
        }
        self.quest_add(id, actor_low, &q);
        self.clear_quest_share(actor_low);
    }

    /// Push-result relay (`QuestHandler.cpp:657`, F4): the
    /// member's accept/decline answer forwards to the sharer
    /// with the member's guid, then own share-info clears
    /// unconditionally. Silent without share-info.
    pub(super) fn on_quest_push_result(
        &mut self,
        _id: SessionId,
        actor_low: u32,
        packet: &WorldPacket,
    ) {
        let mut reader = packet.reader();
        let (Ok(_responder), Ok(msg)) = (reader.read_u64_le(), reader.read_u8()) else {
            return;
        };
        let Some(share) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_key| self.maps.get(&map_key))
            .and_then(|map| map.player(player_guid(actor_low)))
            .and_then(|player| player.quest_share)
        else {
            return;
        };
        let sharer_low = share.sharer.counter();
        if let Some(sharer_session) = self.player_session.get(&sharer_low).copied() {
            let mut writer = PacketWriter::new();
            write_guid(&mut writer, player_guid(actor_low));
            writer.write_u8(msg);
            let mut reply = WorldPacket::new(opcode_id::MSG_QUEST_PUSH_RESULT);
            reply.take_writer(writer);
            self.reply_packet(sharer_session, reply);
        }
        self.clear_quest_share(actor_low);
    }

    /// Share-info clear (`Player::ClearQuestShareInfo`).
    fn clear_quest_share(&mut self, guid_low: u32) {
        if let Some(map_key) = self.player_map.get(&guid_low).copied()
            && let Some(map) = self.maps.get_mut(&map_key)
            && let Some(player) = map.player_mut(player_guid(guid_low))
        {
            player.quest_share = None;
        }
    }

    /// Share-response packet to the sharer (`Player.cpp:14336`).
    fn send_push_response(&mut self, id: SessionId, member_low: u32, msg: u8) {
        let mut writer = PacketWriter::new();
        write_guid(&mut writer, player_guid(member_low));
        writer.write_u8(msg);
        let mut reply = WorldPacket::new(opcode_id::MSG_QUEST_PUSH_RESULT);
        reply.take_writer(writer);
        self.reply_packet(id, reply);
    }
}

/// `QUEST_FLAGS_PARTY_ACCEPT` (`QuestDef.h:158`, F4).
const QUEST_FLAGS_PARTY_ACCEPT: u32 = 0x2;
/// `QUEST_FLAGS_SHARABLE` (`QuestDef.h:160`, F4).
const QUEST_FLAGS_SHARABLE: u32 = 0x8;
/// `QUEST_SHARE_DISTANCE` (`Object.h:72`, F4).
const QUEST_SHARE_DISTANCE: f32 = 14.0;

/// Confirm-accept packet (`Player.cpp:14311`, F4): quest id,
/// default-locale title (no quest-locale store on this side —
/// same narrowing as the details arm), sharer guid.
fn confirm_accept_packet(sharer: ObjectGuid, q: &QuestTemplate) -> WorldPacket {
    let mut writer = PacketWriter::new();
    writer.write_u32_le(q.entry);
    writer.write_cstring(&q.title);
    write_guid(&mut writer, sharer);
    let mut packet = WorldPacket::new(opcode_id::SMSG_QUEST_CONFIRM_ACCEPT);
    packet.take_writer(writer);
    packet
}

/// Quest-party message codes (`QuestDef.h:62-69`, F4).
pub mod push_msg {
    /// `QUEST_PARTY_MSG_SHARING_QUEST`.
    pub const SHARING_QUEST: u8 = 0;
    /// `QUEST_PARTY_MSG_CANT_TAKE_QUEST`.
    pub const CANT_TAKE_QUEST: u8 = 1;
    /// `QUEST_PARTY_MSG_ACCEPT_QUEST` (client answer value,
    /// forwarded verbatim by the relay — never constructed here).
    #[allow(dead_code)]
    pub const ACCEPT_QUEST: u8 = 2;
    /// `QUEST_PARTY_MSG_DECLINE_QUEST` (client answer value,
    /// forwarded verbatim by the relay — never constructed here).
    #[allow(dead_code)]
    pub const DECLINE_QUEST: u8 = 3;
    /// `QUEST_PARTY_MSG_TOO_FAR`.
    pub const TOO_FAR: u8 = 4;
    /// `QUEST_PARTY_MSG_BUSY`.
    pub const BUSY: u8 = 5;
    /// `QUEST_PARTY_MSG_LOG_FULL`.
    pub const LOG_FULL: u8 = 6;
    /// `QUEST_PARTY_MSG_HAVE_QUEST`.
    pub const HAVE_QUEST: u8 = 7;
    /// `QUEST_PARTY_MSG_FINISH_QUEST`.
    pub const FINISH_QUEST: u8 = 8;
}

#[cfg(test)]
mod tests {
    use super::push_msg;
    use super::{QUEST_STATUS_COMPLETE, QUEST_STATUS_NONE};
    use crate::world_actor::World;

    /// Push status gate (`SatisfyQuestStatus`, `Player.cpp:13442`):
    /// abandoned (`NONE`) rows pass, `COMPLETE` reads `FINISH`,
    /// every other live status reads `HAVE`.
    #[test]
    fn push_status_gate_honors_abandoned_rows() {
        assert_eq!(World::push_status_gate(QUEST_STATUS_NONE), None);
        assert_eq!(
            World::push_status_gate(QUEST_STATUS_COMPLETE),
            Some(push_msg::FINISH_QUEST)
        );
        for live in [
            2, // `QUEST_STATUS_UNAVAILABLE`
            3, // `QUEST_STATUS_INCOMPLETE`
            4, // `QUEST_STATUS_AVAILABLE`
            5, // `QUEST_STATUS_FAILED`
        ] {
            assert_eq!(
                World::push_status_gate(live),
                Some(push_msg::HAVE_QUEST),
                "status {live} reads HAVE"
            );
        }
    }
}
