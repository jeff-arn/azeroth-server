//! Creature-group (formation) membership state.
//!
//! Ports the group *model* of `CreatureGroups.h` / `CreatureGroups.cpp`
//! (group creation, join, leave, disband, member enumeration, and the
//! death-inform dispatch): the D22 formation-subsystem follow-up. The
//! option flags below are the oracle `OptionFlags` values verbatim, and
//! the DB rows come from the same `creature_groups` table the oracle
//! `CreatureGroupsManager::Load` reads (`CreatureGroups.cpp:418`).
//!
//! Membership model mirrors the oracle pointers: every grouped creature
//! (leaders included) links to its group, like `m_creatureGroup`. Groups
//! are keyed by the original leader's DB guid-low (the oracle keys by
//! the original leader guid). One divergence: when a join names a leader
//! that is itself grouped elsewhere, the oracle adds the member to the
//! named leader's own group; here the member joins the shell keyed by
//! the named leader-low. No anchor exercises that shape.
//!
//! Deliberately out of scope (recorded, not dropped):
//! - formation *movement* (follow positions, `MoveFormation`, and the
//!   `WaypointMovementGenerator` group arms): no motion-master group
//!   integration exists yet; S7b (blastmaster, D32) owns that half.
//! - aggro/evade/respawn-together fan-outs (`OnMemberAttackStart`,
//!   `OnLeaveCombat`, `OnRespawn`/`RespawnAll`): no anchor needs them.
//! - temporary-leader election on leader death (`OnMemberDied`
//!   formation arm): the leader guid stays the original leader.
//! - entry-limit second query (`creature_groups_entry_limit` +
//!   `ChooseCreatureId`, `CreatureGroups.cpp:468` / `Creature.cpp:747,
//!   1817-1819`): no S17 anchor uses randomized group entries — every
//!   converted spawn is a fixed single-entry row or a fixed-entry
//!   summon — and the Rust entry seam (`CreatureSpawn::choose_creature_id`)
//!   takes only a dice closure, with no group-limits input. If a later
//!   slice meets a randomized-entry group, the seam is a group-aware
//!   choice at `attach_db_creature_group` time plus a limits store fed
//!   by the second query.
//!
//! Lifecycle divergences from the oracle, all contained here:
//! - boot failure: a failed `creature_groups` query refuses boot
//!   (`load_creature_groups` propagates the driver error), where the
//!   oracle logs "Loaded 0" and continues. Failing closed keeps a
//!   half-loaded formation from silently changing encounter behavior.
//! - dangling rows are kept (reported), where the oracle drops rows
//!   whose leader/member guid has no spawn data. Keeping them lets
//!   late-arriving spawns (summons sharing a guid-low space, future
//!   content) attach; dead rows cost one hash entry each.
//! - despawn persistence (parity, not drift): like the oracle
//!   (`RemoveFromWorld` keeps `m_creatureGroup`), despawn does not
//!   delink — links persist until leave/disband, and respawned
//!   creatures re-resolve to their existing group.

use std::collections::HashMap;

use mangos_guid::ObjectGuid;

use crate::map::Map;

/// `OPTION_FORMATION_MOVE` (`CreatureGroups.h`).
pub const OPTION_FORMATION_MOVE: u32 = 0x001;
/// `OPTION_AGGRO_TOGETHER` (`CreatureGroups.h`).
pub const OPTION_AGGRO_TOGETHER: u32 = 0x002;
/// `OPTION_EVADE_TOGETHER` (`CreatureGroups.h`).
pub const OPTION_EVADE_TOGETHER: u32 = 0x004;
/// `OPTION_RESPAWN_TOGETHER` (`CreatureGroups.h`).
pub const OPTION_RESPAWN_TOGETHER: u32 = 0x008;
/// `OPTION_RESPAWN_ALL_ON_MASTER_EVADE` (`CreatureGroups.h`).
pub const OPTION_RESPAWN_ALL_ON_MASTER_EVADE: u32 = 0x010;
/// `OPTION_RESPAWN_ALL_ON_ANY_EVADE` (`CreatureGroups.h`).
pub const OPTION_RESPAWN_ALL_ON_ANY_EVADE: u32 = 0x020;
/// `OPTION_INFORM_LEADER_ON_MEMBER_DIED` (`CreatureGroups.h`).
pub const OPTION_INFORM_LEADER_ON_MEMBER_DIED: u32 = 0x040;
/// `OPTION_INFORM_MEMBERS_ON_ANY_DIED` (`CreatureGroups.h`).
pub const OPTION_INFORM_MEMBERS_ON_ANY_DIED: u32 = 0x080;
/// `ALL_CREATURE_GROUP_OPTIONS` (`CreatureGroups.h`).
pub const ALL_CREATURE_GROUP_OPTIONS: u32 = 0x0FF;

/// `OPTION_FORMATION_MOVE | OPTION_AGGRO_TOGETHER | OPTION_EVADE_TOGETHER`:
/// the Demetria ring / didier escort formation flags
/// (`eastern_plaguelands.cpp:738-748`).
pub const OPTION_ESCORT_FORMATION: u32 =
    OPTION_FORMATION_MOVE | OPTION_AGGRO_TOGETHER | OPTION_EVADE_TOGETHER;

