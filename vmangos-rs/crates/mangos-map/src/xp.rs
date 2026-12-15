//! Kill XP: the XP formulas and the at-kill reward distribution for
//! solo and group kills (XP arms only — honor scalars stay
//! stored-verbatim and reputation-on-kill runs through `reputation.rs`).
//!
//! Recorded gaps, all in currently-unmodeled systems: the
//! damage-origin XP modifier is 1.0 (damage origin untracked), the
//! no-kill-reward state is never set, temp summons stand in for
//! spell-created units, pet XP waits for the pet runtime, and the reward
//! goes to the killing-blow player (only loot uses the tap).

use mangos_entities::player::XpGainOutcome;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::buffer::PacketWriter;
use mangos_protocol::opcode_table::opcode_id;
use mangos_protocol::update_field_table::offsets;
use mangos_protocol::world::WorldPacket;

use mangos_world_data::creature_template::CreatureInfo;

use crate::map::{Map, MapEvent};

/// `CREATURE_TYPE_CRITTER`.
const CREATURE_TYPE_CRITTER: u32 = 8;
/// `CREATURE_TYPE_NOT_SPECIFIED`.
const CREATURE_TYPE_NOT_SPECIFIED: u32 = 10;
/// `CREATURE_TYPE_TOTEM`.
const CREATURE_TYPE_TOTEM: u32 = 11;
/// `CREATURE_ELITE_NORMAL` / `CREATURE_ELITE_RARE`
///.
const RANK_NORMAL: u32 = 0;
const RANK_WORLDBOSS: u32 = 3;
const RANK_RARE: u32 = 4;
/// `CREATURE_STATIC_FLAG_NO_XP`.
const STATIC_FLAG_NO_XP: u32 = 0x0000_0002;
/// `CREATURE_STATIC_FLAG_CORPSE_RAID`
///.
const STATIC_FLAG_CORPSE_RAID: u32 = 0x0000_1000;
/// `PLAYER_FLAGS_GHOST` (released body).
const PLAYER_FLAGS_GHOST: u32 = 0x0000_0010;
/// `QUEST_STATUS_INCOMPLETE`.
const QUEST_STATUS_INCOMPLETE: i32 = 3;
/// `QUEST_SPECIAL_FLAG_EXPLORATION_OR_EVENT` (0x002, DB-set;
/// `QuestDef.h:174`).
const QUEST_SPECIAL_FLAG_EXPLORATION_OR_EVENT: u32 = 0x002;

/// `GetGrayLevel`.
#[must_use]
pub fn gray_level(pl_level: u32) -> u32 {
    if pl_level <= 5 {
        0
    } else if pl_level <= 39 {
        pl_level - 5 - pl_level / 10
    } else {
        pl_level - 1 - pl_level / 5
    }
}

/// `GetZeroDifference`.
#[must_use]
pub fn zero_difference(pl_level: u32) -> u32 {
    match pl_level {
        0..8 => 5,
        8..10 => 6,
        10..12 => 7,
        12..16 => 8,
        16..20 => 9,
        20..30 => 11,
        30..40 => 12,
        40..45 => 13,
        45..50 => 14,
        50..55 => 15,
        55..60 => 16,
        _ => 17,
    }
}

/// `BaseGainLevelFactor`.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn base_gain_level_factor(pl_level: u32, victim_level: u32) -> f32 {
    if victim_level >= pl_level {
        let diff = (victim_level - pl_level).min(4);
        1.0 + 0.05 * diff as f32
    } else if victim_level > gray_level(pl_level) {
        let zd = zero_difference(pl_level);
        (zd + victim_level - pl_level) as f32 / zd as f32
    } else {
        0.0
    }
}

/// `BaseGain`.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn base_gain(owner_level: u32, unit_level: u32, mob_level: u32) -> f32 {
    ((owner_level * 5) as f32 + 45.0) * base_gain_level_factor(unit_level, mob_level)
}

/// `xp_in_group_rate` (the raid flag is unused in
/// the formula).
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn xp_in_group_rate(count: u32) -> f32 {
    match count {
        0..=2 => 1.0,
        3 => 1.166,
        4 => 1.3,
        5 => 1.4,
        _ => (1.0 - count as f32 * 0.05).max(0.01),
    }
}

/// `IsElite` for a non-pet victim.
fn is_elite(info: &CreatureInfo) -> bool {
    info.rank != RANK_NORMAL && info.rank != RANK_RARE
}

/// `Gain` for a player gainer (pet gainers join
/// the pet runtime): 0 for gray/no-XP victims.
///
/// `victim_is_pet` is the runtime `IsPet` condition
/// (`Map::is_pet` at the call sites): pet victims scale
/// by 0.75 after the elite step, in C++ order.
#[must_use]
pub fn creature_xp_gain(
    gainer_level: u32,
    mob_level: u32,
    info: &CreatureInfo,
    created_by_spell: bool,
    non_raid_dungeon: bool,
    victim_is_pet: bool,
    rates: crate::map::XpRates,
) -> u32 {
    if created_by_spell
        && (info.creature_type == CREATURE_TYPE_CRITTER
            || info.creature_type == CREATURE_TYPE_NOT_SPECIFIED
            || info.creature_type == CREATURE_TYPE_TOTEM
            || info.health_multiplier <= 0.1)
    {
        return 0;
    }
    if info.static_flags1 & STATIC_FLAG_NO_XP != 0 {
        return 0;
    }
    let mut xp_gain = base_gain(gainer_level, gainer_level, mob_level);
    if xp_gain == 0.0 {
        return 0;
    }
    if is_elite(info) {
        xp_gain *= if non_raid_dungeon { 2.5 } else { 2.0 };
        xp_gain *= rates.kill_elite;
    }
    // Victim-`IsPet` 0.75 (`Formulas.h:165-166`), after the
    // elite step and before the multipliers, in C++ order.
    if victim_is_pet {
        xp_gain *= 0.75;
    }
    xp_gain *= info.xp_multiplier;
    xp_gain *= rates.kill;
    // `std::nearbyint`: round half to even.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        xp_gain.round_ties_even() as u32
    }
}

