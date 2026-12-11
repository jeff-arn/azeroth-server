//! External tunable set for the leveling hill-climb.
//!
//! Decision 1 (`docs/BOT_LEVELING_DESIGN.md`): the learned layer is global
//! or per-class weights only, never per-zone. This struct is that layer's
//! foundation: one set of numbers, global fields plus per-class-named
//! fields, with no zone key anywhere. Later slices extend the set; they do
//! not add a second one.
//!
//! Defaults reproduce the pre-tuning literals exactly, so a default
//! `BotTuning` changes no bot behavior. Overrides arrive through the
//! `BotTuning.*` config keys (bench driver sets them per episode);
//! production configs ship no overrides. The active set is recorded in
//! the trace's `run_start` event, so every score in the JSONL is
//! reproducible from the trace alone.

use crate::role::BotRole;

/// Role-group index into a weight array: tank, healer, melee, ranged.
/// Mirrors the argument order of `role_config::weight`.
#[must_use]
pub fn role_group(role: BotRole) -> usize {
    match role {
        BotRole::Tank => 0,
        BotRole::Healer => 1,
        BotRole::RangeDps => 3,
        _ => 2, // MeleeDps + Invalid fallback
    }
}

/// Parse a four-float weight row (`"tank,healer,melee,ranged"`).
/// Malformed input yields the default, like `Config::float_default`.
#[must_use]
pub fn parse_weights(raw: &str, default: [f32; 4]) -> [f32; 4] {
    let mut out = [0.0f32; 4];
    let mut parts = raw.split(',');
    for value in &mut out {
        match parts.next().map(str::trim).map(str::parse::<f32>) {
            Some(Ok(parsed)) => *value = parsed,
            _ => return default,
        }
    }
    // Trailing content is ignored: extra values are a forward-compat
    // allowance, not an error.
    out
}

