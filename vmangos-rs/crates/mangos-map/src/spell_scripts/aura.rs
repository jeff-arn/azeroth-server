//! Aura-script arms + dispatch (`OnProc`, `OnBeforeApply`, `OnAfterApply`,
//! `OnPeriodicDummy`, `OnPeriodicTrigger`, `OnPeriodicTickEnd`).

#[allow(clippy::wildcard_imports)]
use super::*;
use mangos_entities::aura::AuraScriptState;

impl Map {
    /// `aura_script_on_check_proc` dispatch (check-proc
    /// script protocol, `ScriptMgr.h:189`):
    /// `Some(true)` = `PROC_OK`, `Some(false)` =
    /// `PROC_FAILED`, `None` = default handler. No
    /// oracle spell script overrides it, so the table
    /// is empty; the seam's position (after the
    /// version-gated customs, before the Fear Ward
    /// custom and the event-flag path) is the whole
    /// point. The oracle hook also takes the attack
    /// type and holder side; they arrive with the first
    /// overriding arm.
    // `&self` is the dispatch protocol (future arms take
    // `&mut self`); the table is empty today.
    #[allow(clippy::unused_self)]
    pub(crate) fn aura_script_on_check_proc(&self, ctx: &ProcHandlerCtx) -> Option<bool> {
        let _ = ctx;
        // Script-name table: no oracle script overrides
        // `OnCheckProc`, so every name falls to `None`.
        None
    }

    /// `aura_script_on_proc` dispatch (proc script protocol):
    /// `Some(true)` = `PROC_OK`, `Some(false)` =
    /// `PROC_FAILED`, `None` = default handler.
    pub(crate) fn aura_script_on_proc(&mut self, ctx: &ProcHandlerCtx) -> Option<bool> {
        match ctx.aura_spell.script_name.as_str() {
            "spell_mage_ignite" => {
                let victim = ctx.victim?;
                #[allow(clippy::cast_possible_wrap)]
                let original = ctx.original_amount as i32;
                Some(self.mage_ignite_on_proc(
                    ctx.owner,
                    victim,
                    original,
                    ctx.aura_spell.id,
                    ctx.cooldown,
                ))
            }
            "spell_mage_combustion_proc" => Some(self.mage_combustion_proc_on_proc(
                ctx.owner,
                ctx.victim,
                ctx.aura_spell.id,
                ctx.proc_ex & mangos_spells::defines::proc_ex::CRITICAL_HIT != 0,
                ctx.holder.proc_charges <= 1,
            )),
            _ => None,
        }
    }

    /// `aura_script_on_periodic_tick_end` dispatch (after each periodic
    /// tick's effect).
    pub(crate) fn aura_script_on_periodic_tick_end(&mut self, tick: &PeriodicTick) {
        // Clone the script name up front: the arms below take
        // `&mut self`, which the shared `stores` borrow would
        // otherwise overlap.
        let Some(script_name) = self
            .stores
            .spells
            .get(tick.spell_id)
            .map(|s| s.script_name.clone())
        else {
            return;
        };
        if script_name == "spell_nefarian_class_call_mage" {
            let holder = self
                .aura_holders(tick.target)
                .into_iter()
                .find(|h| h.spell_id == tick.spell_id && h.caster == tick.caster);
            let Some(holder) = holder else { return };
            self.nefarian_class_call_mage_on_periodic_tick_end(tick.target, &holder);
        }
        // 27673 Five Fat Finger Exploding Heart Technique:
        // at 5 stacks + moved the bearer drops its own aura.
        if script_name == "spell_five_fat_finger_exploding_heart_technique" {
            let holder = self
                .aura_holders(tick.target)
                .into_iter()
                .find(|h| h.spell_id == tick.spell_id && h.caster == tick.caster);
            let Some(holder) = holder else { return };
            self.five_fat_finger_exploding_heart_technique_on_periodic_tick_end(
                tick.target,
                tick.spell_id,
                &holder,
            );
        }
        // 20578 Cannibalize Aura (`spell_special.cpp:254`):
        // hold the emote while the bearer is alive and
        // its power type matches the aura misc value.
        if script_name == "spell_cannibalize_aura" {
            self.cannibalize_aura_on_periodic_tick_end(
                tick.target,
                tick.misc_value,
                self.unit_is_alive(tick.target),
            );
        }
    }

    /// `aura_script_on_before_apply` (called per effect aura before the
    /// apply/unapply handler). The Rust
    /// seam runs at holder level in `add_aura_holder`
    /// / `remove_aura_at`, iterating present effects;
    /// holder is mutable so arms can adjust aura
    /// state (e.g. `SetPeriodicTimer`).
    pub(crate) fn aura_script_on_before_apply(
        &mut self,
        victim: ObjectGuid,
        holder: &mut AuraHolder,
        apply: bool,
        mode: AuraRemoveMode,
    ) {
        let Some(name) = self
            .stores
            .spells
            .get(holder.spell_id)
            .map(|s| s.script_name.clone())
        else {
            return;
        };
        if name.is_empty() {
            return;
        }
        for eff in 0..3 {
            if holder.effects[eff].is_none() {
                continue;
            }
            if name == "spell_haunting_phantoms"
                && apply
                && eff == 0
                && let Some(e) = holder.effects[0].as_mut()
            {
                // `spell_haunting_phantoms`: on apply of effect 0, first periodic dummy tick at 5s
                // (setting a periodic timer also makes the aura periodic).
                e.periodic_timer = 5_000;
                e.period_ms = 5_000;
            }
            if name == "spell_golemaggs_trust"
                && apply
                && eff == 0
                && let Some(e) = holder.effects[0].as_mut()
            {
                // `spell_golemaggs_trust`: on apply of effect 0, first periodic dummy tick at 1s.
                e.periodic_timer = 1_000;
                e.period_ms = 1_000;
            }
            // 6946 Curse of the Bleakheart (`spell_curse_of_bleakheart`):
            // first periodic dummy tick at 5s.
            // Gargoyle Stoneform: stand state +
            // unselectable flag (idempotent).
            if name == "spell_gargoyle_stoneform" {
                self.gargoyle_stoneform_on_before_apply(victim, apply);
            }
            // Grobbulus Mutating Injection: on
            // removal the bearer casts Poison Cloud.
            if name == "spell_grobbulus_mutating_injection" && !apply && eff == 0 {
                self.grobbulus_mutating_injection_on_before_apply(victim, holder, mode);
            }
            // Combustion buff clicked off: drop the
            // invisible counter aura (starts the
            // cooldown).
            if name == "spell_mage_combustion_buff"
                && !apply
                && eff == 0
                && mode == AuraRemoveMode::Cancel
            {
                self.mage_combustion_buff_on_after_apply(victim);
            }
            // Shadowmeld: on removal (eff 0, player)
            // drop the Elusiveness visual.
            if name == "spell_shadowmeld" && !apply && eff == 0 && victim.is_player() {
                self.shadowmeld_on_before_apply(victim);
            }
            if name == "spell_curse_of_bleakheart"
                && apply
                && eff == 0
                && let Some(e) = holder.effects[0].as_mut()
            {
                // Aura::SetPeriodicTimer: also makes
                // the aura periodic with this period
                // (DBC amplitude 0).
                e.periodic_timer = 5_000;
                e.period_ms = 5_000;
            }
        }
    }

    /// `aura_script_on_after_apply` (after the handler).
    /// Holder is already in the unit's aura list on
    /// apply (and gone on remove), so arms address
    /// it through the unit when needed. Arms below
    /// (wyvern sting onward) dispatch here.
    pub(crate) fn aura_script_on_after_apply(
        &mut self,
        victim: ObjectGuid,
        spell_id: u32,
        holder_caster: ObjectGuid,
        apply: bool,
        remove_mode: AuraRemoveMode,
        removed_state: AuraScriptState,
    ) {
        // Wyvern Sting ranks: on remove the holder
        // caster (captured pre-removal) casts the
        // rank sting dot on the victim.
        if !apply && matches!(spell_id, 19386 | 24132 | 24133) {
            self.hunter_wyvern_sting_on_after_apply(victim, holder_caster, spell_id);
        }
        // GDR periodic damage: on expire the bearer pays
        // out the accumulated ticks on its current target.
        if spell_id == 13493 && !apply {
            self.gdr_periodic_damage_on_after_apply(
                victim,
                spell_id,
                remove_mode == AuraRemoveMode::Expire,
                removed_state.gdr_accum,
            );
        }
        // Item aura scripts keyed by spell id
        // (Discombobulator Ray / Ashbringer).
        if spell_id == 4060 {
            self.discombobulate_on_after_apply(victim, apply);
        }
        if spell_id == 28282 {
            self.ashbringer_on_after_apply(victim, apply);
        }
        let name = self
            .stores
            .spells
            .get(spell_id)
            .map(|s| s.script_name.as_str());
        match name {
            Some("spell_cannibalize_aura") => {
                self.cannibalize_aura_on_after_apply(victim, spell_id, apply);
            }
            Some("spell_shadowmeld") => {
                self.shadowmeld_on_after_apply(victim, spell_id, apply);
            }
            Some("spell_stoneform") => {
                self.stoneform_on_after_apply(victim, spell_id, apply);
            }
            Some("spell_silithyst") => {
                self.silithyst_on_after_apply(victim, spell_id, apply, remove_mode);
            }
            Some("spell_controlling_steam_tonk") => {
                self.controlling_steam_tonk_on_after_apply(victim, spell_id, apply);
            }
            Some("spell_nefarian_polymorph") => {
                if apply {
                    self.nefarian_polymorph_on_after_apply(victim);
                }
            }
            Some("spell_thaddius_positive_charge_aura") => {
                if !apply {
                    self.thaddius_positive_charge_aura_on_after_apply(victim);
                }
            }
            Some("spell_chains_of_kelthuzad") => {
                self.chains_of_kelthuzad_on_after_apply(victim, spell_id, apply);
            }
            Some("spell_thaddius_negative_charge_aura") if !apply => {
                self.thaddius_negative_charge_aura_on_after_apply(victim);
            }
            _ => {}
        }
    }

