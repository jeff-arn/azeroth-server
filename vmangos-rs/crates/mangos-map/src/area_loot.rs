//! S9 (JEF-220): AL merged area loot (design §7.7).
//!
//! When a WNL-session player loots a corpse, the server may build one
//! loot window containing that corpse's loot plus loot from other
//! lootable corpses within [`AL_MERGE_RADIUS`] yards, then send the
//! normal loot packets for the merged window plus one `AL` line
//! (`AL <corpseCount>,<totalCopper>;<slot>,<sourceCorpseIndex>;...`).
//! Take-All / per-slot takes resolve against the merged window and
//! decrement the true source corpses; closing releases all sources.
//!
//! Hard boundaries (design §7.7), all enforced in
//! [`Map::area_loot_eligible`]:
//! * FFA-only v1: the opener's permission on every merged corpse is
//!   `All` (group Free-For-All) or `Owner` (solo). Group loot,
//!   round-robin, and master loot fall back to single-corpse windows
//!   with no `AL` line.
//! * No rolls in flight, no blocked slots, no per-player quest/FFA/
//!   conditional marks for the opener on any merged corpse, no
//!   per-item `loot_owner`, and every merged plain item passes the
//!   same `loot_allowed_for_player` check the stock view applies.
//!   Any entitlement ambiguity excludes the corpse, never the rule.
//! * Only creature-corpse windows merge: pickpocket, skinning,
//!   game-object, and bones (player-corpse) windows never merge.
//! * Every counted corpse contributes something visible (an item in
//!   the merged window or a share of the copper), so the `AL` head
//!   count is honest.
//!
//! Slot numbering: the merged window renumbers slots sequentially
//! (`0..n` on the wire, `1..=n` in the `AL` line, matching the
//! client's loot slot order). The mapping lives in
//! [`AreaLootMerge`] keyed by the looting player; takes route through
//! it to the true source corpse. Slots are never renumbered
//! mid-window: a source that despawns mid-window resolves its slots
//! to the stock `ERR_ALREADY_LOOTED` error, exactly like a looted
//! slot in the single-corpse flow.
//!
//! Silent clients keep single-window loot: the merge only engages
//! through [`Map::arm_area_loot`], which the mangosd loot packet arm
//! calls solely for full WNL sessions with the loot family enabled.
//! With the family off (the kill-switch) every open takes the stock
//! path and no `AL` line is ever sent.

use mangos_guid::ObjectGuid;
use mangos_protocol::buffer::PacketWriter;
use mangos_protocol::opcode_table::opcode_id;
use mangos_protocol::world::WorldPacket;

use crate::loot::{
    LOOT_CORPSE, LootPermission, LootState, SKINNING_FOR_OTHERS_MS, UNIT_FLAG_LOOTING, loot_error,
    slot_type,
};
use crate::map::Map;

/// Merge radius around the looted corpse, in yards (design §7.7:
/// 10 yd — large enough to cover a real pull, small enough that a
/// merge never snipes another player's kill).
pub const AL_MERGE_RADIUS: f32 = 10.0;

/// `MAX_NR_LOOT_ITEMS`: the stock window's item cap. A merged window
/// never shows more rows than a single-corpse window could.
pub const AL_MAX_ITEMS: usize = 16;

/// Maximum corpses per merge (origin included). Bounds the `AL` head
/// count and the per-open scan work.
pub const AL_MAX_SOURCES: usize = 8;

/// One merged-window row: the true source corpse plus the item's
/// index inside that corpse's `LootState::items`. The item id/count
/// snapshot guards takes against loot-state aliasing (a source that
/// despawned and re-materialized under the same guid serves a fresh
/// state the open window never saw).
#[derive(Clone, Copy, Debug)]
pub(crate) struct AreaLootEntry {
    /// Source corpse guid.
    pub corpse: ObjectGuid,
    /// Index into the source's `items` vec.
    pub item_index: u8,
    /// Item id at open time.
    pub itemid: u32,
    /// Stack count at open time.
    pub count: u8,
}

/// An open merged window, keyed by the looting player.
#[derive(Clone, Debug)]
pub(crate) struct AreaLootMerge {
    /// The corpse the client opened (the window guid).
    pub origin: ObjectGuid,
    /// Contributing corpses in `AL` source-index order; always
    /// starts with [`AreaLootMerge::origin`].
    pub sources: Vec<ObjectGuid>,
    /// Merged window rows in slot order.
    pub entries: Vec<AreaLootEntry>,
    /// Copper summed across all sources at open time.
    pub gold_total: u32,
}

