//! Shared `WorldObject`/`Unit` state for the aggregates:
//! position, map location, phasing mask, movement info,
//! speeds, create stats/health/mana, and the value-word
//! accessors every unit needs. Player/Creature compose this;
//! nothing here knows about maps or sessions.

use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::{MovementInfo, Position};
use mangos_protocol::update_field_table::offsets;
use mangos_world_data::item_prototype::MAX_ITEM_PROTO_DAMAGES;

use crate::object::ObjectBase;
use crate::player::{FORM_BEAR, FORM_CAT, FORM_DIREBEAR};

/// Count of movement types in the base speed table.
pub const MAX_MOVE_TYPE: usize = 6;
/// `MOVE_WALK`.
pub const MOVE_WALK: usize = 0;
/// `MOVE_RUN`.
pub const MOVE_RUN: usize = 1;
/// `MOVE_RUN_BACK` (`UnitDefines.h:26`).
pub const MOVE_RUN_BACK: usize = 2;
/// `MOVE_SWIM` (`UnitDefines.h:27`).
pub const MOVE_SWIM: usize = 3;
/// `MOVE_SWIM_BACK` (`UnitDefines.h:28`).
pub const MOVE_SWIM_BACK: usize = 4;
/// `MOVE_TURN_RATE`.
pub const MOVE_TURN_RATE: usize = 5;
/// Unit state bits used by movement/combat.
pub const UNIT_STATE_MELEE_ATTACKING: u32 = 0x0000_0001;
pub const UNIT_STATE_FEIGN_DEATH: u32 = 0x0000_0004;
pub const UNIT_STATE_STUNNED: u32 = 0x0000_0008;
pub const UNIT_STATE_ROOT: u32 = 0x0000_0010;
pub const UNIT_STATE_ISOLATED: u32 = 0x0000_0020;
pub const UNIT_STATE_DISTRACTED: u32 = 0x0000_0100;
pub const UNIT_STATE_CONFUSED: u32 = 0x0000_0200;
/// Possessed unit state bit.
pub const UNIT_STATE_POSSESSED: u32 = 0x0000_0040;
/// Taxi-flight unit state bit.
pub const UNIT_STATE_TAXI_FLIGHT: u32 = 0x0000_0080;
pub const UNIT_STATE_ROAMING: u32 = 0x0000_0800;
pub const UNIT_STATE_ROAMING_MOVE: u32 = 0x0000_1000;
pub const UNIT_STATE_CHASE: u32 = 0x0000_2000;
pub const UNIT_STATE_CHASE_MOVE: u32 = 0x0000_4000;
pub const UNIT_STATE_FOLLOW: u32 = 0x0000_8000;
pub const UNIT_STATE_FOLLOW_MOVE: u32 = 0x0001_0000;
pub const UNIT_STATE_FLEEING: u32 = 0x0002_0000;
pub const UNIT_STATE_FLEEING_MOVE: u32 = 0x0004_0000;
pub const UNIT_STATE_IGNORE_PATHFINDING: u32 = 0x0008_0000;
pub const UNIT_STATE_RUNNING: u32 = 0x0100_0000;
pub const UNIT_STATE_CAN_NOT_MOVE: u32 =
    UNIT_STATE_ROOT | UNIT_STATE_STUNNED | UNIT_STATE_FEIGN_DEATH;
pub const UNIT_STATE_CAN_NOT_REACT: u32 =
    UNIT_STATE_STUNNED | UNIT_STATE_FEIGN_DEATH | UNIT_STATE_CONFUSED | UNIT_STATE_FLEEING;
/// Cannot react, or possessed (lost control).
pub const UNIT_STATE_CAN_NOT_REACT_OR_LOST_CONTROL: u32 =
    UNIT_STATE_CAN_NOT_REACT | UNIT_STATE_POSSESSED;
/// `UNIT_FLAG_DISARMED` (`UnitDefines.h:562`): set by the
/// disarm aura (`SpellAuras.cpp:3427`), read by
/// `CanUseEquippedWeapon` (`Unit.h:976-990`) for the
/// mainhand damage arm.
pub const UNIT_FLAG_DISARMED: u32 = 0x0020_0000;
/// `AURA_STATE_HEALTHLESS_20_PERCENT` bit in
/// `UNIT_FIELD_AURASTATE` (`HasAuraState`, `Unit.h:823`:
/// `1 << (flag - 1)`; flag 2 in `SpellDefines.h:604-622`).
pub const UNIT_AURASTATE_HEALTHLESS_20: u32 = 0x2;
pub const UNIT_STATE_MOVING: u32 = UNIT_STATE_ROAMING_MOVE
    | UNIT_STATE_CHASE_MOVE
    | UNIT_STATE_FOLLOW_MOVE
    | UNIT_STATE_FLEEING_MOVE;
pub const UNIT_STATE_ALL_DYN_STATES: u32 = !(UNIT_STATE_RUNNING
    | UNIT_STATE_IGNORE_PATHFINDING
    | 0x0400_0000
    | 0x0800_0000
    | 0x1000_0000
    | 0x2000_0000);

/// Movement change type codes (client ACK sequencing).
pub const MOVEMENT_CHANGE_INVALID: u8 = 0;
pub const MOVEMENT_CHANGE_ROOT: u8 = 1;
pub const MOVEMENT_CHANGE_WATER_WALK: u8 = 2;
pub const MOVEMENT_CHANGE_SET_HOVER: u8 = 3;
pub const MOVEMENT_CHANGE_FEATHER_FALL: u8 = 4;
pub const MOVEMENT_CHANGE_SPEED_WALK: u8 = 5;
pub const MOVEMENT_CHANGE_SPEED_RUN: u8 = 6;
pub const MOVEMENT_CHANGE_SPEED_RUN_BACK: u8 = 7;
pub const MOVEMENT_CHANGE_SPEED_SWIM: u8 = 8;
pub const MOVEMENT_CHANGE_SPEED_SWIM_BACK: u8 = 9;
pub const MOVEMENT_CHANGE_RATE_TURN: u8 = 10;
pub const MOVEMENT_CHANGE_TELEPORT: u8 = 11;
pub const MOVEMENT_CHANGE_KNOCK_BACK: u8 = 12;

/// Maps a movement type to its speed-change code.
#[must_use]
pub fn speed_change_type(move_type: usize) -> u8 {
    match move_type {
        0 => MOVEMENT_CHANGE_SPEED_WALK,
        1 => MOVEMENT_CHANGE_SPEED_RUN,
        2 => MOVEMENT_CHANGE_SPEED_RUN_BACK,
        3 => MOVEMENT_CHANGE_SPEED_SWIM,
        4 => MOVEMENT_CHANGE_SPEED_SWIM_BACK,
        _ => MOVEMENT_CHANGE_RATE_TURN,
    }
}

/// Inverse: maps a speed-change code to its movement type (`None`
/// for non-speed changes).
#[must_use]
pub fn move_type_for_change(change_type: u8) -> Option<usize> {
    match change_type {
        MOVEMENT_CHANGE_SPEED_WALK => Some(0),
        MOVEMENT_CHANGE_SPEED_RUN => Some(1),
        MOVEMENT_CHANGE_SPEED_RUN_BACK => Some(2),
        MOVEMENT_CHANGE_SPEED_SWIM => Some(3),
        MOVEMENT_CHANGE_SPEED_SWIM_BACK => Some(4),
        MOVEMENT_CHANGE_RATE_TURN => Some(5),
        _ => None,
    }
}

/// Knockback payload: wire values as sent in
/// `SMSG_MOVE_KNOCK_BACK` (`speed_z` negated).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnockbackInfo {
    pub vcos: f32,
    pub vsin: f32,
    pub speed_xy: f32,
    pub speed_z: f32,
}

/// A pending client-acknowledged movement change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingMovementChange {
    pub movement_counter: u32,
    pub change_type: u8,
    /// Flat speed for speed changes.
    pub new_value: f32,
    /// Apply flag for movement-flag changes.
    pub apply: bool,
    /// Knockback payload for `KNOCK_BACK` changes.
    pub knockback: Option<KnockbackInfo>,
}

/// Base speeds per movement type.
pub const BASE_MOVE_SPEED: [f32; MAX_MOVE_TYPE] = [2.5, 7.0, 4.5, 4.722_222, 2.5, 3.141_594];

/// `MAX_STATS` (`enum Stats`: strength, agility, stamina,
/// intellect, spirit).
pub const MAX_STATS: usize = 5;
/// `STAT_STRENGTH`.
pub const STAT_STRENGTH: usize = 0;
/// `STAT_AGILITY`.
pub const STAT_AGILITY: usize = 1;
/// `STAT_STAMINA`.
pub const STAT_STAMINA: usize = 2;
/// `STAT_INTELLECT`.
pub const STAT_INTELLECT: usize = 3;
/// `STAT_SPIRIT`.
pub const STAT_SPIRIT: usize = 4;

/// `MAX_POWERS` (`enum Powers`: mana, rage, focus, energy,
/// happiness).
pub const MAX_POWERS: usize = 5;
/// `POWER_MANA`.
pub const POWER_MANA: usize = 0;
/// `POWER_RAGE`.
pub const POWER_RAGE: usize = 1;
/// `POWER_FOCUS`.
pub const POWER_FOCUS: usize = 2;
/// `POWER_ENERGY`.
pub const POWER_ENERGY: usize = 3;
/// `POWER_HAPPINESS`.
pub const POWER_HAPPINESS: usize = 4;

/// `MAX_SPELL_SCHOOL` (normal + 6 magic schools).
pub const MAX_SPELL_SCHOOL: usize = 7;
/// `SPELL_SCHOOL_NORMAL`.
pub const SPELL_SCHOOL_NORMAL: usize = 0;

/// Fallback object scale (1.0).
pub const DEFAULT_OBJECT_SCALE: f32 = 1.0;
/// Default world-object size; same f32 bits as the
/// `0.388999998569489f` literal.
pub const DEFAULT_WORLD_OBJECT_SIZE: f32 = 0.389;

/// Clamps non-positive scales to the default object scale.
#[must_use]
pub fn check_valid_scale(scale: f32) -> f32 {
    if scale <= 0.0 {
        DEFAULT_OBJECT_SCALE
    } else {
        scale
    }
}

/// Team values a race mapping can produce: none, Alliance, or Horde.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Team {
    #[default]
    None,
    Alliance,
    Horde,
}

/// Unit death states.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DeathState {
    #[default]
    Alive,
    JustDied,
    Corpse,
    Dead,
    JustAlived,
    CorpseFalling,
}

