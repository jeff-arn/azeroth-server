//! Proc system: damage/heal events are matched against aura holders'
//! proc definitions (`spell_proc_event` rows over DBC proc fields) and
//! executed through the trigger-spell/trigger-damage handlers, with holder
//! proc charges and `Spell.ProcDelay` batching (attacker-side
//! instant-target spells run immediately; the rest lands after the delay).
//!
//! The aura-type handler table is implemented per aura type (dummy,
//! fear/root damage break, school/mechanic gates, haste, add-target
//! trigger, override class scripts); aura types without a handler return
//! OK like the null handler (charges still burn).
//! Recorded subset deviations: holder cast-item
//! identity is not tracked, so proc casts pass no
//! cast item (item-script arms that need it, e.g.
//! Flametongue, carry the item explicitly via
//! `cast_custom_spell_item`); the equipment-subclass
//! proc gate runs except the disarm arm (no unit
//! disarm state exists to read — fail-open); the
//! `notPvpEnabling` cut of
//! `SelectRandomUnfriendlyTarget` has no PvP-enabling
//! runtime; `spell_chain` rank fill uses the DB table
//! only (equivalent given a complete `spell_chain`:
//! higher ranks pre-fill at load exactly like the
//! oracle's first-rank rows); `OnCheckProc` rides the
//! aura-script dispatch at the oracle's position
//! (empty table — no oracle script overrides it);
//! the Flurry
//! extra-attack (windfury) proc-to-queue wiring is pending
//! (`Map::queue_extra_attack` runtime exists since JEF-494);
//! Viscidus text emotes are
//! cosmetic-only; weapon-enchant combat spells
//! (`CastItemCombatSpell`) have no runtime.

use mangos_entities::aura::AuraHolder;
use mangos_entities::unit::{UNIT_STATE_CAN_NOT_REACT, UnitBase};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{
    aura as aura_type, aura_state, dmg_class, effect, proc_ex, proc_flag, school, spellmod,
};
use mangos_spells::{ProcEventEntry, SpellEntry};

use crate::Map;
use crate::map::CooldownEntry;
use crate::spells::{
    ATTR_EX3_REQUIRES_OFFHAND_WEAPON, CastItemCtx, CastOptions, CastOutcome, CastTarget,
};

const ATTR_EX3_NOT_A_PROC: u32 = 0x0000_0200;
/// `SPELL_ATTR_EX3_NO_PROC_EQUIP_REQUIREMENT`
/// (`SpellDefines.h:890`): skips the
/// equipment-subclass proc gate.
const ATTR_EX3_NO_PROC_EQUIP_REQUIREMENT: u32 = 0x0000_0002;
/// `ITEM_CLASS_WEAPON` (`ItemPrototype.h:139`).
const ITEM_CLASS_WEAPON: i32 = 2;
/// `ITEM_CLASS_ARMOR` (`ItemPrototype.h:141`).
const ITEM_CLASS_ARMOR: i32 = 4;
/// `REACTIVE_TIMER_START` (`UnitDefines.h:796`):
/// reactive dodge/parry window in ms.
const REACTIVE_TIMER_START_MS: u32 = 4000;
/// `CLASS_WARRIOR` (`SharedDefines.h:82`).
const CLASS_WARRIOR: u32 = 1;
/// `CLASS_HUNTER` (`SharedDefines.h:84`).
const CLASS_HUNTER: u32 = 3;
/// `CLASS_ROGUE` (`SharedDefines.h:85`).
const CLASS_ROGUE: u32 = 4;
/// `EQUIPMENT_SLOT_MAINHAND` (matches the
/// damage-seam slot constants).
const EQUIPMENT_SLOT_MAINHAND: u8 = 15;
/// `EQUIPMENT_SLOT_OFFHAND`.
const EQUIPMENT_SLOT_OFFHAND: u8 = 16;
/// `EQUIPMENT_SLOT_RANGED`.
const EQUIPMENT_SLOT_RANGED: u8 = 17;
/// `FORM_CAT` / `FORM_BEAR` / `FORM_DIREBEAR`
/// (`SharedDefines.h:1437/1441/1444`): forms that
/// override attack speed (`IsAttackSpeedOverridenForm`).
const ATTACK_SPEED_OVERRIDDEN_FORMS: [u8; 3] = [1, 5, 8];
const ATTR_EX3_SUPPRESS_CASTER_PROCS: u32 = 0x0001_0000;
const ATTR_EX3_SUPPRESS_TARGET_PROCS: u32 = 0x0002_0000;
const ATTR_EX3_INSTANT_TARGET_PROCS: u32 = 0x0008_0000;
const ATTR_EX3_CAN_PROC_FROM_PROCS: u32 = 0x0400_0000;
const ATTR_EX3_ONLY_PROC_ON_CASTER: u32 = 0x0800_0000;
const ATTR_EX2_PROC_COOLDOWN_ON_FAILURE: u32 = 0x0080_0000;
/// `SPELL_ATTR_EX3_ONLY_PROC_OUTDOORS` (`SpellDefines.h:921`).
const ATTR_EX3_ONLY_PROC_OUTDOORS: u32 = 0x0020_0000;
const ATTR_PROC_FAILURE_BURNS_CHARGE: u32 = 0x0000_0001;
/// `SPELL_ITEM_CLASS_WEAPON` gate anchor: aura types
/// that can never trigger (`HandleCantTrigger`).
const CAN_T_TRIGGER_TYPES: [u32; 2] = [85, aura_type::RESIST_PUSHBACK];

/// Weapon attack type (`WeaponAttackType` subset).
pub(crate) mod att_type {
    pub const BASE: u32 = 0;
    pub const OFF: u32 = 1;
    pub const RANGED: u32 = 2;
}

/// One proc event (`ProcSystemArguments` subset; item
/// and script fields omitted).
#[derive(Clone, Copy)]
pub(crate) struct ProcArgs<'a> {
    /// The other unit (`pVictim`); `None` for
    /// targetless cast-end events.
    pub target: Option<ObjectGuid>,
    pub attacker_flags: u32,
    pub victim_flags: u32,
    pub proc_ex: u32,
    /// Post-resist amount (`amount`).
    pub amount: u32,
    /// Pre-resist/absorb amount (`originalAmount`).
    pub original_amount: u32,
    pub att_type: u32,
    /// The spell that caused the event (none for
    /// melee swings).
    pub proc_spell_id: Option<u32>,
    /// The causing spell was cast from an aura
    /// (`IsTriggeredByAuraOrItem`).
    pub triggered_by_aura: bool,
    /// Map-clock time the event happened (
    /// `procTime`, for the apply-time guard).
    pub proc_time_ms: u32,
    /// Charged modifiers already dropped by the
    /// causing cast (`appliedSpellModifiers`).
    pub applied_mods: AppliedMods<'a>,
}

/// A delayed proc check (`m_pendingProcChecks`).
pub(crate) struct PendingProc {
    pub dealer: ObjectGuid,
    pub due_ms: u32,
    pub args: ProcArgsOwned,
}

/// Owned `ProcArgs` for the delay queue (the
/// stores the argument struct by value).
#[derive(Clone)]
pub(crate) struct ProcArgsOwned {
    pub target: Option<ObjectGuid>,
    pub attacker_flags: u32,
    pub victim_flags: u32,
    pub proc_ex: u32,
    pub amount: u32,
    pub original_amount: u32,
    pub att_type: u32,
    pub proc_spell_id: Option<u32>,
    pub triggered_by_aura: bool,
    pub proc_time_ms: u32,
    pub applied_mods: Vec<(u32, u8)>,
}

impl ProcArgsOwned {
    fn as_args(&self) -> ProcArgs<'_> {
        ProcArgs {
            target: self.target,
            attacker_flags: self.attacker_flags,
            victim_flags: self.victim_flags,
            proc_ex: self.proc_ex,
            amount: self.amount,
            original_amount: self.original_amount,
            att_type: self.att_type,
            proc_spell_id: self.proc_spell_id,
            triggered_by_aura: self.triggered_by_aura,
            proc_time_ms: self.proc_time_ms,
            applied_mods: &self.applied_mods,
        }
    }
}

impl ProcArgs<'_> {
    fn owned(self) -> ProcArgsOwned {
        ProcArgsOwned {
            target: self.target,
            attacker_flags: self.attacker_flags,
            victim_flags: self.victim_flags,
            proc_ex: self.proc_ex,
            amount: self.amount,
            original_amount: self.original_amount,
            att_type: self.att_type,
            proc_spell_id: self.proc_spell_id,
            triggered_by_aura: self.triggered_by_aura,
            proc_time_ms: self.proc_time_ms,
            applied_mods: self.applied_mods.to_vec(),
        }
    }
}

/// Holds a borrowed applied-mods slice (lifetime on
/// the args struct).
type AppliedMods<'a> = &'a [(u32, u8)];

/// `Spell::prepareDataForTriggerSystem` (`Spell.cpp:825`):
/// proc-flag computation (the dmgclass/positivity
/// switch, ) plus `m_canTrigger`
/// for this cast, including the per-family exception
/// list for aura-triggered casts. Returns (attacker
/// flags, victim flags, can-trigger).
// The bool arms mirror `prepareDataForTriggerSystem`
// one-to-one (triggered / aura-triggered / item /
// gameobject-caster).
#[allow(clippy::fn_params_excessive_bools)]
pub(crate) fn spell_proc_context(
    spell: &SpellEntry,
    triggered: bool,
    from_proc: bool,
    cast_item: bool,
    go_caster: bool,
) -> (u32, u32, bool) {
    // `SPELL_ATTR_EX2_AUTO_REPEAT` (`SpellDefines.h:858`):
    // wand auto-shot.
    const AUTO_REPEAT: u32 = 0x0000_0020;
    let (mut attacker, mut victim) = match spell.dmg_class {
        dmg_class::MELEE => {
            // Main/off-hand swing flag follows the
            // cast's attack type (`Spell.cpp:911-915`,
            // `GetWeaponAttackType`): off-hand
            // requirement spells raise as off hand.
            let hand = if spell.attributes_ex3 & ATTR_EX3_REQUIRES_OFFHAND_WEAPON != 0 {
                proc_flag::OFF_HAND_WEAPON_SWING
            } else {
                proc_flag::MAIN_HAND_WEAPON_SWING
            };
            (
                proc_flag::DEAL_MELEE_ABILITY | hand,
                proc_flag::TAKE_MELEE_ABILITY,
            )
        }
        dmg_class::RANGED => {
            if spell.attributes_ex2 & AUTO_REPEAT != 0 {
                // Auto-shot (`Spell.cpp:924`).
                (proc_flag::DEAL_RANGED_ATTACK, proc_flag::TAKE_RANGED_ATTACK)
            } else if matches!(spell.id, 2094 | 23577) {
                // Blind / Expose Weakness: no proc flags
                // (`Spell.cpp:929`).
                (proc_flag::NONE, proc_flag::NONE)
            } else {
                (
                    proc_flag::DEAL_RANGED_ABILITY,
                    proc_flag::TAKE_RANGED_ABILITY,
                )
            }
        }
        dmg_class::MAGIC => {
            // SPELL_ATTR_IS_ABILITY.
            let is_ability = spell.attributes & 0x0000_0010 != 0;
            if spell.is_positive_spell() {
                if is_ability {
                    (
                        proc_flag::DEAL_HELPFUL_ABILITY,
                        proc_flag::TAKE_HELPFUL_ABILITY,
                    )
                } else {
                    (proc_flag::DEAL_HELPFUL_SPELL, proc_flag::TAKE_HELPFUL_SPELL)
                }
            } else if spell.attributes_ex2 & AUTO_REPEAT != 0 {
                // Wands (`Spell.cpp:971`).
                (proc_flag::DEAL_RANGED_ATTACK, proc_flag::TAKE_RANGED_ATTACK)
            } else if is_ability {
                (
                    proc_flag::DEAL_HARMFUL_ABILITY,
                    proc_flag::TAKE_HARMFUL_ABILITY,
                )
            } else {
                (proc_flag::DEAL_HARMFUL_SPELL, proc_flag::TAKE_HARMFUL_SPELL)
            }
        }
        _ => (proc_flag::NONE, proc_flag::NONE),
    };
    if spell.attributes_ex3 & ATTR_EX3_SUPPRESS_CASTER_PROCS != 0 {
        attacker = proc_flag::NONE;
    }
    if spell.attributes_ex3 & ATTR_EX3_SUPPRESS_TARGET_PROCS != 0 {
        victim = proc_flag::NONE;
    }
    // `m_canTrigger` (`Spell.cpp:835`): suppress-both
    // opts out; item casts only trigger when negative
    // (Vengeance/Judgement-set note); gameobject
    // casters (Lightwell) never trigger; plain casts
    // and effect-triggered (non-aura) casts trigger;
    // aura-triggered casts need `NOT_A_PROC` or a
    // family exception below.
    let mut can_trigger = if attacker == proc_flag::NONE && victim == proc_flag::NONE {
        false
    } else if cast_item {
        !spell.is_positive_spell()
    } else if go_caster {
        false
    } else if !triggered || !from_proc {
        true
    } else {
        spell.attributes_ex3 & ATTR_EX3_NOT_A_PROC != 0
    };
    if !can_trigger {
        // `prepareDataForTriggerSystem` exception list
        // (`Spell.cpp:860`): periodic-tick triggers that
        // still proc. Masks are `SpellClassMask.h` bits.
        can_trigger = match spell.spell_family_name {
            // Mage: Arcane Missiles + Blizzard.
            3 => spell.spell_family_flags & 0x0020_0080 != 0,
            // Warlock: Rain of Fire + Hellfire ticks
            // (bits 5 + 6).
            5 => spell.spell_family_flags & 0x0000_0060 != 0,
            // Hunter: fire-trap effects + frost-trap
            // aura (bits 2 + 4).
            9 => spell.spell_family_flags & 0x0000_0014 != 0,
            // Paladin: Seal of Command, Seal of
            // Righteousness (flagless icon-25 seals),
            // Holy Shock (bit 21), Eye for an Eye
            // triggered spell.
            10 => {
                spell.id == 20424
                    || spell.id == 25997
                    || (spell.spell_family_flags == 0 && spell.spell_icon_id == 25)
                    || spell.spell_family_flags & 0x0020_0000 != 0
            }
            // Priest: Touch of Weakness + Devouring
            // Plague (bits 19 + 25).
            6 => spell.spell_family_flags & 0x0208_0000 != 0,
            _ => false,
        };
    }
    (attacker, victim, can_trigger)
}

