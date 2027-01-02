//! The Player aggregate (domain state lives inside one
//! aggregate, never as independent owners) and the
//! materialization path from the character row plus create
//! info: identity/appearance values, skills,
//! position/homebind, level stats, combat percentages,
//! health/power restore, offline rest, and quest timers.
//!
//! Materialized here: identity/appearance bytes, level/xp,
//! explored zones, display ids + scale + model data, money,
//! character-flag projections, faction/team, position or
//! homebind fallback, drunk sobering, played/create times,
//! taxi mask, stable/death clamps, base stats and
//! naked-character max health/powers
//! (zero aura modifiers), health/power restore, guild fields,
//! and the visible-equipment projection of bag-0 equipment rows.
//!
//! Deferred, with the raw rows retained in
//! [`Player::deferred`]:
//! auras, spells/talents, quests, real Item objects and
//! their stat bonuses (so max health/mana are the naked
//! values until the aura pass), reputation internals,
//! rest-bonus accrual, transport/taxi-flight and dungeon/BG
//! login relocation (continent logins only; instance maps
//! fall back to homebind).

use mangos_db::character_load::{
    ActionRow, AuraRow, BgDataRow, BoundInstanceRow, CharacterLoad, ForgottenSkillRow, HonorCpRow,
    ItemLootRow, MailRow, MailedItemRow, QuestStatusRow, ReputationRow, SkillRow, SocialRow,
    SpellCooldownRow, SpellRow,
};
/// Re-exported so `mangos-map` slot operations can
/// name the row type without a `mangos-db` edge.
pub use mangos_db::character_load::{InventoryRow, ItemInstanceRow};
use mangos_db::characters::AccountDataEntry;
use mangos_guid::{HighGuid, ObjectGuid, TypeId};
use mangos_movement::movement_info::{Position, is_valid_map_coord};
use mangos_protocol::update_data::ObjectUpdateFlags;
use mangos_protocol::update_field_table::{PLAYER_END, offsets};
use mangos_protocol::update_fields::TypeMask;
use mangos_spells::defines::{aura as aura_type, effect};
use mangos_spells::entry::{SkillLineAbilityEntry, SpellStore};
use mangos_world_data::item_enchantment::{
    ITEM_ENCHANTMENT_TYPE_DAMAGE, ITEM_ENCHANTMENT_TYPE_EQUIP_SPELL,
    ITEM_ENCHANTMENT_TYPE_RESISTANCE, ITEM_ENCHANTMENT_TYPE_STAT, ITEM_ENCHANTMENT_TYPE_TOTEM,
};
use mangos_world_data::item_prototype::{
    ITEM_SPELLTRIGGER_ON_EQUIP, ItemPrototype, ItemPrototypes, MAX_ITEM_PROTO_DAMAGES,
};
use mangos_world_data::item_set::ItemSetEntry;
use mangos_world_data::player_info::{PlayerInfos, RaceDbc};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
use mangos_world_data::skill_info::{SkillDbc, SkillRange};
use mangos_world_data::spawns::WorldLocation;

use crate::aura::AuraHolder;
use crate::object::ObjectBase;
use crate::unit::{
    DeathState, MAX_POWERS, MAX_SPELL_SCHOOL, MAX_STATS, ModelData, POWER_ENERGY, POWER_FOCUS,
    POWER_HAPPINESS, POWER_MANA, POWER_RAGE, STAT_AGILITY, STAT_INTELLECT, STAT_SPIRIT,
    STAT_STAMINA, STAT_STRENGTH, Team, UnitBase, WorldObjectBase, check_valid_scale,
};

/// Max money (copper).
pub const MAX_MONEY_AMOUNT: u32 = 0x7FFF_FFFF - 1;
/// Trial-account max money.
pub const MAX_TRIAL_MONEY_AMOUNT: u32 = 100_000;
/// Max pet stable slots.
const MAX_PET_STABLES: u32 = 2;
/// Death-expire clamp window in seconds.
const DEATH_EXPIRE_CLAMP: u64 = 3 * 5 * 60;
/// `PLAYER_EXPLORED_ZONES_SIZE`.
const EXPLORED_ZONES_SIZE: u32 = 64;
/// Equipment slot count (bag-0 slots 0..19).
const EQUIPMENT_SLOT_END: u8 = 19;
/// Ranged equipment slot (`EQUIPMENT_SLOT_RANGED`, `Player.h`): the
/// ammo-compatibility weapon lookup reads bag-0 slot 17.
const EQUIPMENT_SLOT_RANGED: u8 = 17;
/// `ITEM_CLASS_WEAPON` (`ItemPrototype.h:139`).
const ITEM_CLASS_WEAPON: u32 = 2;
/// `ITEM_CLASS_PROJECTILE` (`ItemPrototype.h:143`): the ammo class gate.
const ITEM_CLASS_PROJECTILE: u32 = 6;
/// Bow / gun / crossbow weapon subclasses
/// (`ItemPrototype.h:194-195,210`).
const WEAPON_SUBCLASS_BOW: u32 = 2;
const WEAPON_SUBCLASS_GUN: u32 = 3;
const WEAPON_SUBCLASS_CROSSBOW: u32 = 18;
/// Arrow / bullet projectile subclasses (`ItemPrototype.h:260-261`).
const PROJECTILE_SUBCLASS_ARROW: u32 = 2;
const PROJECTILE_SUBCLASS_BULLET: u32 = 3;
/// Equipment + equipped-bag slot count (bag-0 slots
/// 0..23, C++ `INVENTORY_SLOT_BAG_END`,
/// `Player.h:509`): the set-count loop range.
const INVENTORY_SLOT_BAG_END: u8 = 23;
/// Visible-item words per equipment slot.
const MAX_VISIBLE_ITEM_OFFSET: u16 = 12;
/// Inspected enchantment slots read from the row text.
const MAX_INSPECTED_ENCHANTMENT_SLOT: usize = 2;
/// All enchantment slots (C++ `MAX_ENCHANTMENT_SLOT`,
/// `ItemDefines.h:153`): the stat path reads every slot,
/// not just the inspected two.
const MAX_ENCHANTMENT_SLOT: usize = 7;
/// Enchantment string columns per slot (id, duration,
/// charges) × `MAX_ENCHANTMENT_SLOT` (7).
const ENCHANTMENT_WORDS_PER_SLOT: usize = 3;

const UNIT_BYTE2_FLAG_UNK3: u8 = 0x08;
const UNIT_BYTE2_FLAG_UNK5: u8 = 0x20;
const UNIT_BYTE2_FLAG_PVP: u8 = 0x01;
const UNIT_FLAG_PLAYER_CONTROLLED: u32 = 0x0000_0008;
const UNIT_FLAG_NOT_ATTACKABLE_1: u32 = 0x0000_0080;
const REST_STATE_NORMAL: u8 = 0x02;
const REST_STATE_RESTED: u8 = 0x01;

const PLAYER_FLAGS_GHOST: u32 = 0x0000_0010;
const PLAYER_FLAGS_RESTING: u32 = 0x0000_0020;
/// Partial play-time flag.
const PLAYER_FLAGS_PARTIAL_PLAY_TIME: u32 = 0x0000_1000;
/// No play-time flag.
const PLAYER_FLAGS_NO_PLAY_TIME: u32 = 0x0000_2000;
/// Always-max-value skill flag.
const SKILL_FLAG_ALWAYS_MAX_VALUE: u32 = 0x10;
/// Mono-value skill flag (value fixed at 1, client display flag).
const SKILL_FLAG_MONO_VALUE: u32 = 0x400;
/// Default skill cap.
const MAX_SKILL_VALUE: u32 = 300;
/// Skill categories (`SharedDefines.h` mirrors).
const SKILL_CATEGORY_WEAPON: i32 = 6;
const SKILL_CATEGORY_CLASS: i32 = 7;
const SKILL_CATEGORY_SECONDARY: i32 = 9;
const SKILL_CATEGORY_PROFESSION: i32 = 11;
/// Ability auto-learn kind: granted with the race/class skill.
const ABILITY_LEARNED_ON_GET_RACE_OR_CLASS_SKILL: u32 = 2;
/// Riding skill (step-scaled, not flat 1).
const SKILL_RIDING: u32 = 762;
/// Poison / lockpicking special cases.
const SKILL_POISONS: u32 = 40;
const SKILL_LOCKPICKING: u32 = 633;
/// Profession skills that survive an unlearn (`IsProfessionSkill`).
const SKILL_FISHING: u32 = 356;
const SKILL_COOKING: u32 = 185;
const SKILL_FIRST_AID: u32 = 129;
/// Defense skill (`SKILL_DEFENSE`, `SharedDefines.h:960`): the
/// avoidance/crit delta source.
const SKILL_DEFENSE: u32 = 95;
/// Unarmed skill (`SKILL_UNARMED`, `SharedDefines.h:986`): the
/// mainhand fallback when no weapon is equipped.
const SKILL_UNARMED: u32 = 162;
/// Parry passive spell id, the parry-gate proxy (U-DRV-1: the
/// id itself is still an open spell-data check — no spell DBC
/// in the worktree — so the proxy stays until that check
/// lands; the mechanism side is this cascade).
const PARRY_PASSIVE_SPELL: u32 = 3127;
/// Dual-wield passive spell id, the dual-wield latch source
/// (U-DRV-1: same open spell-data check as
/// `PARRY_PASSIVE_SPELL`; the latch mechanism below is the
/// closed side, EXC-DRV-32).
pub const DUAL_WIELD_SPELL: u32 = 674;
/// Feral forms (`SharedDefines.h:1437-1444`): the
/// `SHAPESHIFT_FLAG_DONT_USE_WEAPON` subset of
/// `Unit::IsNoWeaponShapeShift`, whose weapon skill reads
/// maxed. Hardcoded per form because this refresh runs
/// without the map's shapeshift-form store (the aura-side
/// precedent reads the live DBC flags).
pub(crate) const FORM_CAT: u8 = 1;
pub(crate) const FORM_BEAR: u8 = 5;
pub(crate) const FORM_DIREBEAR: u8 = 8;
const PLAYER_FLAGS_PVP_DESIRED: u32 = 0x0000_0200;
const PLAYER_FLAGS_HIDE_HELM: u32 = 0x0000_0400;
const PLAYER_FLAGS_HIDE_CLOAK: u32 = 0x0000_0800;

const CHARACTER_FLAG_RESTING: u32 = 0x0000_0002;
const CHARACTER_FLAG_BEASTMASTER: u32 = 0x0000_0020;
const CHARACTER_FLAG_PVP_ENABLED: u32 = 0x0000_0040;
const CHARACTER_FLAG_HIDE_HELM: u32 = 0x0000_0400;
const CHARACTER_FLAG_HIDE_CLOAK: u32 = 0x0000_0800;
const CHARACTER_FLAG_GHOST: u32 = 0x0000_2000;
const CHARACTER_FLAG_PVP_DESIRED: u32 = 0x0001_0000;

/// Inputs the binary resolves from DBC/config state before
/// materialization (this crate stays DBC-free).
#[derive(Clone, Copy, Debug)]
pub struct MaterializeInputs<'a> {
    pub infos: &'a PlayerInfos,
    /// The character's `ChrRaces` subset (team/faction).
    pub race: Option<&'a RaceDbc>,
    /// `ChrClassesEntry.powerType` for the character's class.
    pub power_type: u8,
    /// Display scale for the gendered display.
    pub display_scale: f32,
    /// Model data for the gendered display.
    pub model: Option<ModelData>,
    /// Whether the saved map exists.
    pub saved_map_known: bool,
    /// Whether the saved map is a dungeon/BG (falls back to
    /// homebind instead of entrance relocation).
    pub saved_map_is_instance: bool,
    /// Max money for the session.
    pub max_money: u32,
    /// Unix time at load.
    pub now_unix: u64,
    /// Skill DBC tables for skill-row validation and range
    /// fixups; `None` in DBC-free tests writes the saved rows
    /// verbatim.
    pub skills: Option<&'a SkillDbc>,
    /// Full item prototypes for equipped-item stat application
    /// at load; `None` in prototype-free tests keeps the
    /// zero-item totals.
    pub item_prototypes: Option<&'a ItemPrototypes>,
    /// Quest template subset for the load-time timer
    /// conversion and `AdjustQuestReqItemCount` recount;
    /// `None` in template-free tests keeps quest rows
    /// verbatim (no timer conversion, no recount churn).
    pub quest_templates: Option<&'a QuestTemplates>,
    /// Taxi graph for the destination integrity gate at load;
    /// `None` in taxi-free tests keeps the pre-taxi homebind
    /// fallback for saved mid-flight rows.
    pub taxi: Option<&'a mangos_world_data::taxi::TaxiStore>,
    /// Rate multipliers for offline accrual.
    pub rest_rates: RestRates,
}

/// Offline/online rest-rate multipliers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RestRates {
    /// In-game rate (default 1.0).
    pub in_game: f32,
    /// Offline rate in a tavern or city (default 1.0).
    pub offline_in_tavern_or_city: f32,
    /// Offline rate in the wilderness (default 1.0).
    pub offline_in_wilderness: f32,
}

impl Default for RestRates {
    fn default() -> Self {
        Self {
            in_game: 1.0,
            offline_in_tavern_or_city: 1.0,
            offline_in_wilderness: 1.0,
        }
    }
}

/// Load rows retained verbatim for later slices.
#[derive(Clone, Debug, Default)]
pub struct DeferredLoad {
    pub auras: Vec<AuraRow>,
    pub spells: Vec<SpellRow>,
    pub spell_cooldowns: Vec<SpellCooldownRow>,
    pub skills: Vec<SkillRow>,
    pub forgotten_skills: Vec<ForgottenSkillRow>,
    pub quest_status: Vec<QuestStatusRow>,
    pub reputation: Vec<ReputationRow>,
    pub actions: Vec<ActionRow>,
    /// Live inventory rows: every runtime reader/mutator works
    /// here; `saved.inventory` is the as-loaded baseline the
    /// save diff compares against (aggregate-diff form).
    pub inventory: Vec<mangos_db::character_load::InventoryRow>,
    pub item_loot: Vec<ItemLootRow>,
    pub honor_cp: Vec<HonorCpRow>,
    pub mails: Vec<MailRow>,
    pub mailed_items: Vec<MailedItemRow>,
    pub bound_instances: Vec<BoundInstanceRow>,
    pub bg_data: Option<BgDataRow>,
    pub account_data: Vec<AccountDataEntry>,
    /// Live friend/ignore list: loaded here, mutated by the
    /// mangosd social handlers, written back per change.
    pub social: Vec<SocialRow>,
    /// Retained pet rows: the map runtime selects/mutates these
    /// as pets are summoned, loaded, and saved; DB writes leave
    /// through `MapEvent` save snapshots.
    pub pets: Vec<mangos_db::pet::PetRow>,
}

/// Homebind location plus the recall position seed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Homebind {
    pub location: WorldLocation,
    pub area_id: u32,
    /// True when synthesized from create info because no
    /// `character_homebind` row exists. The row INSERT stays
    /// with the save path; synthesis is only flagged here.
    pub synthesized: bool,
}

/// As-loaded copies of the save-diffed row sets: live rows are
/// diffed against this baseline at save time and then
/// re-based. Inventory rows are also retained here: items are
/// DB-backed by the service layer today, so the save-side item
/// queue derives from this set until runtime item state lands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedBaseline {
    pub spells: Vec<mangos_db::character_load::SpellRow>,
    pub skills: Vec<mangos_db::character_load::SkillRow>,
    pub quest_status: Vec<mangos_db::character_load::QuestStatusRow>,
    pub reputation: Vec<mangos_db::character_load::ReputationRow>,
    pub inventory: Vec<mangos_db::character_load::InventoryRow>,
    pub honor_cp: Vec<mangos_db::character_load::HonorCpRow>,
    pub actions: Vec<mangos_db::character_load::ActionRow>,
}

/// Rest states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RestType {
    #[default]
    No = 0,
    InTavern = 1,
    InCity = 2,
}

/// Per-quest live timer state converted at load:
/// remaining milliseconds for timed quests, 0 for all others.
/// Save writes `now + remaining/1000`, so the baseline keeps
/// the stored absolute value while this carries the live
/// remainder.
/// One item-added quest-check objective update:
/// counts are the row counts before/after the
/// capped increment; `notify` is false for the
/// quest's own source item (no toast there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuestItemAddedUpdate {
    pub quest_id: u32,
    pub item_id: u32,
    pub objective_index: u8,
    pub old_count: u32,
    pub new_count: u32,
    pub notify: bool,
    pub completed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuestTimerState {
    pub remaining_ms_at_load: u32,
    /// Timed, unrewarded, non-NONE quests: marked changed on every
    /// tick, so every save rewrites them.
    pub timed_active: bool,
}

/// Offline/online rest share: seconds × next-level XP / 1152000
/// at unit rate multipliers.
#[must_use]
pub fn compute_rest(seconds: u64, next_level_xp: u32, offline: bool, in_rest_place: bool) -> f32 {
    compute_rest_with_rates(
        seconds,
        next_level_xp,
        offline,
        in_rest_place,
        RestRates::default(),
    )
}

/// Rest share with explicit rate multipliers.
#[must_use]
pub fn compute_rest_with_rates(
    seconds: u64,
    next_level_xp: u32,
    offline: bool,
    in_rest_place: bool,
    rates: RestRates,
) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let mut bonus = seconds as f32 * (next_level_xp as f32 / 1_152_000.0);
    if !offline {
        bonus *= rates.in_game;
    } else if in_rest_place {
        bonus *= rates.offline_in_tavern_or_city;
    } else {
        bonus *= rates.offline_in_wilderness / 4.0;
    }
    bonus
}

/// Rest-bonus value rules: zero at max level, floored at 0,
/// capped at next-level XP × 1.5 / 2.
#[must_use]
pub fn capped_rest_bonus(value: f32, next_level_xp: u32, level: u32, max_level: u32) -> f32 {
    if level >= max_level {
        return 0.0;
    }
    let value = if value < 0.0 { 0.0 } else { value };
    #[allow(clippy::cast_precision_loss)]
    let max = next_level_xp as f32 * 1.5 / 2.0;
    if value > max { max } else { value }
}

/// Talent points: one point per level from 10 (unit talent rate).
#[must_use]
pub fn talent_points_for_level(level: u32) -> u32 {
    if level < 10 { 0 } else { level - 9 }
}

/// One `SMSG_LEVELUP_INFO` payload: deltas against the
/// create-stat baseline of the previous level.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LevelUpInfo {
    pub level: u32,
    pub health_gain: u32,
    /// Zero unless the class power is mana.
    pub mana_gain: u32,
    pub stat_gains: [i32; MAX_STATS],
}

/// What one [`Player::give_xp`] granted: the log-gain amounts
/// plus each level gained.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XpGainOutcome {
    /// XP without the rested bonus.
    pub given_xp: u32,
    pub rest_xp: u32,
    pub level_ups: Vec<LevelUpInfo>,
}