/// The discovery XP of `CheckAreaExploreAndOutdoor`
///, with the two `GetBaseXP`
/// reads taken as arguments.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss
)]
pub fn exploration_xp(
    level: u32,
    area_level: i32,
    base_at_area: u32,
    base_at_plus5: u32,
    rate: f32,
) -> u32 {
    let diff = level as i32 - area_level;
    if diff < -5 {
        (base_at_plus5 as f32 * rate) as u32
    } else if diff > 5 {
        let percent = (100 - ((diff - 5) * 5)).clamp(0, 100);
        ((base_at_area * percent as u32 / 100) as f32 * rate) as u32
    } else {
        (base_at_area as f32 * rate) as u32
    }
}

fn build_exploration_experience(area: u32, xp: u32) -> WorldPacket {
    let mut writer = PacketWriter::new();
    writer.write_u32_le(area);
    writer.write_u32_le(xp);
    let mut packet = WorldPacket::new(opcode_id::SMSG_EXPLORATION_EXPERIENCE);
    packet.take_writer(writer);
    packet
}

fn build_log_xpgain(victim: Option<ObjectGuid>, outcome: &XpGainOutcome) -> WorldPacket {
    let mut writer = PacketWriter::new();
    writer.write_u64_le(victim.map_or(0, ObjectGuid::raw));
    writer.write_u32_le(outcome.given_xp + outcome.rest_xp);
    writer.write_u8(u8::from(victim.is_none()));
    if victim.is_some() {
        writer.write_u32_le(outcome.given_xp);
        writer.write_f32_le(1.0);
    }
    let mut packet = WorldPacket::new(opcode_id::SMSG_LOG_XPGAIN);
    packet.take_writer(writer);
    packet
}

fn build_levelup_info(info: &mangos_entities::player::LevelUpInfo) -> WorldPacket {
    let mut writer = PacketWriter::new();
    writer.write_u32_le(info.level);
    writer.write_u32_le(info.health_gain);
    writer.write_u32_le(info.mana_gain);
    for _ in 0..4 {
        writer.write_u32_le(0);
    }
    for gain in info.stat_gains {
        #[allow(clippy::cast_sign_loss)]
        writer.write_u32_le(gain as u32);
    }
    let mut packet = WorldPacket::new(opcode_id::SMSG_LEVELUP_INFO);
    packet.take_writer(writer);
    packet
}

impl Map {
    /// Queue the `GiveXP` packets for one outcome
    /// (log first, then level-ups, as the sends).
    pub(crate) fn emit_xp_outcome(
        &mut self,
        to: ObjectGuid,
        victim: Option<ObjectGuid>,
        outcome: &XpGainOutcome,
    ) {
        self.events.push(MapEvent::Packet {
            to,
            packet: build_log_xpgain(victim, outcome),
        });
        for info in &outcome.level_ups {
            self.events.push(MapEvent::Packet {
                to,
                packet: build_levelup_info(info),
            });
            self.events.push(MapEvent::PlayerLeveled {
                player: to,
                new_level: info.level,
            });
            // Pet level sync (`Player.cpp:3250-3251`): every
            // map-layer level-up funnels through here.
            self.synchronize_pet_level_with_owner(to);
        }
    }

    /// `IsAtGroupRewardDistance` via `IsWithinLootXPDist`
    /// (2D, strict): the center distance must fall below
    /// the band plus both bounding radii (`IsWithinDist`
    /// default `SizeFactor::BoundingRadius`,
    /// `Object.cpp:1613`). A missing member position reads
    /// out of band; a missing victim position reads the
    /// origin (both preserved from the `Position` form).
    pub(crate) fn at_group_reward_distance(
        &self,
        member: ObjectGuid,
        victim: ObjectGuid,
        victim_info: &CreatureInfo,
    ) -> bool {
        let map_entry = self.stores.maps.get(self.map_id);
        if let Some(entry) = map_entry
            && entry.instanceable()
            && (entry.is_raid() || victim_info.static_flags1 & STATIC_FLAG_CORPSE_RAID != 0)
        {
            return true;
        }
        let mut dist = self.config.max_group_xp_distance;
        if victim_info.rank == RANK_WORLDBOSS {
            dist += 150.0;
        }
        let Some(member_pos) = self.unit_position(member) else {
            return false;
        };
        let victim_pos = self.unit_position(victim).unwrap_or_default();
        let bound = dist + self.bounding_radius_of(member) + self.bounding_radius_of(victim);
        let dx = member_pos.x - victim_pos.x;
        let dy = member_pos.y - victim_pos.y;
        dx * dx + dy * dy < bound * bound
    }