/// World-object location state: position, location map/instance,
/// phasing world mask.
#[derive(Clone, Debug)]
pub struct WorldObjectBase {
    pub object: ObjectBase,
    /// Authoritative position; `movement_info.pos` mirrors it once
    /// the client drives.
    pub position: Position,
    pub map_id: u32,
    pub instance_id: u32,
    /// Phasing world mask.
    pub world_mask: u32,
    pub name: String,
    /// Client-driven movement info.
    pub movement_info: MovementInfo,
}

impl WorldObjectBase {
    #[must_use]
    pub fn new(object: ObjectBase) -> Self {
        Self {
            object,
            position: Position::default(),
            map_id: 0,
            instance_id: 0,
            world_mask: 0xFFFF_FFFF,
            name: String::new(),
            movement_info: MovementInfo::default(),
        }
    }

    /// `Relocate(x, y, z, o)`.
    pub fn relocate(&mut self, position: Position) {
        self.position = position;
        self.movement_info.pos = position;
    }

    #[must_use]
    pub fn position(&self) -> Position {
        self.position
    }
}

/// One stat-modifier row: the four registers for a stat group
/// (pct rows start at 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatModGroup {
    pub base_value: f32,
    pub base_pct: f32,
    pub total_value: f32,
    pub total_pct: f32,
}

impl Default for StatModGroup {
    fn default() -> Self {
        Self {
            base_value: 0.0,
            base_pct: 1.0,
            total_value: 0.0,
            total_pct: 1.0,
        }
    }
}

/// Which register of a stat group an aura modifier targets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatModKind {
    BaseValue,
    BasePct,
    TotalValue,
    TotalPct,
}

/// Applies a percent mod to `var` (or its inverse when `apply` is
/// false); `-100` is rewritten to `-99.99` first.
pub fn apply_percent_mod_float_var(var: &mut f32, val: f32, apply: bool) {
    #[allow(clippy::float_cmp)]
    let val = if val == -100.0 { -99.99 } else { val };
    if apply {
        *var *= (100.0 + val) / 100.0;
    } else {
        *var *= 100.0 / (100.0 + val);
    }
}

/// Runtime-only visibility state, never persisted.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u8)]
pub enum UnitVisibility {
    /// Absolute, not detectable, GM-like.
    Off = 0,
    /// Normal visibility.
    #[default]
    On = 1,
    /// Seen by group members on a detect roll.
    GroupStealth = 2,
    /// Seen by group members on a detect roll.
    GroupInvisibility = 3,
    /// Seen by nobody.
    GroupNoDetect = 4,
    /// Force-removed at respawn command.
    Respawn = 5,
}

/// `Unit` state shared by players and creatures.
#[derive(Clone, Debug)]
pub struct UnitBase {
    pub world: WorldObjectBase,
    /// Create-time stats.
    pub create_stats: [f32; MAX_STATS],
    /// Create-time health.
    pub create_health: u32,
    /// Create-time mana.
    pub create_mana: u32,
    /// Speed multipliers per movement type (multiply
    /// [`BASE_MOVE_SPEED`]).
    pub speed_rate: [f32; MAX_MOVE_TYPE],
    /// Aura-free speed rate (creature template/display
    /// rates; 1.0 for players). `UpdateSpeed` aura
    /// factors multiply this base.
    pub base_speed_rate: [f32; MAX_MOVE_TYPE],
    /// Display-addon walk/run speed rates for creatures
    /// (1.0 for players; `Creature::GetSpeedRate` inputs).
    pub display_speed_walk: f32,
    pub display_speed_run: f32,
    /// Model collision height.
    pub model_collision_height: f32,
    pub death_state: DeathState,
    /// Server-side spline.
    pub spline: mangos_movement::MoveSpline,
    /// Whether a player-controlled spline has a pending done.
    pub pending_spline_done: bool,
    /// Movement counter (ACK sequencing).
    pub movement_counter: u32,
    /// Pending client-acknowledged movement changes.
    pub pending_movement_changes: std::collections::VecDeque<PendingMovementChange>,
    /// Attack-speed pct mods (main/off/ranged).
    pub mod_attack_speed_pct: [f32; 3],
    /// Transform spell id (0 = untransformed).
    pub transform_spell: u32,
    /// Spell providing the current shapeshift form (0 = none); the
    /// form id itself lives in `UNIT_FIELD_BYTES_1` byte 2.
    pub shapeshift_spell: u32,
    /// Display id the shapeshift handler last wrote
    /// (0 = form display not currently shown — no
    /// display for the form, or a transform owns
    /// the display).
    pub shapeshift_display_id: u32,
    /// Object scale captured on transform entry, restored on exit.
    pub transform_base_scale: Option<f32>,
    /// Applied aura holders; slot fields are written by the map.
    pub auras: Vec<crate::aura::AuraHolder>,
    /// Melee attack-power flat pos/neg sums (the multiplier
    /// lives in `attack_power_mult`).
    pub attack_power_mods: [f32; 2],
    /// Ranged attack-power flat pos/neg sums, the melee
    /// register's ranged-index twin (C++
    /// `m_attackPowerMods[RANGED_AP_MODS]`,
    /// `Unit.h:165-169`).
    pub ranged_attack_power_mods: [f32; 2],
    /// Attack-power percent multipliers, melee then
    /// ranged, identity 1.0; the update fields carry
    /// multiplier − 1 (`StatSystem.cpp:337-340`).
    /// Maintained by the AP percent-aura dispatch
    /// (`SpellAuras.cpp:5049-5078`).
    pub attack_power_mult: [f32; 2],
    /// Avoidance/crit percent aura totals (47/49/51/52),
    /// maintained by the aura dispatch on players only
    /// (the C++ handlers early-return for non-players,
    /// `SpellAuras.cpp:4839-4905`). The crit pair mirrors
    /// the oracle `CRIT_PERCENTAGE` / `RANGED_CRIT_PERCENTAGE`
    /// `FLAT_MOD` maintenance (`Player.h:1557`); dodge,
    /// block, and parry mirror the live oracle reads
    /// (`GetTotalAuraModifier` / `GetWeaponBasedAuraModifier`,
    /// `StatSystem.cpp:473-496`) as maintained sums, since
    /// the percentage cascade has no spell-store access.
    /// Creatures keep zeros (EXC-CBT-10/11).
    pub pct_aura_dodge: f32,
    pub pct_aura_parry: f32,
    pub pct_aura_block: f32,
    pub pct_aura_crit_melee: f32,
    pub pct_aura_crit_ranged: f32,
    /// Shield-block-value percent aura total (type 150),
    /// maintained by the aura dispatch on players only
    /// (`HandleShieldBlockValue`, `SpellAuras.cpp:5520`).
    /// The block-value reader multiplies `(100 + sum) /
    /// 100`, mirroring the oracle `PCT_MOD` maintenance
    /// for single-aura inputs (stacked pct auras add
    /// rather than compound, the DRV-13 sums precedent).
    /// Creatures keep zero (same exclusion as the
    /// avoidance/crit totals).
    pub pct_aura_shield_blockvalue: f32,
    /// Predatory Strikes level multiplier (JEF-455
    /// DRV-19): the first DUMMY/icon-1563 holder amount
    /// / 100 (`StatSystem.cpp:259-268`), maintained by
    /// the map's aura-refresh recompute (players only;
    /// this crate holds no spell store, so the scan
    /// lives at the map layer like the pct totals
    /// above). The attack-power cascade reads it as the
    /// feral-arm mult input. Creatures keep zero:
    /// creatures do not shapeshift.
    pub predatory_strikes_mult: f32,
    /// Maintained per-school spell-crit percentages
    /// (`m_modSpellCritChance`, `Unit.h:375`): normal forced 0,
    /// magic schools the intellect crit plus the aura-57 sum plus
    /// the school-masked aura-71 sum (JEF-505:
    /// `UpdateSpellCritChance`, `Unit.cpp:2875-2884`). Maintained by
    /// [`UnitBase::update_all_spell_crit_chances`] on the stat /
    /// level / equip refresh paths and (via the `has_pct` gate)
    /// aura-57/71 add/remove; read by the damage/heal crit rolls and
    /// the save. Creatures carry the flat 5.0 base like the oracle
    /// (`Creature::UpdateAllStats`, `StatSystem.cpp:730`).
    pub spell_crit_chance: [f32; MAX_SPELL_SCHOOL],
    /// Aura-fed stat-modifier rows (item stats compose separately as
    /// their own base-value aggregate on players).
    pub stat_mods: [StatModGroup; MAX_STATS],
    /// Global cooldown expiry on the map ms clock (legacy scalar,
    /// kept for holdout staging + golden observability; the gate
    /// prefers `gcd_map` when non-empty).
    pub gcd_until_ms: u32,
    /// Per-category GCD expiries (`SpellCaster::AddGCD` `m_GCDCatMap`
    /// `SpellCaster.cpp:2111-2118`, keyed by `StartRecoveryCategory`;
    /// `HasGCD` `SpellCaster.cpp:2120-2129` checks only the spell's
    /// own category; `ResetGCD` `:2273-2283` erases one category).
    /// Empty = legacy scalar path (pre-fix staging); non-empty =
    /// per-category gate. Expired entries are retained and read as
    /// inactive (swept observable, `UpdateCooldowns` `:2138-2149`).
    pub gcd_map: std::collections::HashMap<u32, u32>,
    /// Ms until the next swing is due (main/offhand).
    pub attack_timers: [u32; 2],
    /// Ms until the next ranged shot is due (`m_attackTimer[RANGED_ATTACK]`,
    /// `Unit.cpp:87` + `:309-310`; `IsAttackReady(RANGED_ATTACK)` `:9378`;
    /// reset is the ranged attack-time field, `Unit.h:421` + `Unit.cpp:501`
    /// net to the field word — JEF-492 Opt-3 scalar, no auto-shot machine).
    pub ranged_attack_timer: u32,
    /// Current melee victim.
    pub melee_victim: Option<ObjectGuid>,
    /// Queued extra attacks (`m_extraAttacks`, `Unit.h:902`):
    /// count of extra main-hand swings the next main-hand
    /// swing tick must fire before resetting the main timer
    /// (`Unit.cpp:284-301`, JEF-494). Queued by
    /// `Map::queue_extra_attack`; drained only by a normal
    /// main-hand swing — off-hand and extra swings never
    /// touch it (the `:2164` `!extra` arm; kept distinct
    /// from JEF-474's next-swing spell slot).
    pub extra_attacks: u32,
    /// Map ms clock of the last damage dealt or taken (player
    /// combat-drop approximation).
    pub last_combat_ms: u32,
    /// Per-attacker damage taken in the last 60s window on the map ms
    /// clock, consumed by honor-on-death rewards; stored on every unit.
    pub damage_taken_history: std::collections::HashMap<mangos_guid::ObjectGuid, u32>,
    pub last_damage_taken_ms: u32,
    /// Five-second-rule countdown (ms).
    pub last_mana_use_timer_ms: u32,
    /// Spell id that last consumed mana.
    pub last_mana_use_spell: u32,
    /// Class-level base attack power before aura mods (creature class
    /// value; player: the materialized attack-power field). Drives
    /// the physical-damage AP factor.
    pub base_attack_power: f32,
    /// Unit state bits.
    pub unit_state: u32,
    /// Base weapon damage ranges per attack type and
    /// damage row ([mainhand, offhand, ranged] ×
    /// `MAX_ITEM_PROTO_DAMAGES`; rows 1+ join multi-damage
    /// swing summation, the update fields only carry row
    /// 0). Fists on row 0 until item mods apply.
    /// Creatures keep their template ranges on the
    /// `Creature` aggregate; this field serves players.
    pub base_weapon_damage: [[(f32, f32); MAX_ITEM_PROTO_DAMAGES]; 3],
    /// Damage school per attack type and row
    /// (`WeaponDamageInfo.school`, `Player.cpp:7059`).
    /// The melee count loop reads these; the armor-site
    /// school gate lands in JEF-455 DRV-23.
    pub weapon_damage_school: [[u32; MAX_ITEM_PROTO_DAMAGES]; 3],
    /// Live damage-row count per attack type
    /// (`m_weaponDamageCount`, `Player.cpp:7044-7070`;
    /// floor 1). The melee count loop bound.
    pub weapon_damage_count: [u8; 3],
    /// Ammo DPS (`m_ammoDPS`, `Player.h:1463`): the equipped-ammo
    /// row-0 average, recomputed from `PLAYER_AMMO_ID` plus the
    /// ranged-slot weapon by the entities ammo arm
    /// (`Player::_ApplyAmmoBonuses`, `Player.cpp:7596-7618`).
    /// Feeds the ranged row-0 term in
    /// [`Self::calculate_min_max_damage_indexed`]. Creatures keep
    /// 0.0 (no ammo channel).
    pub ammo_dps: f32,
    /// Aura-fed per-hand damage groups (main/off/ranged;
    /// C++ `m_auraModifiersGroup`
    /// `UNIT_MOD_DAMAGE_MAINHAND/OFFHAND/RANGED`,
    /// `UnitDefines.h:348-350`). The offhand total-pct
    /// starts at 0.5 (the 50% offhand rule,
    /// `Unit.cpp:121`); every other register starts at
    /// its default. Maintained by the map aura dispatch
    /// (generic + weapon-fit 13/79 arms, 122 offhand
    /// arm); the enchant `TOTAL_VALUE` composes
    /// separately via `damage_enchant_total` because the
    /// refresh recomputes it while the dispatch maintains
    /// these incrementally. `BASE_VALUE`/`BASE_PCT` carry
    /// no C++ writer (exhaustive `UNIT_MOD_DAMAGE_*`
    /// grep) and stay at 0/1 — constants, not residuals.
    pub damage_mods: [StatModGroup; 3],
    /// Aura-fed physical damage group (C++
    /// `UNIT_MOD_DAMAGE_PHYSICAL`, `UnitDefines.h:351`):
    /// generic `MOD_DAMAGE_DONE` (13) `TOTAL_VALUE`,
    /// read composed (`GetTotalAuraModValue`,
    /// `Unit.cpp:8036-8053`). No other register carries
    /// a C++ writer.
    pub damage_phys_mod: StatModGroup,
    /// Recomputed per-hand enchant damage (C++
    /// `ITEM_ENCHANTMENT_TYPE_DAMAGE` per-slot,
    /// `Player.cpp:11703-11710`, + `TOTEM` Rockbiter
    /// main/off shaman-only, `:11768-11785`): set by the
    /// player equip refresh from the live rows, composed
    /// with the aura `TOTAL_VALUE` at the damage read
    /// (the stat `extra_total` precedent).
    pub damage_enchant_total: [f32; 3],
    /// Usable offhand weapon present (unbroken weapon in
    /// slot 16; set by the player refresh, which skips
    /// broken rows). Gates the offhand weapon range to
    /// 0/0 when absent (C++
    /// `GetWeaponDamageRange` offhand arm via
    /// `HaveOffhandWeapon`, `Unit.cpp:8165-8166` +
    /// `Player.cpp:8489` nonbroken gate).
    pub has_usable_offhand: bool,
    /// Runtime-only visibility, default on, never persisted.
    pub visibility: UnitVisibility,
    /// Summoned totem guids by slot (runtime-only;
    /// `EMPTY` = no totem in the slot).
    pub totem_slots: [mangos_guid::ObjectGuid; 4],
    /// Reactive dodge target + expiry on the map ms
    /// clock (`REACTIVE_DEFENSE`, `UnitDefines.h:800`):
    /// set when this unit dodges (non-rogues),
    /// parries (non-hunters), or blocks; read by
    /// Mongoose Bite's check-cast. `None` or an
    /// expired deadline reads as no reactive.
    pub reactive_defense: Option<(mangos_guid::ObjectGuid, u32)>,
    /// Reactive parry target + expiry on the map ms
    /// clock (`REACTIVE_HUNTER_PARRY`,
    /// `UnitDefines.h:801`): set when a hunter
    /// parries (plus one combo point); read by
    /// Counterattack's check-cast.
    pub reactive_hunter_parry: Option<(mangos_guid::ObjectGuid, u32)>,
    /// Reactive overpower target + expiry on the map ms
    /// clock (`REACTIVE_OVERPOWER`, `UnitDefines.h:804`):
    /// set on a warrior player attacker when the victim
    /// dodges (plus one combo point on the victim); read
    /// by the warrior finisher gate for Overpower
    /// (JEF-289). `None` or an expired deadline reads as
    /// no reactive, same as the defense/parry stores.
    pub reactive_overpower: Option<(mangos_guid::ObjectGuid, u32)>,
    /// Pre-form base/off attack-time field snapshot
    /// (`UNIT_FIELD_BASEATTACKTIME` pair): taken on form
    /// entry when empty so direct form-to-form switches
    /// keep the original regular times, restored on
    /// unshift (`InitDataForForm` default arm,
    /// `Player.cpp:18143`). Same snapshot discipline as
    /// `transform_base_scale`.
    pub shapeshift_base_attack_ms: Option<[f32; 2]>,
}