/// Announce payload for the mangosd `AL` line: corpse count, total
/// copper, and `(1-based slot, 1-based source index)` records.
#[derive(Clone, Debug)]
pub struct AreaLootAnnounce {
    /// Merged corpse count (always `>= 2`).
    pub corpses: u32,
    /// Total copper across all sources.
    pub copper: u32,
    /// Per-slot source mapping in window order.
    pub slots: Vec<(u32, u32)>,
}

impl Map {
    /// One-shot merge arming for the next loot open by this player.
    /// Called by the mangosd loot packet arm only for full WNL
    /// sessions with the loot family enabled; consumed (or dropped)
    /// by the next window open of any kind.
    pub fn arm_area_loot(&mut self, player: ObjectGuid) {
        self.area_loot_armed.insert(player);
    }

    /// Whether this player currently holds a merged window opened on
    /// `origin`.
    pub(crate) fn area_loot_has_merge(&self, player: ObjectGuid, origin: ObjectGuid) -> bool {
        self.area_loot_merges
            .get(&player)
            .is_some_and(|merge| merge.origin == origin)
    }

    /// Armed-open probe for the creature-corpse window: FFA-only v1
    /// (`All`/`Owner` permission) with at least one contributing
    /// neighbour builds the merged window; anything else returns
    /// `false` for the stock single-corpse path (no `AL` line).
    pub(crate) fn try_open_area_loot_window(
        &mut self,
        player: ObjectGuid,
        origin: ObjectGuid,
        armed: bool,
        permission: LootPermission,
    ) -> bool {
        armed
            && matches!(permission, LootPermission::All | LootPermission::Owner)
            && self.open_area_loot_window(player, origin)
    }

    /// Merged-window take probe for the creature autostore arm:
    /// resolves the slot against the true source corpse. Returns
    /// `true` when the merge consumed the take.
    pub(crate) fn maybe_autostore_area_loot(
        &mut self,
        player: ObjectGuid,
        origin: ObjectGuid,
        slot: u8,
    ) -> bool {
        if self.area_loot_has_merge(player, origin) {
            self.autostore_area_loot_item(player, origin, slot);
            true
        } else {
            false
        }
    }

    /// Merge bookkeeping for a creature leaving the world
    /// (despawn/respawn). A merge opened on it dies with the window
    /// (design §7.7: the window's guid is gone); a merge merely
    /// sourcing from it keeps every entry and source in place — slots
    /// are never renumbered mid-window — while the dead source's
    /// merged rows clear client-side through normal
    /// `LOOT_SLOT_CLEARED` and resolve to the stock already-looted
    /// error at take time.
    pub(crate) fn prune_area_loot_for_creature(&mut self, creature: ObjectGuid) {
        let mut clears: Vec<(ObjectGuid, u8)> = Vec::new();
        for (player, merge) in &self.area_loot_merges {
            if merge.origin == creature {
                continue;
            }
            for (slot, entry) in merge.entries.iter().enumerate() {
                if entry.corpse == creature {
                    clears.push((*player, slot as u8));
                }
            }
        }
        for (player, slot) in clears {
            self.send_loot_removed(player, slot);
        }
        self.area_loot_merges
            .retain(|_, merge| merge.origin != creature);
    }

    /// Whether `corpse` may join `player`'s merge: loot rights,
    /// FFA-only v1, and no entitlement ambiguity (design §7.7).
    pub(crate) fn area_loot_eligible(&self, player: ObjectGuid, corpse: ObjectGuid) -> bool {
        if !corpse.is_creature()
            || !self.creatures.contains_key(&corpse)
            || self.unit_is_alive(corpse)
        {
            return false;
        }
        if !matches!(
            self.loot_permission(player, corpse),
            LootPermission::All | LootPermission::Owner
        ) {
            return false;
        }
        let Some(state) = self.loots.get(&corpse) else {
            return false;
        };
        if state.is_looted() || !state.rolls.is_empty() {
            return false;
        }
        if state.loot_for_skin {
            return false;
        }
        if state
            .items
            .iter()
            .any(|item| item.is_blocked || !item.loot_owner.is_empty())
        {
            return false;
        }
        let low = player.counter();
        for marks in [
            state.player_quest_items.get(&low),
            state.player_ffa_items.get(&low),
            state.player_cond_items.get(&low),
        ]
        .into_iter()
        .flatten()
        {
            if marks.iter().any(|mark| !mark.is_looted) {
                return false;
            }
        }
        // Every unlooted plain item passes the same per-item
        // entitlement check the stock view applies; free-for-all
        // items stay invisible (they need per-player marks).
        for item in state
            .items
            .iter()
            .filter(|item| !item.is_looted && !item.freeforall)
        {
            if !self.loot_allowed_for_player(item, player, corpse) {
                return false;
            }
        }
        // The corpse contributes something visible (an item row or
        // a copper share) or it is not counted.
        self.area_loot_visible_items(player, corpse)
            .is_some_and(|items| !items.is_empty())
            || state.gold > 0
    }

