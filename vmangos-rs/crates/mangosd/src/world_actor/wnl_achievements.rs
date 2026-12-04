//! S7 (JEF-218): AC achievements, points only (design §7.5).
//!
//! The server is the truth for earned/progress; the client owns the
//! catalogue (names, descriptions, icons). Every push goes through
//! the gated [`World::wnl_send`] (full WNL sessions only); silent
//! clients keep their catalogue plus cache and never see a line.
//!
//! Points only, never power: nothing here grants items, titles with
//! stats, mounts, or spells. Realm-firsts are recognition rows.
//!
//! Kind coverage (from the pinned `Data.lua`, see the generator
//! report): implemented — `level, money, skill, skills_at, bags,
//! quests, zone_quests, explore` (+ continent metas counted over
//! earned sub-steps), `reputation, exalted, honor_kills, pvp_rank`
//! (+ realm-first claims for those). Waived, never progressing —
//! `kill` (+7 boss realm-firsts), `quest` (+Scarab rf), `item`,
//! `pets` (no server-side companion-pet ownership tracking), and
//! `bg_wins` (no server win counters): the pinned catalogue carries
//! no server-derivable target for the first three, and the runtime
//! tracks nothing for the last two. Faking progress would be worse
//! than silence, so waived rows stay unearned and their realm-firsts
//! unclaimed. Plain (non-meta) sub-criteria have no server mapping
//! either, so no `C` line is emitted in this slice; the codec and
//! the send path are wired and tested for the future mapping.

#[allow(clippy::wildcard_imports)]
use super::*;

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use mangos_entities::unit::Team;
use mangos_protocol::update_field_table::offsets;
use mangos_protocol::wnl::{self as codec, AcDef, AcKind};
use mangos_protocol::wnl_ac_data::AC_CATALOGUE;

/// Primary profession skill ids (the nine counted by `skills_at`;
/// secondary Cooking/Fishing/First Aid and Riding excluded). Cross
/// reference: the skill realm-first catalogue rows 1020–1031 minus
/// 185/356/129. The unit test below pins this set against the
/// generated catalogue.
const PROFESSION_SKILL_IDS: [u32; 9] = [171, 164, 333, 202, 182, 165, 186, 393, 197];

/// Exalted floor: `reputation_to_rank` rank 7 of 0–7.
const EXALTED_RANK: u32 = 7;

/// Copper per gold for the `money` achievements (the client divides
/// the same way in `localValue`).
const COPPER_PER_GOLD: u32 = 10_000;

/// `P`/`C` push throttle: at most one progress batch per player per
/// 5 s, coalesced (design §7.5).
const PROGRESS_THROTTLE: Duration = Duration::from_secs(5);

/// `ac inspect` per-session rate limit (design §10).
const INSPECT_GAP: Duration = Duration::from_secs(2);

/// Bag-slot range holding the four equipped containers.
const BAG_SLOTS: std::ops::Range<u8> = 19..23;

/// Bag capacity counted by the `bags` achievement.
const BIG_BAG_SLOTS: u32 = 16;

/// Realm-first explore-all feat: which catalogue ids gate it is
/// derived from the data (see [`explore_all_required`]).
const EXPLORE_ALL_ID: u32 = 1054;

/// Progress-row kinds in `wnl_achievement_progress` (mirror the
/// `mangos-db` constants to keep this module self-contained).
const KIND_EARNED: u8 = 0;

/// The evaluator's reading of one character, built from live player
/// state plus static stores. Plain data so unit tests construct it
/// directly; [`snapshot_from`] wires the real sources.
#[derive(Clone, Debug, Default)]
pub(super) struct AcSnapshot {
    level: u32,
    money_copper: u32,
    horde: bool,
    class: u8,
    name: String,
    skills: Vec<(u32, u32)>,
    /// Equipped bags with at least [`BIG_BAG_SLOTS`] slots.
    big_bags: u32,
    /// Rewarded quests: `(quest id, template zone or `None` when the
    /// template is unknown or zoneless)`.
    rewarded: Vec<(u32, Option<u32>)>,
    /// Fully explored zones (every area flag in the player's mask).
    explore_done: HashSet<u32>,
    /// Faction standings: `(faction id, standing)`.
    standings: Vec<(u32, i32)>,
    /// Lifetime honorable kills (see [`lifetime_hks`]).
    honor_kills: u32,
    /// Current `PvP` rank index (`visual_rank`, clamped ≥ 0).
    pvp_rank: i8,
}

/// Lifetime honorable kills behind the `honor_kills` achievements:
/// the maintained total once honor updates ran, else the stored
/// scalars (pre-first-update sessions). `max`, never summed: the
/// total already folds the stored scalars in.
#[must_use]
pub(super) fn lifetime_hks(total: u32, stored: i32, last_week: i32) -> u32 {
    total.max(stored.max(0).saturating_add(last_week.max(0)) as u32)
}