impl UnitBase {
    #[must_use]
    pub fn new(world: WorldObjectBase) -> Self {
        Self {
            world,
            create_stats: [0.0; MAX_STATS],
            create_health: 0,
            create_mana: 0,
            speed_rate: [1.0; MAX_MOVE_TYPE],
            base_speed_rate: [1.0; MAX_MOVE_TYPE],
            display_speed_walk: 1.0,
            display_speed_run: 1.0,
            model_collision_height: 2.0,
            death_state: DeathState::Alive,
            spline: mangos_movement::MoveSpline::new(),
            pending_spline_done: false,
            movement_counter: 0,
            pending_movement_changes: std::collections::VecDeque::new(),
            mod_attack_speed_pct: [1.0; 3],
            transform_spell: 0,
            shapeshift_spell: 0,
            shapeshift_display_id: 0,
            transform_base_scale: None,
            auras: Vec::new(),
            attack_power_mods: [0.0, 0.0],
            ranged_attack_power_mods: [0.0, 0.0],
            attack_power_mult: [1.0, 1.0],
            pct_aura_dodge: 0.0,
            pct_aura_parry: 0.0,
            pct_aura_block: 0.0,
            pct_aura_crit_melee: 0.0,
            pct_aura_crit_ranged: 0.0,
            pct_aura_shield_blockvalue: 0.0,
            predatory_strikes_mult: 0.0,
            spell_crit_chance: [0.0; MAX_SPELL_SCHOOL],
            stat_mods: [StatModGroup::default(); MAX_STATS],
            gcd_until_ms: 0,
            gcd_map: std::collections::HashMap::new(),
            attack_timers: [0, 0],
            ranged_attack_timer: 0,
            melee_victim: None,
            extra_attacks: 0,
            last_combat_ms: 0,
            damage_taken_history: std::collections::HashMap::new(),
            last_damage_taken_ms: 0,
            last_mana_use_timer_ms: 0,
            last_mana_use_spell: 0,
            base_attack_power: 0.0,
            unit_state: 0,
            base_weapon_damage: [[(1.0, 2.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)]; 3],
            weapon_damage_school: [[0; MAX_ITEM_PROTO_DAMAGES]; 3],
            weapon_damage_count: [1; 3],
            ammo_dps: 0.0,
            damage_mods: [
                StatModGroup::default(),
                StatModGroup {
                    total_pct: 0.5,
                    ..StatModGroup::default()
                },
                StatModGroup::default(),
            ],
            damage_phys_mod: StatModGroup::default(),
            damage_enchant_total: [0.0; 3],
            has_usable_offhand: false,
            visibility: UnitVisibility::On,
            totem_slots: [mangos_guid::ObjectGuid::EMPTY; 4],
            reactive_defense: None,
            reactive_hunter_parry: None,
            reactive_overpower: None,
            shapeshift_base_attack_ms: None,
        }
    }

    /// Returns the runtime visibility.
    #[must_use]
    pub fn get_visibility(&self) -> UnitVisibility {
        self.visibility
    }

    /// Speed for `move_type` without aura modifiers: base speed times
    /// rate (display rates fold into `speed_rate` for creatures at
    /// spawn).
    #[must_use]
    pub fn speed(&self, move_type: usize) -> f32 {
        BASE_MOVE_SPEED[move_type] * self.speed_rate[move_type]
    }

    /// True when any bit of `state` is set.
    #[must_use]
    pub fn has_unit_state(&self, state: u32) -> bool {
        self.unit_state & state != 0
    }

    /// Sets state bits.
    pub fn add_unit_state(&mut self, state: u32) {
        self.unit_state |= state;
    }

    /// Clears state bits.
    pub fn clear_unit_state(&mut self, state: u32) {
        self.unit_state &= !state;
    }