/// Solo-bench combat core: the score levels, gates, and role weights the
/// tracer's `plan` events actually observe. Field order is the `to_json`
/// order; keep both in sync.
#[derive(Clone, Debug, PartialEq)]
pub struct BotTuning {
    // === `SelfPreserve` ===
    /// Health at/below which `SelfPreserve` scores (was 20.0).
    pub preserve_below: f32,
    /// `SelfPreserve` base score (was 90.0).
    pub preserve_base: f32,
    /// `SelfPreserve` urgency slope per missing point (was 0.25).
    pub preserve_slope: f32,
    // === `Interrupt` ===
    /// `Interrupt` score on a patterned cast (was 90.0).
    pub interrupt_pattern: f32,
    /// `Interrupt` base score (was 85.0).
    pub interrupt_base: f32,
    // === `ExecuteTarget` ===
    /// Target health at/below which `ExecuteTarget` scores (was 20.0).
    pub execute_below: f32,
    /// `ExecuteTarget` score (was 65.0).
    pub execute_score: f32,
    // === `ApplyDots` ===
    /// Target health above which `ApplyDots` scores (was 30.0).
    pub dots_above: f32,
    /// `ApplyDots` score (was 55.0).
    pub dots_score: f32,
    // === `AoeDamage` ===
    /// Minimum enemies for `AoeDamage` to score (was 3).
    pub aoe_min_enemies: u8,
    /// Enemy search radius in yards (was 10.0).
    pub aoe_radius: f32,
    /// `AoeDamage` score (was 55.0).
    pub aoe_score: f32,
    // === `DirectDamage` ===
    /// `DirectDamage` score (was 45.0).
    pub direct_score: f32,
    // === Role weights: [tank, healer, melee, ranged] ===
    pub w_self_preserve: [f32; 4],
    pub w_interrupt: [f32; 4],
    pub w_execute: [f32; 4],
    pub w_dots: [f32; 4],
    pub w_aoe: [f32; 4],
    pub w_direct: [f32; 4],
    // === Per-class exemplar: hunter pet management ===
    /// `HunterPetManage` score (was 55.0).
    pub hunter_pet_score: f32,
    /// `HunterPetManage` combat weight (was 1.0).
    pub w_hunter_pet: f32,
    /// `HunterPetManage` out-of-combat weight (was 1.0).
    pub w_hunter_pet_ooc: f32,
    // === Skill contract framework (JEF-93) ===
    /// Default skill timeout in seconds. Global only, never per-zone:
    /// individual skills override `BotSkill::timeout_s` when the climb
    /// needs a per-skill number. Default 30.0 is a fresh tunable (no
    /// pre-tuning literal to reproduce).
    pub skill_default_timeout_s: f32,
    // === Survival and movement skills (JEF-94) ===
    // All global, never per-zone (Decision 1). Oracle mirrors noted.
    /// Distance at/above which Travel mounts (oracle has no mount model;
    /// bench estimate in yards). Default 60.0.
    pub travel_mount_within_yd: f32,
    /// Distance at/above which Travel takes a flight path instead of
    /// riding. Default 800.0.
    pub travel_flight_above_yd: f32,
    /// Ticks without snapshot progress before Travel fails stuck.
    /// Default 3.
    pub travel_stuck_ticks: u8,
    /// Arrival radius in yards for Travel success. Default 3.0.
    pub travel_arrive_within_yd: f32,
    /// Mana fraction below which Recover drinks (oracle
    /// `drink_below_mana_pct`). Default 0.35.
    pub recover_drink_below_mana: f32,
    /// Health fraction below which Recover eats (oracle
    /// `eat_below_health_pct`). Default 0.55.
    pub recover_eat_below_health: f32,
    /// Bar fraction restored per second while recovering (oracle
    /// `recover_rate_pct_per_s`; the world applies it, the skill sizes
    /// its timeout from it). Default 0.045.
    pub recover_rate_pct_per_s: f32,
    /// Failed corpse runs before `DeathRecovery` takes the spirit healer.
    /// Default 2 (matches the oracle grind abort-after-2-deaths shape).
    pub death_max_corpse_attempts: u8,
    // === Engage + Combat skills (JEF-95) ===
    // All global or per-class, never per-zone (Decision 1). Oracle mirrors
    // noted; the rest are fresh bench estimates.
    /// Health fraction below which `Engage` refuses the pull (oracle
    /// `engage_min_health_pct`). Global. Default 0.65.
    pub engage_min_health: f32,
    /// Mana fraction below which `Engage` refuses the pull for mana classes
    /// (oracle `engage_min_mana_pct`; warriors/rogues skip it). Global.
    /// Default 0.45.
    pub engage_min_mana: f32,
    /// Adds tolerated before `Engage` refuses the pull (fresh; the oracle
    /// has no adds model). Global. Default 1.
    pub engage_max_adds: u8,
    /// Max target range in yards at which `Engage` starts the pull on the
    /// bot's terms (fresh; max ranged pull range). Global. Default 30.0.
    pub engage_pull_within_yd: f32,
    /// Fallback distance in yards for ranged classes when the target closes
    /// inside the dead zone (fresh; cites the 25yd caster chase in
    /// `.agents/rules/bots.md`). Global. Default 25.0.
    pub engage_pull_back_yd: f32,
    /// Rage percent at which the warrior rotation dumps (mirrors the
    /// `WarriorRageDump` 50.0 score gate). Per-class. Default 50.0.
    pub warrior_rage_dump_at: f32,
    /// Rotation score of the `Interrupt` step when the target casts:
    /// warrior kick (mirrors `interrupt_base`), priest silence, hunter
    /// filler-through (no baseline interrupt). Per-class.
    /// Defaults 85.0 / 70.0 / 40.0.
    pub warrior_interrupt_prio: f32,
    pub hunter_interrupt_prio: f32,
    pub priest_interrupt_prio: f32,
    /// Mana fraction below which hunter/priest rotations conserve (mana-free
    /// filler; the priest default mirrors the oracle 0.25 mana burn per
    /// kill). Per-class. Defaults 0.15 / 0.25.
    pub hunter_mana_reserve: f32,
    pub priest_mana_reserve: f32,
    // === Objective skills (JEF-96) ===
    // All global, never per-zone (Decision 1). Fresh bench estimates; the
    // oracle mirrors are noted per field.
    /// Roam radius in yards around the hotspot center (design: "roam radius
    /// around a hotspot"). Global. Default 40.0.
    pub objective_roam_radius_yd: f32,
    /// Ticks with an empty hotspot (all spawns on respawn, mirroring the
    /// oracle's `wait_respawn`) before Kill/CollectObjects fails stuck so
    /// the planner moves clusters (design: "respawn wait before moving
    /// clusters"). Count-based like `travel_stuck_ticks`, since skills see
    /// ticks, not the clock. Global. Default 6.
    pub objective_empty_stuck_ticks: u8,
    /// Timeout budget in seconds per remaining objective count (kills,
    /// drops, objects, uses). Bounds drop-rate variance; the oracle has no
    /// timeout model (it waits respawns out). Global. Default 45.0.
    pub objective_seconds_per_count: f32,
    /// Kills without a counted drop before `CollectObjectiveDrops` fails
    /// stuck (wrong hotspot or contested spawns; drop-rate variance is its
    /// dominant failure mode). Global. Default 8.
    pub objective_drop_stuck_kills: u8,
    /// Distance in yards within which the escort NPC counts as keeping up
    /// (the driver closes beyond it; still-tick detection reuses
    /// `travel_stuck_ticks`). Global. Default 10.0.
    pub escort_follow_within_yd: f32,
    /// Escort invocation timeout in seconds (escort walks run for minutes;
    /// the default skill budget is far too short). Global. Default 300.0.
    pub escort_timeout_s: f32,
    // === Hub-loop skills (JEF-97) ===
    // All global, never per-zone (Decision 1). The bag trigger mirrors the
    // oracle (`bags_towntrip_pct` in `scripts/bot_sim.py`); repair, restock,
    // and the per-item admin budget are fresh bench estimates (the oracle
    // has no repair or consumable model, and its `town_trip` is one flat
    // 20s vendor step). Quest-log pressure (vanilla cap 20) stays out of the
    // skill: the JEF-97 brief assigns it to planner filters (JEF-98).
    /// Seconds per hub admin item (accept or turn-in, mirroring the oracle's
    /// 2.0s per `accept_quest`/`turn_in`). Scales the `QuestAdmin` timeout
    /// with the batch size, floored at the default skill budget so chains
    /// offered mid-stop fit. Global. Default 2.0.
    pub quest_admin_seconds_per_item: f32,
    /// Bag fullness fraction at/above which `TownTrip` vendors (oracle
    /// `bags_towntrip_pct`). Global. Default 0.85.
    pub towntrip_bag_full_pct: f32,
    /// Worst-piece durability fraction at/below which `TownTrip` repairs.
    /// Global. Default 0.4.
    pub towntrip_repair_below_durability: f32,
    /// Consumable stock fraction at/below which `TownTrip` restocks
    /// food/water/ammo/reagents. Global. Default 0.3.
    pub towntrip_restock_below_stock: f32,
    /// `TownTrip` invocation timeout in seconds (vendor + repair + restock +
    /// train runs longer than the default skill budget). Global.
    /// Default 90.0.
    pub towntrip_timeout_s: f32,
    // === Greedy trip planner (JEF-98) ===
    // All global or per-class, never per-zone (Decision 1). Oracle mirrors
    // (`scripts/bot_sim.py` `Params` / `run_bot` / `estimate_quest`) are
    // noted; the rest are fresh bench estimates for the design's guardrails
    // (anti-churn keep-bonus, abandon cooldown, congestion, zone exit) and
    // its per-class level fit.
    /// Quest levels above `level + window` are hard-filtered (oracle
    /// `quest_level_window_above`). Global. Default 2.
    pub planner_level_window_above: u8,
    /// Deaths on one quest before it is abandoned onto the blacklist
    /// cooldown (oracle `abandon_after_deaths`). Global. Default 3.
    pub planner_abandon_after_deaths: u8,
    /// Consecutive non-death skill failures on one quest before it defers
    /// onto the blacklist cooldown (design: fail-N defer then abandon).
    /// Global. Default 2.
    pub planner_defer_after_failures: u8,
    /// Consecutive non-death skill failures on one quest before it is
    /// abandoned (design: fail-N defer then abandon). Must exceed the defer
    /// threshold or the defer stage never runs; checked abandon-first so a
    /// misconfiguration still abandons. Global. Default 3.
    pub planner_abandon_after_failures: u8,
    /// Score multiplier per same-hotspot neighbour (oracle
    /// `overlap_bonus_per_quest`). Global. Default 0.08.
    pub planner_overlap_bonus_per_quest: f32,
    /// Hotspot sharing radius in yards (oracle `overlap_radius_yards`).
    /// Global. Default 300.0.
    pub planner_overlap_radius_yd: f32,
    /// Quest scores below this floor lose to the grind filler (design:
    /// first-class grind when nothing scores). Zero reproduces the oracle,
    /// which grinds only on an empty board. Global. Default 0.0.
    pub planner_grind_score_floor: f32,
    /// Grind when nothing scores (oracle `grind_when_no_quest`). Disabling
    /// stalls the run instead. Global. Default true.
    pub planner_grind_when_empty: bool,
    /// Keep-bonus per progress fraction on held quests (design guardrail 1:
    /// abandoning 8/10 kills to chase a better score is the classic greedy
    /// failure). Global. Default 0.5.
    pub planner_keep_bonus: f32,
    /// Abandon blacklist cooldown in seconds (design guardrail 2: a dropped
    /// quest goes on cooldown, not away forever). Absolute deadline, never
    /// a countdown. Global. Default 1800.0.
    pub planner_abandon_cooldown_s: f32,
    /// Travel speed in yards per second for honest travel costing (oracle
    /// `RUN_SPEED_YPS`; greedy ping-ponging is mostly a travel-weight
    /// problem). Global. Default 7.0.
    pub planner_travel_speed_yps: f32,
    /// Score divisor per friendly bot on the same hotspot (design
    /// congestion penalty, tuned in population evals only). Zero bots
    /// targeting means zero effect. Global. Default 0.1.
    pub planner_congestion_penalty: f32,
    /// Expected-survival floor below which a quest defers until the bot
    /// levels (oracle 0.25 rule; talk/deliver quests keep survival 1.0 and
    /// are never deferred). Global. Default 0.25.
    pub planner_survival_floor: f32,
    /// Zone-exit score per level at/above the exit level (design: exit is
    /// just a candidate whose score rises until it wins). Global.
    /// Default 50.0.
    pub planner_zone_exit_ramp: f32,
    /// Score multiplier per quest level over the bot's level (design: level
    /// fit is legitimately per-class — a +2 quest is poor for a warrior,
    /// fine for a hunter). Per-class. Defaults 0.15 / 0.05 / 0.12.
    pub planner_overlevel_penalty_warrior: f32,
    pub planner_overlevel_penalty_hunter: f32,
    pub planner_overlevel_penalty_priest: f32,
}