/// The Player aggregate.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)] // one gate per oracle latch (parry/block) plus raid/offhand flags
pub struct Player {
    pub unit: UnitBase,
    pub account_id: u32,
    pub team: Team,
    pub character_flags: u32,
    pub extra_flags: u32,
    /// Total played time (seconds).
    pub played_time_total: u32,
    /// Played time at this level (seconds).
    pub played_time_level: u32,
    pub create_time: u64,
    /// Honor stored scalars (the honor manager lives map-side:
    /// loaded and saved verbatim until honor updates land).
    pub honor_rank_points: f32,
    pub honor_highest_rank: i32,
    pub honor_standing: i32,
    pub honor_last_week_hk: i32,
    pub honor_last_week_cp: f32,
    pub honor_stored_hk: i32,
    pub honor_stored_dk: i32,
    /// Runtime lifetime totals (recomputed by honor updates, never
    /// saved directly — the stored scalars are).
    pub honor_total_hk: u32,
    pub honor_total_dk: u32,
    /// Cached rank info.
    pub honor_rank_info: crate::honor::HonorRankInfo,
    pub logout_time: u64,
    pub drunk: u16,
    /// Rest bonus, with offline accrual applied at materialize.
    pub rest_bonus: f32,
    /// Rest type (starts at No; the map's zone/tavern logic drives
    /// it from there).
    pub rest_type: RestType,
    /// Inn trigger id while in a tavern.
    pub inn_trigger_id: u32,
    /// Map-time milliseconds when rest (re)started (the online
    /// grant consumes whole seconds).
    pub inn_enter_ms: Option<u64>,
    /// Unix time at materialize: the epoch the quest timers'
    /// remainders are anchored to.
    pub load_now_unix: u64,
    /// Live quest timer remainders by quest id
    /// (see [`QuestTimerState`]).
    pub quest_timers: std::collections::HashMap<u32, QuestTimerState>,
    /// Quests whose item counts were recounted at load; cleared
    /// when a save re-baselines.
    pub quest_load_changed: std::collections::HashSet<u32>,
    pub stable_slots: u8,
    /// Creature this player is currently escorting (runtime only,
    /// never persisted).
    pub escorting_guid: ObjectGuid,
    pub death_expire_time: u64,
    /// Forced-repop countdown while in `CORPSE` death state
    /// (6 minutes).
    pub death_timer_ms: u32,
    /// Current banker guid (set by banker activation; bank slot
    /// moves gate on it).
    pub current_banker_guid: ObjectGuid,
    /// Ring cursor for buyback slots; reset to the first buyback
    /// slot at login.
    pub current_buyback_slot: u8,
    pub reset_talents_multiplier: u32,
    /// Used talent points: sum of talent-spell costs over known
    /// talent spells; recounted at map entry, maintained by the
    /// map-side learn/remove spell paths.
    pub used_talent_count: u32,
    pub reset_talents_time: u64,
    /// Taxi known-node mask words.
    pub taxi_mask: Vec<u32>,
    /// Taxi destinations (front = current source node); persisted
    /// as `current_taxi_path` (first two entries).
    pub taxi_destinations: Vec<u32>,
    /// Taxi discount captured at flight activation (per-leg
    /// charging).
    pub taxi_discount: f32,
    /// Stitched vertices of an express (multi-hop) flight; empty
    /// for single-path flights (the generator then reads the
    /// store's per-path vertices).
    pub taxi_path_nodes: Vec<mangos_world_data::taxi::TaxiPathNode>,
    pub homebind: Homebind,
    /// Recall-position snapshot after the final relocation at load.
    pub recall: WorldLocation,
    pub guild_id: u32,
    pub guild_rank: u8,
    pub group_id: Option<u32>,
    /// Whether `group_id` names a raid group
    /// (`Group::isRaidGroup`): mirrored from the
    /// actor `Group` alongside `group_id`
    /// (`sync_entity_group`; F4 population). The
    /// kill-credit raid gate reads it; unset reads
    /// as a normal group.
    pub group_is_raid: bool,
    /// Group loot settings mirrored from the actor
    /// `Group` (`sync_entity_group`): method byte
    /// (0 FFA, 1 round robin, 2 master, 3 group,
    /// 4 need-before-greed), threshold quality,
    /// master-looter guid low (0 = leader/none).
    pub group_loot_method: u8,
    pub group_loot_threshold: u8,
    pub group_loot_master_low: u32,
    /// Player regen timer (ms; only the player 2000 ms cadence is
    /// driven from it here — creature regen keeps its AI-side timer).
    pub regen_timer_ms: i32,
    /// Carried health regen.
    pub carry_health_regen: f32,
    /// Item-fed shield-block flat sum (equipped prototypes' block);
    /// the aura-fed part joins the shield-block aura handlers.
    pub shield_block_flat: f32,
    /// Item-fed modifier aggregates retained for
    /// aura-time derived-stat refreshes.
    equipped: EquippedBonuses,
    /// Whether an offhand weapon is equipped at materialize (gates
    /// the offhand damage-field writes).
    pub has_offhand_weapon: bool,
    /// `m_canParry` / `m_canBlock` (`Player.h:1530-1533`): the
    /// parry/block percentage gates, recomputed (latched) by
    /// every [`Player::update_combat_percentages`] run. C++
    /// latches these from `EffectParry`/`EffectBlock` on spell
    /// learn and never unsets them; Rust latches parry from
    /// the 3127 spellbook proxy (U-DRV-1: kept, see
    /// `PARRY_PASSIVE_SPELL`) and block from shield presence
    /// (`EquippedBonuses::has_shield`), since neither learn
    /// event exists yet. A set flag never clears, exactly like
    /// the oracle latch.
    pub can_parry: bool,
    pub can_block: bool,
    /// `m_canDualWield` (`Player.h:1462`): the dual-wield latch.
    /// C++ sets it from `EffectDualWield`
    /// (`SpellEffects.cpp:2549-2553`) and never unsets it (the
    /// sole `SetCanDualWield` call passes `true`; the login
    /// path re-casts stored non-disabled passives via the
    /// `AddSpell` tail, `Player.cpp:3758-3767`). Rust sets it
    /// on `DUAL_WIELD_SPELL` learn and seeds it at materialize
    /// from stored rows plus race/class defaults (defaults
    /// are never stored, so created characters would
    /// otherwise never see a learn event). A set flag never
    /// clears; unlearning the spell keeps dual-wield, exactly
    /// like the oracle. EXC-DRV-32.
    pub can_dual_wield: bool,
    /// `m_weaponChangeTimer` (`Player.h:1459`, zeroed at
    /// `Player.cpp:143`): the in-combat weapon-swap throttle
    /// countdown in milliseconds. While nonzero, equipping a
    /// weapon-class item in combat is refused
    /// (`CanEquipItem`, `Player.cpp:9658`); a successful
    /// in-combat weapon-or-relic equip restarts it when it
    /// reads zero (`EquipItem`, `Player.cpp:10286-10307`:
    /// rogue 1000, everyone else 1500) and it ticks down in
    /// `Player::Update` (`Player.cpp:1203-1209`). Runtime-only,
    /// never persisted (login reconstructs zero via
    /// [`Player::materialize`], matching the constructor).
    pub weapon_change_timer_ms: u32,
    pub deferred: DeferredLoad,
    /// Battleground queue/instance state, seeded from
    /// `deferred.bg_data` at materialize.
    pub battleground: crate::battleground::BgPlayerState,
    /// Save-diff baseline (see [`SavedBaseline`]).
    pub saved: SavedBaseline,
    /// Finisher resource, 0-5. Runtime-only (never persisted in
    /// `character_save`).
    pub combo_points: u8,
    /// The unit the combo points sit on.
    pub combo_target: ObjectGuid,
    /// Pet number stashed by the temporary-unsummon
    /// pair (`Player.h:1331-1332`): the live pet was
    /// unsummoned (tonk console, mount, teleport) and
    /// reloads from this number at the next resummon
    /// site. Runtime-only, never persisted (S14 decision:
    /// prove-equivalent — the oracle keeps it in a plain
    /// member init to 0 at construct (`Player.cpp:213`)
    /// and no `SaveToDB`/`LoadFromDB` arm reads or writes
    /// it; the stashed pet's *row* round-trips through
    /// `character_pet` instead).
    pub temporary_unsummoned_pet_number: u32,
    /// Quest share-info (`Player::m_questShareInfo`,
    /// `QuestHandler.cpp` PUSH trio, F4): the sharer's guid
    /// plus the offered quest id. Runtime-only, never
    /// persisted (the oracle keeps it in a plain member;
    /// logout clears it with the entity).
    pub quest_share: Option<QuestShareInfo>,
    /// Pending summon destination (`Player::m_summon_mapid/_x/_y/_z`,
    /// `Player.cpp:19433` `SummonIfPossible`, F4): set by the
    /// summon-request path, consumed by `CMSG_SUMMON_RESPONSE`.
    /// Runtime-only, never persisted; an expired request
    /// auto-declines like the oracle (`m_summon_expire`).
    pub pending_summon: Option<PendingSummon>,
    /// Active cinematic entry (`Player::m_currentCinematicEntry`,
    /// `Player.cpp:1474/1485`, F4): nonzero while a camera-GO
    /// cinematic runs; `CMSG_COMPLETE_CINEMATIC` clears it.
    /// Runtime-only, never persisted.
    pub cinematic_entry: u32,
    /// Far-sight viewpoint (`Player::GetFarSightGuid`,
    /// `MiscHandler.cpp:1237`, F4): empty while unset. Set by
    /// the far-sight spell effect (not yet landed); the
    /// FARSIGHT opcode arms read it. Runtime-only.
    pub farsight: ObjectGuid,
}

/// Quest share-info: who offered which quest
/// (`Player::QuestShareInfo`, `QuestHandler.cpp:121-172`, F4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuestShareInfo {
    /// The sharing player.
    pub sharer: ObjectGuid,
    /// The offered quest id.
    pub quest: u32,
}

/// Pending summon destination (`Player::SummonIfPossible`,
/// `Player.cpp:19433-19460`, F4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingSummon {
    /// Destination map.
    pub map_id: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Oracle `m_summon_expire`: accept on/before this
    /// unix instant auto-declines after it.
    pub expires_unix: u64,
}

/// Why materialization refused the character (the
/// account/locked/name gates run earlier in the session layer).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MaterializeError {
    /// No `playercreateinfo` for the race/class pair.
    InvalidRaceClass,
}

/// Health bonus from stamina.
#[must_use]
pub fn health_bonus_from_stamina(stamina: f32) -> f32 {
    let base = if stamina < 20.0 { stamina } else { 20.0 };
    base + (stamina - base) * 10.0
}

/// Mana bonus from intellect.
#[must_use]
pub fn mana_bonus_from_intellect(intellect: f32) -> f32 {
    let base = if intellect < 20.0 { intellect } else { 20.0 };
    base + (intellect - base) * 15.0
}

/// Avoidance/crit aura totals feeding the combat-percentage
/// cascade ([`Player::update_combat_percentages`]).
///
/// The dispatch-maintained `pct_aura_*` sums, read through
/// `produced_pct_totals` at every call site: dodge/block are
/// plain holder-amount sums, parry is weapon-fit-filtered, and
/// the crit pair mirrors the oracle `FLAT_MOD` maintenance
/// (non-weapon sources land on both arms).
#[derive(Clone, Copy, Debug, Default)]
pub struct PctAuraTotals {
    /// `SPELL_AURA_MOD_DODGE_PERCENT` total (dodge arm).
    pub dodge: f32,
    /// Weapon-fit-filtered `SPELL_AURA_MOD_PARRY_PERCENT` total
    /// (`GetWeaponBasedAuraModifier`, parry arm).
    pub parry: f32,
    /// `SPELL_AURA_MOD_BLOCK_PERCENT` total (block arm).
    pub block: f32,
    /// `CRIT_PERCENTAGE` flat total (melee crit arm): aura
    /// amounts plus weapon-fit mods, all `FLAT_MOD`.
    pub crit_melee: f32,
    /// `RANGED_CRIT_PERCENTAGE` flat total (ranged crit arm).
    pub crit_ranged: f32,
}

/// Item-fed modifier-group base sums plus weapon state,
/// accumulated per equipped item.
#[derive(Clone, Copy, Debug, PartialEq)]
struct EquippedBonuses {
    /// Stat base sums per stat index.
    stat_base: [f32; MAX_STATS],
    /// Positive stat display accumulations.
    pos_stat: [f32; MAX_STATS],
    /// Negative stat display accumulations (negative).
    neg_stat: [f32; MAX_STATS],
    /// Health base sum.
    health_base: f32,
    /// Mana base sum.
    mana_base: f32,
    /// Armor base sum.
    armor_base: f32,
    /// Resistance base sums by school.
    resist_base: [f32; MAX_SPELL_SCHOOL],
    /// Enchant stat sums per stat index (`TOTAL_VALUE` position,
    /// C++ `ApplyEnchantment` STAT arm): kept apart from `stat_base`
    /// so Kings-style base pct never scales them (DRV-31 keep).
    stat_enchant_total: [f32; MAX_STATS],
    /// Positive enchant display accumulations.
    pos_enchant: [f32; MAX_STATS],
    /// Negative enchant display accumulations (negative).
    neg_enchant: [f32; MAX_STATS],
    /// Enchant health sum (C++ `BASE_VALUE`; the same additive group
    /// as `health_base` under the base-pct-1 flattening, kept
    /// separate so the item aggregate stays proto-only).
    health_enchant: f32,
    /// Enchant mana sum (same group as `mana_base`, kept separate
    /// for the same reason).
    mana_enchant: f32,
    /// Enchant armor sum (RESISTANCE spell-id 0; same group as
    /// `armor_base`, kept separate for the same reason).
    armor_enchant: f32,
    /// Enchant resistance sums by school (`TOTAL_VALUE` position;
    /// same group as `resist_base`, kept separate so the item
    /// aggregate stays proto-only).
    resist_enchant: [f32; MAX_SPELL_SCHOOL],
    /// Enchant damage sums per attack type (main/off/ranged;
    /// C++ per-hand `TOTAL_VALUE` from `DAMAGE` enchants,
    /// `Player.cpp:11703-11710`, + `TOTEM` Rockbiter main/off,
    /// `:11768-11785`): recomputed from the live rows, fed to
    /// the unit store by the weapon-state write.
    weapon_damage_enchant: [f32; 3],
    /// Shield-block flat sum.
    block_flat: f32,
    /// Damage rows per attack type (`m_weaponDamage`
    /// ranges, `Player.cpp:7046-7067`): row 0 is the
    /// field-fed row, rows 1..4 the multi-row tail.
    /// Fists default on row 0, zeros past it.
    weapon_damage: [[(f32, f32); MAX_ITEM_PROTO_DAMAGES]; 3],
    /// Damage school per attack type and row
    /// (`WeaponDamageInfo.school`, `:7059`).
    weapon_damage_school: [[u32; MAX_ITEM_PROTO_DAMAGES]; 3],
    /// Live row count per attack type
    /// (`m_weaponDamageCount`, `:7044-7070`; floor 1).
    weapon_damage_count: [u8; 3],
    /// Attack times per attack type (2000 until a weapon delay
    /// applies).
    attack_time_ms: [f32; 3],
    /// Whether an offhand weapon is equipped.
    has_offhand_weapon: bool,
    /// Proficiency skill per attack type (melee/offhand/ranged),
    /// 0 when no weapon feeds that arm. The crit weapon-delta
    /// input (`GetWeaponSkillValue`).
    weapon_skill: [u32; 3],
    /// Whether a shield (armor class, shield subclass) sits in
    /// the offhand slot. The block-gate proxy: C++ latches
    /// `m_canBlock` from `EffectBlock` on learning block, which
    /// has no Rust event yet, so shield presence stands in.
    has_shield: bool,
}

impl Default for EquippedBonuses {
    fn default() -> Self {
        Self {
            stat_base: [0.0; MAX_STATS],
            pos_stat: [0.0; MAX_STATS],
            neg_stat: [0.0; MAX_STATS],
            health_base: 0.0,
            mana_base: 0.0,
            armor_base: 0.0,
            resist_base: [0.0; MAX_SPELL_SCHOOL],
            stat_enchant_total: [0.0; MAX_STATS],
            pos_enchant: [0.0; MAX_STATS],
            neg_enchant: [0.0; MAX_STATS],
            health_enchant: 0.0,
            mana_enchant: 0.0,
            armor_enchant: 0.0,
            resist_enchant: [0.0; MAX_SPELL_SCHOOL],
            weapon_damage_enchant: [0.0; 3],
            block_flat: 0.0,
            weapon_damage: [[(1.0, 2.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)]; 3],
            weapon_damage_school: [[0; MAX_ITEM_PROTO_DAMAGES]; 3],
            weapon_damage_count: [1; 3],
            attack_time_ms: [2000.0; 3],
            has_offhand_weapon: false,
            weapon_skill: [0; 3],
            has_shield: false,
        }
    }
}

impl EquippedBonuses {
    /// Adds to the stat base register and the sign-picked display
    /// half.
    fn add_stat(&mut self, stat: usize, val: f32) {
        self.stat_base[stat] += val;
        if val > 0.0 {
            self.pos_stat[stat] += val;
        } else {
            self.neg_stat[stat] += val;
        }
    }

    /// Adds to the enchant stat total and the sign-picked
    /// enchant display half (the [`Self::add_stat`] shape over
    /// the TOTAL-position aggregate).
    fn add_enchant_stat(&mut self, stat: usize, val: f32) {
        self.stat_enchant_total[stat] += val;
        if val > 0.0 {
            self.pos_enchant[stat] += val;
        } else {
            self.neg_enchant[stat] += val;
        }
    }
}

/// The load-time equipped-item accumulation per equipped slot.
/// Broken items (max durability > 0 with durability 0)
/// contribute nothing.
fn equipped_bonuses(load: &CharacterLoad, items: Option<&ItemPrototypes>) -> EquippedBonuses {
    equipped_bonuses_from_rows(&load.inventory, items, load.row.class)
}

/// Weapon proficiency skill by weapon subclass
/// (`ItemPrototype::GetProficiencySkill`, `Item.cpp:681-704`,
/// weapon row only): axes 44/172, bows 45, guns 46, maces
/// 54/160, polearms 229, swords 43/55, staves 136, fist
/// 162 (unarmed), daggers 173, thrown 176, assassination
/// 253, crossbows 226, wands 228, fishing 356; everything
/// else 0. Armor proficiencies are not needed here (the shield
/// check reads class/subclass directly). NOTE: the
/// equip-gate copy in `mangos-map` `inventory.rs` maps
/// fist 13 -> 473 and misc 14 -> 45; that table is out of
/// scope for this slice and stays untouched.
fn weapon_proficiency_skill(subclass: u32) -> u32 {
    match subclass {
        0 => 44,
        1 => 172,
        2 => 45,
        3 => 46,
        4 => 54,
        5 => 160,
        6 => 229,
        7 => 43,
        8 => 55,
        10 => 136,
        13 => SKILL_UNARMED,
        15 => 173,
        16 => 176,
        17 => 253,
        18 => 226,
        19 => 228,
        20 => SKILL_FISHING,
        _ => 0,
    }
}

/// Ammo-vs-weapon compatibility (`Player::CheckAmmoCompatibility`,
/// `Player.cpp:7620-7651`): bows and crossbows take arrows, guns
/// take bullets; every other ranged-slot weapon (wands, thrown,
/// melee) takes nothing.
fn ammo_compatible_with_weapon(weapon_subclass: u32, ammo_subclass: u32) -> bool {
    match weapon_subclass {
        WEAPON_SUBCLASS_BOW | WEAPON_SUBCLASS_CROSSBOW => {
            ammo_subclass == PROJECTILE_SUBCLASS_ARROW
        }
        WEAPON_SUBCLASS_GUN => ammo_subclass == PROJECTILE_SUBCLASS_BULLET,
        _ => false,
    }
}

/// Dodge/crit class base additions (`StatSystem.cpp:543-563`
/// and `:602-622`, shared table).
fn pct_class_base(class: u32) -> f32 {
    match class {
        11 => 0.9, // druid
        8 => 3.2,  // mage
        2 => 0.7,  // paladin
        5 => 3.0,  // priest
        7 => 1.7,  // shaman
        9 => 2.0,  // warlock
        _ => 0.0,
    }
}

/// Per-class agility divisors (`GetDodgeFromAgility`,
/// `Player.cpp:5231-5273`).
fn pct_dodge_rate(class: u32) -> (f32, f32) {
    match class {
        2 | 7 | 11 => (4.6, 20.0),
        8 => (12.9, 20.0),
        4 => (1.1, 14.5),
        3 => (1.8, 26.5),
        5 => (11.0, 20.0),
        9 => (8.4, 20.0),
        1 => (3.9, 20.0),
        _ => (0.0, 0.0),
    }
}

/// Per-class agility divisors for crit
/// (`GetMeleeCritFromAgility`, `Player.cpp:5187-5229`):
/// rogue/hunter split from the dodge row.
fn pct_crit_rate(class: u32) -> (f32, f32) {
    match class {
        4 => (2.2, 29.0),
        3 => (3.5, 53.0),
        other => pct_dodge_rate(other),
    }
}