    /// `aura_script_on_periodic_dummy` (script dispatch before the hardcoded
    /// family switch).
    pub(crate) fn aura_script_on_periodic_dummy(&mut self, tick: &PeriodicTick) {
        let Some(name) = self
            .stores
            .spells
            .get(tick.spell_id)
            .map(|s| s.script_name.clone())
        else {
            return;
        };
        match name.as_str() {
            // 6946: 5% per tick, target casts 6945
            // on itself triggered by the aura.
            "spell_curse_of_bleakheart" => {
                if self.unit_is_alive(tick.target) && self.spell_rng().irand(0, 99) < 5 {
                    self.cast_spell(
                        tick.target,
                        6945,
                        CastTarget::Unit(tick.target),
                        CastOptions {
                            triggered: true,
                            triggered_by_aura: true,
                            skip_known: true,
                            cast_item: None,
                            custom_base_points: [None; 3],
                            triggered_by_aura_spell: tick.spell_id,
                            triggered_by_spell: 0,
                        },
                    );
                }
            }
            // 7057 Haunting Spirits: 5% per tick to
            // summon via 7067 (moved here from the
            // inline periodic-dummy arm).
            "spell_haunting_spirits"
                if tick.effect_index == 0
                    && self.unit_is_alive(tick.target)
                    && self.spell_rng().irand(0, 99) < 5 =>
            {
                self.cast_spell(
                    tick.target,
                    7067,
                    CastTarget::Unit(tick.target),
                    CastOptions {
                        triggered: true,
                        triggered_by_aura: true,
                        skip_known: true,
                        cast_item: None,
                        custom_base_points: [None; 3],
                        triggered_by_aura_spell: tick.spell_id,
                        triggered_by_spell: 0,
                    },
                );
            }
            "spell_haunting_phantoms"
                if tick.effect_index == 0 && self.unit_is_alive(tick.target) =>
            {
                self.haunting_phantoms_on_periodic_dummy(tick.target, tick.spell_id);
            }
            "spell_golemaggs_trust"
                if tick.effect_index == 0 && self.unit_is_alive(tick.target) =>
            {
                self.golemaggs_trust_on_periodic_dummy(tick.target, tick.caster, tick.spell_id);
            }
            _ => {}
        }
    }

    /// `aura_script_on_periodic_trigger`: runs before the default trigger
    /// cast; an arm may cast a custom spell itself and set `trigger` to
    /// `None` to suppress the default, or replace the spell id. The dispatch
    /// passes the wearer as trigger caster in the generic case
    /// (with the aura caster as original-caster
    /// guid); the Rust periodic-trigger arm resolves
    /// the caster by the wearer-casts attribute
    /// instead — arms receive that resolved caster.
    /// Arms below (curse of idiocy onward) dispatch here.
    pub(crate) fn aura_script_on_periodic_trigger(
        &mut self,
        tick: &PeriodicTick,
        spell: &SpellEntry,
        trigger_caster: ObjectGuid,
        trigger: &mut Option<u32>,
    ) {
        // 1010 Curse of Idiocy: suppress the trigger
        // cast once both stats have lost > 90 (and
        // for aura-triggered self casts).
        if spell.script_name == "spell_warlock_curse_of_idiocy"
            && self.warlock_curse_of_idiocy_on_periodic_trigger(trigger_caster, tick.target)
        {
            *trigger = None;
        }
        // 13810 Frost Trap Aura: caster proc hook
        // (Entrapment roots via the S9a proc
        // pipeline, S9d).
        if spell.script_name == "spell_hunter_frost_trap_aura" {
            self.hunter_frost_trap_aura_on_periodic_trigger(
                tick.caster,
                tick.target,
                tick.spell_id,
            );
        }
        // Darkmoon turret/flamethrower mana upkeep:
        // helper returns None to suppress (and it
        // removes the aura itself when out of mana).
        if spell.script_name == "spell_activate_mg_turret"
            && self
                .activate_mg_turret_on_periodic_trigger(tick.target, tick.spell_id)
                .is_none()
        {
            *trigger = None;
        }
        if spell.script_name == "spell_flamethrower"
            && self
                .flamethrower_on_periodic_trigger(tick.target, tick.spell_id)
                .is_none()
        {
            *trigger = None;
        }
        // Thaddius charge auras: maintain the amp
        // aura stack from nearby same-charge players.
        if spell.script_name == "spell_thaddius_positive_charge_aura" {
            self.thaddius_positive_charge_aura_on_periodic_trigger(tick.target);
        }
        if spell.script_name == "spell_thaddius_negative_charge_aura" {
            self.thaddius_negative_charge_aura_on_periodic_trigger(tick.target);
        }
        // 16191 Mana Tide: dithered custom cast,
        // default trigger suppressed.
        if spell.script_name == "spell_shaman_mana_tide" {
            let trigger_id = spell.effects[tick.effect_index as usize].trigger_spell;
            if self.shaman_mana_tide_on_periodic_trigger(
                tick.target,
                trigger_id,
                tick.amount,
                tick.spell_id,
            ) {
                *trigger = None;
            }
        }
        // 27673 Five Fat Finger Exploding Heart Technique:
        // at 5 stacks + moved the trigger swaps to 27676.
        if spell.script_name == "spell_five_fat_finger_exploding_heart_technique" {
            if let Some(holder) = self.unit_base(tick.target).and_then(|u| {
                u.auras
                    .iter()
                    .find(|h| h.spell_id == tick.spell_id && h.caster == tick.caster)
                    .cloned()
            }) {
                self.five_fat_finger_exploding_heart_technique_on_periodic_trigger(
                    tick.target,
                    &holder,
                    trigger,
                );
            }
        }
    }

    // ===== spell_warrior_sweeping_strikes spells: 12292

    /// `spell_warrior_sweeping_strikes`: not removed on shapeshift.
    /// PROVED-EQUIVALENT (F2/D47): the oracle retention is the
    /// `OnHolderInit` script setting `RemovedOnShapeLost(false)`
    /// (`spell_warrior.cpp:128-138`); that flag only exempts the
    /// generic `IsRemovedOnShapeLost` loop (`SpellAuras.cpp:5421-5431`,
    /// live at 1.12.1 — the `<= 1.6.1` warrior special-case above it
    /// is compiled out). Both sides skip the interrupt-flags strip
    /// for stance forms (oracle `SpellAuras.cpp:2416` on
    /// `SHAPESHIFT_FLAG_STANCE`; Rust on `flags1 & 1`), and a
    /// warrior only ever enters stances — so 12292 is retained on
    /// both sides regardless of its cancel flag. For non-stance
    /// shifts both sides strip exactly the flagged auras, which the
    /// pinned test below locks (retained 12292-class + stripped
    /// shape-cancel control, so the test is not vacuous). No holder
    /// flag, no exemption, no dispatch by design.
    // (F2/D47: proved equivalent — see above. Kept as documentation,
    // no dispatch by design; the oracle seam is `OnHolderInit` but
    // the flag it sets has no reader on the Rust strip path because
    // the loop it gates does not exist here.)
    #[allow(dead_code, clippy::unused_self)]
    fn warrior_sweeping_strikes_on_holder_init(&mut self, holder: &mut AuraHolder) {
        let _ = holder;
    }

    // ===== spell_warrior_blood_fury spells: 23234
    // (holder-level arm in `aura_script_on_before_apply`, next to the bleakheart arm;
    // guest on `apply`, effect 0 present.)
    // "spell_warrior_blood_fury" if apply && holder.effects[0].is_some => {

    // ===== spell_warrior_blood_fury spells: 23234

    /// `spell_warrior_blood_fury`: on remove (!apply) by cancel/expire,
    /// debit 25% of AP via 23230 (`spell_warrior.cpp:141-166`).
    /// ORACLE-DEAD at the 1.12.1 target: the remove path is inside
    /// `#if (SUPPORTED_CLIENT_BUILD > CLIENT_BUILD_1_3_1)
    /// && (<= CLIENT_BUILD_1_8_4)` and compiles out at build 5875.
    /// The apply-path 23230 cast (`SpellEffects.cpp:927`, `#if > 1_8_4`,
    /// active) is already wired in `effect_dummy`.
    /// `SPELL_BLOOD_FURY_DEBUFF = 23230`.
    // NO-DISPATCHER-YET (S19f; oracle-dead at 1.12.1: the remove path
    // compiles out (`CLIENT_BUILD > 1_3_1 && <= 1_8_4`); the live 23230
    // apply-path cast is already wired in `effect_dummy`; kept as
    // documentation, no dispatch by design).
    #[allow(dead_code)]
    fn warrior_blood_fury_on_before_apply(&mut self, victim: ObjectGuid, holder: &AuraHolder) {
        // Effect-0 gate: the holder-level equivalent is effect-0 presence
        // (checked at the arm). Kept as documentation of the dead path.
        let Some(u) = self.unit_base(victim) else {
            return;
        };
        // Reads `UNIT_FIELD_ATTACK_POWER` int field; lane subset
        // uses base + mods like the bloodthirst arm.
        let attack_power = u.base_attack_power + u.attack_power_mods[0] + u.attack_power_mods[1];
        #[allow(clippy::cast_possible_truncation)]
        let debit = (-25.0 * attack_power / 100.0) as i32;
        if debit < 0 {
            self.cast_custom_spell(victim, victim, 23230, [Some(debit), None, None]);
        }
        let _ = holder;
    }

    // ===== spell_shaman_flametongue_proc_dummy spells: 8026, 8028, 8029, 8248, 8253, 10445, 10523, 16343, 16344, 16389 (Flametongue Weapon/Totem Proc)

    // ===== spell_shaman_mana_tide spells: 16191

    /// `spell_shaman_mana_tide`: custom dithered amount instead of
    /// the default trigger; prevents the default cast.
    fn shaman_mana_tide_on_periodic_trigger(
        &mut self,
        target: ObjectGuid,
        trigger_spell_id: u32,
        modifier_amount: i32,
        aura_spell_id: u32,
    ) -> bool {
        // `triggerSpellId = EffectTriggerSpell[effIdx]` read by caller.
        if trigger_spell_id == 0 {
            return false;
        }
        #[allow(clippy::cast_precision_loss)]
        let dithered = mangos_spells::entry::dither(modifier_amount as f32, self.spell_rng());
        self.cast_custom_spell_aura(
            target,
            target,
            trigger_spell_id,
            [Some(dithered), None, None],
            aura_spell_id,
        );
        // Prevent default cast (`spellInfo = nullptr`).
        true
    }

