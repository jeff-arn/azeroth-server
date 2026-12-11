//! Tactical snapshot for one bot tick: `Unit*` references become GUIDs.
//! The host fills this once per tick and behaviours score against it —
//! scoring sees only this snapshot.

use mangos_guid::ObjectGuid;

use crate::patterns::LearnedPattern;
use crate::role::BotRole;
use crate::tuning::BotTuning;

/// Defaults match a fresh tick: full health/mana/energy, everything else
/// clear.
#[derive(Clone, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "wide snapshot struct: one field per sensed fact"
)]
pub struct SituationContext {
    // Identity of the bot this snapshot belongs to.
    pub me: ObjectGuid,

    // === Self ===
    pub health_pct: f32,
    pub mana_pct: f32,
    pub rage_pct: f32,
    pub energy_pct: f32,
    /// Power type id.
    pub power_type: u8,
    pub is_being_meleed: bool,
    pub melee_attacker_count: u8,
    /// Shapeshift form id.
    pub current_form: u8,
    pub combo_points: u8,
    pub player_class: u8,
    pub has_shield_equipped: bool,
    pub is_casting: bool,
    pub is_moving: bool,

    // === Threat ===
    pub threat_ratio: f32,
    pub should_throttle: bool,

    // === Target ===
    /// Melee victim (not the UI selection).
    pub current_target: Option<ObjectGuid>,
    pub target_health_pct: f32,
    pub distance_to_target: f32,
    pub target_is_casting: bool,
    pub target_cast_spell_id: u32,
    pub target_creature_entry: u32,
    pub target_is_player: bool,

    // === Party ===
    /// Following a leader or in a group. Solo healers DPS (no party tank
    /// owns pulling); grouped healers heal. Defaults to solo.
    pub has_party: bool,
    pub tank_health_pct: f32,
    pub tank_is_alive: bool,
    pub has_tank: bool,
    pub tank_unit: Option<ObjectGuid>,
    pub lowest_ally_health_pct: f32,
    pub most_injured_ally: Option<ObjectGuid>,
    pub alive_party_members: u8,
    pub dead_party_members: u8,
    /// Tank < 80% OR non-tank < 50%.
    pub any_ally_needs_heal: bool,
    /// Tank < 80%.
    pub tank_needs_heal: bool,
    /// Anyone (but self) < 30%.
    pub critical_heal_needed: bool,
    pub healer_available: bool,
    /// Un-CC'd mobs on the party that aren't the
    /// tank's target.
    pub has_loose_adds: bool,

    // === Encounter ===
    pub active_pattern: Option<LearnedPattern>,
    pub is_boss_encounter: bool,

    // === Role ===
    pub role: BotRole,

    // === Formation ===
    pub formation_target_x: f32,
    pub formation_target_y: f32,
    pub formation_target_z: f32,
    pub dist_to_formation_pos: f32,
    pub has_formation_target: bool,
    pub flee_target_x: f32,
    pub flee_target_y: f32,
    pub flee_target_z: f32,
    pub has_flee_target: bool,

    // In-combat flag, used by the debug line.
    pub in_combat: bool,

    // === Survival-skill snapshot (JEF-94) ===
    // Self position in world yards. Skills observe it; the world moves the
    // bot between ticks, so a skill never mutates position itself.
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    // Death state. `corpse_recoverable` is false for a live bot (no corpse)
    // and when the corpse is unreachable; DeathRecovery spirit-heals then.
    pub is_dead: bool,
    pub is_ghost: bool,
    pub corpse_recoverable: bool,
    // Consumables on hand for Recover.
    pub has_food: bool,
    pub has_water: bool,
    pub has_bandages: bool,
    // Class buffs (rebuff step of Recover) have lapsed.
    pub buffs_expired: bool,
    // Hunter-pet steps of Recover (ignored for non-pet classes).
    pub pet_needs_summon: bool,
    pub pet_needs_feed: bool,
    // Hearthstone off cooldown (one Travel mode).
    pub hearth_ready: bool,

    // === Objective-skill snapshot (JEF-96) ===
    // The planner's current objective, observed by Kill/Collect/Interact/
    // Escort. Skills observe it; the world (bench driver, later the planner
    // host) moves the bot and advances the counters between ticks, so a
    // skill never mutates progress itself.
    /// The objective has a hotspot (clustered spawn/ground-object point).
    pub has_objective_hotspot: bool,
    /// Current hotspot center in world yards (roam radius around it).
    pub objective_hotspot_x: f32,
    pub objective_hotspot_y: f32,
    pub objective_hotspot_z: f32,
    /// Counted progress toward the objective (kills, drops, objects, uses).
    pub objective_done_count: u32,
    /// Progress that completes the objective.
    pub objective_needed_count: u32,
    /// Every spawn at the hotspot is on respawn (mirrors the oracle's
    /// `pick_hotspot` returning `None`, which emits `wait_respawn`).
    pub objective_hotspot_empty: bool,
    /// Kills since the last counted drop (`CollectObjectiveDrops` only:
    /// drop-rate variance is its dominant failure mode).
    pub objective_kills_since_drop: u32,
    /// In range of the interactable object/NPC (`InteractObjective` only).
    pub objective_interact_ready: bool,
    /// The escort NPC exists and is being followed (`EscortObjective` only).
    pub has_escort: bool,
    /// The escort NPC is alive. Death is `TargetLost`, not completion.
    pub escort_alive: bool,
    /// The escort NPC reached its destination (success condition).
    pub escort_at_destination: bool,
    /// Distance to the escort NPC in yards (follow/stuck detection).
    pub escort_distance_yd: f32,

