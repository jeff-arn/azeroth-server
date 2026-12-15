//! The Creature aggregate and the DB-spawn materialization path:
//! load from DB → create → update entry → load addon.
//!
//! Included: entry/display choice (addon override,
//! probability roll, equal-chance roll), random-gender
//! display swap, scale/native display, level roll,
//! level-init health/mana/damage/armor/stats from
//! CLS, resistances, attack times, faction/NPC flags,
//! sheath/stand/emote from the addon, mount display,
//! equipment-template roll into virtual item fields, walk
//! vs always-run, react state default, respawn bookkeeping
//! inputs, and the naked stat projections
//! (stats + resistances copied from create values).
//!
//! Implemented at load: spawn-aura ids land in `pending_auras` (addon list
//! wins when present and non-empty, else the template list;
//! `Creature.cpp:2742-2760`) and the map applies them after materialize
//! (`map.rs` `materialize_creature` via `apply_aura_by_id`; oracle casts
//! triggered spells in `LoadDefaultAuras`, `Creature.cpp:2704-2719`).
//! Spawn-time combat-field stat math equals the oracle base ranges: with no
//! mods the AP factor is 1.0 (`StatSystem.cpp:915-920`), so the field words
//! equal the base ranges; aura-driven recompute rides
//! `refresh_derived_stats` and the S9x3 damage lanes.
//!
//! Deferred: AI initialization, creature groups/linking and
//! game-event overrides, loot-wield generation, flying
//! ground-relocation for dead spawns (needs terrain height,
//! supplied by the map layer), and equipment stat effects.

use mangos_guid::{HighGuid, TypeId};
use mangos_movement::movement_info::{MovementFlags, Position};
use mangos_protocol::update_data::ObjectUpdateFlags;
use mangos_protocol::update_field_table::{UNIT_END, offsets};
use mangos_protocol::update_fields::TypeMask;
use mangos_world_data::creature_template::CreatureInfo;
use mangos_world_data::spawn_support::{
    ClassLevelStats, CreatureDataAddon, CreatureDisplayInfoAddon, EquipmentTemplates,
};
use mangos_world_data::spawns::{
    CreatureSpawn, SPAWN_FLAG_ACTIVE, SPAWN_FLAG_DEAD, SPAWN_FLAG_DISABLED,
};

use mangos_world_data::pet_data::PetLevelInfo;

use crate::object::ObjectBase;
use crate::unit::{
    DeathState, MAX_SPELL_SCHOOL, MAX_STATS, MOVE_RUN, MOVE_WALK, ModelData, POWER_ENERGY,
    POWER_MANA, POWER_RAGE, STAT_AGILITY, STAT_INTELLECT, STAT_STAMINA, STAT_STRENGTH, UnitBase,
    WorldObjectBase, check_valid_scale,
};

/// Inclusive `urand(min, max)`; the map layer owns the RNG, tests
/// plug a deterministic one.
pub trait SpawnRng {
    fn urand(&mut self, min: u32, max: u32) -> u32;
}

/// Per-rank rate config (creature HP/damage/spell-damage rates plus
/// corpse decays). Indexed by creature rank; unknown ranks use the
/// elite rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CreatureRates {
    /// HP rates [normal, elite, rareelite, worldboss, rare].
    pub hp: [f32; 5],
    /// Damage rates, same order.
    pub damage: [f32; 5],
    /// Spell-damage rates, same order.
    pub spell_damage: [f32; 5],
    /// Corpse decay seconds [normal, elite, rareelite,
    /// worldboss, rare].
    pub corpse_decay: [u32; 5],
}

impl Default for CreatureRates {
    /// Defaults: all rates 1.0; decays 300/600/1200/3600/900.
    fn default() -> Self {
        Self {
            hp: [1.0; 5],
            damage: [1.0; 5],
            spell_damage: [1.0; 5],
            corpse_decay: [300, 600, 1200, 3600, 900],
        }
    }
}

impl CreatureRates {
    /// Spell-damage rate for a rank.
    #[must_use]
    pub fn spell_damage_by_rank(&self, rank: u32) -> f32 {
        Self::by_rank(self.spell_damage, rank)
    }

    fn by_rank(rates: [f32; 5], rank: u32) -> f32 {
        // Ranks: normal 0, elite 1, rare-elite 2, world boss 3,
        // rare 4; default arm = elite.
        rates[match rank {
            0 => 0,
            2 => 2,
            3 => 3,
            4 => 4,
            _ => 1,
        }]
    }

    fn decay_by_rank(&self, rank: u32) -> u32 {
        self.corpse_decay[match rank {
            1 => 1,
            2 => 2,
            3 => 3,
            4 => 4,
            _ => 0,
        }]
    }
}

/// Box placeholder display id.
pub const UNIT_DISPLAY_ID_BOX: u32 = 4;
const UNIT_BYTE2_FLAG_AURAS: u8 = 0x10;
const UNIT_BYTE2_FLAG_PVP: u8 = 0x01;
const UNIT_FLAG_PLUS_MOB: u32 = 0x0000_0040;
/// `UNIT_FLAG_PET_RENAME`.
pub const UNIT_FLAG_PET_RENAME: u32 = 0x0000_0010;
/// `UNIT_FLAG_PET_ABANDON`.
pub const UNIT_FLAG_PET_ABANDON: u32 = 0x0000_0020;
const UNIT_BYTE2_FLAG_UNK3: u8 = 0x08;
const UNIT_BYTE2_FLAG_UNK5: u8 = 0x20;

/// Pet kinds carried on the aggregate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetKind {
    Summon,
    Hunter,
    Guardian,
}
const UNIT_DYNFLAG_DEAD: u32 = 0x0000_0020;
/// `CREATURE_STATIC_FLAG_PVP_ENABLING` (`static_flags1`).
const STATIC_FLAG_PVP_ENABLING: u32 = 0x0040_0000;
/// `CREATURE_STATIC_FLAG_FLOATING` (`static_flags1`).
const STATIC_FLAG_FLOATING: u32 = 0x2000_0000;
/// `CREATURE_FLAG_EXTRA_ALWAYS_RUN` (`flags_extra`).
const FLAG_EXTRA_ALWAYS_RUN: u32 = 0x0000_0040;
/// `CREATURE_FLAG_EXTRA_APPEAR_DEAD`.
const FLAG_EXTRA_APPEAR_DEAD: u32 = 0x0000_4000;
/// `REACT_DEFENSIVE` (`enum ReactStates`).
pub const REACT_DEFENSIVE: u8 = 1;

/// Why a spawn was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpawnError {
    /// `SPAWN_FLAG_DISABLED` and not forced.
    Disabled,
    /// Chosen entry missing from `creature_template`.
    UnknownEntry,
    /// No display could be chosen.
    NoDisplay,
    /// No `creature_display_info_addon` row for the display.
    NoDisplayAddon,
}