impl Default for BotTuning {
    fn default() -> Self {
        Self {
            preserve_below: 20.0,
            preserve_base: 90.0,
            preserve_slope: 0.25,
            interrupt_pattern: 90.0,
            interrupt_base: 85.0,
            execute_below: 20.0,
            execute_score: 65.0,
            dots_above: 30.0,
            dots_score: 55.0,
            aoe_min_enemies: 3,
            aoe_radius: 10.0,
            aoe_score: 55.0,
            direct_score: 45.0,
            w_self_preserve: [1.0, 1.2, 1.0, 1.0],
            w_interrupt: [1.0, 0.8, 1.0, 1.0],
            w_execute: [1.0, 0.0, 1.2, 1.0],
            w_dots: [0.3, 0.0, 0.8, 1.0],
            w_aoe: [0.5, 0.0, 1.0, 1.0],
            w_direct: [0.5, 0.2, 1.0, 1.0],
            hunter_pet_score: 55.0,
            w_hunter_pet: 1.0,
            w_hunter_pet_ooc: 1.0,
            skill_default_timeout_s: 30.0,
            travel_mount_within_yd: 60.0,
            travel_flight_above_yd: 800.0,
            travel_stuck_ticks: 3,
            travel_arrive_within_yd: 3.0,
            recover_drink_below_mana: 0.35,
            recover_eat_below_health: 0.55,
            recover_rate_pct_per_s: 0.045,
            death_max_corpse_attempts: 2,
            engage_min_health: 0.65,
            engage_min_mana: 0.45,
            engage_max_adds: 1,
            engage_pull_within_yd: 30.0,
            engage_pull_back_yd: 25.0,
            warrior_rage_dump_at: 50.0,
            warrior_interrupt_prio: 85.0,
            hunter_interrupt_prio: 40.0,
            priest_interrupt_prio: 70.0,
            hunter_mana_reserve: 0.15,
            priest_mana_reserve: 0.25,
            objective_roam_radius_yd: 40.0,
            objective_empty_stuck_ticks: 6,
            objective_seconds_per_count: 45.0,
            objective_drop_stuck_kills: 8,
            escort_follow_within_yd: 10.0,
            escort_timeout_s: 300.0,
            quest_admin_seconds_per_item: 2.0,
            towntrip_bag_full_pct: 0.85,
            towntrip_repair_below_durability: 0.4,
            towntrip_restock_below_stock: 0.3,
            towntrip_timeout_s: 90.0,
            planner_level_window_above: 2,
            planner_abandon_after_deaths: 3,
            planner_defer_after_failures: 2,
            planner_abandon_after_failures: 3,
            planner_overlap_bonus_per_quest: 0.08,
            planner_overlap_radius_yd: 300.0,
            planner_grind_score_floor: 0.0,
            planner_grind_when_empty: true,
            planner_keep_bonus: 0.5,
            planner_abandon_cooldown_s: 1800.0,
            planner_travel_speed_yps: 7.0,
            planner_congestion_penalty: 0.1,
            planner_survival_floor: 0.25,
            planner_zone_exit_ramp: 50.0,
            planner_overlevel_penalty_warrior: 0.15,
            planner_overlevel_penalty_hunter: 0.05,
            planner_overlevel_penalty_priest: 0.12,
        }
    }
}

