//! Spell casting and auras: the `prepare -> cast -> go`
//! pipeline over [`SpellEntry`] data, applied in the
//! map tick, including target collection, GCD and
//! spell/category cooldowns, hit/resist/crit rolls,
//! aura slots/durations/periodic ticks, creature
//! death, and respawn scheduling.
//!
//! Recorded subset deviations: projectile delay is
//! implemented per target (the hit condition is
//! decided at launch; landing revalidates immunity,
//! evade, and creature-type per `CheckAtDelay`, and
//! single-reflected projectiles take the 1.5x return
//! flight; dealer values compute at landing rather
//! than snapshotted at launch, and the player
//! spell-batching delay for instant spells is not
//! modeled — the tick applies same-tick casts
//! synchronously), spell mods are implemented
//! for the wired ops (damage/dot, duration, range,
//! radius, crit chance/bonus, casting time, cost,
//! cooldown, GCD, pushback resist, spell bonus damage,
//! multiple value, haste, chance of success, resist
//! miss chance, charges, activation time, attack
//! power, speed, resist dispel chance, jump targets,
//! effect-past-first, spell-threat; spell-threat
//! rows scale damage/heal threat and drive bonus-threat
//! spells (`HandleThreatSpells`), chain jumps ride the
//! 2/3 near-caster fills with modded jump counts and
//! per-jump falloff (mode-6/45 jumps stay S16),
//! drain/burn/leech effects carry their modded
//! multiple values (mana-shield stays an aura-side
//! subset), non-party area-aura
//! variants and their radii ride unmodeled (only
//! `APPLY_AREA_AURA_PARTY` applies), spell bonus
//! Done/Taken implemented for magic-class
//! damage/heals (totem casters delegate to their
//! owner) and melee-class direct damage (AP
//! conversion with normalization, weapon-fit gates,
//! hunter-pet happiness, pet-melee flat proven zero,
//! the ranged-AP subset; weapon-based spells inherit
//! the school-gated flat/pct unscaled through the
//! weapon-school double gate while non-weapon spells
//! scale them through the implicit coeffs;
//! off-hand spells never occur
//! so the off-hand halving arm is vacuous; white
//! off-hand swings ride the AI swing path; ranged ammo
//! is consumed with the wand deviation noted and
//! thrown durability decremented at `take_ammo`),
//! melee spells roll dodge/parry/block
//! (player block stays shut: no shield detection);
//! cast-time
//! unit/dest/corpse LOS and facing ride the static
//! vmap tree (script-condition and chase in-reach LOS
//! ride it too — S2 — and the dynamic-GO half rides
//! alongside it — S3 — and pet-target
//! presence/vitality/LOS rides the
//! check-time arm (`Spell.cpp:5679`, S9d; the charm
//! fallback stays unmodeled), cast pushback
//! and single-target channeling (with
//! `DelayedChannel`) are implemented
//! (persistent-area/dynamic-object channels pending),
//! target shapes cover the unit, area (src/dest/cone/
//! party/raid/self-range/script-AoE, incl. the A/B
//! combos), and single-select (38/53) fills —
//! remaining: GO/item container shapes (no GO-target
//! plumbing; open-lock/activate effects unmodeled),
//! chain jumps from an explicit target (modes 6/45
//! with `EffectChainTarget` > 1, S16),
//! the (6,16) B-union (AI dest-centering design, S16),
//! row entry-match validation for 38, and
//! dest-from-entry for 46 — and creature corpses
//! decay on rank-based timers (accelerated when
//! looted; the skinned-to-zero arm stays deferred
//! per the loot comment). Recorded S9c minors:
//! landing revalidation converts the whole hit
//! (the per-effect immunity-mask strip,
//! `Spell.cpp:1162-1173`, is unmodeled); the group
//! fill keeps only alive, non-hostile members; the
//! looted acceleration skips the oracle's
//! respawn-time guards (`Creature.cpp:3223-3241`).

use mangos_entities::aura::{
    AuraEffectState, AuraHolder, AuraScriptState, MAX_AURAS, MAX_POSITIVE_AURAS, NULL_AURA_SLOT,
};
use mangos_entities::aura::{CooldownSnapshot, SavableAura};
use mangos_entities::unit::{
    DeathState, MAX_SPELL_SCHOOL, MAX_STATS, StatModGroup, StatModKind, UnitBase,
    apply_percent_mod_float_var,
};