/// Resolves DBC-derived display data (keeps this crate
/// DBC-free, like the player inputs).
pub struct DisplayResolver<'a> {
    /// Scale for a display id.
    pub scale_for_display: &'a dyn Fn(u32) -> f32,
    /// Model data for a display id.
    pub model_for_display: &'a dyn Fn(u32) -> Option<ModelData>,
}

/// Item prototype fields copied into virtual-item slots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VirtualItemPrototype {
    pub display_id: u32,
    pub class: u8,
    pub subclass: u8,
    pub material: u8,
    pub inventory_type: u8,
    pub sheath: u8,
}

/// One limited-stock vendor counter: the running stock for one
/// vendor item on one creature instance, with its restock cadence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VendorItemCount {
    pub item_id: u32,
    pub count: u32,
    /// Unix time stock last changed.
    pub last_increment_time: u64,
    /// Seconds per restock step (`incrtime`).
    pub restock_delay: u32,
}

/// The Creature aggregate.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)] // Independent boolean state flags by design
pub struct Creature {
    pub unit: UnitBase,
    /// Template entry at spawn.
    pub original_entry: u32,
    /// Chosen template (owned clone of the store row).
    pub info: CreatureInfo,
    /// Spawn row, when DB-spawned.
    pub data: Option<CreatureSpawn>,
    pub home_position: Position,
    pub wander_distance: f32,
    /// Respawn delay in seconds (rolled per spawn).
    pub respawn_delay: u32,
    /// Respawn time (unix seconds; 0 = ready).
    pub respawn_time: u64,
    /// Set when an expired persisted respawn row was
    /// consumed: the map layer must persist 0 for this spawn.
    pub respawn_row_expired: bool,
    /// Corpse delay in seconds.
    pub corpse_delay: u32,
    /// Active-object flag (spawn flag).
    pub is_active_object: bool,
    /// Visibility modifier.
    pub visibility_modifier: f32,
    /// Rolled level maxima before aura stat deltas (health /
    /// mana base-value registers).
    pub spawn_max_health: u32,
    pub spawn_max_mana: u32,
    /// Default movement type (spawn row wins over template).
    pub default_movement_type: u32,
    /// Initial react state (defensive for non-pets).
    pub react_state: u8,
    /// Running default (always-run extra flag).
    pub default_running: bool,
    /// Mount display id.
    pub mount_id: u32,
    /// Spawn-time object scale (snapshot for reset-time restore).
    pub spawn_scale: f32,
    /// Template spell list.
    pub spells: [u32; 4],
    /// Default gossip menu id.
    pub gossip_menu_id: u32,
    /// Base weapon damage ranges [(min,max) ×3: base, off,
    /// ranged].
    pub base_weapon_damage: [(f32, f32); 3],
    /// Create resistances per school (armor from CLS,
    /// the rest from the template).
    pub create_resistances: [f32; MAX_SPELL_SCHOOL],
    /// Deferred spawn auras (template or addon list, addon non-empty
    /// wins; applied by the aura pass).
    pub pending_auras: Vec<u32>,
    /// Equipment template id.
    pub equipment_id: u32,
    /// Spawned dead by data.
    pub is_dead_by_default: bool,
    /// Corpse decay timer (ms remaining as a corpse).
    pub corpse_decay_timer: i64,
    /// Limited vendor stock counters.
    pub vendor_item_counts: Vec<VendorItemCount>,
    /// Pet kind once `init_pet_stats_for_level` has run; `None`
    /// for ordinary creatures. Gates the pet AP recompute in
    /// `refresh_derived_stats` (EXC-DRV-8; the DRV-9 creature
    /// arm rides the `None` side of the same gate).
    pub pet_kind: Option<PetKind>,
    /// Last stat-delta AP halves applied to
    /// `attack_power_mods` by the DRV-9 arm (pos, neg).
    /// The aura dispatch owns that register incrementally,
    /// so the refresh reconciles (`+= new - old`) instead
    /// of recomputing: repeat refreshes are no-ops and a
    /// return to create stats unwinds the applied delta.
    pub attack_power_stat_delta: [f32; 2],
}