impl BotTuning {
    /// Role weight for one of the six core behaviors.
    #[must_use]
    pub fn core_weight(&self, behavior: &str, role: BotRole) -> f32 {
        let row = match behavior {
            "SelfPreserve" => self.w_self_preserve,
            "Interrupt" => self.w_interrupt,
            "Execute" => self.w_execute,
            "ApplyDots" => self.w_dots,
            "AoeDamage" => self.w_aoe,
            _ => self.w_direct,
        };
        row[role_group(role)]
    }

    /// Planner tail of the stable JSON object (JEF-98 fields), split from
    /// [`BotTuning::to_json`] to stay under the line-count lint; field
    /// order still matches declaration order.
    #[must_use]
    fn planner_json_tail(&self) -> String {
        format!(
            "\"planner_level_window_above\":{},\"planner_abandon_after_deaths\":{},\
             \"planner_defer_after_failures\":{},\"planner_abandon_after_failures\":{},\
             \"planner_overlap_bonus_per_quest\":{},\"planner_overlap_radius_yd\":{},\
             \"planner_grind_score_floor\":{},\"planner_grind_when_empty\":{},\
             \"planner_keep_bonus\":{},\"planner_abandon_cooldown_s\":{},\
             \"planner_travel_speed_yps\":{},\"planner_congestion_penalty\":{},\
             \"planner_survival_floor\":{},\"planner_zone_exit_ramp\":{},\
             \"planner_overlevel_penalty_warrior\":{},\"planner_overlevel_penalty_hunter\":{},\
             \"planner_overlevel_penalty_priest\":{}",
            self.planner_level_window_above,
            self.planner_abandon_after_deaths,
            self.planner_defer_after_failures,
            self.planner_abandon_after_failures,
            self.planner_overlap_bonus_per_quest,
            self.planner_overlap_radius_yd,
            self.planner_grind_score_floor,
            self.planner_grind_when_empty,
            self.planner_keep_bonus,
            self.planner_abandon_cooldown_s,
            self.planner_travel_speed_yps,
            self.planner_congestion_penalty,
            self.planner_survival_floor,
            self.planner_zone_exit_ramp,
            self.planner_overlevel_penalty_warrior,
            self.planner_overlevel_penalty_hunter,
            self.planner_overlevel_penalty_priest,
        )
    }

