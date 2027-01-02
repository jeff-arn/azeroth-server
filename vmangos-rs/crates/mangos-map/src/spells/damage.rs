//! Damage/heal bonuses, dealing damage, kill/corpse and hit math.

#[allow(clippy::wildcard_imports)]
use super::*;
use mangos_entities::unit::{MAX_SPELL_SCHOOL, UnitBase};

impl Map {
    /// Creature-type mask: players read as humanoid
    /// (race-table default; shapeshift creature types
    /// unmodeled).
    pub(crate) fn creature_type_mask(&self, guid: ObjectGuid) -> i32 {
        let creature_type = if self.players.contains_key(&guid) {
            7
        } else {
            self.creatures
                .get(&guid)
                .map_or(0, |c| c.info.creature_type)
        };
        if creature_type == 0 {
            0
        } else {
            #[allow(clippy::cast_possible_wrap)]
            {
                1i32 << (creature_type as i32 - 1)
            }
        }
    }

    /// Affected-on-spell check, non-spellmod arm.
    fn override_affected(&self, holder: &AuraHolder, eff_idx: usize, spell: &SpellEntry) -> bool {
        let Some(source) = self.stores.spells.get(holder.spell_id) else {
            return false;
        };
        source.spell_family_name == spell.spell_family_name
            && spell.spell_family_flags & source.effects[eff_idx].item_type != 0
    }

    /// Spell bonus with coefficients: template
    /// coefficient wins over the default formula and
    /// skips the level penalty; custom coefficients
    /// next; the bonus-damage spellmod scales the
    /// coefficient through ×100. `mod_subject` is the
    /// caster for Done, the victim for Taken (quirk
    /// preserved).
    #[allow(clippy::too_many_arguments)]
    fn spell_bonus_with_coeffs(
        &mut self,
        mod_subject: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
        total: f32,
        benefit: f32,
        dot: bool,
        done_part: bool,
        applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        if benefit == 0.0 {
            return total;
        }
        let tables = &self.stores.spells.tables;
        let template_coeff = spell.effects[eff_index].bonus_coefficient;
        let (coeff, lvl_penalty) = if template_coeff >= 0.0 {
            (template_coeff, 1.0)
        } else {
            (
                spell.default_coefficient(tables, dot),
                spell.level_penalty(),
            )
        };
        let mut coeff = spell.custom_coefficient(coeff, done_part, 1, None);
        coeff *= 100.0;
        coeff = self.apply_spell_mod(
            mod_subject,
            spell,
            spellmod::SPELL_BONUS_DAMAGE,
            coeff,
            false,
            applied_mods,
        );
        coeff /= 100.0;
        total + benefit * coeff * lvl_penalty
    }

    /// Base damage-bonus Done + flat-versus term.
    /// (Pet bonus damage stays zero: no writer sets
    /// `Pet::GetBonusDamage` in the oracle.)
    pub(crate) fn spell_base_damage_bonus_done(
        &self,
        caster: ObjectGuid,
        school_mask: i32,
        creature_type_mask: i32,
    ) -> i32 {
        let mut benefit =
            self.total_aura_modifier(caster, aura_type::MOD_DAMAGE_DONE, Some(school_mask));
        if self.players.contains_key(&caster) {
            for e in self
                .aura_holders(caster)
                .iter()
                .flat_map(|h| h.effects.iter().flatten())
                .filter(|e| {
                    e.aura_type == aura_type::MOD_SPELL_DAMAGE_OF_STAT_PERCENT
                        && e.misc_value & school_mask != 0
                })
            {
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                {
                    benefit += (self.unit_stat(caster, 4) * e.amount as f32 / 100.0) as i32;
                }
            }
        }
        benefit
            + self.total_aura_modifier(
                caster,
                aura_type::MOD_FLAT_SPELL_DAMAGE_VERSUS,
                Some(creature_type_mask),
            )
    }

    /// Damage-bonus Done, magic arm. Totem owner
    /// delegation and the paladin-seal percent arm are
    /// recorded exclusions (no totem casters / equipped
    /// fields).
    #[allow(clippy::too_many_arguments, clippy::cast_precision_loss)]
    #[allow(clippy::too_many_lines)] // totem-damage delegation head
    pub(crate) fn spell_damage_bonus_done(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
        damage: f32,
        dot: bool,
        stack: u32,
        mut applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        const CUSTOM_FIXED_DAMAGE: u32 = 0x10;
        // Totem damage delegation: totems deal damage
        // with their owner's bonuses, before the gates
        // (`SpellCaster.cpp:1304`).
        if let Some(owner) = self.totem_bonus_owner(caster) {
            return self.spell_damage_bonus_done(
                owner,
                victim,
                spell,
                eff_index,
                damage,
                dot,
                stack,
                applied_mods,
            );
        }
        if spell.custom & CUSTOM_FIXED_DAMAGE != 0 || spell.attributes_ex3 & 0x2000_0000 != 0 {
            return damage;
        }
        // Ignite already includes modifiers (mage family
        // flag bit 27, 0x08000000).
        if spell.spell_family_name == 3 && spell.spell_family_flags & 0x0800_0000 != 0 {
            return damage;
        }
        #[allow(clippy::cast_possible_wrap)]
        let school_mask = 1i32 << spell.school;
        let creature_type_mask = self.creature_type_mask(victim);
        let mut done_total_mod = 1.0f32;
        let mut done_total = 0.0f32;
        let pet_owner = self.pet_owner(caster);
        if let Some(creature) = self.creatures.get(&caster)
            && !pet_owner.is_some_and(|o| self.players.contains_key(&o))
        {
            done_total_mod *= self
                .config
                .creature_rates
                .spell_damage_by_rank(creature.info.rank);
        }
        done_total_mod *= self.spell_done_pct_school(caster, spell, school_mask);
        done_total_mod *= self.total_aura_multiplier(
            caster,
            aura_type::MOD_DAMAGE_DONE_VERSUS,
            Some(creature_type_mask),
        );
        done_total += self.total_aura_modifier(
            caster,
            aura_type::MOD_DAMAGE_DONE_CREATURE,
            Some(creature_type_mask),
        ) as f32;
        // Override class scripts (owner's auras).
        let script_owner = pet_owner.unwrap_or(caster);
        for holder in self.aura_holders(script_owner) {
            for (eff_idx, eff) in holder.effects.iter().enumerate() {
                let Some(e) = eff else { continue };
                if e.aura_type != aura_type::OVERRIDE_CLASS_SCRIPTS
                    || !self.override_affected(&holder, eff_idx, spell)
                {
                    continue;
                }
                match e.misc_value {
                    4418 | 4554 => done_total += e.amount as f32,
                    4555 => {
                        let divisor = if dot {
                            100.0 * f32::from(spell.aura_max_ticks(&self.stores.spells.tables))
                        } else {
                            800.0
                        };
                        if divisor != 0.0 {
                            done_total += e.amount as f32 * damage / divisor;
                        }
                    }
                    _ => {}
                }
            }
        }
        // Hunter pet happiness.
        if self
            .pets
            .get(&caster)
            .is_some_and(crate::pets::PetState::is_hunter)
        {
            let happiness = self.unit_power(caster, power::HAPPINESS);
            if happiness >= 666_000 {
                done_total_mod *= 1.25;
            } else if happiness < 333_000 {
                done_total_mod *= 0.75;
            }
        }
        let benefit = self.spell_base_damage_bonus_done(caster, school_mask, creature_type_mask);
        done_total = self.spell_bonus_with_coeffs(
            caster,
            spell,
            eff_index,
            done_total,
            benefit as f32,
            dot,
            true,
            applied_mods.as_deref_mut(),
        );
        #[allow(clippy::cast_possible_wrap)]
        let mut out = (damage + done_total * stack as i32 as f32) * done_total_mod;
        out = self.apply_spell_mod(
            caster,
            spell,
            if dot { spellmod::DOT } else { spellmod::DAMAGE },
            out,
            true,
            applied_mods,
        );
        if out > 0.0 { out } else { 0.0 }
    }

    /// Damage-bonus Taken.
    #[allow(clippy::too_many_arguments, clippy::cast_precision_loss)]
    pub(crate) fn spell_damage_bonus_taken(
        &mut self,
        victim: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
        damage: f32,
        dot: bool,
        stack: u32,
        applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        const EX4_IGNORE_TAKEN: u32 = 0x0000_0100;
        if spell.attributes_ex4 & EX4_IGNORE_TAKEN != 0 {
            return damage;
        }
        #[allow(clippy::cast_possible_wrap)]
        let school_mask = 1i32 << spell.school;
        let taken_total_mod = self.total_aura_multiplier(
            victim,
            aura_type::MOD_DAMAGE_PERCENT_TAKEN,
            Some(school_mask),
        );
        let taken_flat =
            self.total_aura_modifier(victim, aura_type::MOD_DAMAGE_TAKEN, Some(school_mask));
        #[allow(clippy::cast_possible_wrap)]
        let mut taken_flat = self.spell_bonus_with_coeffs(
            victim,
            spell,
            eff_index,
            0.0,
            taken_flat as f32,
            dot,
            false,
            applied_mods,
        ) * stack as i32 as f32;
        if taken_flat < 0.0 && -taken_flat > damage / 2.0 {
            taken_flat = -(damage / 2.0);
        }
        let out = (damage + taken_flat) * taken_total_mod;
        if out > 0.0 { out } else { 0.0 }
    }

    /// Melee damage-bonus Taken: victim-side Taken
    /// only — flat + percent by school mask and weapon
    /// attack type. Never touches caster Done:
    /// melee-class periodic ticks derive from the
    /// apply-time snapshot, so re-applying
    /// stance/talent Done per tick double-dips and
    /// dithers stable bleeds (Rend 7.0 x Defensive
    /// Stance 0.9 = 6.3, dithered to [7,6,7,7];
    /// victim-only Taken holds 7.0 and logs
    /// [7,7,7,7]).
    #[allow(clippy::too_many_arguments, clippy::cast_precision_loss)]
    pub(crate) fn melee_damage_bonus_taken(
        &mut self,
        victim: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
        damage: f32,
        dot: bool,
        stack: u32,
        applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        const EX4_IGNORE_TAKEN: u32 = 0x0000_0100;
        if spell.attributes_ex4 & EX4_IGNORE_TAKEN != 0 {
            return damage;
        }
        // Seal of Command / Righteousness exception
        // (already with coeff).
        if spell.id == 20424
            || (spell.spell_family_name == 10 && spell.dmg_class == dmg_class::MELEE)
        {
            return damage;
        }
        // Weapon attack type: melee class is BASE
        // (offhand nuance is Done-side only), ranged
        // class is RANGED.
        let ranged = spell.dmg_class == dmg_class::RANGED;
        let mut taken_flat = if ranged {
            self.total_aura_modifier(victim, aura_type::MOD_RANGED_DAMAGE_TAKEN, None)
        } else {
            self.total_aura_modifier(victim, aura_type::MOD_MELEE_DAMAGE_TAKEN, None)
        };
        // The spell proto is always present on this path,
        // so the dampen-magic clamp arm is unreachable:
        // plain school-mask sum.
        #[allow(clippy::cast_possible_wrap)]
        let school_mask = 1i32 << spell.school;
        taken_flat +=
            self.total_aura_modifier(victim, aura_type::MOD_DAMAGE_TAKEN, Some(school_mask));
        let taken_total_mod = self.total_aura_multiplier(
            victim,
            aura_type::MOD_DAMAGE_PERCENT_TAKEN,
            Some(school_mask),
        ) * if ranged {
            self.total_aura_multiplier(victim, aura_type::MOD_RANGED_DAMAGE_TAKEN_PCT, None)
        } else {
            self.total_aura_multiplier(victim, aura_type::MOD_MELEE_DAMAGE_TAKEN_PCT, None)
        };
        // Non-weapon-based spells (DOT always qualifies:
        // `damagetype == DOT`) scale the flat term through
        // the implicit coeffs, like the magic Taken arm.
        let weapon_based = !dot
            && !spell
                .effects
                .iter()
                .any(|e| e.effect == effect::SCHOOL_DAMAGE);
        #[allow(clippy::cast_possible_wrap)]
        let taken_flat = if weapon_based {
            taken_flat as f32
        } else {
            self.spell_bonus_with_coeffs(
                victim,
                spell,
                eff_index,
                0.0,
                taken_flat as f32,
                dot,
                false,
                applied_mods,
            )
        } * stack as i32 as f32;
        // No dampen-magic clamp here (unlike the magic
        // Taken arm): the melee arm ends with the plain
        // positivity gate below.
        let out = (damage + taken_flat) * taken_total_mod;
        if out > 0.0 { out } else { 0.0 }
    }

