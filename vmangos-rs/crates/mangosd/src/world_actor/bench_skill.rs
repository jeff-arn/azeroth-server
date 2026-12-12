//! Bench-only live skill execution (live-skill-wiring slice).
//!
//! Decision 93 (`skill.rs`) made the runner default-off: nothing in
//! `world_actor` constructed one, so production bots behaved exactly as
//! before. This module is the bench-first construction site: when
//! `BenchSkill.Enable` is set and `BenchSkill.Bot` names the ticking bot,
//! one configured skill runs live through a [`SkillRunner`] against the
//! live snapshot, and `skill_start`/`skill_end` go into the bot's
//! `BenchTrace` file from the real server (never a sim wrap).
//!
//! Default-off is structural: [`World::update_bench_skill`] returns after
//! one config branch when disabled, before touching bot state, so stock
//! and production bot behavior is unchanged with the keys unset.
//!
//! Skills are pure observers (`on_tick` takes only the snapshot; the
//! world moves between ticks). The per-tick supplement below fills the
//! skill-relevant snapshot fields the live loop otherwise leaves at
//! defaults, from live world state wherever the server knows it
//! (position, death/ghost/corpse, pet presence) plus episode arrangement
//! from the `BenchSkill.*` keys (hotspot, counts, hub flags), all
//! recorded here so a trace reader is not misled:
//!
//! - `pos_*`: live player position.
//! - `is_dead` / `is_ghost`: live (`is_alive`, `PLAYER_FLAGS` ghost bit).
//! - `corpse_recoverable`: live corpse lookup for the dead/ghost bot.
//! - Hunter `pet_needs_summon`: live pet lookup. `pet_needs_feed` stays
//!   false (no live hunger model).
//! - `has_food` / `has_water` / `has_bandages`: always false — the bench
//!   carries no arranged consumables, so a latched eat/drink need names
//!   `Stuck` instead of demonstrating the channel. Follow-on if a leg
//!   needs the regen path: arrange consumables, then re-run.
//! - `objective_done_count`: live kill credit (`bench.kills` since episode
//!   start) for `KillObjective` only. The quest-pilot collect arms do not
//!   run a `SkillRunner` (the driver steers and the loot pilot takes real
//!   loot; quest-log credit is the verifier), so `CollectObjectiveDrops`
//!   / `CollectObjectiveObjects` never observe through this snapshot.
//!   `InteractObjective` has no live channel pipeline, so its count stays
//!   0 and the timeout bounds it. `EscortObjective` never sees a live
//!   escort (`has_escort` stays false), so it never starts.
//! - `objective_hotspot_empty`: always false — the server has no live
//!   respawn knowledge to report, so an empty hotspot resolves by
//!   timeout, not by a stuck claim the snapshot cannot support.
//! - `at_hub` / hub counts / `needs_train`: episode arrangement from the
//!   `BenchSkill.*` keys. There is no live quest/vendor/trainer pilot,
//!   so arranged hub work never decrements and the timeout bounds it.
//!
//! Start policy: the runner attempts `start` every bot tick until the
//! skill's preconditions hold live (a waiting pull, a death in progress),
//! or the start window below expires. `Recover` additionally waits for a
//! latched eat/drink need so the leg demonstrates work instead of an
//! instant vacuous success. On window expiry the server emits a
//! `skill_start` + `skill_end(failed/precondition_failed)` pair, so every
//! leg leaves a real-server skill episode in the trace.
//!
//! Restart policy (planner re-plan for one skill): the objective quartet
//! (`KillObjective`, both `CollectObjective` variants, `InteractObjective`)
//! plus the hub pair (`QuestAdmin`, `TownTrip`) interrupt on combat ticks
//! by contract, so a single-shot episode in a hot camp would end before
//! any counting/batching logic runs. When one of those ends
//! `interrupted/by Combat`, the episode emits the end and restarts the
//! same skill once the fight is over, keeping the kill baseline across
//! restarts. The terminal pair still closes the episode once.
//!
//! Driver verbs (the HOW the skill observes, via the existing [`BotHost`]
//! surface): `Travel` steers the bot at its destination with `move_point`
//! each tick; `Engage` issues the real pull (`bot_attack_start`) when
//! [`Engage::ready_to_pull`] turns true; `Combat` orders a live hunter
//! pet onto the bot's target through the production `pet_command` path.
//! Everything else acts through the behavior layers already running that
//! tick (solo self-defense aggro, natural regen); the skill observes.

use super::helpers::{
    QUEST_STATUS_COMPLETE, QUEST_STATUS_INCOMPLETE, QuestRewardSpace, quest_can_reward_choice,
    quest_can_take, quest_rewarded, quest_satisfy_prev,
};
#[allow(clippy::wildcard_imports)]
use super::*;

/// Start window: a skill whose preconditions never hold live (no escort,
/// no hub, a death that never comes) resolves `precondition_failed`
/// instead of wedging the episode open for the whole run.
const BENCH_SKILL_START_WINDOW_S: f64 = 300.0;

/// `PLAYER_FLAGS_GHOST` bit (`mangos-entities/src/player.rs`, private
/// there): the ghost bit of `PLAYER_FLAGS`. Repeated here so the bench
/// driver can tell a ghost from a corpse.
const PLAYER_FLAGS_GHOST: u32 = 0x0000_0010;

/// Live bench-skill episode for one bot: the runner plus the baselines
/// the snapshot supplement needs.
pub(crate) struct BenchSkillEpisode {
    runner: mangos_bots::SkillRunner,
    /// Run-relative second of the first tick (start-window base).
    first_seen_s: f64,
    /// Whether `skill_start` was emitted.
    started: bool,
    /// How many invocations started (restarts included; the give-up fires
    /// only when none ever started).
    starts: u32,
    /// Whether the terminal `skill_end` was emitted.
    done: bool,
    /// `bench.kills` when the episode opened (kill-credit baseline for
    /// `KillObjective` progress and the `CollectDrops` dry streak).
    baseline_kills: u32,
}

/// Whether the bench-skill tick applies to this bot at all. Pure gate
/// predicate (default-off): disabled, unnamed, or a name mismatch means
/// the tick is a no-op and production behavior is untouched.
#[must_use]
pub(crate) fn bench_skill_gated(enable: bool, configured_bot: &str, bot_name: &str) -> bool {
    enable && !configured_bot.is_empty() && configured_bot == bot_name
}

/// Whether a skill name is a runnable bench episode (one of the
/// canonical `SKILL_NAMES`). Unknown names never construct.
#[must_use]
pub(crate) fn bench_skill_known(name: &str) -> bool {
    mangos_bots::skill::SKILL_NAMES.contains(&name)
}

/// Whether the bench tick runs a quest episode instead of a single skill:
/// `BenchSkill.Quest` names the quest, and the same enable/bot gate as the
/// single-skill path applies. Default-off is structural either way: quest
/// id 0 selects the single-skill path (or nothing, for unknown skills).
#[must_use]
pub(crate) fn bench_quest_active(
    enable: bool,
    configured_bot: &str,
    bot_name: &str,
    quest: u32,
) -> bool {
    enable && quest != 0 && !configured_bot.is_empty() && configured_bot == bot_name
}

/// Quest-episode objective kinds, classified from the template at episode
/// open (data-driven: no per-quest code anywhere in the pilot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuestEpisodeKind {
    /// Creature/GO kill credit: run a live `KillObjective` and verify the
    /// real quest-log credit afterwards.
    Kill,
    /// Accept-completable (deliver with source item, talk with no
    /// requirements): travel plus the real accept/turn-in gates, no
    /// combat needed.
    NoCombat,
    /// Unsourced item requirements farmed from live kills: steer at the
    /// hotspot, take quest items out of real corpse loot, and verify the
    /// real quest-log credit afterwards (substrate slice 1 loot pilot).
    CollectDrops,
    /// Unsourced item requirements gathered from live gameobjects: steer
    /// at the hotspot, take quest items out of real GO loot, and verify
    /// the real quest-log credit afterwards (substrate slice 1 gather
    /// pilot; arranged `BenchSkill.GatherEntries` name the GO entries).
    CollectObjects,
}

/// Pure classifier over template facts plus the gather arrangement: any
/// kill requirements name [`QuestEpisodeKind::Kill`]; otherwise unsourced
/// item requirements (the accept does not grant them) run the loot pilot
/// ([`QuestEpisodeKind::CollectDrops`]), or the gather pilot when the
/// driver arranged GO entries ([`QuestEpisodeKind::CollectObjects`]);
/// courier quests (`ReqItemId == SrcItemId`, the accept grants the item)
/// and talk quests needing nothing are [`QuestEpisodeKind::NoCombat`].
#[must_use]
pub(crate) fn quest_episode_kind(
    has_kill_reqs: bool,
    has_unsourced_item_reqs: bool,
    gather_arranged: bool,
) -> QuestEpisodeKind {
    if has_kill_reqs {
        QuestEpisodeKind::Kill
    } else if has_unsourced_item_reqs {
        if gather_arranged {
            QuestEpisodeKind::CollectObjects
        } else {
            QuestEpisodeKind::CollectDrops
        }
    } else {
        QuestEpisodeKind::NoCombat
    }
}

/// Parses a `BenchSkill.GatherEntries` value (`"1571,1696"`): the
/// arranged gather GO entries. `None` is empty or malformed.
#[must_use]
pub(crate) fn parse_gather_entries(raw: &str) -> Option<Vec<u32>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut entries = Vec::new();
    for part in trimmed.split(',') {
        let entry: u32 = part.trim().parse().ok()?;
        entries.push(entry);
    }
    if entries.is_empty() {
        return None;
    }
    Some(entries)
}

