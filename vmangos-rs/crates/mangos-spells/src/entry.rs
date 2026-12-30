//! `SpellEntry` subset + the deterministic spell math (effect
//! value, cast time, duration, power cost, armor reduction,
//! stochastic rounding).
//! Spell mods, scripts, bonus coefficients and creature
//! level scaling are out of scope (the no-aura/no-spellpower
//! reduction of damage/healing bonuses is the identity, which
//! the map layer relies on and records).

use std::collections::{BTreeSet, HashMap, HashSet};

/// Dice/rounding source (inclusive-int / unit-float semantics;
/// values compatible, streams not bit-identical).
pub trait SpellRng {
    /// Inclusive random int in `[min, max]`.
    fn irand(&mut self, min: i32, max: i32) -> i32;
    /// Random float in `[0, 1)` for stochastic rounding.
    fn frand01(&mut self) -> f32;
}

/// One effect slot of a spell (indices 0..3).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpellEffectData {
    /// `Effect[]` (fields[62]).
    pub effect: u32,
    /// `EffectDieSides[]` (fields[65]).
    pub die_sides: i32,
    /// `EffectBaseDice[]` (fields[68]).
    pub base_dice: u32,
    /// `EffectDicePerLevel[]` (fields[71]).
    pub dice_per_level: f32,
    /// `EffectRealPointsPerLevel[]` (fields[74]).
    pub real_points_per_level: f32,
    /// `EffectBasePoints[]` (fields[77]).
    pub base_points: i32,
    /// `EffectBonusCoefficient[]` (fields[80]).
    pub bonus_coefficient: f32,
    /// `EffectMechanic[]` (fields[83]).
    pub mechanic: u32,
    /// `EffectImplicitTargetA[]` (fields[86]).
    pub implicit_target_a: u32,
    /// `EffectImplicitTargetB[]` (fields[89]).
    pub implicit_target_b: u32,
    /// `EffectRadiusIndex[]` (fields[92]).
    pub radius_index: u32,
    /// `EffectApplyAuraName[]` (fields[95]).
    pub apply_aura_name: u32,
    /// `EffectAmplitude[]` (fields[98]), with the
    /// load-time 5000 default already applied.
    pub amplitude: u32,
    /// `EffectMultipleValue[]` (fields[101]).
    pub multiple_value: f32,
    /// `EffectChainTarget[]` (fields[104]).
    pub chain_target: u32,
    /// `EffectItemType[]` (fields[107]); for modifier
    /// auras this is the spell-family affect mask.
    pub item_type: u64,
    /// `EffectMiscValue[]` (fields[110]).
    pub misc_value: i32,
    /// `EffectTriggerSpell[]` (fields[113]).
    pub trigger_spell: u32,
    /// `EffectPointsPerComboPoint[]` (fields[116]).
    pub points_per_combo_point: f32,
    /// `DmgMultiplier[]` (fields[143]).
    pub dmg_multiplier: f32,
}

/// `SpellEntry` subset (field indices in doc comments are the
/// load columns).
#[derive(Clone, Debug, PartialEq)]
pub struct SpellEntry {
    pub id: u32,
    /// fields[2] (`SpellSchools`).
    pub school: u32,
    /// fields[3].
    pub category: u32,
    /// fields[5].
    pub dispel: u32,
    /// fields[6].
    pub mechanic: u32,
    /// fields[7..12].
    pub attributes: u32,
    pub attributes_ex: u32,
    pub attributes_ex2: u32,
    pub attributes_ex3: u32,
    pub attributes_ex4: u32,
    /// fields[12] (`Stances` shapeshift-form mask).
    pub stances: u32,
    /// fields[13] (`StancesNot` shapeshift-form mask).
    pub stances_not: u32,
    /// fields[14] (target mask bits).
    pub targets: u32,
    /// fields[15] (`targetCreatureType` mask;
    /// 0 = any creature type).
    pub target_creature_type: u32,
    /// fields[16] (`RequiresSpellFocus`; 0 = no focus, the
    /// focus gate arm is skipped).
    pub requires_spell_focus: u32,
    /// fields[17] (`casterAuraState` column).
    pub caster_aura_state: u32,
    /// fields[18] (`targetAuraState` column).
    pub target_aura_state: u32,
    /// fields[19].
    pub casting_time_index: u32,
    /// fields[20].
    pub recovery_time: u32,
    /// fields[21].
    pub category_recovery_time: u32,
    /// fields[22..25].
    pub interrupt_flags: u32,
    pub aura_interrupt_flags: u32,
    pub channel_interrupt_flags: u32,
    /// fields[25..28].
    pub proc_flags: u32,
    pub proc_chance: u32,
    pub proc_charges: u32,
    /// fields[28..31].
    pub max_level: u32,
    pub base_level: u32,
    pub spell_level: u32,
    /// fields[31].
    pub duration_index: u32,
    /// fields[32].
    pub power_type: u32,
    /// fields[33..37].
    pub mana_cost: u32,
    pub mana_cost_per_level: u32,
    pub mana_per_second: u32,
    pub mana_per_second_per_level: u32,
    /// fields[37].
    pub range_index: u32,
    /// fields[38] (projectile speed; > 0 makes the spell
    /// delayed — unsupported).
    pub speed: f32,
    /// fields[40].
    pub stack_amount: u32,
    /// fields[41..43] (`Totem[2]`): item entries that
    /// must be in the caster's inventory.
    pub totems: [u32; 2],
    /// fields[43..51] (`Reagent[8]`): item entries
    /// consumed per cast (<= 0 = none).
    pub reagents: [i32; 8],
    /// fields[51..59] (`ReagentCount[8]`).
    pub reagent_counts: [u32; 8],
    /// Effect slots 0..3.
    pub effects: [SpellEffectData; 3],
    /// fields[119].
    pub spell_visual: u32,
    /// fields[121] (`SpellIconID`; dummy-proc and
    /// proc-event icon gates key on it).
    pub spell_icon_id: u32,
    /// fields[122] (`activeIconID`; the hunter-aspect
    /// gate keys on the value 122, `SpellEntry.cpp`
    /// `GetSpellSpecific`).
    pub active_icon_id: u32,
    /// fields[132].
    pub mana_cost_percentage: u32,
    /// fields[133..135].
    pub start_recovery_category: u32,
    pub start_recovery_time: u32,
    /// fields[137..139].
    pub spell_family_name: u32,
    pub spell_family_flags: u64,
    /// fields[139].
    pub max_affected_targets: u32,
    /// fields[140].
    pub dmg_class: u32,
    /// fields[141].
    pub prevention_type: u32,
    /// fields[149].
    pub custom: u32,
    /// fields[124] (diagnostics only).
    pub name: String,
    /// `spell_template.script_name` (spell/aura script binding).
    pub script_name: String,
    /// fields[59] (`EquippedItemClass`; -1 = any item
    /// class, `Item.cpp:939`).
    pub equipped_item_class: i32,
    /// fields[60] (`EquippedItemSubClassMask`; 0 = any
    /// subclass).
    pub equipped_item_subclass_mask: u32,
    /// fields[61] (`EquippedItemInventoryTypeMask`;
    /// 0 = any inventory type).
    pub equipped_item_inventory_mask: u32,
}

impl Default for SpellEntry {
    fn default() -> Self {
        Self {
            id: 0,
            school: 0,
            category: 0,
            dispel: 0,
            mechanic: 0,
            attributes: 0,
            attributes_ex: 0,
            attributes_ex2: 0,
            attributes_ex3: 0,
            attributes_ex4: 0,
            stances: 0,
            stances_not: 0,
            targets: 0,
            target_creature_type: 0,
            requires_spell_focus: 0,
            caster_aura_state: 0,
            target_aura_state: 0,
            casting_time_index: 0,
            recovery_time: 0,
            category_recovery_time: 0,
            interrupt_flags: 0,
            aura_interrupt_flags: 0,
            channel_interrupt_flags: 0,
            proc_flags: 0,
            proc_chance: 0,
            proc_charges: 0,
            max_level: 0,
            base_level: 0,
            spell_level: 0,
            duration_index: 0,
            power_type: 0,
            mana_cost: 0,
            mana_cost_per_level: 0,
            mana_per_second: 0,
            mana_per_second_per_level: 0,
            range_index: 0,
            speed: 0.0,
            stack_amount: 0,
            totems: [0; 2],
            reagents: [0; 8],
            reagent_counts: [0; 8],
            effects: [SpellEffectData::default(); 3],
            spell_visual: 0,
            spell_icon_id: 0,
            active_icon_id: 0,
            mana_cost_percentage: 0,
            start_recovery_category: 0,
            start_recovery_time: 0,
            spell_family_name: 0,
            spell_family_flags: 0,
            max_affected_targets: 0,
            dmg_class: 0,
            prevention_type: 0,
            custom: 0,
            name: String::new(),
            script_name: String::new(),
            // -1 = any item class (`Item.cpp:939`).
            equipped_item_class: -1,
            equipped_item_subclass_mask: 0,
            equipped_item_inventory_mask: 0,
        }
    }
}

/// `SpellCastTimes.dbc` row (`niii`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CastTimeEntry {
    pub cast_time: i32,
    pub cast_time_per_level: i32,
    pub min_cast_time: i32,
}

/// `SpellDuration.dbc` row (`niii`):
/// (`Duration`, `DurationPerLevel`, `MaxDuration`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DurationEntry {
    pub duration: i32,
    pub duration_per_level: i32,
    pub max_duration: i32,
}

/// `SpellRange.dbc` row (`nff...`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RangeEntry {
    pub min: f32,
    pub max: f32,
}

/// The DBC aux tables the slice reads.
#[derive(Clone, Debug, Default)]
pub struct SpellDbcTables {
    pub cast_times: HashMap<u32, CastTimeEntry>,
    pub durations: HashMap<u32, DurationEntry>,
    pub ranges: HashMap<u32, RangeEntry>,
    /// `SpellRadius.dbc` first radius column.
    pub radii: HashMap<u32, f32>,
}

impl SpellEntry {
    /// Duration in ms (abs of column 0, -1 stays -1).
    #[must_use]
    pub fn duration_ms(&self, tables: &SpellDbcTables) -> i32 {
        match tables.durations.get(&self.duration_index) {
            None => 0,
            Some(d) if d.duration == -1 => -1,
            Some(d) => d.duration.abs(),
        }
    }

    /// Max duration in ms (abs of column 0, -1 stays -1).
    #[must_use]
    pub fn max_duration_ms(&self, tables: &SpellDbcTables) -> i32 {
        match tables.durations.get(&self.duration_index) {
            None => 0,
            Some(d) if d.max_duration == -1 => -1,
            Some(d) => d.max_duration.abs(),
        }
    }

    /// Duration subset (no combo points, no spell mods, no aura
    /// script).
    #[must_use]
    pub fn calculate_duration_ms(&self, tables: &SpellDbcTables) -> i32 {
        self.duration_ms(tables)
    }

    /// Combo-point duration scaling toward max duration
    /// (`SpellEntry::CalculateDuration`, `SpellEntry.cpp:724-730`,
    /// clamp `:741-742`): a player-held combo count scales a
    /// non-permanent duration toward max —
    /// `raw + (max - raw) * combo / 5` in integer math. Skipped
    /// on negative raws (which keep the pinned passthrough,
    /// `-1` included), on equal rows, and at 0 combo points
    /// (identity, so combo-free behavior is untouched). A
    /// scaling that lands below 0 clamps to 0; the upper end
    /// saturates at `i32::MAX` (unreachable in traces).
    #[must_use]
    pub fn combo_scaled_duration_ms(&self, tables: &SpellDbcTables, combo_points: u8) -> i32 {
        let raw = self.calculate_duration_ms(tables);
        if raw < 0 {
            return raw;
        }
        let max = self.max_duration_ms(tables);
        if raw == max || combo_points == 0 {
            return raw;
        }
        let scaled =
            i64::from(raw) + (i64::from(max) - i64::from(raw)) * i64::from(combo_points) / 5;
        i32::try_from(scaled.clamp(0, i64::from(i32::MAX))).unwrap_or(i32::MAX)
    }

    /// Cast time subset: DBC row + per-level with rank 0 (no
    /// caster data — instant rows dominate the candidates),
    /// min-cast-time clamp, no cast-speed modifiers. This is the
    /// `GetCastTime(nullptr)` shape the bonus-coefficient path
    /// (`cast_time_for_bonus`) shares with C++; the cast path
    /// threads a real rank through [`SpellEntry::cast_time_ms_for_rank`].
    #[must_use]
    pub fn cast_time_ms(&self, tables: &SpellDbcTables) -> u32 {
        self.cast_time_ms_for_rank(tables, 0)
    }

    /// Cast time with an explicit oracle rank
    /// (`SpellEntry::GetCastTime`, `SpellEntry.cpp:480-482`):
    /// `castTime + perLevel * (rank / 5 - baseLevel)` floored at
    /// `minCastTime` and read as unsigned. `spell_rank` is the C++
    /// `Unit::GetSpellRank` value (creature level capped at
    /// `maxLevel * 5`, player skill value or 0 — callers pass 0
    /// for players since Rust models no skill values). A missing
    /// row is 0. Post-base spell mods, cast-speed scaling, and
    /// the ranged-slot `+500` all apply caller-side, as in C++.
    #[must_use]
    pub fn cast_time_ms_for_rank(&self, tables: &SpellDbcTables, spell_rank: u32) -> u32 {
        let Some(row) = tables.cast_times.get(&self.casting_time_index) else {
            return 0;
        };
        // Rank term uses C++ int division (`spellRank / 5`).
        #[allow(clippy::cast_possible_wrap)]
        let mut cast_time = row.cast_time
            + row.cast_time_per_level * (spell_rank as i32 / 5 - self.base_level as i32);
        cast_time = cast_time.max(row.min_cast_time);
        if cast_time > 0 { cast_time as u32 } else { 0 }
    }

    /// True when the spell dies with the form: stance-carrying
    /// spells (plus the verbatim 24864 special-case) unless
    /// explicitly allowed while unshifted or barred while
    /// shapeshifted.
    #[must_use]
    pub fn is_removed_on_shape_lost_spell(&self) -> bool {
        const ATTR_NOT_SHAPESHIFT: u32 = 0x0001_0000;
        const ATTR_EX2_ALLOW_WHILE_NOT_SHAPESHIFTED: u32 = 0x0008_0000;
        (self.stances != 0 || self.id == 24864)
            && self.attributes_ex2 & ATTR_EX2_ALLOW_WHILE_NOT_SHAPESHIFTED == 0
            && self.attributes & ATTR_NOT_SHAPESHIFT == 0
    }

    /// True for passive-like spells whose stance mask admits the
    /// form, (re)cast on form apply unless explicitly allowed while
    /// unshifted. The 24864 Cat special-case is verbatim (its
    /// passive lacks the expected stance bit).
    #[must_use]
    pub fn is_need_cast_spell_at_form_apply(&self, form: u8) -> bool {
        const ATTR_PASSIVE: u32 = 0x40;
        const ATTR_DO_NOT_DISPLAY: u32 = 0x80;
        const ATTR_EX2_ALLOW_WHILE_NOT_SHAPESHIFTED: u32 = 0x0008_0000;
        if self.attributes & (ATTR_PASSIVE | ATTR_DO_NOT_DISPLAY) == 0 || form == 0 {
            return false;
        }
        let stance_hit = self.stances & (1 << (form - 1)) != 0 || (self.id == 24864 && form == 1);
        stance_hit && self.attributes_ex2 & ATTR_EX2_ALLOW_WHILE_NOT_SHAPESHIFTED == 0
    }

    /// True for area-effect target ids.
    #[must_use]
    pub fn is_area_effect_target(target: u32) -> bool {
        matches!(
            target,
            7 | 8 | 15 | 16 | 20 | 24 | 28 | 30 | 31 | 33 | 34 | 37 | 52 | 56 | 61
        )
    }