    /// White-swing Taken (`Unit::DealMeleeDamage`,
    /// `Unit.cpp:1337` via `MeleeDamageBonusTaken` with a
    /// null proto): victim flat `MOD_MELEE_DAMAGE_TAKEN`
    /// plus normal-school `MOD_DAMAGE_TAKEN`, times the
    /// normal-school and melee Taken pct arms,
    /// positivity-gated. The school mask is always
    /// normal here (weapon damage schools are
    /// unmodeled, like the Done school arm), so the
    /// oracle's dampen-magic clamp, reachable only for
    /// non-normal schools with a null proto, stays
    /// unreachable, same degenerate arm as the spell
    /// path documents.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn white_swing_damage_taken(&self, victim: ObjectGuid, damage: f32) -> f32 {
        const NORMAL_MASK: i32 = 1;
        #[allow(clippy::cast_possible_wrap)]
        let taken_flat = (self.total_aura_modifier(victim, aura_type::MOD_MELEE_DAMAGE_TAKEN, None)
            + self.total_aura_modifier(victim, aura_type::MOD_DAMAGE_TAKEN, Some(NORMAL_MASK)))
            as f32;
        let taken_pct =
            self.total_aura_multiplier(
                victim,
                aura_type::MOD_DAMAGE_PERCENT_TAKEN,
                Some(NORMAL_MASK),
            ) * self.total_aura_multiplier(victim, aura_type::MOD_MELEE_DAMAGE_TAKEN_PCT, None);
        let out = (damage + taken_flat) * taken_pct;
        if out > 0.0 { out } else { 0.0 }
    }

    /// Max positive/negative aura modifier over holders.
    pub(crate) fn max_aura_modifier(&self, guid: ObjectGuid, kind: u32, positive: bool) -> i32 {
        let holders = self.aura_holders(guid);
        let amounts = holders
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .filter(|e| e.aura_type == kind && (e.amount > 0) == positive && e.amount != 0)
            .map(|e| e.amount);
        if positive {
            amounts.max().unwrap_or(0)
        } else {
            amounts.min().unwrap_or(0)
        }
    }

    /// Base healing-bonus Done.
    fn spell_base_healing_bonus_done(&self, caster: ObjectGuid, school_mask: i32) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let mut benefit =
            self.total_aura_modifier(caster, aura_type::MOD_HEALING_DONE, Some(school_mask)) as f32;
        if self.players.contains_key(&caster) {
            for e in self
                .aura_holders(caster)
                .iter()
                .flat_map(|h| h.effects.iter().flatten())
                .filter(|e| e.aura_type == aura_type::MOD_SPELL_HEALING_OF_STAT_PERCENT)
            {
                #[allow(clippy::cast_precision_loss)]
                {
                    benefit += self.unit_stat(caster, 4) * e.amount as f32 / 100.0;
                }
            }
        }
        benefit
    }

    /// Equipped weapon item in `slot` (mainhand 15 /
    /// offhand 16 / ranged 17): players only, matching
    /// the oracle's `GetWeaponForAttack` player arm
    /// (creatures use virtual items, unmodeled).
    fn equipped_weapon_item(&self, caster: ObjectGuid, slot: u8) -> Option<u32> {
        self.player(caster).and_then(|p| {
            p.deferred
                .inventory
                .iter()
                .find(|row| row.bag == 0 && row.slot == slot)
                .map(|row| row.item.item_id)
        })
    }

    /// Weapon-fit gate (`Item.cpp:939`
    /// `IsFitToSpellRequirements`, reached for creatures
    /// through `Creature::GetWeaponBasedAuraModifier`,
    /// `StatSystem.cpp:949-968`): the weapon in `slot`
    /// satisfies the aura source's class / subclass /
    /// inventory restrictions. Class -1 and zero masks
    /// pass weaponless (the oracle's short-circuits);
    /// anything restricted needs a real weapon — the
    /// equipped item for players, the virtual item for
    /// the attack slot for creatures (a zero virtual
    /// display skips, `Creature.cpp:4007-4032` layout).
    /// The inventory-type mask only applies to
    /// item-target sources (`TARGET_FLAG_ITEM`,
    /// `SpellDefines.h:101`); the 13419 cloak exception
    /// is enchant-only and never reaches these loops.
    pub(crate) fn equipped_weapon_fits(
        &self,
        caster: ObjectGuid,
        source: &SpellEntry,
        slot: u8,
    ) -> bool {
        const TARGET_FLAG_ITEM: u32 = 0x10;
        if source.equipped_item_class == -1
            && source.equipped_item_subclass_mask == 0
            && (source.equipped_item_inventory_mask == 0 || source.targets & TARGET_FLAG_ITEM == 0)
        {
            return true;
        }
        // Weapon class / subclass / inventory under test.
        let (item_class, item_sub, item_inv) = if caster.is_player() {
            let Some(item_id) = self.equipped_weapon_item(caster, slot) else {
                return false;
            };
            let Some(proto) = self.stores.item_prototypes.get(item_id) else {
                return false;
            };
            #[allow(clippy::cast_possible_wrap)]
            {
                (proto.class as i32, proto.subclass, proto.inventory_type)
            }
        } else {
            // Attack slot (15/16/17) to virtual-item slot
            // (0/1/2): off-range calls never arrive here.
            let vs: u16 = match slot {
                15 => 0,
                16 => 1,
                17 => 2,
                _ => return false,
            };
            if self.unit_value_u32(caster, offsets::UNIT_VIRTUAL_ITEM_SLOT_DISPLAY + vs) == 0 {
                return false;
            }
            let info = self.unit_value_u32(caster, offsets::UNIT_VIRTUAL_ITEM_INFO + vs * 2);
            #[allow(clippy::cast_possible_wrap)]
            {
                (
                    (info & 0xFF) as i32,
                    (info >> 8) & 0xFF,
                    (info >> 24) & 0xFF,
                )
            }
        };
        if source.equipped_item_class != -1 && source.equipped_item_class != item_class {
            return false;
        }
        if source.equipped_item_subclass_mask != 0
            && source.equipped_item_subclass_mask & (1 << item_sub) == 0
        {
            return false;
        }
        if source.equipped_item_inventory_mask != 0
            && source.targets & TARGET_FLAG_ITEM != 0
            && source.equipped_item_inventory_mask & (1 << item_inv) == 0
        {
            return false;
        }
        true
    }

    /// Melee flat Done, school-gated with weapon-fit
    /// (`SpellCaster.cpp:1036-1063`): `MOD_DAMAGE_DONE`
    /// auras whose misc fits the spell school and the
    /// weapon school (ranged-physical spells like
    /// Arcane Shot skip the weapon-school arm), from
    /// sources that are weapon-independent or fit the
    /// caster's attack-type weapon. The pet bonus-damage
    /// flat (`Pet::GetBonusDamage`) stays zero: no
    /// writer sets it in the oracle.
    fn melee_done_flat_school(&self, caster: ObjectGuid, school_mask: i32, ranged: bool) -> f32 {
        // `GetMeleeDamageSchoolMask`: physical.
        const MELEE_SCHOOL_MASK: i32 = 1;
        let slot = if ranged { 17 } else { 15 };
        let mut flat = 0i32;
        for holder in self.aura_holders(caster) {
            let Some(source) = self.stores.spells.get(holder.spell_id) else {
                continue;
            };
            for eff in holder.effects.iter().flatten() {
                if eff.aura_type != aura_type::MOD_DAMAGE_DONE {
                    continue;
                }
                if eff.misc_value & school_mask == 0 {
                    continue;
                }
                if eff.misc_value & MELEE_SCHOOL_MASK == 0 && !ranged {
                    continue;
                }
                if source.equipped_item_class != -1
                    && !self.equipped_weapon_fits(caster, source, slot)
                {
                    continue;
                }
                flat += eff.amount;
            }
        }
        #[allow(clippy::cast_precision_loss)]
        {
            flat as f32
        }
    }

    /// Melee percent Done with weapon-fit
    /// (`SpellCaster.cpp:1081-1098`, same gates as the
    /// flat loop). The off-hand arm never fires here:
    /// spells use main or ranged attack types only.
    fn melee_done_pct_school(&self, caster: ObjectGuid, school_mask: i32, ranged: bool) -> f32 {
        const MELEE_SCHOOL_MASK: i32 = 1;
        let slot = if ranged { 17 } else { 15 };
        let mut pct = 1.0f32;
        for holder in self.aura_holders(caster) {
            let Some(source) = self.stores.spells.get(holder.spell_id) else {
                continue;
            };
            for eff in holder.effects.iter().flatten() {
                if eff.aura_type != aura_type::MOD_DAMAGE_PERCENT_DONE {
                    continue;
                }
                if eff.misc_value & school_mask == 0 {
                    continue;
                }
                if eff.misc_value & MELEE_SCHOOL_MASK == 0 {
                    continue;
                }
                if source.equipped_item_class != -1
                    && !self.equipped_weapon_fits(caster, source, slot)
                {
                    continue;
                }
                #[allow(clippy::cast_precision_loss)]
                {
                    pct *= (eff.amount as f32 + 100.0) / 100.0;
                }
            }
        }
        pct
    }

    /// Weapon-based hit chance (`StatSystem.cpp:473`
    /// `GetWeaponBasedAuraModifier`): `MOD_HIT_CHANCE`
    /// auras from sources that are weapon-independent
    /// or fit the caster's attack-type weapon.
    fn weapon_hit_chance(&self, caster: ObjectGuid, spell: &SpellEntry) -> i32 {
        let ranged = spell.dmg_class == dmg_class::RANGED;
        self.weapon_hit_chance_slot(caster, if ranged { 17 } else { 15 })
    }

    /// White-swing hit chance (`Unit::MeleeMissChanceCalc`,
    /// `Unit.cpp:2653`): the weapon-fit `MOD_HIT_CHANCE`
    /// sum for the swinging hand (main 15, off 16 —
    /// `GetWeaponForAttack(attType)`). Creature
    /// class-restricted sources fit against the swinging
    /// hand's virtual item (`StatSystem.cpp:949-968`).
    pub(crate) fn white_swing_hit_chance(&self, attacker: ObjectGuid, offhand: bool) -> i32 {
        self.weapon_hit_chance_slot(attacker, if offhand { 16 } else { 15 })
    }

    /// Slot-indexed weapon-hit sum backing both arms above.
    fn weapon_hit_chance_slot(&self, caster: ObjectGuid, slot: u8) -> i32 {
        let mut bonus = 0i32;
        for holder in self.aura_holders(caster) {
            let Some(source) = self.stores.spells.get(holder.spell_id) else {
                continue;
            };
            for eff in holder.effects.iter().flatten() {
                if eff.aura_type != aura_type::MOD_HIT_CHANCE {
                    continue;
                }
                if source.equipped_item_class >= 0
                    && !self.equipped_weapon_fits(caster, source, slot)
                {
                    continue;
                }
                bonus += eff.amount;
            }
        }
        bonus
    }

    /// Magic percent Done with weapon-fit
    /// (`SpellCaster.cpp:1317-1335`): the general arm
    /// takes school-matching auras from
    /// weapon-independent sources on weapon-independent
    /// casts (either side carrying an equipped class
    /// reads as a wand-like shape and skips); paladin
    /// seals take melee-school auras from fitting
    /// sources instead.
    fn spell_done_pct_school(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        school_mask: i32,
    ) -> f32 {
        // `GetMeleeDamageSchoolMask`: physical.
        const MELEE_SCHOOL_MASK: i32 = 1;
        const PALADIN_FAMILY: u32 = 10;
        // `CF_PALADIN_SEALS` (`SpellClassMask.h:302`).
        const SEALS_MASK: u64 = 0x0800_0000;
        const EQUIPMENT_SLOT_MAINHAND: u8 = 15;
        let mut pct = 1.0f32;
        for holder in self.aura_holders(caster) {
            let Some(source) = self.stores.spells.get(holder.spell_id) else {
                continue;
            };
            for eff in holder.effects.iter().flatten() {
                if eff.aura_type != aura_type::MOD_DAMAGE_PERCENT_DONE {
                    continue;
                }
                let general = eff.misc_value & school_mask != 0
                    && source.equipped_item_class == -1
                    && spell.equipped_item_class == -1
                    && source.equipped_item_inventory_mask == 0;
                let seal = eff.misc_value & MELEE_SCHOOL_MASK != 0
                    && spell.spell_family_name == PALADIN_FAMILY
                    && spell.spell_family_flags & SEALS_MASK != 0
                    && (source.equipped_item_class == -1
                        || self.equipped_weapon_fits(caster, source, EQUIPMENT_SLOT_MAINHAND));
                if general || seal {
                    #[allow(clippy::cast_precision_loss)]
                    {
                        pct *= (eff.amount as f32 + 100.0) / 100.0;
                    }
                }
            }
        }
        pct
    }

    /// Melee AP bonus (`SpellCaster.cpp:1068-1079`,
    /// ranged-AP subset included): the victim's
    /// attacker-bonus aura plus the caster's
    /// versus-creature aura, melee (165/102) or ranged
    /// (127/131) by attack type.
    fn melee_ap_bonus(
        &self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        creature_type_mask: i32,
        ranged: bool,
    ) -> f32 {
        let bonus = if ranged {
            self.total_aura_modifier(victim, aura_type::RANGED_ATTACK_POWER_ATTACKER_BONUS, None)
                + self.total_aura_modifier(
                    caster,
                    aura_type::MOD_RANGED_ATTACK_POWER_VERSUS,
                    Some(creature_type_mask),
                )
        } else {
            self.total_aura_modifier(victim, aura_type::MELEE_ATTACK_POWER_ATTACKER_BONUS, None)
                + self.total_aura_modifier(
                    caster,
                    aura_type::MOD_MELEE_ATTACK_POWER_VERSUS,
                    Some(creature_type_mask),
                )
        };
        #[allow(clippy::cast_precision_loss)]
        {
            bonus as f32
        }
    }

    /// AP multiplier (`SpellCaster.cpp:1549`
    /// `GetAPMultiplier`, branch-virtual): normalized
    /// player spells read the equipped weapon's
    /// inventory type (2H 3.3 / ranged 2.8 / dagger 1.7
    /// / else 2.4, weaponless 2.4); every other shape
    /// scales by attack time over 1000 (base or ranged
    /// field by attack type).
    fn ap_multiplier(&self, caster: ObjectGuid, ranged: bool, normalized: bool) -> f32 {
        const INVTYPE_2HWEAPON: u32 = 17;
        const INVTYPE_RANGED: u32 = 15;
        const INVTYPE_RANGEDRIGHT: u32 = 26;
        const INVTYPE_THROWN: u32 = 25;
        const SUBCLASS_DAGGER: u32 = 15;
        const EQUIPMENT_SLOT_MAINHAND: u8 = 15;
        const EQUIPMENT_SLOT_RANGED: u8 = 17;
        if normalized && caster.is_player() {
            let slot = if ranged {
                EQUIPMENT_SLOT_RANGED
            } else {
                EQUIPMENT_SLOT_MAINHAND
            };
            let Some(item_id) = self.equipped_weapon_item(caster, slot) else {
                return 2.4;
            };
            let Some(proto) = self.stores.item_prototypes.get(item_id) else {
                return 2.4;
            };
            return match proto.inventory_type {
                INVTYPE_2HWEAPON => 3.3,
                INVTYPE_RANGED | INVTYPE_RANGEDRIGHT | INVTYPE_THROWN => 2.8,
                _ if proto.subclass == SUBCLASS_DAGGER => 1.7,
                _ => 2.4,
            };
        }
        let field = if ranged {
            offsets::UNIT_FIELD_RANGEDATTACKTIME
        } else {
            offsets::UNIT_FIELD_BASEATTACKTIME
        };
        f32::from_bits(self.unit_value_u32(caster, field)) / 1000.0
    }

    /// Totem bonus owner (`SpellCaster.cpp:1189/1304`):
    /// totems heal and deal damage with their owner's
    /// bonuses. `None` for non-totem casters.
    fn totem_bonus_owner(&self, caster: ObjectGuid) -> Option<ObjectGuid> {
        self.totems
            .get(&caster)
            .map(|state| state.owner)
            .filter(|owner| *owner != caster && self.unit_is_alive(*owner))
    }

    /// Healing-bonus Done (totem casters delegate to
    /// their owner).
    #[allow(clippy::too_many_arguments, clippy::cast_precision_loss)]
    pub(crate) fn spell_healing_bonus_done(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
        heal: f32,
        dot: bool,
        stack: u32,
        mut applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        const CUSTOM_FIXED_DAMAGE: u32 = 0x10;
        const ATTR_PASSIVE: u32 = 0x40;
        // Totem healing delegation: totems heal with
        // their owner's bonuses, before the gates
        // (`SpellCaster.cpp:1189`).
        if let Some(owner) = self.totem_bonus_owner(caster) {
            return self.spell_healing_bonus_done(
                owner,
                spell,
                eff_index,
                heal,
                dot,
                stack,
                applied_mods,
            );
        }
        let gated = (spell.dmg_class == dmg_class::NONE && spell.attributes & ATTR_PASSIVE != 0)
            || spell.custom & CUSTOM_FIXED_DAMAGE != 0
            || spell.attributes_ex3 & 0x2000_0000 != 0;
        if gated {
            return if heal < 0.0 { 0.0 } else { heal };
        }
        let done_total_mod =
            self.total_aura_multiplier(caster, aura_type::MOD_HEALING_DONE_PERCENT, None);
        let mut done_total = 0.0f32;
        let script_owner = self.pet_owner(caster).unwrap_or(caster);
        for holder in self.aura_holders(script_owner) {
            for (eff_idx, eff) in holder.effects.iter().enumerate() {
                let Some(e) = eff else { continue };
                if e.aura_type != aura_type::OVERRIDE_CLASS_SCRIPTS
                    || !self.override_affected(&holder, eff_idx, spell)
                {
                    continue;
                }
                match e.misc_value {
                    4415 => done_total += e.amount as f32 / 4.0,
                    3736 => done_total += e.amount as f32,
                    _ => {}
                }
            }
        }
        #[allow(clippy::cast_possible_wrap)]
        let school_mask = 1i32 << spell.school;
        let benefit = self.spell_base_healing_bonus_done(caster, school_mask);
        done_total = self.spell_bonus_with_coeffs(
            caster,
            spell,
            eff_index,
            done_total,
            benefit,
            dot,
            true,
            applied_mods.as_deref_mut(),
        );
        #[allow(clippy::cast_possible_wrap)]
        let mut out = (heal + done_total * stack as i32 as f32) * done_total_mod;
        out = self.apply_spell_mod(
            caster,
            spell,
            if dot { spellmod::DOT } else { spellmod::DAMAGE },
            out,
            true,
            applied_mods,
        );
        if out < 0.0 { 0.0 } else { out }
    }

    /// Healing-bonus Taken.
    #[allow(clippy::too_many_arguments, clippy::cast_precision_loss)]
    pub(crate) fn spell_healing_bonus_taken(
        &mut self,
        victim: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
        heal: f32,
        dot: bool,
        stack: u32,
        applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        let mut taken_total_mod = 1.0f32;
        let minval = self.max_aura_modifier(victim, aura_type::MOD_HEALING_PCT, false);
        if minval != 0 {
            taken_total_mod *= (100.0 + minval as f32) / 100.0;
        }
        let maxval = self.max_aura_modifier(victim, aura_type::MOD_HEALING_PCT, true);
        if maxval != 0 {
            taken_total_mod *= (100.0 + maxval as f32) / 100.0;
        }
        if spell.dmg_class == dmg_class::NONE {
            let out = heal * taken_total_mod;
            return if out < 0.0 { 0.0 } else { out };
        }
        // Healing Way (29203) dummy for Healing Wave
        // (shaman family 11, flag bit 6).
        if spell.spell_family_name == 11 && spell.spell_family_flags & 0x40 != 0 {
            for e in self
                .aura_holders(victim)
                .iter()
                .filter(|h| h.spell_id == 29203)
                .flat_map(|h| h.effects.iter().flatten())
                .filter(|e| e.aura_type == aura_type::DUMMY)
            {
                taken_total_mod *= (e.amount as f32 + 100.0) / 100.0;
            }
        }
        #[allow(clippy::cast_possible_wrap)]
        let school_mask = 1i32 << spell.school;
        let mut taken_flat =
            self.total_aura_modifier(victim, aura_type::MOD_HEALING, Some(school_mask)) as f32;
        // Blessing of Light dummies (paladin family 10;
        // flash bit 13, holy light bit 31, blessings
        // bit 28, visual 300).
        if spell.spell_family_name == 10 && spell.spell_family_flags & (0x2000 | 0x8000_0000) != 0 {
            for holder in self.aura_holders(victim) {
                let Some(source) = self.stores.spells.get(holder.spell_id) else {
                    continue;
                };
                if source.spell_family_flags & 0x1000_0000 == 0 || source.spell_visual != 300 {
                    continue;
                }
                for (eff_idx, eff) in holder.effects.iter().enumerate() {
                    let Some(e) = eff else { continue };
                    if e.aura_type != aura_type::DUMMY {
                        continue;
                    }
                    let holy_light = spell.spell_family_flags & 0x8000_0000 != 0 && eff_idx == 0;
                    let flash = spell.spell_family_flags & 0x2000 != 0 && eff_idx == 1;
                    if holy_light || flash {
                        taken_flat += e.amount as f32;
                    }
                }
            }
        }
        #[allow(clippy::cast_possible_wrap)]
        let mut taken_flat = self.spell_bonus_with_coeffs(
            victim,
            spell,
            eff_index,
            0.0,
            taken_flat,
            dot,
            false,
            applied_mods,
        ) * stack as i32 as f32;
        if taken_flat < 0.0 && -taken_flat > heal / 2.0 {
            taken_flat = -(heal / 2.0);
        }
        let out = (heal + taken_flat) * taken_total_mod;
        if out < 0.0 { 0.0 } else { out }
    }

    /// Damage-calculation tail, non-melee damage log,
    /// and health application. `aura_holder` is Some for
    /// periodic ticks (periodic log instead of
    /// non-melee log).
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_wrap,
        clippy::too_many_arguments,
        clippy::needless_option_as_deref // reborrows of the applied-mods list
    )]
    #[allow(clippy::too_many_lines)] // one damage-calculation path
    pub(crate) fn school_damage(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        base_damage: i32,
        eff_index: u32,
        aura_holder: Option<u32>,
        mut applied_mods: Option<&mut Vec<(u32, u8)>>,
        proc_ctx: Option<&ProcRaiseCtx>,
    ) {
        const CUSTOM_IGNORE_ARMOR: u32 = 0x020;
        if base_damage <= 0 {
            return;
        }
        // Damage order: bonus Done → Taken → crit →
        // armor → ditheru. Periodic amounts carry Done
        // from the apply-time snapshot, so ticks take
        // Taken(DOT) only.
        let dot = aura_holder.is_some();
        #[allow(clippy::cast_precision_loss)]
        let mut damage_f = base_damage as f32;
        if spell_meleedamage(spell.dmg_class) {
            if dot {
                // Periodic-tick melee arm: melee Taken,
                // victim-side Taken only. Caster Done
                // (stance/talent percent, spellmods) lives
                // in the apply-time snapshot and must not
                // run again per tick.
                let stack = aura_holder
                    .and_then(|spell_id| {
                        self.aura_holders(victim)
                            .into_iter()
                            .find(|h| h.spell_id == spell_id && h.caster == caster)
                            .map(|h| h.stack)
                    })
                    .unwrap_or(1);
                #[allow(clippy::cast_possible_truncation)]
                let eff_index = eff_index as usize;
                damage_f = self.melee_damage_bonus_taken(
                    victim,
                    spell,
                    eff_index,
                    damage_f,
                    true,
                    stack,
                    applied_mods.as_deref_mut(),
                );
            } else {
                // Melee-class direct Done
                // (`MeleeDamageBonusDone`,
                // `SpellCaster.cpp:1017`): weapon-fit
                // filtered flat school-gated damage-done
                // + creature-type flat (scaled through
                // the implicit coeffs for
                // non-weapon-based spells, like the Taken
                // arm), AP conversion for weapon-based
                // spells, times the filtered percent and
                // the versus percent (plus hunter-pet
                // happiness). Seal of Command /
                // Righteousness skip (already with coeff
                // — same guard as the Taken arm).
                let seal_skip = spell.id == 20424
                    || (spell.spell_family_name == 10 && spell.dmg_class == dmg_class::MELEE);
                // Same weapon-based predicate as the
                // Taken arm below.
                let weapon_based = !spell
                    .effects
                    .iter()
                    .any(|e| e.effect == effect::SCHOOL_DAMAGE);
                // Ranged attack type for the ranged
                // damage class, main-hand otherwise
                // (spells never use the off-hand type).
                let ranged = spell.dmg_class == dmg_class::RANGED;
                if !seal_skip {
                    #[allow(clippy::cast_possible_wrap)]
                    let school_mask = 1i32 << spell.school;
                    let creature_type_mask = self.creature_type_mask(victim);
                    #[allow(clippy::cast_precision_loss)]
                    let mut done_flat = self.melee_done_flat_school(caster, school_mask, ranged)
                        + self.total_aura_modifier(
                            caster,
                            aura_type::MOD_DAMAGE_DONE_CREATURE,
                            Some(creature_type_mask),
                        ) as f32;
                    // Creature-rank percent (`SpellCaster.cpp:1081`):
                    // non-weapon-based spells from non-player-owned
                    // creatures scale by rank, same gate as the
                    // magic arm.
                    let rank_pct = if !weapon_based
                        && let Some(creature) = self.creatures.get(&caster)
                        && !self
                            .pet_owner(caster)
                            .is_some_and(|o| self.players.contains_key(&o))
                    {
                        self.config
                            .creature_rates
                            .spell_damage_by_rank(creature.info.rank)
                    } else {
                        1.0
                    };
                    // Hunter-pet happiness
                    // (`SpellCaster.cpp:1100`): the spell
                    // Done arm already carries it; melee
                    // shares the shape.
                    let mut done_pct =
                        self.melee_done_pct_school(caster, school_mask, ranged) * rank_pct;
                    if self
                        .pets
                        .get(&caster)
                        .is_some_and(crate::pets::PetState::is_hunter)
                    {
                        let happiness = self.unit_power(caster, power::HAPPINESS);
                        if happiness >= 666_000 {
                            done_pct *= 1.25;
                        } else if happiness < 333_000 {
                            done_pct *= 0.75;
                        }
                    }
                    if weapon_based {
                        // Weapon-based spells: the AP
                        // bonus over 14 times the AP
                        // multiplier plus the unscaled
                        // flat (`SpellCaster.cpp:1136`).
                        // The unit-modifier percent is
                        // identity here (no unit-modifier
                        // runtime, like the swing path).
                        let ap_bonus =
                            self.melee_ap_bonus(caster, victim, creature_type_mask, ranged);
                        let normalized = spell
                            .effects
                            .iter()
                            .any(|e| e.effect == effect::NORMALIZED_WEAPON_DMG);
                        let mut done_total =
                            ap_bonus / 14.0 * self.ap_multiplier(caster, ranged, normalized);
                        done_total += done_flat;
                        damage_f += done_total;
                    } else {
                        #[allow(clippy::cast_possible_truncation)]
                        {
                            done_flat = self.spell_bonus_with_coeffs(
                                caster,
                                spell,
                                eff_index as usize,
                                0.0,
                                done_flat,
                                false,
                                true,
                                applied_mods.as_deref_mut(),
                            );
                        }
                        damage_f += done_flat;
                    }
                    damage_f *= done_pct;
                    damage_f *= self.total_aura_multiplier(
                        caster,
                        aura_type::MOD_DAMAGE_DONE_VERSUS,
                        Some(creature_type_mask),
                    );
                }
                damage_f = self.apply_spell_mod(
                    caster,
                    spell,
                    spellmod::DAMAGE,
                    damage_f,
                    true,
                    applied_mods.as_deref_mut(),
                );
                // Direct-melee Taken (`MeleeDamageBonusTaken`,
                // `Unit.cpp:5837` via `SpellCaster.cpp:973`):
                // flat melee/ranged + school-mask flat times
                // the school + melee/ranged Taken pct arms.
                // The Taken arm carries no EX3 caster-mod
                // gate in the oracle (that gate is
                // Done-side only), so it runs even when
                // the Done arm above was skipped.
                damage_f = self.melee_damage_bonus_taken(
                    victim,
                    spell,
                    eff_index as usize,
                    damage_f,
                    false,
                    1,
                    applied_mods.as_deref_mut(),
                );
            }
        } else if dot {
            let stack = aura_holder
                .and_then(|spell_id| {
                    self.aura_holders(victim)
                        .into_iter()
                        .find(|h| h.spell_id == spell_id && h.caster == caster)
                        .map(|h| h.stack)
                })
                .unwrap_or(1);
            damage_f = self.spell_damage_bonus_taken(
                victim,
                spell,
                eff_index as usize,
                damage_f,
                true,
                stack,
                applied_mods.as_deref_mut(),
            );
        } else {
            damage_f = self.spell_damage_bonus_done(
                caster,
                victim,
                spell,
                eff_index as usize,
                damage_f,
                false,
                1,
                applied_mods.as_deref_mut(),
            );
            damage_f = self.spell_damage_bonus_taken(
                victim,
                spell,
                eff_index as usize,
                damage_f,
                false,
                1,
                applied_mods.as_deref_mut(),
            );
        }

        // Crit: direct damage only (periodic ticks never crit
        // in 1.12.1); CANT_CRIT spells never crit
        // (`Unit.cpp:5391-5393`). IGNORE_CASTER_MODIFIERS still
        // rolls — only the spell-mod is skipped inside the chance
        // fns (`Player.cpp:22149-22203`). Magic bonus is +50%
        // (crit-damage-bonus default arm, spellmod on the bonus);
        // melee/ranged bonus is +100% (`SpellCriticalDamageBonus`,
        // `SpellCaster.cpp:683-712`). Melee/ranged arm: sitting
        // player victims always crit (`Unit.cpp:5467-5468`, JEF-507),
        // else the `GetUnitCriticalChance`-path roll.
        let mut crit = false;
        if !dot
            && (spell.dmg_class == dmg_class::MAGIC || spell_meleedamage(spell.dmg_class))
            && spell.attributes_ex2 & 0x2000_0000 == 0
            && damage_f > 0.0
        {
            // Sitting always-crit is melee/ranged-only (no magic
            // arm in the oracle).
            let sitting_crit = spell_meleedamage(spell.dmg_class)
                && victim.is_player()
                && !self.unit_base(victim).is_some_and(UnitBase::is_standing_up);
            if sitting_crit {
                crit = true;
                let bonus = self.apply_spell_mod(
                    caster,
                    spell,
                    spellmod::CRIT_DAMAGE_BONUS,
                    damage_f,
                    true,
                    applied_mods.as_deref_mut(),
                );
                damage_f += bonus;
            } else {
                let crit_chance = if spell.dmg_class == dmg_class::MAGIC {
                    self.spell_crit_percent(caster, victim, spell, applied_mods.as_deref_mut())
                } else {
                    self.melee_spell_crit_chance(caster, victim, spell, applied_mods.as_deref_mut())
                };
                let roll = self.spell_rng().frand01() * 100.0;
                if roll < crit_chance {
                    crit = true;
                    let base_bonus = if spell.dmg_class == dmg_class::MAGIC {
                        damage_f / 2.0
                    } else {
                        damage_f
                    };
                    let bonus = self.apply_spell_mod(
                        caster,
                        spell,
                        spellmod::CRIT_DAMAGE_BONUS,
                        base_bonus,
                        true,
                        applied_mods.as_deref_mut(),
                    );
                    damage_f += bonus;
                }
            }
        }

        // Armor after bonus+crit (mitigation stage),
        // NORMAL school only, direct damage only,
        // unless SPELL_CUSTOM_IGNORE_ARMOR (0x020,
        // `SpellCaster.cpp:1005`): periodic ticks never
        // call armor reduction (armor runs only in
        // melee damage), so periodic ticks (bleeds
        // included) bypass armor here, then ditheru.
        // (The oracle tests the NORMAL mask bit while
        // this gate tests school equality; multi-school
        // nuance rides with combat U2.)
        if damage_f > 0.0
            && spell.school == school::NORMAL
            && !dot
            && spell.custom & CUSTOM_IGNORE_ARMOR == 0
        {
            let victim_armor = self.unit_resistance(victim, school::NORMAL);
            // Caster armor penetration (live 123
            // NORMAL-mask sum, `SpellCaster.cpp:856-858`),
            // hoisted above the rng borrows.
            let penetration = self.total_aura_modifier(
                caster,
                aura_type::MOD_TARGET_RESISTANCE,
                Some(1 << school::NORMAL),
            );
            damage_f = mangos_spells::armor_reduced_damage(
                damage_f,
                victim_armor,
                penetration,
                self.unit_level(caster),
            );
        }
        #[allow(clippy::cast_possible_truncation)]
        let mut damage = if damage_f > 0.0 {
            mangos_spells::ditheru(damage_f, self.spell_rng()) as i32
        } else {
            0
        };

        // Partial resist: skipped for the NORMAL school,
        // binary spells and ignore-resistances; negative
        // resistance chance (vulnerability) still
        // amplifies.
        let mut resisted: i32 = 0;
        if damage > 0 && spell.school != school::NORMAL {
            let can_resist =
                !spell_is_binary(spell) && spell.attributes_ex4 & ATTR_EX4_IGNORE_RESISTANCES == 0;
            let resist_chance = self.spell_resist_chance(caster, victim, spell.school, true);
            if can_resist || resist_chance < 0.0 {
                let multiplier = resist_multiplier_outcome(
                    resist_chance,
                    aura_holder.is_some(),
                    spell.id,
                    self.spell_rng(),
                );
                let raw = damage as f32 * multiplier;
                #[allow(clippy::cast_possible_truncation)]
                {
                    resisted = if raw >= 0.0 {
                        mangos_spells::ditheru(raw, self.spell_rng()) as i32
                    } else {
                        -(mangos_spells::ditheru(-raw, self.spell_rng()) as i32)
                    };
                }
                damage -= resisted;
            }
        }

        if damage <= 0 && resisted <= 0 {
            return;
        }
        #[allow(clippy::cast_possible_truncation)]
        let final_damage = damage.max(0) as u32;
        #[allow(clippy::cast_possible_truncation)]
        let final_resisted = resisted.max(0) as u32;
        self.send_damage_log(
            caster,
            victim,
            spell,
            final_damage,
            final_resisted,
            crit,
            aura_holder,
        );
        if final_damage > 0 {
            let facts = Self::spell_threat_facts(spell, crit);
            self.deal_damage_school(
                caster,
                victim,
                final_damage,
                aura_holder.is_some(),
                spell.school,
                Some(facts),
            );
        }
        // Proc raise for the landed hit (raised with
        // the spell's proc info).
        if let Some(ctx) = proc_ctx {
            let ex = if final_damage == 0 {
                proc_ex::MISS
            } else if crit {
                proc_ex::CRITICAL_HIT
            } else {
                proc_ex::NORMAL_HIT
            };
            self.raise_damage_procs(
                caster,
                victim,
                Some(spell.id),
                ctx,
                ex,
                final_damage,
                final_damage + final_resisted,
            );
        }
    }

    /// Heal-to-max-health base: the caster's max
    /// health (the victim's when the caster unit is
    /// unavailable), through the done/taken percent
    /// modifiers only — no spellpower benefit, unlike
    /// `spell_healing_bonus_done`.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn heal_max_health_value(&self, caster: ObjectGuid, victim: ObjectGuid) -> f32 {
        let base = if self.unit_is_alive(caster) {
            self.unit_value_u32(caster, offsets::UNIT_FIELD_MAXHEALTH)
        } else {
            self.unit_value_u32(victim, offsets::UNIT_FIELD_MAXHEALTH)
        } as f32;
        let mut value =
            base * self.total_aura_multiplier(caster, aura_type::MOD_HEALING_DONE_PERCENT, None);
        let minval = self.max_aura_modifier(victim, aura_type::MOD_HEALING_PCT, false);
        if minval != 0 {
            value *= (100.0 + minval as f32) / 100.0;
        }
        let maxval = self.max_aura_modifier(victim, aura_type::MOD_HEALING_PCT, true);
        if maxval != 0 {
            value *= (100.0 + maxval as f32) / 100.0;
        }
        value
    }

    /// Heal-spell log send: victim, caster, spell,
    /// amount, crit. Sent when the caster or the victim
    /// is a player; the campaign binds this log for
    /// heals health deltas cannot resolve.
    pub(crate) fn send_heal_log(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell: &SpellEntry,
        amount: u32,
        crit: bool,
    ) {
        let mut payload = PacketWriter::new();
        payload.write_bytes(&Self::packed_guid_bytes(victim));
        payload.write_bytes(&Self::packed_guid_bytes(caster));
        payload.write_u32_le(spell.id);
        payload.write_u32_le(amount);
        payload.write_u8(u8::from(crit)); // critical
        let packet = WorldPacket::with_body(op::SMSG_SPELLHEALLOG, payload.into_vec());
        self.broadcast_movement(caster, &packet);
    }

    /// Health increase clamped to max. Callers that
    /// model direct heals emit the heal log via
    /// `send_heal_log`.
    pub(crate) fn heal_unit(&mut self, target: ObjectGuid, amount: u32) {
        if amount == 0 {
            return;
        }
        let current = self.unit_value_u32(target, offsets::UNIT_FIELD_HEALTH);
        let max = self.unit_value_u32(target, offsets::UNIT_FIELD_MAXHEALTH);
        if let Some(u) = self.unit_base_mut(target) {
            u.set_health((current + amount).min(max));
        }
    }

    /// `spell_threat` row (`SpellMgr.h:94`); `None`
    /// when the spell has no bonus-threat entry.
    pub(crate) fn spell_threat_entry(&self, spell_id: u32) -> Option<SpellThreatEntry> {
        self.stores.spells.threats.get(&spell_id).copied()
    }

    /// Damage/heal threat multiplier
    /// (`SpellMgr.h:425`); 1.0 without a row.
    pub(crate) fn spell_threat_multiplier(&self, spell_id: u32) -> f32 {
        self.spell_threat_entry(spell_id)
            .map_or(1.0, |entry| entry.multiplier)
    }

    /// Threat-manager spell facts for `spell`
    /// (`ThreatManager.cpp:35` `CalcThreat` inputs):
    /// school mask plus the no-threat gates
    /// (`SPELL_ATTR_EX_NO_THREAT`, `0x400`;
    /// `SPELL_ATTR_EX4_NO_HELPFUL_THREAT`, `0x8`).
    pub(crate) fn threat_spell_for(spell: &SpellEntry) -> ThreatSpell {
        ThreatSpell {
            id: spell.id,
            #[allow(clippy::cast_possible_wrap)]
            school_mask: 1u32 << spell.school,
            no_threat: spell.attributes_ex & 0x400 != 0,
            no_helpful_threat: spell.attributes_ex4 & 0x8 != 0,
        }
    }

    /// Caster attack power for the threat attack type
    /// (`Unit.cpp:839` damage threat,
    /// `Spell.cpp:5370` `HandleThreatSpells` ap bonus):
    /// ranged reads the ranged fields, else melee.
    pub(crate) fn caster_attack_power(&self, caster: ObjectGuid, ranged: bool) -> f32 {
        self.unit_base(caster)
            .map_or(0.0, |u| u.total_attack_power(usize::from(ranged) * 2))
    }

    /// Direct-heal threat assist (`Spell.cpp:1515`): the
    /// heal gain times the class modifier (paladin
    /// 0.25, else 0.5 — `CLASS_PALADIN == 2`) times
    /// the spell-threat multiplier, divided over every
    /// creature whose threat list holds the victim
    /// (`HostileRefManager::threatAssist`,
    /// `HostileRefManager.cpp:56`). Periodic ticks
    /// use `periodic_tick_threat_assist` (flat 0.5, no
    /// class mod). The no-helpful-threat gate rides
    /// the threat spell facts, like the oracle's
    /// early return.
    pub(crate) fn heal_threat_assist(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        gain: f32,
        spell: &SpellEntry,
    ) {
        const CLASS_PALADIN: u32 = 2;
        if gain <= 0.0 {
            return;
        }
        if !self.unit_is_alive(caster) || !self.unit_is_alive(victim) {
            return;
        }
        let class = self.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0) >> 8 & 0xFF;
        let class_mod = if class == CLASS_PALADIN { 0.25 } else { 0.5 };
        let mut threat = gain * class_mod * self.spell_threat_multiplier(spell.id);
        threat = self.apply_spell_mod(caster, spell, spellmod::THREAT, threat, false, None);
        self.assist_threat(caster, victim, threat, spell);
    }

    /// Divided assist fan-out (`HostileRefManager.cpp:56`
    /// `threatAssist`): `threat` split over every
    /// creature whose threat list holds `victim`,
    /// credited to `healer`. Empty hater sets and
    /// non-positive threat are no-ops.
    /// Periodic tick threat assist
    /// (`SpellAuras.cpp:5944` heal, `:6109` non-mana
    /// energize): flat 0.5 with no class modifier
    /// (unlike direct heals) times the spell-threat
    /// multiplier, spellmod-scaled. Mana energize
    /// ticks never assist (1.9 rule).
    pub(crate) fn periodic_tick_threat_assist(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        gain: f32,
        spell: &SpellEntry,
    ) {
        if gain <= 0.0 {
            return;
        }
        let mut threat = gain * 0.5 * self.spell_threat_multiplier(spell.id);
        threat = self.apply_spell_mod(caster, spell, spellmod::THREAT, threat, false, None);
        self.assist_threat(caster, victim, threat, spell);
    }

    pub(crate) fn assist_threat(
        &mut self,
        healer: ObjectGuid,
        victim: ObjectGuid,
        threat: f32,
        spell: &SpellEntry,
    ) {
        const ATTR_EX4_NO_HELPFUL_THREAT: u32 = 0x8;
        if threat <= 0.0 || spell.attributes_ex4 & ATTR_EX4_NO_HELPFUL_THREAT != 0 {
            return;
        }
        if !self.unit_is_alive(healer) || !self.unit_is_alive(victim) {
            return;
        }
        let haters: Vec<ObjectGuid> = self
            .ai
            .iter()
            .filter(|(_, ai)| ai.threat.find_reference(victim).is_some())
            .map(|(guid, _)| *guid)
            .collect();
        if haters.is_empty() {
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let each = threat / haters.len() as f32;
        let facts = Self::threat_spell_for(spell);
        for hater in haters {
            if self.unit_is_alive(hater) {
                self.add_threat_full(hater, healer, each, false, facts.school_mask, &facts, true);
            }
        }
    }

    /// Bonus-threat spells (`Spell.cpp:5347`
    /// `HandleThreatSpells`, immediate phase before
    /// effects): flat entry threat plus the ap-bonus
    /// times caster attack power, positive for the
    /// heal-style assist fan-out, negative for direct
    /// adds. Positivity is the whole-spell positive
    /// subset (`SpellEntry.cpp:795`, S9e).
    pub(crate) fn handle_threat_spells(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victims: &[ObjectGuid],
    ) {
        let Some(entry) = self.spell_threat_entry(spell.id) else {
            return;
        };
        if entry.threat == 0.0 && entry.ap_bonus == 0.0 {
            return;
        }
        if !self.unit_is_alive(caster) {
            return;
        }
        let ranged = spell.dmg_class == dmg_class::RANGED;
        let mut threat = entry.threat + entry.ap_bonus * self.caster_attack_power(caster, ranged);
        threat = self.apply_spell_mod(caster, spell, spellmod::THREAT, threat, false, None);
        if threat == 0.0 {
            return;
        }
        let facts = Self::threat_spell_for(spell);
        if spell.is_positive_spell() {
            for victim in victims {
                if self.unit_is_alive(*victim) {
                    self.assist_threat(caster, *victim, threat, spell);
                }
            }
        } else {
            for victim in victims {
                if victim.is_creature() && self.unit_is_alive(*victim) {
                    self.add_threat_full(
                        *victim,
                        caster,
                        threat,
                        false,
                        facts.school_mask,
                        &facts,
                        false,
                    );
                }
            }
        }
    }

    /// Non-melee damage log body: packed target,
    /// packed caster, spell, damage, school, absorb,
    /// resist, periodic flag, unused, blocked, u32 hit
    /// info, extend flag. The periodic branch rides
    /// `SMSG_PERIODICAURALOG` instead.
    #[allow(clippy::too_many_arguments)]
    fn non_melee_damage_body(
        victim_packed: &[u8],
        caster_packed: &[u8],
        spell_id: u32,
        damage: u32,
        school: u8,
        absorb: u32,
        resisted: u32,
        crit: bool,
    ) -> Vec<u8> {
        let mut payload = PacketWriter::new();
        payload.write_bytes(victim_packed);
        payload.write_bytes(caster_packed);
        payload.write_u32_le(spell_id);
        payload.write_u32_le(damage);
        payload.write_u8(school);
        payload.write_u32_le(absorb);
        payload.write_u32_le(resisted);
        payload.write_u8(0); // periodicLog: direct hit
        payload.write_u8(0); // unused
        payload.write_u32_le(0); // blocked
        payload.write_u32_le(if crit { SPELL_HIT_TYPE_CRIT } else { 0 });
        payload.write_u8(0); // extend flag
        payload.into_vec()
    }

    /// Periodic damage log body (`Unit.cpp:4373-4384`):
    /// packed target, packed caster, spell, count=1,
    /// aura type, damage, school, absorb, resisted.
    /// The school field is the raw `School` index
    /// (`uint32(aura->GetSpellProto()->School)`), not
    /// the bitmask.
    fn periodic_damage_body(
        victim_packed: &[u8],
        caster_packed: &[u8],
        spell_id: u32,
        damage: u32,
        school: u32,
        resisted: u32,
    ) -> Vec<u8> {
        let mut payload = PacketWriter::new();
        payload.write_bytes(victim_packed);
        payload.write_bytes(caster_packed);
        payload.write_u32_le(spell_id);
        payload.write_u32_le(1);
        payload.write_u32_le(aura_type::PERIODIC_DAMAGE);
        payload.write_u32_le(damage);
        payload.write_u32_le(school);
        payload.write_u32_le(0); // absorb
        payload.write_u32_le(resisted);
        payload.into_vec()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn send_damage_log(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell: &SpellEntry,
        damage: u32,
        resisted: u32,
        crit: bool,
        aura_holder: Option<u32>,
    ) {
        if let Some(_holder) = aura_holder {
            // SMSG_PERIODICAURALOG rides the body above;
            // the school is the raw index, never the mask.
            let body = Self::periodic_damage_body(
                &Self::packed_guid_bytes(victim),
                &Self::packed_guid_bytes(caster),
                spell.id,
                damage,
                spell.school,
                resisted,
            );
            let packet = WorldPacket::with_body(op::SMSG_PERIODICAURALOG, body);
            self.broadcast_movement(caster, &packet);
        } else {
            #[allow(clippy::cast_possible_truncation)]
            let body = Self::non_melee_damage_body(
                &Self::packed_guid_bytes(victim),
                &Self::packed_guid_bytes(caster),
                spell.id,
                damage,
                spell.school as u8,
                0,
                resisted,
                crit,
            );
            let packet = WorldPacket::with_body(op::SMSG_SPELLNONMELEEDAMAGELOG, body);
            self.broadcast_movement(caster, &packet);
        }
    }

    /// `SendEnergizeSpellLog` (`SpellCaster.cpp:789-806`,
    /// live at 1.12.1: the build gate is `> 1.9.4`):
    /// packed victim, packed caster, spell id, power
    /// type u32, amount u32, broadcast to the set
    /// (`broadcast_movement` is the `SendMessageToSet`
    /// equivalent). The caller passes the signed amount
    /// wrapping to u32 exactly like the oracle's
    /// `uint32 Damage` parameter.
    pub(crate) fn send_energize_spell_log(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell_id: u32,
        power_type: u32,
        amount: u32,
    ) {
        let mut payload = PacketWriter::new();
        payload.write_bytes(&Self::packed_guid_bytes(victim));
        payload.write_bytes(&Self::packed_guid_bytes(caster));
        payload.write_u32_le(spell_id);
        payload.write_u32_le(power_type);
        payload.write_u32_le(amount);
        let packet = WorldPacket::with_body(op::SMSG_SPELLENERGIZELOG, payload.into_vec());
        self.broadcast_movement(caster, &packet);
    }

    /// Rage reward: rage from direct damage dealt, or
    /// from damage taken while surviving it. Power is
    /// stored in tenths, hence the final `* 10`
    /// conversion.
    pub(crate) fn reward_rage(&mut self, player_guid: ObjectGuid, damage: u32, attacker: bool) {
        if damage == 0 || !player_guid.is_player() {
            return;
        }
        let Some(player) = self.players.get(&player_guid).map(|entry| &entry.player) else {
            return;
        };
        if u32::from(player.unit.power_type()) != power::RAGE {
            return;
        }
        let berserker_rage = !attacker
            && player.unit.auras.iter().any(|holder| {
                holder.spell_id == SPELL_BERSERKER_RAGE && holder.effects[0].is_some()
            });
        let amount = rage_reward_amount(
            player.unit.level(),
            damage,
            attacker,
            berserker_rage,
            self.config.regen_rates.rage_income,
        );
        if amount == 0 {
            return;
        }
        if let Some(unit) = self.unit_base_mut(player_guid) {
            let current = unit.power(mangos_entities::unit::POWER_RAGE);
            let max = unit.max_power(mangos_entities::unit::POWER_RAGE);
            unit.set_power(
                mangos_entities::unit::POWER_RAGE,
                current.saturating_add(amount).min(max),
            );
        }
    }

    /// Health application + combat flag + death.
    /// `is_dot` is the DOT arm (periodic ticks never
    /// push back or cancel casts).
    pub(crate) fn deal_damage(
        &mut self,
        attacker: ObjectGuid,
        victim: ObjectGuid,
        damage: u32,
        is_dot: bool,
    ) {
        self.deal_damage_school(attacker, victim, damage, is_dot, 0, None);
    }

    /// Spell-threat facts for the damage-threat arm
    /// (`Unit.cpp:839`): the spell whose multiplier and
    /// threat spellmod scale the dealt damage, plus the
    /// roll crit flag.
    pub(crate) fn spell_threat_facts(spell: &SpellEntry, crit: bool) -> (ThreatSpell, bool) {
        (Self::threat_spell_for(spell), crit)
    }

    /// `deal_damage` with the damage school (absorb
    /// mask matching); melee/script paths use NORMAL.
    /// `threat_spell` carries the spell-threat facts
    /// for spell-damage threat (`Unit.cpp:839`:
    /// damage times the spell-threat multiplier,
    /// spellmod-scaled); `None` keeps the 1:1 white/
    /// script threat.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(crate) fn deal_damage_school(
        &mut self,
        attacker: ObjectGuid,
        victim: ObjectGuid,
        mut damage: u32,
        is_dot: bool,
        school_id: u32,
        threat_spell: Option<(ThreatSpell, bool)>,
    ) {
        if damage == 0 {
            return;
        }
        // Damage-immunity backstop (melee/script
        // funnels; spell paths resolve immunity before
        // their damage logs).
        #[allow(clippy::cast_possible_wrap)]
        if self.is_immune_to_damage(victim, 1i32 << school_id, None) {
            return;
        }
        if victim.is_creature() {
            if attacker != victim {
                self.creature_script_attacked_by(victim, attacker);
            }
            // The damage-taken script hook may rewrite the amount.
            let mut scripted = damage;
            self.creature_script_damage_taken(victim, attacker, &mut scripted);
            damage = scripted;
            if damage == 0 {
                return;
            }
            // Loot tap (before absorb/kill resolution).
            self.tap_creature(victim, attacker);
        }
        // Invincibility-HP floor.
        let mut damage = damage;
        if victim.is_creature()
            && let Some(threshold) = self
                .ai
                .get(&victim)
                .map(|ai| ai.invincibility_hp)
                .filter(|t| *t > 0)
        {
            let current = self.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
            if current <= threshold {
                return;
            }
            damage = damage.min(current - threshold);
            if damage == 0 {
                return;
            }
        }
        // School-absorb pools (absorbed before health;
        // a holder drops when its pool is spent).
        let absorbed_full;
        {
            #[allow(clippy::cast_possible_wrap)]
            let mask = 1i32 << school_id;
            let mut spent_holders: Vec<u32> = Vec::new();
            if let Some(u) = self.unit_base_mut(victim) {
                for holder in &mut u.auras {
                    if damage == 0 {
                        break;
                    }
                    for eff in holder.effects.iter_mut().flatten() {
                        if eff.aura_type == aura_type::SCHOOL_ABSORB
                            && eff.misc_value & mask != 0
                            && eff.amount > 0
                        {
                            #[allow(clippy::cast_possible_truncation)]
                            let take = damage.min(eff.amount as u32);
                            #[allow(clippy::cast_possible_wrap)]
                            {
                                eff.amount -= take as i32;
                            }
                            damage -= take;
                            if eff.amount == 0 {
                                spent_holders.push(holder.spell_id);
                            }
                            if damage == 0 {
                                break;
                            }
                        }
                    }
                }
            }
            absorbed_full = damage == 0;
            for spell_id in spent_holders {
                self.remove_auras_due_to_spell(victim, spell_id);
            }
        }
        let now = self.now_ms;
        for guid in [attacker, victim] {
            if let Some(u) = self.unit_base_mut(guid) {
                let flags = u.values().get_u32(offsets::UNIT_FIELD_FLAGS);
                u.values()
                    .set_u32(offsets::UNIT_FIELD_FLAGS, flags | UNIT_FLAG_IN_COMBAT);
                u.last_combat_ms = now;
            }
        }
        let current = self.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
        let new_health = current.saturating_sub(damage);
        if let Some(u) = self.unit_base_mut(victim) {
            u.set_health(new_health);
        }
        // `UnitDamaged` (player victims): honor
        // damage history for `RewardHonorOnDeath`;
        // attacker resolves to the affecting player
        // (owner for pets/summons) or EMPTY.
        if victim.is_player() && victim != attacker {
            let affecting = if attacker.is_player() {
                attacker
            } else if let Some(owner) = self.pet_owner(attacker).filter(|g| g.is_player()) {
                owner
            } else if let Some(summoner) = self
                .summons
                .get(&attacker)
                .map(|st| st.summoner)
                .filter(|g| g.is_player())
            {
                summoner
            } else {
                ObjectGuid::EMPTY
            };
            if let Some(u) = self.unit_base_mut(victim) {
                u.record_damage_taken(affecting, damage, now);
            }
        }
        // Rage from direct damage dealt (`DealDamage`
        // attacker arm). The amount is the post-absorb
        // damage, matching the value reaching health.
        if !is_dot && attacker != victim {
            self.reward_rage(attacker, damage, true);
        }
        if absorbed_full {
            // Fully absorbed: combat + pushback above
            // still apply; no kill/threat.
            if !is_dot {
                self.delay_spell_at_damage(attacker, victim);
            }
            return;
        }
        // Damage taken while casting: damage-cancels
        // interrupts, else delayed pushback.
        if !is_dot {
            self.delay_spell_at_damage(attacker, victim);
        }
        if new_health == 0 {
            self.kill_unit(victim, Some(attacker));
            return;
        }
        // Rage from damage received, only in the
        // non-lethal branch.
        if victim.is_player() && victim != attacker {
            self.reward_rage(victim, damage, false);
        }
        // Attacked-by: creature victims take threat
        // and engage. Spell damage scales by the
        // spell-threat multiplier and the threat
        // spellmod (`Unit.cpp:839`,
        // `ThreatManager.cpp:35`); white/script damage
        // stays 1:1.
        if victim.is_creature() && attacker != victim && self.unit_is_alive(attacker) {
            let kind_basic = self
                .creatures
                .get(&victim)
                .is_some_and(Self::ai_kind_is_basic);
            if kind_basic {
                if !self.ai_in_combat(victim) {
                    self.enter_combat(victim, attacker);
                }
                #[allow(clippy::cast_precision_loss)]
                if let Some((facts, crit)) = threat_spell {
                    let mut threat = damage as f32 * self.spell_threat_multiplier(facts.id);
                    if let Some(spell) = self.stores.spells.get(facts.id) {
                        let spell = spell.clone();
                        threat = self.apply_spell_mod(
                            attacker,
                            &spell,
                            spellmod::THREAT,
                            threat,
                            false,
                            None,
                        );
                    }
                    self.add_threat_full(
                        victim,
                        attacker,
                        threat,
                        crit,
                        facts.school_mask,
                        &facts,
                        false,
                    );
                } else {
                    self.add_threat(victim, attacker, damage as f32);
                }
            }
        }
    }

    /// Death: state, cleanup, respawn scheduling.
    /// Public: GM-kill and live death-flow probes
    /// enter here.
    #[allow(clippy::too_many_lines)]
    pub fn kill_unit(&mut self, victim: ObjectGuid, killer: Option<ObjectGuid>) {
        let is_creature = victim.is_creature();
        if let Some(killer) = killer
            && self.unit_is_alive(victim)
            && killer != victim
        {
            self.raise_kill_proc(killer, victim);
        }
        if let Some(u) = self.unit_base_mut(victim) {
            if !u.is_alive() {
                return;
            }
            u.death_state = DeathState::JustDied;
            u.set_health(0);
            // Death clears the healthless-20% aura-state
            // bit (`SetDeathState`, `Unit.cpp:7463`; the
            // 15/10/5% bits stay unmodeled).
            u.set_healthless_20_flag(false);
        }
        // Death interrupts the victim's own non-melee cast
        // (`Unit::SetDeathState`, `Unit.cpp:7424-7430` →
        // `InterruptNonMeleeSpells(false)`): a PREPARING
        // cancel resets that spell's GCD category
        // (`Spell::cancel`, `Spell.cpp:3632` via `ResetGCD`
        // `SpellCaster.cpp:2273-2283`, mirrored in
        // `cancel_cast`). Channeling casts keep the
        // dedicated quiet-close arm below.
        if self.casts.get(&victim).is_some_and(|c| !c.channeling) {
            self.interrupt_non_melee_spells(victim, false, 0);
        }
        if is_creature {
            // Death-state set arms the corpse decay timer
            // and promotes to `CORPSE` in the same call
            // (flying falling-state unmodeled); without
            // this the corpse fails the alive-viewer
            // grid rule on the next visibility scan
            // and despawns instantly, unlootable.
            if let Some(c) = self.creatures.get_mut(&victim) {
                c.corpse_decay_timer = if c.info.despawn_instantly() {
                    1
                } else {
                    i64::from(c.corpse_delay) * 1000
                };
                c.unit.death_state = DeathState::Corpse;
            }
        }
        if victim.is_player() {
            // Reward honor on death (player-victim arm).
            self.reward_honor_on_death(victim);
            if self.bg.is_none() {
                // Player kill (just-died → corpse one
                // update later): repop timer, durability,
                // reclaim-delay ladder.
                self.kill_player(victim, killer);
            } else if let Some(u) = self.unit_base_mut(victim) {
                // Battlegrounds keep their spirit-guide
                // ghost wave, which consumes `DEAD`.
                u.death_state = DeathState::Dead;
            }
        }
        // Kill XP (rewards precede the AI death hooks
        // as well).
        if is_creature {
            self.reward_kill_xp(victim, killer);
            // Kill reputation (runs between honor and XP
            // in the single-player reward path; grouped
            // with XP here, after it).
            self.reward_kill_reputation(victim, killer);
            self.quest_kill_credit(victim, killer);
            // Corpse loot generation (generated before
            // just-died hooks).
            self.generate_creature_loot(victim, killer);
            // Just-died skinnable flag.
            self.set_skinnable_on_kill(victim);
        }
        // EventAI death/kill hooks run while the AI
        // state still exists (`JustDied`/`KilledUnit`).
        self.eventai_on_death(victim, killer);
        if victim.is_player() {
            self.instance_on_player_death(victim);
        }
        // BG kill scoring (no-op off BG maps).
        if self.bg.is_some() {
            if victim.is_player() {
                self.bg_handle_kill_player(victim, killer);
            } else if victim.is_creature() {
                self.bg_handle_kill_unit(victim, killer);
            }
        }
        // Killed-unit hook fires for any victim type;
        // bodies gate on player victims themselves.
        if let Some(k) = killer
            && k != victim
            && k.is_creature()
        {
            self.creature_script_killed_unit(k, victim);
        }
        if is_creature {
            self.instance_on_creature_death(victim);
            self.go_ai_summoned_creature_just_died(victim);
            // Escort/follower just-died quest-fail arm.
            self.escort_on_just_died(victim);
            self.creature_script_just_died(victim, killer);
            self.creature_script_summoned_creature_just_died(victim);
            if let Some(summoner) = self.summons.get(&victim).map(|st| st.summoner)
                && summoner.is_creature()
            {
                self.eventai_process_type(
                    summoner,
                    mangos_scripts_engine::event_type::SUMMONED_JUST_DIED,
                    Some(victim),
                );
            }
        }
        // Death ends a channel: strip the target-side
        // holders and clear the channel fields (no
        // channel packets to the dead; own holders go
        // with `remove_all_auras` below).
        if let Some(cast) = self.casts.remove(&victim)
            && cast.channeling
        {
            // CL quiet close on death (S11/JEF-222): the bar
            // ends without finishing and without an interrupt —
            // no red flash for a dead caster.
            self.push_cl_event(victim, cl::ClEventKind::Stop { interrupted: false });
            if let CastTarget::Unit(target) = cast.target
                && target != victim
            {
                self.remove_auras_by_caster_spell(target, cast.spell_id, victim);
            }
            if let Some(u) = self.unit_base_mut(victim) {
                let values = u.values();
                values.set_u64(offsets::UNIT_FIELD_CHANNEL_OBJECT, 0);
                values.set_u32(offsets::UNIT_CHANNEL_SPELL, 0);
            }
        }
        self.attack_stop(victim);
        self.ai.remove(&victim);
        // Kill fan-out (C++ `deleteReferences`,
        // Unit.cpp:1136): the dead victim's row leaves
        // every surviving table too; absent rows no-op
        // and a current-victim hit clears itself
        // (manager.rs:262-265). The own-table half is
        // the `ai.remove` above (C++
        // `DeleteThreatList`, Unit.cpp:1184).
        for ai in self.ai.values_mut() {
            ai.threat.remove_reference(victim);
        }
        // Death spares passive + death-persistent holders (C++
        // `Unit::RemoveAllAurasOnDeath`, `Objects/Unit.cpp:4180`;
        // JEF-499a) instead of stripping everything.
        self.remove_all_auras_on_death(victim);
        self.stop_moving(victim);
        if let Some(mut master) = self.motion.remove(&victim) {
            master.clear(self, victim);
            self.motion.entry(victim).or_insert(master);
        }
        if is_creature {
            if self.is_pet(victim) {
                // Pet corpses persist for revive until
                // unsummoned (no DB respawn, no decay).
            } else if self.summons.contains_key(&victim) {
                // Temp summons never hit the DB respawn
                // path: the corpse is removed by the
                // summon lifecycle.
                let state = self.summons.remove(&victim);
                let corpse_delay = match state.as_ref().map(|st| st.kind) {
                    Some(5) => 0,
                    Some(_) => state.map_or(60_000, |st| u64::from(st.despawn_delay_ms).max(1)),
                    None => 60_000,
                };
                self.despawns_due
                    .insert(victim, (u64::from(self.now_ms) + corpse_delay, u32::MAX));
            } else {
                let delay = self.creatures.get(&victim).map_or(0, |c| c.respawn_delay);
                let when = self.now_unix + u64::from(delay);
                self.respawns_due.insert(victim, when);
                self.events.push(MapEvent::StoreCreatureRespawn {
                    guid_low: victim.counter(),
                    respawn_time: when,
                    map_id: self.map_id,
                    instance_id: self.creature_respawn_key(victim.counter()),
                });
            }
        }
        self.events.push(MapEvent::UnitDied {
            guid: victim,
            killer,
        });
    }

    /// Corpse decay tick: count the decay timer
    /// down; on expiry remove the corpse — state
    /// `DEAD` (invisible to the alive-viewer grid
    /// rule) and any unlooted loot is gone. The
    /// respawn-time removal arm is covered by
    /// `update_respawns` re-materializing the spawn.
    /// Dead-by-default corpses never decay.
    pub(crate) fn update_corpse_decay(&mut self, diff_ms: u32) {
        let diff = i64::from(diff_ms);
        // F6 (JEF-290 S19e appendix): the corpse-AI tick runs for every
        // corpse each pass (oracle `UpdateAI_corpse`, `Creature.cpp:843`),
        // so the guids are collected first (dispatcher takes `&mut`).
        let corpses: Vec<ObjectGuid> = self
            .creatures
            .iter()
            .filter(|(_, c)| c.unit.death_state == DeathState::Corpse && !c.is_dead_by_default)
            .map(|(g, _)| *g)
            .collect();
        let mut expired = Vec::new();
        for guid in corpses {
            // F6: `creature_script_corpse_update` dispatch.
            self.creature_script_corpse_update(guid, diff_ms);
            let decayed = if let Some(c) = self.creatures.get_mut(&guid) {
                if c.corpse_decay_timer <= diff {
                    true
                } else {
                    c.corpse_decay_timer -= diff;
                    false
                }
            } else {
                false
            };
            if decayed {
                expired.push(guid);
            }
        }
        for guid in expired {
            // F6: `creature_script_corpse_removed` dispatch fires while
            // the corpse still exists; an arm may despawn it outright
            // (Timmy `DeleteLater`), so the promotion is skipped when the
            // corpse is already gone.
            self.creature_script_corpse_removed(guid);
            if !self.creatures.contains_key(&guid) {
                continue;
            }
            if let Some(creature) = self.creatures.get_mut(&guid) {
                creature.corpse_decay_timer = 0;
                creature.unit.death_state = DeathState::Dead;
            }
            // Same drops as the respawn path (loot,
            // taps, skinning timer/flag, open windows).
            self.clear_loot_for_creature(guid);
        }
    }

    /// Respawn due creatures (re-materialization).
    pub(crate) fn update_respawns(&mut self) {
        let now = self.now_unix;
        let due: Vec<ObjectGuid> = self
            .respawns_due
            .iter()
            .filter(|&(_, &when)| when <= now)
            .map(|(&g, _)| g)
            .collect();
        for guid in due {
            self.respawns_due.remove(&guid);
            // `spawn_creature` re-materializes from the DB
            // spawn row, replaces the corpse in the
            // creature map and re-initializes motion.
            self.spawn_creature(guid.counter(), &RespawnTimes::default());
            // `TEMPFACTION_RESTORE_RESPAWN` (`Creature::Respawn`,
            // `Creature.cpp:2177`): the re-materialized template
            // faction is already fresh, but the stale staged
            // record must go so a later restore cannot replay it.
            // S16 (D31).
            if self.temp_faction_flags_of(guid) & crate::state::TEMPFACTION_RESTORE_RESPAWN != 0 {
                self.clear_temporary_faction(guid);
            }
            // Re-materialization replaces the corpse viewers
            // may still track: evict it so the respawn is not
            // stuck in the tracked-but-stale state where
            // per-tick values never reach it and scans no-op.
            // Nearby viewers are flagged for rescan so the
            // respawn creates promptly even when nobody moves
            // (map updates revisit active cells every tick,
            // while scans here otherwise run on movement).
            if let Some(pos) = self.unit_position(guid) {
                let radius = self.config.visibility_distance
                    + self.config.grey_unit.max(self.config.grey_object);
                let watchers: Vec<ObjectGuid> = self
                    .players
                    .iter()
                    .filter(|(_, e)| {
                        e.visible.contains(&guid)
                            || crate::visibility::dist2d(e.player.unit.world.position(), pos)
                                <= radius
                    })
                    .map(|(g, _)| *g)
                    .collect();
                for watcher in watchers {
                    if self
                        .players
                        .get(&watcher)
                        .is_some_and(|e| e.visible.contains(&guid))
                    {
                        if let Some(entry) = self.players.get_mut(&watcher) {
                            entry.visible.remove(&guid);
                        }
                        let mut data = mangos_protocol::update_data::UpdateData::new();
                        data.add_out_of_range_guid(guid);
                        self.send_update_data(watcher, &mut data);
                    }
                    if let Some(entry) = self.players.get_mut(&watcher) {
                        entry.scan_due = true;
                    }
                }
            }
            self.creature_script_just_respawned(guid);
            self.events.push(MapEvent::ClearCreatureRespawn {
                guid_low: guid.counter(),
                instance_id: self.creature_respawn_key(guid.counter()),
            });
        }
    }

    // ------------------------------------------------ hit/resist/crit math

    /// Spell-resist chance (fraction): base
    /// victim resistance plus the attacker's live
    /// spell-penetration aura sum
    /// (`MOD_TARGET_RESISTANCE`, school mask).
    #[allow(clippy::cast_precision_loss)]
    fn spell_resist_chance(
        &self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        school_id: u32,
        innate_resists: bool,
    ) -> f32 {
        let base_resistance = self.unit_resistance(victim, school_id) as f32;
        let penetration = self.total_aura_modifier(
            caster,
            aura_type::MOD_TARGET_RESISTANCE,
            Some(1 << school_id),
        );
        let mut chance = base_resistance + penetration as f32;
        if chance < 0.0 && base_resistance >= 0.0 {
            chance = 0.0;
        }
        if chance < 0.0 {
            // Magic vulnerability: skill = max(caster level*5, 100)
            // (`SpellCaster.cpp:622`, called on the caster; the
            // `:621` comment is stale). Raw caster level only: Rust
            // spell math has no world-boss effective level, so the
            // C++ `GetLevelForTarget` boss arm stays a named gap.
            let skill = (self.unit_level(caster) * 5).max(100) as f32;
            chance /= skill;
            return chance.max(-0.75);
        }
        let caster_level = self.unit_level(caster).max(1);
        if innate_resists && !victim.is_player() {
            #[allow(clippy::cast_possible_wrap)]
            let level_diff = self.unit_level(victim) as i32 - self.unit_level(caster) as i32;
            #[allow(clippy::cast_possible_truncation)]
            {
                chance += ((8.0 * level_diff as f32) * caster_level as f32 / 63.0) as i32 as f32;
            }
        }
        chance *= 0.15 / caster_level as f32;
        chance.clamp(0.0, 0.75)
    }

    /// Curse-driven resistance clamp
    /// (`Unit.cpp:8029-8030`
    /// `GetTotalResistanceValue`): auras (curses)
    /// cannot drag a non-vulnerable read below
    /// zero, but innate template vulnerability (a
    /// negative field, which `SpellCaster.cpp:619-628`
    /// still amplifies) passes through. NOT a naive
    /// `max(0)`: the `field >= 0` guard is the
    /// `!vulnerability` half of the C++ condition,
    /// with the Rust field (create + items, auras
    /// unfolded) standing in for create.
    fn clamp_resistance_read(field: i32, aura_sum: i32) -> i32 {
        let raw = field + aura_sum;
        if raw < 0 && field >= 0 { 0 } else { raw }
    }

    pub(crate) fn unit_resistance(&self, guid: ObjectGuid, school_id: u32) -> i32 {
        // Holy-at-read (JEF-517): C++ forces the holy
        // resistance to 0 at every refresh for players AND
        // creatures (`Player::UpdateResistances`,
        // `StatSystem.cpp:116-125 :120` ternary;
        // `Creature::UpdateResistances`, `:744-753 :748`
        // identical ternary; pets route through Creature,
        // `Pet::UpdateResistances`, `:995-1001`), bypassing
        // `GetTotalResistanceValue` entirely — composition
        // plus clamp never run for holy. The gate precedes
        // both here too, for every victim kind (totems
        // included: their no-op refresh, `Totem.h:51`,
        // leaves the same forced 0 all other creatures
        // spawn). No holy vulnerability arm can exist.
        if school_id == school::HOLY {
            return 0;
        }
        let index = offsets::UNIT_FIELD_RESISTANCES + school_id as u16;
        // Resist auras fold in at read (the client
        // resistance field is not refreshed with them
        // in this subset; recorded): the full
        // `GetTotalResistanceValue` composition
        // (`Unit.cpp:8006-8033`) over the field, which
        // stands in for create (plus items, auras
        // unfolded). `((field + base83) * base_pct142 +
        // total22 + excl143) * total_pct101`, with the
        // `TOTAL_PCT <= 0 -> 0` floor (`:8010-8011`).
        let field = i32::from_ne_bytes(self.unit_value_u32(guid, index).to_ne_bytes());
        let mask: i32 = 1 << school_id;
        let base = self.total_aura_modifier(guid, aura_type::MOD_BASE_RESISTANCE, Some(mask));
        let base_pct =
            self.total_aura_pct_guarded(guid, aura_type::MOD_BASE_RESISTANCE_PCT, Some(mask));
        let total = self.total_aura_modifier(guid, aura_type::MOD_RESISTANCE, Some(mask))
            + self.exclusive_resist_modifier(guid, mask);
        let total_pct =
            self.total_aura_pct_guarded(guid, aura_type::MOD_RESISTANCE_PCT, Some(mask));
        if total_pct <= 0.0 {
            return 0;
        }
        #[allow(clippy::cast_precision_loss)]
        let composed = ((field + base) as f32 * base_pct + total as f32) * total_pct;
        #[allow(clippy::cast_possible_truncation)]
        let trunc = composed as i32;
        Self::clamp_resistance_read(field, trunc.saturating_sub(field))
    }

    /// Total aura modifier: sum of holder effect
    /// amounts for one aura type, optionally filtered
    /// by misc-value bitmask (school masks for the
    /// damage family).
    pub(crate) fn total_aura_modifier(
        &self,
        guid: ObjectGuid,
        aura_type_id: u32,
        misc_mask: Option<i32>,
    ) -> i32 {
        self.aura_holders(guid)
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .filter(|e| {
                e.aura_type == aura_type_id && misc_mask.is_none_or(|mask| e.misc_value & mask != 0)
            })
            .map(|e| e.amount)
            .sum()
    }

    /// Total aura modifier with exact misc-value match
    /// (the oracle `GetTotalAuraModifierByMiscValue`
    /// used for mechanic/debuff resists, where the
    /// mask form would over-match).
    pub(crate) fn total_aura_modifier_exact(
        &self,
        guid: ObjectGuid,
        aura_type_id: u32,
        misc_value: i32,
    ) -> i32 {
        self.aura_holders(guid)
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .filter(|e| e.aura_type == aura_type_id && e.misc_value == misc_value)
            .map(|e| e.amount)
            .sum()
    }

    /// Total aura multiplier: product of
    /// `(100 + amount) / 100`.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn total_aura_multiplier(
        &self,
        guid: ObjectGuid,
        aura_type_id: u32,
        misc_mask: Option<i32>,
    ) -> f32 {
        self.aura_holders(guid)
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .filter(|e| {
                e.aura_type == aura_type_id && misc_mask.is_none_or(|mask| e.misc_value & mask != 0)
            })
            .map(|e| (100.0 + e.amount as f32) / 100.0)
            .product()
    }

    /// Guarded aura percent product: every holder effect
    /// amount runs through
    /// `apply_percent_mod_float_var` (the `-100 -> -99.99`
    /// guard, `Util.h:167-172`), exactly the oracle's
    /// per-application `BASE_PCT`/`TOTAL_PCT` update
    /// (`HandleStatModifier`, `Unit.cpp:7908-7911`).
    /// Unlike `total_aura_multiplier`, a lone `-100`
    /// yields the near-zero factor, never exactly `0`.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn total_aura_pct_guarded(
        &self,
        guid: ObjectGuid,
        aura_type_id: u32,
        misc_mask: Option<i32>,
    ) -> f32 {
        let mut product = 1.0f32;
        for effect in self
            .aura_holders(guid)
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .filter(|e| {
                e.aura_type == aura_type_id && misc_mask.is_none_or(|mask| e.misc_value & mask != 0)
            })
        {
            apply_percent_mod_float_var(&mut product, effect.amount as f32, true);
        }
        product
    }

    /// Exclusive-max resist `TOTAL_VALUE` under one school
    /// mask: the largest bonus plus the largest malus over
    /// aura-143 effects carrying the school bit, the rest
    /// dropped (`HandleAuraModResistanceExclusive`,
    /// `SpellAuras.cpp:4388-4399`: `bonusMax`/`malusMax`
    /// from `0`, per-effect extremes). Read-time max is
    /// the fixed point of the oracle's apply/remove swap
    /// (`:4402-4411`).
    pub(crate) fn exclusive_resist_modifier(&self, guid: ObjectGuid, misc_mask: i32) -> i32 {
        let mut bonus = 0;
        let mut malus = 0;
        for effect in self
            .aura_holders(guid)
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .filter(|e| {
                e.aura_type == aura_type::MOD_RESISTANCE_EXCLUSIVE && e.misc_value & misc_mask != 0
            })
        {
            if effect.amount > bonus {
                bonus = effect.amount;
            } else if effect.amount < malus {
                malus = effect.amount;
            }
        }
        bonus + malus
    }

    /// Total threat modifier for `hated`
    /// (`Unit::ApplyTotalThreatModifier`, `Unit.cpp:7515`
    /// over `Aura::HandleModThreat`,
    /// `SpellAuras.cpp:3777`): the per-school percent
    /// product, first school in the mask only, 1.0
    /// without a `MOD_THREAT` aura or a school. The
    /// apply-time handler restricts writers to players
    /// and bumps Arcane Shroud (26400, +2/rank level
    /// past 60) and Eye of Diminution (28862, +1) —
    /// both folded into the read here so the holder
    /// amount stays the proto value.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
    pub(crate) fn total_threat_modifier(&self, hated: ObjectGuid, school_mask: u32) -> f32 {
        if !hated.is_player() || school_mask == 0 {
            return 1.0;
        }
        let school = school_mask.trailing_zeros();
        if school >= 7 {
            return 1.0;
        }
        let mut product = 1.0f32;
        let mut found = false;
        let level = self.unit_level(hated);
        for holder in self.aura_holders(hated) {
            for eff in holder.effects.iter().flatten() {
                if eff.aura_type != aura_type::MOD_THREAT || eff.misc_value & (1i32 << school) == 0
                {
                    continue;
                }
                found = true;
                let mut amount = eff.amount;
                if level > 60 {
                    let over = level - 60;
                    if holder.spell_id == 26400 {
                        amount += 2 * over as i32;
                    } else if holder.spell_id == 28862 {
                        amount += over as i32;
                    }
                }
                product *= (100.0 + amount as f32) / 100.0;
            }
        }
        if found { product } else { 1.0 }
    }

    /// Magic spell hit chance as a percent
    /// (`MagicSpellHitChance`, `SpellCaster.cpp:516`):
    /// level-diff base, the resist-miss-chance
    /// spellmod, the victim attacker-spell-hit aura by
    /// school mask, the victim AoE-avoidance cut for
    /// area spells, the mechanic/debuff resists, and
    /// the attacker spell-hit aura. That aura sum IS
    /// the oracle `m_modSpellHitChance` field — its
    /// only writer is the aura-55 handler
    /// (`SpellAuras.cpp:4907`), so there is no separate
    /// ratings term in 1.12.
    #[allow(clippy::cast_precision_loss)]
    // `school::mask` is `1 << school` for the 7 schools (max 64):
    // the `i32` mask cast cannot wrap.
    #[allow(clippy::cast_possible_wrap)]
    pub(crate) fn magic_hit_chance(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell: &SpellEntry,
        applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        if spell.attributes_ex3 & ATTR_EX3_ALWAYS_HIT != 0 {
            return 100.0;
        }
        #[allow(clippy::cast_possible_wrap)]
        let level_dif = self.unit_level(victim) as i32 - self.unit_level(caster) as i32;
        let l_chance: i32 = if victim.is_player() { 7 } else { 11 };
        let mut hit = if level_dif < 3 {
            (96 - level_dif) as f32
        } else {
            (94 - (level_dif - 2) * l_chance) as f32
        };
        if hit < 22.0 {
            hit = 22.0;
        }
        hit = self.apply_spell_mod(
            caster,
            spell,
            spellmod::RESIST_MISS_CHANCE,
            hit,
            true,
            applied_mods,
        );
        // Victim attacker-spell-hit aura by school mask
        // (`SpellCaster.cpp:583`). The mask is `1 << school`
        // for the 7 schools (max 64), so the `i32` cast cannot wrap
        // (function-level `cast_possible_wrap` allow covers this).
        hit += self.total_aura_modifier(
            victim,
            aura_type::MOD_ATTACKER_SPELL_HIT_CHANCE,
            Some(school::mask(spell.school) as i32),
        ) as f32;
        // AoE avoidance on area spells
        // (`SpellCaster.cpp:588`).
        if spell.effects.iter().any(|e| {
            SpellEntry::is_area_effect_target(e.implicit_target_a)
                || SpellEntry::is_area_effect_target(e.implicit_target_b)
        }) {
            hit -= self.total_aura_modifier(victim, aura_type::MOD_AOE_AVOIDANCE, None) as f32;
        }
        // Mechanic resist (`SpellCaster.cpp:594`).
        #[allow(clippy::cast_possible_wrap)]
        if spell.mechanic != 0 {
            hit -= self.total_aura_modifier_exact(
                victim,
                aura_type::MOD_MECHANIC_RESISTANCE,
                spell.mechanic as i32,
            ) as f32;
        }
        // Debuff resist by dispel type
        // (`SpellCaster.cpp:606`).
        #[allow(clippy::cast_possible_wrap)]
        {
            hit -= self.total_aura_modifier_exact(
                victim,
                aura_type::MOD_DEBUFF_RESISTANCE,
                spell.dispel as i32,
            ) as f32;
        }
        // Attacker spell-hit aura
        // (`SpellCaster.cpp:611`): this sum is the
        // `m_modSpellHitChance` field itself (sole
        // writer: the aura-55 handler).
        hit += self.total_aura_modifier(caster, aura_type::MOD_SPELL_HIT_CHANCE, None) as f32;
        if spell_is_binary(spell) {
            hit *= 1.0 - self.spell_resist_chance(caster, victim, spell.school, false);
        }
        // Returns int hundredths clamped [100, 9900].
        #[allow(clippy::cast_possible_truncation)]
        let hundredths = (hit * 100.0) as i32;
        hundredths.clamp(100, 9900) as f32 / 100.0
    }

    /// Melee-spell hit chance as a percent
    /// (`MeleeSpellMissChance`, `SpellCaster.cpp:321`):
    /// sitting victims cannot be missed; the
    /// resist-miss-chance spellmod, the weapon-fit
    /// filtered hit aura (`StatSystem.cpp:473`
    /// `GetWeaponBasedAuraModifier`), and the victim
    /// attacker-hit aura cut the miss; the first 1% of
    /// hit is ignored deep in the red (`skillDiff <
    /// -10`, 1.12.1 rule). Caster weapon reads current
    /// through the combat-range/weapon-class gate (JEF-519;
    /// non-weapon spells read maxima) against current victim
    /// defense (`GetDefenseSkillValue`, JEF-502).
    /// Ordering is oracle-exact: the deep-red -1%
    /// rule sees only the caster-side bonus, then
    /// the victim aura lands.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn melee_spell_hit_chance(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell: &SpellEntry,
        applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        const SPELL_RANGE_IDX_COMBAT: u32 = 2;
        const ITEM_CLASS_WEAPON: i32 = 2;
        if spell.attributes_ex3 & ATTR_EX3_ALWAYS_HIT != 0 {
            return 100.0;
        }
        if !self.unit_base(victim).is_some_and(UnitBase::is_standing_up) {
            return 100.0;
        }
        // Caster weapon gate (`SpellCaster.cpp:381`, JEF-519):
        // combat-range or weapon-class spells read the current
        // weapon skill (ranged arm for ranged spells); every
        // other spell reads the level maxima. Victim defense
        // reads current (`GetDefenseSkillValue`, JEF-502:
        // `fullSkillDiff`, `SpellCaster.cpp:383`).
        let ranged = spell.dmg_class == dmg_class::RANGED;
        let caster_weapon = if spell.range_index == SPELL_RANGE_IDX_COMBAT
            || spell.equipped_item_class == ITEM_CLASS_WEAPON
        {
            self.attacker_weapon_skill(caster, if ranged { 2 } else { 0 })
        } else {
            self.skill_max_for_level(caster)
        };
        let skill_diff = caster_weapon - self.victim_defense_skill(victim, caster);
        let mut miss = if victim.is_player() {
            5.0 - skill_diff as f32 * 0.04
        } else if skill_diff < -10 {
            5.0 - skill_diff as f32 * 0.2
        } else {
            5.0 - skill_diff as f32 * 0.1
        };
        let victim_level = self.unit_level(victim);
        if !victim.is_player() && victim_level < 10 {
            miss *= victim_level as f32 / 10.0;
        }
        // Spellmod + hit-aura terms (`SpellCaster.cpp:340`).
        let mut bonus = self.apply_spell_mod(
            caster,
            spell,
            spellmod::RESIST_MISS_CHANCE,
            0.0,
            true,
            applied_mods,
        );
        bonus += self.weapon_hit_chance(caster, spell) as f32;
        if skill_diff < -10 && bonus > 0.0 {
            bonus -= 1.0;
        }
        bonus += self.total_aura_modifier(
            victim,
            if spell.dmg_class == dmg_class::RANGED {
                aura_type::MOD_ATTACKER_RANGED_HIT_CHANCE
            } else {
                aura_type::MOD_ATTACKER_MELEE_HIT_CHANCE
            },
            None,
        ) as f32;
        miss -= bonus;
        100.0 - miss.clamp(0.0, 60.0)
    }

    /// Spell crit from the maintained per-school store
    /// (`GetSpellCritPercent`, `Unit.h:439`) plus the roll-time
    /// victim and script terms, with the crit-chance spellmod
    /// applied over the total (`ApplySpellMod`,
    /// `SPELLMOD_CRITICAL_CHANCE`, `Unit.cpp:5479-5480` — the C++
    /// order: the mod scales the aura-inclusive value). The store
    /// carries intellect crit plus the aura-57 sum plus the
    /// school-masked aura-71 sum (JEF-505); the normal-school slot
    /// reads 0. Missing casters keep the old live arms (players
    /// 0.0, others flat 5.0).
    pub(crate) fn spell_crit_percent(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell: &SpellEntry,
        applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        let school = usize::try_from(spell.school)
            .unwrap_or(0)
            .min(MAX_SPELL_SCHOOL - 1);
        let stored = self
            .unit_base(caster)
            .map_or(if caster.is_player() { 0.0 } else { 5.0 }, |unit| {
                unit.spell_crit_chance[school]
            });
        #[allow(clippy::cast_possible_wrap)]
        let school_mask = 1i32 << school;
        // Victim attacker-spell-crit flat on non-positive spells
        // (`Unit::IsSpellCrit`, `Unit.cpp:5417-5421`; JEF-505).
        let mut chance = stored;
        if !spell.is_positive_spell() {
            #[allow(clippy::cast_precision_loss)]
            {
                chance += self.total_aura_modifier(
                    victim,
                    aura_type::MOD_ATTACKER_SPELL_CRIT_CHANCE,
                    Some(school_mask),
                ) as f32;
            }
        }
        // Scripted Shatter ranks on frozen victims
        // (`Unit.cpp:5424-5461`; JEF-505).
        chance += self.shatter_crit_bonus(caster, victim, spell);
        self.apply_spell_mod(
            caster,
            spell,
            spellmod::CRITICAL_CHANCE,
            chance,
            true,
            applied_mods,
        )
    }

    /// Melee/ranged-spell crit chance (`Unit::IsSpellCrit`
    /// melee/ranged arm, `Unit.cpp:5469-5475`): `GetUnitCriticalChance`
    /// (`Unit.cpp:2777-2820`) plus the live school-masked
    /// `MOD_SPELL_CRIT_CHANCE_SCHOOL` (71) sum, through the
    /// crit-chance spellmod (`Player.cpp:22149-22203`, same order as
    /// the magic arm — the mod scales the aura-inclusive value).
    /// Ranged spells read `PLAYER_RANGED_CRIT_PERCENTAGE`, melee
    /// spells read `PLAYER_CRIT_PERCENTAGE`; creature attackers read
    /// flat 5 plus the `MOD_CRIT_PERCENT` (52) sum. The victim
    /// 187/188 flat sums ride the `GetUnitCriticalChance` flat arm
    /// (carried here for JEF-511 white reuse — first consumer).
    /// Caster weapon reads current (JEF-519, no maxima
    /// gate on this path — `GetUnitCriticalChance` always
    /// takes `GetWeaponSkillValue`) against current victim
    /// defense (`GetDefenseSkillValue`, JEF-502), mirroring
    /// `unit_crit_chance` (`ai.rs`). Sitting always-crit is
    /// caller-side. Creature-without-player-owner, potion, and
    /// none-class arms stay open (named residuals).
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn melee_spell_crit_chance(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell: &SpellEntry,
        applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        let ranged = spell.dmg_class == dmg_class::RANGED;
        let mut crit = if caster.is_player() {
            let field = if ranged {
                offsets::PLAYER_RANGED_CRIT_PERCENTAGE
            } else {
                offsets::PLAYER_CRIT_PERCENTAGE
            };
            f32::from_bits(self.unit_value_u32(caster, field))
        } else {
            5.0 + self.total_aura_modifier(caster, aura_type::MOD_CRIT_PERCENT, None) as f32
        };
        crit += self.total_aura_modifier(
            victim,
            if ranged {
                aura_type::MOD_ATTACKER_RANGED_CRIT_CHANCE
            } else {
                aura_type::MOD_ATTACKER_MELEE_CRIT_CHANCE
            },
            None,
        ) as f32;
        // No maxima gate on this path (`Unit.cpp:2811`,
        // JEF-519): the skill diff always reads the current
        // weapon skill (ranged arm for ranged spells) against
        // current victim defense (`GetDefenseSkillValue`,
        // JEF-502; attacker-maxima cap residual).
        let att = if ranged { 2 } else { 0 };
        let skill_diff =
            self.attacker_weapon_skill(caster, att) - self.victim_defense_skill(victim, caster);
        crit += if victim.is_player() || skill_diff > 0 {
            skill_diff as f32 * 0.04
        } else {
            skill_diff as f32 * 0.2
        };
        #[allow(clippy::cast_possible_wrap)]
        let school_mask = 1i32 << spell.school;
        crit += self.total_aura_modifier(
            caster,
            aura_type::MOD_SPELL_CRIT_CHANCE_SCHOOL,
            Some(school_mask),
        ) as f32;
        self.apply_spell_mod(
            caster,
            spell,
            spellmod::CRITICAL_CHANCE,
            crit,
            true,
            applied_mods,
        )
    }

    /// Frozen check (`Unit::IsFrozen`, `Unit.h:812`): the FROZEN
    /// aura state, set by Frost-school stun/root auras
    /// (`SpellAuras.cpp:3456/3697`) and cleared when none remain.
    /// Live scan — the bit is a pure function of the present
    /// holders at every read site, so no maintained bit is kept.
    fn is_frozen(&self, victim: ObjectGuid) -> bool {
        self.aura_holders(victim).iter().any(|holder| {
            holder
                .effects
                .iter()
                .flatten()
                .any(|e| e.aura_type == aura_type::MOD_STUN || e.aura_type == aura_type::MOD_ROOT)
                && self
                    .stores
                    .spells
                    .get(holder.spell_id)
                    .is_some_and(|source| source.school == school::FROST)
        })
    }

    /// Shatter script bonus in percent (`Unit::IsSpellCrit`,
    /// `Unit.cpp:5424-5461`; JEF-505): each
    /// `OVERRIDE_CLASS_SCRIPTS` aura on the caster whose spell
    /// shares the crit spell's family contributes its rank bonus
    /// (misc 849/910/911/912/913 → 10/20/30/40/50) when the victim
    /// is frozen. The 1.10.2 `EffectItemType` guard is compiled
    /// out at 1.12.1, so only the family match remains.
    fn shatter_crit_bonus(
        &self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell: &SpellEntry,
    ) -> f32 {
        if !self.is_frozen(victim) {
            return 0.0;
        }
        let mut bonus = 0.0;
        for holder in self.aura_holders(caster) {
            let Some(source) = self.stores.spells.get(holder.spell_id) else {
                continue;
            };
            if source.spell_family_name != spell.spell_family_name {
                continue;
            }
            for eff in holder.effects.iter().flatten() {
                if eff.aura_type != aura_type::OVERRIDE_CLASS_SCRIPTS {
                    continue;
                }
                bonus += match eff.misc_value {
                    849 => 10.0,
                    910 => 20.0,
                    911 => 30.0,
                    912 => 40.0,
                    913 => 50.0,
                    _ => 0.0,
                };
            }
        }
        bonus
    }

    /// Stat word read oracle-true (`GetStat`, `Unit.h:390`: u32 ->
    /// float — stats are int words, `UpdateFields_1_12_1.h:95-99`).
    fn unit_stat(&self, guid: ObjectGuid, stat: u16) -> f32 {
        let index = offsets::UNIT_FIELD_STAT0 + stat;
        #[allow(clippy::cast_precision_loss)]
        {
            self.unit_value_u32(guid, index) as f32
        }
    }
}

