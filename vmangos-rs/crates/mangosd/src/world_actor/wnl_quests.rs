//! S3 (JEF-214): CP quest pins + QZ/QM companions (design §7.1).
//!
//! Resolution is per asking player and per live zone: `CP` pins for
//! logged quests (OBJ at objective spawns, TURNIN at the ender),
//! `QZ` for quests the player could pick up from a giver in this
//! zone, `QM` facts for logged quests. Everything derived, no
//! storage; every push and every ask-answer flows through the S1
//! gated `wnl_send` (greeted + answered sessions only), so silent
//! clients stay byte-identical.
//!
//! `QU` (abandoned-quest restore) stays silent in S3: restore needs
//! quest-state snapshots (§9 `wnl_quest_snapshot`), which this slice
//! does not add. The client only offers restore after `realmPlus`
//! is set, so answering `qz`/`qm` while `qundo` stays silent is the
//! documented interim (`design §7.1` headnote); the slice acceptance
//! note records this branch.

use super::helpers::{QUEST_STATUS_COMPLETE, QUEST_STATUS_INCOMPLETE, quest_can_take};
#[allow(clippy::wildcard_imports)]
use super::*;

use std::collections::{HashMap, HashSet};

use mangos_protocol::wnl as codec;
use mangos_world_data::quest_template::QuestTemplate;
use mangos_world_data::spawns::SpawnData;

/// Zone-fraction epsilon: spawns a hair outside the `WorldMapArea`
/// rect (float error, wandering mobs) still pin; anything further
/// out is dropped rather than misplaced.
const ZONE_EPSILON: f32 = 0.002;

/// One static spawn position (map + world X/Y).
#[derive(Clone, Copy, Debug)]
pub(super) struct SpawnPos {
    map_id: u32,
    x: f32,
    y: f32,
}

/// Per-entry static spawn positions, built once from
/// [`SpawnData`] on the first quest ask/push and never invalidated
/// (spawns are static; design §7.1).
#[derive(Clone, Debug, Default)]
pub(super) struct WnlSpawnIndex {
    creatures: HashMap<u32, Vec<SpawnPos>>,
    gameobjects: HashMap<u32, Vec<SpawnPos>>,
}

impl WnlSpawnIndex {
    /// Indexes every spawn by each of its possible entries (a
    /// creature spawn with several ids can spawn any of them).
    pub(super) fn build(spawns: &SpawnData) -> Self {
        let mut index = Self::default();
        for (_, spawn) in spawns.creatures() {
            let pos = SpawnPos {
                #[allow(clippy::cast_possible_truncation)]
                map_id: u32::from(spawn.position.map_id),
                x: spawn.position.x,
                y: spawn.position.y,
            };
            for entry in spawn
                .creature_id
                .iter()
                .copied()
                .filter(|entry| *entry != 0)
            {
                index.creatures.entry(entry).or_default().push(pos);
            }
        }
        for (_, spawn) in spawns.gameobjects() {
            let pos = SpawnPos {
                #[allow(clippy::cast_possible_truncation)]
                map_id: u32::from(spawn.position.map_id),
                x: spawn.position.x,
                y: spawn.position.y,
            };
            index.gameobjects.entry(spawn.id).or_default().push(pos);
        }
        index
    }

    pub(super) fn positions(&self, entry: u32, is_go: bool) -> &[SpawnPos] {
        if is_go {
            self.gameobjects.get(&entry).map_or(&[], Vec::as_slice)
        } else {
            self.creatures.get(&entry).map_or(&[], Vec::as_slice)
        }
    }
}

/// In-zone spawn positions as zone (0..1) fractions, for one
/// objective/giver/ender entry. Shared with NP (design §7.8),
/// which pins service NPCs from the same static index.
pub(super) fn zone_positions(
    index: &WnlSpawnIndex,
    areas: &mangos_world_data::world_map_area::WorldMapAreas,
    entry: u32,
    is_go: bool,
    zone_id: u32,
) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for spawn in index.positions(entry, is_go) {
        if areas.zone_at(spawn.map_id, spawn.x, spawn.y) != Some(zone_id) {
            continue;
        }
        let Some((x, y)) = areas.world_to_zone(zone_id, spawn.x, spawn.y) else {
            continue;
        };
        if x < -ZONE_EPSILON
            || x > 1.0 + ZONE_EPSILON
            || y < -ZONE_EPSILON
            || y > 1.0 + ZONE_EPSILON
        {
            continue;
        }
        out.push((x, y));
    }
    out
}