/// Interaction reach for the pilot's accept/turn-in gates: the arranged
/// giver/turn-in point must be this close (3D yards), mirroring the 10 yd
/// hardening in `quest_object`.
const BENCH_QUEST_INTERACT_YD: f32 = 10.0;

/// Kill-credit verification restarts before the episode names `stuck`: the
/// skill may count kills the quest does not credit (wrong mobs), so each
/// restart re-baselines and the budget bounds the loop.
const BENCH_QUEST_KILL_RESTARTS: u32 = 3;

/// One accept-to-turn-in quest episode for the bench bot. The pilot owns
/// the phase machine and the travel steering; objective work runs through
/// real skills (`KillObjective` for kills, `QuestAdmin` recording pairs
/// around the driver-performed accept/turn-in verbs, per that skill's
/// driver-observes contract), and every gate is the real quest gate
/// (`quest_can_take`, relation membership, `can_complete_quest`,
/// reward-space check).
pub(crate) struct BenchQuestEpisode {
    quest_id: u32,
    phase: QuestPhase,
    kind: Option<QuestEpisodeKind>,
    kill_needed: u32,
    kill_runner: mangos_bots::SkillRunner,
    kill_started: bool,
    kill_restarts: u32,
    /// Whether the collect/gather `skill_start` pair was emitted (once
    /// per episode; the arm has no runner, so the pair attests the
    /// driver-performed loot work in the canonical vocabulary).
    collect_started: bool,
    /// Quest-item takes confirmed by the loot pilot this episode.
    collect_taken: u32,
    baseline_kills: u32,
    start_deaths: u32,
    start_s: f64,
    last_x: f32,
    last_y: f32,
    last_z: f32,
    last_pos_emit_s: f64,
    done: bool,
}

/// Episode phases: travel to the giver, work the objective, travel to the
/// turn-in. Accept and turn-in fire on arrival; `Done` only marks the
/// terminal outcome already emitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuestPhase {
    ToGiver,
    Objective,
    ToTurnin,
    Done,
}

/// Accept-gate verdict: the quest is already held, takeable (with the
/// packet-path invalid-reason code, 0 when clear), or blocked with a
/// static reason.
enum AcceptGate {
    Held,
    Turnin,
    Take { reason: u32 },
    Blocked(&'static str),
}

/// Turn-in-gate verdict: ready, or blocked with a static reason.
enum TurninGate {
    Ready,
    Blocked(&'static str),
}

/// Whether the episode restarts the skill after a combat interrupt (the
/// objective quartet plus the hub pair, whose counting/batching logic
/// would otherwise never run in a hot camp). A planner re-plan for one
/// skill: the planner restarts the same leg after the fight.
#[must_use]
pub(crate) fn bench_skill_restartable(name: &str) -> bool {
    matches!(
        name,
        "KillObjective"
            | "CollectObjectiveDrops"
            | "CollectObjectiveObjects"
            | "InteractObjective"
            | "QuestAdmin"
            | "TownTrip"
    )
}

/// 3D distance from the supplemented snapshot position to an arranged
/// point, in yards.
fn dist_yd(ctx: &mangos_bots::SituationContext, x: f32, y: f32, z: f32) -> f32 {
    ((ctx.pos_x - x).powi(2) + (ctx.pos_y - y).powi(2) + (ctx.pos_z - z).powi(2)).sqrt()
}

/// Human name for a `quest_can_take` invalid-reason code (the numeric
/// `INVALIDREASON_*` arms the packet path reports; the pilot records the
/// name so the trace reads without a header lookup).
fn take_reason_name(reason: u32) -> &'static str {
    match reason {
        2 => "blocked: quest failed (chain/level/log)",
        6 => "blocked: wrong race",
        13 => "blocked: already on quest",
        _ => "blocked: take rejected",
    }
}

/// Human name for a non-success skill outcome (the named failure reasons
/// are the stable bench vocabulary; interrupts name their preemptor).
fn skill_reason_name(outcome: &mangos_bots::SkillOutcome) -> &'static str {
    match outcome {
        mangos_bots::SkillOutcome::Success => "success",
        mangos_bots::SkillOutcome::Failed(reason) => match reason {
            mangos_bots::SkillFailure::PreconditionFailed => "precondition failed",
            mangos_bots::SkillFailure::Timeout => "timeout",
            mangos_bots::SkillFailure::Stuck => "stuck",
            mangos_bots::SkillFailure::TargetLost => "target lost",
        },
        mangos_bots::SkillOutcome::Interrupted { by } => match *by {
            "Combat" => "interrupted by combat",
            _ => "interrupted",
        },
    }
}

/// Parses a `BenchSkill.Hotspot` value (`"x,y,z"` yards). `None` is empty
/// or malformed (objective skills then fail preconditions honestly).
#[must_use]
pub(crate) fn parse_hotspot(raw: &str) -> Option<[f32; 3]> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parts = trimmed.split(',');
    let x: f32 = parts.next()?.trim().parse().ok()?;
    let y: f32 = parts.next()?.trim().parse().ok()?;
    let z: f32 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    if !x.is_finite() || !y.is_finite() || !z.is_finite() {
        return None;
    }
    Some([x, y, z])
}

/// Builds the configured skill. `from` is the bot's live position
/// (`Travel` origin); `corpse_recoverable` is the live corpse lookup
/// (`DeathRecovery` mode). `None` is an unknown skill name.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub(crate) fn bench_skill_for(
    name: &str,
    from: [f32; 3],
    hotspot: [f32; 3],
    needed: u32,
    turnins: u32,
    accepts: u32,
    player_class: u8,
    corpse_recoverable: bool,
    tune: &mangos_bots::BotTuning,
) -> Option<Box<dyn mangos_bots::BotSkill>> {
    match name {
        "Travel" => Some(Box::new(mangos_bots::Travel::new(from, hotspot, tune))),
        "Engage" => Some(Box::new(mangos_bots::Engage::new())),
        "Combat" => Some(Box::new(mangos_bots::Combat::for_class(player_class))),
        "Recover" => Some(Box::new(mangos_bots::Recover::new())),
        "KillObjective" => Some(Box::new(mangos_bots::KillObjective::new(
            hotspot, needed, tune,
        ))),
        "CollectObjectiveDrops" => Some(Box::new(mangos_bots::CollectObjectiveDrops::new(
            needed, tune,
        ))),
        "CollectObjectiveObjects" => Some(Box::new(mangos_bots::CollectObjectiveObjects::new(
            hotspot, needed, tune,
        ))),
        "InteractObjective" => Some(Box::new(mangos_bots::InteractObjective::new(needed, tune))),
        "EscortObjective" => Some(Box::new(mangos_bots::EscortObjective::new(tune))),
        "QuestAdmin" => Some(Box::new(mangos_bots::QuestAdmin::new(
            turnins, accepts, tune,
        ))),
        "TownTrip" => Some(Box::new(mangos_bots::TownTrip::new(tune))),
        "DeathRecovery" => Some(Box::new(mangos_bots::DeathRecovery::new(
            0,
            corpse_recoverable,
            tune,
        ))),
        "Disengage" => Some(Box::new(mangos_bots::Disengage::new())),
        _ => None,
    }
}

impl World {
    /// Bench-only live skill tick for one bot (called after the behavior
    /// run and the bench trace tick, so the skill observes the tick the
    /// behaviors just acted in). Default-off: returns after the gate when
    /// `BenchSkill.Enable` is unset or the bot is not the configured one.
    pub(super) fn update_bench_skill(
        &mut self,
        guid_low: u32,
        ctx: &mangos_bots::SituationContext,
    ) {
        if !self.config.bench_skill_enable {
            return;
        }
        let bot_name = self
            .player_name_race_of(guid_low)
            .map_or_else(|| format!("Bot{guid_low}"), |(name, _)| name);
        let configured_bot = self.config.bench_skill_bot.clone();
        if !bench_skill_gated(self.config.bench_skill_enable, &configured_bot, &bot_name) {
            return;
        }
        // The episode rides the existing trace: no BenchTrace, no skill.
        let trace_active = self
            .bots
            .get(&guid_low)
            .is_some_and(|bot| bot.bench.is_some());
        if !trace_active {
            return;
        }
        // Quest-episode mode (JEF-103 minimum quest pilot) takes over the
        // tick when `BenchSkill.Quest` names a quest; otherwise the
        // single-skill episode below runs.
        if bench_quest_active(
            self.config.bench_skill_enable,
            &configured_bot,
            &bot_name,
            self.config.bench_skill_quest,
        ) {
            self.update_bench_quest(guid_low, ctx);
            return;
        }
        let skill_name = self.config.bench_skill_skill.clone();
        if !bench_skill_known(&skill_name) {
            return;
        }
        let supp = self.bench_skill_snapshot(guid_low, ctx);
        let tune = self.config.bot_tuning.clone();
        let now_s = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map_or(0.0, super::BenchTrace::elapsed_s);
        // Driver verbs first (the HOW the skill observes this tick).
        self.bench_skill_drive(guid_low, &skill_name, &supp, &tune);
        // Then the runner: start attempts, ticks, terminal emission.
        self.bench_skill_tick_runner(guid_low, &skill_name, &supp, &tune, now_s);
    }