    // ===== spell_rogue_eviscerate spells: 2098, 6760, 6761, 6762, 8623, 8624, 11299, 11300, 31016

    // ===== spell_warlock_curse_of_idiocy spells: 1010

    // OnPeriodicTrigger seam (wired): the dispatch hands the
    // aura's pending spell info by mutable reference so the script can
    // suppress it (cleared to null). Host helper returns true = suppress.
    /// `spell_warlock_curse_of_idiocy`: stops the intellect/spirit drain once each
    /// has lost more than 90.
    fn warlock_curse_of_idiocy_on_periodic_trigger(
        &self,
        caster: ObjectGuid,
        victim: ObjectGuid,
    ) -> bool {
        // Prevent cast by triggered auras
        if caster == victim {
            return true;
        }
        // Stop triggering after each affected stats lost > 90.
        // Stat ids: intellect = 3, spirit = 4.
        let mut intellect_loss: i32 = 0;
        let mut spirit_loss: i32 = 0;
        if let Some(unit) = self.unit_base(victim) {
            for holder in &unit.auras {
                if holder.spell_id != 1010 {
                    continue;
                }
                for effect in holder.effects.iter().flatten() {
                    if effect.aura_type != mangos_spells::defines::aura::MOD_STAT {
                        continue;
                    }
                    match effect.misc_value {
                        3 => intellect_loss += effect.amount,
                        4 => spirit_loss += effect.amount,
                        _ => {}
                    }
                }
            }
        }
        intellect_loss <= -90 && spirit_loss <= -90
    }