#[cfg(test)]
mod damage_log_tests {
    use super::Map;
    use std::collections::HashMap;
    use std::sync::Arc;

    use mangos_db::character_load::{CharacterLoad, CharacterRow};
    use mangos_entities::aura::{AuraEffectState, AuraHolder};
    use mangos_entities::creature::{Creature, CreatureRates, DisplayResolver, SpawnRng};
    use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
    use mangos_guid::ObjectGuid;
    use mangos_protocol::update_field_table::offsets;
    use mangos_spells::defines::{aura as aura_type, school};
    use mangos_spells::entry::SpellEntry;
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::spawn_support::{
        ClassLevelStats, DisplayInfoAddons, EquipmentTemplates, RespawnTimes,
    };
    use mangos_world_data::spawns::{CreatureSpawn, WorldLocation};

    use crate::WorldRng;
    use crate::map::MapConfig;
    use crate::stores::WorldStores;

    /// Non-melee damage log body (wire layout):
    /// packed target, packed caster, spell u32, damage
    /// u32, school u8, absorb u32, resist i32,
    /// periodicLog u8, unused u8, blocked u32, hit info
    /// u32, extend u8. No overkill field; hit info is
    /// u32.
    #[test]
    fn non_melee_damage_body_matches_fork_layout() {
        let body = Map::non_melee_damage_body(&[0x01, 0x02], &[0x03], 133, 46, 2, 0, 0, true);
        let mut expected = vec![0x01, 0x02, 0x03];
        expected.extend_from_slice(&133u32.to_le_bytes());
        expected.extend_from_slice(&46u32.to_le_bytes());
        expected.push(2);
        expected.extend_from_slice(&0u32.to_le_bytes());
        expected.extend_from_slice(&0u32.to_le_bytes());
        expected.extend_from_slice(&[0, 0]);
        expected.extend_from_slice(&0u32.to_le_bytes());
        expected.extend_from_slice(&0x02u32.to_le_bytes());
        expected.push(0);
        assert_eq!(body, expected);
    }