/// `STAT_STAMINA` as an aura miscvalue.
const STAT_STAMINA_I32: i32 = 2;
/// `STAT_STRENGTH` as an aura miscvalue
/// (`SharedDefines.h:141`).
const STAT_STRENGTH_I32: i32 = 0;
/// `CF_HUNTER_SCORPID_STING` bit 15
/// (`SpellClassMask.h:256`, CM0 00008000). The
/// Improved-Scorpid-Sting branch keys on this mask
/// bit alone (`IsFitToFamilyMask`, no family-name
/// check, `SpellEntry.h:697`).
const SCORPID_STING_FAMILY_MASK: u64 = 1 << 15;
/// Triggered stamina-cut spell of the Improved
/// Scorpid Sting branch (`SpellAuras.cpp:4548`).
const SCORPID_STING_STAMINA_SPELL: u32 = 19486;

/// Map-coordinate clamp: half size minus 0.5; the grid
/// size is the f32 literal 533.33333.
#[allow(clippy::excessive_precision)]
const MAX_MAP_COORD: f32 = 32.0 * 533.333_33 - 0.5;

/// Druid forms whose apply/remove casts 9033 (form
/// switch in the shapeshift aura handler).
const DRUID_9033_FORMS: [u8; 7] = [1, 2, 3, 4, 5, 8, 31];

/// Form ids with dedicated power arms
/// (`ShapeshiftForm`, `SharedDefines.h:1437+`).
const FORM_CAT: u8 = 1;
const FORM_BEAR: u8 = 5;
const FORM_DIREBEAR: u8 = 8;
const FORM_BATTLESTANCE: u8 = 17;
const FORM_DEFENSIVESTANCE: u8 = 18;
const FORM_BERSERKERSTANCE: u8 = 19;
/// `CLASS_DRUID` (`SharedDefines.h:92`).
const CLASS_DRUID: u32 = 11;
/// Furor dummy icon (`SpellIconID` 238) and its
/// triggered energies (`SpellAuras.cpp:2395+`).
const FUROR_ICON: u32 = 238;
const FUROR_ENERGY_SPELL: u32 = 17099;
const FUROR_RAGE_SPELL: u32 = 17057;
/// Predatory Strikes dummy icon (`SpellIconID` 1563,
/// `StatSystem.cpp:263`): the `SPELL_AURA_DUMMY` aura
/// carrying the feral attack-power level multiplier.
const PREDATORY_STRIKES_ICON: u32 = 1563;

/// Power type a form runs (`HandleAuraModShapeshift`
/// apply arm, `SpellAuras.cpp:2374`): cat energy,
/// bears and stances rage, everything else keeps its
/// pool (`None`).
fn form_power_type(form: u8) -> Option<u8> {
    match form {
        FORM_CAT => Some(3), // POWER_ENERGY
        // Bears and stances run rage.
        FORM_BEAR | FORM_DIREBEAR | FORM_BATTLESTANCE | FORM_DEFENSIVESTANCE
        | FORM_BERSERKERSTANCE => Some(1), // POWER_RAGE
        _ => None,
    }
}

/// Tactical Mastery rage cap (`SpellAuras.cpp:2424`):
/// the `SPELL_AURA_OVERRIDE_CLASS_SCRIPTS` aura's
/// misc value 831-835 maps to 50-250 (×10 rage units);
/// the first nonzero wins, none means stance entry
/// wipes rage.
fn tactical_mastery_cap(holders: &[mangos_entities::aura::AuraHolder]) -> u32 {
    for holder in holders {
        for eff in holder.effects.iter().flatten() {
            if eff.aura_type == aura_type::OVERRIDE_CLASS_SCRIPTS {
                let cap = match eff.misc_value {
                    831 => 50,
                    832 => 100,
                    833 => 150,
                    834 => 200,
                    835 => 250,
                    _ => 0,
                };
                if cap != 0 {
                    return cap;
                }
            }
        }
    }
    0
}
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::buffer::PacketWriter;
use mangos_protocol::opcode_table::opcode_id as op;
use mangos_protocol::update_field_table::offsets;
use mangos_protocol::world::WorldPacket;
/// Loss-of-control bits in `UNIT_FIELD_FLAGS`,
/// holder-derived by `refresh_cc_flags`.
const UNIT_FLAG_SILENCED: u32 = 0x0000_2000;
const UNIT_FLAG_PACIFIED: u32 = 0x0002_0000;
const UNIT_FLAG_STUNNED: u32 = 0x0004_0000;
const UNIT_FLAG_CONFUSED: u32 = 0x0040_0000;
const UNIT_FLAG_FLEEING: u32 = 0x0080_0000;
const UNIT_FLAG_POSSESSED: u32 = 0x0100_0000;
/// `UNIT_FLAG_DISARMED` (`UnitDefines.h:562`),
/// holder-derived by `refresh_disarm_flag`. Not a CC
/// bit: it gates weapon use, not control, so it stays
/// out of the CC mask.
const UNIT_FLAG_DISARMED: u32 = 0x0020_0000;
const UNIT_FLAG_CC_MASK: u32 = UNIT_FLAG_SILENCED
    | UNIT_FLAG_PACIFIED
    | UNIT_FLAG_STUNNED
    | UNIT_FLAG_CONFUSED
    | UNIT_FLAG_FLEEING;