    /// Stable JSON object for the trace `run_start` event. Field order
    /// matches declaration order; floats use shortest round-trip text.
    #[must_use]
    pub fn to_json(&self) -> String {
        let w = |row: [f32; 4]| format!("{},{},{},{}", row[0], row[1], row[2], row[3]);
        format!(
            "{{\"preserve_below\":{},\"preserve_base\":{},\"preserve_slope\":{},\
             \"interrupt_pattern\":{},\"interrupt_base\":{},\
             \"execute_below\":{},\"execute_score\":{},\
             \"dots_above\":{},\"dots_score\":{},\
             \"aoe_min_enemies\":{},\"aoe_radius\":{},\"aoe_score\":{},\
             \"direct_score\":{},\
             \"w_self_preserve\":[{}],\"w_interrupt\":[{}],\
             \"w_execute\":[{}],\"w_dots\":[{}],\"w_aoe\":[{}],\"w_direct\":[{}],\
             \"hunter_pet_score\":{},\"w_hunter_pet\":{},\"w_hunter_pet_ooc\":{},\
             \"skill_default_timeout_s\":{},\
             \"travel_mount_within_yd\":{},\"travel_flight_above_yd\":{},\
             \"travel_stuck_ticks\":{},\"travel_arrive_within_yd\":{},\
             \"recover_drink_below_mana\":{},\"recover_eat_below_health\":{},\
             \"recover_rate_pct_per_s\":{},\"death_max_corpse_attempts\":{},\
             \"engage_min_health\":{},\"engage_min_mana\":{},\"engage_max_adds\":{},\
             \"engage_pull_within_yd\":{},\"engage_pull_back_yd\":{},\
             \"warrior_rage_dump_at\":{},\"warrior_interrupt_prio\":{},\
             \"hunter_interrupt_prio\":{},\"priest_interrupt_prio\":{},\
             \"hunter_mana_reserve\":{},\"priest_mana_reserve\":{},\
             \"objective_roam_radius_yd\":{},\"objective_empty_stuck_ticks\":{},\
             \"objective_seconds_per_count\":{},\"objective_drop_stuck_kills\":{},\
             \"escort_follow_within_yd\":{},\"escort_timeout_s\":{},\
             \"quest_admin_seconds_per_item\":{},\"towntrip_bag_full_pct\":{},\
             \"towntrip_repair_below_durability\":{},\"towntrip_restock_below_stock\":{},\
             \"towntrip_timeout_s\":{},{}}}",
            self.preserve_below,
            self.preserve_base,
            self.preserve_slope,
            self.interrupt_pattern,
            self.interrupt_base,
            self.execute_below,
            self.execute_score,
            self.dots_above,
            self.dots_score,
            self.aoe_min_enemies,
            self.aoe_radius,
            self.aoe_score,
            self.direct_score,
            w(self.w_self_preserve),
            w(self.w_interrupt),
            w(self.w_execute),
            w(self.w_dots),
            w(self.w_aoe),
            w(self.w_direct),
            self.hunter_pet_score,
            self.w_hunter_pet,
            self.w_hunter_pet_ooc,
            self.skill_default_timeout_s,
            self.travel_mount_within_yd,
            self.travel_flight_above_yd,
            self.travel_stuck_ticks,
            self.travel_arrive_within_yd,
            self.recover_drink_below_mana,
            self.recover_eat_below_health,
            self.recover_rate_pct_per_s,
            self.death_max_corpse_attempts,
            self.engage_min_health,
            self.engage_min_mana,
            self.engage_max_adds,
            self.engage_pull_within_yd,
            self.engage_pull_back_yd,
            self.warrior_rage_dump_at,
            self.warrior_interrupt_prio,
            self.hunter_interrupt_prio,
            self.priest_interrupt_prio,
            self.hunter_mana_reserve,
            self.priest_mana_reserve,
            self.objective_roam_radius_yd,
            self.objective_empty_stuck_ticks,
            self.objective_seconds_per_count,
            self.objective_drop_stuck_kills,
            self.escort_follow_within_yd,
            self.escort_timeout_s,
            self.quest_admin_seconds_per_item,
            self.towntrip_bag_full_pct,
            self.towntrip_repair_below_durability,
            self.towntrip_restock_below_stock,
            self.towntrip_timeout_s,
            self.planner_json_tail(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::float_cmp)] // exact decimal-literal round-trip
    fn defaults_reproduce_pre_tuning_literals() {
        let tune = BotTuning::default();
        assert_eq!(tune.preserve_below, 20.0);
        assert_eq!(tune.preserve_base, 90.0);
        assert_eq!(tune.preserve_slope, 0.25);
        assert_eq!(tune.interrupt_pattern, 90.0);
        assert_eq!(tune.interrupt_base, 85.0);
        assert_eq!(tune.execute_below, 20.0);
        assert_eq!(tune.execute_score, 65.0);
        assert_eq!(tune.dots_above, 30.0);
        assert_eq!(tune.dots_score, 55.0);
        assert_eq!(tune.aoe_min_enemies, 3);
        assert_eq!(tune.aoe_radius, 10.0);
        assert_eq!(tune.aoe_score, 55.0);
        assert_eq!(tune.direct_score, 45.0);
        assert_eq!(tune.hunter_pet_score, 55.0);
        assert_eq!(tune.skill_default_timeout_s, 30.0);
        assert_eq!(tune.travel_mount_within_yd, 60.0);
        assert_eq!(tune.travel_flight_above_yd, 800.0);
        assert_eq!(tune.travel_stuck_ticks, 3);
        assert_eq!(tune.travel_arrive_within_yd, 3.0);
        assert_eq!(tune.recover_drink_below_mana, 0.35);
        assert_eq!(tune.recover_eat_below_health, 0.55);
        assert_eq!(tune.recover_rate_pct_per_s, 0.045);
        assert_eq!(tune.death_max_corpse_attempts, 2);
        assert_eq!(tune.engage_min_health, 0.65);
        assert_eq!(tune.engage_min_mana, 0.45);
        assert_eq!(tune.engage_max_adds, 1);
        assert_eq!(tune.engage_pull_within_yd, 30.0);
        assert_eq!(tune.engage_pull_back_yd, 25.0);
        assert_eq!(tune.warrior_rage_dump_at, 50.0);
        assert_eq!(tune.warrior_interrupt_prio, 85.0);
        assert_eq!(tune.hunter_interrupt_prio, 40.0);
        assert_eq!(tune.priest_interrupt_prio, 70.0);
        assert_eq!(tune.hunter_mana_reserve, 0.15);
        assert_eq!(tune.priest_mana_reserve, 0.25);
        assert_eq!(tune.objective_roam_radius_yd, 40.0);
        assert_eq!(tune.objective_empty_stuck_ticks, 6);
        assert_eq!(tune.objective_seconds_per_count, 45.0);
        assert_eq!(tune.objective_drop_stuck_kills, 8);
        assert_eq!(tune.escort_follow_within_yd, 10.0);
        assert_eq!(tune.escort_timeout_s, 300.0);
        assert_eq!(tune.quest_admin_seconds_per_item, 2.0);
        assert_eq!(tune.towntrip_bag_full_pct, 0.85);
        assert_eq!(tune.towntrip_repair_below_durability, 0.4);
        assert_eq!(tune.towntrip_restock_below_stock, 0.3);
        assert_eq!(tune.towntrip_timeout_s, 90.0);
        assert_eq!(tune.planner_level_window_above, 2);
        assert_eq!(tune.planner_abandon_after_deaths, 3);
        assert_eq!(tune.planner_defer_after_failures, 2);
        assert_eq!(tune.planner_abandon_after_failures, 3);
        assert_eq!(tune.planner_overlap_bonus_per_quest, 0.08);
        assert_eq!(tune.planner_overlap_radius_yd, 300.0);
        assert_eq!(tune.planner_grind_score_floor, 0.0);
        assert!(tune.planner_grind_when_empty);
        assert_eq!(tune.planner_keep_bonus, 0.5);
        assert_eq!(tune.planner_abandon_cooldown_s, 1800.0);
        assert_eq!(tune.planner_travel_speed_yps, 7.0);
        assert_eq!(tune.planner_congestion_penalty, 0.1);
        assert_eq!(tune.planner_survival_floor, 0.25);
        assert_eq!(tune.planner_zone_exit_ramp, 50.0);
        assert_eq!(tune.planner_overlevel_penalty_warrior, 0.15);
        assert_eq!(tune.planner_overlevel_penalty_hunter, 0.05);
        assert_eq!(tune.planner_overlevel_penalty_priest, 0.12);
    }

    #[test]
    fn role_groups_match_weight_helper_order() {
        assert_eq!(role_group(BotRole::Tank), 0);
        assert_eq!(role_group(BotRole::Healer), 1);
        assert_eq!(role_group(BotRole::MeleeDps), 2);
        assert_eq!(role_group(BotRole::Invalid), 2);
        assert_eq!(role_group(BotRole::RangeDps), 3);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact decimal-literal round-trip
    fn core_weights_match_pre_tuning_tuples() {
        let tune = BotTuning::default();
        assert_eq!(tune.core_weight("SelfPreserve", BotRole::Healer), 1.2);
        assert_eq!(tune.core_weight("Interrupt", BotRole::Healer), 0.8);
        assert_eq!(tune.core_weight("Execute", BotRole::MeleeDps), 1.2);
        assert_eq!(tune.core_weight("ApplyDots", BotRole::Tank), 0.3);
        assert_eq!(tune.core_weight("AoeDamage", BotRole::Tank), 0.5);
        assert_eq!(tune.core_weight("DirectDamage", BotRole::Healer), 0.2);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact decimal-literal round-trip
    fn parse_weights_round_trips_and_falls_back() {
        let default = [1.0, 1.2, 1.0, 1.0];
        assert_eq!(parse_weights("1.0,1.2,1.0,1.0", default), default);
        assert_eq!(
            parse_weights(" 2, 0.5 ,1, 0 ", default),
            [2.0, 0.5, 1.0, 0.0]
        );
        assert_eq!(parse_weights("1.0,boo,1.0,1.0", default), default);
        assert_eq!(parse_weights("1.0,1.0", default), default);
    }

    #[test]
    fn to_json_is_stable_and_complete() {
        let json = BotTuning::default().to_json();
        assert_eq!(
            json,
            "{\"preserve_below\":20,\"preserve_base\":90,\"preserve_slope\":0.25,\
             \"interrupt_pattern\":90,\"interrupt_base\":85,\
             \"execute_below\":20,\"execute_score\":65,\
             \"dots_above\":30,\"dots_score\":55,\
             \"aoe_min_enemies\":3,\"aoe_radius\":10,\"aoe_score\":55,\
             \"direct_score\":45,\
             \"w_self_preserve\":[1,1.2,1,1],\"w_interrupt\":[1,0.8,1,1],\
             \"w_execute\":[1,0,1.2,1],\"w_dots\":[0.3,0,0.8,1],\
             \"w_aoe\":[0.5,0,1,1],\"w_direct\":[0.5,0.2,1,1],\
             \"hunter_pet_score\":55,\"w_hunter_pet\":1,\"w_hunter_pet_ooc\":1,\
             \"skill_default_timeout_s\":30,\
             \"travel_mount_within_yd\":60,\"travel_flight_above_yd\":800,\
             \"travel_stuck_ticks\":3,\"travel_arrive_within_yd\":3,\
             \"recover_drink_below_mana\":0.35,\"recover_eat_below_health\":0.55,\
             \"recover_rate_pct_per_s\":0.045,\"death_max_corpse_attempts\":2,\
             \"engage_min_health\":0.65,\"engage_min_mana\":0.45,\"engage_max_adds\":1,\
             \"engage_pull_within_yd\":30,\"engage_pull_back_yd\":25,\
             \"warrior_rage_dump_at\":50,\"warrior_interrupt_prio\":85,\
             \"hunter_interrupt_prio\":40,\"priest_interrupt_prio\":70,\
             \"hunter_mana_reserve\":0.15,\"priest_mana_reserve\":0.25,\
             \"objective_roam_radius_yd\":40,\"objective_empty_stuck_ticks\":6,\
             \"objective_seconds_per_count\":45,\"objective_drop_stuck_kills\":8,\
             \"escort_follow_within_yd\":10,\"escort_timeout_s\":300,\
             \"quest_admin_seconds_per_item\":2,\"towntrip_bag_full_pct\":0.85,\
             \"towntrip_repair_below_durability\":0.4,\"towntrip_restock_below_stock\":0.3,\
             \"towntrip_timeout_s\":90,\
             \"planner_level_window_above\":2,\"planner_abandon_after_deaths\":3,\
             \"planner_defer_after_failures\":2,\"planner_abandon_after_failures\":3,\
             \"planner_overlap_bonus_per_quest\":0.08,\"planner_overlap_radius_yd\":300,\
             \"planner_grind_score_floor\":0,\"planner_grind_when_empty\":true,\
             \"planner_keep_bonus\":0.5,\"planner_abandon_cooldown_s\":1800,\
             \"planner_travel_speed_yps\":7,\"planner_congestion_penalty\":0.1,\
             \"planner_survival_floor\":0.25,\"planner_zone_exit_ramp\":50,\
             \"planner_overlevel_penalty_warrior\":0.15,\"planner_overlevel_penalty_hunter\":0.05,\
             \"planner_overlevel_penalty_priest\":0.12}"
        );
    }
}