/// The row-set form of [`equipped_bonuses`]: level-up
/// recomputes from the retained inventory rows (items
/// are DB-backed by the service layer, so the loaded
/// rows remain the equipped set for stat purposes,
/// exactly as at materialize). `class` feeds the
/// shaman-only TOTEM enchant arm.
fn equipped_bonuses_from_rows(
    inventory: &[InventoryRow],
    items: Option<&ItemPrototypes>,
    class: u8,
) -> EquippedBonuses {
    let mut out = EquippedBonuses::default();
    let Some(items) = items else {
        return out;
    };
    for inv in inventory {
        if inv.bag != 0 || inv.slot >= EQUIPMENT_SLOT_END {
            continue;
        }
        let Some(proto) = items.get(inv.item.item_id) else {
            continue;
        };
        if proto.max_durability > 0 && inv.item.durability == 0 {
            continue;
        }
        for stat in &proto.stats {
            if stat.value == 0 {
                continue;
            }
            #[allow(clippy::cast_precision_loss)] // Precision loss is inherent to the conversion
            let val = stat.value as f32;
            match stat.stat_type {
                // ITEM_MOD_MANA / ITEM_MOD_HEALTH
                0 => out.mana_base += val,
                1 => out.health_base += val,
                // ITEM_MOD_AGILITY / STRENGTH / INTELLECT /
                // SPIRIT / STAMINA
                3 => out.add_stat(STAT_AGILITY, val),
                4 => out.add_stat(STAT_STRENGTH, val),
                5 => out.add_stat(STAT_INTELLECT, val),
                6 => out.add_stat(STAT_SPIRIT, val),
                7 => out.add_stat(STAT_STAMINA, val),
                _ => {}
            }
        }
        if proto.armor != 0 {
            #[allow(clippy::cast_precision_loss)] // Precision loss is inherent to the conversion
            let armor = proto.armor as f32;
            out.armor_base += armor;
        }
        if proto.block != 0 {
            #[allow(clippy::cast_precision_loss)] // Precision loss is inherent to the conversion
            let block = proto.block as f32;
            out.block_flat += block;
        }
        // Schools: holy 1, fire 2, nature 3, frost 4,
        // shadow 5, arcane 6.
        for (school, res) in [
            (1, proto.holy_res),
            (2, proto.fire_res),
            (3, proto.nature_res),
            (4, proto.frost_res),
            (5, proto.shadow_res),
            (6, proto.arcane_res),
        ] {
            if res != 0 {
                #[allow(clippy::cast_precision_loss)]
                // Precision loss is inherent to the conversion
                let val = res as f32;
                out.resist_base[school] += val;
            }
        }
        // Shield in the offhand slot (16): armor class,
        // shield subclass. Latches the block gate (see
        // `EquippedBonuses::has_shield`).
        if inv.slot == 16 && proto.class == 4 && proto.subclass == 6 {
            out.has_shield = true;
        }
        // Weapons (`ITEM_CLASS_WEAPON`).
        if proto.class == 2 {
            // Attack-type selection (ranged slot only counts for
            // ranged weapons; inventory types 15/25/26).
            let ranged_weapon = matches!(proto.inventory_type, 15 | 25 | 26);
            let att = match inv.slot {
                17 if ranged_weapon => 2,
                16 => 1,
                _ => 0,
            };
            out.weapon_skill[att] = weapon_proficiency_skill(proto.subclass);
            // Multi-row weapon block
            // (`Player::_ApplyItemBonuses`,
            // `Player.cpp:7044-7070`): reset the count,
            // copy rows until the first zero-max row,
            // count the live rows, floor at 1.
            out.weapon_damage_count[att] = 0;
            for (i, row) in proto.damages.iter().enumerate() {
                if row.max == 0.0 {
                    break;
                }
                out.weapon_damage[att][i] = (row.min, row.max);
                out.weapon_damage_school[att][i] = row.damage_type;
                out.weapon_damage_count[att] += 1;
            }
            if out.weapon_damage_count[att] == 0 {
                out.weapon_damage_count[att] = 1;
            }
            if inv.slot == 16 {
                out.has_offhand_weapon = true;
            }
            if proto.delay > 0 {
                #[allow(clippy::cast_precision_loss)]
                // Precision loss is inherent to the conversion
                let delay = proto.delay as f32;
                match inv.slot {
                    15 => out.attack_time_ms[0] = delay,
                    16 => out.attack_time_ms[1] = delay,
                    17 => out.attack_time_ms[2] = delay,
                    _ => {}
                }
            }
        }
        // Enchantments (C++ `_ApplyItemMods` runs them after the
        // proto bonuses, `Player.cpp:6938-6944`). Broken rows
        // never reach here (skipped above), satisfying the
        // `ApplyEnchantment` equipped-and-unbroken gate
        // (`Player.cpp:11687`).
        apply_enchant_effects(&mut out, inv, proto, items, class);
    }
    out
}

/// One row's enchantment contribution: every row-text slot id
/// resolves through the enchant table and each effect dispatches
/// by type (C++ `Player::ApplyEnchantment`,
/// `Player.cpp:11671-11815`, stat arms). Zero and unknown ids skip
/// (`:11679-11685`). STAT mana/health feed the enchant mana/health
/// sums and the five stats the enchant total plus the enchant
/// display halves (`:11725-11767`); RESISTANCE feeds the enchant
/// armor sum at spell-id 0 and the enchant resist sums at 1..7
/// (`:11722-11724`; `UNIT_MOD_RESISTANCE_START` is armor,
/// `UnitDefines.h:356`); DAMAGE feeds the per-hand enchant
/// damage sum by slot (`:11703-11710`); TOTEM (Rockbiter)
/// feeds main/off for shamans as amount × delay/1000
/// (`:11768-11785`).
fn apply_enchant_effects(
    out: &mut EquippedBonuses,
    inv: &InventoryRow,
    proto: &ItemPrototype,
    items: &ItemPrototypes,
    class: u8,
) {
    let enchants = items.item_enchantments();
    for id in parse_all_enchant_ids(&inv.item.enchantments) {
        if id == 0 {
            continue;
        }
        let Some(entry) = enchants.get(id) else {
            continue;
        };
        for effect in &entry.effects {
            #[allow(clippy::cast_precision_loss)] // Precision loss is inherent to the conversion
            let val = effect.amount as f32;
            // The EQUIP_SPELL redirect and the no-effect types
            // share today's empty body but stay distinct on
            // purpose: each carries its own oracle cite.
            #[allow(clippy::match_same_arms)]
            match effect.effect_type {
                ITEM_ENCHANTMENT_TYPE_STAT => match effect.spell_id {
                    // ITEM_MOD_MANA / ITEM_MOD_HEALTH
                    0 => out.mana_enchant += val,
                    1 => out.health_enchant += val,
                    // ITEM_MOD_AGILITY / STRENGTH / INTELLECT /
                    // SPIRIT / STAMINA
                    3 => out.add_enchant_stat(STAT_AGILITY, val),
                    4 => out.add_enchant_stat(STAT_STRENGTH, val),
                    5 => out.add_enchant_stat(STAT_INTELLECT, val),
                    6 => out.add_enchant_stat(STAT_SPIRIT, val),
                    7 => out.add_enchant_stat(STAT_STAMINA, val),
                    _ => {}
                },
                ITEM_ENCHANTMENT_TYPE_RESISTANCE => {
                    let school = effect.spell_id as usize;
                    if effect.spell_id == 0 {
                        out.armor_enchant += val;
                    } else if school < MAX_SPELL_SCHOOL {
                        out.resist_enchant[school] += val;
                    }
                }
                // EQUIP_SPELL joins the desired set in
                // `equipped_equip_spell_ids`, not here.
                ITEM_ENCHANTMENT_TYPE_EQUIP_SPELL => {}
                // Per-hand TOTAL_VALUE by equipped slot
                // (`:11703-11710`): main 15, off 16, ranged 17.
                ITEM_ENCHANTMENT_TYPE_DAMAGE => match inv.slot {
                    15 => out.weapon_damage_enchant[0] += val,
                    16 => out.weapon_damage_enchant[1] += val,
                    17 => out.weapon_damage_enchant[2] += val,
                    _ => {}
                },
                // Rockbiter (`:11768-11785`): shamans
                // (`CLASS_SHAMAN = 7`, `SharedDefines.h:88`),
                // main/off only (no ranged arm), amount ×
                // delay/1000. Non-shamans fall through to the
                // skip arm below.
                ITEM_ENCHANTMENT_TYPE_TOTEM if class == 7 => {
                    #[allow(clippy::cast_precision_loss)]
                    // Precision loss is inherent to the conversion
                    let add = val * proto.delay as f32 / 1000.0;
                    match inv.slot {
                        15 => out.weapon_damage_enchant[0] += add,
                        16 => out.weapon_damage_enchant[1] += add,
                        _ => {}
                    }
                }
                // NONE and COMBAT_SPELL (the proc path,
                // `CastItemCombatSpell`) skip, as do unknown
                // types (C++ logs them; this path has no log
                // sink).
                _ => {}
            }
        }
    }
}

/// Per-set equipped piece counts, ascending by set id: the C++
/// `ItemSetEffect.item_count` recomputed from the rows instead of
/// `Add`/`RemoveItemsSetItem` events (`Item.cpp:32-137`). A row counts
/// toward its prototype's `item_set` when it is worn (`bag == 0`,
/// `slot < INVENTORY_SLOT_BAG_END` — the C++
/// `_ApplyAllItemMods` loop range, `Player.cpp:7566-7589`, which
/// covers equipped bags too), prototyped, the set row exists
/// (C++ logs and skips unknown sets, `Item.cpp:39-43`), and the
/// skill gate passes (`required_skill == 0` or current value >=
/// rank, `Item.cpp:46-47`, read off the live skill rows;
/// pure row values — C++ folds perm/temp bonuses, which
/// Rust does not track).
/// BROKEN PIECES COUNT: the C++ set path has no broken skip
/// ("item set bonuses not dependent from item broken state",
/// `Player.cpp:7509` / `:7580` / `:10274`). Recompute re-reads
/// the skill on every refresh where C++ only checks the moved
/// piece, so a later refresh heals stale counts instead of
/// keeping them — the one deliberate event-vs-recompute split.
fn equipped_set_counts<'a>(
    inventory: &[InventoryRow],
    items: &'a ItemPrototypes,
    skills: &[SkillRow],
) -> Vec<(&'a ItemSetEntry, u32)> {
    let sets = items.item_sets();
    let mut counts: Vec<(u32, u32)> = Vec::new();
    for inv in inventory {
        if inv.bag != 0 || inv.slot >= INVENTORY_SLOT_BAG_END {
            continue;
        }
        let Some(proto) = items.get(inv.item.item_id) else {
            continue;
        };
        if proto.item_set == 0 {
            continue;
        }
        let Some(set) = sets.get(proto.item_set) else {
            continue;
        };
        if set.required_skill != 0 {
            let value = skills
                .iter()
                .find(|row| row.skill == set.required_skill)
                .map_or(0, |row| row.value);
            if value < set.required_skill_rank {
                continue;
            }
        }
        if let Some(slot) = counts.iter_mut().find(|slot| slot.0 == proto.item_set) {
            slot.1 += 1;
        } else {
            counts.push((proto.item_set, 1));
        }
    }
    counts.sort_by_key(|slot| slot.0);
    counts
        .into_iter()
        .filter_map(|(id, count)| sets.get(id).map(|set| (set, count)))
        .collect()
}

/// The equip spell ids the equipped rows want held: trigger-1
/// (`ITEM_SPELLTRIGGER_ON_EQUIP`) prototype spells (C++
/// `Player::ApplyItemEquipSpell` apply arm,
/// `Player.cpp:7243-7248`) plus item-set threshold spells
/// (C++ `AddItemsSetItem`, `Item.cpp:57-91`: nonzero spells
/// whose piece threshold the set count meets) plus
/// enchantment `EQUIP_SPELL` effects (C++
/// `Player::ApplyEnchantment`, `Player.cpp:11711-11721`:
/// nonzero spell ids from every row-text slot). Trigger-1
/// and enchants read in-range, unbroken, prototyped rows —
/// the same gating as [`equipped_bonuses_from_rows`]; set
/// counts read the wider bag-inclusive range with no broken
/// skip (see [`equipped_set_counts`]). Deduped across all
/// arms: two rows — or a row, a set, and an enchant —
/// naming one spell want one holder (the C++ cross-set
/// double grant strands holders on partial unequip; the
/// desired set holds while any source wants the spell).
/// `None` (no table) wants nothing, like the bonuses
/// default. Shared with the map post-refresh so both
/// halves reconcile against one desired set.
#[must_use]
pub fn equipped_equip_spell_ids(
    inventory: &[InventoryRow],
    items: Option<&ItemPrototypes>,
    skills: &[SkillRow],
) -> Vec<u32> {
    let mut out = Vec::new();
    let Some(items) = items else {
        return out;
    };
    for inv in inventory {
        if inv.bag != 0 || inv.slot >= EQUIPMENT_SLOT_END {
            continue;
        }
        let Some(proto) = items.get(inv.item.item_id) else {
            continue;
        };
        if proto.max_durability > 0 && inv.item.durability == 0 {
            continue;
        }
        for spell in &proto.spells {
            if spell.spell_id != 0
                && spell.trigger == ITEM_SPELLTRIGGER_ON_EQUIP
                && !out.contains(&spell.spell_id)
            {
                out.push(spell.spell_id);
            }
        }
    }
    for (set, count) in equipped_set_counts(inventory, items, skills) {
        for index in 0..8 {
            let spell = set.spells[index];
            if spell != 0 && set.thresholds[index] <= count && !out.contains(&spell) {
                out.push(spell);
            }
        }
    }
    let enchants = items.item_enchantments();
    for inv in inventory {
        if inv.bag != 0 || inv.slot >= EQUIPMENT_SLOT_END {
            continue;
        }
        let Some(proto) = items.get(inv.item.item_id) else {
            continue;
        };
        if proto.max_durability > 0 && inv.item.durability == 0 {
            continue;
        }
        for id in parse_all_enchant_ids(&inv.item.enchantments) {
            if id == 0 {
                continue;
            }
            let Some(entry) = enchants.get(id) else {
                continue;
            };
            for effect in &entry.effects {
                if effect.effect_type == ITEM_ENCHANTMENT_TYPE_EQUIP_SPELL
                    && effect.spell_id != 0
                    && !out.contains(&effect.spell_id)
                {
                    out.push(effect.spell_id);
                }
            }
        }
    }
    out
}

impl Player {
    /// Materializes a player from its read-only load. The
    /// account-match / transfer-lock / name gates belong to
    /// the session layer.
    ///
    /// # Errors
    ///
    /// [`MaterializeError::InvalidRaceClass`] when the pair
    /// has no create info.
    #[allow(clippy::too_many_lines)]
    pub fn materialize(
        load: CharacterLoad,
        inputs: &MaterializeInputs<'_>,
    ) -> Result<Player, MaterializeError> {
        let mut load = load;
        let row = &load.row;
        let create_info = inputs
            .infos
            .create_info(u32::from(row.race), u32::from(row.class))
            .copied()
            .ok_or(MaterializeError::InvalidRaceClass)?;

        let mut object = ObjectBase::new(
            TypeId::Player,
            TypeMask::OBJECT
                .union(TypeMask::UNIT)
                .union(TypeMask::PLAYER),
            ObjectUpdateFlags(
                ObjectUpdateFlags::ALL
                    | ObjectUpdateFlags::LIVING
                    | ObjectUpdateFlags::HAS_POSITION,
            ),
            PLAYER_END,
        );
        object.create(row.guid, 0, HighGuid::PLAYER);
        let mut world = WorldObjectBase::new(object);
        world.name.clone_from(&row.name);
        world.world_mask = row.world_phase_mask;
        let unit = UnitBase::new(world);
        let mut player = Player {
            unit,
            account_id: row.account,
            team: Team::None,
            character_flags: row.character_flags,
            extra_flags: row.extra_flags,
            played_time_total: row.played_time_total,
            played_time_level: row.played_time_level,
            create_time: row.create_time,
            honor_rank_points: row.honor_rank_points,
            honor_highest_rank: row.honor_highest_rank,
            honor_standing: row.honor_standing,
            honor_last_week_hk: row.honor_last_week_hk,
            honor_last_week_cp: row.honor_last_week_cp,
            honor_stored_hk: row.honor_stored_hk,
            honor_stored_dk: row.honor_stored_dk,
            honor_total_hk: row.honor_stored_hk.max(0) as u32,
            honor_total_dk: row.honor_stored_dk.max(0) as u32,
            honor_rank_info: crate::honor::HonorRankInfo::calculate(row.honor_rank_points),
            logout_time: row.logout_time,
            drunk: row.drunk,
            rest_bonus: row.rest_bonus,
            rest_type: RestType::No,
            inn_trigger_id: 0,
            inn_enter_ms: None,
            load_now_unix: inputs.now_unix,
            quest_timers: std::collections::HashMap::new(),
            quest_load_changed: std::collections::HashSet::new(),
            stable_slots: 0,
            escorting_guid: ObjectGuid::EMPTY,
            death_expire_time: row.death_expire_time,
            death_timer_ms: 0,
            current_banker_guid: ObjectGuid::EMPTY,
            current_buyback_slot: 69,
            reset_talents_multiplier: row.reset_talents_multiplier,
            used_talent_count: 0,
            reset_talents_time: row.reset_talents_time,
            taxi_mask: parse_u32_words(&row.known_taxi_mask),
            taxi_destinations: parse_u32_words(&row.current_taxi_path),
            taxi_discount: 1.0,
            taxi_path_nodes: Vec::new(),
            homebind: Homebind::default(),
            recall: WorldLocation::default(),
            guild_id: 0,
            guild_rank: 0,
            group_id: load.group_id,
            group_is_raid: false,
            group_loot_method: 3,
            group_loot_threshold: 2,
            group_loot_master_low: 0,
            regen_timer_ms: 0,
            weapon_change_timer_ms: 0,
            carry_health_regen: 0.0,
            shield_block_flat: 0.0,
            equipped: EquippedBonuses::default(),
            has_offhand_weapon: false,
            can_parry: false,
            can_block: false,
            can_dual_wield: false,
            saved: SavedBaseline {
                spells: load.spells.clone(),
                skills: load.skills.clone(),
                quest_status: load.quest_status.clone(),
                reputation: load.reputation.clone(),
                inventory: load.inventory.clone(),
                honor_cp: load.honor_cp.clone(),
                actions: load.actions.clone(),
            },
            battleground: crate::battleground::BgPlayerState::from_row(load.bg_data.as_ref()),
            combo_points: 0,
            combo_target: ObjectGuid::EMPTY,
            temporary_unsummoned_pet_number: 0,
            quest_share: None,
            pending_summon: None,
            cinematic_entry: 0,
            farsight: ObjectGuid::EMPTY,
            deferred: DeferredLoad {
                auras: std::mem::take(&mut load.auras),
                spells: std::mem::take(&mut load.spells),
                spell_cooldowns: std::mem::take(&mut load.spell_cooldowns),
                skills: std::mem::take(&mut load.skills),
                forgotten_skills: std::mem::take(&mut load.forgotten_skills),
                quest_status: std::mem::take(&mut load.quest_status),
                reputation: std::mem::take(&mut load.reputation),
                actions: std::mem::take(&mut load.actions),
                // Clone, not take: `project_visible_equipment`
                // still reads `load.inventory` below.
                inventory: load.inventory.clone(),
                item_loot: std::mem::take(&mut load.item_loot),
                honor_cp: std::mem::take(&mut load.honor_cp),
                mails: std::mem::take(&mut load.mails),
                mailed_items: std::mem::take(&mut load.mailed_items),
                bound_instances: std::mem::take(&mut load.bound_instances),
                bg_data: load.bg_data.take(),
                account_data: std::mem::take(&mut load.account_data),
                social: std::mem::take(&mut load.social),
                pets: std::mem::take(&mut load.pets),
            },
        };
        // Dual-wield latch seed, before any refresh reads it: a
        // stored non-disabled 674 restores the latch however its
        // `active` flag reads (the C++ login re-cast does not
        // consult `active`), and race/class defaults seed it for
        // characters that know 674 without a stored row.
        player.can_dual_wield = Self::dual_wield_seed(
            &player.deferred.spells,
            inputs
                .infos
                .default_spells(u32::from(row.race), u32::from(row.class)),
        );
        player.init_identity_values(&load, inputs);
        player.load_skill_fields(inputs);
        player.init_position(&load, &create_info, inputs);
        player.init_stats_for_level(&load, inputs);
        player.update_combat_percentages(player.produced_pct_totals());
        player.restore_health_powers(&load);
        player.apply_offline_rest(inputs);
        player.convert_quest_timers(inputs);
        Ok(player)
    }