use mangos_spells::defines::{
    aura as aura_type, aura_interrupt_flag, aura_state, cast_result, dmg_class, effect, power,
    proc_ex, proc_flag, school, spell_interrupt_flag, spellmod, target as tgt,
};

use crate::procs::{ProcArgs, ProcRaiseCtx, att_type as proc_att_type};
use mangos_spells::{SpellEntry, entry::SpellThreatEntry, spell_mod_apply};
use mangos_threat::ThreatSpell;

use mangos_world_data::gameobject_template::TYPE_SPELL_FOCUS;
use mangos_world_data::spawn_support::RespawnTimes;

use crate::map::{CooldownEntry, LoadedCooldown, Map, MapEvent};

/// `UNIT_FLAG_IN_COMBAT`.
const UNIT_FLAG_IN_COMBAT: u32 = 0x0008_0000;
/// Berserker Rage, whose first effect amplifies rage
/// gained from damage taken (see `rage_reward_amount`).
const SPELL_BERSERKER_RAGE: u32 = 18_499;
/// `CAST_FLAG_UNKNOWN2`: the base `SMSG_SPELL_START` flags the
/// 1.12.1 client expects (`Spell::SendSpellStart`).
const CAST_FLAG_START_BASE: u16 = 0x0002;
/// `CAST_FLAG_UNKNOWN9`: the base `SMSG_SPELL_GO` flags the
/// 1.12.1 client expects (`Spell::SendSpellGo`).
const CAST_FLAG_GO_BASE: u16 = 0x0100;
/// `CAST_FLAG_AMMO`: projectile visual tail (`Spell::SendSpellStart`
/// / `SendSpellGo` set it when `SpellEntry::IsRangedSpell`, then
/// append `WriteAmmoToPacket`: u32 display id + u32 inventory
/// type).
const CAST_FLAG_AMMO: u16 = 0x0020;
/// `SPELL_MISS_NONE` (`SpellMissInfo`, `SpellDefines.h:162`): the
/// default `reflectResult` the oracle stamps on every non-reflect
/// miss (`Spell.cpp:1145-1146`).
pub(crate) const SPELL_MISS_NONE: u8 = 0;
/// `SPELL_MISS_REFLECT` (`SpellMissInfo`, `SpellDefines.h:173`):
/// the only miss condition whose `SMSG_SPELL_GO` entry carries a
/// trailing `reflectResult` byte (`Spell.cpp:4773-4774`).
pub(crate) const SPELL_MISS_REFLECT: u8 = 11;
/// Melee-spell miss bytes (`SpellMissInfo`,
/// `SpellDefines.h:163-168`).
pub(crate) const SPELL_MISS_MISS: u8 = 1;
pub(crate) const SPELL_MISS_RESIST: u8 = 2;
pub(crate) const SPELL_MISS_DODGE: u8 = 3;
pub(crate) const SPELL_MISS_PARRY: u8 = 4;
pub(crate) const SPELL_MISS_BLOCK: u8 = 5;
/// `SPELL_MISS_IMMUNE` (`SpellMissInfo`, `SpellDefines.h:169`):
/// the chained `reflectResult` the oracle stamps when a
/// reflected spell has no unit caster to roll against
/// (`Spell.cpp:1131`).
pub(crate) const SPELL_MISS_IMMUNE: u8 = 7;
/// `SPELL_MISS_EVADE` (`SpellMissInfo`,
/// `SpellDefines.h:168`): the launch-dispatch miss byte for
/// victims in evade mode (`SpellCaster.cpp:169-171`).
pub(crate) const SPELL_MISS_EVADE: u8 = 6;
/// `SPELL_ATTR_USES_RANGED_SLOT` (`SpellEntry::IsRangedSpell`):
/// all ranged abilities carry this attributes bit.
const SPELL_ATTR_USES_RANGED_SLOT: u32 = 0x0000_0002;
/// Crit bit for the damage log (u32 hit info).
const SPELL_HIT_TYPE_CRIT: u32 = 0x02;
/// `SPELL_ATTR_EX3_ALWAYS_HIT`.
pub(crate) const ATTR_EX3_ALWAYS_HIT: u32 = 0x0004_0000;
/// `SPELL_ATTR_EX3_REQUIRES_OFFHAND_WEAPON`
/// (`SpellDefines.h:919`): melee spell cast from the
/// off hand (`GetWeaponAttackType`,
/// `SpellEntry.cpp:431`).
pub(crate) const ATTR_EX3_REQUIRES_OFFHAND_WEAPON: u32 = 0x0100_0000;
/// `SPELL_ATTR_EX4_IGNORE_RESISTANCES`
/// (`SpellDefines.h:933`): custom flag, absent from
/// the 1.12 DBCs — set via `spell_mod` to make a spell
/// unresistable.
pub(crate) const ATTR_EX4_IGNORE_RESISTANCES: u32 = 0x0000_0001;
/// `CREATURE_STATIC_FLAG_NO_SPELL_DEFENSE`
/// (`CreatureDefines.h:114`, `static_flags1`): the
/// creature cannot resist spells — magic auto-hits.
pub(crate) const STATIC_FLAG_NO_SPELL_DEFENSE: u32 = 0x0000_8000;
/// `SPELL_ATTR_NO_AURA_CANCEL` (Attributes bit 31).
const ATTR_NO_AURA_CANCEL: u32 = 0x8000_0000;
/// `SPELL_ATTR_COOLDOWN_ON_EVENT` (Attributes bit 25).
const ATTR_COOLDOWN_ON_EVENT: u32 = 0x0200_0000;
/// `SPELL_ATTR_AURA_IS_DEBUFF` (Attributes bit 26).
const ATTR_AURA_IS_DEBUFF: u32 = 0x0400_0000;
/// `SPELL_ATTR_NOT_SHAPESHIFT` (Attributes bit 16).
const ATTR_NOT_SHAPESHIFT: u32 = 0x0001_0000;
/// `SPELL_ATTR_EX2_ALLOW_WHILE_NOT_SHAPESHIFTED` (bit 19).
const ATTR_EX2_ALLOW_WHILE_NOT_SHAPESHIFTED: u32 = 0x0008_0000;
/// `SHAPESHIFT_FLAG_STANCE` (`SpellShapeshiftForm` flags1 bit 0).
const SHAPESHIFT_FLAG_STANCE: u32 = 0x0000_0001;
/// `SPELL_EFFECT_INTERRUPT_CAST` / `SPELL_EFFECT_KNOCK_BACK`
/// for the binary-spell rule.
const EFFECT_INTERRUPT_CAST: u32 = 68;
const EFFECT_KNOCK_BACK: u32 = 98;
/// Aura ids not yet in `defines::aura`, used by the
/// binary-spell rule below.
const MOD_FEAR: u32 = 7;
const MOD_PACIFY: u32 = 25;
const MOD_SILENCE: u32 = 27;
const MOD_DISARM: u32 = 67;
const MOD_RESISTANCE: u32 = 22;
const MOD_DAMAGE_TAKEN: u32 = 14;