    /// True when no movement state bit is set.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        !self.has_unit_state(UNIT_STATE_MOVING)
    }

    /// Returns the movement counter, then post-increments it.
    pub fn movement_counter_and_inc(&mut self) -> u32 {
        let current = self.movement_counter;
        self.movement_counter = self.movement_counter.wrapping_add(1);
        current
    }

    /// True when a pending movement change exists (any, or of the
    /// given type).
    #[must_use]
    pub fn has_pending_movement_change(&self, change_type: Option<u8>) -> bool {
        match change_type {
            None => !self.pending_movement_changes.is_empty(),
            Some(t) => self
                .pending_movement_changes
                .iter()
                .any(|c| c.change_type == t),
        }
    }

    /// Matches a pending speed change by counter, type, and flat speed
    /// within 0.01; erases on hit.
    pub fn find_pending_speed_change(
        &mut self,
        speed_received: f32,
        movement_counter: u32,
        move_type: usize,
    ) -> bool {
        let want = speed_change_type(move_type);
        let hit = self.pending_movement_changes.iter().position(|c| {
            c.movement_counter == movement_counter
                && c.change_type == want
                && (c.new_value - speed_received).abs() <= 0.01
        });
        match hit {
            Some(idx) => {
                self.pending_movement_changes.remove(idx);
                true
            }
            None => false,
        }
    }

    /// Matches a pending knockback change by counter, type, and all
    /// four jump fields within 0.01; erases on hit.
    pub fn find_pending_knockback_change(
        &mut self,
        jump: &mangos_movement::movement_info::JumpInfo,
        movement_counter: u32,
    ) -> bool {
        let hit = self.pending_movement_changes.iter().position(|c| {
            c.movement_counter == movement_counter
                && c.change_type == MOVEMENT_CHANGE_KNOCK_BACK
                && c.knockback.is_some_and(|k| {
                    (k.speed_xy - jump.xy_speed).abs() <= 0.01
                        && (k.speed_z - jump.z_speed).abs() <= 0.01
                        && (k.vcos - jump.cos_angle).abs() <= 0.01
                        && (k.vsin - jump.sin_angle).abs() <= 0.01
                })
        });
        match hit {
            Some(idx) => {
                self.pending_movement_changes.remove(idx);
                true
            }
            None => false,
        }
    }

    /// Matches a pending teleport change by counter and type; erases
    /// on hit.
    pub fn find_pending_teleport_change(&mut self, movement_counter: u32) -> bool {
        let hit = self.pending_movement_changes.iter().position(|c| {
            c.movement_counter == movement_counter && c.change_type == MOVEMENT_CHANGE_TELEPORT
        });
        match hit {
            Some(idx) => {
                self.pending_movement_changes.remove(idx);
                true
            }
            None => false,
        }
    }

    /// Matches a pending flag change by counter, type, and apply;
    /// erases on hit.
    pub fn find_pending_flag_change(
        &mut self,
        change_type: u8,
        movement_counter: u32,
        apply: bool,
    ) -> bool {
        let hit = self.pending_movement_changes.iter().position(|c| {
            c.movement_counter == movement_counter
                && c.change_type == change_type
                && c.apply == apply
        });
        match hit {
            Some(idx) => {
                self.pending_movement_changes.remove(idx);
                true
            }
            None => false,
        }
    }

    /// The six speeds written in a living movement block.
    #[must_use]
    pub fn speeds(&self) -> [f32; 6] {
        let mut out = [0.0f32; 6];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = self.speed(i);
        }
        out
    }

    // -- values shorthand (marks flow through ObjectBase) ----

    /// Mutable update-values mirror (map-layer writes:
    /// aura slots, combat flags, attack power mods).
    pub fn values(&mut self) -> &mut crate::values::Values {
        self.world.object.values_mut()
    }

    #[must_use]
    pub fn race(&self) -> u8 {
        self.world
            .object
            .values()
            .get_byte(offsets::UNIT_FIELD_BYTES_0, 0)
    }

    #[must_use]
    pub fn class(&self) -> u8 {
        self.world
            .object
            .values()
            .get_byte(offsets::UNIT_FIELD_BYTES_0, 1)
    }

    #[must_use]
    pub fn gender(&self) -> u8 {
        self.world
            .object
            .values()
            .get_byte(offsets::UNIT_FIELD_BYTES_0, 2)
    }

    #[must_use]
    pub fn power_type(&self) -> u8 {
        self.world
            .object
            .values()
            .get_byte(offsets::UNIT_FIELD_BYTES_0, 3)
    }

    #[must_use]
    pub fn level(&self) -> u32 {
        self.world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_LEVEL)
    }

    #[must_use]
    pub fn health(&self) -> u32 {
        self.world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_HEALTH)
    }

    #[must_use]
    pub fn max_health(&self) -> u32 {
        self.world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_MAXHEALTH)
    }

    /// Records damage taken for honor-on-death accounting, expiring
    /// the 60s window at record time (same observable at death).
    pub fn record_damage_taken(&mut self, from: mangos_guid::ObjectGuid, damage: u32, now_ms: u32) {
        if now_ms.wrapping_sub(self.last_damage_taken_ms) > 60_000 {
            self.damage_taken_history.clear();
        }
        *self.damage_taken_history.entry(from).or_default() += damage;
        self.last_damage_taken_ms = now_ms;
    }

    /// Sets health, capped at max health.
    pub fn set_health(&mut self, value: u32) {
        let value = value.min(self.max_health());
        self.values().set_u32(offsets::UNIT_FIELD_HEALTH, value);
    }

    /// Sets max health, clamping current health down to a shrunken max.
    pub fn set_max_health(&mut self, value: u32) {
        self.values().set_u32(offsets::UNIT_FIELD_MAXHEALTH, value);
        if self.health() > value {
            self.set_health(value);
        }
    }

    /// Reads the healthless-20% aura-state bit
    /// (`HasAuraState`, `Unit.h:823`).
    #[must_use]
    pub fn has_healthless_20_flag(&self) -> bool {
        self.world
            .object
            .values()
            .has_flag(offsets::UNIT_FIELD_AURASTATE, UNIT_AURASTATE_HEALTHLESS_20)
    }

    /// Writes the healthless-20% aura-state bit (the
    /// `ModifyAuraState` half for this flag).
    pub fn set_healthless_20_flag(&mut self, apply: bool) {
        if apply {
            self.values()
                .set_flag(offsets::UNIT_FIELD_AURASTATE, UNIT_AURASTATE_HEALTHLESS_20);
        } else {
            self.values()
                .remove_flag(offsets::UNIT_FIELD_AURASTATE, UNIT_AURASTATE_HEALTHLESS_20);
        }
    }

    /// Recomputes the healthless-20% aura-state bit from
    /// live health for alive units only (`Unit::Update`,
    /// `Unit.cpp:312-313`). Dead units keep whatever
    /// death left (cleared; `:7463`).
    pub fn refresh_healthless_20_flag(&mut self) {
        if !self.is_alive() {
            return;
        }
        let hp = self.health();
        let max = self.max_health();
        #[allow(clippy::cast_precision_loss)]
        let below = max > 0 && (hp as f32) < (max as f32) * 0.20;
        self.set_healthless_20_flag(below);
    }

    #[must_use]
    pub fn power(&self, power: usize) -> u32 {
        self.world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_POWER1 + power as u16)
    }

    #[must_use]
    pub fn max_power(&self, power: usize) -> u32 {
        self.world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_MAXPOWER1 + power as u16)
    }

    /// Writes the current power value.
    pub fn set_power(&mut self, power: usize, value: u32) {
        self.values()
            .set_u32(offsets::UNIT_FIELD_POWER1 + power as u16, value);
    }

    /// Health aura-modifier totals over active auras: total value sums
    /// effect type 34 amounts, total pct multiplies effect type 133.
    /// The base-pct register has no 1.12 source and stays 1.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn health_modifier_groups(&self) -> (f32, f32) {
        let mut total = 0.0f32;
        let mut pct = 1.0f32;
        for e in self.auras.iter().flat_map(|h| h.effects.iter().flatten()) {
            match e.aura_type {
                34 => total += e.amount as f32,
                133 => pct *= (100.0 + e.amount as f32) / 100.0,
                _ => {}
            }
        }
        (total, pct)
    }

    /// Power aura-modifier totals over active auras for the given
    /// power: total value sums effect type 35 amounts (matching power
    /// misc), total pct multiplies effect type 132.
    #[must_use]
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
    pub fn power_modifier_groups(&self, power: usize) -> (f32, f32) {
        let mut total = 0.0f32;
        let mut pct = 1.0f32;
        for e in self.auras.iter().flat_map(|h| h.effects.iter().flatten()) {
            if e.misc_value != power as i32 {
                continue;
            }
            match e.aura_type {
                35 => total += e.amount as f32,
                132 => pct *= (100.0 + e.amount as f32) / 100.0,
                _ => {}
            }
        }
        (total, pct)
    }

    /// Sets max power, clamping current power down to a shrunken max.
    pub fn set_max_power(&mut self, power: usize, value: u32) {
        self.values()
            .set_u32(offsets::UNIT_FIELD_MAXPOWER1 + power as u16, value);
        if self.power(power) > value {
            self.set_power(power, value);
        }
    }

    /// Create-time power for a player-shaped unit: rage 1000, energy
    /// 100, everything else 0.
    #[must_use]
    pub fn create_power(&self, power: usize) -> u32 {
        match power {
            POWER_MANA => self.create_mana,
            POWER_RAGE => 1000,
            POWER_ENERGY => 100,
            _ => 0,
        }
    }

    /// Reads the stat word as **unsigned** and converts to float — a
    /// negative stat (writable only through raw setters) reads back
    /// huge.
    #[must_use]
    #[allow(clippy::cast_precision_loss)] // Precision loss is inherent to the u32-to-float read
    pub fn stat(&self, stat: usize) -> f32 {
        self.world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_STAT0 + stat as u16) as f32
    }

    /// Writes the stat with negatives clamped to 0.
    pub fn set_stat(&mut self, stat: usize, value: i32) {
        self.values()
            .set_stat_i32(offsets::UNIT_FIELD_STAT0 + stat as u16, value);
    }

    /// Crit data {base, rate0, rate1} per class
    /// (`GetSpellCritFromIntellect`, `Unit.cpp:2831-2848`).
    const CRIT_DATA: [[f32; 3]; 12] = [
        [0.0, 0.0, 10.0],
        [0.0, 0.0, 10.0],
        [3.70, 14.77, 0.65],
        [0.0, 0.0, 10.0],
        [0.0, 0.0, 10.0],
        [2.97, 10.03, 0.82],
        [0.0, 0.0, 10.0],
        [3.54, 11.51, 0.80],
        [3.70, 14.77, 0.65],
        [3.18, 11.30, 0.82],
        [0.0, 0.0, 10.0],
        [3.33, 12.41, 0.79],
    ];

    /// Intellect crit for players, flat 5.0 for anything else
    /// (`GetSpellCritFromIntellect`, `Unit.cpp:2822-2864`).
    /// Intellect reads the stat word oracle-true (`GetStat`,
    /// `Unit.h:390`: u32 -> float).
    fn spell_crit_from_intellect(&self) -> f32 {
        if !self.guid().is_player() {
            return 5.0;
        }
        let idx = usize::from(self.class()).min(11);
        let intellect = self.stat(STAT_INTELLECT);
        #[allow(clippy::cast_precision_loss)]
        let level = self.level() as f32;
        let ratio = Self::CRIT_DATA[idx][1] + Self::CRIT_DATA[idx][2] * level;
        (Self::CRIT_DATA[idx][0] + intellect / ratio).max(0.0)
    }

    /// Unfiltered `MOD_SPELL_CRIT_CHANCE` (57) holder-amount sum —
    /// the same holders the map-side `total_aura_modifier` sums
    /// (`UpdateSpellCritChance`, `Unit.cpp:2878-2879`; JEF-505:
    /// the store reads 57, not the melee-crit aura 52).
    fn aura_spell_crit_sum(auras: &[crate::aura::AuraHolder]) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        {
            auras
                .iter()
                .flat_map(|h| h.effects.iter().flatten())
                .filter(|e| e.aura_type == mangos_spells::defines::aura::MOD_SPELL_CRIT_CHANCE)
                .map(|e| e.amount)
                .sum::<i32>() as f32
        }
    }

    /// School-masked `MOD_SPELL_CRIT_CHANCE_SCHOOL` (71) sum for one
    /// school bit (`UpdateSpellCritChance`, `Unit.cpp:2880-2881`;
    /// JEF-505).
    fn aura_spell_crit_school_sum(auras: &[crate::aura::AuraHolder], school_mask: i32) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        {
            auras
                .iter()
                .flat_map(|h| h.effects.iter().flatten())
                .filter(|e| {
                    e.aura_type == mangos_spells::defines::aura::MOD_SPELL_CRIT_CHANCE_SCHOOL
                        && e.misc_value & school_mask != 0
                })
                .map(|e| e.amount)
                .sum::<i32>() as f32
        }
    }

    /// Recompute the maintained per-school spell-crit store
    /// (`UpdateAllSpellCritChances`, `Unit.cpp:2887-2891`): normal
    /// forced 0, every magic school the intellect crit plus the
    /// aura-57 sum plus the school-masked aura-71 sum (JEF-505:
    /// `Unit.cpp:2875-2884`). Called from the player/creature
    /// refresh paths (stat/level/equip) and — via the map `has_pct`
    /// gate — aura-57/71 add/remove. No final floor (the oracle
    /// stores the raw sum); the roll-time victim/shatter terms and
    /// the critical-chance spellmod compose at the roll
    /// (`IsSpellCrit`, `Unit.cpp:5414-5480`).
    pub fn update_all_spell_crit_chances(&mut self) {
        let base = self.spell_crit_from_intellect() + Self::aura_spell_crit_sum(&self.auras);
        let mut slots = [0.0f32; MAX_SPELL_SCHOOL];
        for (slot, entry) in slots.iter_mut().enumerate().skip(1) {
            #[allow(clippy::cast_possible_wrap)]
            let mask = 1i32 << slot;
            *entry = base + Self::aura_spell_crit_school_sum(&self.auras, mask);
        }
        self.spell_crit_chance = slots;
    }

    /// Updates one stat group's modifier register; the caller runs
    /// the derived-stat refresh (map-side, following the attack-power
    /// mod pattern).
    pub fn handle_stat_modifier(
        &mut self,
        stat: usize,
        kind: StatModKind,
        amount: f32,
        apply: bool,
    ) {
        let group = &mut self.stat_mods[stat];
        match kind {
            StatModKind::BaseValue => group.base_value += if apply { amount } else { -amount },
            StatModKind::TotalValue => group.total_value += if apply { amount } else { -amount },
            StatModKind::BasePct => apply_percent_mod_float_var(&mut group.base_pct, amount, apply),
            StatModKind::TotalPct => {
                apply_percent_mod_float_var(&mut group.total_pct, amount, apply);
            }
        }
    }

    /// Updates one per-hand damage group register (the
    /// `handle_stat_modifier` shape over `damage_mods`;
    /// `att` clamps to main/off/ranged like the damage
    /// read). The caller runs the weapon-damage field
    /// refresh (map-side `has_dmg` gate, following the
    /// `has_ap` precedent).
    pub fn handle_damage_modifier(
        &mut self,
        att: usize,
        kind: StatModKind,
        amount: f32,
        apply: bool,
    ) {
        let group = &mut self.damage_mods[att.min(2)];
        match kind {
            StatModKind::BaseValue => group.base_value += if apply { amount } else { -amount },
            StatModKind::TotalValue => group.total_value += if apply { amount } else { -amount },
            StatModKind::BasePct => apply_percent_mod_float_var(&mut group.base_pct, amount, apply),
            StatModKind::TotalPct => {
                apply_percent_mod_float_var(&mut group.total_pct, amount, apply);
            }
        }
    }

    /// Updates one physical-damage group register (generic
    /// `MOD_DAMAGE_DONE`; same maintenance shape as the
    /// per-hand arms above).
    pub fn handle_damage_phys_modifier(&mut self, kind: StatModKind, amount: f32, apply: bool) {
        let group = &mut self.damage_phys_mod;
        match kind {
            StatModKind::BaseValue => group.base_value += if apply { amount } else { -amount },
            StatModKind::TotalValue => group.total_value += if apply { amount } else { -amount },
            StatModKind::BasePct => apply_percent_mod_float_var(&mut group.base_pct, amount, apply),
            StatModKind::TotalPct => {
                apply_percent_mod_float_var(&mut group.total_pct, amount, apply);
            }
        }
    }

    /// Whether the equipped weapon for `att` is usable
    /// (`CanUseEquippedWeapon`, `Unit.h:976-990`): false in
    /// attack-speed-overridden forms (CAT/BEAR/DIREBEAR,
    /// `SharedDefines.h:1469-1480`, read live off
    /// `UNIT_FIELD_BYTES_1` byte 2 like the DRV-19
    /// cascade), false for mainhand while the disarm flag
    /// is set (`UNIT_FLAG_DISARMED`), true otherwise
    /// (offhand/ranged ignore disarm). Broken is not read
    /// here — the oracle checks it at the
    /// `GetWeaponForAttack` nonbroken gate, which the
    /// refresh mirrors by skipping broken rows.
    #[must_use]
    pub fn can_use_equipped_weapon(&self, att: usize) -> bool {
        let form = self
            .world
            .object
            .values()
            .get_byte(offsets::UNIT_FIELD_BYTES_1, 2);
        if matches!(form, FORM_CAT | FORM_BEAR | FORM_DIREBEAR) {
            return false;
        }
        if att == 0
            && self
                .world
                .object
                .values()
                .get_u32(offsets::UNIT_FIELD_FLAGS)
                & UNIT_FLAG_DISARMED
                != 0
        {
            return false;
        }
        true
    }

    /// Total stat value with the item-fed base aggregate passed
    /// separately (players; creatures pass 0):
    /// `((create + base) * base_pct + total) * total_pct`,
    /// 0 when the total-pct register is non-positive.
    #[must_use]
    pub fn total_stat_value(&self, stat: usize, item_base: f32) -> f32 {
        let group = &self.stat_mods[stat];
        if group.total_pct <= 0.0 {
            return 0.0;
        }
        let mut value = self.create_stats[stat] + item_base + group.base_value;
        value *= group.base_pct;
        value += group.total_value;
        value *= group.total_pct;
        value
    }

    /// Total stat value with an extra `TOTAL_VALUE` term from the
    /// recomputed enchant aggregate (players):
    /// `((create + base) * base_pct + total + extra) * total_pct`,
    /// 0 when the total-pct register is non-positive. The enchant
    /// term composes after base pct, like the C++
    /// `ApplyEnchantment` STAT arm (`TOTAL_VALUE`,
    /// `Player.cpp:11740-11761`) — never in `item_base`, where
    /// Kings-style base pct would scale it.
    #[must_use]
    pub fn total_stat_value_extra(&self, stat: usize, item_base: f32, extra_total: f32) -> f32 {
        let group = &self.stat_mods[stat];
        if group.total_pct <= 0.0 {
            return 0.0;
        }
        let mut value = self.create_stats[stat] + item_base + group.base_value;
        value *= group.base_pct;
        value += group.total_value + extra_total;
        value *= group.total_pct;
        value
    }

    /// Writes armor (resistance school 0) through the stat setter.
    pub fn set_armor(&mut self, value: i32) {
        self.values()
            .set_stat_i32(offsets::UNIT_FIELD_RESISTANCES, value);
    }

    /// Writes a resistance school as a plain signed value.
    pub fn set_resistance(&mut self, school: usize, value: i32) {
        self.values()
            .set_i32(offsets::UNIT_FIELD_RESISTANCES + school as u16, value);
    }

    #[must_use]
    pub fn display_id(&self) -> u32 {
        self.world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_DISPLAYID)
    }

    #[must_use]
    pub fn native_display_id(&self) -> u32 {
        self.world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_NATIVEDISPLAYID)
    }

    #[must_use]
    pub fn faction_template(&self) -> u32 {
        self.world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_FACTIONTEMPLATE)
    }

    /// Writes the faction template id (template-store lookups live
    /// in the map/spell layers).
    pub fn set_faction_template(&mut self, template_id: u32) {
        self.values()
            .set_u32(offsets::UNIT_FIELD_FACTIONTEMPLATE, template_id);
    }

    #[must_use]
    pub fn guid(&self) -> ObjectGuid {
        self.world.object.object_guid()
    }

    #[must_use]
    pub fn is_alive(&self) -> bool {
        matches!(self.death_state, DeathState::Alive | DeathState::JustAlived)
    }

    /// Stand state: `UNIT_FIELD_BYTES_1` byte 0.
    #[must_use]
    pub fn stand_state(&self) -> u8 {
        self.world
            .object
            .values()
            .get_byte(offsets::UNIT_FIELD_BYTES_1, 0)
    }

    /// True for stand state 0 (stand) or 7 (dead).
    #[must_use]
    pub fn is_standing_up(&self) -> bool {
        matches!(self.stand_state(), 0 | 7)
    }

    /// True when the in-combat flag (0x00080000) is set in
    /// `UNIT_FIELD_FLAGS`.
    #[must_use]
    pub fn is_in_combat(&self) -> bool {
        self.world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_FLAGS)
            & 0x0008_0000
            != 0
    }

    /// Arms the five-second mana-use timer.
    pub fn set_last_mana_use(&mut self, spell_id: u32) {
        self.last_mana_use_timer_ms = 5000;
        self.last_mana_use_spell = spell_id;
    }

    /// True while the five-second timer is armed.
    #[must_use]
    pub fn is_under_last_mana_use_effect(&self) -> bool {
        self.last_mana_use_timer_ms != 0
    }

    /// Counts the mana-use timer down by `diff_ms`, clearing it (and
    /// the spell id) on expiry. The channeled-cast exception has no
    /// source here — no channeled spell exists in the current spell
    /// engine — so the timer always clears on expiry.
    pub fn update_last_mana_use(&mut self, diff_ms: u32) {
        if self.last_mana_use_timer_ms == 0 {
            return;
        }
        if diff_ms >= self.last_mana_use_timer_ms {
            self.last_mana_use_timer_ms = 0;
            self.last_mana_use_spell = 0;
        } else {
            self.last_mana_use_timer_ms -= diff_ms;
        }
    }

    /// Health regenerated per 2-second tick by class. Class ids:
    /// warrior 1, paladin 2, hunter 3, rogue 4, priest 5, shaman 7,
    /// mage 8, warlock 9, druid 11. Floored at 0.
    #[must_use]
    pub fn regen_hp_per_spirit(&self) -> f32 {
        let spirit = self.stat(STAT_SPIRIT);
        let regen = match self.class() {
            11 | 8 => spirit * 0.11 + 1.0,
            3 => spirit * 0.43 - 5.5,
            2 => spirit * 0.25,
            5 => spirit * 0.15 + 1.4,
            4 => spirit * 0.84 - 13.0,
            7 => spirit * 0.28 - 3.6,
            9 => spirit * 0.12 + 1.5,
            1 => spirit * 1.26 - 22.6,
            _ => 0.0,
        };
        regen.max(0.0)
    }

    /// Mana regenerated per second by class (per-tick values halved).
    /// Classes without a case return 0.
    #[must_use]
    pub fn regen_mp_per_spirit(&self) -> f32 {
        let spirit = self.stat(STAT_SPIRIT);
        let addvalue = match self.class() {
            11 | 3 | 2 | 9 => spirit / 5.0 + 15.0,
            8 | 5 => spirit / 4.0 + 12.5,
            7 => spirit / 5.0 + 17.0,
            _ => 0.0,
        };
        addvalue / 2.0
    }

    /// Attack power from strength/agility over the current stat fields.
    /// The form arm reads the live shapeshift byte
    /// (`UNIT_FIELD_BYTES_1` byte 2); `predatory_mult` is
    /// the map-fed Predatory Strikes level multiplier
    /// (DUMMY/icon-1563 amount / 100, 0 without the
    /// talent), which only the feral arms consume.
    #[must_use]
    pub fn attack_power_from_stats(&self, ranged: bool, predatory_mult: f32) -> f32 {
        #[allow(clippy::cast_precision_loss)] // Precision loss is inherent to the float stat math
        let level = self.level() as f32;
        let form = self
            .world
            .object
            .values()
            .get_byte(offsets::UNIT_FIELD_BYTES_1, 2);
        Self::attack_power_for_stats(
            self.class(),
            level,
            self.stat(STAT_STRENGTH),
            self.stat(STAT_AGILITY),
            ranged,
            form,
            predatory_mult,
        )
    }

    /// Attack power from explicit strength/agility over the class
    /// table (C++ `GetAttackPowerFromStrengthAndAgility`,
    /// `StatSystem.cpp:193-303`). The current-field reader above
    /// delegates here; the creature refresh (EXC-DRV-9) calls it
    /// twice (current minus create words) for the mods-half delta.
    /// Druid form arms (JEF-455 DRV-19): feral ranged reads
    /// 0.0 (`:210-222`), melee CAT reads `level * mult +
    /// strength * 2 + agility - 20` (`:281`, the 1.7+ arm —
    /// live at the 1.12.1 build pin), BEAR/DIREBEAR drop
    /// the agility term (`:286`), and caster form reads
    /// `strength * 2 - 20` (`:289`). The oracle scans the
    /// mult only in feral forms (`:253-273`); the caster
    /// arm ignores it, so an unconditional input is
    /// equivalent. Creature callers pass caster form (0):
    /// creatures do not shapeshift.
    #[must_use]
    pub fn attack_power_for_stats(
        class: u8,
        level: f32,
        strength: f32,
        agility: f32,
        ranged: bool,
        form: u8,
        predatory_mult: f32,
    ) -> f32 {
        let feral = matches!(form, FORM_CAT | FORM_BEAR | FORM_DIREBEAR);
        if ranged {
            match class {
                // hunter
                3 => level * 2.0 + agility * 2.0 - 10.0,
                // rogue, warrior
                4 | 1 => level + agility - 10.0,
                // druid in feral form
                11 if feral => 0.0,
                // druid caster form and everyone else
                _ => agility - 10.0,
            }
        } else {
            match class {
                // warrior, paladin
                1 | 2 => level * 3.0 + strength * 2.0 - 20.0,
                // rogue, hunter
                4 | 3 => level * 2.0 + strength + agility - 20.0,
                // shaman
                7 => level * 2.0 + strength * 2.0 - 20.0,
                // druid CAT
                11 if form == FORM_CAT => level * predatory_mult + strength * 2.0 + agility - 20.0,
                // druid BEAR/DIREBEAR
                11 if feral => level * predatory_mult + strength * 2.0 - 20.0,
                // druid caster form
                11 => strength * 2.0 - 20.0,
                // mage, priest, warlock
                8 | 5 | 9 => strength - 10.0,
                _ => 0.0,
            }
        }
    }

    /// Total attack power: base field + signed mod halves, floored at
    /// 0, scaled by `1 + multiplier`. `att` selects main (0), off (1),
    /// or ranged (2); offhand shares the melee fields.
    #[must_use]
    pub fn total_attack_power(&self, att: usize) -> f32 {
        let v = self.world.object.values();
        let (index, index_mod, index_mult) = if att == 2 {
            (
                offsets::UNIT_FIELD_RANGED_ATTACK_POWER,
                offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MODS,
                offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MULTIPLIER,
            )
        } else {
            (
                offsets::UNIT_FIELD_ATTACK_POWER,
                offsets::UNIT_FIELD_ATTACK_POWER_MODS,
                offsets::UNIT_FIELD_ATTACK_POWER_MULTIPLIER,
            )
        };
        let ap = v.get_i32(index)
            + i32::from(v.get_i16(index_mod, 0))
            + i32::from(v.get_i16(index_mod, 1));
        if ap < 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)] // Precision loss is inherent to the float stat math
        let ap = ap as f32;
        ap * (1.0 + v.get_f32(index_mult))
    }

    /// Min/max damage with live damage-modifier groups
    /// (`Player::CalculateMinMaxDamage`,
    /// `StatSystem.cpp:353-446`): row 0 of [`Self::calculate_min_max_damage_indexed`].
    /// `att` as in [`Self::total_attack_power`].
    #[must_use]
    pub fn calculate_min_max_damage(&self, att: usize) -> (f32, f32) {
        self.calculate_min_max_damage_indexed(att, 0)
    }

    /// Row-indexed [`Self::calculate_min_max_damage`]
    /// (`Player::CalculateMinMaxDamage`, `StatSystem.cpp:353-446`):
    /// row `index` reads its own weapon range (`:379-380`),
    /// gated to 0/0 for the offhand without a usable weapon
    /// (`GetWeaponDamageRange` offhand arm, `Unit.cpp:8165-8166`).
    /// Groups (`:373-377`): `base_value` is the AP term (row 0
    /// only), `base_pct` is the constant 1.0 (no C++ writer),
    /// `total_value` is aura per-hand plus enchant per-hand,
    /// `total_pct` is the per-hand register (0 when
    /// non-positive, `Unit.cpp:7984-7985`; offhand starts at
    /// 0.5), `total_phys` is the composed physical group
    /// (`GetTotalAuraModValue`, `Unit.cpp:8036-8053`). Feral
    /// forms (CAT/BEAR/DIREBEAR, `SharedDefines.h:1469-1480`)
    /// override the row-0 weapon to `min(level,60) *
    /// 0.85/1.25 * speed` and drop the total (`:382-424`;
    /// post-1.6.1 default — the build pin is 1.12.1), rows
    /// past 0 read 0/0 there (`:387-393`); an unusable
    /// mainhand (disarmed, `Unit.h:976-990`) reads fists
    /// 1.0/2.0 with no total (`:425-430`); ranged row 0
    /// otherwise adds the ammo term (`:431-435`, the DRV-18
    /// ammo sub-arm covered by the DRV-16c fix — not
    /// reduplicated here). Past row 0 the base, total, and
    /// physical terms zero (`:437-442`; the AP arm is
    /// DRV-17, the total/phys arms land here with the
    /// terms). Compose (`:444-445`).
    #[must_use]
    pub fn calculate_min_max_damage_indexed(&self, att: usize, index: usize) -> (f32, f32) {
        let att = att.min(2);
        let v = self.world.object.values();
        let attack_time_ms = match att {
            1 => v.get_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1),
            2 => v.get_f32(offsets::UNIT_FIELD_RANGEDATTACKTIME),
            _ => v.get_f32(offsets::UNIT_FIELD_BASEATTACKTIME),
        };
        // `GetAPMultiplier` non-normalized arm.
        let att_speed = attack_time_ms / 1000.0;
        let base_value = if index == 0 {
            self.total_attack_power(att) / 14.0 * att_speed
        } else {
            0.0
        };
        // No C++ writer feeds damage `BASE_PCT` — the constant default.
        let base_pct = 1.0;
        let group = &self.damage_mods[att];
        let mut total_value = group.total_value + self.damage_enchant_total[att];
        // `GetModifierValue` TOTAL_PCT arm: non-positive reads 0.
        let total_pct = if group.total_pct <= 0.0 {
            0.0
        } else {
            group.total_pct
        };
        // `GetTotalAuraModValue(UNIT_MOD_DAMAGE_PHYSICAL)`.
        let phys = &self.damage_phys_mod;
        let mut total_phys = if phys.total_pct <= 0.0 {
            0.0
        } else {
            (phys.base_value * phys.base_pct + phys.total_value) * phys.total_pct
        };
        let (mut weapon_min, mut weapon_max) =
            self.base_weapon_damage[att][index.min(MAX_ITEM_PROTO_DAMAGES - 1)];
        if att == 1 && !self.has_usable_offhand {
            weapon_min = 0.0;
            weapon_max = 0.0;
        }
        let form = v.get_byte(offsets::UNIT_FIELD_BYTES_1, 2);
        if matches!(form, FORM_CAT | FORM_BEAR | FORM_DIREBEAR) {
            if index > 0 {
                weapon_min = 0.0;
                weapon_max = 0.0;
            } else {
                #[allow(clippy::cast_precision_loss)]
                // Precision loss is inherent to the conversion (capped at 60, exact)
                let lvl = self.level().min(60) as f32;
                weapon_min = lvl * 0.85 * att_speed;
                weapon_max = lvl * 1.25 * att_speed;
                total_value = 0.0;
            }
        } else if !self.can_use_equipped_weapon(att) {
            weapon_min = 1.0;
            weapon_max = 2.0;
            total_value = 0.0;
        } else if att == 2 && index == 0 {
            let ammo = self.ammo_dps * att_speed;
            weapon_min += ammo;
            weapon_max += ammo;
        }
        if index != 0 {
            total_value = 0.0;
            total_phys = 0.0;
        }
        let min = ((base_value + weapon_min) * base_pct + total_value + total_phys) * total_pct;
        let max = ((base_value + weapon_max) * base_pct + total_value + total_phys) * total_pct;
        (min, max)
    }
}