    /// Issues the per-tick driver verbs while the episode runs: `Travel`
    /// steers at the hotspot, `Engage` pulls when
    /// [`Engage::ready_to_pull`] turns true, `Combat` orders a live
    /// hunter pet onto the bot's current target (the headless bench
    /// has no client to send the pet-attack order; the order itself
    /// runs the production `pet_command` path). Everything else acts
    /// through the behavior layers; the skill observes.
    fn bench_skill_drive(
        &mut self,
        guid_low: u32,
        skill_name: &str,
        ctx: &mangos_bots::SituationContext,
        tune: &mangos_bots::BotTuning,
    ) {
        let active = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_skill.as_ref())
            .is_some_and(|episode| episode.started && !episode.done);
        if !active {
            return;
        }
        match skill_name {
            "Travel" => {
                let hotspot = parse_hotspot(&self.config.bench_skill_hotspot.clone())
                    .unwrap_or([ctx.pos_x, ctx.pos_y, ctx.pos_z]);
                let mut host = ActorBotHost {
                    world: self,
                    bot_low: guid_low,
                };
                <ActorBotHost<'_> as mangos_bots::BotHost>::move_point(
                    &mut host, hotspot[0], hotspot[1], hotspot[2],
                );
            }
            "Engage" if mangos_bots::Engage::ready_to_pull(ctx, tune) => {
                if let Some(target) = ctx.current_target {
                    self.bot_attack_start(guid_low, target);
                }
            }
            // Hunter Combat with a live pet: order the pet onto the
            // bot's current target through the production pet-command
            // path (same function the client opcode handler calls).
            // Bench-only and default-off with the episode; skipped when
            // the pet already has this victim so no order (or its
            // reaction packet) repeats every tick. Each issued order
            // leaves a `pet_attack` line so the trace shows the pet
            // acting, not just present.
            // DeathRecovery: give the waiting skill a real resurrection
            // move (see `bench_skill_drive_death_recovery`). Bench-only:
            // the arm runs only inside bench legs.
            "DeathRecovery" => {
                self.bench_skill_drive_death_recovery(guid_low, ctx);
            }
            "Combat" if ctx.player_class == 3 => {
                if let Some(target) = ctx.current_target {
                    let me = player_guid(guid_low);
                    let mut ordered_name: Option<String> = None;
                    if let Some(map_key) = self.player_map.get(&guid_low).copied()
                        && let Some(map) = self.maps.get_mut(&map_key)
                        && let Some(pet) = map.pet_of(me)
                        && map.pet_commanded_victim(pet) != Some(target)
                    {
                        map.pet_command(me, pet, mangos_map::pets::COMMAND_ATTACK, Some(target));
                        ordered_name = Some(map.object_name(target));
                    }
                    if let Some(target_name) = ordered_name {
                        self.drain_map_events();
                        let line = self
                            .bots
                            .get(&guid_low)
                            .and_then(|bot| bot.bench.as_ref())
                            .map(|bench| {
                                mangos_bots::bench_trace::pet_attack(
                                    bench.elapsed_s(),
                                    &bench.run_id.clone(),
                                    &bench.bot_name.clone(),
                                    bench.level,
                                    target.raw(),
                                    &target_name,
                                )
                            });
                        if let Some(line) = line
                            && let Some(bot) = self.bots.get_mut(&guid_low)
                            && let Some(bench) = bot.bench.as_mut()
                        {
                            bench.write_line(&self.log, &line);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// `DeathRecovery` resurrection move: release first (corpse-state dead
    /// becomes a graveyard ghost; no-op once released), then keep both
    /// recoveries armed while the ghost steers at the nearer goal. The
    /// corpse run reclaims near the corpse past the delay and the healer
    /// path rezzes through the NPC-talk path's range gate plus bones
    /// conversion (both map calls no-op until their conditions hold).
    fn bench_skill_drive_death_recovery(
        &mut self,
        guid_low: u32,
        ctx: &mangos_bots::SituationContext,
    ) {
        if !ctx.is_dead && !ctx.is_ghost {
            return;
        }
        let me = player_guid(guid_low);
        if let Some(map_key) = self.player_map.get(&guid_low).copied()
            && let Some(map) = self.maps.get_mut(&map_key)
        {
            map.repop_request(me);
        }
        // Destination first (owned values), so the steer host and the
        // verb borrows below never overlap. Both recoveries stay armed
        // every tick and the ghost steers at the nearer goal: a healer
        // next to the graveyard spawn rezzes in seconds, while a lone
        // corpse gets the full run. The skill completes on any rez.
        let mut dest: Option<(f32, f32, f32)> = None;
        let mut corpse: Option<ObjectGuid> = None;
        let mut healer: Option<ObjectGuid> = None;
        if ctx.is_ghost {
            let mut corpse_pos: Option<(f32, f32, f32)> = None;
            let mut healer_pos: Option<(f32, f32, f32)> = None;
            if ctx.corpse_recoverable
                && let Some(map_key) = self.player_map.get(&guid_low).copied()
                && let Some(map) = self.maps.get_mut(&map_key)
            {
                if let Some((pos, _, _)) = map.corpse_location_for(me) {
                    corpse_pos = Some((pos.x, pos.y, pos.z));
                }
                corpse = map.corpse_for_player(me);
            }
            if let Some(map_key) = self.player_map.get(&guid_low).copied()
                && let Some(map) = self.maps.get(&map_key)
            {
                let ghost = mangos_movement::movement_info::Position {
                    x: ctx.pos_x,
                    y: ctx.pos_y,
                    z: ctx.pos_z,
                    o: 0.0,
                };
                if let Some((npc, npos)) = map.nearest_spirit_healer(ghost) {
                    healer_pos = Some((npos.x, npos.y, npos.z));
                    healer = Some(npc);
                }
            }
            let dist_sq = |p: (f32, f32, f32)| {
                let dx = p.0 - ctx.pos_x;
                let dy = p.1 - ctx.pos_y;
                let dz = p.2 - ctx.pos_z;
                dx * dx + dy * dy + dz * dz
            };
            dest = match (corpse_pos, healer_pos) {
                (Some(c), Some(h)) => Some(if dist_sq(h) <= dist_sq(c) { h } else { c }),
                (Some(c), None) => Some(c),
                (None, Some(h)) => Some(h),
                (None, None) => None,
            };
        }
        if let Some((x, y, z)) = dest {
            let mut host = ActorBotHost {
                world: self,
                bot_low: guid_low,
            };
            <ActorBotHost<'_> as mangos_bots::BotHost>::move_point(&mut host, x, y, z);
        }
        if (corpse.is_some() || healer.is_some())
            && let Some(map_key) = self.player_map.get(&guid_low).copied()
            && let Some(map) = self.maps.get_mut(&map_key)
        {
            if let Some(corpse_guid) = corpse {
                map.reclaim_corpse(me, corpse_guid);
            }
            if let Some(npc) = healer
                && map.spirit_healer_position(me, npc).is_some()
            {
                map.spirit_healer_resurrect(me);
                map.spawn_corpse_bones_for(me);
            }
        }
    }

    /// Advances the episode runner: attempts `start` until preconditions
    /// hold live (or the start window expires), then ticks to terminal,
    /// emitting `skill_start`/`skill_end` into the bench trace.
    fn bench_skill_tick_runner(
        &mut self,
        guid_low: u32,
        skill_name: &str,
        ctx: &mangos_bots::SituationContext,
        tune: &mangos_bots::BotTuning,
        now_s: f64,
    ) {
        let tune_owned = tune.clone();
        let skill_owned = skill_name.to_owned();
        let first_seen_s = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_skill.as_ref())
            .map_or(now_s, |episode| episode.first_seen_s);
        if self
            .bots
            .get(&guid_low)
            .is_none_or(|bot| bot.bench_skill.is_none())
        {
            let baseline = self
                .bots
                .get(&guid_low)
                .and_then(|bot| bot.bench.as_ref())
                .map_or(0, |bench| bench.kills);
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                bot.bench_skill = Some(BenchSkillEpisode {
                    runner: mangos_bots::SkillRunner::new(),
                    first_seen_s,
                    started: false,
                    starts: 0,
                    done: false,
                    baseline_kills: baseline,
                });
            }
        }
        let (started, done) = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_skill.as_ref())
            .map_or((true, true), |episode| (episode.started, episode.done));
        if done {
            return;
        }
        if !started {
            // `Recover` waits for a latched need so the leg demonstrates
            // work, not a vacuous instant success at full bars. The
            // restartable quartet waits for a quiet tick so the counting
            // logic runs between fights instead of interrupting inside
            // the first one.
            let restartable = bench_skill_restartable(&skill_owned);
            let entry_held = (skill_owned == "Recover" && !Self::bench_skill_needs_work(ctx, tune))
                || (restartable && (ctx.in_combat || ctx.current_target.is_some()));
            if entry_held {
                if self.bench_skill_never_started(guid_low)
                    && now_s - first_seen_s >= BENCH_SKILL_START_WINDOW_S
                {
                    self.bench_skill_give_up(guid_low, &skill_owned, now_s);
                }
                return;
            }
            let skill = self.bench_skill_construct(ctx, &tune_owned, &skill_owned);
            let Some(skill) = skill else { return };
            let timeout_s = skill.timeout_s(&tune_owned);
            let start_ok = self
                .bots
                .get_mut(&guid_low)
                .and_then(|bot| bot.bench_skill.as_mut())
                .is_some_and(|episode| {
                    episode.runner.start(skill, ctx, &tune_owned, now_s).is_ok()
                });
            if start_ok {
                self.bench_skill_mark_started(guid_low, &skill_owned, timeout_s, now_s);
            } else if self.bench_skill_never_started(guid_low)
                && now_s - first_seen_s >= BENCH_SKILL_START_WINDOW_S
            {
                self.bench_skill_give_up(guid_low, &skill_owned, now_s);
            }
            return;
        }
        let done_record = self
            .bots
            .get_mut(&guid_low)
            .and_then(|bot| bot.bench_skill.as_mut())
            .and_then(|episode| episode.runner.tick(ctx, &tune_owned, now_s));
        if let Some(done_record) = done_record {
            let interrupted_by_combat = matches!(
                done_record.outcome,
                mangos_bots::SkillOutcome::Interrupted { by: "Combat" }
            );
            self.bench_skill_emit_end(guid_low, &skill_owned, done_record, now_s);
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(episode) = bot.bench_skill.as_mut() {
                    if interrupted_by_combat && bench_skill_restartable(&skill_owned) {
                        // Planner re-plan: back to the start gate with the
                        // baseline kept, so the next quiet tick restarts.
                        episode.started = false;
                    } else {
                        episode.done = true;
                    }
                }
            }
        }
    }