/// Target selector for a cast request (client-parsed
/// subset of `SpellCastTargets`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CastTarget {
    SelfCast,
    Unit(ObjectGuid),
    /// Ground destination (`TARGET_FLAG_DEST_LOCATION`;
    /// mask 0 fills it from the caster).
    Dest(Position),
    /// Corpse object target (`TARGET_FLAG_CORPSE_ALLY` /
    /// `CORPSE_ENEMY`): resurrect spells resolve it to
    /// the corpse's owner player at fill time.
    Corpse(ObjectGuid),
    /// Item target (`TARGET_FLAG_ITEM` 0x10 /
    /// `TARGET_FLAG_TRADE_ITEM` 0x1000): spells whose
    /// script reads `m_targets.getItemTarget` (Heavy
    /// Armor Kit 2833). The guid carries the item
    /// instance (`HighGuid::ITEM`, counter =
    /// `item_guid`); proto reads resolve through the
    /// caster's inventory + the item store.
    Item(ObjectGuid),
}

/// The cast item of an item-use cast: identity needed
/// for the `SMSG_SPELL_START`/`GO` first GUID, item
/// cooldown overrides, and charge consumption on take.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CastItemCtx {
    /// `item_instance.guid` of the used stack.
    pub item_guid: u32,
    /// Item template entry.
    pub item_entry: u32,
}