    /// The XP arm of `RewardSinglePlayerAtKill` /
    /// `RewardGroupAtKill`, from `kill_unit` for
    /// creature victims with a player(-owned) killer.
    pub(crate) fn reward_kill_xp(&mut self, victim: ObjectGuid, killer: Option<ObjectGuid>) {
        let Some(killer) = killer else {
            return;
        };
        // PvP victims (player-owned creatures) grant no
        // XP in either path.
        if self
            .summons
            .get(&victim)
            .is_some_and(|st| st.summoner.is_player())
            || self
                .pet_owner(victim)
                .is_some_and(mangos_guid::ObjectGuid::is_player)
        {
            return;
        }
        // `GetCharmerOrOwnerPlayerOrPlayerItself` over
        // the modeled owner chain (direct summoner).
        let reward_player = if killer.is_player() && self.players.contains_key(&killer) {
            killer
        } else if let Some(summoner) = self
            .summons
            .get(&killer)
            .map(|st| st.summoner)
            .filter(|g| g.is_player() && self.players.contains_key(g))
        {
            summoner
        } else if let Some(owner) = self
            .pet_owner(killer)
            .filter(|g| g.is_player() && self.players.contains_key(g))
        {
            owner
        } else {
            return;
        };
        let Some((mob_level, info)) = self
            .creatures
            .get(&victim)
            .map(|c| (c.unit.level(), c.info.clone()))
        else {
            return;
        };
        let created_by_spell = self.summons.contains_key(&victim);
        let non_raid_dungeon = self
            .stores
            .maps
            .get(self.map_id)
            .is_some_and(mangos_world_data::map_template::MapEntry::is_non_raid_dungeon);
        let group_id = self
            .players
            .get(&reward_player)
            .and_then(|e| e.player.group_id);
        let Some(group_id) = group_id else {
            // Solo: `RewardSinglePlayerAtKill`.
            let level = self.players[&reward_player].player.unit.level();
            let xp = creature_xp_gain(
                level,
                mob_level,
                &info,
                created_by_spell,
                non_raid_dungeon,
                self.is_pet(victim),
                self.config.xp_rates,
            );
            // `RewardHonor` precedes XP in
            // `RewardSinglePlayerAtKill`.
            self.reward_honor_creature(reward_player, victim);
            self.grant_kill_xp(reward_player, victim, xp);
            // Pet XP only when the mob is not grey to
            // the owner (`RewardSinglePlayerAtKill`).
            if xp > 0
                && let Some(pet) = self.pet_of(reward_player)
            {
                let pet_xp = creature_xp_gain(
                    self.unit_level(pet),
                    mob_level,
                    &info,
                    created_by_spell,
                    non_raid_dungeon,
                    self.is_pet(victim),
                    self.config.xp_rates,
                );
                self.give_pet_xp(pet, pet_xp);
            }
            return;
        };
        self.reward_group_kill_xp(
            victim,
            mob_level,
            &info,
            group_id,
            created_by_spell,
            non_raid_dungeon,
        );
    }