/// Builds the snapshot from a live map player. Zone flags come from
/// the area store (zone id + its sub-areas); the explore check is
/// fail-closed (an unknown/empty zone never completes, §7.5).
#[must_use]
pub(super) fn snapshot_from(
    player: &mangos_entities::player::Player,
    stores: &mangos_map::WorldStores,
) -> AcSnapshot {
    let money_copper = player
        .unit
        .world
        .object
        .values()
        .get_u32(offsets::PLAYER_FIELD_COINAGE);
    let rewarded = player
        .deferred
        .quest_status
        .iter()
        .filter(|row| row.rewarded != 0)
        .map(|row| {
            let zone = stores
                .quest_templates
                .get(row.quest)
                .map(|quest| quest.zone_or_sort)
                .filter(|zone| *zone > 0)
                .and_then(|zone| u32::try_from(zone).ok());
            (row.quest, zone)
        })
        .collect();
    let mut big_bags = 0;
    for slot in BAG_SLOTS {
        let bagged = player
            .deferred
            .inventory
            .iter()
            .find(|row| row.bag == 0 && row.slot == slot);
        let Some(row) = bagged else { continue };
        let capacity = stores
            .item_prototypes
            .get(row.item.item_id)
            .map_or(0, |proto| proto.container_slots);
        if capacity >= BIG_BAG_SLOTS {
            big_bags += 1;
        }
    }
    let mut explore_done = HashSet::new();
    for def in AC_CATALOGUE
        .iter()
        .filter(|def| def.kind == AcKind::Explore && !def.rf)
        .filter_map(|def| def.kv)
    {
        let flags = stores.areas.explore_flags_in_zone(def);
        if flags.is_empty() {
            continue;
        }
        let done = flags
            .iter()
            .all(|flag| u16::try_from(*flag).is_ok_and(|flag| player.has_explored_flag(flag)));
        if done {
            explore_done.insert(def);
        }
    }
    AcSnapshot {
        level: player.unit.level(),
        money_copper,
        horde: player.team == Team::Horde,
        class: player.unit.class(),
        name: player.unit.world.name.clone(),
        skills: player
            .deferred
            .skills
            .iter()
            .map(|row| (row.skill, row.value))
            .collect(),
        big_bags,
        rewarded,
        explore_done,
        standings: player
            .deferred
            .reputation
            .iter()
            .map(|row| (row.faction, row.standing))
            .collect(),
        honor_kills: lifetime_hks(
            player.honor_total_hk,
            player.honor_stored_hk,
            player.honor_last_week_hk,
        ),
        pvp_rank: player.honor_rank_info.visual_rank.max(0),
    }
}

/// Evaluated value for one catalogue row: counted progress with its
/// goal, or a plain yes/no. `None` = gated out (faction/class) or a
/// waived kind (never progresses, never faked).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum AcValue {
    Counted { value: u32, goal: u32 },
    Done(bool),
}

/// Faction/class gates for one catalogue row. Realm-first rows pass
/// the same gates (they are claimed, not earned, but the earner's
/// class/faction must match the feat).
fn gate_passes(def: &AcDef, snapshot: &AcSnapshot) -> bool {
    if def.faction == 1 && snapshot.horde {
        return false;
    }
    if def.faction == 2 && !snapshot.horde {
        return false;
    }
    if def.classes != 0 {
        let bit = 1u16.checked_shl(u32::from(snapshot.class));
        if bit.is_none_or(|bit| def.classes & bit == 0) {
            return false;
        }
    }
    true
}

/// Counted value with the faction goal; goal-less counted rows are
/// plain "at least one" (only `honor_kills` 900 in the catalogue).
#[must_use]
fn goal_count(value: u32, def: &AcDef, horde: bool) -> AcValue {
    match codec::ac_goal(def, horde) {
        Some(goal) => AcValue::Counted { value, goal },
        None => AcValue::Done(value >= 1),
    }
}

/// Standing rank via the shared honor-adjacent helper (ranks 0–7).
fn standing_rank(standing: i32) -> u32 {
    mangos_map::reputation::reputation_to_rank(standing)
}