impl Creature {
    /// Spawns a creature from a DB row plus templates.
    /// `respawn_time` is the persisted value for this spawn
    /// (0 when none); `now_unix` is unix time.
    ///
    /// # Errors
    ///
    /// [`SpawnError`] for refused spawns.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_from_db(
        guid_low: u32,
        data: &CreatureSpawn,
        templates: &mangos_world_data::creature_template::CreatureTemplates,
        addon: Option<&CreatureDataAddon>,
        equipment: &EquipmentTemplates,
        virtual_items: &dyn Fn(u32) -> Option<VirtualItemPrototype>,
        cls: &ClassLevelStats,
        display_addons: &mangos_world_data::spawn_support::DisplayInfoAddons,
        display: &DisplayResolver<'_>,
        rates: &CreatureRates,
        respawn_time: u64,
        now_unix: u64,
        force: bool,
        rng: &mut dyn SpawnRng,
    ) -> Result<Creature, SpawnError> {
        if !force && data.spawn_flags & SPAWN_FLAG_DISABLED != 0 {
            return Err(SpawnError::Disabled);
        }
        let entry = data.choose_creature_id(|min, max| rng.urand(min, max));
        let info = templates
            .get(entry)
            .cloned()
            .ok_or(SpawnError::UnknownEntry)?;
        let mut creature = Creature::create(
            guid_low,
            data.creature_id[0],
            info,
            Some(data.clone()),
            addon,
            equipment,
            virtual_items,
            cls,
            display_addons,
            display,
            rates,
            rng,
        )?;
        creature.home_position = Position::new(
            data.position.x,
            data.position.y,
            data.position.z,
            data.position.o,
        );
        creature.unit.world.map_id = u32::from(data.position.map_id);
        creature.unit.world.instance_id = data.instanciated_continent_instance_id;
        creature.unit.world.relocate(creature.home_position);
        creature.wander_distance = data.wander_distance;
        creature.respawn_delay = data.random_respawn_time(|min, max| rng.urand(min, max));
        // Health/mana start at 100% from the create path; the spawn
        // row cannot re-scale them. Death state from flags/percent:
        #[allow(clippy::float_cmp)] // Exact zero test on the spawn-row health percent
        if data.spawn_flags & SPAWN_FLAG_DEAD != 0 || data.health_percent == 0.0 {
            creature.unit.death_state = DeathState::Dead;
            creature.is_dead_by_default = data.spawn_flags & SPAWN_FLAG_DEAD != 0;
        }
        if data.spawn_flags & SPAWN_FLAG_ACTIVE != 0 {
            creature.is_active_object = true;
        }
        if data.visibility_mod != 0.0 {
            creature.visibility_modifier = data.visibility_mod;
        }
        creature.respawn_time = respawn_time;
        if respawn_time > now_unix {
            creature.unit.death_state = DeathState::Dead;
            // Flying ground-relocation needs terrain height from the
            // map layer; not relocated here.
        } else if respawn_time != 0 {
            creature.respawn_time = 0;
            creature.respawn_row_expired = true;
        }
        Ok(creature)
    }

    /// Creates a pet creature with the pet number in the GUID entry
    /// slot (GUIDs here are always unit GUIDs), then initializes pet
    /// stats for the level. Position/map are the caller's.
    ///
    /// # Errors
    ///
    /// [`SpawnError`] for refused spawns.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_pet(
        guid_low: u32,
        pet_number: u32,
        info: CreatureInfo,
        kind: PetKind,
        level: u32,
        level_info: Option<&PetLevelInfo>,
        owner_is_player: bool,
        equipment: &EquipmentTemplates,
        virtual_items: &dyn Fn(u32) -> Option<VirtualItemPrototype>,
        cls: &ClassLevelStats,
        display_addons: &mangos_world_data::spawn_support::DisplayInfoAddons,
        display: &DisplayResolver<'_>,
        rates: &CreatureRates,
        rng: &mut dyn SpawnRng,
    ) -> Result<Creature, SpawnError> {
        let mut creature = Creature::create(
            guid_low,
            pet_number,
            info,
            None,
            None,
            equipment,
            virtual_items,
            cls,
            display_addons,
            display,
            rates,
            rng,
        )?;
        creature.is_active_object = true; // Pets are always active objects
        creature.init_pet_stats_for_level(level, kind, level_info, owner_is_player, cls, rates);
        Ok(creature)
    }

    /// Initializes pet stats for a level (also the re-init entry for
    /// pet level-ups). Player-owned pets use rate 1.0; creature-owned
    /// pets use the per-rank config rates. Current health/power
    /// percents survive via the max writes (values clamp to the new
    /// maxima).
    #[allow(clippy::cast_precision_loss)]
    pub fn init_pet_stats_for_level(
        &mut self,
        level: u32,
        kind: PetKind,
        level_info: Option<&PetLevelInfo>,
        owner_is_player: bool,
        cls: &ClassLevelStats,
        rates: &CreatureRates,
    ) {
        {
            let v = self.unit.world.object.values_mut();
            match kind {
                PetKind::Summon => {
                    v.set_u32(offsets::UNIT_FIELD_FLAGS, 0);
                }
                PetKind::Hunter => {
                    v.set_byte(offsets::UNIT_FIELD_BYTES_0, 1, 1); // CLASS_WARRIOR
                    v.set_byte(offsets::UNIT_FIELD_BYTES_0, 2, 0); // GENDER_NONE
                    v.set_byte(offsets::UNIT_FIELD_BYTES_2, 0, 1); // sheath melee
                    v.set_byte(
                        offsets::UNIT_FIELD_BYTES_2,
                        1,
                        UNIT_BYTE2_FLAG_UNK3 | UNIT_BYTE2_FLAG_AURAS | UNIT_BYTE2_FLAG_UNK5,
                    );
                    v.set_flag(offsets::UNIT_FIELD_FLAGS, UNIT_FLAG_PET_ABANDON);
                }
                PetKind::Guardian => {}
            }
            v.set_u32(offsets::UNIT_FIELD_LEVEL, level);
            // Attack times from the template (re-asserted here).
            v.set_f32(
                offsets::UNIT_FIELD_BASEATTACKTIME,
                self.info.base_attack_time as f32,
            );
            v.set_f32(
                offsets::UNIT_FIELD_BASEATTACKTIME + 1,
                self.info.base_attack_time as f32,
            );
            v.set_f32(
                offsets::UNIT_FIELD_RANGEDATTACKTIME,
                self.info.ranged_attack_time as f32,
            );
            // 1.12 client build: cast speed is the int 0.
            v.set_i32(offsets::UNIT_MOD_CAST_SPEED, 0);
        }
        let stats = cls.get(self.info.unit_class, level);
        let rank = self.info.rank;
        let health_mod = if owner_is_player {
            1.0
        } else {
            CreatureRates::by_rank(rates.hp, rank)
        };
        let damage_mod = if owner_is_player {
            1.0
        } else {
            CreatureRates::by_rank(rates.damage, rank)
        };
        // Power type via the creature arm; hunter pets are forced to
        // focus by the map layer after stats.
        if stats.mana > 0 {
            self.unit.world.object.values_mut().set_byte(
                offsets::UNIT_FIELD_BYTES_0,
                3,
                POWER_MANA as u8,
            );
        }
        let create =
            self.pet_create_values(kind, level, level_info, &stats, health_mod, damage_mod);
        self.set_pet_base_damage(create.0, create.1);
        self.create_resistances[0] = create.2;
        self.set_pet_create_health_mana(create.3, create.4);
        self.set_pet_create_stats(create.5);
        // Pet melee AP comes from strength, not the CLS row
        // (EXC-DRV-8): mark pet-ness before the refresh so the pet
        // gate in `refresh_derived_stats` computes the melee field
        // from the STR word (entry-416 rule inside). Ranged keeps
        // the CLS write (the C++ pet ranged arm is a no-op return).
        self.pet_kind = Some(kind);
        {
            let v = self.unit.world.object.values_mut();
            v.set_i32(
                offsets::UNIT_FIELD_RANGED_ATTACK_POWER,
                stats.ranged_attack_power,
            );
        }
        self.refresh_derived_stats();
        for school in 0..MAX_SPELL_SCHOOL {
            #[allow(clippy::cast_possible_truncation)]
            let value = if school == 1 {
                // C++ forces pet holy to 0 on refresh too
                // (`Pet::UpdateResistances` routes to
                // `Creature::UpdateResistances`,
                // `StatSystem.cpp:995-1001` -> `:744-751`); the
                // create value keeps the template's.
                0
            } else {
                self.create_resistances[school] as i32
            };
            if school == 0 {
                // Pet-init armor carries the create-agility
                // term (EXC-DRV-7): the oracle pet init runs
                // the full update, ending in
                // `Pet::UpdateArmor` with full agility at
                // the hunter 2x (`StatSystem.cpp:1003-1011`).
                // The pet mark above selects the multiplier,
                // so this agrees with the refresh write at
                // unchanged agility.
                #[allow(clippy::cast_possible_truncation)]
                // Precision loss is inherent to the truncation
                let armor = (self.create_resistances[0]
                    + self.unit.create_stats[STAT_AGILITY] * self.armor_agility_mult())
                    as i32;
                self.unit.set_armor(armor);
            } else {
                self.unit.set_resistance(school, value);
            }
        }
    }

    /// Per-kind create-value computation (split out for the clippy
    /// line budget): (min dmg, max dmg, armor, health, mana, stats).
    #[allow(clippy::cast_precision_loss, clippy::too_many_arguments)]
    fn pet_create_values(
        &self,
        kind: PetKind,
        level: u32,
        level_info: Option<&PetLevelInfo>,
        stats: &mangos_world_data::spawn_support::CreatureClassLevelStats,
        health_mod: f32,
        damage_mod: f32,
    ) -> (f32, f32, f32, u32, Option<u32>, [f32; MAX_STATS]) {
        let cls_stats = [
            stats.strength as f32,
            stats.agility as f32,
            stats.stamina as f32,
            stats.intellect as f32,
            stats.spirit as f32,
        ];
        let variance_damage = || {
            let avg = stats.melee_damage * self.info.damage_multiplier * damage_mod;
            let var = avg * self.info.damage_variance;
            (avg - var, avg + var)
        };
        match kind {
            PetKind::Summon => {
                let (dmg_min, dmg_max) = if let Some(info) =
                    level_info.filter(|i| i.dmg_min != 0.0 && i.dmg_max != 0.0)
                {
                    (damage_mod * info.dmg_min, damage_mod * info.dmg_max)
                } else {
                    variance_damage()
                };
                let armor = if let Some(info) = level_info.filter(|i| i.armor != 0) {
                    f32::from(info.armor)
                } else {
                    stats.armor as f32 * self.info.armor_multiplier
                };
                let (health, mana, pet_stats) = if let Some(info) = level_info {
                    (
                        round_u32(f32::from(info.health) * health_mod),
                        Some(u32::from(info.mana)),
                        info.stats.map(f32::from),
                    )
                } else {
                    (
                        round_u32(stats.health as f32 * self.info.health_multiplier * health_mod),
                        Some(round_u32(stats.mana as f32 * self.info.mana_multiplier)),
                        cls_stats,
                    )
                };
                (dmg_min, dmg_max, armor, health, mana, pet_stats)
            }
            PetKind::Hunter => {
                let attack_time = self.info.base_attack_time as f32;
                let dmg_min = damage_mod * (level as f32 * 1.15 * 1.05) * attack_time / 2000.0;
                let dmg_max = damage_mod * (level as f32 * 1.45 * 1.05) * attack_time / 2000.0;
                let (armor, health, pet_stats) = if let Some(info) = level_info {
                    (
                        f32::from(info.armor),
                        round_u32(f32::from(info.health) * health_mod),
                        info.stats.map(f32::from),
                    )
                } else {
                    (
                        stats.armor as f32,
                        round_u32(stats.health as f32 * health_mod),
                        cls_stats,
                    )
                };
                (dmg_min, dmg_max, armor, health, None, pet_stats)
            }
            PetKind::Guardian => {
                let (dmg_min, dmg_max) = variance_damage();
                (
                    dmg_min,
                    dmg_max,
                    stats.armor as f32 * self.info.armor_multiplier,
                    round_u32(stats.health as f32 * self.info.health_multiplier * health_mod),
                    Some(round_u32(stats.mana as f32 * self.info.mana_multiplier)),
                    cls_stats,
                )
            }
        }
    }

    fn set_pet_base_damage(&mut self, min: f32, max: f32) {
        self.base_weapon_damage[0] = (min, max);
        self.base_weapon_damage[1] = (min / 2.0, f32::midpoint(min, max));
        let v = self.unit.world.object.values_mut();
        v.set_f32(offsets::UNIT_FIELD_MINDAMAGE, min);
        v.set_f32(offsets::UNIT_FIELD_MAXDAMAGE, max);
        v.set_f32(offsets::UNIT_FIELD_MINOFFHANDDAMAGE, min / 2.0);
        v.set_f32(
            offsets::UNIT_FIELD_MAXOFFHANDDAMAGE,
            f32::midpoint(min, max),
        );
    }

    fn set_pet_create_health_mana(&mut self, health: u32, mana: Option<u32>) {
        let health = health.max(1);
        self.unit.create_health = health;
        self.spawn_max_health = health;
        self.unit.set_max_health(health);
        if self.unit.health() > health {
            self.unit.set_health(health);
        }
        if let Some(mana) = mana {
            self.unit.create_mana = mana;
            self.spawn_max_mana = mana;
            self.unit.set_max_power(POWER_MANA, mana);
            if self.unit.power(POWER_MANA) > mana {
                self.unit.set_power(POWER_MANA, mana);
            }
        }
    }

    fn set_pet_create_stats(&mut self, stats: [f32; MAX_STATS]) {
        self.unit.create_stats = stats;
    }

    /// Pet melee attack power from current strength
    /// (`Pet::UpdateAttackPowerAndDamage`, `StatSystem.cpp:1014-1042`):
    /// entry 416 (imp) takes STR-10, every other pet 2*STR-20.
    /// Reached on the STR arm of `Creature::UpdateStats` (`:696-697`)
    /// during `Pet::UpdateAllStats` (`:976-993`); here it runs after
    /// the stat-word writes in `refresh_derived_stats`, which
    /// `init_pet_stats_for_level` also calls. Updates both the
    /// `base_attack_power` register and the field word (truncated,
    /// player-arm convention).
    fn update_pet_attack_power(&mut self) {
        let strength = self.unit.stat(STAT_STRENGTH);
        let base = if self.info.entry == 416 {
            strength - 10.0
        } else {
            2.0 * strength - 20.0
        };
        self.unit.base_attack_power = base;
        #[allow(clippy::cast_possible_truncation)]
        // Precision loss is inherent to the truncation
        self.unit
            .world
            .object
            .values_mut()
            .set_i32(offsets::UNIT_FIELD_ATTACK_POWER, base as i32);
    }

    /// Creature melee AP stat-delta (EXC-DRV-9): when current
    /// STR/AGI differ from create, the class-table value at
    /// current stats minus the value at create stats lands in
    /// the `attack_power_mods` halves (positive deltas pos,
    /// the rest neg) and both halves rewrite their field
    /// words (`Creature::UpdateAttackPowerAndDamage`,
    /// `StatSystem.cpp:837-853`). The class is the spawn byte
    /// (`init_entry` carries the template `unit_class`, the
    /// port of `Creature.cpp:317`; C++ `GetClass` reads the
    /// same byte, `Unit.h:531`). Runs on the `None` side of
    /// the pet gate: pets keep the DRV-8 base recompute and
    /// never touch these halves. Melee only: no ranged-mods
    /// register exists (EXC-DRV-10 territory).
    fn update_creature_attack_power_mods(&mut self) {
        let str_cur = self.unit.stat(STAT_STRENGTH);
        let agi_cur = self.unit.stat(STAT_AGILITY);
        let str_create = self.unit.create_stats[STAT_STRENGTH];
        let agi_create = self.unit.create_stats[STAT_AGILITY];
        // Bit compare: both sides are integer-valued words,
        // mirroring the C++ int comparison (`:839`).
        let new = if str_cur.to_bits() != str_create.to_bits()
            || agi_cur.to_bits() != agi_create.to_bits()
        {
            #[allow(clippy::cast_precision_loss)]
            // Precision loss is inherent to the float stat math
            let level = self.unit.level() as f32;
            let class = self.unit.class();
            // Caster form, no Predatory Strikes: creatures do not shapeshift.
            let current =
                UnitBase::attack_power_for_stats(class, level, str_cur, agi_cur, false, 0, 0.0);
            let default = UnitBase::attack_power_for_stats(
                class, level, str_create, agi_create, false, 0, 0.0,
            );
            let delta = current - default;
            if delta > 0.0 {
                [delta, 0.0]
            } else {
                [0.0, delta]
            }
        } else {
            [0.0, 0.0]
        };
        for (i, half) in new.iter().enumerate() {
            self.unit.attack_power_mods[i] += *half - self.attack_power_stat_delta[i];
            #[allow(clippy::cast_possible_truncation)]
            // Precision loss is inherent to the truncation
            let value = self.unit.attack_power_mods[i] as i16;
            #[allow(clippy::cast_possible_truncation)]
            // `i` is 0 or 1
            self.unit.world.object.values_mut().set_i16(
                offsets::UNIT_FIELD_ATTACK_POWER_MODS,
                i as u8,
                value,
            );
        }
        self.attack_power_stat_delta = new;
    }

    /// Builds a creature: base object, template entry, level stats,
    /// addon, and equipment.
    #[allow(clippy::too_many_arguments)]
    fn create(
        guid_low: u32,
        first_creature_id: u32,
        info: CreatureInfo,
        data: Option<CreatureSpawn>,
        addon: Option<&CreatureDataAddon>,
        equipment: &EquipmentTemplates,
        virtual_items: &dyn Fn(u32) -> Option<VirtualItemPrototype>,
        cls: &ClassLevelStats,
        display_addons: &mangos_world_data::spawn_support::DisplayInfoAddons,
        display: &DisplayResolver<'_>,
        rates: &CreatureRates,
        rng: &mut dyn SpawnRng,
    ) -> Result<Creature, SpawnError> {
        let mut object = ObjectBase::new(
            TypeId::Unit,
            TypeMask::OBJECT.union(TypeMask::UNIT),
            ObjectUpdateFlags(
                ObjectUpdateFlags::ALL
                    | ObjectUpdateFlags::LIVING
                    | ObjectUpdateFlags::HAS_POSITION,
            ),
            UNIT_END,
        );
        // GUIDs here are always unit GUIDs.
        object.create(guid_low, first_creature_id, HighGuid::UNIT);
        let mut world = WorldObjectBase::new(object);
        world.name.clone_from(&info.name);
        let mut creature = Creature {
            unit: UnitBase::new(world),
            original_entry: info.entry,
            info,
            data,
            home_position: Position::default(),
            wander_distance: 0.0,
            respawn_delay: 0,
            respawn_time: 0,
            respawn_row_expired: false,
            corpse_delay: 0,
            is_active_object: false,
            visibility_modifier: 0.0,
            spawn_max_health: 0,
            spawn_max_mana: 0,
            default_movement_type: 0,
            react_state: REACT_DEFENSIVE,
            default_running: false,
            mount_id: 0,
            spawn_scale: 1.0,
            spells: [0; 4],
            gossip_menu_id: 0,
            base_weapon_damage: [(0.0, 0.0); 3],
            create_resistances: [0.0; MAX_SPELL_SCHOOL],
            pending_auras: Vec::new(),
            equipment_id: 0,
            is_dead_by_default: false,
            corpse_decay_timer: 0,
            vendor_item_counts: Vec::new(),
            pet_kind: None,
            attack_power_stat_delta: [0.0, 0.0],
        };
        creature.init_entry(
            addon,
            equipment,
            virtual_items,
            display_addons,
            display,
            rng,
        )?;
        let level = if creature.info.level_min == creature.info.level_max {
            creature.info.level_min
        } else {
            rng.urand(creature.info.level_min, creature.info.level_max)
        };
        creature.select_level(level, 100.0, 100.0, cls, rates);
        creature.apply_entry_tail();
        // Spawn-time store (no refresh runs on this path):
        // flat 5.0, no auras yet.
        creature.unit.update_all_spell_crit_chances();
        creature.corpse_delay = rates.decay_by_rank(creature.info.rank);
        creature.load_addon(addon);
        creature.default_running = creature.info.flags_extra & FLAG_EXTRA_ALWAYS_RUN != 0;
        Ok(creature)
    }

    /// Applies the template entry (event data excluded).
    fn init_entry(
        &mut self,
        addon: Option<&CreatureDataAddon>,
        equipment: &EquipmentTemplates,
        virtual_items: &dyn Fn(u32) -> Option<VirtualItemPrototype>,
        display_addons: &mangos_world_data::spawn_support::DisplayInfoAddons,
        display: &DisplayResolver<'_>,
        rng: &mut dyn SpawnRng,
    ) -> Result<(), SpawnError> {
        self.unit.world.object.set_entry(self.info.entry);
        {
            let v = self.unit.world.object.values_mut();
            v.set_byte(offsets::UNIT_FIELD_BYTES_0, 0, 0);
            v.set_byte(
                offsets::UNIT_FIELD_BYTES_0,
                1,
                u8::try_from(self.info.unit_class).unwrap_or(0),
            );
        }
        let (mut display_id, scale) = choose_display(&self.info, addon, display, rng);
        if display_id == 0 {
            return Err(SpawnError::NoDisplay);
        }
        // GetCreatureDisplayInfoRandomGender: 50% swap when
        // an other-gender display exists.
        let minfo = random_gender_addon(display_addons, display_id, rng)
            .ok_or(SpawnError::NoDisplayAddon)?;
        display_id = minfo.display_id;
        self.spawn_scale = check_valid_scale(scale);
        self.unit.world.object.set_object_scale(self.spawn_scale);
        self.unit.set_native_display_id(display_id);
        self.unit
            .set_display_id(display_id, (display.model_for_display)(display_id));
        self.unit.display_speed_walk = minfo.speed_walk;
        self.unit.display_speed_run = minfo.speed_run;
        {
            let v = self.unit.world.object.values_mut();
            v.set_byte(offsets::UNIT_FIELD_BYTES_0, 2, minfo.gender);
            v.set_f32(offsets::UNIT_MOD_CAST_SPEED, 1.0);
        }
        self.load_default_equipment(addon, equipment, virtual_items, rng);
        self.update_speed_rates();
        self.default_movement_type = self
            .data
            .as_ref()
            .map_or(self.info.movement_type, |d| u32::from(d.movement_type));
        Ok(())
    }

    /// Walk/run speed-rate inputs at native display, unmounted.
    fn update_speed_rates(&mut self) {
        self.unit.speed_rate[MOVE_WALK] = if self.info.speed_walk == 0.0 {
            self.unit.display_speed_walk
        } else {
            self.info.speed_walk
        };
        self.unit.speed_rate[MOVE_RUN] = if self.info.speed_run == 0.0 {
            self.unit.display_speed_run
        } else {
            self.info.speed_run
        };
        self.unit.base_speed_rate = self.unit.speed_rate;
    }

    /// Applies the caller-rolled level plus level stats.
    fn select_level(
        &mut self,
        level: u32,
        percent_health: f32,
        percent_mana: f32,
        cls: &ClassLevelStats,
        rates: &CreatureRates,
    ) {
        self.unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_LEVEL, level);
        self.init_stats_for_level(percent_health, percent_mana, cls, rates);
    }

    /// Level stats for the non-pet path.
    #[allow(clippy::float_cmp)] // Exact percent comparison is intentional
    fn init_stats_for_level(
        &mut self,
        percent_health: f32,
        percent_mana: f32,
        cls: &ClassLevelStats,
        rates: &CreatureRates,
    ) {
        let stats = cls.get(self.info.unit_class, self.unit.level());
        // Power type: mana classes keep mana; rogues get energy,
        // everything else gets rage.
        if stats.mana > 0 {
            self.unit.world.object.values_mut().set_byte(
                offsets::UNIT_FIELD_BYTES_0,
                3,
                POWER_MANA as u8,
            );
        } else if self.unit.class() == 4 {
            // CLASS_ROGUE -> energy.
            self.unit.world.object.values_mut().set_byte(
                offsets::UNIT_FIELD_BYTES_0,
                3,
                POWER_ENERGY as u8,
            );
            let create = self.unit.create_power(POWER_ENERGY);
            self.unit.set_max_power(POWER_ENERGY, create);
            self.unit.set_power(POWER_ENERGY, 0);
        } else {
            self.unit.world.object.values_mut().set_byte(
                offsets::UNIT_FIELD_BYTES_0,
                3,
                POWER_RAGE as u8,
            );
            let create = self.unit.create_power(POWER_RAGE);
            self.unit.set_max_power(POWER_RAGE, create);
            self.unit.set_power(POWER_RAGE, 0);
        }
        let rank = self.info.rank;
        let health_mod = CreatureRates::by_rank(rates.hp, rank);
        #[allow(clippy::cast_precision_loss)]
        let health =
            round_u32(health_mod * stats.health as f32 * self.info.health_multiplier).max(1);
        #[allow(clippy::cast_precision_loss)]
        let base_health = round_u32(health_mod * stats.base_health as f32).max(1);
        self.unit.create_health = base_health;
        self.spawn_max_health = health;
        self.unit.set_max_health(health);
        if percent_health == 100.0 {
            self.unit.set_health(health);
        } else {
            self.unit.set_health(set_percent(health, percent_health));
        }
        #[allow(clippy::cast_precision_loss)]
        let mana = round_u32(stats.mana as f32 * self.info.mana_multiplier);
        self.unit.create_mana = stats.base_mana as u32;
        self.spawn_max_mana = mana;
        self.unit.set_max_power(POWER_MANA, mana);
        if percent_mana == 100.0 {
            self.unit.set_power(POWER_MANA, mana);
        } else {
            self.unit
                .set_power(POWER_MANA, set_percent(mana, percent_mana));
        }
        // Damage base weapon ranges (field words are combat-stat math
        // applied later).
        let damage_mod = CreatureRates::by_rank(rates.damage, rank);
        let melee_avg = stats.melee_damage * self.info.damage_multiplier * damage_mod;
        let melee_var = melee_avg * self.info.damage_variance;
        let ranged_avg = stats.ranged_damage * self.info.damage_multiplier * damage_mod;
        let ranged_var = ranged_avg * self.info.damage_variance;
        self.base_weapon_damage = [
            (melee_avg - melee_var, melee_avg + melee_var),
            (
                (melee_avg - melee_var) / 2.0,
                f32::midpoint(melee_avg, melee_var),
            ),
            (ranged_avg - ranged_var, ranged_avg + ranged_var),
        ];
        // Spawn-time attack power/damage: modifiers are all identity
        // at spawn, so the AP factor is 1.0 and the field words equal
        // the base ranges.
        #[allow(clippy::cast_precision_loss)]
        {
            self.unit.base_attack_power = stats.attack_power as f32;
            let v = self.unit.world.object.values_mut();
            v.set_i32(offsets::UNIT_FIELD_ATTACK_POWER, stats.attack_power);
            v.set_i32(
                offsets::UNIT_FIELD_RANGED_ATTACK_POWER,
                stats.ranged_attack_power,
            );
            let [(min, max), (omin, omax), (rmin, rmax)] = self.base_weapon_damage;
            v.set_f32(offsets::UNIT_FIELD_MINDAMAGE, min);
            v.set_f32(offsets::UNIT_FIELD_MAXDAMAGE, max);
            v.set_f32(offsets::UNIT_FIELD_MINOFFHANDDAMAGE, omin);
            v.set_f32(offsets::UNIT_FIELD_MAXOFFHANDDAMAGE, omax);
            v.set_f32(offsets::UNIT_FIELD_MINRANGEDDAMAGE, rmin);
            v.set_f32(offsets::UNIT_FIELD_MAXRANGEDDAMAGE, rmax);
        }
        #[allow(clippy::cast_precision_loss)]
        {
            self.create_resistances[0] = stats.armor as f32 * self.info.armor_multiplier;
            let create = [
                stats.strength,
                stats.agility,
                stats.stamina,
                stats.intellect,
                stats.spirit,
            ];
            for (slot, value) in self.unit.create_stats.iter_mut().zip(create) {
                *slot = value as f32;
            }
        }
    }

    /// Armor agility multiplier (EXC-DRV-7): hunter pets
    /// take 2x agility, everything else 1x (C++
    /// `Pet::UpdateArmor`, `StatSystem.cpp:1005`, vs
    /// `Creature::UpdateArmor`, `:757`). Read from the pet
    /// gate (`pet_kind`, set by
    /// `init_pet_stats_for_level`): the spawn tail runs
    /// before the mark, so it always sees the 1x arm —
    /// correct, since only non-pets keep that write (pets
    /// overwrite it below with the marked kind).
    fn armor_agility_mult(&self) -> f32 {
        if matches!(self.pet_kind, Some(PetKind::Hunter)) {
            2.0
        } else {
            1.0
        }
    }

    /// Refreshes derived stats on aura stat changes: stat fields plus
    /// max health / max mana. Spawn maxima carry the spawn-time base
    /// value; aura total groups apply on top.
    pub fn refresh_derived_stats(&mut self) {
        for i in 0..MAX_STATS {
            #[allow(clippy::cast_possible_truncation)]
            let total = self.unit.total_stat_value(i, 0.0) as i32;
            self.unit.set_stat(i, total);
        }
        // Pet melee AP (EXC-DRV-8): pets recompute the full base
        // from current STR on every refresh; the DRV-9 creature
        // arm rides the `None` side of this gate.
        if self.pet_kind.is_some() {
            self.update_pet_attack_power();
        } else {
            self.update_creature_attack_power_mods();
        }
        // Creature/pet armor agility dynamic (EXC-DRV-7):
        // the oracle temp-adds the full agility term into
        // the armor total on every refresh — 1x for
        // creatures (`Creature::UpdateArmor`,
        // `StatSystem.cpp:755-764`), 2x for hunter pets
        // (`Pet::UpdateArmor`, `:1003-1011`). The port has
        // no armor modifier group, so the refresh writes
        // create armor plus the live agility field times
        // the pet-gate multiplier straight into the field
        // word — the same shape as the spawn/pet-init
        // projections, which carry the create-agility
        // term, so a refresh at unchanged agility is a
        // no-op on armor.
        #[allow(clippy::cast_possible_truncation)] // Precision loss is inherent to the truncation
        let armor = (self.create_resistances[0]
            + self.unit.stat(STAT_AGILITY) * self.armor_agility_mult()) as i32;
        self.unit.set_armor(armor);
        // Spell-crit store (`Creature::UpdateAllStats`,
        // `StatSystem.cpp:730`): flat 5.0 plus the aura-52 sum.
        self.unit.update_all_spell_crit_chances();
        let (health_total, health_pct) = self.unit.health_modifier_groups();
        #[allow(clippy::cast_precision_loss)]
        let health = (self.spawn_max_health as f32
            + health_total
            + (self.unit.stat(STAT_STAMINA) - self.unit.create_stats[STAT_STAMINA]) * 10.0)
            * health_pct;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let max_health = if health < 1.0 { 1 } else { health as u32 };
        self.unit.set_max_health(max_health);
        let (mana_total, mana_pct) = self.unit.power_modifier_groups(POWER_MANA);
        #[allow(clippy::cast_precision_loss)]
        let mana = (self.spawn_max_mana as f32
            + mana_total
            + (self.unit.stat(STAT_INTELLECT) - self.unit.create_stats[STAT_INTELLECT]) * 15.0)
            * mana_pct;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let max_mana = if mana < 0.0 { 0 } else { mana as u32 };
        self.unit.set_max_power(POWER_MANA, max_mana);
    }

    /// The entry tail after level selection (resists, attack times,
    /// naked stat projection, faction, NPC flags, static/extra flag
    /// projections, `PvP` byte, spells).
    #[allow(clippy::cast_precision_loss)] // Precision loss is inherent to the int-to-float conversion
    fn apply_entry_tail(&mut self) {
        // Create resistances for magic schools: holy, fire, nature,
        // frost, shadow, arcane = schools 1..6.
        self.create_resistances[1] = self.info.holy_res as f32;
        self.create_resistances[2] = self.info.fire_res as f32;
        self.create_resistances[3] = self.info.nature_res as f32;
        self.create_resistances[4] = self.info.frost_res as f32;
        self.create_resistances[5] = self.info.shadow_res as f32;
        self.create_resistances[6] = self.info.arcane_res as f32;
        {
            let v = self.unit.world.object.values_mut();
            v.set_f32(
                offsets::UNIT_FIELD_BASEATTACKTIME,
                self.info.base_attack_time as f32,
            );
            v.set_f32(
                offsets::UNIT_FIELD_BASEATTACKTIME + 1,
                self.info.base_attack_time as f32,
            );
            v.set_f32(
                offsets::UNIT_FIELD_RANGEDATTACKTIME,
                self.info.ranged_attack_time as f32,
            );
        }
        // Naked stat projection: stats/resistances copy from create
        // values (float-to-int truncation).
        for i in 0..MAX_STATS {
            let value = self.unit.create_stats[i] as i32;
            self.unit.set_stat(i, value);
        }
        for school in 0..MAX_SPELL_SCHOOL {
            // C++ forces creature holy to 0 on refresh
            // (`StatSystem.cpp:744-751`); the create value
            // keeps the template's (`Creature.cpp:543`).
            let value = if school == 1 {
                0
            } else {
                self.create_resistances[school] as i32
            };
            if school == 0 {
                // Spawn armor carries the create-agility
                // term (EXC-DRV-7): the oracle spawn runs
                // `UpdateAllStats` (`Creature.cpp:556`),
                // whose resistance pass ends in
                // `UpdateArmor` with full agility
                // (`StatSystem.cpp:755-764`). The pet gate
                // is unmarked this early, so this always
                // takes the 1x arm — correct, since only
                // non-pets keep this write.
                #[allow(clippy::cast_possible_truncation)]
                // Precision loss is inherent to the truncation
                let armor = (self.create_resistances[0]
                    + self.unit.create_stats[STAT_AGILITY] * self.armor_agility_mult())
                    as i32;
                self.unit.set_armor(armor);
            } else {
                self.unit.set_resistance(school, value);
            }
        }
        self.unit.set_faction_template(self.info.faction);
        self.gossip_menu_id = self.info.gossip_menu_id;
        let npc_flags = self.info.npc_flags;
        let plus_mob = self.info.rank > 0;
        let appear_dead = self.info.flags_extra & FLAG_EXTRA_APPEAR_DEAD != 0;
        let pvp = self.info.static_flags1 & STATIC_FLAG_PVP_ENABLING != 0;
        let floating = self.info.static_flags1 & STATIC_FLAG_FLOATING != 0;
        {
            let v = self.unit.world.object.values_mut();
            v.set_u32(offsets::UNIT_NPC_FLAGS, npc_flags);
            // Sheath melee + misc AURAS byte (order-independent here:
            // nothing between touches byte 2).
            v.set_byte(offsets::UNIT_FIELD_BYTES_2, 0, 1);
            let mut misc = UNIT_BYTE2_FLAG_AURAS;
            if pvp {
                misc |= UNIT_BYTE2_FLAG_PVP;
            }
            v.set_byte(offsets::UNIT_FIELD_BYTES_2, 1, misc);
            if plus_mob {
                v.set_flag(offsets::UNIT_FIELD_FLAGS, UNIT_FLAG_PLUS_MOB);
            }
            if appear_dead {
                v.set_flag(offsets::UNIT_DYNAMIC_FLAGS, UNIT_DYNFLAG_DEAD);
            }
        }
        if floating {
            self.unit.world.movement_info.flags =
                MovementFlags(self.unit.world.movement_info.flags.0 | MovementFlags::FIXED_Z);
        }
        self.spells = self.info.spells;
    }

    /// Loads the addon value half (aura apply deferred: ids land in
    /// `pending_auras`; the addon list wins when present and
    /// non-empty).
    fn load_addon(&mut self, addon: Option<&CreatureDataAddon>) {
        let (stand, sheath, emote) = if let Some(a) = addon {
            self.mount_id = if a.mount_display_id == u32::MAX {
                self.info.mount_display_id
            } else {
                a.mount_display_id
            };
            if a.auras.is_empty() {
                self.pending_auras.clone_from(&self.info.auras);
            } else {
                self.pending_auras.clone_from(&a.auras);
            }
            (a.stand_state, a.sheath_state, a.emote_state)
        } else {
            self.mount_id = self.info.mount_display_id;
            self.pending_auras.clone_from(&self.info.auras);
            (0, 1, 0)
        };
        let mount = self.mount_id;
        let v = self.unit.world.object.values_mut();
        if mount != 0 {
            v.set_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID, mount);
        }
        v.set_byte(offsets::UNIT_FIELD_BYTES_1, 0, stand);
        v.set_byte(offsets::UNIT_FIELD_BYTES_2, 0, sheath);
        v.set_u32(offsets::UNIT_NPC_EMOTESTATE, emote);
    }

    /// Loads default equipment: addon equipment (>= 0) wins over the
    /// template's; addon -1 = template, -2 = none (the addon stores
    /// the words signed). The roll is `urand(0, total-1)` with the
    /// first cumulative sum above the roll winning. Equipment id 0
    /// clears the slots.
    fn load_default_equipment(
        &mut self,
        addon: Option<&CreatureDataAddon>,
        equipment: &EquipmentTemplates,
        virtual_items: &dyn Fn(u32) -> Option<VirtualItemPrototype>,
        rng: &mut dyn SpawnRng,
    ) {
        let equip_id = match addon {
            Some(a) if a.equipment_id == -2 => 0,
            Some(a) if a.equipment_id >= 0 => a.equipment_id as u32,
            _ => self.info.equipment_id,
        };
        self.load_equipment(equip_id, equipment, virtual_items, rng);
    }

    /// Applies one equipment template (0 clears the slots).
    pub fn load_equipment(
        &mut self,
        equip_id: u32,
        equipment: &EquipmentTemplates,
        virtual_items: &dyn Fn(u32) -> Option<VirtualItemPrototype>,
        rng: &mut dyn SpawnRng,
    ) {
        if equip_id == 0 {
            for slot in 0..3 {
                self.set_virtual_item(slot, None);
            }
            self.equipment_id = 0;
            return;
        }
        let Some(template) = equipment.get(equip_id) else {
            return;
        };
        self.equipment_id = equip_id;
        if template.total_probability == 0 {
            return;
        }
        let roll = rng.urand(0, template.total_probability - 1);
        let mut sum = 0u32;
        let mut chosen = None;
        for entry in &template.entries {
            if entry.probability == 0 {
                continue;
            }
            sum += entry.probability;
            if roll < sum {
                chosen = Some(entry.item);
                break;
            }
        }
        if let Some(items) = chosen {
            for (slot, item_id) in items.into_iter().enumerate() {
                let proto = if item_id == 0 {
                    None
                } else {
                    virtual_items(item_id)
                };
                // Unknown prototypes leave the slot untouched; fresh
                // slots are 0 anyway.
                if item_id == 0 || proto.is_some() {
                    self.set_virtual_item(slot as u16, proto);
                }
            }
        }
    }

    /// Applies a script-driven equipment change to one virtual-item slot.
    pub fn apply_virtual_item(&mut self, slot: u16, proto: Option<VirtualItemPrototype>) {
        self.set_virtual_item(slot, proto);
    }

    /// Writes one virtual-item slot; `None` clears it.
    fn set_virtual_item(&mut self, slot: u16, proto: Option<VirtualItemPrototype>) {
        let v = self.unit.world.object.values_mut();
        let info = offsets::UNIT_VIRTUAL_ITEM_INFO + slot * 2;
        match proto {
            None => {
                v.set_u32(offsets::UNIT_VIRTUAL_ITEM_SLOT_DISPLAY + slot, 0);
                v.set_u32(info, 0);
                v.set_u32(info + 1, 0);
            }
            Some(p) => {
                v.set_u32(offsets::UNIT_VIRTUAL_ITEM_SLOT_DISPLAY + slot, p.display_id);
                v.set_byte(info, 0, p.class);
                v.set_byte(info, 1, p.subclass);
                v.set_byte(info, 2, p.material);
                v.set_byte(info, 3, p.inventory_type);
                v.set_byte(info + 1, 0, p.sheath);
            }
        }
    }
}