/// Caller-side cast overrides (the `CastSpell` overload set).
#[derive(Clone, Copy, Debug, Default)]
pub struct CastOptions {
    /// Triggered cast: skips power/GCD/cooldown/known
    /// checks and the `SMSG_SPELL_START` packet family changes.
    pub triggered: bool,
    /// The cast originates from an aura (periodic
    /// trigger, proc handler): the triggered-by-aura spell.
    /// Only these triggered casts skip taking power.
    pub triggered_by_aura: bool,
    /// Skip the known-spell check (creature API casts,
    /// login auras).
    pub skip_known: bool,
    /// Item-use cast (`SetCastItem`): no power cost,
    /// known check skipped, item cooldown overrides.
    pub cast_item: Option<CastItemCtx>,
    /// Custom per-effect base points (bp0..2
    /// overrides for the current cast).
    pub custom_base_points: [Option<i32>; 3],
    /// Aura spell that triggered this cast (0 = none).
    pub triggered_by_aura_spell: u32,
    /// Spell whose effect triggered this cast (0 = none).
    pub triggered_by_spell: u32,
}

/// One in-progress cast (`Spell` object subset).
#[allow(clippy::struct_excessive_bools)] // many-flag cast state struct
pub struct ActiveCast {
    pub spell_id: u32,
    pub target: CastTarget,
    pub remaining_ms: i32,
    pub total_ms: u32,
    pub triggered: bool,
    /// Aura-originated cast: skips the power cost where
    /// a plain triggered cast still pays.
    pub triggered_by_aura: bool,
    /// Pushback counter while casting.
    pub delay_count: u8,
    /// The spell is channeled.
    pub channeled: bool,
    /// Channel has started; false during a cast-time
    /// preparing phase.
    pub channeling: bool,
    /// Per-second channel cost timer (one per channel
    /// here).
    pub channel_cost_ms: i32,
    /// Charged spell modifiers already dropped for
    /// this cast: (source spell, effect index) keys.
    pub applied_mods: Vec<(u32, u8)>,
    /// Proc flags computed at prepare, split by
    /// attacker/victim side.
    pub proc_attacker_flags: u32,
    pub proc_victim_flags: u32,
    /// This cast may raise proc events (caster-proc
    /// subset).
    pub can_trigger_procs: bool,
    /// Cast by a proc handler.
    pub from_proc: bool,
    /// Item-use cast context.
    pub cast_item: Option<CastItemCtx>,
    /// Custom per-effect base-point overrides.
    pub custom_base_points: [Option<i32>; 3],
    /// Triggering aura spell id (0 = none).
    pub triggered_by_aura_spell: u32,
    /// Triggering spell id (0 = none).
    pub triggered_by_spell: u32,
    /// Per-cast script state set at init: the
    /// pre-rolled effect index for
    /// `spell_gnomeregan_collecting_fallout`.
    pub script_effect_pick: Option<u32>,
    /// Original caster position (movement interrupts —
    /// handled by `apply_movement` cancellation, kept
    /// for diagnostics).
    pub position: Position,
    /// Original caster when a caller casts on another
    /// unit's behalf (Spirit Heal's gossip select);
    /// `None` means the caster itself.
    pub original_caster: Option<ObjectGuid>,
}