    /// Max aura ticks (duration over amplitude, clamped).
    #[must_use]
    pub fn aura_max_ticks(&self, tables: &SpellDbcTables) -> u16 {
        use crate::defines::{aura as aura_type, effect};
        let mut dot_duration = self.duration_ms(tables);
        if dot_duration == 0 {
            return 1;
        }
        if dot_duration > 30000 {
            dot_duration = 30000;
        }
        for eff in &self.effects {
            if eff.effect == effect::APPLY_AURA
                && matches!(
                    eff.apply_aura_name,
                    aura_type::PERIODIC_DAMAGE
                        | aura_type::PERIODIC_HEAL
                        | aura_type::PERIODIC_LEECH
                )
            {
                if eff.amplitude != 0 {
                    #[allow(
                        clippy::cast_possible_truncation,
                        clippy::cast_possible_wrap,
                        clippy::cast_sign_loss
                    )]
                    return (dot_duration / eff.amplitude as i32) as u16;
                }
                break;
            }
        }
        6
    }

    /// Cast time for bonus scaling; `dot` marks damage-over-time
    /// spells.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn cast_time_for_bonus(&self, tables: &SpellDbcTables, dot: bool) -> u32 {
        use crate::defines::{aura as aura_type, effect};
        let channeled = self.is_channeled();
        let mut casting_time: u32 = if channeled {
            self.duration_ms(tables).max(0) as u32
        } else {
            self.cast_time_ms(tables)
        };
        casting_time = casting_time.clamp(1500, 7000);
        if dot && !channeled {
            casting_time = 3500;
        }
        let mut over_time = 0i32;
        let mut effects = 0u32;
        let mut direct_damage = false;
        let area_effect = self.effects.iter().any(|e| {
            Self::is_area_effect_target(e.implicit_target_a)
                || Self::is_area_effect_target(e.implicit_target_b)
        });
        for eff in &self.effects {
            match eff.effect {
                effect::SCHOOL_DAMAGE
                | effect::POWER_DRAIN
                | effect::HEALTH_LEECH
                | effect::ENVIRONMENTAL_DAMAGE
                | effect::POWER_BURN
                | effect::HEAL => direct_damage = true,
                effect::APPLY_AURA => match eff.apply_aura_name {
                    aura_type::PERIODIC_DAMAGE
                    | aura_type::PERIODIC_HEAL
                    | aura_type::PERIODIC_LEECH => {
                        let d = self.duration_ms(tables);
                        if d != 0 {
                            over_time = d;
                        }
                    }
                    aura_type::DUMMY | aura_type::MOD_DECREASE_SPEED => effects += 1,
                    aura_type::MOD_CONFUSE | aura_type::MOD_STUN | aura_type::MOD_ROOT => {
                        effects += 2;
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        if over_time > 0 && casting_time > 0 && direct_damage {
            let original = self.cast_time_ms(tables).clamp(1500, 7000);
            let pt_ot = (over_time as f32 / 15000.0)
                / ((over_time as f32 / 15000.0) + (original as f32 / 3500.0));
            if dot {
                casting_time = (casting_time as f32 * pt_ot) as u32;
            } else if pt_ot < 1.0 {
                casting_time = (casting_time as f32 * (1.0 - pt_ot)) as u32;
            } else {
                casting_time = 0;
            }
        }
        if area_effect {
            casting_time /= 2;
        }
        if self.effects.iter().any(|e| {
            e.effect == effect::HEALTH_LEECH
                || (e.effect == effect::APPLY_AURA
                    && e.apply_aura_name == aura_type::PERIODIC_LEECH)
        }) {
            casting_time /= 2;
        }
        for _ in 0..effects {
            casting_time = (casting_time as f32 * 0.95) as u32;
        }
        casting_time
    }

    /// Default bonus coefficient.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn default_coefficient(&self, tables: &SpellDbcTables, dot: bool) -> f32 {
        let mut dot_factor = 1.0f32;
        if dot {
            if !self.is_channeled() {
                dot_factor = self.duration_ms(tables) as f32 / 15000.0;
            }
            let ticks = self.aura_max_ticks(tables);
            if ticks != 0 {
                dot_factor /= f32::from(ticks);
            }
        }
        (self.cast_time_for_bonus(tables, dot) as f32 / 3500.0) * dot_factor
    }

    /// Custom coefficient subset: Seal of Command by id; shaman
    /// chain scaling needs the cast's target count (`chain_targets`
    /// <= 1 leaves coeff unchanged — the caller passes the modded
    /// multiplier via `chain_multiplier` when known).
    /// Seal of Righteousness is a permanent deviation at this seam:
    /// the oracle (`SpellEntry.cpp`
    /// `CalculateCustomCoefficient`) gates on family mask
    /// `0x8000000` plus `SpellIconID == 25` (both carried here)
    /// but then splits 0.10 vs 0.125 on the caster's mainhand
    /// weapon (`isOneHandedWeapon`), which no entry-side input
    /// provides — a single value would misprice half the cases.
    /// Wiring it needs the bonus seam (`damage.rs`
    /// `spell_bonus_with_coeffs`) to resolve the caster's
    /// equipped mainhand first.
    #[must_use]
    pub fn custom_coefficient(
        &self,
        coeff: f32,
        done_part: bool,
        chain_targets: u32,
        chain_multiplier: Option<f32>,
    ) -> f32 {
        const FAMILY_PALADIN: u32 = 10;
        const FAMILY_SHAMAN: u32 = 11;
        match self.spell_family_name {
            FAMILY_PALADIN if self.id == 20424 => {
                if done_part {
                    0.20
                } else {
                    0.29
                }
            }
            FAMILY_SHAMAN if self.spell_family_flags & 0x142 != 0 && chain_targets > 1 => {
                let multiplier = chain_multiplier.unwrap_or(self.effects[0].dmg_multiplier);
                let mut out = coeff;
                for _ in 1..chain_targets {
                    out *= multiplier;
                }
                out
            }
            _ => coeff,
        }
    }

    /// Level penalty (Nostalrius formula).
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn level_penalty(&self) -> f32 {
        let spell_level = self.spell_level;
        if spell_level == 0 || spell_level > 20 {
            return 1.0;
        }
        1.0 - ((20.0 - spell_level as f32) * 0.0375)
    }

    /// Max range from `SpellRange.dbc` (0 when the row is
    /// missing).
    #[must_use]
    pub fn range_max(&self, tables: &SpellDbcTables) -> f32 {
        tables.ranges.get(&self.range_index).map_or(0.0, |r| r.max)
    }

    /// Min range from `SpellRange.dbc` (0 when the row is
    /// missing; the oracle skips the min gate then,
    /// `Spell.cpp:7010`).
    #[must_use]
    pub fn range_min(&self, tables: &SpellDbcTables) -> f32 {
        tables.ranges.get(&self.range_index).map_or(0.0, |r| r.min)
    }

    /// Power cost subset: flat + ranked per-level
    /// (`manaCost + manaCostPerLevel * (rank / 5 - baseLevel)`,
    /// `Spell.cpp:7051`) + percentage arm on create mana for
    /// mana, create health for health, max power for the rest +
    /// the school flat modifier
    /// (`UNIT_FIELD_POWER_COST_MODIFIER + school`,
    /// `Spell.cpp:7080`) + creature-level scaling
    /// (`SPELL_ATTR_SCALES_WITH_CREATURE_LEVEL`,
    /// `Spell.cpp:7088-7089`) + the school percent
    /// multiplier (`UNIT_FIELD_POWER_COST_MULTIPLIER +
    /// school`, `Spell.cpp:7093`), floored at 0. No spell
    /// mods (`SPELLMOD_COST` applies between the flat mod
    /// and the scaling in the oracle, `:7084-7086`). The
    /// use-all-mana attribute drains the full pool (before
    /// the flat modifier, as in the oracle). `spell_rank`
    /// is the C++ `GetSpellRank` read: creature level
    /// capped at `maxLevel * 5` (`Unit.cpp:5332`), player
    /// skill value or 0 (`Player.cpp:20270`) — callers pass
    /// 0 for players since Rust models no skill values.
    /// `school_flat_mod` is the signed `GetInt32Value`
    /// read at the spell's school (aura maintenance of the
    /// field is unmodeled — the read only).
    /// `caster_level` is the C++ `caster->GetLevel()`
    /// read: uncapped, any unit kind (unlike the
    /// creature-gated rank) — callers pass `unit_level`.
    /// `school_pct_mult` is the `GetFloatValue` read at
    /// the spell's school (same read-only convention).
    ///
    /// FLOAT MODELING (14c): the oracle computes the
    /// divisor and quotient in `f32` (`1.117f`,
    /// `0.1327f`, left-associative) and truncates toward
    /// zero via `int32()`. The port does the same: `f32`
    /// arithmetic, `as i32` truncation. Rust `as`
    /// saturates where C++ `int32()` on inf/NaN is UB —
    /// reachable only at caster level 0, which C++
    /// `Unit`s never carry; a missing Rust record (level
    /// 0) falls through the `f32` math to 0 (`x / ±inf`,
    /// `NaN as i32`), and the Lean model pins the same 0
    /// explicitly. The Lean side models the computation
    /// in exact `Rat` (`f32`-as-`Rat` convention; binary
    /// rounding not modeled) with truncation toward zero
    /// (`ratTrunc`).
    ///
    /// FLOAT MODELING (14d): the oracle scales by
    /// `powerCost * (1.0f + mult)` in `f32` (the
    /// parenthesized sum first) and truncates toward zero
    /// via `int32()`, unconditionally — a zero field is
    /// the identity on every `f32`-exact cost. The port
    /// does the same (`as i32`); Lean mirrors in exact
    /// `Rat` with `ratTrunc`, after the scaling arm and
    /// before the floor.
    #[must_use]
    #[allow(clippy::too_many_arguments)] // one scalar per oracle input
    pub fn power_cost(
        &self,
        caster_power: u32,
        caster_max_power: u32,
        caster_health: u32,
        create_mana: u32,
        create_health: u32,
        spell_rank: u32,
        school_flat_mod: i32,
        caster_level: u32,
        school_pct_mult: f32,
    ) -> u32 {
        const ATTR_EX_USE_ALL_MANA: u32 = 0x0000_0002;
        const ATTR_SCALES_WITH_CREATURE_LEVEL: u32 = 0x0008_0000;
        if self.attributes_ex & ATTR_EX_USE_ALL_MANA != 0 {
            return if self.power_type == crate::defines::power::HEALTH {
                caster_health
            } else {
                caster_power
            };
        }
        #[allow(clippy::cast_possible_wrap)]
        let mut cost: i32 = self.mana_cost as i32
            + self.mana_cost_per_level as i32 * (spell_rank as i32 / 5 - self.base_level as i32);
        if self.mana_cost_percentage != 0 {
            let base = match self.power_type {
                p if p == crate::defines::power::HEALTH => create_health,
                p if p == crate::defines::power::MANA => create_mana,
                _ => caster_max_power,
            };
            #[allow(clippy::cast_possible_wrap)]
            {
                cost += (base * self.mana_cost_percentage / 100) as i32;
            }
        }
        cost += school_flat_mod;
        if self.attributes & ATTR_SCALES_WITH_CREATURE_LEVEL != 0 {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            {
                cost = (cost as f32
                    / (1.117_f32 * self.spell_level as f32 / caster_level as f32 - 0.1327_f32))
                    as i32;
            }
        }
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        {
            cost = (cost as f32 * (1.0_f32 + school_pct_mult)) as i32;
        }
        if cost < 0 { 0 } else { cost as u32 }
    }

    /// Effect value subset: no spell mods, no combo target check
    /// beyond the points themselves; creature-level scaling lives
    /// in `creature_level_scaled` (needs the CLS store). Returns
    /// the float value; callers truncate for aura amounts.
    #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
    pub fn calculate_effect_value(
        &self,
        effect_index: usize,
        caster_level: u32,
        combo_points: u8,
        rng: &mut dyn SpellRng,
    ) -> f32 {
        self.calculate_effect_value_bp(effect_index, caster_level, combo_points, rng, None)
    }

    /// As [`Self::calculate_effect_value`], with a custom
    /// base-points override: the value starts at `bp - baseDice`,
    /// then the usual level/dice/combo math runs.
    #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
    pub fn calculate_effect_value_bp(
        &self,
        effect_index: usize,
        caster_level: u32,
        combo_points: u8,
        rng: &mut dyn SpellRng,
        bp: Option<i32>,
    ) -> f32 {
        let eff = &self.effects[effect_index];
        #[allow(clippy::cast_possible_wrap)]
        let mut level = caster_level as i32;
        if level > self.max_level as i32 && self.max_level > 0 {
            level = self.max_level as i32;
        } else if level < self.base_level as i32 {
            level = self.base_level as i32;
        }
        level -= self.spell_level as i32;

        #[allow(clippy::cast_possible_wrap)]
        let base_dice = eff.base_dice as i32;
        #[allow(clippy::cast_precision_loss)]
        let mut value = bp.map_or(eff.base_points as f32, |bp| (bp - base_dice) as f32);
        value += level as f32 * eff.real_points_per_level;
        #[allow(clippy::cast_possible_truncation)]
        let random_points = (eff.die_sides as f32 + level as f32 * eff.dice_per_level) as i32;
        match random_points {
            0 | 1 => value += base_dice as f32,
            _ => {
                let rand = if base_dice >= random_points {
                    rng.irand(random_points, base_dice)
                } else {
                    rng.irand(base_dice, random_points)
                };
                value += rand as f32;
            }
        }
        if eff.points_per_combo_point != 0.0 {
            value += eff.points_per_combo_point * f32::from(combo_points);
        }
        value
    }

    /// Creature-level scaling tail: rescales by the class-1
    /// melee-damage ratio between caster level and spell level.
    /// `cls_melee_damage(level)` supplies the store.
    #[must_use]
    pub fn creature_level_scaled(
        &self,
        effect_index: usize,
        value: f32,
        caster_level: u32,
        cls_melee_damage: &dyn Fn(u32) -> f32,
    ) -> f32 {
        use crate::defines::{aura as aura_type, effect};
        const ATTR_SCALES_WITH_CREATURE_LEVEL: u32 = 0x0008_0000;
        let eff = &self.effects[effect_index];
        if self.attributes & ATTR_SCALES_WITH_CREATURE_LEVEL == 0
            || self.spell_level == 0
            || eff.effect == effect::WEAPON_PERCENT_DAMAGE
            || eff.effect == effect::KNOCK_BACK
            || (eff.effect == effect::APPLY_AURA
                && eff.apply_aura_name == aura_type::MOD_DECREASE_SPEED)
        {
            return value;
        }
        let power_spell = cls_melee_damage(self.spell_level);
        if power_spell == 0.0 {
            return value;
        }
        value * (cls_melee_damage(caster_level) / power_spell)
    }

    /// Simple value: base points + base dice (sign/power
    /// comparisons).
    #[must_use]
    pub fn simple_value(&self, effect_index: usize) -> i32 {
        let eff = &self.effects[effect_index];
        #[allow(clippy::cast_possible_wrap)]
        {
            eff.base_points + eff.base_dice as i32
        }
    }
}

/// Stochastic rounding for non-negative damage (copysign floor
/// formula).
pub fn ditheru(v: f32, rng: &mut dyn SpellRng) -> u32 {
    let magnitude = (v.abs() + rng.frand01()).floor();
    if magnitude <= 0.0 {
        0
    } else {
        #[allow(clippy::cast_possible_truncation)]
        {
            magnitude as u32
        }
    }
}

/// Signed stochastic rounding (truncated copysign floor
/// formula).
pub fn dither(v: f32, rng: &mut dyn SpellRng) -> i32 {
    let magnitude = (v.abs() + rng.frand01()).floor();
    #[allow(clippy::cast_possible_truncation)]
    let m = magnitude as i32;
    if v < 0.0 { -m } else { m }
}

/// Armor-reduced damage with attacker penetration.
/// `penetration` is the attacker's live
/// `MOD_TARGET_RESISTANCE` NORMAL-mask sum (usually
/// negative), added to armor before the floor
/// (`SpellCaster.cpp:856-861`). `damage` is the
/// already-truncated value; minimum 1.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn armor_reduced_damage(
    damage: f32,
    victim_armor: i32,
    penetration: i32,
    attacker_level: u32,
) -> f32 {
    let armor = (victim_armor as f32 + penetration as f32).max(0.0);
    let mut tmp = 0.1 * armor / (8.5 * attacker_level as f32 + 40.0);
    tmp /= 1.0 + tmp;
    tmp = tmp.clamp(0.0, 0.75);
    let new_damage = damage - damage * tmp;
    if new_damage > 1.0 { new_damage } else { 1.0 }
}

/// Spell-mod composition: flat sums add to the base, then the
/// percent sum scales the sum —
/// `base + ((base + flat) * pct / 100 + flat)`.
#[must_use]
pub fn spell_mod_apply(base: f32, flat: f32, pct: f32) -> f32 {
    base + ((base + flat) * pct / 100.0 + flat)
}

/// True for targets that expect an explicit unit in the cast
/// packet (not auto-selected).
#[must_use]
pub fn is_explicit_positive_target(target_a: u32) -> bool {
    use crate::defines::target as t;
    matches!(
        target_a,
        t::UNIT_FRIEND
            | t::UNIT_PARTY
            | t::UNIT_FRIEND_CHAIN_HEAL
            | t::UNIT_RAID
            | t::UNIT_RAID_AND_CLASS
    )
}

/// True for friendly area enumerations.
#[must_use]
pub fn is_area_positive_target(target: u32) -> bool {
    use crate::defines::target as t;
    matches!(
        target,
        t::ENUM_UNITS_PARTY_WITHIN_CASTER_RANGE
            | t::ENUM_UNITS_FRIEND_AOE_AT_SRC_LOC
            | t::ENUM_UNITS_FRIEND_AOE_AT_DEST_LOC
            | t::ENUM_UNITS_PARTY_AOE_AT_SRC_LOC
            | t::ENUM_UNITS_PARTY_AOE_AT_DEST_LOC
            | t::UNIT_FRIEND_AND_PARTY
            | t::ENUM_UNITS_RAID_WITHIN_CASTER_RANGE
            | t::UNIT_RAID_AND_CLASS
    )
}

/// True for positive targets (enemy shapes return false).
#[must_use]
pub fn is_positive_target(target_a: u32, target_b: u32) -> bool {
    use crate::defines::target as t;
    match target_a {
        // UNIT_ENEMY, ENUM enemy AoE (src/dest/cone/
        // dynobj), LOCATION_CASTER_TARGET_POSITION.
        t::UNIT_ENEMY | 15 | 16 | 24 | 28 | 53 => return false,
        // LOCATION_CASTER_SRC: positive only for party/
        // friend/script AoE in B.
        22 => return matches!(target_b, 33 | 30 | 7),
        _ => {}
    }
    if target_b != 0 {
        return is_positive_target(target_b, 0);
    }
    true
}

impl SpellEntry {
    /// Positive-effect subset: custom bits, the producible
    /// aura-type arms, then the target-mode fallback and the
    /// debuff attribute. Family/dummy/script arms are a permanent
    /// deviation — out of scope (`SpellEntry.cpp:795`
    /// `IsPositiveEffect`): the Hellfire family gate, the dummy
    /// id set (net-o-matic, evil twin, the 27184..27203 unclear
    /// targets), trigger-spell recursion
    /// (`PERIODIC_TRIGGER_SPELL` needs the spell store;
    /// `ADD_TARGET_TRIGGER` is unconditionally positive in the
    /// oracle and stays out only as part of the unmodeled
    /// trigger set), mechanic-immunity misc sets, and spellmod
    /// misc sets. Victim-dependent dispel rides the `_for`
    /// variants below (EXC-GAT-19 CLOSED); the 0-argument form
    /// keeps the target-fallback deviation. All but the
    /// trigger-set exception need caster/victim context plus
    /// the spell store. The subset
    /// behavior that stays, consumed end to
    /// end by `spells.rs:427` (cast positivity),
    /// `dynobjects.rs:56` (trap friendliness), `combo.rs:145`
    /// (missed-caster propagation), `cast.rs:803/841` (aura
    /// gates), `aura.rs` (stack/refresh positivity),
    /// `immunity.rs` (school and dispel gating), and `procs.rs`
    /// (helpful-spell proc gating), is therefore: custom-bit
    /// overrides, heal and max-health aura positivity,
    /// sign-dependent stat-aura positivity, single-stun/root/leech
    /// negativity (slows always negative here; the oracle spares
    /// non-debuff non-caster-self shapes), caster-self
    /// periodic-damage negativity, positive-target fallback, and
    /// the debuff-attribute veto.
    #[must_use]
    pub fn is_positive_effect(&self, effect_index: usize) -> bool {
        self.is_positive_effect_inner(effect_index, None)
    }

    /// Two-argument effect positivity (EXC-GAT-19 CLOSED; C++
    /// `IsPositiveEffect`, `SpellEntry.cpp:795-1008`): dispel
    /// reads the pair's friendliness (`IsFriendlyTo`,
    /// `:834-846`; the caller passes `!is_hostile_pair`);
    /// the `:837-842` charm/original-faction sub-arm is unported
    /// (no original-faction read in Rust); every other arm
    /// matches the 0-argument form.
    #[must_use]
    pub fn is_positive_effect_for(&self, effect_index: usize, friendly: bool) -> bool {
        self.is_positive_effect_inner(effect_index, Some(friendly))
    }

    fn is_positive_effect_inner(&self, effect_index: usize, friendly: Option<bool>) -> bool {
        use crate::defines::{aura, effect};
        const CUSTOM_NEGATIVE: u32 = 0x002;
        const CUSTOM_POSITIVE: u32 = 0x004;
        const ATTR_AURA_IS_DEBUFF: u32 = 0x0400_0000;
        if self.custom & CUSTOM_POSITIVE != 0 {
            return true;
        }
        if self.custom & CUSTOM_NEGATIVE != 0 {
            return false;
        }
        let eff = &self.effects[effect_index];
        match eff.effect {
            effect::HEAL => return true,
            effect::DISPEL => {
                if let Some(f) = friendly {
                    return f;
                }
            }
            effect::APPLY_AURA => match eff.apply_aura_name {
                aura::MOD_STAT => {
                    if self.simple_value(effect_index) < 0 {
                        return false;
                    }
                }
                aura::MOD_INCREASE_HEALTH => return true,
                aura::MOD_STUN => {
                    if effect_index == 0
                        && self.effects[1].effect == 0
                        && self.effects[2].effect == 0
                    {
                        return false;
                    }
                }
                aura::MOD_ROOT | aura::PERIODIC_DAMAGE_PERCENT => return false,
                aura::PERIODIC_DAMAGE
                    if eff.implicit_target_a == crate::defines::target::UNIT_CASTER =>
                {
                    return false;
                }
                _ => {}
            },
            _ => {}
        }
        if !is_positive_target(eff.implicit_target_a, eff.implicit_target_b) {
            return false;
        }
        if self.attributes & ATTR_AURA_IS_DEBUFF != 0 {
            return false;
        }
        true
    }

    /// Holder positivity: positive iff every applied effect is
    /// positive.
    #[must_use]
    pub fn is_positive_spell(&self) -> bool {
        (0..3).all(|i| self.effects[i].effect == 0 || self.is_positive_effect(i))
    }

    /// Two-argument holder positivity (EXC-GAT-19 CLOSED; C++
    /// `IsPositiveSpell`, `SpellEntry.cpp:783-793`): positive
    /// iff every applied effect is pair-positive. Matches the
    /// 0-argument form on dispel-free spells.
    #[must_use]
    pub fn is_positive_spell_for(&self, friendly: bool) -> bool {
        (0..3).all(|i| self.effects[i].effect == 0 || self.is_positive_effect_for(i, friendly))
    }

    /// True when either channeled attribute bit is set (0x04 or
    /// 0x40).
    #[must_use]
    pub fn is_channeled(&self) -> bool {
        self.attributes_ex & (0x0000_0004 | 0x0000_0040) != 0
    }

    /// True when either finishing-move attribute bit is set
    /// (`0x0010_0000` or `0x0040_0000`).
    #[must_use]
    pub fn needs_combo_points(&self) -> bool {
        self.attributes_ex & (0x0010_0000 | 0x0040_0000) != 0
    }

    /// True for the attribute-driven from-behind shape
    /// (`AttributesEx2 == 0x100000` with `AttributesEx 0x200`)
    /// or the `SPELL_CUSTOM_BEHIND_TARGET` (`0x040`) custom
    /// flag (`SpellEntry.h:867`); `Custom` rides the DB
    /// `customFlags` column (`SpellMgr.cpp:3782`), which this
    /// entry carries, so both halves are live.
    #[must_use]
    pub fn is_from_behind_only(&self) -> bool {
        const SPELL_CUSTOM_BEHIND_TARGET: u32 = 0x040;
        (self.attributes_ex2 == 0x0010_0000 && self.attributes_ex & 0x0000_0200 != 0)
            || self.custom & SPELL_CUSTOM_BEHIND_TARGET != 0
    }