/// Evaluates every implemented, gate-passing, non-realm-first row:
/// `(def id, value)`. Meta-sub counts read the already-earned set.
#[allow(clippy::too_many_lines)]
#[must_use]
pub(super) fn evaluate(snapshot: &AcSnapshot, earned: &HashSet<u32>) -> Vec<(u32, AcValue)> {
    // Base PvP rows in catalogue order: the i-th requires rank i+1.
    let pvp_base: Vec<u32> = AC_CATALOGUE
        .iter()
        .filter(|def| def.kind == AcKind::PvpRank && !def.rf)
        .map(|def| def.id)
        .collect();
    let mut out = Vec::new();
    for def in AC_CATALOGUE.iter().filter(|def| !def.rf) {
        if !gate_passes(def, snapshot) {
            continue;
        }
        let value = match def.kind {
            AcKind::Level => Some(goal_count(snapshot.level, def, snapshot.horde)),
            AcKind::Money => Some(goal_count(
                snapshot.money_copper / COPPER_PER_GOLD,
                def,
                snapshot.horde,
            )),
            AcKind::Skill => {
                let current = def
                    .kv
                    .and_then(|skill| {
                        snapshot
                            .skills
                            .iter()
                            .find(|(id, _)| *id == skill)
                            .map(|(_, value)| *value)
                    })
                    .unwrap_or(0);
                Some(goal_count(current, def, snapshot.horde))
            }
            AcKind::SkillsAt => {
                let count = PROFESSION_SKILL_IDS
                    .iter()
                    .filter(|skill| {
                        snapshot
                            .skills
                            .iter()
                            .any(|(id, value)| id == *skill && *value >= 300)
                    })
                    .count() as u32;
                Some(goal_count(count, def, snapshot.horde))
            }
            AcKind::Bags => Some(goal_count(snapshot.big_bags, def, snapshot.horde)),
            AcKind::Quests => Some(goal_count(
                snapshot.rewarded.len() as u32,
                def,
                snapshot.horde,
            )),
            AcKind::ZoneQuests => {
                let Some(zone) = def.kv else { continue };
                let count = snapshot
                    .rewarded
                    .iter()
                    .filter(|(_, quest_zone)| *quest_zone == Some(zone))
                    .count() as u32;
                Some(goal_count(count, def, snapshot.horde))
            }
            AcKind::Explore => {
                let Some(zone) = def.kv else { continue };
                Some(AcValue::Done(snapshot.explore_done.contains(&zone)))
            }
            AcKind::Reputation => {
                let Some(faction) = def.kv else { continue };
                let standing = snapshot
                    .standings
                    .iter()
                    .find(|(id, _)| *id == faction)
                    .map_or(0, |(_, standing)| *standing);
                Some(AcValue::Done(standing_rank(standing) == EXALTED_RANK))
            }
            AcKind::Exalted => {
                let count = snapshot
                    .standings
                    .iter()
                    .filter(|(_, standing)| standing_rank(*standing) == EXALTED_RANK)
                    .count() as u32;
                Some(goal_count(count, def, snapshot.horde))
            }
            AcKind::HonorKills => Some(goal_count(snapshot.honor_kills, def, snapshot.horde)),
            AcKind::PvpRank => {
                let rank = pvp_base.iter().position(|id| *id == def.id);
                rank.map(|index| AcValue::Done(snapshot.pvp_rank > index as i8))
            }
            AcKind::CountedMeta => {
                let mut steps = 0;
                for (_, meta) in def.criteria {
                    if *meta != 0 && earned.contains(meta) {
                        steps += 1;
                    }
                }
                let goal = codec::ac_goal(def, snapshot.horde).unwrap_or(def.criteria.len() as u32);
                Some(AcValue::Counted { value: steps, goal })
            }
            // Waived: no server-derivable target (kill/quest/item),
            // no runtime tracking (pets/bg_wins). Never fake progress.
            // `Meta` is the realm-first explore-all feat, claimed —
            // never earned — via [`EXPLORE_ALL_ID`].
            AcKind::Kill
            | AcKind::Quest
            | AcKind::Item
            | AcKind::Pets
            | AcKind::BgWins
            | AcKind::Meta => None,
        };
        if let Some(value) = value {
            out.push((def.id, value));
        }
    }
    out
}

/// Realm-first rows matching one live base earn: same kind, same
/// target, same faction goal, gates passing for the earner.
#[must_use]
pub(super) fn rf_for_base<'a>(base: &AcDef, snapshot: &AcSnapshot) -> Vec<&'a AcDef> {
    let goal = codec::ac_goal(base, snapshot.horde);
    AC_CATALOGUE
        .iter()
        .filter(|def| def.rf && def.kind == base.kind && def.kv == base.kv)
        .filter(|def| codec::ac_goal(def, snapshot.horde) == goal)
        .filter(|def| gate_passes(def, snapshot))
        .collect()
}

/// Catalogue ids required for the explore-all realm-first feat:
/// every non-rf `explore` zone plus the exploration closure over
/// them (fixed point: continent metas over zone metas). Metas over
/// other categories (professions, reputation, dungeons) are NOT
/// exploration and stay out — 1054 fires when Azeroth is explored,
/// not when the profession metas complete.
#[must_use]
pub(super) fn explore_all_required() -> HashSet<u32> {
    let mut required: HashSet<u32> = AC_CATALOGUE
        .iter()
        .filter(|def| !def.rf && def.kind == AcKind::Explore)
        .map(|def| def.id)
        .collect();
    loop {
        let mut added = false;
        for def in AC_CATALOGUE
            .iter()
            .filter(|def| !def.rf && def.kind == AcKind::CountedMeta)
        {
            if required.contains(&def.id)
                || def.criteria.is_empty()
                || def
                    .criteria
                    .iter()
                    .any(|(_, meta)| *meta == 0 || !required.contains(meta))
            {
                continue;
            }
            required.insert(def.id);
            added = true;
        }
        if !added {
            break;
        }
    }
    required
}

/// Unix seconds for earn timestamps (`0` = backfilled, design §7.5).
fn now_unix() -> u32 {
    u32::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs()),
    )
    .unwrap_or(0)
}

impl World {
    /// Family gate: hook master plus the per-family toggle.
    fn wnl_achievements_enabled(&self) -> bool {
        self.wnl_enabled() && self.config.openvanilla_achievements_enable
    }