    // ===== spell_hunter_wyvern_sting spells: 19386, 24132, 24133
    // `OnAfterApply`: on remove of effect 0, the (player) caster casts the
    // rank-matched sting dot on the aura target: 19386 -> 24131, 24132 -> 24134,
    // 24133 -> 24135. Unknown rank logs and returns.
    // The `!apply` arm below runs at holder level; it additionally gates on
    // effect 0 (single-effect aura: removal of the only effect).
    // `holder_caster` must be captured before holder removal (aura caster),
    // and the caster must be a player (non-player casters return, per
    // `spell_hunter.cpp:26-28`). Recorded deviation S19g: the holder-level
    // seam runs the body once with the eff-0 gate assumed; no per-effect
    // dispatch exists in this lane.
    // (in `aura_script_on_after_apply`; `victim`, `spell_id`, `apply` in scope;
    // thread `holder_caster: ObjectGuid` captured pre-removal into this call):
    // if spell_id == 19386 || spell_id == 24132 || spell_id == 24133 {
    //     if !apply {
    //     }
    /// `spell_hunter_wyvern_sting`.
    fn hunter_wyvern_sting_on_after_apply(
        &mut self,
        victim: ObjectGuid,
        holder_caster: ObjectGuid,
        spell_id: u32,
    ) {
        if !holder_caster.is_player() {
            return;
        }
        let dot = match spell_id {
            19386 => 24131,
            24132 => 24134,
            24133 => 24135,
            _ => return, // logs "Unknown wyvern sting rank"; no log sink here
        };
        self.cast_spell(
            holder_caster,
            dot,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: spell_id,
                triggered_by_spell: 0,
            },
        );
    }

    // ===== spell_hunter_frost_trap_aura spells: 13810
    // `OnPeriodicTrigger`: the trap's caster procs off the entering target
    // (talent `Entrapment` root chance lives in the S9a proc system, S9d).
    // OnPeriodicTrigger seam: runs from the periodic-trigger dispatch.
    // Wired via `aura_script_on_periodic_trigger`.
    /// `spell_hunter_frost_trap_aura`
    /// (`spell_hunter.cpp:122`): the trap's caster
    /// procs off the entering target (talent
    /// `Entrapment` root chance lives in the proc
    /// system, S9a).
    /// `caster` = aura holder caster (may be gone -> return),
    /// `target` = the unit that triggered the trap.
    fn hunter_frost_trap_aura_on_periodic_trigger(
        &mut self,
        caster: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        use crate::procs::{ProcArgs, att_type as proc_att_type};
        use mangos_spells::defines::{proc_ex, proc_flag};
        let Some(_) = self.unit_base(caster) else {
            return;
        };
        let args = ProcArgs {
            target: Some(target),
            attacker_flags: proc_flag::ON_TRAP_ACTIVATION,
            victim_flags: proc_flag::NONE,
            proc_ex: proc_ex::NORMAL_HIT,
            amount: 1,
            original_amount: 1,
            att_type: proc_att_type::BASE,
            proc_spell_id: Some(spell_id),
            triggered_by_aura: true,
            proc_time_ms: self.now_ms,
            applied_mods: &[],
        };
        self.proc_damage_and_spell(caster, args);
    }

    // ===== spell_mage_ignite spells: 11119, 11120, 12846, 12847, 12848
    // `OnProc` on the ignite talent aura. Rank from the triggering talent
    // aura: 11119 -> 4%, 11120 -> 8%, 12846 -> 12%, 12847 -> 16%, 12848 -> 20% of
    // `originalAmount` as ignite dot base points (spell 12654). If the victim
    // already has ignite (12654 eff 0): below 5 stacks and before its last tick,
    // add the new damage to the tick, stack +1 and refresh; at 5 stacks just
    // refresh; past its last tick, remove and reapply fresh. Unknown talent id
    // logs and fails the proc.
    // OnProc seam: runs from the proc handler (`SpellAuraProcResult` protocol).
    // Wired via `aura_script_on_proc`.
    /// `spell_mage_ignite`.
    /// Returns `Some(true)` = `PROC_OK`, `Some(false)` = `PROC_FAILED`,
    /// `None` = no handling (the default-handler case).
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::items_after_statements, clippy::cast_precision_loss)]
    fn mage_ignite_on_proc(
        &mut self,
        owner: ObjectGuid,
        victim: ObjectGuid,
        original_amount: i32,
        triggered_by_aura_spell_id: u32,
        proc_charges_cooldown: u32,
    ) -> bool {
        const IGNITE_DOT: u32 = 12654;
        let _ = proc_charges_cooldown;
        let pct = match triggered_by_aura_spell_id {
            11119 => 0.04,
            11120 => 0.08,
            12846 => 0.12,
            12847 => 0.16,
            12848 => 0.20,
            _ => return false, // logs "non handled spell id"
        };
        let base_points = (pct * original_amount as f32) as i32;
        // Snapshot the victim's current ignite (spell 12654 eff 0): stack
        // count, tick damage (`m_modifier.m_amount`) and tick progress, so the
        // mutation below runs without holding the unit borrow.
        struct IgniteState {
            stack: u32,
            ticks_done: u32,
        }
        let mut current: Option<IgniteState> = None;
        if let Some(unit) = self.unit_base(victim) {
            for holder in &unit.auras {
                if holder.spell_id != IGNITE_DOT {
                    continue;
                }
                let Some(state) = holder.effects[0].as_ref() else {
                    continue;
                };
                current = Some(IgniteState {
                    stack: holder.stack,
                    ticks_done: state.periodic_ticks,
                });
                break;
            }
        }
        if let Some(dot) = current {
            // Stack branch: ticks exhausted ->
            // remove and reapply fresh below; else
            // accumulate tick damage (below 5
            // stacks), ModStackAmount(1), Refresh
            // (duration = max, periodicTick = 0,
            // timer = period; visible stack/duration
            // resend rides the generic aura update).
            let max_ticks = {
                let state = self.unit_base(victim).and_then(|u| {
                    u.auras
                        .iter()
                        .find(|h| h.spell_id == IGNITE_DOT)
                        .and_then(|h| {
                            h.effects[0]
                                .as_ref()
                                .map(|s| (h.max_duration_ms, s.period_ms))
                        })
                });
                match state {
                    Some((max_ms, period)) if max_ms > 0 && period > 0 => (max_ms as u32) / period,
                    _ => 0,
                }
            };
            if dot.ticks_done >= max_ticks && max_ticks != 0 {
                self.remove_auras_due_to_spell(victim, IGNITE_DOT);
            } else {
                if let Some(unit) = self.unit_base_mut(victim) {
                    if let Some(holder) = unit.auras.iter_mut().find(|h| h.spell_id == IGNITE_DOT) {
                        if dot.stack < 5 {
                            if let Some(state) = holder.effects[0].as_mut() {
                                state.amount += base_points;
                                state.periodic_ticks = 0;
                                #[allow(clippy::cast_possible_wrap)]
                                {
                                    state.periodic_timer = state.period_ms as i32;
                                }
                            }
                            holder.stack = dot.stack + 1;
                        } else {
                            holder.stack = 5;
                            if let Some(state) = holder.effects[0].as_mut() {
                                state.periodic_ticks = 0;
                                #[allow(clippy::cast_possible_wrap)]
                                {
                                    state.periodic_timer = state.period_ms as i32;
                                }
                            }
                        }
                        holder.duration_ms = holder.max_duration_ms;
                    }
                }
                return true;
            }
        }
        // No Ignite found: `TriggerProccedSpell(victim, basePoints, 12654,
        // nullptr, triggeredByAura, cooldown)` — custom-base-point triggered
        // cast carrying the talent aura id.
        self.cast_custom_spell_aura(
            owner,
            victim,
            IGNITE_DOT,
            [Some(base_points), None, None],
            triggered_by_aura_spell_id,
        );
        true
    }

    // ===== spell_mage_combustion_proc spells: 11129
    // (`#if SUPPORTED_CLIENT_BUILD > CLIENT_BUILD_1_10_2`): `OnProc` on the
    // invisible combustion counter aura. No victim (aoe like flamestrike with no
    // target hit) -> fail. Counter dispelled/cancelled (no 28682 buff on owner)
    // -> remove the proc aura, fail. Last charge + crit -> remove the 28682 buff,
    // proc OK (charge counting removes the counter). Otherwise recast the 28682
    // buff triggered on self; proc OK only on crit (charge updates on crit hits).
    // OnProc seam (same as ignite above; wired via `aura_script_on_proc`).
    /// `spell_mage_combustion_proc`.
    /// `victim`: `None` when no target was affected. `last_charge`: true
    /// when the aura charges are down to the last one (the future `OnProc`
    /// dispatcher supplies it). Returns `Some(true)` = `PROC_OK`,
    /// `Some(false)` = `PROC_FAILED`, `None` = no handling.
    fn mage_combustion_proc_on_proc(
        &mut self,
        owner: ObjectGuid,
        victim: Option<ObjectGuid>,
        triggered_by_aura_spell_id: u32,
        proc_ex_crit: bool,
        last_charge: bool,
    ) -> bool {
        const COMBUSTION_PROC_AURA: u32 = 11129;
        const COMBUSTION_CRIT_BUFF: u32 = 28682;
        let _ = COMBUSTION_PROC_AURA;
        let Some(_victim) = victim else {
            // does not proc if no target is affected (aoe like flamestrike)
            return false;
        };
        // combustion counter was dispelled or clicked off
        if !self.unit_has_aura_spell(owner, COMBUSTION_CRIT_BUFF) {
            self.remove_auras_due_to_spell(owner, triggered_by_aura_spell_id);
            return false;
        }
        // last charge and crit
        if last_charge && proc_ex_crit {
            self.remove_auras_due_to_spell(owner, COMBUSTION_CRIT_BUFF);
            // remove Combustion auras; charge counting (will be removed)
            return true;
        }
        self.cast_spell(
            owner,
            COMBUSTION_CRIT_BUFF,
            CastTarget::Unit(owner),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: triggered_by_aura_spell_id,
                triggered_by_spell: 0,
            },
        );
        // charge update only at crit hits, no hidden cooldowns
        proc_ex_crit
    }

    // ===== spell_mage_combustion_buff spells: 28682
    // (`#if..._1_10_2`): `OnAfterApply`: when effect 0 is removed by cancel
    // (buff clicked off), the invisible proc aura 11129 is removed from the
    // target, starting the cooldown.
    // (same holder-caster note as wyvern sting; `victim`, `spell_id`, `apply` in
    // scope; remove-mode must be AURA_REMOVE_BY_CANCEL — the dispatcher must
    // thread the remove mode; eff gate is EFFECT_INDEX_0):
    // if spell_id == 28682 && !apply {
    /// `spell_mage_combustion_buff`.
    fn mage_combustion_buff_on_after_apply(&mut self, victim: ObjectGuid) {
        // removing the invisible proc aura starts cooldown
        self.remove_auras_due_to_spell(victim, 11129);
    }

    // ===== spell_cannibalize_aura spells: 20578

    // `spell_cannibalize_aura` (`spell_special.cpp:254`):
    // while alive, if the target's power type equals
    // the aura misc value, hold the cannibalize emote
    // via the `SMSG_EMOTE` broadcast.
    fn cannibalize_aura_on_periodic_tick_end(
        &mut self,
        victim: ObjectGuid,
        misc_value: i32,
        target_alive: bool,
    ) {
        if !target_alive || i32::from(self.unit_power_type(victim)) != misc_value {
            return;
        }
        // `EMOTE_STATE_CANNIBALIZE` (398).
        self.handle_emote_command(victim, 398);
    }

    // ===== spell_shadowmeld spells: 20580

    // `aura_script_on_before_apply`, mirroring the Bleakheart inline arm)

    // ===== spell_stoneform spells: 20594

    // ===== spell_silithyst spells: 29519

    // ===== spell_controlling_steam_tonk spells: 24937

    // ===== spell_activate_mg_turret spells: 25026

    // ===== spell_activate_mg_turret spells: 25026

    // OnPeriodicTrigger seam (runs from the periodic-trigger dispatch,
    // letting the script replace or null the pending spell).
    // Wired via `aura_script_on_periodic_trigger`; the `Option<u32>` return
    // vetoes the triggered spell. `spell_haunting_spirits` precedent covers
    // the periodic-dummy variant only, not this one.
    fn activate_mg_turret_on_periodic_trigger(
        &mut self,
        victim: ObjectGuid,
        aura_spell_id: u32,
    ) -> Option<u32> {
        // MANA_COST_PER_TICK = 10.: while the target holds >= 10 mana,
        // pay 10 (`ModifyPower(POWER_MANA, -10)` + `SendEnergizeSpellLog`)
        // and let the trigger spell fire; else remove the aura and force
        // `spellInfo = nullptr` (return `None` here).
        // (F2/D47: debit-then-log is the oracle order —
        // `ModifyPower` runs before `SendEnergizeSpellLog`
        // (`spell_special.cpp:350-351`). The `-10` wraps
        // to u32 exactly like the oracle's `uint32 Damage`
        // parameter.)
        let mana = self.unit_power(victim, mangos_spells::defines::power::MANA);
        if mana >= 10 {
            self.unit_set_power(victim, mangos_spells::defines::power::MANA, mana - 10);
            self.send_energize_spell_log(
                victim,
                victim,
                aura_spell_id,
                mangos_spells::defines::power::MANA,
                (-10_i32) as u32,
            );
            Some(aura_spell_id)
        } else {
            self.remove_auras_due_to_spell(victim, aura_spell_id);
            None
        }
    }

    // ===== spell_flamethrower spells: 25027

    // ===== spell_flamethrower spells: 25027

    // OnPeriodicTrigger seam: same seam as `spell_activate_mg_turret`
    // (shared `DarkmoonFaireManaConsumptionAuraScript` struct); wired via
    // `aura_script_on_periodic_trigger`, see above.
    fn flamethrower_on_periodic_trigger(
        &mut self,
        victim: ObjectGuid,
        aura_spell_id: u32,
    ) -> Option<u32> {
        // MANA_COST_PER_TICK = 10; identical body to the MG Turret
        // (same debit-then-log order; see the turret arm above).
        let mana = self.unit_power(victim, mangos_spells::defines::power::MANA);
        if mana >= 10 {
            self.unit_set_power(victim, mangos_spells::defines::power::MANA, mana - 10);
            self.send_energize_spell_log(
                victim,
                victim,
                aura_spell_id,
                mangos_spells::defines::power::MANA,
                (-10_i32) as u32,
            );
            Some(aura_spell_id)
        } else {
            self.remove_auras_due_to_spell(victim, aura_spell_id);
            None
        }
    }

    // ---------------------------------------------------------------------------
    // Helpers (`impl Map`, matching the Holy Shock / Bleakheart exemplar style).
    // `OnAfterApply` helpers take the dispatcher's `(victim, spell_id, apply)`:
    // the effect-0 gate is noted per helper; the host calls these
    // at holder level, so the eff-0-only behavior below assumes the eff-0 aura
    // is present (see the per-effect gate note in `unresolved`).
    // ---------------------------------------------------------------------------

    // ===== spell_cannibalize_aura spells: 20578

    /// `spell_cannibalize_aura` (`spell_special.cpp:254`):
    /// gates on effect 0; on removal clears the
    /// cannibalize emote via the `SMSG_EMOTE` broadcast
    /// (`HandleEmoteCommand`, `SharedDefines.h:499`).
    fn cannibalize_aura_on_after_apply(&mut self, victim: ObjectGuid, spell_id: u32, apply: bool) {
        let _ = spell_id;
        if !apply {
            // `EMOTE_STATE_NONE` (30).
            self.handle_emote_command(victim, 30);
        }
    }

    // ===== spell_shadowmeld spells: 20580

    /// `spell_shadowmeld`: gates on apply + effect 0 + player target; casts
    /// the Elusiveness visual 21009 triggered by the aura.
    fn shadowmeld_on_after_apply(&mut self, victim: ObjectGuid, spell_id: u32, apply: bool) {
        if !apply || !victim.is_player() {
            return;
        }
        self.cast_spell(
            victim,
            21009,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: spell_id,
                triggered_by_spell: 0,
            },
        );
    }

    // ===== spell_shadowmeld spells: 20580

    /// `spell_shadowmeld`: gates on removal + effect 0 + player target;
    /// removes the Elusiveness visual 21009.
    fn shadowmeld_on_before_apply(&mut self, victim: ObjectGuid) {
        self.remove_auras_due_to_spell(victim, 21009);
    }

    // ===== spell_stoneform spells: 20594

    /// `spell_stoneform` (`spell_special.cpp:456`): gates on effect 0
    /// (effect 2 on `CLIENT_BUILD_1_6_1` and older) and grants Disease +
    /// Poison dispel immunity for the aura's lifetime.
    /// S19g follow-up JEF-290: per-spell dispel immunity
    /// (`ApplySpellDispelImmunity`) has no Rust unit state.
    // UNMODELED body (S19f; JEF-290: per-spell dispel immunity
    // (`ApplySpellDispelImmunity`) has no Rust unit state; filing candidate,
    // see doc above).
    #[allow(clippy::unused_self)]
    fn stoneform_on_after_apply(&mut self, victim: ObjectGuid, spell_id: u32, apply: bool) {
        let _ = (victim, spell_id, apply);
    }

    // ===== spell_silithyst spells: 29519

    /// `spell_silithyst`: gates on effect 1 + player target in zone 1377
    /// (Silithus); on apply casts the team buff (29894 Alliance / 29895
    /// Horde), on removal drops it, and on cancel/death/dispel removal
    /// notifies the zone script. Body lives in `outdoor_pvp_si`
    /// (`si_silithyst_aura`); the effect-index gate is dropped
    /// (GO-hello precedent: spell-id presence only, recorded).
    fn silithyst_on_after_apply(
        &mut self,
        victim: ObjectGuid,
        spell_id: u32,
        apply: bool,
        remove_mode: AuraRemoveMode,
    ) {
        self.si_silithyst_aura(victim, spell_id, apply, remove_mode);
    }

    // ===== spell_controlling_steam_tonk spells: 24937

    /// `spell_controlling_steam_tonk`: gates on removal + effect 0 with a
    /// player caster; casts Damaged Tonk 27771 on the tonk, 3s Stun 9179
    /// on the player, removes Unroot 24935, then resets the Tonk Control
    /// Console (GO 180524: ready state, loot state, clear in-use flag;
    /// S12 GO entity, D37(3)).
    fn controlling_steam_tonk_on_after_apply(
        &mut self,
        victim: ObjectGuid,
        spell_id: u32,
        apply: bool,
    ) {
        const GO_TONK_CONTROL_CONSOLE: u32 = 180_524;
        const GO_FLAG_IN_USE: u32 = 0x01;
        // `INTERACTION_DISTANCE` (`ObjectDefines.h:24`).
        const INTERACTION_DISTANCE: f32 = 5.0;
        if apply {
            return;
        }
        let Some(holder) = self
            .unit_base(victim)
            .and_then(|u| u.auras.iter().find(|h| h.spell_id == spell_id))
            .cloned()
        else {
            // Holder already gone on the remove path: fall back to the
            // casts that do not need holder state.
            self.cast_spell(
                victim,
                27771,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: true,
                    triggered_by_aura: true,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: spell_id,
                    triggered_by_spell: 0,
                },
            );
            return;
        };
        let caster = holder.caster;
        self.cast_spell(
            victim,
            27771,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: spell_id,
                triggered_by_spell: 0,
            },
        );
        if caster.is_player() {
            self.cast_spell(
                caster,
                9179,
                CastTarget::Unit(caster),
                CastOptions {
                    triggered: true,
                    triggered_by_aura: true,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: spell_id,
                    triggered_by_spell: 0,
                },
            );
            self.remove_auras_due_to_spell(caster, 24935);
        }
        // Tonk Control Console reset (`spell_special.cpp:399-404`,
        // S12 GO entity): the nearest console (180524) within
        // `INTERACTION_DISTANCE` of the player goes `READY`, loot
        // `READY`, in-use flag cleared. Out of range leaves it. The
        // whole arm (casts included) is player-caster only, as in
        // the oracle early return.
        if caster.is_player()
            && let Some(console) = self.nearest_gameobject_with_entry(
                caster,
                GO_TONK_CONTROL_CONSOLE,
                INTERACTION_DISTANCE,
            )
        {
            let _ = self.object_set_field(
                console,
                u32::from(offsets::GAMEOBJECT_STATE),
                mangos_entities::gameobject::GO_STATE_READY,
            );
            self.go_runtime.entry(console).or_default().loot_state =
                crate::gameobjects::GO_LOOT_READY;
            self.object_remove_flag(
                console,
                u32::from(offsets::GAMEOBJECT_FLAGS),
                GO_FLAG_IN_USE,
            );
        }
    }

    // ===== spell_heavy_armor_kit spells: 2833
    // (drop into the `match spell.script_name.as_str` in `spell_script_on_check_cast`)

    // ===== spell_gdr_periodic spells: 13493
    // (Aura value-calculate + periodic-calculate-amount + after-apply)
    /// `spell_gdr_periodic`: discards the computed value and rolls 100-500.
    /// Wired in the apply path (`spells/aura.rs`, after the Done snapshot,
    /// matching the `aura` constructor order).
    pub(crate) fn gdr_periodic_damage_on_aura_value_calculate(&mut self) -> i32 {
        self.spell_rng().irand(100, 500)
    }

    // ===== spell_gdr_periodic spells: 13493

    /// `spell_gdr_periodic`: zeroes `amount` unless the victim's current
    /// channeled spell is still the GDR channel (13278 — read from the
    /// lane's channel table by the caller), and accumulates `dmg += amount`
    /// into the holder's script state either way. `Self::`-qualified (no
    /// `self` borrow) so the periodic-tick drain can call it while holding
    /// the holder borrow. Wired in `process_periodic_ticks`.
    pub(crate) fn gdr_periodic_damage_on_periodic_calculate_amount(
        state: &mut AuraScriptState,
        channeling_gdr: bool,
        amount: &mut i32,
    ) {
        if !channeling_gdr {
            *amount = 0;
        }
        state.gdr_accum += *amount;
    }

    // ===== spell_gdr_periodic spells: 13493

    /// `spell_gdr_periodic`: on expire with accumulated damage, the victim
    /// re-targets its current target (guid + map lookup, via the lane's
    /// `UNIT_FIELD_TARGET` field) and casts the GDR damage hit 13279 with
    /// the accumulated `dmg` as custom bp0.
    /// Wired in `aura_script_on_after_apply` (remove path
    /// carries the extracted holder's script state, since the
    /// holder is already gone from the unit there).
    fn gdr_periodic_damage_on_after_apply(
        &mut self,
        victim: ObjectGuid,
        aura_spell_id: u32,
        expired: bool,
        accumulated: i32,
    ) {
        if !expired || accumulated <= 0 {
            return;
        }
        // `values` takes `&mut`; the guid read below is
        // read-only use of that borrow.
        let Some(target) = self
            .unit_base_mut(victim)
            .map(|u| u.values().get_guid(offsets::UNIT_FIELD_TARGET))
            .filter(|t| !t.is_empty())
        else {
            return;
        };
        if self.unit_base(target).is_none() {
            return;
        }
        self.cast_custom_spell_aura(
            victim,
            target,
            13279, // SPELL_GDR_DAMAGE_HIT
            [Some(accumulated), None, None],
            aura_spell_id,
        );
    }

    // ===== spell_discombobulate spells: 4060 (Discombobulator Ray)
    // (the lane `aura_script_on_after_apply(victim, spell_id, apply)` has no arms
    // yet — first user; add `if spell_id == 4060 { self.discombobulate_on_after_apply(victim, apply); }`)
    /// `spell_discombobulate` (`spell_item.cpp:626`):
    /// on apply (effect 0) removes mount auras.
    fn discombobulate_on_after_apply(&mut self, victim: ObjectGuid, apply: bool) {
        if !apply {
            return;
        }
        // Additionally gates on effect 0; the lane seam is holder-level, so
        // the per-effect gate cannot be evaluated here (recorded).
        self.remove_spells_causing_aura(victim, mangos_spells::defines::aura::MOUNTED);
    }

    // ===== spell_ashbringer spells: 28282
    // (same `aura_script_on_after_apply` site: `if spell_id == 28282 { ... }`)
    // ROUTED (F2/D47 → JEF-290 follow-up: player-reputation lane).
    // The oracle body (`spell_item.cpp:646-677`) is entirely
    // reputation/faction state with no lane API on this side:
    // `ReputationMgr::ApplyForceReaction(56, FRIENDLY, apply)` needs
    // forced-reaction storage on the player (the `deferred.reputation`
    // rows are standing-only, written map-side by nothing and read
    // only for at-war checks in `target_select.rs`), `SendForceReactions`
    // needs an `SMSG_SET_FORCED_REACTIONS` send, and `StopAttackFaction(56)`
    // needs combat/attack state plus the `GetReactionTo` readers (the
    // non-reputation arms of which are unmodeled). The map-side
    // reaction gate (`vendor.rs`) already records the same gap:
    // no `m_forcedReactions` / `ApplyForceReaction` counterpart.
    // The effect-0 + player-target gates are inside the routed body
    // (they gate the whole arm, not a partial implementation).
    // No owning slice: F3-F7 own script/quest, pet, world-actor,
    // data-loading, and rig lanes — none owns player reputation.
    // Route, do not stub.
    #[allow(clippy::unused_self)]
    fn ashbringer_on_after_apply(&mut self, victim: ObjectGuid, apply: bool) {
        let _ = (victim, apply);
    }

    // ===== spell_nefarian_corrupted_totems spells: 23424 -> {23419, 23420, 23422, 23423}

    // ===== spell_nefarian_shadow_flame_passive spells: 22992 -> 22986
    // When Nefarian lands at the start of Phase 2 he uses an AoE
    // Shadowflame: ~1000 initial shadow damage plus a deadly DoT unless an
    // Onyxia Scale Cloak is equipped. Hiding behind Nefarian's throne
    // avoids the hit (geometry, handled by LoS, not here).

    // ===== spell_nefarian_class_call_warlock spells: 23427 -> 23426 x2
    // Each Warlock summons 2 hostile Corrupted Infernals that stun and
    // damage nearby players.

    // ===== spell_nefarian_class_call_rogue spells: 23414 (teleport)
    // Paralyze + teleport the player to a random position near Nefarian.

    // ===== spell_nefarian_class_call_mage spells: 23410 (aura, 5s ticker)
    // Wild Magic: the aura ticks every 5s and forces a random raid member
    // polymorph (tick-end dispatch above).

    // ===== spell_nefarian_polymorph spells: 23603 (aura, transform display)

    // ===== spell_nefarian_polymorph spells: 23603 (aura, transform display)

    /// `spell_nefarian_polymorph` (`boss_nefarian.cpp:715`):
    /// on apply only (: effect 1; the holder-level seam
    /// carries no effect index, so this runs once per
    /// application); random transform display
    /// 1060/4473/7898 plus scale 1.0.
    fn nefarian_polymorph_on_after_apply(&mut self, victim: ObjectGuid) {
        // urand(0, 2) display table.
        let table = [1060_u32, 4473, 7898];
        let display_id = table[self.spell_rng().irand(0, 2) as usize];
        if display_id != 0 {
            self.unit_set_display_id(victim, display_id);
            self.object_set_float_value(
                victim,
                u32::from(mangos_protocol::update_field_table::offsets::OBJECT_FIELD_SCALE_X),
                1.0,
            );
        }
    }

    // ===== spell_nefarian_class_call_mage spells: 23410 (aura, 5s ticker)

    // OnPeriodicTickEnd seam (post-tick path).
    // Wired via `aura_script_on_periodic_tick_end` with the aura
    // bearer and holder.
    /// `spell_nefarian_class_call_mage`: every 5s the bearer (a living
    /// player mage without 23603) forces a random eligible raid member
    /// to be polymorphed via a non-triggered 23603 cast.
    fn nefarian_class_call_mage_on_periodic_tick_end(
        &mut self,
        victim: ObjectGuid,
        holder: &AuraHolder,
    ) {
        let _ = holder;
        if !victim.is_player() || !self.unit_is_alive(victim) {
            return;
        }
        if self.unit_has_aura(victim, 23_603) {
            return;
        }
        let candidates: Vec<ObjectGuid> = self.players.keys().copied().collect();
        let mut possible: Vec<ObjectGuid> = Vec::new();
        for guid in candidates {
            if !self.unit_is_alive(guid) || self.unit_has_aura(guid, 23_603) {
                continue;
            }
            // IsWithinDist of the mage, 60.0yd 3d
            //; IsInWorld has no Rust
            // equivalent (a tracked position implies presence).
            // NOTE: the self-skip is commented out
            // , so the bearer stays eligible.
            let in_range = match (self.unit_position(victim), self.unit_position(guid)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    let dz = a.z - b.z;
                    (dx * dx + dy * dy + dz * dz).sqrt() < 60.0
                }
                _ => false,
            };
            if in_range {
                possible.push(guid);
            }
        }
        if possible.is_empty() {
            return;
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_possible_wrap
        )]
        let idx = self.spell_rng().irand(0, possible.len() as i32 - 1) as usize;
        let target = possible[idx];
        // Interrupt the victim's non-melee spells.
        self.interrupt_non_melee_spells(victim, false, 0);
        // Casts 23603 non-triggered; the
        // known-spell gate applies (skip_known unset).
        self.cast_spell(
            victim,
            23_603,
            CastTarget::Unit(target),
            CastOptions::default(),
        );
    }

    // ===== spell_thaddius_positive_charge spells: 28062 (nil damage if target has 28059)

    // ===== spell_thaddius_negative_charge spells: 28085 (nil damage if target has 28084)

    // ===== spell_thaddius_magnetic_pull spells: 28337 (knockback, skip effect)

    // ===== spell_thaddius_positive_charge_aura spells: 28059 apply, 29659 amp

    // ===== spell_thaddius_negative_charge_aura spells: 28084 apply, 29660 amp

    // ===== spell_thaddius_positive_charge_aura spells: 28059 apply, 29659 amp

    /// `spell_thaddius_positive_charge_aura`: on remove only (: effect 0;
    /// the holder-level seam carries no effect index, so this runs once
    /// per removal); drop the 29659 amplify aura.
    fn thaddius_positive_charge_aura_on_after_apply(&mut self, victim: ObjectGuid) {
        if self.unit_has_aura(victim, 29_659) {
            self.remove_auras_due_to_spell(victim, 29_659);
        }
    }

    // ===== spell_thaddius_negative_charge_aura spells: 28084 apply, 29660 amp

    /// `spell_thaddius_negative_charge_aura`: on remove only (: effect 0,
    /// same seam note as above); drop the 29660 amplify aura.
    fn thaddius_negative_charge_aura_on_after_apply(&mut self, victim: ObjectGuid) {
        if self.unit_has_aura(victim, 29_660) {
            self.remove_auras_due_to_spell(victim, 29_660);
        }
    }

    // ===== spell_thaddius_positive_charge_aura spells: 28059 apply, 29659 amp

    // OnPeriodicTrigger seam (periodic-trigger dispatch path).
    // Wired via `aura_script_on_periodic_trigger` with the aura bearer.
    /// `spell_thaddius_positive_charge_aura`: Naxxramas only; count other
    /// living players within 13.0yd (2d) bearing 28059. If any, ensure
    /// the 29659 amp aura and set its stack to the count; else remove
    /// the amp aura.
    fn thaddius_positive_charge_aura_on_periodic_trigger(&mut self, victim: ObjectGuid) {
        // MAP_NAXXRAMAS = 533.
        if self.map_id != 533 {
            return;
        }
        let others: Vec<ObjectGuid> = self.players.keys().copied().collect();
        let mut num_stacks = 0_u32;
        for guid in others {
            if guid == victim || !self.unit_is_alive(guid) {
                continue;
            }
            if !self.unit_has_aura(guid, 28_059) {
                continue;
            }
            // 2d distance is good enough (comment).
            let in_range = match (self.unit_position(victim), self.unit_position(guid)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    dx * dx + dy * dy < 13.0 * 13.0
                }
                _ => false,
            };
            if in_range {
                num_stacks += 1;
            }
        }
        if num_stacks > 0 {
            // Unit::AddAura: bearer casts the amp on itself.
            if !self.unit_has_aura(victim, 29_659)
                && let Some(amp) = self.stores.spells.get(29_659).cloned()
            {
                self.apply_spell_aura(
                    victim, &amp, victim, None, [None; 3], false, false, [false; 3],
                );
            }
            if let Some(unit) = self.unit_base_mut(victim)
                && let Some(h) = unit.auras.iter_mut().find(|h| h.spell_id == 29_659)
            {
                // Aura::SetStackAmount(numStacks).
                h.stack = num_stacks;
            }
        } else {
            self.remove_auras_due_to_spell(victim, 29_659);
        }
    }

    // ===== spell_thaddius_negative_charge_aura spells: 28084 apply, 29660 amp

    // OnPeriodicTrigger seam, same as above (wired via
    // `aura_script_on_periodic_trigger`).
    /// `spell_thaddius_negative_charge_aura`: counterpart of the positive charge
    /// with 28084 bearers and the 29660 amp aura.
    fn thaddius_negative_charge_aura_on_periodic_trigger(&mut self, victim: ObjectGuid) {
        // MAP_NAXXRAMAS = 533.
        if self.map_id != 533 {
            return;
        }
        let others: Vec<ObjectGuid> = self.players.keys().copied().collect();
        let mut num_stacks = 0_u32;
        for guid in others {
            if guid == victim || !self.unit_is_alive(guid) {
                continue;
            }
            if !self.unit_has_aura(guid, 28_084) {
                continue;
            }
            let in_range = match (self.unit_position(victim), self.unit_position(guid)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    dx * dx + dy * dy < 13.0 * 13.0
                }
                _ => false,
            };
            if in_range {
                num_stacks += 1;
            }
        }
        if num_stacks > 0 {
            if !self.unit_has_aura(victim, 29_660)
                && let Some(amp) = self.stores.spells.get(29_660).cloned()
            {
                self.apply_spell_aura(
                    victim, &amp, victim, None, [None; 3], false, false, [false; 3],
                );
            }
            if let Some(unit) = self.unit_base_mut(victim)
                && let Some(h) = unit.auras.iter_mut().find(|h| h.spell_id == 29_660)
            {
                h.stack = num_stacks;
            }
        } else {
            self.remove_auras_due_to_spell(victim, 29_660);
        }
    }

    // ===== spell_grobbulus_mutating_injection spells: 28169 remove -> 28206 + 28240
    // (calls this per effect aura; the seam iterates present
    // effects, so this runs once per present effect,.)

    // ===== spell_grobbulus_cloud_poison spells: 28241 (radius from 28158 holder)
    // OnSetTargetMap seam (Spell targeting radius path,
    //). Wired via `spell_script_on_set_target_map`
    // with the caster, the spell entry, the effect index and the
    // inout radius.

    // ===== spell_grobbulus_mutagen_explosion spells: 28206(x1.5 expired / /1.5 dispelled)

    // ===== spell_grobbulus_mutating_injection spells: 28169 remove -> 28206 + 28240

    /// `spell_grobbulus_mutating_injection`: remove path only. The bearer
    /// casts Poison Cloud 28240 on itself, triggered by the injection
    /// aura; the caster casts Mutagen Explosion 28206 on the bearer
    /// (the explosion arm is wired in the effect dispatch).
    fn grobbulus_mutating_injection_on_before_apply(
        &mut self,
        victim: ObjectGuid,
        holder: &mut AuraHolder,
        mode: AuraRemoveMode,
    ) {
        let spell_id = holder.spell_id;
        let caster = holder.caster;
        // Mutagen Explosion from the aura caster;
        // the dispelled cast carries no aura
        // context (the explosion script reads it
        // as its damage-scale gate).
        if self.unit_base(caster).is_some() {
            let by_dispel = mode == AuraRemoveMode::Dispel;
            self.cast_spell(
                caster,
                28_206,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: true,
                    triggered_by_aura: !by_dispel,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: if by_dispel { 0 } else { spell_id },
                    triggered_by_spell: if by_dispel { 0 } else { spell_id },
                },
            );
        }
        // Poison Cloud on the bearer, triggered by the aura.
        self.cast_spell(
            victim,
            28_240,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: spell_id,
                triggered_by_spell: 0,
            },
        );
    }

    // ===== spell_chains_of_kelthuzad spells: 28410

    /// `spell_chains_of_kelthuzad`: effect 0 only; player
    /// victims only; on apply, charmed players may receive
    /// positive spells.
    fn chains_of_kelthuzad_on_after_apply(
        &mut self,
        victim: ObjectGuid,
        spell_id: u32,
        apply: bool,
    ) {
        // Effect-0 return: the holder-level equivalent is effect-0 presence
        // on the holder (checked here through the unit, since the seam
        // passes no holder).
        let has_eff0 = self.unit_base(victim).is_some_and(|u| {
            u.auras
                .iter()
                .any(|h| h.spell_id == spell_id && h.effects[0].is_some())
        });
        if !has_eff0 {
            return;
        }
        // Non-player victims skip.
        if !victim.is_player() {
            return;
        }
        if apply {
            // Enable positive spells for charmed players (allows healing/buffing while charmed).
            // Recorded deviation, S16 (D48, `boss_kelthuzad.cpp:1056`):
            // `m_AI->enablePositiveSpells` is vacuous in Rust (no charm-AI
            // bot runtime consumes the flag); the victim skip above is the
            // supported behavior.
            let _ = victim;
        }
    }

    // ===== spell_gargoyle_stoneform spells: 29153

    // ===== spell_gargoyle_stoneform spells: 29153

    /// `spell_gargoyle_stoneform`: on apply the gargoyle
    /// takes the sniff stand state and becomes unselectable; on
    /// remove both revert. Idempotent, so the dispatcher's per-
    /// effect loop needs no eff gate.
    fn gargoyle_stoneform_on_before_apply(&mut self, victim: ObjectGuid, apply: bool) {
        // Using stand state 9 in sniff.
        const STONEFORM_STAND_STATE: u8 = 9;
        const STAND_STATE_STAND: u8 = 0;
        const UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
        let Some(unit) = self.unit_base_mut(victim) else {
            return;
        };
        if apply {
            unit.values()
                .set_byte(offsets::UNIT_FIELD_BYTES_1, 0, STONEFORM_STAND_STATE);
            let flags = unit.values().get_u32(offsets::UNIT_FIELD_FLAGS);
            unit.values()
                .set_u32(offsets::UNIT_FIELD_FLAGS, flags | UNIT_FLAG_NOT_SELECTABLE);
        } else {
            unit.values()
                .set_byte(offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
            let flags = unit.values().get_u32(offsets::UNIT_FIELD_FLAGS);
            unit.values()
                .set_u32(offsets::UNIT_FIELD_FLAGS, flags & !UNIT_FLAG_NOT_SELECTABLE);
        }
    }

    // ===== spell_unrelenting_rider_shadow_bolt_volley spells: 27831

    // ===== spell_five_fat_finger_exploding_heart_technique spells: 27673 (triggers 27676)

    /// `spell_five_fat_finger_exploding_heart_technique`: snapshots the
    /// victim's apply-time position into the holder's script state. Wired at
    /// holder creation in the apply path (`spells/aura.rs`, `create_aura`).
    pub(crate) fn five_fat_finger_exploding_heart_technique_on_aura_init(
        &mut self,
        victim: ObjectGuid,
        holder: &mut AuraHolder,
    ) {
        if let Some(pos) = self.unit_position(victim) {
            holder.script_state.origin = Some((pos.x, pos.y, pos.z));
        }
    }

    // ===== spell_five_fat_finger_exploding_heart_technique spells: 27673 (triggers 27676)

    /// `spell_five_fat_finger_exploding_heart_technique`: below 5 stacks
    /// nothing happens; at 5 stacks, if the victim moved >=
    /// 5.0 yards from the apply position ("5 steps 5 yards?"),
    /// the periodic trigger becomes 27676 (Exploding Heart).
    /// Wired in `aura_script_on_periodic_trigger`; the lookup
    /// there supplies the holder (stack + origin snapshot).
    fn five_fat_finger_exploding_heart_technique_on_periodic_trigger(
        &mut self,
        victim: ObjectGuid,
        holder: &AuraHolder,
        trigger: &mut Option<u32>,
    ) {
        if holder.stack < 5 {
            return;
        }
        if self.five_fat_finger_moved(victim, holder) {
            *trigger = Some(27676); // Exploding Heart
        }
    }

    // ===== spell_five_fat_finger_exploding_heart_technique spells: 27673 (triggers 27676)

    /// `spell_five_fat_finger_exploding_heart_technique`: same gate as the
    /// trigger hook; at 5 stacks and >= 5.0 yards moved the victim's own
    /// aura (27673) is removed. Wired in
    /// `aura_script_on_periodic_tick_end`.
    fn five_fat_finger_exploding_heart_technique_on_periodic_tick_end(
        &mut self,
        victim: ObjectGuid,
        aura_spell_id: u32,
        holder: &AuraHolder,
    ) {
        if holder.stack < 5 {
            return;
        }
        if self.five_fat_finger_moved(victim, holder) {
            self.remove_auras_due_to_spell(victim, aura_spell_id);
        }
    }

    /// Shared five-finger moved gate: distance is 3D; no origin snapshot
    /// (reloaded holders start fresh) means not moved.
    fn five_fat_finger_moved(&self, victim: ObjectGuid, holder: &AuraHolder) -> bool {
        let (Some((ox, oy, oz)), Some(pos)) =
            (holder.script_state.origin, self.unit_position(victim))
        else {
            return false;
        };
        let dx = pos.x - ox;
        let dy = pos.y - oy;
        let dz = pos.z - oz;
        dx * dx + dy * dy + dz * dz >= 5.0 * 5.0
    }

    // ===== spell_death_from_below_cannon_fire spells: <id not stated comments>

    // ===== spell_haunting_phantoms spells: 16336

    /// `spell_haunting_phantoms`: 5% chance every tick to summon a phantom on the victim, triggered:
    /// 16334 (Spiteful Phantom) or 16335 (Wrath Phantom) by coin flip.
    fn haunting_phantoms_on_periodic_dummy(&mut self, victim: ObjectGuid, aura_spell: u32) {
        if self.spell_rng().irand(0, 99) >= 5 {
            return;
        }
        let summon = if self.spell_rng().irand(0, 1) == 1 {
            16_334
        } else {
            16_335
        };
        self.cast_spell(
            victim,
            summon,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: aura_spell,
                triggered_by_spell: 0,
            },
        );
    }

    // ===== spell_golemaggs_trust spells: 20556 (casts 20553)

    /// `spell_golemaggs_trust`: while the caster (Golemagg) is alive and in combat, every Core Rager
    /// (entry 11672) within 30.0 yards gets the
    /// Golemagg's Trust buff 20553, triggered by this aura — increased damage
    /// and 50% increased attack speed when tanked too close to Golemagg.
    fn golemaggs_trust_on_periodic_dummy(
        &mut self,
        _victim: ObjectGuid,
        caster: ObjectGuid,
        aura_spell: u32,
    ) {
        if !self.unit_is_alive(caster) || !self.ai_in_combat(caster) {
            return;
        }
        // `GetCreatureListWithEntryInGrid(11672, 30.0)`: every living Core
        // Rager near the caster gets the Trust buff, triggered by this aura.
        let Some(center) = self.unit_position(caster) else {
            return;
        };
        let mut ragers = self.units_around(caster, center, 30.0, true);
        ragers.extend(self.units_around(caster, center, 30.0, false));
        ragers.retain(|g| {
            !g.is_player() && self.creatures.get(g).is_some_and(|c| c.info.entry == 11672)
        });
        for rager in ragers {
            self.cast_spell(
                caster,
                20553,
                CastTarget::Unit(rager),
                CastOptions {
                    triggered: true,
                    triggered_by_aura: true,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: aura_spell,
                    triggered_by_spell: 0,
                },
            );
        }
    }
}