    /// `HasAttribute(SPELL_ATTR_EX2_IGNORE_LINE_OF_SIGHT)`
    /// (`SpellDefines.h:855`, bit 2): the spell skips
    /// every cast-time LOS gate.
    #[must_use]
    pub fn ignore_line_of_sight(&self) -> bool {
        const SPELL_ATTR_EX2_IGNORE_LINE_OF_SIGHT: u32 = 0x0000_0004;
        self.attributes_ex2 & SPELL_ATTR_EX2_IGNORE_LINE_OF_SIGHT != 0
    }

    /// `IsDeathOnlySpell` (`SpellEntry.h:879`): the
    /// ghost-only shape (EX3 ghost bit), a dead-target
    /// cast mask arm, or the hardcoded BG "Waiting to
    /// Resurrect" spell 2584.
    #[must_use]
    pub fn is_death_only_spell(&self) -> bool {
        const SPELL_ATTR_EX3_ONLY_ON_GHOSTS: u32 = 0x0000_1000;
        const TARGET_FLAG_CORPSE_ENEMY: u32 = 0x0000_0200;
        const TARGET_FLAG_UNIT_DEAD: u32 = 0x0000_0400;
        const TARGET_FLAG_CORPSE_ALLY: u32 = 0x0000_8000;
        const WAITING_TO_RESURRECT: u32 = 2584;
        self.attributes_ex3 & SPELL_ATTR_EX3_ONLY_ON_GHOSTS != 0
            || self.targets
                & (TARGET_FLAG_CORPSE_ENEMY | TARGET_FLAG_UNIT_DEAD | TARGET_FLAG_CORPSE_ALLY)
                != 0
            || self.id == WAITING_TO_RESURRECT
    }

    /// `CanTargetDeadTarget` (`SpellEntry.h:881`):
    /// the EX2 dead-target bit or the death-only
    /// shape above.
    #[must_use]
    pub fn can_target_dead_target(&self) -> bool {
        const SPELL_ATTR_EX2_ALLOW_DEAD_TARGET: u32 = 0x0000_0001;
        self.attributes_ex2 & SPELL_ATTR_EX2_ALLOW_DEAD_TARGET != 0 || self.is_death_only_spell()
    }

    /// `CanTargetAliveState` (`SpellEntry.h:883-889`):
    /// death-only spells invert (they want the
    /// victim dead); every other spell takes a
    /// living victim, or a dead one with the EX2
    /// dead-target bit.
    #[must_use]
    pub fn can_target_alive_state(&self, alive: bool) -> bool {
        const SPELL_ATTR_EX2_ALLOW_DEAD_TARGET: u32 = 0x0000_0001;
        if self.is_death_only_spell() {
            !alive
        } else {
            alive || self.attributes_ex2 & SPELL_ATTR_EX2_ALLOW_DEAD_TARGET != 0
        }
    }

    /// `IsDeathPersistentSpell` (`SpellEntry.h:891`;
    /// the 1.12.1 arm): the EX3 death-persistent bit.
    /// Death-persistent auras both land on and survive
    /// dead victims.
    #[must_use]
    pub fn is_death_persistent_spell(&self) -> bool {
        const SPELL_ATTR_EX3_ALLOW_AURA_WHILE_DEAD: u32 = 0x0010_0000;
        self.attributes_ex3 & SPELL_ATTR_EX3_ALLOW_AURA_WHILE_DEAD != 0
    }
}

/// One skill-line-ability row (fields 0..14), as the trainer
/// gates consume it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillLineAbilityEntry {
    pub id: u32,
    pub skill_id: u32,
    pub spell_id: u32,
    pub race_mask: u32,
    pub class_mask: u32,
    pub req_skill_value: u32,
    pub forward_spell_id: u32,
    pub learn_on_get_skill: u32,
    pub max_value: u32,
    pub min_value: u32,
    pub req_train_points: u32,
}

/// `MAX_TALENT_RANK`.
pub const MAX_TALENT_RANK: usize = 5;

/// One talent row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TalentEntry {
    pub id: u32,
    pub tab: u32,
    pub row: u32,
    pub col: u32,
    pub rank_spells: [u32; MAX_TALENT_RANK],
    pub depends_on: u32,
    pub depends_on_rank: u32,
    pub depends_on_spell: u32,
}

/// A spell's place in a talent (talent id + 0-based rank
/// index).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TalentSpellPos {
    pub talent_id: u32,
    pub rank: u32,
}

/// Rank position of a spell within its chain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpellChainNode {
    pub prev: u32,
    pub first: u32,
    pub rank: u32,
    pub req: u32,
}

/// All loaded spells by id.
#[derive(Clone, Debug, Default)]
pub struct SpellStore {
    pub spells: HashMap<u32, SpellEntry>,
    pub tables: SpellDbcTables,
    /// `SkillLineAbility.dbc` rows in file order (chains derive
    /// from their forward links, trainer fit from masks).
    pub skill_line_abilities: Vec<SkillLineAbilityEntry>,
    /// Spell id -> chain node.
    pub spell_chains: HashMap<u32, SpellChainNode>,
    /// Talent rows by talent id.
    pub talents: HashMap<u32, TalentEntry>,
    /// Talent-tab class masks by tab id.
    pub talent_tabs: HashMap<u32, u32>,
    /// Spell id -> talent place.
    pub talent_spell_pos: HashMap<u32, TalentSpellPos>,
    /// `spell_proc_event` rows by aura spell id
    /// (rank-filled at load).
    pub proc_events: HashMap<u32, ProcEventEntry>,
    /// `spell_cone` arcs in radians (negative = back cone).
    pub cones: HashMap<u32, f32>,
    /// `spell_threat` rows by spell id (`SpellMgr.h:94`
    /// `SpellThreatEntry`).
    pub threats: HashMap<u32, SpellThreatEntry>,
    /// `spell_group` members by group id, in load order
    /// (`group_spell_id`, `spell_id`; `SpellMgr.cpp:496`).
    /// Negative entries name nested groups (`-group_id`);
    /// membership resolves them (see below). Written only
    /// by [`SpellStore::install_spell_groups`].
    pub spell_group_members: HashMap<u32, Vec<i32>>,
    /// Spell -> groups it belongs to, ascending
    /// (`mSpellSpellGroup`; nested groups resolved at
    /// install, like `LoadSpellGroups`).
    pub spell_group_membership: HashMap<u32, Vec<u32>>,
    /// `spell_group_stack_rules` by group id
    /// (`mSpellGroupStack`).
    pub spell_group_stack: HashMap<u32, u8>,
}

/// One `spell_threat` row (`SpellMgr.h:94-99`):
/// flat bonus threat, damage/heal threat multiplier,
/// and attack-power-scaled bonus.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpellThreatEntry {
    pub threat: f32,
    pub multiplier: f32,
    pub ap_bonus: f32,
}

/// One `spell_proc_event` row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProcEventEntry {
    pub school_mask: u32,
    pub spell_family_name: u32,
    pub spell_family_mask: [u64; 3],
    pub proc_flags: u32,
    pub proc_ex: u32,
    pub ppm_rate: f32,
    pub custom_chance: f32,
    /// Hidden cooldown applied to the *triggered*
    /// spell (ms).
    pub cooldown: u32,
}

/// Derives spell chains: talent chains are seeded first
/// (multi-rank talents only), then rank chains derive from the
/// `SkillLineAbility` forward links (the ability pass never
/// overwrites an existing node). The `spell_chain` DB overlay
/// composes over this result.
#[must_use]
#[allow(clippy::implicit_hasher)] // store maps use the default hasher throughout
pub fn derive_spell_chains(
    spells: &HashMap<u32, SpellEntry>,
    abilities: &[SkillLineAbilityEntry],
    talents: &HashMap<u32, TalentEntry>,
) -> HashMap<u32, SpellChainNode> {
    let mut chains: HashMap<u32, SpellChainNode> = HashMap::new();
    // Talent seeding.
    for talent in talents.values() {
        if talent.rank_spells[1] == 0 {
            continue;
        }
        for (j, &spell_id) in talent.rank_spells.iter().enumerate() {
            if spell_id == 0 || !spells.contains_key(&spell_id) {
                continue;
            }
            chains.insert(
                spell_id,
                SpellChainNode {
                    prev: if j > 0 { talent.rank_spells[j - 1] } else { 0 },
                    first: talent.rank_spells[0],
                    rank: u32::try_from(j).unwrap_or(0) + 1,
                    req: 0,
                },
            );
        }
    }
    let ability_spells: std::collections::HashSet<u32> =
        abilities.iter().map(|ability| ability.spell_id).collect();
    // forward -> prev, one link per spell (first consistent link
    // wins).
    let mut prev_of: HashMap<u32, u32> = HashMap::new();
    for ability in abilities {
        let spell_id = ability.spell_id;
        if !spells.contains_key(&spell_id) {
            continue;
        }
        let mut forward_id = ability.forward_spell_id;
        if spell_id == 2366 {
            forward_id = 2368;
        }
        if spell_id == 20154 || forward_id == 0 {
            continue;
        }
        if !spells.contains_key(&forward_id) || !ability_spells.contains(&forward_id) {
            continue;
        }
        prev_of.entry(forward_id).or_insert(spell_id);
    }

    let mut chains: HashMap<u32, SpellChainNode> = HashMap::new();
    for (&spell_id, &prev_id) in &prev_of {
        if chains.contains_key(&spell_id) {
            continue;
        }
        // Walk to the chain root; recursion depth cap is 30.
        let mut path = vec![spell_id];
        let mut cursor = prev_id;
        let mut depth = 0;
        while depth < 30 {
            path.push(cursor);
            match prev_of.get(&cursor) {
                Some(&next) => {
                    cursor = next;
                    depth += 1;
                }
                None => break,
            }
        }
        let first = *path.last().unwrap_or(&spell_id);
        let len = u32::try_from(path.len()).unwrap_or(u32::MAX);
        for (index, &id) in path.iter().enumerate() {
            let rank = len - u32::try_from(index).unwrap_or(0);
            let prev = if rank <= 1 {
                0
            } else {
                path.get(index + 1).copied().unwrap_or(0)
            };
            chains.entry(id).or_insert(SpellChainNode {
                prev,
                first,
                rank,
                req: 0,
            });
        }
    }
    chains
}

impl SpellStore {
    /// Every ability row naming this spell, file order.
    pub fn abilities_for_spell(
        &self,
        spell_id: u32,
    ) -> impl Iterator<Item = &SkillLineAbilityEntry> {
        self.skill_line_abilities
            .iter()
            .filter(move |ability| ability.spell_id == spell_id)
    }

    /// Chain membership, `None` when the spell is not ranked.
    #[must_use]
    pub fn chain_node(&self, spell_id: u32) -> Option<&SpellChainNode> {
        self.spell_chains.get(&spell_id)
    }

    /// Rank of a spell, 0 for unranked spells.
    #[must_use]
    pub fn spell_rank(&self, spell_id: u32) -> u32 {
        self.spell_chains.get(&spell_id).map_or(0, |node| node.rank)
    }

    /// First spell of the chain, or the spell itself when
    /// unranked (`GetFirstSpellInChain`, `SpellMgr.h:476`).
    #[must_use]
    pub fn first_spell_in_chain(&self, spell_id: u32) -> u32 {
        self.spell_chains
            .get(&spell_id)
            .map_or(spell_id, |node| node.first)
    }

    /// Installs `spell_group` rows + `spell_group_stack_rules`
    /// rows (`LoadSpellGroups` + `LoadSpellGroupStackRules`,
    /// `SpellMgr.cpp:488-618`): the single build path for the
    /// DB loader and the test fixtures. `rows` must arrive in
    /// load order (`group_id`, `group_spell_id`, `spell_id`);
    /// member order inside a group is rank order (later =
    /// more powerful). Drops rows exactly like C++: member
    /// spells with no entry, nested refs to unknown groups,
    /// rules `>= MAX`, and rules for groups left with no
    /// rows. Rules decode as `u32` (C++ `GetUInt32`) so a
    /// corrupt wide value skips instead of failing the
    /// load. Replaces any previous install.
    pub fn install_spell_groups(&mut self, rows: &[(u32, i32)], rules: &[(u32, u32)]) {
        use crate::defines::group_stack_rule;
        self.spell_group_members.clear();
        self.spell_group_membership.clear();
        self.spell_group_stack.clear();
        // The group set covers every raw row, even ones the
        // sweep below drops (`:507-520`).
        let mut groups: BTreeSet<u32> = BTreeSet::new();
        let mut kept: Vec<(u32, i32)> = Vec::with_capacity(rows.len());
        for &(group_id, spell_id) in rows {
            groups.insert(group_id);
            kept.push((group_id, spell_id));
        }
        // Validity sweep (`:522-552`).
        kept.retain(|&(_, spell_id)| {
            if spell_id < 0 {
                // Nested ref: the named group must exist
                // (`:524-533`).
                groups.contains(&spell_id.unsigned_abs())
            } else {
                // `spell_id >= 0`, so the cast is exact.
                self.spells.contains_key(&(spell_id as u32))
            }
        });
        for (group_id, spell_id) in kept {
            self.spell_group_members
                .entry(group_id)
                .or_default()
                .push(spell_id);
        }
        // Reverse map over the ascending group set
        // (`:554-564`): nested groups resolve through the
        // recursive expansion, so each spell's groups land
        // ascending.
        for &group_id in &groups {
            let mut found: BTreeSet<u32> = BTreeSet::new();
            let mut visited: HashSet<u32> = HashSet::new();
            Self::collect_group_spells(
                &self.spell_group_members,
                group_id,
                &mut found,
                &mut visited,
            );
            for spell in found {
                self.spell_group_membership
                    .entry(spell)
                    .or_default()
                    .push(group_id);
            }
        }
        // Rules (`:589-613`): later rows overwrite, like the
        // C++ map assignment.
        for &(group_id, rule) in rules {
            if rule >= u32::from(group_stack_rule::MAX) {
                continue;
            }
            if self
                .spell_group_members
                .get(&group_id)
                .is_none_or(Vec::is_empty)
            {
                continue;
            }
            // `rule < MAX`, so the narrowing cast is exact.
            self.spell_group_stack.insert(group_id, rule as u8);
        }
    }

    /// Recursive member expansion for one group
    /// (`GetSetOfSpellsInSpellGroup`, `SpellMgr.h:292-311`):
    /// negative entries recurse into the named group;
    /// `visited` breaks reference cycles exactly like the
    /// C++ `usedGroups` set.
    fn collect_group_spells(
        members: &HashMap<u32, Vec<i32>>,
        group_id: u32,
        found: &mut BTreeSet<u32>,
        visited: &mut HashSet<u32>,
    ) {
        if !visited.insert(group_id) {
            return;
        }
        let Some(list) = members.get(&group_id) else {
            return;
        };
        for &member in list {
            if member < 0 {
                Self::collect_group_spells(members, member.unsigned_abs(), found, visited);
            } else {
                // `member >= 0`, so the cast is exact.
                found.insert(member as u32);
            }
        }
    }

    /// Group stack rule shared by two spells
    /// (`CheckSpellGroupStackRules`, `SpellMgr.h:313-340`):
    /// both ids collapse to first-in-chain (same chain =
    /// no rule), then the lowest common group carrying a
    /// rule wins. Returns the rule + group, or `None` for
    /// `DEFAULT` (C++ returns 0 with an unread group).
    #[must_use]
    pub fn check_spell_group_stack_rules(
        &self,
        spell_id_1: u32,
        spell_id_2: u32,
    ) -> Option<(u8, u32)> {
        use crate::defines::group_stack_rule;
        let first_1 = self.first_spell_in_chain(spell_id_1);
        let first_2 = self.first_spell_in_chain(spell_id_2);
        if first_1 == first_2 {
            return None;
        }
        let groups_1: &[u32] = self
            .spell_group_membership
            .get(&first_1)
            .map_or(&[], Vec::as_slice);
        // Both lists ascend, so the common groups surface
        // ascending, like the C++ `std::set` iteration; an
        // explicit `DEFAULT` entry does not stop the search
        // (`:336-337`).
        groups_1.iter().find_map(|&group| {
            let in_2 = self
                .spell_group_membership
                .get(&first_2)
                .is_some_and(|groups| groups.contains(&group));
            if !in_2 {
                return None;
            }
            self.spell_group_stack
                .get(&group)
                .and_then(|&rule| (rule != group_stack_rule::DEFAULT).then_some((rule, group)))
        })
    }

    /// Spell-group stack veto (`SpellMgr.cpp:868`): true when
    /// the pair shares a group carrying a stack rule, in
    /// which case `is_no_stack_spell_due_to_spell` stands
    /// down (the scan's group arm owns the pair instead).
    /// JEF-535 arm2; called FIRST by the predicate,
    /// mirroring the C++ pre-check position.
    #[must_use]
    pub fn spell_group_stack_veto(&self, new_id: u32, held_id: u32) -> bool {
        self.check_spell_group_stack_rules(new_id, held_id)
            .is_some()
    }

    /// True when `powerful_spell` actually outranks
    /// `other_spell`: the stronger member appears LATER in
    /// the group list (`IsMorePowerfulSpell`,
    /// `SpellMgr.h:350-364`). Callers guarantee both spells
    /// are members; with neither present C++ asserts in
    /// debug and falls through to true in release — this
    /// port returns true (release behavior), which only
    /// arises when the group lists first ranks but the
    /// combatants are higher ranks.
    #[must_use]
    pub fn is_more_powerful_spell(
        &self,
        powerful_spell: u32,
        other_spell: u32,
        group: u32,
    ) -> bool {
        let Some(members) = self.spell_group_members.get(&group) else {
            return true;
        };
        let (Ok(powerful), Ok(other)) = (i32::try_from(powerful_spell), i32::try_from(other_spell))
        else {
            return true;
        };
        for &member in members {
            if member == powerful {
                return false;
            }
            if member == other {
                return true;
            }
        }
        true
    }

    /// `POWERFULL_CHAIN` groups holding `spell_id`,
    /// ascending (the collection loop shared by
    /// `ListMorePowerfulSpells` and
    /// `ListLessPowerfulSpells`, `SpellMgr.cpp:625-640` +
    /// `:669-683`).
    fn powerful_chain_groups_for(&self, spell_id: u32) -> Vec<u32> {
        use crate::defines::group_stack_rule;
        let Ok(target) = i32::try_from(spell_id) else {
            return Vec::new();
        };
        let mut groups: Vec<u32> = self
            .spell_group_members
            .iter()
            .filter(|(_, members)| members.contains(&target))
            .map(|(&group, _)| group)
            .filter(|group| {
                self.spell_group_stack.get(group) == Some(&group_stack_rule::POWERFULL_CHAIN)
            })
            .collect();
        groups.sort_unstable();
        groups
    }

    /// Spells ranked ABOVE `spell_id` in its
    /// `POWERFULL_CHAIN` groups: group-ascending, members
    /// after the first occurrence (`ListMorePowerfulSpells`,
    /// `SpellMgr.cpp:620-661`). Empty when the spell lists
    /// nowhere (C++ returns false).
    #[must_use]
    pub fn list_more_powerful_spells(&self, spell_id: u32) -> Vec<u32> {
        let Ok(target) = i32::try_from(spell_id) else {
            return Vec::new();
        };
        let mut list = Vec::new();
        for group in self.powerful_chain_groups_for(spell_id) {
            let Some(members) = self.spell_group_members.get(&group) else {
                continue;
            };
            // The first occurrence flips the gate;
            // everything after it lists (later duplicates
            // included, `:650-656`).
            let mut passed = false;
            for &member in members {
                if !passed {
                    if member == target {
                        passed = true;
                    }
                    continue;
                }
                // `push_back(int32)` into `vector<uint32>`
                // wraps negatives; `as` wraps identically.
                list.push(member as u32);
            }
        }
        list
    }

    /// Spells ranked BELOW `spell_id` in its
    /// `POWERFULL_CHAIN` groups: group-ascending, members
    /// before the first occurrence (`ListLessPowerfulSpells`,
    /// `SpellMgr.cpp:663-698`). Empty when the spell lists
    /// nowhere (C++ returns false).
    #[must_use]
    pub fn list_less_powerful_spells(&self, spell_id: u32) -> Vec<u32> {
        let Ok(target) = i32::try_from(spell_id) else {
            return Vec::new();
        };
        let mut list = Vec::new();
        for group in self.powerful_chain_groups_for(spell_id) {
            let Some(members) = self.spell_group_members.get(&group) else {
                continue;
            };
            for &member in members {
                if member == target {
                    break;
                }
                // Wraps negatives exactly like the C++
                // `push_back` conversion.
                list.push(member as u32);
            }
        }
        list
    }