    /// Cached realm-first rows (design §9: first writer wins in the
    /// DB; the cache avoids re-reading the small table per sync).
    /// Claims update the cache alongside the database.
    fn ac_firsts(&mut self) -> HashMap<u32, (u32, String, u32)> {
        if self.wnl_ac_firsts.is_none() {
            match self.deps.char_queries.ac_load_firsts() {
                Ok(rows) => {
                    self.wnl_ac_firsts = Some(
                        rows.into_iter()
                            .map(|(id, guid, name, at)| (id, (guid, name, at)))
                            .collect(),
                    );
                }
                Err(e) => {
                    self.log
                        .out(Level::Detail, &format!("WNL ac firsts load failed: {e}"));
                    self.wnl_ac_firsts = Some(HashMap::new());
                }
            }
        }
        self.wnl_ac_firsts.clone().unwrap_or_default()
    }

    /// Live (online) character identity by name: exact match first,
    /// then case-insensitive (the client pre-normalizes; the server
    /// does not trust it). Offline characters resolve through the
    /// [`CharQueries::ac_inspect`] seam instead.
    fn ac_live_identity(&self, name: &str) -> Option<(u32, String, u8)> {
        let mut folded: Option<(u32, String, u8)> = None;
        for guid_low in self.player_session.keys() {
            let guid = player_guid(*guid_low);
            let player = self
                .player_map
                .get(guid_low)
                .and_then(|map_key| self.maps.get(map_key))
                .and_then(|map| map.player(guid));
            let Some(player) = player else { continue };
            let live = player.unit.world.name.clone();
            if live == name {
                return Some((*guid_low, live, player.unit.class()));
            }
            if folded.is_none() && live.eq_ignore_ascii_case(name) {
                folded = Some((*guid_low, live, player.unit.class()));
            }
        }
        folded
    }

    /// `.wnl ac ...`: `list` answers `L` + `R`, `inspect <Name>`
    /// answers `I` (rate-limited), anything else silent-drops.
    /// Delivery is gated on WNL sessions inside [`Self::wnl_send`].
    pub(super) fn on_wnl_ac(&mut self, id: SessionId, actor_low: u32, account_id: u32, args: &str) {
        if !self.wnl_achievements_enabled() {
            return;
        }
        match codec::parse_ac_args(args) {
            codec::AcUp::List => {
                let _ = self.ac_sync(actor_low, id, true);
                self.ac_send_list(id, actor_low);
            }
            codec::AcUp::Inspect(name) => {
                let now = Instant::now();
                let limited = self
                    .wnl_ac_inspect
                    .get(&id)
                    .is_some_and(|last| now.duration_since(*last) < INSPECT_GAP);
                if limited {
                    self.log.out(
                        Level::Detail,
                        &format!("WNL cmd=ac account={account_id} outcome=rate-limited"),
                    );
                    return;
                }
                self.wnl_ac_inspect.insert(id, now);
                self.ac_send_inspect(id, account_id, &name);
            }
            codec::AcUp::Unknown => {
                self.log.out(
                    Level::Detail,
                    &format!("WNL cmd=ac account={account_id} outcome=silent-drop"),
                );
            }
        }
    }

    /// Answers `L` (full earned set, replaces wholesale — sent even
    /// when empty) + `R` (realm-first snapshot) after a backfill
    /// sync. Timestamps of backfilled earns are `0` by design.
    fn ac_send_list(&mut self, id: SessionId, actor_low: u32) {
        let stored = match self.deps.char_queries.ac_load(actor_low) {
            Ok((earned, _)) => earned,
            Err(e) => {
                self.log
                    .out(Level::Detail, &format!("WNL ac list load failed: {e}"));
                return;
            }
        };
        let mut known: Vec<(u32, u32)> = stored
            .into_iter()
            .filter(|(aid, _)| AC_CATALOGUE.iter().any(|def| def.id == *aid && !def.rf))
            .collect();
        known.sort_unstable();
        self.wnl_send(id, "AC", &format!("L{}", codec::format_ac_earned(&known)));
        let firsts = self.ac_firsts();
        let mut rows: Vec<(u32, String, u32)> = firsts
            .iter()
            .filter(|(aid, _)| AC_CATALOGUE.iter().any(|def| def.id == **aid))
            .map(|(aid, (_, name, at))| (*aid, name.clone(), *at))
            .collect();
        rows.sort_unstable();
        let body: String = codec::format_ac_firsts(
            &rows
                .iter()
                .map(|(aid, name, at)| codec::AcFirst {
                    id: *aid,
                    name,
                    at: *at,
                })
                .collect::<Vec<_>>(),
        );
        self.wnl_send(id, "AC", &format!("R{body}"));
    }