    /// The value writes before position handling.
    fn init_identity_values(&mut self, load: &CharacterLoad, inputs: &MaterializeInputs<'_>) {
        let row = &load.row;
        let v = self.unit.world.object.values_mut();
        v.set_guid(
            offsets::OBJECT_FIELD_GUID,
            ObjectGuid::new(HighGuid::PLAYER, row.guid),
        );
        let gender = row.gender & 0x01;
        v.set_byte(offsets::UNIT_FIELD_BYTES_0, 0, row.race);
        v.set_byte(offsets::UNIT_FIELD_BYTES_0, 1, row.class);
        v.set_byte(offsets::UNIT_FIELD_BYTES_0, 2, gender);
        v.set_byte(offsets::UNIT_FIELD_BYTES_0, 3, inputs.power_type);
        v.set_byte(
            offsets::UNIT_FIELD_BYTES_2,
            1,
            UNIT_BYTE2_FLAG_UNK3 | UNIT_BYTE2_FLAG_UNK5,
        );
        v.set_u32(offsets::UNIT_FIELD_LEVEL, u32::from(row.level));
        v.set_u32(offsets::PLAYER_XP, row.xp);
        v.load_into_data_field(
            &row.explored_zones,
            u32::from(offsets::PLAYER_EXPLORED_ZONES_1),
            EXPLORED_ZONES_SIZE,
        );
        v.set_u32(
            offsets::PLAYER_FIELD_COINAGE,
            row.money.min(inputs.max_money),
        );
        v.set_byte(offsets::PLAYER_BYTES, 0, row.skin);
        v.set_byte(offsets::PLAYER_BYTES, 1, row.face);
        v.set_byte(offsets::PLAYER_BYTES, 2, row.hair_style);
        v.set_byte(offsets::PLAYER_BYTES, 3, row.hair_color);
        v.set_byte(offsets::PLAYER_BYTES_2, 0, row.facial_hair);
        v.set_byte(offsets::PLAYER_BYTES_2, 1, 0xEE);
        // SetBankBagSlotCount (PLAYER_BYTES_2 byte 2).
        v.set_byte(offsets::PLAYER_BYTES_2, 2, row.bank_bag_slots);
        v.set_byte(offsets::PLAYER_BYTES_2, 3, REST_STATE_NORMAL);
        v.set_u16(
            offsets::PLAYER_BYTES_3,
            0,
            (row.drunk & 0xFFFE) | u16::from(gender),
        );
        v.set_i32(
            offsets::PLAYER_FIELD_WATCHED_FACTION_INDEX,
            row.watched_faction,
        );
        v.set_u32(offsets::PLAYER_AMMO_ID, row.ammo_id);
        v.set_byte(offsets::PLAYER_FIELD_BYTES, 2, row.action_bars);
        if let Some(guild) = &load.guild {
            v.set_u32(offsets::PLAYER_GUILDID, guild.guild_id);
            v.set_u32(offsets::PLAYER_GUILDRANK, u32::from(guild.rank));
        }
        // Character-flag projections.
        let flags = row.character_flags;
        if flags & CHARACTER_FLAG_RESTING != 0 {
            v.set_flag(offsets::PLAYER_FLAGS, PLAYER_FLAGS_RESTING);
        }
        if flags & CHARACTER_FLAG_BEASTMASTER != 0 {
            v.set_flag(offsets::UNIT_FIELD_FLAGS, UNIT_FLAG_NOT_ATTACKABLE_1);
        }
        if flags & CHARACTER_FLAG_PVP_ENABLED != 0 {
            // PvP on: misc byte flag.
            let misc = v.get_byte(offsets::UNIT_FIELD_BYTES_2, 1);
            v.set_byte(offsets::UNIT_FIELD_BYTES_2, 1, misc | UNIT_BYTE2_FLAG_PVP);
        }
        if flags & CHARACTER_FLAG_PVP_DESIRED != 0 {
            v.set_flag(offsets::PLAYER_FLAGS, PLAYER_FLAGS_PVP_DESIRED);
        }
        if flags & CHARACTER_FLAG_HIDE_HELM != 0 {
            v.set_flag(offsets::PLAYER_FLAGS, PLAYER_FLAGS_HIDE_HELM);
        }
        if flags & CHARACTER_FLAG_HIDE_CLOAK != 0 {
            v.set_flag(offsets::PLAYER_FLAGS, PLAYER_FLAGS_HIDE_CLOAK);
        }
        if flags & CHARACTER_FLAG_GHOST != 0 {
            v.set_flag(offsets::PLAYER_FLAGS, PLAYER_FLAGS_GHOST);
        }
        self.guild_id = load.guild.as_ref().map_or(0, |g| g.guild_id);
        self.guild_rank = load.guild.as_ref().map_or(0, |g| g.rank);
        // InitPlayerDisplayIds + SetFactionForRace.
        self.init_display(load, inputs);
    }

    fn init_display(&mut self, load: &CharacterLoad, inputs: &MaterializeInputs<'_>) {
        let row = &load.row;
        let gender = row.gender & 0x01;
        if let Some(create) = inputs
            .infos
            .create_info(u32::from(row.race), u32::from(row.class))
        {
            let display = if gender == 1 {
                create.display_id_f
            } else {
                create.display_id_m
            };
            self.unit
                .world
                .object
                .set_object_scale(check_valid_scale(inputs.display_scale));
            self.unit.set_native_display_id(display);
            self.unit.set_display_id(display, inputs.model);
        }
        self.team = match inputs.race {
            None => Team::Alliance, // Unknown races default to Alliance
            Some(r) => match r.team_id {
                7 => Team::Alliance,
                1 => Team::Horde,
                _ => Team::None,
            },
        };
        let faction = inputs.race.map_or(0, |r| r.faction_id);
        self.unit.set_faction_template(faction);
    }
}

/// Space-separated decimal u32 words (taxi-mask / explored-zone
/// storage shape); unparseable words read 0.
fn parse_u32_words(data: &str) -> Vec<u32> {
    data.split_whitespace()
        .map(|tok| tok.parse::<u32>().unwrap_or(0))
        .collect()
}

/// Max skill slots.
const PLAYER_MAX_SKILLS: usize = 127;

impl Player {
    /// Dual-wield latch seed shared by materialize and the
    /// create path: a stored non-disabled 674 row restores the
    /// latch (the C++ login re-cast ignores `active`,
    /// `Player.cpp:3758-3767`), and race/class defaults grant
    /// it to characters with no stored row (defaults are never
    /// stored). EXC-DRV-32.
    #[must_use]
    pub fn dual_wield_seed(spells: &[SpellRow], defaults: &[u32]) -> bool {
        spells
            .iter()
            .any(|s| s.spell == DUAL_WIELD_SPELL && s.disabled == 0)
            || defaults.contains(&DUAL_WIELD_SPELL)
    }

    /// Learn-spell bookkeeping: record the spell in the runtime
    /// spell set (`deferred.spells`, persisted by the save
    /// diff as a `character_spell` insert).
    /// Returns true when newly learned. Dependent
    /// spells (lower ranks) and trained skills are
    /// expanded by the caller (`learn_spell_full` /
    /// cast-time learn effects run
    /// [`Player::update_spell_trained_skills`]).
    pub fn learn_spell(&mut self, spell_id: u32) -> bool {
        // Dual-wield latch (`EffectDualWield` is set-only):
        // learning 674 sets `can_dual_wield`, even on a
        // re-learn (idempotent, like the C++ re-cast on
        // re-activation, `Player.cpp:3596-3600`).
        if spell_id == DUAL_WIELD_SPELL {
            self.can_dual_wield = true;
        }
        if self.deferred.spells.iter().any(|r| r.spell == spell_id) {
            return false;
        }
        self.deferred.spells.push(SpellRow {
            spell: spell_id,
            active: 1,
            disabled: 0,
        });
        true
    }

    /// Current pure value of a skill, 0 when unknown.
    fn skill_value(&self, skill: u32) -> u32 {
        self.deferred
            .skills
            .iter()
            .find(|row| row.skill == skill)
            .map_or(0, |row| row.value)
    }

    /// Current max of a skill, 0 when unknown.
    fn skill_max(&self, skill: u32) -> u32 {
        self.deferred
            .skills
            .iter()
            .find(|row| row.skill == skill)
            .map_or(0, |row| row.max)
    }

    /// Level cap for skill max (`GetSkillMaxForLevel`).
    fn skill_max_for_level(&self) -> u32 {
        self.unit.level() * 5
    }

    /// Current weapon skill for an attack type 0/1/2
    /// (main/offhand/ranged), the `Player::GetWeaponSkillValue`
    /// arm (`SpellCaster.cpp:116-140`, JEF-519): feral forms
    /// read maxed; an empty mainhand falls back to unarmed;
    /// an empty offhand/ranged arm reads 0; otherwise the
    /// current value of the equipped proficiency skill (never
    /// the max — the `PvP` max-read is commented out in the
    /// oracle: "pas en preBC").
    #[must_use]
    pub fn weapon_skill_value(&self, att: usize) -> u32 {
        let form = self
            .unit
            .world
            .object
            .values()
            .get_byte(offsets::UNIT_FIELD_BYTES_1, 2);
        if matches!(form, FORM_CAT | FORM_BEAR | FORM_DIREBEAR) {
            return self.skill_max_for_level();
        }
        let skill = self.equipped.weapon_skill[att.min(2)];
        if skill == 0 {
            if att == 0 {
                self.skill_value(SKILL_UNARMED)
            } else {
                0
            }
        } else {
            self.skill_value(skill)
        }
    }

    /// Current defense skill value, the player arm of
    /// `SpellCaster::GetDefenseSkillValue`
    /// (`SpellCaster.cpp:143-150`, JEF-502): in `PvP` (the
    /// attacker is a player) the max, otherwise the current
    /// value.
    #[must_use]
    pub fn defense_skill_value(&self, attacker_is_player: bool) -> u32 {
        if attacker_is_player {
            self.skill_max(SKILL_DEFENSE)
        } else {
            self.skill_value(SKILL_DEFENSE)
        }
    }

    /// Oracle `Player::SetSkill` subset: insert, update, or erase
    /// a deferred skill row, then re-project the skill fields. A
    /// zero value erases the row (the save diff then emits the
    /// delete). New rows past the 127-slot client cap are
    /// skipped.
    fn set_skill(&mut self, skill: u32, value: u32, max: u32, skills: Option<&SkillDbc>) {
        if skill == 0 {
            return;
        }
        if value == 0 {
            self.deferred.skills.retain(|row| row.skill != skill);
        } else if let Some(row) = self
            .deferred
            .skills
            .iter_mut()
            .find(|row| row.skill == skill)
        {
            row.value = value;
            row.max = max;
        } else {
            if self.deferred.skills.len() >= PLAYER_MAX_SKILLS {
                return;
            }
            self.deferred.skills.push(SkillRow { skill, value, max });
        }
        self.write_skill_fields(skills);
        // Skill-gain arm (`UpdateSkill` defense/weapon sites,
        // `Player.cpp:5524`/`5551`): every skill mutation
        // re-runs the percentage cascade.
        self.update_combat_percentages(self.produced_pct_totals());
    }

    /// Remembered weapon-skill value (`m_forgottenSkills`): the
    /// pre-unlearn value restored when the skill is re-granted.
    fn forgotten_skill_value(&self, skill: u32) -> u32 {
        self.deferred
            .forgotten_skills
            .iter()
            .find(|row| row.skill == skill)
            .map_or(0, |row| row.value)
    }

    /// Store a remembered weapon-skill value, keeping the larger
    /// of the stored and incoming values.
    fn remember_skill_value(&mut self, skill: u32, value: u32) {
        if value == 0 {
            return;
        }
        if let Some(row) = self
            .deferred
            .forgotten_skills
            .iter_mut()
            .find(|row| row.skill == skill)
        {
            row.value = row.value.max(value);
        } else {
            self.deferred
                .forgotten_skills
                .push(ForgottenSkillRow { skill, value });
        }
    }

    /// Race/class masks for the ability fit checks.
    fn ability_masks(&self) -> (u32, u32) {
        let race = u32::from(self.unit.race());
        let class = u32::from(self.unit.class());
        (
            1u32 << race.saturating_sub(1).min(30),
            1u32 << class.saturating_sub(1).min(30),
        )
    }

    /// Skill and step taught by a spell's `SKILL` effect, if any
    /// (`SpellMgr::GetSpellLearnSkill` DBC subset: the first
    /// effect carrying the skill id in its misc value; the step
    /// is the simple value, saturating).
    fn spell_learn_skill(spell: &mangos_spells::entry::SpellEntry) -> Option<(u32, u32)> {
        spell.effects.iter().enumerate().find_map(|(i, eff)| {
            if eff.effect != effect::SKILL {
                return None;
            }
            let skill = u32::try_from(eff.misc_value)
                .ok()
                .filter(|skill| *skill != 0)?;
            let step = u32::try_from(spell.simple_value(i)).unwrap_or(0);
            Some((skill, step))
        })
    }

    /// Oracle `Player::UpdateSpellTrainedSkills(spellId, apply)`:
    /// grant or revoke the skills a spell trains. The DBC `SKILL`
    /// -effect branch sets the profession-style value/max; the
    /// `SkillLineAbility` branch grants race/class skills by
    /// range type and revokes them on unlearn (remembering
    /// weapon values for the re-grant). Existing rows are never
    /// duplicated: grants merge with `max` against the current
    /// row, and owned skills are skipped.
    pub fn update_spell_trained_skills(
        &mut self,
        spell_id: u32,
        apply: bool,
        spells: &SpellStore,
        skills: Option<&SkillDbc>,
    ) {
        let Some(entry) = spells.get(spell_id) else {
            return;
        };
        if let Some((skill, step)) = Self::spell_learn_skill(entry) {
            self.apply_skill_effect_grant(spell_id, skill, step, apply, spells, skills);
            return;
        }
        let Some(dbc) = skills else {
            return;
        };
        let race = u32::from(self.unit.race());
        let class = u32::from(self.unit.class());
        let level_max = self.skill_max_for_level();
        let (race_mask, class_mask) = self.ability_masks();
        for ability in spells.abilities_for_spell(spell_id) {
            if apply {
                self.grant_ability_skill(ability, race, class, level_max, dbc, skills);
            } else {
                self.revoke_ability_skill(ability, race_mask, class_mask, dbc, skills);
            }
        }
    }

    /// The `SKILL`-effect half of
    /// [`Player::update_spell_trained_skills`]: profession-style
    /// value/max on learn, rank-chain fallback on unlearn.
    fn apply_skill_effect_grant(
        &mut self,
        spell_id: u32,
        skill: u32,
        step: u32,
        apply: bool,
        spells: &SpellStore,
        skills: Option<&SkillDbc>,
    ) {
        let level_max = self.skill_max_for_level();
        let scaled = |step: u32| {
            if skill == SKILL_RIDING {
                step.saturating_mul(75)
            } else {
                1
            }
        };
        if apply {
            let max_value = step.saturating_mul(75);
            let level_cap = if max_value == 0 { level_max } else { max_value };
            self.set_skill(
                skill,
                scaled(step).max(self.skill_value(skill)),
                level_cap.max(self.skill_max(skill)),
                skills,
            );
            return;
        }
        // Fall back along the rank chain to the previous skill
        // setting; without one the skill is gone.
        let mut cursor = spells.chain_node(spell_id).map_or(0, |node| node.prev);
        let mut fallback: Option<(u32, u32)> = spells.get(cursor).and_then(Self::spell_learn_skill);
        while fallback.is_none() && cursor != 0 {
            cursor = spells.chain_node(cursor).map_or(0, |node| node.prev);
            let first = spells.chain_node(cursor).map_or(cursor, |node| node.first);
            let probe = if first == 0 { cursor } else { first };
            fallback = spells.get(probe).and_then(Self::spell_learn_skill);
        }
        match fallback {
            Some((_, prev_step)) => {
                let prev_max = prev_step.saturating_mul(75);
                let level_cap = if prev_max == 0 { level_max } else { prev_max };
                self.set_skill(
                    skill,
                    scaled(prev_step).min(self.skill_value(skill)),
                    level_cap.min(self.skill_max(skill)),
                    skills,
                );
            }
            None => self.set_skill(skill, 0, 0, skills),
        }
    }

    /// The apply half of the ability branch of
    /// [`Player::update_spell_trained_skills`]: grant the
    /// race/class skill by range type. Owned skills are skipped.
    fn grant_ability_skill(
        &mut self,
        ability: &SkillLineAbilityEntry,
        race: u32,
        class: u32,
        level_max: u32,
        dbc: &SkillDbc,
        skills: Option<&SkillDbc>,
    ) {
        let skill = ability.skill_id;
        let Some(category) = dbc.category(skill) else {
            return;
        };
        if self.skill_value(skill) != 0 || self.skill_max(skill) != 0 {
            return;
        }
        let Some(rc) = dbc.race_class_info(skill, race, class) else {
            return;
        };
        let trainable = ability.learn_on_get_skill == ABILITY_LEARNED_ON_GET_RACE_OR_CLASS_SKILL
            || rc.flags == (SKILL_FLAG_ALWAYS_MAX_VALUE | SKILL_FLAG_MONO_VALUE)
            || ((skill == SKILL_POISONS || skill == SKILL_LOCKPICKING) && ability.max_value == 0);
        if !trainable {
            return;
        }
        match dbc.range_type(category, rc) {
            SkillRange::Language => self.set_skill(skill, 300, 300, skills),
            SkillRange::Level => {
                let mut value = if rc.flags & SKILL_FLAG_ALWAYS_MAX_VALUE != 0 {
                    level_max
                } else {
                    1
                };
                if category == SKILL_CATEGORY_WEAPON {
                    let saved = self.forgotten_skill_value(skill);
                    if saved != 0 && saved <= level_max {
                        value = saved;
                    }
                }
                self.set_skill(skill, value, level_max, skills);
            }
            SkillRange::Mono => self.set_skill(skill, 1, 1, skills),
            SkillRange::Rank => {}
        }
    }

    /// The unapply half of the ability branch of
    /// [`Player::update_spell_trained_skills`]: revoke the
    /// race/class skill, remembering weapon values for the
    /// re-grant.
    fn revoke_ability_skill(
        &mut self,
        ability: &SkillLineAbilityEntry,
        race_mask: u32,
        class_mask: u32,
        dbc: &SkillDbc,
        skills: Option<&SkillDbc>,
    ) {
        let skill = ability.skill_id;
        let Some(category) = dbc.category(skill) else {
            return;
        };
        let removable = (ability.learn_on_get_skill == ABILITY_LEARNED_ON_GET_RACE_OR_CLASS_SKILL
            && category != SKILL_CATEGORY_CLASS)
            || ((skill == SKILL_POISONS || skill == SKILL_LOCKPICKING) && ability.max_value == 0);
        if !removable {
            return;
        }
        if (category == SKILL_CATEGORY_SECONDARY || category == SKILL_CATEGORY_PROFESSION)
            && (category == SKILL_CATEGORY_PROFESSION
                || skill == SKILL_FISHING
                || skill == SKILL_COOKING
                || skill == SKILL_FIRST_AID
                || ability.race_mask != 0)
        {
            return;
        }
        if ability.race_mask != 0 && ability.race_mask & race_mask == 0 {
            return;
        }
        if ability.class_mask != 0 && ability.class_mask & class_mask == 0 {
            return;
        }
        if category == SKILL_CATEGORY_WEAPON {
            self.remember_skill_value(skill, self.skill_value(skill));
        }
        self.set_skill(skill, 0, 0, skills);
    }

    /// Cast-time skill-step grant (`Spell::EffectLearnSkill`):
    /// teach the misc-value skill at `step * 75` max, keeping the
    /// higher of the current and incoming values (the field
    /// projection still applies the range fixups).
    pub fn apply_skill_step(&mut self, skill: u32, step: u32, skills: Option<&SkillDbc>) {
        if skill == 0 {
            return;
        }
        self.set_skill(
            skill,
            1.max(self.skill_value(skill)),
            step.saturating_mul(75),
            skills,
        );
    }