/// `roundf` to u32 with C++ cast semantics (negative wraps
/// in C++; inputs here are non-negative by construction).
fn round_u32(value: f32) -> u32 {
    value.round() as u32
}

/// `SetHealthPercent`/`SetPowerPercent` shape:
/// `uint32(max * percent / 100)` in float.
fn set_percent(max: u32, percent: f32) -> u32 {
    #[allow(clippy::cast_precision_loss)]
    let value = max as f32 * percent / 100.0;
    value as u32
}

/// Chooses a display id (no game-event data): addon override, then
/// probability roll, then equal chance, then the box placeholder.
fn choose_display(
    info: &CreatureInfo,
    addon: Option<&CreatureDataAddon>,
    display: &DisplayResolver<'_>,
    rng: &mut dyn SpawnRng,
) -> (u32, f32) {
    if let Some(a) = addon {
        if a.display_id != 0 {
            return (a.display_id, (display.scale_for_display)(a.display_id));
        }
    }
    let mut index: Option<usize> = None;
    if info.display_total_probability != 0 {
        let roll = rng.urand(1, info.display_total_probability);
        let mut sum = 0u32;
        for (i, (&id, &chance)) in info
            .display_id
            .iter()
            .zip(info.display_probability.iter())
            .enumerate()
        {
            if id == 0 || chance == 0 {
                continue;
            }
            if roll > sum && roll <= sum + chance {
                index = Some(i);
                break;
            }
            sum += chance;
        }
    } else {
        let count = info.display_id.iter().take_while(|&&id| id != 0).count();
        if count > 0 {
            index = Some(rng.urand(0, count as u32 - 1) as usize);
        }
    }
    match index {
        Some(i) => {
            let display_id = info.display_id[i];
            let scale = if info.display_scale[i] == 0.0 {
                (display.scale_for_display)(display_id)
            } else {
                info.display_scale[i]
            };
            (display_id, scale)
        }
        None => (UNIT_DISPLAY_ID_BOX, 1.0),
    }
}