    /// Answers `I` for one character (online or offline): the
    /// canonical name, class token, server point total, and the
    /// server-known earned set. Unknown names get `I <name>,-`.
    fn ac_send_inspect(&mut self, id: SessionId, account_id: u32, name: &str) {
        let found = match self.ac_live_identity(name) {
            Some((guid, canon, class)) => match self.deps.char_queries.ac_load(guid) {
                Ok((earned, _)) => Some((canon, class, earned)),
                Err(e) => {
                    self.log
                        .out(Level::Detail, &format!("WNL ac inspect load failed: {e}"));
                    return;
                }
            },
            None => match self.deps.char_queries.ac_inspect(name) {
                Ok(Some((_, canon, class, earned))) => Some((canon, class, earned)),
                Ok(None) => {
                    self.wnl_send(
                        id,
                        "AC",
                        &format!("I{}", codec::format_ac_inspect_missing(name)),
                    );
                    return;
                }
                Err(e) => {
                    self.log
                        .out(Level::Detail, &format!("WNL ac inspect lookup failed: {e}"));
                    return;
                }
            },
        };
        let Some((canon, class, earned)) = found else {
            return;
        };
        let by_id: HashMap<u32, &AcDef> = AC_CATALOGUE.iter().map(|def| (def.id, def)).collect();
        let mut known: Vec<(u32, u32)> = Vec::new();
        let mut points = 0;
        for (aid, at) in earned {
            if let Some(def) = by_id.get(&aid).filter(|def| !def.rf) {
                points += def.points;
                known.push((aid, at));
            }
        }
        self.wnl_send(
            id,
            "AC",
            &format!(
                "I{}",
                codec::format_ac_inspect(&canon, class, &known, points)
            ),
        );
        self.log.out(
            Level::Detail,
            &format!("WNL cmd=ac account={account_id} outcome=inspect"),
        );
    }

    /// Live progression hook: quest reward, level-up, area discovery.
    /// Re-evaluates one character, persists, and pushes `E` (+ `F`
    /// per realm-first claim, `P` throttled 5 s). Silent sessions and
    /// disabled families skip everything (no evaluation, no writes).
    pub(super) fn ac_sync_player(&mut self, guid_low: u32) {
        if !self.wnl_achievements_enabled() {
            return;
        }
        let Some(id) = self.player_session.get(&guid_low).copied() else {
            return;
        };
        let gated = self
            .sessions
            .get(&id)
            .is_some_and(|entry| entry.wnl.is_session());
        if !gated {
            return;
        }
        let (earned_new, progress_changed, firsts) = self.ac_sync(guid_low, id, false);
        if !earned_new.is_empty() {
            self.wnl_send(
                id,
                "AC",
                &format!("E{}", codec::format_ac_earned(&earned_new)),
            );
        }
        for (rf_id, _, name, at) in &firsts {
            self.wnl_send(
                id,
                "AC",
                &format!(
                    "F{}",
                    codec::format_ac_firsts(&[codec::AcFirst {
                        id: *rf_id,
                        name,
                        at: *at,
                    }])
                ),
            );
        }
        if progress_changed.is_empty() {
            self.ac_flush_pending(id, guid_low);
        } else {
            self.ac_push_progress(id, guid_low, progress_changed);
        }
    }

    /// Throttled `P` push: at most one batch per player per 5 s,
    /// coalesced — over-limit batches merge into the pending map and
    /// flush on the next hook.
    fn ac_push_progress(
        &mut self,
        id: SessionId,
        guid_low: u32,
        changed: Vec<(u8, u32, u32, u32)>,
    ) {
        let pending = self.wnl_ac_pending.entry(guid_low).or_default();
        for (kind, aid, value, goal) in changed {
            if kind == KIND_EARNED {
                pending.insert(aid, (value, goal));
            }
        }
        self.ac_flush_pending(id, guid_low);
    }

    /// Sends the pending progress batch when the throttle allows.
    fn ac_flush_pending(&mut self, id: SessionId, guid_low: u32) {
        let now = Instant::now();
        let allowed = self
            .wnl_ac_progress_at
            .get(&guid_low)
            .is_none_or(|last| now.duration_since(*last) >= PROGRESS_THROTTLE);
        if !allowed {
            return;
        }
        let Some(pending) = self.wnl_ac_pending.remove(&guid_low) else {
            return;
        };
        if pending.is_empty() {
            return;
        }
        let mut rows: Vec<(u32, u32, u32)> = pending
            .into_iter()
            .map(|(aid, (value, goal))| (aid, value, goal))
            .collect();
        rows.sort_unstable();
        self.wnl_ac_progress_at.insert(guid_low, now);
        self.wnl_send(id, "AC", &format!("P{}", codec::format_ac_progress(&rows)));
    }

    /// Evaluate + persist one character. Backfill (`ac list`) stamps
    /// new earns `0` and never claims realm-firsts; live hooks stamp
    /// `now` and claim. Returns `(new earns, changed progress,
    /// realm-first claims won by this character)`.
    /// Evaluate + persist one character. Backfill (`ac list`) stamps
    /// new earns `0` and never claims realm-firsts; live hooks stamp
    /// `now` and claim. Returns `(new earns, changed progress,
    /// realm-first claims won by this character)`.
    fn ac_sync(
        &mut self,
        guid_low: u32,
        id: SessionId,
        backfill: bool,
    ) -> (AcNewEarns, AcProgressDelta, AcWonFirsts) {
        let empty = (Vec::new(), Vec::new(), Vec::new());
        let gated = self
            .sessions
            .get(&id)
            .is_some_and(|entry| entry.wnl.is_session());
        if !gated {
            return empty;
        }
        let guid = player_guid(guid_low);
        let snapshot = {
            let stores = &self.deps.world_stores;
            let Some(player) = self
                .player_map
                .get(&guid_low)
                .and_then(|map_key| self.maps.get(map_key))
                .and_then(|map| map.player(guid))
            else {
                return empty;
            };
            snapshot_from(player, stores)
        };
        let (stored_earned, stored_progress) = match self.deps.char_queries.ac_load(guid_low) {
            Ok(rows) => rows,
            Err(e) => {
                self.log
                    .out(Level::Detail, &format!("WNL ac sync load failed: {e}"));
                return empty;
            }
        };
        let mut earned_set: HashSet<u32> = stored_earned.iter().map(|(aid, _)| *aid).collect();
        let values = evaluate(&snapshot, &earned_set);
        let at = if backfill { 0 } else { now_unix() };
        let mut earned_new = self.ac_record_earns(guid_low, &values, &mut earned_set, at);
        let progress_changed =
            self.ac_record_progress(guid_low, &values, &earned_set, stored_progress);
        // Realm-firsts: live earns only (backfilled history never
        // claims — the true first is unknowable, design §7.5).
        let firsts = if backfill || earned_new.is_empty() {
            Vec::new()
        } else {
            self.ac_claim_firsts(guid_low, &snapshot, &earned_new, &earned_set, at)
        };
        earned_new.sort_unstable();
        (earned_new, progress_changed, firsts)
    }