    #[test]
    fn non_melee_damage_body_non_crit_clears_hit_info() {
        let body = Map::non_melee_damage_body(&[0x01], &[0x03], 133, 46, 2, 0, 0, false);
        let hit_info = u32::from_le_bytes(body[body.len() - 5..body.len() - 1].try_into().unwrap());
        assert_eq!(hit_info, 0);
        assert_eq!(body[body.len() - 1], 0, "extend flag stays 0");
    }

    /// Periodic log school field (wire layout): packed
    /// target, packed caster, spell u32, count u32, aura
    /// u32, damage u32, school u32, absorb u32,
    /// resisted u32. The oracle (`Unit.cpp:4381`)
    /// writes the raw `School` index, so a Fire
    /// periodic encodes 2 — never the mask 4, which
    /// the 1.12.1 client would read as Frost.
    fn periodic_school(body: &[u8], victim_len: usize, caster_len: usize) -> u32 {
        let off = victim_len + caster_len + 4 + 4 + 4 + 4;
        u32::from_le_bytes(body[off..off + 4].try_into().unwrap())
    }

    #[test]
    fn periodic_damage_body_encodes_raw_school_index() {
        let fire = Map::periodic_damage_body(&[0x01, 0x02], &[0x03], 133, 46, 2, 0);
        assert_eq!(
            periodic_school(&fire, 2, 1),
            2,
            "Fire periodic must encode raw index 2, not mask 4"
        );
        let frost = Map::periodic_damage_body(&[0x01, 0x02], &[0x03], 133, 46, 4, 0);
        assert_eq!(
            periodic_school(&frost, 2, 1),
            4,
            "Frost periodic must encode raw index 4, not mask 16"
        );
    }