    /// Whether the live snapshot shows a latched `Recover` need (below
    /// the eat/drink thresholds for a mana user or below the eat
    /// threshold for warriors/rogues). Mirrors the skill's own
    /// thresholds without duplicating its channel logic.
    fn bench_skill_needs_work(
        ctx: &mangos_bots::SituationContext,
        tune: &mangos_bots::BotTuning,
    ) -> bool {
        let uses_mana = !matches!(ctx.player_class, 1 | 4);
        let needs_eat = ctx.health_pct < tune.recover_eat_below_health * 100.0;
        let needs_drink = uses_mana && ctx.mana_pct < tune.recover_drink_below_mana * 100.0;
        needs_eat || needs_drink
    }

    /// Constructs the configured skill against the supplemented snapshot
    /// (`Travel` origin, `DeathRecovery` corpse mode, class for `Combat`).
    fn bench_skill_construct(
        &self,
        ctx: &mangos_bots::SituationContext,
        tune: &mangos_bots::BotTuning,
        skill_name: &str,
    ) -> Option<Box<dyn mangos_bots::BotSkill>> {
        let hotspot = parse_hotspot(&self.config.bench_skill_hotspot)
            .unwrap_or([ctx.pos_x, ctx.pos_y, ctx.pos_z]);
        bench_skill_for(
            skill_name,
            [ctx.pos_x, ctx.pos_y, ctx.pos_z],
            hotspot,
            self.config.bench_skill_needed,
            self.config.bench_skill_hub_turnins,
            self.config.bench_skill_hub_accepts,
            ctx.player_class,
            // A fresh corpse has no corpse object until release spawns
            // one, so budget the corpse run it deterministically becomes;
            // a ghost with no corpse left takes the healer.
            ctx.corpse_recoverable || (ctx.is_dead && !ctx.is_ghost),
            tune,
        )
    }

    /// Supplements the tick snapshot with the skill-relevant fields the
    /// live loop leaves at defaults: live position/death/ghost/corpse/pet
    /// plus the arrangement (hotspot, counts, hub flags) from the
    /// `BenchSkill.*` keys. Kill credit comes from the live bench
    /// counters; drops, gathers, and hub work have no live pipeline and
    /// stay at zero by construction (see module docs).
    fn bench_skill_snapshot(
        &self,
        guid_low: u32,
        ctx: &mangos_bots::SituationContext,
    ) -> mangos_bots::SituationContext {
        use mangos_protocol::update_field_table::offsets;
        let mut supp = ctx.clone();
        let me = player_guid(guid_low);
        let mut pos = None;
        let mut alive = true;
        let mut ghost = false;
        let mut has_corpse = false;
        let mut has_pet = false;
        if let Some(map_key) = self.player_map.get(&guid_low).copied() {
            if let Some(map) = self.maps.get(&map_key) {
                if let Some(player) = map.player(me) {
                    let position = player.unit.world.position();
                    pos = Some((position.x, position.y, position.z));
                    alive = player.unit.is_alive();
                    ghost = player
                        .unit
                        .world
                        .object
                        .values()
                        .get_u32(offsets::PLAYER_FLAGS)
                        & PLAYER_FLAGS_GHOST
                        != 0;
                }
                has_corpse = map.corpse_for_player(me).is_some();
                has_pet = map.pet_of(me).is_some();
            }
        }
        if let Some((x, y, z)) = pos {
            supp.pos_x = x;
            supp.pos_y = y;
            supp.pos_z = z;
        }
        supp.is_dead = !alive;
        supp.is_ghost = ghost;
        supp.corpse_recoverable = has_corpse && !alive;
        if supp.player_class == 3 {
            supp.pet_needs_summon = !has_pet;
        }
        let kills = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map_or(0, |bench| bench.kills);
        // Quest-episode mode counts from its own baseline (the
        // single-skill episode is absent there); otherwise the legacy
        // single-skill baseline applies.
        let baseline = self
            .bots
            .get(&guid_low)
            .and_then(|bot| {
                bot.bench_quest.as_ref().map_or_else(
                    || {
                        bot.bench_skill
                            .as_ref()
                            .map(|episode| episode.baseline_kills)
                    },
                    |quest| Some(quest.baseline_kills),
                )
            })
            .unwrap_or(kills);
        let kills_since = kills.saturating_sub(baseline);
        let hotspot = parse_hotspot(&self.config.bench_skill_hotspot);
        supp.has_objective_hotspot = hotspot.is_some();
        if let Some([x, y, z]) = hotspot {
            supp.objective_hotspot_x = x;
            supp.objective_hotspot_y = y;
            supp.objective_hotspot_z = z;
        }
        supp.objective_done_count = if self.config.bench_skill_skill == "KillObjective" {
            kills_since
        } else {
            0
        };
        supp.objective_kills_since_drop = kills_since;
        supp.at_hub = self.config.bench_skill_at_hub;
        supp.hub_quest_turnins = self.config.bench_skill_hub_turnins;
        supp.hub_quest_accepts = self.config.bench_skill_hub_accepts;
        supp.needs_train = self.config.bench_skill_needs_train;
        supp
    }