    /// Selects the highest chain rank whose `spellLevel` the target
    /// qualifies for (`level + 10`), or `None` when even the first
    /// rank is too high (the original is cast and fails low-level).
    /// Fast case, passives, non-buffs, and unranked spells keep the
    /// requested id.
    #[must_use]
    pub fn select_aura_rank_for_level(&self, spell_id: u32, target_level: u32) -> Option<u32> {
        const ATTR_PASSIVE: u32 = 0x40;
        const ATTR_EX2_ALLOW_LOW_LEVEL_BUFF: u32 = 0x0000_0008;
        use crate::defines::effect;
        let entry = self.get(spell_id)?;
        // Fast case (`level + 10` still uses the requested spell's
        // own level).
        if target_level + 10 >= entry.spell_level {
            return Some(spell_id);
        }
        // Ignore selection for passive spells and for casts never
        // downranked.
        if entry.attributes & ATTR_PASSIVE != 0
            || entry.attributes_ex2 & ATTR_EX2_ALLOW_LOW_LEVEL_BUFF != 0
        {
            return Some(spell_id);
        }
        let mut need_rank_selection = false;
        for (i, eff) in entry.effects.iter().enumerate() {
            let rank_shape = (eff.effect == effect::APPLY_AURA
                && (is_explicit_positive_target(eff.implicit_target_a)
                    || is_area_positive_target(eff.implicit_target_a)))
                || eff.effect == effect::APPLY_AREA_AURA_PARTY;
            if rank_shape && entry.is_positive_effect(i) {
                need_rank_selection = true;
                break;
            }
        }
        if !need_rank_selection || self.spell_rank(spell_id) == 0 {
            return Some(spell_id);
        }
        let mut cursor = spell_id;
        loop {
            let current = self.get(cursor)?;
            if target_level + 10 >= current.spell_level {
                return Some(cursor);
            }
            let prev = self.chain_node(cursor)?.prev;
            if prev == 0 {
                return None;
            }
            cursor = prev;
        }
    }

    /// Builds the spell-to-talent-place map from the talent
    /// table.
    #[must_use]
    pub fn build_talent_spell_pos(
        talents: &HashMap<u32, TalentEntry>,
    ) -> HashMap<u32, TalentSpellPos> {
        let mut out = HashMap::new();
        for talent in talents.values() {
            for (rank, &spell_id) in talent.rank_spells.iter().enumerate() {
                if spell_id != 0 {
                    out.insert(
                        spell_id,
                        TalentSpellPos {
                            talent_id: talent.id,
                            rank: u32::try_from(rank).unwrap_or(0),
                        },
                    );
                }
            }
        }
        out
    }

    /// Looks up a spell's talent place.
    #[must_use]
    pub fn talent_spell_pos(&self, spell_id: u32) -> Option<TalentSpellPos> {
        self.talent_spell_pos.get(&spell_id).copied()
    }

    /// Talent-spell cost: rank+1 for talent spells, 0 otherwise.
    #[must_use]
    pub fn talent_spell_cost(&self, spell_id: u32) -> u32 {
        self.talent_spell_pos
            .get(&spell_id)
            .map_or(0, |pos| pos.rank + 1)
    }

    /// Primary-profession check minus the skill-category lookup
    /// (the caller owns the `SkillLine` categories): the spell
    /// carries `SKILL` at index 1, and `skill` is that effect's
    /// misc value.
    #[must_use]
    pub fn profession_skill_of_spell(&self, spell_id: u32) -> Option<u32> {
        let entry = self.get(spell_id)?;
        let effect = entry.effects.get(1)?;
        if effect.effect != crate::defines::effect::SKILL {
            return None;
        }
        u32::try_from(effect.misc_value).ok()
    }

    /// Cone arc: table arc or the 60-degree default, in radians.
    #[must_use]
    pub fn cone_angle(&self, id: u32) -> f32 {
        self.cones
            .get(&id)
            .copied()
            .unwrap_or(60.0 * std::f32::consts::PI / 180.0)
    }

    #[must_use]
    pub fn get(&self, id: u32) -> Option<&SpellEntry> {
        self.spells.get(&id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.spells.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.spells.is_empty()
    }
}

/// Aura-family exclusivity classes. Only the classes the
/// stacking rules name are reachable; everything else is `Normal`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpellSpecific {
    #[default]
    Normal = 0,
    Seal = 1,
    Blessing = 2,
    Aura = 3,
    Sting = 4,
    Curse = 5,
    Aspect = 6,
    Tracker = 7,
    WarlockArmor = 8,
    MageArmor = 9,
    ElementalShield = 10,
    MagePolymorph = 11,
    PositiveShout = 12,
    Judgement = 13,
    BattleElixir = 14,
    GuardianElixir = 15,
    FlaskElixir = 16,
    WellFed = 19,
    Food = 20,
    Drink = 21,
    FoodAndDrink = 22,
    NegativeHaste = 23,
    Snare = 24,
}

impl SpellEntry {
    /// The exclusivity class from family, flags, visuals, dispel,
    /// and aura shape. Recorded deviation: potion/elixir
    /// specifics need the `spell_elixir` table, which is never
    /// loaded (`SpellMgr.cpp:707`), so they (and
    /// battle/guardian/flask specifics) stay `Normal` —
    /// permanent: classifying them needs a new DB loader plus
    /// store, which is loader scope beyond this entry. Hunter
    /// aspects key on `activeIconID == 122` (`SpellEntry.cpp`
    /// `GetSpellSpecific`); this entry carries that column, so
    /// the arm below is live (Aspect of the Beast by id covers
    /// its generic-family row).
    #[allow(clippy::too_many_lines)] // single classification function
    #[must_use]
    pub fn spell_specific(&self) -> SpellSpecific {
        use crate::defines::{aura, effect};

        const FAMILY_GENERIC: u32 = 0;
        const FAMILY_MAGE: u32 = 3;
        const FAMILY_WARRIOR: u32 = 4;
        const FAMILY_WARLOCK: u32 = 5;
        const FAMILY_PRIEST: u32 = 6;
        const FAMILY_HUNTER: u32 = 9;
        const FAMILY_PALADIN: u32 = 10;
        const FAMILY_SHAMAN: u32 = 11;
        const DISPEL_CURSE: u32 = 2;
        const DISPEL_POISON: u32 = 4;
        const AURA_INTERRUPT_STANDING_CANCELS: u32 = 0x0004_0000;
        const ATTR_EX2_RETAIN_ITEM_CAST: u32 = 0x8000_0000;
        const ATTR_ALLOW_WHILE_SITTING: u32 = 0x0800_0000;
        const SPELL_INTERRUPT_FLAG_COMBAT: u32 = 0x08;
        const ATTR_EX_NO_AUTOCAST_AI: u32 = 0x0002_0000;
        const ATTR_ALLOW_WHILE_MOUNTED: u32 = 0x0100_0000;
        const ATTR_EX_PREVENTS_ANIM: u32 = 0x0004_0000;
        const PREVENTION_SILENCE: u32 = 1;
        // Ids absent from `defines::aura`: trackers 44/45/151
        // (obs-mod health/mana ride `defines::aura` now).
        const TRACK_CREATURES: u32 = 44;
        const TRACK_RESOURCES: u32 = 45;
        const TRACK_STEALTHED: u32 = 151;

        match self.spell_family_name {
            FAMILY_GENERIC => {
                // Aspect of the Beast rides the generic family
                // (its `activeIconID` is not 122); the hunter-family
                // arm below keys on `activeIconID == 122`.
                if self.id == 13161 {
                    return SpellSpecific::Aspect;
                }
                if self.aura_interrupt_flags & AURA_INTERRUPT_STANDING_CANCELS != 0 {
                    let mut food = false;
                    let mut drink = false;
                    for eff in &self.effects {
                        match eff.apply_aura_name {
                            x if x == aura::MOD_REGEN || x == aura::OBS_MOD_HEALTH => food = true,
                            x if x == aura::MOD_POWER_REGEN || x == aura::OBS_MOD_MANA => {
                                drink = true;
                            }
                            _ => {}
                        }
                    }
                    if food && drink {
                        return SpellSpecific::FoodAndDrink;
                    } else if food {
                        return SpellSpecific::Food;
                    } else if drink {
                        return SpellSpecific::Drink;
                    }
                } else if self.attributes_ex2 & ATTR_EX2_RETAIN_ITEM_CAST != 0 {
                    return SpellSpecific::WellFed;
                }
            }
            FAMILY_MAGE => {
                if self.spell_family_flags & 0x1200_0000 != 0 {
                    return SpellSpecific::MageArmor;
                }
                if self.effects[0].apply_aura_name == aura::MOD_CONFUSE
                    && self.prevention_type == PREVENTION_SILENCE
                {
                    return SpellSpecific::MagePolymorph;
                }
            }
            FAMILY_WARRIOR => {
                if self.spell_family_flags & 0x8000_010000 != 0 {
                    return SpellSpecific::PositiveShout;
                }
            }
            FAMILY_WARLOCK => {
                if self.dispel == DISPEL_CURSE {
                    return SpellSpecific::Curse;
                }
            }
            FAMILY_PRIEST => {
                if self.attributes & ATTR_ALLOW_WHILE_SITTING != 0
                    && self.interrupt_flags & SPELL_INTERRUPT_FLAG_COMBAT != 0
                    && (self.spell_icon_id == 52 || self.spell_icon_id == 79)
                {
                    return SpellSpecific::WellFed;
                }
            }
            FAMILY_HUNTER => {
                if self.dispel == DISPEL_POISON {
                    return SpellSpecific::Sting;
                }
                // Only hunter aspects carry this (`activeIconID == 122`
                // in the DBC, `SpellEntry.cpp`), Auto Shot excluded.
                if self.active_icon_id == 122 && self.id != 75 {
                    return SpellSpecific::Aspect;
                }
            }
            FAMILY_PALADIN => {
                if self.is_seal_spell() {
                    return SpellSpecific::Seal;
                }
                if self.spell_family_flags & 0x0000_0000_1000_0100 != 0 {
                    return SpellSpecific::Blessing;
                }
                if self.spell_family_flags & 0x0000_0000_2018_0400 != 0 && self.base_level != 0 {
                    return SpellSpecific::Judgement;
                }
                // Old Judgement of Command.
                if self.spell_icon_id == 561 && self.spell_visual == 5652 {
                    return SpellSpecific::Judgement;
                }
                if self
                    .effects
                    .iter()
                    .any(|eff| eff.effect == effect::APPLY_AREA_AURA_PARTY)
                {
                    return SpellSpecific::Aura;
                }
            }
            FAMILY_SHAMAN if self.is_elemental_shield() => {
                return SpellSpecific::ElementalShield;
            }
            _ => {}
        }

        if self.spell_visual == 130 && self.spell_icon_id == 89 {
            return SpellSpecific::WarlockArmor;
        }
        if (self.has_aura(TRACK_CREATURES)
            || self.has_aura(TRACK_RESOURCES)
            || self.has_aura(TRACK_STEALTHED))
            && (self.attributes_ex & ATTR_EX_NO_AUTOCAST_AI != 0
                || self.attributes & ATTR_ALLOW_WHILE_MOUNTED != 0)
        {
            return SpellSpecific::Tracker;
        }
        if self.has_single_aura(aura::MOD_MELEE_HASTE) {
            for eff in &self.effects {
                if eff.apply_aura_name == aura::MOD_MELEE_HASTE && eff.base_points < 0 {
                    return SpellSpecific::NegativeHaste;
                }
            }
        }
        if self.has_single_aura(aura::MOD_DECREASE_SPEED)
            && self.attributes_ex & ATTR_EX_PREVENTS_ANIM == 0
        {
            return SpellSpecific::Snare;
        }
        SpellSpecific::Normal
    }

    /// True for seal spells: any seal family flag (Crusader 0x200,
    /// Command 0x2000000, generic seals 0x8000000).
    #[must_use]
    pub fn is_seal_spell(&self) -> bool {
        const FAMILY_PALADIN: u32 = 10;
        self.spell_family_name == FAMILY_PALADIN
            && self.spell_family_flags & (0x200 | 0x0200_0000 | 0x0800_0000) != 0
    }

    /// True for elemental shields: the T2 proc shield or any
    /// spell carrying the Lightning Shield family bit (C++
    /// `IsElementalShield`, `IsFitToFamilyMask` — bit-only, no
    /// family gate).
    #[must_use]
    pub fn is_elemental_shield(&self) -> bool {
        const LIGHTNING_SHIELD_MASK: u64 = 0x400;
        const T2_PROC_SHIELD: u32 = 23552;
        self.id == T2_PROC_SHIELD || self.spell_family_flags & LIGHTNING_SHIELD_MASK != 0
    }

    fn has_aura(&self, aura: u32) -> bool {
        self.effects.iter().any(|eff| eff.apply_aura_name == aura)
    }

    /// True for single-target aura spells: the
    /// `SPELL_CUSTOM_SINGLE_TARGET_AURA` (`0x100`)
    /// custom flag (`SpellEntry.h:922`,
    /// `SpellDefines.h:957`). The flag rides the DB
    /// `spell_template.Custom` column
    /// (`SpellMgr.cpp:3782`), which this entry carries.
    #[must_use]
    pub fn has_single_target_aura(&self) -> bool {
        const SPELL_CUSTOM_SINGLE_TARGET_AURA: u32 = 0x100;
        self.custom & SPELL_CUSTOM_SINGLE_TARGET_AURA != 0
    }

    /// True when exactly one aura effect exists and it is `aura`.
    fn has_single_aura(&self, aura: u32) -> bool {
        use crate::defines::effect;
        let mut found = false;
        for eff in &self.effects {
            if eff.apply_aura_name == aura {
                found = true;
            } else if eff.effect == effect::APPLY_AURA {
                return false;
            }
        }
        found
    }

    /// Compares aura ranks: negative when `self` is the weaker
    /// rank, positive when stronger, 0 when unrelated or
    /// identical.
    #[must_use]
    pub fn compare_aura_ranks(&self, other: &SpellEntry) -> i32 {
        if self.id == other.id {
            return 0;
        }
        for i in 0..3 {
            let a = &self.effects[i];
            let b = &other.effects[i];
            if a.effect != 0 && a.effect == b.effect {
                let diff = a.base_points - b.base_points;
                if self.simple_value(i) < 0 && other.simple_value(i) < 0 {
                    return -diff;
                }
                return diff;
            }
        }
        0
    }

    /// `SpellMgr::IsRankSpellDueToSpell` (`SpellMgr.cpp:843-862`,
    /// JEF-533): true when the two spells are ranks of one chain —
    /// the generic same-family/same-icon/same-visual clause, else
    /// the shared chain head. Drives the `NoStack` disjunct
    /// (`:1203-1207`), the `:3762-3766` carve-out gate, the
    /// `:3772-3775` sub-veto, and the `:3653-3661` passive
    /// fallthrough.
    #[must_use]
    pub fn is_rank_spell_due_to_spell(&self, other: &SpellEntry, store: &SpellStore) -> bool {
        use crate::defines::aura as aura_type;

        // Same spell is never its own rank (`:846-848`).
        if self.id == other.id {
            return false;
        }
        // Generic clause (`:849-857`): same family, flags, icon,
        // and visual on a non-generic family with identical
        // effect-0/aura-0 (icon > 1; flat-modifier pairs also
        // need the misc value).
        if self.spell_family_name == other.spell_family_name
            && self.spell_family_flags == other.spell_family_flags
            && self.spell_icon_id == other.spell_icon_id
            && self.spell_visual == other.spell_visual
            && self.spell_family_name != 0 // != SPELLFAMILY_GENERIC
            && self.effects[0].effect == other.effects[0].effect
            && self.effects[0].apply_aura_name == other.effects[0].apply_aura_name
            && self.spell_icon_id > 1
            && (self.effects[0].apply_aura_name != aura_type::ADD_FLAT_MODIFIER
                || self.effects[0].misc_value == other.effects[0].misc_value)
        {
            // Same modifier on disjoint item sets still keys on
            // the chain (`:852-856`).
            if self.effects[0].apply_aura_name == aura_type::ADD_FLAT_MODIFIER
                && self.effects[0].item_type != 0
                && other.effects[0].item_type != 0
                && (self.effects[0].item_type & other.effects[0].item_type) == 0
            {
                return store.first_spell_in_chain(self.id) == store.first_spell_in_chain(other.id);
            }
            return true;
        }
        // Chain fallback (`:860-861`).
        store.first_spell_in_chain(self.id) == store.first_spell_in_chain(other.id)
    }