/// Model data precomputed by the caller from the creature
/// display/model DBC rows plus the display-info addon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelData {
    /// `CreatureDisplayInfo.ModelId` (feeds the
    /// `FORM_CREATUREBEAR` display switch).
    pub model_id: u32,
    /// Model scale times display scale (validated).
    pub native_scale: f32,
    pub bounding_radius: f32,
    pub combat_reach: f32,
    /// `collisionHeight / modelScale`, if a model entry with
    /// positive values exists.
    pub collision_height: Option<f32>,
}

impl UnitBase {
    /// Writes the display id plus model data (bounding radius, combat
    /// reach, collision height). Without model data — or with zero
    /// bounding radius — the fallback writes 1.5/1.5.
    pub fn set_display_id(&mut self, display_id: u32, model: Option<ModelData>) {
        self.values()
            .set_u32(offsets::UNIT_FIELD_DISPLAYID, display_id);
        let scale = self.world.object.object_scale();
        match model {
            Some(m) if m.bounding_radius != 0.0 => {
                let ratio = scale / m.native_scale;
                self.values().set_f32(
                    offsets::UNIT_FIELD_BOUNDINGRADIUS,
                    ratio * m.bounding_radius,
                );
                self.values()
                    .set_f32(offsets::UNIT_FIELD_COMBATREACH, ratio * m.combat_reach);
                if let Some(h) = m.collision_height {
                    self.model_collision_height = h * ratio;
                }
            }
            _ => {
                self.values().set_f32(offsets::UNIT_FIELD_COMBATREACH, 1.5);
                self.values()
                    .set_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS, 1.5);
            }
        }
    }

    /// Writes the native display id.
    pub fn set_native_display_id(&mut self, display_id: u32) {
        self.values()
            .set_u32(offsets::UNIT_FIELD_NATIVEDISPLAYID, display_id);
    }
}