    /// Persists newly completed achievements, idempotently: the
    /// first write wins, replays are no-ops, and each earn clears
    /// its progress bar. Failed writes are skipped so the next
    /// sync retries them.
    fn ac_record_earns(
        &mut self,
        guid_low: u32,
        values: &[(u32, AcValue)],
        earned_set: &mut HashSet<u32>,
        at: u32,
    ) -> AcNewEarns {
        let mut earned_new = Vec::new();
        for (aid, value) in values {
            if earned_set.contains(aid) {
                continue;
            }
            let done = match value {
                AcValue::Counted { value, goal } => *value >= *goal,
                AcValue::Done(done) => *done,
            };
            if !done {
                continue;
            }
            if let Err(e) = self.deps.char_queries.ac_record_earn(guid_low, *aid, at) {
                self.log
                    .out(Level::Detail, &format!("WNL ac earn record failed: {e}"));
                continue;
            }
            let _ = self
                .deps
                .char_queries
                .ac_delete_progress(guid_low, KIND_EARNED, *aid);
            earned_set.insert(*aid);
            earned_new.push((*aid, at));
        }
        earned_new
    }

    /// Persists counted, unearned, nonzero progress values (and
    /// drops bars for earned rows). Returns the changed rows for
    /// the throttled `P` push.
    fn ac_record_progress(
        &mut self,
        guid_low: u32,
        values: &[(u32, AcValue)],
        earned_set: &HashSet<u32>,
        stored_progress: Vec<(u8, u32, u32, u32)>,
    ) -> AcProgressDelta {
        let stored_map: HashMap<(u8, u32), (u32, u32)> = stored_progress
            .into_iter()
            .map(|(kind, aid, value, goal)| ((kind, aid), (value, goal)))
            .collect();
        let mut progress_changed = Vec::new();
        for (aid, value) in values {
            let AcValue::Counted { value, goal } = value else {
                continue;
            };
            if earned_set.contains(aid) || *value == 0 {
                if stored_map.contains_key(&(KIND_EARNED, *aid)) {
                    let _ = self
                        .deps
                        .char_queries
                        .ac_delete_progress(guid_low, KIND_EARNED, *aid);
                }
                continue;
            }
            if stored_map.get(&(KIND_EARNED, *aid)) == Some(&(*value, *goal)) {
                continue;
            }
            if self
                .deps
                .char_queries
                .ac_save_progress(guid_low, KIND_EARNED, *aid, *value, *goal)
                .is_err()
            {
                continue;
            }
            progress_changed.push((KIND_EARNED, *aid, *value, *goal));
        }
        progress_changed
    }

    /// Claims realm-firsts for live earns: per-kind feats matching
    /// each earned base, plus the explore-all feat when this sync
    /// completed its closure. Returns the claims won by this
    /// character (losers read back the winner and send nothing).
    fn ac_claim_firsts(
        &mut self,
        guid_low: u32,
        snapshot: &AcSnapshot,
        earned_new: &[(u32, u32)],
        earned_set: &HashSet<u32>,
        at: u32,
    ) -> AcWonFirsts {
        let by_id: HashMap<u32, &AcDef> = AC_CATALOGUE.iter().map(|def| (def.id, def)).collect();
        let mut cache = self.ac_firsts();
        let mut firsts = Vec::new();
        for (aid, _) in earned_new {
            let Some(base) = by_id.get(aid) else { continue };
            for rf in rf_for_base(base, snapshot) {
                if cache.contains_key(&rf.id) {
                    continue;
                }
                let winner =
                    self.deps
                        .char_queries
                        .ac_claim_first(rf.id, guid_low, &snapshot.name, at);
                match winner {
                    Ok((winner_guid, winner_name, winner_at)) => {
                        cache.insert(rf.id, (winner_guid, winner_name.clone(), winner_at));
                        if winner_guid == guid_low {
                            firsts.push((rf.id, winner_guid, winner_name, winner_at));
                        }
                    }
                    Err(e) => {
                        self.log
                            .out(Level::Detail, &format!("WNL ac first claim failed: {e}"));
                    }
                }
            }
        }
        self.wnl_ac_firsts = Some(cache);
        // Explore-all: claimed when the closure is complete and this
        // sync earned part of it.
        let required = explore_all_required();
        let new_ids: HashSet<u32> = earned_new.iter().map(|(aid, _)| *aid).collect();
        if !new_ids.is_disjoint(&required) && required.iter().all(|aid| earned_set.contains(aid)) {
            match self.deps.char_queries.ac_claim_first(
                EXPLORE_ALL_ID,
                guid_low,
                &snapshot.name,
                at,
            ) {
                Ok((winner_guid, winner_name, winner_at)) => {
                    if let Some(cache) = self.wnl_ac_firsts.as_mut() {
                        cache.insert(
                            EXPLORE_ALL_ID,
                            (winner_guid, winner_name.clone(), winner_at),
                        );
                    }
                    if winner_guid == guid_low {
                        firsts.push((EXPLORE_ALL_ID, winner_guid, winner_name, winner_at));
                    }
                }
                Err(e) => {
                    self.log.out(
                        Level::Detail,
                        &format!("WNL ac explore-all claim failed: {e}"),
                    );
                }
            }
        }
        firsts
    }
}