    /// `SpellMgr::IsNoStackSpellDueToSpell` (`SpellMgr.cpp:865-1241`,
    /// JEF-535 arm1): true when the two spells refuse to stack at
    /// all. The exclusivity scan consults it after the spec and
    /// ranks gates (`Unit.cpp:3769-3786`, EXC-AUR-11).
    ///
    /// Ported whole EXCEPT two named terms (the spell-group
    /// pre-check, `SpellMgr.cpp:868`, landed with JEF-535 arm2
    /// once the group tables existed):
    /// * the `IsRankSpellDueToSpell` disjunct (`SpellMgr.cpp:1203-1207`)
    ///   landed with JEF-533 (chain clause + generic-shape clause;
    ///   the `:3762-3766` periodic-damage cross-caster carve-out
    ///   rides the scan, not the predicate);
    /// * the client-build-gated arms (1.6.1 Demon Armor stacking,
    ///   1.7.1 Sayge exception) are compiled out at 1.12.1
    ///   (`SUPPORTED_CLIENT_BUILD`, `options.cmake:11`), named at
    ///   their sites, not ported.
    #[must_use]
    #[allow(clippy::too_many_lines)] // one oracle predicate, arm per C++ case
    pub fn is_no_stack_spell_due_to_spell(&self, other: &SpellEntry, store: &SpellStore) -> bool {
        use crate::defines::{aura as aura_type, effect};

        const FAMILY_GENERIC: u32 = 0;
        const FAMILY_MAGE: u32 = 3;
        const FAMILY_WARRIOR: u32 = 4;
        const FAMILY_WARLOCK: u32 = 5;
        const FAMILY_PRIEST: u32 = 6;
        const FAMILY_DRUID: u32 = 7;
        const FAMILY_ROGUE: u32 = 8;
        const FAMILY_HUNTER: u32 = 9;
        const FAMILY_PALADIN: u32 = 10;
        const FAMILY_SHAMAN: u32 = 11;
        const FAMILY_POTION: u32 = 13;
        const ATTR_PASSIVE: u32 = 0x0000_0040;
        const ATTR_EX_AURA_UNIQUE: u32 = 0x0000_0800;
        const RESURRECTION_SICKNESS: u32 = 15007;
        const ARCANE_MISSILES_CHANNEL_BIT: u64 = 1 << 11;

        // Group-rule pre-check (`SpellMgr.cpp:868`): a
        // group-ruled pair never consults the predicate body
        // (JEF-535 arm2; the scan's group arm owns the pair
        // instead).
        if store.spell_group_stack_veto(self.id, other.id) {
            return false;
        }
        if self.id == other.id {
            return self.attributes_ex & ATTR_EX_AURA_UNIQUE != 0;
        }
        // Resurrection sickness (`:884-885`).
        if (self.id == RESURRECTION_SICKNESS) != (other.id == RESURRECTION_SICKNESS) {
            return false;
        }
        // Passive and non-passive spells stack (`:888-889`; the mask
        // is PASSIVE only, unlike the scan's passive gate).
        if self.attributes & ATTR_PASSIVE != other.attributes & ATTR_PASSIVE {
            return false;
        }
        // Family/icon special cases (`:892-1193`).
        match (self.spell_family_name, other.spell_family_name) {
            (FAMILY_GENERIC, FAMILY_GENERIC) => {
                // Thunderfury.
                if (self.id == 21992 && other.id == 27648)
                    || (other.id == 21992 && self.id == 27648)
                {
                    return false;
                }
                // Atiesh aura stacking with Moonkin Aura.
                if self.spell_icon_id == 46 && other.spell_icon_id == 46 {
                    return false;
                }
                // Soulstone Resurrection and Twisting Nether.
                if self.spell_icon_id == 92
                    && other.spell_icon_id == 92
                    && ((self.spell_visual == 99 && other.spell_visual == 0)
                        || (other.spell_visual == 99 && self.spell_visual == 0))
                {
                    return false;
                }
                // Heart of the Wild and Primal Instinct / Agility.
                if self.spell_icon_id == 240
                    && other.spell_icon_id == 240
                    && ((self.spell_visual == 0 && other.spell_visual == 78)
                        || (other.spell_visual == 0 && self.spell_visual == 78))
                {
                    return false;
                }
                // Personalized Weather.
                if self.spell_icon_id == 2606 && other.spell_icon_id == 2606 {
                    return false;
                }
                // Brood Affliction: Bronze.
                if (self.id == 23170 && other.id == 23171)
                    || (other.id == 23170 && self.id == 23171)
                {
                    return false;
                }
                // Regular and Night Elf Ghost.
                if (self.id == 8326 && other.id == 20584) || (other.id == 8326 && self.id == 20584)
                {
                    return false;
                }
                // 1.6.1 Demon Armor stacking (patch 1.7.0 note):
                // compiled out at 1.12.1, named, not ported.
            }
            (FAMILY_GENERIC, FAMILY_MAGE) => {
                // Arcane Intellect and Insight.
                if other.spell_icon_id == 125 && self.id == 18820 {
                    return false;
                }
            }
            (FAMILY_GENERIC, FAMILY_WARRIOR) => {
                // Scroll of Protection and Defensive Stance.
                if self.spell_icon_id == 276 && self.spell_visual == 196 && other.id == 71 {
                    return false;
                }
                // Improved Hamstring -> Hamstring.
                if other.spell_family_flags & 0x2 != 0 && self.id == 23694 {
                    return false;
                }
            }
            (FAMILY_GENERIC, FAMILY_DRUID) => {
                // Scroll of Stamina and Leader of the Pack.
                if self.spell_icon_id == 312 && self.spell_visual == 216 && other.id == 24932 {
                    return false;
                }
            }
            (FAMILY_GENERIC, FAMILY_ROGUE) => {
                // Garrote-Silence -> Garrote.
                if self.spell_icon_id == 498 && self.spell_visual == 0 && other.spell_icon_id == 498
                {
                    return false;
                }
            }
            (FAMILY_GENERIC, FAMILY_HUNTER) => {
                // Concussive Shot and Imp. Concussive Shot.
                if self.id == 19410 && other.id == 5116 {
                    return false;
                }
                // Improved Wing Clip -> Wing Clip.
                if other.spell_family_flags & 0x40 != 0 && self.id == 19229 {
                    return false;
                }
            }
            (FAMILY_GENERIC, FAMILY_PALADIN) => {
                // Unstable Currents and other -> Sanctity Aura.
                if other.spell_icon_id == 502
                    && self.spell_icon_id == 502
                    && self.spell_visual == 969
                {
                    return false;
                }
            }
            (FAMILY_MAGE, _) => {
                if other.spell_family_name == FAMILY_MAGE {
                    // Explosion pyrotechnique / boule de feu.
                    if (self.spell_icon_id == 184 && other.spell_icon_id == 185)
                        || (other.spell_icon_id == 184 && self.spell_icon_id == 185)
                    {
                        return false;
                    }
                    // Blizzard & Chilled.
                    if (self.spell_family_flags & 0x80 != 0
                        && other.spell_family_flags & 0x10_0000 != 0)
                        || (other.spell_family_flags & 0x80 != 0
                            && self.spell_family_flags & 0x10_0000 != 0)
                    {
                        return false;
                    }
                    // Blink & Improved Blink.
                    if (self.spell_family_flags & 0x1_0000 != 0
                        && other.spell_visual == 72
                        && other.spell_icon_id == 1499)
                        || (other.spell_family_flags & 0x1_0000 != 0
                            && self.spell_visual == 72
                            && self.spell_icon_id == 1499)
                    {
                        return false;
                    }
                    // Fireball & Pyroblast (Dots).
                    if (self.spell_family_flags & 0x1 != 0
                        && other.spell_family_flags & 0x40_0000 != 0)
                        || (other.spell_family_flags & 0x1 != 0
                            && self.spell_family_flags & 0x40_0000 != 0)
                    {
                        return false;
                    }
                    // Arcane Missiles.
                    if self.spell_family_flags & ARCANE_MISSILES_CHANNEL_BIT != 0
                        && other.spell_family_flags & ARCANE_MISSILES_CHANNEL_BIT != 0
                    {
                        return false;
                    }
                }
                // Detect Invisibility and Mana Shield.
                if other.id == 132 && self.spell_icon_id == 209 && self.spell_visual == 968 {
                    return false;
                }
                // Combustion and Fire Protection Aura.
                if self.id == 11129 && other.spell_icon_id == 33 && other.spell_visual == 321 {
                    return false;
                }
                // Arcane Intellect and Insight.
                if self.spell_icon_id == 125 && other.id == 18820 {
                    return false;
                }
            }
            (FAMILY_WARLOCK, _) => {
                if other.spell_family_name == FAMILY_WARLOCK {
                    // Siphon Life and Drain Life.
                    if (self.spell_icon_id == 152 && other.spell_icon_id == 546)
                        || (other.spell_icon_id == 152 && self.spell_icon_id == 546)
                    {
                        return false;
                    }
                    // Corruption and (Curse of Agony or Curse of Doom).
                    if (self.spell_icon_id == 313
                        && (other.spell_icon_id == 544 || other.spell_icon_id == 91))
                        || (other.spell_icon_id == 313
                            && (self.spell_icon_id == 544 || self.spell_icon_id == 91))
                    {
                        return false;
                    }
                }
                // Detect Invisibility and Mana Shield.
                if self.id == 132 && other.spell_icon_id == 209 && other.spell_visual == 968 {
                    return false;
                }
            }
            (FAMILY_WARRIOR, _) => {
                if other.spell_family_name == FAMILY_WARRIOR {
                    // Rend and Deep Wound.
                    if (self.spell_family_flags & 0x20 != 0
                        && other.spell_family_flags & 0x10_0000_0000 != 0)
                        || (other.spell_family_flags & 0x20 != 0
                            && self.spell_family_flags & 0x10_0000_0000 != 0)
                    {
                        return false;
                    }
                    // Battle Shout and Rampage.
                    if (self.spell_icon_id == 456 && other.spell_icon_id == 2006)
                        || (other.spell_icon_id == 456 && self.spell_icon_id == 2006)
                    {
                        return false;
                    }
                    // Cri demoralisant et cri de guerre.
                    if (other.spell_visual == 246 && self.spell_visual == 210)
                        || (self.spell_visual == 246 && other.spell_visual == 210)
                    {
                        return false;
                    }
                }
                // Hamstring -> Improved Hamstring.
                if self.spell_family_flags & 0x2 != 0 && other.id == 23694 {
                    return false;
                }
                // Defensive Stance and Scroll of Protection.
                if self.id == 71 && other.spell_icon_id == 276 && other.spell_visual == 196 {
                    return false;
                }
                // Bloodlust and Bloodthirst.
                if other.id == 2825 && self.spell_icon_id == 38 && self.spell_visual == 0 {
                    return false;
                }
            }
            (FAMILY_PRIEST, _) => {
                if other.spell_family_name == FAMILY_PRIEST {
                    // Greater Heal Renew (8/8 transcendence).
                    if self.id == 22009 || other.id == 22009 {
                        return false;
                    }
                    // Shadow Vulnerability / Devouring Plague (exact
                    // flag equality on the plague side).
                    if self.spell_icon_id == other.spell_icon_id
                        && ((self.id == 15258 && other.spell_family_flags == 0x200_0000)
                            || (other.id == 15258 && self.spell_family_flags == 0x200_0000))
                    {
                        return false;
                    }
                    // Devouring Plague and Shadow Vulnerability.
                    if (self.spell_family_flags & 0x200_0000 != 0
                        && other.spell_family_flags & 0x8_0000_0000 != 0)
                        || (other.spell_family_flags & 0x200_0000 != 0
                            && self.spell_family_flags & 0x8_0000_0000 != 0)
                    {
                        return false;
                    }
                    // StarShards and Shadow Word: Pain.
                    if (self.spell_family_flags & 0x20_0000 != 0
                        && other.spell_family_flags & 0x8000 != 0)
                        || (other.spell_family_flags & 0x20_0000 != 0
                            && self.spell_family_flags & 0x8000 != 0)
                    {
                        return false;
                    }
                }
            }
            (FAMILY_DRUID, _) => {
                if other.spell_family_name == FAMILY_DRUID {
                    // Cat Form and Feline Swiftness Passive.
                    if self.spell_icon_id == 493 && other.spell_icon_id == 493 {
                        return false;
                    }
                    // Omen of Clarity and Blood Frenzy.
                    if (self.spell_family_flags == 0
                        && self.spell_icon_id == 108
                        && other.spell_family_flags & 0x20_0000_0000_0000 != 0)
                        || (other.spell_family_flags == 0
                            && other.spell_icon_id == 108
                            && self.spell_family_flags & 0x20_0000_0000_0000 != 0)
                    {
                        return false;
                    }
                }
                // Leader of the Pack and Scroll of Stamina.
                if self.id == 24932 && other.spell_icon_id == 312 && other.spell_visual == 216 {
                    return false;
                }
            }
            (FAMILY_ROGUE, _) => {
                // Garrote -> Garrote-Silence.
                if self.spell_icon_id == 498
                    && other.spell_icon_id == 498
                    && other.spell_visual == 0
                {
                    return false;
                }
            }
            (FAMILY_HUNTER, _) => {
                if other.spell_family_name == FAMILY_HUNTER {
                    // Rapid Fire & Quick Shots.
                    if (self.spell_family_flags & 0x20 != 0
                        && other.spell_family_flags & 0x200_0000_0000 != 0)
                        || (other.spell_family_flags & 0x20 != 0
                            && self.spell_family_flags & 0x200_0000_0000 != 0)
                    {
                        return false;
                    }
                    // Serpent Sting & (Immolation/Explosive Trap Effect).
                    if (self.spell_family_flags & 0x4 != 0
                        && other.spell_family_flags & 0x4000 != 0)
                        || (other.spell_family_flags & 0x4 != 0
                            && self.spell_family_flags & 0x4000 != 0)
                    {
                        return false;
                    }
                    // Wyvern Sting DoT & Immolation Trap Effect.
                    if (self.spell_family_flags & 0x10000 != 0
                        && other.spell_family_flags & 0x4 != 0)
                        || (other.spell_family_flags & 0x10000 != 0
                            && self.spell_family_flags & 0x4 != 0)
                    {
                        return false;
                    }
                    // Bestial Wrath.
                    if self.spell_icon_id == 1680 && other.spell_icon_id == 1680 {
                        return false;
                    }
                }
                // Wing Clip -> Improved Wing Clip.
                if self.spell_family_flags & 0x40 != 0 && other.id == 19229 {
                    return false;
                }
                // Concussive Shot and Imp. Concussive Shot.
                if other.id == 19410 && self.id == 5116 {
                    return false;
                }
            }
            (FAMILY_PALADIN, _) => {
                if other.spell_family_name == FAMILY_PALADIN {
                    // Paladin Seals.
                    if self.is_seal_spell() && other.is_seal_spell() {
                        return true;
                    }
                    // Concentration Aura and Improved Concentration
                    // Aura and Aura Mastery.
                    if self.spell_icon_id == 1487 && other.spell_icon_id == 1487 {
                        return false;
                    }
                }
                // Combustion and Fire Protection Aura.
                if other.id == 11129 && self.spell_icon_id == 33 && self.spell_visual == 321 {
                    return false;
                }
                // Sanctity Aura -> Unstable Currents and other.
                if self.spell_icon_id == 502
                    && other.spell_family_name == FAMILY_GENERIC
                    && other.spell_icon_id == 502
                    && other.spell_visual == 969
                {
                    return false;
                }
                // Seal of Command and Band of Eternal Champion.
                if self.spell_icon_id == 561 && self.spell_visual == 7992 && other.id == 35081 {
                    return false;
                }
            }
            (FAMILY_SHAMAN, _) => {
                if other.spell_family_name == FAMILY_SHAMAN {
                    // Windfury weapon (masks disjoint).
                    if self.spell_icon_id == 220
                        && other.spell_icon_id == 220
                        && self.spell_family_flags & other.spell_family_flags == 0
                    {
                        return false;
                    }
                }
                // Bloodlust and Bloodthirst.
                if self.id == 2825 && other.spell_icon_id == 38 && other.spell_visual == 0 {
                    return false;
                }
            }
            _ => {}
        }
        // Same icon, family, and visual, neither a modifier
        // (`:1195-1202`; icon 1 stacks with everything; icon 516
        // Improved Sprint exempt; the 1.7.1 Sayge exception is
        // compiled out at 1.12.1, named, not ported).
        if self.spell_icon_id == other.spell_icon_id
            && self.spell_icon_id != 0
            && self.spell_icon_id != 1
            && self.spell_family_name == other.spell_family_name
            && self.spell_visual == other.spell_visual
            && self.spell_icon_id != 516
            && self.is_positive_spell() == other.is_positive_spell()
        {
            let mut is_modifier = false;
            for i in 0..3 {
                if self.effects[i].apply_aura_name == aura_type::ADD_FLAT_MODIFIER
                    || self.effects[i].apply_aura_name == aura_type::ADD_PCT_MODIFIER
                    || other.effects[i].apply_aura_name == aura_type::ADD_FLAT_MODIFIER
                    || other.effects[i].apply_aura_name == aura_type::ADD_PCT_MODIFIER
                {
                    is_modifier = true;
                }
            }
            if !is_modifier {
                return true;
            }
        }
        // `IsRankSpellDueToSpell` disjunct (`:1203-1207`, JEF-533):
        // ranks of one chain never stack (the `:3762-3766`
        // periodic-damage cross-caster carve-out rides the scan,
        // not the predicate).
        if self.is_rank_spell_due_to_spell(other, store) {
            return true;
        }
        if self.spell_family_name == 0 || other.spell_family_name == 0 {
            return false;
        }
        if self.spell_family_name != other.spell_family_name {
            return false;
        }
        // A buff and a debuff are never exclusive (`:1216-1218`).
        if self.is_positive_spell() != other.is_positive_spell() {
            return false;
        }
        // Potions stack (`:1221-1222`).
        if self.spell_family_name == FAMILY_POTION {
            return false;
        }
        // Identical 3-index shapes, not dummy-only (`:1224-1240`).
        let mut dummy_only = true;
        for i in 0..3 {
            let a = &self.effects[i];
            let b = &other.effects[i];
            if a.effect != b.effect
                || a.item_type != b.item_type
                || a.misc_value != b.misc_value
                || a.apply_aura_name != b.apply_aura_name
            {
                return false;
            }
            if a.effect != 0 && a.effect != effect::DUMMY && a.apply_aura_name != aura_type::DUMMY {
                dummy_only = false;
            }
        }
        !dummy_only
    }

    /// Per-effect exclusive-aura flag (`Aura::ComputeExclusive`,
    /// `SpellAuras.cpp:8166-8173`): passive holders never carry
    /// one; otherwise `_IsExclusiveSpellAura` decides from the
    /// spell row, the effect index, and the LIVE aura name (C++
    /// passes `GetModifier()->m_auraname` — callers pass the
    /// holder effect's live type). Passive is the holder notion
    /// (`SpellAuras.cpp:6521`): the `PASSIVE` attribute bit, or
    /// exactly `DO_NOT_DISPLAY` with duration index 21.
    #[must_use]
    pub fn compute_exclusive(&self, eff_index: usize, aura: u32) -> bool {
        const ATTR_PASSIVE: u32 = 0x0000_0040;
        const ATTR_DO_NOT_DISPLAY: u32 = 0x0000_0080;
        const DO_NOT_DISPLAY_DURATION_INDEX: u32 = 21;
        if self.attributes & ATTR_PASSIVE != 0
            || (self.attributes == ATTR_DO_NOT_DISPLAY
                && self.duration_index == DO_NOT_DISPLAY_DURATION_INDEX)
        {
            return false;
        }
        self.is_exclusive_spell_aura(eff_index, aura)
    }

    /// Spell-row half of the exclusive flag
    /// (`_IsExclusiveSpellAura`, `SpellAuras.cpp:8007-8164`):
    /// raid area auras, the stack-with-everything id list, the
    /// family-mask arms, and food never are; otherwise the aura
    /// type decides (several arms read the proto base points).
    /// The druid-hurricane arm (`:8108-8114`) is compiled out
    /// past 1.7.1 — named, not ported.
    #[must_use]
    pub fn is_exclusive_spell_aura(&self, eff_index: usize, aura: u32) -> bool {
        use crate::defines::{aura as aura_type, effect};

        const FAMILY_MAGE: u32 = 3;
        const FAMILY_WARRIOR: u32 = 4;
        const FAMILY_WARLOCK: u32 = 5;
        const FAMILY_PRIEST: u32 = 6;
        const FAMILY_HUNTER: u32 = 9;
        const FAMILY_PALADIN: u32 = 10;
        const FAMILY_SHAMAN: u32 = 11;
        // `SpellClassMask.h` CM0 bit indices
        // (`IsFitToFamilyMask`).
        const CF_WARLOCK_IMP_BUFFS: u64 = 1 << 23;
        const CF_SHAMAN_STRENGTH_OF_EARTH: u64 = 1 << 16;
        const CF_WARRIOR_BATTLE_SHOUT: u64 = 1 << 16;
        const CF_PALADIN_BLESSING_OF_MIGHT: u64 = (1 << 1) | (1 << 28);
        const CF_HUNTER_ASPECT_OF_THE_HAWK: u64 = 1 << 20;
        const ATTR_EX2_RETAIN_ITEM_CAST: u32 = 0x8000_0000;
        const ELIXIR_OF_THE_MONGOOSE: u32 = 17538;

        let Some(eff) = self.effects.get(eff_index) else {
            return false;
        };
        // Raid area auras stack (`:8012-8013`).
        if eff.effect == effect::APPLY_AREA_AURA_RAID {
            return false;
        }
        // Exceptions that stack with everything (`:8016-8079`):
        // Blasted lands item buffs + Spirit of Zanza, alcohols,
        // the mid list, Love-is-in-the-Air buffs.
        match self.id {
            10693 | 10691 | 10668 | 10671 | 10667 | 10670 | 10669 | 10672 | 10692 | 10690
            | 24382 | 25804 | 20875 | 25722 | 25037 | 22789 | 22790 | 6114 | 5020 | 5021
            | 23179 | 20007 | 20572 | 17038 | 16329 | 25891 | 18264 | 12022 | 22817 | 19506
            | 20905 | 20906 | 18262 | 24932 | 24907 | 22888 | 15366 | 22820 | 17628 | 22730
            | 18141 | 18125 | 18192 | 18191 | 25661 | 24427 | 17528 | 23697 | 27664 | 27665
            | 27666 | 27669 | 27670 | 27671 => return false,
            // Elixir of the Mongoose: only effect 0 is
            // exclusive (`:8077-8078`, as written).
            ELIXIR_OF_THE_MONGOOSE => return eff_index == 0,
            _ => {}
        }
        match self.spell_family_name {
            // Blood Pact (`:8082-8086`).
            FAMILY_WARLOCK if self.spell_family_flags & CF_WARLOCK_IMP_BUFFS != 0 => {
                return false;
            }
            // Strength of Earth (`:8087-8091`).
            FAMILY_SHAMAN if self.spell_family_flags & CF_SHAMAN_STRENGTH_OF_EARTH != 0 => {
                return false;
            }
            // Battle Shout (`:8092-8096`).
            FAMILY_WARRIOR if self.spell_family_flags & CF_WARRIOR_BATTLE_SHOUT != 0 => {
                return false;
            }
            // Blessing of Might (`:8097-8101`).
            FAMILY_PALADIN if self.spell_family_flags & CF_PALADIN_BLESSING_OF_MIGHT != 0 => {
                return false;
            }
            // Aspect of the Hawk (`:8102-8106`).
            FAMILY_HUNTER if self.spell_family_flags & CF_HUNTER_ASPECT_OF_THE_HAWK != 0 => {
                return false;
            }
            _ => {}
        }
        // Food (`:8117-8119`).
        if self.attributes_ex2 & ATTR_EX2_RETAIN_ITEM_CAST != 0 {
            return false;
        }
        match aura {
            aura_type::MOD_HEALING_DONE
            | aura_type::MOD_DAMAGE_DONE
            | aura_type::MOD_ATTACK_POWER_PCT
            | aura_type::MOD_RANGED_ATTACK_POWER_PCT
            | aura_type::MOD_ATTACK_POWER
            | aura_type::MOD_RANGED_ATTACK_POWER
            | aura_type::MOD_POWER_REGEN
            | aura_type::MOD_DAMAGE_PERCENT_TAKEN
            | aura_type::MOD_STAT
            | aura_type::WATER_BREATHING
            // Crit joins the flat-true set on its own C++
            // line (`:8137`).
            | aura_type::MOD_SPELL_CRIT_CHANCE => true,
            aura_type::MOD_ATTACKER_SPELL_CRIT_CHANCE => {
                // Winter's Chill / Improved Scorch carve-out
                // for mages (`:8139-8142`).
                self.spell_family_name != FAMILY_MAGE
            }
            // Healing-taken debuffs stack (`:8145-8149`).
            aura_type::MOD_HEALING_PCT => eff.base_points >= 0,
            // Ancestral Healing / Inspiration stack
            // (`:8150-8154`).
            aura_type::MOD_RESISTANCE_PCT => {
                self.spell_family_name != FAMILY_SHAMAN && self.spell_family_name != FAMILY_PRIEST
            }
            // Only the slowing direction is exclusive
            // (`:8155-8160`).
            aura_type::MOD_MELEE_HASTE | aura_type::MOD_DECREASE_SPEED => eff.base_points < 0,
            // Resistance-exclusive has its own read-side
            // exclusive-max (`:8143-8144`); it and every
            // unlisted aura stack here.
            _ => false,
        }
    }