    /// Starting skill rows for a spell list (`LearnDefaultSpells`
    /// shape): the trained-skill grants of learning each spell in
    /// order from an empty set. Used at creation to seed
    /// `character_skills`.
    #[must_use]
    pub fn starting_skill_rows(
        spell_ids: &[u32],
        race: u32,
        class: u32,
        level: u32,
        spells: &SpellStore,
        skills: Option<&SkillDbc>,
    ) -> Vec<SkillRow> {
        let level_max = level * 5;
        let mut rows: Vec<SkillRow> = Vec::new();
        for &spell_id in spell_ids {
            Self::apply_starting_spell(&mut rows, spell_id, race, class, level_max, spells, skills);
        }
        rows
    }

    /// One grant step of [`Player::starting_skill_rows`]: the
    /// apply half of
    /// [`Player::update_spell_trained_skills`] over scratch rows.
    fn apply_starting_spell(
        rows: &mut Vec<SkillRow>,
        spell_id: u32,
        race: u32,
        class: u32,
        level_max: u32,
        spells: &SpellStore,
        skills: Option<&SkillDbc>,
    ) {
        let Some(entry) = spells.get(spell_id) else {
            return;
        };
        if let Some((skill, step)) = Self::spell_learn_skill(entry) {
            if rows.iter().any(|row| row.skill == skill) {
                return;
            }
            let value = if skill == SKILL_RIDING {
                step.saturating_mul(75)
            } else {
                1
            };
            let max_value = step.saturating_mul(75);
            rows.push(SkillRow {
                skill,
                value,
                max: if max_value == 0 { level_max } else { max_value },
            });
            return;
        }
        let Some(dbc) = skills else {
            return;
        };
        for ability in spells.abilities_for_spell(spell_id) {
            let skill = ability.skill_id;
            if skill == 0 || rows.iter().any(|row| row.skill == skill) {
                continue;
            }
            let Some(category) = dbc.category(skill) else {
                continue;
            };
            let Some(rc) = dbc.race_class_info(skill, race, class) else {
                continue;
            };
            let trainable = ability.learn_on_get_skill
                == ABILITY_LEARNED_ON_GET_RACE_OR_CLASS_SKILL
                || rc.flags == (SKILL_FLAG_ALWAYS_MAX_VALUE | SKILL_FLAG_MONO_VALUE)
                || ((skill == SKILL_POISONS || skill == SKILL_LOCKPICKING)
                    && ability.max_value == 0);
            if !trainable {
                continue;
            }
            let (value, max) = match dbc.range_type(category, rc) {
                SkillRange::Language => (300, 300),
                SkillRange::Level => (
                    if rc.flags & SKILL_FLAG_ALWAYS_MAX_VALUE != 0 {
                        level_max
                    } else {
                        1
                    },
                    level_max,
                ),
                SkillRange::Mono => (1, 1),
                SkillRange::Rank => continue,
            };
            rows.push(SkillRow { skill, value, max });
        }
    }

    /// Skill field population: `PLAYER_SKILL_INFO_1_1` triplets
    /// (id, packed value/max, bonus 0) for the saved
    /// `character_skills` rows, with existence/race-class
    /// validation and range fixups. Differences from the
    /// DB-writing loader: invalid/zero rows are skipped without
    /// corrective DB writes, trained-spell updates are not run
    /// (login spells come from `character_spell` plus
    /// creation defaults), and no skill-status save tracking is
    /// kept. Without skill DBC inputs the rows are written
    /// verbatim.
    fn load_skill_fields(&mut self, inputs: &MaterializeInputs<'_>) {
        self.write_skill_fields(inputs.skills);
    }

    /// Project `deferred.skills` into the
    /// `PLAYER_SKILL_INFO_1_1` fields (the
    /// [`Player::load_skill_fields`] body, also re-run
    /// after a level-up skill-max update).
    fn write_skill_fields(&mut self, skills: Option<&SkillDbc>) {
        let race = u32::from(self.unit.race());
        let class = u32::from(self.unit.class());
        // Max skill for the level (level × 5).
        let max_for_level = u16::try_from(self.unit.level() * 5).unwrap_or(u16::MAX);
        let mut entries: Vec<(u32, u16, u16)> = Vec::new();
        for row in &self.deferred.skills {
            if entries.len() >= PLAYER_MAX_SKILLS {
                break;
            }
            // Truncating read to u16.
            #[allow(clippy::cast_possible_truncation)]
            let (mut value, mut max) = (row.value as u16, row.max as u16);
            if let Some(dbc) = skills {
                let Some(category) = dbc.category(row.skill) else {
                    continue;
                };
                let Some(rc) = dbc.race_class_info(row.skill, race, class) else {
                    continue;
                };
                match dbc.range_type(category, rc) {
                    SkillRange::Language => {
                        value = 300;
                        max = 300;
                    }
                    SkillRange::Mono => {
                        value = 1;
                        max = 1;
                    }
                    SkillRange::Level => {
                        max = max_for_level;
                    }
                    SkillRange::Rank => {}
                }
            }
            if value == 0 {
                continue;
            }
            entries.push((row.skill, value, max));
        }
        let v = self.unit.world.object.values_mut();
        for slot in 0..PLAYER_MAX_SKILLS {
            let base = offsets::PLAYER_SKILL_INFO_1_1 + (slot as u16) * 3;
            let (skill, packed) = match entries.get(slot) {
                Some((skill, value, max)) => (*skill, u32::from(*value) | (u32::from(*max) << 16)),
                None => (0, 0),
            };
            v.set_u32(base, skill);
            v.set_u32(base + 1, packed);
            v.set_u32(base + 2, 0);
        }
    }

    /// Taxi destination integrity gate: returns
    /// `(recall_at_source, relocate_to)` — success seeds recall
    /// at the source node, failure relocates (source node or
    /// homebind) and clears the destination list.
    /// Mount-creature presence is the load-time proxy for the
    /// mount check.
    fn taxi_load_gate(
        &mut self,
        inputs: &MaterializeInputs<'_>,
    ) -> (Option<WorldLocation>, Option<WorldLocation>) {
        let Some(taxi) = inputs.taxi else {
            return (None, None);
        };
        if self.taxi_destinations.is_empty() {
            return (None, None);
        }
        let dests = self.taxi_destinations.clone();
        let alliance = self.team == crate::unit::Team::Alliance;
        let integrity = dests.len() >= 2
            && dests
                .windows(2)
                .all(|pair| taxi.taxi_path(pair[0], pair[1]).0 != 0)
            && taxi.mount_creature_id(dests[0], alliance, true) != 0;
        let node_location = |node: &mangos_world_data::taxi::TaxiNode| WorldLocation {
            map_id: node.map_id as u16,
            x: node.x,
            y: node.y,
            z: node.z,
            o: 0.0,
        };
        if integrity {
            (taxi.node(dests[0]).map(node_location), None)
        } else {
            let relocate = match taxi.node(dests[0]) {
                Some(node) => node_location(node),
                None => self.homebind.location,
            };
            self.taxi_destinations.clear();
            self.taxi_path_nodes.clear();
            (None, Some(relocate))
        }
    }

    /// Homebind + saved-position resolution (continent logins;
    /// instance maps fall back to homebind).
    fn init_position(
        &mut self,
        load: &CharacterLoad,
        create: &mangos_world_data::player_info::PlayerCreateInfo,
        inputs: &MaterializeInputs<'_>,
    ) {
        let row = &load.row;
        // Saved homebind row, else the create position (the row
        // INSERT is flagged via `synthesized`).
        self.homebind = match &load.homebind {
            Some(hb) => Homebind {
                location: WorldLocation {
                    map_id: hb.map as u16,
                    x: hb.position_x,
                    y: hb.position_y,
                    z: hb.position_z,
                    o: 0.0,
                },
                area_id: hb.zone,
                synthesized: false,
            },
            None => Homebind {
                location: WorldLocation {
                    map_id: create.map_id as u16,
                    x: create.position_x,
                    y: create.position_y,
                    z: create.position_z,
                    o: create.orientation,
                },
                area_id: create.area_id,
                synthesized: true,
            },
        };
        let saved = WorldLocation {
            map_id: row.map as u16,
            x: row.position_x,
            y: row.position_y,
            z: row.position_z,
            o: row.orientation,
        };
        let (taxi_recall, taxi_relocate) = self.taxi_load_gate(inputs);
        let valid = is_valid_map_coord(saved.x, saved.y, saved.z, saved.o)
            && inputs.saved_map_known
            && !inputs.saved_map_is_instance
            && row.transport_guid == 0
            && (row.current_taxi_path.trim().is_empty() || taxi_recall.is_some());
        let dest = match taxi_relocate {
            Some(location) => location,
            None if valid => saved,
            None => self.homebind.location,
        };
        self.unit.world.map_id = u32::from(dest.map_id);
        self.unit
            .world
            .relocate(Position::new(dest.x, dest.y, dest.z, dest.o));
        self.recall = taxi_recall.unwrap_or(dest);

        // Sobering + misc clamps.
        #[allow(clippy::cast_precision_loss)] // Same float conversion of the time difference
        {
            let time_diff = inputs.now_unix.saturating_sub(row.logout_time);
            let sober = if time_diff > 15 * 60 {
                0.0f32
            } else {
                1.0 - time_diff as f32 / (15.0 * 60.0)
            };
            self.drunk = (sober * f32::from(row.drunk)) as u16;
            let gender = u16::from(row.gender & 0x01);
            self.unit.world.object.values_mut().set_u16(
                offsets::PLAYER_BYTES_3,
                0,
                (self.drunk & 0xFFFE) | gender,
            );
        }
        self.stable_slots =
            u8::try_from(u32::from(row.stable_slots).min(MAX_PET_STABLES)).unwrap_or(2);
        if self.death_expire_time > inputs.now_unix + DEATH_EXPIRE_CLAMP {
            self.death_expire_time = inputs.now_unix + DEATH_EXPIRE_CLAMP - 1;
        }
        // Ghost flag (auras load later, so the saved-flag projection
        // decides here).
        if self
            .unit
            .world
            .object
            .values()
            .has_flag(offsets::PLAYER_FLAGS, PLAYER_FLAGS_GHOST)
        {
            self.unit.death_state = DeathState::Dead;
        }
    }

    /// Live avoidance/crit aura totals for the cascade: the
    /// dispatch-maintained `pct_aura_*` sums. Every
    /// `update_combat_percentages` call site passes these —
    /// a default (zero) totals refresh would silently drop
    /// live aura percentages.
    fn produced_pct_totals(&self) -> PctAuraTotals {
        PctAuraTotals {
            dodge: self.unit.pct_aura_dodge,
            parry: self.unit.pct_aura_parry,
            block: self.unit.pct_aura_block,
            crit_melee: self.unit.pct_aura_crit_melee,
            crit_ranged: self.unit.pct_aura_crit_ranged,
        }
    }

    /// Combat-percentage cascade (`StatSystem.cpp:505-631`):
    /// dodge, parry, block, melee crit, ranged crit (the melee
    /// outcome table reads these fields).
    ///
    /// Class base plus the agility quotient, the
    /// defense/weapon-skill deltas at 0.04/pt against `level *
    /// 5`, the aura totals, and the can-parry/can-block gates —
    /// mirroring `UpdateDodgePercentage`,
    /// `UpdateParryPercentage`, `UpdateBlockPercentage`, and
    /// both `UpdateCritPercentage` arms (the agility seed is
    /// computed directly: C++ `SetBaseModValue` overwrites
    /// `PCT_MOD`, and every crit aura/talent mod lands in
    /// `FLAT_MOD`, so `FLAT + seed` is exact). The gates latch
    /// here every run and never unset, like the oracle
    /// `m_canParry`/`m_canBlock`.
    ///
    /// Runs at materialize and after every stat, skill, equip,
    /// and aura refresh, so the fields track live state. The
    /// `auras` input carries the dispatch-produced totals;
    /// every call site passes `produced_pct_totals()`, never
    /// a default.
    pub fn update_combat_percentages(&mut self, auras: PctAuraTotals) {
        let class = u32::from(self.unit.class());
        #[allow(clippy::cast_precision_loss)]
        let level = self.unit.level() as f32;
        // Agility as an unsigned word cast to float — not a bit
        // reinterpret.
        let agility = self.unit.stat(STAT_AGILITY);
        let interp = |(lvl1, lvl60): (f32, f32)| {
            if lvl1 == 0.0 && lvl60 == 0.0 {
                0.0
            } else {
                agility / (lvl1 * (60.0 - level) / 59.0 + lvl60 * (level - 1.0) / 59.0)
            }
        };
        // Gate latches (never unset, like the oracle): parry
        // from the 3127 spellbook proxy (kept per U-DRV-1),
        // block from shield presence.
        let knows_parry = self
            .deferred
            .spells
            .iter()
            .any(|s| s.spell == PARRY_PASSIVE_SPELL && s.active != 0);
        self.can_parry |= knows_parry;
        self.can_block |= self.equipped.has_shield;
        // Skill deltas (`int32` subtraction, then float, like
        // the oracle arms).
        #[allow(clippy::cast_possible_wrap)]
        let max_skill = self.skill_max_for_level() as i32;
        #[allow(clippy::cast_possible_wrap)]
        let defense = self.skill_value(SKILL_DEFENSE) as i32;
        #[allow(clippy::cast_precision_loss)]
        let defense_delta = (defense - max_skill) as f32 * 0.04;
        // Weapon skills (`GetWeaponSkillValue`): feral forms
        // read maxed; an empty mainhand falls back to unarmed;
        // an empty ranged arm reads 0.
        let form = self
            .unit
            .world
            .object
            .values()
            .get_byte(offsets::UNIT_FIELD_BYTES_1, 2);
        let feral = matches!(form, FORM_CAT | FORM_BEAR | FORM_DIREBEAR);
        #[allow(clippy::cast_possible_wrap)]
        let main_skill = if feral {
            max_skill
        } else if self.equipped.weapon_skill[0] == 0 {
            self.skill_value(SKILL_UNARMED) as i32
        } else {
            self.skill_value(self.equipped.weapon_skill[0]) as i32
        };
        #[allow(clippy::cast_possible_wrap)]
        let ranged_skill = if self.equipped.weapon_skill[2] == 0 {
            0
        } else {
            self.skill_value(self.equipped.weapon_skill[2]) as i32
        };
        #[allow(clippy::cast_precision_loss)]
        let main_delta = (main_skill - max_skill) as f32 * 0.04;
        #[allow(clippy::cast_precision_loss)]
        let ranged_delta = (ranged_skill - max_skill) as f32 * 0.04;
        let dodge =
            (pct_class_base(class) + interp(pct_dodge_rate(class)) + defense_delta + auras.dodge)
                .max(0.0);
        let parry = if self.can_parry {
            (5.0 + defense_delta + auras.parry).max(0.0)
        } else {
            0.0
        };
        let block = if self.can_block {
            (5.0 + defense_delta + auras.block).max(0.0)
        } else {
            0.0
        };
        let crit_melee =
            (pct_class_base(class) + interp(pct_crit_rate(class)) + main_delta + auras.crit_melee)
                .max(0.0);
        let crit_ranged = (pct_class_base(class)
            + interp(pct_crit_rate(class))
            + ranged_delta
            + auras.crit_ranged)
            .max(0.0);
        let v = self.unit.world.object.values_mut();
        v.set_f32(offsets::PLAYER_DODGE_PERCENTAGE, dodge);
        v.set_f32(offsets::PLAYER_PARRY_PERCENTAGE, parry);
        v.set_f32(offsets::PLAYER_BLOCK_PERCENTAGE, block);
        v.set_f32(offsets::PLAYER_CRIT_PERCENTAGE, crit_melee);
        v.set_f32(offsets::PLAYER_RANGED_CRIT_PERCENTAGE, crit_ranged);
    }