    /// `RewardGroupAtKill`'s XP arm with
    /// `GetDataForXPAtKill` over the same-map members
    /// (the iterates the whole group; cross-map
    /// members fail its distance test).
    fn reward_group_kill_xp(
        &mut self,
        victim: ObjectGuid,
        mob_level: u32,
        info: &CreatureInfo,
        group_id: u32,
        created_by_spell: bool,
        non_raid_dungeon: bool,
    ) {
        let mut count: u32 = 0;
        let mut sum_level: u32 = 0;
        let mut member_with_max: Option<(ObjectGuid, u32)> = None;
        let mut not_gray_with_max: Option<(ObjectGuid, u32)> = None;
        let mut members: Vec<ObjectGuid> = Vec::new();
        for (guid, entry) in &self.players {
            if entry.player.group_id != Some(group_id) || !entry.player.unit.is_alive() {
                continue;
            }
            if !self.at_group_reward_distance(*guid, victim, info) {
                continue;
            }
            count += 1;
            members.push(*guid);
            let level = entry.player.unit.level();
            sum_level += level;
            if member_with_max.is_none_or(|(_, l)| l < level) {
                member_with_max = Some((*guid, level));
            }
            if mob_level > gray_level(level) && not_gray_with_max.is_none_or(|(_, l)| l < level) {
                not_gray_with_max = Some((*guid, level));
            }
        }
        // Honor arm of `RewardGroupAtKill_helper`:
        // every alive in-distance member is
        // rewarded honor (the XP gray-level skips
        // below do not apply), and it runs even
        // when no member is not-gray.
        for guid in &members {
            self.reward_honor_creature(*guid, victim);
        }
        let (Some((max_guid, _)), Some((not_gray_guid, not_gray_level))) =
            (member_with_max, not_gray_with_max)
        else {
            return;
        };
        let xp = creature_xp_gain(
            not_gray_level,
            mob_level,
            info,
            created_by_spell,
            non_raid_dungeon,
            self.is_pet(victim),
            self.config.xp_rates,
        );
        let group_rate = xp_in_group_rate(count);
        for guid in members {
            let level = self.players[&guid].player.unit.level();
            if level > not_gray_level {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let rate = group_rate * level as f32 / sum_level as f32;
            #[allow(clippy::cast_precision_loss)]
            let member_xp = if max_guid == not_gray_guid {
                xp as f32 * rate
            } else {
                xp as f32 * rate / 2.0 + 1.0
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let member_xp = member_xp as u32;
            self.grant_kill_xp(guid, victim, member_xp);
            // Group pet XP: same share as the owner
            // when the pet is not above the not-gray
            // max level (`RewardGroupAtKill_helper`).
            if let Some(pet) = self.pet_of(guid)
                && self.unit_level(pet) <= not_gray_level
            {
                self.give_pet_xp(pet, member_xp);
            }
        }
    }

    fn grant_kill_xp(&mut self, player: ObjectGuid, victim: ObjectGuid, xp: u32) {
        let infos = &self.stores.player_infos;
        let items = Some(&self.stores.item_prototypes);
        let skills = Some(&self.stores.skills);
        let outcome = {
            let Some(entry) = self.players.get_mut(&player) else {
                return;
            };
            entry.player.give_xp(xp, true, infos, items, skills)
        };
        if let Some(outcome) = outcome {
            self.emit_xp_outcome(player, Some(victim), &outcome);
        }
    }

    /// Quest kill credit (`KilledMonsterCredit`
    /// distribution match the XP recipient set; the
    /// raid-group gate lives in the shared credit
    /// tail, kill arm only).
    pub(crate) fn quest_kill_credit(&mut self, victim: ObjectGuid, killer: Option<ObjectGuid>) {
        let Some(killer) = killer else {
            return;
        };
        let reward_player = if killer.is_player() && self.players.contains_key(&killer) {
            killer
        } else if let Some(summoner) = self
            .summons
            .get(&killer)
            .map(|st| st.summoner)
            .filter(|g| g.is_player() && self.players.contains_key(g))
        {
            summoner
        } else if let Some(owner) = self
            .pet_owner(killer)
            .filter(|g| g.is_player() && self.players.contains_key(g))
        {
            owner
        } else {
            return;
        };
        let Some((entry, info)) = self
            .creatures
            .get(&victim)
            .map(|c| (c.original_entry, c.info.clone()))
        else {
            return;
        };
        if entry == 0 {
            return;
        }
        // Recipients: solo killer, or same-group
        // members at group reward distance.
        let group_id = self
            .players
            .get(&reward_player)
            .and_then(|e| e.player.group_id);
        let recipients: Vec<ObjectGuid> = match group_id {
            None => vec![reward_player],
            Some(group_id) => self
                .players
                .iter()
                .filter(|(guid, e)| {
                    e.player.group_id == Some(group_id)
                        && e.player.unit.is_alive()
                        && self.at_group_reward_distance(**guid, victim, &info)
                })
                .map(|(guid, _)| *guid)
                .collect(),
        };
        for recipient in recipients {
            self.quest_kill_credit_one(recipient, victim, entry);
        }
    }

    /// Raid-group membership for the kill-credit
    /// gate: reads the actor-mirrored raid flag
    /// (F4 populates it alongside `group_id`).
    fn player_in_raid(&self, player_guid: ObjectGuid) -> bool {
        self.players
            .get(&player_guid)
            .is_some_and(|e| e.player.group_is_raid)
    }

    /// One player's `KilledMonsterCredit` body.
    pub(crate) fn quest_kill_credit_one(
        &mut self,
        player_guid: ObjectGuid,
        victim: ObjectGuid,
        entry: u32,
    ) {
        self.credit_creature_or_go(player_guid, victim, entry, false);
    }

    /// Shared `KilledMonsterCredit` / `TalkedToCreature`
    /// increment: the capped counter, slot-counter write,
    /// `SMSG_QUESTUPDATE_ADD_KILL` (`SendQuestUpdateAddCreatureOrGo`),
    /// and the `CanCompleteQuest` / `CompleteQuest` tail.
    /// `exclude_exploration` adds the `TalkedToCreature`
    /// quest-level gate (exploration/event quests never
    /// advance on talk; kill credit has no such gate).
    pub(crate) fn credit_creature_or_go(
        &mut self,
        player_guid: ObjectGuid,
        guid: ObjectGuid,
        entry: u32,
        exclude_exploration: bool,
    ) {
        use mangos_protocol::buffer::PacketWriter;
        // Raid-group gate (`Player.cpp:13921`), kill arm only.
        let in_blocked_raid = !exclude_exploration && self.player_in_raid(player_guid);
        // Snapshot candidate quests first (borrow
        // discipline against the stores).
        let candidates: Vec<u32> = {
            let Some(entry_rec) = self.players.get(&player_guid) else {
                return;
            };
            entry_rec
                .player
                .deferred
                .quest_status
                .iter()
                .filter(|r| r.status == QUEST_STATUS_INCOMPLETE)
                .map(|r| r.quest)
                .collect()
        };
        for quest_id in candidates {
            let Some(q) = self.stores.quest_templates.get(quest_id).cloned() else {
                continue;
            };
            if exclude_exploration
                && (q.special_flags & QUEST_SPECIAL_FLAG_EXPLORATION_OR_EVENT != 0
                    || q.req_creature_or_go_ids.iter().all(|id| *id == 0))
            {
                continue;
            }
            if in_blocked_raid && !q.is_allowed_in_raid() {
                continue;
            }
            for idx in 0..4 {
                if q.req_creature_or_go_ids[idx] <= 0 || q.req_spell_cast[idx] != 0 {
                    continue;
                }
                #[allow(clippy::cast_sign_loss)]
                if q.req_creature_or_go_ids[idx] as u32 != entry {
                    continue;
                }
                let req = q.req_creature_or_go_counts[idx];
                // The increment and its packet run only below the
                // cap; the completion check below runs in both
                // arms (`KilledMonsterCredit` / `TalkedToCreature`
                // tails).
                let (advanced, new_count) = {
                    let Some(entry_rec) = self.players.get_mut(&player_guid) else {
                        return;
                    };
                    let player = &mut entry_rec.player;
                    let Some(row) = player
                        .deferred
                        .quest_status
                        .iter_mut()
                        .find(|r| r.quest == quest_id)
                    else {
                        continue;
                    };
                    if row.mob_count[idx] >= req {
                        (false, row.mob_count[idx])
                    } else {
                        row.mob_count[idx] += 1;
                        let new_count = row.mob_count[idx];
                        if let Some(slot) = player.find_quest_slot(quest_id) {
                            #[allow(clippy::cast_possible_truncation)]
                            player.set_quest_slot_counter(slot, idx as u8, new_count as u8);
                        }
                        (true, new_count)
                    }
                };
                if advanced {
                    let mut writer = PacketWriter::new();
                    writer.write_u32_le(quest_id);
                    writer.write_u32_le(entry);
                    writer.write_u32_le(new_count);
                    writer.write_u32_le(req);
                    writer.write_u64_le(guid.raw());
                    let mut packet = WorldPacket::new(
                        mangos_protocol::opcode_table::opcode_id::SMSG_QUESTUPDATE_ADD_KILL,
                    );
                    packet.take_writer(writer);
                    self.events.push(MapEvent::Packet {
                        to: player_guid,
                        packet,
                    });
                }
                // Completion transition.
                let completed = {
                    let Some(entry_rec) = self.players.get_mut(&player_guid) else {
                        return;
                    };
                    let player = &mut entry_rec.player;
                    player.can_complete_quest(&q) && player.complete_quest(quest_id)
                };
                if completed {
                    let mut writer = PacketWriter::new();
                    writer.write_u32_le(quest_id);
                    let mut packet = WorldPacket::new(
                        mangos_protocol::opcode_table::opcode_id::SMSG_QUESTUPDATE_COMPLETE,
                    );
                    packet.take_writer(writer);
                    self.events.push(MapEvent::Packet {
                        to: player_guid,
                        packet,
                    });
                }
            }
        }
    }

    /// `ItemAddedQuestCheck` notification
    /// tail: run the entity-side capped increment,
    /// emit `SMSG_QUESTUPDATE_ADD_ITEM` in batches
    /// of at most 63 ( `SendQuestUpdateAddItem`)
    /// and `SMSG_QUESTUPDATE_COMPLETE` on the
    /// completion transition. Called after a newly
    /// gained item is present in the live inventory.
    pub fn item_added_quest_check(&mut self, player_guid: ObjectGuid, item_id: u32, count: u32) {
        use mangos_protocol::buffer::PacketWriter;

        let updates = {
            let Some(entry_rec) = self.players.get_mut(&player_guid) else {
                return;
            };
            entry_rec
                .player
                .item_added_quest_check(item_id, count, &self.stores.quest_templates)
        };
        for update in updates {
            if update.notify {
                let mut remaining = update.new_count - update.old_count;
                while remaining > 0 {
                    let batch = remaining.min(63);
                    let mut writer = PacketWriter::new();
                    writer.write_u32_le(update.item_id);
                    writer.write_u32_le(batch);
                    let mut packet = WorldPacket::new(
                        mangos_protocol::opcode_table::opcode_id::SMSG_QUESTUPDATE_ADD_ITEM,
                    );
                    packet.take_writer(writer);
                    self.events.push(MapEvent::Packet {
                        to: player_guid,
                        packet,
                    });
                    remaining -= batch;
                }
            }
            if update.completed {
                let mut writer = PacketWriter::new();
                writer.write_u32_le(update.quest_id);
                let mut packet = WorldPacket::new(
                    mangos_protocol::opcode_table::opcode_id::SMSG_QUESTUPDATE_COMPLETE,
                );
                packet.take_writer(writer);
                self.events.push(MapEvent::Packet {
                    to: player_guid,
                    packet,
                });
            }
        }
    }

    /// `ItemRemovedQuestCheck` notification tail: runs the
    /// entity-side capped decrement plus the
    /// `IncompleteQuest` transition. No packet is emitted
    /// (the oracle sends none). Called from the sell path
    /// with oracle placement: after the source shrink on
    /// the split path, before the detach on the full path.
    pub fn item_removed_quest_check(&mut self, player_guid: ObjectGuid, item_id: u32, count: u32) {
        let Some(entry_rec) = self.players.get_mut(&player_guid) else {
            return;
        };
        entry_rec
            .player
            .item_removed_quest_check(item_id, count, &self.stores.quest_templates);
    }

    /// `FailQuest`:
    /// repeatable untimed quests are removed from
    /// the log, others are marked FAILED in place;
    /// timed quests drop their timer and use the
    /// timer-fail packet. Quest source-item cleanup
    /// on removal is unmodeled (same subset as the
    /// actor abandon handler).
    pub(crate) fn fail_quest(&mut self, player_guid: ObjectGuid, quest_id: u32) {
        /// `QUEST_STATE_FAIL`.
        const QUEST_STATE_FAIL: u8 = 0x02;
        /// `QUEST_STATUS_FAILED`.
        const QUEST_STATUS_FAILED: i32 = 2;
        let Some(template) = self.stores.quest_templates.get(quest_id).cloned() else {
            return;
        };
        let send = |this: &mut Self, opcode: u16| {
            let mut writer = PacketWriter::new();
            writer.write_u32_le(quest_id);
            let mut packet = WorldPacket::new(opcode);
            packet.take_writer(writer);
            this.events.push(MapEvent::Packet {
                to: player_guid,
                packet,
            });
        };
        if template.is_repeatable() && !template.limit_time != 0 {
            send(self, opcode_id::SMSG_QUESTUPDATE_FAILED);
            // `RemoveQuestAtSlot` reduced (actor
            // abandon subset).
            if let Some(entry) = self.players.get_mut(&player_guid) {
                let player = &mut entry.player;
                if let Some(slot) = player.find_quest_slot(quest_id) {
                    player.set_quest_slot(slot, 0, 0);
                }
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
            }
            return;
        }
        let mut timed = false;
        if let Some(entry) = self.players.get_mut(&player_guid) {
            let player = &mut entry.player;
            if let Some(slot) = player.find_quest_slot(quest_id) {
                // `SetQuestSlotTimer(slot, 1)` keeps the
                // quest id word; `set_quest_slot` also
                // zeroes counters, so reapply none (
                // keeps counters; the count word is
                // rebuilt from the row on relog).
                player.set_quest_slot(slot, quest_id, 1);
                player.set_quest_slot_state(slot, QUEST_STATE_FAIL, true);
                player.set_quest_status(quest_id, QUEST_STATUS_FAILED);
            }
            if template.limit_time != 0 {
                timed = true;
                player.quest_timers.remove(&quest_id);
            }
        }
        if timed {
            send(self, opcode_id::SMSG_QUESTUPDATE_FAILEDTIMER);
        } else {
            send(self, opcode_id::SMSG_QUESTUPDATE_FAILED);
        }
    }

    /// `GroupEventFailHappens`
    /// fail the quest for every
    /// group member who has it incomplete, regardless
    /// of distance (solo: just the player).
    pub(crate) fn group_event_fail_happens(&mut self, player_guid: ObjectGuid, quest_id: u32) {
        let members = self.escort_group_members(player_guid);
        for member in members {
            if self
                .players
                .get(&member)
                .is_some_and(|e| e.player.quest_status(quest_id) == 3)
            {
                self.fail_quest(member, quest_id);
            }
        }
    }

    /// `AreaExploredOrEventHappens`:
    /// set the explored/event objective, send the
    /// complete-event packet, and run the completion
    /// transition.
    pub(crate) fn area_explored_or_event_happens(
        &mut self,
        player_guid: ObjectGuid,
        quest_id: u32,
    ) {
        /// `QUEST_STATE_COMPLETE`.
        const QUEST_STATE_COMPLETE: u8 = 0x01;
        if quest_id == 0 {
            return;
        }
        let Some(template) = self.stores.quest_templates.get(quest_id).cloned() else {
            return;
        };
        let (needs_event, completed) = {
            let Some(entry) = self.players.get_mut(&player_guid) else {
                return;
            };
            let player = &mut entry.player;
            let mut needs_event = false;
            if let Some(slot) = player.find_quest_slot(quest_id) {
                let explored = player.quest_row(quest_id).is_some_and(|r| r.explored != 0);
                if !explored {
                    needs_event = true;
                    player.set_quest_slot_state(slot, QUEST_STATE_COMPLETE, true);
                    if let Some(row) = player
                        .deferred
                        .quest_status
                        .iter_mut()
                        .find(|r| r.quest == quest_id)
                    {
                        row.explored = 1;
                    }
                }
            }
            let completed = player.can_complete_quest(&template) && player.complete_quest(quest_id);
            (needs_event, completed)
        };
        if needs_event {
            let mut writer = PacketWriter::new();
            writer.write_u32_le(quest_id);
            let mut packet = WorldPacket::new(opcode_id::SMSG_QUESTUPDATE_COMPLETE);
            packet.take_writer(writer);
            self.events.push(MapEvent::Packet {
                to: player_guid,
                packet,
            });
        }
        // `CompleteQuest` itself sends no extra
        // packet beyond the state change.
        let _ = completed;
    }

    /// `GroupEventHappens`: credit the
    /// event objective to group members at group
    /// reward distance from the event object who are not
    /// ghosts (solo: just the player, no distance
    /// gate in either beyond membership). The band is
    /// `GROUP_XP_DISTANCE` plus both bounding radii
    /// (`IsWithinDist` default
    /// `SizeFactor::BoundingRadius`, `Object.cpp:1613`).
    pub(crate) fn group_event_happens(
        &mut self,
        player_guid: ObjectGuid,
        quest_id: u32,
        event_source: ObjectGuid,
    ) {
        let group_id = self
            .players
            .get(&player_guid)
            .and_then(|e| e.player.group_id);
        if group_id.is_none() {
            self.area_explored_or_event_happens(player_guid, quest_id);
        } else {
            // gates members by
            // `IsAtGroupRewardDistance(eventObject)`
            // (GROUP_XP_DISTANCE around the event
            // object for non-instance content).
            let members = self.escort_group_members(player_guid);
            let group_xp_distance = self.config.max_group_xp_distance;
            let event_pos = self.unit_position(event_source).unwrap_or_default();
            let event_radius = self.bounding_radius_of(event_source);
            for member in members {
                let in_range = self.unit_position(member).is_some_and(|pos| {
                    let dx = pos.x - event_pos.x;
                    let dy = pos.y - event_pos.y;
                    let bound = group_xp_distance + self.bounding_radius_of(member) + event_radius;
                    dx * dx + dy * dy < bound * bound
                });
                let alive = self
                    .players
                    .get(&member)
                    .is_some_and(|e| e.player.unit.is_alive());
                if in_range && alive {
                    self.area_explored_or_event_happens(member, quest_id);
                }
            }
        }
    }

    /// `ScriptCommand_QuestExplored` (`ScriptCommands.cpp:297`):
    /// the player resolves from target first, then source; the
    /// world object is the non-player source first, then the
    /// non-player target. Solo (or `group` clear): the single
    /// player credits when `distance` is 0, there is no world
    /// object, or the player is within `distance` of it —
    /// otherwise the quest fails. Grouped with `group` set:
    /// each member in range credits, the rest fail. Range is
    /// 3D (`IsWithinDistInMap` default); neither arm consults
    /// alive/ghost state.
    pub(crate) fn script_quest_explored(
        &mut self,
        player_guid: ObjectGuid,
        quest_id: u32,
        distance: u32,
        group: bool,
        world_pos: Option<Position>,
    ) {
        let grouped = group
            && self
                .players
                .get(&player_guid)
                .is_some_and(|e| e.player.group_id.is_some());
        if !grouped {
            if Self::within_explored_distance(self.unit_position(player_guid), world_pos, distance)
            {
                self.area_explored_or_event_happens(player_guid, quest_id);
            } else {
                self.fail_quest(player_guid, quest_id);
            }
            return;
        }
        let members = self.escort_group_members(player_guid);
        for member in members {
            if Self::within_explored_distance(self.unit_position(member), world_pos, distance) {
                self.area_explored_or_event_happens(member, quest_id);
            } else {
                self.fail_quest(member, quest_id);
            }
        }
    }

    /// `IsWithinDistInMap` default (3D) with the
    /// `QUEST_EXPLORED` zero-distance/no-object pass-through.
    /// Object size factors are unmodeled (sizes untracked),
    /// matching the in-tree distance helpers.
    fn within_explored_distance(
        member_pos: Option<Position>,
        world_pos: Option<Position>,
        distance: u32,
    ) -> bool {
        let Some(wp) = world_pos else {
            return true;
        };
        if distance == 0 {
            return true;
        }
        member_pos
            .is_some_and(|mp| f64::from(crate::visibility::dist3d(mp, wp)) <= f64::from(distance))
    }

    /// `RewardPlayerAndGroupAtEvent` (`Player.cpp:19739`):
    /// solo credit, or one `KilledMonsterCredit` per group
    /// member at group reward distance of the player who is
    /// alive or not a released ghost. The packet guid is empty
    /// (the reward source is the player, never a creature).
    /// Distance is 2D center distance strict under
    /// `GROUP_XP_DISTANCE` plus both bounding radii
    /// (`IsWithinDist(..., false)` default
    /// `SizeFactor::BoundingRadius`, `Object.cpp:1613`);
    /// raid instances credit regardless of distance
    /// (`IsWithinLootXPDist` raid arm — the
    /// worldboss/corpses-raid arms need a creature victim
    /// and do not apply to a player reward source); dead
    /// members count at their corpse when the corpse is in
    /// range (the corpse endpoint reads
    /// `DEFAULT_WORLD_OBJECT_SIZE` — `Corpse` has no
    /// `GetObjectBoundingRadius` override, so the
    /// `WorldObject` base applies).
    pub(crate) fn reward_player_and_group_at_event(
        &mut self,
        player_guid: ObjectGuid,
        creature_entry: u32,
    ) {
        let Some(reward_pos) = self.unit_position(player_guid) else {
            return;
        };
        let grouped = self
            .players
            .get(&player_guid)
            .is_some_and(|e| e.player.group_id.is_some());
        if !grouped {
            self.quest_kill_credit_one(player_guid, ObjectGuid::EMPTY, creature_entry);
            return;
        }
        let raid_wide = self
            .stores
            .maps
            .get(self.map_id)
            .is_some_and(|entry| entry.instanceable() && entry.is_raid());
        let group_xp_distance = self.config.max_group_xp_distance;
        let source_radius = self.bounding_radius_of(player_guid);
        let in_range = |pos: Position, radius: f32| {
            raid_wide || {
                let dx = pos.x - reward_pos.x;
                let dy = pos.y - reward_pos.y;
                let bound = group_xp_distance + radius + source_radius;
                dx * dx + dy * dy < bound * bound
            }
        };
        let members = self.escort_group_members(player_guid);
        for member in members {
            let member_in_range = self
                .unit_position(member)
                .is_some_and(|pos| in_range(pos, self.bounding_radius_of(member)));
            let corpse_in_range = self
                .corpses
                .values()
                .filter(|c| c.owner == member)
                .map(|c| c.world.position())
                .any(|pos| in_range(pos, mangos_entities::unit::DEFAULT_WORLD_OBJECT_SIZE));
            if !(member_in_range || corpse_in_range) {
                continue;
            }
            let creditable = self.players.get(&member).is_some_and(|e| {
                e.player.unit.is_alive()
                    || e.player
                        .unit
                        .world
                        .object
                        .values()
                        .get_u32(offsets::PLAYER_FLAGS)
                        & PLAYER_FLAGS_GHOST
                        == 0
            });
            if creditable {
                self.quest_kill_credit_one(member, ObjectGuid::EMPTY, creature_entry);
            }
        }
    }

    /// `TalkedToCreature` (`Player.cpp:14035`): the gossip-credit
    /// arm of `SCRIPT_COMMAND_QUEST_CREDIT`. GO and spell
    /// objectives are skipped, talk count caps at the required
    /// count, and completion runs per quest — all via the
    /// shared credit tail with the exploration-quest gate on.
    pub(crate) fn talked_to_creature(
        &mut self,
        player_guid: ObjectGuid,
        entry: u32,
        talk_guid: ObjectGuid,
    ) {
        self.credit_creature_or_go(player_guid, talk_guid, entry, true);
    }

    /// Quest reward XP (`GiveXP(xp, nullptr)` from
    /// `RewardQuest`): no rested bonus (the only
    /// applies it with a victim), no victim in the log.
    pub fn reward_quest_xp(&mut self, player: ObjectGuid, xp: u32) {
        let infos = &self.stores.player_infos;
        let items = Some(&self.stores.item_prototypes);
        let skills = Some(&self.stores.skills);
        let outcome = {
            let Some(entry) = self.players.get_mut(&player) else {
                return;
            };
            entry.player.give_xp(xp, false, infos, items, skills)
        };
        if let Some(outcome) = outcome {
            self.emit_xp_outcome(player, None, &outcome);
        }
    }

    /// The discovery arm of `CheckAreaExploreAndOutdoor`
    ///, run on player position change
    /// ( `Movement.RelocationVmapsCheckDelay` defaults
    /// to 0 = immediate). The taxi-flight and cinematic
    /// gates are unreachable (both unmodeled); the
    /// outdoor-spell and tavern-exit arms of the
    /// function are not implemented here.
    pub(crate) fn check_area_explore(&mut self, player: ObjectGuid) {
        let Some((alive, position, level)) = self.players.get(&player).map(|entry| {
            (
                entry.player.unit.is_alive(),
                entry.player.unit.world.position(),
                entry.player.unit.level(),
            )
        }) else {
            return;
        };
        if !alive {
            return;
        }
        let area_flag = self.area_flag_at(position);
        if area_flag == 0xffff {
            return;
        }
        let Some(entry) = self.players.get_mut(&player) else {
            return;
        };
        if entry.player.has_explored_flag(area_flag) {
            return;
        }
        entry.player.set_explored_flag(area_flag);
        let Some(area) = self.stores.areas.by_flag_and_map(area_flag, self.map_id) else {
            return;
        };
        // Anticheat exploration hook (
        // `GetCheatData()->OnExplore(p)`): recorded even
        // when no XP is granted. The actor stores the
        // plain + high-level arms session-side.
        self.events.push(MapEvent::AnticheatExplore {
            player,
            area_level: area.area_level,
            player_level: level,
        });
        let mut xp = 0;
        if area.area_level > 0 && level < self.stores.player_infos.max_player_level() {
            xp = exploration_xp(
                level,
                area.area_level,
                self.stores
                    .exploration_base_xp
                    .base_xp(area.area_level as u32),
                self.stores.exploration_base_xp.base_xp(level + 5),
                self.config.xp_rates.explore,
            );
            let infos = &self.stores.player_infos;
            let items = Some(&self.stores.item_prototypes);
            let skills = Some(&self.stores.skills);
            let outcome = {
                let Some(entry) = self.players.get_mut(&player) else {
                    return;
                };
                entry.player.give_xp(xp, false, infos, items, skills)
            };
            if let Some(outcome) = outcome {
                self.emit_xp_outcome(player, None, &outcome);
            }
        }
        // Sent even when no XP is gained.
        self.events.push(MapEvent::Packet {
            to: player,
            packet: build_exploration_experience(area.id, xp),
        });
    }

    /// `Player::CheckAreaExploreAndOutdoor` tavern arm: a player
    /// resting in a tavern who steps outside the inn trigger box
    /// (and is outdoors — under a WMO roof the rest stands)
    /// drops to `REST_TYPE_NO`. A missing trigger entry also
    /// clears, like the oracle's null-`AreaTriggerEntry` arm.
    /// Called on relocation beside `check_area_explore`. Dead
    /// is gated here; taxi/cinematic have no Rust layer (same
    /// as `check_area_explore`).
    pub(crate) fn check_tavern_exit(&mut self, player: ObjectGuid) {
        use mangos_entities::player::RestType;
        let Some(entry) = self.players.get(&player) else {
            return;
        };
        // Dead players hold their rest (`CheckAreaExploreAndOutdoor`
        // gate; taxi/cinematic gates have no Rust layer yet —
        // `check_area_explore` gates on alive only too).
        if !entry.player.unit.is_alive() {
            return;
        }
        if entry.player.rest_type != RestType::InTavern {
            return;
        }
        let trigger_id = entry.player.inn_trigger_id;
        let position = entry.player.unit.world.position();
        let inside =
            self.stores.area_triggers.get(trigger_id).is_some_and(|at| {
                at.contains(self.map_id, position.x, position.y, position.z, 0.0)
            });
        if inside {
            return;
        }
        if !self.heights.is_outdoors(position.x, position.y, position.z) {
            return;
        }
        let now_ms = u64::from(self.now_ms);
        if let Some(entry) = self.players.get_mut(&player) {
            entry.player.set_rest_type(RestType::No, 0, now_ms);
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn gray_and_zero_difference_tables() {
        assert_eq!(gray_level(5), 0);
        assert_eq!(gray_level(10), 4);
        assert_eq!(gray_level(39), 31);
        assert_eq!(gray_level(60), 47);
        assert_eq!(zero_difference(7), 5);
        assert_eq!(zero_difference(10), 7);
        assert_eq!(zero_difference(59), 16);
        assert_eq!(zero_difference(60), 17);
    }

    #[test]
    fn base_gain_factors() {
        // Same level: (10*5 + 45) * 1.0.
        assert_eq!(base_gain(10, 10, 10), 95.0);
        // +4 levels caps the bonus at 1.2x, +9 same
        // (f32: 95 * 1.2 = 114.00001, as in float).
        assert!((base_gain(10, 10, 14) - 114.0).abs() < 1e-3);
        assert!((base_gain(10, 10, 19) - 114.0).abs() < 1e-3);
        // Green: ZD(10)=7, (7+6-10)/7 = 3/7 of base.
        assert!((base_gain(10, 10, 6) - 95.0 * 3.0 / 7.0).abs() < 1e-4);
        // Gray (level <= gray 4) grants nothing.
        assert_eq!(base_gain(10, 10, 4), 0.0);
    }

    #[test]
    fn group_rates() {
        assert_eq!(xp_in_group_rate(1), 1.0);
        assert_eq!(xp_in_group_rate(3), 1.166);
        assert_eq!(xp_in_group_rate(5), 1.4);
        assert_eq!(xp_in_group_rate(40), 0.01);
    }

    #[test]
    fn kill_rates_apply_in_fork_order() {
        let info = CreatureInfo {
            creature_type: 1,
            xp_multiplier: 1.0,
            health_multiplier: 1.0,
            ..CreatureInfo::default()
        };
        let prod = crate::map::XpRates {
            kill: 1.4,
            kill_elite: 1.0,
            quest: 1.4,
            explore: 1.4,
        };
        // Same level: base 95; production rate -> 133.
        assert_eq!(
            creature_xp_gain(10, 10, &info, false, false, false, prod),
            133
        );
        assert_eq!(
            creature_xp_gain(
                10,
                10,
                &info,
                false,
                false,
                false,
                crate::map::XpRates::default()
            ),
            95
        );
        // Elite (rank 1) outdoors: 95 * 2 * elite_rate,
        // then xp_multiplier, then kill rate.
        let elite = CreatureInfo {
            rank: 1,
            ..info.clone()
        };
        let elite_rates = crate::map::XpRates {
            kill: 1.4,
            kill_elite: 2.0,
            quest: 1.0,
            explore: 1.0,
        };
        assert_eq!(
            creature_xp_gain(10, 10, &elite, false, false, false, elite_rates),
            532
        );
        // In a non-raid dungeon the elite factor is 2.5.
        assert_eq!(
            creature_xp_gain(10, 10, &elite, false, true, false, elite_rates),
            665
        );
    }

    #[test]
    fn victim_pet_factor_applies_only_for_pets() {
        let info = CreatureInfo {
            creature_type: 1,
            xp_multiplier: 1.0,
            health_multiplier: 1.0,
            ..CreatureInfo::default()
        };
        let rates = crate::map::XpRates::default();
        // Non-pet baseline: bare base gain 95.
        assert_eq!(
            creature_xp_gain(10, 10, &info, false, false, false, rates),
            95
        );
        // Pet victim in C++ order: 95 * 0.75 = 71.25 -> 71.
        assert_eq!(
            creature_xp_gain(10, 10, &info, false, false, true, rates),
            71
        );
    }

    #[test]
    fn exploration_xp_branches() {
        // In band (|diff| <= 5): BaseXP(area) * rate.
        assert_eq!(exploration_xp(20, 18, 100, 999, 1.4), 140);
        assert_eq!(exploration_xp(20, 25, 100, 999, 1.0), 100);
        // diff < -5: BaseXP(level + 5) * rate.
        assert_eq!(exploration_xp(20, 26, 100, 160, 1.4), 224);
        // diff > 5: (100 - (diff-5)*5)% of BaseXP(area),
        // integer math before the rate multiply.
        assert_eq!(exploration_xp(26, 20, 100, 999, 1.0), 95);
        assert_eq!(exploration_xp(35, 20, 110, 999, 1.4), 77);
        // diff >= 25 clamps to 0%.
        assert_eq!(exploration_xp(45, 20, 110, 999, 1.4), 0);
        assert_eq!(exploration_xp(60, 20, 110, 999, 1.4), 0);
    }
}