/// `IsSpellProcEventCanTriggeredBy` (the
/// does not check `spellFamilyMask` here; the
/// per-effect mask check lives in `HandleTriggers`).
fn can_triggered_by(
    spe: Option<&ProcEventEntry>,
    event_proc_flag: u32,
    proc_spell: Option<&SpellEntry>,
    proc_flag: u32,
    proc_extra: u32,
) -> bool {
    let event_proc_ex = spe.map_or(proc_ex::NONE, |s| s.proc_ex);
    if proc_flag & event_proc_flag == 0 {
        return false;
    }
    // Either procs only on cast end, or only on hit.
    if (proc_extra & proc_ex::CAST_END) != (event_proc_ex & proc_ex::CAST_END) {
        return false;
    }
    if event_proc_flag & (proc_flag::HEARTBEAT | proc_flag::KILL | proc_flag::ON_TRAP_ACTIVATION)
        != 0
    {
        return true;
    }
    if let Some(spe) = spe {
        match proc_spell {
            None => {
                // Melee attacks have Normal school
                // (mask bit 0).
                if spe.school_mask != 0 && spe.school_mask & 0x1 == 0 {
                    return false;
                }
            }
            Some(proc_spell) => {
                if spe.school_mask != 0 && spe.school_mask & (1u32 << proc_spell.school) == 0 {
                    return false;
                }
                if spe.spell_family_name != 0
                    && spe.spell_family_name != proc_spell.spell_family_name
                {
                    return false;
                }
            }
        }
    }
    if event_proc_ex == proc_ex::NONE {
        // No procs from periodic heals without an
        // extra requirement.
        if event_proc_flag & (proc_flag::DEAL_HARMFUL_PERIODIC | proc_flag::TAKE_HARMFUL_PERIODIC)
            != 0
            && proc_extra & proc_ex::PERIODIC_POSITIVE != 0
        {
            return false;
        }
        if proc_extra & (proc_ex::NORMAL_HIT | proc_ex::CRITICAL_HIT) != 0 {
            return true;
        }
    } else {
        if event_proc_ex & proc_ex::EX_TRIGGER_ALWAYS != 0 {
            return true;
        }
        if event_proc_ex & proc_ex::NO_PERIODIC != 0
            && (proc_flag & (proc_flag::DEAL_HARMFUL_PERIODIC | proc_flag::TAKE_HARMFUL_PERIODIC)
                != 0
                || proc_spell.is_some_and(applies_periodic_aura))
        {
            return false;
        }
        if event_proc_ex & proc_extra != 0 {
            return true;
        }
    }
    false
}

/// `IsSpellAppliesPeriodicAura` subset: any effect
/// applies a ticking aura.
fn applies_periodic_aura(spell: &SpellEntry) -> bool {
    spell.effects.iter().any(|e| {
        e.effect == effect::APPLY_AURA
            && matches!(
                e.apply_aura_name,
                aura_type::PERIODIC_DAMAGE
                    | aura_type::PERIODIC_HEAL
                    | aura_type::PERIODIC_ENERGIZE
                    | aura_type::PERIODIC_DAMAGE_PERCENT
            )
    })
}

/// `can_proc_from` per-effect execution filter.
#[allow(clippy::too_many_arguments)]
fn can_proc_from(
    aura_spell: &SpellEntry,
    eff_index: usize,
    spe: Option<&ProcEventEntry>,
    proc_spell: &SpellEntry,
    event_proc_ex: u32,
    proc_ex: u32,
    active: bool,
    use_class_mask: bool,
) -> bool {
    let mut mask = aura_spell.effects[eff_index].item_type;
    if mask == 0 {
        mask = spe.map_or(0, |s| s.spell_family_mask[eff_index]);
    }
    if !use_class_mask || mask == 0 {
        if event_proc_ex & proc_ex::EX_TRIGGER_ALWAYS == 0 {
            if event_proc_ex == proc_ex::NONE {
                return proc_ex & (proc_ex::NORMAL_HIT | proc_ex::CRITICAL_HIT) != 0 && active;
            }
            if event_proc_ex & (proc_ex::NORMAL_HIT | proc_ex::CRITICAL_HIT) & proc_ex != 0
                && !active
                && event_proc_ex & proc_ex::NO_DAMAGE_MASK & proc_ex == 0
            {
                return false;
            }
        }
        true
    } else {
        mask & proc_spell.spell_family_flags != 0
    }
}

/// One matched proc awaiting execution
/// (`ProcTriggeredEntry` subset).
struct Triggered {
    spe: Option<ProcEventEntry>,
    /// Holder owner (executes the trigger).
    owner: ObjectGuid,
    /// Unit the trigger acts toward.
    target: Option<ObjectGuid>,
    /// Snapshot of the holder at match time (live
    /// holder re-found by spell/caster/apply time for
    /// charge drops).
    holder: AuraHolder,
    proc_flag: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum ProcProcess {
    All,
    Instant,
    Delayed,
}

#[derive(Clone, Copy, PartialEq)]
enum ProcResult {
    Ok,
    Failed,
    CantTrigger,
}

/// One per-effect proc handler invocation (the
/// `Handle*Proc` argument set).
pub(crate) struct ProcHandlerCtx<'a> {
    /// Aura owner (`this`).
    pub(crate) owner: ObjectGuid,
    /// The other unit (`pVictim`).
    pub(crate) victim: Option<ObjectGuid>,
    pub(crate) amount: u32,
    pub(crate) original_amount: u32,
    pub(crate) holder: &'a AuraHolder,
    pub(crate) eff_index: usize,
    pub(crate) aura_spell: &'a SpellEntry,
    pub(crate) proc_spell: Option<&'a SpellEntry>,
    pub(crate) proc_flag: u32,
    pub(crate) proc_ex: u32,
    pub(crate) cooldown: u32,
}

impl ProcHandlerCtx<'_> {
    /// `triggeredByAura->GetModifier()->m_amount`.
    fn trigger_amount(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        {
            self.holder.effects[self.eff_index].map_or(0.0, |s| s.amount as f32)
        }
    }

    /// `triggeredByAura->GetModifier()->m_miscvalue`.
    fn misc_value(&self) -> i32 {
        self.holder.effects[self.eff_index].map_or(0, |s| s.misc_value)
    }
}

impl Map {
    /// Raise a proc event (`ProcDamageAndSpell`):
    /// immediate when the delay is 0 or on kill,
    /// otherwise the instant-target attacker pass now
    /// and the rest after `Spell.ProcDelay`.
    pub(crate) fn proc_damage_and_spell(&mut self, dealer: ObjectGuid, args: ProcArgs<'_>) {
        if self.unit_position(dealer).is_none() {
            return;
        }
        if let Some(target) = args.target
            && target != dealer
            && self.unit_position(target).is_none()
        {
            return;
        }
        // Reactive dodge/parry/block windows
        // (`ProcSkillsAndReactives` victim arm,
        // `Unit.cpp:8896`, called from the immediate
        // dispatch only — never the delayed pass,
        // `SpellCaster.cpp:253`): a live victim's
        // dodge (non-rogue), parry, or block starts
        // the 4s window the hunter check-casts read.
        // Skipped for cast-end events like the oracle.
        // The event-driven `AURA_STATE_DEFENSE` /
        // `AURA_STATE_HUNTER_PARRY` bits live in the
        // reactive stores (read via `aura_state_target`;
        // separate bitfield storage would duplicate the
        // target+deadline the readers need — JEF-289).
        // The warrior Overpower attacker arm rides the
        // same call (`start_reactive_windows`).
        if args.proc_ex & proc_ex::CAST_END == 0
            && args.victim_flags != 0
            && let Some(victim) = args.target
            && self.unit_is_alive(victim)
        {
            self.start_reactive_windows(dealer, victim, args.proc_ex);
        }
        let delay = self.config.proc_delay_ms;
        if delay == 0 || args.attacker_flags & proc_flag::KILL != 0 {
            self.proc_damage_and_spell_real(dealer, &args, ProcProcess::All);
        } else {
            self.proc_damage_and_spell_real(dealer, &args, ProcProcess::Instant);
            self.pending_procs.push(PendingProc {
                dealer,
                due_ms: self.now_ms + delay,
                args: args.owned(),
            });
        }
    }

