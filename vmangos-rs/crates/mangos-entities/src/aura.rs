//! Aura holder state: one holder per (spell, caster) application
//! on a unit, up to three effect auras. Slot allocation
//! and update-field writes live in `mangos-map` (they
//! need the values mirror); this module is pure state.

use mangos_guid::ObjectGuid;

/// Max total / positive aura slots per unit.
pub const MAX_AURAS: u8 = 48;
pub const MAX_POSITIVE_AURAS: u8 = 32;
/// No-slot sentinel.
pub const NULL_AURA_SLOT: u8 = 0xFF;

/// One effect's aura state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AuraEffectState {
    /// Aura type id.
    pub aura_type: u32,
    /// Effect amount (bonus-baked at apply for
    /// periodic damage at 1.12.1).
    pub amount: i32,
    /// Base points.
    pub base_points: i32,
    /// Effect period in ms (0 = not periodic).
    pub period_ms: u32,
    /// Periodic countdown timer.
    pub periodic_timer: i32,
    /// Periodic tick count.
    pub periodic_ticks: u32,
    /// Effect misc value.
    pub misc_value: i32,
    /// `SpellModifier::charges` for
    /// `ADD_FLAT_MODIFIER`/`ADD_PCT_MODIFIER`
    /// effects (0 = infinite, -1 = exhausted);
    /// unused (0) for other types.
    pub mod_charges: i32,
}

impl AuraEffectState {
    #[must_use]
    pub fn is_periodic(&self) -> bool {
        self.period_ms > 0
            && matches!(
                self.aura_type,
                mangos_spells::defines::aura::PERIODIC_DAMAGE
                    | mangos_spells::defines::aura::PERIODIC_HEAL
                    | mangos_spells::defines::aura::PERIODIC_ENERGIZE
                    | mangos_spells::defines::aura::PERIODIC_TRIGGER_SPELL
                    | mangos_spells::defines::aura::PERIODIC_DAMAGE_PERCENT
                    | mangos_spells::defines::aura::PERIODIC_LEECH
                    // DUMMY auras also run periodic ticks.
                    | mangos_spells::defines::aura::DUMMY
                    // Food: C++ `HandleModRegen` sets
                    // `m_isPeriodic = apply` with a fixed
                    // 5000 ms timer for the eat emote
                    // (`SpellAuras.cpp:4680-4687`,
                    // :6211-6217).
                    | mangos_spells::defines::aura::MOD_REGEN
                    // S9x3 tick arms: obs-mod health/mana
                    // share the heal/energize shapes,
                    // health funnel shares the leech arm,
                    // mana leech drains, power burn converts
                    // the drain to damage
                    // (`SpellAuras.cpp:5785-6231`).
                    | mangos_spells::defines::aura::OBS_MOD_HEALTH
                    | mangos_spells::defines::aura::OBS_MOD_MANA
                    | mangos_spells::defines::aura::PERIODIC_HEALTH_FUNNEL
                    | mangos_spells::defines::aura::PERIODIC_MANA_LEECH
                    | mangos_spells::defines::aura::POWER_BURN_MANA
            )
    }
}

/// Per-holder script member state: scripts with member variables
/// keep them per application. Exactly two scripts carry member
/// state, and these fields model both, nothing else:
/// - `gdr_accum`: periodic-tick damage accumulation paid out on
///   expire.
/// - `origin`: the victim's position at apply, read by the
///   trigger/tick-end hooks.
///
/// Runtime-only: never persisted; reloaded holders start fresh.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AuraScriptState {
    pub gdr_accum: i32,
    pub origin: Option<(f32, f32, f32)>,
}