    /// Level stats plus the load-time item accumulation (zero aura
    /// modifiers: pct groups 1, total groups 0). Enchantments,
    /// random-property stats, item sets, and equip spells join the
    /// item domain; aura-fed modifier groups join aura stat
    /// application. Skill-for-level updates and form data stay
    /// deferred (form data is aura-driven).
    fn init_stats_for_level(&mut self, load: &CharacterLoad, inputs: &MaterializeInputs<'_>) {
        let race = u32::from(self.unit.race());
        let class = u32::from(self.unit.class());
        let level = self.unit.level();
        let class_info = inputs.infos.class_level_info(class, level);
        let level_info = inputs.infos.level_info(race, class, level);
        {
            let v = self.unit.world.object.values_mut();
            v.set_u32(
                offsets::PLAYER_NEXT_LEVEL_XP,
                inputs.infos.xp_for_level(level),
            );
            v.set_u32(offsets::UNIT_FIELD_AURASTATE, 0);
            // SUPPORTED_CLIENT_BUILD 5875 > 1.11.2: float 1.0.
            v.set_f32(offsets::UNIT_MOD_CAST_SPEED, 1.0);
            v.set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
            v.set_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1, 2000.0);
            v.set_f32(offsets::UNIT_FIELD_RANGEDATTACKTIME, 2000.0);
            // Weapon damage fields are written by the
            // equipped-weapon arm below
            // (`UpdateDamagePhysical`).
            for i in 0..MAX_SPELL_SCHOOL as u16 {
                v.set_i32(offsets::PLAYER_FIELD_MOD_DAMAGE_DONE_NEG + i, 0);
                v.set_u32(offsets::PLAYER_FIELD_MOD_DAMAGE_DONE_POS + i, 0);
                v.set_f32(offsets::PLAYER_FIELD_MOD_DAMAGE_DONE_PCT + i, 1.0);
                v.set_u32(offsets::UNIT_FIELD_POWER_COST_MODIFIER + i, 0);
                v.set_f32(offsets::UNIT_FIELD_POWER_COST_MULTIPLIER + i, 0.0);
            }
            v.set_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID, 0);
            v.set_flag(offsets::UNIT_FIELD_FLAGS, UNIT_FLAG_PLAYER_CONTROLLED);
            v.set_u32(offsets::PLAYER_FIELD_BYTES2, 0);
        }
        // Create stats; the stat totals land after the item
        // accumulation.
        if let Some(info) = level_info {
            for i in 0..MAX_STATS {
                #[allow(clippy::cast_precision_loss)]
                {
                    self.unit.create_stats[i] = f32::from(info.stats[i]);
                }
            }
        }
        if let Some(info) = class_info {
            self.unit.create_health = u32::from(info.basehealth);
            self.unit.create_mana = u32::from(info.basemana);
        }
        let bonuses = equipped_bonuses(load, inputs.item_prototypes);
        self.equipped = bonuses;
        // Ammo seed at load (the C++ `_ApplyAllItemMods` ranged arm,
        // `Player.cpp:7568-7569`): the restored `PLAYER_AMMO_ID`
        // feeds ranged damage from the first weapon-state write.
        self.apply_ammo_bonuses(inputs.item_prototypes);
        // Refill included; restore_health_powers then
        // overwrites with the saved values like LoadFromDB.
        self.recompute_derived_stats(&bonuses, true);
        // Equip spells re-derive from the rows (saves
        // skip `from_equip` holders, which carry no
        // round-trippable attribution).
        self.reconcile_equipped_spells(inputs.item_prototypes);
        // Pet-loyalty byte for rage/mana classes.
        let power_type = self.unit.power_type();
        if power_type == POWER_RAGE as u8 || power_type == POWER_MANA as u8 {
            self.unit
                .world
                .object
                .values_mut()
                .set_byte(offsets::UNIT_FIELD_BYTES_1, 1, 0xEE);
        }
    }

    /// Derived stats plus refill at the zero-aura modifier
    /// defaults: derived stats from the item bonuses, max
    /// health/powers, weapon state, then health to max only
    /// when alive (`GiveLevel`, `Player.cpp:3239-3240`),
    /// mana/energy to max ungated (`:3241-3242`), rage
    /// clamped, focus and happiness zeroed. The level-up
    /// caller can run on a dead player (the non-XP
    /// `GiveLevel` path); the materialize caller restores
    /// saved values after, so the gate is a no-op there.
    fn recompute_derived_stats(&mut self, bonuses: &EquippedBonuses, seed_pos_neg: bool) {
        self.apply_stat_bonuses(bonuses, seed_pos_neg);
        // Percentage cascade (the level arm runs through here:
        // the agility interpolation reads the new level).
        self.update_combat_percentages(self.produced_pct_totals());
        // Spell-crit store (`UpdateAllStats` /
        // `UpdateAllSpellCritChances`, `StatSystem.cpp:105`): the
        // intellect arm reads the new stats/level here, covering
        // materialize and level-up.
        self.unit.update_all_spell_crit_chances();
        self.update_max_health(bonuses.health_base, bonuses.health_enchant);
        for power in 0..MAX_POWERS {
            let base = if power == POWER_MANA {
                bonuses.mana_base
            } else {
                0.0
            };
            let enchant = if power == POWER_MANA {
                bonuses.mana_enchant
            } else {
                0.0
            };
            self.update_max_power(power, base, enchant);
        }
        self.apply_weapon_state(bonuses);
        if self.unit.is_alive() {
            let max_health = self.unit.max_health();
            self.unit.set_health(max_health);
        }
        let max_mana = self.unit.max_power(POWER_MANA);
        self.unit.set_power(POWER_MANA, max_mana);
        let max_energy = self.unit.max_power(POWER_ENERGY);
        self.unit.set_power(POWER_ENERGY, max_energy);
        let max_rage = self.unit.max_power(POWER_RAGE);
        if self.unit.power(POWER_RAGE) > max_rage {
            self.unit.set_power(POWER_RAGE, max_rage);
        }
        self.unit.set_power(POWER_FOCUS, 0);
        self.unit.set_power(POWER_HAPPINESS, 0);
    }

    /// Current ammo DPS from the live `PLAYER_AMMO_ID` plus the
    /// ranged-slot weapon (`Player::_ApplyAmmoBonuses`,
    /// `Player.cpp:7596-7618`): a missing id, a missing or
    /// non-projectile ammo proto (`:7606`), a missing, broken, or
    /// non-weapon ranged item (the `GetWeaponForAttack` nonbroken
    /// arm, `:8464-8493`), or an incompatible pair
    /// (`CheckAmmoCompatibility`, `:7620-7651`) all read 0.0; else
    /// the ammo row-0 average (`:7609`).
    fn current_ammo_dps(
        &self,
        items: Option<&mangos_world_data::item_prototype::ItemPrototypes>,
    ) -> f32 {
        let ammo_id = self
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::PLAYER_AMMO_ID);
        if ammo_id == 0 {
            return 0.0;
        }
        let Some(items) = items else {
            return 0.0;
        };
        let Some(ammo) = items.get(ammo_id) else {
            return 0.0;
        };
        if ammo.class != ITEM_CLASS_PROJECTILE {
            return 0.0;
        }
        let weapon_subclass = self.deferred.inventory.iter().find_map(|inv| {
            if inv.bag != 0 || inv.slot != EQUIPMENT_SLOT_RANGED {
                return None;
            }
            let proto = items.get(inv.item.item_id)?;
            if proto.class != ITEM_CLASS_WEAPON {
                return None;
            }
            if proto.max_durability > 0 && inv.item.durability == 0 {
                return None;
            }
            Some(proto.subclass)
        });
        let Some(weapon_subclass) = weapon_subclass else {
            return 0.0;
        };
        if !ammo_compatible_with_weapon(weapon_subclass, ammo.subclass) {
            return 0.0;
        }
        // C++ averages min+max over 2 exactly (`Player.cpp:7609`).
        #[allow(clippy::manual_midpoint)]
        let avg = (ammo.damages[0].min + ammo.damages[0].max) / 2.0;
        avg
    }

    /// Ammo-DPS recompute (`Player::_ApplyAmmoBonuses`,
    /// `Player.cpp:7596-7618`): store the current ammo DPS, with the
    /// C++ exact-equality early-out (`:7611`). Returns whether the
    /// store moved. The ranged refresh rides with the caller: the
    /// equip/materialize refreshes run this before the weapon-state
    /// write, and `set_ammo` funnels through the derived-stat
    /// refresh, so the C++ `UpdateDamagePhysical(RANGED)` arm
    /// (`:7616-7617`) lands as the recompute's ranged-field write.
    /// No `CanModifyStats` load gate: the recompute always converges
    /// to the load end state instead of deferring it.
    pub fn apply_ammo_bonuses(
        &mut self,
        items: Option<&mangos_world_data::item_prototype::ItemPrototypes>,
    ) -> bool {
        let current = self.current_ammo_dps(items);
        #[allow(clippy::float_cmp)] // C++ compares the stored DPS exactly (:7611)
        if current == self.unit.ammo_dps {
            return false;
        }
        self.unit.ammo_dps = current;
        true
    }

    /// Equip-change stat refresh: recompute the equipped aggregates
    /// from the live rows, maintain the enchant display split by
    /// delta, re-derive ammo from the live ammo id + ranged slot,
    /// then the no-refill derived-stat pass, then the
    /// equip-spell reconcile (C++ `_ApplyItemMods` order: bonuses,
    /// then `ApplyItemEquipSpell`, `Player.cpp:6938-6943`).
    pub fn refresh_equipped_bonuses(
        &mut self,
        items: Option<&mangos_world_data::item_prototype::ItemPrototypes>,
    ) {
        let old = self.equipped;
        let class = self.unit.class();
        let new = equipped_bonuses_from_rows(&self.deferred.inventory, items, class);
        self.equipped = new;
        self.refresh_enchant_display(&old, &new);
        // Ammo re-derives on every equip refresh (the C++ ranged-slot
        // `_ApplyAmmoBonuses` hook, `Player.cpp:6940-6941/:6957-6958`,
        // in recompute form), before the weapon-state write below
        // consumes it.
        self.apply_ammo_bonuses(items);
        self.refresh_derived_stats();
        self.reconcile_equipped_spells(items);
    }

    /// Enchant display-half maintenance on the equip refresh: the
    /// live halves also carry aura adjustments the bonuses never
    /// see, so only the enchant-split change (new minus old) is
    /// added per half — the C++ incremental `ApplyStatBuffMod`
    /// netted over a recompute. The proto split stays as seeded
    /// (existing behavior).
    fn refresh_enchant_display(&mut self, old: &EquippedBonuses, new: &EquippedBonuses) {
        let v = self.unit.world.object.values_mut();
        for i in 0..MAX_STATS {
            #[allow(clippy::cast_possible_truncation)]
            let idx = i as u16;
            let pos = v.get_f32(offsets::PLAYER_FIELD_POSSTAT0 + idx);
            v.set_f32(
                offsets::PLAYER_FIELD_POSSTAT0 + idx,
                pos + (new.pos_enchant[i] - old.pos_enchant[i]),
            );
            let neg = v.get_f32(offsets::PLAYER_FIELD_NEGSTAT0 + idx);
            v.set_f32(
                offsets::PLAYER_FIELD_NEGSTAT0 + idx,
                neg + (new.neg_enchant[i] - old.neg_enchant[i]),
            );
        }
    }

    /// Equip-spell dispatch against the desired set
    /// (trigger-1 prototype spells plus item-set
    /// threshold spells plus enchantment `EQUIP_SPELL`
    /// effects; C++ `Player::ApplyItemEquipSpell`,
    /// `Player.cpp:7228-7269`, apply half, C++
    /// `AddItemsSetItem`, `Item.cpp:32-92`, and C++
    /// `ApplyEnchantment`, `Player.cpp:11711-11721`):
    /// minimal
    /// `from_equip` holders for wanted-but-unheld
    /// spells, and removal of minimal `from_equip`
    /// holders whose spell left the set (the C++
    /// remove half, `:7249-7268` — on-use holders are
    /// never `from_equip`, so the on-use keep holds).
    ///
    /// Entities-side only: a minimal holder carries no
    /// effects, no slot, and permanent duration — the
    /// map post-refresh upgrades it to a real cast
    /// (validity, form gate, durations, modifiers) or
    /// drops it. Effect-ful `from_equip` holders are
    /// map-owned: dropping one here would skip the
    /// removal funnel's unapply, so only effect-less
    /// minimals are removed; the map prunes the rest.
    /// Already-held spells (any caster-self holder)
    /// are skipped, like the C++ already-active arm
    /// (`:7279-7299`).
    fn reconcile_equipped_spells(
        &mut self,
        items: Option<&mangos_world_data::item_prototype::ItemPrototypes>,
    ) {
        let desired =
            equipped_equip_spell_ids(&self.deferred.inventory, items, &self.deferred.skills);
        self.unit.auras.retain(|holder| {
            !(holder.from_equip
                && holder.effects.iter().all(Option::is_none)
                && !desired.contains(&holder.spell_id))
        });
        let caster = self.unit.guid();
        let level = self.unit.level();
        for spell_id in desired {
            let held = self
                .unit
                .auras
                .iter()
                .any(|holder| holder.spell_id == spell_id && holder.caster == caster);
            if held {
                continue;
            }
            let mut holder = AuraHolder::new(spell_id, caster, level, -1, true, true);
            holder.triggered = true;
            holder.from_item = true;
            holder.from_equip = true;
            self.unit.auras.push(holder);
        }
    }

    /// Aura stat-change refresh: stat totals, max health/powers,
    /// and weapon state from the retained item aggregates and the
    /// live aura registers. No refill; shrunken maxima clamp
    /// currents in the setters.
    pub fn refresh_derived_stats(&mut self) {
        let bonuses = self.equipped;
        self.apply_stat_bonuses(&bonuses, false);
        // Percentage cascade (the agility arm, `UpdateStats`
        // `STAT_AGILITY`; also covers the mainhand-parry equip
        // hook, `Player.cpp:6963`, for every equip change).
        // Produced totals ride along: the refresh never
        // zeroes live aura percentages.
        self.update_combat_percentages(self.produced_pct_totals());
        // Spell-crit store (the intellect arm, `UpdateStats`
        // `STAT_INTELLECT`, `StatSystem.cpp:57-61`, plus the
        // aura-52 leg, which reaches this refresh through the
        // map `has_pct` gate): stat/equip/aura changes land here.
        self.unit.update_all_spell_crit_chances();
        self.update_max_health(bonuses.health_base, bonuses.health_enchant);
        for power in 0..MAX_POWERS {
            let base = if power == POWER_MANA {
                bonuses.mana_base
            } else {
                0.0
            };
            let enchant = if power == POWER_MANA {
                bonuses.mana_enchant
            } else {
                0.0
            };
            self.update_max_power(power, base, enchant);
        }
        self.apply_weapon_state(&bonuses);
    }

    /// Max health: base-plus-create times base pct (1, no aura
    /// source), plus total value and the stamina bonus, all times
    /// total pct; `health_base` is the item-fed health base sum and
    /// `enchant_total` the recomputed enchant health sum (the C++
    /// `BASE_VALUE` arm, the same additive group here).
    fn update_max_health(&mut self, health_base: f32, enchant_total: f32) {
        let (total_value, total_pct) = self.unit.health_modifier_groups();
        #[allow(clippy::cast_precision_loss)]
        let value = (health_base
            + enchant_total
            + self.unit.create_health as f32
            + total_value
            + health_bonus_from_stamina(self.unit.stat(STAT_STAMINA)))
            * total_pct;
        // `std::max(1, int(value))`: float->int truncates.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let max = if value < 1.0 { 1 } else { value as u32 };
        self.unit.set_max_health(max);
    }

    /// Max power at zero-aura modifier defaults; `base_value` is
    /// the item-fed base (only mana has an item source in 1.12
    /// stats) and `enchant_total` the recomputed enchant mana sum
    /// (0 for non-mana powers).
    fn update_max_power(&mut self, power: usize, base_value: f32, enchant_total: f32) {
        let create = self.unit.create_power(power);
        let bonus = if power == POWER_MANA && create > 0 {
            mana_bonus_from_intellect(self.unit.stat(STAT_INTELLECT))
        } else {
            0.0
        };
        let (total_value, total_pct) = self.unit.power_modifier_groups(power);
        #[allow(clippy::cast_precision_loss)]
        let value = (base_value + enchant_total + create as f32 + total_value + bonus) * total_pct;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let max = value as u32;
        self.unit.set_max_power(power, max);
    }

    /// Aura-182 intellect armor term: live intellect times
    /// each NORMAL-masked `MOD_RESISTANCE_OF_STAT_PERCENT`
    /// amount in hundredths, recomputed at every refresh
    /// (C++ `Player::UpdateArmor`, `StatSystem.cpp:131-139`;
    /// the oracle's `misc == NORMAL` trigger guard plus
    /// error log, `SpellAuras.cpp:4654-4660`, collapses to
    /// the sum loop's `& NORMAL` gate here because the
    /// recompute has no per-apply trigger). Players only:
    /// the oracle handler returns early for non-players
    /// (`:4651`), and this write is the player write.
    fn resist_of_stat_armor(&self) -> f32 {
        const NORMAL_MASK: i32 = 1; // `SPELL_SCHOOL_MASK_NORMAL`
        let intellect = self.unit.stat(STAT_INTELLECT);
        let mut term = 0.0f32;
        for holder in &self.unit.auras {
            for eff in holder.effects.iter().flatten() {
                if eff.aura_type == aura_type::MOD_RESISTANCE_OF_STAT_PERCENT
                    && eff.misc_value & NORMAL_MASK != 0
                {
                    #[allow(clippy::cast_precision_loss)]
                    let pct = eff.amount as f32 * 0.01;
                    term += intellect * pct;
                }
            }
        }
        term
    }

    /// The derived-stat writes from the accumulated item bonuses
    /// composed with the aura stat registers: stat totals, armor,
    /// and resistances (holy is written 0). Enchant terms compose
    /// at the TOTAL position, never in the item bases. The display
    /// halves are seeded from the item split plus the enchant
    /// split at load (`seed_pos_neg`); aura handlers adjust them
    /// incrementally afterwards, and the equip refresh maintains
    /// the enchant split by delta. The resist display halves are
    /// zeroed at load in the same gate (mirrors
    /// `InitStatsForLevel`, `Player.cpp:3382-3389`).
    fn apply_stat_bonuses(&mut self, bonuses: &EquippedBonuses, seed_pos_neg: bool) {
        for i in 0..MAX_STATS {
            let total = self.unit.total_stat_value_extra(
                i,
                bonuses.stat_base[i],
                bonuses.stat_enchant_total[i],
            );
            #[allow(clippy::cast_possible_truncation)]
            // Precision loss is inherent to the truncation
            self.unit.set_stat(i, total as i32);
        }
        if seed_pos_neg {
            let v = self.unit.world.object.values_mut();
            for i in 0..MAX_STATS {
                #[allow(clippy::cast_possible_truncation)]
                let idx = i as u16;
                v.set_f32(
                    offsets::PLAYER_FIELD_POSSTAT0 + idx,
                    bonuses.pos_stat[i] + bonuses.pos_enchant[i],
                );
                v.set_f32(
                    offsets::PLAYER_FIELD_NEGSTAT0 + idx,
                    bonuses.neg_stat[i] + bonuses.neg_enchant[i],
                );
            }
            for school in 0..MAX_SPELL_SCHOOL {
                #[allow(clippy::cast_possible_truncation)]
                let idx = school as u16;
                v.set_f32(offsets::PLAYER_FIELD_RESISTANCEBUFFMODSPOSITIVE + idx, 0.0);
                v.set_f32(offsets::PLAYER_FIELD_RESISTANCEBUFFMODSNEGATIVE + idx, 0.0);
            }
        }
        #[allow(clippy::cast_possible_truncation)] // Precision loss is inherent to the truncation
        let armor = (bonuses.armor_base
            + bonuses.armor_enchant
            + self.unit.stat(STAT_AGILITY) * 2.0
            + self.resist_of_stat_armor()) as i32;
        self.unit.set_armor(armor);
        for school in 1..MAX_SPELL_SCHOOL {
            #[allow(clippy::cast_possible_truncation)]
            // Precision loss is inherent to the truncation
            let value = if school == 1 {
                0
            } else {
                (bonuses.resist_base[school] + bonuses.resist_enchant[school]) as i32
            };
            self.unit.set_resistance(school, value);
        }
        self.shield_block_flat = bonuses.block_flat;
        self.has_offhand_weapon = bonuses.has_offhand_weapon;
    }

    /// Weapon base ranges + attack times, then attack-power/damage
    /// for both arms (offhand only with the dual-wield latch
    /// and an offhand weapon, `CanDualWield() &&
    /// HaveOffhandWeapon()`, `StatSystem.cpp:345-347`).
    fn apply_weapon_state(&mut self, bonuses: &EquippedBonuses) {
        self.unit.base_weapon_damage = bonuses.weapon_damage;
        self.unit.weapon_damage_school = bonuses.weapon_damage_school;
        self.unit.weapon_damage_count = bonuses.weapon_damage_count;
        self.unit.damage_enchant_total = bonuses.weapon_damage_enchant;
        self.unit.has_usable_offhand = bonuses.has_offhand_weapon;
        {
            // Attack time: raw delay × attack-speed pct.
            let pct = self.unit.mod_attack_speed_pct;
            let v = self.unit.world.object.values_mut();
            v.set_f32(
                offsets::UNIT_FIELD_BASEATTACKTIME,
                bonuses.attack_time_ms[0] * pct[0],
            );
            v.set_f32(
                offsets::UNIT_FIELD_BASEATTACKTIME + 1,
                bonuses.attack_time_ms[1] * pct[1],
            );
            v.set_f32(
                offsets::UNIT_FIELD_RANGEDATTACKTIME,
                bonuses.attack_time_ms[2] * pct[2],
            );
        }
        let predatory_mult = self.unit.predatory_strikes_mult;
        let melee_ap = self.unit.attack_power_from_stats(false, predatory_mult);
        let ranged_ap = self.unit.attack_power_from_stats(true, predatory_mult);
        self.unit.base_attack_power = melee_ap;
        {
            let v = self.unit.world.object.values_mut();
            #[allow(clippy::cast_possible_truncation)]
            // Precision loss is inherent to the truncation
            v.set_i32(offsets::UNIT_FIELD_ATTACK_POWER, melee_ap as i32);
            #[allow(clippy::cast_possible_truncation)]
            // Precision loss is inherent to the truncation
            v.set_i32(offsets::UNIT_FIELD_RANGED_ATTACK_POWER, ranged_ap as i32);
        }
        let (min_d, max_d) = self.unit.calculate_min_max_damage(0);
        let (rmin_d, rmax_d) = self.unit.calculate_min_max_damage(2);
        let dual_wield = self.can_dual_wield;
        let offhand = if dual_wield && bonuses.has_offhand_weapon {
            Some(self.unit.calculate_min_max_damage(1))
        } else {
            None
        };
        let v = self.unit.world.object.values_mut();
        v.set_f32(offsets::UNIT_FIELD_MINDAMAGE, min_d);
        v.set_f32(offsets::UNIT_FIELD_MAXDAMAGE, max_d);
        v.set_f32(offsets::UNIT_FIELD_MINRANGEDDAMAGE, rmin_d);
        v.set_f32(offsets::UNIT_FIELD_MAXRANGEDDAMAGE, rmax_d);
        if let Some((omin_d, omax_d)) = offhand {
            v.set_f32(offsets::UNIT_FIELD_MINOFFHANDDAMAGE, omin_d);
            v.set_f32(offsets::UNIT_FIELD_MAXOFFHANDDAMAGE, omax_d);
        }
    }

    /// Saved health/powers clamped to max, plus the visible
    /// equipment projection.
    fn restore_health_powers(&mut self, load: &CharacterLoad) {
        let row = &load.row;
        let max_health = self.unit.max_health();
        self.unit.set_health(row.health.min(max_health));
        let saved = [row.power1, row.power2, row.power3, row.power4, row.power5];
        for (power, value) in saved.into_iter().enumerate() {
            let max = self.unit.max_power(power);
            self.unit.set_power(power, value.min(max));
        }
        self.project_visible_equipment(load);
    }

    /// Rest-bonus value rules plus the rest-state byte side effect
    /// (>10 rested, <=1 normal, unchanged in between).
    pub fn apply_rest_bonus(&mut self, value: f32, max_level: u32) {
        let next_xp = self
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::PLAYER_NEXT_LEVEL_XP);
        self.rest_bonus = capped_rest_bonus(value, next_xp, self.unit.level(), max_level);
        let v = self.unit.world.object.values_mut();
        if self.rest_bonus > 10.0 {
            v.set_byte(offsets::PLAYER_BYTES_2, 3, REST_STATE_RESTED);
        } else if self.rest_bonus <= 1.0 {
            v.set_byte(offsets::PLAYER_BYTES_2, 3, REST_STATE_NORMAL);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        v.set_u32(
            offsets::PLAYER_REST_STATE_EXPERIENCE,
            self.rest_bonus as u32,
        );
    }

    /// Consumes up to `xp` rested points (the total gain caps at
    /// 200%).
    fn xp_rest_bonus(&mut self, xp: u32, max_level: u32) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rested = (self.rest_bonus as u32).min(xp);
        #[allow(clippy::cast_precision_loss)]
        self.apply_rest_bonus(self.rest_bonus - rested as f32, max_level);
        rested
    }

    /// Explored-zone bit test (out-of-range flags read as explored
    /// so callers skip them).
    #[must_use]
    pub fn has_explored_flag(&self, area_flag: u16) -> bool {
        let offset = u32::from(area_flag) / 32;
        if offset >= EXPLORED_ZONES_SIZE {
            return true;
        }
        let word = self
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::PLAYER_EXPLORED_ZONES_1 + offset as u16);
        word & (1u32 << (u32::from(area_flag) % 32)) != 0
    }

    /// Sets the explored bit for `area_flag`.
    pub fn set_explored_flag(&mut self, area_flag: u16) {
        let offset = u32::from(area_flag) / 32;
        if offset >= EXPLORED_ZONES_SIZE {
            return;
        }
        let index = offsets::PLAYER_EXPLORED_ZONES_1 + offset as u16;
        let values = self.unit.world.object.values_mut();
        let word = values.get_u32(index);
        values.set_u32(index, word | (1u32 << (u32::from(area_flag) % 32)));
    }

    /// Awards XP, returning what the session must be told
    /// (log-gain amounts, then one [`LevelUpInfo`] per level
    /// gained, in send order); `None` when awarding is suppressed.
    /// `is_kill` marks kill XP (rest bonus applies to kill XP
    /// only). The personal XP rate stays at its −1 default (the
    /// multiply is a no-op), and trial restrictions are
    /// session-side and unmodeled.
    pub fn give_xp(
        &mut self,
        mut xp: u32,
        is_kill: bool,
        infos: &PlayerInfos,
        items: Option<&ItemPrototypes>,
        skills: Option<&SkillDbc>,
    ) -> Option<XpGainOutcome> {
        {
            let flags = self
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::PLAYER_FLAGS);
            // SUPPORTED_CLIENT_BUILD 5875 > 1.7.1.
            if flags & PLAYER_FLAGS_NO_PLAY_TIME != 0 {
                return None;
            }
            if flags & PLAYER_FLAGS_PARTIAL_PLAY_TIME != 0 {
                xp /= 2;
            }
        }
        if xp < 1 || !self.unit.is_alive() {
            return None;
        }
        let max_level = infos.max_player_level();
        let mut level = self.unit.level();
        if level >= max_level {
            return None;
        }
        let rest_xp = if is_kill {
            self.xp_rest_bonus(xp, max_level)
        } else {
            0
        };
        let (mut new_xp, mut next_lvl_xp) = {
            let v = self.unit.world.object.values();
            (
                v.get_u32(offsets::PLAYER_XP) + xp + rest_xp,
                v.get_u32(offsets::PLAYER_NEXT_LEVEL_XP),
            )
        };
        let mut level_ups = Vec::new();
        // A zero threshold means an empty xp table; real data never
        // does this.
        while next_lvl_xp > 0 && new_xp >= next_lvl_xp && level < max_level {
            new_xp -= next_lvl_xp;
            level_ups.push(self.give_level(level + 1, infos, items, skills));
            level = self.unit.level();
            next_lvl_xp = self
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::PLAYER_NEXT_LEVEL_XP);
        }
        self.unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::PLAYER_XP, new_xp);
        Some(XpGainOutcome {
            given_xp: xp,
            rest_xp,
            level_ups,
        })
    }

    /// Level-up minus logging/GM-alert and battleground-queue sides
    /// (handled outside this crate) and the pet level sync (the
    /// map runs it per level-up; this crate has no pet runtime).
    /// The caller owns `PLAYER_XP`. Talent points:
    /// free = talent points for the level − used, floored at 0.
    /// The over-used forced-reset arm needs map spell removal;
    /// level-up can never trigger it.
    fn give_level(
        &mut self,
        level: u32,
        infos: &PlayerInfos,
        items: Option<&ItemPrototypes>,
        skills: Option<&SkillDbc>,
    ) -> LevelUpInfo {
        let race = u32::from(self.unit.race());
        let class = u32::from(self.unit.class());
        let level_info = infos.level_info(race, class, level);
        let class_info = infos.class_level_info(class, level);
        // Deltas against the create baseline, computed before it is
        // re-based (the packet goes out before the new level applies).
        let create_stamina = self.unit.create_stats[STAT_STAMINA];
        let create_intellect = self.unit.create_stats[STAT_INTELLECT];
        #[allow(clippy::cast_possible_wrap)]
        let health_gain = match (level_info, class_info) {
            (Some(info), Some(class)) => {
                (i32::from(class.basehealth) - self.unit.create_health as i32)
                    + (health_bonus_from_stamina(f32::from(info.stats[STAT_STAMINA]))
                        - health_bonus_from_stamina(create_stamina)) as i32
            }
            _ => 0,
        };
        #[allow(clippy::cast_possible_wrap)]
        let mana_gain = match (level_info, class_info) {
            (Some(info), Some(class)) => {
                (i32::from(class.basemana) - self.unit.create_mana as i32)
                    + (mana_bonus_from_intellect(f32::from(info.stats[STAT_INTELLECT]))
                        - mana_bonus_from_intellect(create_intellect)) as i32
            }
            _ => 0,
        };
        let mut stat_gains = [0i32; MAX_STATS];
        if let Some(info) = level_info {
            for (i, gain) in stat_gains.iter_mut().enumerate() {
                #[allow(clippy::cast_possible_truncation)]
                {
                    *gain = i32::from(info.stats[i]) - self.unit.create_stats[i] as i32;
                }
            }
        }
        {
            let v = self.unit.world.object.values_mut();
            v.set_u32(offsets::PLAYER_NEXT_LEVEL_XP, infos.xp_for_level(level));
            v.set_u32(offsets::UNIT_FIELD_LEVEL, level);
            let points = talent_points_for_level(level).saturating_sub(self.used_talent_count);
            v.set_u32(offsets::PLAYER_CHARACTER_POINTS1, points);
        }
        self.played_time_level = 0;
        self.update_skills_for_level(skills);
        if let Some(info) = level_info {
            for i in 0..MAX_STATS {
                self.unit.create_stats[i] = f32::from(info.stats[i]);
            }
        }
        if let Some(class) = class_info {
            self.unit.create_health = u32::from(class.basehealth);
            self.unit.create_mana = u32::from(class.basemana);
        }
        let class = self.unit.class();
        let bonuses = equipped_bonuses_from_rows(&self.deferred.inventory, items, class);
        self.equipped = bonuses;
        self.recompute_derived_stats(&bonuses, false);
        LevelUpInfo {
            level,
            #[allow(clippy::cast_sign_loss)]
            health_gain: health_gain as u32,
            mana_gain: if self.unit.power_type() == POWER_MANA as u8 {
                #[allow(clippy::cast_sign_loss)]
                {
                    mana_gain as u32
                }
            } else {
                0
            },
            stat_gains,
        }
    }

    /// Skill-for-level update over the retained skill rows:
    /// level-range skills get the new `level * 5` max (always-max
    /// race/class skills also gain the value; the always-max
    /// config is at its false default), then the fields are
    /// re-projected.
    fn update_skills_for_level(&mut self, skills: Option<&SkillDbc>) {
        if let Some(dbc) = skills {
            let race = u32::from(self.unit.race());
            let class = u32::from(self.unit.class());
            let max_skill = self.unit.level() * 5;
            for row in &mut self.deferred.skills {
                let Some(category) = dbc.category(row.skill) else {
                    continue;
                };
                let Some(rc) = dbc.race_class_info(row.skill, race, class) else {
                    continue;
                };
                if dbc.range_type(category, rc) != SkillRange::Level || row.max == 1 {
                    continue;
                }
                if rc.flags & SKILL_FLAG_ALWAYS_MAX_VALUE != 0 {
                    row.value = max_skill;
                    row.max = max_skill;
                } else if row.max != MAX_SKILL_VALUE {
                    row.max = max_skill;
                }
            }
        }
        self.write_skill_fields(skills);
        // Level skill-max arm (`UpdateSkillsToMaxSkillsForLevel`,
        // `Player.cpp:5630`): the deltas read the new rows.
        self.update_combat_percentages(self.produced_pct_totals());
    }

    /// Offline rest accrual: the stored bonus plus rest for the
    /// logout elapsed, applied only when time actually passed.
    fn apply_offline_rest(&mut self, inputs: &MaterializeInputs<'_>) {
        // Accrual only runs when time actually passed.
        if inputs.now_unix <= self.logout_time {
            return;
        }
        let time_diff = inputs.now_unix - self.logout_time;
        let next_xp = self
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::PLAYER_NEXT_LEVEL_XP);
        let in_rest_place = self.character_flags & CHARACTER_FLAG_RESTING != 0;
        let gain =
            compute_rest_with_rates(time_diff, next_xp, true, in_rest_place, inputs.rest_rates);
        let bonus = self.rest_bonus + gain;
        self.apply_rest_bonus(bonus, inputs.infos.max_player_level());
    }

    /// Rest-type flag + inn bookkeeping. `now_ms` is the caller's
    /// map clock.
    pub fn set_rest_type(&mut self, rest_type: RestType, area_trigger_id: u32, now_ms: u64) {
        self.rest_type = rest_type;
        let v = self.unit.world.object.values_mut();
        if rest_type == RestType::No {
            v.remove_flag(offsets::PLAYER_FLAGS, PLAYER_FLAGS_RESTING);
            self.inn_trigger_id = 0;
            self.inn_enter_ms = None;
        } else {
            v.set_flag(offsets::PLAYER_FLAGS, PLAYER_FLAGS_RESTING);
            self.inn_trigger_id = area_trigger_id;
            self.inn_enter_ms = Some(now_ms);
        }
    }

    /// Load-time quest timer conversion plus the post-inventory
    /// item-recount pass: deliver-item objectives are recounted
    /// from live inventory and those quests marked changed
    /// unconditionally, so the next save rewrites them (timer
    /// included). Quests with no template are skipped.
    fn convert_quest_timers(&mut self, inputs: &MaterializeInputs<'_>) {
        let Some(templates) = inputs.quest_templates else {
            return;
        };
        let now = inputs.now_unix;
        // Item counts over every inventory row (equipped, bags, bank).
        let mut counts: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
        for inv in &self.deferred.inventory {
            *counts.entry(inv.item.item_id).or_default() += inv.item.count;
        }
        for row in &mut self.deferred.quest_status {
            let Some(tmpl) = templates.get(row.quest) else {
                continue;
            };
            let timed_active = tmpl.limit_time != 0 && row.rewarded == 0 && row.status != 0;
            let remaining_ms_at_load = if timed_active {
                if row.timer <= now {
                    1
                } else {
                    // Truncates through u32 seconds × 1000 ms.
                    #[allow(clippy::cast_possible_truncation)]
                    {
                        ((row.timer - now) as u32).wrapping_mul(1000)
                    }
                }
            } else {
                0
            };
            self.quest_timers.insert(
                row.quest,
                QuestTimerState {
                    remaining_ms_at_load,
                    timed_active,
                },
            );
            if tmpl.is_deliver() {
                let mut marked = false;
                for idx in 0..4 {
                    let req_id = tmpl.req_item_ids[idx];
                    let mut req_count = tmpl.req_item_counts[idx];
                    // Quest load zeroes the count when the item
                    // prototype does not exist.
                    if req_id != 0
                        && inputs
                            .item_prototypes
                            .is_some_and(|protos| protos.get(req_id).is_none())
                    {
                        req_count = 0;
                    }
                    if req_count != 0 {
                        let cur = counts.get(&req_id).copied().unwrap_or(0);
                        row.item_count[idx] = cur.min(req_count);
                        marked = true;
                    }
                }
                if marked {
                    self.quest_load_changed.insert(row.quest);
                }
            }
        }
        self.rebuild_quest_log(templates);
    }

    /// Quest status over the runtime rows (NONE when absent).
    #[must_use]
    pub fn quest_status(&self, quest_id: u32) -> i32 {
        self.deferred
            .quest_status
            .iter()
            .find(|r| r.quest == quest_id)
            .map_or(0, |r| r.status)
    }

    #[must_use]
    pub fn quest_row(&self, quest_id: u32) -> Option<&QuestStatusRow> {
        self.deferred
            .quest_status
            .iter()
            .find(|r| r.quest == quest_id)
    }

    /// Mutable row, inserting the default (status NONE, zeroed
    /// counters) when absent.
    ///
    /// # Panics
    ///
    /// Never in practice: the index comes from a
    /// `position` scan (or push) on this same vec.
    pub fn quest_row_or_insert(&mut self, quest_id: u32) -> &mut QuestStatusRow {
        let pos = if let Some(pos) = self
            .deferred
            .quest_status
            .iter()
            .position(|r| r.quest == quest_id)
        {
            pos
        } else {
            self.deferred.quest_status.push(QuestStatusRow {
                quest: quest_id,
                status: 0,
                rewarded: 0,
                explored: 0,
                timer: 0,
                mob_count: [0; 4],
                item_count: [0; 4],
                reward_choice: 0,
            });
            self.deferred.quest_status.len() - 1
        };
        &mut self.deferred.quest_status[pos]
    }

    /// Sets quest status (row created on first touch).
    pub fn set_quest_status(&mut self, quest_id: u32, status: i32) {
        self.quest_row_or_insert(quest_id).status = status;
    }

    /// Scans the log fields for a quest's slot.
    #[must_use]
    pub fn find_quest_slot(&self, quest_id: u32) -> Option<u16> {
        let v = self.unit.world.object.values();
        (0..20u16).find(|&slot| {
            v.get_u32(offsets::PLAYER_QUEST_LOG_1_1 + slot * 3) == quest_id && quest_id != 0
        })
    }

    /// Writes a quest log slot (id + zeroed count/state + timer).
    pub fn set_quest_slot(&mut self, slot: u16, quest_id: u32, timer: u32) {
        let base = offsets::PLAYER_QUEST_LOG_1_1 + slot * 3;
        let v = self.unit.world.object.values_mut();
        v.set_u32(base, quest_id);
        v.set_u32(base + 1, 0);
        v.set_u32(base + 2, timer);
    }

    /// Writes a 6-bit packed objective counter.
    pub fn set_quest_slot_counter(&mut self, slot: u16, counter: u8, count: u8) {
        let field = offsets::PLAYER_QUEST_LOG_1_1 + slot * 3 + 1;
        let v = self.unit.world.object.values_mut();
        let mut val = v.get_u32(field);
        val &= !(0x3Fu32 << (counter * 6));
        val |= u32::from(count) << (counter * 6);
        v.set_u32(field, val);
    }

    /// Sets/clears a quest slot state flag (byte 3 of the count/state
    /// word).
    pub fn set_quest_slot_state(&mut self, slot: u16, state: u8, on: bool) {
        let field = offsets::PLAYER_QUEST_LOG_1_1 + slot * 3 + 1;
        let v = self.unit.world.object.values_mut();
        let mut bytes = v.get_u32(field).to_le_bytes();
        if on {
            bytes[3] |= state;
        } else {
            bytes[3] &= !state;
        }
        v.set_u32(field, u32::from_le_bytes(bytes));
    }

    /// Quest-log reconstruction: slots for INCOMPLETE/COMPLETE/FAILED
    /// rows that are unrewarded (or repeatable), counters and state
    /// flags from the rows, tail cleared.
    pub fn rebuild_quest_log(&mut self, templates: &QuestTemplates) {
        let rows: Vec<QuestStatusRow> = self.deferred.quest_status.clone();
        let mut slot = 0u16;
        for row in &rows {
            if slot >= 20 {
                break;
            }
            if !matches!(row.status, 1 | 3 | 5) {
                continue;
            }
            let repeatable = templates
                .get(row.quest)
                .is_some_and(QuestTemplate::is_repeatable);
            if row.rewarded != 0 && !repeatable {
                continue;
            }
            let timer_secs = self
                .quest_timers
                .get(&row.quest)
                .map_or(0, |t| t.remaining_ms_at_load / 1000);
            self.set_quest_slot(slot, row.quest, timer_secs);
            if row.explored != 0 || row.status == 1 {
                self.set_quest_slot_state(slot, 0x01, true);
            }
            if row.status == 5 {
                self.set_quest_slot_state(slot, 0x02, true);
            }
            for idx in 0..4u8 {
                let count = row.mob_count[idx as usize];
                if count != 0 {
                    #[allow(clippy::cast_possible_truncation)]
                    self.set_quest_slot_counter(slot, idx, count as u8);
                }
            }
            slot += 1;
        }
        for tail in slot..20u16 {
            self.set_quest_slot(tail, 0, 0);
        }
    }

    /// Container guids of the bags in the four inventory bag slots
    /// (slots 19..23). Row `bag` values are container item guids;
    /// 0 marks a direct character slot.
    fn inventory_bag_guids(&self) -> Vec<u32> {
        self.deferred
            .inventory
            .iter()
            .filter(|inv| inv.bag == 0 && (19..23).contains(&inv.slot))
            .map(|inv| inv.item.item_guid)
            .collect()
    }

    /// Inventory count of an item (equipment, backpack, and keyring
    /// direct rows plus inventory-bag contents; bank rows and
    /// bank-bag contents excluded). Session grants and destroys keep
    /// `deferred.inventory` in lockstep with their DB-row writes.
    #[must_use]
    pub fn quest_item_count(&self, item_id: u32) -> u32 {
        let bags = self.inventory_bag_guids();
        self.deferred
            .inventory
            .iter()
            .filter(|inv| inv.item.item_id == item_id)
            .filter(|inv| {
                if inv.bag == 0 {
                    inv.slot < 39 || (81..97).contains(&inv.slot)
                } else {
                    bags.contains(&inv.bag)
                }
            })
            .map(|inv| inv.item.count)
            .sum()
    }

    /// Destroy-candidate stacks for an item, in walk order (backpack
    /// direct rows, keyring direct rows, then each inventory bag's
    /// contents in slot order), as (item guid, stack count) pairs.
    /// Equipped and bank rows are skipped.
    #[must_use]
    pub fn quest_destroy_candidates(&self, item_id: u32) -> Vec<(u32, u32)> {
        let direct = |range: std::ops::Range<u8>| -> Vec<(u32, u32)> {
            let mut rows: Vec<(u8, u32, u32)> = self
                .deferred
                .inventory
                .iter()
                .filter(|inv| {
                    inv.bag == 0 && inv.item.item_id == item_id && range.contains(&inv.slot)
                })
                .map(|inv| (inv.slot, inv.item.item_guid, inv.item.count))
                .collect();
            rows.sort_by_key(|row| row.0);
            rows.into_iter()
                .map(|(_, guid, count)| (guid, count))
                .collect()
        };
        let mut out = direct(23..39);
        out.extend(direct(81..97));
        let mut bag_slots: Vec<(u8, u32)> = self
            .deferred
            .inventory
            .iter()
            .filter(|inv| inv.bag == 0 && (19..23).contains(&inv.slot))
            .map(|inv| (inv.slot, inv.item.item_guid))
            .collect();
        bag_slots.sort_by_key(|row| row.0);
        for (_, bag_guid) in bag_slots {
            let mut rows: Vec<(u8, u32, u32)> = self
                .deferred
                .inventory
                .iter()
                .filter(|inv| inv.bag == bag_guid && inv.item.item_id == item_id)
                .map(|inv| (inv.slot, inv.item.item_guid, inv.item.count))
                .collect();
            rows.sort_by_key(|row| row.0);
            out.extend(rows.into_iter().map(|(_, guid, count)| (guid, count)));
        }
        out
    }

    /// Destroys up to `count` across the candidate stacks in walk
    /// order, mutating both the live (`deferred`) and as-saved
    /// (`saved`) rows in lockstep. Returns the (item guid, new
    /// count) pairs the caller persists (0 deletes the row).
    pub fn destroy_item_count(&mut self, item_id: u32, mut count: u32) -> Vec<(u32, u32)> {
        let mut changes = Vec::new();
        for (item_guid, stack) in self.quest_destroy_candidates(item_id) {
            if count == 0 {
                break;
            }
            let take = stack.min(count);
            changes.push((item_guid, stack - take));
            count -= take;
        }
        for (item_guid, new_count) in &changes {
            for rows in [&mut self.deferred.inventory, &mut self.saved.inventory] {
                if let Some(inv) = rows.iter_mut().find(|inv| inv.item.item_guid == *item_guid) {
                    inv.item.count = *new_count;
                }
            }
        }
        self.deferred.inventory.retain(|inv| inv.item.count != 0);
        self.saved.inventory.retain(|inv| inv.item.count != 0);
        changes
    }

    /// For each incomplete DELIVER quest in log-slot order whose
    /// item objectives include `item_id`, increments the first
    /// matching objective (capped at the required count), then runs
    /// the completion transition. Callers invoke this after the
    /// gained item is present in the live inventory (counts here are
    /// row increments while completion recounts from inventory, so
    /// post-store is the equivalent point).
    pub fn item_added_quest_check(
        &mut self,
        item_id: u32,
        count: u32,
        templates: &QuestTemplates,
    ) -> Vec<QuestItemAddedUpdate> {
        if count == 0 || item_id == 0 {
            return Vec::new();
        }
        let mut quest_ids: Vec<u32> = Vec::new();
        for slot in 0..20u16 {
            let quest_id = self
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::PLAYER_QUEST_LOG_1_1 + slot * 3);
            if quest_id != 0 && !quest_ids.contains(&quest_id) {
                quest_ids.push(quest_id);
            }
        }

        let mut updates = Vec::new();
        for quest_id in quest_ids {
            let Some(q) = templates.get(quest_id) else {
                continue;
            };
            if !q.is_deliver() || self.quest_status(quest_id) != 3 {
                continue;
            }
            for idx in 0..4 {
                if q.req_item_ids[idx] != item_id {
                    continue;
                }
                let req_count = q.req_item_counts[idx];
                let (old_count, new_count) = {
                    let Some(row) = self
                        .deferred
                        .quest_status
                        .iter_mut()
                        .find(|r| r.quest == quest_id)
                    else {
                        break;
                    };
                    let old_count = row.item_count[idx];
                    let new_count = old_count.saturating_add(count).min(req_count);
                    row.item_count[idx] = new_count;
                    (old_count, new_count)
                };
                let completed = self.can_complete_quest(q) && self.complete_quest(quest_id);
                if new_count > old_count || completed {
                    #[allow(clippy::cast_possible_truncation)]
                    updates.push(QuestItemAddedUpdate {
                        quest_id,
                        item_id,
                        objective_index: idx as u8,
                        old_count,
                        new_count,
                        notify: new_count > old_count && item_id != q.src_item_id,
                        completed,
                    });
                }
                break;
            }
        }
        updates
    }

    /// `ItemRemovedQuestCheck` (`Player.cpp:13855`): for each
    /// incomplete DELIVER quest in log-slot order whose
    /// item objectives include `item_id`, drops the first
    /// matching objective by `count` (recounted from live
    /// inventory, bank excluded, when the row already
    /// covers the requirement; clamped at the required
    /// count, saturating at zero). A quest that no longer
    /// covers its requirement is un-completed
    /// (`IncompleteQuest`, `Player.cpp:12936`: status back
    /// to INCOMPLETE plus the log-slot COMPLETE flag
    /// cleared). No client packet is emitted (the oracle
    /// sends none on this path). The oracle `QUEST_NEW` /
    /// `QUEST_CHANGED` row-state mark has no counterpart:
    /// quest rows persist through the save diff. The
    /// `UpdateForQuestWorldObjects` gameobject-activation
    /// refresh is unmodeled (same subset as the added arm).
    /// Callers invoke this after the removed count is out
    /// of the counted inventory on the split path (oracle
    /// `ItemHandler.cpp:634-635`: `SetCount` then the
    /// hook) and before detaching the row on the full path
    /// (oracle `:646-647`: hook then `RemoveItem`), so the
    /// recount sees the oracle-equivalent inventory.
    pub fn item_removed_quest_check(
        &mut self,
        item_id: u32,
        count: u32,
        templates: &QuestTemplates,
    ) {
        if count == 0 || item_id == 0 {
            return;
        }
        let mut quest_ids: Vec<u32> = Vec::new();
        for slot in 0..20u16 {
            let quest_id = self
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::PLAYER_QUEST_LOG_1_1 + slot * 3);
            if quest_id != 0 && !quest_ids.contains(&quest_id) {
                quest_ids.push(quest_id);
            }
        }
        for quest_id in quest_ids {
            let Some(q) = templates.get(quest_id) else {
                continue;
            };
            if !q.is_deliver() {
                continue;
            }
            for idx in 0..4 {
                if q.req_item_ids[idx] != item_id {
                    continue;
                }
                let req_count = q.req_item_counts[idx];
                let cur = self
                    .quest_row(quest_id)
                    .map_or(0, |row| row.item_count[idx]);
                // With non-quest items, the row can hold
                // more than the requirement: recount live.
                let cur = if cur >= req_count {
                    self.quest_item_count(item_id)
                } else {
                    cur
                };
                let new_count = cur.saturating_sub(count).min(req_count);
                if new_count != req_count {
                    if let Some(cell) = self.quest_row_or_insert(quest_id).item_count.get_mut(idx) {
                        *cell = new_count;
                    }
                    // `IncompleteQuest`: INCOMPLETE (3) plus
                    // the slot COMPLETE flag cleared.
                    self.set_quest_status(quest_id, 3);
                    if let Some(slot) = self.find_quest_slot(quest_id) {
                        self.set_quest_slot_state(slot, 0x01, false);
                    }
                }
                break;
            }
        }
    }

    /// Recounts the item objectives from inventory, capped at the
    /// required counts, for DELIVER quests.
    pub fn adjust_quest_item_counts(&mut self, q: &QuestTemplate) {
        if !q.is_deliver() {
            return;
        }
        let counts: [u32; 4] = core::array::from_fn(|i| {
            if q.req_item_ids[i] == 0 {
                0
            } else {
                self.quest_item_count(q.req_item_ids[i])
                    .min(q.req_item_counts[i])
            }
        });
        if let Some(row) = self
            .deferred
            .quest_status
            .iter_mut()
            .find(|r| r.quest == q.entry)
        {
            row.item_count = counts;
        }
    }

    /// Quest-completion verdict (auto-complete included). Item
    /// objectives are recounted first. Timed-quest elapsed state and
    /// reputation objectives read directly; live timer ticking is
    /// unmodeled, so an armed timer never blocks.
    pub fn can_complete_quest(&mut self, q: &QuestTemplate) -> bool {
        let Some(mut row) = self.quest_row(q.entry).cloned() else {
            return false;
        };
        if row.status != 3 {
            return false;
        }
        if q.is_deliver() {
            self.adjust_quest_item_counts(q);
            if let Some(updated) = self.quest_row(q.entry) {
                row = updated.clone();
            }
        }
        if q.method == 0 {
            return true;
        }
        for i in 0..4 {
            if q.req_creature_or_go_ids[i] != 0 && row.mob_count[i] < q.req_creature_or_go_counts[i]
            {
                return false;
            }
            if q.req_item_ids[i] != 0 && row.item_count[i] < q.req_item_counts[i] {
                return false;
            }
            if q.req_source_ids[i] != 0
                && self.quest_item_count(q.req_source_ids[i]) < q.req_source_counts[i]
            {
                return false;
            }
        }
        if q.rep_objective_faction != 0 {
            let standing = self
                .deferred
                .reputation
                .iter()
                .find(|r| r.faction == q.rep_objective_faction)
                .map_or(0, |r| r.standing);
            if q.rep_objective_value > 0 && standing < q.rep_objective_value {
                return false;
            }
            if q.rep_objective_value < 0 && standing > q.rep_objective_value {
                return false;
            }
        }
        if q.special_flags & 0x002 != 0 && row.explored == 0 {
            return false;
        }
        true
    }

    /// Marks a quest COMPLETE plus the log-slot state flag. Returns
    /// true on transition (the caller sends
    /// `SMSG_QUESTUPDATE_COMPLETE`).
    pub fn complete_quest(&mut self, quest_id: u32) -> bool {
        let Some(row) = self.quest_row(quest_id) else {
            return false;
        };
        if row.status != 3 {
            return false;
        }
        self.set_quest_status(quest_id, 1);
        if let Some(slot) = self.find_quest_slot(quest_id) {
            self.set_quest_slot_state(slot, 0x01, true);
        }
        true
    }

    /// Visible half for bag-0 equipment: inv-slot GUIDs +
    /// visible-item words. Item objects and stat bonuses are
    /// deferred; suffix factor writes 0 (loot-table recompute lives
    /// outside this crate).
    fn project_visible_equipment(&mut self, _load: &CharacterLoad) {
        self.refresh_visible_equipment();
    }

    /// Full inv-slot + visible-item recompute from the live rows
    /// (aggregate form): bag-0 rows write their slot GUID
    /// (equipment, bags, backpack, bank, keyring — slots 0..97),
    /// empty slots clear; equipment rows also write the
    /// visible-item words.
    pub fn refresh_visible_equipment(&mut self) {
        const PLAYER_SLOT_END: u8 = 97; // KEYRING_SLOT_END
        for slot in 0..PLAYER_SLOT_END {
            let inv = self
                .deferred
                .inventory
                .iter()
                .find(|r| r.bag == 0 && r.slot == slot);
            let slot16 = u16::from(slot);
            let v = self.unit.world.object.values_mut();
            if let Some(inv) = inv {
                let item = &inv.item;
                v.set_guid(
                    offsets::PLAYER_FIELD_INV_SLOT_HEAD + slot16 * 2,
                    ObjectGuid::new(HighGuid::ITEM, item.item_guid),
                );
                if slot < EQUIPMENT_SLOT_END {
                    let base = offsets::PLAYER_VISIBLE_ITEM_1_0 + slot16 * MAX_VISIBLE_ITEM_OFFSET;
                    let creator = if item.creator_guid != 0 {
                        ObjectGuid::new(HighGuid::PLAYER, item.creator_guid)
                    } else {
                        ObjectGuid::default()
                    };
                    v.set_guid(
                        offsets::PLAYER_VISIBLE_ITEM_1_CREATOR + slot16 * MAX_VISIBLE_ITEM_OFFSET,
                        creator,
                    );
                    v.set_u32(base, item.item_id);
                    for (i, enchant) in parse_enchant_ids(&item.enchantments)
                        .into_iter()
                        .enumerate()
                    {
                        v.set_u32(base + 1 + i as u16, enchant);
                    }
                    v.set_i16(
                        offsets::PLAYER_VISIBLE_ITEM_1_PROPERTIES
                            + slot16 * MAX_VISIBLE_ITEM_OFFSET,
                        0,
                        item.random_property_id,
                    );
                    v.set_u32(
                        offsets::PLAYER_VISIBLE_ITEM_1_PROPERTIES
                            + 1
                            + slot16 * MAX_VISIBLE_ITEM_OFFSET,
                        0,
                    );
                }
            } else {
                v.set_guid(
                    offsets::PLAYER_FIELD_INV_SLOT_HEAD + slot16 * 2,
                    ObjectGuid::EMPTY,
                );
                if slot < EQUIPMENT_SLOT_END {
                    let base = offsets::PLAYER_VISIBLE_ITEM_1_0 + slot16 * MAX_VISIBLE_ITEM_OFFSET;
                    for i in 0..MAX_VISIBLE_ITEM_OFFSET {
                        v.set_u32(base + i, 0);
                    }
                }
            }
        }
    }
}