#[cfg(test)]
mod tests {
    use super::{STAT_SPIRIT, UnitBase, WorldObjectBase};
    use crate::object::ObjectBase;
    use mangos_guid::TypeId;
    use mangos_protocol::update_data::ObjectUpdateFlags;
    use mangos_protocol::update_field_table::{UNIT_END, offsets};
    use mangos_protocol::update_fields::TypeMask;

    fn unit_with(class: u8, spirit: i32) -> UnitBase {
        let object = ObjectBase::new(
            TypeId::Player,
            TypeMask::OBJECT.union(TypeMask::UNIT),
            ObjectUpdateFlags(ObjectUpdateFlags::ALL),
            UNIT_END,
        );
        let mut unit = UnitBase::new(WorldObjectBase::new(object));
        unit.values()
            .set_byte(offsets::UNIT_FIELD_BYTES_0, 1, class);
        unit.set_stat(STAT_SPIRIT, spirit);
        unit
    }

    #[test]
    fn knockback_pending_matches_within_tolerance_and_erases() {
        use super::{KnockbackInfo, MOVEMENT_CHANGE_KNOCK_BACK, PendingMovementChange};
        use mangos_movement::movement_info::JumpInfo;
        let mut unit = unit_with(1, 0);
        unit.pending_movement_changes
            .push_back(PendingMovementChange {
                movement_counter: 7,
                change_type: MOVEMENT_CHANGE_KNOCK_BACK,
                new_value: 0.0,
                apply: false,
                knockback: Some(KnockbackInfo {
                    vcos: -1.0,
                    vsin: 0.0,
                    speed_xy: 2.5,
                    speed_z: -30.0,
                }),
            });
        let mut jump = JumpInfo {
            cos_angle: -0.999,
            sin_angle: 0.005,
            xy_speed: 2.509,
            z_speed: -29.995,
            ..JumpInfo::default()
        };
        // Wrong counter: no match, entry retained.
        assert!(!unit.find_pending_knockback_change(&jump, 8));
        assert_eq!(unit.pending_movement_changes.len(), 1);
        // Out-of-tolerance speed: no match.
        jump.xy_speed = 2.6;
        assert!(!unit.find_pending_knockback_change(&jump, 7));
        // In tolerance: match and erase.
        jump.xy_speed = 2.5;
        assert!(unit.find_pending_knockback_change(&jump, 7));
        assert!(unit.pending_movement_changes.is_empty());
    }