    // PARITY-PROBE fixture (JEF-448/449 pre-fix red legs; fixer adopts).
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

    fn probe_map() -> (Map, ObjectGuid, ObjectGuid) {
        let infos = test_infos();
        let stores = WorldStores::empty();
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::new(stores),
            WorldRng::from_seed(7),
        );
        let respawns = RespawnTimes::default();
        let caster = {
            let p = materialize(7, &infos);
            let g = p.unit.guid();
            map.add_player(p, &respawns, 1_800_000_000, 0);
            g
        };
        let victim = {
            let p = materialize(8, &infos);
            let g = p.unit.guid();
            map.add_player(p, &respawns, 1_800_000_000, 0);
            g
        };
        (map, caster, victim)
    }

    fn set_level(map: &mut Map, guid: ObjectGuid, level: u32) {
        map.unit_base_mut(guid)
            .expect("probe unit")
            .values()
            .set_u32(offsets::UNIT_FIELD_LEVEL, level);
    }

    // PARITY-PROBE JEF-448 (coordinator pre-fix red leg; fixer adopts/extends):
    // curse-driven negative (field 10 + aura -35) must read 0, so the
    // resist chance is 0 instead of riding the vuln arm to -1/4.
    #[test]
    fn probe_448_curse_driven_negative_zeroed() {
        let (mut map, caster, victim) = probe_map();
        set_level(&mut map, caster, 60);
        set_level(&mut map, victim, 10);
        let base = map.unit_base_mut(victim).expect("victim base");
        base.values()
            .set_u32(offsets::UNIT_FIELD_RESISTANCES + school::FIRE as u16, 10);
        let mut holder = AuraHolder::new(99901, caster, 60, 60000, false, true);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::MOD_RESISTANCE,
            amount: -35,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: 1i32 << school::FIRE,
            mod_charges: 0,
        });
        base.auras.push(holder);
        let chance = map.spell_resist_chance(caster, victim, school::FIRE, false);
        assert!(
            (chance - 0.0).abs() < f32::EPSILON,
            "curse-driven negative must zero pre-vuln, got {chance}"
        );
    }

    // JEF-448 faithful-port matrix (fixture-free): the clamp zeroes
    // curse-driven negatives but preserves innate vulnerability, per
    // `Unit.cpp:8029-8030` (`!vulnerability` guard).
    #[test]
    fn clamp_448_faithful_port_matrix() {
        // Curse-driven negative zeroed ...
        assert_eq!(Map::clamp_resistance_read(10, -35), 0);
        // ... positive sums untouched ...
        assert_eq!(Map::clamp_resistance_read(150, -50), 100);
        // ... innate vulnerability preserved ...
        assert_eq!(Map::clamp_resistance_read(-50, -50), -100);
        assert_eq!(Map::clamp_resistance_read(-50, 0), -50);
        // ... and the zero corner reads zero.
        assert_eq!(Map::clamp_resistance_read(0, 0), 0);
    }

    // PARITY-PROBE JEF-449 (coordinator pre-fix red leg; fixer adopts/extends):
    // innate negative read (-50) with victim 10 / caster 60 must divide by
    // the caster level (-1/6), with the mirror pair proving the swap.
    #[test]
    fn probe_449_vuln_divisor_uses_caster_level() {
        let (mut map, caster, victim) = probe_map();
        set_level(&mut map, caster, 60);
        set_level(&mut map, victim, 10);
        map.unit_base_mut(victim)
            .expect("victim base")
            .values()
            .set_u32(
                offsets::UNIT_FIELD_RESISTANCES + school::FIRE as u16,
                (-50i32) as u32,
            );
        let chance = map.spell_resist_chance(caster, victim, school::FIRE, false);
        assert!(
            (chance - (-50.0 / 300.0)).abs() < 1e-6,
            "divisor must be caster level (-1/6), got {chance}"
        );
        // Mirror pair: victim 60 / caster 10 must give -1/2 post-fix.
        set_level(&mut map, caster, 10);
        set_level(&mut map, victim, 60);
        let mirror = map.spell_resist_chance(caster, victim, school::FIRE, false);
        assert!(
            (mirror - (-50.0 / 100.0)).abs() < 1e-6,
            "mirror divisor must be caster level (-1/2), got {mirror}"
        );
    }

    // PARITY-PROBE JEF-506 (adopted): caster-held
    // penetration aura 123 (fire mask, -50) must reduce
    // the victim fire read 100 -> 50, so the chance is
    // 0.125 instead of 0.25.
    #[test]
    fn probe_506_penetration_reduces_resist() {
        let (mut map, caster, victim) = probe_map();
        set_level(&mut map, caster, 60);
        set_level(&mut map, victim, 60);
        map.unit_base_mut(victim)
            .expect("victim base")
            .values()
            .set_u32(offsets::UNIT_FIELD_RESISTANCES + school::FIRE as u16, 100);
        let mut holder = AuraHolder::new(99902, caster, 60, 60000, false, true);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::MOD_TARGET_RESISTANCE,
            amount: -50,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: 1i32 << school::FIRE,
            mod_charges: 0,
        });
        map.unit_base_mut(caster)
            .expect("caster base")
            .auras
            .push(holder);
        assert!(
            map.unit_base(caster)
                .expect("caster base")
                .auras
                .iter()
                .any(|h| h.spell_id == 99902),
            "H3 guard: 123 holder must be stored on the caster"
        );
        let chance = map.spell_resist_chance(caster, victim, school::FIRE, false);
        assert!(
            (chance - 0.125).abs() < 1e-6,
            "penetration must reduce resist (0.125), got {chance}"
        );
    }

    // DRV-14 red leg 2 (roll surface, melee-fixture shape): INT planted
    // as a raw int word — production storage, cf. the melee DRT
    // planting at `combat_oracle_tests.rs:1897` — must drive spell
    // crit oracle-true (`GetStat` u32->float, `Unit.h:390`). Pre-fix
    // the `from_bits` read sees ~0, so a warrior (base 0, rate
    // 10/level) reads ~0 total; post-fix the maintained store reads
    // the word true (300/600 = 0.5). The fire school keeps the
    // post-fix store read off the normal-school zero arm.
    #[test]
    fn spell_crit_reads_raw_int_word() {
        let (mut map, caster, victim) = probe_map();
        map.unit_base_mut(caster)
            .expect("caster base")
            .values()
            .set_u32(offsets::UNIT_FIELD_STAT0 + 3, 300);
        // Production refresh equivalent: direct plants bypass the
        // dispatch, so the store recomputes explicitly.
        map.unit_base_mut(caster)
            .expect("caster base")
            .update_all_spell_crit_chances();
        let spell = SpellEntry {
            school: school::FIRE,
            ..Default::default()
        };
        let got = map.spell_crit_percent(caster, victim, &spell, None);
        let want = 300.0f32 / (10.0 * 60.0);
        assert!(
            (got - want).abs() < 0.01,
            "raw-int INT 300 must read 0.5, got {got}"
        );
    }

    struct ProbeRng;

    impl SpawnRng for ProbeRng {
        fn urand(&mut self, min: u32, _max: u32) -> u32 {
            min
        }
    }

    // Entry-35013-shaped template: holy -100, fire..arcane 100.
    fn holy_victim_info() -> CreatureInfo {
        CreatureInfo {
            entry: 35_013,
            faction: 14,
            level_min: 60,
            level_max: 60,
            inhabit_type: 1,
            creature_type: 1,
            detection_range: 25.0,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            base_attack_time: 2000,
            ranged_attack_time: 2000,
            damage_multiplier: 1.0,
            damage_variance: 0.2,
            armor_multiplier: 1.0,
            health_multiplier: 1.0,
            mana_multiplier: 1.0,
            holy_res: -100,
            fire_res: 100,
            nature_res: 100,
            frost_res: 100,
            shadow_res: 100,
            arcane_res: 100,
            ..Default::default()
        }
    }

    fn spawn_holy_victim() -> Creature {
        spawn_holy_victim_with_low(500_001)
    }

    fn spawn_holy_victim_with_low(guid_low: u32) -> Creature {
        let templates = CreatureTemplates::from_entries_for_tests(vec![holy_victim_info()]);
        let equipment = EquipmentTemplates::default();
        let display_addons = DisplayInfoAddons::from_creature_addons_for_tests(vec![
            mangos_world_data::spawn_support::CreatureDisplayInfoAddon {
                display_id: 100,
                ..Default::default()
            },
        ]);
        let resolver = DisplayResolver {
            scale_for_display: &|_| 1.0,
            model_for_display: &|_| None,
        };
        let rates = CreatureRates::default();
        let cls = ClassLevelStats::default();
        let no_items = |_: u32| None;
        let mut data = CreatureSpawn::default();
        data.creature_id[0] = 35_013;
        data.spawntimesecsmin = 300;
        data.spawntimesecsmax = 300;
        data.position = WorldLocation {
            map_id: 0,
            x: -8_948.0,
            y: -130.0,
            z: 83.5,
            o: 0.0,
        };
        Creature::spawn_from_db(
            guid_low,
            &data,
            &templates,
            None,
            &equipment,
            &no_items,
            &cls,
            &display_addons,
            &resolver,
            &rates,
            0,
            0,
            false,
            &mut ProbeRng,
        )
        .expect("spawn holy victim")
    }

    // JEF-490 regression (adopted Probe B): the entry-35013-shaped
    // victim takes NORMAL holy damage (chance 0): its template holy -100
    // forces field 0 at create, so the vuln arm never sees it.
    #[test]
    fn probe_490_holy_victim_takes_normal_damage() {
        let (mut map, caster, _) = probe_map();
        set_level(&mut map, caster, 60);
        let victim_creature = spawn_holy_victim();
        let victim = victim_creature.unit.guid();
        map.creatures.insert(victim, victim_creature);
        let chance = map.spell_resist_chance(caster, victim, school::HOLY, false);
        assert!(
            chance.abs() < 1e-6,
            "holy victim must take normal damage (chance 0), got {chance}"
        );
    }

    // PARITY-PROBE JEF-450 (adopted): attacker-held
    // penetration aura 123 (NORMAL mask, -2000) must reduce
    // the victim armor 5000 -> 3000 through the melee armor caller, so a
    // pinned 100 roll reads ~64.71 instead of the unpenetrated ~52.38.
    #[test]
    fn probe_450_armor_pen_reduces_armor() {
        let run = |penetration: bool| {
            let (mut map, attacker, victim) = probe_map();
            set_level(&mut map, attacker, 60);
            set_level(&mut map, victim, 60);
            map.unit_base_mut(victim)
                .expect("victim base")
                .values()
                .set_u32(
                    offsets::UNIT_FIELD_RESISTANCES + school::NORMAL as u16,
                    5000,
                );
            map.unit_base_mut(attacker)
                .expect("attacker base")
                .values()
                .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 100.0);
            map.unit_base_mut(attacker)
                .expect("attacker base")
                .values()
                .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 100.0);
            if penetration {
                let mut holder = AuraHolder::new(99903, attacker, 60, 60000, false, true);
                holder.effects[0] = Some(AuraEffectState {
                    aura_type: aura_type::MOD_TARGET_RESISTANCE,
                    amount: -2000,
                    base_points: 0,
                    period_ms: 0,
                    periodic_timer: 0,
                    periodic_ticks: 0,
                    misc_value: 1i32 << school::NORMAL,
                    mod_charges: 0,
                });
                map.unit_base_mut(attacker)
                    .expect("attacker base")
                    .auras
                    .push(holder);
            }
            assert_eq!(
                map.unit_resistance(victim, school::NORMAL),
                5000,
                "precondition: victim armor"
            );
            let rows = map.melee_row_damages(attacker, victim, false);
            assert_eq!(rows.len(), 1, "precondition: single row");
            assert_eq!(rows[0].0, school::NORMAL, "precondition: NORMAL row");
            rows[0].1
        };
        let control = run(false);
        assert!(
            (52..=53).contains(&control),
            "control (no 123) must dither ~52.38, got {control}"
        );
        let penned = run(true);
        assert!(
            (64..=65).contains(&penned),
            "123 -2000 must penetrate to ~64.71, got {penned} (control {control})"
        );
    }

    // JEF-450 masked-misc pin: a 123 held with a
    // non-NORMAL bit (FIRE mask, -2000) must NOT
    // penetrate — the melee armor caller filters by
    // `1 << NORMAL`, so the roll stays at the control
    // ~52.38.
    #[test]
    fn armor_pen_masked_misc_ignores() {
        let (mut map, attacker, victim) = probe_map();
        set_level(&mut map, attacker, 60);
        set_level(&mut map, victim, 60);
        map.unit_base_mut(victim)
            .expect("victim base")
            .values()
            .set_u32(
                offsets::UNIT_FIELD_RESISTANCES + school::NORMAL as u16,
                5000,
            );
        map.unit_base_mut(attacker)
            .expect("attacker base")
            .values()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 100.0);
        map.unit_base_mut(attacker)
            .expect("attacker base")
            .values()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 100.0);
        let mut holder = AuraHolder::new(99904, attacker, 60, 60000, false, true);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::MOD_TARGET_RESISTANCE,
            amount: -2000,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: 1i32 << school::FIRE,
            mod_charges: 0,
        });
        map.unit_base_mut(attacker)
            .expect("attacker base")
            .auras
            .push(holder);
        let rows = map.melee_row_damages(attacker, victim, false);
        assert_eq!(rows.len(), 1, "precondition: single row");
        assert!(
            (52..=53).contains(&rows[0].1),
            "FIRE-masked 123 must not penetrate (control ~52.38), got {}",
            rows[0].1
        );
    }

    // JEF-450 zero-pen identity: a NORMAL-masked 123
    // with amount 0 must read the control exactly (no
    // shift from the penetration plumbing itself).
    #[test]
    fn armor_pen_zero_identity() {
        let run = |amount: i32| {
            let (mut map, attacker, victim) = probe_map();
            set_level(&mut map, attacker, 60);
            set_level(&mut map, victim, 60);
            map.unit_base_mut(victim)
                .expect("victim base")
                .values()
                .set_u32(
                    offsets::UNIT_FIELD_RESISTANCES + school::NORMAL as u16,
                    5000,
                );
            map.unit_base_mut(attacker)
                .expect("attacker base")
                .values()
                .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 100.0);
            map.unit_base_mut(attacker)
                .expect("attacker base")
                .values()
                .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 100.0);
            let mut holder = AuraHolder::new(99905, attacker, 60, 60000, false, true);
            holder.effects[0] = Some(AuraEffectState {
                aura_type: aura_type::MOD_TARGET_RESISTANCE,
                amount,
                base_points: 0,
                period_ms: 0,
                periodic_timer: 0,
                periodic_ticks: 0,
                misc_value: 1i32 << school::NORMAL,
                mod_charges: 0,
            });
            map.unit_base_mut(attacker)
                .expect("attacker base")
                .auras
                .push(holder);
            let rows = map.melee_row_damages(attacker, victim, false);
            assert_eq!(rows.len(), 1, "precondition: single row");
            rows[0].1
        };
        let zero = run(0);
        assert!(
            (52..=53).contains(&zero),
            "zero 123 must read control ~52.38, got {zero}"
        );
        // Entry-level identity: pen 0 is the old raw-armor
        // shape through the new signature.
        let direct = mangos_spells::armor_reduced_damage(100.0, 5000, 0, 60);
        assert!(
            (direct - 52.380_95).abs() < 0.01,
            "pen-0 entry must read ~52.38, got {direct}"
        );
    }

    // JEF-450 negative-pen floor parity: victim armor
    // 1000 with NORMAL-masked -2000 sums to -1000,
    // floored to 0 (`SpellCaster.cpp:860-861`), so the
    // pinned 100 roll lands whole.
    #[test]
    fn armor_pen_negative_floors() {
        let (mut map, attacker, victim) = probe_map();
        set_level(&mut map, attacker, 60);
        set_level(&mut map, victim, 60);
        map.unit_base_mut(victim)
            .expect("victim base")
            .values()
            .set_u32(
                offsets::UNIT_FIELD_RESISTANCES + school::NORMAL as u16,
                1000,
            );
        map.unit_base_mut(attacker)
            .expect("attacker base")
            .values()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 100.0);
        map.unit_base_mut(attacker)
            .expect("attacker base")
            .values()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 100.0);
        let mut holder = AuraHolder::new(99906, attacker, 60, 60000, false, true);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::MOD_TARGET_RESISTANCE,
            amount: -2000,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: 1i32 << school::NORMAL,
            mod_charges: 0,
        });
        map.unit_base_mut(attacker)
            .expect("attacker base")
            .auras
            .push(holder);
        let rows = map.melee_row_damages(attacker, victim, false);
        assert_eq!(rows.len(), 1, "precondition: single row");
        assert_eq!(
            rows[0].1, 100,
            "over-penetrated armor must floor to 0 (full 100)"
        );
    }

    // PARITY-PROBE JEF-389 (adopted): killing the
    // top-threat player must drop their row from the
    // survivor creature's threat list, leaving the
    // live second as hostile target. Players never
    // own a table, so this is the pure fan-out arm.
    #[test]
    fn probe_389_kill_clears_survivor_threat() {
        let (mut map, p1, p2) = probe_map();
        set_level(&mut map, p1, 60);
        set_level(&mut map, p2, 60);
        let creature = spawn_holy_victim();
        let c = creature.unit.guid();
        map.creatures.insert(c, creature);
        map.add_threat(c, p1, 100.0);
        map.add_threat(c, p2, 50.0);
        assert_eq!(
            map.get_hostile_target(c),
            Some(p1),
            "precondition: P1 top threat"
        );
        assert!(
            !map.ai.contains_key(&p1),
            "precondition: player victim owns no table"
        );
        map.kill_unit(p1, Some(c));
        assert!(!map.unit_is_alive(p1), "precondition: P1 dead");
        assert!(
            map.ai
                .get(&c)
                .expect("ai")
                .threat
                .reference_by_target(p1)
                .is_none(),
            "dead P1 row must clear from C threat (lingers at {})",
            map.threat_on(c, p1)
        );
        assert_eq!(
            map.get_hostile_target(c),
            Some(p2),
            "C must retarget live P2"
        );
    }

    // JEF-389 creature-victim arm (fixer-added): killing
    // a creature drops its own table with its AI entry
    // AND clears its row from the survivor's table.
    #[test]
    fn probe_389_kill_clears_creature_victim_rows() {
        let (mut map, p1, _) = probe_map();
        set_level(&mut map, p1, 60);
        let victim_creature = spawn_holy_victim_with_low(500_001);
        let c0 = victim_creature.unit.guid();
        map.creatures.insert(c0, victim_creature);
        let survivor = spawn_holy_victim_with_low(500_002);
        let c1 = survivor.unit.guid();
        map.creatures.insert(c1, survivor);
        map.add_threat(c0, p1, 30.0);
        map.add_threat(c1, c0, 20.0);
        assert!(map.ai.contains_key(&c0), "precondition: C0 owns a table");
        assert!(
            map.threat_on(c1, c0) > 0.0,
            "precondition: C1 holds a C0 row"
        );
        map.kill_unit(c0, None);
        assert!(!map.unit_is_alive(c0), "precondition: C0 dead");
        assert!(
            !map.ai.contains_key(&c0),
            "dead C0's own table must drop with its AI"
        );
        assert!(
            map.ai
                .get(&c1)
                .expect("ai")
                .threat
                .reference_by_target(c0)
                .is_none(),
            "dead C0 row must clear from C1 threat (lingers at {})",
            map.threat_on(c1, c0)
        );
    }

    // JEF-389 multi-holder arm (fixer-added): killing a
    // player held by two survivors clears the row from
    // both tables.
    #[test]
    fn probe_389_kill_fans_out_to_all_holders() {
        let (mut map, p1, _) = probe_map();
        set_level(&mut map, p1, 60);
        let first = spawn_holy_victim_with_low(500_001);
        let c0 = first.unit.guid();
        map.creatures.insert(c0, first);
        let second = spawn_holy_victim_with_low(500_002);
        let c1 = second.unit.guid();
        map.creatures.insert(c1, second);
        map.add_threat(c0, p1, 100.0);
        map.add_threat(c1, p1, 80.0);
        assert_eq!(
            map.get_hostile_target(c0),
            Some(p1),
            "precondition: P1 tops C0"
        );
        assert_eq!(
            map.get_hostile_target(c1),
            Some(p1),
            "precondition: P1 tops C1"
        );
        map.kill_unit(p1, Some(c0));
        assert!(!map.unit_is_alive(p1), "precondition: P1 dead");
        for (holder, name) in [(c0, "C0"), (c1, "C1")] {
            assert!(
                map.ai
                    .get(&holder)
                    .expect("ai")
                    .threat
                    .reference_by_target(p1)
                    .is_none(),
                "dead P1 row must clear from {name} threat (lingers at {})",
                map.threat_on(holder, p1)
            );
        }
    }

    // PARITY-PROBE JEF-517 (coordinator pre-fix red leg; fixer adopts/extends):
    // C++ forces holy resistance to 0 at every refresh
    // (`Player::UpdateResistances`, `StatSystem.cpp:116-125`), so a +50
    // holy-mask aura-22 must read 0 while the fire-mask twin still folds
    // (control, passes pre-fix).
    #[test]
    fn probe_517_holy_aura_reads_zero() {
        let (mut map, caster, victim) = probe_map();
        for school_id in [school::HOLY, school::FIRE] {
            map.unit_base_mut(victim)
                .expect("victim base")
                .values()
                .set_u32(offsets::UNIT_FIELD_RESISTANCES + school_id as u16, 0);
        }
        for (spell_id, mask) in [(99911, 1i32 << school::HOLY), (99912, 1i32 << school::FIRE)] {
            let mut holder = AuraHolder::new(spell_id, caster, 60, 60000, false, true);
            holder.effects[0] = Some(AuraEffectState {
                aura_type: aura_type::MOD_RESISTANCE,
                amount: 50,
                base_points: 0,
                period_ms: 0,
                periodic_timer: 0,
                periodic_ticks: 0,
                misc_value: mask,
                mod_charges: 0,
            });
            map.unit_base_mut(victim)
                .expect("victim base")
                .auras
                .push(holder);
        }
        assert_eq!(
            map.unit_resistance(victim, school::FIRE),
            50,
            "control: fire twin must fold"
        );
        assert_eq!(
            map.unit_resistance(victim, school::HOLY),
            0,
            "holy must read 0 (CBT-17 force)"
        );
    }

    // PARITY-PROBE JEF-517 pct leg (fixer-added): the holy
    // force precedes composition, so a holy-mask percent arm
    // (101) folds for fire but reads 0 for holy even stacked
    // over a holy-mask flat arm (22).
    #[test]
    fn probe_517_holy_pct_reads_zero() {
        let (mut map, caster, victim) = probe_map();
        for school_id in [school::HOLY, school::FIRE] {
            map.unit_base_mut(victim)
                .expect("victim base")
                .values()
                .set_u32(offsets::UNIT_FIELD_RESISTANCES + school_id as u16, 0);
        }
        for (spell_id, aura, amount, mask) in [
            (99914, aura_type::MOD_RESISTANCE, 50, 1i32 << school::HOLY),
            (
                99915,
                aura_type::MOD_RESISTANCE_PCT,
                50,
                1i32 << school::HOLY,
            ),
            (99916, aura_type::MOD_RESISTANCE, 50, 1i32 << school::FIRE),
            (
                99917,
                aura_type::MOD_RESISTANCE_PCT,
                50,
                1i32 << school::FIRE,
            ),
        ] {
            let mut holder = AuraHolder::new(spell_id, caster, 60, 60000, false, true);
            holder.effects[0] = Some(AuraEffectState {
                aura_type: aura,
                amount,
                base_points: 0,
                period_ms: 0,
                periodic_timer: 0,
                periodic_ticks: 0,
                misc_value: mask,
                mod_charges: 0,
            });
            map.unit_base_mut(victim)
                .expect("victim base")
                .auras
                .push(holder);
        }
        assert_eq!(
            map.unit_resistance(victim, school::FIRE),
            75,
            "control: fire flat+pct must compose (50 * 1.5)"
        );
        assert_eq!(
            map.unit_resistance(victim, school::HOLY),
            0,
            "holy flat+pct must read 0 (gate precedes composition)"
        );
    }

    // PARITY-PROBE JEF-517 creature leg: the holy force covers creatures
    // too (`Creature::UpdateResistances`, same file).
    #[test]
    fn probe_517_holy_creature_reads_zero() {
        let (mut map, caster, _) = probe_map();
        let victim_creature = spawn_holy_victim();
        let victim = victim_creature.unit.guid();
        map.creatures.insert(victim, victim_creature);
        let mut holder = AuraHolder::new(99913, caster, 60, 60000, false, true);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::MOD_RESISTANCE,
            amount: 50,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: 1i32 << school::HOLY,
            mod_charges: 0,
        });
        map.creatures
            .get_mut(&victim)
            .expect("victim")
            .unit
            .auras
            .push(holder);
        assert_eq!(
            map.unit_resistance(victim, school::FIRE),
            100,
            "control: template fire read live"
        );
        assert_eq!(
            map.unit_resistance(victim, school::HOLY),
            0,
            "creature holy must read 0"
        );
    }
}