    /// Unlooted plain-item indexes this player sees on `corpse`,
    /// mirroring the `All`/`Owner` main-section filter of
    /// `loot_view_bytes` (`None` when the corpse holds no loot
    /// state).
    fn area_loot_visible_items(&self, player: ObjectGuid, corpse: ObjectGuid) -> Option<Vec<u8>> {
        let state = self.loots.get(&corpse)?;
        Some(
            state
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    !item.is_looted
                        && !item.freeforall
                        && self.loot_allowed_for_player(item, player, corpse)
                })
                .map(|(index, _)| index as u8)
                .collect(),
        )
    }

    /// Merge candidates: the origin first, then other eligible corpses
    /// within [`AL_MERGE_RADIUS`] yards of the origin (3D,
    /// corpse-to-corpse), in guid order for deterministic windows,
    /// capped so the merged window never exceeds [`AL_MAX_ITEMS`]
    /// rows or [`AL_MAX_SOURCES`] corpses. Empty when the origin
    /// itself is not eligible (single-corpse fallback, no `AL` line).
    pub(crate) fn area_loot_candidates(
        &self,
        player: ObjectGuid,
        origin: ObjectGuid,
    ) -> Vec<ObjectGuid> {
        if !self.area_loot_eligible(player, origin) {
            return Vec::new();
        }
        let Some(op) = self.unit_position(origin) else {
            return Vec::new();
        };
        let within_radius = |corpse: ObjectGuid| {
            self.unit_position(corpse).is_some_and(|cp| {
                let dx = op.x - cp.x;
                let dy = op.y - cp.y;
                let dz = op.z - cp.z;
                dx * dx + dy * dy + dz * dz <= AL_MERGE_RADIUS * AL_MERGE_RADIUS
            })
        };
        let mut rest: Vec<ObjectGuid> = self
            .creatures
            .keys()
            .copied()
            .filter(|corpse| *corpse != origin)
            .filter(|corpse| within_radius(*corpse))
            .filter(|corpse| self.area_loot_eligible(player, *corpse))
            .collect();
        rest.sort_by_key(|corpse| corpse.raw());
        let mut sources = vec![origin];
        let mut rows = self
            .area_loot_visible_items(player, origin)
            .map_or(0, |items| items.len());
        for corpse in rest {
            if sources.len() >= AL_MAX_SOURCES || rows >= AL_MAX_ITEMS {
                break;
            }
            let items = self
                .area_loot_visible_items(player, corpse)
                .unwrap_or_default();
            let gold = self.loots.get(&corpse).map_or(0, |state| state.gold);
            if items.is_empty() && gold == 0 {
                continue;
            }
            rows += items.len().min(AL_MAX_ITEMS - rows);
            sources.push(corpse);
        }
        sources
    }

    /// Builds and sends the merged window for an armed creature-corpse
    /// open. Returns `true` when the merge engaged (`>= 2`
    /// contributing corpses); `false` means the caller takes the
    /// stock single-corpse path and no `AL` line is sent.
    pub(crate) fn open_area_loot_window(&mut self, player: ObjectGuid, origin: ObjectGuid) -> bool {
        let sources = self.area_loot_candidates(player, origin);
        if sources.len() < 2 {
            return false;
        }
        // The candidate pass already guarantees every source
        // contributes an item row or a copper share.
        let mut entries: Vec<AreaLootEntry> = Vec::new();
        let mut gold_total: u32 = 0;
        for corpse in &sources {
            let items = self
                .area_loot_visible_items(player, *corpse)
                .unwrap_or_default();
            for item_index in items {
                if entries.len() >= AL_MAX_ITEMS {
                    break;
                }
                let item = self
                    .loots
                    .get(corpse)
                    .map(|state| state.items[usize::from(item_index)]);
                let Some(item) = item else {
                    continue;
                };
                entries.push(AreaLootEntry {
                    corpse: *corpse,
                    item_index,
                    itemid: item.itemid,
                    count: item.count,
                });
            }
            gold_total =
                gold_total.saturating_add(self.loots.get(corpse).map_or(0, |state| state.gold));
        }
        let mut writer = PacketWriter::new();
        writer.write_u64_le(origin.raw());
        writer.write_u8(LOOT_CORPSE);
        writer.write_u32_le(gold_total);
        writer.write_u8(entries.len() as u8);
        for (slot, entry) in entries.iter().enumerate() {
            let state = self
                .loots
                .get(&entry.corpse)
                .expect("candidate holds loot state");
            writer.write_u8(slot as u8);
            self.write_loot_item(&mut writer, &state.items[usize::from(entry.item_index)]);
            writer.write_u8(slot_type::ALLOW_LOOT);
        }
        let packet = WorldPacket::with_body(opcode_id::SMSG_LOOT_RESPONSE, writer.into_vec());
        self.send_to_player(player, packet);
        self.area_loot_merges.insert(
            player,
            AreaLootMerge {
                origin,
                sources,
                entries,
                gold_total,
            },
        );
        self.player_loot_guid.insert(player, origin);
        for source in self
            .area_loot_merges
            .get(&player)
            .map(|merge| merge.sources.clone())
            .unwrap_or_default()
        {
            if let Some(state) = self.loots.get_mut(&source) {
                state.players_looting.insert(player);
            }
        }
        if let Some(unit) = self.unit_base_mut(player) {
            use mangos_protocol::update_field_table::offsets;
            let cur = unit.values().get_u32(offsets::UNIT_FIELD_FLAGS);
            unit.values()
                .set_u32(offsets::UNIT_FIELD_FLAGS, cur | UNIT_FLAG_LOOTING);
        }
        true
    }

    /// The `AL` announce for `player`'s open merged window: corpse
    /// count, total copper, and 1-based `(slot, source)` records in
    /// window order. `None` when the player holds no merged window
    /// (the mangosd arm sends no `AL` line then).
    #[must_use]
    pub fn area_loot_announce(&self, player: ObjectGuid) -> Option<AreaLootAnnounce> {
        let merge = self.area_loot_merges.get(&player)?;
        let mut slots = Vec::with_capacity(merge.entries.len());
        for (slot, entry) in merge.entries.iter().enumerate() {
            let source = merge
                .sources
                .iter()
                .position(|source| *source == entry.corpse)
                .map_or(1, |index| index as u32 + 1);
            slots.push((slot as u32 + 1, source));
        }
        Some(AreaLootAnnounce {
            corpses: merge.sources.len() as u32,
            copper: merge.gold_total,
            slots,
        })
    }

    /// `CMSG_AUTOSTORE_LOOT_ITEM` out of a merged window: resolves the
    /// merged slot to its true source corpse and runs the stock
    /// creature-arm take tail against it (range and permission gates
    /// already passed in `handle_autostore_loot_item`).
    pub(crate) fn autostore_area_loot_item(
        &mut self,
        player: ObjectGuid,
        origin: ObjectGuid,
        slot: u8,
    ) {
        let Some(entry) = self
            .area_loot_merges
            .get(&player)
            .filter(|merge| merge.origin == origin)
            .and_then(|merge| merge.entries.get(usize::from(slot)).copied())
        else {
            self.send_inventory_error(
                player,
                crate::inventory::ERR_ALREADY_LOOTED,
                ObjectGuid::EMPTY,
                ObjectGuid::EMPTY,
                0,
            );
            return;
        };
        // A despawned source, a consumed slot, or an item swapped
        // under the window reads exactly like a looted slot in the
        // single-corpse flow (slots are never renumbered mid-window).
        let Some(state) = self.loots.get(&entry.corpse) else {
            self.send_inventory_error(
                player,
                crate::inventory::ERR_ALREADY_LOOTED,
                ObjectGuid::EMPTY,
                ObjectGuid::EMPTY,
                0,
            );
            return;
        };
        let Some(item) = state.items.get(usize::from(entry.item_index)) else {
            self.send_inventory_error(
                player,
                crate::inventory::ERR_ALREADY_LOOTED,
                ObjectGuid::EMPTY,
                ObjectGuid::EMPTY,
                0,
            );
            return;
        };
        let item = *item;
        // Identity: the row must still be the item the window opened
        // with. A re-materialized source serves a fresh state the
        // window never saw; like a looted slot it errors stock-style.
        if item.is_looted || item.itemid != entry.itemid || item.count != entry.count {
            self.send_inventory_error(
                player,
                crate::inventory::ERR_ALREADY_LOOTED,
                ObjectGuid::EMPTY,
                ObjectGuid::EMPTY,
                0,
            );
            return;
        }
        if !self.loot_allowed_for_player(&item, player, entry.corpse) {
            self.send_loot_error(player, origin, loot_error::DIDNT_KILL);
            return;
        }
        if item.is_blocked {
            self.send_loot_error(player, origin, loot_error::DIDNT_KILL);
            return;
        }
        if self.autostore_master_blocked(player, &item, crate::loot::SlotKind::Plain) {
            self.send_loot_error(player, origin, loot_error::DIDNT_KILL);
            return;
        }
        let Some(proto) = self.stores.item_prototypes.get(item.itemid).cloned() else {
            return;
        };
        if let Err(msg) = self.grant_loot_item(player, &proto, u32::from(item.count)) {
            self.send_inventory_error(player, msg, ObjectGuid::EMPTY, ObjectGuid::EMPTY, 0);
            return;
        }
        if let Some(state) = self.loots.get_mut(&entry.corpse) {
            state.items[usize::from(entry.item_index)].is_looted = true;
            state.unlooted_count = state.unlooted_count.saturating_sub(1);
        }
        self.send_loot_removed(player, slot);
        // Every other looter of the true source sees the removal at
        // the source-local slot (their window is the source's own).
        let others: Vec<ObjectGuid> = self
            .prune_looters(entry.corpse)
            .into_iter()
            .filter(|looter| *looter != player)
            .collect();
        for other in others {
            self.send_loot_removed(other, entry.item_index);
        }
    }

    /// `CMSG_LOOT_MONEY` out of a merged window: drains every source
    /// corpse's gold through the same per-corpse group split the
    /// single-corpse arm applies.
    pub(crate) fn take_area_loot_money(&mut self, player: ObjectGuid, origin: ObjectGuid) {
        let Some(sources) = self
            .area_loot_merges
            .get(&player)
            .filter(|merge| merge.origin == origin)
            .map(|merge| merge.sources.clone())
        else {
            return;
        };
        for source in sources {
            let gold = self.loots.get(&source).map_or(0, |state| state.gold);
            if gold == 0 {
                continue;
            }
            self.notify_money_removed(source);
            let group_id = self
                .players
                .get(&player)
                .and_then(|entry| entry.player.group_id);
            if let Some(group) = group_id {
                let near: Vec<ObjectGuid> = self
                    .players
                    .iter()
                    .filter(|(_, entry)| entry.player.group_id == Some(group))
                    .map(|(guid, _)| *guid)
                    .filter(|member| self.within_loot_xp_dist_players(player, *member))
                    .collect();
                if !near.is_empty() {
                    let per = gold / near.len() as u32;
                    for member in near {
                        self.modify_money(member, i64::from(per));
                        let mut writer = PacketWriter::new();
                        writer.write_u32_le(per);
                        let packet = WorldPacket::with_body(
                            opcode_id::SMSG_LOOT_MONEY_NOTIFY,
                            writer.into_vec(),
                        );
                        self.send_to_player(member, packet);
                    }
                }
            } else {
                self.modify_money(player, i64::from(gold));
            }
            if let Some(state) = self.loots.get_mut(&source) {
                state.gold = 0;
            }
        }
    }

    /// `CMSG_LOOT_RELEASE` out of a merged window: releases every
    /// source corpse through the same emptied-source tail the
    /// single-corpse release applies (decay timer, skinning
    /// head-start, dynflag clear, entry removal).
    pub(crate) fn release_area_loot(&mut self, player: ObjectGuid, origin: ObjectGuid) {
        let Some(merge) = self.area_loot_merges.remove(&player) else {
            return;
        };
        if merge.origin != origin {
            return;
        }
        self.send_loot_release(player, origin);
        if let Some(unit) = self.unit_base_mut(player) {
            use mangos_protocol::update_field_table::offsets;
            let cur = unit.values().get_u32(offsets::UNIT_FIELD_FLAGS);
            unit.values()
                .set_u32(offsets::UNIT_FIELD_FLAGS, cur & !UNIT_FLAG_LOOTING);
        }
        for source in merge.sources {
            if let Some(state) = self.loots.get_mut(&source) {
                state.players_looting.remove(&player);
            }
            if !self.loots.get(&source).is_some_and(LootState::is_looted) {
                continue;
            }
            if let Some(creature) = self.creatures.get_mut(&source) {
                if self.config.corpse_decay_looted_rate > 0.0 {
                    #[allow(clippy::cast_precision_loss)]
                    let scaled = creature.corpse_decay_timer as f64
                        * f64::from(self.config.corpse_decay_looted_rate);
                    creature.corpse_decay_timer = scaled as i64;
                } else {
                    creature.corpse_decay_timer = i64::from(creature.respawn_delay) * 1000 / 3;
                }
            }
            self.skinning_for_others
                .insert(source, u64::from(self.now_ms) + SKINNING_FOR_OTHERS_MS);
            self.set_dynflag_lootable(source, false);
            self.loots.remove(&source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;

    use mangos_db::character_load::{CharacterLoad, CharacterRow};
    use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
    use mangos_entities::unit::DeathState;
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::loot::{LootStore, LootStoreItem};
    use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
    use mangos_world_data::spawns::{CreatureSpawn, SpawnData, WorldLocation};

    use crate::WorldRng;
    use crate::map::{Map, MapConfig};
    use crate::stores::WorldStores;

    const LINEN: u32 = 2589;
    const BODY_LOOT: u32 = 9301;
    const BEAST_ENTRY: u32 = 9207;

    fn test_infos() -> mangos_world_data::player_info::PlayerInfos {
        use mangos_world_data::player_info::{
            PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
        };
        PlayerInfos::from_maps_for_tests(
            60,
            HashMap::from([(
                (1, 1),
                PlayerCreateInfo {
                    map_id: 0,
                    area_id: 14,
                    position_x: -8948.0,
                    position_y: -130.0,
                    position_z: 83.5,
                    orientation: 0.0,
                    display_id_m: 51,
                    display_id_f: 52,
                },
            )]),
            HashMap::from([(
                1,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            )]),
            HashMap::from([((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
            vec![400; 61],
        )
    }

    fn test_load(guid: u32) -> CharacterLoad {
        CharacterLoad {
            row: CharacterRow {
                guid,
                account: 42,
                name: format!("Areabeast{guid}"),
                race: 1,
                class: 1,
                gender: 0,
                level: 60,
                xp: 0,
                money: 0,
                skin: 1,
                face: 2,
                hair_style: 3,
                hair_color: 4,
                facial_hair: 5,
                bank_bag_slots: 0,
                character_flags: 0,
                position_x: -8948.0,
                position_y: -130.0,
                position_z: 83.5,
                map: 0,
                orientation: 0.0,
                known_taxi_mask: String::new(),
                played_time_total: 60,
                played_time_level: 60,
                rest_bonus: 0.0,
                logout_time: 0,
                reset_talents_multiplier: 0,
                reset_talents_time: 0,
                transport_guid: 0,
                transport_x: 0.0,
                transport_y: 0.0,
                transport_z: 0.0,
                transport_o: 0.0,
                extra_flags: 0,
                stable_slots: 0,
                death_expire_time: 0,
                current_taxi_path: String::new(),
                honor_rank_points: 0.0,
                honor_highest_rank: 0,
                honor_standing: 0,
                honor_last_week_hk: 0,
                honor_last_week_cp: 0.0,
                honor_stored_hk: 0,
                honor_stored_dk: 0,
                watched_faction: -1,
                drunk: 0,
                health: 100,
                power1: 100,
                power2: 0,
                power3: 0,
                power4: 0,
                power5: 0,
                explored_zones: String::new(),
                ammo_id: 0,
                action_bars: 0,
                world_phase_mask: 0,
                create_time: 0,
                instance: 0,
                zone: 0,
            },
            group_id: None,
            bound_instances: vec![],
            auras: vec![],
            spells: vec![],
            quest_status: vec![],
            honor_cp: vec![],
            reputation: vec![],
            inventory: vec![],
            item_loot: vec![],
            actions: vec![],
            social: vec![],
            homebind: None,
            spell_cooldowns: vec![],
            guild: None,
            bg_data: None,
            account_data: vec![],
            skills: vec![],
            mails: vec![],
            mailed_items: vec![],
            forgotten_skills: vec![],
            pets: Vec::new(),
        }
    }

    fn materialize(guid: u32, infos: &mangos_world_data::player_info::PlayerInfos) -> Player {
        let inputs = MaterializeInputs {
            infos,
            race: None,
            power_type: 1,
            display_scale: 1.0,
            model: None,
            saved_map_known: true,
            saved_map_is_instance: false,
            max_money: MAX_MONEY_AMOUNT,
            now_unix: 1_800_000_000,
            rest_rates: RestRates::default(),
            skills: None,
            item_prototypes: None,
            quest_templates: None,
            taxi: None,
        };
        Player::materialize(test_load(guid), &inputs).expect("materialize")
    }

    fn area_stores() -> WorldStores {
        let mut stores = WorldStores::empty();
        stores
            .item_prototypes
            .insert_for_tests(mangos_world_data::item_prototype::ItemPrototype {
                item_id: LINEN,
                stackable: 20,
                quality: 2,
                ..Default::default()
            });
        stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
            entry: BEAST_ENTRY,
            name: "Areabeast".into(),
            faction: 35,
            creature_type: 1,
            unit_class: 1,
            display_id: [49, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            loot_id: BODY_LOOT,
            gold_min: 137,
            gold_max: 137,
            ..Default::default()
        }]);
        stores.loot.creature = LootStore::from_fixtures_for_tests(
            vec![(
                BODY_LOOT,
                LootStoreItem {
                    itemid: LINEN,
                    chance: 100.0,
                    mincount_or_ref: 1,
                    group: 0,
                    needs_quest: false,
                    maxcount: 1,
                    condition_id: 0,
                },
            )],
            true,
        );
        stores.display_addons =
            DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
                display_id: 49,
                bounding_radius: 0.5,
                combat_reach: 1.5,
                speed_walk: 2.5,
                speed_run: 7.0,
                gender: 0,
                display_id_other_gender: 0,
            }]);
        let spawn_at = |x: f32, y: f32| {
            let mut spawn = CreatureSpawn::default();
            spawn.creature_id[0] = BEAST_ENTRY;
            spawn.spawntimesecsmin = 3600;
            spawn.spawntimesecsmax = 3600;
            spawn.position = WorldLocation {
                map_id: 0,
                x,
                y,
                z: 83.5,
                o: 0.0,
            };
            spawn
        };
        stores.spawns = SpawnData::from_creatures_for_tests(vec![
            (4247, spawn_at(-8948.0, -130.0)),
            (4248, spawn_at(-8946.0, -129.0)),
            (4249, spawn_at(-8900.0, -130.0)),
        ]);
        stores
    }

    struct Fixture {
        map: Map,
        owner: ObjectGuid,
        stranger: ObjectGuid,
        near: ObjectGuid,
        mid: ObjectGuid,
        far: ObjectGuid,
    }

    /// Three tapped, generated, dead beasts: `near` at the owner's
    /// feet, `mid` ~2.2 yd away (inside the merge radius), `far`
    /// 48 yd away (outside it).
    fn setup(grouped: bool, seed: u64) -> Fixture {
        let infos = test_infos();
        let stores = Arc::new(area_stores());
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::clone(&stores),
            WorldRng::from_seed(seed),
        );
        let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
        let owner = materialize(7, &infos).unit.guid();
        let stranger = materialize(9, &infos).unit.guid();
        map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
        map.add_player(materialize(9, &infos), &respawns, 1_800_000_000, 0);
        if grouped {
            map.player_mut(owner).expect("owner").group_id = Some(1);
            map.player_mut(stranger).expect("stranger").group_id = Some(1);
        }
        let mut corpses = Vec::new();
        for spawn in [4247u32, 4248, 4249] {
            let creature = map.spawn_creature(spawn, &respawns).expect("spawn");
            map.tap_creature(creature, owner);
            map.generate_creature_loot(creature, Some(owner));
            map.creatures
                .get_mut(&creature)
                .expect("beast")
                .unit
                .death_state = DeathState::Dead;
            corpses.push(creature);
        }
        Fixture {
            map,
            owner,
            stranger,
            near: corpses[0],
            mid: corpses[1],
            far: corpses[2],
        }
    }

    #[test]
    fn nearby_corpses_merge_and_far_one_does_not() {
        let fx = setup(false, 11);
        let sources = fx.map.area_loot_candidates(fx.owner, fx.near);
        assert_eq!(sources, vec![fx.near, fx.mid], "near pair merges");
        assert!(!sources.contains(&fx.far), "far corpse excluded");
    }

    #[test]
    fn stranger_without_rights_gets_no_merge() {
        let fx = setup(false, 11);
        // Rights conflict (design §7.7): the stranger tapped nothing,
        // so even the origin is ineligible for them.
        assert!(fx.map.area_loot_candidates(fx.stranger, fx.near).is_empty());
        assert!(!fx.map.area_loot_eligible(fx.stranger, fx.near));
    }

    #[test]
    fn group_loot_falls_back_to_single_window() {
        // Default materialized method is GROUP_LOOT: grouped players
        // see `Group` permission, so FFA-only v1 merges nothing.
        let fx = setup(true, 11);
        assert!(fx.map.area_loot_candidates(fx.owner, fx.near).is_empty());
    }

    #[test]
    fn group_ffa_merges_like_solo() {
        let mut fx = setup(true, 11);
        fx.map
            .player_mut(fx.owner)
            .expect("owner")
            .group_loot_method = 0;
        fx.map
            .player_mut(fx.stranger)
            .expect("stranger")
            .group_loot_method = 0;
        let sources = fx.map.area_loot_candidates(fx.owner, fx.near);
        assert_eq!(sources, vec![fx.near, fx.mid], "FFA group merges");
    }

    #[test]
    fn roll_in_flight_excludes_the_corpse() {
        use crate::loot::LootRoll;
        let mut fx = setup(false, 11);
        fx.map
            .loots
            .get_mut(&fx.mid)
            .expect("loot")
            .rolls
            .push(LootRoll {
                item_slot: 0,
                itemid: LINEN,
                count: 1,
                votes: std::collections::BTreeMap::new(),
                total_need: 0,
                total_greed: 0,
                total_pass: 0,
                deadline_ms: 60_000,
            });
        assert!(!fx.map.area_loot_eligible(fx.owner, fx.mid));
        assert_eq!(
            fx.map.area_loot_candidates(fx.owner, fx.near),
            vec![fx.near],
            "roll corpse drops out, origin alone means no merge"
        );
        assert!(!fx.map.open_area_loot_window(fx.owner, fx.near));
    }

    #[test]
    fn blocked_item_excludes_the_corpse() {
        let mut fx = setup(false, 11);
        fx.map.loots.get_mut(&fx.mid).expect("loot").items[0].is_blocked = true;
        assert_eq!(
            fx.map.area_loot_candidates(fx.owner, fx.near),
            vec![fx.near]
        );
    }

    #[test]
    fn merged_open_takes_and_release_are_legal() {
        use mangos_protocol::opcode_table::opcode_id;
        let mut fx = setup(false, 11);
        assert!(fx.map.open_area_loot_window(fx.owner, fx.near));
        let announce = fx.map.area_loot_announce(fx.owner).expect("announce");
        assert_eq!(announce.corpses, 2);
        assert_eq!(announce.copper, 274);
        assert_eq!(announce.slots, vec![(1, 1), (2, 2)]);
        // The window packet carries the merged gold and both rows.
        let mut saw_window = false;
        for event in fx.map.events.drain(..) {
            if let crate::map::MapEvent::Packet { to, packet } = event {
                if to == fx.owner && packet.opcode() == opcode_id::SMSG_LOOT_RESPONSE {
                    let body = packet.body();
                    let gold = u32::from_le_bytes(body[9..13].try_into().expect("gold"));
                    assert_eq!(gold, 274, "merged copper");
                    assert_eq!(body[13], 2, "two merged rows");
                    saw_window = true;
                }
            }
        }
        assert!(saw_window, "merged window sent");
        // Take-All: both merged slots, then the money, then release.
        fx.map.autostore_area_loot_item(fx.owner, fx.near, 0);
        fx.map.autostore_area_loot_item(fx.owner, fx.near, 1);
        assert!(
            fx.map.loots.get(&fx.near).expect("near").items[0].is_looted,
            "take decrements the true origin source"
        );
        assert!(
            fx.map.loots.get(&fx.mid).expect("mid").items[0].is_looted,
            "take decrements the true merged source"
        );
        fx.map.take_area_loot_money(fx.owner, fx.near);
        assert_eq!(fx.map.loots.get(&fx.near).expect("near").gold, 0);
        assert_eq!(fx.map.loots.get(&fx.mid).expect("mid").gold, 0);
        fx.map.release_area_loot(fx.owner, fx.near);
        assert!(
            !fx.map.area_loot_merges.contains_key(&fx.owner),
            "merge released"
        );
        assert!(
            !fx.map.loots.contains_key(&fx.near),
            "emptied origin removed"
        );
        assert!(
            !fx.map.loots.contains_key(&fx.mid),
            "emptied source removed"
        );
    }

    #[test]
    fn despawned_source_take_reads_already_looted() {
        use mangos_protocol::opcode_table::opcode_id;
        let mut fx = setup(false, 11);
        assert!(fx.map.open_area_loot_window(fx.owner, fx.near));
        fx.map.events.clear();
        fx.map.clear_loot_for_creature(fx.mid);
        // The dead source's merged row clears client-side through a
        // normal LOOT_SLOT_CLEARED, with no renumbering.
        let mut saw_clear = false;
        for event in fx.map.events.drain(..) {
            if let crate::map::MapEvent::Packet { to, packet } = event {
                if to == fx.owner
                    && packet.opcode() == opcode_id::SMSG_LOOT_REMOVED
                    && packet.body() == [1]
                {
                    saw_clear = true;
                }
            }
        }
        assert!(saw_clear, "despawned source row clears in place");
        // And the kept slot still resolves to the stock
        // already-looted inventory error, never to a neighbour's item.
        fx.map.autostore_area_loot_item(fx.owner, fx.near, 1);
        let mut saw_error = false;
        for event in fx.map.events.drain(..) {
            if let crate::map::MapEvent::Packet { to, packet } = event {
                if to == fx.owner && packet.opcode() == opcode_id::SMSG_INVENTORY_CHANGE_FAILURE {
                    saw_error = true;
                }
            }
        }
        assert!(saw_error, "stale merged slot errors like a looted slot");
        assert!(
            !fx.map.loots.get(&fx.near).expect("near").items[0].is_looted,
            "neighbour take never touches the origin"
        );
    }
}