/// One projectile-delayed target hit (runs the
/// `handle_delayed` path when its timer elapses):
/// the launch already sent `SMSG_SPELL_GO` and
/// rolled hit/miss. Damage/heal values are computed
/// at landing here rather than snapshotted at
/// launch — recorded deviation.
pub(crate) struct DelayedSpellHit {
    pub caster: ObjectGuid,
    pub spell_id: u32,
    pub caster_level: u32,
    pub victim: ObjectGuid,
    pub target: CastTarget,
    pub applied_mods: Vec<(u32, u8)>,
    pub ctx: ProcRaiseCtx,
    pub custom_base_points: [Option<i32>; 3],
    /// Item-use cast context, carried to delayed hits
    /// so the script lane still sees it.
    pub cast_item: Option<CastItemCtx>,
    /// Triggered cast bit, carried to delayed hits so
    /// the aura limit score still sees it.
    pub triggered: bool,
    pub triggered_by_aura_spell: u32,
    pub triggered_by_spell: u32,
    pub script_effect_pick: Option<u32>,
    pub original_caster: Option<ObjectGuid>,
    pub remaining_ms: i32,
    /// Last scheduled hit of its cast: runs the
    /// `finish()` tail after applying.
    pub finish: bool,
    /// A non-caster target missed at cast time, so a
    /// finishing-move spell keeps its combo points.
    pub missed_non_caster: bool,
    /// Chain-jump damage falloff (`Spell.cpp:2015`):
    /// the modded `DmgMultiplier` to this jump's power
    /// (1.0 for non-chain hits).
    pub damage_multiplier: f32,
}

/// Why a cast did not start (for the actor's logging;
/// the client packet is emitted by the map).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CastOutcome {
    Started,
    Failed(u8),
    UnknownSpell,
}

/// Aura remove modes, 1:1 with the C++ `AuraRemoveMode` order
/// (`Objects/UnitDefines.h:313-325`, JEF-538/EXC-AUR-22). The funnel's
/// holder-list result is mode-blind (Lean `removeCore_mode_blind`);
/// the mode reaches only the script-hook seams plus the Expire
/// combo-point arm, so Death/Delete/ShieldBreak/Channel/Range/Group
/// route faithfully today and read nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
#[allow(dead_code)] // Delete/ShieldBreak/Range/Group have no Rust producer
// yet (logout fast path, absorb break, area-aura range/group updates);
// ported for vocabulary completeness, wired when those paths land.
pub(crate) enum AuraRemoveMode {
    Default = 0,
    Stack = 1,
    Cancel = 2,
    Dispel = 3,
    Death = 4,
    Delete = 5,
    ShieldBreak = 6,
    Expire = 7,
    Channel = 8,
    Range = 9,
    Group = 10,
}

/// One due periodic aura tick, collected under the
/// holder borrow and applied afterwards.
#[derive(Clone, Copy)]
pub(crate) struct PeriodicTick {
    pub(crate) target: ObjectGuid,
    pub(crate) caster: ObjectGuid,
    pub(crate) spell_id: u32,
    pub(crate) aura_type: u32,
    pub(crate) amount: i32,
    pub(crate) effect_index: u32,
    /// `EffectMiscValue` (power type for energize).
    pub(crate) misc_value: i32,
}

/// Pushback delay schedule: 1000/800/600/400/200 as
/// the counter advances below 5, then 200.
fn next_delay_at_damage_ms(count: &mut u8) -> i32 {
    if *count < 5 {
        let delay = 1000 - i32::from(*count) * 200;
        *count += 1;
        delay
    } else {
        200
    }
}

mod aura;
mod cast;
pub mod cl;
mod cooldown;
mod damage;
mod effects;
mod immunity;
mod totems;

/// `Player::RewardRage` amount, returned in the
/// stored power units (tenths of one rage point).
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn rage_reward_amount(
    level: u32,
    damage: u32,
    attacker: bool,
    berserker_rage: bool,
    income_rate: f32,
) -> u32 {
    let level = level as f32;
    let conversion = 0.009_110_783 * level * level + 3.225_598 * level + 4.265_291;
    let mut added = damage as f32 / conversion * if attacker { 7.5 } else { 2.5 };
    if berserker_rage {
        added *= 1.3;
    }
    added *= income_rate;
    if added <= 0.0 {
        0
    } else {
        (added * 10.0) as u32
    }
}

fn spell_meleedamage(damage_class: u32) -> bool {
    damage_class == dmg_class::MELEE || damage_class == dmg_class::RANGED
}