/// Holder script-state regressions (JEF-23): the keeps one
/// `AuraScript` object per holder, so GDR accumulates `dmg` and the
/// five-finger technique snapshots the apply position. These tests
/// pin the new storage and its seam wiring without touching the
/// periodic-damage attribution the slices before this one built.
///
/// Stand-in ids 13493/13279/27673/27676 with the script names;
/// no DB rows.
#[cfg(test)]
mod holder_script_state_tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use mangos_db::character_load::{CharacterLoad, CharacterRow};
    use mangos_entities::player::{MaterializeInputs, Player, RestRates};
    use mangos_guid::ObjectGuid;
    use mangos_spells::defines::{aura as aura_type, effect};
    use mangos_spells::entry::{SpellEffectData, SpellEntry};
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
    };
    use mangos_world_data::spawn_support::RespawnTimes;

    use crate::WorldRng;
    use crate::map::{Map, MapConfig};
    use crate::spells::ActiveCast;
    use crate::stores::WorldStores;

    use super::*;

    const GDR_PERIODIC: u32 = 13493;
    const GDR_HIT: u32 = 13279;
    const GDR_CHANNEL: u32 = 13278;
    const FIVE_FINGER: u32 = 27673;
    const EXPLODING_HEART: u32 = 27676;
    const DEFAULT_TRIGGER: u32 = 999;

    fn test_infos() -> PlayerInfos {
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
                name: format!("Holder{guid}"),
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

    fn materialize(guid: u32, infos: &PlayerInfos) -> Player {
        let inputs = MaterializeInputs {
            infos,
            race: None,
            power_type: 1,
            display_scale: 1.0,
            model: None,
            saved_map_known: true,
            saved_map_is_instance: false,
            max_money: mangos_entities::player::MAX_MONEY_AMOUNT,
            now_unix: 1_800_000_000,
            rest_rates: RestRates::default(),
            skills: None,
            item_prototypes: None,
            quest_templates: None,
            taxi: None,
        };
        Player::materialize(test_load(guid), &inputs).expect("materialize")
    }

    fn aura_effect(aura: u32, base_points: i32, amplitude: u32) -> SpellEffectData {
        SpellEffectData {
            effect: effect::APPLY_AURA,
            apply_aura_name: aura,
            implicit_target_a: 1,
            base_points,
            amplitude,
            ..Default::default()
        }
    }

    fn holder_stores() -> WorldStores {
        let mut stores = WorldStores::empty();
        // GDR periodic stand-in: the rolled base amount is
        // overwritten per test, the 1s period drives ticks via
        // `update_auras`.
        stores.spells.spells.insert(
            GDR_PERIODIC,
            SpellEntry {
                id: GDR_PERIODIC,
                script_name: "spell_gdr_periodic".to_string(),
                duration_index: 1,
                base_level: 1,
                effects: [
                    aura_effect(aura_type::PERIODIC_DAMAGE, 200, 1000),
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
        // GDR hit stand-in: an aura whose presence (and amount)
        // proves the expire payout cast fired on the target.
        // Implicit target 25 (unit victim, like the judgement
        // stand-ins): the payout casts cross-unit, and target 1
        // (self) would fail `check_target`.
        let mut hit_effect = aura_effect(aura_type::MOD_STAT, 7, 0);
        hit_effect.implicit_target_a = 25;
        stores.spells.spells.insert(
            GDR_HIT,
            SpellEntry {
                id: GDR_HIT,
                base_level: 1,
                effects: [
                    hit_effect,
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
        // Five-finger stand-in: periodic trigger with a default
        // trigger the arm swaps to Exploding Heart.
        let mut five_finger_trigger = aura_effect(aura_type::PERIODIC_TRIGGER_SPELL, 0, 5000);
        five_finger_trigger.trigger_spell = DEFAULT_TRIGGER;
        stores.spells.spells.insert(
            FIVE_FINGER,
            SpellEntry {
                id: FIVE_FINGER,
                script_name: "spell_five_fat_finger_exploding_heart_technique".to_string(),
                base_level: 1,
                effects: [
                    five_finger_trigger,
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
        // GDR periodic stand-in duration (JEF-497a: a zero-duration
        // non-passive aura is swept on its next update, so the
        // accumulation fixture needs a real positive row).
        stores.spells.tables.durations.insert(
            1,
            mangos_spells::entry::DurationEntry {
                duration: 10000,
                duration_per_level: 0,
                max_duration: 10000,
            },
        );
        stores
    }

    fn two_player_map() -> (Map, ObjectGuid, ObjectGuid) {
        let infos = test_infos();
        let stores = Arc::new(holder_stores());
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::clone(&stores),
            WorldRng::from_seed(11),
        );
        let victim_player = materialize(7, &infos);
        let victim = victim_player.unit.guid();
        let target_player = materialize(8, &infos);
        let target = target_player.unit.guid();
        let respawns = RespawnTimes::default();
        map.add_player(victim_player, &respawns, 1_800_000_000, 0);
        map.add_player(target_player, &respawns, 1_800_000_000, 0);
        let _ = map.drain_events();
        (map, victim, target)
    }

    fn apply(map: &mut Map, caster: ObjectGuid, spell_id: u32, victim: ObjectGuid) {
        let spell = map
            .stores
            .spells
            .get(spell_id)
            .cloned()
            .expect("stand-in spell");
        map.apply_spell_aura(
            caster, &spell, victim, None, [None; 3], false, false, [false; 3],
        );
        let _ = map.drain_events();
    }

    fn holder_amount(map: &Map, guid: ObjectGuid, spell_id: u32) -> Option<i32> {
        map.aura_holders(guid)
            .iter()
            .find(|h| h.spell_id == spell_id)
            .and_then(|h| h.effects[0].as_ref().map(|e| e.amount))
    }

    fn set_holder_amount(map: &mut Map, guid: ObjectGuid, spell_id: u32, amount: i32) {
        let Some(unit) = map.unit_base_mut(guid) else {
            panic!("unit gone");
        };
        let Some(holder) = unit.auras.iter_mut().find(|h| h.spell_id == spell_id) else {
            panic!("holder gone");
        };
        if let Some(effect) = holder.effects[0].as_mut() {
            effect.amount = amount;
            effect.periodic_timer = 0;
        } else {
            panic!("effect gone");
        }
    }

    fn channeling_cast(victim: ObjectGuid) -> ActiveCast {
        ActiveCast {
            spell_id: GDR_CHANNEL,
            target: CastTarget::Unit(victim),
            remaining_ms: 5000,
            total_ms: 5000,
            triggered: false,
            triggered_by_aura: false,
            delay_count: 0,
            channeled: true,
            channeling: true,
            channel_cost_ms: 1000,
            applied_mods: Vec::new(),
            proc_attacker_flags: 0,
            proc_victim_flags: 0,
            can_trigger_procs: false,
            from_proc: false,
            cast_item: None,
            custom_base_points: [None; 3],
            triggered_by_aura_spell: 0,
            triggered_by_spell: 0,
            script_effect_pick: None,
            position: Position::new(-8948.0, -130.0, 83.5, 0.0),
            original_caster: None,
        }
    }

    #[test]
    fn gdr_value_calculate_rolls_within_fork_band() {
        let (mut map, _, _) = two_player_map();
        for _ in 0..20 {
            let rolled = map.gdr_periodic_damage_on_aura_value_calculate();
            assert!(
                (100..=500).contains(&rolled),
                "GDR roll {rolled} outside roll range 100-500"
            );
        }
    }

    #[test]
    fn gdr_tick_accumulates_while_channeling_and_zeroes_otherwise() {
        let (mut map, victim, _) = two_player_map();
        apply(&mut map, victim, GDR_PERIODIC, victim);
        set_holder_amount(&mut map, victim, GDR_PERIODIC, 50);
        // Channeling the GDR channel: the tick amount survives
        // and accumulates into holder state.
        map.casts.insert(victim, channeling_cast(victim));
        map.update_auras(1000);
        let _ = map.drain_events();
        let accum: i32 = map
            .aura_holders(victim)
            .iter()
            .find(|h| h.spell_id == GDR_PERIODIC)
            .expect("holder kept")
            .script_state
            .gdr_accum;
        assert_eq!(accum, 50, "channeled tick must accumulate its amount");

        // Channel gone: the tick amount zeroes, accumulation stalls.
        map.casts.remove(&victim);
        set_holder_amount(&mut map, victim, GDR_PERIODIC, 50);
        map.update_auras(1000);
        let _ = map.drain_events();
        let accum: i32 = map
            .aura_holders(victim)
            .iter()
            .find(|h| h.spell_id == GDR_PERIODIC)
            .expect("holder kept")
            .script_state
            .gdr_accum;
        assert_eq!(accum, 50, "unchannelled tick must not accumulate");
    }

    #[test]
    fn gdr_expire_pays_out_accumulated_damage_on_selected_target() {
        let (mut map, victim, target) = two_player_map();
        apply(&mut map, victim, GDR_PERIODIC, victim);
        map.unit_base_mut(victim)
            .expect("victim present")
            .auras
            .iter_mut()
            .find(|h| h.spell_id == GDR_PERIODIC)
            .expect("holder present")
            .script_state
            .gdr_accum = 150;
        map.bot_set_target(victim, target);
        map.remove_aura_at_mode(victim, 0, AuraRemoveMode::Expire);
        let _ = map.drain_events();
        assert!(
            map.aura_holders(victim)
                .iter()
                .all(|h| h.spell_id != GDR_PERIODIC),
            "expired holder must be gone"
        );
        assert_eq!(
            holder_amount(&map, target, GDR_HIT),
            Some(150),
            "expire payout must land the accumulated custom bp on the selected target"
        );
    }

    #[test]
    fn gdr_payout_gated_on_expire_and_accumulation() {
        // Cancel removal with accumulation: no payout (
        // `AURA_REMOVE_BY_EXPIRE` gate).
        let (mut map, victim, target) = two_player_map();
        apply(&mut map, victim, GDR_PERIODIC, victim);
        map.unit_base_mut(victim)
            .expect("victim present")
            .auras
            .iter_mut()
            .find(|h| h.spell_id == GDR_PERIODIC)
            .expect("holder present")
            .script_state
            .gdr_accum = 150;
        map.bot_set_target(victim, target);
        map.remove_aura_at_mode(victim, 0, AuraRemoveMode::Cancel);
        let _ = map.drain_events();
        assert_eq!(
            holder_amount(&map, target, GDR_HIT),
            None,
            "cancel removal must not pay out"
        );

        // Expire without accumulation: no payout (`dmg` gate).
        let (mut map, victim, target) = two_player_map();
        apply(&mut map, victim, GDR_PERIODIC, victim);
        map.bot_set_target(victim, target);
        map.remove_aura_at_mode(victim, 0, AuraRemoveMode::Expire);
        let _ = map.drain_events();
        assert_eq!(
            holder_amount(&map, target, GDR_HIT),
            None,
            "expire without accumulation must not pay out"
        );
    }

    #[test]
    fn five_finger_apply_snapshots_victim_position() {
        let (mut map, victim, _) = two_player_map();
        apply(&mut map, victim, FIVE_FINGER, victim);
        let origin = map
            .aura_holders(victim)
            .iter()
            .find(|h| h.spell_id == FIVE_FINGER)
            .expect("holder present")
            .script_state
            .origin;
        assert_eq!(
            origin,
            Some((-8948.0, -130.0, 83.5)),
            "OnAuraInit must snapshot the apply position"
        );
    }

    fn trigger_tick(victim: ObjectGuid) -> PeriodicTick {
        PeriodicTick {
            target: victim,
            caster: victim,
            spell_id: FIVE_FINGER,
            aura_type: aura_type::PERIODIC_TRIGGER_SPELL,
            amount: 0,
            effect_index: 0,
            misc_value: 0,
        }
    }

    fn set_stack(map: &mut Map, guid: ObjectGuid, spell_id: u32, stack: u32) {
        map.unit_base_mut(guid)
            .expect("unit present")
            .auras
            .iter_mut()
            .find(|h| h.spell_id == spell_id)
            .expect("holder present")
            .stack = stack;
    }

    fn relocate_x(map: &mut Map, guid: ObjectGuid, x: f32) {
        let Some(unit) = map.unit_base_mut(guid) else {
            panic!("unit gone");
        };
        unit.world.relocate(Position::new(x, -130.0, 83.5, 0.0));
    }

    #[test]
    fn five_finger_trigger_swaps_to_exploding_heart_when_moved_at_five_stacks() {
        let (mut map, victim, _) = two_player_map();
        apply(&mut map, victim, FIVE_FINGER, victim);
        let tick = trigger_tick(victim);
        let spell = map
            .stores
            .spells
            .get(FIVE_FINGER)
            .cloned()
            .expect("stand-in spell");

        // Below 5 stacks: the default trigger survives.
        set_stack(&mut map, victim, FIVE_FINGER, 4);
        relocate_x(&mut map, victim, -8938.0);
        let mut trigger = Some(DEFAULT_TRIGGER);
        map.aura_script_on_periodic_trigger(&tick, &spell, victim, &mut trigger);
        assert_eq!(
            trigger,
            Some(DEFAULT_TRIGGER),
            "below 5 stacks the trigger must not swap"
        );

        // 5 stacks, unmoved: the default trigger survives.
        set_stack(&mut map, victim, FIVE_FINGER, 5);
        relocate_x(&mut map, victim, -8948.0);
        let mut trigger = Some(DEFAULT_TRIGGER);
        map.aura_script_on_periodic_trigger(&tick, &spell, victim, &mut trigger);
        assert_eq!(
            trigger,
            Some(DEFAULT_TRIGGER),
            "unmoved bearer keeps the default trigger"
        );

        // 5 stacks, moved 10 yards: Exploding Heart.
        relocate_x(&mut map, victim, -8938.0);
        let mut trigger = Some(DEFAULT_TRIGGER);
        map.aura_script_on_periodic_trigger(&tick, &spell, victim, &mut trigger);
        assert_eq!(
            trigger,
            Some(EXPLODING_HEART),
            "moved bearer at 5 stacks must trigger Exploding Heart"
        );
    }

    #[test]
    fn five_finger_tick_end_removes_moved_bearer_at_five_stacks() {
        let (mut map, victim, _) = two_player_map();
        apply(&mut map, victim, FIVE_FINGER, victim);
        let tick = trigger_tick(victim);

        // Moved but only 4 stacks: kept.
        set_stack(&mut map, victim, FIVE_FINGER, 4);
        relocate_x(&mut map, victim, -8938.0);
        map.aura_script_on_periodic_tick_end(&tick);
        assert!(
            map.aura_holders(victim)
                .iter()
                .any(|h| h.spell_id == FIVE_FINGER),
            "below 5 stacks the bearer keeps its aura"
        );

        // 5 stacks, unmoved: kept.
        set_stack(&mut map, victim, FIVE_FINGER, 5);
        relocate_x(&mut map, victim, -8948.0);
        map.aura_script_on_periodic_tick_end(&tick);
        assert!(
            map.aura_holders(victim)
                .iter()
                .any(|h| h.spell_id == FIVE_FINGER),
            "unmoved bearer keeps its aura"
        );

        // 5 stacks, moved: removed.
        relocate_x(&mut map, victim, -8938.0);
        map.aura_script_on_periodic_tick_end(&tick);
        assert!(
            map.aura_holders(victim)
                .iter()
                .all(|h| h.spell_id != FIVE_FINGER),
            "moved bearer at 5 stacks loses its aura"
        );
    }
}