/// Enchantment ids from the `item_instance.enchantments`
/// text: 7 slots × (id, duration, charges); missing words
/// read 0.
fn parse_enchant_ids(data: &str) -> [u32; MAX_INSPECTED_ENCHANTMENT_SLOT] {
    let words: Vec<&str> = data.split_whitespace().collect();
    let mut out = [0u32; MAX_INSPECTED_ENCHANTMENT_SLOT];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = words
            .get(i * ENCHANTMENT_WORDS_PER_SLOT)
            .and_then(|w| w.parse::<u32>().ok())
            .unwrap_or(0);
    }
    out
}

/// All-slot enchantment ids from the `item_instance.enchantments`
/// text (the [`parse_enchant_ids`] shape over every slot): the
/// stat path reads all 7 (C++ `ApplyEnchantment(item, apply)`
/// loops `0..MAX_ENCHANTMENT_SLOT`, `Player.cpp:11665-11669`),
/// including the random-property slots the visual arm skips.
fn parse_all_enchant_ids(data: &str) -> [u32; MAX_ENCHANTMENT_SLOT] {
    let words: Vec<&str> = data.split_whitespace().collect();
    let mut out = [0u32; MAX_ENCHANTMENT_SLOT];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = words
            .get(i * ENCHANTMENT_WORDS_PER_SLOT)
            .and_then(|w| w.parse::<u32>().ok())
            .unwrap_or(0);
    }
    out
}