/// Chooses a display id without a spawn addon or game event (for
/// mount/transform aura handlers); returns `(display_id,
/// display_scale)`.
#[must_use]
pub fn choose_display_id_for_template(
    info: &CreatureInfo,
    display: &DisplayResolver<'_>,
    rng: &mut dyn SpawnRng,
) -> (u32, f32) {
    choose_display(info, None, display, rng)
}

/// Falls back to the input display when no other-gender addon applies.
#[must_use]
pub fn random_gender_display(
    addons: &mangos_world_data::spawn_support::DisplayInfoAddons,
    display_id: u32,
    rng: &mut dyn SpawnRng,
) -> u32 {
    random_gender_addon(addons, display_id, rng).map_or(display_id, |a| a.display_id)
}

/// 50% swap to the other-gender display when both addons exist.
fn random_gender_addon(
    addons: &mangos_world_data::spawn_support::DisplayInfoAddons,
    display_id: u32,
    rng: &mut dyn SpawnRng,
) -> Option<CreatureDisplayInfoAddon> {
    let minfo = addons.creature(display_id).copied()?;
    if minfo.display_id_other_gender != 0 && rng.urand(0, 1) == 0 {
        if let Some(other) = addons.creature(minfo.display_id_other_gender) {
            return Some(*other);
        }
    }
    Some(minfo)
}