    /// True when `self` is at least as strong as `other` on their
    /// shared aura shape (durations break exact ties).
    #[must_use]
    pub fn compare_spell_specific_auras(
        &self,
        other: &SpellEntry,
        self_duration_ms: i32,
        other_duration_ms: i32,
    ) -> bool {
        use crate::defines::effect;
        if self.id == other.id {
            return false;
        }
        for a in &self.effects {
            for b in &other.effects {
                if a.effect == effect::APPLY_AURA
                    && a.effect == b.effect
                    && a.apply_aura_name == b.apply_aura_name
                    && ((a.base_points < b.base_points && b.base_points < 0)
                        || (a.base_points > b.base_points && b.base_points >= 0)
                        || (a.base_points == b.base_points
                            && self_duration_ms >= other_duration_ms))
                {
                    return true;
                }
            }
        }
        false
    }
}

/// True for classes limited to one aura per caster per target.
#[must_use]
pub fn is_single_from_per_target_per_caster(a: SpellSpecific, b: SpellSpecific) -> bool {
    use SpellSpecific::{Aspect, Aura, Blessing, Curse, Judgement, PositiveShout, Sting};
    matches!(
        a,
        Blessing | Aura | Sting | Curse | Aspect | PositiveShout | Judgement
    ) && a == b
}

/// True for classes limited to one rank chain per target across
/// casters (strongest wins).
#[must_use]
pub fn is_single_ranks_per_target(a: SpellSpecific, b: SpellSpecific) -> bool {
    use SpellSpecific::{Aspect, Aura, Blessing, Curse, Judgement};
    matches!(a, Blessing | Aura | Curse | Aspect | Judgement) && a == b
}

/// True for classes limited to one aura per target across
/// casters. Only the elixir-specific classification needs the
/// `spell_elixir` table, which is never loaded
/// (`SpellMgr.cpp:707`; see `spell_specific`).
#[must_use]
pub fn is_single_from_per_target(a: SpellSpecific, b: SpellSpecific) -> bool {
    use SpellSpecific::{
        ElementalShield, FlaskElixir, MageArmor, MagePolymorph, NegativeHaste, Seal, Snare,
        Tracker, WarlockArmor, WellFed,
    };
    match a {
        Seal | Tracker | WarlockArmor | MageArmor | ElementalShield | MagePolymorph | WellFed
        | NegativeHaste | Snare => a == b,
        SpellSpecific::BattleElixir => b == SpellSpecific::BattleElixir || b == FlaskElixir,
        SpellSpecific::GuardianElixir => b == SpellSpecific::GuardianElixir || b == FlaskElixir,
        FlaskElixir => {
            b == SpellSpecific::BattleElixir
                || b == SpellSpecific::GuardianElixir
                || b == FlaskElixir
        }
        SpellSpecific::Food => b == SpellSpecific::Food || b == SpellSpecific::FoodAndDrink,
        SpellSpecific::Drink => b == SpellSpecific::Drink || b == SpellSpecific::FoodAndDrink,
        SpellSpecific::FoodAndDrink => {
            b == SpellSpecific::Food
                || b == SpellSpecific::Drink
                || b == SpellSpecific::FoodAndDrink
        }
        _ => false,
    }
}

/// True when two spells are single-target pairs: equal
/// spell family and icon, or both share the judgement or
/// mage-polymorph specific (`Spells::IsSingleTargetSpells`,
/// `SpellEntry.cpp:254-271`).
#[must_use]
pub fn is_single_target_spells(a: &SpellEntry, b: &SpellEntry) -> bool {
    use SpellSpecific::{Judgement, MagePolymorph};
    if a.spell_family_name == b.spell_family_name && a.spell_icon_id == b.spell_icon_id {
        return true;
    }
    let spec = a.spell_specific();
    matches!(spec, Judgement | MagePolymorph) && b.spell_specific() == spec
}

#[cfg(test)]
mod tests {
    use super::{
        SpellChainNode, SpellDbcTables, SpellEffectData, SpellEntry, SpellStore, spell_mod_apply,
    };
    use crate::defines::{aura as aura_type, effect, target as tgt};

    /// Fortitude-like buff chain (ranks 1..3, spell
    /// levels 1/12/24) with chain nodes, for
    /// the `select_aura_rank_for_level` tests.
    fn buff_chain_store() -> SpellStore {
        fn buff(spell_level: u32) -> SpellEntry {
            SpellEntry {
                spell_level,
                effects: [SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: tgt::UNIT_FRIEND,
                    apply_aura_name: aura_type::MOD_INCREASE_HEALTH,
                    ..SpellEffectData::default()
                }; 3],
                ..SpellEntry::default()
            }
        }
        let mut spells = std::collections::HashMap::new();
        spells.insert(1243, buff(1));
        spells.insert(1244, buff(12));
        spells.insert(1245, buff(24));
        let mut spell_chains = std::collections::HashMap::new();
        spell_chains.insert(
            1243,
            SpellChainNode {
                prev: 0,
                first: 1243,
                rank: 1,
                req: 0,
            },
        );
        spell_chains.insert(
            1244,
            SpellChainNode {
                prev: 1243,
                first: 1243,
                rank: 2,
                req: 0,
            },
        );
        spell_chains.insert(
            1245,
            SpellChainNode {
                prev: 1244,
                first: 1243,
                rank: 3,
                req: 0,
            },
        );
        SpellStore {
            spells,
            spell_chains,
            ..SpellStore::default()
        }
    }

    /// S9x1: `is_area_effect_target` mirrors the oracle
    /// `IsAreaEffectTarget` switch (`SpellEntry.h:374`)
    /// exactly — 7/8/15/16/20/24/28/30/31/33/34/37/52/56/61
    /// true (29 friend-dynobj and 54 cone notably absent
    /// on both sides), everything else false.
    #[test]
    fn area_effect_target_matches_oracle_set() {
        for t in [7_u32, 8, 15, 16, 20, 24, 28, 30, 31, 33, 34, 37, 52, 56, 61] {
            assert!(
                SpellEntry::is_area_effect_target(t),
                "oracle area-effect target {t} must be true"
            );
        }
        for t in [
            0_u32, 1, 2, 3, 4, 5, 6, 9, 11, 17, 18, 19, 21, 22, 25, 26, 27, 29, 32, 35, 36, 38, 39,
            40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 53, 54, 55, 57, 58, 59, 60, 62, 63,
        ] {
            assert!(
                !SpellEntry::is_area_effect_target(t),
                "non-area target {t} must be false"
            );
        }
    }

    #[test]
    fn aura_rank_selection_walks_chain_by_target_level() {
        let store = buff_chain_store();
        // Fast case: level 60 qualifies for rank 3.
        assert_eq!(store.select_aura_rank_for_level(1245, 60), Some(1245));
        // Level 5: 5 + 10 = 15 qualifies for rank 2
        // (spellLevel 12) but not rank 3 (24).
        assert_eq!(store.select_aura_rank_for_level(1245, 5), Some(1244));
        // Level 2: 2 + 10 = 12 qualifies for rank 2
        // (spellLevel 12) but not rank 3 (24).
        assert_eq!(store.select_aura_rank_for_level(1245, 2), Some(1244));
        // Level 1: 1 + 10 = 11 falls below rank 2,
        // rank 1 (spellLevel 1) qualifies.
        assert_eq!(store.select_aura_rank_for_level(1245, 1), Some(1243));
        // Boundary: level + 10 == spellLevel qualifies.
        assert_eq!(store.select_aura_rank_for_level(1245, 14), Some(1245));
        // Just below the rank 3 boundary: rank 2.
        assert_eq!(store.select_aura_rank_for_level(1245, 13), Some(1244));
        // Unknown spell: no selection.
        assert_eq!(store.select_aura_rank_for_level(999_999, 5), None);
    }

    #[test]
    fn aura_rank_selection_skips_non_buffs() {
        let mut store = buff_chain_store();
        // Passive rank 3: fast case aside, a low-level
        // target keeps the requested id.
        store.spells.get_mut(&1245).unwrap().attributes = 0x40;
        assert_eq!(store.select_aura_rank_for_level(1245, 1), Some(1245));
        // Direct damage (no aura shape on any effect):
        // no selection.
        store.spells.get_mut(&1245).unwrap().attributes = 0;
        for eff in &mut store.spells.get_mut(&1245).unwrap().effects {
            eff.effect = effect::SCHOOL_DAMAGE;
        }
        assert_eq!(store.select_aura_rank_for_level(1245, 1), Some(1245));
        // Unranked buff (no chain node): no selection.
        store.spell_chains.remove(&1245);
        for eff in &mut store.spells.get_mut(&1245).unwrap().effects {
            eff.effect = effect::APPLY_AURA;
        }
        assert_eq!(store.select_aura_rank_for_level(1245, 1), Some(1245));
    }

    fn tables_with(cast_ms: i32, duration_ms: i32) -> SpellDbcTables {
        let mut tables = SpellDbcTables::default();
        tables.cast_times.insert(
            1,
            crate::entry::CastTimeEntry {
                cast_time: cast_ms,
                cast_time_per_level: 0,
                min_cast_time: 0,
            },
        );
        tables.durations.insert(
            1,
            crate::entry::DurationEntry {
                duration: duration_ms,
                duration_per_level: 0,
                max_duration: duration_ms,
            },
        );
        tables
    }

    #[allow(clippy::large_types_passed_by_value)]
    fn entry_with(effects: [SpellEffectData; 3]) -> SpellEntry {
        SpellEntry {
            casting_time_index: 1,
            duration_index: 1,
            spell_level: 60,
            effects,
            ..SpellEntry::default()
        }
    }

    #[test]
    fn form_apply_predicate_matches_fork_gates() {
        // passive-like + stance-admitting + no
        // EX2-not-shapeshifted gate; 24864 keeps its verbatim Cat
        // special-case.
        let mut e = SpellEntry::default();
        assert!(!e.is_need_cast_spell_at_form_apply(1));
        e.attributes = 0x40;
        e.stances = 1;
        assert!(e.is_need_cast_spell_at_form_apply(1));
        assert!(!e.is_need_cast_spell_at_form_apply(5));
        assert!(!e.is_need_cast_spell_at_form_apply(0));
        e.attributes_ex2 = 0x0008_0000;
        assert!(!e.is_need_cast_spell_at_form_apply(1));
        e.attributes_ex2 = 0;
        e.stances = 0;
        e.id = 24864;
        assert!(e.is_need_cast_spell_at_form_apply(1));
        assert!(!e.is_need_cast_spell_at_form_apply(5));
    }

    #[test]
    fn from_behind_custom_flag_matches_oracle() {
        // Attribute shape (`AttributesEx2 == 0x10_0000` with
        // `AttributesEx 0x200`, `SpellEntry.h:867`).
        let attr = SpellEntry {
            attributes_ex2: 0x0010_0000,
            attributes_ex: 0x0000_0200,
            ..SpellEntry::default()
        };
        assert!(attr.is_from_behind_only());
        // Custom-flag half (`SPELL_CUSTOM_BEHIND_TARGET`,
        // `0x040` from the DB `customFlags` column).
        let flag = SpellEntry {
            custom: 0x040,
            ..SpellEntry::default()
        };
        assert!(flag.is_from_behind_only());
        // Unrelated custom bits do not trigger it.
        let other = SpellEntry {
            custom: 0x080,
            ..SpellEntry::default()
        };
        assert!(!other.is_from_behind_only());
        assert!(!SpellEntry::default().is_from_behind_only());
    }

    #[test]
    fn percentage_cost_uses_create_pools_not_max() {
        // Percentage costs ride the *create* (base)
        // mana/health pools, never the geared max —
        // 100%-cost pet summons cast from roughly half
        // a geared pool. Rage-class powers keep max.
        let mut entry = entry_with([SpellEffectData::default(); 3]);
        entry.mana_cost_percentage = 100;
        entry.power_type = crate::defines::power::MANA;
        assert_eq!(
            entry.power_cost(500, 3000, 2000, 1200, 1500, 0, 0, 0, 0.0),
            1200
        );
        entry.power_type = crate::defines::power::HEALTH;
        assert_eq!(
            entry.power_cost(500, 3000, 2000, 1200, 1500, 0, 0, 0, 0.0),
            1500
        );
        entry.power_type = crate::defines::power::ENERGY;
        assert_eq!(
            entry.power_cost(500, 3000, 2000, 1200, 1500, 0, 0, 0, 0.0),
            3000
        );
    }

    #[test]
    fn ranked_per_level_cost_scales_with_rank() {
        // `Spell.cpp:7051`: cost 50, per-level 10, base 3
        // (the 91026 shape). Rank 0 (the player read) pays
        // 20; rank 10 (a level-10 creature) pays 40.
        let mut entry = entry_with([SpellEffectData::default(); 3]);
        entry.mana_cost = 50;
        entry.mana_cost_per_level = 10;
        entry.base_level = 3;
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 0, 0, 0.0), 20);
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 10, 0, 0, 0.0), 40);
        // `maxLevel` caps the rank the caller passes, but a
        // capped rank still flows through the same equation:
        // rank 5 (cap for `maxLevel` 1) pays 30.
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 5, 0, 0, 0.0), 30);
    }

    #[test]
    fn school_flat_mod_shifts_cost_signed() {
        // `Spell.cpp:7080`: the signed school flat modifier
        // adds after the percentage arm, before the zero
        // floor. Cost 100 + 50 pays 150; 100 - 30 pays 70;
        // 10 - 50 floors at 0.
        let mut entry = entry_with([SpellEffectData::default(); 3]);
        entry.mana_cost = 100;
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 50, 0, 0.0), 150);
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, -30, 0, 0.0), 70);
        entry.mana_cost = 10;
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, -50, 0, 0.0), 0);
        // The use-all-mana drain returns before the flat
        // modifier, as in the oracle: pool 77, not 127.
        entry.mana_cost = 100;
        entry.attributes_ex = 0x0000_0002;
        entry.power_type = crate::defines::power::MANA;
        assert_eq!(entry.power_cost(77, 100, 100, 100, 100, 0, 50, 0, 0.0), 77);
    }

    #[test]
    fn creature_level_scaling_cuts_cost() {
        // `Spell.cpp:7088-7089`: the scaling attribute
        // divides by `(1.117 * spellLevel / casterLevel -
        // 0.1327)` in `f32`, truncating toward zero. Cost
        // 100, spell level 20, caster level 10 (the 91980
        // probe shape): `100 / 2.1013 = 47.59` pays 47.
        // The attr-unset twin pays the full 100.
        let mut entry = entry_with([SpellEffectData::default(); 3]);
        entry.mana_cost = 100;
        entry.spell_level = 20;
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 0, 10, 0.0), 100);
        entry.attributes = 0x0008_0000;
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 0, 10, 0.0), 47);
    }

    #[test]
    fn creature_level_scaling_truncates_toward_zero() {
        // Truncation direction, not rounding: cost 105 at
        // the same levels quotients 49.97, which pays 49
        // (rounding would pay 50).
        let mut entry = entry_with([SpellEffectData::default(); 3]);
        entry.mana_cost = 105;
        entry.spell_level = 20;
        entry.attributes = 0x0008_0000;
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 0, 10, 0.0), 49);
    }

    #[test]
    fn creature_level_scaling_level_zero_falls_through_to_zero() {
        // Caster level 0 (a missing Rust record; C++
        // `Unit`s never carry it) falls through the `f32`
        // math — `x / +inf`, `NaN as i32` — to 0. The
        // Lean model pins the same 0 explicitly.
        let mut entry = entry_with([SpellEffectData::default(); 3]);
        entry.mana_cost = 100;
        entry.spell_level = 20;
        entry.attributes = 0x0008_0000;
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 0, 0, 0.0), 0);
    }

    #[test]
    fn school_pct_mult_scales_cost() {
        // `Spell.cpp:7093`: the school percent multiplier
        // scales the post-flat, post-scaling total by
        // `(1.0 + mult)` in `f32`, truncating toward zero.
        // Cost 100 with a 0.5 field (the 91020 probe
        // shape) pays 150; a zero field is the identity.
        let mut entry = entry_with([SpellEffectData::default(); 3]);
        entry.mana_cost = 100;
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 0, 0, 0.5), 150);
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 0, 0, 0.0), 100);
    }

    #[test]
    fn school_pct_mult_truncates_toward_zero() {
        // Truncation direction, not rounding: cost 100
        // with a 0.037 field products 103.7, which pays
        // 103 (rounding would pay 104).
        let mut entry = entry_with([SpellEffectData::default(); 3]);
        entry.mana_cost = 100;
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 0, 0, 0.037), 103);
    }

    #[test]
    fn school_pct_mult_floor_applies_after() {
        // The floor applies after the multiplier: a -2.0
        // field drives cost 100 to -100, which pays 0 —
        // and a discounting -0.5 field pays 50.
        let mut entry = entry_with([SpellEffectData::default(); 3]);
        entry.mana_cost = 100;
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 0, 0, -2.0), 0);
        assert_eq!(entry.power_cost(0, 100, 100, 100, 100, 0, 0, 0, -0.5), 50);
    }

    #[test]
    fn coefficient_math_matches_fork_formulas() {
        // Direct 3.5s cast: coeff = 3500/3500 = 1.0.
        let e = entry_with(
            [SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                ..SpellEffectData::default()
            }; 3],
        );
        let t = tables_with(3500, 0);
        assert!((e.default_coefficient(&t, false) - 1.0).abs() < 1e-6);
        // Instant direct clamps to 1500/3500.
        let t0 = tables_with(0, 0);
        assert!((e.default_coefficient(&t0, false) - 1500.0 / 3500.0).abs() < 1e-6);
        // Area target halves.
        let mut area = e.clone();
        area.effects[0].implicit_target_a = 15;
        assert!((area.default_coefficient(&t, false) - 0.5).abs() < 1e-6);

        // DoT 15s, 3s ticks (5 ticks), instant cast:
        // cast-for-bonus 3500, DotFactor 15000/15000/5=0.2.
        let dot = entry_with(
            [SpellEffectData {
                effect: effect::APPLY_AURA,
                apply_aura_name: aura_type::PERIODIC_DAMAGE,
                amplitude: 3000,
                ..SpellEffectData::default()
            }; 3],
        );
        let td = tables_with(0, 15000);
        assert_eq!(dot.aura_max_ticks(&td), 5);
        assert!((dot.default_coefficient(&td, true) - 0.2).abs() < 1e-6);

        // Level penalty: spellLevel 12 -> 1 - 8*0.0375 = 0.7;
        // 0 and >20 are penalty-free.
        let mut low = e.clone();
        low.spell_level = 12;
        assert!((low.level_penalty() - 0.7).abs() < 1e-6);
        low.spell_level = 0;
        assert!((low.level_penalty() - 1.0).abs() < 1e-6);

        // Seal of Command custom coefficient.
        let mut soc = e;
        soc.id = 20424;
        soc.spell_family_name = 10;
        assert!((soc.custom_coefficient(0.99, true, 1, None) - 0.20).abs() < 1e-6);
        assert!((soc.custom_coefficient(0.99, false, 1, None) - 0.29).abs() < 1e-6);
    }

    #[test]
    fn effect_value_scaling_matches_fork() {
        // Spell 6118 shape (audit exemplar): baseLevel
        // 22, spellLevel 99, maxLevel 27, base 59,
        // +1/level — yields a negative amount at
        // caster 19 (level clamps to 22, 22-99 = -77);
        // downstream guards clamp it. The formula
        // must reproduce that exactly.
        struct ZeroRng;
        impl crate::entry::SpellRng for ZeroRng {
            fn irand(&mut self, min: i32, _max: i32) -> i32 {
                min
            }
            fn frand01(&mut self) -> f32 {
                0.0
            }
        }
        let mut e = entry_with(
            [SpellEffectData {
                effect: effect::APPLY_AURA,
                base_points: 59,
                base_dice: 1,
                die_sides: 1,
                real_points_per_level: 1.0,
                ..SpellEffectData::default()
            }; 3],
        );
        e.base_level = 22;
        e.spell_level = 99;
        e.max_level = 27;
        let v = e.calculate_effect_value(0, 19, 0, &mut ZeroRng);
        assert!((v - (59.0 - 77.0 + 1.0)).abs() < 1e-6, "value {v}");

        // SCALES_WITH_CREATURE_LEVEL ratio (class-1 CLS
        // melee damage 20 at spell level, 30 at caster).
        e.attributes = 0x0008_0000;
        e.spell_level = 20;
        let scaled =
            e.creature_level_scaled(0, 100.0, 30, &|lvl| if lvl == 20 { 20.0 } else { 30.0 });
        assert!((scaled - 150.0).abs() < 1e-6, "scaled {scaled}");
        // No attribute -> identity.
        e.attributes = 0;
        let same = e.creature_level_scaled(0, 100.0, 30, &|_| 99.0);
        assert!((same - 100.0).abs() < 1e-6);
    }

    #[test]
    fn custom_base_points_replace_base() {
        // With effBasePoints: value starts at bp - baseDice,
        // then level/dice math (here dieSides 1 adds
        // baseDice back, so bp + level term).
        struct ZeroRng;
        impl crate::entry::SpellRng for ZeroRng {
            fn irand(&mut self, min: i32, _max: i32) -> i32 {
                min
            }
            fn frand01(&mut self) -> f32 {
                0.0
            }
        }
        let mut e = entry_with(
            [SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                base_points: 10,
                base_dice: 1,
                die_sides: 1,
                real_points_per_level: 2.0,
                ..SpellEffectData::default()
            }; 3],
        );
        e.spell_level = 10;
        // No override: 10 + (20-10)*2 + 1 = 31.
        let plain = e.calculate_effect_value_bp(0, 20, 0, &mut ZeroRng, None);
        assert!((plain - 31.0).abs() < 1e-6, "plain {plain}");
        // bp 100: (100-1) + 20 + 1 = 120.
        let custom = e.calculate_effect_value_bp(0, 20, 0, &mut ZeroRng, Some(100));
        assert!((custom - 120.0).abs() < 1e-6, "custom {custom}");
        // bp 0 still engages (not the same as no override):
        // (0-1) + 20 + 1 = 20.
        let zero = e.calculate_effect_value_bp(0, 20, 0, &mut ZeroRng, Some(0));
        assert!((zero - 20.0).abs() < 1e-6, "zero {zero}");
        // Signed dither keeps the sign.
        assert_eq!(super::dither(-2.5, &mut ZeroRng), -2);
        assert_eq!(super::dither(2.5, &mut ZeroRng), 2);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact binary fractions under test
    fn spell_mod_composition_matches_fork() {
        // Flat adds before percent scales the sum.
        assert_eq!(spell_mod_apply(100.0, 10.0, 20.0), 132.0);
        // Nature's Swiftness shape: -100% cast time.
        assert_eq!(spell_mod_apply(1500.0, 0.0, -100.0), 0.0);
        // Identity at no mods.
        assert_eq!(spell_mod_apply(42.0, 0.0, 0.0), 42.0);
    }
}