    #[test]
    fn teleport_pending_matches_counter_and_erases() {
        use super::{MOVEMENT_CHANGE_ROOT, MOVEMENT_CHANGE_TELEPORT, PendingMovementChange};
        let mut unit = unit_with(1, 0);
        let push = |unit: &mut UnitBase, counter: u32, change_type: u8| {
            unit.pending_movement_changes
                .push_back(PendingMovementChange {
                    movement_counter: counter,
                    change_type,
                    new_value: 0.0,
                    apply: false,
                    knockback: None,
                });
        };
        push(&mut unit, 7, MOVEMENT_CHANGE_ROOT);
        push(&mut unit, 7, MOVEMENT_CHANGE_TELEPORT);
        // Wrong counter: no match, entries retained.
        assert!(!unit.find_pending_teleport_change(8));
        assert_eq!(unit.pending_movement_changes.len(), 2);
        // Counter + type: match erases only the teleport entry.
        assert!(unit.find_pending_teleport_change(7));
        assert_eq!(unit.pending_movement_changes.len(), 1);
        assert!(!unit.find_pending_teleport_change(7));
    }

    #[test]
    fn spirit_regen_matches_unit_cpp_tables() {
        // Priest (5): HP 0.15*spirit+1.4 per tick;
        // MP (spirit/4+12.5)/2 per second.
        let priest = unit_with(5, 100);
        assert!((priest.regen_hp_per_spirit() - 16.4).abs() < 1e-5);
        assert!((priest.regen_mp_per_spirit() - 18.75).abs() < 1e-5);
        // Warrior (1): HP 1.26*spirit-22.6, no MP case.
        let warrior = unit_with(1, 100);
        assert!((warrior.regen_hp_per_spirit() - 103.4).abs() < 1e-4);
        assert!(warrior.regen_mp_per_spirit().abs() < 1e-6);
        // Rogue (4) HP floors at 0 for low spirit.
        let rogue = unit_with(4, 10);
        assert!(rogue.regen_hp_per_spirit().abs() < 1e-6);
        // Shaman (7) MP uses +17: (100/5+17)/2.
        let shaman = unit_with(7, 100);
        assert!((shaman.regen_mp_per_spirit() - 18.5).abs() < 1e-5);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn stat_mod_registers_compose_like_fork() {
        use super::{STAT_STAMINA, StatModKind, apply_percent_mod_float_var};
        let mut unit = unit_with(1, 0);
        unit.create_stats[STAT_STAMINA] = 42.0;
        // Identity groups: create + item base only.
        assert_eq!(unit.total_stat_value(STAT_STAMINA, 6.0), 48.0);
        // MOD_STAT flat (TOTAL_VALUE) adds after base pct.
        unit.handle_stat_modifier(STAT_STAMINA, StatModKind::TotalValue, 10.0, true);
        assert_eq!(unit.total_stat_value(STAT_STAMINA, 6.0), 58.0);
        // MOD_PERCENT_STAT (BASE_PCT +10%): (48)*1.1 + 10.
        unit.handle_stat_modifier(STAT_STAMINA, StatModKind::BasePct, 10.0, true);
        assert!((unit.total_stat_value(STAT_STAMINA, 6.0) - 62.8).abs() < 1e-4);
        // Resurrection Sickness shape replaces the buffs:
        // TOTAL_PCT -75% over the naked (42+6).
        unit.handle_stat_modifier(STAT_STAMINA, StatModKind::TotalValue, 10.0, false);
        unit.handle_stat_modifier(STAT_STAMINA, StatModKind::BasePct, 10.0, false);
        unit.handle_stat_modifier(STAT_STAMINA, StatModKind::TotalPct, -75.0, true);
        assert_eq!(unit.total_stat_value(STAT_STAMINA, 6.0), 12.0);
        unit.handle_stat_modifier(STAT_STAMINA, StatModKind::TotalPct, -75.0, false);
        assert_eq!(unit.total_stat_value(STAT_STAMINA, 6.0), 48.0);
        // TOTAL_PCT <= 0 reads 0; -100 clamps to -99.99
        // in the percent helper, so the register stays > 0.
        let mut v = 200.0f32;
        apply_percent_mod_float_var(&mut v, -100.0, true);
        assert!((v - 0.02).abs() < 1e-4);
        apply_percent_mod_float_var(&mut v, -100.0, false);
        assert!((v - 200.0).abs() < 1e-2);
    }

    #[test]
    fn five_second_timer_arms_counts_and_clears() {
        let mut unit = unit_with(8, 50);
        assert!(!unit.is_under_last_mana_use_effect());
        unit.set_last_mana_use(12345);
        assert!(unit.is_under_last_mana_use_effect());
        assert_eq!(unit.last_mana_use_spell, 12345);
        unit.update_last_mana_use(4999);
        assert!(unit.is_under_last_mana_use_effect());
        assert_eq!(unit.last_mana_use_timer_ms, 1);
        unit.update_last_mana_use(1);
        assert!(!unit.is_under_last_mana_use_effect());
        assert_eq!(unit.last_mana_use_spell, 0);
        // A diff overshooting the remainder also clears.
        unit.set_last_mana_use(7);
        unit.update_last_mana_use(6000);
        assert_eq!(unit.last_mana_use_timer_ms, 0);
    }

    fn player_unit(class: u8, level: u32, intellect: i32) -> UnitBase {
        use mangos_guid::{HighGuid, ObjectGuid};
        let mut unit = unit_with(class, 0);
        unit.values().set_guid(
            offsets::OBJECT_FIELD_GUID,
            ObjectGuid::new(HighGuid::PLAYER, 7),
        );
        unit.values().set_u32(offsets::UNIT_FIELD_LEVEL, level);
        unit.set_stat(super::STAT_INTELLECT, intellect);
        unit
    }

    fn spell_crit_holder(aura: u32, amount: i32, misc: i32) -> crate::aura::AuraHolder {
        use crate::aura::{AuraEffectState, AuraHolder};
        use mangos_guid::ObjectGuid;
        let mut holder = AuraHolder::new(99001, ObjectGuid::EMPTY, 60, -1, true, false);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura,
            amount,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: misc,
            mod_charges: 0,
        });
        holder
    }

    #[test]
    fn spell_crit_store_player_intellect() {
        // Mage L1, INT 20: base 3.70 + 20/15.42 on every magic
        // school, normal forced 0.
        let mut unit = player_unit(8, 1, 20);
        unit.update_all_spell_crit_chances();
        let want = 3.70f32 + 20.0 / (14.77 + 0.65);
        assert!(
            unit.spell_crit_chance[0].abs() < 1e-6,
            "normal school must read 0"
        );
        for (i, slot) in unit.spell_crit_chance.iter().enumerate().skip(1) {
            assert!(
                (slot - want).abs() < 1e-5,
                "school {i} must read {want}, got {slot}"
            );
        }
    }

    #[test]
    fn spell_crit_store_creature_flat() {
        // Non-player guid: flat 5.0 regardless of class/level/INT.
        let mut unit = unit_with(8, 0);
        unit.values().set_u32(offsets::UNIT_FIELD_LEVEL, 60);
        unit.set_stat(super::STAT_INTELLECT, 300);
        unit.update_all_spell_crit_chances();
        assert!(
            unit.spell_crit_chance[0].abs() < 1e-6,
            "normal school must read 0"
        );
        for (i, slot) in unit.spell_crit_chance.iter().enumerate().skip(1) {
            assert!((slot - 5.0).abs() < 1e-6, "school {i} must read flat 5.0");
        }
    }

    #[test]
    fn spell_crit_store_aura57_adds() {
        use mangos_spells::defines::aura;
        let mut unit = player_unit(8, 1, 20);
        unit.update_all_spell_crit_chances();
        let base = unit.spell_crit_chance[1];
        unit.auras
            .push(spell_crit_holder(aura::MOD_SPELL_CRIT_CHANCE, 7, 0));
        unit.update_all_spell_crit_chances();
        assert!(
            (unit.spell_crit_chance[1] - (base + 7.0)).abs() < 1e-5,
            "aura 57 must add its amount, got {}",
            unit.spell_crit_chance[1]
        );
        // The melee-crit aura 52 no longer feeds the store (JEF-505).
        let other = spell_crit_holder(aura::MOD_CRIT_PERCENT, 100, 0);
        unit.auras.push(other);
        unit.update_all_spell_crit_chances();
        assert!(
            (unit.spell_crit_chance[1] - (base + 7.0)).abs() < 1e-5,
            "aura 52 must not move the store, got {}",
            unit.spell_crit_chance[1]
        );
    }

    #[test]
    fn spell_crit_store_aura71_school_mask() {
        use mangos_spells::defines::aura;
        let mut unit = player_unit(8, 1, 20);
        unit.update_all_spell_crit_chances();
        let base = unit.spell_crit_chance[1];
        let base2 = unit.spell_crit_chance[2];
        // Fire-masked 71 lands on the fire slot only.
        unit.auras.push(spell_crit_holder(
            aura::MOD_SPELL_CRIT_CHANCE_SCHOOL,
            6,
            1 << 2,
        ));
        unit.update_all_spell_crit_chances();
        assert!(
            (unit.spell_crit_chance[2] - (base2 + 6.0)).abs() < 1e-5,
            "fire-masked aura 71 must add 6 on the fire slot, got {}",
            unit.spell_crit_chance[2]
        );
        assert!(
            (unit.spell_crit_chance[1] - base).abs() < 1e-5,
            "fire-masked aura 71 must not move the holy slot, got {}",
            unit.spell_crit_chance[1]
        );
    }

    #[test]
    fn spell_crit_store_int_change_moves() {
        let mut unit = player_unit(8, 1, 20);
        unit.update_all_spell_crit_chances();
        let v1 = unit.spell_crit_chance[1];
        unit.set_stat(super::STAT_INTELLECT, 100);
        unit.update_all_spell_crit_chances();
        let v2 = unit.spell_crit_chance[1];
        let want = 3.70f32 + 100.0 / (14.77 + 0.65);
        assert!(
            (v2 - want).abs() < 1e-5,
            "INT 100 must read {want}, got {v2}"
        );
        assert!(v2 > v1, "INT gain must raise the store");
    }

    #[test]
    fn indexed_damage_zeroes_ap_term_past_row_zero() {
        let mut unit = unit_with(1, 0);
        // AP 140 at 2000 ms: row 0 adds exactly 20 per end.
        unit.values().set_i32(offsets::UNIT_FIELD_ATTACK_POWER, 140);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        unit.base_weapon_damage[0] = [(5.0, 9.0), (10.0, 20.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)];
        assert_eq!(unit.calculate_min_max_damage(0), (25.0, 29.0));
        assert_eq!(unit.calculate_min_max_damage_indexed(0, 0), (25.0, 29.0));
        // Past row 0 the AP-fed base value zeroes: the
        // weapon row stands alone (C++ `StatSystem.cpp:437-442`
        // base arm; the TOTAL_VALUE/phys arms land with the
        // DRV-18 terms below).
        assert_eq!(unit.calculate_min_max_damage_indexed(0, 1), (10.0, 20.0));
    }

    #[test]
    fn ranged_row_zero_adds_ammo_dps_times_speed() {
        let mut unit = unit_with(1, 0);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_RANGEDATTACKTIME, 2000.0);
        unit.base_weapon_damage[2][0] = (10.0, 20.0);
        unit.ammo_dps = 5.0;
        // Ammo 5.0 × speed 2.0 lands on both ranged row-0 ends
        // (C++ `StatSystem.cpp:431-435`).
        assert_eq!(unit.calculate_min_max_damage(2), (20.0, 30.0));
        assert_eq!(unit.calculate_min_max_damage_indexed(2, 0), (20.0, 30.0));
        // Melee row 0 and ranged past row 0 never see the term.
        assert_eq!(unit.calculate_min_max_damage(0), (1.0, 2.0));
        assert_eq!(unit.calculate_min_max_damage_indexed(2, 1), (0.0, 0.0));
    }

    #[test]
    fn damage_groups_compose_per_oracle() {
        use super::StatModKind;
        let mut unit = unit_with(1, 0);
        // AP 140 at 2000 ms: base 20 per end.
        unit.values().set_i32(offsets::UNIT_FIELD_ATTACK_POWER, 140);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        unit.base_weapon_damage[0][0] = (5.0, 9.0);
        unit.handle_damage_modifier(0, StatModKind::TotalValue, 10.0, true);
        unit.handle_damage_phys_modifier(StatModKind::TotalValue, 5.0, true);
        unit.handle_damage_modifier(0, StatModKind::TotalPct, 50.0, true);
        // ((20 + 5/9) + 10 + 5) * 1.5 (C++ `:444-445`).
        assert_eq!(unit.calculate_min_max_damage(0), (60.0, 66.0));
        // Past row 0 the total + phys zero with the base.
        unit.base_weapon_damage[0][1] = (10.0, 20.0);
        assert_eq!(unit.calculate_min_max_damage_indexed(0, 1), (15.0, 30.0));
    }

    #[test]
    fn damage_offhand_gate_and_half_pct() {
        let mut unit = unit_with(1, 0);
        unit.values().set_i32(offsets::UNIT_FIELD_ATTACK_POWER, 140);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1, 2000.0);
        unit.base_weapon_damage[1][0] = (5.0, 9.0);
        // No usable offhand: weapon reads 0/0, base halves
        // (offhand TOTAL_PCT starts at 0.5, `Unit.cpp:121`).
        assert_eq!(unit.calculate_min_max_damage(1), (10.0, 10.0));
        unit.has_usable_offhand = true;
        // (20 + 5/9) * 0.5.
        assert_eq!(unit.calculate_min_max_damage(1), (12.5, 14.5));
    }

    #[test]
    fn damage_cat_form_overrides_weapon_keeps_base() {
        let mut unit = unit_with(11, 0);
        unit.values().set_u32(offsets::UNIT_FIELD_LEVEL, 60);
        unit.values().set_i32(offsets::UNIT_FIELD_ATTACK_POWER, 140);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        unit.base_weapon_damage[0][0] = (5.0, 9.0);
        unit.values().set_byte(offsets::UNIT_FIELD_BYTES_1, 2, 1);
        // Base 20 + form weapon 102/150 (C++ `:414-417`
        // post-1.6.1 default); the AP term survives the
        // override, only the total drops.
        assert_eq!(unit.calculate_min_max_damage(0), (122.0, 170.0));
        // Form rows past 0 read 0/0 with zeroed terms.
        unit.base_weapon_damage[0][1] = (10.0, 20.0);
        assert_eq!(unit.calculate_min_max_damage_indexed(0, 1), (0.0, 0.0));
    }

    #[test]
    fn damage_disarmed_mainhand_reads_fists_plus_base() {
        use super::UNIT_FLAG_DISARMED;
        let mut unit = unit_with(1, 0);
        unit.values().set_i32(offsets::UNIT_FIELD_ATTACK_POWER, 140);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        unit.base_weapon_damage[0][0] = (5.0, 9.0);
        let flags = unit.values().get_u32(offsets::UNIT_FIELD_FLAGS);
        unit.values()
            .set_u32(offsets::UNIT_FIELD_FLAGS, flags | UNIT_FLAG_DISARMED);
        // Base 20 + fists 1.0/2.0 (C++ `:425-430`).
        assert_eq!(unit.calculate_min_max_damage(0), (21.0, 22.0));
        assert!(!unit.can_use_equipped_weapon(0));
        assert!(unit.can_use_equipped_weapon(1));
        assert!(unit.can_use_equipped_weapon(2));
    }
}