/// One `CreatureGroupMember`: the per-member formation slot
/// (`followDistance`, `followAngle`, `memberFlags`). Slot readers are
/// staged formation-movement API (S7b owns the follow half); the allow
/// lapses when that half lands.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CreatureGroupMember {
    /// Formation follow distance.
    #[allow(dead_code)]
    pub follow_dist: f32,
    /// Formation follow angle, relative to the leader's orientation.
    #[allow(dead_code)]
    pub follow_angle: f32,
    /// Member option flags (OR-ed into the group options on join).
    #[allow(dead_code)]
    pub member_flags: u32,
}

/// One `CreatureGroup`, keyed by the original leader's DB guid-low.
/// The oracle keys groups by the original leader guid
/// (`m_originalLeaderGuid`); the temp-leader half stays the original
/// leader (see module docs).
#[derive(Clone, Debug, Default)]
pub(crate) struct CreatureGroup {
    /// Live guid of the leader creature once spawned (`None` while only
    /// members have materialized).
    pub leader_guid: Option<ObjectGuid>,
    /// OR of every joined member's flags (`CreatureGroup::AddMember`).
    pub options: u32,
    /// Live member guids → formation slots (the leader is not a member).
    pub members: HashMap<ObjectGuid, CreatureGroupMember>,
}

impl Map {
    /// Ensures the group shell for `leader_low` exists and records the
    /// live leader guid (`Creature::JoinCreatureGroup` leader arm).
    /// Empty leader guids (members spawning before their leader) build
    /// the shell without a leader record; the leader's own spawn fills
    /// it in later.
    fn ensure_creature_group(&mut self, leader_low: u32, leader: ObjectGuid) {
        let group = self.creature_groups.entry(leader_low).or_default();
        if leader.is_empty() {
            return;
        }
        group.leader_guid = Some(leader);
        self.creature_group_of.entry(leader).or_insert(leader_low);
    }

    /// Live leader guid of `member`'s group (`None` when ungrouped or the
    /// leader has not materialized yet).
    pub(crate) fn creature_group_leader(&self, member: ObjectGuid) -> Option<ObjectGuid> {
        let leader_low = self.creature_group_of.get(&member)?;
        self.creature_groups
            .get(leader_low)
            .and_then(|group| group.leader_guid)
    }

    /// DB guid-low of the original leader of `member`'s group.
    pub(crate) fn creature_group_leader_low(&self, member: ObjectGuid) -> Option<u32> {
        self.creature_group_of.get(&member).copied()
    }

    /// Live leader guid plus template entry of `member`'s group (`None`
    /// when ungrouped, the leader has not materialized, or the leader is
    /// gone): the Tuubid-gate predicate
    /// (`ruins_of_ahnqiraj.cpp:802-804/893-895`) reads the leader's
    /// entry and liveness off this.
    pub(crate) fn creature_group_leader_entry(
        &self,
        member: ObjectGuid,
    ) -> Option<(ObjectGuid, u32)> {
        let leader = self.creature_group_leader(member)?;
        if !self.unit_is_alive(leader) {
            return None;
        }
        let entry = self.creatures.get(&leader)?.info.entry;
        Some((leader, entry))
    }

    /// Live member guids of `member`'s group (leader excluded, mirroring
    /// `DoForAllMembers` iterating `m_members` only).
    pub(crate) fn creature_group_members(&self, member: ObjectGuid) -> Vec<ObjectGuid> {
        let Some(leader_low) = self.creature_group_of.get(&member) else {
            return Vec::new();
        };
        self.creature_groups
            .get(leader_low)
            .map(|group| group.members.keys().copied().collect())
            .unwrap_or_default()
    }

    /// Runs `f` over every member of `member`'s group
    /// (`CreatureGroup::DoForAllMembers` + the map lookup).
    pub(crate) fn do_for_creature_group_members(
        &mut self,
        member: ObjectGuid,
        mut f: impl FnMut(&mut Map, ObjectGuid),
    ) {
        let members = self.creature_group_members(member);
        for other in members {
            f(self, other);
        }
    }