    /// Whether the episode ever started an invocation (the give-up fires
    /// only before the first start, never after a restart cycle).
    fn bench_skill_never_started(&self, guid_low: u32) -> bool {
        self.bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_skill.as_ref())
            .is_none_or(|episode| episode.starts == 0)
    }

    /// Emits `skill_start` for a started invocation and marks the episode started.
    fn bench_skill_mark_started(
        &mut self,
        guid_low: u32,
        skill_name: &str,
        timeout_s: f32,
        now_s: f64,
    ) {
        let line = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map(|bench| {
                mangos_bots::bench_trace::skill_start(
                    now_s,
                    &bench.run_id.clone(),
                    &bench.bot_name.clone(),
                    bench.level,
                    skill_name,
                    timeout_s,
                )
            });
        if let Some(line) = line {
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(bench) = bot.bench.as_mut() {
                    bench.write_line(&self.log, &line);
                }
                if let Some(episode) = bot.bench_skill.as_mut() {
                    episode.started = true;
                    episode.starts = episode.starts.saturating_add(1);
                }
            }
        }
    }

    /// Emits the terminal `skill_end` for one invocation and closes the
    /// episode (single-invocation legs: the planner owns sequencing).
    fn bench_skill_emit_end(
        &mut self,
        guid_low: u32,
        skill_name: &str,
        done: mangos_bots::SkillDone,
        now_s: f64,
    ) {
        let line = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map(|bench| {
                mangos_bots::bench_trace::skill_end(
                    now_s,
                    &bench.run_id.clone(),
                    &bench.bot_name.clone(),
                    bench.level,
                    skill_name,
                    done,
                )
            });
        if let Some(line) = line {
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(bench) = bot.bench.as_mut() {
                    bench.write_line(&self.log, &line);
                }
            }
        }
    }

    /// Quest-episode tick (JEF-103 minimum quest pilot): one forced
    /// accept-to-turn-in episode for the bench bot, driven by the
    /// `BenchSkill.Quest*` keys. The pilot owns the phase machine and the
    /// travel steering; objective work runs through real skills (a live
    /// `KillObjective` for kill credit, `QuestAdmin` recording pairs
    /// around the driver-performed accept/turn-in verbs); every gate is
    /// the real quest gate. Default-off with the quest key: quest id 0
    /// never reaches here (the caller branches first).
    fn update_bench_quest(&mut self, guid_low: u32, ctx: &mangos_bots::SituationContext) {
        let quest_id = self.config.bench_skill_quest;
        let timeout_s = f64::from(self.config.bench_skill_quest_timeout_s);
        let now_s = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map_or(0.0, super::BenchTrace::elapsed_s);
        self.bench_quest_ensure(guid_low, quest_id, now_s);
        let done = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .is_none_or(|episode| episode.done);
        if done {
            return;
        }
        // Classify once from the template (data-driven; no per-quest
        // code). Unknown templates and drop/gather objectives resolve the
        // episode immediately with a blocked outcome and no log pollution.
        let kind = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .and_then(|episode| episode.kind);
        if kind.is_none() {
            self.bench_quest_open(guid_low, now_s);
            let still_open = self
                .bots
                .get(&guid_low)
                .and_then(|bot| bot.bench_quest.as_ref())
                .is_some_and(|episode| !episode.done && episode.kind.is_some());
            if !still_open {
                return;
            }
        }
        let supp = self.bench_skill_snapshot(guid_low, ctx);
        // Last-known live position, for the outcome line's stall evidence.
        if let Some(bot) = self.bots.get_mut(&guid_low) {
            if let Some(episode) = bot.bench_quest.as_mut() {
                episode.last_x = supp.pos_x;
                episode.last_y = supp.pos_y;
                episode.last_z = supp.pos_z;
            }
        }
        // Death ends the episode fast with evidence: the live
        // `DeathRecovery` is a stub (JEF-102 finding), so a dead bot
        // cannot continue the episode on its merits.
        if supp.is_dead || supp.is_ghost {
            self.bench_quest_finish(guid_low, "failed", "died", now_s);
            return;
        }
        let expired = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .is_some_and(|episode| now_s - episode.start_s >= timeout_s);
        if expired {
            self.bench_quest_finish(guid_low, "failed", "timeout", now_s);
            return;
        }
        let phase = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .map_or(QuestPhase::Done, |episode| episode.phase);
        match phase {
            QuestPhase::ToGiver => {
                let giver = parse_hotspot(&self.config.bench_skill_quest_giver);
                let Some([gx, gy, gz]) = giver else {
                    self.bench_quest_finish(guid_low, "failed", "no giver arranged", now_s);
                    return;
                };
                self.bench_quest_steer(guid_low, gx, gy, gz);
                self.bench_quest_telemetry(guid_low, &supp, "to_giver", [gx, gy, gz], now_s);
                if dist_yd(&supp, gx, gy, gz) <= BENCH_QUEST_INTERACT_YD {
                    self.bench_quest_accept(guid_low, now_s);
                }
            }
            QuestPhase::Objective => self.bench_quest_objective(guid_low, &supp, now_s),
            QuestPhase::ToTurnin => {
                let turnin = parse_hotspot(&self.config.bench_skill_quest_turnin);
                let Some([tx, ty, tz]) = turnin else {
                    self.bench_quest_finish(guid_low, "failed", "no turnin arranged", now_s);
                    return;
                };
                self.bench_quest_steer(guid_low, tx, ty, tz);
                self.bench_quest_telemetry(guid_low, &supp, "to_turnin", [tx, ty, tz], now_s);
                if dist_yd(&supp, tx, ty, tz) <= BENCH_QUEST_INTERACT_YD {
                    self.bench_quest_turnin(guid_low, now_s);
                }
            }
            QuestPhase::Done => {}
        }
    }

    /// Episode creation on the first tick: baselines come from the live
    /// bench counters so travel before the objective never counts.
    fn bench_quest_ensure(&mut self, guid_low: u32, quest_id: u32, now_s: f64) {
        if self
            .bots
            .get(&guid_low)
            .is_none_or(|bot| bot.bench_quest.is_none())
        {
            let (baseline_kills, start_deaths) = self
                .bots
                .get(&guid_low)
                .and_then(|bot| bot.bench.as_ref())
                .map_or((0, 0), |bench| (bench.kills, bench.deaths));
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                bot.bench_quest = Some(BenchQuestEpisode {
                    quest_id,
                    phase: QuestPhase::ToGiver,
                    kind: None,
                    kill_needed: 0,
                    kill_runner: mangos_bots::SkillRunner::new(),
                    kill_started: false,
                    kill_restarts: 0,
                    collect_started: false,
                    collect_taken: 0,
                    baseline_kills,
                    start_deaths,
                    start_s: now_s,
                    last_x: 0.0,
                    last_y: 0.0,
                    last_z: 0.0,
                    last_pos_emit_s: now_s,
                    done: false,
                });
            }
        }
    }

    /// Episode open: resolve the template and classify the objective. Sets
    /// the kind (and the kill count) or finishes blocked when the live
    /// server cannot run the objective on its merits.
    fn bench_quest_open(&mut self, guid_low: u32, now_s: f64) {
        let quest_id = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .map_or(0, |episode| episode.quest_id);
        let template = self
            .deps
            .world_stores
            .quest_templates
            .get(quest_id)
            .cloned();
        let Some(q) = template else {
            self.bench_quest_finish(guid_low, "blocked", "unknown quest", now_s);
            return;
        };
        let has_kill = q
            .req_creature_or_go_ids
            .iter()
            .zip(q.req_creature_or_go_counts.iter())
            .any(|(id, count)| *id != 0 && *count != 0);
        // Sourced items (courier quests: the accept grants `SrcItemId`,
        // covering the same requirement) need no loot pilot.
        let has_unsourced_item = q
            .req_item_ids
            .iter()
            .zip(q.req_item_counts.iter())
            .any(|(id, count)| *id != 0 && *count != 0 && *id != q.src_item_id);
        let gather_arranged = parse_gather_entries(&self.config.bench_skill_gather_entries)
            .is_some_and(|entries| !entries.is_empty());
        let kind = quest_episode_kind(has_kill, has_unsourced_item, gather_arranged);
        let kill_needed: u32 = q
            .req_creature_or_go_ids
            .iter()
            .zip(q.req_creature_or_go_counts.iter())
            .filter(|(id, _)| **id != 0)
            .map(|(_, count)| *count)
            .sum();
        if let Some(bot) = self.bots.get_mut(&guid_low) {
            if let Some(episode) = bot.bench_quest.as_mut() {
                episode.kind = Some(kind);
                episode.kill_needed = kill_needed;
            }
        }
    }

    /// Accept on arrival at the giver: real takeability gates, then the
    /// real `quest_add`. Already-held quests skip the verb; already-done
    /// quests resolve blocked fast.
    fn bench_quest_accept(&mut self, guid_low: u32, now_s: f64) {
        let quest_id = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .map_or(0, |episode| episode.quest_id);
        let session = self.player_session.get(&guid_low).copied();
        let starters_empty = self
            .deps
            .world_stores
            .quest_relations
            .starters_of(quest_id)
            .is_empty();
        if starters_empty {
            self.bench_quest_finish(guid_low, "blocked", "no starter relation", now_s);
            return;
        }
        let takeable = self
            .deps
            .world_stores
            .game_events
            .quest_takeable(quest_id, &self.game_events_active);
        if !takeable {
            self.bench_quest_finish(guid_low, "blocked", "event inactive", now_s);
            return;
        }
        // Read-only player checks first (status, chain, level); the
        // mutation below runs only once they all pass.
        match self.bench_quest_accept_gate(guid_low, quest_id) {
            AcceptGate::Blocked(reason) => {
                self.bench_quest_finish(guid_low, "blocked", reason, now_s);
            }
            AcceptGate::Held => {
                self.bench_quest_to_objective(guid_low);
            }
            AcceptGate::Turnin => {
                self.bench_quest_to_turnin(guid_low);
            }
            AcceptGate::Take { reason } => {
                if reason != 0 {
                    self.bench_quest_finish(guid_low, "blocked", take_reason_name(reason), now_s);
                    return;
                }
                let Some(session) = session else {
                    self.bench_quest_finish(guid_low, "failed", "no session", now_s);
                    return;
                };
                let template = self
                    .deps
                    .world_stores
                    .quest_templates
                    .get(quest_id)
                    .cloned();
                let Some(q) = template else {
                    self.bench_quest_finish(guid_low, "blocked", "unknown quest", now_s);
                    return;
                };
                if !self.quest_add(session, guid_low, &q) {
                    self.bench_quest_finish(guid_low, "failed", "accept rejected", now_s);
                    return;
                }
                self.bench_quest_record_admin(guid_low, 0, 1, now_s);
                self.bench_quest_to_objective(guid_low);
            }
        }
    }

    /// Read-only accept gates (status, chain, level): the take verb runs
    /// only once these all pass.
    fn bench_quest_accept_gate(&self, guid_low: u32, quest_id: u32) -> AcceptGate {
        self.player_map
            .get(&guid_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.player(player_guid(guid_low)))
            .map_or(AcceptGate::Blocked("no player"), |player| {
                if quest_rewarded(player, quest_id) {
                    return AcceptGate::Blocked("already rewarded");
                }
                if player.quest_status(quest_id) == QUEST_STATUS_INCOMPLETE {
                    return AcceptGate::Held;
                }
                // Resume: log-complete but unrewarded (banked across an
                // earlier leg that died before turn-in) goes straight to
                // turn-in; a fresh accept would reject 13 either way.
                if player.quest_status(quest_id) == QUEST_STATUS_COMPLETE {
                    return AcceptGate::Turnin;
                }
                let stores = &self.deps.world_stores;
                let Some(q) = stores.quest_templates.get(quest_id) else {
                    return AcceptGate::Blocked("unknown quest");
                };
                if !quest_satisfy_prev(player, q, &stores.quest_templates) {
                    return AcceptGate::Blocked("prev quest incomplete");
                }
                let mut reason = 0u32;
                if !quest_can_take(player, q, &stores.quest_templates, false, &mut reason) {
                    return AcceptGate::Take { reason };
                }
                AcceptGate::Take { reason: 0 }
            })
    }

    /// Objective phase: kill quests run a live `KillObjective` through a
    /// real `SkillRunner` (verified against the quest log afterwards);
    /// collect quests steer at the arranged hotspot while the loot pilot
    /// takes quest items out of real corpse/GO loot (verified against the
    /// quest log afterwards); accept-completable quests advance as soon
    /// as the log agrees.
    fn bench_quest_objective(
        &mut self,
        guid_low: u32,
        supp: &mangos_bots::SituationContext,
        now_s: f64,
    ) {
        let kind = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .and_then(|episode| episode.kind);
        if kind == Some(QuestEpisodeKind::NoCombat) {
            if self.bench_quest_log_complete(guid_low) {
                self.bench_quest_to_turnin(guid_low);
            } else {
                self.bench_quest_finish(guid_low, "failed", "incomplete after accept", now_s);
            }
            return;
        }
        if matches!(
            kind,
            Some(QuestEpisodeKind::CollectDrops | QuestEpisodeKind::CollectObjects)
        ) {
            self.bench_quest_collect_tick(guid_low, supp, now_s);
            return;
        }
        self.bench_quest_kill_tick(guid_low, supp, now_s);
    }

    /// Collect arm (loot + gather pilots): steer at the arranged
    /// hotspot while kills happen through the behavior layers, sweep
    /// real corpse/GO loot for the quest's items every tick, and advance
    /// as soon as the quest log agrees. Combat and recovery run through
    /// the behavior layers already ticking; the pilot observes.
    fn bench_quest_collect_tick(
        &mut self,
        guid_low: u32,
        supp: &mangos_bots::SituationContext,
        now_s: f64,
    ) {
        let hotspot = parse_hotspot(&self.config.bench_skill_hotspot);
        let Some([hx, hy, hz]) = hotspot else {
            self.bench_quest_finish(guid_low, "failed", "no hotspot arranged", now_s);
            return;
        };
        self.bench_quest_steer(guid_low, hx, hy, hz);
        self.bench_quest_telemetry(guid_low, supp, "to_hotspot", [hx, hy, hz], now_s);
        let kind = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .and_then(|episode| episode.kind);
        let skill_name = if kind == Some(QuestEpisodeKind::CollectObjects) {
            "CollectObjectiveObjects"
        } else {
            "CollectObjectiveDrops"
        };
        let started = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .is_some_and(|episode| episode.collect_started);
        if !started {
            let timeout_s = self.config.bot_tuning.skill_default_timeout_s;
            self.bench_quest_emit_start(guid_low, skill_name, timeout_s, now_s);
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(episode) = bot.bench_quest.as_mut() {
                    episode.collect_started = true;
                }
            }
        }
        // The loot pilot: real corpse/GO takes into the live inventory
        // through the real autostore path; granted quest items advance the
        // quest log through the existing store hook.
        let taken = self.bench_quest_sweep(guid_low);
        if taken > 0 {
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(episode) = bot.bench_quest.as_mut() {
                    episode.collect_taken = episode.collect_taken.saturating_add(taken);
                }
            }
        }
        // Corpse approach (drops arm only): ranged kills land outside
        // sweep range and nothing walks the bot to them — hunter/priest
        // 429 legs killed at 25y and banked nothing (R2S1). Out of
        // combat, steer at the nearest unswept corpse instead of idling
        // at the hotspot; the next sweep opens it on arrival. This
        // pilot never runs outside bench legs.
        if taken == 0 && kind == Some(QuestEpisodeKind::CollectDrops) && !supp.in_combat {
            let player = player_guid(guid_low);
            let corpse = self.player_map.get(&guid_low).copied().and_then(|key| {
                self.maps
                    .get(&key)
                    .and_then(|map| map.bench_nearest_unswept_corpse(player, 30.0))
            });
            if let Some((cx, cy, cz)) = corpse {
                self.bench_quest_steer(guid_low, cx, cy, cz);
                self.bench_quest_telemetry(guid_low, supp, "to_corpse", [cx, cy, cz], now_s);
            }
        }
        if self.bench_quest_log_complete(guid_low) {
            let done = mangos_bots::SkillDone {
                skill: skill_name,
                outcome: mangos_bots::SkillOutcome::Success,
                elapsed_s: 0.0,
                by: None,
            };
            self.bench_quest_emit_end(guid_low, skill_name, done, now_s);
            self.bench_quest_to_turnin(guid_low);
        }
    }

    /// One loot/gather sweep for the collect arm: the quest's unsourced
    /// item ids against live corpse loot (plus the arranged GO entries
    /// for the gather arm) through the real loot path. Returns the
    /// confirmed take count this tick.
    fn bench_quest_sweep(&mut self, guid_low: u32) -> u32 {
        let quest_id = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .map_or(0, |episode| episode.quest_id);
        let kind = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .and_then(|episode| episode.kind);
        let want_items =
            self.deps
                .world_stores
                .quest_templates
                .get(quest_id)
                .map_or(Vec::new(), |q| {
                    q.req_item_ids
                        .iter()
                        .zip(q.req_item_counts.iter())
                        .filter(|(id, count)| **id != 0 && **count != 0 && **id != q.src_item_id)
                        .map(|(id, _)| *id)
                        .collect()
                });
        if want_items.is_empty() {
            return 0;
        }
        let go_entries: Vec<u32> = if kind == Some(QuestEpisodeKind::CollectObjects) {
            parse_gather_entries(&self.config.bench_skill_gather_entries).unwrap_or_default()
        } else {
            Vec::new()
        };
        let map_key = self.player_map.get(&guid_low).copied();
        let player = player_guid(guid_low);
        let Some(map_key) = map_key else {
            return 0;
        };
        let Some(map) = self.maps.get_mut(&map_key) else {
            return 0;
        };
        u32::try_from(
            map.bench_collect_sweep(player, &want_items, &go_entries)
                .len(),
        )
        .unwrap_or(u32::MAX)
    }

    /// Kill arm: steer at the arranged hotspot while a real
    /// `KillObjective` counts live kills through the supplemented
    /// snapshot (kill credit itself is the server's real
    /// `quest_kill_credit` path).
    fn bench_quest_kill_tick(
        &mut self,
        guid_low: u32,
        supp: &mangos_bots::SituationContext,
        now_s: f64,
    ) {
        let hotspot = parse_hotspot(&self.config.bench_skill_hotspot);
        let Some([hx, hy, hz]) = hotspot else {
            self.bench_quest_finish(guid_low, "failed", "no hotspot arranged", now_s);
            return;
        };
        self.bench_quest_steer(guid_low, hx, hy, hz);
        self.bench_quest_telemetry(guid_low, supp, "to_hotspot", [hx, hy, hz], now_s);
        let tune = self.config.bot_tuning.clone();
        let started = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .is_some_and(|episode| episode.kill_started);
        if !started {
            let needed = self
                .bots
                .get(&guid_low)
                .and_then(|bot| bot.bench_quest.as_ref())
                .map_or(0, |episode| episode.kill_needed);
            let skill = mangos_bots::KillObjective::new([hx, hy, hz], needed, &tune);
            let timeout_s = mangos_bots::BotSkill::timeout_s(&skill, &tune);
            let current_kills = self
                .bots
                .get(&guid_low)
                .and_then(|bot| bot.bench.as_ref())
                .map_or(0, |bench| bench.kills);
            let start_ok = self
                .bots
                .get_mut(&guid_low)
                .and_then(|bot| bot.bench_quest.as_mut())
                .is_some_and(|episode| {
                    // Re-baseline at each invocation start so travel kills
                    // never count toward the objective need.
                    episode.baseline_kills = current_kills;
                    episode
                        .kill_runner
                        .start(Box::new(skill), supp, &tune, now_s)
                        .is_ok()
                });
            if !start_ok {
                self.bench_quest_finish(guid_low, "failed", "objective start refused", now_s);
                return;
            }
            self.bench_quest_emit_start(guid_low, "KillObjective", timeout_s, now_s);
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(episode) = bot.bench_quest.as_mut() {
                    episode.kill_started = true;
                }
            }
        }
        let done_record = self
            .bots
            .get_mut(&guid_low)
            .and_then(|bot| bot.bench_quest.as_mut())
            .and_then(|episode| episode.kill_runner.tick(supp, &tune, now_s));
        let Some(done_record) = done_record else {
            return;
        };
        let interrupted_by_combat = matches!(
            done_record.outcome,
            mangos_bots::SkillOutcome::Interrupted { by: "Combat" }
        );
        self.bench_quest_emit_end(guid_low, "KillObjective", done_record, now_s);
        if interrupted_by_combat {
            // Planner re-plan: back to the start gate with the episode
            // kill baseline kept, so the next quiet tick restarts.
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(episode) = bot.bench_quest.as_mut() {
                    episode.kill_started = false;
                }
            }
            return;
        }
        if !matches!(done_record.outcome, mangos_bots::SkillOutcome::Success) {
            let reason = skill_reason_name(&done_record.outcome);
            self.bench_quest_finish(guid_low, "failed", reason, now_s);
            return;
        }
        // The skill counted kills; only quest-log credit advances the
        // episode. Wrong-mob kills restart against a fresh baseline, and
        // the restart budget bounds the loop.
        if self.bench_quest_log_complete(guid_low) {
            self.bench_quest_to_turnin(guid_low);
            return;
        }
        let restarts = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .map_or(0, |episode| episode.kill_restarts);
        if restarts >= BENCH_QUEST_KILL_RESTARTS {
            self.bench_quest_finish(guid_low, "failed", "stuck: no quest credit", now_s);
            return;
        }
        let current_kills = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map_or(0, |bench| bench.kills);
        if let Some(bot) = self.bots.get_mut(&guid_low) {
            if let Some(episode) = bot.bench_quest.as_mut() {
                episode.kill_started = false;
                episode.kill_restarts = restarts + 1;
                episode.baseline_kills = current_kills;
            }
        }
    }

    /// Turn-in on arrival: real completion and reward-space gates, then
    /// the real `quest_reward` payout (XP, money, items are all live).
    fn bench_quest_turnin(&mut self, guid_low: u32, now_s: f64) {
        let quest_id = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .map_or(0, |episode| episode.quest_id);
        let session = self.player_session.get(&guid_low).copied();
        let enders_empty = self
            .deps
            .world_stores
            .quest_relations
            .enders_of(quest_id)
            .is_empty();
        if enders_empty {
            self.bench_quest_finish(guid_low, "blocked", "no ender relation", now_s);
            return;
        }
        if let TurninGate::Blocked(reason) = self.bench_quest_turnin_gate(guid_low, quest_id) {
            self.bench_quest_finish(guid_low, "failed", reason, now_s);
            return;
        }
        let Some(session) = session else {
            self.bench_quest_finish(guid_low, "failed", "no session", now_s);
            return;
        };
        let template = self
            .deps
            .world_stores
            .quest_templates
            .get(quest_id)
            .cloned();
        let Some(q) = template else {
            self.bench_quest_finish(guid_low, "blocked", "unknown quest", now_s);
            return;
        };
        // No NPC guid is resolvable bench-side (no creature enumeration
        // on the map API); the empty guid skips only the AV hook and the
        // script seams keyed on the ender, which never fire for
        // Silverpine episode quests. Distance to the arranged turn-in
        // point plus the relation check above is the ender gate.
        self.quest_reward(session, guid_low, ObjectGuid::EMPTY, &q, 0, true);
        self.bench_quest_record_admin(guid_low, 1, 0, now_s);
        self.bench_quest_emit_turned_in(guid_low, quest_id, now_s);
        self.bench_quest_finish(guid_low, "success", "turned in", now_s);
    }

    /// Read-only turn-in gates (relation, completion, reward space): the
    /// payout verb runs only once these all pass. An already-`COMPLETE`
    /// log (the server flips it at accept/kill completion) skips the
    /// transition check and goes straight to the reward-space gate.
    fn bench_quest_turnin_gate(&mut self, guid_low: u32, quest_id: u32) -> TurninGate {
        if !self.bench_quest_log_complete(guid_low) {
            return TurninGate::Blocked("incomplete at turnin");
        }
        self.player_map
            .get(&guid_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(guid_low)))
            .map_or(TurninGate::Blocked("no player"), |player| {
                let stores = &self.deps.world_stores;
                let Some(q) = stores.quest_templates.get(quest_id) else {
                    return TurninGate::Blocked("unknown quest");
                };
                let mut reason = 0u32;
                if !matches!(
                    quest_can_reward_choice(
                        player,
                        q,
                        &stores.quest_templates,
                        &stores.item_prototypes,
                        0,
                        &mut reason,
                    ),
                    QuestRewardSpace::Fits
                ) {
                    return TurninGate::Blocked("reward blocked");
                }
                TurninGate::Ready
            })
    }

    /// Position telemetry for the pilot's travel legs: one `quest_pos`
    /// line every 30 s with the live position, phase, and distance to the
    /// phase target, so a stalled traversal names where it wedged. Bench
    /// volume is bounded (two lines per minute per leg).
    fn bench_quest_telemetry(
        &mut self,
        guid_low: u32,
        supp: &mangos_bots::SituationContext,
        phase: &str,
        target: [f32; 3],
        now_s: f64,
    ) {
        let [tx, ty, tz] = target;
        let due = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .is_some_and(|episode| now_s - episode.last_pos_emit_s >= 30.0);
        if !due {
            return;
        }
        let line = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map(|bench| {
                format!(
                    "{{\"t\":{now_s:.1},\"run_id\":\"{}\",\"bot\":\"{}\",\"event\":\"quest_pos\",\"level\":{},\"quest\":{},\"phase\":\"{phase}\",\"x\":{:.1},\"y\":{:.1},\"z\":{:.1},\"dist\":{:.1}}}",
                    mangos_bots::bench_trace::esc(&bench.run_id.clone()),
                    mangos_bots::bench_trace::esc(&bench.bot_name.clone()),
                    bench.level,
                    self.bots
                        .get(&guid_low)
                        .and_then(|bot| bot.bench_quest.as_ref())
                        .map_or(0, |episode| episode.quest_id),
                    supp.pos_x,
                    supp.pos_y,
                    supp.pos_z,
                    dist_yd(supp, tx, ty, tz),
                )
            });
        if let Some(line) = line {
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(bench) = bot.bench.as_mut() {
                    bench.write_line(&self.log, &line);
                }
                if let Some(episode) = bot.bench_quest.as_mut() {
                    episode.last_pos_emit_s = now_s;
                }
            }
        }
    }

    /// Pilot steering (driver verb, like the single-skill `Travel` verb):
    /// point the bot at the phase target each tick. Combat and recovery
    /// run through the behavior layers already ticking; the skill
    /// observes.
    fn bench_quest_steer(&mut self, guid_low: u32, x: f32, y: f32, z: f32) {
        let mut host = ActorBotHost {
            world: self,
            bot_low: guid_low,
        };
        <ActorBotHost<'_> as mangos_bots::BotHost>::move_point(&mut host, x, y, z);
    }

    /// Whether the quest log agrees the objective is complete: the
    /// server flips accept- and kill-completed quests to `COMPLETE`
    /// itself (`quest_add` and the kill-credit tail), so an already-
    /// `COMPLETE` log counts alongside the real `can_complete_quest`
    /// transition check. Read-only here.
    fn bench_quest_log_complete(&mut self, guid_low: u32) -> bool {
        let quest_id = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench_quest.as_ref())
            .map_or(0, |episode| episode.quest_id);
        let status = self
            .player_map
            .get(&guid_low)
            .copied()
            .and_then(|map_id| self.maps.get(&map_id))
            .and_then(|map| map.player(player_guid(guid_low)))
            .map_or(0, |player| player.quest_status(quest_id));
        if status == QUEST_STATUS_COMPLETE {
            return true;
        }
        self.player_map
            .get(&guid_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(guid_low)))
            .and_then(|player| {
                let stores = &self.deps.world_stores;
                stores
                    .quest_templates
                    .get(quest_id)
                    .map(|q| player.can_complete_quest(q))
            })
            .unwrap_or(false)
    }

    /// Advance to the objective phase (accept done or quest already held).
    fn bench_quest_to_objective(&mut self, guid_low: u32) {
        if let Some(bot) = self.bots.get_mut(&guid_low) {
            if let Some(episode) = bot.bench_quest.as_mut() {
                episode.phase = QuestPhase::Objective;
            }
        }
    }

    /// Advance to the turn-in phase (objective verified complete).
    fn bench_quest_to_turnin(&mut self, guid_low: u32) {
        if let Some(bot) = self.bots.get_mut(&guid_low) {
            if let Some(episode) = bot.bench_quest.as_mut() {
                episode.phase = QuestPhase::ToTurnin;
            }
        }
    }

    /// `QuestAdmin` recording pair around a driver-performed verb (accept
    /// or turn-in): the verb ran this tick through the real quest gates,
    /// and the skill pair attests it in the canonical vocabulary, per the
    /// skill's driver-performs contract. Preconditions hold by
    /// construction (alive at the arranged hub point, batch just drained).
    fn bench_quest_record_admin(&mut self, guid_low: u32, turnins: u32, accepts: u32, now_s: f64) {
        let timeout_s = self.config.bot_tuning.skill_default_timeout_s;
        self.bench_quest_emit_start(guid_low, "QuestAdmin", timeout_s, now_s);
        // The batch the driver just performed.
        let _ = (turnins, accepts);
        self.bench_quest_emit_end(
            guid_low,
            "QuestAdmin",
            mangos_bots::SkillDone {
                skill: "QuestAdmin",
                outcome: mangos_bots::SkillOutcome::Success,
                elapsed_s: 0.0,
                by: None,
            },
            now_s,
        );
    }

    /// `skill_start` for a quest-pilot sub-skill (mirrors
    /// `bench_skill_mark_started`, which flips the single-skill episode
    /// flags the quest pilot does not carry).
    fn bench_quest_emit_start(
        &mut self,
        guid_low: u32,
        skill_name: &str,
        timeout_s: f32,
        now_s: f64,
    ) {
        let line = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map(|bench| {
                mangos_bots::bench_trace::skill_start(
                    now_s,
                    &bench.run_id.clone(),
                    &bench.bot_name.clone(),
                    bench.level,
                    skill_name,
                    timeout_s,
                )
            });
        if let Some(line) = line {
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(bench) = bot.bench.as_mut() {
                    bench.write_line(&self.log, &line);
                }
            }
        }
    }

    /// `skill_end` for a quest-pilot sub-skill (mirrors
    /// `bench_skill_emit_end` without the single-skill episode flags).
    fn bench_quest_emit_end(
        &mut self,
        guid_low: u32,
        skill_name: &str,
        done: mangos_bots::SkillDone,
        now_s: f64,
    ) {
        let line = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map(|bench| {
                mangos_bots::bench_trace::skill_end(
                    now_s,
                    &bench.run_id.clone(),
                    &bench.bot_name.clone(),
                    bench.level,
                    skill_name,
                    done,
                )
            });
        if let Some(line) = line {
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(bench) = bot.bench.as_mut() {
                    bench.write_line(&self.log, &line);
                }
            }
        }
    }

    /// `quest_turned_in` line for a live turn-in (oracle vocabulary; the
    /// payout XP is the live `reward_quest_xp` amount when readable).
    fn bench_quest_emit_turned_in(&mut self, guid_low: u32, quest_id: u32, now_s: f64) {
        let line = self
            .bots
            .get(&guid_low)
            .and_then(|bot| bot.bench.as_ref())
            .map(|bench| {
                mangos_bots::bench_trace::quest_turned_in(
                    now_s,
                    &bench.run_id.clone(),
                    &bench.bot_name.clone(),
                    bench.level,
                    quest_id,
                    0,
                )
            });
        if let Some(line) = line {
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(bench) = bot.bench.as_mut() {
                    bench.write_line(&self.log, &line);
                }
            }
        }
    }

    /// Terminal `quest_episode` outcome line: per-quest completion time,
    /// deaths, and kill count in the shape the learned-cost loop
    /// consumes (JEF-105), then the episode closes. A started collect
    /// arm closes its `skill_start` here with the terminal reason, so
    /// every collect pair in the trace has an end.
    fn bench_quest_finish(&mut self, guid_low: u32, outcome: &str, reason: &str, now_s: f64) {
        // The success path already emitted its end alongside the
        // turn-in advance; only terminal-fail paths close the pair here.
        let collect_open = if outcome == "success" {
            None
        } else {
            self.bots.get(&guid_low).and_then(|bot| {
                bot.bench_quest.as_ref().and_then(|episode| {
                    if !episode.collect_started || episode.done {
                        return None;
                    }
                    match episode.kind {
                        Some(QuestEpisodeKind::CollectDrops) => Some("CollectObjectiveDrops"),
                        Some(QuestEpisodeKind::CollectObjects) => Some("CollectObjectiveObjects"),
                        _ => None,
                    }
                })
            })
        };
        if let Some(skill_name) = collect_open {
            let failure = if reason == "timeout" {
                mangos_bots::SkillFailure::Timeout
            } else {
                mangos_bots::SkillFailure::Stuck
            };
            self.bench_quest_emit_end(
                guid_low,
                skill_name,
                mangos_bots::SkillDone {
                    skill: skill_name,
                    outcome: mangos_bots::SkillOutcome::Failed(failure),
                    elapsed_s: 0.0,
                    by: None,
                },
                now_s,
            );
        }
        let record = self.bots.get(&guid_low).and_then(|bot| {
            bot.bench.as_ref().map(|bench| {
                let start_s = bot
                    .bench_quest
                    .as_ref()
                    .map_or(now_s, |episode| episode.start_s);
                let quest_id = bot
                    .bench_quest
                    .as_ref()
                    .map_or(0, |episode| episode.quest_id);
                let (start_deaths, lx, ly, lz) =
                    bot.bench_quest
                        .as_ref()
                        .map_or((bench.deaths, 0.0, 0.0, 0.0), |episode| {
                            (
                                episode.start_deaths,
                                episode.last_x,
                                episode.last_y,
                                episode.last_z,
                            )
                        });
                (
                    bench.run_id.clone(),
                    bench.bot_name.clone(),
                    bench.level,
                    quest_id,
                    bench.deaths.saturating_sub(start_deaths),
                    bench.kills,
                    now_s - start_s,
                    lx,
                    ly,
                    lz,
                )
            })
        });
        if let Some((run_id, bot_name, level, quest_id, deaths, kills, elapsed_s, lx, ly, lz)) =
            record
        {
            let line = format!(
                "{{\"t\":{now_s:.1},\"run_id\":\"{}\",\"bot\":\"{}\",\"event\":\"quest_episode\",\"level\":{level},\"quest\":{quest_id},\"outcome\":\"{outcome}\",\"reason\":\"{}\",\"elapsed_s\":{elapsed_s:.1},\"deaths\":{deaths},\"kills\":{kills},\"pos\":[{lx:.1},{ly:.1},{lz:.1}]}}",
                mangos_bots::bench_trace::esc(&run_id),
                mangos_bots::bench_trace::esc(&bot_name),
                mangos_bots::bench_trace::esc(reason),
            );
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if let Some(bench) = bot.bench.as_mut() {
                    bench.write_line(&self.log, &line);
                }
                if let Some(episode) = bot.bench_quest.as_mut() {
                    episode.done = true;
                    episode.phase = QuestPhase::Done;
                }
            }
        }
    }

    /// Start-window expiry: the skill never met its preconditions live.
    /// Emits a `skill_start` + `skill_end(failed/precondition_failed)`
    /// pair so the leg still leaves a real-server episode, then closes.
    fn bench_skill_give_up(&mut self, guid_low: u32, skill_name: &str, now_s: f64) {
        let Some(canonical) = mangos_bots::skill::SKILL_NAMES
            .iter()
            .copied()
            .find(|known| *known == skill_name)
        else {
            return;
        };
        let timeout_s = self.config.bot_tuning.skill_default_timeout_s;
        self.bench_skill_mark_started(guid_low, canonical, timeout_s, now_s);
        self.bench_skill_emit_end(
            guid_low,
            canonical,
            mangos_bots::SkillDone {
                skill: canonical,
                outcome: mangos_bots::SkillOutcome::Failed(
                    mangos_bots::SkillFailure::PreconditionFailed,
                ),
                elapsed_s: 0.0,
                by: None,
            },
            now_s,
        );
        if let Some(bot) = self.bots.get_mut(&guid_low) {
            if let Some(episode) = bot.bench_skill.as_mut() {
                episode.done = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BENCH_QUEST_INTERACT_YD, BENCH_QUEST_KILL_RESTARTS, QuestEpisodeKind, bench_quest_active,
        bench_skill_for, bench_skill_gated, bench_skill_known, bench_skill_restartable,
        parse_gather_entries, parse_hotspot, quest_episode_kind,
    };

    #[test]
    fn gate_is_default_off() {
        assert!(!bench_skill_gated(false, "Brannock", "Brannock"));
        assert!(!bench_skill_gated(true, "", "Brannock"));
        assert!(!bench_skill_gated(true, "Brannock", "Selvara"));
        assert!(bench_skill_gated(true, "Brannock", "Brannock"));
    }

    #[test]
    fn every_canonical_skill_constructs() {
        let tune = mangos_bots::BotTuning::default();
        for name in mangos_bots::skill::SKILL_NAMES {
            assert!(
                bench_skill_for(name, [0.0; 3], [1.0, 2.0, 3.0], 10, 2, 2, 1, true, &tune,)
                    .is_some(),
                "{name} must construct"
            );
            assert!(bench_skill_known(name), "{name} must be known");
        }
        assert!(!bench_skill_known("Fishing"));
        assert!(
            bench_skill_for(
                "Fishing",
                [0.0; 3],
                [1.0, 2.0, 3.0],
                10,
                2,
                2,
                1,
                true,
                &tune,
            )
            .is_none()
        );
    }

    #[test]
    fn only_objective_and_hub_legs_restart() {
        for name in [
            "KillObjective",
            "CollectObjectiveDrops",
            "CollectObjectiveObjects",
            "InteractObjective",
            "QuestAdmin",
            "TownTrip",
        ] {
            assert!(bench_skill_restartable(name), "{name} must restart");
        }
        for name in mangos_bots::skill::SKILL_NAMES.iter().filter(|name| {
            !matches!(
                **name,
                "KillObjective"
                    | "CollectObjectiveDrops"
                    | "CollectObjectiveObjects"
                    | "InteractObjective"
                    | "QuestAdmin"
                    | "TownTrip"
            )
        }) {
            assert!(!bench_skill_restartable(name), "{name} must not restart");
        }
    }

    #[test]
    fn quest_mode_needs_quest_id_and_bot_match() {
        assert!(!bench_quest_active(false, "Brannock", "Brannock", 421));
        assert!(!bench_quest_active(true, "", "Brannock", 421));
        assert!(!bench_quest_active(true, "Brannock", "Selvara", 421));
        assert!(!bench_quest_active(true, "Brannock", "Brannock", 0));
        assert!(bench_quest_active(true, "Brannock", "Brannock", 421));
    }

    #[test]
    fn quest_kind_classifies_from_template_facts() {
        // Kill requirements (even with item arms) run the kill pilot.
        assert_eq!(
            quest_episode_kind(true, false, false),
            QuestEpisodeKind::Kill
        );
        assert_eq!(quest_episode_kind(true, true, true), QuestEpisodeKind::Kill);
        // Unsourced item-only requirements run the loot pilot, or the
        // gather pilot when GO entries are arranged.
        assert_eq!(
            quest_episode_kind(false, true, false),
            QuestEpisodeKind::CollectDrops
        );
        assert_eq!(
            quest_episode_kind(false, true, true),
            QuestEpisodeKind::CollectObjects
        );
        // Sourced (courier) and talk quests need no objective work.
        assert_eq!(
            quest_episode_kind(false, false, false),
            QuestEpisodeKind::NoCombat
        );
        assert_eq!(
            quest_episode_kind(false, false, true),
            QuestEpisodeKind::NoCombat
        );
    }

    #[test]
    fn gather_entries_parse_comma_ids_only() {
        assert_eq!(parse_gather_entries(""), None);
        assert_eq!(parse_gather_entries("  "), None);
        assert_eq!(parse_gather_entries("1571,1696"), Some(vec![1571, 1696]));
        assert_eq!(
            parse_gather_entries(" 1571 , 1696 "),
            Some(vec![1571, 1696])
        );
        assert_eq!(parse_gather_entries("1571,x"), None);
        assert_eq!(parse_gather_entries("1571,"), None);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact decimal-literal round-trip
    fn quest_interact_reach_is_ten_yards() {
        assert_eq!(BENCH_QUEST_INTERACT_YD, 10.0);
        assert_eq!(BENCH_QUEST_KILL_RESTARTS, 3);
    }

    #[test]
    fn hotspot_parses_xyz_only() {
        assert_eq!(parse_hotspot("1.5,-2.0,3.25"), Some([1.5, -2.0, 3.25]));
        assert_eq!(parse_hotspot(""), None);
        assert_eq!(parse_hotspot("1,2"), None);
        assert_eq!(parse_hotspot("1,2,3,4"), None);
        assert_eq!(parse_hotspot("a,b,c"), None);
        assert_eq!(parse_hotspot("1,2,NaN"), None);
    }
}