/// One sync's newly earned `(id, at)` rows.
type AcNewEarns = Vec<(u32, u32)>;
/// One sync's changed progress `(kind, id, value, goal)` rows.
type AcProgressDelta = Vec<(u8, u32, u32, u32)>;
/// One sync's realm-first wins `(rf id, winner guid, name, at)`.
type AcWonFirsts = Vec<(u32, u32, String, u32)>;

#[cfg(test)]
mod tests {
    use super::*;

    /// Rich Alliance warrior snapshot: level 60, 15 g, Alchemy 300
    /// (+150 Blacksmithing, 300 Riding which must NOT count as a
    /// profession), four big bags, 55 rewarded quests (20 known
    /// Elwynn), Dun Morogh + Elwynn explored, exalted Stormwind,
    /// 100 lifetime HKs, `PvP` rank 3.
    fn rich_snapshot() -> AcSnapshot {
        AcSnapshot {
            level: 60,
            money_copper: 150_000,
            horde: false,
            class: 1,
            name: "Enumtest".to_string(),
            skills: vec![(171, 300), (164, 150), (762, 300)],
            big_bags: 4,
            rewarded: (0..35)
                .map(|quest| (2000 + quest, None))
                .chain((0..20).map(|quest| (3000 + quest, Some(12))))
                .collect(),
            explore_done: HashSet::from([1, 12]),
            standings: vec![(72, 42_000), (47, 41_999)],
            honor_kills: 100,
            pvp_rank: 3,
        }
    }

    fn value_of(values: &[(u32, AcValue)], id: u32) -> Option<AcValue> {
        values.iter().find(|(aid, _)| *aid == id).map(|(_, v)| *v)
    }

    #[test]
    fn ac_evaluate_drives_counted_and_yes_no_rows() {
        let snapshot = rich_snapshot();
        let values = evaluate(&snapshot, &HashSet::new());
        // Level, money, quests, zone quests: counted with goals.
        assert_eq!(
            value_of(&values, 6),
            Some(AcValue::Counted {
                value: 60,
                goal: 60
            })
        );
        assert_eq!(
            value_of(&values, 12),
            Some(AcValue::Counted {
                value: 15,
                goal: 10
            })
        );
        assert_eq!(
            value_of(&values, 100),
            Some(AcValue::Counted {
                value: 55,
                goal: 50
            })
        );
        assert_eq!(
            value_of(&values, 111),
            Some(AcValue::Counted {
                value: 20,
                goal: 20
            })
        );
        // Skill by kv; only the nine professions count for skills_at
        // (Riding 762 excluded): Alchemy alone.
        let alchemy_300 = AC_CATALOGUE
            .iter()
            .find(|def| def.kind == AcKind::Skill && def.kv == Some(171) && def.ga == Some(300))
            .expect("alchemy 300 row");
        assert_eq!(
            value_of(&values, alchemy_300.id),
            Some(AcValue::Counted {
                value: 300,
                goal: 300
            })
        );
        assert_eq!(
            value_of(&values, 800),
            Some(AcValue::Counted { value: 1, goal: 3 })
        );
        // Bags, explore, reputation, exalted.
        assert_eq!(
            value_of(&values, 15),
            Some(AcValue::Counted { value: 4, goal: 4 })
        );
        assert_eq!(value_of(&values, 300), Some(AcValue::Done(true)));
        assert_eq!(value_of(&values, 810), Some(AcValue::Done(true)));
        assert_eq!(value_of(&values, 811), Some(AcValue::Done(false)));
        assert_eq!(
            value_of(&values, 847),
            Some(AcValue::Counted { value: 1, goal: 1 })
        );
        // Honor kills, PvP ranks (rank 3 earns 931–933 only).
        assert_eq!(
            value_of(&values, 901),
            Some(AcValue::Counted {
                value: 100,
                goal: 100
            })
        );
        assert_eq!(value_of(&values, 931), Some(AcValue::Done(true)));
        assert_eq!(value_of(&values, 933), Some(AcValue::Done(true)));
        assert_eq!(value_of(&values, 934), Some(AcValue::Done(false)));
        // Waived kinds never appear: kill, quest, item, pets, bg.
        for id in [400, 170, 19, 16, 910] {
            assert_eq!(value_of(&values, id), None, "waived {id}");
        }
        // Realm-firsts are claimed, never evaluated.
        assert_eq!(value_of(&values, 1000), None);
        assert_eq!(value_of(&values, 1054), None);
        // The continent meta counts earned sub-steps.
        let mut earned = HashSet::new();
        earned.insert(300);
        earned.insert(301);
        let values = evaluate(&snapshot, &earned);
        assert_eq!(
            value_of(&values, 390),
            Some(AcValue::Counted { value: 2, goal: 22 })
        );
    }