// Batch-5a red leg (JEF-453 DRV-30 ARMA, coordinator-written,
// #[ignore]d for fixer adoption). `give_level` is crate-private, so
// the leg lives here rather than in the integration tests.
#[cfg(test)]
mod probe_drv30_tests {
    use std::collections::HashMap;

    use mangos_db::character_load::{CharacterLoad, CharacterRow};
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
    };

    use super::*;
    use crate::unit::DeathState;

    fn infos() -> PlayerInfos {
        PlayerInfos::from_maps_for_tests(
            60,
            HashMap::from([(
                (2, 1),
                PlayerCreateInfo {
                    map_id: 1,
                    area_id: 14,
                    position_x: 0.0,
                    position_y: 0.0,
                    position_z: 0.0,
                    orientation: 0.0,
                    display_id_m: 51,
                    display_id_f: 52,
                },
            )]),
            HashMap::from([(
                1,
                (1..=60)
                    .map(|l| PlayerClassLevelInfo {
                        basehealth: 100 + l * 10,
                        basemana: 50 + l * 5,
                    })
                    .collect::<Vec<_>>(),
            )]),
            HashMap::from([(
                (2, 1),
                (1..=60)
                    .map(|l| PlayerLevelInfo { stats: [10 + l; 5] })
                    .collect::<Vec<_>>(),
            )]),
            vec![400; 61],
        )
    }

    fn load_at(level: u8) -> CharacterLoad {
        CharacterLoad {
            row: CharacterRow {
                guid: 2,
                account: 42,
                name: "Drv30".into(),
                race: 2,
                class: 1,
                gender: 0,
                level,
                xp: 350,
                money: 0,
                skin: 1,
                face: 2,
                hair_style: 3,
                hair_color: 4,
                facial_hair: 5,
                bank_bag_slots: 0,
                character_flags: 0,
                position_x: 0.0,
                position_y: 0.0,
                position_z: 0.0,
                map: 1,
                orientation: 0.0,
                known_taxi_mask: String::new(),
                played_time_total: 60,
                played_time_level: 60,
                rest_bonus: 0.0,
                logout_time: 1_800_000_000,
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
                health: 10,
                power1: 0,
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

    // EXC-DRV-30 ARMA: the level-up HP refill must not resurrect —
    // C++ gates current-HP refill on alive (`Player.cpp:3239-3240`)
    // while powers refill ungated.
    #[test]
    fn probe_drv30_level_up_skips_dead_refill() {
        let infos = infos();
        let inputs = MaterializeInputs {
            infos: &infos,
            race: None,
            power_type: 0,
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
        let mut player = Player::materialize(load_at(1), &inputs).expect("materialize");
        player.unit.death_state = DeathState::Dead;
        player.unit.set_health(0);
        assert!(!player.unit.is_alive(), "fixture must be dead");
        player.give_level(2, &infos, None, None);
        assert_eq!(
            player.unit.health(),
            0,
            "dead player must keep HP 0 across level-up"
        );
    }

    // EXC-DRV-30 ARMA negative control: the alive gate covers
    // current-HP only — powers refill ungated
    // (`Player.cpp:3241-3242`), even on a dead level-up.
    #[test]
    fn probe_drv30_dead_level_up_still_refills_powers() {
        let infos = infos();
        let inputs = MaterializeInputs {
            infos: &infos,
            race: None,
            power_type: 0,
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
        let mut player = Player::materialize(load_at(1), &inputs).expect("materialize");
        player.unit.death_state = DeathState::Dead;
        player.unit.set_health(0);
        player.unit.set_power(POWER_MANA, 0);
        player.unit.set_power(POWER_ENERGY, 0);
        assert!(!player.unit.is_alive(), "fixture must be dead");
        assert!(
            player.unit.max_power(POWER_MANA) > 0,
            "fixture must have nonzero max mana"
        );
        assert!(
            player.unit.max_power(POWER_ENERGY) > 0,
            "fixture must have nonzero max energy"
        );
        player.give_level(2, &infos, None, None);
        assert_eq!(
            player.unit.health(),
            0,
            "dead player must keep HP 0 across level-up"
        );
        assert_eq!(
            player.unit.power(POWER_MANA),
            player.unit.max_power(POWER_MANA),
            "dead level-up must still refill mana to max"
        );
        assert_eq!(
            player.unit.power(POWER_ENERGY),
            player.unit.max_power(POWER_ENERGY),
            "dead level-up must still refill energy to max"
        );
    }
}

#[cfg(test)]
mod probe_drv18_tests {
    use super::*;

    fn totem_row() -> InventoryRow {
        InventoryRow {
            item: ItemInstanceRow {
                creator_guid: 0,
                gift_creator_guid: 0,
                count: 1,
                duration: 0,
                charges: String::new(),
                flags: 0,
                enchantments: "9 0 0 0 0 0 0".to_owned(),
                random_property_id: 0,
                durability: 100,
                text: 0,
                item_guid: 600,
                item_id: 700,
                generated_loot: 0,
            },
            bag: 0,
            slot: 15,
        }
    }

    fn totem_tables() -> ItemPrototypes {
        use mangos_world_data::item_enchantment::{ItemEnchantmentEffect, ItemEnchantmentEntry};
        let mut tables = ItemPrototypes::default();
        tables.insert_for_tests(ItemPrototype {
            item_id: 700,
            class: 2,
            subclass: 7,
            inventory_type: 13,
            delay: 2000,
            max_durability: 100,
            ..ItemPrototype::default()
        });
        tables.insert_enchantment_for_tests(ItemEnchantmentEntry {
            id: 9,
            slot: 0,
            effects: [
                ItemEnchantmentEffect {
                    effect_type: ITEM_ENCHANTMENT_TYPE_TOTEM,
                    amount: 3,
                    spell_id: 0,
                },
                ItemEnchantmentEffect::default(),
                ItemEnchantmentEffect::default(),
            ],
        });
        tables
    }

    #[test]
    fn totem_rockbiter_shaman_only() {
        // Rockbiter: amount 3 × delay 2000/1000 lands 6.0 on
        // the mainhand total for shamans (class 7) and
        // nothing for other classes (C++
        // `Player.cpp:11768-11785`). The s9x2 fixture race
        // cannot materialize a shaman, so the positive arm
        // pins here at the aggregate level.
        let tables = totem_tables();
        let rows = vec![totem_row()];
        let shaman = equipped_bonuses_from_rows(&rows, Some(&tables), 7);
        assert!(
            (shaman.weapon_damage_enchant[0] - 6.0).abs() < 0.001
                && shaman.weapon_damage_enchant[1].abs() < 0.001
                && shaman.weapon_damage_enchant[2].abs() < 0.001,
            "TOTEM must land 6.0 on shaman mainhand only, got {:?}",
            shaman.weapon_damage_enchant
        );
        let warrior = equipped_bonuses_from_rows(&rows, Some(&tables), 1);
        assert!(
            warrior
                .weapon_damage_enchant
                .iter()
                .all(|v| v.abs() < 0.001),
            "TOTEM must land nothing for warriors, got {:?}",
            warrior.weapon_damage_enchant
        );
    }
}