/// Exclusivity-classification regressions: paladin
/// seal/blessing/judgement/aura shapes,
/// curse/sting/armor/shout/snare shapes, rank and strength
/// compares, the three single-class predicates, and the
/// `IsNoStackSpellDueToSpell` predicate pins (JEF-535 arm1).
#[cfg(test)]
mod spell_specific_tests {
    use super::{
        SpellChainNode, SpellEffectData, SpellEntry, SpellSpecific, SpellStore,
        is_single_from_per_target, is_single_from_per_target_per_caster,
        is_single_ranks_per_target, is_single_target_spells,
    };
    use crate::defines::{aura, effect};
    use crate::defines::{aura as aura_type, target as tgt};

    fn aura_effect(aura_id: u32, base_points: i32) -> SpellEffectData {
        SpellEffectData {
            effect: effect::APPLY_AURA,
            apply_aura_name: aura_id,
            implicit_target_a: 1,
            base_points,
            ..Default::default()
        }
    }

    fn paladin(flags: u64) -> SpellEntry {
        SpellEntry {
            id: 9401,
            spell_family_name: 10,
            spell_family_flags: flags,
            base_level: 1,
            ..Default::default()
        }
    }

    #[test]
    fn seal_blessing_judgement_aura_shapes() {
        assert_eq!(paladin(0x200).spell_specific(), SpellSpecific::Seal);
        assert_eq!(paladin(0x0200_0000).spell_specific(), SpellSpecific::Seal);
        assert_eq!(paladin(0x0800_0000).spell_specific(), SpellSpecific::Seal);
        assert_eq!(paladin(0x100).spell_specific(), SpellSpecific::Blessing);
        let mut judgement = paladin(0x400);
        judgement.effects = [
            aura_effect(aura::MOD_STAT, -5),
            SpellEffectData::default(),
            SpellEffectData::default(),
        ];
        assert_eq!(judgement.spell_specific(), SpellSpecific::Judgement);
        let mut party_aura = paladin(0);
        party_aura.effects = [
            SpellEffectData {
                effect: effect::APPLY_AREA_AURA_PARTY,
                implicit_target_a: 1,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ];
        assert_eq!(party_aura.spell_specific(), SpellSpecific::Aura);
        // Seal flags win over the judgement mask overlap.
        assert_eq!(
            paladin(0x200 | 0x40000).spell_specific(),
            SpellSpecific::Seal
        );
        // Judgement needs a real level.
        let mut no_level = paladin(0x400);
        no_level.base_level = 0;
        assert_eq!(no_level.spell_specific(), SpellSpecific::Normal);
    }

    #[test]
    fn curse_sting_armor_shout_snare_shapes() {
        let mut curse = SpellEntry {
            id: 980,
            spell_family_name: 5,
            dispel: 2,
            base_level: 1,
            ..Default::default()
        };
        curse.effects = [
            aura_effect(aura::PERIODIC_DAMAGE, 10),
            SpellEffectData::default(),
            SpellEffectData::default(),
        ];
        assert_eq!(curse.spell_specific(), SpellSpecific::Curse);
        let sting = SpellEntry {
            id: 1978,
            spell_family_name: 9,
            dispel: 4,
            base_level: 1,
            ..Default::default()
        };
        assert_eq!(sting.spell_specific(), SpellSpecific::Sting);
        let mage_armor = SpellEntry {
            id: 168,
            spell_family_name: 3,
            spell_family_flags: 0x0200_0000,
            base_level: 1,
            ..Default::default()
        };
        assert_eq!(mage_armor.spell_specific(), SpellSpecific::MageArmor);
        let shout = SpellEntry {
            id: 469,
            spell_family_name: 4,
            spell_family_flags: 0x0080_0001_0000,
            base_level: 1,
            ..Default::default()
        };
        assert_eq!(shout.spell_specific(), SpellSpecific::PositiveShout);
        let mut snare = SpellEntry {
            id: 5116,
            base_level: 1,
            ..Default::default()
        };
        snare.effects = [
            aura_effect(aura::MOD_DECREASE_SPEED, -10),
            SpellEffectData::default(),
            SpellEffectData::default(),
        ];
        assert_eq!(snare.spell_specific(), SpellSpecific::Snare);
        // Daze-shaped slows (prevents-anim) are not snares.
        snare.attributes_ex = 0x0004_0000;
        assert_eq!(snare.spell_specific(), SpellSpecific::Normal);
    }

    #[test]
    fn hunter_aspect_keys_on_active_icon() {
        // Hunter-family spell carrying `activeIconID == 122`
        // (the aspect shape, `SpellEntry.cpp`
        // `GetSpellSpecific`).
        let aspect = SpellEntry {
            id: 20001,
            spell_family_name: 9,
            active_icon_id: 122,
            base_level: 1,
            ..Default::default()
        };
        assert_eq!(aspect.spell_specific(), SpellSpecific::Aspect);
        // Auto Shot shares the icon value but is excluded by id.
        let auto = SpellEntry {
            id: 75,
            spell_family_name: 9,
            active_icon_id: 122,
            base_level: 1,
            ..Default::default()
        };
        assert_eq!(auto.spell_specific(), SpellSpecific::Normal);
        // The sting gate runs first: a poison-dispel hunter spell
        // with the aspect icon still classifies as Sting.
        let sting = SpellEntry {
            id: 20002,
            spell_family_name: 9,
            dispel: 4,
            active_icon_id: 122,
            base_level: 1,
            ..Default::default()
        };
        assert_eq!(sting.spell_specific(), SpellSpecific::Sting);
        // Generic-family Aspect of the Beast keeps its id gate.
        let beast = SpellEntry {
            id: 13161,
            base_level: 1,
            ..Default::default()
        };
        assert_eq!(beast.spell_specific(), SpellSpecific::Aspect);
        // The icon value does not leak across families: a mage
        // armor spell carrying it still classifies by family.
        let mage = SpellEntry {
            id: 168,
            spell_family_name: 3,
            spell_family_flags: 0x0200_0000,
            active_icon_id: 122,
            base_level: 1,
            ..Default::default()
        };
        assert_eq!(mage.spell_specific(), SpellSpecific::MageArmor);
    }

    #[test]
    fn rank_compare_sign_matches_fork() {
        let mk = |id: u32, points: i32| {
            let mut e = SpellEntry {
                id,
                ..Default::default()
            };
            e.effects = [
                aura_effect(aura::MOD_STAT, points),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ];
            e
        };
        assert!(mk(2, 20).compare_aura_ranks(&mk(1, 10)) > 0);
        assert!(mk(1, 10).compare_aura_ranks(&mk(2, 20)) < 0);
        assert_eq!(mk(1, 10).compare_aura_ranks(&mk(1, 10)), 0);
        // Negative-shape dots invert the diff.
        let dot = |id: u32, points: i32| {
            let mut e = SpellEntry {
                id,
                ..Default::default()
            };
            e.effects = [
                aura_effect(aura::PERIODIC_DAMAGE, points),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ];
            e
        };
        assert!(dot(2, -20).compare_aura_ranks(&dot(1, -10)) > 0);
        assert!(dot(1, -10).compare_aura_ranks(&dot(2, -20)) < 0);
    }

    #[test]
    fn strength_compare_matches_fork() {
        let mk = |id: u32, points: i32| {
            let mut e = SpellEntry {
                id,
                ..Default::default()
            };
            e.effects = [
                aura_effect(aura::MOD_DECREASE_SPEED, points),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ];
            e
        };
        assert!(mk(2, -30).compare_spell_specific_auras(&mk(1, -10), -1, -1));
        assert!(!mk(1, -10).compare_spell_specific_auras(&mk(2, -30), -1, -1));
        assert!(!mk(1, -10).compare_spell_specific_auras(&mk(1, -10), -1, -1));
    }

    #[test]
    fn predicates_match_fork_lists() {
        use SpellSpecific::{Aura, Blessing, Curse, Food, Judgement, Normal, Seal, Snare, WellFed};
        assert!(is_single_from_per_target(Seal, Seal));
        assert!(!is_single_from_per_target(Seal, Blessing));
        assert!(is_single_from_per_target(Snare, Snare));
        // JEF-534 arm 1 (EXC-AUR-6): `WellFed` rides the
        // per-target table (`SpellEntry.h:153`); food and
        // well-fed never gate each other (`:163-168` omit
        // the cross arms).
        assert!(is_single_from_per_target(WellFed, WellFed));
        assert!(!is_single_from_per_target(Food, WellFed));
        assert!(!is_single_from_per_target(WellFed, Food));
        assert!(is_single_from_per_target_per_caster(Blessing, Blessing));
        assert!(is_single_from_per_target_per_caster(Judgement, Judgement));
        assert!(!is_single_from_per_target_per_caster(Blessing, Curse));
        assert!(!is_single_from_per_target_per_caster(Seal, Seal));
        assert!(is_single_ranks_per_target(Curse, Curse));
        assert!(is_single_ranks_per_target(Aura, Aura));
        assert!(!is_single_ranks_per_target(Seal, Seal));
        assert!(!is_single_ranks_per_target(Normal, Normal));
    }

    // JEF-540: single-target pair derivation
    // (`Spells::IsSingleTargetSpells`,
    // `SpellEntry.cpp:254-271`): equal (family, icon) pairs,
    // or shared judgement/polymorph specifics.
    #[test]
    fn single_target_pair_derivation() {
        let pair = |family: u32, icon: u32| SpellEntry {
            spell_family_name: family,
            spell_icon_id: icon,
            ..Default::default()
        };
        assert!(is_single_target_spells(&pair(10, 7), &pair(10, 7)));
        assert!(!is_single_target_spells(&pair(10, 7), &pair(10, 8)));
        assert!(!is_single_target_spells(&pair(10, 7), &pair(11, 7)));
        // Shared judgement specific pairs across icons
        // (old Judgement of Command shape: icon 561).
        let mut j1 = pair(10, 561);
        j1.spell_visual = 5652;
        let mut j2 = pair(10, 999);
        j2.spell_family_flags = 0x400;
        j2.base_level = 1;
        assert_eq!(j1.spell_specific(), SpellSpecific::Judgement);
        assert_eq!(j2.spell_specific(), SpellSpecific::Judgement);
        assert!(is_single_target_spells(&j1, &j2));
        assert!(!is_single_target_spells(&j1, &pair(10, 7)));
        // The custom flag gates single-target-ness
        // (`SpellEntry.h:922`).
        let mut flagged = pair(10, 7);
        assert!(!flagged.has_single_target_aura());
        flagged.custom = 0x100;
        assert!(flagged.has_single_target_aura());
    }

    // JEF-481 regression: a Lightning-Shield-shaped spell
    // (flag 10 = 0x400, the C++ CF_SHAMAN_LIGHTNING_SHIELD bit)
    // classifies as an elemental shield family-blind per C++
    // `IsFitToFamilyMask`, and a chain-shaped 0x142 spell does NOT.
    #[test]
    fn probe_481_elemental_shield_bit_10() {
        let lightning = SpellEntry {
            id: 324,
            spell_family_name: 11,
            spell_family_flags: 0x400,
            ..Default::default()
        };
        assert!(
            lightning.is_elemental_shield(),
            "flag-10 Lightning Shield shape must classify as elemental shield"
        );
        let chain_shape = SpellEntry {
            id: 1064,
            spell_family_name: 11,
            spell_family_flags: 0x142,
            ..Default::default()
        };
        assert!(
            !chain_shape.is_elemental_shield(),
            "0x142 chain shape must NOT classify as elemental shield"
        );
        // C++ has no family gate (IsFitToFamilyMask checks bits only).
        let no_family = SpellEntry {
            id: 99999,
            spell_family_name: 0,
            spell_family_flags: 0x400,
            ..Default::default()
        };
        assert!(
            no_family.is_elemental_shield(),
            "0x400 without shaman family must still classify (no C++ gate)"
        );
    }

    // Dead-target predicates mirror the oracle
    // (`SpellEntry.h:879-898`): EX2 allow-dead and the
    // death-only shape (EX3 ghost bit, dead-target
    // mask arm, hardcoded 2584) feed
    // `can_target_dead_target`; the EX3 persist bit
    // feeds `is_death_persistent_spell` alone (it does
    // NOT imply can-target-dead — the `:1611`
    // backstop ORs the two).
    #[test]
    fn dead_target_predicates_mirror_oracle() {
        let plain = SpellEntry {
            id: 9401,
            ..Default::default()
        };
        assert!(!plain.is_death_only_spell());
        assert!(!plain.can_target_dead_target());
        assert!(!plain.is_death_persistent_spell());

        let allow_dead = SpellEntry {
            id: 9401,
            attributes_ex2: 0x0000_0001,
            ..Default::default()
        };
        assert!(!allow_dead.is_death_only_spell());
        assert!(allow_dead.can_target_dead_target());
        assert!(!allow_dead.is_death_persistent_spell());

        let ghost = SpellEntry {
            id: 9401,
            attributes_ex3: 0x0000_1000,
            ..Default::default()
        };
        assert!(ghost.is_death_only_spell());
        assert!(ghost.can_target_dead_target());
        assert!(!ghost.is_death_persistent_spell());

        for mask in [0x0000_0200_u32, 0x0000_0400, 0x0000_8000] {
            let masked = SpellEntry {
                id: 9401,
                targets: mask,
                ..Default::default()
            };
            assert!(
                masked.is_death_only_spell(),
                "targets mask {mask:#x} must be death-only"
            );
            assert!(
                masked.can_target_dead_target(),
                "targets mask {mask:#x} must target the dead"
            );
        }

        let resurrect_wait = SpellEntry {
            id: 2584,
            ..Default::default()
        };
        assert!(resurrect_wait.is_death_only_spell());
        assert!(resurrect_wait.can_target_dead_target());

        let persistent = SpellEntry {
            id: 8326,
            attributes_ex3: 0x0010_0000,
            ..Default::default()
        };
        assert!(!persistent.is_death_only_spell());
        assert!(!persistent.can_target_dead_target());
        assert!(persistent.is_death_persistent_spell());
    }

    // `CanTargetAliveState` (`SpellEntry.h:883-889`):
    // the death-only inversion plus the allow-dead
    // arm, over both victim states.
    #[test]
    fn alive_state_predicate_mirrors_oracle() {
        let plain = SpellEntry {
            id: 9401,
            ..Default::default()
        };
        assert!(plain.can_target_alive_state(true));
        assert!(!plain.can_target_alive_state(false));

        let allow_dead = SpellEntry {
            id: 9401,
            attributes_ex2: 0x0000_0001,
            ..Default::default()
        };
        assert!(allow_dead.can_target_alive_state(true));
        assert!(allow_dead.can_target_alive_state(false));

        for shape in [
            SpellEntry {
                id: 9401,
                attributes_ex3: 0x0000_1000,
                ..Default::default()
            },
            SpellEntry {
                id: 9401,
                targets: 0x0000_0400,
                ..Default::default()
            },
            SpellEntry {
                id: 2584,
                ..Default::default()
            },
        ] {
            assert!(shape.is_death_only_spell());
            assert!(!shape.can_target_alive_state(true));
            assert!(shape.can_target_alive_state(false));
        }
    }

    /// JEF-535 arm1: NS-shaped synthetic row (fam 2, `MOD_STAT`/`ta1`,
    /// positive, unchained) for the `is_no_stack_spell_due_to_spell`
    /// pins.
    fn nsrow(id: u32) -> SpellEntry {
        SpellEntry {
            id,
            dispel: 1,
            spell_family_name: 2,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_STAT,
                    base_points: 10,
                    implicit_target_a: tgt::UNIT_CASTER,
                    ..SpellEffectData::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..SpellEntry::default()
        }
    }

    /// JEF-408 GAT-19: two-argument positivity pins. Dispel
    /// reads the pair's friendliness; dispel-free spells match
    /// the 0-argument form on both polarities.
    #[test]
    fn is_positive_spell_for_dispel_pins() {
        let mut dispel = nsrow(91989);
        dispel.effects[0].effect = effect::DISPEL;
        dispel.effects[0].implicit_target_a = tgt::UNIT;
        // 0-argument keeps the target-fallback deviation (UNIT is
        // positive-fallback).
        assert!(dispel.is_positive_spell());
        // Two-argument reads friendliness.
        assert!(dispel.is_positive_spell_for(true));
        assert!(!dispel.is_positive_spell_for(false));
        // Dispel-free spells agree on both polarities.
        let pos = nsrow(9448);
        assert!(pos.is_positive_spell_for(true) && pos.is_positive_spell_for(false));
        let mut neg = nsrow(9452);
        neg.effects[0].implicit_target_a = tgt::UNIT_ENEMY;
        assert!(!neg.is_positive_spell());
        assert!(!neg.is_positive_spell_for(true) && !neg.is_positive_spell_for(false));
    }

    #[test]
    fn is_no_stack_head_pins() {
        let store = SpellStore::default();
        // Group pre-check inert without group rows: no rule fires.
        assert!(!store.spell_group_stack_veto(9448, 9449));
        // Same spell: AURA_UNIQUE decides.
        let mut unique = nsrow(9448);
        unique.attributes_ex = 0x0800;
        assert!(unique.is_no_stack_spell_due_to_spell(&unique, &store));
        let plain = nsrow(9448);
        assert!(!plain.is_no_stack_spell_due_to_spell(&plain, &store));
        // Resurrection sickness pairs only with itself.
        let mut sick = nsrow(15007);
        let other = nsrow(9449);
        assert!(!sick.is_no_stack_spell_due_to_spell(&other, &store));
        assert!(!other.is_no_stack_spell_due_to_spell(&sick, &store));
        sick.id = 9448;
        assert!(sick.is_no_stack_spell_due_to_spell(&other, &store));
        // Passive and non-passive stack.
        let mut passive = nsrow(9448);
        passive.attributes = 0x40;
        assert!(!passive.is_no_stack_spell_due_to_spell(&other, &store));
        assert!(!other.is_no_stack_spell_due_to_spell(&passive, &store));
    }

    #[test]
    fn is_no_stack_tail_pins() {
        let store = SpellStore::default();
        let a = nsrow(9448);
        let b = nsrow(9449);
        assert!(a.is_positive_spell() && b.is_positive_spell());
        // Identical shapes, same nonzero family: no-stack.
        assert!(a.is_no_stack_spell_due_to_spell(&b, &store));
        assert!(b.is_no_stack_spell_due_to_spell(&a, &store));
        // Family 0 never reaches the tail.
        let mut fam0 = nsrow(9450);
        fam0.spell_family_name = 0;
        assert!(!a.is_no_stack_spell_due_to_spell(&fam0, &store));
        // Family mismatch stacks.
        let mut fam3 = nsrow(9451);
        fam3.spell_family_name = 3;
        assert!(!a.is_no_stack_spell_due_to_spell(&fam3, &store));
        // Buff and debuff are never exclusive.
        let mut neg = nsrow(9452);
        neg.effects[0].implicit_target_a = tgt::UNIT_ENEMY;
        assert!(!neg.is_positive_spell());
        assert!(!a.is_no_stack_spell_due_to_spell(&neg, &store));
        // Potions stack.
        let mut pot_a = nsrow(9453);
        let mut pot_b = nsrow(9454);
        pot_a.spell_family_name = 13;
        pot_b.spell_family_name = 13;
        assert!(!pot_a.is_no_stack_spell_due_to_spell(&pot_b, &store));
        // Each tail shape field gates independently.
        let mut aura_diff = nsrow(9455);
        aura_diff.effects[0].apply_aura_name = aura_type::MOD_DECREASE_SPEED;
        assert!(!a.is_no_stack_spell_due_to_spell(&aura_diff, &store));
        let mut item_diff = nsrow(9456);
        item_diff.effects[0].item_type = 0x1;
        assert!(!a.is_no_stack_spell_due_to_spell(&item_diff, &store));
        let mut misc_diff = nsrow(9457);
        misc_diff.effects[0].misc_value = 1;
        assert!(!a.is_no_stack_spell_due_to_spell(&misc_diff, &store));
        let mut effect_diff = nsrow(9458);
        effect_diff.effects[0].effect = effect::HEAL;
        assert!(!a.is_no_stack_spell_due_to_spell(&effect_diff, &store));
        // Dummy-only pairs stack.
        let mut dummy_a = nsrow(9459);
        let mut dummy_b = nsrow(9461);
        for row in [&mut dummy_a, &mut dummy_b] {
            row.effects[0].effect = effect::DUMMY;
            row.effects[0].apply_aura_name = aura_type::DUMMY;
        }
        assert!(!dummy_a.is_no_stack_spell_due_to_spell(&dummy_b, &store));
        // Unchained family-0 damage pair still stacks: no chain
        // rows live in this default store, so JEF-533's `IsRank`
        // finds neither the chain nor the generic clause.
        let mut chain_hi = nsrow(9311);
        chain_hi.spell_family_name = 0;
        let mut chain_lo = nsrow(9310);
        chain_lo.spell_family_name = 0;
        chain_lo.effects[0].apply_aura_name = aura_type::PERIODIC_DAMAGE;
        chain_hi.effects[0].apply_aura_name = aura_type::PERIODIC_DAMAGE;
        assert!(!chain_lo.is_no_stack_spell_due_to_spell(&chain_hi, &store));
    }

    /// JEF-533: `IsRankSpellDueToSpell` pins (`SpellMgr.cpp:843-862`).
    /// Chain ranks fire through the table; the generic
    /// same-family/same-icon clause fires unchained; the same id
    /// never fires; icon-1 and generic families fall back to the
    /// chain (false without one).
    #[test]
    fn is_rank_spell_due_to_spell_pins() {
        let mut store = SpellStore::default();
        store.spell_chains.insert(
            9310,
            SpellChainNode {
                prev: 0,
                first: 9310,
                rank: 1,
                req: 0,
            },
        );
        store.spell_chains.insert(
            9311,
            SpellChainNode {
                prev: 9310,
                first: 9310,
                rank: 2,
                req: 0,
            },
        );
        let lo = nsrow(9310);
        let hi = nsrow(9311);
        assert!(hi.is_rank_spell_due_to_spell(&lo, &store));
        assert!(lo.is_rank_spell_due_to_spell(&hi, &store));
        assert!(!lo.is_rank_spell_due_to_spell(&lo, &store));
        // Generic clause: same family/flags/icon/visual on a
        // non-generic family, unchained.
        let mut generic_new = nsrow(91826);
        let mut generic_held = nsrow(91827);
        for row in [&mut generic_new, &mut generic_held] {
            row.spell_family_name = 3;
            row.spell_family_flags = 0x1;
            row.spell_icon_id = 999;
            row.spell_visual = 5;
        }
        generic_new.effects[0].base_points = 10;
        generic_held.effects[0].base_points = 20;
        assert!(generic_new.is_rank_spell_due_to_spell(&generic_held, &store));
        // Icon 1 never carries the generic clause.
        generic_held.spell_icon_id = 1;
        generic_new.spell_icon_id = 1;
        assert!(!generic_new.is_rank_spell_due_to_spell(&generic_held, &store));
        // Unrelated unchained pair: neither clause fires.
        assert!(!nsrow(9401).is_rank_spell_due_to_spell(&nsrow(9402), &store));
    }

    #[test]
    fn is_no_stack_special_pins() {
        let store = SpellStore::default();
        // Thunderfury pair stacks (isolated via same-icon shapes
        // that would otherwise fire the generic-icon arm).
        let mut tf_a = nsrow(21992);
        let mut tf_b = nsrow(27648);
        for row in [&mut tf_a, &mut tf_b] {
            row.spell_family_name = 0;
            row.spell_icon_id = 777;
            row.spell_visual = 5;
        }
        assert!(!tf_a.is_no_stack_spell_due_to_spell(&tf_b, &store));
        let mut tf_control = nsrow(21993);
        tf_control.spell_family_name = 0;
        tf_control.spell_icon_id = 777;
        tf_control.spell_visual = 5;
        assert!(tf_control.is_no_stack_spell_due_to_spell(&tf_b, &store));
        // Paladin seals never stack.
        let mut seal_a = nsrow(9340);
        let mut seal_b = nsrow(9341);
        for row in [&mut seal_a, &mut seal_b] {
            row.spell_family_name = 10;
            row.spell_family_flags = 0x200;
        }
        assert!(seal_a.is_seal_spell() && seal_b.is_seal_spell());
        assert!(seal_a.is_no_stack_spell_due_to_spell(&seal_b, &store));
        // Concentration auras stack.
        let mut conc_a = nsrow(9342);
        let mut conc_b = nsrow(9343);
        for row in [&mut conc_a, &mut conc_b] {
            row.spell_family_name = 10;
            row.spell_icon_id = 1487;
        }
        assert!(!conc_a.is_seal_spell());
        assert!(!conc_a.is_no_stack_spell_due_to_spell(&conc_b, &store));
        // Generic same-icon arm: icon 1 stacks, 516 exempt, a
        // modifier on either side vetoes.
        let mut icon_a = nsrow(9406);
        let mut icon_b = nsrow(9407);
        for row in [&mut icon_a, &mut icon_b] {
            row.spell_family_name = 3;
            row.spell_icon_id = 50;
            row.spell_visual = 7;
        }
        assert!(icon_a.is_no_stack_spell_due_to_spell(&icon_b, &store));
        let mut mod_b = icon_b.clone();
        mod_b.effects[0].apply_aura_name = aura_type::ADD_PCT_MODIFIER;
        assert!(!icon_a.is_no_stack_spell_due_to_spell(&mod_b, &store));
        let mut one_a = icon_a.clone();
        let mut one_b = nsrow(9408);
        one_b.spell_family_name = 3;
        one_b.spell_visual = 7;
        one_b.effects[0].apply_aura_name = aura_type::MOD_DECREASE_SPEED;
        one_a.id = 9409;
        one_a.spell_icon_id = 1;
        one_b.spell_icon_id = 1;
        assert!(!one_a.is_no_stack_spell_due_to_spell(&one_b, &store));
        let mut sprint_a = one_a.clone();
        let mut sprint_b = one_b.clone();
        sprint_a.id = 9410;
        sprint_b.id = 9411;
        sprint_a.spell_icon_id = 516;
        sprint_b.spell_icon_id = 516;
        assert!(!sprint_a.is_no_stack_spell_due_to_spell(&sprint_b, &store));
        // Mage Blink arm: flags plus visual/icon shape.
        let mut blink = nsrow(9412);
        blink.spell_family_name = 3;
        blink.spell_family_flags = 0x1_0000;
        let mut blink_imp = nsrow(9413);
        blink_imp.spell_family_name = 3;
        blink_imp.spell_visual = 72;
        blink_imp.spell_icon_id = 1499;
        assert!(!blink.is_no_stack_spell_due_to_spell(&blink_imp, &store));
        assert!(!blink_imp.is_no_stack_spell_due_to_spell(&blink, &store));
        // Shaman Windfury arm: disjoint masks stack.
        let mut wf_a = nsrow(9414);
        let mut wf_b = nsrow(9415);
        for row in [&mut wf_a, &mut wf_b] {
            row.spell_family_name = 11;
            row.spell_icon_id = 220;
        }
        wf_a.spell_family_flags = 0x1;
        wf_b.spell_family_flags = 0x2;
        assert!(!wf_a.is_no_stack_spell_due_to_spell(&wf_b, &store));
    }

    // JEF-535 arm2 (`SpellMgr.cpp:868`): a group-ruled pair
    // never consults the predicate body. The NS tail pair
    // (predicate-true, mirroring fixture 9448/9449) goes
    // false under a shared group; with no rows it reads
    // true; same-chain pairs collapse before any lookup.
    #[test]
    fn is_no_stack_group_precheck_pins() {
        use crate::defines::group_stack_rule;
        let a = nsrow(9448);
        let b = nsrow(9449);
        let bare = SpellStore::default();
        assert!(a.is_no_stack_spell_due_to_spell(&b, &bare));
        let mut grouped = SpellStore::default();
        grouped.spells.insert(a.id, a.clone());
        grouped.spells.insert(b.id, b.clone());
        let a32 = i32::try_from(a.id).expect("test spell ids fit i32");
        let b32 = i32::try_from(b.id).expect("test spell ids fit i32");
        grouped.install_spell_groups(
            &[(9001, a32), (9001, b32)],
            &[(9001, u32::from(group_stack_rule::POWERFULL_CHAIN))],
        );
        assert!(grouped.spell_group_stack_veto(a.id, b.id));
        assert!(!a.is_no_stack_spell_due_to_spell(&b, &grouped));
        // Same-chain pairs collapse to DEFAULT even with the
        // rows installed: the first-in-chain map runs first
        // (`SpellMgr.h:315-318`).
        grouped.spell_chains.insert(
            b.id,
            SpellChainNode {
                prev: a.id,
                first: a.id,
                rank: 2,
                req: 0,
            },
        );
        grouped.spell_chains.insert(
            a.id,
            SpellChainNode {
                prev: 0,
                first: a.id,
                rank: 1,
                req: 0,
            },
        );
        assert!(!grouped.spell_group_stack_veto(a.id, b.id));
        assert!(a.is_no_stack_spell_due_to_spell(&b, &grouped));
    }

    // JEF-535 arm3 head pins (`_IsExclusiveSpellAura`
    // `:8012-8079` + `ComputeExclusive` `:8170-8171`): raid
    // area auras, the stack-with-everything ids, food, and
    // passive holders never carry the flag; the Mongoose
    // arm reads the effect index as written.
    #[test]
    fn exclusive_flag_head_pins() {
        // Generic MOD_STAT buff is exclusive.
        let buff = nsrow(9448);
        assert!(buff.compute_exclusive(0, aura_type::MOD_STAT));
        // Out-of-range effect index reads false.
        assert!(!buff.compute_exclusive(3, aura_type::MOD_STAT));
        // Raid area auras stack.
        let mut raid = nsrow(9448);
        raid.effects[0].effect = effect::APPLY_AREA_AURA_RAID;
        assert!(!raid.compute_exclusive(0, aura_type::MOD_STAT));
        // Exception ids stack (one per list group).
        for id in [10693, 25804, 24932, 27664] {
            let exc = nsrow(id);
            assert!(
                !exc.compute_exclusive(0, aura_type::MOD_STAT),
                "exception id {id} must stack"
            );
        }
        // Elixir of the Mongoose: effect 0 exclusive, rest stack.
        let mongoose = nsrow(17538);
        assert!(mongoose.compute_exclusive(0, aura_type::MOD_STAT));
        assert!(!mongoose.compute_exclusive(1, aura_type::MOD_STAT));
        // Food stacks.
        let mut food = nsrow(9448);
        food.attributes_ex2 = 0x8000_0000;
        assert!(!food.compute_exclusive(0, aura_type::MOD_STAT));
        // Passive holders never carry the flag (either shape).
        let mut passive = nsrow(9448);
        passive.attributes = 0x40;
        assert!(!passive.compute_exclusive(0, aura_type::MOD_STAT));
        let mut dnd = nsrow(9448);
        dnd.attributes = 0x80;
        dnd.duration_index = 21;
        assert!(!dnd.compute_exclusive(0, aura_type::MOD_STAT));
        // DO_NOT_DISPLAY with any other duration index is live.
        dnd.duration_index = 5;
        assert!(dnd.compute_exclusive(0, aura_type::MOD_STAT));
        // The live aura name decides, not the proto slot aura.
        let mut stale = nsrow(9448);
        stale.effects[0].apply_aura_name = aura_type::DUMMY;
        assert!(stale.compute_exclusive(0, aura_type::MOD_STAT));
        assert!(!stale.compute_exclusive(0, aura_type::DUMMY));
    }

    // JEF-535 arm3 family pins (`:8080-8115`): the five
    // family-mask arms stack; neighboring bits stay live.
    #[test]
    fn exclusive_flag_family_pins() {
        let mut row = nsrow(9448);
        // Blood Pact (warlock bit 23).
        row.spell_family_name = 5;
        row.spell_family_flags = 1 << 23;
        assert!(!row.compute_exclusive(0, aura_type::MOD_STAT));
        row.spell_family_flags = 1 << 22;
        assert!(row.compute_exclusive(0, aura_type::MOD_STAT));
        // Strength of Earth (shaman bit 16).
        row.spell_family_name = 11;
        row.spell_family_flags = 1 << 16;
        assert!(!row.compute_exclusive(0, aura_type::MOD_STAT));
        // Battle Shout (warrior bit 16).
        row.spell_family_name = 4;
        row.spell_family_flags = 1 << 16;
        assert!(!row.compute_exclusive(0, aura_type::MOD_STAT));
        row.spell_family_flags = 1 << 17;
        assert!(row.compute_exclusive(0, aura_type::MOD_STAT));
        // Blessing of Might (paladin bits 1|28, either fires).
        row.spell_family_name = 10;
        row.spell_family_flags = 1 << 1;
        assert!(!row.compute_exclusive(0, aura_type::MOD_STAT));
        row.spell_family_flags = 1 << 28;
        assert!(!row.compute_exclusive(0, aura_type::MOD_STAT));
        row.spell_family_flags = 1 << 2;
        assert!(row.compute_exclusive(0, aura_type::MOD_STAT));
        // Aspect of the Hawk (hunter bit 20).
        row.spell_family_name = 9;
        row.spell_family_flags = 1 << 20;
        assert!(!row.compute_exclusive(0, aura_type::MOD_STAT));
        // A matching mask under the wrong family stays live.
        row.spell_family_name = 2;
        assert!(row.compute_exclusive(0, aura_type::MOD_STAT));
    }

    // JEF-535 arm3 aura pins (`:8121-8163`): the flat-true
    // arms, the bp/family-conditioned arms at their edges,
    // and the default-false tail.
    #[test]
    fn exclusive_flag_aura_pins() {
        let buff = nsrow(9448);
        for aura in [
            aura_type::MOD_HEALING_DONE,
            aura_type::MOD_DAMAGE_DONE,
            aura_type::MOD_ATTACK_POWER_PCT,
            aura_type::MOD_RANGED_ATTACK_POWER_PCT,
            aura_type::MOD_ATTACK_POWER,
            aura_type::MOD_RANGED_ATTACK_POWER,
            aura_type::MOD_POWER_REGEN,
            aura_type::MOD_DAMAGE_PERCENT_TAKEN,
            aura_type::MOD_STAT,
            aura_type::WATER_BREATHING,
            aura_type::MOD_SPELL_CRIT_CHANCE,
        ] {
            assert!(
                buff.compute_exclusive(0, aura),
                "aura {aura} must be exclusive"
            );
        }
        // Attacker spell crit: mages stack, others do not.
        assert!(buff.compute_exclusive(0, aura_type::MOD_ATTACKER_SPELL_CRIT_CHANCE));
        let mut mage = nsrow(9448);
        mage.spell_family_name = 3;
        assert!(!mage.compute_exclusive(0, aura_type::MOD_ATTACKER_SPELL_CRIT_CHANCE));
        // Resistance-exclusive never flags here (read-side max).
        assert!(!buff.compute_exclusive(0, aura_type::MOD_RESISTANCE_EXCLUSIVE));
        // Healing-pct: negative bp stacks, zero joins.
        let mut neg = nsrow(9448);
        neg.effects[0].base_points = -1;
        assert!(!neg.compute_exclusive(0, aura_type::MOD_HEALING_PCT));
        let mut zero = nsrow(9448);
        zero.effects[0].base_points = 0;
        assert!(zero.compute_exclusive(0, aura_type::MOD_HEALING_PCT));
        // Resistance-pct: shaman/priest stack, others join.
        let mut shaman = nsrow(9448);
        shaman.spell_family_name = 11;
        assert!(!shaman.compute_exclusive(0, aura_type::MOD_RESISTANCE_PCT));
        let mut priest = nsrow(9448);
        priest.spell_family_name = 6;
        assert!(!priest.compute_exclusive(0, aura_type::MOD_RESISTANCE_PCT));
        assert!(buff.compute_exclusive(0, aura_type::MOD_RESISTANCE_PCT));
        // Haste/speed: only the slowing direction joins.
        for aura in [aura_type::MOD_MELEE_HASTE, aura_type::MOD_DECREASE_SPEED] {
            assert!(
                !buff.compute_exclusive(0, aura),
                "aura {aura} with +bp must stack"
            );
            assert!(
                neg.compute_exclusive(0, aura),
                "aura {aura} with -bp must join"
            );
        }
        // Default tail: unlisted auras stack.
        for aura in [
            aura_type::MOD_RESISTANCE,
            aura_type::DUMMY,
            aura_type::PERIODIC_DAMAGE,
            aura_type::MOD_INCREASE_HEALTH,
        ] {
            assert!(!buff.compute_exclusive(0, aura), "aura {aura} must stack");
        }
    }
}