    #[test]
    fn ac_faction_and_class_gates_hold() {
        let mut horde = rich_snapshot();
        horde.horde = true;
        let values = evaluate(&horde, &HashSet::new());
        // Dun Morogh quests are Alliance-only.
        assert_eq!(value_of(&values, 110), None);
        // A class gate the snapshot fails: shaman-only totem meta.
        assert_eq!(value_of(&values, 181), None);
        let mut mage = rich_snapshot();
        mage.class = 8;
        let values = evaluate(&mage, &HashSet::new());
        assert_eq!(value_of(&values, 181), None);
    }

    #[test]
    fn ac_rf_matches_base_by_kind_target_goal() {
        let snapshot = rich_snapshot();
        let by_id: HashMap<u32, &AcDef> = AC_CATALOGUE.iter().map(|def| (def.id, def)).collect();
        // Level 60: the open feat plus the warrior feat (paladin
        // and skill feats do not match).
        let base = by_id[&6];
        let mut matched: Vec<u32> = rf_for_base(base, &snapshot)
            .iter()
            .map(|def| def.id)
            .collect();
        matched.sort_unstable();
        assert_eq!(matched, vec![1000, 1001]);
        // Alchemy 300: only its own realm-first.
        let alchemy = by_id
            .values()
            .find(|def| {
                !def.rf && def.kind == AcKind::Skill && def.kv == Some(171) && def.ga == Some(300)
            })
            .expect("alchemy 300 row");
        let matched: Vec<u32> = rf_for_base(alchemy, &snapshot)
            .iter()
            .map(|def| def.id)
            .collect();
        assert_eq!(matched, vec![1020]);
        // A Horde warlock earner matches the open feat and the
        // warlock feat (class feats carry no faction gate), but not
        // the warrior one.
        let mut horde = rich_snapshot();
        horde.horde = true;
        horde.class = 9;
        let matched: Vec<u32> = rf_for_base(base, &horde).iter().map(|def| def.id).collect();
        assert_eq!(matched, vec![1000, 1008]);
    }

    #[test]
    fn ac_explore_all_closure_stays_exploration() {
        let required = explore_all_required();
        // Every zone plus the continent metas over them.
        assert!(required.contains(&300));
        assert!(required.contains(&390));
        assert!(required.contains(&391));
        assert!(required.contains(&392));
        // Raid/dungeon, profession, and totem metas are not exploring.
        assert!(!required.contains(&450));
        assert!(!required.contains(&802));
        assert!(!required.contains(&181));
        // Realm-firsts are never requirements.
        assert!(!required.contains(&1054));
    }

    #[test]
    fn ac_lifetime_hks_take_max_not_sum() {
        assert_eq!(lifetime_hks(0, 50, 10), 60);
        assert_eq!(lifetime_hks(100, 50, 10), 100);
        assert_eq!(lifetime_hks(0, -5, -5), 0);
    }

    #[test]
    fn ac_profession_set_matches_catalogue_skill_firsts() {
        // The nine primaries are the skill realm-first targets minus
        // the secondaries (Cooking 185, Fishing 356, First Aid 129).
        let mut firsts: Vec<u32> = AC_CATALOGUE
            .iter()
            .filter(|def| def.rf && def.kind == AcKind::Skill)
            .filter_map(|def| def.kv)
            .collect();
        firsts.sort_unstable();
        let mut primaries = firsts
            .into_iter()
            .filter(|kv| ![185, 356, 129].contains(kv))
            .collect::<Vec<_>>();
        primaries.sort_unstable();
        let mut expected = PROFESSION_SKILL_IDS.to_vec();
        expected.sort_unstable();
        assert_eq!(primaries, expected);
    }

    #[test]
    fn ac_catalogue_is_sorted_unique_and_spot_checked() {
        assert_eq!(AC_CATALOGUE.len(), 388);
        let mut ids: Vec<u32> = AC_CATALOGUE.iter().map(|def| def.id).collect();
        let sorted = {
            let mut sorted = ids.clone();
            sorted.sort_unstable();
            sorted
        };
        assert_eq!(ids, sorted);
        ids.dedup();
        assert_eq!(ids.len(), 388);
        let by_id: HashMap<u32, &AcDef> = AC_CATALOGUE.iter().map(|def| (def.id, def)).collect();
        assert_eq!(by_id[&6].kind, AcKind::Level);
        assert_eq!(by_id[&6].ga, Some(60));
        assert!(by_id[&1000].rf);
        assert_eq!(by_id[&1054].kind, AcKind::Meta);
        assert!(by_id[&1054].rf);
        // Points-only invariant: no catalogue row can grant power —
        // the table carries no reward but points.
        assert!(by_id.values().all(|def| def.points <= 50));
    }
}