/// One aura application on a unit.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // one flag per holder facet
pub struct AuraHolder {
    pub spell_id: u32,
    pub caster: ObjectGuid,
    pub caster_level: u32,
    /// Remaining duration ms; -1 = permanent (counts down in the
    /// holder update).
    pub duration_ms: i32,
    /// Maximum duration ms.
    pub max_duration_ms: i32,
    /// Stack count.
    pub stack: u32,
    /// Reserved visible slot (`NULL_AURA_SLOT` when no
    /// slot was free or not yet assigned).
    pub slot: u8,
    /// Holder positivity (slot range + cancelable).
    pub positive: bool,
    pub cancelable: bool,
    pub effects: [Option<AuraEffectState>; 3],
    /// Remaining proc charges (0 = uncharged holder, never
    /// charge-gated).
    pub proc_charges: i32,
    /// Map-clock apply time, stamped by `add_aura_holder`.
    pub apply_time_ms: u32,
    /// Source dynamic object for persistent area
    /// auras; [`ObjectGuid::EMPTY`] otherwise. Not persisted:
    /// a reloaded persistent holder removes itself on
    /// its first tick (null dynobject behavior).
    pub dynobj: ObjectGuid,
    /// Per-holder script member state; fresh on apply and
    /// reload, never persisted.
    pub script_state: AuraScriptState,
    /// Visible-slot-limit participation (C++
    /// `m_visibleSlotLimitAffected`,
    /// `SpellAuras.cpp:295`): false until
    /// `add_aura_holder` evaluates the need-slot
    /// gate; funnel-external pushes stay false.
    pub affected: bool,
    /// Visible-slot-limit score (C++
    /// `m_visibleSlotLimitScore`,
    /// `SpellAuras.cpp:7412-7880`): stamped by
    /// `add_aura_holder` alongside `affected`.
    pub visible_score: u8,
    /// Holder of a triggered cast (C++
    /// `m_spellTriggered`, `Spell.cpp:1848`):
    /// clamps the debuff score. False at login
    /// (C++ `_LoadAuras` never sets it).
    pub triggered: bool,
    /// Holder of an item cast (C++
    /// `m_castItemGuid` non-empty): scores buff
    /// category 1. Restored from the save row at
    /// login (C++ `SetLoadedState`,
    /// `SpellAuras.h:229-237`).
    pub from_item: bool,
    /// Holder dispatched by the equip-spell path for
    /// a trigger-1 (`ITEM_SPELLTRIGGER_ON_EQUIP`)
    /// prototype spell (C++
    /// `Player::ApplyItemEquipSpell`,
    /// `Player.cpp:7228-7269`). The equip refresh
    /// reconciles exactly these holders against the
    /// equipped rows: on-use cast holders share
    /// `from_item` but never carry this flag, so the
    /// C++ remove path's on-use keep (the
    /// `:7254-7255` arm plus the Nostalrius `:7264`
    /// keep) falls out structurally. Runtime-only:
    /// never persisted — saves skip these holders
    /// and materialize re-derives them from the
    /// rows.
    pub from_equip: bool,
}

impl AuraHolder {
    #[must_use]
    pub fn new(
        spell_id: u32,
        caster: ObjectGuid,
        caster_level: u32,
        duration_ms: i32,
        positive: bool,
        cancelable: bool,
    ) -> AuraHolder {
        AuraHolder {
            spell_id,
            caster,
            caster_level,
            duration_ms,
            max_duration_ms: duration_ms,
            stack: 1,
            slot: NULL_AURA_SLOT,
            positive,
            cancelable,
            effects: [None, None, None],
            proc_charges: 0,
            apply_time_ms: 0,
            dynobj: ObjectGuid::EMPTY,
            script_state: AuraScriptState::default(),
            affected: false,
            visible_score: 0,
            triggered: false,
            from_item: false,
            from_equip: false,
        }
    }

    /// Effect-index flag nibble bits for `AURAFLAGS`
    /// (which effect slots carry auras).
    #[must_use]
    pub fn effect_flags(&self) -> u32 {
        let mut flags = 0u32;
        if self.effects[0].is_some() {
            flags |= 0x08; // AFLAG_EFF_INDEX_0
        }
        if self.effects[1].is_some() {
            flags |= 0x04; // AFLAG_EFF_INDEX_1
        }
        if self.effects[2].is_some() {
            flags |= 0x02; // AFLAG_EFF_INDEX_2
        }
        if self.positive && self.cancelable {
            flags |= 0x01; // AFLAG_CANCELABLE
        }
        flags
    }
}

/// Save-side aura snapshot: the `character_aura` row shape without
/// the owner guid. Kept here (not in `mangos-db`) so
/// `mangos-map` can produce it without a DB
/// dependency; `mangosd` converts to the DB row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavableAura {
    pub caster_guid: u64,
    pub item_guid: u32,
    pub spell: u32,
    pub stacks: i32,
    pub charges: i32,
    pub base_points: [f32; 3],
    pub periodic_time: [i32; 3],
    pub max_duration: i32,
    pub duration: i32,
    pub effect_index_mask: u8,
}

/// Save-side cooldown snapshot (one
/// `character_spell_cooldown` row sans guid).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CooldownSnapshot {
    pub spell: u32,
    pub spell_expire_time: i64,
    pub category: u32,
    pub category_expire_time: i64,
    pub item_id: u32,
}