    /// `Creature::JoinCreatureGroup` (`Creature.cpp:4041-4061`): creates
    /// the leader's group on first join, adds the member slot, and ORs
    /// the member flags into the group options. A self-join
    /// (`member_low == leader_low`, the Demetria pattern at
    /// `eastern_plaguelands.cpp:743`) only ensures the group. Returns
    /// false when the member is already grouped (the oracle logs and
    /// returns in that case).
    // Live guids ride beside DB lows like the spawn-row call sites.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn join_creature_group(
        &mut self,
        member: ObjectGuid,
        member_low: u32,
        leader: ObjectGuid,
        leader_low: u32,
        dist: f32,
        angle: f32,
        flags: u32,
    ) -> bool {
        if self.creature_group_of.contains_key(&member) {
            return false;
        }
        self.ensure_creature_group(leader_low, leader);
        if member_low == leader_low {
            // Leader self-join (the Demetria pattern): the oracle
            // `AddMember` early-returns on the leader guid
            // (`CreatureGroups.cpp:28-29`), so no slot is added and no
            // flags are OR-ed — the join only ensures the group.
            return true;
        }
        let group = self
            .creature_groups
            .get_mut(&leader_low)
            .expect("group ensured above");
        group.members.insert(
            member,
            CreatureGroupMember {
                follow_dist: dist,
                follow_angle: angle,
                member_flags: flags,
            },
        );
        group.options |= flags;
        self.creature_group_of.insert(member, leader_low);
        true
    }

    /// `Creature::LeaveCreatureGroup` (`Creature.cpp:4063-4082`): the
    /// original leader disbands; any other member is removed. Returns
    /// false when the creature holds no group.
    pub(crate) fn leave_creature_group(&mut self, member: ObjectGuid, member_low: u32) -> bool {
        let Some(leader_low) = self.creature_group_of.get(&member).copied() else {
            return false;
        };
        if leader_low == member_low {
            self.disband_creature_group(leader_low);
        } else {
            self.remove_creature_group_member(member);
        }
        true
    }

    /// `CreatureGroup::RemoveMember` + clearing the pointer
    /// (`boss_vectus.cpp:140-142` student delink): erases the member
    /// slot and the membership link. The group shell survives until
    /// disband, like the oracle manager entry.
    pub(crate) fn remove_creature_group_member(&mut self, member: ObjectGuid) -> bool {
        let Some(leader_low) = self.creature_group_of.remove(&member) else {
            return false;
        };
        if let Some(group) = self.creature_groups.get_mut(&leader_low) {
            group.members.remove(&member);
        }
        true
    }

    /// `CreatureGroup::DisbandGroup` minus motion (`CreatureGroups.cpp:268-292`):
    /// clears every membership link (members and leader) and drops the
    /// group shell.
    pub(crate) fn disband_creature_group(&mut self, leader_low: u32) {
        let Some(group) = self.creature_groups.remove(&leader_low) else {
            return;
        };
        for member in group.members.keys() {
            self.creature_group_of.remove(member);
        }
        if let Some(leader) = group.leader_guid {
            self.creature_group_of.remove(&leader);
        }
    }

    /// Spawn-time group creation (`Creature::AddToWorld`,
    /// `Creature.cpp:220-228`): attaches a freshly materialized DB
    /// spawn to its `creature_groups` rows — the leader-low row set when
    /// this spawn leads, the member row when it follows. Members that
    /// materialize before their leader build the shell early; the
    /// leader's own spawn records its live guid then.
    pub(crate) fn attach_db_creature_group(&mut self, guid: ObjectGuid, guid_low: u32) {
        if self.stores.spawns.creature_group_rows(guid_low).is_some() {
            self.ensure_creature_group(guid_low, guid);
        }
        let row = self
            .stores
            .spawns
            .creature_group_leader_of(guid_low)
            .and_then(|leader_low| {
                self.stores
                    .spawns
                    .creature_group_rows(leader_low)
                    .and_then(|rows| rows.iter().find(|row| row.member_low == guid_low).copied())
            });
        if let Some(row) = row
            && row.member_low != row.leader_low
        {
            let leader = self
                .creature_groups
                .get(&row.leader_low)
                .and_then(|group| group.leader_guid)
                .unwrap_or(ObjectGuid::EMPTY);
            self.join_creature_group(
                guid,
                guid_low,
                leader,
                row.leader_low,
                row.dist,
                row.angle,
                row.flags,
            );
        }
    }

    /// `CreatureGroup::OnMemberDied` inform arms
    /// (`CreatureGroups.cpp:53-72`): with `INFORM_LEADER` the live leader
    /// gets `GroupMemberJustDied(dead, false)`; with `INFORM_MEMBERS`
    /// every other live member gets `GroupMemberJustDied(dead, died ==
    /// original leader)`. Only script hooks that implement the receiver
    /// fire (today: didier, `eastern_plaguelands.cpp:1795`).
    pub(crate) fn notify_creature_group_member_died(&mut self, died: ObjectGuid) {
        let Some(leader_low) = self.creature_group_of.get(&died).copied() else {
            return;
        };
        let group = self
            .creature_groups
            .get(&leader_low)
            .cloned()
            .unwrap_or_default();
        if group.options & OPTION_INFORM_LEADER_ON_MEMBER_DIED != 0
            && let Some(leader) = group.leader_guid
            && leader != died
            && self.unit_is_alive(leader)
        {
            self.creature_script_group_member_just_died(leader, died, false);
        }
        if group.options & OPTION_INFORM_MEMBERS_ON_ANY_DIED != 0 {
            let is_leader_dead = group.leader_guid == Some(died);
            let members: Vec<ObjectGuid> = group
                .members
                .keys()
                .copied()
                .filter(|m| *m != died)
                .collect();
            for member in members {
                if self.unit_is_alive(member) {
                    self.creature_script_group_member_just_died(member, died, is_leader_dead);
                }
            }
        }
    }
}