    /// Raise a damage/heal application as a proc
    /// event ( does this inside `DealDamage` /
    /// `DealHeal` from the spell's proc info).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn raise_damage_procs(
        &mut self,
        dealer: ObjectGuid,
        victim: ObjectGuid,
        spell_id: Option<u32>,
        ctx: &ProcRaiseCtx,
        proc_ex_val: u32,
        amount: u32,
        original: u32,
    ) {
        if !ctx.can_trigger {
            return;
        }
        let mut victim_flags = ctx.victim_flags;
        if amount > 0 {
            victim_flags |= proc_flag::TAKEN_ANY_DAMAGE;
        }
        let args = ProcArgs {
            target: Some(victim),
            attacker_flags: ctx.attacker_flags,
            victim_flags,
            proc_ex: proc_ex_val,
            amount,
            original_amount: original,
            att_type: ctx.att_type,
            proc_spell_id: spell_id,
            triggered_by_aura: ctx.triggered_by_aura,
            proc_time_ms: self.now_ms,
            applied_mods: &ctx.applied_mods,
        };
        self.proc_damage_and_spell(dealer, args);
    }

    /// Flush due delayed proc checks
    /// (`ProcessPendingProcs` in the unit update).
    pub(crate) fn process_pending_procs(&mut self) {
        if self.pending_procs.is_empty() {
            return;
        }
        let now = self.now_ms;
        let mut pending = std::mem::take(&mut self.pending_procs);
        let mut keep = Vec::new();
        for entry in pending.drain(..) {
            if entry.due_ms > now {
                keep.push(entry);
                continue;
            }
            if self.unit_position(entry.dealer).is_none() {
                continue;
            }
            if let Some(target) = entry.args.target
                && self.unit_position(target).is_none()
            {
                continue;
            }
            let args = entry.args.as_args();
            self.proc_damage_and_spell_real(entry.dealer, &args, ProcProcess::Delayed);
        }
        keep.append(&mut self.pending_procs);
        self.pending_procs = keep;
    }

    /// Attacker pass then victim pass, then execution
    /// of the merged trigger list (victim side is
    /// skipped entirely in the instant pass).
    fn proc_damage_and_spell_real(
        &mut self,
        dealer: ObjectGuid,
        args: &ProcArgs<'_>,
        process: ProcProcess,
    ) {
        let mut triggered: Vec<Triggered> = Vec::new();
        if args.attacker_flags != 0 {
            self.proc_for(false, dealer, args.target, args, process, &mut triggered);
        }
        if process != ProcProcess::Instant
            && args.victim_flags != 0
            && let Some(victim) = args.target
            && self.unit_is_alive(victim)
        {
            self.proc_for(true, victim, Some(dealer), args, process, &mut triggered);
        }
        self.handle_triggers(args, triggered);
    }

    /// `ProcDamageAndSpellFor`: match one
    /// side's holders against the event.
    #[allow(clippy::too_many_lines)] // one ProcDamageAndSpellFor port
    fn proc_for(
        &mut self,
        is_victim: bool,
        owner: ObjectGuid,
        other: Option<ObjectGuid>,
        args: &ProcArgs<'_>,
        process: ProcProcess,
        triggered: &mut Vec<Triggered>,
    ) {
        // No victim-side procs on helpful spells dealt
        // by others.
        if is_victim
            && let Some(other_guid) = other
            && other_guid != owner
            && args
                .proc_spell_id
                .and_then(|id| self.stores.spells.get(id))
                .is_some_and(SpellEntry::is_positive_spell)
        {
            return;
        }
        let side_flag = if is_victim {
            args.victim_flags
        } else {
            args.attacker_flags
        };
        let proc_spell = args
            .proc_spell_id
            .and_then(|id| self.stores.spells.get(id).cloned());
        for holder in self.aura_holders(owner) {
            let Some(aura_spell) = self.stores.spells.get(holder.spell_id).cloned() else {
                continue;
            };
            // An aura cannot proc off its own spell —
            // except periodic-tick procs (`Unit.cpp:9040`
            // `TAKE_HARMFUL_PERIODIC` exception).
            if args.proc_spell_id == Some(holder.spell_id) {
                let event_flag = match self.stores.spells.proc_events.get(&holder.spell_id) {
                    Some(s) if s.proc_flags != 0 => s.proc_flags,
                    _ => aura_spell.proc_flags,
                };
                if event_flag & proc_flag::TAKE_HARMFUL_PERIODIC == 0 {
                    continue;
                }
            }
            // Delay-batch split (attacker side only).
            if !is_victim {
                let instant = aura_spell.attributes_ex3 & ATTR_EX3_INSTANT_TARGET_PROCS != 0;
                match process {
                    ProcProcess::Instant if !instant => continue,
                    ProcProcess::Delayed if instant => continue,
                    _ => {}
                }
            }
            // Cooldown-on-failure auras stop matching
            // while their own spell cools down.
            if aura_spell.attributes_ex2 & ATTR_EX2_PROC_COOLDOWN_ON_FAILURE != 0
                && self.has_cooldown(owner, &aura_spell, None)
            {
                continue;
            }
            // Auras applied after the event (by the
            // event's own side) cannot proc from it.
            let apply_guard = if is_victim {
                other == Some(holder.caster)
            } else {
                owner == holder.caster
            };
            if apply_guard && holder.apply_time_ms >= args.proc_time_ms {
                continue;
            }
            // Victim-side melee crits never land on a
            // sitting victim: the oracle strips
            // `CRITICAL_HIT` from the extras when the
            // victim is not standing up (`Unit.cpp:9050`).
            let proc_ex = if is_victim
                && proc_spell.is_none()
                && !self.unit_base(owner).is_some_and(UnitBase::is_standing_up)
            {
                args.proc_ex & !proc_ex::CRITICAL_HIT
            } else {
                args.proc_ex
            };
            let (matched, spe, roll_failed) = self.is_triggered_at_proc_event(
                owner,
                other,
                &holder,
                &aura_spell,
                proc_spell.as_ref(),
                side_flag,
                proc_ex,
                args,
                is_victim,
            );
            if roll_failed
                && aura_spell.attributes_ex2 & ATTR_EX2_PROC_COOLDOWN_ON_FAILURE != 0
                && let Some(spe) = spe
                && spe.cooldown > 0
            {
                self.cooldowns.insert(
                    (owner, aura_spell.id),
                    CooldownEntry {
                        spell_id: aura_spell.id,
                        ..CooldownEntry::timed(self.now_ms + spe.cooldown)
                    },
                );
            }
            if matched {
                triggered.push(Triggered {
                    spe,
                    owner,
                    target: other,
                    holder,
                    proc_flag: side_flag,
                });
            }
        }
    }

    /// Hard-coded pre-section of `IsTriggeredAtSpellProcEvent`
    /// (`UnitAuraProcHandler.cpp:257`): non-cast-end spell
    /// procs only. Returns `Some((matched, roll_failed))`
    /// when an arm decides, `None` to fall through to the
    /// event-flag path. Eye for an Eye, Wrath of Cenarius,
    /// and Elemental Mastery only filter here; the
    /// trigger itself runs downstream.
    fn proc_pre_section(
        &mut self,
        aura_spell: &SpellEntry,
        proc_spell: Option<&SpellEntry>,
        side_flag: u32,
        proc_ex: u32,
        is_victim: bool,
    ) -> Option<(bool, bool)> {
        // Flurry's extra-attack (windfury) gate needs
        // proc-to-queue wiring (runtime exists as
        // `Map::queue_extra_attack` since JEF-494):
        // recorded deviation, the last-charge crit gate
        // in `haste_aura_proc` stays.
        // Sap weapon procs never fire.
        if matches!(aura_spell.id, 14076 | 14094 | 14095) {
            return Some((false, false));
        }
        // Eye for an Eye only answers harmful-spell
        // crits (1.12.1 arm; the mounted/Divine Shield
        // clauses are pre-1.10 dead code, skipped).
        if matches!(aura_spell.id, 9799 | 25988)
            && (side_flag & proc_flag::TAKE_HARMFUL_SPELL == 0
                || proc_ex & proc_ex::CRITICAL_HIT == 0)
        {
            return Some((false, false));
        }
        // Improved Lay on Hands: paladin heal-icon aura
        // answering paladin category-56 heals on the
        // dealer side.
        if aura_spell.spell_icon_id == 79 && aura_spell.spell_family_name == 10 {
            let ok = !is_victim
                && proc_spell.is_some_and(|s| {
                    s.spell_family_name == 10 && s.spell_icon_id == 79 && s.category == 56
                });
            return Some((ok, false));
        }
        // Inspiration: priest heal-icon aura answering
        // Prayer/Heal/Flash/Flash2/Greater-Heal crits
        // dealt as helpful spells (`SpellClassMask.h`
        // bits 9, 10, 11, 12, 28).
        if aura_spell.spell_icon_id == 79 && aura_spell.spell_family_name == 6 {
            let ok = proc_spell.is_some_and(|s| {
                s.spell_family_name == 6
                    && s.spell_family_flags & 0x1000_1E00 != 0
                    && proc_ex & proc_ex::CRITICAL_HIT != 0
            }) && side_flag & proc_flag::DEAL_HELPFUL_SPELL != 0;
            return Some((ok, false));
        }
        // Wrath of Cenarius (Spell Blasting): negative
        // magic hits roll the aura chance here.
        if aura_spell.id == 25906
            && !is_victim
            && proc_spell.is_some_and(|s| {
                s.dmg_class == dmg_class::MAGIC
                    && !s.is_positive_spell()
                    && proc_ex & (proc_ex::NORMAL_HIT | proc_ex::CRITICAL_HIT) != 0
                    && !(Self::applies_aura(s) && side_flag & proc_flag::DEAL_HARMFUL_PERIODIC != 0)
            })
        {
            #[allow(clippy::cast_precision_loss)]
            let chance = aura_spell.proc_chance as f32;
            return Some(if self.spell_rng().frand01() * 100.0 >= chance {
                (false, true)
            } else {
                (true, false)
            });
        }
        // Omen of Clarity: melee swings/ticks roll 10%;
        // spells never proc it.
        if aura_spell.id == 16864 {
            if proc_spell.is_none()
                && side_flag & (proc_flag::DEAL_MELEE_SWING | proc_flag::DEAL_MELEE_ABILITY) != 0
            {
                return Some(if self.roll_chance_f(10.0) {
                    (true, false)
                } else {
                    (false, true)
                });
            }
            return Some((false, false));
        }
        // ADD_TARGET_TRIGGER auras: only a dealer-side
        // Frosty Zap passes, via `SpellCanTrigger`
        // (family match + effect-0 item-type mask on the
        // proc spell); the chance roll lives in the
        // handler, so a pass returns OK immediately.
        if aura_spell.effects[0].apply_aura_name == aura_type::ADD_TARGET_TRIGGER {
            let ok = !is_victim
                && aura_spell.id == 24392
                && proc_spell.is_some_and(|s| {
                    s.spell_family_name == aura_spell.spell_family_name
                        && s.spell_family_flags & aura_spell.effects[0].item_type != 0
                });
            return Some((ok, false));
        }
        // Elemental Mastery is not consumed by normal
        // hits (aura cast after the damaging spell was
        // already launched).
        if aura_spell.id == 16166 && proc_ex & proc_ex::NORMAL_HIT != 0 {
            return Some((false, false));
        }
        None
    }

    /// `SpellEntry::IsSpellAppliesAura` approximation:
    /// any apply-aura effect (the oracle reads the
    /// `SPELL_INTERNAL_APPLIES_AURA` flag instead).
    fn applies_aura(spell: &SpellEntry) -> bool {
        spell.effects.iter().any(|e| e.effect == effect::APPLY_AURA)
    }

    /// Equipment-subclass proc gate
    /// (`UnitAuraProcHandler.cpp:428`): dealer-side
    /// player procs from aura spells carrying
    /// `EquippedItemClass` need the attack-type weapon
    /// (main 15 / off 16 / ranged 17) or the offhand
    /// shield, present, unbroken (`IsBroken`), of the
    /// gated class, and subclass-fitting. A zero
    /// subclass mask fails like the oracle (the mask
    /// AND is empty). Armor checks the offhand slot
    /// only.
    fn proc_equipment_fits(
        &self,
        owner: ObjectGuid,
        aura_spell: &SpellEntry,
        attack_type: u32,
    ) -> bool {
        if aura_spell.equipped_item_class != ITEM_CLASS_WEAPON
            && aura_spell.equipped_item_class != ITEM_CLASS_ARMOR
        {
            return true;
        }
        let slot = if aura_spell.equipped_item_class == ITEM_CLASS_ARMOR {
            EQUIPMENT_SLOT_OFFHAND
        } else {
            match attack_type {
                t if t == att_type::OFF => EQUIPMENT_SLOT_OFFHAND,
                t if t == att_type::RANGED => EQUIPMENT_SLOT_RANGED,
                _ => EQUIPMENT_SLOT_MAINHAND,
            }
        };
        if aura_spell.equipped_item_class == ITEM_CLASS_WEAPON
            && !self.proc_weapon_usable(owner, attack_type)
        {
            return false;
        }
        let row = self.player(owner).and_then(|p| {
            p.deferred
                .inventory
                .iter()
                .find(|row| row.bag == 0 && row.slot == slot)
        });
        let Some(row) = row else {
            return false;
        };
        let Some(proto) = self.stores.item_prototypes.get(row.item.item_id) else {
            return false;
        };
        #[allow(clippy::cast_possible_wrap)] // class ids are small positives
        if proto.class as i32 != aura_spell.equipped_item_class {
            return false;
        }
        // `IsBroken` (`Item.h:74`): max durability with
        // zero durability left.
        if proto.max_durability > 0 && row.item.durability == 0 {
            return false;
        }
        let bit = 1u32.checked_shl(proto.subclass).unwrap_or(0);
        aura_spell.equipped_item_subclass_mask & bit != 0
    }

    /// `CanUseEquippedWeapon` (`Unit.h:976`): false in
    /// attack-speed-overriding forms (cat/bear/
    /// direbear); main-hand swings additionally need
    /// no disarm — no unit disarm state exists in this
    /// port (fail-open, recorded above), so the
    /// main-hand arm reads as usable. Off-hand and
    /// ranged swings are always usable.
    fn proc_weapon_usable(&self, owner: ObjectGuid, attack_type: u32) -> bool {
        if attack_type != att_type::BASE {
            return true;
        }
        let form = (self.unit_value_u32(owner, offsets::UNIT_FIELD_BYTES_1) >> 16) & 0xFF;
        #[allow(clippy::cast_possible_truncation)] // masked to one byte above
        !ATTACK_SPEED_OVERRIDDEN_FORMS.contains(&(form as u8))
    }

    /// `IsTriggeredAtSpellProcEvent` general path
    /// (`UnitAuraProcHandler.cpp:234`): the hard-coded
    /// per-spell pre-section, the `OnCheckProc` script
    /// seam (empty table — no oracle script overrides
    /// it), the Fear Ward custom, the equipment-
    /// subclass gate (`:428`), and the outdoors gate
    /// are implemented. The gate's disarm arm is a
    /// recorded deviation: no unit disarm state exists
    /// (fail-open; nothing ever sets the flag).
    /// Returns (matched, event entry, chance-roll failed
    /// after all other gates passed).
    #[allow(clippy::too_many_arguments)]
    fn is_triggered_at_proc_event(
        &mut self,
        owner: ObjectGuid,
        other: Option<ObjectGuid>,
        holder: &AuraHolder,
        aura_spell: &SpellEntry,
        proc_spell: Option<&SpellEntry>,
        side_flag: u32,
        proc_ex: u32,
        args: &ProcArgs<'_>,
        is_victim: bool,
    ) -> (bool, Option<ProcEventEntry>, bool) {
        let spe = self.stores.spells.proc_events.get(&aura_spell.id).copied();
        // Hard-coded pre-section (`UnitAuraProcHandler.cpp:257`):
        // non-cast-end spell procs only. Dead-build arms
        // (Seal of Command vs Vengeance, Sweeping
        // Strikes Execute block) are skipped: the build
        // is 1.12.1.
        if proc_spell.is_some()
            && proc_ex & proc_ex::CAST_END == 0
            && let Some((matched, roll_failed)) =
                self.proc_pre_section(aura_spell, proc_spell, side_flag, proc_ex, is_victim)
        {
            return (matched, spe, roll_failed);
        }
        // `OnCheckProc` script seam
        // (`UnitAuraProcHandler.cpp:380`, S9d): after
        // the version-gated customs, before the
        // event-dependent customs (Fear Ward) and the
        // event-flag path. No oracle script overrides
        // it, so the default path runs; the seam
        // exists so an override lands at the oracle's
        // position.
        let check_ctx = ProcHandlerCtx {
            owner,
            victim: other,
            amount: args.amount,
            original_amount: args.original_amount,
            holder,
            eff_index: 0,
            aura_spell,
            proc_spell,
            proc_flag: side_flag,
            proc_ex,
            cooldown: 0,
        };
        if let Some(matched) = self.aura_script_on_check_proc(&check_ctx) {
            return (matched, spe, false);
        }
        // Fear Ward always procs on any Fear aimed at
        // the holder (`UnitAuraProcHandler.cpp:387`,
        // `MECHANIC_FEAR` = 5).
        if let Some(spell) = proc_spell
            && aura_spell.id == 6346
            && is_victim
        {
            return (spell.mechanic == 5, spe, false);
        }
        let event_flag = match spe {
            Some(s) if s.proc_flags != 0 => s.proc_flags,
            _ => aura_spell.proc_flags,
        };
        if event_flag == 0 {
            return (false, spe, false);
        }
        if !can_triggered_by(spe.as_ref(), event_flag, proc_spell, side_flag, proc_ex) {
            return (false, spe, false);
        }
        // On-kill procs need an honor/XP-worthy victim
        // for player owners.
        if event_flag & proc_flag::KILL != 0
            && self.players.contains_key(&owner)
            && !other.is_some_and(|victim| self.is_honor_or_xp_target(owner, victim))
        {
            return (false, spe, false);
        }
        // Equipment-subclass gate
        // (`UnitAuraProcHandler.cpp:428`): dealer-side
        // player procs whose aura spell carries an
        // equipped-item class need the matching
        // equipped weapon (by attack type) or shield,
        // unbroken and subclass-fitting.
        if !is_victim
            && self.players.contains_key(&owner)
            && aura_spell.attributes_ex3 & ATTR_EX3_NO_PROC_EQUIP_REQUIREMENT == 0
            && !self.proc_equipment_fits(owner, aura_spell, args.att_type)
        {
            return (false, spe, false);
        }
        // Periodic-damage auras do not proc off their
        // own ticks (except `NOT_A_PROC` and
        // `CAN_PROC_FROM_PROCS` spells, mirroring
        // `IsTriggeredAtSpellProcEvent`).
        if args.triggered_by_aura
            && proc_spell.is_some()
            && aura_spell.attributes_ex3 & ATTR_EX3_CAN_PROC_FROM_PROCS == 0
            && proc_spell.is_some_and(|s| s.attributes_ex3 & ATTR_EX3_NOT_A_PROC == 0)
        {
            return (false, spe, false);
        }
        // Outdoor-only auras never proc indoors
        // (`ONLY_PROC_OUTDOORS` + `IsOutdoors`; missing
        // area info fails open to outdoors).
        if aura_spell.attributes_ex3 & ATTR_EX3_ONLY_PROC_OUTDOORS != 0
            && !self
                .unit_position(owner)
                .is_some_and(|p| self.heights.is_outdoors(p.x, p.y, p.z))
        {
            return (false, spe, false);
        }
        if aura_spell.attributes_ex3 & ATTR_EX3_ONLY_PROC_ON_CASTER != 0 && holder.caster != owner {
            return (false, spe, false);
        }
        // Chance: DBC, custom chance override, or PPM
        // on the dealer side; SPELLMOD_CHANCE_OF_SUCCESS
        // for players.
        let mut chance = match spe {
            Some(s) if s.custom_chance != 0.0 => s.custom_chance,
            #[allow(clippy::cast_precision_loss)]
            _ => aura_spell.proc_chance as f32,
        };
        if !is_victim
            && let Some(s) = spe
            && s.ppm_rate != 0.0
        {
            let speed = self.unit_base_attack_time(owner, args.att_type);
            #[allow(clippy::cast_precision_loss)]
            {
                chance = speed as f32 * s.ppm_rate / 600.0;
            }
        }
        // `GetSpellModOwner` (`UnitAuraProcHandler.cpp:477-479`):
        // pet/totem owners read their player owner's
        // chance mods; the choke leaves anything else
        // at base.
        chance = self.apply_spell_mod(
            owner,
            aura_spell,
            spellmod::CHANCE_OF_SUCCESS,
            chance,
            false,
            None,
        );
        if self.spell_rng().frand01() * 100.0 >= chance {
            return (false, spe, true);
        }
        (true, spe, false)
    }

    /// Melee swing proc raise (`AttackerStateUpdate`
    /// via `CalculateMeleeDamage`, `Unit.cpp:1291`):
    /// main-hand swings raise with
    /// `MAIN_HAND_WEAPON_SWING` / `BASE`, off-hand
    /// swings with `OFF_HAND_WEAPON_SWING` / `OFF`.
    /// The victim side always raises
    /// `TAKE_MELEE_SWING`.
    pub(crate) fn raise_melee_procs(
        &mut self,
        attacker: ObjectGuid,
        victim: ObjectGuid,
        proc_ex_val: u32,
        amount: u32,
        offhand: bool,
    ) {
        let ctx = ProcRaiseCtx {
            attacker_flags: proc_flag::DEAL_MELEE_SWING
                | if offhand {
                    proc_flag::OFF_HAND_WEAPON_SWING
                } else {
                    proc_flag::MAIN_HAND_WEAPON_SWING
                },
            victim_flags: proc_flag::TAKE_MELEE_SWING,
            can_trigger: true,
            triggered_by_aura: false,
            att_type: if offhand {
                att_type::OFF
            } else {
                att_type::BASE
            },
            applied_mods: Vec::new(),
        };
        self.raise_damage_procs(attacker, victim, None, &ctx, proc_ex_val, amount, amount);
    }

    /// Aura-state reader seam (`Unit::HasAuraState` /
    /// reactive target, `Unit.h:823` /
    /// `Unit.cpp:9518`): the event-driven caster states
    /// (`AURA_STATE_DEFENSE`, `AURA_STATE_HUNTER_PARRY`)
    /// read the reactive stores with the deadline as
    /// expiry (the oracle clears the bit when the
    /// `REACTIVE_*` timer lapses, so a live window IS
    /// the bit). Returns the stored target while the
    /// window is live, `None` otherwise. Health-percent
    /// states are computed live at their gates (no
    /// stored bit either side); JEF-289 design.
    pub(crate) fn aura_state_target(&self, guid: ObjectGuid, state: u32) -> Option<ObjectGuid> {
        let (target, deadline) = self.unit_base(guid).and_then(|u| match state {
            aura_state::DEFENSE => u.reactive_defense,
            aura_state::HUNTER_PARRY => u.reactive_hunter_parry,
            _ => None,
        })?;
        (deadline > self.now_ms).then_some(target)
    }

    /// Reactive dodge/parry/block windows
    /// (`ProcSkillsAndReactives` victim arm,
    /// `Unit.cpp:8915`): dodge opens `REACTIVE_DEFENSE`
    /// except for rogues (Riposte rides its own path);
    /// a hunter parry opens `REACTIVE_HUNTER_PARRY` and
    /// awards one combo point on the attacker; other
    /// parries and all blocks open
    /// `REACTIVE_DEFENSE`. The target is the dealer
    /// (the dodged/parried/blocked attacker). The
    /// attacker arm (`Unit.cpp:8966`) runs in the same
    /// call: a dodged warrior player marks one combo
    /// point on the dodger and opens `REACTIVE_OVERPOWER`
    /// (read by the warrior finisher gate — JEF-289).
    fn start_reactive_windows(&mut self, dealer: ObjectGuid, victim: ObjectGuid, proc_ex: u32) {
        let class = self.unit_class_of(victim);
        let deadline = self.now_ms.saturating_add(REACTIVE_TIMER_START_MS);
        if proc_ex & proc_ex::PARRY != 0 && class == CLASS_HUNTER {
            if let Some(unit) = self.unit_base_mut(victim) {
                unit.reactive_hunter_parry = Some((dealer, deadline));
            }
            self.add_combo_points(victim, dealer, 1);
        }
        let defense = (proc_ex & proc_ex::DODGE != 0 && class != CLASS_ROGUE)
            || (proc_ex & proc_ex::PARRY != 0 && class != CLASS_HUNTER)
            || proc_ex & proc_ex::BLOCK != 0;
        if defense {
            if let Some(unit) = self.unit_base_mut(victim) {
                unit.reactive_defense = Some((dealer, deadline));
            }
        }
        if proc_ex & proc_ex::DODGE != 0
            && dealer.is_player()
            && self.unit_class_of(dealer) == CLASS_WARRIOR
        {
            // Expiry clears the mark (`UpdateReactives`
            // `REACTIVE_OVERPOWER` arm, `Unit.cpp:9526`):
            // a lapsed window reads as no mark, so a
            // re-dodge after expiry starts from 0+1, not
            // stale+1 (t11y review observation). The
            // tick sweep (`update_reactives`) is the
            // oracle path; this producer-side clear
            // covers clock jumps without a tick (tests
            // bumping `now_ms`, staged DRT inputs).
            let lapsed = self.unit_base(dealer).is_some_and(|u| {
                u.reactive_overpower
                    .is_some_and(|(_, window)| window <= self.now_ms)
            });
            if lapsed {
                self.clear_combo_points(dealer);
            }
            self.add_combo_points(dealer, victim, 1);
            if let Some(unit) = self.unit_base_mut(dealer) {
                unit.reactive_overpower = Some((victim, deadline));
            }
        }
    }

    /// Reactive expiry sweep (`Unit::UpdateReactives`,
    /// `Unit.cpp:9496-9537`, overpower arm only): a
    /// lapsed `REACTIVE_OVERPOWER` window clears the
    /// mark — the timer, the target, and (warrior
    /// players, `:9527`) the combo points. The
    /// cast-time gate reads combo-target only
    /// (`Spell.cpp:7108`); the window lives purely in
    /// this clearing (EXC-GAT-6 CLOSED by 410-GAT-6).
    /// Players only: the sole producer gates on
    /// player + warrior, so no other unit can hold a
    /// mark. The defense/hunter-parry arms keep
    /// their lazy reads (`aura_state_target` treats
    /// a dead deadline as absent).
    pub(crate) fn update_reactives(&mut self) {
        let now = self.now_ms;
        let expired: Vec<ObjectGuid> = self
            .players
            .keys()
            .copied()
            .filter(|guid| {
                self.unit_base(*guid).is_some_and(|u| {
                    u.reactive_overpower
                        .is_some_and(|(_, deadline)| deadline <= now)
                })
            })
            .collect();
        for guid in expired {
            if let Some(unit) = self.unit_base_mut(guid) {
                unit.reactive_overpower = None;
            }
            if guid.is_player() && self.unit_class_of(guid) == CLASS_WARRIOR {
                self.clear_combo_points(guid);
            }
        }
    }

    /// Kill credit raised in `Kill` for the killer
    /// (on-kill procs / talents).
    pub(crate) fn raise_kill_proc(&mut self, killer: ObjectGuid, victim: ObjectGuid) {
        let args = ProcArgs {
            target: Some(victim),
            attacker_flags: proc_flag::KILL,
            victim_flags: proc_flag::NONE,
            proc_ex: proc_ex::NORMAL_HIT,
            amount: 0,
            original_amount: 0,
            att_type: att_type::BASE,
            proc_spell_id: None,
            triggered_by_aura: false,
            proc_time_ms: self.now_ms,
            applied_mods: &[],
        };
        self.proc_damage_and_spell(killer, args);
    }

    /// Base attack time for PPM (`GetAttackTime`,
    /// `Unit.h:421`): the attack-time field holds an `f32`
    /// (written via `SetFloatValue`, `Unit.h:422-424`), so
    /// decode the word as float, divide back by the stored
    /// attack-speed pct (`m_modAttackSpeedPct[att]`, kept
    /// hasted by `refresh_attack_speed` exactly like C++
    /// `ApplyAttackTimePercentMod`, `Unit.cpp:9740-9762`),
    /// and truncate to `u32` (the `(uint32)` cast) before
    /// the `speed * PPM / 600` step (`GetPPMProcChance`,
    /// `Unit.cpp:5949-5954`). The `as` saturation is the
    /// policy off the valid domain (negative and `NaN`
    /// read 0, huge reads `u32::MAX`; a zero pct reads
    /// `u32::MAX` via `+inf` — pinned, never clamped).
    /// The division is `f32` like C++, rounding included:
    /// `2400.0 / 1.2` reads 1999 on both sides (pinned
    /// below). `RANGED` reads its own field
    /// (`UNIT_FIELD_RANGEDATTACKTIME`, the C++
    /// `BASEATTACKTIME + 2` word); any other attack type
    /// keeps main-hand — including unknown ones, which
    /// never occur in production (the junk else-arm
    /// policy, mirrored by the Lean pin at 99). A zero
    /// field reads 0 (no `2000` default: no production
    /// writer emits `0.0`).
    fn unit_base_attack_time(&self, guid: ObjectGuid, attack_type: u32) -> u32 {
        use mangos_protocol::update_field_table::offsets;
        let index = if attack_type == att_type::OFF {
            offsets::UNIT_FIELD_BASEATTACKTIME + 1
        } else if attack_type == att_type::RANGED {
            offsets::UNIT_FIELD_RANGEDATTACKTIME
        } else {
            offsets::UNIT_FIELD_BASEATTACKTIME
        };
        let slot = if attack_type == att_type::OFF {
            1
        } else if attack_type == att_type::RANGED {
            2
        } else {
            0
        };
        let ms = f32::from_bits(self.unit_value_u32(guid, index));
        let pct = self
            .unit_base(guid)
            .map_or(1.0, |unit| unit.mod_attack_speed_pct[slot]);
        #[allow(clippy::cast_possible_truncation)]
        // Truncation toward zero is the (uint32) cast semantic.
        {
            (ms / pct) as u32
        }
    }

    /// Re-find a live holder matching a match-time
    /// snapshot (spell, caster, apply time).
    fn find_live_holder(&mut self, owner: ObjectGuid, snapshot: &AuraHolder) -> Option<usize> {
        self.unit_base_mut(owner).and_then(|u| {
            u.auras.iter().position(|h| {
                h.spell_id == snapshot.spell_id
                    && h.caster == snapshot.caster
                    && h.apply_time_ms == snapshot.apply_time_ms
            })
        })
    }

    /// `HandleTriggers`: execute matched procs
    /// in order, burning holder charges per the
    /// rules (failure only burns with
    /// `PROC_FAILURE_BURNS_CHARGE`).
    #[allow(clippy::too_many_lines)] // one HandleTriggers port
    fn handle_triggers(&mut self, args: &ProcArgs<'_>, triggered: Vec<Triggered>) {
        let proc_spell = args
            .proc_spell_id
            .and_then(|id| self.stores.spells.get(id).cloned());
        let mut removals: Vec<(ObjectGuid, u32)> = Vec::new();
        for trig in triggered {
            let owner = trig.owner;
            if self.find_live_holder(owner, &trig.holder).is_none() {
                continue;
            }
            let Some(aura_spell) = self.stores.spells.get(trig.holder.spell_id).cloned() else {
                continue;
            };
            // Generated from an ability/spell cast
            // (active even at amount 0).
            let generated = trig.proc_flag
                & (proc_flag::DEAL_HELPFUL_ABILITY
                    | proc_flag::DEAL_HELPFUL_SPELL
                    | proc_flag::DEAL_HARMFUL_ABILITY
                    | proc_flag::DEAL_HARMFUL_SPELL
                    | proc_flag::DEAL_MELEE_ABILITY
                    | proc_flag::DEAL_RANGED_ABILITY)
                != 0;
            let active = args.amount != 0 || generated;
            let burns = aura_spell.attributes & ATTR_PROC_FAILURE_BURNS_CHARGE != 0;
            let mut use_charges = trig.holder.proc_charges > 0;
            let mut any = false;
            let cooldown = trig.spe.map_or(0, |s| s.cooldown);
            for i in 0..3 {
                let Some(state) = trig.holder.effects[i] else {
                    continue;
                };
                // Modifiers already consumed by the
                // causing cast do not re-trigger.
                #[allow(clippy::cast_possible_truncation)]
                if state.mod_charges > 0
                    && !args.applied_mods.contains(&(trig.holder.spell_id, i as u8))
                {
                    continue;
                }
                if let Some(proc_spell_ref) = proc_spell.as_ref() {
                    let pass = match trig.spe {
                        Some(spe) if spe.spell_family_mask[i] != 0 => {
                            proc_spell_ref.spell_family_flags & spe.spell_family_mask[i] != 0
                        }
                        Some(spe) => can_proc_from(
                            &aura_spell,
                            i,
                            Some(&spe),
                            proc_spell_ref,
                            spe.proc_ex,
                            args.proc_ex,
                            active,
                            spe.school_mask == 0,
                        ),
                        None => can_proc_from(
                            &aura_spell,
                            i,
                            None,
                            proc_spell_ref,
                            proc_ex::NONE,
                            args.proc_ex,
                            active,
                            true,
                        ),
                    };
                    if !pass {
                        continue;
                    }
                }
                let ctx = ProcHandlerCtx {
                    owner,
                    victim: trig.target,
                    amount: args.amount,
                    original_amount: args.original_amount,
                    holder: &trig.holder,
                    eff_index: i,
                    aura_spell: &aura_spell,
                    proc_spell: proc_spell.as_ref(),
                    proc_flag: trig.proc_flag,
                    proc_ex: args.proc_ex,
                    cooldown,
                };
                // `OnProc` override
                // (`SpellAuraProcResult` protocol):
                // Some replaces the type handler.
                let scripted = self.aura_script_on_proc(&ctx);
                let result = match scripted {
                    Some(true) => ProcResult::Ok,
                    Some(false) => ProcResult::Failed,
                    None => match state.aura_type {
                        aura_type::PROC_TRIGGER_SPELL => self.proc_trigger_spell(
                            owner,
                            trig.target,
                            trig.proc_flag,
                            &aura_spell,
                            i,
                            ctx.amount,
                            proc_spell.as_ref(),
                            cooldown,
                            ctx.trigger_amount(),
                        ),
                        aura_type::PROC_TRIGGER_DAMAGE => self.proc_trigger_damage(
                            owner,
                            trig.target,
                            &trig.holder,
                            &aura_spell,
                            i,
                        ),
                        aura_type::DUMMY => self.dummy_aura_proc(&ctx),
                        aura_type::OVERRIDE_CLASS_SCRIPTS => self.override_class_script_proc(&ctx),
                        aura_type::ADD_TARGET_TRIGGER => self.add_target_trigger_proc(&ctx),
                        aura_type::MOD_FEAR => self.remove_fear_by_damage_proc(&ctx),
                        aura_type::MOD_ROOT | aura_type::MOD_PACIFY_SILENCE => {
                            self.remove_by_damage_chance_proc(&ctx)
                        }
                        aura_type::MOD_DAMAGE_DONE => {
                            self.mod_damage_aura_proc(&ctx, state.misc_value)
                        }
                        aura_type::MOD_INVISIBILITY => self.invisibility_aura_proc(&ctx),
                        aura_type::MOD_RESISTANCE => Self::mod_resistance_aura_proc(&ctx),
                        aura_type::MOD_CASTING_SPEED_NOT_STACK => match ctx.proc_spell {
                            Some(spell) if spell.cast_time_ms(&self.stores.spells.tables) != 0 => {
                                ProcResult::Ok
                            }
                            _ => ProcResult::Failed,
                        },
                        aura_type::MOD_POWER_COST_SCHOOL | aura_type::MOD_POWER_COST_SCHOOL_PCT => {
                            match ctx.proc_spell {
                                Some(spell)
                                    if (spell.mana_cost != 0
                                        || spell.mana_cost_percentage != 0)
                                        && Self::school_mask_matches(state.misc_value, spell) =>
                                {
                                    ProcResult::Ok
                                }
                                _ => ProcResult::Failed,
                            }
                        }
                        aura_type::REFLECT_SPELLS_SCHOOL => match ctx.proc_spell {
                            Some(spell) if Self::school_mask_matches(state.misc_value, spell) => {
                                ProcResult::Ok
                            }
                            _ => ProcResult::Failed,
                        },
                        aura_type::MECHANIC_IMMUNITY | aura_type::MOD_MECHANIC_RESISTANCE => {
                            match ctx.proc_spell {
                                Some(spell)
                                    if i32::try_from(spell.mechanic) == Ok(state.misc_value) =>
                                {
                                    ProcResult::Ok
                                }
                                _ => ProcResult::Failed,
                            }
                        }
                        aura_type::MOD_MELEE_HASTE => Self::haste_aura_proc(&ctx),
                        t if CAN_T_TRIGGER_TYPES.contains(&t) => ProcResult::CantTrigger,
                        // HandleNULLProc: OK, charges burn.
                        _ => ProcResult::Ok,
                    },
                };
                match result {
                    ProcResult::CantTrigger => continue,
                    ProcResult::Failed => {
                        if use_charges {
                            use_charges = burns;
                        }
                    }
                    ProcResult::Ok => {
                        if use_charges {
                            use_charges = !burns;
                        }
                    }
                }
                any = true;
            }
            if use_charges
                && any
                && let Some(idx) = self.find_live_holder(owner, &trig.holder)
                && let Some(unit) = self.unit_base_mut(owner)
            {
                unit.auras[idx].proc_charges -= 1;
                if unit.auras[idx].proc_charges == 0 {
                    removals.push((owner, trig.holder.spell_id));
                }
            }
        }
        for (unit, spell_id) in removals {
            self.remove_auras_due_to_spell(unit, spell_id);
        }
    }

    /// `HandleProcTriggerSpellAuraProc` default arm +
    /// `TriggerProccedSpell`: Lightning Shield ranks,
    /// hunter aspects, the paladin customs (Judgement
    /// of Light/Wisdom, Illumination), and the S9x1
    /// custom arms (Aegis, Mana Drain, Deadly
    /// Swiftness, Talisman, Persistent Shield,
    /// Pyroclasm, Cheat Death, lock icon-11,
    /// Shadowguard/Blessed Recovery ranks, Lightning
    /// Shield set bonuses, Mana Surge, rogue Setup /
    /// Ruthlessness / Seal Fate) are implemented.
    /// Remainder: the `ADD_EXTRA_ATTACKS` gate (no
    /// `m_extraAttacks` runtime — permanent deviation)
    /// and Judgement-threat subtleties beyond
    /// victim-as-caster.
    // One `HandleProcTriggerSpellAuraProc` port: the
    // oracle takes the same argument set (victim, amount,
    // proc spell, cooldown included).
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn proc_trigger_spell(
        &mut self,
        owner: ObjectGuid,
        target: Option<ObjectGuid>,
        proc_flag_side: u32,
        aura_spell: &SpellEntry,
        eff_index: usize,
        amount: u32,
        proc_spell: Option<&SpellEntry>,
        cooldown: u32,
        trigger_amount: f32,
    ) -> ProcResult {
        let mut trigger_id = aura_spell.effects[eff_index].trigger_spell;
        // Generic custom arms (`HandleProcTriggerSpellAuraProc`
        // family-0 switch, `UnitAuraProcHandler.cpp:1163-1194`).
        match aura_spell.id {
            // Aegis of Preservation trinket.
            23780 => trigger_id = 23781,
            // Mana Drain Trigger: mana to self plus the
            // drain on the victim; bypasses the shared
            // tail (no DBC trigger, no proc-event
            // cooldown).
            27522 => {
                self.cast_custom_spell(owner, owner, 29471, [None; 3]);
                if let Some(victim) = target.filter(|v| self.unit_is_alive(*v)) {
                    self.cast_custom_spell(owner, victim, 27526, [None; 3]);
                }
                return ProcResult::Ok;
            }
            // Deadly Swiftness: the speed buff on the
            // owner (the sub-20% health check is
            // commented out in the oracle — dead code).
            31255 => {
                return self.trigger_procced_spell(
                    owner,
                    Some(owner),
                    [0, 0, 0],
                    22588,
                    cooldown,
                    aura_spell.id,
                );
            }
            // Talisman of Ascendance: AoE and
            // script-effect procs never answer.
            28200 => {
                let blocked = proc_spell.is_some_and(|s| {
                    s.effects.iter().any(|e| {
                        SpellEntry::is_area_effect_target(e.implicit_target_a)
                            || SpellEntry::is_area_effect_target(e.implicit_target_b)
                    }) || s.effects[0].effect == effect::SCRIPT_EFFECT
                });
                if blocked {
                    return ProcResult::Failed;
                }
            }
            _ => {}
        }
        // Lightning Shield: the overwrites the
        // (dummy) DBC trigger with the per-rank damage
        // spell ( shaman arm;
        // family 11, class mask 0x400, visual 37).
        if aura_spell.spell_family_name == 11
            && aura_spell.spell_family_flags & 0x400 != 0
            && aura_spell.spell_visual == 37
        {
            trigger_id = match aura_spell.id {
                324 => 26364,
                325 => 26365,
                905 => 26366,
                945 => 26367,
                8134 => 26369,
                10431 => 26370,
                10432 => 26363,
                _ => return ProcResult::Failed,
            };
        }
        // Hunter aspects only proc off real damage
        // (Cheetah/Pack `amount <= 1` gate,
        // `UnitAuraProcHandler.cpp:1317`).
        if matches!(aura_spell.id, 5118 | 13159) && amount <= 1 {
            return ProcResult::Failed;
        }
        // Mage custom: Persistent Shield (Scarab Brooch
        // trinket, `UnitAuraProcHandler.cpp:1195`): 15%
        // of the proc damage as shield base points on
        // the victim (the dead-victim fail matches the
        // shared tail: `TriggerProccedSpell` refuses
        // dead non-self targets).
        if aura_spell.spell_family_name == 3 && aura_spell.id == 26467 {
            let Some(victim) = target.filter(|v| self.unit_is_alive(*v)) else {
                return ProcResult::Failed;
            };
            #[allow(clippy::cast_possible_wrap)]
            let bp = [(amount.saturating_mul(15) / 100) as i32, 0, 0];
            return self.trigger_procced_spell(
                owner,
                Some(victim),
                bp,
                26470,
                cooldown,
                aura_spell.id,
            );
        }
        // Warlock customs (`UnitAuraProcHandler.cpp:1203-1258`).
        if aura_spell.spell_family_name == 5 {
            // Pyroclasm (icon 1137): Hellfire self-hits
            // never answer (dead or missing victims and
            // self procs fail first), then the
            // tick-scaled chance from the proc spell's
            // shape (Hellfire 15 ticks, Rain of Fire 4,
            // anything else fails).
            if aura_spell.spell_icon_id == 1137 {
                let Some(victim) = target.filter(|v| self.unit_is_alive(*v)) else {
                    return ProcResult::Failed;
                };
                if victim == owner {
                    return ProcResult::Failed;
                }
                // `CF_WARLOCK_HELLFIRE` (bit 6, 0x40) /
                // `CF_WARLOCK_RAIN_OF_FIRE` (bit 5, 0x20),
                // `SpellClassMask.h:100-101`.
                let tick = match proc_spell {
                    Some(spell) if spell.spell_icon_id == 184 && spell.spell_visual == 2253 => 1,
                    Some(spell)
                        if spell.spell_family_name == 5 && spell.spell_family_flags & 0x40 != 0 =>
                    {
                        15
                    }
                    Some(spell)
                        if spell.spell_family_name == 5 && spell.spell_family_flags & 0x20 != 0 =>
                    {
                        4
                    }
                    _ => return ProcResult::Failed,
                };
                #[allow(clippy::cast_precision_loss)]
                let chance = match aura_spell.id {
                    18096 => 13.0 / tick as f32,
                    18073 => 26.0 / tick as f32,
                    _ => return ProcResult::Failed,
                };
                if !self.roll_chance_f(chance) {
                    return ProcResult::Failed;
                }
                trigger_id = 18093;
            }
            // Cheat Death (28845): only when the hit
            // takes the owner from at/above 20% to
            // below 20% health.
            if aura_spell.id == 28845 {
                let max = self.unit_value_u32(owner, offsets::UNIT_FIELD_MAXHEALTH);
                let health = self.unit_value_u32(owner, offsets::UNIT_FIELD_HEALTH);
                #[allow(clippy::cast_possible_wrap)]
                let (health, amount, health20) = (health as i64, amount as i64, (max / 5) as i64);
                if health - amount >= health20 || health < health20 {
                    return ProcResult::Failed;
                }
            }
            // Icon-11 (Consequences): never procs on
            // self (Hellfire self-hits).
            if aura_spell.spell_icon_id == 11 && target == Some(owner) {
                return ProcResult::Failed;
            }
        }
        // Priest customs (`UnitAuraProcHandler.cpp:1260-1312`).
        if aura_spell.spell_family_name == 6 {
            // Shadowguard ranks: fixed damage-trigger
            // per aura rank.
            if aura_spell.spell_icon_id == 19 {
                trigger_id = match aura_spell.id {
                    18137 => 28377,
                    19308 => 28378,
                    19309 => 28379,
                    19310 => 28380,
                    19311 => 28381,
                    19312 => 28382,
                    _ => return ProcResult::Failed,
                };
            }
            // Blessed Recovery ranks: a third of the
            // proc damage scaled by the aura percent on
            // the owner.
            if aura_spell.spell_icon_id == 1875 {
                trigger_id = match aura_spell.id {
                    27811 => 27813,
                    27815 => 27817,
                    27816 => 27818,
                    _ => return ProcResult::Failed,
                };
                #[allow(clippy::cast_precision_loss)]
                let bp = mangos_spells::dither(
                    amount as f32 * trigger_amount / 100.0 / 3.0,
                    self.spell_rng(),
                );
                return self.trigger_procced_spell(
                    owner,
                    Some(owner),
                    [bp, 0, 0],
                    trigger_id,
                    cooldown,
                    aura_spell.id,
                );
            }
        }
        // Shaman set customs
        // (`UnitAuraProcHandler.cpp:1548-1562`): the
        // Ten Storms Lightning Shield ranks chain on
        // the victim; Mana Surge refunds 35% of the
        // proc spell's mana cost on the owner.
        if aura_spell.spell_family_name == 11 {
            if aura_spell.id == 23551 {
                let Some(victim) = target.filter(|v| self.unit_is_alive(*v)) else {
                    return ProcResult::Failed;
                };
                return self.trigger_procced_spell(
                    owner,
                    Some(victim),
                    [0, 0, 0],
                    23552,
                    cooldown,
                    aura_spell.id,
                );
            }
            if aura_spell.id == 23552 {
                trigger_id = 27635;
            }
            if aura_spell.id == 23572 {
                let Some(proc) = proc_spell else {
                    return ProcResult::Failed;
                };
                #[allow(clippy::cast_possible_wrap)]
                let bp = [(proc.mana_cost.saturating_mul(35) / 100) as i32, 0, 0];
                return self.trigger_procced_spell(
                    owner,
                    Some(owner),
                    bp,
                    23571,
                    cooldown,
                    aura_spell.id,
                );
            }
        }
        // Paladin customs (`HandleProcTriggerSpellAuraProc`
        // paladin arms): Judgement of Light/Wisdom is
        // cast by the attacker on itself (no hidden
        // cooldown, no aura attribution, so the heal
        // threat stays with the attacker); Illumination
        // refunds the original Holy Shock mana cost.
        if aura_spell.spell_family_name == 10 {
            let light_wisdom = match aura_spell.id {
                20185 => Some(20267),
                20344 => Some(20341),
                20345 => Some(20342),
                20346 => Some(20343),
                20186 => Some(20268),
                20354 => Some(20352),
                20355 => Some(20353),
                _ => None,
            };
            if let Some(trigger) = light_wisdom {
                let Some(victim) = target.filter(|v| self.unit_is_alive(*v)) else {
                    return ProcResult::Failed;
                };
                self.cast_custom_spell(victim, victim, trigger, [None; 3]);
                return ProcResult::Ok;
            }
            // Non-player owners cannot hold the refund
            // (`ToPlayer` gate in the oracle arm).
            if aura_spell.spell_icon_id == 241 && !self.players.contains_key(&owner) {
                return ProcResult::Failed;
            }
            if aura_spell.spell_icon_id == 241
                && let Some(proc) = proc_spell
            {
                // Holy Shock trigger ranks map to the
                // original cast for its mana cost
                // (`CF_PALADIN_HOLY_SHOCK`, bit 21).
                let original_id = if proc.spell_family_flags & 0x0020_0000 != 0 {
                    match proc.id {
                        25914 => Some(20473),
                        25913 => Some(20929),
                        25903 => Some(20930),
                        _ => None,
                    }
                } else {
                    Some(proc.id)
                };
                let Some(original_id) = original_id else {
                    return ProcResult::Failed;
                };
                let cost = self
                    .stores
                    .spells
                    .get(original_id)
                    .map_or(0, |s| s.mana_cost);
                #[allow(clippy::cast_possible_wrap)]
                let bp = [cost as i32, 0, 0];
                return self.trigger_procced_spell(
                    owner,
                    Some(owner),
                    bp,
                    20272,
                    cooldown,
                    aura_spell.id,
                );
            }
        }
        // Shared-tail trigger customs
        // (`UnitAuraProcHandler.cpp:1567-1604`): Setup
        // only answers the melee victim; Seal Fate
        // (14189) and Ruthlessness (14157) take the
        // immediate arm (the oracle's batching-interval
        // delay has no Rust counterpart — procs run
        // synchronously, so the point lands after the
        // finishing move exactly). The extra-attack
        // gate wiring is pending: the runtime exists
        // (`Map::queue_extra_attack` since JEF-494) but
        // this trigger does not queue yet.
        if trigger_id == 15250 {
            let main = self.unit_base(owner).and_then(|u| u.melee_victim);
            if target.is_none_or(|t| Some(t) != main) {
                return ProcResult::Failed;
            }
        }
        let Some(entry) = self.stores.spells.get(trigger_id).cloned() else {
            return ProcResult::Failed;
        };
        if entry.effects.iter().all(|e| e.effect == effect::NONE) {
            return ProcResult::Failed;
        }
        let target =
            if entry.is_positive_spell() && proc_flag_side & proc_flag::DEAL_HELPFUL_SPELL == 0 {
                owner
            } else {
                match target {
                    Some(t) => t,
                    None => return ProcResult::Failed,
                }
            };
        if target != owner && !self.unit_is_alive(target) {
            return ProcResult::Failed;
        }
        // `IsSpellReady` on the triggered spell (this
        // is where the proc-event cooldown gates).
        if self.has_cooldown(owner, &entry, None) {
            return ProcResult::Failed;
        }
        let was_in_proc = self.in_proc_cast;
        self.in_proc_cast = true;
        let outcome = self.cast_spell(
            owner,
            trigger_id,
            CastTarget::Unit(target),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        );
        self.in_proc_cast = was_in_proc;
        if outcome == CastOutcome::Started {
            if cooldown > 0 {
                // Proc-event internal cooldown: forced
                // `AddCooldown` on the triggered spell
                // (subject to the already-existing
                // guard, as after the cast's own
                // `SendSpellCooldown`).
                let mut mods = Vec::new();
                self.add_cooldowns(owner, &entry, &mut mods, Some(cooldown));
                self.remove_exhausted_spell_mods(owner, &mods);
            }
            ProcResult::Ok
        } else {
            ProcResult::Failed
        }
    }

    /// `HandleProcTriggerDamageAuraProc`: rolled
    /// effect value as spell damage on the proc
    /// target (no proc raising from this damage).
    fn proc_trigger_damage(
        &mut self,
        owner: ObjectGuid,
        target: Option<ObjectGuid>,
        holder: &AuraHolder,
        aura_spell: &SpellEntry,
        eff_index: usize,
    ) -> ProcResult {
        let Some(target) = target else {
            return ProcResult::Failed;
        };
        if !self.unit_is_alive(target) {
            return ProcResult::Failed;
        }
        let value = self.effect_value(aura_spell, eff_index, holder.caster_level);
        if value > 0.0 {
            let amount = mangos_spells::ditheru(value, self.spell_rng());
            #[allow(clippy::cast_possible_wrap)]
            self.school_damage(
                owner,
                aura_spell,
                target,
                amount as i32,
                #[allow(clippy::cast_possible_truncation)]
                {
                    eff_index as u32
                },
                None,
                None,
                None,
            );
        }
        ProcResult::Ok
    }

    /// `TriggerProccedSpell`
    /// alive and
    /// ready gates, custom-spell cast when any base
    /// point is set (the engages zero-valued
    /// optionals for the unset slots), then the
    /// forced proc-event cooldown.
    fn trigger_procced_spell(
        &mut self,
        owner: ObjectGuid,
        target: Option<ObjectGuid>,
        basepoints: [i32; 3],
        triggered_spell_id: u32,
        cooldown: u32,
        aura_spell_id: u32,
    ) -> ProcResult {
        let Some(entry) = self.stores.spells.get(triggered_spell_id).cloned() else {
            return ProcResult::Failed;
        };
        let Some(target) = target else {
            return ProcResult::Failed;
        };
        if target != owner && !self.unit_is_alive(target) {
            return ProcResult::Failed;
        }
        if self.has_cooldown(owner, &entry, None) {
            return ProcResult::Failed;
        }
        let bp = if basepoints.iter().any(|b| *b != 0) {
            [
                Some(basepoints[0]),
                Some(basepoints[1]),
                Some(basepoints[2]),
            ]
        } else {
            [None; 3]
        };
        self.cast_custom_spell_aura(owner, target, triggered_spell_id, bp, aura_spell_id);
        if cooldown > 0 {
            let mut mods = Vec::new();
            self.add_cooldowns(owner, &entry, &mut mods, Some(cooldown));
            self.remove_exhausted_spell_mods(owner, &mods);
        }
        ProcResult::Ok
    }

    /// `CastCustomSpell` from a proc handler
    /// (triggered, aura-originated, no ready check;
    /// holder cast item unmodeled).
    pub(crate) fn cast_custom_spell(
        &mut self,
        caster: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
        bp: [Option<i32>; 3],
    ) {
        self.cast_custom_spell_aura(caster, target, spell_id, bp, 0);
    }

    /// `CastCustomSpell` carrying the originating cast's item
    /// (item-script arms forwarding `spell->m_CastItem`, e.g.
    /// Flametongue's 10444): same triggered/aura-originated shape
    /// as `cast_custom_spell`, plus the item.
    pub(crate) fn cast_custom_spell_item(
        &mut self,
        caster: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
        bp: [Option<i32>; 3],
        cast_item: Option<CastItemCtx>,
    ) {
        let was_in_proc = self.in_proc_cast;
        self.in_proc_cast = true;
        let _ = self.cast_spell(
            caster,
            spell_id,
            CastTarget::Unit(target),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                skip_known: true,
                cast_item,
                custom_base_points: bp,
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        );
        self.in_proc_cast = was_in_proc;
    }

    /// `cast_custom_spell` carrying the proccing
    /// aura's spell id (`m_triggeredByAuraSpell`).
    pub(crate) fn cast_custom_spell_aura(
        &mut self,
        caster: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
        bp: [Option<i32>; 3],
        aura_spell_id: u32,
    ) {
        let was_in_proc = self.in_proc_cast;
        self.in_proc_cast = true;
        let _ = self.cast_spell(
            caster,
            spell_id,
            CastTarget::Unit(target),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                skip_known: true,
                cast_item: None,
                custom_base_points: bp,
                triggered_by_aura_spell: aura_spell_id,
                triggered_by_spell: 0,
            },
        );
        self.in_proc_cast = was_in_proc;
    }

    /// `roll_chance_f`.
    pub(crate) fn roll_chance_f(&mut self, chance: f32) -> bool {
        self.spell_rng().frand01() * 100.0 < chance
    }

    /// `roll_chance_i`.
    pub(crate) fn roll_chance_i(&mut self, chance: i32) -> bool {
        self.spell_rng().irand(0, 99) < chance
    }

    /// `(misc & GetSchoolMask(spell->School)) != 0`.
    fn school_mask_matches(misc_value: i32, spell: &SpellEntry) -> bool {
        misc_value & (1i32 << spell.school) != 0
    }

    /// `GetFirstSchoolInMask` over `spell->School`:
    /// schools scan in enum order.
    fn first_school(spell: &SpellEntry) -> u32 {
        spell.school
    }

    /// `SelectRandomUnfriendlyTarget` (`Unit.cpp:9555`):
    /// random alive hostile unit within `radius` of the
    /// owner, excluding `except`, with the oracle `LoS`
    /// and valid-attack-target filters (the
    /// `notPvpEnabling` cut has no PvP-enabling runtime
    /// here: recorded deviation).
    fn select_random_unfriendly_target(
        &mut self,
        owner: ObjectGuid,
        except: Option<ObjectGuid>,
        radius: f32,
    ) -> Option<ObjectGuid> {
        let center = self.unit_position(owner)?;
        let mut targets = Vec::new();
        for guid in self.units_around(owner, center, radius, true) {
            if Some(guid) == except || guid == owner {
                continue;
            }
            if !self.unit_valid_attack_target(owner, guid) {
                continue;
            }
            if !self.object_los_clear(owner, guid) {
                continue;
            }
            targets.push(guid);
        }
        if targets.is_empty() {
            return None;
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_possible_wrap
        )]
        let idx = self.spell_rng().irand(0, targets.len() as i32 - 1) as usize;
        Some(targets[idx])
    }

    /// `HasInArc(target, arc = PI)`:
    /// the target inside the owner's forward arc.
    pub(crate) fn has_in_arc(&self, owner: ObjectGuid, target: ObjectGuid, arc: f32) -> bool {
        let (Some(opos), Some(tpos)) = (self.unit_position(owner), self.unit_position(target))
        else {
            return false;
        };
        if (opos.x - tpos.x).abs() < f32::EPSILON && (opos.y - tpos.y).abs() < f32::EPSILON {
            return true;
        }
        let angle = (tpos.y - opos.y).atan2(tpos.x - opos.x);
        let mut diff = (angle - opos.o).abs() % std::f32::consts::TAU;
        if diff > std::f32::consts::PI {
            diff = std::f32::consts::TAU - diff;
        }
        diff <= arc / 2.0
    }

    /// `RemoveAuraHolderFromStack`: drop one stack of
    /// the owner's holder for `spell_id`, removing
    /// the holder at zero.
    pub(crate) fn remove_aura_holder_from_stack(&mut self, owner: ObjectGuid, spell_id: u32) {
        let Some(index) = self
            .aura_holders(owner)
            .iter()
            .position(|h| h.spell_id == spell_id)
        else {
            return;
        };
        let emptied = self.unit_base_mut(owner).is_some_and(|unit| {
            unit.auras[index].stack = unit.auras[index].stack.saturating_sub(1);
            unit.auras[index].stack == 0
        });
        if emptied {
            self.remove_aura_at(owner, index);
        }
    }

    /// `CalcArmorReducedDamage(victim, 100)` as the
    /// reconstitution divisor (Sweeping Strikes /
    /// Blade Flurry).
    fn armor_reduced_100(&self, owner: ObjectGuid, victim: ObjectGuid) -> f32 {
        // Owner armor penetration (live 123 NORMAL-mask
        // sum, `SpellCaster.cpp:856-858`).
        let penetration = self.total_aura_modifier(
            owner,
            aura_type::MOD_TARGET_RESISTANCE,
            Some(1 << school::NORMAL),
        );
        mangos_spells::armor_reduced_damage(
            100.0,
            self.unit_resistance(victim, school::NORMAL),
            penetration,
            self.unit_level(owner),
        )
    }

    /// `HandleHasteAuraProc`
    /// Flurry's
    /// last charge is not consumed on a crit.
    fn haste_aura_proc(ctx: &ProcHandlerCtx<'_>) -> ProcResult {
        if ctx.aura_spell.spell_icon_id == 108
            && ctx.aura_spell.spell_visual == 2759
            && ctx.holder.proc_charges <= 1
            && ctx.proc_ex & proc_ex::CRITICAL_HIT != 0
        {
            return ProcResult::Failed;
        }
        ProcResult::Ok
    }

    /// `HandleModResistanceAuraProc`
    /// Inner
    /// Fire burns charges only on real damage.
    fn mod_resistance_aura_proc(ctx: &ProcHandlerCtx<'_>) -> ProcResult {
        // CF_PRIEST_INNER_FIRE: family 6, flag bit 1.
        if ctx.aura_spell.spell_family_name == 6
            && ctx.aura_spell.spell_family_flags & 0x2 != 0
            && ctx.amount == 0
        {
            return ProcResult::Failed;
        }
        ProcResult::Ok
    }

    /// `HandleInvisibilityAuraProc`
    ///.
    fn invisibility_aura_proc(&mut self, ctx: &ProcHandlerCtx<'_>) -> ProcResult {
        const ATTR_PASSIVE: u32 = 0x40;
        if ctx.aura_spell.attributes & ATTR_PASSIVE != 0 || !ctx.aura_spell.is_positive_spell() {
            return ProcResult::Failed;
        }
        self.remove_auras_due_to_spell(ctx.owner, ctx.aura_spell.id);
        ProcResult::Ok
    }

    /// `HandleRemoveByDamageChanceProc`
    ///.
    fn remove_by_damage_chance_proc(&mut self, ctx: &ProcHandlerCtx<'_>) -> ProcResult {
        let level = self.unit_level(ctx.owner);
        #[allow(clippy::cast_precision_loss)]
        let max_dmg = if level > 8 {
            25.0 * level as f32 - 150.0
        } else {
            50.0
        };
        #[allow(clippy::cast_precision_loss)]
        let chance = ctx.amount as f32 / max_dmg * 100.0;
        if self.roll_chance_f(chance) {
            self.remove_auras_by_caster_spell(ctx.owner, ctx.holder.spell_id, ctx.holder.caster);
            return ProcResult::Ok;
        }
        ProcResult::Failed
    }

    /// `HandleRemoveFearByDamageChanceProc`
    /// (, 1.12
    /// build arms).
    fn remove_fear_by_damage_proc(&mut self, ctx: &ProcHandlerCtx<'_>) -> ProcResult {
        if ctx.original_amount == 0 {
            return ProcResult::Failed;
        }
        // MECHANIC_FEAR = 5, MECHANIC_TURN = 23.
        if !matches!(ctx.aura_spell.mechanic, 5 | 23) {
            return ProcResult::Failed;
        }
        let level = self.unit_level(ctx.owner);
        #[allow(clippy::cast_precision_loss)]
        let mut max_dmg = if level > 8 {
            25.0 * level as f32 - 150.0
        } else {
            50.0
        };
        if ctx.owner.is_player() {
            max_dmg *= 0.333;
        }
        if ctx.proc_flag & proc_flag::TAKE_HARMFUL_PERIODIC != 0 {
            max_dmg *= 3.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let chance = ctx.original_amount as f32 / max_dmg * 100.0;
        if self.roll_chance_f(chance) {
            self.remove_auras_by_caster_spell(ctx.owner, ctx.holder.spell_id, ctx.holder.caster);
            return ProcResult::Ok;
        }
        ProcResult::Failed
    }

    /// `HandleModDamageAuraProc`
    /// school
    /// mask gate plus the Zandalarian Hero Charm
    /// stack burn.
    fn mod_damage_aura_proc(&mut self, ctx: &ProcHandlerCtx<'_>, misc_value: i32) -> ProcResult {
        let school_ok = match ctx.proc_spell {
            Some(spell) => Self::school_mask_matches(misc_value, spell),
            None => misc_value & 1 != 0, // SPELL_SCHOOL_MASK_NORMAL
        };
        if !school_ok {
            return ProcResult::Failed;
        }
        if ctx.aura_spell.id == 24659 {
            let Some(spell) = ctx.proc_spell else {
                return ProcResult::Failed;
            };
            let has_aura = |aura_t: u32| {
                spell
                    .effects
                    .iter()
                    .any(|e| e.effect == effect::APPLY_AURA && e.apply_aura_name == aura_t)
            };
            let totem_exception = matches!(
                (spell.spell_visual, spell.spell_icon_id),
                (319, 1647) | (221, 680 | 33) | (369, 37)
            );
            if !Self::is_direct_damage_spell(spell)
                && !Self::is_heal_spell(spell)
                && !has_aura(aura_type::PERIODIC_DAMAGE)
                && !has_aura(aura_type::PERIODIC_LEECH)
                && !has_aura(62) // PERIODIC_HEALTH_FUNNEL
                && !totem_exception
            {
                return ProcResult::Failed;
            }
            self.remove_aura_holder_from_stack(ctx.owner, 24659);
        }
        ProcResult::Ok
    }

    /// `IsDirectDamageSpell`
    ///.
    fn is_direct_damage_spell(spell: &SpellEntry) -> bool {
        spell.effects.iter().any(|e| {
            matches!(
                e.effect,
                effect::INSTAKILL
                    | effect::SCHOOL_DAMAGE
                    | effect::ENVIRONMENTAL_DAMAGE
                    | effect::HEALTH_LEECH
                    | effect::WEAPON_DAMAGE_NOSCHOOL
                    | effect::WEAPON_PERCENT_DAMAGE
                    | effect::WEAPON_DAMAGE
                    | effect::POWER_BURN
                    | effect::NORMALIZED_WEAPON_DMG
            )
        })
    }

    /// `IsHealSpell`
    ///.
    fn is_heal_spell(spell: &SpellEntry) -> bool {
        // CF_PALADIN_FLASH_OF_LIGHT2 bit 30,
        // CF_PALADIN_HOLY_LIGHT2 bit 31.
        if spell.spell_family_name == 10 && spell.spell_family_flags & 0xC000_0000 != 0 {
            return true;
        }
        spell.effects.iter().any(|e| match e.effect {
            effect::HEAL => true,
            effect::APPLY_AURA
            | effect::APPLY_AREA_AURA_PARTY
            | effect::APPLY_AREA_AURA_FRIEND
            | effect::APPLY_AREA_AURA_RAID
            | effect::APPLY_AREA_AURA_PET => e.apply_aura_name == aura_type::PERIODIC_HEAL,
            _ => false,
        })
    }

    /// `HandleAddTargetTriggerAuraProc`
    /// the
    /// victim casts the trigger spell on itself
    /// (caster-side for the three self spells).
    fn add_target_trigger_proc(&mut self, ctx: &ProcHandlerCtx<'_>) -> ProcResult {
        let trigger_spell_id = ctx.aura_spell.effects[0].trigger_spell;
        #[allow(clippy::cast_precision_loss)]
        let mut chance = if ctx.aura_spell.effects[0].base_points == -1 {
            0.0
        } else {
            ctx.aura_spell.effects[0].base_points as f32
        };
        // CF_MAGE_BLIZZARD: family 3, flag bit 7.
        if ctx.aura_spell.spell_family_name == 3 && ctx.aura_spell.spell_family_flags & 0x80 != 0 {
            chance /= 8.0;
        }
        if !self.roll_chance_f(chance) {
            return ProcResult::Failed;
        }
        if trigger_spell_id != 0 {
            let self_cast = matches!(ctx.aura_spell.id, 17768 | 24392 | 14179);
            if self_cast {
                self.cast_custom_spell(ctx.owner, ctx.owner, trigger_spell_id, [None; 3]);
            } else {
                let Some(victim) = ctx.victim else {
                    return ProcResult::Failed;
                };
                if victim == ctx.owner {
                    return ProcResult::Failed;
                }
                self.cast_custom_spell(victim, victim, trigger_spell_id, [None; 3]);
            }
        }
        ProcResult::Ok
    }

    /// `HandleDummyAuraProc`
    /// family
    /// switch of per-spell dummy-aura customs.
    /// Cast-item identity and the Viscidus text
    /// emotes are unmodeled.
    #[allow(clippy::too_many_lines)] // one switch port
    fn dummy_aura_proc(&mut self, ctx: &ProcHandlerCtx<'_>) -> ProcResult {
        let owner = ctx.owner;
        let trigger_amount = ctx.trigger_amount();
        let mut triggered_spell_id = 0u32;
        let mut target = ctx.victim;
        let mut basepoints = [0i32; 3];

        match ctx.aura_spell.spell_family_name {
            0 => match ctx.aura_spell.id {
                // Illusion Passive: the creature
                // despawns on proc.
                7131 => {
                    if owner.is_creature() {
                        self.despawn_creature_now(owner, 0);
                    }
                    return ProcResult::Ok;
                }
                // Eye for an Eye.
                9799 | 25988 => {
                    match ctx.proc_spell {
                        Some(spell) if spell.dmg_class == dmg_class::MAGIC => {}
                        _ => return ProcResult::Failed,
                    }
                    #[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
                    {
                        basepoints[0] = mangos_spells::dither(
                            trigger_amount * ctx.original_amount as i32 as f32 / 100.0,
                            self.spell_rng(),
                        );
                    }
                    #[allow(clippy::cast_possible_wrap)]
                    let half_max =
                        self.unit_value_u32(owner, offsets::UNIT_FIELD_MAXHEALTH) as i32 / 2;
                    if basepoints[0] > half_max {
                        basepoints[0] = half_max;
                    }
                    triggered_spell_id = 25997;
                }
                // Sweeping Strikes.
                12292 | 18765 => {
                    let Some(victim) = ctx.victim else {
                        return ProcResult::Failed;
                    };
                    if ctx.amount <= 1 {
                        return ProcResult::Failed;
                    }
                    if let Some(spell) = ctx.proc_spell
                        && matches!(spell.id, 26654 | 12723)
                    {
                        return ProcResult::Failed;
                    }
                    let radius = if ctx.proc_spell.is_some_and(|s| s.id == 1680) {
                        8.0
                    } else {
                        5.0 // ATTACK_DISTANCE
                    };
                    let Some(second) =
                        self.select_random_unfriendly_target(owner, Some(victim), radius)
                    else {
                        return ProcResult::Failed;
                    };
                    target = Some(second);
                    let reduced = self.armor_reduced_100(owner, victim);
                    let execute = ctx.proc_spell.is_some_and(|s| s.id == 20647);
                    if execute && self.health_pct(victim) <= 20.0 && self.health_pct(second) > 20.0
                    {
                        triggered_spell_id = 26654;
                    } else {
                        #[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
                        {
                            basepoints[0] = mangos_spells::ditheru(
                                ctx.amount as f32 * 100.0 / reduced,
                                self.spell_rng(),
                            ) as i32;
                        }
                        triggered_spell_id = 12723;
                    }
                }
                // Retaliation.
                20230 => {
                    let Some(victim) = ctx.victim else {
                        return ProcResult::Failed;
                    };
                    if !self.has_in_arc(owner, victim, std::f32::consts::PI) {
                        return ProcResult::Failed;
                    }
                    if self
                        .unit_base(owner)
                        .is_some_and(|u| u.has_unit_state(UNIT_STATE_CAN_NOT_REACT))
                    {
                        return ProcResult::Failed;
                    }
                    triggered_spell_id = 22858;
                }
                // Twisted Reflection (boss spell).
                21063 => {
                    triggered_spell_id = 21064;
                }
                // Unstable Power / Restless Strength:
                // consume one stack of the paired aura.
                24658 => {
                    self.remove_aura_holder_from_stack(owner, 24659);
                    return ProcResult::Ok;
                }
                24661 => {
                    self.remove_aura_holder_from_stack(owner, 24662);
                    return ProcResult::Ok;
                }
                // Viscidus Freeze: physical hits charge
                // the freeze counter (text emotes at
                // 50/100 unmodeled).
                25937 => {
                    if let Some(spell) = ctx.proc_spell
                        && (spell.school != school::NORMAL || spell.id == 5019)
                    {
                        return ProcResult::Failed;
                    }
                    let mut amount_now = 0i32;
                    if let Some(idx) = self.find_live_holder(owner, ctx.holder)
                        && let Some(unit) = self.unit_base_mut(owner)
                        && let Some(state) = unit.auras[idx].effects[ctx.eff_index].as_mut()
                    {
                        state.amount += 1;
                        amount_now = state.amount;
                    }
                    if amount_now == 150 {
                        self.remove_auras_due_to_spell(owner, 25937);
                        triggered_spell_id = 25938;
                    }
                }
                // Adaptive Warding (Frostfire Regalia).
                28764 => {
                    let Some(spell) = ctx.proc_spell else {
                        return ProcResult::Failed;
                    };
                    let has_mage_armor = self.aura_holders(owner).iter().any(|h| {
                        h.effects
                            .iter()
                            .flatten()
                            .any(|e| e.aura_type == aura_type::MOD_MANA_REGEN_INTERRUPT)
                            && self.stores.spells.get(h.spell_id).is_some_and(|s| {
                                // CF_MAGE_MAGE_ARMOR: bit 28.
                                s.spell_family_name == 3 && s.spell_family_flags & 0x1000_0000 != 0
                            })
                    });
                    if !has_mage_armor {
                        return ProcResult::Failed;
                    }
                    triggered_spell_id = match Self::first_school(spell) {
                        school::FIRE => 28765,
                        school::NATURE => 28768,
                        school::FROST => 28766,
                        school::SHADOW => 28769,
                        school::ARCANE => 28770,
                        _ => return ProcResult::Failed,
                    };
                    target = Some(owner);
                }
                // Obsidian Armor.
                27539 => {
                    let Some(spell) = ctx.proc_spell else {
                        return ProcResult::Failed;
                    };
                    triggered_spell_id = match Self::first_school(spell) {
                        school::HOLY => 27536,
                        school::FIRE => 27533,
                        school::NATURE => 27538,
                        school::FROST => 27534,
                        school::SHADOW => 27535,
                        school::ARCANE => 27540,
                        _ => return ProcResult::Failed,
                    };
                    target = Some(owner);
                }
                _ => {}
            },
            3 => {
                // Magic Absorption (icon 459).
                if ctx.aura_spell.spell_icon_id == 459 {
                    if self
                        .unit_base(owner)
                        .map_or(0, mangos_entities::unit::UnitBase::power_type)
                        != 0
                    {
                        return ProcResult::Failed;
                    }
                    #[allow(clippy::cast_precision_loss)]
                    {
                        basepoints[0] = mangos_spells::dither(
                            trigger_amount
                                * self.unit_value_u32(owner, offsets::UNIT_FIELD_MAXPOWER1) as f32
                                / 100.0,
                            self.spell_rng(),
                        );
                    }
                    target = Some(owner);
                    triggered_spell_id = 29442;
                }
                // Master of Elements (icon 1920).
                if ctx.aura_spell.spell_icon_id == 1920 {
                    let Some(spell) = ctx.proc_spell else {
                        return ProcResult::Failed;
                    };
                    #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
                    let cost = spell.mana_cost as i32
                        + spell.mana_cost_percentage as i32
                            * self.unit_value_u32(owner, offsets::UNIT_FIELD_BASE_MANA) as i32
                            / 100;
                    #[allow(clippy::cast_precision_loss)]
                    {
                        basepoints[0] = mangos_spells::dither(
                            cost as f32 * trigger_amount / 100.0,
                            self.spell_rng(),
                        );
                    }
                    if basepoints[0] <= 0 {
                        return ProcResult::Failed;
                    }
                    target = Some(owner);
                    triggered_spell_id = 29077;
                }
            }
            6 => match ctx.aura_spell.id {
                // Vampiric Embrace: the priest (the
                // proc victim here) heals its group via
                // a self-cast custom spell.
                15286 => {
                    let Some(priest) = ctx.victim.filter(|v| self.unit_is_alive(*v)) else {
                        return ProcResult::Failed;
                    };
                    if ctx.holder.caster != priest {
                        return ProcResult::Failed;
                    }
                    #[allow(clippy::cast_precision_loss)]
                    let mut heal = mangos_spells::dither(
                        trigger_amount * ctx.amount as f32 / 100.0,
                        self.spell_rng(),
                    );
                    if heal < 1 {
                        heal = 1;
                    }
                    self.cast_custom_spell(priest, priest, 15290, [Some(heal), None, None]);
                    return ProcResult::Ok;
                }
                // Oracle Healing Bonus.
                26169 => {
                    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                    {
                        basepoints[0] = (ctx.amount as f32 * 0.1) as i32;
                    }
                    if basepoints[0] == 0 {
                        return ProcResult::Failed;
                    }
                    target = Some(owner);
                    triggered_spell_id = 26170;
                }
                // Greater Heal (Faith 4pc).
                28809 => {
                    triggered_spell_id = 28810;
                }
                _ => {}
            },
            7 => match ctx.aura_spell.id {
                // Healing Touch (Dreamwalker set).
                28719 => {
                    let Some(spell) = ctx.proc_spell else {
                        return ProcResult::Failed;
                    };
                    #[allow(clippy::cast_possible_wrap)]
                    {
                        basepoints[0] = spell.mana_cost as i32 * 30 / 100;
                    }
                    target = Some(owner);
                    triggered_spell_id = 28742;
                }
                // Healing Touch Refund (idol).
                28847 => {
                    target = Some(owner);
                    triggered_spell_id = 28848;
                }
                _ => {}
            },
            8 => match ctx.aura_spell.id {
                // Clean Escape.
                23582 => {
                    match ctx.proc_spell {
                        Some(spell) if spell.effects[0].effect != effect::NONE => {}
                        _ => return ProcResult::Failed,
                    }
                    triggered_spell_id = 23583;
                }
                // Blade Flurry.
                13877 => {
                    let Some(victim) = ctx.victim else {
                        return ProcResult::Failed;
                    };
                    if ctx.proc_spell.is_some_and(|s| s.id == 22482) {
                        return ProcResult::Failed;
                    }
                    let Some(second) =
                        self.select_random_unfriendly_target(owner, Some(victim), 5.0)
                    else {
                        return ProcResult::Failed;
                    };
                    target = Some(second);
                    let reduced = self.armor_reduced_100(owner, victim);
                    #[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
                    {
                        basepoints[0] = mangos_spells::ditheru(
                            ctx.amount as f32 * 100.0 / reduced,
                            self.spell_rng(),
                        ) as i32;
                    }
                    triggered_spell_id = 22482;
                }
                _ => {}
            },
            10 => {
                // Seal of Righteousness melee proc
                // (CF_PALADIN_SEALS bit 27, effect 0).
                if ctx.aura_spell.spell_family_flags & 0x0800_0000 != 0 && ctx.eff_index == 0 {
                    return self.seal_of_righteousness_proc(ctx, trigger_amount);
                }
                // Holy Power (Redemption set).
                if ctx.aura_spell.id == 28789 {
                    let Some(victim) = ctx.victim else {
                        return ProcResult::Failed;
                    };
                    triggered_spell_id = match self
                        .unit_base(victim)
                        .map_or(0, mangos_entities::unit::UnitBase::class)
                    {
                        2 | 5 | 7 | 11 => 28795,
                        8 | 9 => 28793,
                        3 | 4 => 28791,
                        1 => 28790,
                        _ => return ProcResult::Failed,
                    };
                }
            }
            11 => match ctx.aura_spell.id {
                // Totemic Power (Earthshatterer set).
                28823 => {
                    let Some(victim) = ctx.victim else {
                        return ProcResult::Failed;
                    };
                    triggered_spell_id = match self
                        .unit_base(victim)
                        .map_or(0, mangos_entities::unit::UnitBase::class)
                    {
                        2 | 5 | 7 | 11 => 28824,
                        8 | 9 => 28825,
                        3 | 4 => 28826,
                        1 => 28827,
                        _ => return ProcResult::Failed,
                    };
                }
                // Lesser Healing Wave (relic).
                28849 => {
                    target = Some(owner);
                    triggered_spell_id = 28850;
                }
                _ => {}
            },
            _ => {}
        }

        if triggered_spell_id == 0 {
            return ProcResult::Ok;
        }
        self.trigger_procced_spell(
            owner,
            target,
            basepoints,
            triggered_spell_id,
            ctx.cooldown,
            ctx.aura_spell.id,
        )
    }

    /// `GetHealthPercent`.
    fn health_pct(&self, guid: ObjectGuid) -> f32 {
        let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        if max == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        {
            self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH) as f32 / max as f32 * 100.0
        }
    }

    /// Seal of Righteousness dummy proc
    /// weapon-
    /// speed-scaled holy damage with manual spell
    /// bonuses. The weapon-enchant combat spell
    /// (`CastItemCombatSpell`) is unmodeled.
    fn seal_of_righteousness_proc(
        &mut self,
        ctx: &ProcHandlerCtx<'_>,
        trigger_amount: f32,
    ) -> ProcResult {
        let owner = ctx.owner;
        let Some(victim) = ctx.victim.filter(|v| self.unit_is_alive(*v)) else {
            return ProcResult::Failed;
        };
        if !owner.is_player() {
            return ProcResult::Failed;
        }
        let spell_id = match ctx.holder.spell_id {
            20154 | 21084 => 25742,
            20287 => 25740,
            20288 => 25739,
            20289 => 25738,
            20290 => 25737,
            20291 => 25736,
            20292 => 25735,
            20293 => 25713,
            _ => return ProcResult::Failed,
        };
        // Main-hand proto delay in seconds (the
        // attack-time field de-hasted by the stored
        // pct; BASE_ATTACK_TIME when unset).
        let speed = self.unit_base(owner).map_or(2.0, |u| {
            let cur = f32::from_bits(
                u.world
                    .object
                    .values()
                    .get_u32(offsets::UNIT_FIELD_BASEATTACKTIME),
            );
            let pct = u.mod_attack_speed_pct[0];
            let base = if cur > 0.0 && pct != 0.0 {
                cur / pct
            } else {
                2000.0
            };
            base / 1000.0
        });
        let min_dmg = trigger_amount / 87.0;
        let max_dmg = trigger_amount / 25.0;
        let mut damage = (max_dmg - min_dmg) * ((speed - 1.5) / (4.0 - 1.5)) + min_dmg;
        // Improved Seal of Righteousness pct mods.
        for mod_spell in [20224u32, 20225, 20330, 20331, 20332] {
            let amount = self.aura_holders(owner).iter().find_map(|h| {
                if h.spell_id != mod_spell {
                    return None;
                }
                h.effects.iter().flatten().find_map(|e| {
                    (e.aura_type == aura_type::ADD_PCT_MODIFIER
                        && u32::try_from(e.misc_value) == Ok(spellmod::ALL_EFFECTS)
                        && e.amount > 0)
                        .then_some(e.amount)
                })
            });
            if let Some(amount) = amount {
                #[allow(clippy::cast_precision_loss)]
                {
                    damage += damage * amount as f32 / 100.0;
                }
            }
        }
        if damage >= 0.0 {
            damage = self.spell_damage_bonus_done(
                owner,
                victim,
                ctx.aura_spell,
                0,
                damage,
                false,
                1,
                None,
            );
            damage =
                self.spell_damage_bonus_taken(victim, ctx.aura_spell, 0, damage, false, 1, None);
        }
        let bp = mangos_spells::dither(damage, self.spell_rng());
        self.cast_custom_spell(owner, victim, spell_id, [Some(bp), None, None]);
        ProcResult::Ok
    }

    /// `HandleOverrideClassScriptAuraProc`
    ///.
    fn override_class_script_proc(&mut self, ctx: &ProcHandlerCtx<'_>) -> ProcResult {
        let Some(victim) = ctx.victim.filter(|v| self.unit_is_alive(*v)) else {
            return ProcResult::Failed;
        };
        let triggered_spell_id = match ctx.misc_value() {
            4309 => 17941,
            836 | 988 | 989 => {
                match ctx.proc_spell {
                    Some(spell) if spell.spell_visual == 259 => {}
                    _ => return ProcResult::Failed,
                }
                match ctx.misc_value() {
                    836 => 12484,
                    988 => 12485,
                    _ => 12486,
                }
            }
            4086 | 4087 => {
                #[allow(clippy::cast_possible_truncation)]
                if !self.roll_chance_i(ctx.trigger_amount() as i32) {
                    return ProcResult::Failed;
                }
                24406
            }
            3656 => match ctx.proc_spell {
                Some(spell) if spell.effects.iter().any(|e| e.effect == effect::HEAL) => 23402,
                _ => 0,
            },
            4533 => {
                // CF_DRUID_REJUVENATION: family 7,
                // flag bit 4.
                match ctx.proc_spell {
                    Some(spell)
                        if spell.spell_family_name == 7 && spell.spell_family_flags & 0x10 != 0 =>
                    {
                        match self
                            .unit_base(victim)
                            .map_or(0, mangos_entities::unit::UnitBase::power_type)
                        {
                            0 => 28722, // POWER_MANA
                            1 => 28723, // POWER_RAGE
                            3 => 28724, // POWER_ENERGY
                            _ => 0,
                        }
                    }
                    _ => 0,
                }
            }
            4537 => {
                // CF_DRUID_REGROWTH: family 7,
                // flag bit 6.
                match ctx.proc_spell {
                    Some(spell)
                        if spell.spell_family_name == 7 && spell.spell_family_flags & 0x40 != 0 =>
                    {
                        28750
                    }
                    _ => 0,
                }
            }
            _ => 0,
        };
        if triggered_spell_id == 0 {
            return ProcResult::Ok;
        }
        self.trigger_procced_spell(
            ctx.owner,
            Some(victim),
            [0; 3],
            triggered_spell_id,
            ctx.cooldown,
            ctx.aura_spell.id,
        )
    }
}