/// `SpellEntry::IsReflectableSpell` (`SpellEntry.cpp:1010`):
/// magic-class, non-ability, reflection-allowed,
/// non-passive, and non-positive for the target. The
/// port checks positivity through the target-agnostic
/// `is_positive_spell`, matching the loop's existing
/// positive gate.
fn is_reflectable_spell(spell: &SpellEntry) -> bool {
    /// `SPELL_ATTR_IS_ABILITY` (`SpellDefines.h:781`).
    const ATTR_IS_ABILITY: u32 = 0x0000_0010;
    /// `SPELL_ATTR_PASSIVE` (`SpellDefines.h:783`).
    const ATTR_PASSIVE: u32 = 0x0000_0040;
    /// `SPELL_ATTR_NO_IMMUNITIES` (`SpellDefines.h:806`).
    const ATTR_NO_IMMUNITIES: u32 = 0x2000_0000;
    /// `SPELL_ATTR_EX_NO_REFLECTION` (`SpellDefines.h:824`).
    const ATTR_EX_NO_REFLECTION: u32 = 0x0000_0080;
    spell.dmg_class == dmg_class::MAGIC
        && spell.attributes & (ATTR_IS_ABILITY | ATTR_PASSIVE | ATTR_NO_IMMUNITIES) == 0
        && spell.attributes_ex & ATTR_EX_NO_REFLECTION == 0
        && !spell_is_positive_for_target(spell)
}

fn spell_is_positive_for_target(spell: &SpellEntry) -> bool {
    spell.is_positive_spell()
}

/// Binary-spell rule: magic-class, non-physical
/// spells carrying a no-damage control aura (or
/// interrupt/knockback), plus the two hardcoded ids.
fn spell_is_binary(spell: &SpellEntry) -> bool {
    if spell.dmg_class != dmg_class::MAGIC || spell.school == school::NORMAL {
        return false;
    }
    for eff in &spell.effects {
        match eff.effect {
            EFFECT_INTERRUPT_CAST | EFFECT_KNOCK_BACK => return true,
            effect::APPLY_AURA => match eff.apply_aura_name {
                aura_type::MOD_DECREASE_SPEED
                | aura_type::MOD_STUN
                | aura_type::MOD_ROOT
                | MOD_FEAR
                | MOD_PACIFY
                | MOD_SILENCE
                | MOD_DISARM
                | MOD_RESISTANCE
                | MOD_DAMAGE_TAKEN => return true,
                _ => {}
            },
            _ => {}
        }
    }
    matches!(spell.id, 26143 | 26478)
}

/// Partial-resist table: {resist100, resist75,
/// resist50, resist25, resist0, chanceResist}. Row
/// for resistance 70 sums to 89 — kept as-is.
const RESIST_VALUES: [[f32; 6]; 31] = [
    [0.0, 0.0, 0.0, 0.0, 100.0, 0.0],
    [0.0, 0.0, 2.0, 6.0, 92.0, 3.0],
    [0.0, 1.0, 4.0, 12.0, 84.0, 5.0],
    [0.0, 1.0, 5.0, 18.0, 76.0, 8.0],
    [0.0, 1.0, 7.0, 23.0, 69.0, 10.0],
    [0.0, 2.0, 9.0, 28.0, 61.0, 13.0],
    [0.0, 2.0, 11.0, 33.0, 54.0, 15.0],
    [0.0, 2.0, 13.0, 37.0, 37.0, 18.0],
    [0.0, 3.0, 15.0, 41.0, 41.0, 20.0],
    [1.0, 3.0, 17.0, 46.0, 36.0, 23.0],
    [1.0, 4.0, 19.0, 47.0, 29.0, 25.0],
    [1.0, 5.0, 21.0, 48.0, 24.0, 28.0],
    [1.0, 6.0, 24.0, 49.0, 20.0, 30.0],
    [1.0, 8.0, 28.0, 47.0, 17.0, 33.0],
    [1.0, 9.0, 33.0, 43.0, 14.0, 35.0],
    [1.0, 11.0, 37.0, 39.0, 12.0, 38.0],
    [1.0, 13.0, 41.0, 35.0, 10.0, 40.0],
    [1.0, 16.0, 45.0, 30.0, 8.0, 43.0],
    [1.0, 18.0, 48.0, 26.0, 7.0, 45.0],
    [2.0, 20.0, 48.0, 24.0, 6.0, 48.0],
    [4.0, 23.0, 48.0, 21.0, 4.0, 50.0],
    [5.0, 25.0, 47.0, 19.0, 3.0, 53.0],
    [7.0, 28.0, 45.0, 17.0, 2.0, 55.0],
    [9.0, 31.0, 43.0, 16.0, 2.0, 58.0],
    [11.0, 34.0, 40.0, 14.0, 1.0, 60.0],
    [13.0, 37.0, 37.0, 12.0, 1.0, 62.0],
    [15.0, 41.0, 33.0, 10.0, 1.0, 65.0],
    [18.0, 44.0, 29.0, 8.0, 1.0, 68.0],
    [20.0, 48.0, 25.0, 7.0, 1.0, 70.0],
    [23.0, 51.0, 20.0, 5.0, 1.0, 73.0],
    [25.0, 55.0, 16.0, 3.0, 1.0, 75.0],
];