/// Centroid of zone fractions (design §7.1: centroid of the
/// objective target's in-zone spawns).
fn centroid(points: &[(f32, f32)]) -> Option<(f32, f32)> {
    if points.is_empty() {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let count = points.len() as f32;
    let (sx, sy) = points
        .iter()
        .fold((0.0_f32, 0.0_f32), |(sx, sy), (x, y)| (sx + x, sy + y));
    Some((sx / count, sy / count))
}

/// The asking player's live zone: the map's tracked zone id when it
/// is known (grids loaded), else the DBC-containment zone at the
/// player's position (headless/test worlds without grids). Shared
/// with NP (design §7.8), which answers for the same live zone.
pub(super) fn asker_zone_id(
    map: &mangos_map::map::Map,
    guid: ObjectGuid,
    map_id: u32,
    pos: mangos_movement::movement_info::Position,
    areas: &mangos_world_data::world_map_area::WorldMapAreas,
) -> Option<u32> {
    let live = map.player_zone_id(guid);
    if live != 0 {
        return Some(live);
    }
    areas.zone_at(map_id, pos.x, pos.y)
}

/// Creature-giver usability (design §7.1: only NPCs
/// friendly/neutral-usable by the asking player's faction).
/// Unknown faction data includes rather than excludes
/// (`RequiredRaces` on the quest already gates most cases).
/// Shared with NP (design §7.8), whose faction gate is identical.
pub(super) fn creature_giver_usable(
    stores: &mangos_map::WorldStores,
    giver_faction_tpl: u32,
    player_faction_tpl: u32,
) -> bool {
    let (Some(giver), Some(player)) = (
        stores.factions.template(giver_faction_tpl),
        stores.factions.template(player_faction_tpl),
    ) else {
        return true;
    };
    !giver.is_hostile_to(&player)
}

/// Take/res status filter for QZ (design §7.1: not in log, not
/// completed, level/race/class/skill/rep/prequest eligible), plus
/// the game-event gate the accept path applies.
fn qz_eligible(
    player: &Player,
    stores: &mangos_map::WorldStores,
    quest: &QuestTemplate,
    active_events: &HashSet<u16>,
) -> bool {
    if !quest.is_active() || quest.title.is_empty() {
        return false;
    }
    let mut reason = 0u32;
    if !quest_can_take(player, quest, &stores.quest_templates, false, &mut reason) {
        return false;
    }
    stores
        .game_events
        .quest_takeable(quest.entry, active_events)
}

/// Chain position/length from prev/next links (design §7.1):
/// walk `PrevQuestId` back to the chain start, then
/// `NextQuestInChain` forward. Broken links degrade to (1, 1).
fn chain_pos_len(
    templates: &mangos_world_data::quest_template::QuestTemplates,
    quest_id: u32,
) -> (u32, u32) {
    let mut start = quest_id;
    for _ in 0..64 {
        let Some(quest) = templates.get(start) else {
            break;
        };
        if quest.prev_quest_id > 0 {
            #[allow(clippy::cast_sign_loss)]
            let prev = quest.prev_quest_id as u32;
            if prev == start || templates.get(prev).is_none() {
                break;
            }
            start = prev;
        } else {
            break;
        }
    }
    let mut chain = vec![start];
    for _ in 0..64 {
        let Some(quest) = templates.get(*chain.last().expect("nonempty")) else {
            break;
        };
        let next = quest.next_quest_in_chain;
        if next == 0 || next == *chain.last().expect("nonempty") || templates.get(next).is_none() {
            break;
        }
        chain.push(next);
    }
    #[allow(clippy::cast_possible_truncation)]
    let len = chain.len() as u32;
    let pos = chain
        .iter()
        .position(|id| *id == quest_id)
        .map_or(1, |index| index as u32 + 1);
    (pos, len)
}

/// Quest XP at the player's level as the server would grant it
/// (design §7.1): template curve times the XP rate.
fn scaled_quest_xp(quest: &QuestTemplate, level: u32, rate: f32) -> u32 {
    let raw = quest.xp_value(level);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    {
        (raw as f32 * rate) as u32
    }
}

/// A resolved turn-in: position, zone, and ender name. Any field
/// may be unknown; the callers keep the positional wire shape and
/// let the client treat empty fields as absent.
struct TurnInSpot {
    pos: Option<(f32, f32)>,
    zone: Option<u32>,
    npc: String,
}

/// Turn-in resolution shared by CP (strictly in-zone) and QM
/// (in-zone preferred, cross-zone allowed). Prefers the in-zone
/// ender spawn centroid; falls back to the first ender with any
/// positioned spawn, then to a name-only block when the ender is
/// known but unpositioned.
fn turn_in_for(
    stores: &mangos_map::WorldStores,
    index: &WnlSpawnIndex,
    quest_id: u32,
    zone_id: u32,
) -> Option<TurnInSpot> {
    let areas = &stores.world_map_areas;
    for (entry, is_go) in stores.quest_relations.enders_of(quest_id) {
        let name = if *is_go {
            stores
                .gameobject_templates
                .get(*entry)
                .map(|info| info.name.clone())
        } else {
            stores
                .creature_templates
                .get(*entry)
                .map(|info| info.name.clone())
        };
        let npc = name.unwrap_or_default();
        // Group positioned spawns by zone, in-zone first.
        let mut by_zone: HashMap<u32, Vec<(f32, f32)>> = HashMap::new();
        for spawn in index.positions(*entry, *is_go) {
            let Some(spawn_zone) = areas.zone_at(spawn.map_id, spawn.x, spawn.y) else {
                continue;
            };
            let Some((x, y)) = areas.world_to_zone(spawn_zone, spawn.x, spawn.y) else {
                continue;
            };
            by_zone.entry(spawn_zone).or_default().push((x, y));
        }
        if let Some(points) = by_zone.get(&zone_id)
            && let Some(pos) = centroid(points)
        {
            return Some(TurnInSpot {
                pos: Some(pos),
                zone: Some(zone_id),
                npc,
            });
        }
        let mut zones: Vec<u32> = by_zone.keys().copied().collect();
        zones.sort_unstable();
        for other in zones {
            if let Some(pos) = centroid(&by_zone[&other]) {
                return Some(TurnInSpot {
                    pos: Some(pos),
                    zone: Some(other),
                    npc: npc.clone(),
                });
            }
        }
        if !npc.is_empty() {
            return Some(TurnInSpot {
                pos: None,
                zone: None,
                npc,
            });
        }
    }
    None
}

/// CP pins for the player's logged quests in this zone (design
/// §7.1): one OBJ record per incomplete objective slot with a
/// positioned target (kill target, gameobject, or same-slot item
/// teaching), one TURNIN record for complete quests whose ender
/// spawns here. Targets with no in-zone spawn produce no record.
/// Sorted by quest id (stable: slot order within a quest).
fn cp_pins_for(
    player: &Player,
    stores: &mangos_map::WorldStores,
    index: &WnlSpawnIndex,
    zone_id: u32,
) -> Vec<codec::CpPin> {
    let areas = &stores.world_map_areas;
    let mut pins = Vec::new();
    for row in &player.deferred.quest_status {
        // In-log only: rewarded rows keep their COMPLETE status
        // after the slot clears, but pin nothing.
        if player.find_quest_slot(row.quest).is_none() {
            continue;
        }
        let Some(quest) = stores.quest_templates.get(row.quest) else {
            continue;
        };
        let title = if quest.title.is_empty() {
            None
        } else {
            Some(quest.title.clone())
        };
        if row.status == QUEST_STATUS_INCOMPLETE {
            for slot in 0..4 {
                let creature_or_go = quest.req_creature_or_go_ids[slot];
                let mob_open = creature_or_go != 0
                    && row.mob_count[slot] < quest.req_creature_or_go_counts[slot];
                let item = quest.req_item_ids[slot];
                let item_open = item != 0 && row.item_count[slot] < quest.req_item_counts[slot];
                if !mob_open && !item_open {
                    continue;
                }
                let mut targets = Vec::new();
                let mut pos = None;
                if creature_or_go != 0 {
                    let entry = creature_or_go.unsigned_abs();
                    let is_go = creature_or_go < 0;
                    targets.push((if is_go { 'o' } else { 'm' }, entry));
                    pos = centroid(&zone_positions(index, areas, entry, is_go, zone_id));
                }
                if item_open {
                    targets.push(('i', item));
                }
                let Some((x, y)) = pos else { continue };
                pins.push(codec::CpPin {
                    quest_id: row.quest,
                    x,
                    y,
                    kind: codec::CpKind::Obj,
                    targets,
                    title: title.clone(),
                });
            }
        } else if row.status == QUEST_STATUS_COMPLETE {
            let Some(spot) = turn_in_for(stores, index, row.quest, zone_id) else {
                continue;
            };
            let (Some((x, y)), Some(zone)) = (spot.pos, spot.zone) else {
                continue;
            };
            if zone != zone_id {
                continue;
            }
            pins.push(codec::CpPin {
                quest_id: row.quest,
                x,
                y,
                kind: codec::CpKind::TurnIn,
                targets: Vec::new(),
                title,
            });
        }
    }
    pins.sort_by_key(|pin| pin.quest_id);
    pins
}

/// QZ records: quests the player could pick up now with a usable
/// giver spawn in this zone (design §7.1). One record per
/// (quest, giver entry) at the entry's in-zone spawn centroid.
/// Sorted by (quest id, position) for determinism.
fn qz_records_for(
    player: &Player,
    stores: &mangos_map::WorldStores,
    index: &WnlSpawnIndex,
    active_events: &HashSet<u16>,
    zone_id: u32,
) -> Vec<codec::QzRecord> {
    let mut eligible: HashMap<u32, &QuestTemplate> = HashMap::new();
    for quest in stores.quest_templates.iter() {
        if qz_eligible(player, stores, quest, active_events) {
            eligible.insert(quest.entry, quest);
        }
    }
    let player_tpl = player.unit.faction_template();
    let mut records = Vec::new();
    let push_giver = |quest: &QuestTemplate,
                      entry: u32,
                      is_go: bool,
                      giver: String,
                      records: &mut Vec<codec::QzRecord>| {
        if let Some((x, y)) = centroid(&zone_positions(
            index,
            &stores.world_map_areas,
            entry,
            is_go,
            zone_id,
        )) {
            records.push(codec::QzRecord {
                quest_id: quest.entry,
                x,
                y,
                level: quest.quest_level,
                min_level: quest.min_level,
                giver,
                title: quest.title.clone(),
            });
        }
    };
    for (entry, info) in stores.creature_templates.iter() {
        for quest_id in stores.quest_relations.creature_starts(*entry) {
            let Some(quest) = eligible.get(quest_id) else {
                continue;
            };
            if !creature_giver_usable(stores, info.faction, player_tpl) {
                continue;
            }
            push_giver(quest, *entry, false, info.name.clone(), &mut records);
        }
    }
    for (entry, info) in stores.gameobject_templates.iter() {
        for quest_id in stores.quest_relations.gameobject_starts(*entry) {
            let Some(quest) = eligible.get(quest_id) else {
                continue;
            };
            push_giver(quest, *entry, true, info.name.clone(), &mut records);
        }
    }
    records.sort_by(|a, b| {
        (a.quest_id, a.x.to_bits(), a.y.to_bits()).cmp(&(b.quest_id, b.x.to_bits(), b.y.to_bits()))
    });
    records
}

/// QM facts for the player's logged quests (design §7.1): chain
/// position/length, level-scaled XP, and the turn-in (in-zone
/// preferred, cross-zone allowed, name-only when unpositioned).
/// Sorted by quest id.
fn qm_records_for(
    player: &Player,
    stores: &mangos_map::WorldStores,
    index: &WnlSpawnIndex,
    zone_id: u32,
    xp_rate: f32,
) -> Vec<codec::QmRecord> {
    let mut records = Vec::new();
    for row in &player.deferred.quest_status {
        if player.find_quest_slot(row.quest).is_none() {
            continue;
        }
        let Some(quest) = stores.quest_templates.get(row.quest) else {
            continue;
        };
        if quest.title.is_empty() {
            continue;
        }
        let (chain_pos, chain_len) = chain_pos_len(&stores.quest_templates, row.quest);
        let xp = scaled_quest_xp(quest, player.unit.level(), xp_rate);
        let turn_in = turn_in_for(stores, index, row.quest, zone_id).map(|spot| {
            let (x, y) = spot.pos.map_or((None, None), |(x, y)| (Some(x), Some(y)));
            codec::QmTurnIn {
                x,
                y,
                zone_id: spot.zone,
                npc: spot.npc,
            }
        });
        records.push(codec::QmRecord {
            quest_id: row.quest,
            chain_pos,
            chain_len,
            xp,
            turn_in,
            title: quest.title.clone(),
        });
    }
    records.sort_by_key(|record| record.quest_id);
    records
}

impl World {
    /// Family gate: hook master plus the per-family toggle.
    fn wnl_quests_enabled(&self) -> bool {
        self.wnl_enabled() && self.config.openvanilla_quests_enable
    }

    /// Lazily builds the static spawn index on first quest use.
    /// Never invalidated (spawns are static). Shared with NP
    /// (design §11: the index is built inside the CP slice).
    pub(super) fn ensure_wnl_spawn_index(&mut self) {
        if self.wnl_spawn_index.is_none() {
            self.wnl_spawn_index = Some(WnlSpawnIndex::build(&self.deps.world_stores.spawns));
        }
    }

    /// The asking player's zone plus all three bodies. `None` when
    /// the player or map is gone, or the zone is unknown (instances
    /// and unmapped zones pin nothing rather than guessing).
    fn wnl_quest_bodies(&mut self, actor_low: u32) -> Option<(u32, String, String, String)> {
        self.ensure_wnl_spawn_index();
        let map_key = *self.player_map.get(&actor_low)?;
        let guid = player_guid(actor_low);
        let map = self.maps.get(&map_key)?;
        let player = map.player(guid)?;
        let pos = player.unit.world.position();
        let zone_id = asker_zone_id(
            map,
            guid,
            map_key.map_id,
            pos,
            &self.deps.world_stores.world_map_areas,
        )?;
        let stores = &self.deps.world_stores;
        let index = self.wnl_spawn_index.as_ref()?;
        let cp = codec::format_cp(&cp_pins_for(player, stores, index, zone_id));
        let qz = codec::format_qz(
            zone_id,
            &qz_records_for(player, stores, index, &self.game_events_active, zone_id),
        );
        let qm = codec::format_qm(&qm_records_for(
            player,
            stores,
            index,
            zone_id,
            self.config.rate_xp_quest,
        ));
        Some((zone_id, cp, qz, qm))
    }

    /// CP refresh push for the asking player's zone (design §7.1
    /// cadence: accept/abandon/complete/turn-in). Always a full
    /// replacement, empty when nothing is pinnable. Delivery is
    /// gated on WNL sessions inside [`Self::wnl_send`].
    pub(super) fn wnl_push_quest_pins(&mut self, actor_low: u32) {
        if !self.wnl_quests_enabled() {
            return;
        }
        let Some(id) = self.player_session.get(&actor_low).copied() else {
            return;
        };
        if let Some((_, cp, _, _)) = self.wnl_quest_bodies(actor_low) {
            self.wnl_send(id, "CP", &cp);
        }
    }

    /// `.wnl qz`: answers with the QZ body for the asking player's
    /// zone, always (even empty) so the client's nearby list
    /// settles instead of spinning.
    pub(super) fn on_wnl_qz(&mut self, id: SessionId, actor_low: u32) {
        if !self.wnl_quests_enabled() {
            return;
        }
        if let Some((_, _, qz, _)) = self.wnl_quest_bodies(actor_low) {
            self.wnl_send(id, "QZ", &qz);
        }
    }

    /// `.wnl qm`: answers with QM facts for the player's log,
    /// always (even empty).
    pub(super) fn on_wnl_qm(&mut self, id: SessionId, actor_low: u32) {
        if !self.wnl_quests_enabled() {
            return;
        }
        if let Some((_, _, _, qm)) = self.wnl_quest_bodies(actor_low) {
            self.wnl_send(id, "QM", &qm);
        }
    }

    /// `.wnl qundo <title>`: silent in S3 — restore needs
    /// quest-state snapshots this slice does not add, and a faked
    /// empty restore would lie about progress. Logged at detail
    /// like every other consumed line.
    pub(super) fn on_wnl_qundo(&mut self, account_id: u32, title: &str) {
        let _ = title;
        self.log.out(
            Level::Detail,
            &format!("WNL cmd=qundo account={account_id} outcome=silent-no-snapshot"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mangos_db::character_load::{CharacterLoad, CharacterRow, QuestStatusRow};
    use mangos_entities::player::{MaterializeInputs, Player, RestRates};
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo, RaceDbc,
    };
    use mangos_world_data::quest_template::{QuestRelations, QuestTemplates};
    use mangos_world_data::reputations::{FactionStore, FactionTemplateEntry};
    use mangos_world_data::spawns::{CreatureSpawn, GameObjectSpawn, SpawnData, WorldLocation};
    use mangos_world_data::world_map_area::WorldMapAreas;

    const ZONE: u32 = 12;
    const PLAYER_TPL: u32 = 1;
    const FRIENDLY_TPL: u32 = 2;
    const HOSTILE_TPL: u32 = 3;

    fn areas() -> WorldMapAreas {
        // 4000 x 3000-unit parent zone (map 0).
        WorldMapAreas::from_entries_for_tests([(ZONE, 0, -2000.0, 2000.0, -10000.0, -6000.0)])
    }

    fn spawn_at(x: f32, y: f32) -> WorldLocation {
        WorldLocation {
            map_id: 0,
            x,
            y,
            z: 0.0,
            o: 0.0,
        }
    }

    fn quest(entry: u32, title: &str) -> QuestTemplate {
        QuestTemplate {
            entry,
            method: 2,
            min_level: 1,
            quest_level: 5,
            title: title.to_string(),
            ..Default::default()
        }
    }

    fn creature(entry: u32, name: &str, faction: u32) -> CreatureInfo {
        CreatureInfo {
            entry,
            name: name.to_string(),
            faction,
            ..Default::default()
        }
    }

    fn faction_tpl(id: u32, our_mask: u32, hostile_mask: u32) -> FactionTemplateEntry {
        FactionTemplateEntry {
            id,
            faction: id,
            faction_flags: 0,
            our_mask,
            friendly_mask: 0,
            hostile_mask,
            enemy_factions: [0; 4],
            friend_factions: [0; 4],
        }
    }

    fn quest_row(quest: u32, status: i32, mob: [u32; 4], item: [u32; 4]) -> QuestStatusRow {
        QuestStatusRow {
            quest,
            status,
            rewarded: 0,
            explored: 0,
            timer: 0,
            mob_count: mob,
            item_count: item,
            reward_choice: 0,
        }
    }

    fn stores() -> mangos_map::WorldStores {
        // Chain: 1001 (kill 2x mob 100) -> 1002 (collect linen).
        // Giver 50 / ender 51 for 1001, giver 51 for 1002, hostile
        // giver 60 for 1003, GO ender 200 for 1002.
        let mut q1001 = quest(1001, "Boar Patrol");
        q1001.req_creature_or_go_ids = [100, 0, 0, 0];
        q1001.req_creature_or_go_counts = [2, 0, 0, 0];
        q1001.next_quest_in_chain = 1002;
        q1001.rew_xp = 250;
        let mut q1002 = quest(1002, "Linen Charm");
        q1002.prev_quest_id = 1001;
        q1002.req_item_ids = [2589, 0, 0, 0];
        q1002.req_item_counts = [1, 0, 0, 0];
        q1002.rew_xp = 100;
        let hostile_quest = quest(1003, "Hostile Errand");
        let templates = QuestTemplates::from_entries([q1001, q1002, hostile_quest]);
        let relations = QuestRelations::from_maps_for_tests(
            vec![(50, vec![1001]), (51, vec![1002]), (60, vec![1003])],
            vec![(51, vec![1001])],
            vec![],
            vec![(200, vec![1002])],
        );
        let mut creatures = Vec::new();
        // Same entry on another map: never an in-zone position.
        let mut off_map = CreatureSpawn::default();
        off_map.creature_id[0] = 100;
        off_map.position = WorldLocation {
            map_id: 1,
            x: -8940.0,
            y: -120.0,
            z: 0.0,
            o: 0.0,
        };
        creatures.push((7005, off_map));
        let mut add_creature = |guid: u32, entry: u32, x: f32, y: f32| {
            let mut spawn = CreatureSpawn::default();
            spawn.creature_id[0] = entry;
            spawn.position = spawn_at(x, y);
            creatures.push((guid, spawn));
        };
        add_creature(7001, 100, -8940.0, -120.0);
        add_creature(7002, 50, -8948.0, -131.0);
        add_creature(7003, 51, -8945.0, -130.0);
        add_creature(7004, 60, -8940.0, -125.0);
        let mut spawns = SpawnData::from_creatures_for_tests(creatures);
        let board = GameObjectSpawn {
            id: 200,
            position: spawn_at(-8955.0, -140.0),
            ..Default::default()
        };
        spawns.insert_gameobject_for_tests(8001, board);
        let mut stores = mangos_map::WorldStores::empty();
        stores.quest_templates = templates;
        stores.quest_relations = relations;
        stores.world_map_areas = areas();
        stores.spawns = spawns;
        stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
            creature(50, "Marshal McBride", FRIENDLY_TPL),
            creature(51, "Deputy Rainer", FRIENDLY_TPL),
            creature(60, "Gnoll Ruffian", HOSTILE_TPL),
            creature(100, "Stonetusk Boar", HOSTILE_TPL),
        ]);
        stores.gameobject_templates =
            GameObjectTemplates::from_entries_for_tests(vec![GameObjectInfo {
                id: 200,
                name: "Town Notice Board".to_string(),
                faction: 0,
                ..Default::default()
            }]);
        let mut factions = FactionStore::default();
        factions.set_templates([
            faction_tpl(PLAYER_TPL, 0x1, 0),
            faction_tpl(FRIENDLY_TPL, 0x2, 0),
            faction_tpl(HOSTILE_TPL, 0x4, 0x1),
        ]);
        stores.factions = factions;
        stores
    }

    fn infos() -> PlayerInfos {
        PlayerInfos::from_maps_for_tests(
            60,
            HashMap::from([(
                (1, 1),
                PlayerCreateInfo {
                    map_id: 0,
                    area_id: ZONE,
                    position_x: -8949.95,
                    position_y: -132.493,
                    position_z: 83.5312,
                    orientation: 1.5,
                    display_id_m: 49,
                    display_id_f: 50,
                },
            )]),
            HashMap::from([(
                1,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 20,
                        basemana: 0,
                    };
                    60
                ],
            )]),
            HashMap::from([((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
            vec![400; 61],
        )
    }

    fn race() -> RaceDbc {
        RaceDbc {
            faction_id: PLAYER_TPL,
            model_m: 49,
            model_f: 50,
            team_id: 7,
            res_sickness_spell_id: 0,
        }
    }

    #[allow(clippy::too_many_lines)] // full CharacterRow test literal
    fn player_with_log(
        infos: &PlayerInfos,
        race: &RaceDbc,
        templates: &QuestTemplates,
        rows: Vec<QuestStatusRow>,
    ) -> Player {
        let load = CharacterLoad {
            row: CharacterRow {
                guid: 7,
                account: 42,
                name: "Questtest".into(),
                race: 1,
                class: 1,
                gender: 0,
                level: 12,
                xp: 0,
                money: 100,
                skin: 1,
                face: 2,
                hair_style: 3,
                hair_color: 4,
                facial_hair: 5,
                bank_bag_slots: 0,
                character_flags: 0,
                position_x: -8949.95,
                position_y: -132.493,
                position_z: 83.5312,
                map: 0,
                orientation: 1.5,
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
                power1: 0,
                power2: 0,
                power3: 0,
                power4: 0,
                power5: 0,
                explored_zones: String::new(),
                ammo_id: 0,
                action_bars: 0,
                world_phase_mask: 1,
                create_time: 0,
                instance: 0,
                zone: 0,
            },
            quest_status: rows,
            group_id: None,
            bound_instances: Vec::new(),
            auras: Vec::new(),
            spells: Vec::new(),
            honor_cp: Vec::new(),
            reputation: Vec::new(),
            inventory: Vec::new(),
            item_loot: Vec::new(),
            actions: Vec::new(),
            social: Vec::new(),
            homebind: None,
            spell_cooldowns: Vec::new(),
            guild: None,
            bg_data: None,
            account_data: Vec::new(),
            skills: Vec::new(),
            mails: Vec::new(),
            mailed_items: Vec::new(),
            forgotten_skills: Vec::new(),
            pets: Vec::new(),
        };
        let inputs = MaterializeInputs {
            infos,
            race: Some(race),
            power_type: 1,
            display_scale: 1.0,
            model: None,
            saved_map_known: true,
            saved_map_is_instance: false,
            max_money: 100_000,
            now_unix: 0,
            skills: None,
            item_prototypes: None,
            quest_templates: Some(templates),
            taxi: None,
            rest_rates: RestRates::default(),
        };
        Player::materialize(load, &inputs).expect("materialize")
    }

    fn index_of(stores: &mangos_map::WorldStores) -> WnlSpawnIndex {
        WnlSpawnIndex::build(&stores.spawns)
    }

    #[test]
    fn cp_obj_pin_at_mob_centroid() {
        let stores = stores();
        let infos = infos();
        let race = race();
        let player = player_with_log(
            &infos,
            &race,
            &stores.quest_templates,
            vec![quest_row(1001, 3, [0, 0, 0, 0], [0, 0, 0, 0])],
        );
        let index = index_of(&stores);
        let pins = cp_pins_for(&player, &stores, &index, ZONE);
        assert_eq!(pins.len(), 1);
        let pin = &pins[0];
        assert_eq!(pin.quest_id, 1001);
        assert_eq!(pin.kind, codec::CpKind::Obj);
        assert_eq!(pin.targets, vec![('m', 100)]);
        assert_eq!(pin.title.as_deref(), Some("Boar Patrol"));
        let (ex, ey) = areas().world_to_zone(ZONE, -8940.0, -120.0).expect("zone");
        assert!((pin.x - ex).abs() < 1e-4 && (pin.y - ey).abs() < 1e-4);
        // Off-map spawns never leak in: exactly the one map-0 spawn.
        assert_eq!(zone_positions(&index, &areas(), 100, false, ZONE).len(), 1);
    }

    #[test]
    fn cp_done_slot_and_turnin() {
        let stores = stores();
        let infos = infos();
        let race = race();
        // Kill objective fulfilled: no OBJ pin.
        let player = player_with_log(
            &infos,
            &race,
            &stores.quest_templates,
            vec![quest_row(1001, 3, [2, 0, 0, 0], [0, 0, 0, 0])],
        );
        let index = index_of(&stores);
        assert!(cp_pins_for(&player, &stores, &index, ZONE).is_empty());
        // Complete: TURNIN at the ender centroid, no targets.
        let player = player_with_log(
            &infos,
            &race,
            &stores.quest_templates,
            vec![quest_row(1001, 1, [2, 0, 0, 0], [0, 0, 0, 0])],
        );
        let pins = cp_pins_for(&player, &stores, &index, ZONE);
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].kind, codec::CpKind::TurnIn);
        assert!(pins[0].targets.is_empty());
        let (ex, ey) = areas().world_to_zone(ZONE, -8945.0, -130.0).expect("zone");
        assert!((pins[0].x - ex).abs() < 1e-4 && (pins[0].y - ey).abs() < 1e-4);
    }

    #[test]
    fn cp_item_objective_without_spawn_produces_no_pin() {
        let stores = stores();
        let infos = infos();
        let race = race();
        // 1002 is an item objective with no creature target: no
        // position is known, so no CP record (design §7.1).
        let player = player_with_log(
            &infos,
            &race,
            &stores.quest_templates,
            vec![quest_row(1002, 3, [0, 0, 0, 0], [0, 0, 0, 0])],
        );
        let index = index_of(&stores);
        assert!(cp_pins_for(&player, &stores, &index, ZONE).is_empty());
    }

    #[test]
    fn qz_lists_available_hides_gated_and_hostile() {
        let stores = stores();
        let infos = infos();
        let race = race();
        let player = player_with_log(&infos, &race, &stores.quest_templates, Vec::new());
        let index = index_of(&stores);
        let records = qz_records_for(&player, &stores, &index, &HashSet::new(), ZONE);
        // 1001 available from the friendly giver; 1002 hidden behind
        // its prequest, 1003 hidden behind its hostile giver.
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].quest_id, 1001);
        assert_eq!(records[0].giver, "Marshal McBride");
        assert_eq!(records[0].title, "Boar Patrol");
        assert_eq!((records[0].level, records[0].min_level), (5, 1));
    }

    #[test]
    fn qz_after_reward_unlocks_chain() {
        let stores = stores();
        let infos = infos();
        let race = race();
        // 1001 rewarded (reward Choice text? no): prequest satisfied,
        // 1002 (collect, giver 51) now lists.
        let mut rewarded = quest_row(1001, 1, [2, 0, 0, 0], [0, 0, 0, 0]);
        rewarded.rewarded = 1;
        let player = player_with_log(&infos, &race, &stores.quest_templates, vec![rewarded]);
        let index = index_of(&stores);
        let records = qz_records_for(&player, &stores, &index, &HashSet::new(), ZONE);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].quest_id, 1002);
        assert_eq!(records[0].giver, "Deputy Rainer");
    }

    #[test]
    fn qm_chain_xp_and_turnin() {
        let stores = stores();
        let infos = infos();
        let race = race();
        let player = player_with_log(
            &infos,
            &race,
            &stores.quest_templates,
            vec![
                quest_row(1001, 3, [0, 0, 0, 0], [0, 0, 0, 0]),
                quest_row(1002, 3, [0, 0, 0, 0], [0, 0, 0, 0]),
            ],
        );
        let index = index_of(&stores);
        let records = qm_records_for(&player, &stores, &index, ZONE, 1.0);
        assert_eq!(records.len(), 2);
        // 1001 opens the two-chain; level-12 XP is the 0.6 band.
        assert_eq!(
            (
                records[0].quest_id,
                records[0].chain_pos,
                records[0].chain_len
            ),
            (1001, 1, 2)
        );
        assert_eq!(records[0].xp, 150);
        let turn_in = records[0].turn_in.as_ref().expect("turn-in");
        assert_eq!(turn_in.zone_id, Some(ZONE));
        assert_eq!(turn_in.npc, "Deputy Rainer");
        let (ex, ey) = areas().world_to_zone(ZONE, -8945.0, -130.0).expect("zone");
        assert!((turn_in.x.expect("x") - ex).abs() < 1e-4);
        assert!((turn_in.y.expect("y") - ey).abs() < 1e-4);
        // 1002 closes the chain; its ender is a gameobject.
        assert_eq!(
            (
                records[1].quest_id,
                records[1].chain_pos,
                records[1].chain_len
            ),
            (1002, 2, 2)
        );
        let turn_in = records[1].turn_in.as_ref().expect("turn-in");
        assert_eq!(turn_in.npc, "Town Notice Board");
        assert_eq!(turn_in.zone_id, Some(ZONE));
    }

    #[test]
    fn chain_links_degrade_to_single() {
        let templates = QuestTemplates::from_entries([quest(7, "Lonely")]);
        assert_eq!(chain_pos_len(&templates, 7), (1, 1));
        assert_eq!(chain_pos_len(&templates, 999), (1, 1));
    }

    #[test]
    fn turn_in_unknown_quest_is_none() {
        let stores = stores();
        let index = index_of(&stores);
        assert!(turn_in_for(&stores, &index, 9999, ZONE).is_none());
    }
}