/// Proc raise context for one cast's damage/heal
/// applications (flags computed at prepare).
#[derive(Clone, Default)]
pub(crate) struct ProcRaiseCtx {
    pub attacker_flags: u32,
    pub victim_flags: u32,
    pub can_trigger: bool,
    pub triggered_by_aura: bool,
    pub att_type: u32,
    pub applied_mods: Vec<(u32, u8)>,
}

#[cfg(test)]
mod probe_jef433 {
    use super::att_type;
    use std::collections::HashMap;
    use std::sync::Arc;

    use mangos_db::character_load::{CharacterLoad, CharacterRow};
    use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
    use mangos_guid::ObjectGuid;
    use mangos_protocol::update_field_table::offsets;
    use mangos_world_data::spawn_support::RespawnTimes;

    use crate::WorldRng;
    use crate::map::{Map, MapConfig};
    use crate::stores::WorldStores;

    // PARITY-PROBE fixture (JEF-433 pre-fix red leg; fixer adopts).
    fn test_infos() -> mangos_world_data::player_info::PlayerInfos {
        use mangos_world_data::player_info::{
            PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
        };
        PlayerInfos::from_maps_for_tests(
            60,
            HashMap::from([(
                (1, 1),
                PlayerCreateInfo {
                    map_id: 0,
                    area_id: 14,
                    position_x: -8948.0,
                    position_y: -130.0,
                    position_z: 83.5,
                    orientation: 0.0,
                    display_id_m: 51,
                    display_id_f: 52,
                },
            )]),
            HashMap::from([(
                1,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            )]),
            HashMap::from([((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
            vec![400; 61],
        )
    }

    fn test_load(guid: u32) -> CharacterLoad {
        CharacterLoad {
            row: CharacterRow {
                guid,
                account: 42,
                name: format!("Probe{guid}"),
                race: 1,
                class: 1,
                gender: 0,
                level: 60,
                xp: 0,
                money: 0,
                skin: 1,
                face: 2,
                hair_style: 3,
                hair_color: 4,
                facial_hair: 5,
                bank_bag_slots: 0,
                character_flags: 0,
                position_x: -8948.0,
                position_y: -130.0,
                position_z: 83.5,
                map: 0,
                orientation: 0.0,
                known_taxi_mask: String::new(),
                played_time_total: 60,
                played_time_level: 60,
                rest_bonus: 0.0,
                logout_time: 0,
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
                instance: 0,
                zone: 0,
                honor_rank_points: 0.0,
                honor_highest_rank: 0,
                honor_standing: 0,
                honor_last_week_hk: 0,
                honor_last_week_cp: 0.0,
                honor_stored_hk: 0,
                honor_stored_dk: 0,
                watched_faction: -1,
                drunk: 0,
                health: 100,
                power1: 100,
                power2: 0,
                power3: 0,
                power4: 0,
                power5: 0,
                explored_zones: String::new(),
                ammo_id: 0,
                action_bars: 0,
                world_phase_mask: 0xFFFF_FFFF,
                create_time: 0,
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

    fn materialize(guid: u32, infos: &mangos_world_data::player_info::PlayerInfos) -> Player {
        let inputs = MaterializeInputs {
            infos,
            race: None,
            power_type: 1,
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
        Player::materialize(test_load(guid), &inputs).expect("materialize")
    }

    // PARITY-PROBE JEF-433 (coordinator pre-fix red leg; fixer adopts/extends):
    // a 2000.0ms f32 attack-time field must read back as 2000ms, not as
    // the raw f32 bits (1157234688). Golden id 352 is the must-trip leg:
    // it encodes the buggy chance as expected-ok and must flip post-fix.
    #[test]
    fn probe_433_base_attack_time_reads_ms() {
        let (mut map, guid) = probe_map_with_player();
        map.unit_base_mut(guid)
            .expect("probe unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        assert_eq!(
            map.unit_base_attack_time(guid, att_type::BASE),
            2000,
            "f32 2000.0ms field must read as 2000ms"
        );
    }

    fn probe_map_with_player() -> (Map, ObjectGuid) {
        let infos = test_infos();
        let stores = WorldStores::empty();
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::new(stores),
            WorldRng::from_seed(7),
        );
        let player = materialize(7, &infos);
        let guid = player.unit.guid();
        map.add_player(player, &RespawnTimes::default(), 1_800_000_000, 0);
        (map, guid)
    }

    // JEF-433 off-hand arm: the +1 field decodes the same way.
    #[test]
    fn probe_433_offhand_reads_ms() {
        let (mut map, guid) = probe_map_with_player();
        map.unit_base_mut(guid)
            .expect("probe unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1, 1500.0);
        assert_eq!(
            map.unit_base_attack_time(guid, att_type::OFF),
            1500,
            "f32 1500.0ms off-hand field must read as 1500ms"
        );
    }

    // JEF-433 truncation: the C++ `(uint32)` cast truncates
    // toward zero, so 1999.5ms reads as 1999ms.
    #[test]
    fn probe_433_truncates_fraction_ms() {
        let (mut map, guid) = probe_map_with_player();
        map.unit_base_mut(guid)
            .expect("probe unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 1999.5);
        assert_eq!(
            map.unit_base_attack_time(guid, att_type::BASE),
            1999,
            "f32 1999.5ms field must truncate to 1999ms"
        );
    }

    // JEF-433 zero policy: no production writer emits exact
    // 0.0 (player delay guard, creature template fix-up), so
    // the old 0 -> 2000 default is dropped and a zero field
    // reads 0 like the C++ `(uint32)(0.0 / pct)`.
    #[test]
    fn probe_433_zero_reads_zero() {
        let (mut map, guid) = probe_map_with_player();
        map.unit_base_mut(guid)
            .expect("probe unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 0.0);
        assert_eq!(
            map.unit_base_attack_time(guid, att_type::BASE),
            0,
            "f32 0.0ms field must read as 0ms (no 2000 default)"
        );
    }

    // PARITY-PROBE JEF-434 (coordinator pre-fix red leg; fixer adopts):
    // a hasted 3000.0ms field at 1.5x must de-haste to 2000ms
    // (C++ Unit.h:421 divides by m_modAttackSpeedPct[att]).
    // Exactly-representable values (ruling t19q): 3000.0/1.5
    // is exact in binary, unlike 2400.0/1.2 (which reads
    // 1999 under f32 rounding — pinned separately below).
    // Pre-fix RED: returns the raw hasted 3000.
    #[test]
    fn probe_434_hasted_field_dehastens() {
        let (mut map, guid) = probe_map_with_player();
        let unit = map.unit_base_mut(guid).expect("probe unit");
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 3000.0);
        unit.mod_attack_speed_pct[0] = 1.5;
        assert_eq!(
            map.unit_base_attack_time(guid, att_type::BASE),
            2000,
            "hasted 3000.0ms field at 1.5x must de-haste to 2000ms"
        );
    }

    // JEF-434 unhasted passthrough: a 1.0 pct divides
    // nothing away, so the decoded field stands.
    #[test]
    fn probe_434_unhasted_passthrough() {
        let (mut map, guid) = probe_map_with_player();
        let unit = map.unit_base_mut(guid).expect("probe unit");
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        unit.mod_attack_speed_pct[0] = 1.0;
        assert_eq!(
            map.unit_base_attack_time(guid, att_type::BASE),
            2000,
            "f32 2000.0ms field at 1.0x must read as 2000ms"
        );
    }

    // JEF-434 off-hand slot: the off-hand field divides
    // by the off-hand pct only (the 9.0 decoys in the
    // other slots prove no cross-talk: a BASE leak would
    // read 166, a main-hand field leak 1333).
    #[test]
    fn probe_434_offhand_slot_pct() {
        let (mut map, guid) = probe_map_with_player();
        let unit = map.unit_base_mut(guid).expect("probe unit");
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1, 1500.0);
        unit.mod_attack_speed_pct = [9.0, 1.5, 9.0];
        assert_eq!(
            map.unit_base_attack_time(guid, att_type::OFF),
            1000,
            "f32 1500.0ms off-hand field at 1.5x must de-haste to 1000ms"
        );
    }

    // JEF-434 division saturation domain: Rust `as`
    // saturation is the policy off the valid range, and
    // the `f32` division rounds exactly like C++ — so
    // 2400.0/1.2 reads 1999 on both sides (C++
    // `(uint32)(2400.f/1.2f)` is 1999 too: `f32(1.2)` is
    // 1.2000000477, the quotient lands one ulp below
    // 2000.0, and the cast truncates). A future cleanup
    // toward 2000 must fail loudly here.
    #[test]
    fn probe_434_division_saturation_domain() {
        let (mut map, guid) = probe_map_with_player();
        for (field, pct, want, why) in [
            (
                2000.0f32,
                0.0f32,
                u32::MAX,
                "zero pct overflows to u32::MAX",
            ),
            (
                2400.0f32,
                1.2f32,
                1999u32,
                "f32 2400.0/1.2 truncates to 1999",
            ),
            (2000.0f32, -1.5f32, 0u32, "negative pct reads 0"),
            (2000.0f32, f32::INFINITY, 0u32, "infinite pct reads 0"),
            (2000.0f32, f32::NAN, 0u32, "NaN pct reads 0"),
        ] {
            let unit = map.unit_base_mut(guid).expect("probe unit");
            unit.values()
                .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, field);
            unit.mod_attack_speed_pct[0] = pct;
            assert_eq!(
                map.unit_base_attack_time(guid, att_type::BASE),
                want,
                "{why}: field {field:?} pct {pct:?}"
            );
        }
    }

    // PARITY-PROBE JEF-435 (coordinator pre-fix red leg; fixer adopts):
    // RANGED must read UNIT_FIELD_RANGEDATTACKTIME, not mainhand
    // (C++ Unit.h:421 reads BASEATTACKTIME+att; att=2 lands on RANGED).
    // Pre-fix RED: returns the mainhand 2000.
    #[test]
    fn probe_435_ranged_reads_ranged_field() {
        let (mut map, guid) = probe_map_with_player();
        let unit = map.unit_base_mut(guid).expect("probe unit");
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_RANGEDATTACKTIME, 2800.0);
        assert_eq!(
            map.unit_base_attack_time(guid, att_type::RANGED),
            2800,
            "RANGED must read the 2800.0ms ranged field, not mainhand"
        );
    }

    // JEF-433 saturation domain: Rust `as` saturation is the
    // policy off the valid range (the C++ cast is undefined
    // there and unreachable with valid attack-time data).
    #[test]
    fn probe_433_saturation_domain() {
        let (mut map, guid) = probe_map_with_player();
        for (field, want, why) in [
            (-1.0f32, 0u32, "negative reads 0"),
            (f32::NAN, 0u32, "NaN reads 0"),
            (f32::NEG_INFINITY, 0u32, "-inf reads 0"),
            (1.0e10f32, u32::MAX, "huge saturates to u32::MAX"),
            (f32::INFINITY, u32::MAX, "+inf saturates to u32::MAX"),
        ] {
            map.unit_base_mut(guid)
                .expect("probe unit")
                .values()
                .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, field);
            assert_eq!(
                map.unit_base_attack_time(guid, att_type::BASE),
                want,
                "{why}: field {field:?}"
            );
        }
    }
}