/// Magic-resistance roll: fraction in, resisted
/// fraction out (negative = vulnerability
/// amplification). `DoT`s use a tenth of the chance
/// except the four named spells; the 100% bucket
/// folds into 75%.
#[allow(clippy::cast_precision_loss)]
fn resist_multiplier_outcome(
    resistance_chance: f32,
    is_dot: bool,
    spell_id: u32,
    rng: &mut dyn mangos_spells::SpellRng,
) -> f32 {
    let negative = resistance_chance < 0.0;
    let mut chance = resistance_chance.abs() * 100.0;
    if is_dot && !matches!(spell_id, 23461 | 24818 | 25812 | 28531) {
        chance *= 0.1;
    }
    let mut idx = 30usize;
    for (i, row) in RESIST_VALUES.iter().enumerate().skip(1) {
        if row[5] >= chance {
            idx = i;
            break;
        }
    }
    let prev = RESIST_VALUES[idx - 1];
    let next = RESIST_VALUES[idx];
    let coeff = (chance - prev[5]) / (next[5] - prev[5]);
    let interp = |j: usize| prev[j] + (next[j] - prev[j]) * coeff;
    let (r100, r75, r50, r25) = (interp(0), interp(1), interp(2), interp(3));
    let ran = rng.irand(0, 99) as f32;
    let resist_cnt = if ran < r100 + r75 {
        0.75
    } else if ran < r100 + r75 + r50 {
        0.5
    } else if ran < r100 + r75 + r50 + r25 {
        0.25
    } else {
        0.0
    };
    if negative { -resist_cnt } else { resist_cnt }
}

// Lean derived-stats mitigation DRT (JEF-446): a child module so the
// private outcome fn diffs directly.
#[cfg(test)]
#[path = "derived_oracle_tests.rs"]
mod derived_oracle_tests;

#[cfg(test)]
mod tests {
    use super::{AuraRemoveMode, next_delay_at_damage_ms, rage_reward_amount};

    /// JEF-538 (EXC-AUR-22): the Rust remove-mode vocabulary maps 1:1
    /// onto the C++ `AuraRemoveMode` order (`UnitDefines.h:313-325`).
    /// Discriminants are the oracle ordinals; displacements route at
    /// Stack, death cleanup at Death, channel-end strips at Channel.
    #[test]
    fn aura_remove_mode_matches_oracle_ordinals() {
        assert_eq!(AuraRemoveMode::Default as u32, 0);
        assert_eq!(AuraRemoveMode::Stack as u32, 1);
        assert_eq!(AuraRemoveMode::Cancel as u32, 2);
        assert_eq!(AuraRemoveMode::Dispel as u32, 3);
        assert_eq!(AuraRemoveMode::Death as u32, 4);
        assert_eq!(AuraRemoveMode::Delete as u32, 5);
        assert_eq!(AuraRemoveMode::ShieldBreak as u32, 6);
        assert_eq!(AuraRemoveMode::Expire as u32, 7);
        assert_eq!(AuraRemoveMode::Channel as u32, 8);
        assert_eq!(AuraRemoveMode::Range as u32, 9);
        assert_eq!(AuraRemoveMode::Group as u32, 10);
    }

    #[test]
    fn rage_reward_formula_matches_fork() {
        assert_eq!(rage_reward_amount(19, 20, true, false, 1.0), 21);
        assert_eq!(rage_reward_amount(19, 23, false, false, 1.0), 8);
        assert_eq!(rage_reward_amount(19, 23, false, true, 1.0), 10);
        assert_eq!(rage_reward_amount(60, 1000, true, false, 1.0), 325);
        assert_eq!(rage_reward_amount(60, 1000, false, true, 1.0), 140);
        assert_eq!(rage_reward_amount(19, 20, true, false, 2.0), 43);
        assert_eq!(rage_reward_amount(19, 0, true, false, 1.0), 0);
    }

    #[test]
    fn pushback_delay_schedule_matches_fork() {
        let mut count = 0u8;
        let schedule: Vec<i32> = (0..7)
            .map(|_| next_delay_at_damage_ms(&mut count))
            .collect();
        assert_eq!(schedule, [1000, 800, 600, 400, 200, 200, 200]);
        assert_eq!(count, 5, "counter stops advancing at 5");
    }
}