    // === Hub-loop snapshot (JEF-97) ===
    // The planner's current hub stop, observed by QuestAdmin/TownTrip.
    // Skills observe it; the world (bench driver, later the planner host)
    // moves the bot between hubs and advances the quest/vendor/train steps,
    // so a skill never mutates progress itself.
    /// Within interacting range of the hub's quest NPCs and vendors.
    pub at_hub: bool,
    /// Held quests ready to turn in at this hub (batch head, then chains).
    pub hub_quest_turnins: u32,
    /// New quests on offer at this hub's NPCs (batch tail).
    pub hub_quest_accepts: u32,
    /// Chained next-steps offered free by the same NPC at the turn-in
    /// moment (the design's greedy chain point; the driver adds these as
    /// turn-ins complete, and the skill keeps batching until none remain).
    pub hub_chained_followups: u32,
    /// Bags used, 0..100 scale like the other `_pct` snapshot fields.
    pub bag_full_pct: f32,
    /// Worst equipped-piece durability, 0..100 scale.
    pub gear_durability_pct: f32,
    /// Consumable stock (food/water/ammo/reagents), 0..100 scale.
    pub consumable_stock_pct: f32,
    /// Leveled since last training and a trainer serves this hub.
    pub needs_train: bool,

    // Active external tunable set this snapshot is scored under. The
    // trace records the set in `run_start`, so scores stay reproducible
    // from the JSONL alone; tuning is snapshot-carried, never per-zone.
    pub tune: BotTuning,
}

impl Default for SituationContext {
    fn default() -> Self {
        Self {
            me: ObjectGuid::EMPTY,
            health_pct: 100.0,
            mana_pct: 100.0,
            rage_pct: 0.0,
            energy_pct: 100.0,
            power_type: 0,
            is_being_meleed: false,
            melee_attacker_count: 0,
            current_form: 0,
            combo_points: 0,
            player_class: 0,
            has_shield_equipped: false,
            is_casting: false,
            is_moving: false,
            threat_ratio: 0.0,
            should_throttle: false,
            current_target: None,
            target_health_pct: 100.0,
            distance_to_target: 0.0,
            target_is_casting: false,
            target_cast_spell_id: 0,
            target_creature_entry: 0,
            target_is_player: false,
            has_party: false,
            tank_health_pct: 100.0,
            tank_is_alive: false,
            has_tank: false,
            tank_unit: None,
            lowest_ally_health_pct: 100.0,
            most_injured_ally: None,
            alive_party_members: 0,
            dead_party_members: 0,
            any_ally_needs_heal: false,
            tank_needs_heal: false,
            critical_heal_needed: false,
            healer_available: false,
            has_loose_adds: false,
            active_pattern: None,
            is_boss_encounter: false,
            role: BotRole::Invalid,
            formation_target_x: 0.0,
            formation_target_y: 0.0,
            formation_target_z: 0.0,
            dist_to_formation_pos: 0.0,
            has_formation_target: false,
            flee_target_x: 0.0,
            flee_target_y: 0.0,
            flee_target_z: 0.0,
            has_flee_target: false,
            in_combat: false,
            pos_x: 0.0,
            pos_y: 0.0,
            pos_z: 0.0,
            is_dead: false,
            is_ghost: false,
            corpse_recoverable: false,
            has_food: false,
            has_water: false,
            has_bandages: false,
            buffs_expired: false,
            pet_needs_summon: false,
            pet_needs_feed: false,
            hearth_ready: false,
            has_objective_hotspot: false,
            objective_hotspot_x: 0.0,
            objective_hotspot_y: 0.0,
            objective_hotspot_z: 0.0,
            objective_done_count: 0,
            objective_needed_count: 0,
            objective_hotspot_empty: false,
            objective_kills_since_drop: 0,
            objective_interact_ready: false,
            has_escort: false,
            escort_alive: false,
            escort_at_destination: false,
            escort_distance_yd: 0.0,
            at_hub: false,
            hub_quest_turnins: 0,
            hub_quest_accepts: 0,
            hub_chained_followups: 0,
            bag_full_pct: 0.0,
            gear_durability_pct: 100.0,
            consumable_stock_pct: 100.0,
            needs_train: false,
            tune: BotTuning::default(),
        }
    }
}
