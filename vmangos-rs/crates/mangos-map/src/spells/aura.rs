//! Aura holders, modifiers, apply/remove and periodic ticks.

#[allow(clippy::wildcard_imports)]
use super::*;

/// One live VS timer row (design §7.4): the debuff's icon base name
/// plus remaining milliseconds at snapshot time, drawn from the real
/// aura holder. Plain data: the `format_vs` codec owns the wire shape.
#[derive(Clone, Debug)]
pub struct VsEntry {
    /// Icon texture base name (`Spell_Shadow_ShadowWordPain`).
    pub icon: String,
    /// Milliseconds until expiry at snapshot time.
    pub remain_ms: u32,
}

/// Live VS snapshot for one victim filtered to one caster (design
/// §7.4). Read-only: the service never touches holders through it.
#[derive(Clone, Debug)]
pub struct VsSnapshot {
    /// The debuffed victim.
    pub victim: ObjectGuid,
    /// Victim display name (the client's per-unit timer key).
    pub unit_name: String,
    /// The caster's live harmful auras, in holder order.
    pub entries: Vec<VsEntry>,
}

/// Weapon-fit flags for one holder's fit-gated damage
/// effects (13/79), precomputed at the add/remove call
/// sites (which hold `&self`) because the dispatch runs
/// under a mutable unit borrow. Generic
/// (`EquippedItemClass == -1`) sources take the
/// physical/all-hands arms and ignore the per-hand fits;
/// restricted sources land per fitted hand
/// (`_ApplyWeaponDependentAuraDamageMod`,
/// `Player.cpp:7162-7204`). 122 is ungated and ignores
/// this.
#[derive(Clone, Copy, Debug, Default)]
struct DmgFit {
    /// The source is weapon-independent.
    generic: bool,
    /// Per-hand landing flags (main/off/ranged) for
    /// restricted sources: the hand's weapon fits and is
    /// unbroken (slots 15/16/17; no dual-wield check — the
    /// oracle loop covers all hands,
    /// `SpellAuras.cpp:5092-5098`).
    hands: [bool; 3],
    /// Seal-of-the-Crusader family
    /// (`SPELLFAMILY_PALADIN` + `CF_PALADIN_SEAL_OF_THE_CRUSADER`):
    /// the holder's `MOD_ATTACKSPEED` effects also carry
    /// the mainhand damage reduction
    /// (`SpellAuras.cpp:4959-4965`).
    soc: bool,
}

/// Weapon-fit flags for one holder's fit-gated pct effects
/// (parry 47, crit 52), precomputed at the add/remove call
/// sites (which hold `&self`) because the dispatch runs
/// under a mutable unit borrow. Dodge 49 and block 51 are
/// plain sums and ignore this.
#[derive(Clone, Copy, Debug, Default)]
struct PctFit {
    /// The holder's 47 effects count (unrestricted sources
    /// always; restricted sources iff the mainhand fits).
    parry: bool,
    /// The holder's 52 effects land on melee crit
    /// (non-weapon sources always; restricted sources iff
    /// the mainhand fits).
    crit_melee: bool,
    /// The holder's 52 effects land on ranged crit
    /// (non-weapon sources always; restricted sources iff
    /// the ranged weapon fits).
    crit_ranged: bool,
}

/// One effect's exclusive-comparison key
/// (`Aura::CheckExclusiveWith` inputs,
/// `SpellAuras.cpp:8179-8200`): live aura/misc/amount from
/// the holder effect, item type from the spell row.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ExclusiveKey {
    aura_type: u32,
    misc_value: i32,
    item_type: u64,
    amount: i32,
}

/// Where an exclusive winner lives: a held list slot, or a
/// new holder's already-applied sibling slot (add path).
#[derive(Clone, Copy, Debug, PartialEq)]
enum WinnerRef {
    Held { index: usize, slot: usize },
    Sibling { slot: usize },
}

impl Map {
    // ------------------------------------------------ auras

    /// Read-only holder snapshot (tests/inspection).
    #[must_use]
    pub fn aura_holders(&self, guid: ObjectGuid) -> Vec<AuraHolder> {
        if let Some(entry) = self.players.get(&guid) {
            return entry.player.unit.auras.clone();
        }
        self.creatures
            .get(&guid)
            .map_or_else(Vec::new, |c| c.unit.auras.clone())
    }

    /// Drains the VS dirty set: victims whose aura holders changed
    /// since the last drain (apply/refresh/stack-change/removal,
    /// design §7.4 cadence). The world actor's VS service drains this
    /// every tick and rebuilds per-caster snapshots for WNL sessions.
    pub fn take_vs_dirty(&mut self) -> Vec<ObjectGuid> {
        self.vs_dirty.drain().collect()
    }

    /// VS snapshot for one victim filtered to one caster's live harmful
    /// auras (design §7.4 decision: recipient's own debuffs only,
    /// matching the "your debuffs" option copy). `None` when the
    /// victim is unknown or carries no such aura — the service then
    /// sends nothing and drops its heartbeat entry, so plates without
    /// timers stay unchanged. Permanent holders (`duration_ms <= 0`)
    /// and icon-less spells are skipped: the client cannot time them.
    #[must_use]
    pub fn vs_snapshot_for(&self, victim: ObjectGuid, caster: ObjectGuid) -> Option<VsSnapshot> {
        let mut entries = Vec::new();
        for holder in self
            .aura_holders(victim)
            .iter()
            .filter(|holder| !holder.positive && holder.caster == caster && holder.duration_ms > 0)
        {
            let Some(spell) = self.stores.spells.get(holder.spell_id) else {
                continue;
            };
            let Some(icon) = self.stores.spell_icons.base_name(spell.spell_icon_id) else {
                continue;
            };
            #[allow(clippy::cast_sign_loss)]
            entries.push(VsEntry {
                icon: icon.to_string(),
                remain_ms: holder.duration_ms as u32,
            });
        }
        if entries.is_empty() {
            return None;
        }
        Some(VsSnapshot {
            victim,
            unit_name: self.vs_unit_name(victim),
            entries,
        })
    }

    /// Distinct player-caster lows with live VS timers on one victim
    /// (design §7.4: one body per recipient). Defined through
    /// [`Self::vs_snapshot_for`], so candidates whose auras are
    /// positive, permanent, icon-less, or from unknown spells never
    /// appear here. Sorted for deterministic service order.
    #[must_use]
    pub fn vs_caster_lows(&self, victim: ObjectGuid) -> Vec<u32> {
        let mut lows: Vec<u32> = self
            .aura_holders(victim)
            .iter()
            .filter(|holder| holder.caster.is_player())
            .map(|holder| holder.caster.counter())
            .collect();
        lows.sort_unstable();
        lows.dedup();
        lows.retain(|low| {
            self.vs_snapshot_for(victim, ObjectGuid::new(mangos_guid::HighGuid::PLAYER, *low))
                .is_some()
        });
        lows
    }

    /// Display name for a VS snapshot: players and creatures by unit
    /// name, anything else by guid (never empty, never a separator —
    /// the codec still sanitizes the first record per §7 hygiene).
    fn vs_unit_name(&self, target: ObjectGuid) -> String {
        if let Some(entry) = self.players.get(&target) {
            return entry.player.unit.world.name.clone();
        }
        if let Some(creature) = self.creatures.get(&target) {
            if !creature.unit.world.name.is_empty() {
                return creature.unit.world.name.clone();
            }
            return creature.info.name.clone();
        }
        format!("unit {}", target.counter())
    }

    /// Savable aura rows for one player (save filter):
    /// passive and channeled holders and not-own
    /// single-target holders are skipped, as are the
    /// sight/charm aura types. Deviations: the
    /// leave/enter-world interrupt-flag gate needs
    /// `AuraInterruptFlags`, which the spell stores do
    /// not parse yet; cast-item guid and proc charges
    /// are unmodeled and written 0; area-aura holders
    /// are unmodeled (no `IsAreaAura`).
    #[must_use]
    pub fn player_savable_auras(&self, guid: ObjectGuid) -> Vec<SavableAura> {
        self.savable_auras_from(guid, self.aura_holders(guid))
    }

    /// Savable auras for a player currently outside a
    /// map (forced logout save during far teleport).
    #[must_use]
    pub fn savable_auras_for_player(
        &self,
        player: &mangos_entities::player::Player,
    ) -> Vec<SavableAura> {
        self.savable_auras_from(player.unit.guid(), player.unit.auras.clone())
    }

    fn savable_auras_from(&self, guid: ObjectGuid, holders: Vec<AuraHolder>) -> Vec<SavableAura> {
        // `SPELL_ATTR_PASSIVE`, channeled spells.
        const ATTR_PASSIVE: u32 = 0x0000_0040;
        let mut rows = Vec::new();
        for holder in holders {
            // Equip-spell holders re-derive from the
            // equipped rows at materialize, so they
            // are never saved: C++ round-trips them
            // through the cast-item guid
            // (`Player::_SaveAuras`), but the Rust row
            // carries no equip-origin attribution to
            // restore (a reloaded plain holder would
            // linger past unequip).
            if holder.from_equip {
                continue;
            }
            let Some(spell) = self.stores.spells.get(holder.spell_id) else {
                continue;
            };
            if spell.attributes & ATTR_PASSIVE != 0 || spell.is_channeled() {
                continue;
            }
            let single_target = spell
                .effects
                .iter()
                .any(|e| e.effect != 0 && e.implicit_target_a == 1);
            if single_target && holder.caster != guid {
                continue;
            }
            let mut base_points = [0.0f32; 3];
            let mut periodic_time = [0i32; 3];
            let mut mask = 0u8;
            let mut skipped = false;
            for (i, eff) in spell.effects.iter().enumerate() {
                if matches!(eff.apply_aura_name, 1 | 2 | 6 | 76 | 177) {
                    skipped = true;
                    break;
                }
                if let Some(state) = &holder.effects[i] {
                    #[allow(clippy::cast_precision_loss)]
                    {
                        base_points[i] = state.amount as f32;
                    }
                    #[allow(clippy::cast_possible_wrap)]
                    {
                        periodic_time[i] = state.period_ms as i32;
                    }
                    mask |= 1u8 << i;
                }
            }
            if skipped || mask == 0 {
                continue;
            }
            #[allow(clippy::cast_possible_wrap)]
            rows.push(SavableAura {
                caster_guid: holder.caster.raw(),
                item_guid: 0,
                spell: holder.spell_id,
                stacks: holder.stack as i32,
                charges: 0,
                base_points,
                periodic_time,
                max_duration: holder.max_duration_ms,
                duration: holder.duration_ms,
                effect_index_mask: mask,
            });
        }
        rows
    }

    /// Live cooldown rows for one player: split
    /// spell/category keys merge into the per-spell
    /// cooldown shape; expiries convert from map time
    /// to epoch seconds. Item-created rows keep their
    /// `item_id` and effective category.
    #[must_use]
    pub fn player_cooldown_rows(&self, guid: ObjectGuid, now_unix: i64) -> Vec<CooldownSnapshot> {
        let to_epoch = |expiry_ms: u32| -> i64 {
            now_unix + i64::from(expiry_ms.saturating_sub(self.now_ms)) / 1000
        };
        let mut rows = Vec::new();
        for ((caster, key), entry) in &self.cooldowns {
            // Permanent holds are never saved.
            if *caster != guid
                || entry.permanent
                || entry.expiry_ms <= self.now_ms
                || *key & 0x8000_0000 != 0
            {
                continue;
            }
            let category = if entry.category != 0 {
                entry.category
            } else {
                self.stores.spells.get(*key).map_or(0, |s| s.category)
            };
            let category_expire_time = if category != 0 {
                self.cooldowns
                    .get(&(guid, category | 0x8000_0000))
                    .filter(|e| !e.permanent && e.expiry_ms > self.now_ms)
                    .map_or(0, |e| to_epoch(e.expiry_ms))
            } else {
                0
            };
            rows.push(CooldownSnapshot {
                spell: *key,
                spell_expire_time: to_epoch(entry.expiry_ms),
                category,
                category_expire_time,
                item_id: entry.item_id,
            });
        }
        rows.sort_by_key(|r| r.spell);
        rows
    }

    pub(crate) fn send_aura_duration(&mut self, target: ObjectGuid, slot: u8, duration_ms: i32) {
        if slot >= MAX_AURAS || duration_ms < 0 {
            return;
        }
        let mut payload = PacketWriter::new();
        payload.write_u8(slot);
        #[allow(clippy::cast_possible_truncation)]
        payload.write_u32_le(duration_ms as u32);
        let packet = WorldPacket::with_body(op::SMSG_UPDATE_AURA_DURATION, payload.into_vec());
        self.send_to_player(target, packet);
    }

    /// Slot update-field writes. `pub(crate)` for the aura-stack
    /// DRT: fabricated holders land through this write so the
    /// post-limit slot scan sees their slots.
    pub(crate) fn write_aura_slot(unit: &mut UnitBase, holder: &AuraHolder, remove: bool) {
        let slot = holder.slot;
        if slot == NULL_AURA_SLOT || slot >= MAX_AURAS {
            return;
        }
        let values = unit.values();
        values.set_u32(
            offsets::UNIT_FIELD_AURA + u16::from(slot),
            if remove { 0 } else { holder.spell_id },
        );
        let flags_index = offsets::UNIT_FIELD_AURAFLAGS + u16::from(slot >> 3);
        let shift = u32::from((slot & 7) << 2);
        let current = values.get_u32(flags_index);
        let cleared = current & !(0xFu32 << shift);
        let next = if remove {
            cleared
        } else {
            cleared | (holder.effect_flags() << shift)
        };
        values.set_u32(flags_index, next);
        #[allow(clippy::cast_possible_truncation)]
        let level_byte = holder.caster_level as u8;
        values.set_byte(
            offsets::UNIT_FIELD_AURALEVELS + u16::from(slot / 4),
            slot % 4,
            if remove { 0 } else { level_byte },
        );
        #[allow(clippy::cast_possible_truncation)]
        let stack_byte = (holder.stack.saturating_sub(1)).min(254) as u8;
        values.set_byte(
            offsets::UNIT_FIELD_AURAAPPLICATIONS + u16::from(slot / 4),
            slot % 4,
            if remove { 0 } else { stack_byte },
        );
    }

    /// Attack-power flat-modifier write
    /// (`HandleAttackPowerModifier`,
    /// `AP_MOD_POSITIVE_FLAT`/`AP_MOD_NEGATIVE_FLAT`,
    /// `Unit.cpp:7845-7871`): the holder-sign bucket of
    /// the melee/ranged register moves by the amount,
    /// and both halves mirror to the mods field
    /// (`StatSystem.cpp:334-335`).
    #[allow(clippy::cast_precision_loss)]
    fn apply_attack_power_flat(
        unit: &mut UnitBase,
        ranged: bool,
        positive: bool,
        amount: i32,
        apply: bool,
    ) {
        let bucket = usize::from(!positive);
        let delta = amount as f32;
        if ranged {
            if apply {
                unit.ranged_attack_power_mods[bucket] += delta;
            } else {
                unit.ranged_attack_power_mods[bucket] -= delta;
            }
        } else if apply {
            unit.attack_power_mods[bucket] += delta;
        } else {
            unit.attack_power_mods[bucket] -= delta;
        }
        let field = if ranged {
            offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MODS
        } else {
            offsets::UNIT_FIELD_ATTACK_POWER_MODS
        };
        for i in 0..2 {
            let mods = if ranged {
                unit.ranged_attack_power_mods[i]
            } else {
                unit.attack_power_mods[i]
            };
            #[allow(clippy::cast_possible_truncation)]
            let value = mods as i16;
            #[allow(clippy::cast_possible_truncation)]
            unit.values().set_i16(field, i as u8, value);
        }
    }

    /// Attack-power percent-modifier write
    /// (`HandleAttackPowerModifier`, `AP_MOD_PCT`,
    /// `Unit.cpp:7845-7871`): the melee/ranged
    /// multiplier scales by the amount through the
    /// shared percent-mod helper (exact-−100 clamp
    /// included), and the mult field takes
    /// multiplier − 1 (`StatSystem.cpp:337-340`).
    #[allow(clippy::cast_precision_loss)]
    fn apply_attack_power_pct(unit: &mut UnitBase, ranged: bool, amount: i32, apply: bool) {
        let next = {
            let mult = &mut unit.attack_power_mult[usize::from(ranged)];
            apply_percent_mod_float_var(mult, amount as f32, apply);
            *mult
        };
        let field = if ranged {
            offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MULTIPLIER
        } else {
            offsets::UNIT_FIELD_ATTACK_POWER_MULTIPLIER
        };
        unit.values().set_f32(field, next - 1.0);
    }

    /// Wand-user gate for the ranged-AP aura arms:
    /// priests, mages, and warlocks fight with wands,
    /// so ranged-AP auras never touch their mods
    /// (`CLASSMASK_WAND_USERS`, `SharedDefines.h:102`;
    /// `SpellAuras.cpp:5036`, `:5065`). Mask mirrors
    /// `Unit::GetClassMask` (`Unit.h:532`); classes past
    /// 32 carry no bit (the C++ shift is undefined
    /// there, and no reachable class exceeds 11).
    fn is_wand_user(unit: &UnitBase) -> bool {
        const CLASSMASK_WAND_USERS: u32 = (1 << (5 - 1)) | (1 << (8 - 1)) | (1 << (9 - 1));
        let class = unit.class();
        if class == 0 || class > 32 {
            return false;
        }
        let mask = 1u32 << u32::from(class - 1);
        mask & CLASSMASK_WAND_USERS != 0
    }

    /// Exclusive comparison (`Aura::CheckExclusiveWith`,
    /// `SpellAuras.cpp:8179-8200`): 0 = different category
    /// (aura, misc, item type, or amount sign differ), 1 =
    /// mine more important, 2 = other more important.
    /// Positive amounts race upward, negative amounts race
    /// downward; ties read 1 (the newcomer wins).
    fn check_exclusive_with(mine: &ExclusiveKey, other: &ExclusiveKey) -> u8 {
        if other.aura_type != mine.aura_type
            || other.misc_value != mine.misc_value
            || other.item_type != mine.item_type
            || (other.amount > 0) != (mine.amount > 0)
        {
            return 0;
        }
        if other.amount > mine.amount && mine.amount >= 0 {
            return 2;
        }
        if other.amount < mine.amount && mine.amount < 0 {
            return 2;
        }
        1
    }

    /// Exclusive key for one held effect, or `None` when the
    /// slot is empty, the aura slot is `NONE`, the spell row
    /// is store-absent (fabricated holders never join a
    /// category — they apply no modifiers, so there is
    /// nothing to suppress), or the flag reads false. Live
    /// aura/misc/amount come from the holder effect (C++
    /// reads `GetModifier()`); item type comes from the
    /// spell row.
    fn exclusive_key_for(&self, holder: &AuraHolder, slot: usize) -> Option<ExclusiveKey> {
        let eff = holder.effects.get(slot)?.as_ref()?;
        if eff.aura_type == aura_type::NONE {
            return None;
        }
        let proto = self.stores.spells.get(holder.spell_id)?;
        if !proto.compute_exclusive(slot, eff.aura_type) {
            return None;
        }
        Some(ExclusiveKey {
            aura_type: eff.aura_type,
            misc_value: eff.misc_value,
            item_type: proto.effects.get(slot).map_or(0, |e| e.item_type),
            amount: eff.amount,
        })
    }

    /// One `GetMostImportantAuraAfter` loop step
    /// (`Unit.cpp:10648-10661`): the first same-category
    /// entry seeds; an entry replaces the seed on a 1.
    fn consider_exclusive(
        best: Option<(WinnerRef, ExclusiveKey)>,
        loc: WinnerRef,
        key: ExclusiveKey,
        like: &ExclusiveKey,
    ) -> Option<(WinnerRef, ExclusiveKey)> {
        match best {
            None => {
                if Self::check_exclusive_with(&key, like) > 0 {
                    Some((loc, key))
                } else {
                    None
                }
            }
            Some(current) => {
                if Self::check_exclusive_with(&key, &current.1) == 1 {
                    Some((loc, key))
                } else {
                    Some(current)
                }
            }
        }
    }

    /// Most-important exclusive effect of `like`'s category
    /// on the victim (`Unit::GetMostImportantAuraAfter`,
    /// `Unit.cpp:10628-10672`), skipping `except`: holders
    /// in list order, slots in order, then the `extra`
    /// sibling keys (a new holder's already-applied slots at
    /// add) in process order — insertion order throughout,
    /// like `m_modAuras`. Unapplied same-category others are
    /// not candidates (residual: C++ `:8219` refuses the
    /// newcomer when its most-important-other is unapplied —
    /// a reentrancy guard reachable only through
    /// same-category multi-effect holders, of which the
    /// fixtures have none).
    fn most_important_aura_after(
        &self,
        victim: ObjectGuid,
        like: &ExclusiveKey,
        except: Option<(usize, usize)>,
        extra: &[(usize, ExclusiveKey)],
    ) -> Option<(WinnerRef, ExclusiveKey)> {
        let mut best: Option<(WinnerRef, ExclusiveKey)> = None;
        if let Some(unit) = self.unit_base(victim) {
            for (index, holder) in unit.auras.iter().enumerate() {
                for slot in 0..3 {
                    if except == Some((index, slot)) {
                        continue;
                    }
                    let Some(key) = self.exclusive_key_for(holder, slot) else {
                        continue;
                    };
                    best =
                        Self::consider_exclusive(best, WinnerRef::Held { index, slot }, key, like);
                }
            }
        }
        for (slot, key) in extra {
            best = Self::consider_exclusive(best, WinnerRef::Sibling { slot: *slot }, *key, like);
        }
        best
    }

    /// One held winner effect, applied or unapplied with the
    /// C++ `skipCheckExclusive` stance (transitions never
    /// nest — the caller already decided).
    fn apply_held_effect(&mut self, victim: ObjectGuid, index: usize, slot: usize, apply: bool) {
        let Some(holder) = self
            .unit_base(victim)
            .and_then(|unit| unit.auras.get(index).cloned())
        else {
            return;
        };
        let Some(eff) = holder.effects.get(slot).and_then(|e| *e) else {
            return;
        };
        let pct_fit = self.pct_aura_fit(victim, &holder);
        let dmg_fit = self.dmg_aura_fit(victim, &holder);
        if let Some(unit) = self.unit_base_mut(victim) {
            Self::apply_single_aura_effect(unit, &eff, holder.positive, apply, pct_fit, dmg_fit);
        }
    }

    /// ADD-side exclusive apply for a holder NOT yet in the
    /// victim's list (`Aura::ApplyModifier(true)`,
    /// `SpellAuras.cpp:884-899`): non-exclusive effects
    /// apply plainly; each exclusive effect runs
    /// `ExclusiveAuraCanApply` (`:8202-8238`) against the
    /// current holders plus its already-applied siblings —
    /// winning displaces (the winner unapplies skip-stance),
    /// losing suppresses (the holder still lands; only its
    /// modifier is skipped).
    fn apply_holder_exclusive(&mut self, victim: ObjectGuid, holder: &AuraHolder) {
        let pct_fit = self.pct_aura_fit(victim, holder);
        let dmg_fit = self.dmg_aura_fit(victim, holder);
        let mut applied: Vec<(usize, ExclusiveKey)> = Vec::new();
        for slot in 0..3 {
            let Some(eff) = holder.effects[slot] else {
                continue;
            };
            let Some(key) = self.exclusive_key_for(holder, slot) else {
                if let Some(unit) = self.unit_base_mut(victim) {
                    Self::apply_single_aura_effect(
                        unit,
                        &eff,
                        holder.positive,
                        true,
                        pct_fit,
                        dmg_fit,
                    );
                }
                continue;
            };
            let winner = self.most_important_aura_after(victim, &key, None, &applied);
            let Some((loc, wkey)) = winner else {
                if let Some(unit) = self.unit_base_mut(victim) {
                    Self::apply_single_aura_effect(
                        unit,
                        &eff,
                        holder.positive,
                        true,
                        pct_fit,
                        dmg_fit,
                    );
                }
                applied.push((slot, key));
                continue;
            };
            let verdict = Self::check_exclusive_with(&key, &wkey);
            // 0 is unreachable: the winner shares the
            // category by construction. Fail open.
            debug_assert_ne!(verdict, 0);
            if verdict == 2 {
                continue;
            }
            match loc {
                WinnerRef::Held { index, slot: wslot } => {
                    self.apply_held_effect(victim, index, wslot, false);
                }
                WinnerRef::Sibling { slot: wslot } => {
                    if let Some(unit) = self.unit_base_mut(victim) {
                        if let Some(weff) = holder.effects[wslot] {
                            Self::apply_single_aura_effect(
                                unit,
                                &weff,
                                holder.positive,
                                false,
                                pct_fit,
                                dmg_fit,
                            );
                        }
                    }
                    applied.retain(|(s, _)| *s != wslot);
                }
            }
            if let Some(unit) = self.unit_base_mut(victim) {
                Self::apply_single_aura_effect(unit, &eff, holder.positive, true, pct_fit, dmg_fit);
            }
            applied.push((slot, key));
        }
    }

    /// Shared unapply for holders leaving or cycling
    /// (`Aura::ApplyModifier(false)`, `SpellAuras.cpp:884-914`):
    /// non-exclusive effects unapply plainly; exclusive
    /// effects unapply only when applied (suppressed ones
    /// never applied — the `IsApplied() == apply`
    /// early-out), and an unapplied winner restores the
    /// remaining most-important effect
    /// (`ExclusiveAuraUnapply`, `:8240-8261`). `except_index`
    /// is `Some` when the holder is still in the list
    /// (refresh/dose) and `None` once extracted (removal).
    /// Applied-ness is derived: an exclusive effect was
    /// applied iff it beats the most-important remaining
    /// effect of its category (ties read applied — the
    /// phantom unapply/restore pair cancels, keeping totals
    /// exact).
    fn unapply_holder_effects(
        &mut self,
        victim: ObjectGuid,
        holder: &AuraHolder,
        except_index: Option<usize>,
    ) {
        let pct_fit = self.pct_aura_fit(victim, holder);
        let dmg_fit = self.dmg_aura_fit(victim, holder);
        for slot in 0..3 {
            let Some(eff) = holder.effects[slot] else {
                continue;
            };
            let Some(key) = self.exclusive_key_for(holder, slot) else {
                if let Some(unit) = self.unit_base_mut(victim) {
                    Self::apply_single_aura_effect(
                        unit,
                        &eff,
                        holder.positive,
                        false,
                        pct_fit,
                        dmg_fit,
                    );
                }
                continue;
            };
            let except = except_index.map(|index| (index, slot));
            let winner = self.most_important_aura_after(victim, &key, except, &[]);
            let Some((loc, wkey)) = winner else {
                if let Some(unit) = self.unit_base_mut(victim) {
                    Self::apply_single_aura_effect(
                        unit,
                        &eff,
                        holder.positive,
                        false,
                        pct_fit,
                        dmg_fit,
                    );
                }
                continue;
            };
            let verdict = Self::check_exclusive_with(&key, &wkey);
            debug_assert_ne!(verdict, 0);
            if verdict == 2 {
                continue;
            }
            if let Some(unit) = self.unit_base_mut(victim) {
                Self::apply_single_aura_effect(
                    unit,
                    &eff,
                    holder.positive,
                    false,
                    pct_fit,
                    dmg_fit,
                );
            }
            if let WinnerRef::Held { index, slot: wslot } = loc {
                self.apply_held_effect(victim, index, wslot, true);
            }
        }
    }

    /// Shared reapply for holders cycling in place (refresh,
    /// dose): `skip` marks effects that stay out entirely
    /// (refresh `:319`: suppressed exclusives keep stale
    /// amounts); the rest run the apply-side veto against
    /// the list minus the holder itself.
    fn reapply_holder_effects(
        &mut self,
        victim: ObjectGuid,
        holder: &AuraHolder,
        skip: [bool; 3],
        except_index: usize,
    ) {
        let pct_fit = self.pct_aura_fit(victim, holder);
        let dmg_fit = self.dmg_aura_fit(victim, holder);
        for (slot, skipped) in skip.iter().enumerate() {
            if *skipped {
                continue;
            }
            let Some(eff) = holder.effects[slot] else {
                continue;
            };
            let Some(key) = self.exclusive_key_for(holder, slot) else {
                if let Some(unit) = self.unit_base_mut(victim) {
                    Self::apply_single_aura_effect(
                        unit,
                        &eff,
                        holder.positive,
                        true,
                        pct_fit,
                        dmg_fit,
                    );
                }
                continue;
            };
            let winner =
                self.most_important_aura_after(victim, &key, Some((except_index, slot)), &[]);
            let Some((loc, wkey)) = winner else {
                if let Some(unit) = self.unit_base_mut(victim) {
                    Self::apply_single_aura_effect(
                        unit,
                        &eff,
                        holder.positive,
                        true,
                        pct_fit,
                        dmg_fit,
                    );
                }
                continue;
            };
            let verdict = Self::check_exclusive_with(&key, &wkey);
            debug_assert_ne!(verdict, 0);
            if verdict == 2 {
                continue;
            }
            if let WinnerRef::Held { index, slot: wslot } = loc {
                self.apply_held_effect(victim, index, wslot, false);
            }
            if let Some(unit) = self.unit_base_mut(victim) {
                Self::apply_single_aura_effect(unit, &eff, holder.positive, true, pct_fit, dmg_fit);
            }
        }
    }

    /// Single-effect modifier dispatch (one
    /// `Aura::ApplyModifier` handler call,
    /// `SpellAuras.cpp:904-905`). The holder loops
    /// (`apply_holder_exclusive`, `unapply_holder_effects`,
    /// `reapply_holder_effects`) run the exclusive gate
    /// around it; transitions call it directly with the
    /// C++ `skipCheckExclusive` stance (no nested veto).
    fn apply_single_aura_effect(
        unit: &mut UnitBase,
        eff: &mangos_entities::aura::AuraEffectState,
        positive: bool,
        apply: bool,
        pct_fit: PctFit,
        dmg_fit: DmgFit,
    ) {
        match eff.aura_type {
            aura_type::MOD_ATTACK_POWER => {
                Self::apply_attack_power_flat(unit, false, positive, eff.amount, apply);
            }
            aura_type::MOD_RANGED_ATTACK_POWER => {
                if !Self::is_wand_user(unit) {
                    Self::apply_attack_power_flat(unit, true, positive, eff.amount, apply);
                }
            }
            aura_type::MOD_ATTACK_POWER_PCT => {
                Self::apply_attack_power_pct(unit, false, eff.amount, apply);
            }
            aura_type::MOD_RANGED_ATTACK_POWER_PCT => {
                if !Self::is_wand_user(unit) {
                    Self::apply_attack_power_pct(unit, true, eff.amount, apply);
                }
            }
            aura_type::MOD_DAMAGE_DONE | aura_type::MOD_DAMAGE_PERCENT_DONE => {
                Self::apply_damage_aura_mod(unit, eff, apply, dmg_fit);
            }
            aura_type::MOD_OFFHAND_DAMAGE_PCT => {
                // `HandleModOffhandDamagePercent`
                // (`SpellAuras.cpp:5229-5238`): ungated
                // offhand `TOTAL_PCT` (Real add/remove only).
                #[allow(clippy::cast_precision_loss)]
                let amount = eff.amount as f32;
                unit.handle_damage_modifier(1, StatModKind::TotalPct, amount, apply);
            }
            aura_type::MOD_ATTACKSPEED => {
                Self::apply_soc_damage_mod(unit, eff, apply, dmg_fit.soc);
            }
            aura_type::MOD_STAT
            | aura_type::MOD_PERCENT_STAT
            | aura_type::MOD_TOTAL_STAT_PERCENTAGE
            | aura_type::MOD_PARRY_PERCENT
            | aura_type::MOD_DODGE_PERCENT
            | aura_type::MOD_BLOCK_PERCENT
            | aura_type::MOD_CRIT_PERCENT
            | aura_type::MOD_SHIELD_BLOCKVALUE_PCT
            | aura_type::MOD_RESISTANCE
            | aura_type::MOD_RESISTANCE_PCT
            | aura_type::MOD_RESISTANCE_EXCLUSIVE => {
                Self::apply_stat_aura_mod(unit, eff, apply, pct_fit);
            }
            // Scale mod: multiplicative object-scale
            // change, inverted on removal.
            aura_type::MOD_SCALE => {
                #[allow(clippy::cast_precision_loss)]
                let factor = (100.0 + eff.amount as f32) / 100.0;
                if factor > 0.0 {
                    let cur = unit.world.object.object_scale();
                    let next = if apply { cur * factor } else { cur / factor };
                    unit.world.object.set_object_scale(next);
                }
            }
            // Other aura types are state-only in the
            // slice (periodic handled by the tick loop;
            // speed/root/stun recorded as pending).
            _ => {}
        }
    }

    /// Signed float mod on one pos/neg display field.
    fn apply_stat_buff_mod(unit: &mut UnitBase, stat: usize, amount: f32, apply: bool) {
        #[allow(clippy::cast_possible_truncation)]
        let idx = stat as u16;
        let field = if amount > 0.0 {
            offsets::PLAYER_FIELD_POSSTAT0 + idx
        } else {
            offsets::PLAYER_FIELD_NEGSTAT0 + idx
        };
        let values = unit.values();
        let cur = values.get_f32(field);
        values.set_f32(field, if apply { cur + amount } else { cur - amount });
    }

    /// Signed float mod on one resist display half
    /// (the stat-half shape over the resist buff-mod
    /// fields: `Player.h:1548`).
    fn apply_resistance_buff_mod(unit: &mut UnitBase, school: usize, amount: f32, apply: bool) {
        #[allow(clippy::cast_possible_truncation)]
        let idx = school as u16;
        let field = if amount > 0.0 {
            offsets::PLAYER_FIELD_RESISTANCEBUFFMODSPOSITIVE + idx
        } else {
            offsets::PLAYER_FIELD_RESISTANCEBUFFMODSNEGATIVE + idx
        };
        let values = unit.values();
        let cur = values.get_f32(field);
        values.set_f32(field, if apply { cur + amount } else { cur - amount });
    }

    /// Resist display write for one aura effect: every
    /// school in the misc mask accumulates the amount on
    /// the amount-signed half. All three oracle handlers
    /// share this shape (`SpellAuras.cpp:4415`, `:4436`,
    /// `:4469` route the half by `m_amount > 0` and net
    /// `field += change` through `ApplyModSignedFloatValue`,
    /// `Object.cpp:1217-1221`). The oracle writes the
    /// total-resist `change`, which equals the aura amount
    /// only with no interacting pct/base production
    /// (resist value production folds all four slots at
    /// read — EXC-DRV-12 — so the flat arm is exact at
    /// identity pct slots; the pct/exclusive arms record
    /// the stated magnitude until totals exist to diff).
    /// Display only: no registers, so add/remove needs no
    /// refresh gate (the type-150 precedent).
    fn apply_resistance_display(unit: &mut UnitBase, misc_value: i32, amount: f32, apply: bool) {
        for school in 0..MAX_SPELL_SCHOOL {
            #[allow(clippy::cast_possible_truncation)]
            let bit = 1i32 << school as u32;
            if misc_value & bit != 0 {
                Self::apply_resistance_buff_mod(unit, school, amount, apply);
            }
        }
    }

    /// Percent-scale both display halves.
    fn apply_stat_percent_buff_mod(unit: &mut UnitBase, stat: usize, amount: f32, apply: bool) {
        #[allow(clippy::cast_possible_truncation)]
        let idx = stat as u16;
        let values = unit.values();
        for field in [
            offsets::PLAYER_FIELD_POSSTAT0 + idx,
            offsets::PLAYER_FIELD_NEGSTAT0 + idx,
        ] {
            let mut cur = values.get_f32(field);
            apply_percent_mod_float_var(&mut cur, amount, apply);
            values.set_f32(field, cur);
        }
    }

    /// Misc-value stat selection (negative = all).
    fn stat_matches(misc_value: i32, stat: usize) -> bool {
        #[allow(clippy::cast_possible_wrap)]
        {
            misc_value < 0 || misc_value == stat as i32
        }
    }

    /// Aura stat-mod register writes (dispatch is the
    /// derived-stat refresh in the add/remove
    /// wrappers). The Scorpid Sting
    /// override-class-script branch lives at the
    /// add/remove call sites (the trigger helper plus
    /// the unsting strip — the dispatch drops the
    /// holder and has no map/caster context). The
    /// avoidance/crit percent arms
    /// (47/49/51/52) maintain the `pct_aura_*` totals
    /// the percentage cascade reads, and the
    /// block-value percent arm (150) maintains the
    /// register the block-value reader multiplies. The
    /// resistance arms (22/101/143) write the resist
    /// display halves only — no value production, no
    /// refresh gate (value production folds at the
    /// `unit_resistance` read — EXC-DRV-12);
    /// `pct_fit` carries
    /// the holder's precomputed weapon-fit flags (the
    /// dispatch runs under a mutable unit borrow, so
    /// the add/remove call sites evaluate fit first).
    ///
    /// Damage flat/pct arms (13/79; JEF-455 DRV-18):
    /// `HandleModDamageDone` (`SpellAuras.cpp:5085-5169`)
    /// and `HandleModDamagePercentDone` (`:5171-5227`).
    /// Generic sources (`dmg_fit.generic`) with a NORMAL
    /// school bit feed the physical group (13,
    /// `TOTAL_VALUE`, `:5111-5117`) or all three hands
    /// (79, `TOTAL_PCT`, `:5201-5209`); creatures take the
    /// generic arms regardless of class (`:5114`, `:5204`
    /// non-player clauses). Restricted sources on players
    /// land per fitted, usable hand (13 `TOTAL_VALUE` / 79
    /// `TOTAL_PCT`, `_ApplyWeaponDependentAuraDamageMod`,
    /// `Player.cpp:7162-7204`, with its wand-user gate for
    /// non-NORMAL misc, `:7164-7167`). The generic
    /// `MOD_DAMAGE_DONE` display halves
    /// (`PLAYER_FIELD_MOD_DAMAGE_DONE_POS/NEG`, `:5123-5129`)
    /// stay unwritten: no Rust reader consumes them
    /// (display-only residual, cited not silent).
    fn apply_damage_aura_mod(
        unit: &mut UnitBase,
        eff: &mangos_entities::aura::AuraEffectState,
        apply: bool,
        dmg_fit: DmgFit,
    ) {
        const NORMAL_MASK: i32 = 1;
        let is_player = unit.guid().is_player();
        let is_flat = eff.aura_type == aura_type::MOD_DAMAGE_DONE;
        #[allow(clippy::cast_precision_loss)]
        let amount = eff.amount as f32;
        if !is_player || dmg_fit.generic {
            if eff.misc_value & NORMAL_MASK == 0 {
                return;
            }
            if is_flat {
                unit.handle_damage_phys_modifier(StatModKind::TotalValue, amount, apply);
            } else {
                for att in 0..3 {
                    unit.handle_damage_modifier(att, StatModKind::TotalPct, amount, apply);
                }
            }
            return;
        }
        if (eff.misc_value & NORMAL_MASK) == 0 && !Self::is_wand_user(unit) {
            return;
        }
        let kind = if is_flat {
            StatModKind::TotalValue
        } else {
            StatModKind::TotalPct
        };
        for (att, fit) in dmg_fit.hands.iter().enumerate() {
            if *fit && unit.can_use_equipped_weapon(att) {
                unit.handle_damage_modifier(att, kind, amount, apply);
            }
        }
    }

    /// Seal-of-the-Crusader damage side effect
    /// (`HandleModAttackSpeed`, `SpellAuras.cpp:4959-4965`):
    /// SoC-family `MOD_ATTACKSPEED` effects (gated by the
    /// precomputed `soc` fit — the dispatch runs under a
    /// mutable unit borrow, like the damage fits) reduce
    /// mainhand `TOTAL_PCT` by `-100*m/(m+100)` so DPS
    /// stays flat while swings hasten. No other gate (any
    /// target kind). Non-SoC haste auras pass through with
    /// no damage write.
    fn apply_soc_damage_mod(
        unit: &mut UnitBase,
        eff: &mangos_entities::aura::AuraEffectState,
        apply: bool,
        soc: bool,
    ) {
        if !soc {
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let m = eff.amount as f32;
        let reduction = (-100.0 * m) / (m + 100.0);
        unit.handle_damage_modifier(0, StatModKind::TotalPct, reduction, apply);
    }

    fn apply_stat_aura_mod(
        unit: &mut UnitBase,
        eff: &mangos_entities::aura::AuraEffectState,
        apply: bool,
        pct_fit: PctFit,
    ) {
        let is_player = unit.guid().is_player();
        #[allow(clippy::cast_precision_loss)]
        let amount = eff.amount as f32;
        match eff.aura_type {
            aura_type::MOD_STAT => {
                if !(-2..=4).contains(&eff.misc_value) {
                    return;
                }
                for stat in 0..MAX_STATS {
                    if Self::stat_matches(eff.misc_value, stat) {
                        unit.handle_stat_modifier(stat, StatModKind::TotalValue, amount, apply);
                        if is_player {
                            Self::apply_stat_buff_mod(unit, stat, amount, apply);
                        }
                    }
                }
            }
            aura_type::MOD_PERCENT_STAT => {
                // Only players have base stats.
                if !is_player || !(-1..=4).contains(&eff.misc_value) {
                    return;
                }
                for stat in 0..MAX_STATS {
                    if Self::stat_matches(eff.misc_value, stat) {
                        unit.handle_stat_modifier(stat, StatModKind::BasePct, amount, apply);
                    }
                }
            }
            aura_type::MOD_TOTAL_STAT_PERCENTAGE => {
                if !(-1..=4).contains(&eff.misc_value) {
                    return;
                }
                for stat in 0..MAX_STATS {
                    if Self::stat_matches(eff.misc_value, stat) {
                        unit.handle_stat_modifier(stat, StatModKind::TotalPct, amount, apply);
                        if is_player {
                            Self::apply_stat_percent_buff_mod(unit, stat, amount, apply);
                        }
                    }
                }
            }
            aura_type::MOD_PARRY_PERCENT => {
                // `HandleAuraModParryPercent`
                // (`SpellAuras.cpp:4839-4845`): players only,
                // weapon-fit-filtered (the cascade reads
                // through `GetWeaponBasedAuraModifier`,
                // `StatSystem.cpp:473-496`).
                if is_player && pct_fit.parry {
                    Self::apply_pct_total(&mut unit.pct_aura_parry, amount, apply);
                }
            }
            aura_type::MOD_DODGE_PERCENT => {
                // `HandleAuraModDodgePercent`
                // (`SpellAuras.cpp:4847-4854`): players only,
                // plain amount sum (the cascade reads
                // `GetTotalAuraModifier`, `Unit.cpp:3201`).
                if is_player {
                    Self::apply_pct_total(&mut unit.pct_aura_dodge, amount, apply);
                }
            }
            aura_type::MOD_BLOCK_PERCENT => {
                // `HandleAuraModBlockPercent`
                // (`SpellAuras.cpp:4856-4863`): players only,
                // plain amount sum (same live-sum read as
                // dodge).
                if is_player {
                    Self::apply_pct_total(&mut unit.pct_aura_block, amount, apply);
                }
            }
            aura_type::MOD_CRIT_PERCENT => {
                // `HandleAuraModCritPercent`
                // (`SpellAuras.cpp:4877-4905`): players only.
                // Non-weapon sources land on both
                // `FLAT_MOD` groups; weapon-restricted
                // sources land per attack-type fit
                // (mainhand -> melee, ranged -> ranged).
                if is_player && pct_fit.crit_melee {
                    Self::apply_pct_total(&mut unit.pct_aura_crit_melee, amount, apply);
                }
                if is_player && pct_fit.crit_ranged {
                    Self::apply_pct_total(&mut unit.pct_aura_crit_ranged, amount, apply);
                }
            }
            // `HandleShieldBlockValue`
            // (`SpellAuras.cpp:5520-5528`): players only
            // (match guard), plain amount sum (the
            // block-value reader multiplies `(100 + sum)
            // / 100`, mirroring the oracle `PCT_MOD`
            // maintenance for single-aura inputs). The
            // guard form keeps this last arm
            // `collapsible_match`-clean without
            // disturbing the DRV-13 arm order.
            aura_type::MOD_SHIELD_BLOCKVALUE_PCT if is_player => {
                Self::apply_pct_total(&mut unit.pct_aura_shield_blockvalue, amount, apply);
            }
            // Resistance display arms (players only):
            // `HandleAuraModResistance`
            // (`SpellAuras.cpp:4420-4447`, display
            // `:4434-4436`), `HandleModResistancePercent`
            // (`:4452-4473`, display `:4466-4469`), and
            // `HandleAuraModResistanceExclusive`
            // (`:4372-4418`, display `:4412-4415`). The
            // flat arm is oracle-exact for every current
            // Rust input; the pct/exclusive arms record
            // the stated magnitude. The 83/142/101/143
            // slots compose at the `unit_resistance` read
            // (EXC-DRV-12 closed the EXC-CBT-17 slot
            // half), so no maintained group totals exist
            // to diff against — read-folding stays the
            // accepted EXC-CBT-17 remainder. One body: all
            // three handlers route the half by `m_amount
            // > 0` and net `field += change`.
            aura_type::MOD_RESISTANCE
            | aura_type::MOD_RESISTANCE_PCT
            | aura_type::MOD_RESISTANCE_EXCLUSIVE => {
                if amount == 0.0 || !is_player {
                    return;
                }
                Self::apply_resistance_display(unit, eff.misc_value, amount, apply);
            }
            _ => {}
        }
    }

    /// Signed add/subtract on one maintained pct total.
    fn apply_pct_total(total: &mut f32, amount: f32, apply: bool) {
        if apply {
            *total += amount;
        } else {
            *total -= amount;
        }
    }

    /// AP-mod presence for the weapon-damage refresh
    /// gate: all four attack-power aura arms move AP
    /// (`SpellAuras.cpp:5022-5078`).
    fn holder_has_ap_mod(holder: &AuraHolder) -> bool {
        holder.effects.iter().flatten().any(|e| {
            matches!(
                e.aura_type,
                aura_type::MOD_ATTACK_POWER
                    | aura_type::MOD_RANGED_ATTACK_POWER
                    | aura_type::MOD_ATTACK_POWER_PCT
                    | aura_type::MOD_RANGED_ATTACK_POWER_PCT
            )
        })
    }

    fn holder_has_stat_mod(holder: &AuraHolder) -> bool {
        holder.effects.iter().flatten().any(|e| {
            matches!(
                e.aura_type,
                aura_type::MOD_STAT
                    | aura_type::MOD_PERCENT_STAT
                    | aura_type::MOD_TOTAL_STAT_PERCENTAGE
            )
        })
    }

    /// Resist-armor presence for the derived-stat refresh
    /// gate: aura 182 recalculates armor on apply/remove
    /// (C++ `HandleAuraModResistenceOfStatPercent`,
    /// `SpellAuras.cpp:4649-4664`), so the holder must
    /// re-run the player armor write, which recomputes
    /// the intellect term from the live holders.
    fn holder_has_resist_armor_mod(holder: &AuraHolder) -> bool {
        holder
            .effects
            .iter()
            .flatten()
            .any(|e| e.aura_type == aura_type::MOD_RESISTANCE_OF_STAT_PERCENT)
    }

    /// Pct-mod presence for the derived-stat refresh gate.
    /// Type 150 (`MOD_SHIELD_BLOCKVALUE_PCT`) is deliberately
    /// absent: the oracle refreshes nothing for the
    /// `SHIELD_BLOCK_VALUE` group (`HandleBaseModValue`,
    /// `Player.cpp:5134-5144`, only the crit groups refresh),
    /// and the block-value reader is live (no stored field
    /// derives from the register), so add/remove needs no
    /// refresh — and must not wipe the flat register.
    fn holder_has_pct_mod(holder: &AuraHolder) -> bool {
        holder.effects.iter().flatten().any(|e| {
            matches!(
                e.aura_type,
                aura_type::MOD_PARRY_PERCENT
                    | aura_type::MOD_DODGE_PERCENT
                    | aura_type::MOD_BLOCK_PERCENT
                    | aura_type::MOD_CRIT_PERCENT
                    | aura_type::MOD_SPELL_CRIT_CHANCE
                    | aura_type::MOD_SPELL_CRIT_CHANCE_SCHOOL
            )
        })
    }

    /// Damage-mod presence for the weapon-damage field
    /// refresh gate (JEF-455 DRV-18): flat 13, pct 79, and
    /// offhand-pct 122 all feed maintained damage groups
    /// whose fields re-derive on add/remove (the oracle
    /// refreshes damage from `HandleStatModifier`,
    /// `Unit.cpp:7954-7967`).
    fn holder_has_dmg_mod(holder: &AuraHolder) -> bool {
        holder.effects.iter().flatten().any(|e| {
            matches!(
                e.aura_type,
                aura_type::MOD_DAMAGE_DONE
                    | aura_type::MOD_DAMAGE_PERCENT_DONE
                    | aura_type::MOD_OFFHAND_DAMAGE_PCT
            )
        })
    }

    /// Predatory Strikes presence for the derived-stat
    /// refresh gate (JEF-455 DRV-19): the first
    /// `SPELL_AURA_DUMMY` effect amount under an
    /// icon-1563 spell (`StatSystem.cpp:259-268`), or
    /// `None` without the talent. Needs `&self` for the
    /// spell store, unlike the type-only probes above.
    /// The add/remove gates test presence; the mult
    /// recompute below takes the amount.
    fn predatory_strikes_amount(&self, holder: &AuraHolder) -> Option<i32> {
        if self
            .stores
            .spells
            .get(holder.spell_id)
            .is_none_or(|spell| spell.spell_icon_id != PREDATORY_STRIKES_ICON)
        {
            return None;
        }
        holder
            .effects
            .iter()
            .flatten()
            .find(|e| e.aura_type == aura_type::DUMMY)
            .map(|e| e.amount)
    }

    /// Fit flags for one holder's 47/52 effects (C++
    /// `GetWeaponBasedAuraModifier`, `StatSystem.cpp:473-496`,
    /// and the `HandleAuraModCritPercent` weapon arm,
    /// `SpellAuras.cpp:4889-4904`). Unrestricted sources
    /// count unconditionally (C++ counts parry for any
    /// class below 0 and crit for exactly -1); restricted
    /// sources need a fitting equipped weapon (mainhand
    /// for parry and melee crit, ranged for ranged crit).
    /// A holder whose source is unknown contributes
    /// nothing (the `weapon_hit_chance_slot` missing-source
    /// precedent). Residuals on the crit weapon arm: no
    /// cast-item gating, no offhand arm, no applied-flag
    /// dedup, and no broken/can-use gate (no Rust
    /// readables for any of them).
    fn pct_aura_fit(&self, victim: ObjectGuid, holder: &AuraHolder) -> PctFit {
        const MAIN_HAND: u8 = 15;
        const RANGED: u8 = 17;
        let gated = holder.effects.iter().flatten().any(|e| {
            matches!(
                e.aura_type,
                aura_type::MOD_PARRY_PERCENT | aura_type::MOD_CRIT_PERCENT
            )
        });
        if !gated {
            return PctFit::default();
        }
        let Some(source) = self.stores.spells.get(holder.spell_id) else {
            return PctFit::default();
        };
        let parry = if source.equipped_item_class >= 0 {
            self.equipped_weapon_fits(victim, source, MAIN_HAND)
        } else {
            true
        };
        let (crit_melee, crit_ranged) = if source.equipped_item_class == -1 {
            (true, true)
        } else {
            (
                self.equipped_weapon_fits(victim, source, MAIN_HAND),
                self.equipped_weapon_fits(victim, source, RANGED),
            )
        };
        PctFit {
            parry,
            crit_melee,
            crit_ranged,
        }
    }

    /// Whether the weapon in `slot` (15/16/17) is broken
    /// (weapon class, max durability > 0, durability 0 —
    /// `Item::IsBroken`, `Item.h:74`, the 16c nonbroken
    /// read pattern). Missing rows and non-weapons read
    /// unbroken (fit already fails there).
    fn slot_weapon_broken(&self, victim: ObjectGuid, slot: u8) -> bool {
        const ITEM_CLASS_WEAPON: u32 = 2;
        let Some(player) = self.player(victim) else {
            return false;
        };
        let Some(row) = player
            .deferred
            .inventory
            .iter()
            .find(|row| row.bag == 0 && row.slot == slot)
        else {
            return false;
        };
        let Some(proto) = self.stores.item_prototypes.get(row.item.item_id) else {
            return false;
        };
        proto.class == ITEM_CLASS_WEAPON && proto.max_durability > 0 && row.item.durability == 0
    }

    /// Damage-fit flags for one holder's 13/79 effects (the
    /// `pct_aura_fit` shape over all three weapon slots).
    /// Generic sources pass through; restricted sources need
    /// a fitted, unbroken weapon per slot (the oracle loops
    /// `GetWeaponForAttack` nonbroken + useable per hand,
    /// `SpellAuras.cpp:5092-5098`/:5182-5188 — useable is
    /// read live in the dispatch, fit + broken here).
    fn dmg_aura_fit(&self, victim: ObjectGuid, holder: &AuraHolder) -> DmgFit {
        const MAIN_HAND: u8 = 15;
        const OFF_HAND: u8 = 16;
        const RANGED: u8 = 17;
        let gated = holder.effects.iter().flatten().any(|e| {
            matches!(
                e.aura_type,
                aura_type::MOD_DAMAGE_DONE
                    | aura_type::MOD_DAMAGE_PERCENT_DONE
                    | aura_type::MOD_ATTACKSPEED
            )
        });
        if !gated {
            return DmgFit::default();
        }
        let Some(source) = self.stores.spells.get(holder.spell_id) else {
            return DmgFit::default();
        };
        // `SPELLFAMILY_PALADIN = 10` (`DBCEnums.h:204`),
        // `CF_PALADIN_SEAL_OF_THE_CRUSADER` bit 9
        // (`SpellClassMask.h:284`).
        let soc = source.spell_family_name == 10 && source.spell_family_flags & 0x200 != 0;
        if source.equipped_item_class == -1 {
            return DmgFit {
                generic: true,
                hands: [false; 3],
                soc,
            };
        }
        let fit = |slot: u8| {
            self.equipped_weapon_fits(victim, source, slot)
                && !self.slot_weapon_broken(victim, slot)
        };
        DmgFit {
            generic: false,
            hands: [fit(MAIN_HAND), fit(OFF_HAND), fit(RANGED)],
            soc,
        }
    }

    /// Recompute one unit's maintained pct totals from the
    /// live holders (the equip-change path: weapon fit can
    /// change under a live aura, which incremental
    /// maintenance cannot see — C++ re-reads fit live in
    /// `GetWeaponBasedAuraModifier`). The plain-sum arms
    /// recompute to the identical value, so this is the
    /// fixed point of the dispatch maintenance. Players
    /// only, like the dispatch arms.
    pub(crate) fn recompute_pct_aura_totals(&mut self, victim: ObjectGuid) {
        if !victim.is_player() {
            return;
        }
        let holders = self.aura_holders(victim);
        let mut dodge = 0.0f32;
        let mut parry = 0.0f32;
        let mut block = 0.0f32;
        let mut crit_melee = 0.0f32;
        let mut crit_ranged = 0.0f32;
        let mut shield_blockvalue = 0.0f32;
        for holder in &holders {
            let fit = self.pct_aura_fit(victim, holder);
            for eff in holder.effects.iter().flatten() {
                #[allow(clippy::cast_precision_loss)]
                let amount = eff.amount as f32;
                match eff.aura_type {
                    aura_type::MOD_PARRY_PERCENT => {
                        if fit.parry {
                            parry += amount;
                        }
                    }
                    aura_type::MOD_DODGE_PERCENT => {
                        dodge += amount;
                    }
                    aura_type::MOD_BLOCK_PERCENT => {
                        block += amount;
                    }
                    aura_type::MOD_CRIT_PERCENT => {
                        if fit.crit_melee {
                            crit_melee += amount;
                        }
                        if fit.crit_ranged {
                            crit_ranged += amount;
                        }
                    }
                    aura_type::MOD_SHIELD_BLOCKVALUE_PCT => {
                        shield_blockvalue += amount;
                    }
                    _ => {}
                }
            }
        }
        if let Some(unit) = self.unit_base_mut(victim) {
            unit.pct_aura_dodge = dodge;
            unit.pct_aura_parry = parry;
            unit.pct_aura_block = block;
            unit.pct_aura_crit_melee = crit_melee;
            unit.pct_aura_crit_ranged = crit_ranged;
            unit.pct_aura_shield_blockvalue = shield_blockvalue;
        }
    }

    /// Recompute one unit's maintained damage groups from the
    /// live holders (JEF-455 DRV-18): reset to init (offhand
    /// pct 0.5) and re-apply every 13/79/122 effect through
    /// the dispatch routing with fresh fits. The equip-change
    /// path (weapon fit can change under a live aura — C++
    /// `_ApplyWeaponDependentAuraMods` on equip) and the
    /// disarm toggle (useable flips under live per-hand mods
    /// — C++ `SpellAuras.cpp:3421-3422`) both funnel here.
    /// Fixed point of the dispatch maintenance for players
    /// and creatures (the routing branches on unit kind).
    pub(crate) fn recompute_damage_aura_totals(&mut self, victim: ObjectGuid) {
        let holders = self.aura_holders(victim);
        let fits: Vec<DmgFit> = holders
            .iter()
            .map(|holder| self.dmg_aura_fit(victim, holder))
            .collect();
        let Some(unit) = self.unit_base_mut(victim) else {
            return;
        };
        unit.damage_mods = [
            StatModGroup::default(),
            StatModGroup {
                total_pct: 0.5,
                ..StatModGroup::default()
            },
            StatModGroup::default(),
        ];
        unit.damage_phys_mod = StatModGroup::default();
        for (holder, fit) in holders.iter().zip(fits.iter()) {
            for eff in holder.effects.iter().flatten() {
                match eff.aura_type {
                    aura_type::MOD_DAMAGE_DONE | aura_type::MOD_DAMAGE_PERCENT_DONE => {
                        Self::apply_damage_aura_mod(unit, eff, true, *fit);
                    }
                    aura_type::MOD_OFFHAND_DAMAGE_PCT => {
                        #[allow(clippy::cast_precision_loss)]
                        let amount = eff.amount as f32;
                        unit.handle_damage_modifier(1, StatModKind::TotalPct, amount, true);
                    }
                    aura_type::MOD_ATTACKSPEED => {
                        Self::apply_soc_damage_mod(unit, eff, true, fit.soc);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Recompute one player's Predatory Strikes level
    /// multiplier from the live holders (JEF-455 DRV-19):
    /// the first `SPELL_AURA_DUMMY` effect under the
    /// first icon-1563 spell contributes amount / 100
    /// (`StatSystem.cpp:259-268`, first match wins like
    /// the oracle's break); 0 without the talent. Runs
    /// ahead of the derived-stat refresh, whose feral
    /// arms consume the register; the add/remove
    /// refresh gates carry it via `has_pred`. Players
    /// only, like the pct totals above — creatures do
    /// not shapeshift.
    pub(crate) fn recompute_predatory_strikes_mult(&mut self, victim: ObjectGuid) {
        if !victim.is_player() {
            return;
        }
        let holders = self.aura_holders(victim);
        let mut mult = 0.0f32;
        for holder in &holders {
            if let Some(amount) = self.predatory_strikes_amount(holder) {
                #[allow(clippy::cast_precision_loss)]
                let amount = amount as f32;
                mult = amount / 100.0;
                break;
            }
        }
        if let Some(unit) = self.unit_base_mut(victim) {
            unit.predatory_strikes_mult = mult;
        }
    }

    /// Equip-spell post-refresh (C++
    /// `Player::ApplyItemEquipSpell`,
    /// `Player.cpp:7228-7269`, plus the
    /// `Player.cpp:6943` call order, and C++
    /// `AddItemsSetItem`, `Item.cpp:32-92`, for the
    /// threshold half of the desired set): the
    /// entities refresh can only stage minimal
    /// `from_equip` holders — it holds no spell
    /// store and no cast — so the swap-path
    /// post-refresh, next to
    /// `recompute_pct_aura_totals`, finishes the
    /// dispatch against the same desired set:
    ///
    /// * remove, through the removal funnel: a
    ///   `from_equip` holder whose spell left the
    ///   set, names no known spell (C++ `:7259`),
    ///   or fails the form gate is dropped.
    ///   On-use cast holders are never
    ///   `from_equip`, so the C++ on-use keep
    ///   (`:7254-7255` plus the Nostalrius `:7264`
    ///   keep) holds structurally.
    /// * apply, as a triggered item cast
    ///   (`CastSpell(this, spell, true, item)`,
    ///   `:7303`): wanted, known, form-fitting
    ///   (`:7276`) spells with no live
    ///   caster-self holder go through
    ///   `apply_spell_aura` and are stamped
    ///   `from_equip`. Minimal holders are
    ///   removed first so the apply arm builds
    ///   real effects instead of refreshing the
    ///   placeholder; a live holder of any origin
    ///   skips, like the C++ already-active arm
    ///   (`:7279-7299`).
    ///
    /// Non-aura trigger-1 spells land nothing:
    /// `apply_spell_aura` returns holder-less, so
    /// the upgrade nets a removal — the C++ cast
    /// would run their one-shot effects, which
    /// stays a named residual, as does the
    /// form-change re-dispatch (C++
    /// `UpdateEquipSpellsAtFormChange`, `:7321`).
    /// Players only, like the oracle.
    pub(crate) fn reconcile_equipped_spells(&mut self, guid: ObjectGuid) {
        if !guid.is_player() {
            return;
        }
        let Some(entry) = self.players.get(&guid) else {
            return;
        };
        let rows = entry.player.deferred.inventory.clone();
        let skills = entry.player.deferred.skills.clone();
        let desired = mangos_entities::player::equipped_equip_spell_ids(
            &rows,
            Some(&self.stores.item_prototypes),
            &skills,
        );
        while let Some(index) = self.equip_spell_drop_index(guid, &desired) {
            self.remove_aura_at(guid, index);
        }
        for spell_id in desired {
            let Some(spell) = self.stores.spells.get(spell_id).cloned() else {
                continue;
            };
            if self.shapeshift_cast_error(guid, &spell).is_some() {
                continue;
            }
            if let Some(index) = self.unit_base(guid).and_then(|unit| {
                unit.auras
                    .iter()
                    .position(|h| h.spell_id == spell_id && h.caster == guid)
            }) {
                let minimal = self.unit_base(guid).is_some_and(|unit| {
                    unit.auras[index].from_equip
                        && unit.auras[index].effects.iter().all(Option::is_none)
                });
                if !minimal {
                    continue;
                }
                self.remove_aura_at(guid, index);
            }
            self.apply_spell_aura(guid, &spell, guid, None, [None; 3], true, true, [false; 3]);
            if let Some(unit) = self.unit_base_mut(guid) {
                if let Some(holder) = unit
                    .auras
                    .iter_mut()
                    .find(|h| h.spell_id == spell_id && h.caster == guid)
                {
                    holder.from_equip = true;
                }
            }
        }
    }

    /// First live `from_equip` holder to drop: its
    /// spell left the desired set, names no known
    /// spell, or fails the current form gate.
    fn equip_spell_drop_index(&mut self, guid: ObjectGuid, desired: &[u32]) -> Option<usize> {
        for (index, holder) in self.aura_holders(guid).iter().enumerate() {
            if !holder.from_equip {
                continue;
            }
            if !desired.contains(&holder.spell_id) {
                return Some(index);
            }
            let Some(spell) = self.stores.spells.get(holder.spell_id).cloned() else {
                return Some(index);
            };
            if self.shapeshift_cast_error(guid, &spell).is_some() {
                return Some(index);
            }
        }
        None
    }

    /// Health/power total-group presence
    /// (increase-health/percent, increase-energy/
    /// percent mods): drives the derived-stat refresh
    /// and the handlers' current-value adjustments.
    fn holder_has_health_energy_mod(holder: &AuraHolder) -> bool {
        holder.effects.iter().flatten().any(|e| {
            matches!(
                e.aura_type,
                aura_type::MOD_INCREASE_HEALTH
                    | aura_type::MOD_INCREASE_HEALTH_PERCENT
                    | aura_type::MOD_INCREASE_ENERGY
                    | aura_type::MOD_INCREASE_ENERGY_PERCENT
            )
        })
    }

    /// Post-refresh current health/power adjustments
    /// of the increase-health/energy handlers for a
    /// just-applied holder. `pre` is (health, max
    /// health, powers, max powers) captured before
    /// the holder landed.
    fn apply_health_energy_adjustments(
        &mut self,
        victim: ObjectGuid,
        holder: &AuraHolder,
        pre: Option<(u32, u32, [u32; 5], [u32; 5])>,
    ) {
        let Some((old_hp, old_max, old_powers, old_max_powers)) = pre else {
            return;
        };
        let flat_health: i32 = holder
            .effects
            .iter()
            .flatten()
            .filter(|e| e.aura_type == aura_type::MOD_INCREASE_HEALTH)
            .map(|e| e.amount)
            .sum();
        let has_health_pct = holder
            .effects
            .iter()
            .flatten()
            .any(|e| e.aura_type == aura_type::MOD_INCREASE_HEALTH_PERCENT);
        // Lifegiving Gem heal captured under the alive
        // gate, cast after the borrows end (needs
        // `&mut self`).
        let mut lifegiving_heal: Option<u32> = None;
        if let Some(unit) = self.unit_base_mut(victim).filter(|u| u.is_alive()) {
            if matches!(holder.spell_id, 12976 | 23782) {
                // Last Stand / Lifegiving Gem: current
                // health follows the flat amount
                // (`SpellAuras.cpp:4736-4737/:4776-4777`;
                // `ModifyHealth` clamps at max and so
                // does `set_health`).
                let cur = unit.health();
                #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
                let next = (i64::from(cur) + i64::from(flat_health)).clamp(0, i64::from(u32::MAX));
                unit.set_health(next as u32);
                if holder.spell_id == 23782 {
                    // 15% of the NEW max (`:4778` dithers;
                    // residual: this truncates, always the
                    // dither floor). 15% of a u32 max
                    // always fits u32, so the cast cannot
                    // truncate.
                    #[allow(clippy::cast_possible_truncation)]
                    let heal = ((u64::from(unit.max_health()) * 15) / 100) as u32;
                    lifegiving_heal = Some(heal);
                }
            } else if matches!(holder.spell_id, 1178 | 9635) {
                // Bear form: ceil percent preservation.
                if old_max > 0 {
                    #[allow(
                        clippy::cast_precision_loss,
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss
                    )]
                    let next =
                        (unit.max_health() as f32 * (old_hp as f32 / old_max as f32)).ceil() as u32;
                    unit.set_health(next);
                }
            } else if has_health_pct && old_max > 0 {
                // SetHealthPercent (truncating, with the
                // min-1 floor: `percent > 0` is `old_hp >
                // 0` under `old_max > 0`,
                // `Unit.cpp:8232-8238`).
                #[allow(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss
                )]
                let mut next = (unit.max_health() as f32 * (old_hp as f32 / old_max as f32)) as u32;
                if old_hp > 0 && next == 0 {
                    next = 1;
                }
                unit.set_health(next);
            }
            // Percent power stays alive-gated
            // (`SpellAuras.cpp:4818`); flat power runs
            // un-gated below.
            for e in holder.effects.iter().flatten() {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let power = e.misc_value as usize;
                if power >= 5 {
                    continue;
                }
                if e.aura_type == aura_type::MOD_INCREASE_ENERGY_PERCENT {
                    // SetPower by preserved percent.
                    let old_max = old_max_powers[power];
                    if old_max > 0 {
                        #[allow(
                            clippy::cast_precision_loss,
                            clippy::cast_possible_truncation,
                            clippy::cast_sign_loss
                        )]
                        let next = (unit.max_power(power) as f32
                            * (old_powers[power] as f32 / old_max as f32))
                            as u32;
                        unit.set_power(power, next);
                    }
                }
            }
        }
        // Flat power is UNCONDITIONAL in the oracle
        // (`HandleAuraModIncreaseEnergy`,
        // `SpellAuras.cpp:4798-4807`; `ModifyPower`
        // itself has no alive gate, `Unit.cpp:6372`):
        // death-strips still move current power on the
        // corpse.
        if let Some(unit) = self.unit_base_mut(victim) {
            for e in holder.effects.iter().flatten() {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let power = e.misc_value as usize;
                if power >= 5 {
                    continue;
                }
                if e.aura_type == aura_type::MOD_INCREASE_ENERGY {
                    let cur = i64::from(unit.power(power)) + i64::from(e.amount);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let next = cur.clamp(0, i64::from(unit.max_power(power))) as u32;
                    unit.set_power(power, next);
                }
            }
        }
        // Lifegiving Gem 23783 (`:4779`): the store entry
        // takes the full triggered pipeline (bonuses,
        // threat); partial stores (tests) fall back to a
        // direct heal (residual: no bonus pipeline
        // there).
        if let Some(heal) = lifegiving_heal.filter(|heal| *heal > 0) {
            if self.stores.spells.get(23783).is_some() {
                // 15% of a u32 max fits i32, so the cast
                // cannot wrap.
                #[allow(clippy::cast_possible_wrap)]
                let bp = heal as i32;
                self.triggered_cast(victim, 23783, [Some(bp), None, None]);
            } else {
                self.heal_unit(victim, heal);
            }
        }
        // Aura-133 kill-at-1 sits OUTSIDE the alive gate
        // in the oracle (`:4831-4832`), and so it does
        // here: `kill_unit` no-ops on the dead exactly
        // like `DoKillUnit` (`Unit.cpp:624-625`).
        if has_health_pct && self.unit_base(victim).is_some_and(|u| u.max_health() == 1) {
            self.kill_unit(victim, None);
        }
    }

    /// Post-refresh current health/power adjustments
    /// for a just-removed health/energy holder (the
    /// remove arms of the same handlers; the Last
    /// Stand pre-adjustment already ran in
    /// `remove_aura_at`).
    fn remove_health_energy_adjustments(
        &mut self,
        victim: ObjectGuid,
        holder: &AuraHolder,
        pre: (u32, u32, [u32; 5], [u32; 5]),
    ) {
        let (old_hp, old_max, old_powers, old_max_powers) = pre;
        let has_health_pct = holder
            .effects
            .iter()
            .flatten()
            .any(|e| e.aura_type == aura_type::MOD_INCREASE_HEALTH_PERCENT);
        // Flat power runs FIRST and un-gated (order vs
        // the health arms is unobservable: independent
        // fields): the oracle's remove arm is the same
        // unconditional `ModifyPower`
        // (`SpellAuras.cpp:4806`), so death-strips drop
        // current power on the corpse.
        if let Some(unit) = self.unit_base_mut(victim) {
            for e in holder.effects.iter().flatten() {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let power = e.misc_value as usize;
                if power >= 5 {
                    continue;
                }
                if e.aura_type == aura_type::MOD_INCREASE_ENERGY {
                    let cur = i64::from(unit.power(power)) - i64::from(e.amount);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let next = cur.clamp(0, i64::from(unit.max_power(power))) as u32;
                    unit.set_power(power, next);
                }
            }
        }
        let Some(unit) = self.unit_base_mut(victim).filter(|u| u.is_alive()) else {
            // Dead-or-missing past the power arm: health
            // stays gated and the kill would no-op
            // (`DoKillUnit` guard), so return.
            return;
        };
        if old_max > 0 && matches!(holder.spell_id, 1178 | 9635) {
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let next = (unit.max_health() as f32 * (old_hp as f32 / old_max as f32)).ceil() as u32;
            unit.set_health(next);
        } else if old_max > 0 && has_health_pct {
            // SetHealthPercent min-1 floor, as on apply
            // (`Unit.cpp:8232-8238`).
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let mut next = (unit.max_health() as f32 * (old_hp as f32 / old_max as f32)) as u32;
            if old_hp > 0 && next == 0 {
                next = 1;
            }
            unit.set_health(next);
        }
        // Percent power stays alive-gated
        // (`SpellAuras.cpp:4818`); flat power already
        // ran un-gated above.
        for e in holder.effects.iter().flatten() {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let power = e.misc_value as usize;
            if power >= 5 {
                continue;
            }
            if e.aura_type == aura_type::MOD_INCREASE_ENERGY_PERCENT {
                let old_max_power = old_max_powers[power];
                if old_max_power > 0 {
                    #[allow(
                        clippy::cast_precision_loss,
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss
                    )]
                    let next = (unit.max_power(power) as f32
                        * (old_powers[power] as f32 / old_max_power as f32))
                        as u32;
                    unit.set_power(power, next);
                }
            }
        }
        // Aura-133 kill-at-1 on remove too (the oracle
        // handler has no apply/remove split): live here,
        // dead returned above.
        if has_health_pct && unit.max_health() == 1 {
            self.kill_unit(victim, None);
        }
    }

    /// HP-ratio preservation: stamina-misc percent
    /// mods on `Attributes & 0x10` spells.
    fn hp_ratio_preserve(&self, holder: &AuraHolder) -> bool {
        let has = holder.effects.iter().flatten().any(|e| {
            e.aura_type == aura_type::MOD_TOTAL_STAT_PERCENTAGE && e.misc_value == STAT_STAMINA_I32
        });
        has && self
            .stores
            .spells
            .get(holder.spell_id)
            .is_some_and(|s| s.attributes & 0x10 != 0)
    }

    /// Derived-stat dispatch after a stat-aura register
    /// change.
    fn refresh_derived_stats(&mut self, guid: ObjectGuid) {
        if self.players.contains_key(&guid) {
            // Holders just changed: refresh the maintained
            // Predatory Strikes mult before the cascade
            // consumes it.
            self.recompute_predatory_strikes_mult(guid);
            if let Some(entry) = self.players.get_mut(&guid) {
                entry.player.refresh_derived_stats();
            }
            return;
        }
        if let Some(creature) = self.creatures.get_mut(&guid) {
            creature.refresh_derived_stats();
        }
        self.refresh_weapon_damage_fields(guid);
    }

    /// Passive holder test (C++ `SpellAuraHolder` ctor,
    /// `SpellAuras.cpp:6521`): the passive attribute bit
    /// (`SpellEntry.h:869-873`), or exactly
    /// `DO_NOT_DISPLAY` with duration index 21.
    fn aura_holder_is_passive(spell: &SpellEntry) -> bool {
        const ATTR_PASSIVE: u32 = 0x0000_0040;
        const ATTR_DO_NOT_DISPLAY: u32 = 0x0000_0080;
        const NO_DISPLAY_PASSIVE_DURATION_INDEX: u32 = 21;
        spell.attributes & ATTR_PASSIVE != 0
            || (spell.attributes == ATTR_DO_NOT_DISPLAY
                && spell.duration_index == NO_DISPLAY_PASSIVE_DURATION_INDEX)
    }

    /// Visible-slot need test (C++ `IsNeedVisibleSlot`,
    /// `SpellAuras.cpp:6910-6974`), folded minimally for
    /// the limit code: only the participation arms. The
    /// custom-spell arm (`IsCustomSpell`,
    /// `SpellEntry.h:847`) is vacuous here — C++ sets
    /// `SPELL_INTERNAL_CUSTOM` only for `spell_mod`
    /// overwrites (`SpellMgr.h:666`), which have no Rust
    /// path — so it falls through. The slot-scan gate
    /// (`_AddSpellAuraHolder`, `SpellAuras.cpp:6607`) is
    /// NOT folded: non-participating holders still draw
    /// slots below (named residual).
    fn holder_needs_visible_slot(
        &self,
        victim: ObjectGuid,
        holder: &AuraHolder,
        spell: &SpellEntry,
        passive: bool,
    ) -> bool {
        // Totem auras keep their slots (C++ :6916; `IsTotem`
        // is the summon subtype, `Creature.h:148`, which
        // the live-totem map tracks here).
        let totem_aura = self.totems.contains_key(&holder.caster);
        let persistent = spell.effects[0].effect == effect::PERSISTENT_AREA_AURA;
        let mut persistent_secondary = false;
        for (i, eff) in spell.effects.iter().enumerate() {
            // Slots with no built aura are skipped unless
            // the spell itself is persistent (dynobj
            // delivery builds them later; C++ :6923-6929).
            if holder.effects[i].is_none() && !persistent {
                continue;
            }
            match eff.effect {
                effect::APPLY_AREA_AURA_PET | effect::APPLY_AREA_AURA_PARTY => {
                    // C++ :6934-6937. A missing built effect
                    // reads as NONE (no data spell mixes a
                    // persistent effect with an area-aura
                    // one, so C++ never null-derefs there).
                    let aura_name = holder.effects[i].map_or(aura_type::NONE, |e| e.aura_type);
                    return (victim != holder.caster || totem_aura || !passive)
                        && aura_name != aura_type::NONE;
                }
                // Only plain-damage persistent auras
                // skip the slot (C++ :6940-6946).
                effect::PERSISTENT_AREA_AURA
                    if eff.apply_aura_name != aura_type::PERIODIC_DAMAGE =>
                {
                    persistent_secondary = true;
                }
                _ => {}
            }
        }
        // Damage-only persistent auras (Blizzard, Rain of
        // Fire, Volley) take no slot (C++ :6963-6966).
        if persistent && !persistent_secondary {
            return false;
        }
        // Visuals always take a slot (C++ :6968-6970).
        if spell.spell_visual != 0 {
            return true;
        }
        // Passive auras (except totem auras) take none
        // (C++ :6972-6973).
        !passive || totem_aura
    }

    /// Buff-limit category (C++
    /// `CalculateForBuffLimit`,
    /// `SpellAuras.cpp:7412-7424`): permanent 3,
    /// other-caster 2, item-cast 1, self-cast 0.
    fn buff_limit_score(permanent: bool, self_cast: bool, from_item: bool) -> u8 {
        match (permanent, self_cast, from_item) {
            (true, _, _) => 3,
            (false, false, _) => 2,
            (false, true, true) => 1,
            (false, true, false) => 0,
        }
    }

    /// First spell of the rank chain (C++
    /// `GetFirstSpellInChain`, `SpellMgr.h:476-482`):
    /// the chain head, or the spell itself when
    /// unchained.
    fn first_spell_in_chain(&self, spell_id: u32) -> u32 {
        self.stores
            .spells
            .chain_node(spell_id)
            .map_or(spell_id, |node| node.first)
    }

    /// Debuff-limit category (C++
    /// `CalculateForDebuffLimit`,
    /// `SpellAuras.cpp:7436-7880`): family checks in
    /// C++ order (first hit wins), then the
    /// first-rank switch, then the per-effect
    /// fallback, then the triggered clamp /
    /// channeled floor.
    #[allow(clippy::too_many_lines)] // one first-rank table port
    fn debuff_limit_score(spell: &SpellEntry, first_rank: u32, triggered: bool) -> u8 {
        const FAMILY_WARRIOR: u32 = 4;
        const FAMILY_DRUID: u32 = 7;
        const FAMILY_ROGUE: u32 = 8;
        // `IsFitToFamily<F, CF>()` (`SpellEntry.h:690-694`):
        // family id plus one class-flag bit
        // (`SpellClassMask.h` bit indices below).
        let fit = |family: u32, bit: u32| {
            spell.spell_family_name == family && spell.spell_family_flags & (1u64 << bit) != 0
        };
        if fit(FAMILY_ROGUE, 3) {
            return 1; // Gouge (`CF_ROGUE_GOUGE`)
        }
        if fit(FAMILY_ROGUE, 8) {
            return 2; // Garrote (`CF_ROGUE_GARROTE`)
        }
        if fit(FAMILY_ROGUE, 20) {
            return 2; // Rupture (`CF_ROGUE_RUPTURE`)
        }
        if fit(FAMILY_WARRIOR, 5) {
            return 2; // Rend (`CF_WARRIOR_REND`)
        }
        if fit(FAMILY_DRUID, 12) {
            return 2; // Rake (`CF_DRUID_RAKE_CLAW`)
        }
        if fit(FAMILY_DRUID, 23) {
            return 2; // Rip (`CF_DRUID_RIP_BITE`)
        }
        if fit(FAMILY_WARRIOR, 1) {
            return 3; // Hamstring (`CF_WARRIOR_HAMSTRING`)
        }
        if fit(FAMILY_ROGUE, 21) {
            return 3; // Kidney Shot (`CF_ROGUE_KIDNEY_SHOT`)
        }
        if fit(FAMILY_DRUID, 13) {
            return 3; // Bash (`CF_DRUID_BASH`)
        }
        if fit(FAMILY_ROGUE, 19) {
            return 3; // Expose Armor (`CF_ROGUE_EXPOSE_ARMOR`)
        }
        if fit(FAMILY_WARRIOR, 14) {
            return 3; // Sunder Armor (`CF_WARRIOR_SUNDER_ARMOR`)
        }
        if fit(FAMILY_WARRIOR, 7) {
            return 3; // Thunder Clap (`CF_WARRIOR_THUNDER_CLAP`)
        }
        if fit(FAMILY_ROGUE, 25) {
            return 3; // Hemorrhage (`CF_ROGUE_HEMORRHAGE`)
        }
        if fit(FAMILY_WARRIOR, 27) {
            return 3; // Mocking Blow (`CF_WARRIOR_MOCKING_BLOW`)
        }
        if fit(FAMILY_WARRIOR, 25) {
            return 3; // Mortal Strike (`CF_WARRIOR_MORTAL_STRIKE`)
        }
        if fit(FAMILY_WARRIOR, 17) {
            return 4; // Demoralizing Shout (`CF_WARRIOR_DEMORALIZING_SHOUT`)
        }
        if fit(FAMILY_DRUID, 3) {
            return 4; // Demoralizing Roar (`CF_DRUID_DEMORALIZING_ROAR`)
        }
        // First-rank switch (`SpellAuras.cpp:7560-7817`).
        match first_rank {
            // Category 0: secondary / crowd-control effects.
            1604 | 2094 | 3409 | 11201 | 3600 | 4066 | 4067 | 4069 | 4507 | 5246 | 5530 | 6358
            | 6788 | 9672 | 339 | 2908 | 8056 | 8122 | 605 | 6770 | 18202 | 18075 | 17511
            | 17504 | 17484 | 17483 | 17407 | 17196 | 16406 | 14914 | 21162 | 13752 | 12328
            | 13526 | 13318 | 11366 | 133 | 12721 | 24388 | 21159 | 21151 | 12421 | 12562 | 118
            | 13237 | 13327 | 13747 | 13808 | 14251 | 3355 | 14308 | 14309 | 15235 | 15487
            | 8034 | 16454 | 17153 | 5484 | 18093 | 18118 | 18223 | 710 | 18798 | 19229 | 19410
            | 19755 | 19784 | 19872 | 19975 | 19974 | 19973 | 19972 | 19971 | 19970 | 20066
            | 20586 | 24375 | 24394 => 0,
            // Category 1: stand-alone casts with minor raid value.
            1833 | 5917 | 7922 | 9658 | 10578 | 2096 | 453 | 1714 | 11103 | 11113 | 2974 | 3043
            | 16413 | 16415 | 17330 | 17506 | 17639 | 18289 | 18425 | 18469 | 18498 | 19821
            | 20184 | 20511 | 22639 | 23023 | 28272 => 1,
            // Category 2: secondary results with raid-wide benefits.
            12579 | 67 | 26017 | 26018 | 23605 | 702 | 11374 | 8921 | 18265 | 980 | 13797
            | 1978 | 21992 | 2818 | 348 | 23577 | 17315 | 16928 | 17877 | 23415 | 9035 | 2944
            | 24640 | 12766 | 2943 | 19249 | 19251 | 19252 | 19253 | 19254 | 8050 | 172 | 16528
            | 15258 | 13003 | 589 | 12654 => 2,
            // Category 3: intentional casts with group/raid benefits.
            355 | 603 | 676 | 1161 | 1543 | 2855 | 4068 | 5116 | 5209 | 5782 | 770 | 16857
            | 120 | 10 | 2120 | 122 | 853 | 5760 | 8692 | 11398 | 1120 | 5740 | 689 | 5138
            | 704 | 1490 | 12323 | 11071 | 12543 | 12798 | 12809 | 13218 | 13810 | 3034 | 1510
            | 13812 | 1130 | 15286 | 15268 | 15407 | 16922 | 17364 | 16914 | 17794 | 6789
            | 17862 | 18656 | 2637 | 19185 | 10797 | 19503 | 19675 | 19769 | 20006 | 21183
            | 20188 | 20300 | 20301 | 20302 | 20303 | 20185 | 20344 | 20345 | 20346 | 20186
            | 20354 | 20355 | 20549 | 20253 | 20614 | 20615 | 20116 | 26573 | 21152 | 22959
            | 23454 | 23694 | 24423 | 5570 | 116 | 25999 => 3,
            // Category 4: highest-priority debuffs.
            6136 | 6795 | 17331 | 27648 | 24323 | 24322 | 28732 | 25181 | 25177 | 25178 | 25180
            | 25183 | 7321 | 16597 | 20005 => 4,
            _ => {
                // Per-effect fallback (C++ :7819-7869): the max
                // over the spell's aura types, with two
                // immediate returns.
                let mut score = 0;
                for eff in &spell.effects {
                    let aura = eff.apply_aura_name;
                    if aura == 0 {
                        continue;
                    }
                    if aura == aura_type::RANGED_ATTACK_POWER_ATTACKER_BONUS {
                        return 3; // Expose Weakness
                    }
                    if aura == aura_type::DUMMY
                        && spell.spell_visual == 3582
                        && spell.spell_icon_id == 150
                    {
                        return 3; // Vampiric Embrace
                    }
                    let effect_score = match aura {
                        aura_type::MOD_TAUNT
                        | aura_type::MOD_THREAT
                        | aura_type::MOD_CHARM
                        | aura_type::MOD_FEAR
                        | aura_type::MOD_CONFUSE
                        | aura_type::MOD_POSSESS
                        | aura_type::MOD_STUN => 4,
                        aura_type::MOD_RESISTANCE
                        | aura_type::MOD_LANGUAGE
                        | aura_type::MOD_STALKED
                        | aura_type::MOD_DISARM
                        | aura_type::MOD_DAMAGE_PERCENT_TAKEN
                        | aura_type::PREVENTS_FLEEING
                        | aura_type::MOD_ATTACKER_SPELL_CRIT_CHANCE
                        | aura_type::MOD_MELEE_HASTE
                        | aura_type::MOD_ATTACK_POWER
                        | aura_type::MOD_DAMAGE_DONE
                        | aura_type::MOD_DAMAGE_TAKEN
                        | aura_type::MOD_HEALING_PCT => 3,
                        aura_type::PERIODIC_DAMAGE
                        | aura_type::PERIODIC_DAMAGE_PERCENT
                        | aura_type::PERIODIC_LEECH => 1,
                        _ => 0,
                    };
                    score = score.max(effect_score);
                }
                // Triggered clamp / channeled floor (C++
                // :7871-7879).
                if triggered {
                    if score > 2 { 2 } else { 0 }
                } else if spell.is_channeled() && score < 1 {
                    1
                } else {
                    score
                }
            }
        }
    }

    /// Visible-slot-limit state for one add (C++ last-aura
    /// gate, `SpellAuras.cpp:292-301`): participation from
    /// the need-slot arms, then the polarity score.
    /// Unknown spells fail open (affected): the client
    /// renders them, so they must count. Their buff
    /// score still uses the holder-level arms
    /// (permanent/caster/item need no entry); their
    /// debuff score is 0 (family/chain/effects all
    /// need the entry).
    fn visible_slot_limit_state(&self, victim: ObjectGuid, holder: &AuraHolder) -> (bool, u8) {
        let Some(spell) = self.stores.spells.get(holder.spell_id) else {
            if holder.positive {
                let score = Self::buff_limit_score(
                    holder.duration_ms == -1,
                    holder.caster == victim,
                    holder.from_item,
                );
                return (true, score);
            }
            return (true, 0);
        };
        let passive = Self::aura_holder_is_passive(spell);
        if !self.holder_needs_visible_slot(victim, holder, spell, passive) {
            return (false, 0);
        }
        if holder.positive {
            // Permanent covers max-duration -1 plus the
            // passive-no-visual shape (C++ :6534-6535).
            let permanent = holder.duration_ms == -1
                || (passive && (spell.duration_index == 0 || spell.spell_visual == 0));
            let score =
                Self::buff_limit_score(permanent, holder.caster == victim, holder.from_item);
            (true, score)
        } else {
            let first = self.first_spell_in_chain(holder.spell_id);
            let score = Self::debuff_limit_score(spell, first, holder.triggered);
            (true, score)
        }
    }

    /// Least-important-holder eviction (C++
    /// `RemoveAuraDueToVisibleSlotLimit`,
    /// `Unit.cpp:3539-3560`): among participating
    /// same-polarity holders, evict the `(score,
    /// apply-time, spell-id)` minimum — the strict
    /// scan reproduces the C++ spell-id-ordered
    /// multimap (`Unit.h:327`) over the
    /// insertion-ordered vec (first-inserted wins
    /// full ties, matching same-key order).
    /// Returns the evicted index (`None` when the
    /// victim is gone). There is no in-use skip:
    /// holders are never mutated reentrantly here
    /// (named residual).
    fn remove_aura_due_to_visible_slot_limit(
        &mut self,
        victim: ObjectGuid,
        newcomer: usize,
    ) -> Option<usize> {
        let loser = self.unit_base(victim).and_then(|unit| {
            let positive = unit.auras.get(newcomer)?.positive;
            let mut best: Option<(usize, u8, u32, u32)> = None;
            for (index, holder) in unit.auras.iter().enumerate() {
                if !holder.affected || holder.positive != positive {
                    continue;
                }
                let key = (holder.visible_score, holder.apply_time_ms, holder.spell_id);
                let worse = best.is_some_and(|(_, score, time, id)| {
                    // `IsMoreImportantVisualAuraThan`
                    // (`SpellAuras.cpp:395-402`): higher
                    // score wins; ties go to the newer
                    // holder, so the older is evicted
                    // first. The spell-id leg reproduces
                    // the multimap key order (`Unit.h:327`).
                    score > key.0
                        || (score == key.0 && time > key.1)
                        || (score == key.0 && time == key.1 && id > key.2)
                });
                if best.is_none() || worse {
                    best = Some((index, key.0, key.1, key.2));
                }
            }
            // No candidate (cannot happen: the newcomer
            // participates): C++ defaults to the newcomer
            // (`Unit.cpp:3555-3557`).
            Some(best.map_or(newcomer, |(index, _, _, _)| index))
        });
        let loser = loser?;
        self.remove_aura_at(victim, loser);
        Some(loser)
    }

    /// Newcomer index by identity (last match: pushes
    /// always append). A push index would go stale if a
    /// script hook removed a holder ahead of it.
    fn newcomer_index(
        &self,
        victim: ObjectGuid,
        spell_id: u32,
        caster: ObjectGuid,
    ) -> Option<usize> {
        self.unit_base(victim).and_then(|unit| {
            unit.auras
                .iter()
                .rposition(|holder| holder.spell_id == spell_id && holder.caster == caster)
        })
    }

    /// Single-target tracking update on apply
    /// (`Unit::AddSpellAuraHolder`, `Unit.cpp:3437-3466`):
    /// when the new holder's spell carries the
    /// single-target flag and the caster is on the map
    /// (`holder->GetCaster()` null-gate), strip the
    /// caster's pairing tracked spells on other victims
    /// (`RemoveAurasDueToSpell`, no caster filter,
    /// `:3454`), then register the new spell -> victim.
    /// Runs before the holder insert, like the oracle
    /// scan (which runs before `:3474`).
    fn track_single_target_apply(
        &mut self,
        victim: ObjectGuid,
        caster: ObjectGuid,
        spell: &SpellEntry,
    ) {
        use mangos_spells::entry::is_single_target_spells;
        if !spell.has_single_target_aura() {
            return;
        }
        if self.unit_base(caster).is_none() {
            return;
        }
        let mut strip: Vec<(u32, ObjectGuid)> = Vec::new();
        for ((track_caster, track_spell), track_victim) in &self.single_cast_targets {
            if *track_caster != caster || *track_victim == victim {
                continue;
            }
            let paired = self
                .stores
                .spells
                .get(*track_spell)
                .is_some_and(|tracked| is_single_target_spells(tracked, spell));
            if paired {
                strip.push((*track_spell, *track_victim));
            }
        }
        for (spell_id, target) in strip {
            self.single_cast_targets.remove(&(caster, spell_id));
            self.remove_auras_due_to_spell(target, spell_id);
        }
        self.single_cast_targets.insert((caster, spell.id), victim);
    }

    /// `Unit::RemoveNotOwnSingleTargetAuras`
    /// (`Unit.cpp:3974-3988`) at unit removal: strip the
    /// leaving unit's other-caster flagged holders, then
    /// purge its caster tracking — tracked entries on
    /// other victims are erased and those victims lose
    /// the caster's holders of that spell
    /// (`RemoveAurasByCasterSpell`, `:4002`).
    /// Self-targeted entries survive, like the oracle's
    /// `!= GetObjectGuid` gate. Called at both
    /// unit-removal sites (creature despawn, player
    /// logout), mirroring the `RemoveFromWorld` purge.
    pub(crate) fn purge_single_cast_state(&mut self, guid: ObjectGuid) {
        let mut owned: Vec<usize> = Vec::new();
        if let Some(unit) = self.unit_base(guid) {
            for (index, holder) in unit.auras.iter().enumerate() {
                if holder.caster != guid
                    && self
                        .stores
                        .spells
                        .get(holder.spell_id)
                        .is_some_and(mangos_spells::SpellEntry::has_single_target_aura)
                {
                    owned.push(index);
                }
            }
        }
        for index in owned.into_iter().rev() {
            self.remove_aura_at(guid, index);
        }
        let mut tracked: Vec<(u32, ObjectGuid)> = Vec::new();
        for ((caster, spell_id), target) in &self.single_cast_targets {
            if *caster == guid && *target != guid {
                tracked.push((*spell_id, *target));
            }
        }
        for (spell_id, target) in tracked {
            self.single_cast_targets.remove(&(guid, spell_id));
            self.remove_aura_by_caster_spell(target, spell_id, guid);
        }
    }

    /// Add a holder: visible-slot-limit stamping, slot
    /// allocation (positive slots 0..32, negative
    /// 32..48), field writes, modifier application.
    /// Past the limit the least-important holder is
    /// evicted (possibly the newcomer, which then
    /// lands nothing).
    #[allow(clippy::too_many_lines)] // one add-aura-holder path
    fn add_aura_holder(&mut self, victim: ObjectGuid, mut holder: AuraHolder) {
        holder.apply_time_ms = self.now_ms;
        // Single-target tracking runs before the insert
        // (oracle scan before `:3474`).
        if let Some(spell) = self.stores.spells.get(holder.spell_id).cloned() {
            self.track_single_target_apply(victim, holder.caster, &spell);
        }
        // Limit participation + score before the push (the
        // slot scan runs after the limit check below).
        let (holder_affected, holder_score) = self.visible_slot_limit_state(victim, &holder);
        holder.affected = holder_affected;
        holder.visible_score = holder_score;
        holder.slot = NULL_AURA_SLOT;
        let holder_spell_id = holder.spell_id;
        let holder_caster_guid = holder.caster;
        let holder_positive = holder.positive;
        let holder_duration_ms = holder.duration_ms;
        let has_ap = Self::holder_has_ap_mod(&holder);
        let has_disarm = holder
            .effects
            .iter()
            .flatten()
            .any(|e| e.aura_type == aura_type::MOD_DISARM);
        let has_dmg = Self::holder_has_dmg_mod(&holder);
        // The SoC damage side effect needs the family fit
        // (store-backed), computed once here and reused by
        // the dispatch below.
        let dmg_fit_early = self.dmg_aura_fit(victim, &holder);
        let has_soc = dmg_fit_early.soc
            && holder
                .effects
                .iter()
                .flatten()
                .any(|e| e.aura_type == aura_type::MOD_ATTACKSPEED);
        let has_stat = Self::holder_has_stat_mod(&holder);
        let has_health_energy = Self::holder_has_health_energy_mod(&holder);
        let has_pct = Self::holder_has_pct_mod(&holder);
        let has_pred = self.predatory_strikes_amount(&holder).is_some();
        let has_armor = Self::holder_has_resist_armor_mod(&holder);
        let hp_before = if has_stat && self.hp_ratio_preserve(&holder) {
            self.unit_base_mut(victim)
                .filter(|u| u.is_alive())
                .map(|u| (u.health(), u.max_health()))
        } else {
            None
        };
        // Captured un-gated: a dead victim (a
        // death-persistent apply) still feeds the flat
        // power arm; the callee gates the health arms
        // itself.
        let vitals_before = if has_health_energy {
            self.unit_base_mut(victim).map(|u| {
                (
                    u.health(),
                    u.max_health(),
                    core::array::from_fn(|p| u.power(p)),
                    core::array::from_fn(|p| u.max_power(p)),
                )
            })
        } else {
            None
        };
        // Script on-before-apply (holder level, per
        // present effect) runs before the apply
        // handlers.
        self.aura_script_on_before_apply(victim, &mut holder, true, AuraRemoveMode::Default);
        // Total-threat effects fan out on real adds
        // (`Aura::HandleAuraModTotalThreat`,
        // `SpellAuras.cpp:3810`); captured before the
        // holder moves into the unit.
        #[allow(clippy::cast_precision_loss)]
        let total_threat: Vec<(ObjectGuid, f32)> = holder
            .effects
            .iter()
            .flatten()
            .filter(|e| e.aura_type == aura_type::MOD_TOTAL_THREAT)
            .map(|e| (holder.caster, e.amount as f32))
            .collect();
        // Taunt effects fan out on real adds
        // (`Aura::HandleModTaunt`,
        // `SpellAuras.cpp:3829-3857`); captured before the
        // holder moves into the unit. One entry per
        // effect: C++ fires the handler per aura, and
        // the second `TauntApply` no-ops on the live
        // temp, as does the wrapper.
        let taunt_apply: Vec<ObjectGuid> = holder
            .effects
            .iter()
            .flatten()
            .filter(|e| e.aura_type == aura_type::MOD_TAUNT)
            .map(|_| holder.caster)
            .collect();
        // Snapshot the (possibly arm-adjusted) script state:
        // the holder moves into the unit below.
        let applied_state = holder.script_state;
        // Exclusive-aware apply BEFORE the push (the
        // newcomer is not in the list during its own
        // lookup — no `except`).
        self.apply_holder_exclusive(victim, &holder);
        // The slot write waits for the post-limit scan
        // below (C++ assigns the slot after the limit
        // check, `Unit.cpp:3520-3521`).
        let landed = if let Some(unit) = self.unit_base_mut(victim) {
            unit.auras.push(holder);
            true
        } else {
            false
        };
        if landed {
            self.aura_script_on_after_apply(
                victim,
                holder_spell_id,
                holder_caster_guid,
                true,
                AuraRemoveMode::Default,
                applied_state,
            );
            self.aura_dummy_for_spell(victim, holder_spell_id, true);
        }
        if landed {
            // Fresh holder on the victim: the caster's VS countdown
            // starts (design §7.4 cadence). Positive auras and other
            // casters are filtered at snapshot time, not here.
            self.vs_dirty.insert(victim);
            for (caster, amount) in total_threat {
                self.total_threat_aura_fanout(victim, caster, amount, true);
            }
            // Threat order with the total-threat loop is
            // unobservable: a total-threat set overwrites
            // the stored temp either way, and a live temp
            // blocks the taunt raise either way.
            for taunter in taunt_apply {
                self.taunt_aura_apply(victim, taunter);
            }
        }
        // Visible-slot-limit check (C++ `AddSpellAuraHolder`,
        // `Unit.cpp:3495-3519`): the newcomer is in the list,
        // so the count includes it; the eviction can remove
        // the newcomer itself.
        if holder_affected
            && let Some(index) = self.newcomer_index(victim, holder_spell_id, holder_caster_guid)
        {
            let limit = if holder_positive {
                usize::from(MAX_POSITIVE_AURAS)
            } else {
                self.config.debuff_limit as usize
            };
            let over = self.unit_base(victim).is_some_and(|unit| {
                unit.auras
                    .iter()
                    .filter(|holder| holder.affected && holder.positive == holder_positive)
                    .count()
                    > limit
            });
            if over
                && self
                    .remove_aura_due_to_visible_slot_limit(victim, index)
                    .is_some_and(|loser| loser == index)
            {
                // The newcomer lost: the removal already
                // un-applied and refreshed, so nothing
                // lands (C++ returns false, `Unit.cpp:3506`).
                return;
            }
        }
        // A script may have dropped the newcomer (C++
        // deleted-holder bail, `Unit.cpp:3483-3489`): no
        // slot and no tail for a ghost. Re-resolved: the
        // eviction shifts followers down.
        let Some(index) = self.newcomer_index(victim, holder_spell_id, holder_caster_guid) else {
            return;
        };
        // Post-limit slot scan: eviction freed a slot when
        // one was needed.
        let slot = {
            let range = if holder_positive {
                0..MAX_POSITIVE_AURAS
            } else {
                MAX_POSITIVE_AURAS..MAX_AURAS
            };
            let mut found = NULL_AURA_SLOT;
            if let Some(unit) = self.unit_base_mut(victim) {
                let values = unit.values();
                for s in range {
                    if values.get_u32(offsets::UNIT_FIELD_AURA + u16::from(s)) == 0 {
                        found = s;
                        break;
                    }
                }
            }
            found
        };
        if let Some(unit) = self.unit_base_mut(victim) {
            let snapshot = unit.auras.get_mut(index).map(|holder| {
                holder.slot = slot;
                holder.clone()
            });
            if let Some(snapshot) = snapshot {
                Self::write_aura_slot(unit, &snapshot, false);
            }
        }
        // Disarm flag before the derived refreshes: the damage
        // arm reads it (the oracle sets the flag, then updates
        // damage, `SpellAuras.cpp:3427/:3436`).
        self.refresh_disarm_flag(victim);
        if has_stat || has_health_energy || has_pct || has_pred || has_armor {
            self.refresh_derived_stats(victim);
            if let Some((cur, max)) = hp_before
                && max > 0
                && let Some(unit) = self.unit_base_mut(victim)
            {
                #[allow(clippy::cast_possible_truncation)]
                let scaled =
                    (u64::from(unit.max_health()) * u64::from(cur) / u64::from(max)) as u32;
                unit.set_health(scaled);
            }
            if landed && has_health_energy {
                // Re-borrow the landed holder (last
                // pushed) for its effect amounts.
                let landed_holder = self.unit_base(victim).and_then(|u| u.auras.last().cloned());
                if let Some(h) = landed_holder {
                    self.apply_health_energy_adjustments(victim, &h, vitals_before);
                }
            }
        }
        // Disarm toggles per-hand damage mods via the useable
        // gate (the oracle unapplies/reapplies them around the
        // flag flip, `SpellAuras.cpp:3421-3422`), so the groups
        // re-derive before the fields re-read them.
        if has_disarm {
            self.recompute_damage_aura_totals(victim);
        }
        if has_ap || has_disarm || has_dmg || has_soc {
            self.refresh_weapon_damage_fields(victim);
        }
        self.send_aura_duration(victim, slot, holder_duration_ms);
        self.refresh_display(victim);
        self.refresh_immune_state(victim);
        self.refresh_attack_speed(victim);
        self.refresh_skill_bonuses(victim);
        self.refresh_speed(victim);
        self.refresh_cc_flags(victim);
        self.refresh_ghost_flag(victim);
    }

    /// Holder-derived ghost bits: the ghost vis byte
    /// on any unit, plus the ghost player flag on
    /// players, while any ghost effect is present.
    /// Recompute-style.
    pub(crate) fn refresh_ghost_flag(&mut self, guid: ObjectGuid) {
        // Vis-flag offset and ghost bit.
        const VIS_FLAG_OFFSET: u8 = 3;
        const VIS_FLAG_GHOST: u8 = 0x01;
        let ghost = self
            .aura_holders(guid)
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .any(|e| e.aura_type == aura_type::GHOST);
        if let Some(unit) = self.unit_base_mut(guid) {
            let values = unit.world.object.values_mut();
            if ghost {
                values.set_byte_flag(offsets::UNIT_FIELD_BYTES_1, VIS_FLAG_OFFSET, VIS_FLAG_GHOST);
            } else {
                values.remove_byte_flag(
                    offsets::UNIT_FIELD_BYTES_1,
                    VIS_FLAG_OFFSET,
                    VIS_FLAG_GHOST,
                );
            }
            if guid.is_player() {
                if ghost {
                    values.set_flag(offsets::PLAYER_FLAGS, 0x0000_0010);
                } else {
                    values.remove_flag(offsets::PLAYER_FLAGS, 0x0000_0010);
                }
            }
        }
    }

    /// Holder-derived CC flag bits (set directly
    /// elsewhere; recomputation is equivalent and
    /// removal-safe). Movement generators for
    /// fear/confuse are not modeled; the flags feed
    /// the cast-prevention gate and client display.
    pub(crate) fn refresh_cc_flags(&mut self, guid: ObjectGuid) {
        let holders = self.aura_holders(guid);
        let mut bits = 0u32;
        for e in holders.iter().flat_map(|h| h.effects.iter().flatten()) {
            bits |= match e.aura_type {
                aura_type::MOD_STUN => UNIT_FLAG_STUNNED,
                aura_type::MOD_CONFUSE => UNIT_FLAG_CONFUSED,
                aura_type::MOD_FEAR => UNIT_FLAG_FLEEING,
                aura_type::MOD_SILENCE => UNIT_FLAG_SILENCED,
                aura_type::MOD_PACIFY => UNIT_FLAG_PACIFIED,
                aura_type::MOD_PACIFY_SILENCE => UNIT_FLAG_PACIFIED | UNIT_FLAG_SILENCED,
                _ => 0,
            };
        }
        if let Some(unit) = self.unit_base_mut(guid) {
            let values = unit.world.object.values_mut();
            let cur = values.get_u32(offsets::UNIT_FIELD_FLAGS);
            let next = (cur & !UNIT_FLAG_CC_MASK) | bits;
            if next != cur {
                values.set_u32(offsets::UNIT_FIELD_FLAGS, next);
            }
        }
    }

    /// Holder-derived disarm bit (`HandleAuraModDisarm`,
    /// `SpellAuras.cpp:3393-3436`): set while any
    /// `MOD_DISARM` effect is present, cleared when the
    /// last one leaves (the oracle's `:3400` early
    /// return, removal-safe by recompute). Players and
    /// creatures alike take the flag
    /// (`CanUseEquippedWeapon`, `Unit.h:976-990`); the
    /// player weapon-mod juggling (`:3409-3430`) and
    /// attack-time resets have no Rust path and stay
    /// out.
    pub(crate) fn refresh_disarm_flag(&mut self, guid: ObjectGuid) {
        let disarmed = self
            .aura_holders(guid)
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .any(|e| e.aura_type == aura_type::MOD_DISARM);
        if let Some(unit) = self.unit_base_mut(guid) {
            let values = unit.world.object.values_mut();
            if disarmed {
                values.set_flag(offsets::UNIT_FIELD_FLAGS, UNIT_FLAG_DISARMED);
            } else {
                values.remove_flag(offsets::UNIT_FIELD_FLAGS, UNIT_FLAG_DISARMED);
            }
        }
    }

    /// Removes auras with interrupt flags (flags,
    /// except-spell variant).
    pub(crate) fn remove_auras_with_interrupt_flags(
        &mut self,
        victim: ObjectGuid,
        flags: u32,
        except_spell: u32,
    ) {
        let indices: Vec<usize> = self
            .aura_holders(victim)
            .iter()
            .enumerate()
            .filter(|(_, h)| {
                h.spell_id != except_spell
                    && self
                        .stores
                        .spells
                        .get(h.spell_id)
                        .is_some_and(|s| s.aura_interrupt_flags & flags != 0)
            })
            .map(|(i, _)| i)
            .collect();
        for index in indices.into_iter().rev() {
            self.remove_aura_at(victim, index);
        }
    }

    /// Removes spells causing an aura kind.
    pub(crate) fn remove_spells_causing_aura(&mut self, victim: ObjectGuid, kind: u32) {
        let indices: Vec<usize> = self
            .aura_holders(victim)
            .iter()
            .enumerate()
            .filter(|(_, h)| h.effects.iter().flatten().any(|e| e.aura_type == kind))
            .map(|(i, _)| i)
            .collect();
        for index in indices.into_iter().rev() {
            self.remove_aura_at(victim, index);
        }
    }

    fn send_mount_result(&mut self, guid: ObjectGuid, result: u32) {
        if !self.players.contains_key(&guid) {
            return;
        }
        let mut payload = PacketWriter::new();
        payload.write_u32_le(result);
        self.send_to_player(
            guid,
            WorldPacket::with_body(op::SMSG_MOUNTRESULT, payload.into_vec()),
        );
    }

    fn send_dismount_result(&mut self, guid: ObjectGuid, result: u32) {
        if !self.players.contains_key(&guid) {
            return;
        }
        let mut payload = PacketWriter::new();
        payload.write_u32_le(result);
        self.send_to_player(
            guid,
            WorldPacket::with_body(op::SMSG_DISMOUNTRESULT, payload.into_vec()),
        );
    }

    /// Holder-derived mount/transform display state
    /// (recompute: display ids are chosen only on
    /// state transitions, matching apply-time rolls;
    /// the transform winner simulates precedence over
    /// holders in apply order, which equals
    /// removal-time last-negative-else-last re-apply).
    /// Mount/dismount interrupt live channeled casts
    /// by channel flags, and transform removal falls
    /// back to the form display when shapeshifted
    /// (both converted). Mount pet halves are live:
    /// default-config disable/enable plus the
    /// config-true temporary-unsummon/resummon pair
    /// (`pet_mount_transition`). The
    /// extra-attack reset needs nothing: C++
    /// `ResetExtraAttacks` has no in-tree callers, so the
    /// queued count correctly survives recompute (queue
    /// exists as `extra_attacks` since JEF-494).
    #[allow(clippy::too_many_lines)] // mount/dismount/transform/form recompute arms
    pub(crate) fn refresh_display(&mut self, guid: ObjectGuid) {
        use mangos_entities::creature::{
            DisplayResolver, choose_display_id_for_template, random_gender_display,
        };
        let holders = self.aura_holders(guid);
        let find_effect = |kind: u32| {
            holders
                .iter()
                .flat_map(|h| h.effects.iter().flatten().map(move |e| (h, e)))
                .find(|(_, e)| e.aura_type == kind)
        };
        // ---- MOUNTED ----
        let mounted_now = self.unit_base_mut(guid).map_or(0, |u| {
            u.values().get_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID)
        });
        #[allow(clippy::cast_sign_loss)]
        let mount_entry = find_effect(aura_type::MOUNTED).map(|(_, e)| e.misc_value as u32);
        match (mounted_now != 0, mount_entry) {
            (false, Some(entry)) => {
                let stores = &self.stores;
                let resolver = DisplayResolver {
                    scale_for_display: &|id| stores.scale_for_display(id),
                    model_for_display: &|id| stores.model_for_display(id),
                };
                let display = stores.creature_templates.get(entry).map_or(0, |info| {
                    let (id, _) = choose_display_id_for_template(info, &resolver, &mut self.rng);
                    random_gender_display(&stores.display_addons, id, &mut self.rng)
                });
                if display == 0 {
                    // Mount(0): strip + not-mountable.
                    self.remove_spells_causing_aura(guid, aura_type::MOUNTED);
                    self.send_mount_result(guid, 3);
                } else {
                    if let Some(unit) = self.unit_base_mut(guid) {
                        unit.values()
                            .set_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID, display);
                    }
                    // Channel interrupt before the aura
                    // strip (`Unit::Mount`, `Unit.cpp:5975`).
                    self.interrupt_channeled_with_flags(guid, aura_interrupt_flag::MOUNT_CANCELS);
                    self.remove_auras_with_interrupt_flags(
                        guid,
                        aura_interrupt_flag::MOUNT_CANCELS,
                        0,
                    );
                    self.send_mount_result(guid, 10);
                    self.pet_mount_transition(guid, true);
                }
            }
            (true, None) => {
                if let Some(unit) = self.unit_base_mut(guid) {
                    unit.values().set_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID, 0);
                }
                // Channel interrupt before the aura
                // strip (`Unit::Unmount`, `Unit.cpp:5993`).
                self.interrupt_channeled_with_flags(guid, aura_interrupt_flag::DISMOUNT_CANCELS);
                self.remove_auras_with_interrupt_flags(
                    guid,
                    aura_interrupt_flag::DISMOUNT_CANCELS,
                    0,
                );
                self.send_dismount_result(guid, 3);
                self.pet_mount_transition(guid, false);
            }
            _ => {}
        }
        // ---- TRANSFORM ----
        let mut winner: Option<(u32, i32, bool)> = None;
        for h in &holders {
            for e in h.effects.iter().flatten() {
                if e.aura_type != aura_type::TRANSFORM {
                    continue;
                }
                let wins = match winner {
                    None => true,
                    Some((_, _, cur_positive)) => !h.positive || cur_positive,
                };
                if wins {
                    winner = Some((h.spell_id, e.misc_value, h.positive));
                }
            }
        }
        let current_spell = self.unit_base_mut(guid).map_or(0, |u| u.transform_spell);
        match winner {
            None if current_spell != 0 => {
                let native = self.unit_base_mut(guid).map_or(0, |u| {
                    u.values().get_u32(offsets::UNIT_FIELD_NATIVEDISPLAYID)
                });
                let model = self.stores.model_for_display(native);
                if let Some(unit) = self.unit_base_mut(guid) {
                    unit.transform_spell = 0;
                    unit.shapeshift_display_id = 0;
                    if native != 0 {
                        unit.set_display_id(native, model);
                    }
                    if let Some(base) = unit.transform_base_scale.take() {
                        unit.world.object.set_object_scale(base);
                    }
                }
                if let Some(equip) = self.creatures.get(&guid).map(|c| c.info.equipment_id) {
                    self.creature_load_equipment(guid, equip);
                }
                // Transform-removal fallback
                // (`HandleAuraTransform` remove arm): with
                // no transform left, a shapeshifted unit
                // shows its form display — not native —
                // through the shapeshift display
                // transition.
                #[allow(clippy::cast_possible_truncation)] // masked to one byte
                let form =
                    ((self.unit_value_u32(guid, offsets::UNIT_FIELD_BYTES_1) >> 16) & 0xFF) as u8;
                if form != 0 {
                    self.shapeshift_display_transition(guid, 0, form, false);
                }
            }
            Some((spell_id, misc, _)) if spell_id != current_spell => {
                self.apply_transform_display(guid, spell_id, misc);
            }
            _ => {}
        }
        // ---- SHAPESHIFT (display/form subset) ----
        self.refresh_shapeshift(guid, &holders);
    }

    /// Mount/unmount pet halves: the mount-aura arm
    /// of `Player::Mount` / `Player::Unmount`
    /// (`Player.cpp:18056/18103`). Mounting
    /// temp-unsummons permanent pets only with
    /// `PetUnsummonAtMount` set and just disables
    /// the rest; dismount re-enables a live pet and
    /// resummons a temp-unsummoned one.
    pub(crate) fn pet_mount_transition(&mut self, guid: ObjectGuid, mounting: bool) {
        if !guid.is_player() {
            return;
        }
        if mounting {
            if self.config.pet_unsummon_at_mount
                && let Some(pet) = self.pet_of(guid)
                && self.is_permanent_pet_for(guid, pet)
            {
                self.unsummon_pet_temporary_if_any(guid);
            } else if let Some(pet) = self.pet_of(guid) {
                self.set_pet_enabled(pet, false);
            }
        } else if let Some(pet) = self.pet_of(guid) {
            self.set_pet_enabled(pet, true);
        } else {
            self.resummon_pet_temporary_unsummoned_if_any(guid);
        }
    }

    /// Shapeshift holder-derived subset: form byte,
    /// form exclusivity, display/scale, the 9033 shift
    /// casts, the shapeshifting-cancels strip, the
    /// 23397 (Nefarian warrior call) → 2458 removal
    /// cast, and the form-driven power/stat transition
    /// (`apply_form_power`, one atomic call per form
    /// change — JEF-289).
    fn refresh_shapeshift(
        &mut self,
        guid: ObjectGuid,
        holders: &[mangos_entities::aura::AuraHolder],
    ) {
        // Winner: last holder carrying MOD_SHAPESHIFT
        // (application order; the others are stripped
        // inside the new form's apply).
        let mut winner: Option<(u32, u8)> = None;
        let mut other_forms: Vec<u32> = Vec::new();
        for h in holders {
            for e in h.effects.iter().flatten() {
                if e.aura_type == aura_type::MOD_SHAPESHIFT {
                    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                    let form = e.misc_value as u8;
                    if let Some((prev, _)) = winner {
                        if prev != h.spell_id {
                            other_forms.push(prev);
                        }
                    }
                    winner = Some((h.spell_id, form));
                }
            }
        }
        let (old_form, old_spell, transformed) =
            self.unit_base_mut(guid).map_or((0, 0, false), |u| {
                (
                    u.values().get_byte(offsets::UNIT_FIELD_BYTES_1, 2),
                    u.shapeshift_spell,
                    u.transform_spell != 0,
                )
            });
        let (new_spell, new_form) = winner.unwrap_or((0, 0));
        // A form missing from the shapeshift-form store
        // makes the handler log and return without
        // touching the form byte. An unloaded table
        // (test worlds) treats every form as known.
        if new_form != 0
            && !self.stores.shapeshift_forms.is_empty()
            && !self
                .stores
                .shapeshift_forms
                .contains_key(&u32::from(new_form))
        {
            return;
        }
        if new_form == old_form && new_spell == old_spell {
            return;
        }
        // State first: nested refreshes from the
        // removals/casts below must see the
        // transition as done.
        if let Some(unit) = self.unit_base_mut(guid) {
            unit.values()
                .set_byte(offsets::UNIT_FIELD_BYTES_1, 2, new_form);
            unit.shapeshift_spell = new_spell;
        }
        // Power/stat half of the same atomic transition
        // (oracle `HandleAuraModShapeshift` power arms +
        // `InitDataForForm`; runs even under transform,
        // like the oracle — only display skips there).
        self.apply_form_power(guid, old_form, new_form, holders);
        self.shapeshift_display_transition(guid, old_form, new_form, transformed);
        // Exclusivity.
        for spell_id in other_forms {
            self.remove_auras_due_to_spell(guid, spell_id);
        }
        // SHAPESHIFTING_CANCELS strip on apply for
        // non-stance forms.
        if new_form != 0 {
            let flags1 = self
                .stores
                .shapeshift_forms
                .get(&u32::from(new_form))
                .copied()
                .unwrap_or(0);
            if flags1 & 1 == 0 {
                self.remove_auras_with_interrupt_flags(
                    guid,
                    aura_interrupt_flag::SHAPESHIFTING_CANCELS,
                    new_spell,
                );
            }
        }
        // 9033 (Shapeshift Form Effect) fires on
        // both apply and remove of the druid forms;
        // one cast per transition is observably
        // identical (idempotent strip).
        if DRUID_9033_FORMS.contains(&old_form) || DRUID_9033_FORMS.contains(&new_form) {
            self.cast_spell(
                guid,
                9033,
                CastTarget::Unit(guid),
                CastOptions {
                    triggered: true,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
        }
        // Removing the Nefarian warrior call (23397)
        // re-casts regular Berserker Stance.
        if old_spell == 23397 && new_spell != 23397 {
            self.cast_spell(
                guid,
                2458,
                CastTarget::Unit(guid),
                CastOptions {
                    triggered: true,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
        }
        self.apply_shapeshift_boosts(guid, old_form, new_form);
    }

    /// Form-driven power/stat transition, one atomic
    /// call per form change (`HandleAuraModShapeshift`
    /// power arms, `SpellAuras.cpp:2374/2433`, plus
    /// `Player::InitDataForForm`, `Player.cpp:18123`):
    /// power-type select + switch, Furor (icon-238
    /// chance → 17099 cat energy / 17057 bear rage),
    /// Tactical Mastery rage caps (override-scripts
    /// 831-835 → 50..250), druid remove-arm power
    /// reset, and form attack times (cat 1000, bear
    /// 2500, else regular — `SetAttackTime` false arm,
    /// no timer reset). Runs even under transform like
    /// the oracle (only the display half skips there).
    /// Recorded remainders: equip spells at form change
    /// (`UpdateEquipSpellsAtFormChange`) have no Rust
    /// counterpart (item equip spells are unmodeled) —
    /// permanent deviation, refit when they land;
    /// AP/damage recompute is a no-op (damage reads
    /// `total_attack_power` live, form auras flow
    /// through the aura mods); a haste aura applied
    /// mid-form is lost by the unshift restore (the
    /// oracle recomputes from stored base × pct).
    fn apply_form_power(
        &mut self,
        guid: ObjectGuid,
        old_form: u8,
        new_form: u8,
        holders: &[mangos_entities::aura::AuraHolder],
    ) {
        // Remove half for the abandoned form (oracle
        // remove arm + `InitDataForForm` default arm):
        // druids drop back to mana with an empty rage
        // pool, and form attack times restore. Skipped
        // when the form does not change; direct
        // form-to-form switches remove-then-apply in
        // this one call.
        if old_form != 0 && old_form != new_form {
            if self.unit_class_of(guid) == CLASS_DRUID {
                self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_0, 3, power::MANA as u8);
                self.unit_set_power(guid, power::RAGE, 0);
            }
            self.restore_form_attack_time(guid);
        }
        if new_form == 0 {
            return;
        }
        if let Some(power) = form_power_type(new_form) {
            // Read before the type switch: `SetPowerType`
            // zeroes the rage/energy pool, and the bear
            // arm restores the pre-switch value.
            let powaa = self.unit_power(guid, u32::from(power));
            if self.unit_power_type(guid) != power {
                self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_0, 3, power);
                // `SetPowerType` max-pool side effects need
                // no write: the fields carry every pool's
                // maximum from materialize.
            }
            match new_form {
                FORM_CAT => {
                    self.unit_set_power(guid, power::ENERGY, 0);
                    if self.furor_roll(holders) {
                        self.triggered_cast(guid, FUROR_ENERGY_SPELL, [None; 3]);
                    }
                }
                FORM_BEAR | FORM_DIREBEAR => {
                    self.unit_set_power(guid, power::RAGE, powaa);
                    if self.furor_roll(holders) {
                        self.triggered_cast(guid, FUROR_RAGE_SPELL, [None; 3]);
                    }
                }
                FORM_BATTLESTANCE | FORM_DEFENSIVESTANCE | FORM_BERSERKERSTANCE => {
                    let cap = tactical_mastery_cap(holders);
                    if self.unit_power(guid, power::RAGE) > cap {
                        self.unit_set_power(guid, power::RAGE, cap);
                    }
                }
                _ => {}
            }
        }
        self.apply_form_attack_time(guid, new_form);
    }

    /// Furor roll (`SpellAuras.cpp:2395`): the
    /// `SPELL_AURA_DUMMY` aura with icon 238 carries
    /// the percent chance; the first match wins like
    /// the oracle's break. `irand(0, 99) < chance`
    /// mirrors `irand(1, 100) <= chance`.
    fn furor_roll(&mut self, holders: &[mangos_entities::aura::AuraHolder]) -> bool {
        let mut chance = 0;
        for holder in holders {
            if self
                .stores
                .spells
                .get(holder.spell_id)
                .is_none_or(|spell| spell.spell_icon_id != FUROR_ICON)
            {
                continue;
            }
            for eff in holder.effects.iter().flatten() {
                if eff.aura_type == aura_type::DUMMY {
                    chance = eff.amount;
                    break;
                }
            }
            if chance != 0 {
                break;
            }
        }
        chance > 0 && self.spell_rng().irand(0, 99) < chance
    }

    /// Form attack times (`InitDataForForm` player arm,
    /// `Player.cpp:18127`; `SetAttackTime` false arm:
    /// field = base × haste pct, no timer reset).
    /// Non-power forms keep the regular times the
    /// remove half restored. The entry snapshot goes
    /// back verbatim on unshift, matching
    /// `transform_base_scale` snapshot discipline.
    fn apply_form_attack_time(&mut self, guid: ObjectGuid, new_form: u8) {
        if !guid.is_player() {
            return;
        }
        let (base_ms, off_ms) = match new_form {
            FORM_CAT => (1000.0, 1000.0),
            FORM_BEAR | FORM_DIREBEAR => (2500.0, 2500.0),
            _ => return,
        };
        let pct = self
            .unit_base(guid)
            .map_or([1.0; 3], |u| u.mod_attack_speed_pct);
        if let Some(unit) = self.unit_base_mut(guid) {
            if unit.shapeshift_base_attack_ms.is_none() {
                unit.shapeshift_base_attack_ms = Some([
                    unit.values().get_f32(offsets::UNIT_FIELD_BASEATTACKTIME),
                    unit.values()
                        .get_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1),
                ]);
            }
            unit.values()
                .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, base_ms * pct[0]);
            unit.values()
                .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1, off_ms * pct[1]);
        }
    }

    /// Unshift attack-time restore (`InitDataForForm`
    /// default arm): the entry snapshot goes back
    /// verbatim. A haste aura applied mid-form is lost
    /// here (recorded deviation — the oracle
    /// recomputes from stored base × live pct).
    fn restore_form_attack_time(&mut self, guid: ObjectGuid) {
        if !guid.is_player() {
            return;
        }
        let snapshot = self
            .unit_base_mut(guid)
            .and_then(|u| u.shapeshift_base_attack_ms.take());
        if let Some([base_ms, off_ms]) = snapshot
            && let Some(unit) = self.unit_base_mut(guid)
        {
            unit.values()
                .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, base_ms);
            unit.values()
                .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1, off_ms);
        }
    }

    /// Form-passive table: hard form number,
    /// (spellId1, spellId2, `HotW` spell).
    /// Ghostwolf/ambient/ghoul/shadow/stealth and
    /// the creature forms carry no boost pair.
    fn boost_table(form: u8) -> (u32, u32, u32) {
        match form {
            1 => (3025, 0, 24900),     // FORM_CAT
            2 => (5420, 0, 0),         // FORM_TREE
            3 => (5419, 0, 0),         // FORM_TRAVEL
            4 => (5421, 0, 0),         // FORM_AQUA
            5 => (1178, 21178, 24899), // FORM_BEAR
            8 => (9635, 21178, 24899), // FORM_DIREBEAR
            17 => (21156, 0, 0),       // FORM_BATTLESTANCE
            18 => (7376, 0, 0),        // FORM_DEFENSIVESTANCE
            19 => (7381, 0, 0),        // FORM_BERSERKERSTANCE
            31 => (24905, 0, 0),       // FORM_MOONKIN
            32 => (27792, 27795, 0),   // FORM_SPIRITOFREDEMPTION
            _ => (0, 0, 0),
        }
    }

    fn triggered_cast(&mut self, guid: ObjectGuid, spell_id: u32, base_points: [Option<i32>; 3]) {
        self.cast_spell(
            guid,
            spell_id,
            CastTarget::Unit(guid),
            CastOptions {
                triggered: true,
                triggered_by_aura: false,
                skip_known: true,
                cast_item: None,
                custom_base_points: base_points,
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        );
    }

    /// Shapeshift-boosts apply/remove subset: the
    /// form table pair lands unconditionally (no
    /// spellbook gate), known form-gated passives
    /// recast, Leader of the Pack (17007) fires the
    /// 24932 group aura when the form admits it, Heart
    /// of the Wild fires its custom-scaled `HotW`
    /// spell, and unshift runs the removed-on-shape-
    /// lost sweep plus shape-lost current-spell
    /// interrupts. Recorded out of scope: the
    /// attack-speed-overridden weapon-crit rewrite.
    fn apply_shapeshift_boosts(&mut self, guid: ObjectGuid, old_form: u8, new_form: u8) {
        if old_form != 0 && old_form != new_form {
            let (spell_id1, spell_id2, _) = Self::boost_table(old_form);
            for spell_id in [spell_id1, spell_id2] {
                if spell_id != 0 {
                    self.remove_auras_due_to_spell(guid, spell_id);
                }
            }
            // Unapply sweep: stance-carrying holders die
            // with the form (removed-on-shape-lost), as
            // do shape-lost current-spell casts.
            let shape_lost: Vec<u32> = self
                .aura_holders(guid)
                .iter()
                .filter_map(|holder| {
                    self.stores.spells.get(holder.spell_id).and_then(|spell| {
                        spell
                            .is_removed_on_shape_lost_spell()
                            .then_some(holder.spell_id)
                    })
                })
                .collect();
            for spell_id in shape_lost {
                self.remove_auras_due_to_spell(guid, spell_id);
            }
            let shape_lost_cast = self
                .casts
                .get(&guid)
                .map(|cast| cast.spell_id)
                .filter(|id| {
                    matches!(
                        self.stores.spells.get(*id),
                        Some(spell) if spell.is_removed_on_shape_lost_spell()
                    )
                });
            if let Some(spell_id) = shape_lost_cast {
                self.interrupt_non_melee_spells(guid, false, spell_id);
            }
        }
        if new_form == 0 {
            return;
        }
        let (spell_id1, spell_id2, hotw_spell) = Self::boost_table(new_form);
        for spell_id in [spell_id1, spell_id2] {
            if spell_id != 0 {
                self.triggered_cast(guid, spell_id, [None; 3]);
            }
        }
        if !guid.is_player() {
            return;
        }
        let known: Vec<u32> = self.players.get(&guid).map_or_else(Vec::new, |entry| {
            entry
                .player
                .deferred
                .spells
                .iter()
                .map(|row| row.spell)
                .collect()
        });
        for spell_id in known {
            let applies = self
                .stores
                .spells
                .get(spell_id)
                .is_some_and(|spell| spell.is_need_cast_spell_at_form_apply(new_form));
            if applies {
                self.triggered_cast(guid, spell_id, [None; 3]);
            }
        }
        // Leader of the Pack (known spell 17007 +
        // 24932 stance gate).
        if self.player_knows_spell(guid, 17007)
            && self
                .stores
                .spells
                .get(24932)
                .is_some_and(|spell| spell.stances & (1 << (new_form - 1)) != 0)
        {
            self.triggered_cast(guid, 24932, [None; 3]);
        }
        // Heart of the Wild: the HotW aura is the
        // total-stat-percentage holder with icon 240
        // and misc 3; its amount scales the HotW
        // spell's first base point.
        if hotw_spell != 0 {
            let mut hotw_mod: Option<i32> = None;
            for holder in self.aura_holders(guid) {
                let Some(spell) = self.stores.spells.get(holder.spell_id) else {
                    continue;
                };
                if spell.spell_icon_id != 240 {
                    continue;
                }
                for eff in holder.effects.iter().flatten() {
                    if eff.aura_type == aura_type::MOD_TOTAL_STAT_PERCENTAGE && eff.misc_value == 3
                    {
                        hotw_mod = Some(eff.amount);
                        break;
                    }
                }
                if hotw_mod.is_some() {
                    break;
                }
            }
            if let Some(amount) = hotw_mod {
                self.triggered_cast(guid, hotw_spell, [Some(amount), None, None]);
            }
        }
    }

    /// Display half of a shapeshift transition
    /// (both sides gated on no transform).
    fn shapeshift_display_transition(
        &mut self,
        guid: ObjectGuid,
        old_form: u8,
        new_form: u8,
        transformed: bool,
    ) {
        if transformed {
            // Form changed under a transform: display
            // handlers all skip; nothing of the form is
            // on screen.
            if let Some(unit) = self.unit_base_mut(guid) {
                unit.shapeshift_display_id = 0;
            }
            return;
        }
        let had_display = self
            .unit_base_mut(guid)
            .is_some_and(|u| u.shapeshift_display_id != 0);
        if old_form != 0 && had_display {
            let native = self.unit_base_mut(guid).map_or(0, |u| {
                u.values().get_u32(offsets::UNIT_FIELD_NATIVEDISPLAYID)
            });
            let model = self.stores.model_for_display(native);
            if let Some(unit) = self.unit_base_mut(guid) {
                unit.shapeshift_display_id = 0;
                if native != 0 {
                    unit.set_display_id(native, model);
                }
                if let Some(base) = unit.transform_base_scale.take() {
                    unit.world.object.set_object_scale(base);
                }
            }
        }
        if new_form != 0 {
            let (display_id, scale_mod) = self.shapeshift_display_info(guid, new_form);
            if display_id > 0 {
                let model = self.stores.model_for_display(display_id);
                let native_model_scale = self
                    .unit_base_mut(guid)
                    .map(|u| u.values().get_u32(offsets::UNIT_FIELD_NATIVEDISPLAYID))
                    .and_then(|n| self.stores.model_for_display(n))
                    .map_or(1.0, |m| m.native_scale);
                if let Some(unit) = self.unit_base_mut(guid) {
                    if unit.transform_base_scale.is_none() {
                        unit.transform_base_scale = Some(unit.world.object.object_scale());
                    }
                    unit.set_display_id(display_id, model);
                    unit.shapeshift_display_id = display_id;
                    if scale_mod != 0.0 && native_model_scale != 0.0 {
                        let base = unit.transform_base_scale.unwrap_or(1.0);
                        unit.world
                            .object
                            .set_object_scale(base * scale_mod / native_model_scale);
                    }
                }
            }
        }
    }

    /// Shapeshift display info: (display id,
    /// transform-scale mod). Team from the bytes-0
    /// race.
    fn shapeshift_display_info(&mut self, guid: ObjectGuid, form: u8) -> (u32, f32) {
        let (race, native) = self.unit_base_mut(guid).map_or((0, 0), |u| {
            (
                u.values().get_byte(offsets::UNIT_FIELD_BYTES_0, 0),
                u.values().get_u32(offsets::UNIT_FIELD_NATIVEDISPLAYID),
            )
        });
        let horde = matches!(race, 2 | 5 | 6 | 8);
        let is_player = guid.is_player();
        match form {
            // FORM_CAT
            1 => (if is_player && horde { 8571 } else { 892 }, 0.80),
            // FORM_TRAVEL
            3 => (632, 0.80),
            // FORM_AQUA
            4 => (2428, 0.80),
            // FORM_BEAR / FORM_DIREBEAR
            5 | 8 => (if is_player && horde { 2289 } else { 2281 }, 1.0),
            // FORM_GHOUL (no player check)
            7 => (if horde { 0 } else { 10045 }, 1.0),
            // FORM_CREATUREBEAR: native model switch
            14 => {
                let model_id = self
                    .stores
                    .model_for_display(native)
                    .map_or(0, |m| m.model_id);
                let display = match model_id {
                    // MODEL_NELF_FEMALE/MALE
                    55 | 56 => 2281,
                    // MODEL_TAUREN_FEMALE/MALE
                    59 | 60 => 2289,
                    _ => 902,
                };
                (display, 1.0)
            }
            // FORM_GHOSTWOLF
            16 => (4613, 0.80),
            // FORM_MOONKIN
            31 => (if is_player && horde { 15375 } else { 15374 }, 1.0),
            // FORM_TREE
            2 => (864, 1.0),
            // FORM_SPIRITOFREDEMPTION
            32 => (16031, 1.0),
            _ => (0, 1.0),
        }
    }

    /// Transform apply half for a winning switch
    /// (display choice + scale + creature equipment
    /// swap).
    fn apply_transform_display(&mut self, guid: ObjectGuid, spell_id: u32, misc: i32) {
        use mangos_entities::creature::{
            DisplayResolver, UNIT_DISPLAY_ID_BOX, choose_display_id_for_template,
        };
        let mut display_id = 0u32;
        let mut mod_x = 1.0f32;
        let mut equip: Option<u32> = None;
        if misc == 0 {
            // Orb of Deception (16739) race/gender table;
            // other misc-0 spells log-only here.
            if spell_id == 16739 {
                let (race, cur_display, native) = self.unit_base_mut(guid).map_or((0, 0, 0), |u| {
                    (
                        u.values().get_byte(offsets::UNIT_FIELD_BYTES_0, 0),
                        u.values().get_u32(offsets::UNIT_FIELD_DISPLAYID),
                        u.values().get_u32(offsets::UNIT_FIELD_NATIVEDISPLAYID),
                    )
                });
                let male = self
                    .stores
                    .display_addons
                    .creature(cur_display)
                    .is_none_or(|a| a.gender == 0);
                let native_scale = self.stores.scale_for_display(native);
                // Race ids: human 1, orc 2, dwarf 3,
                // nightelf 4, undead 5, tauren 6, gnome 7,
                // troll 8.
                let pick = |m: u32, f: u32| if male { m } else { f };
                match race {
                    8 => display_id = pick(10135, 10134),
                    6 => {
                        display_id = pick(10136, 10147);
                        if native_scale != 0.0 {
                            mod_x = 1.15 / native_scale;
                        }
                    }
                    1 => display_id = pick(10137, 10138),
                    2 => display_id = pick(10139, 10140),
                    3 => display_id = pick(10141, 10142),
                    4 => display_id = pick(10143, 10144),
                    5 => display_id = pick(10146, 10145),
                    7 => {
                        display_id = pick(10148, 10149);
                        if native_scale != 0.0 {
                            mod_x = if male { 1.35 } else { 1.25 } / native_scale;
                        }
                    }
                    _ => {}
                }
            }
        } else {
            #[allow(clippy::cast_sign_loss)]
            let entry = misc as u32;
            let stores = &self.stores;
            let resolver = DisplayResolver {
                scale_for_display: &|id| stores.scale_for_display(id),
                model_for_display: &|id| stores.model_for_display(id),
            };
            match stores.creature_templates.get(entry) {
                None => display_id = UNIT_DISPLAY_ID_BOX,
                Some(info) => {
                    let (id, scale) =
                        choose_display_id_for_template(info, &resolver, &mut self.rng);
                    display_id = id;
                    if self.creatures.contains_key(&guid) {
                        equip = Some(info.equipment_id);
                        mod_x = scale;
                    }
                }
            }
        }
        let model = self.stores.model_for_display(display_id);
        let native_model_scale = self
            .unit_base_mut(guid)
            .map(|u| u.values().get_u32(offsets::UNIT_FIELD_NATIVEDISPLAYID))
            .and_then(|n| self.stores.model_for_display(n))
            .map_or(1.0, |m| m.native_scale);
        if let Some(unit) = self.unit_base_mut(guid) {
            if display_id != 0 {
                if unit.transform_base_scale.is_none() {
                    unit.transform_base_scale = Some(unit.world.object.object_scale());
                }
                unit.set_display_id(display_id, model);
                // The transform owns the display now;
                // any shapeshift display is displaced.
                unit.shapeshift_display_id = 0;
                // Transform scale: object scale *= mod_x /
                // native model scale.
                if mod_x != 0.0 && native_model_scale != 0.0 {
                    let base = unit.transform_base_scale.unwrap_or(1.0);
                    unit.world
                        .object
                        .set_object_scale(base * mod_x / native_model_scale);
                }
            }
            unit.transform_spell = spell_id;
        }
        if let Some(equip_id) = equip {
            self.creature_load_equipment(guid, equip_id);
        }
    }

    /// Update-speed aura factor, run + swim subset:
    /// main mod = max-positive increase; bonus =
    /// max(not-stack, always-multiplier); strongest
    /// slow multiplies last. Normalization/ghost
    /// arms unmodeled.
    pub(crate) fn refresh_speed(&mut self, guid: ObjectGuid) {
        let (base_run, base_swim) = {
            let Some(unit) = self.unit_base_mut(guid) else {
                return;
            };
            (
                unit.base_speed_rate[mangos_entities::unit::MOVE_RUN],
                unit.base_speed_rate[3],
            )
        };
        let holders = self.aura_holders(guid);
        let max_pos = |kind: u32| -> i32 {
            holders
                .iter()
                .flat_map(|h| h.effects.iter().flatten())
                .filter(|e| e.aura_type == kind && e.amount > 0)
                .map(|e| e.amount)
                .max()
                .unwrap_or(0)
        };
        let max_neg = |kind: u32| -> i32 {
            holders
                .iter()
                .flat_map(|h| h.effects.iter().flatten())
                .filter(|e| e.aura_type == kind && e.amount < 0)
                .map(|e| e.amount)
                .min()
                .unwrap_or(0)
        };
        // Mounted arm: on-mount aura kinds.
        let mounted = self
            .unit_base_mut(guid)
            .is_some_and(|u| u.values().get_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID) != 0);
        #[allow(clippy::cast_precision_loss)]
        let factor = |increase_kind: u32, stack_kinds: Option<(u32, u32)>| -> f32 {
            let main_mod = max_pos(increase_kind);
            let (stack, non_stack) = match stack_kinds {
                Some((always, not_stack)) => (
                    self.total_aura_multiplier(guid, always, None),
                    (100.0 + max_pos(not_stack) as f32) / 100.0,
                ),
                None => (1.0, 1.0),
            };
            let bonus = stack.max(non_stack);
            let mut speed = if main_mod != 0 {
                bonus * (100.0 + main_mod as f32) / 100.0
            } else {
                bonus
            };
            let slow = max_neg(aura_type::MOD_DECREASE_SPEED);
            if slow != 0 {
                speed *= (100.0 + slow as f32) / 100.0;
            }
            speed
        };
        let (run_kind, run_stack) = if mounted {
            (
                aura_type::MOD_INCREASE_MOUNTED_SPEED,
                (
                    aura_type::MOD_MOUNTED_SPEED_ALWAYS,
                    aura_type::MOD_MOUNTED_SPEED_NOT_STACK,
                ),
            )
        } else {
            (
                aura_type::MOD_INCREASE_SPEED,
                (aura_type::MOD_SPEED_ALWAYS, aura_type::MOD_SPEED_NOT_STACK),
            )
        };
        let run = base_run * factor(run_kind, Some(run_stack));
        let swim = base_swim * factor(aura_type::MOD_INCREASE_SWIM_SPEED, None);
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, run);
        self.set_speed_rate(guid, 3, swim);
    }

    pub(crate) fn remove_aura_at(&mut self, victim: ObjectGuid, index: usize) {
        self.remove_aura_at_mode(victim, index, AuraRemoveMode::Default);
    }

    #[allow(clippy::too_many_lines)] // one remove-aura path
    pub(crate) fn remove_aura_at_mode(
        &mut self,
        victim: ObjectGuid,
        index: usize,
        mode: AuraRemoveMode,
    ) {
        // The single removal funnel (expiry, dispel, cancel, death
        // cleanup): the recipient's VS pass drops the dead timer
        // silently — no packet, per design §7.4 (the icon vanishes
        // stock-side and the stale client entry stops rendering).
        // Every removal dirties, regardless of `mode`.
        self.vs_dirty.insert(victim);
        let mut has_ap = false;
        let mut has_disarm = false;
        let mut has_dmg = false;
        let mut has_soc = false;
        let mut has_stat = false;
        let mut has_pct = false;
        let mut has_pred = false;
        let mut has_armor = false;
        let mut hp_before = None;
        let peek = self.unit_base_mut(victim).and_then(|u| {
            u.auras.get(index).map(|h| {
                (
                    h.spell_id,
                    h.effects.iter().flatten().any(|e| {
                        e.aura_type == aura_type::MOD_TOTAL_STAT_PERCENTAGE
                            && e.misc_value == STAT_STAMINA_I32
                    }),
                )
            })
        });
        let preserve = peek.is_some_and(|(spell_id, stamina)| {
            stamina
                && self
                    .stores
                    .spells
                    .get(spell_id)
                    .is_some_and(|s| s.attributes & 0x10 != 0)
        });
        if preserve {
            hp_before = self
                .unit_base_mut(victim)
                .filter(|u| u.is_alive())
                .map(|u| (u.health(), u.max_health()));
        }
        // Health/energy total-group removal state:
        // Last Stand / Lifegiving Gem adjust current
        // health *before* the stat removal; percent
        // forms preserve the ratio across it.
        let he_peek = self.unit_base(victim).and_then(|u| {
            u.auras.get(index).and_then(|h| {
                Self::holder_has_health_energy_mod(h).then(|| {
                    (
                        h.clone(),
                        u.is_alive(),
                        u.health(),
                        u.max_health(),
                        core::array::from_fn(|p| u.power(p)),
                        core::array::from_fn(|p| u.max_power(p)),
                    )
                })
            })
        });
        if let Some((h, alive, hp, _, _, _)) = &he_peek
            && matches!(h.spell_id, 12976 | 23782)
            && *alive
        {
            let flat: i32 = h
                .effects
                .iter()
                .flatten()
                .filter(|e| e.aura_type == aura_type::MOD_INCREASE_HEALTH)
                .map(|e| e.amount)
                .sum();
            if let Some(unit) = self.unit_base_mut(victim) {
                let next = if i64::from(*hp) > i64::from(flat) {
                    i64::from(*hp) - i64::from(flat)
                } else {
                    1
                };
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                unit.set_health(next.clamp(0, i64::from(u32::MAX)) as u32);
            }
        }
        // The extracted holder's script state rides along: the
        // remove-path after-apply arms (GDR payout) read the
        // accumulated state after the holder is gone from the
        // unit, matching the per-holder script object.
        let mut removed_holder: Option<(ObjectGuid, u32, AuraScriptState)> = None;
        let mut has_health_energy = false;
        let extracted = if let Some(unit) = self.unit_base_mut(victim) {
            if index >= unit.auras.len() {
                return;
            }
            Some(unit.auras.remove(index))
        } else {
            None
        };
        // Single-target unregister
        // (`SpellAuraHolder::UnregisterSingleCastHolder`,
        // `SpellAuras.cpp:7328-7337`, via
        // `RemoveSpellAuraHolder`, `Unit.cpp:4051`): the
        // removal funnel is the only holder exit, so
        // dropping a flagged holder here clears the
        // caster's tracked entry for that spell.
        if let Some(removed) = extracted.as_ref()
            && self
                .stores
                .spells
                .get(removed.spell_id)
                .is_some_and(mangos_spells::SpellEntry::has_single_target_aura)
        {
            self.single_cast_targets
                .remove(&(removed.caster, removed.spell_id));
        }
        // Total-threat effects captured before the
        // holder moves out of `extracted` below.
        #[allow(clippy::cast_precision_loss)]
        let total_threat_remove: Vec<(ObjectGuid, f32)> = extracted
            .as_ref()
            .map(|h| {
                h.effects
                    .iter()
                    .flatten()
                    .filter(|e| e.aura_type == aura_type::MOD_TOTAL_THREAT)
                    .map(|e| (h.caster, e.amount as f32))
                    .collect()
            })
            .unwrap_or_default();
        // Taunt effects captured before the holder
        // moves out of `extracted` below (same
        // handler, apply=false).
        let taunt_fade: Vec<ObjectGuid> = extracted
            .as_ref()
            .map(|h| {
                h.effects
                    .iter()
                    .flatten()
                    .filter(|e| e.aura_type == aura_type::MOD_TAUNT)
                    .map(|_| h.caster)
                    .collect()
            })
            .unwrap_or_default();
        if let Some(mut holder) = extracted {
            removed_holder = Some((holder.caster, holder.spell_id, holder.script_state));
            has_ap = Self::holder_has_ap_mod(&holder);
            has_disarm = holder
                .effects
                .iter()
                .flatten()
                .any(|e| e.aura_type == aura_type::MOD_DISARM);
            has_dmg = Self::holder_has_dmg_mod(&holder);
            has_stat = Self::holder_has_stat_mod(&holder);
            has_health_energy = Self::holder_has_health_energy_mod(&holder);
            has_pct = Self::holder_has_pct_mod(&holder);
            has_pred = self.predatory_strikes_amount(&holder).is_some();
            has_armor = Self::holder_has_resist_armor_mod(&holder);
            // Script on-before-apply (apply=false)
            // before the unapply handlers.
            self.aura_script_on_before_apply(victim, &mut holder, false, mode);
            let dmg_fit = self.dmg_aura_fit(victim, &holder);
            has_soc = dmg_fit.soc
                && holder
                    .effects
                    .iter()
                    .flatten()
                    .any(|e| e.aura_type == aura_type::MOD_ATTACKSPEED);
            // Improved Scorpid Sting unsting
            // (`:4551-4552`), before the stat unapply
            // like the C++ branch: the sting holder is
            // already extracted, so the strip is
            // index-safe here. The C++ `except` arg is
            // the sting holder itself, which never
            // matches a 19486 holder
            // (`Unit.cpp:3914-3927` skips only
            // `iter->second == except`) — so C++ strips
            // ALL 19486 on unsting, and the plain
            // spell-wide removal is the exact port.
            // Store-backed fit (the SoC precedent):
            // crafted store-absent stings skip the
            // strip.
            if holder.effects.iter().flatten().any(|eff| {
                eff.aura_type == aura_type::MOD_STAT && eff.misc_value == STAT_STRENGTH_I32
            }) && self
                .stores
                .spells
                .get(holder.spell_id)
                .is_some_and(|source| source.spell_family_flags & SCORPID_STING_FAMILY_MASK != 0)
            {
                self.remove_auras_due_to_spell(victim, SCORPID_STING_STAMINA_SPELL);
            }
            // Exclusive-aware unapply (the holder is
            // already extracted — no `except`); suppressed
            // effects skip, winners restore.
            self.unapply_holder_effects(victim, &holder, None);
            if let Some(unit) = self.unit_base_mut(victim) {
                Self::write_aura_slot(unit, &holder, true);
            }
            // EXC-TMR-27 (JEF-550): expire-mode retain-combo-points
            // cleanup (`Aura::HandleAuraRetainComboPoints`,
            // `SpellAuras.cpp:5530-5546` — Real + player target +
            // `AURA_REMOVE_BY_EXPIRE` + combo target set => subtract
            // the holder's own 148 amount, partial never a full
            // clear; every Rust removal is Real (C++ `Real=false`
            // only covers the bulk stat-suspend
            // `Unit::_RemoveAllAuraMods/_ApplyAllAuraMods` with no
            // Rust counterpart). No generic HoT-expiry clear exists.
            // 148 has no Rust aura id yet (`combo.rs:20`), so the
            // gate is written with the literal.
            if mode == AuraRemoveMode::Expire {
                let retain: i32 = holder
                    .effects
                    .iter()
                    .flatten()
                    .filter(|e| e.aura_type == 148)
                    .map(|e| e.amount)
                    .sum();
                if retain != 0 {
                    let target = self.combo_target(victim);
                    if !target.is_empty() && self.unit_base(target).is_some() {
                        self.add_combo_points(victim, target, -retain);
                    }
                }
            }
        }
        if let Some((removed_caster, removed_spell_id, removed_state)) = removed_holder {
            self.aura_script_on_after_apply(
                victim,
                removed_spell_id,
                removed_caster,
                false,
                mode,
                removed_state,
            );
            self.aura_dummy_for_spell(victim, removed_spell_id, false);
        }
        // Total-threat effects reset on removal (same
        // gates as the apply arm).
        for (caster, amount) in total_threat_remove {
            self.total_threat_aura_fanout(victim, caster, amount, false);
        }
        // Taunt effects fade on removal: the
        // melee-still-on-taunter gate and the
        // empty-list evict live in the wrapper.
        // Order with the total-threat resets is
        // unobservable (both clear the same stored
        // modifier; the first reset wins either way).
        for taunter in taunt_fade {
            self.taunt_aura_fade(victim, taunter);
        }
        // Disarm flag before the derived refreshes: the damage
        // arm reads it (the oracle clears the flag, then updates
        // damage, `SpellAuras.cpp:3417/:3436`).
        self.refresh_disarm_flag(victim);
        if has_stat || has_health_energy || has_pct || has_pred || has_armor {
            self.refresh_derived_stats(victim);
            if let Some((cur, max)) = hp_before
                && max > 0
                && let Some(unit) = self.unit_base_mut(victim)
            {
                #[allow(clippy::cast_possible_truncation)]
                let scaled =
                    (u64::from(unit.max_health()) * u64::from(cur) / u64::from(max)) as u32;
                unit.set_health(scaled);
            }
            // Un-gated: the callee runs flat power on
            // corpses and gates the health arms itself.
            if let Some((h, _alive, old_hp, old_max, old_powers, old_max_powers)) = he_peek {
                self.remove_health_energy_adjustments(
                    victim,
                    &h,
                    (old_hp, old_max, old_powers, old_max_powers),
                );
            }
        }
        // Disarm re-toggles per-hand damage mods on removal
        // too (same oracle arm as the apply path).
        if has_disarm {
            self.recompute_damage_aura_totals(victim);
        }
        if has_ap || has_disarm || has_dmg || has_soc {
            self.refresh_weapon_damage_fields(victim);
        }
        // Cooldown-on-event conversion: the timed
        // cooldown starts when the aura fades.
        if let Some((caster, spell_id, _)) = removed_holder
            && let Some(spell) = self.stores.spells.get(spell_id).cloned()
            && spell.attributes & ATTR_COOLDOWN_ON_EVENT != 0
        {
            self.start_event_cooldown(caster, &spell);
        }
        // F6 (JEF-290 S19e appendix): the single removal funnel fans out
        // to the AI `AuraRemoved` counterpart (`instance_dire_maul.cpp:1772`
        // intent; every mode notifies, matching the mode-ignoring arm).
        if let Some((_, spell_id, _)) = removed_holder {
            self.creature_script_aura_removed(victim, spell_id);
        }
        self.refresh_display(victim);
        self.refresh_immune_state(victim);
        self.refresh_attack_speed(victim);
        self.refresh_skill_bonuses(victim);
        self.refresh_speed(victim);
        self.refresh_cc_flags(victim);
        self.refresh_ghost_flag(victim);
    }

    pub(crate) fn remove_all_auras(&mut self, victim: ObjectGuid) {
        loop {
            let len = self.unit_base_mut(victim).map_or(0, |u| u.auras.len());
            if len == 0 {
                return;
            }
            self.remove_aura_at(victim, len - 1);
        }
    }

    /// Death-strip mirror (C++
    /// `Unit::RemoveAllAurasOnDeath`,
    /// `Objects/Unit.cpp:4180-4193`): every holder goes except
    /// passive and death-persistent ones (JEF-499a), at Death mode
    /// (`:4188`, JEF-538). Unknown spell
    /// rows fail closed (stripped): C++ always holds the proto,
    /// so a missing row is a harness artifact that can be
    /// neither passive nor persistent.
    pub(crate) fn remove_all_auras_on_death(&mut self, victim: ObjectGuid) {
        let mut index = self.unit_base(victim).map_or(0, |u| u.auras.len());
        while index > 0 {
            index -= 1;
            let spare = self
                .unit_base(victim)
                .and_then(|u| u.auras.get(index))
                .is_some_and(|holder| {
                    self.stores
                        .spells
                        .get(holder.spell_id)
                        .is_some_and(|spell| {
                            Self::aura_holder_is_passive(spell) || spell.is_death_persistent_spell()
                        })
                });
            if !spare {
                self.remove_aura_at_mode(victim, index, AuraRemoveMode::Death);
            }
        }
    }

    /// Scripted set-stack-amount (C++
    /// `SpellAuraHolder::SetStackAmount`,
    /// `SpellAuras.cpp:6812-6850`, via
    /// `set_aura_stack_at`): the FIRST holder of the
    /// spell takes `stack` with the oracle rescale
    /// (per-effect amount = new stack x per-dose from
    /// the held base points) and the clock restore
    /// when the new stack covers the old. No match
    /// leaves the victim untouched. An unknown spell
    /// proto keeps the legacy stack+slot write (no
    /// rescale inputs); holders are always built from
    /// a proto, so that arm is defensive-dead.
    pub(crate) fn set_aura_stack_amount(&mut self, victim: ObjectGuid, spell_id: u32, stack: u32) {
        let index = self
            .unit_base(victim)
            .and_then(|unit| unit.auras.iter().position(|h| h.spell_id == spell_id));
        let Some(index) = index else {
            return;
        };
        let Some(spell) = self.stores.spells.get(spell_id).cloned() else {
            let landed = self.unit_base_mut(victim).and_then(|unit| {
                let holder = unit.auras.get_mut(index)?;
                holder.stack = stack.max(1);
                let snapshot = holder.clone();
                Self::write_aura_slot(unit, &snapshot, false);
                Some(())
            });
            if landed.is_some() {
                self.refresh_derived_stats(victim);
                // Dose change on the victim: VS has no stack wire field,
                // but the pass rebuilds the countdown from the live holder.
                self.vs_dirty.insert(victim);
            }
            return;
        };
        self.set_aura_stack_at(victim, index, &spell, stack);
    }

    /// Dose/stack write with the oracle rescale (C++
    /// `SpellAuraHolder::SetStackAmount`,
    /// `SpellAuras.cpp:6812-6850`): the holder at
    /// `index` takes `stack` (floored at 1) with its
    /// slot rewritten (`UpdateAuraApplication`,
    /// `:6824`). When the stack moves, each held
    /// effect rescales to `new_stack x per-dose`
    /// (`:6826-6842`), the per-dose value recomputed
    /// from the HELD base points through
    /// `fresh_aura_amounts` (the arm-3 helper: base
    /// calc + Done snapshot + AP spellmod), with
    /// unapply + reapply around the rewrite in the
    /// refresh arm's shape (oracle reapplies per
    /// effect `:6835-6840`; whole-holder here, net
    /// identical for the additive modifiers) and only
    /// changed amounts rewritten. Held base points
    /// are never rewritten (`:6830` reads them,
    /// `:6838` writes the amount only), so the next
    /// dose reseeds from the same per-dose values.
    /// When the new stack covers the old (`:6819`),
    /// the clock restores from max (`RefreshHolder`,
    /// `:6847-6849`) — including the at-cap no-op
    /// dose, whose amounts ride untouched. Proc
    /// charges are never written (`SetStackAmount`
    /// has no `m_procCharges` store; charges ride the
    /// dose by oracle design). No apply-time
    /// (oracle keeps `m_applyTime`), no Sting
    /// re-trigger (refresh-only), no timer touch
    /// (JEF-498's).
    // One oracle-shaped sequence (unapply, write,
    // reapply, funnel tail): splitting it would obscure
    // the `SetStackAmount` mirror, like the refresh arm.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn set_aura_stack_at(
        &mut self,
        victim: ObjectGuid,
        index: usize,
        spell: &SpellEntry,
        stack: u32,
    ) {
        let new_stack = stack.max(1);
        let old = self
            .unit_base(victim)
            .and_then(|unit| unit.auras.get(index).cloned());
        let Some(old) = old else {
            return;
        };
        let changed = new_stack != old.stack;
        // Per-dose values from the HELD base points,
        // computed before the unapply below (the
        // refresh arm's order). No spellmod recording:
        // the dose deletes the newcomer before it ever
        // applies, so nothing is consumed anew.
        let caster_level = self.unit_level(old.caster);
        let held_bp: [Option<i32>; 3] =
            core::array::from_fn(|i| old.effects[i].as_ref().map(|eff| eff.base_points));
        let per_dose = self.fresh_aura_amounts(
            spell,
            old.caster,
            victim,
            caster_level,
            held_bp,
            None,
            [false; 3],
        );
        // Unapply the old modifiers (C++
        // `ApplyModifier(false)`, `:6837`): the register
        // core, then the threat arms (total-threat
        // reset, taunt fade) in removal-funnel order.
        if changed {
            self.unapply_holder_effects(victim, &old, Some(index));
            #[allow(clippy::cast_precision_loss)]
            let old_threat: Vec<f32> = old
                .effects
                .iter()
                .flatten()
                .filter(|e| e.aura_type == aura_type::MOD_TOTAL_THREAT)
                .map(|e| e.amount as f32)
                .collect();
            for amount in old_threat {
                self.total_threat_aura_fanout(victim, old.caster, amount, false);
            }
            let old_taunts = old
                .effects
                .iter()
                .flatten()
                .filter(|e| e.aura_type == aura_type::MOD_TAUNT)
                .count();
            for _ in 0..old_taunts {
                self.taunt_aura_fade(victim, old.caster);
            }
        }
        // Write the new stack, the rescaled amounts,
        // and the restored clock in place (C++ `:6823`
        // + `:6838` + `RefreshHolder`).
        let slot = self.unit_base_mut(victim).and_then(|unit| {
            let holder = unit.auras.get_mut(index)?;
            holder.stack = new_stack;
            if changed {
                for (i, slot_state) in holder.effects.iter_mut().enumerate() {
                    if let Some(eff_state) = slot_state
                        && let Some(dose) = per_dose[i]
                    {
                        #[allow(clippy::cast_possible_truncation)]
                        let rescaled = (i64::from(dose) * i64::from(new_stack))
                            .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                            as i32;
                        if rescaled != eff_state.amount {
                            eff_state.amount = rescaled;
                        }
                    }
                }
            }
            if new_stack >= old.stack {
                holder.duration_ms = holder.max_duration_ms;
            }
            let slot = holder.slot;
            let snapshot = holder.clone();
            Self::write_aura_slot(unit, &snapshot, false);
            Some(slot)
        });
        let Some(slot) = slot else {
            return;
        };
        let new = self
            .unit_base(victim)
            .and_then(|unit| unit.auras.get(index).cloned());
        let Some(new) = new else {
            return;
        };
        // Reapply the rescaled modifiers (C++
        // `ApplyModifier(true)`, `:6839`).
        let dmg_fit = self.dmg_aura_fit(victim, &new);
        if changed {
            self.reapply_holder_effects(victim, &new, [false; 3], index);
            #[allow(clippy::cast_precision_loss)]
            let new_threat: Vec<f32> = new
                .effects
                .iter()
                .flatten()
                .filter(|e| e.aura_type == aura_type::MOD_TOTAL_THREAT)
                .map(|e| e.amount as f32)
                .collect();
            for amount in new_threat {
                self.total_threat_aura_fanout(victim, old.caster, amount, true);
            }
            let new_taunts = new
                .effects
                .iter()
                .flatten()
                .filter(|e| e.aura_type == aura_type::MOD_TAUNT)
                .count();
            for _ in 0..new_taunts {
                self.taunt_aura_apply(victim, old.caster);
            }
        }
        // Funnel tail on the dosed holder (the refresh
        // arm's gates). No health/power rescale across
        // the swap (C++ `lockStats`).
        let has_ap = Self::holder_has_ap_mod(&new);
        let has_disarm = new
            .effects
            .iter()
            .flatten()
            .any(|e| e.aura_type == aura_type::MOD_DISARM);
        let has_dmg = Self::holder_has_dmg_mod(&new);
        let has_soc = dmg_fit.soc
            && new
                .effects
                .iter()
                .flatten()
                .any(|e| e.aura_type == aura_type::MOD_ATTACKSPEED);
        let has_stat = Self::holder_has_stat_mod(&new);
        let has_health_energy = Self::holder_has_health_energy_mod(&new);
        let has_pct = Self::holder_has_pct_mod(&new);
        let has_pred = self.predatory_strikes_amount(&new).is_some();
        let has_armor = Self::holder_has_resist_armor_mod(&new);
        self.refresh_disarm_flag(victim);
        if has_stat || has_health_energy || has_pct || has_pred || has_armor {
            self.refresh_derived_stats(victim);
        }
        if has_disarm {
            self.recompute_damage_aura_totals(victim);
        }
        if has_ap || has_disarm || has_dmg || has_soc {
            self.refresh_weapon_damage_fields(victim);
        }
        if new_stack >= old.stack {
            self.send_aura_duration(victim, slot, new.max_duration_ms);
        }
        // Dose resets the holder clock: the recipient's VS
        // countdown restarts from full (design §7.4 cadence).
        self.vs_dirty.insert(victim);
        self.refresh_display(victim);
        self.refresh_immune_state(victim);
        self.refresh_attack_speed(victim);
        self.refresh_skill_bonuses(victim);
        self.refresh_speed(victim);
        self.refresh_cc_flags(victim);
        self.refresh_ghost_flag(victim);
    }

    /// Removes auras due to spell (no cancelable gate;
    /// proc charge exhaustion path).
    pub fn remove_auras_due_to_spell(&mut self, victim: ObjectGuid, spell_id: u32) {
        loop {
            let found = self
                .unit_base_mut(victim)
                .and_then(|u| u.auras.iter().position(|h| h.spell_id == spell_id));
            match found {
                Some(i) => self.remove_aura_at(victim, i),
                None => return,
            }
        }
    }

    /// Cancel-aura (`WorldSession::HandleCancelAuraOpcode`,
    /// `SpellHandler.cpp:370-443`): the handler gates run
    /// before removal — display/icon attributes, the
    /// self-mover non-positive denial, the possessed
    /// refusal, the channeled interrupt, and the non-own
    /// area-aura refusal. The holder loop still runs so
    /// the aura is gone even with no channel slot open
    /// (the interrupt itself strips the aura through the
    /// channel-end path). Residual: the remote-control
    /// possess exception (`:393-412` allow arm) needs
    /// mover state the map sim does not model, so the
    /// self-mover denial is total here.
    pub fn cancel_aura(&mut self, victim: ObjectGuid, spell_id: u32) {
        const ATTR_DO_NOT_DISPLAY: u32 = 0x0000_0080;
        const ATTR_EX_NO_AURA_ICON: u32 = 0x1000_0000;
        let Some(spell) = self.stores.spells.get(spell_id).cloned() else {
            return;
        };
        // `SpellHandler.cpp:384`.
        if spell.attributes & ATTR_DO_NOT_DISPLAY != 0 {
            return;
        }
        // `SpellHandler.cpp:387`.
        if spell.attributes_ex & ATTR_EX_NO_AURA_ICON != 0 && spell.active_icon_id == 0 {
            return;
        }
        // `SpellHandler.cpp:393-415`, self-mover arm.
        if !spell.is_positive_spell() {
            return;
        }
        // `SpellHandler.cpp:422-425`.
        if self.unit_base(victim).is_some_and(|unit| {
            unit.world
                .object
                .values()
                .get_u32(offsets::UNIT_FIELD_FLAGS)
                & UNIT_FLAG_POSSESSED
                != 0
        }) {
            return;
        }
        // Channeled arm (`:427-434`; core pin).
        if spell.is_channeled()
            && self
                .casts
                .get(&victim)
                .is_some_and(|cast| cast.spell_id == spell_id)
        {
            self.interrupt_non_melee_spells(victim, false, spell_id);
        }
        // `SpellHandler.cpp:436-440`: the first holder
        // decides, as `GetSpellAuraHolder` does.
        let area_aura = spell.effects.iter().any(|eff| {
            matches!(
                eff.effect,
                effect::APPLY_AREA_AURA_PARTY
                    | effect::APPLY_AREA_AURA_PET
                    | effect::APPLY_AREA_AURA_FRIEND
                    | effect::APPLY_AREA_AURA_ENEMY
                    | effect::APPLY_AREA_AURA_RAID
            )
        });
        if area_aura
            && self
                .aura_holders(victim)
                .iter()
                .find(|holder| holder.spell_id == spell_id)
                .is_some_and(|holder| holder.caster != victim)
        {
            return;
        }
        loop {
            let found = self.unit_base_mut(victim).and_then(|u| {
                u.auras
                    .iter()
                    .position(|h| h.spell_id == spell_id && h.cancelable)
            });
            match found {
                Some(i) => self.remove_aura_at_mode(victim, i, AuraRemoveMode::Cancel),
                None => return,
            }
        }
    }

    /// Buff-shaped aura application for the rank-replacement
    /// subset: at least one positive, non-periodic aura
    /// effect. Whole-spell positivity wrongly excludes
    /// buffs carrying a hostile DUMMY leg (Slice and Dice
    /// effect 0 targets the enemy); the replacement rule
    /// keys on the aura, not the dummy.
    fn is_rank_replacement_shaped(spell: &SpellEntry) -> bool {
        spell.effects.iter().enumerate().any(|(i, eff)| {
            eff.effect == effect::APPLY_AURA
                && spell.is_positive_effect(i)
                && !matches!(
                    eff.apply_aura_name,
                    aura_type::PERIODIC_DAMAGE
                        | aura_type::PERIODIC_DAMAGE_PERCENT
                        | aura_type::PERIODIC_HEAL
                        | aura_type::PERIODIC_LEECH
                        | aura_type::PERIODIC_TRIGGER_SPELL
                        | aura_type::PERIODIC_ENERGIZE
                        | aura_type::OBS_MOD_HEALTH
                        | aura_type::OBS_MOD_MANA
                        | aura_type::PERIODIC_HEALTH_FUNNEL
                        | aura_type::PERIODIC_MANA_LEECH
                        | aura_type::POWER_BURN_MANA
                )
        })
    }

    /// Same-family exclusivity gate for one application
    /// (modeled subset): removes the holders the new
    /// spell displaces and returns false when a held
    /// aura blocks the apply. Covers the spell-specific
    /// single-per-target classes (seal swapping rides
    /// here), the single-per-caster classes for the
    /// same caster, the cross-caster rank chains
    /// (strongest wins, periodic shapes included), the
    /// 1.x HoT-per-target promotion, the `IsNoStack`
    /// different-spell arm (same-icon and shape-tail
    /// pairs displace, `IsRank` weaker ranks block), the
    /// periodic-damage cross-caster carve-out, the passive
    /// `:3653-3661` rank fallthrough (same-caster and
    /// PARTY-involved pairs consult ranks; non-rank and
    /// PARTY-free cross-caster pairs coexist), the
    /// spell-group arm (a shared rule decides before the
    /// spec gates; held-stronger vetoes, otherwise the
    /// held aura drops), the post-loop less-powerful
    /// strip, and the same-spell different-caster default
    /// rule (buffs replace, dots stack; same-spell passive
    /// PARTY-involved pairs coexist). Recorded gaps: the
    /// area-aura caster exception,
    /// passive-spell-stackable-with-ranks (no internal
    /// flags in the subset), and mid-apply parent-aura
    /// in-use (no re-entrant apply in the subset).
    #[allow(clippy::too_many_lines)] // one exclusivity path
    fn exclusivity_allows(
        &mut self,
        victim: ObjectGuid,
        caster: ObjectGuid,
        spell: &SpellEntry,
    ) -> bool {
        use mangos_spells::defines::{aura as aura_type, effect, group_stack_rule};
        use mangos_spells::entry::{
            SpellSpecific, is_single_from_per_target, is_single_from_per_target_per_caster,
            is_single_ranks_per_target,
        };

        const ATTR_PASSIVE: u32 = 0x0000_0040;
        const ATTR_DO_NOT_DISPLAY: u32 = 0x0000_0080;
        const ATTR_EX3_DOT_STACKING_RULE: u32 = 0x0000_0080;
        const CUSTOM_ALLOW_STACK_BETWEEN_CASTER: u32 = 0x001;
        const CUSTOM_SEPARATE_AURA_PER_CASTER: u32 = 0x1000;
        // Blessing of Light ranks never stack between casters
        // (C++ `Unit::RemoveNoStackAurasDueToAuraHolder`,
        // `Unit.cpp:3676-3680`), even though their DUMMY aura
        // would otherwise allow it. JEF-534 arm 3 (EXC-AUR-10).
        const BLESSING_OF_LIGHT_IDS: [u32; 4] = [19977, 19978, 19979, 25890];
        // Death-item channel aura (86) has no slice
        // define; the obs-mod/leech/burn ids ride
        // `defines::aura` now.
        const CHANNEL_DEATH_ITEM: u32 = 86;

        let new_spec = spell.spell_specific();
        let new_triggers: Vec<u32> = spell
            .effects
            .iter()
            .map(|eff| eff.trigger_spell)
            .filter(|trigger| *trigger != 0)
            .collect();
        // 1.x HoTs are per target as well as per caster
        // (first-in-chain promotion).
        let new_has_hot = spell.effects.iter().any(|eff| {
            eff.effect == effect::APPLY_AURA
                && (eff.apply_aura_name == aura_type::PERIODIC_HEAL
                    || eff.apply_aura_name == aura_type::OBS_MOD_HEALTH)
        });
        // Periodic-damage presence for the `:3762-3766`
        // cross-caster carve-out (C++ `dmgPeriodic`, JEF-533
        // arm 2).
        let dmg_periodic = spell.effects.iter().any(|eff| {
            eff.effect == effect::APPLY_AURA
                && matches!(
                    eff.apply_aura_name,
                    aura_type::PERIODIC_DAMAGE
                        | aura_type::PERIODIC_DAMAGE_PERCENT
                        | aura_type::PERIODIC_LEECH
                )
        });
        let same_chain = |a: u32, b: u32| -> bool {
            if a == b {
                return true;
            }
            match (
                self.stores.spells.chain_node(a),
                self.stores.spells.chain_node(b),
            ) {
                (Some(x), Some(y)) => x.first == y.first,
                _ => false,
            }
        };
        // Snapshot the victim's holders: the loop below
        // removes through `&mut self`. Per-index effect
        // presence rides along for the same-spell
        // presence test (C++ `foundHolder->m_auras[i]`,
        // `Unit.cpp:3390`).
        let held: Vec<(u32, ObjectGuid, bool, [bool; 3])> = self
            .aura_holders(victim)
            .iter()
            .map(|holder| {
                let passive = self
                    .stores
                    .spells
                    .get(holder.spell_id)
                    .is_some_and(|proto| {
                        proto.attributes & (ATTR_PASSIVE | ATTR_DO_NOT_DISPLAY) != 0
                    });
                let present = [
                    holder.effects[0].is_some(),
                    holder.effects[1].is_some(),
                    holder.effects[2].is_some(),
                ];
                (holder.spell_id, holder.caster, passive, present)
            })
            .collect();
        // Conflicting pairs are (spell, caster), so a
        // same-spell holder from another caster survives
        // a per-caster displacement.
        let mut remove: Vec<(u32, ObjectGuid)> = Vec::new();
        for (held_id, held_caster, held_passive, held_fx) in &held {
            if *held_id == spell.id {
                // Same spell, other caster (same-caster
                // applications refreshed above).
                if *held_caster == caster {
                    continue;
                }
                // ALLOW_STACK cross-caster replacement (C++
                // `Unit::AddSpellAuraHolder`, `Unit.cpp:3347`,
                // JEF-588, EXC-AUR-3): the :3347 branch fires when
                // same-caster(+item) or ALLOW bit; refresh is impossible
                // cross-caster (`SpellAuras.cpp:383-384`), stacking doses
                // (same-caster dose arm above; cross-caster dose unbuilt —
                // fixture is non-stacking), weapon-coexist continues (no
                // fixture), else `RemoveSpellAuraHolder` + break (1 holder).
                // SEPARATE (0x1000) coexists below (`:3382-3383`, P-AUR-2).
                // ALLOW sits ahead of the channeled skip per oracle order
                // (:3347 before :3379).
                if spell.custom & CUSTOM_ALLOW_STACK_BETWEEN_CASTER != 0 {
                    remove.push((*held_id, *held_caster));
                    continue;
                }
                if spell.is_channeled() {
                    continue;
                }
                if spell.custom & CUSTOM_SEPARATE_AURA_PER_CASTER != 0 {
                    continue;
                }
                // Passive cross-caster pass (C++
                // `Unit::RemoveNoStackAurasDueToAuraHolder`,
                // `Unit.cpp:3646-3666`, JEF-536 arm 2): a
                // held passive/`DO_NOT_DISPLAY` holder from
                // another caster (same-caster continued above)
                // coexists with the new apply when neither
                // side carries `APPLY_AREA_AURA_PARTY`
                // (new-side `Unit.cpp:3618`, held-side
                // `:3651`). PARTY-involved pairs fall through
                // to the `:3653-3661` rank check below
                // (JEF-533 arm 3).
                if *held_passive
                    && !spell
                        .effects
                        .iter()
                        .any(|eff| eff.effect == effect::APPLY_AREA_AURA_PARTY)
                    && !self.stores.spells.get(*held_id).is_some_and(|proto| {
                        proto
                            .effects
                            .iter()
                            .any(|eff| eff.effect == effect::APPLY_AREA_AURA_PARTY)
                    })
                {
                    continue;
                }
                // Rank fallthrough for PARTY-involved pairs (C++
                // `Unit::RemoveNoStackAurasDueToAuraHolder`,
                // `Unit.cpp:3653-3666`, JEF-533 arm 3): `IsRank`
                // is vacuous for identical spell ids
                // (`SpellMgr.cpp:846-848`), so the `:3664` else
                // arm decides — same-spell passive
                // PARTY-involved pairs (same-caster continued
                // above) coexist instead of replacing.
                if *held_passive {
                    continue;
                }
                // Blessing-of-Light ranks displace same-spell
                // cross-caster holders (JEF-534 arm 3); every
                // other same-spell pair runs the presence test
                // below.
                if BLESSING_OF_LIGHT_IDS.contains(&spell.id) {
                    remove.push((*held_id, *held_caster));
                    continue;
                }
                // Same-spell HoT cross-caster removal (C++
                // `Unit::RemoveNoStackAurasDueToAuraHolder`,
                // `Unit.cpp:3668-3672`, JEF-589): new-side
                // PERIODIC_HEAL/OBS_MOD_HEALTH sets
                // `firstInChain` (`:3594-3599`), so the
                // same-spell holder leaves before the presence
                // test below (`:3390-3415`) is consulted. The
                // HoT per-target promotion (`:3713-3714`) is
                // different-spell only and rides the spec arms.
                if new_has_hot {
                    remove.push((*held_id, *held_caster));
                    continue;
                }
                let mut replace = false;
                for (i, eff) in spell.effects.iter().enumerate() {
                    // Presence per effect index (C++
                    // `Unit.cpp:3390`): the held holder must
                    // carry the effect and the new holder must
                    // build one there. The new holder is built
                    // after this scan, so new-side presence is
                    // the construct-guard minimum (a
                    // guard-family effect with a non-`NONE`
                    // aura name). The guard is `APPLY_AURA`
                    // plus the C++ `IsAreaAuraEffect` family
                    // (35/119/128/132/129); the 119/128/132/129
                    // arms ride along vacuous — the construct
                    // builds no slot for them, so held-side
                    // presence never holds there.
                    // `PERSISTENT_AREA_AURA` (27) stays out: C++
                    // `:3339` skips the scan for persistent
                    // holders (EXC-AUR-14, JEF-536's). `OWNER`
                    // (133) stays out: C++ never builds it.
                    if !held_fx[i] {
                        continue;
                    }
                    if !matches!(
                        eff.effect,
                        effect::APPLY_AURA
                            | effect::APPLY_AREA_AURA_PARTY
                            | effect::APPLY_AREA_AURA_PET
                            | effect::APPLY_AREA_AURA_FRIEND
                            | effect::APPLY_AREA_AURA_RAID
                            | effect::APPLY_AREA_AURA_ENEMY
                    ) {
                        continue;
                    }
                    if eff.apply_aura_name == aura_type::NONE {
                        continue;
                    }
                    match eff.apply_aura_name {
                        aura_type::DUMMY
                        | aura_type::PERIODIC_DAMAGE
                        | aura_type::PERIODIC_DAMAGE_PERCENT
                        | aura_type::PERIODIC_HEAL
                        | aura_type::PERIODIC_LEECH
                        | aura_type::OBS_MOD_HEALTH
                        | aura_type::OBS_MOD_MANA
                        | aura_type::PERIODIC_MANA_LEECH
                        | aura_type::POWER_BURN_MANA
                        | CHANNEL_DEATH_ITEM => {}
                        aura_type::PERIODIC_ENERGIZE => {
                            if spell.attributes_ex3 & ATTR_EX3_DOT_STACKING_RULE == 0 {
                                replace = true;
                            }
                        }
                        _ => {
                            replace = true;
                        }
                    }
                }
                if replace {
                    remove.push((spell.id, *held_caster));
                }
                continue;
            }
            let Some(proto) = self.stores.spells.get(*held_id).cloned() else {
                continue;
            };
            // Trigger-linked pairs never displace each
            // other (either direction).
            if new_triggers.contains(held_id) {
                continue;
            }
            if proto
                .effects
                .iter()
                .any(|eff| eff.trigger_spell == spell.id)
            {
                continue;
            }
            let held_spec = proto.spell_specific();
            let chained = same_chain(spell.id, *held_id);
            if *held_passive {
                // Rank fallthrough (C++
                // `Unit::RemoveNoStackAurasDueToAuraHolder`,
                // `Unit.cpp:3653-3661`, JEF-533 arm 3):
                // same-caster and PARTY-involved cross-caster
                // pairs consult ranks — a weaker newcomer of the
                // same chain is blocked, a stronger-or-equal one
                // falls through to the group/spec/NoStack arms;
                // non-rank pairs (and PARTY-free cross-caster
                // pairs, JEF-536 arm 2) coexist.
                let party_involved = spell
                    .effects
                    .iter()
                    .any(|eff| eff.effect == effect::APPLY_AREA_AURA_PARTY)
                    || proto
                        .effects
                        .iter()
                        .any(|eff| eff.effect == effect::APPLY_AREA_AURA_PARTY);
                if *held_caster != caster && !party_involved {
                    continue;
                }
                if spell.is_rank_spell_due_to_spell(&proto, &self.stores.spells) {
                    if spell.compare_aura_ranks(&proto) < 0 {
                        return false;
                    }
                } else {
                    continue;
                }
            }
            // Spell-group arm (`Unit.cpp:3688-3700`, JEF-535
            // arm2): a rule shared with the held aura decides
            // before the spec gates. Under `POWERFULL_CHAIN`
            // the stronger member wins (held stronger vetoes
            // the newcomer, otherwise the held aura drops);
            // any other rule drops the held aura.
            if let Some((rule, group)) = self
                .stores
                .spells
                .check_spell_group_stack_rules(*held_id, spell.id)
            {
                if rule == group_stack_rule::POWERFULL_CHAIN
                    && self
                        .stores
                        .spells
                        .is_more_powerful_spell(*held_id, spell.id, group)
                {
                    return false;
                }
                remove.push((*held_id, *held_caster));
                continue;
            }
            // Death-item holders are never displaced by the
            // specificity loop (C++
            // `Unit::RemoveNoStackAurasDueToAuraHolder`,
            // `Unit.cpp:3702` — several warlocks can keep a
            // soul siphon each; JEF-536 arm 4).
            if proto
                .effects
                .iter()
                .any(|eff| eff.apply_aura_name == CHANNEL_DEATH_ITEM)
            {
                continue;
            }
            let per_target =
                is_single_from_per_target(new_spec, held_spec) || (new_has_hot && chained);
            if per_target
                || (is_single_from_per_target_per_caster(new_spec, held_spec)
                    && *held_caster == caster)
            {
                // Stronger snare / haste-debuff wins.
                if matches!(
                    new_spec,
                    SpellSpecific::Snare | SpellSpecific::NegativeHaste
                ) && !spell.compare_spell_specific_auras(
                    &proto,
                    spell.duration_ms(&self.stores.spells.tables),
                    proto.duration_ms(&self.stores.spells.tables),
                ) {
                    return false;
                }
                // A held higher rank blocks the apply (C++
                // `Unit.cpp:3723-3726`: the veto is
                // `IsRank`-gated, chain or generic shape).
                if spell.is_rank_spell_due_to_spell(&proto, &self.stores.spells)
                    && spell.compare_aura_ranks(&proto) < 0
                {
                    return false;
                }
                remove.push((*held_id, *held_caster));
            } else if is_single_ranks_per_target(new_spec, held_spec)
                && *held_caster != caster
                && spell.is_rank_spell_due_to_spell(&proto, &self.stores.spells)
            {
                if spell.compare_aura_ranks(&proto) < 0 {
                    return false;
                }
                remove.push((*held_id, *held_caster));
            } else if dmg_periodic
                && *held_caster != caster
                && spell.is_rank_spell_due_to_spell(&proto, &self.stores.spells)
            {
                // Periodic damage: different ranks from different
                // casters for the same chain coexist (C++
                // `Unit::RemoveNoStackAurasDueToAuraHolder`,
                // `Unit.cpp:3762-3766`, JEF-533 arm 2): fall out
                // of the arm chain, skipping the `NoStack` arm
                // below (nothing follows the chain in this loop
                // body, so this is the C++ `continue`).
            } else if !is_single_from_per_target_per_caster(new_spec, held_spec)
                && spell.is_no_stack_spell_due_to_spell(&proto, &self.stores.spells)
            {
                // IsNoStack exclusivity (`Unit.cpp:3769-3786`,
                // EXC-AUR-11): the `!perTarget` guard rides the
                // else-chain (the spec arm above already fired for
                // per-target pairs, HoT promotion folded in), but
                // the `!is_spellSpecPerTargetPerCaster` guard
                // (`:3769`) is spec-only in C++ (`:3706`) while
                // the spec arm conditions it on the same caster —
                // so cross-caster per-caster-spec pairs (two
                // blessings, two stings) must be re-excluded here
                // or they would wrongly displace.
                // Rank sub-veto (`:3772-3775`, JEF-533): an
                // `IsRank` weaker rank blocks (chain clause or
                // generic shape). The in-use parent-aura skip
                // (`:3777-3781`) stays EXC-AUR-16's, unported.
                if spell.is_rank_spell_due_to_spell(&proto, &self.stores.spells)
                    && spell.compare_aura_ranks(&proto) < 0
                {
                    return false;
                }
                remove.push((*held_id, *held_caster));
            }
        }
        for (id, holder_caster) in remove {
            self.remove_aura_by_caster_spell(victim, id, holder_caster);
        }
        // Post-loop strip (`Unit.cpp:3792-3795`, JEF-535 arm2):
        // less-powerful members of the newcomer's
        // `POWERFULL_CHAIN` groups drop even when the scan
        // above skipped them (trigger-linked or in-use
        // pairs). The new holder is not built yet, so no
        // `except` is needed (C++ inserts at `:3474`, after
        // the scan).
        for less in self.stores.spells.list_less_powerful_spells(spell.id) {
            self.remove_auras_due_to_spell(victim, less);
        }
        true
    }

    /// Remove-aura-by-caster-spell: strip one
    /// (spell, caster) holder pair, leaving same-spell
    /// holders from other casters untouched.
    fn remove_aura_by_caster_spell(
        &mut self,
        victim: ObjectGuid,
        spell_id: u32,
        caster: ObjectGuid,
    ) {
        self.remove_aura_by_caster_spell_at_mode(victim, spell_id, caster, AuraRemoveMode::Default);
    }

    /// Mode-threaded strip core (JEF-538): same loop at an explicit
    /// mode. Only the charged-only rebuild routes non-Default (Stack,
    /// like the oracle same-spell replace `Unit.cpp:3374`); every
    /// other caller rides the Default wrapper above.
    fn remove_aura_by_caster_spell_at_mode(
        &mut self,
        victim: ObjectGuid,
        spell_id: u32,
        caster: ObjectGuid,
        mode: AuraRemoveMode,
    ) {
        loop {
            let found = self.unit_base_mut(victim).and_then(|unit| {
                unit.auras
                    .iter()
                    .position(|holder| holder.spell_id == spell_id && holder.caster == caster)
            });
            match found {
                Some(i) => self.remove_aura_at_mode(victim, i, mode),
                None => return,
            }
        }
    }

    /// Narrow per-effect removal (C++
    /// `Unit::RemoveSingleAuraFromSpellAuraHolder(holder, index, mode)`,
    /// `Unit.cpp:4086-4096`): drop one effect slot out of a live
    /// holder. When it is the holder's last present effect the whole
    /// holder exits through the funnel (the C++
    /// `IsLastAuraOnHolder` arm); otherwise only that slot's aura
    /// unapplies (the C++ `RemoveAura(aura, mode)` arm) and the
    /// holder survives with its siblings. A missing slot is a
    /// no-op (the C++ null-aura early return). The survivor path
    /// skips the funnel's holder-level battery (script hooks, CD-9
    /// conversion, slot clear, single-target unregister,
    /// combo-point cleanup — all C++ `RemoveSpellAuraHolder`
    /// arms) but re-runs the derived/display refreshes the
    /// removed modifier invalidates.
    fn remove_single_aura_effect(
        &mut self,
        victim: ObjectGuid,
        index: usize,
        slot: usize,
        mode: AuraRemoveMode,
    ) {
        let Some(snapshot) = self
            .unit_base(victim)
            .and_then(|unit| unit.auras.get(index).cloned())
        else {
            return;
        };
        let Some(doomed) = snapshot.effects.get(slot).and_then(|e| *e) else {
            return;
        };
        if snapshot.effects.iter().flatten().count() <= 1 {
            self.remove_aura_at_mode(victim, index, mode);
            return;
        }
        // Survivor arm: exclusive-aware unapply of the one slot,
        // mirroring the per-slot arm of `unapply_holder_effects`
        // with the dying slot excluded from the winner search.
        let pct_fit = self.pct_aura_fit(victim, &snapshot);
        let dmg_fit = self.dmg_aura_fit(victim, &snapshot);
        let key = self.exclusive_key_for(&snapshot, slot);
        match key {
            None => {
                if let Some(unit) = self.unit_base_mut(victim) {
                    Self::apply_single_aura_effect(
                        unit,
                        &doomed,
                        snapshot.positive,
                        false,
                        pct_fit,
                        dmg_fit,
                    );
                }
            }
            Some(key) => {
                let winner = self.most_important_aura_after(victim, &key, Some((index, slot)), &[]);
                let Some((loc, wkey)) = winner else {
                    if let Some(unit) = self.unit_base_mut(victim) {
                        Self::apply_single_aura_effect(
                            unit,
                            &doomed,
                            snapshot.positive,
                            false,
                            pct_fit,
                            dmg_fit,
                        );
                    }
                    // Fall through to the slot null + refresh tail below.
                    self.null_aura_effect_slot(victim, &snapshot, index, slot);
                    self.refresh_after_narrow_removal(victim, &snapshot, &doomed, dmg_fit.soc);
                    return;
                };
                let verdict = Self::check_exclusive_with(&key, &wkey);
                debug_assert_ne!(verdict, 0);
                if verdict != 2 {
                    if let Some(unit) = self.unit_base_mut(victim) {
                        Self::apply_single_aura_effect(
                            unit,
                            &doomed,
                            snapshot.positive,
                            false,
                            pct_fit,
                            dmg_fit,
                        );
                    }
                    if let WinnerRef::Held { index, slot: wslot } = loc {
                        self.apply_held_effect(victim, index, wslot, true);
                    }
                }
            }
        }
        self.null_aura_effect_slot(victim, &snapshot, index, slot);
        self.refresh_after_narrow_removal(victim, &snapshot, &doomed, dmg_fit.soc);
    }

    /// Null one effect slot on the live holder, guarded by the
    /// pre-removal identity (the funnel's last-effect arm above
    /// exits through the whole holder instead, so reaching here
    /// the holder must still be ours — but the winner restore
    /// above runs arbitrary map code, so re-check).
    fn null_aura_effect_slot(
        &mut self,
        victim: ObjectGuid,
        snapshot: &AuraHolder,
        index: usize,
        slot: usize,
    ) {
        if let Some(unit) = self.unit_base_mut(victim)
            && let Some(holder) = unit.auras.get_mut(index)
            && holder.spell_id == snapshot.spell_id
            && holder.caster == snapshot.caster
        {
            holder.effects[slot] = None;
        }
    }

    /// Survivor-path refresh tail for a narrowed slot removal:
    /// per-effect fanout (threat/taunt) plus the same derived,
    /// damage, and display refreshes the funnel runs, keyed off
    /// the removed effect only. No script hooks, no CD-9, no
    /// slot clear — the holder survives.
    fn refresh_after_narrow_removal(
        &mut self,
        victim: ObjectGuid,
        snapshot: &AuraHolder,
        doomed: &AuraEffectState,
        dmg_soc: bool,
    ) {
        self.vs_dirty.insert(victim);
        // Total-threat effects reset on removal (same gates as
        // the funnel's apply arm).
        if doomed.aura_type == aura_type::MOD_TOTAL_THREAT {
            #[allow(clippy::cast_precision_loss)]
            self.total_threat_aura_fanout(victim, snapshot.caster, doomed.amount as f32, false);
        }
        if doomed.aura_type == aura_type::MOD_TAUNT {
            self.taunt_aura_fade(victim, snapshot.caster);
        }
        let has_ap = matches!(
            doomed.aura_type,
            aura_type::MOD_ATTACK_POWER
                | aura_type::MOD_RANGED_ATTACK_POWER
                | aura_type::MOD_ATTACK_POWER_PCT
                | aura_type::MOD_RANGED_ATTACK_POWER_PCT
        );
        let has_disarm = doomed.aura_type == aura_type::MOD_DISARM;
        let has_dmg = matches!(
            doomed.aura_type,
            aura_type::MOD_DAMAGE_DONE
                | aura_type::MOD_DAMAGE_PERCENT_DONE
                | aura_type::MOD_OFFHAND_DAMAGE_PCT
        );
        let has_soc = dmg_soc && doomed.aura_type == aura_type::MOD_ATTACKSPEED;
        let has_stat = matches!(
            doomed.aura_type,
            aura_type::MOD_STAT
                | aura_type::MOD_PERCENT_STAT
                | aura_type::MOD_TOTAL_STAT_PERCENTAGE
        );
        // Health/energy max modifiers re-derive through the
        // generic refresh (no Last-Stand-style ratio dance:
        // that dance is a whole-holder transition, and holders
        // carrying those mods never reach the narrow path with
        // siblings — the last-effect arm funnels them).
        let has_health_energy = matches!(
            doomed.aura_type,
            aura_type::MOD_INCREASE_HEALTH
                | aura_type::MOD_INCREASE_HEALTH_PERCENT
                | aura_type::MOD_INCREASE_ENERGY
                | aura_type::MOD_INCREASE_ENERGY_PERCENT
        );
        let has_pct = matches!(
            doomed.aura_type,
            aura_type::MOD_PARRY_PERCENT
                | aura_type::MOD_DODGE_PERCENT
                | aura_type::MOD_BLOCK_PERCENT
                | aura_type::MOD_CRIT_PERCENT
                | aura_type::MOD_SPELL_CRIT_CHANCE
                | aura_type::MOD_SPELL_CRIT_CHANCE_SCHOOL
        );
        // Predatory Strikes mult (same gate as the funnel's
        // presence arm, keyed off the removed effect; the
        // refresh itself recomputes from the live holders).
        let has_pred = doomed.aura_type == aura_type::DUMMY
            && self
                .stores
                .spells
                .get(snapshot.spell_id)
                .is_some_and(|spell| spell.spell_icon_id == PREDATORY_STRIKES_ICON);
        let has_armor = doomed.aura_type == aura_type::MOD_RESISTANCE_OF_STAT_PERCENT;
        self.refresh_disarm_flag(victim);
        if has_stat || has_health_energy || has_pct || has_pred || has_armor {
            self.refresh_derived_stats(victim);
        }
        if has_disarm {
            self.recompute_damage_aura_totals(victim);
        }
        if has_ap || has_disarm || has_dmg || has_soc {
            self.refresh_weapon_damage_fields(victim);
        }
        self.refresh_display(victim);
        self.refresh_immune_state(victim);
        self.refresh_attack_speed(victim);
        self.refresh_skill_bonuses(victim);
        self.refresh_speed(victim);
        self.refresh_cc_flags(victim);
        self.refresh_ghost_flag(victim);
    }

    /// Orphaned persistent holder: drop only its persistent-area
    /// effects through the narrow path (C++
    /// `PersistentAreaAura::Update`, `SpellAuras.cpp:879`), keeping
    /// sibling effects on the holder. A spell-row-less holder
    /// (C++-unreachable) and an effect-less husk keep today's
    /// whole-holder sweep.
    fn remove_orphaned_persistent_holder(&mut self, target: ObjectGuid, index: usize) {
        let Some(snapshot) = self
            .unit_base(target)
            .and_then(|unit| unit.auras.get(index).cloned())
        else {
            return;
        };
        let Some(spell) = self.stores.spells.get(snapshot.spell_id).cloned() else {
            self.remove_aura_at(target, index);
            return;
        };
        for slot in 0..3 {
            let live = self
                .unit_base(target)
                .and_then(|unit| unit.auras.get(index))
                .is_some_and(|holder| {
                    holder.spell_id == snapshot.spell_id && holder.caster == snapshot.caster
                });
            if !live {
                break;
            }
            if spell.effects[slot].effect != effect::PERSISTENT_AREA_AURA {
                continue;
            }
            let present = self
                .unit_base(target)
                .and_then(|unit| unit.auras.get(index))
                .is_some_and(|holder| holder.effects[slot].is_some());
            if !present {
                continue;
            }
            self.remove_single_aura_effect(target, index, slot, AuraRemoveMode::Default);
        }
        // Husk guard: the narrow path funnels last-effect holders
        // itself, so a surviving effect-less holder is only
        // reachable when no persistent slot was ever built.
        let husk = self
            .unit_base(target)
            .and_then(|unit| unit.auras.get(index))
            .is_some_and(|holder| {
                holder.spell_id == snapshot.spell_id
                    && holder.caster == snapshot.caster
                    && holder.effects.iter().all(Option::is_none)
            });
        if husk {
            self.remove_aura_at(target, index);
        }
    }

    /// Same-chain rank compare for one victim
    /// (buff-shaped subset): `(higher_held, lower_ids)`.
    /// The same spell rides the refresh path;
    /// `exclusivity_allows` below carries the
    /// spec-driven exclusivity the shape gate cannot
    /// see.
    pub(crate) fn chain_rank_compare(
        &self,
        victim: ObjectGuid,
        spell: &SpellEntry,
    ) -> (bool, Vec<u32>) {
        let Some(node) = self.stores.spells.chain_node(spell.id) else {
            return (false, Vec::new());
        };
        if !Self::is_rank_replacement_shaped(spell) {
            return (false, Vec::new());
        }
        let mut higher_held = false;
        let mut lower_ids = Vec::new();
        for holder in self.aura_holders(victim) {
            if holder.spell_id == spell.id {
                continue;
            }
            let Some(hnode) = self.stores.spells.chain_node(holder.spell_id) else {
                continue;
            };
            if hnode.first != node.first {
                continue;
            }
            let Some(held) = self.stores.spells.get(holder.spell_id) else {
                continue;
            };
            if !Self::is_rank_replacement_shaped(held) {
                continue;
            }
            if hnode.rank > node.rank {
                higher_held = true;
            } else if hnode.rank < node.rank && !lower_ids.contains(&holder.spell_id) {
                lower_ids.push(holder.spell_id);
            }
        }
        (higher_held, lower_ids)
    }

    /// True when the victim holds an aura of a spell ranked
    /// above `spell_id` in its `POWERFULL_CHAIN` groups
    /// (`Unit::HasMorePowerfulSpellActive`, `Unit.cpp:10616`).
    /// Shared lookup (DRV-23/512 pattern): JEF-535 arm2
    /// exposes it; JEF-408's GAT-21 arm consumes it for the
    /// cast `AURA_BOUNCED` gate. Pinned by the arm2 probe so
    /// the consumer lands on a proven query.
    pub(crate) fn has_more_powerful_spell_active(&self, victim: ObjectGuid, spell_id: u32) -> bool {
        let more = self.stores.spells.list_more_powerful_spells(spell_id);
        if more.is_empty() {
            return false;
        }
        self.aura_holders(victim)
            .iter()
            .any(|holder| more.contains(&holder.spell_id))
    }

    /// Form-based shapeshift read (`Unit::IsShapeShifted`,
    /// `Unit.cpp:6006-6015`): a nonzero
    /// `UNIT_FIELD_BYTES_1` form byte whose
    /// `shapeshift_forms` flags1 carries no `STANCE` bit.
    /// A missing form row reads unshifted, as in C++
    /// (no row, no exemption loss). Form-based, unlike
    /// the aura-presence heuristic elsewhere.
    pub(crate) fn is_shape_shifted(&self, guid: ObjectGuid) -> bool {
        let form = self.unit_base(guid).map_or(0, |u| {
            u.world
                .object
                .values()
                .get_byte(offsets::UNIT_FIELD_BYTES_1, 2)
        });
        form > 0
            && self
                .stores
                .shapeshift_forms
                .get(&u32::from(form))
                .is_some_and(|flags| flags & SHAPESHIFT_FLAG_STANCE == 0)
    }

    /// Apply-aura subset: build the holder
    /// from every `APPLY_AURA` effect (amounts snapshot at
    /// apply, 1.12.1 rule) or refresh an existing
    /// same-caster application.
    /// Direct aura application by spell id (spawn auras,
    /// add-aura at materialization).
    pub(crate) fn apply_aura_by_id(
        &mut self,
        caster: ObjectGuid,
        spell_id: u32,
        victim: ObjectGuid,
    ) {
        if let Some(spell) = self.stores.spells.get(spell_id).cloned() {
            self.apply_spell_aura(
                caster, &spell, victim, None, [None; 3], false, false, [false; 3],
            );
        }
    }

    /// Fallback 19486 entry when the spell store has
    /// no row (tests / partial stores): a `MOD_STAT`
    /// stamina leg driven by the custom base-points-0
    /// value. The stamina shape is inferred from the
    /// oracle's `staminaToRemove` custom value
    /// (`SpellAuras.cpp:4524-4548`); the debuff bit
    /// lands the holder negative. Default duration
    /// reads permanent, which is behaviorally exact
    /// while the real 19486 outlasts the sting: every
    /// sting removal strips 19486 first, so the
    /// overhang never manifests (residual: a real
    /// 19486 shorter than its sting would expire early
    /// in C++; no spell DBC in tree to check).
    fn scorpid_stamina_entry() -> SpellEntry {
        SpellEntry {
            id: SCORPID_STING_STAMINA_SPELL,
            attributes: ATTR_AURA_IS_DEBUFF,
            effects: [
                mangos_spells::entry::SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_STAT,
                    misc_value: STAT_STAMINA_I32,
                    ..Default::default()
                },
                mangos_spells::entry::SpellEffectData::default(),
                mangos_spells::entry::SpellEffectData::default(),
            ],
            ..Default::default()
        }
    }

    /// Improved Scorpid Sting trigger
    /// (`Aura::HandleAuraModStat`,
    /// `SpellAuras.cpp:4517-4553`): a landed
    /// sting-family `MOD_STAT`/strength effect reads the
    /// CASTER's override-class-scripts talent (misc
    /// 2388/2389/2390 map to 10/20/30 pct, first match
    /// wins, `:4531-4546`) and casts 19486 with the
    /// ranked cut of the strength amount as the custom
    /// base-points-0 value (`:4547-4548`). Runs at the
    /// apply call site — the stat callee drops the
    /// holder and has no map/caster context — reading
    /// the passed entry, so crafted (store-absent)
    /// stings trigger. No-op when the sting no longer
    /// holds (limit eviction removes the newcomer
    /// before apply, `Unit.cpp:3495-3521`), when no
    /// strength leg landed, when the caster holds no
    /// ranked talent (a gone caster scans empty, the
    /// `GetCaster` null arm, `:4522`), or when the
    /// ranked cut truncates to 0 (`:4547`). The
    /// refresh arm strips 19486 and re-runs this
    /// helper (C++ `Aura::Refresh` unapplies and
    /// reapplies, `SpellAuras.cpp:344-350`), so a
    /// re-cast resets the 19486 duration at the held
    /// amount. The login path restores the persisted
    /// 19486 row directly instead of re-triggering
    /// (net state equal: triggered holders save).
    fn scorpid_sting_trigger(
        &mut self,
        victim: ObjectGuid,
        caster: ObjectGuid,
        spell: &SpellEntry,
    ) {
        if spell.spell_family_flags & SCORPID_STING_FAMILY_MASK == 0 {
            return;
        }
        // The landed sting holder carries the post-mod
        // strength amount (`m_modifier.m_amount` at
        // apply); first matching leg wins (one cast per
        // apply — a second cast would only refresh).
        let amount = self.unit_base(victim).and_then(|unit| {
            unit.auras.iter().find_map(|holder| {
                if holder.spell_id != spell.id || holder.caster != caster {
                    return None;
                }
                holder.effects.iter().flatten().find_map(|eff| {
                    (eff.aura_type == aura_type::MOD_STAT && eff.misc_value == STAT_STRENGTH_I32)
                        .then_some(eff.amount)
                })
            })
        });
        let Some(amount) = amount else {
            return;
        };
        let holders = self.aura_holders(caster);
        let pct = holders
            .iter()
            .flat_map(|holder| holder.effects.iter().flatten())
            .find_map(|eff| {
                if eff.aura_type != aura_type::OVERRIDE_CLASS_SCRIPTS {
                    return None;
                }
                match eff.misc_value {
                    2388 => Some(10),
                    2389 => Some(20),
                    2390 => Some(30),
                    _ => None,
                }
            });
        let Some(pct) = pct else {
            return;
        };
        let stamina_to_remove = amount * pct / 100;
        if stamina_to_remove == 0 {
            return;
        }
        let triggered = self
            .stores
            .spells
            .get(SCORPID_STING_STAMINA_SPELL)
            .cloned()
            .unwrap_or_else(Self::scorpid_stamina_entry);
        self.apply_spell_aura(
            caster,
            &triggered,
            victim,
            None,
            [Some(stamina_to_remove), None, None],
            true,
            false,
            [false; 3],
        );
    }

    /// Fresh per-effect aura amounts for one `(caster, spell,
    /// victim, bp)` application: the amount half of holder
    /// construction, shared by the fresh path below and the
    /// refresh recompute above so the two can never drift
    /// (C++ builds one full holder, then either seats it or
    /// refreshes from it, `Unit.cpp:3320-3356`). Per effect:
    /// the base-points roll (`effect_value_bp`, `ALL_EFFECTS` +
    /// speed spellmods), the Done snapshot for non-melee
    /// periodic damage/leech/funnel/heal, the GDR damage
    /// override, then the attack-power spellmod. `None`
    /// where the effect builds no aura (non-APPLY_AURA
    /// family — Flamestrike's periodic damage rides on the
    /// persistent effect itself — or `NONE` name).
    /// Periods, charges, and slots stay with the
    /// construction path: refresh keeps the held period
    /// but restarts the phase (ticks zeroed, timer back at
    /// a full period per `Aura::Refresh` `:313` + `:316`;
    /// EXC-TMR-21 CLOSED JEF-498) and keeps stacks/charges
    /// (EXC-AUR-1/2).
    #[allow(clippy::too_many_arguments)] // resist mask rides the amount pass like the bp array
    fn fresh_aura_amounts(
        &mut self,
        spell: &SpellEntry,
        caster: ObjectGuid,
        victim: ObjectGuid,
        caster_level: u32,
        bp: [Option<i32>; 3],
        mut applied_mods: Option<&mut Vec<(u32, u8)>>,
        effect_resisted: [bool; 3],
    ) -> [Option<i32>; 3] {
        let mut out = [None; 3];
        for i in 0..3 {
            // Per-effect mechanic resist (EXC-CBT-18): a resisted
            // index builds nothing — the oracle clears its bit
            // from the effect mask before any handling, so the
            // resisted effect consumes only its resist roll, never
            // a value draw.
            if effect_resisted[i] {
                continue;
            }
            let eff = spell.effects[i];
            // Builds an aura for APPLY_AURA-family and
            // PERSISTENT_AREA_AURA effects alike
            // (Flamestrike's periodic damage rides on
            // the persistent effect itself).
            if eff.effect != effect::APPLY_AURA
                && eff.effect != effect::APPLY_AREA_AURA_PARTY
                && eff.effect != effect::PERSISTENT_AREA_AURA
            {
                continue;
            }
            if eff.apply_aura_name == aura_type::NONE {
                continue;
            }
            let mut value = self.effect_value_bp(
                spell,
                i,
                caster_level,
                bp[i],
                Some(caster),
                applied_mods.as_deref_mut(),
            );
            // Apply-time Done(DOT) snapshot
            // (periodic-heal 1.11 snapshot rule);
            // melee-class periodic damage routes through
            // melee-bonus elsewhere — recorded exclusion.
            if !spell_meleedamage(spell.dmg_class) {
                match eff.apply_aura_name {
                    // Health funnel pre-snapshots Done at
                    // apply (`HandlePeriodicHealthFunnel`,
                    // `SpellAuras.cpp:4343`), like the
                    // leech arm.
                    aura_type::PERIODIC_DAMAGE
                    | aura_type::PERIODIC_LEECH
                    | aura_type::PERIODIC_HEALTH_FUNNEL => {
                        value = self.spell_damage_bonus_done(
                            caster,
                            victim,
                            spell,
                            i,
                            value,
                            true,
                            1,
                            applied_mods.as_deref_mut(),
                        );
                    }
                    aura_type::PERIODIC_HEAL => {
                        value = self.spell_healing_bonus_done(
                            caster,
                            spell,
                            i,
                            value,
                            true,
                            1,
                            applied_mods.as_deref_mut(),
                        );
                    }
                    _ => {}
                }
            }
            // GDR periodic damage on-aura-value-calculate:
            // discards the computed value and rolls
            // 100-500. Runs after the Done snapshot above,
            // matching constructor order (base calc, then
            // the script hook).
            if spell.script_name == "spell_gdr_periodic" {
                #[allow(clippy::cast_precision_loss)]
                {
                    value = self.gdr_periodic_damage_on_aura_value_calculate() as f32;
                }
            }
            #[allow(clippy::cast_possible_truncation)]
            let mut amount = value as i32;
            // Attack-power aura amounts through the
            // attack-power spellmod (all four AP arms
            // scale on apply, `SpellAuras.cpp:5022-5078`;
            // no drop — same null-spell rule).
            if matches!(
                eff.apply_aura_name,
                aura_type::MOD_ATTACK_POWER
                    | aura_type::MOD_RANGED_ATTACK_POWER
                    | aura_type::MOD_ATTACK_POWER_PCT
                    | aura_type::MOD_RANGED_ATTACK_POWER_PCT
            ) {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_precision_loss,
                    clippy::cast_possible_wrap
                )]
                {
                    amount = self.apply_spell_mod(
                        caster,
                        spell,
                        spellmod::ATTACK_POWER,
                        amount as f32,
                        false,
                        None,
                    ) as i32;
                }
            }
            out[i] = Some(amount);
        }
        out
    }

    #[allow(
        clippy::too_many_lines,
        clippy::needless_range_loop,
        clippy::too_many_arguments
    )]
    // one apply-aura path; triggered/from_item feed the limit score
    pub(crate) fn apply_spell_aura(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        mut applied_mods: Option<&mut Vec<(u32, u8)>>,
        bp: [Option<i32>; 3],
        triggered: bool,
        from_item: bool,
        effect_resisted: [bool; 3],
    ) {
        // EXC-TMR-22 (JEF-497 arm 2): combo-point duration scaling
        // toward max (C++ `SpellEntry::CalculateDuration`,
        // `SpellEntry.cpp:724-730`; the negative clamp `:741-742`
        // lives in the helper, and the post-spellmod `<= 0`
        // suppression stays EXC-TMR-25). Non-player casters and
        // combo-free casts read 0 points (identity), so arm-1
        // (EXC-TMR-19) behavior and every combo-free golden row
        // are untouched.
        let base_duration =
            spell.combo_scaled_duration_ms(&self.stores.spells.tables, self.combo_points(caster));
        // Permanence (C++ `SpellAuraHolder` ctor,
        // `SpellAuras.cpp:6531-6535`): permanent ONLY on max
        // duration -1 or the passive-visual shape
        // (`duration_index == 0 || spell_visual == 0`).
        // A zero raw on any other spell becomes 300 via the
        // ctor clamp below (EXC-TMR-20 CLOSED JEF-548b), never
        // 0; only positive durations take the spellmod.
        let max_duration = spell.max_duration_ms(&self.stores.spells.tables);
        let passive = Self::aura_holder_is_passive(spell);
        let permanent = max_duration == -1
            || (passive && (spell.duration_index == 0 || spell.spell_visual == 0));
        let duration = match base_duration.cmp(&0) {
            std::cmp::Ordering::Equal => {
                if permanent {
                    -1
                } else {
                    0
                }
            }
            std::cmp::Ordering::Less => base_duration,
            std::cmp::Ordering::Greater => {
                // Spellmod on the combo-scaled base (oracle order:
                // scale, then `ApplySpellMod`): `modded_duration_ms`
                // (cooldown.rs) reads the unscaled row and is out
                // of arm-2 scope, so the call is inlined here.
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                let modded = self.apply_spell_mod(
                    caster,
                    spell,
                    spellmod::DURATION,
                    base_duration as f32,
                    true,
                    applied_mods.as_deref_mut(),
                ) as i32;
                if modded <= 0 {
                    return;
                }
                modded
            }
        };

        // Execute-time dead-victim backstop (C++
        // `EffectApplyAura`, `SpellEffects.cpp:1611`):
        // a dead victim takes no aura unless the spell
        // targets the dead or is death-persistent. It
        // sits after the duration gate and before the
        // refresh arm, mirroring the oracle order
        // (diminished-duration suppression at
        // `DoSpellHitOnUnit` precedes `:1611`, which
        // precedes the rank check and every add path —
        // so a re-cast on a dead victim neither
        // refreshes nor re-applies). The C++ ghost-mode
        // `PlayerLoading` waiver has no counterpart by
        // design (LOAD-BYPASS): the load path
        // (`apply_saved_auras`) builds holders
        // directly and never enters here, so saved
        // auras still restore onto dead-at-load
        // players.
        if !(self.unit_is_alive(victim)
            || spell.can_target_dead_target()
            || spell.is_death_persistent_spell())
        {
            return;
        }

        // Ctor clamp (C++ `SpellAuraHolder` ctor,
        // `SpellAuras.cpp:6539-6543`, unconditional `else` arm after
        // the permanence gate and the `:1611` dead-victim backstop,
        // both pre-construction in C++): a non-permanent duration
        // under 200ms — including the 0-row — becomes 300/300 at
        // construction (EXC-TMR-20 CLOSED JEF-548b). Spellmod already
        // ran inside the duration above (C++
        // `SpellEntry::CalculateDuration`), and apply-time
        // modded-to-0 still suppresses before this point (549a).
        let duration = if !permanent && (0..200).contains(&duration) {
            300
        } else {
            duration
        };

        let mut refresh_index = self.unit_base(victim).and_then(|unit| {
            unit.auras
                .iter()
                .position(|h| h.spell_id == spell.id && h.caster == caster)
        });
        // Passive/persistent self-stack exception (C++
        // `Unit::AddSpellAuraHolder`, `Unit.cpp:3338-3339`):
        // a passive or persistent non-area holder skips the
        // same-spell refresh/dose/rebuild entirely and coexists
        // (EXC-AUR-14, JEF-536 arm 1). Area auras keep the
        // same-spell path (`IsAreaAura` arm).
        let is_area = spell.effects.iter().any(|eff| {
            matches!(
                eff.effect,
                effect::APPLY_AREA_AURA_PARTY
                    | effect::APPLY_AREA_AURA_PET
                    | effect::APPLY_AREA_AURA_FRIEND
                    | effect::APPLY_AREA_AURA_ENEMY
                    | effect::APPLY_AREA_AURA_RAID
            )
        });
        let is_persistent_spell = spell
            .effects
            .iter()
            .any(|eff| eff.effect == effect::PERSISTENT_AREA_AURA);
        if (passive || is_persistent_spell) && !is_area {
            refresh_index = None;
        }
        // Charged-only reapply (C++
        // `Unit::AddSpellAuraHolder`,
        // `Unit.cpp:3373-3375`):
        // `CanBeRefreshedBy` refuses charged
        // holders (`SpellAuras.cpp:390`), and
        // with no StackAmount the dose branch
        // (`Unit.cpp:3361-3367`) doesn't fire
        // either — so C++ removes the held
        // holder and the reapply lands fresh,
        // reseeding charges at the construct
        // below (proto value through the
        // charges spellmod). Strip the pair
        // and fall through to the add path.
        // Stacking spells dose below (the
        // EXC-AUR-1 dose gate; the allow-set is
        // JEF-575's — untouched here).
        if refresh_index.is_some() && spell.proc_charges != 0 && spell.stack_amount == 0 {
            self.remove_aura_by_caster_spell_at_mode(
                victim,
                spell.id,
                caster,
                AuraRemoveMode::Stack,
            );
            refresh_index = None;
        }
        // Same-caster stacking reapply: the dose branch
        // (C++ `Unit::AddSpellAuraHolder`,
        // `Unit.cpp:3361-3367`). `CanBeRefreshedBy`
        // refuses stacking holders
        // (`SpellAuras.cpp:388`), so C++ doses the held
        // stack instead of refreshing — `ModStackAmount`
        // capped at `StackAmount`
        // (`SpellAuras.cpp:6798-6800`), the new holder
        // deleted (`Unit.cpp:3365-3366`). The early
        // return below is that deletion: a dose never
        // falls through to the chain/exclusivity/add
        // paths. Charged-only spells never reach here
        // (stripped above); cross-caster ALLOW_STACK
        // dosing is JEF-533's.
        if spell.stack_amount != 0
            && let Some(index) = refresh_index
            && let Some(held) = self
                .unit_base(victim)
                .and_then(|unit| unit.auras.get(index).map(|h| h.stack))
        {
            let capped = held.saturating_add(1).min(spell.stack_amount);
            self.set_aura_stack_at(victim, index, spell, capped);
            return;
        }
        if let Some(index) = refresh_index {
            // Same-caster refresh (C++
            // `SpellAuraHolder::Refresh`,
            // `SpellAuras.cpp:362-377`): the reapply's
            // freshly computed duration, max duration, and
            // per-effect amounts replace the held values
            // through unapply + reapply (`Aura::Refresh`,
            // `:308-360`), never a clock-only reset. The
            // held presence is fixed — only held effects
            // refresh, and only where the reapply builds
            // one too (`:310-312`) — and slot, stack,
            // periods, and script state ride along
            // (stacking spells dose above and
            // charged-only rebuild below, so only plain
            // reapplies reach here). Timers restart per
            // `Aura::Refresh` `:313` (`m_periodicTick = 0`)
            // + `:316` (`CalculatePeriodic` retimes to a
            // full period) before the amount reapply below
            // (EXC-TMR-21 CLOSED JEF-498).
            // Charged-only spells never reach here: the
            // branch above strips the pair so the reapply
            // rebuilds fresh (EXC-AUR-2 charges half
            // closed).
            let caster_level = self.unit_level(caster);
            let fresh_amounts = self.fresh_aura_amounts(
                spell,
                caster,
                victim,
                caster_level,
                bp,
                applied_mods,
                effect_resisted,
            );
            // Unapply the old modifiers (C++
            // `ApplyModifier(false)`, `:345`): the register
            // core, then the threat arms (total-threat
            // reset, taunt fade) in removal-funnel order.
            let old = self
                .unit_base(victim)
                .and_then(|unit| unit.auras.get(index).cloned());
            let Some(old) = old else {
                return;
            };
            // Suppressed-exclusive effects sit the whole
            // refresh out, amounts included (`Aura::Refresh`
            // `:319`: `IsApplied() || !IsExclusive()`).
            let mut suppressed = [false; 3];
            for slot in 0..3 {
                if old.effects[slot].is_none() {
                    continue;
                }
                let Some(key) = self.exclusive_key_for(&old, slot) else {
                    continue;
                };
                let winner = self.most_important_aura_after(victim, &key, Some((index, slot)), &[]);
                if let Some((_, wkey)) = winner
                    && Self::check_exclusive_with(&key, &wkey) == 2
                {
                    suppressed[slot] = true;
                }
            }
            self.unapply_holder_effects(victim, &old, Some(index));
            #[allow(clippy::cast_precision_loss)]
            let old_threat: Vec<f32> = old
                .effects
                .iter()
                .flatten()
                .filter(|e| e.aura_type == aura_type::MOD_TOTAL_THREAT)
                .map(|e| e.amount as f32)
                .collect();
            for amount in old_threat {
                self.total_threat_aura_fanout(victim, caster, amount, false);
            }
            let old_taunts = old
                .effects
                .iter()
                .flatten()
                .filter(|e| e.aura_type == aura_type::MOD_TAUNT)
                .count();
            for _ in 0..old_taunts {
                self.taunt_aura_fade(victim, caster);
            }
            // Write the fresh values in place (C++ `:366`
            // + `:347-349`); suppressed exclusives keep
            // stale amounts (`:319` skips them whole).
            let slot = self.unit_base_mut(victim).and_then(|unit| {
                unit.auras.get_mut(index).map(|holder| {
                    holder.duration_ms = duration;
                    holder.max_duration_ms = duration;
                    for (i, slot_state) in holder.effects.iter_mut().enumerate() {
                        if let Some(eff_state) = slot_state
                            && fresh_amounts[i].is_some()
                        {
                            // Periodic restart (`Aura::Refresh`
                            // `:313` + `:316`): ticks zeroed,
                            // timer back at a full period.
                            // Suppressed exclusives still
                            // restart (`:319` gates only the
                            // amount half below).
                            eff_state.periodic_ticks = 0;
                            #[allow(clippy::cast_possible_wrap)]
                            {
                                eff_state.periodic_timer = eff_state.period_ms as i32;
                            }
                            if let Some(fresh) = fresh_amounts[i]
                                && !suppressed[i]
                            {
                                eff_state.amount = fresh;
                                eff_state.base_points = fresh;
                            }
                        }
                    }
                    holder.slot
                })
            });
            let Some(slot) = slot else {
                return;
            };
            // Reapply the fresh modifiers (C++
            // `ApplyModifier(true)`, `:350`) in add-funnel
            // order: a taunt refresh fades (temp cleared)
            // above and early-outs here on the
            // still-taunter melee (`Unit.cpp:7556-59`) —
            // net temp zero, never a second raise.
            let new = self
                .unit_base(victim)
                .and_then(|unit| unit.auras.get(index).cloned());
            let Some(new) = new else {
                return;
            };
            let dmg_fit = self.dmg_aura_fit(victim, &new);
            self.reapply_holder_effects(victim, &new, suppressed, index);
            #[allow(clippy::cast_precision_loss)]
            let new_threat: Vec<f32> = new
                .effects
                .iter()
                .flatten()
                .filter(|e| e.aura_type == aura_type::MOD_TOTAL_THREAT)
                .map(|e| e.amount as f32)
                .collect();
            for amount in new_threat {
                self.total_threat_aura_fanout(victim, caster, amount, true);
            }
            let new_taunts = new
                .effects
                .iter()
                .flatten()
                .filter(|e| e.aura_type == aura_type::MOD_TAUNT)
                .count();
            for _ in 0..new_taunts {
                self.taunt_aura_apply(victim, caster);
            }
            // Funnel tail on the fresh holder (same gates
            // as the add/remove funnels). No health/power
            // rescale across the swap (C++ `lockStats`,
            // `:340-341` + `:353-357`: a stat refresh never
            // resets then re-increases vitals).
            let has_ap = Self::holder_has_ap_mod(&new);
            let has_disarm = new
                .effects
                .iter()
                .flatten()
                .any(|e| e.aura_type == aura_type::MOD_DISARM);
            let has_dmg = Self::holder_has_dmg_mod(&new);
            let has_soc = dmg_fit.soc
                && new
                    .effects
                    .iter()
                    .flatten()
                    .any(|e| e.aura_type == aura_type::MOD_ATTACKSPEED);
            let has_stat = Self::holder_has_stat_mod(&new);
            let has_health_energy = Self::holder_has_health_energy_mod(&new);
            let has_pct = Self::holder_has_pct_mod(&new);
            let has_pred = self.predatory_strikes_amount(&new).is_some();
            let has_armor = Self::holder_has_resist_armor_mod(&new);
            self.refresh_disarm_flag(victim);
            if has_stat || has_health_energy || has_pct || has_pred || has_armor {
                self.refresh_derived_stats(victim);
            }
            if has_disarm {
                self.recompute_damage_aura_totals(victim);
            }
            if has_ap || has_disarm || has_dmg || has_soc {
                self.refresh_weapon_damage_fields(victim);
            }
            self.send_aura_duration(victim, slot, duration);
            // Refresh resets the holder clock: the recipient's VS
            // countdown restarts from full (design §7.4 cadence).
            self.vs_dirty.insert(victim);
            self.refresh_display(victim);
            self.refresh_immune_state(victim);
            self.refresh_attack_speed(victim);
            self.refresh_skill_bonuses(victim);
            self.refresh_speed(victim);
            self.refresh_cc_flags(victim);
            self.refresh_ghost_flag(victim);
            // Sting refresh re-fires the Scorpid branch (C++
            // unapply + reapply, `:344-350`): the re-cast
            // strips 19486 and re-casts it at full
            // duration, reading the FRESH strength amount
            // written above.
            let sting_refreshed = spell.spell_family_flags & SCORPID_STING_FAMILY_MASK != 0
                && self.unit_base(victim).is_some_and(|unit| {
                    unit.auras.iter().any(|holder| {
                        holder.spell_id == spell.id
                            && holder.caster == caster
                            && holder.effects.iter().flatten().any(|eff| {
                                eff.aura_type == aura_type::MOD_STAT
                                    && eff.misc_value == STAT_STRENGTH_I32
                            })
                    })
                });
            if sting_refreshed {
                self.remove_auras_due_to_spell(victim, SCORPID_STING_STAMINA_SPELL);
                self.scorpid_sting_trigger(victim, caster, spell);
            }
            return;
        }

        // Same-chain strongest-aura replacement: a held
        // higher rank blocks the apply; held lower ranks
        // are removed first.
        let (higher_held, lower_ids) = self.chain_rank_compare(victim, spell);
        if higher_held {
            return;
        }
        for id in lower_ids {
            self.remove_auras_due_to_spell(victim, id);
        }

        // Same-family exclusivity (seal swapping, rank and
        // strength replacement): a held aura blocking the
        // apply aborts it; displaced holders were removed
        // above.
        if !self.exclusivity_allows(victim, caster, spell) {
            return;
        }

        let positive = spell.is_positive_spell();
        let cancelable = positive && spell.attributes & ATTR_NO_AURA_CANCEL == 0;
        let caster_level = self.unit_level(caster);
        let mut holder = AuraHolder::new(
            spell.id,
            caster,
            caster_level,
            duration,
            positive,
            cancelable,
        );
        // Limit-score inputs (C++ `m_spellTriggered` /
        // `m_castItemGuid`, `Spell.cpp:1848` /
        // `SpellAuras.cpp:6501`).
        holder.triggered = triggered;
        holder.from_item = from_item;
        // Holder proc charges through the charges
        // spellmod (`SpellAuras.cpp:6548`; no drop at
        // aura-apply time — `DropModCharge` returns
        // early on a null spell).
        #[allow(
            clippy::cast_possible_wrap,
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss
        )]
        {
            holder.proc_charges = self.apply_spell_mod(
                caster,
                spell,
                spellmod::CHARGES,
                spell.proc_charges as f32,
                false,
                None,
            ) as i32;
        }
        // Fresh amounts for all three effects (the shared
        // helper also feeds the refresh recompute above,
        // so RNG draw order matches slot order here).
        let fresh_amounts = self.fresh_aura_amounts(
            spell,
            caster,
            victim,
            caster_level,
            bp,
            applied_mods,
            effect_resisted,
        );
        for i in 0..3 {
            let eff = spell.effects[i];
            // Buildability rides the helper (`None` where
            // no aura builds); periods below still read
            // `eff` directly.
            let Some(amount) = fresh_amounts[i] else {
                continue;
            };
            // spell_haunting_spirits AuraScript
            // OnBeforeApply: SetPeriodicTimer(5s)
            // (sets isPeriodic + period + timer).
            let haunt = spell.id == 7057 && i == 0;
            // Food (`HandleModRegen`,
            // `SpellAuras.cpp:4680-4687`): periodic with an
            // amplitude-derived period, 0 defaulted to 5000
            // below. C++ `CalculatePeriodic` returns early
            // for types outside its list
            // (`SpellAuras.cpp:7886-7909`), so the
            // ACTIVATION_TIME spellmod never touches
            // MOD_REGEN — the default arm bypasses it.
            let mod_regen = eff.apply_aura_name == aura_type::MOD_REGEN;
            let periodic = haunt
                || mod_regen
                || matches!(
                    eff.apply_aura_name,
                    aura_type::PERIODIC_DAMAGE
                        | aura_type::PERIODIC_HEAL
                        | aura_type::PERIODIC_ENERGIZE
                        | aura_type::PERIODIC_TRIGGER_SPELL
                        | aura_type::PERIODIC_DAMAGE_PERCENT
                        | aura_type::PERIODIC_LEECH
                        | aura_type::OBS_MOD_HEALTH
                        | aura_type::OBS_MOD_MANA
                        | aura_type::PERIODIC_HEALTH_FUNNEL
                        | aura_type::PERIODIC_MANA_LEECH
                        | aura_type::POWER_BURN_MANA
                );
            // Periodic interval through the activation-time
            // spellmod (`SpellAuras.cpp:7913`; no drop —
            // same null-spell rule as charges above).
            let period_ms = if haunt {
                5000
            } else if mod_regen {
                if eff.amplitude == 0 {
                    5000
                } else {
                    eff.amplitude
                }
            } else if periodic {
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                {
                    self.apply_spell_mod(
                        caster,
                        spell,
                        spellmod::ACTIVATION_TIME,
                        eff.amplitude as f32,
                        false,
                        None,
                    ) as u32
                }
            } else {
                0
            };
            #[allow(clippy::cast_possible_wrap)]
            let timer = period_ms as i32;
            // Add-modifier charge seeding: proc charges,
            // infinite when the source stacks, custom 1
            // for Shadow Trance / Netherwind Focus.
            let mod_charges = if matches!(
                eff.apply_aura_name,
                aura_type::ADD_FLAT_MODIFIER | aura_type::ADD_PCT_MODIFIER
            ) {
                if matches!(spell.id, 17941 | 22008) {
                    1
                } else if spell.stack_amount > 1 {
                    0
                } else {
                    #[allow(clippy::cast_possible_wrap)]
                    {
                        spell.proc_charges as i32
                    }
                }
            } else {
                0
            };
            holder.effects[i] = Some(AuraEffectState {
                aura_type: eff.apply_aura_name,
                amount,
                base_points: amount,
                period_ms,
                periodic_timer: timer,
                periodic_ticks: 0,
                misc_value: eff.misc_value,
                mod_charges,
            });
        }
        if holder.effects.iter().all(Option::is_none) {
            return;
        }
        // Five-fat-finger exploding-heart on-aura-init:
        // snapshots the victim's position at aura
        // construction. Holder-level once per application
        // is equivalent (per-effect auras share the
        // holder).
        if spell.script_name == "spell_five_fat_finger_exploding_heart_technique" {
            self.five_fat_finger_exploding_heart_technique_on_aura_init(victim, &mut holder);
        }
        let applied_types: Vec<u32> = holder
            .effects
            .iter()
            .flatten()
            .map(|e| e.aura_type)
            .collect();
        self.add_aura_holder(victim, holder);
        // Improved Scorpid Sting trigger (the C++ cast
        // fires during apply, `SpellAuras.cpp:4548`).
        self.scorpid_sting_trigger(victim, caster, spell);
        self.apply_immunity_purges(victim, spell);
        if victim.is_creature() {
            for aura_type_id in applied_types {
                self.eventai_on_hit_by_aura(victim, aura_type_id, caster);
                if !self.creatures.contains_key(&victim) {
                    break;
                }
            }
        }
    }

    /// Login: apply the deferred `character_aura` rows
    /// (amounts/durations from the saved row, effects
    /// restricted to the subset's aura types by
    /// construction of the tick loop).
    pub fn apply_saved_auras(&mut self, player_guid: ObjectGuid) {
        let rows = self
            .players
            .get(&player_guid)
            .map_or_else(Vec::new, |e| e.player.deferred.auras.clone());
        for row in rows {
            let Some(spell) = self.stores.spells.get(row.spell).cloned() else {
                continue;
            };
            let caster = ObjectGuid::from_raw(row.caster_guid);
            let positive = spell.is_positive_spell();
            let cancelable = positive && spell.attributes & ATTR_NO_AURA_CANCEL == 0;
            let caster_level = if caster == player_guid {
                self.unit_level(player_guid)
            } else {
                0
            };
            let mut holder = AuraHolder::new(
                row.spell,
                caster,
                caster_level,
                row.duration,
                positive,
                cancelable,
            );
            // The save row restores the cast-item guid
            // (C++ `SetLoadedState`, `SpellAuras.h:229`);
            // triggered-ness is never persisted (C++
            // `m_spellTriggered` defaults false at load).
            holder.from_item = row.item_guid != 0;
            holder.max_duration_ms = row.max_duration;
            #[allow(clippy::cast_possible_truncation)]
            {
                holder.stack = row.stacks.max(1) as u32;
            }
            // Saved charges are written 0 today; reseed
            // like a fresh application (see mod charges).
            #[allow(clippy::cast_possible_wrap)]
            {
                holder.proc_charges = spell.proc_charges as i32;
            }
            for i in 0..3 {
                if row.effect_index_mask & (1u8 << i) == 0 {
                    continue;
                }
                let eff = spell.effects[i];
                #[allow(clippy::cast_possible_truncation)]
                let amount = row.base_points[i] as i32;
                let mut period_ms = if row.periodic_time[i] > 0 {
                    #[allow(clippy::cast_possible_truncation)]
                    {
                        row.periodic_time[i] as u32
                    }
                } else {
                    0
                };
                // Food reload re-applies the 0 -> 5000
                // default: C++ `LoadAura` restores the saved
                // period (`SetLoadedState`) and
                // `AddSpellAuraHolder` then runs the handler
                // (`ApplyAuraModifiers`), so a pre-fix save
                // carrying 0 still lands at 5000
                // (`Player.cpp:15246-15300`,
                // `SpellAuras.cpp:4680-4687`).
                if eff.apply_aura_name == aura_type::MOD_REGEN && period_ms == 0 {
                    period_ms = 5000;
                }
                // Saved rows carry no live mod charges
                // (save writes 0); a surviving modifier
                // aura therefore reseeds like a fresh
                // application.
                let mod_charges = if matches!(
                    eff.apply_aura_name,
                    aura_type::ADD_FLAT_MODIFIER | aura_type::ADD_PCT_MODIFIER
                ) {
                    if matches!(spell.id, 17941 | 22008) {
                        1
                    } else if spell.stack_amount > 1 {
                        0
                    } else {
                        #[allow(clippy::cast_possible_wrap)]
                        {
                            spell.proc_charges as i32
                        }
                    }
                } else {
                    0
                };
                holder.effects[i] = Some(AuraEffectState {
                    aura_type: eff.apply_aura_name,
                    amount,
                    base_points: amount,
                    period_ms,
                    #[allow(clippy::cast_possible_wrap)]
                    periodic_timer: period_ms as i32,
                    periodic_ticks: 0,
                    misc_value: eff.misc_value,
                    mod_charges,
                });
            }
            if holder.effects.iter().all(Option::is_none) {
                continue;
            }
            self.add_aura_holder(player_guid, holder);
        }
    }

    /// Holder durations + periodic ticks.
    pub(crate) fn update_auras(&mut self, diff_ms: u32) {
        let targets: Vec<ObjectGuid> = self
            .players
            .keys()
            .chain(self.creatures.keys())
            .copied()
            .collect();
        // Persistent-area-aura update pre-pass: a
        // holder sourced from a dynamic object is
        // orphaned when the object is gone or the
        // target left its radius; a persistent holder
        // without a dynobject (reloaded from DB)
        // orphans itself immediately. Orphaned holders
        // lose only their persistent-area effects
        // (narrow removal, C++
        // `PersistentAreaAura::Update`,
        // `SpellAuras.cpp:879`); siblings survive.
        let mut orphaned: Vec<(ObjectGuid, usize)> = Vec::new();
        for target in &targets {
            let holders = self.aura_holders(*target);
            for (index, holder) in holders.iter().enumerate() {
                let is_persistent = holder.dynobj != ObjectGuid::EMPTY
                    || self.stores.spells.get(holder.spell_id).is_some_and(|s| {
                        s.effects
                            .iter()
                            .any(|e| e.effect == effect::PERSISTENT_AREA_AURA)
                    });
                if !is_persistent {
                    continue;
                }
                let remove = if holder.dynobj == ObjectGuid::EMPTY {
                    true
                } else if let Some(dynobj) = self.dynobjects.get(&holder.dynobj) {
                    self.unit_position(*target).is_none_or(|pos| {
                        crate::visibility::dist2d(pos, dynobj.world.position()) > dynobj.radius
                    })
                } else {
                    true
                };
                if remove {
                    orphaned.push((*target, index));
                }
            }
        }
        orphaned.sort_by_key(|&(_, index)| std::cmp::Reverse(index));
        for (target, index) in orphaned {
            self.remove_orphaned_persistent_holder(target, index);
        }
        let mut ticks: Vec<PeriodicTick> = Vec::new();
        let mut expired: Vec<(ObjectGuid, usize)> = Vec::new();
        for target in &targets {
            let Some(unit) = self.unit_base_mut(*target) else {
                continue;
            };
            // Corpse ticks (C++ `Aura::Update`, which carries no
            // alive gate; JEF-499b): a dead holder still advances
            // its periodic timers and reports ticks. Duration
            // countdown, expiry, and the zero sweep below stay
            // frozen on the corpse (kept EXC-TMR-24 remainder).
            let alive = unit.is_alive();
            for (index, holder) in unit.auras.iter_mut().enumerate() {
                for (eff_index, eff) in holder.effects.iter_mut().enumerate() {
                    let Some(state) = eff else { continue };
                    if !state.is_periodic() {
                        continue;
                    }
                    state.periodic_timer -= i32::try_from(diff_ms).unwrap_or(i32::MAX);
                    if state.periodic_timer <= 0 {
                        #[allow(clippy::cast_possible_wrap)]
                        let period = state.period_ms as i32;
                        if state.periodic_timer < -period {
                            state.periodic_timer = 0;
                        } else {
                            state.periodic_timer += period;
                        }
                        state.periodic_ticks += 1;
                        #[allow(clippy::cast_possible_truncation)]
                        let effect_idx = eff_index as u32;
                        ticks.push(PeriodicTick {
                            target: *target,
                            caster: holder.caster,
                            spell_id: holder.spell_id,
                            aura_type: state.aura_type,
                            amount: state.amount,
                            effect_index: effect_idx,
                            misc_value: state.misc_value,
                        });
                    }
                }
                if alive && holder.duration_ms > 0 {
                    holder.duration_ms -= i32::try_from(diff_ms).unwrap_or(i32::MAX);
                    if holder.duration_ms <= 0 {
                        expired.push((*target, index));
                    }
                }
            }
        }
        self.sweep_zero_duration_holders(&targets, &mut expired);
        self.process_periodic_ticks(ticks);
        // Remove expired holders back-to-front per unit.
        expired.sort_by_key(|&(_, index)| std::cmp::Reverse(index));
        for (target, index) in expired {
            self.remove_aura_at_mode(target, index, AuraRemoveMode::Expire);
        }
    }

    /// Zero-duration sweep (C++ `Unit::_UpdateSpells` expired
    /// pass, `Objects/Unit.cpp:2929-2932`): a non-permanent
    /// holder sitting at duration 0 is swept on its next update
    /// even though no decrement ran for it. Post-548b the apply
    /// path never constructs a 0-holder (0-row and sub-200 clamp
    /// to 300/300), so live 0-holders arrive only via diminish.
    /// Permanence reuses the apply gate (max -1 or
    /// passive-visual); unknown spells fail open (kept) so
    /// direct-install fixtures without a store row survive.
    /// Dead units stay frozen (EXC-TMR-24). Holders the decrement
    /// arm already expired are skipped (pushing them again would
    /// remove their neighbour twice).
    fn sweep_zero_duration_holders(
        &mut self,
        targets: &[ObjectGuid],
        expired: &mut Vec<(ObjectGuid, usize)>,
    ) {
        for target in targets {
            let Some(unit) = self.unit_base(*target) else {
                continue;
            };
            if !unit.is_alive() {
                continue;
            }
            for (index, holder) in unit.auras.iter().enumerate() {
                if holder.duration_ms != 0 {
                    continue;
                }
                if expired.contains(&(*target, index)) {
                    continue;
                }
                let permanent = match self.stores.spells.get(holder.spell_id) {
                    None => true,
                    Some(spell) => {
                        spell.max_duration_ms(&self.stores.spells.tables) == -1
                            || (Self::aura_holder_is_passive(spell)
                                && (spell.duration_index == 0 || spell.spell_visual == 0))
                    }
                };
                if !permanent {
                    expired.push((*target, index));
                }
            }
        }
    }

    #[allow(clippy::too_many_lines)] // one periodic-tick drain path
    fn process_periodic_ticks(&mut self, ticks: Vec<PeriodicTick>) {
        for tick in ticks {
            match tick.aura_type {
                // Trigger-spell generic arm: cast the
                // effect's trigger spell at the aura target
                // (wearer casts with the wearer-casts-proc-
                // trigger flag), except for channeled spells,
                // whose aura rides the channel caster while
                // the ticks belong to the channel target
                // (C++ `Aura::TriggerSpell` channeled arms).
                // Per-spell trigger customs are not
                // implemented.
                aura_type::PERIODIC_TRIGGER_SPELL => {
                    let Some(spell) = self.stores.spells.get(tick.spell_id).cloned() else {
                        continue;
                    };
                    #[allow(clippy::cast_possible_truncation)]
                    let raw_trigger = spell.effects[tick.effect_index as usize].trigger_spell;
                    if !self.unit_is_alive(tick.target) {
                        continue;
                    }
                    let caster = if spell.attributes & 0x0000_0800 != 0 {
                        tick.target
                    } else {
                        tick.caster
                    };
                    if !self.unit_is_alive(caster) {
                        continue;
                    }
                    // Channeled-trigger routing (JEF-258):
                    // an aura on the channel caster (Arcane
                    // Missiles shape) fires at the recorded
                    // channel target. Without this the
                    // trigger lands on the mage and fails the
                    // hostile gate, so the channel deals zero
                    // damage. A cleared object (channel over)
                    // falls back to the holder.
                    #[allow(clippy::cast_possible_truncation)]
                    let effect_index = tick.effect_index as usize;
                    let trigger_target = if spell.is_channeled()
                        && spell.effects[effect_index].effect != effect::PERSISTENT_AREA_AURA
                        && tick.target == tick.caster
                    {
                        self.channel_object(tick.caster).unwrap_or(tick.target)
                    } else {
                        tick.target
                    };
                    // Script on-periodic-trigger may cast a
                    // custom spell and suppress (None) or
                    // replace the default trigger cast.
                    let mut trigger = (raw_trigger != 0).then_some(raw_trigger);
                    self.aura_script_on_periodic_trigger(&tick, &spell, caster, &mut trigger);
                    let Some(trigger_id) = trigger else {
                        // Trigger-spell tail: no triggered spell
                        // and no script (empty `script_name`
                        // proxy) -> creature dummy script on the
                        // wearer. Logs an error elsewhere when
                        // unhandled; silent here.
                        if spell.script_name.is_empty() && tick.target.is_creature() {
                            self.effect_dummy_creature(
                                caster,
                                tick.spell_id,
                                tick.effect_index as usize,
                                tick.target,
                            );
                        }
                        continue;
                    };
                    self.cast_spell(
                        caster,
                        trigger_id,
                        CastTarget::Unit(trigger_target),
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
                // Health funnel ticks through the leech
                // arm (`SpellAuras.cpp:5786`); the
                // apply-time Done snapshot is already the
                // Rust periodic shape (no per-tick Done).
                aura_type::PERIODIC_DAMAGE
                | aura_type::PERIODIC_LEECH
                | aura_type::PERIODIC_HEALTH_FUNNEL => {
                    let is_leech = matches!(
                        tick.aura_type,
                        aura_type::PERIODIC_LEECH | aura_type::PERIODIC_HEALTH_FUNNEL
                    );
                    let Some(spell) = self.stores.spells.get(tick.spell_id).cloned() else {
                        continue;
                    };
                    // Caster must still exist on the map
                    // for the damage attribution.
                    if self.unit_position(tick.caster).is_none() {
                        continue;
                    }
                    #[allow(clippy::cast_possible_wrap)]
                    if self.is_immune_to_damage(tick.target, 1i32 << spell.school, Some(&spell)) {
                        self.send_spell_or_damage_immune(tick.caster, tick.target, tick.spell_id);
                        continue;
                    }
                    // GDR periodic damage on-periodic-calculate-
                    // amount: the tick amount zeroes unless the
                    // victim is still channeling the GDR channel
                    // (13278), and accumulates into the holder's
                    // script state (`dmg += amount`) either way. The
                    // arm is `Self::`-qualified (no `self`
                    // borrow) because the holder borrow below
                    // is live across the call.
                    let mut amount = tick.amount;
                    if spell.script_name == "spell_gdr_periodic" {
                        let channeling_gdr = self
                            .casts
                            .get(&tick.target)
                            .is_some_and(|c| c.channeling && c.spell_id == 13278);
                        match self.unit_base_mut(tick.target).and_then(|u| {
                            u.auras
                                .iter_mut()
                                .find(|h| h.spell_id == tick.spell_id && h.caster == tick.caster)
                        }) {
                            Some(holder) => {
                                Self::gdr_periodic_damage_on_periodic_calculate_amount(
                                    &mut holder.script_state,
                                    channeling_gdr,
                                    &mut amount,
                                );
                            }
                            None => {
                                if !channeling_gdr {
                                    amount = 0;
                                }
                            }
                        }
                    }
                    let health_before = if is_leech {
                        self.unit_value_u32(tick.target, offsets::UNIT_FIELD_HEALTH)
                    } else {
                        0
                    };
                    self.school_damage(
                        tick.caster,
                        &spell,
                        tick.target,
                        amount,
                        tick.effect_index,
                        Some(tick.spell_id),
                        None,
                        Some(&ProcRaiseCtx {
                            attacker_flags: proc_flag::DEAL_HARMFUL_PERIODIC,
                            victim_flags: proc_flag::TAKE_HARMFUL_PERIODIC,
                            can_trigger: true,
                            triggered_by_aura: false,
                            att_type: 0,
                            applied_mods: Vec::new(),
                        }),
                    );
                    if is_leech {
                        // Heal the caster for damage
                        // actually dealt (health delta =
                        // deal-damage result in this
                        // sequential tick) × multiple value.
                        let dealt = health_before.saturating_sub(
                            self.unit_value_u32(tick.target, offsets::UNIT_FIELD_HEALTH),
                        );
                        if dealt > 0 {
                            let mut multiplier =
                                spell.effects[tick.effect_index as usize].multiple_value;
                            if multiplier <= 0.0 {
                                multiplier = 1.0;
                            }
                            multiplier = self.apply_spell_mod(
                                tick.caster,
                                &spell,
                                spellmod::MULTIPLE_VALUE,
                                multiplier,
                                false,
                                None,
                            );
                            #[allow(
                                clippy::cast_precision_loss,
                                clippy::cast_possible_truncation,
                                clippy::cast_sign_loss
                            )]
                            let heal = (dealt as f32 * multiplier) as u32;
                            if heal > 0 {
                                // Leech-tick assist runs on the
                                // caster's own haters
                                // (`SpellAuras.cpp:5870`).
                                let current =
                                    self.unit_value_u32(tick.caster, offsets::UNIT_FIELD_HEALTH);
                                let max =
                                    self.unit_value_u32(tick.caster, offsets::UNIT_FIELD_MAXHEALTH);
                                let gain = heal.min(max.saturating_sub(current));
                                self.heal_unit(tick.caster, heal);
                                if gain > 0 {
                                    #[allow(clippy::cast_precision_loss)]
                                    self.periodic_tick_threat_assist(
                                        tick.caster,
                                        tick.caster,
                                        gain as f32,
                                        &spell,
                                    );
                                }
                            }
                        }
                    }
                }
                // Obs-mod health shares the heal tick arm
                // (`SpellAuras.cpp:5873`): percent-of-max
                // instead of the flat amount, then the
                // same Taken/threat shape. A dead caster
                // ends a SpellVisual 163 stream before
                // immunity and healing
                // (`SpellAuras.cpp:5891`); the 163 tail
                // charges the per-second cost
                // (`SpellAuras.cpp:5944-5968`), except
                // the warlock health-funnel mask whose
                // cost rides the channel itself.
                aura_type::PERIODIC_HEAL | aura_type::OBS_MOD_HEALTH => {
                    const VISUAL_CHANNELED_HEAL: u32 = 163;
                    const FAMILY_WARLOCK: u32 = 5;
                    const CF_WARLOCK_HEALTH_FUNNEL: u64 = 0x0100_0000;
                    if tick.target != tick.caster
                        && self
                            .stores
                            .spells
                            .get(tick.spell_id)
                            .is_some_and(|s| s.spell_visual == VISUAL_CHANNELED_HEAL)
                        && !self.unit_is_alive(tick.caster)
                    {
                        continue;
                    }
                    if tick.amount > 0 {
                        // Done snapshotted at apply;
                        // taken-bonus per tick, then ditheru.
                        #[allow(clippy::cast_precision_loss, clippy::cast_sign_loss)]
                        let base = if tick.aura_type == aura_type::OBS_MOD_HEALTH {
                            let max =
                                self.unit_value_u32(tick.target, offsets::UNIT_FIELD_MAXHEALTH);
                            (u64::from(max) * tick.amount as u64 / 100) as f32
                        } else {
                            tick.amount as f32
                        };
                        #[allow(clippy::cast_precision_loss)]
                        let amount = match self.stores.spells.get(tick.spell_id).cloned() {
                            Some(spell)
                                if self.is_immune_to_school(
                                    tick.target,
                                    &spell,
                                    tick.effect_index as usize,
                                ) =>
                            {
                                self.send_spell_or_damage_immune(
                                    tick.caster,
                                    tick.target,
                                    tick.spell_id,
                                );
                                0.0
                            }
                            Some(spell) => {
                                let stack = self
                                    .aura_holders(tick.target)
                                    .into_iter()
                                    .find(|h| {
                                        h.spell_id == tick.spell_id && h.caster == tick.caster
                                    })
                                    .map_or(1, |h| h.stack);
                                self.spell_healing_bonus_taken(
                                    tick.target,
                                    &spell,
                                    tick.effect_index as usize,
                                    base,
                                    true,
                                    stack,
                                    None,
                                )
                            }
                            None => base,
                        };
                        if amount > 0.0 {
                            let amount = mangos_spells::ditheru(amount, self.spell_rng());
                            // Actual gain (overheal excluded)
                            // drives the tick assist below.
                            let current =
                                self.unit_value_u32(tick.target, offsets::UNIT_FIELD_HEALTH);
                            let max =
                                self.unit_value_u32(tick.target, offsets::UNIT_FIELD_MAXHEALTH);
                            let gain = amount.min(max.saturating_sub(current));
                            self.heal_unit(tick.target, amount);
                            let spell = self.stores.spells.get(tick.spell_id).cloned();
                            if let Some(spell) = spell.clone()
                                && gain > 0
                            {
                                #[allow(clippy::cast_precision_loss)]
                                self.periodic_tick_threat_assist(
                                    tick.caster,
                                    tick.target,
                                    gain as f32,
                                    &spell,
                                );
                            }
                            // Channeled-heal caster cost
                            // (`SpellAuras.cpp:5944-5968`):
                            // a caster who cannot pay the
                            // per-second cost (players)
                            // loses the aura and finishes
                            // current spells; otherwise the
                            // caster takes the gain.
                            if let Some(spell) = spell
                                && tick.target != tick.caster
                                && spell.spell_visual == VISUAL_CHANNELED_HEAL
                                && !(spell.spell_family_name == FAMILY_WARLOCK
                                    && spell.spell_family_flags & CF_WARLOCK_HEALTH_FUNNEL != 0)
                            {
                                let cost = spell.mana_per_second;
                                let caster_hp =
                                    self.unit_value_u32(tick.caster, offsets::UNIT_FIELD_HEALTH);
                                if caster_hp <= cost && tick.caster.is_player() {
                                    self.remove_auras_due_to_spell(tick.target, tick.spell_id);
                                    self.cancel_cast(tick.caster, true);
                                } else {
                                    self.deal_damage(tick.caster, tick.caster, gain, true);
                                }
                            }
                        }
                    }
                }
                // Periodic-energize: gain capped at max
                // power, with the non-mana 0.5x threat
                // assist (`SpellAuras.cpp:6109`; mana
                // ticks never assist, 1.9 rule). Obs-mod
                // mana shares the shape with a
                // percent-of-max-mana amount and DOES
                // assist (`SpellAuras.cpp:6130`). The
                // periodic aura log packet rides a later
                // deferral.
                aura_type::PERIODIC_ENERGIZE | aura_type::OBS_MOD_MANA => {
                    if tick.amount <= 0 {
                        continue;
                    }
                    let is_obs_mana = tick.aura_type == aura_type::OBS_MOD_MANA;
                    let Ok(power_type) = u32::try_from(tick.misc_value) else {
                        continue;
                    };
                    if power_type >= 5 && !is_obs_mana {
                        continue;
                    }
                    // Obs-mod mana always restores mana,
                    // ignoring the misc power.
                    let power_type = if is_obs_mana { power::MANA } else { power_type };
                    let max_power = self.unit_max_power(tick.target, power_type);
                    if max_power == 0 {
                        continue;
                    }
                    #[allow(clippy::cast_precision_loss, clippy::cast_sign_loss)]
                    let flat = if is_obs_mana {
                        // Stochastic rounding
                        // (`SpellAuras.cpp:6140`).
                        mangos_spells::ditheru(
                            max_power as f32 * tick.amount as f32 / 100.0,
                            self.spell_rng(),
                        )
                    } else {
                        tick.amount as u32
                    };
                    let current = self.unit_power(tick.target, power_type);
                    let gain = flat.min(max_power - current);
                    if gain > 0 {
                        self.unit_set_power(tick.target, power_type, current + gain);
                        // Mana (and happiness) ticks never
                        // assist — except obs-mod mana.
                        if (is_obs_mana || (power_type != power::MANA && power_type != power::MAX))
                            && let Some(spell) = self.stores.spells.get(tick.spell_id).cloned()
                        {
                            #[allow(clippy::cast_precision_loss)]
                            self.periodic_tick_threat_assist(
                                tick.caster,
                                tick.target,
                                gain as f32,
                                &spell,
                            );
                        }
                    }
                }
                aura_type::PERIODIC_DAMAGE_PERCENT => {
                    let max_health =
                        self.unit_value_u32(tick.target, offsets::UNIT_FIELD_MAXHEALTH);
                    #[allow(clippy::cast_possible_truncation)]
                    let amount =
                        (u64::from(max_health) * tick.amount.unsigned_abs() as u64 / 100) as i32;
                    let Some(spell) = self.stores.spells.get(tick.spell_id).cloned() else {
                        continue;
                    };
                    if self.unit_position(tick.caster).is_none() {
                        continue;
                    }
                    self.school_damage(
                        tick.caster,
                        &spell,
                        tick.target,
                        amount,
                        tick.effect_index,
                        Some(tick.spell_id),
                        None,
                        Some(&ProcRaiseCtx {
                            attacker_flags: proc_flag::DEAL_HARMFUL_PERIODIC,
                            victim_flags: proc_flag::TAKE_HARMFUL_PERIODIC,
                            can_trigger: true,
                            triggered_by_aura: false,
                            att_type: 0,
                            applied_mods: Vec::new(),
                        }),
                    );
                }
                // Periodic mana leech
                // (`SpellAuras.cpp:5960`): drain the
                // victim's power capped at current (the
                // power type must still match — the
                // shapeshift rule), gain the drained
                // amount times the modded multiple value
                // (0 reads as 1), threat-rated at half on
                // the victim's own list. Mark of Kazzak
                // (21056) explodes when the victim hits
                // zero power; Improved Drain Mana auras
                // (17864/18393) pay bonus damage ticks;
                // damage-cancel auras fall off the victim.
                // The persistent-area hit roll shares the
                // leech seam (unmodeled there too).
                aura_type::PERIODIC_MANA_LEECH => {
                    const MARK_OF_KAZZAK: u32 = 21056;
                    const KAZZAK_BLAST: u32 = 21058;
                    let Some(spell) = self.stores.spells.get(tick.spell_id).cloned() else {
                        continue;
                    };
                    let Ok(power) = u32::try_from(tick.misc_value) else {
                        continue;
                    };
                    if power >= 5 {
                        continue;
                    }
                    if !self.unit_is_alive(tick.caster) {
                        continue;
                    }
                    if u32::from(self.unit_power_type(tick.target)) != power {
                        continue;
                    }
                    if tick.amount <= 0 {
                        continue;
                    }
                    #[allow(clippy::cast_sign_loss)]
                    let drain = self.unit_power(tick.target, power).min(tick.amount as u32);
                    if drain == 0 {
                        continue;
                    }
                    let current = self.unit_power(tick.target, power);
                    self.unit_set_power(tick.target, power, current - drain);
                    let caster_max = self.unit_max_power(tick.caster, power);
                    if caster_max > 0 {
                        #[allow(clippy::cast_possible_truncation)]
                        let mut multiplier =
                            spell.effects[tick.effect_index as usize].multiple_value;
                        if multiplier <= 0.0 {
                            multiplier = 1.0;
                        }
                        multiplier = self.apply_spell_mod(
                            tick.caster,
                            &spell,
                            spellmod::MULTIPLE_VALUE,
                            multiplier,
                            false,
                            None,
                        );
                        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                        let gain = (drain as f32 * multiplier) as u32;
                        if gain > 0 {
                            let caster_current = self.unit_power(tick.caster, power);
                            let capped = caster_current.saturating_add(gain).min(caster_max);
                            #[allow(clippy::cast_precision_loss)]
                            let actual = capped.saturating_sub(caster_current) as f32;
                            self.unit_set_power(tick.caster, power, capped);
                            // Half-threat on the victim's own
                            // list (`SpellAuras.cpp:6010`).
                            if tick.target.is_creature() && actual > 0.0 {
                                let threat = actual * 0.5 * self.spell_threat_multiplier(spell.id);
                                if threat > 0.0 {
                                    let facts = Self::threat_spell_for(&spell);
                                    self.add_threat_full(
                                        tick.target,
                                        tick.caster,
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
                    // Improved Drain Mana bonus damage
                    // (`SpellAuras.cpp:6024`): rank 2 pays
                    // 30%, else rank 1 pays 15%, through
                    // the periodic damage shape.
                    let caster_holders = self.aura_holders(tick.caster);
                    let rank2 = caster_holders.iter().any(|h| h.spell_id == 18393);
                    let rank1 = caster_holders.iter().any(|h| h.spell_id == 17864);
                    let pct = if rank2 {
                        0.3
                    } else if rank1 {
                        0.15
                    } else {
                        0.0
                    };
                    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                    let bonus = (drain as f32 * pct) as u32;
                    if bonus > 0 {
                        #[allow(clippy::cast_possible_wrap)]
                        let bonus = bonus as i32;
                        self.school_damage(
                            tick.caster,
                            &spell,
                            tick.target,
                            bonus,
                            tick.effect_index,
                            Some(tick.spell_id),
                            None,
                            Some(&ProcRaiseCtx {
                                attacker_flags: proc_flag::DEAL_HARMFUL_PERIODIC,
                                victim_flags: proc_flag::TAKE_HARMFUL_PERIODIC,
                                can_trigger: true,
                                triggered_by_aura: false,
                                att_type: 0,
                                applied_mods: Vec::new(),
                            }),
                        );
                    }
                    // Mark of Kazzak explodes at zero power
                    // (`SpellAuras.cpp:6015`): the holder
                    // fades and the blast casts triggered.
                    if self.unit_power(tick.target, power) == 0 && spell.id == MARK_OF_KAZZAK {
                        self.remove_auras_due_to_spell(tick.target, tick.spell_id);
                        self.cast_spell(
                            tick.target,
                            KAZZAK_BLAST,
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
                    self.remove_auras_with_interrupt_flags(
                        tick.target,
                        aura_interrupt_flag::DAMAGE_CANCELS,
                        0,
                    );
                }
                // Periodic power burn
                // (`SpellAuras.cpp:6153`): drain the power,
                // convert the drained amount times the
                // modded multiple value to spell damage
                // through the full bonus pipeline (same
                // shape as the immediate `POWER_BURN`
                // effect arm).
                aura_type::POWER_BURN_MANA => {
                    let Some(spell) = self.stores.spells.get(tick.spell_id).cloned() else {
                        continue;
                    };
                    let Ok(power) = u32::try_from(tick.misc_value) else {
                        continue;
                    };
                    if power >= 5 {
                        continue;
                    }
                    // The caster must exist, but need not
                    // be alive (`SpellAuras.cpp:6156`
                    // checks null only — unlike the leech
                    // arm's alive gate).
                    if self.unit_position(tick.caster).is_none() {
                        continue;
                    }
                    if u32::from(self.unit_power_type(tick.target)) != power {
                        continue;
                    }
                    if tick.amount <= 0 {
                        continue;
                    }
                    #[allow(clippy::cast_possible_wrap)]
                    if self.is_immune_to_damage(tick.target, 1i32 << spell.school, Some(&spell)) {
                        self.send_spell_or_damage_immune(tick.caster, tick.target, tick.spell_id);
                        continue;
                    }
                    // The drain dither
                    // (`SpellAuras.cpp:6169`) is identity
                    // here: tick amounts are already
                    // integers (truncated at apply).
                    #[allow(clippy::cast_sign_loss)]
                    let burn = self.unit_power(tick.target, power).min(tick.amount as u32);
                    if burn == 0 {
                        continue;
                    }
                    let current = self.unit_power(tick.target, power);
                    self.unit_set_power(tick.target, power, current - burn);
                    #[allow(clippy::cast_possible_truncation)]
                    let mut multiplier = spell.effects[tick.effect_index as usize].multiple_value;
                    if multiplier <= 0.0 {
                        multiplier = 1.0;
                    }
                    multiplier = self.apply_spell_mod(
                        tick.caster,
                        &spell,
                        spellmod::MULTIPLE_VALUE,
                        multiplier,
                        false,
                        None,
                    );
                    #[allow(
                        clippy::cast_precision_loss,
                        clippy::cast_possible_wrap,
                        clippy::cast_sign_loss
                    )]
                    let damage =
                        mangos_spells::ditheru(burn as f32 * multiplier, self.spell_rng()) as i32;
                    self.school_damage(
                        tick.caster,
                        &spell,
                        tick.target,
                        damage,
                        tick.effect_index,
                        None,
                        None,
                        Some(&ProcRaiseCtx {
                            attacker_flags: proc_flag::DEAL_HARMFUL_PERIODIC,
                            victim_flags: proc_flag::TAKE_HARMFUL_PERIODIC,
                            can_trigger: true,
                            triggered_by_aura: false,
                            att_type: 0,
                            applied_mods: Vec::new(),
                        }),
                    );
                }
                aura_type::DUMMY => {
                    self.periodic_dummy_tick(&tick);
                }
                _ => {}
            }
            // Script on-periodic-tick-end.
            self.aura_script_on_periodic_tick_end(&tick);
        }
    }

    /// Periodic-dummy-tick: script on-periodic-dummy
    /// dispatch first, then the hardcoded family
    /// switch. Only implemented arms run; the rest of
    /// the switch is recorded remainder.
    fn periodic_dummy_tick(&mut self, tick: &PeriodicTick) {
        self.aura_script_on_periodic_dummy(tick);
    }
}

/// Seal/aura exclusivity regressions: same
/// spell-specific strongest-aura replacement and seal
/// swapping, including Judgement consumption of the
/// active seal.
///
/// Stand-in ids 9401-9414 (no DB): paladin-family seals
/// with the effect-2 dummy shape, blessing ranks
/// with seeded chains, warlock-family curses (periodic
/// shape), and generic snares.
#[cfg(test)]
mod seal_exclusivity_tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use mangos_db::character_load::{CharacterLoad, CharacterRow};
    use mangos_entities::player::{MaterializeInputs, Player, RestRates};
    use mangos_guid::ObjectGuid;
    use mangos_spells::defines::{aura as aura_type, effect};
    use mangos_spells::entry::{SpellChainNode, SpellEffectData, SpellEntry};
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
    };

    use crate::WorldRng;
    use crate::map::{Map, MapConfig};
    use crate::stores::WorldStores;

    const SEAL_A: u32 = 9401;
    const SEAL_B: u32 = 9402;
    const JUDGE_CAST: u32 = 9404;
    const MIGHT_R1: u32 = 9405;
    const MIGHT_R2: u32 = 9406;
    const WISDOM: u32 = 9407;
    const AGONY_R1: u32 = 9408;
    const AGONY_R2: u32 = 9409;
    const SNARE_WEAK: u32 = 9410;
    const SNARE_STRONG: u32 = 9411;
    const JUDGE_AURA_A: u32 = 9413;
    const JUDGE_AURA_B: u32 = 9414;
    const HOT_SAME: u32 = 9415;
    const ALLOW_SAME: u32 = 9416;
    const SEPARATE_SAME: u32 = 9417;

    const FAMILY_PALADIN: u32 = 10;
    const FAMILY_WARLOCK: u32 = 5;
    const SEAL_FLAG_A: u64 = 0x200;
    const SEAL_FLAG_B: u64 = 0x0200_0000;
    const JUDGEMENT_FLAG: u64 = 0x0080_0000;
    const BLESSING_FLAG: u64 = 0x100;
    const DISPEL_CURSE: u32 = 2;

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
                name: format!("Seal{guid}"),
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

    fn aura_effect(aura: u32, base_points: i32) -> SpellEffectData {
        SpellEffectData {
            effect: effect::APPLY_AURA,
            apply_aura_name: aura,
            implicit_target_a: 1,
            base_points,
            ..Default::default()
        }
    }

    #[allow(clippy::too_many_lines)] // one stand-in spell per exclusivity shape, kept together
    fn seal_stores() -> WorldStores {
        let mut stores = WorldStores::empty();
        // Seal stand-ins: the seal shape (family 10
        // + seal flag, dummy at effect 2 whose base points
        // name the judgement spell).
        for (id, flag, judgement) in [
            (SEAL_A, SEAL_FLAG_A, JUDGE_AURA_A),
            (SEAL_B, SEAL_FLAG_B, JUDGE_AURA_B),
        ] {
            // Stand-in judgement ids fit `i32`
            // (simple-value calc is signed).
            #[allow(clippy::cast_possible_wrap)]
            let judgement_points = judgement as i32;
            stores.spells.spells.insert(
                id,
                SpellEntry {
                    id,
                    spell_family_name: FAMILY_PALADIN,
                    spell_family_flags: flag,
                    base_level: 1,
                    effects: [
                        aura_effect(aura_type::MOD_STAT, 5),
                        SpellEffectData::default(),
                        SpellEffectData {
                            effect: effect::APPLY_AURA,
                            apply_aura_name: aura_type::DUMMY,
                            implicit_target_a: 1,
                            base_points: judgement_points,
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
            );
        }
        // Judgement auras (family 10 + a judgement-mask
        // bit, so they classify `Judgement`) + the
        // judgement cast stand-in (family 10 + flag bit
        // 23 routes the script arm; the cast spell itself
        // is script-shaped).
        for (id, points) in [(JUDGE_AURA_A, -5), (JUDGE_AURA_B, -8)] {
            stores.spells.spells.insert(
                id,
                SpellEntry {
                    id,
                    spell_family_name: FAMILY_PALADIN,
                    spell_family_flags: 0x400,
                    base_level: 1,
                    effects: [
                        SpellEffectData {
                            effect: effect::APPLY_AURA,
                            apply_aura_name: aura_type::MOD_STAT,
                            implicit_target_a: 25,
                            base_points: points,
                            ..Default::default()
                        },
                        SpellEffectData::default(),
                        SpellEffectData::default(),
                    ],
                    ..Default::default()
                },
            );
        }
        stores.spells.spells.insert(
            JUDGE_CAST,
            SpellEntry {
                id: JUDGE_CAST,
                spell_family_name: FAMILY_PALADIN,
                spell_family_flags: JUDGEMENT_FLAG,
                base_level: 1,
                effects: [
                    SpellEffectData {
                        effect: effect::SCRIPT_EFFECT,
                        implicit_target_a: 25,
                        ..Default::default()
                    },
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
        // Blessing ranks share one chain; Wisdom is a
        // blessing of another chain.
        for (id, points) in [(MIGHT_R1, 10), (MIGHT_R2, 20)] {
            stores.spells.spells.insert(
                id,
                SpellEntry {
                    id,
                    spell_family_name: FAMILY_PALADIN,
                    spell_family_flags: BLESSING_FLAG,
                    base_level: 1,
                    effects: [
                        aura_effect(aura_type::MOD_STAT, points),
                        SpellEffectData::default(),
                        SpellEffectData::default(),
                    ],
                    ..Default::default()
                },
            );
        }
        stores.spells.spell_chains.insert(
            MIGHT_R1,
            SpellChainNode {
                prev: 0,
                first: MIGHT_R1,
                rank: 1,
                req: 0,
            },
        );
        stores.spells.spell_chains.insert(
            MIGHT_R2,
            SpellChainNode {
                prev: MIGHT_R1,
                first: MIGHT_R1,
                rank: 2,
                req: 0,
            },
        );
        stores.spells.spells.insert(
            WISDOM,
            SpellEntry {
                id: WISDOM,
                spell_family_name: FAMILY_PALADIN,
                spell_family_flags: BLESSING_FLAG,
                base_level: 1,
                effects: [
                    aura_effect(aura_type::MOD_STAT, 15),
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
        // Curse ranks share one chain (periodic shape, so
        // the buff-only rank subset never fires).
        for (id, points) in [(AGONY_R1, 5), (AGONY_R2, 10)] {
            stores.spells.spells.insert(
                id,
                SpellEntry {
                    id,
                    spell_family_name: FAMILY_WARLOCK,
                    dispel: DISPEL_CURSE,
                    base_level: 1,
                    effects: [
                        SpellEffectData {
                            effect: effect::APPLY_AURA,
                            apply_aura_name: aura_type::PERIODIC_DAMAGE,
                            implicit_target_a: 25,
                            base_points: points,
                            amplitude: 2000,
                            ..Default::default()
                        },
                        SpellEffectData::default(),
                        SpellEffectData::default(),
                    ],
                    ..Default::default()
                },
            );
        }
        stores.spells.spell_chains.insert(
            AGONY_R1,
            SpellChainNode {
                prev: 0,
                first: AGONY_R1,
                rank: 1,
                req: 0,
            },
        );
        stores.spells.spell_chains.insert(
            AGONY_R2,
            SpellChainNode {
                prev: AGONY_R1,
                first: AGONY_R1,
                rank: 2,
                req: 0,
            },
        );
        // Generic snares (single slow aura, no chain).
        for (id, points) in [(SNARE_WEAK, -10), (SNARE_STRONG, -30)] {
            stores.spells.spells.insert(
                id,
                SpellEntry {
                    id,
                    base_level: 1,
                    effects: [
                        aura_effect(aura_type::MOD_DECREASE_SPEED, points),
                        SpellEffectData::default(),
                        SpellEffectData::default(),
                    ],
                    ..Default::default()
                },
            );
        }
        // Same-spell HoT stand-in (JEF-589): plain
        // PERIODIC_HEAL, no chain rows, no custom bits.
        stores.spells.spells.insert(
            HOT_SAME,
            SpellEntry {
                id: HOT_SAME,
                base_level: 1,
                effects: [
                    aura_effect(aura_type::PERIODIC_HEAL, 10),
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
        // ALLOW vs SEPARATE stand-ins (JEF-588): same MOD_STAT
        // shape, bit-swapped custom flags. ALLOW (0x001) must
        // replace cross-caster to 1 holder (`Unit.cpp:3347`);
        // SEPARATE (0x1000) coexists to 2 (`:3382-3383`, P-AUR-2).
        stores.spells.spells.insert(
            ALLOW_SAME,
            SpellEntry {
                id: ALLOW_SAME,
                base_level: 1,
                custom: 0x001,
                effects: [
                    aura_effect(aura_type::MOD_STAT, 10),
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
        stores.spells.spells.insert(
            SEPARATE_SAME,
            SpellEntry {
                id: SEPARATE_SAME,
                base_level: 1,
                custom: 0x1000,
                effects: [
                    aura_effect(aura_type::MOD_STAT, 10),
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
        stores
    }

    fn three_player_map() -> (Map, ObjectGuid, ObjectGuid, ObjectGuid) {
        let infos = test_infos();
        let stores = Arc::new(seal_stores());
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::clone(&stores),
            WorldRng::from_seed(11),
        );
        let paladin_player = materialize(7, &infos);
        let paladin = paladin_player.unit.guid();
        let ally_player = materialize(8, &infos);
        let ally = ally_player.unit.guid();
        let victim_player = materialize(9, &infos);
        let victim = victim_player.unit.guid();
        let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
        map.add_player(paladin_player, &respawns, 1_800_000_000, 0);
        map.add_player(ally_player, &respawns, 1_800_000_000, 0);
        map.add_player(victim_player, &respawns, 1_800_000_000, 0);
        let _ = map.drain_events();
        (map, paladin, ally, victim)
    }

    fn holder_ids(map: &Map, guid: ObjectGuid) -> Vec<u32> {
        map.aura_holders(guid).iter().map(|h| h.spell_id).collect()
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

    #[test]
    fn seal_swap_replaces_existing_seal() {
        let (mut map, paladin, _, _) = three_player_map();
        apply(&mut map, paladin, SEAL_A, paladin);
        assert_eq!(holder_ids(&map, paladin), vec![SEAL_A]);
        apply(&mut map, paladin, SEAL_B, paladin);
        assert_eq!(
            holder_ids(&map, paladin),
            vec![SEAL_B],
            "a second seal must swap the first (seal is single per target)"
        );
    }

    #[test]
    fn seal_recast_refreshes_single_holder() {
        let (mut map, paladin, _, _) = three_player_map();
        apply(&mut map, paladin, SEAL_A, paladin);
        apply(&mut map, paladin, SEAL_A, paladin);
        assert_eq!(holder_ids(&map, paladin), vec![SEAL_A]);
    }

    // PARITY-PROBE JEF-539 (coordinator pre-fix red leg; fixer adopts/extends):
    // the 33rd positive buff must evict (C++ buff limit 32), not land
    // slotless at 255. Direct-holder path: gates are covered by other
    // goldens; this legs the alloc/eviction machinery.
    #[test]
    fn probe_539_full_positive_range_evicts() {
        use mangos_entities::aura::{AuraHolder, NULL_AURA_SLOT};

        let (mut map, paladin, _, _) = three_player_map();
        for i in 0..33u32 {
            map.add_aura_holder(
                paladin,
                AuraHolder::new(91000 + i, paladin, 60, 60000, true, true),
            );
        }
        let holders = map.aura_holders(paladin);
        assert_eq!(
            holders.len(),
            32,
            "33rd buff must evict one holder, got {} (overflow)",
            holders.len()
        );
        assert!(
            holders.iter().all(|h| h.slot != NULL_AURA_SLOT),
            "every held buff must own a visible slot post-eviction"
        );
    }

    // PARITY-PROBE JEF-478 (adopted): C++
    // FillRaidOrPartyTargets lists dead members (no
    // alive check, Spell.cpp:8215-8252); the fill
    // stays dead-inclusive and the execute-time
    // backstops skip the dead at arm time.
    #[test]
    fn probe_478_dead_group_member_fills() {
        use mangos_entities::unit::DeathState;

        let (mut map, paladin, ally, victim) = three_player_map();
        for member in [paladin, ally, victim] {
            map.players
                .get_mut(&member)
                .expect("group member")
                .player
                .group_id = Some(7);
        }
        map.player_mut(victim).expect("victim").unit.death_state = DeathState::JustDied;
        assert!(!map.unit_is_alive(victim), "fixture victim must be dead");
        let spell = map
            .stores
            .spells
            .get(SEAL_A)
            .cloned()
            .expect("stand-in spell");
        let filled = map.group_fill_targets(paladin, &spell, 30.0, false, true, true);
        assert!(
            filled.contains(&paladin) && filled.contains(&ally),
            "live members must fill"
        );
        assert!(
            filled.contains(&victim),
            "dead group member must fill (C++ lists dead)"
        );
    }

    // JEF-478 anti-regression (aura leg): the dead
    // member fills end-to-end and still takes no
    // aura (the 486 `:1611` backstop holds past the
    // dead-inclusive fill); live members take it.
    #[test]
    fn antireg_478_dead_member_fills_but_takes_no_aura() {
        use mangos_entities::unit::DeathState;

        let (mut map, paladin, ally, victim) = three_player_map();
        for member in [paladin, ally, victim] {
            map.players
                .get_mut(&member)
                .expect("group member")
                .player
                .group_id = Some(7);
        }
        map.player_mut(victim).expect("victim").unit.death_state = DeathState::JustDied;
        assert!(!map.unit_is_alive(victim), "fixture victim must be dead");
        let spell = map
            .stores
            .spells
            .get(SEAL_A)
            .cloned()
            .expect("stand-in spell");
        let filled = map.group_fill_targets(paladin, &spell, 30.0, false, true, true);
        assert!(
            filled.contains(&victim),
            "dead group member must fill (C++ lists dead)"
        );
        for filled_victim in filled {
            apply(&mut map, paladin, SEAL_A, filled_victim);
        }
        assert!(
            holder_ids(&map, victim).is_empty(),
            "dead filled member takes no aura (C++ :1611 backstop)"
        );
        assert_eq!(
            holder_ids(&map, ally),
            vec![SEAL_A],
            "live filled member takes the aura"
        );
        assert_eq!(
            holder_ids(&map, paladin),
            vec![SEAL_A],
            "live caster takes the aura"
        );
    }

    // PARITY-PROBE JEF-486 (coordinator pre-fix red leg; fixer adopts/extends):
    // C++ EffectApplyAura returns on dead victims (SpellEffects.cpp:1611)
    // unless dead-target/death-persistent; Rust applies unconditionally.
    #[test]
    fn probe_486_dead_victim_skips_apply() {
        use mangos_entities::unit::DeathState;

        let (mut map, paladin, _, victim) = three_player_map();
        map.player_mut(victim).expect("victim").unit.death_state = DeathState::JustDied;
        assert!(!map.unit_is_alive(victim), "fixture victim must be dead");
        apply(&mut map, paladin, SEAL_A, victim);
        assert!(
            holder_ids(&map, victim).is_empty(),
            "dead victim must not receive a normal aura (C++ :1611 backstop)"
        );
    }

    // JEF-486 negative control: the backstop's two
    // allow arms still land on a dead victim — the
    // EX3 death-persistent bit (ghost 8326's arm)
    // and the EX2 allow-dead-target bit (each alone;
    // the `:1611` OR). Ghost-bit / 2584 / mask arms
    // ride `can_target_dead_target` (entry-tested).
    #[test]
    fn backstop_486_allow_arms_land_on_dead() {
        use mangos_entities::unit::DeathState;

        let (mut map, paladin, _, victim) = three_player_map();
        map.player_mut(victim).expect("victim").unit.death_state = DeathState::JustDied;
        assert!(!map.unit_is_alive(victim), "fixture victim must be dead");
        let base = map
            .stores
            .spells
            .get(SEAL_A)
            .cloned()
            .expect("stand-in spell");
        // Death-persistent: EX3 0x100000 only.
        let mut persistent = base.clone();
        persistent.attributes_ex3 |= 0x0010_0000;
        map.apply_spell_aura(
            paladin,
            &persistent,
            victim,
            None,
            [None; 3],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            holder_ids(&map, victim),
            vec![SEAL_A],
            "death-persistent aura must land on a dead victim"
        );
        map.remove_auras_due_to_spell(victim, SEAL_A);
        // Allow-dead-target: EX2 0x1 only.
        let mut allow_dead = base.clone();
        allow_dead.attributes_ex2 |= 0x0000_0001;
        map.apply_spell_aura(
            paladin,
            &allow_dead,
            victim,
            None,
            [None; 3],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            holder_ids(&map, victim),
            vec![SEAL_A],
            "allow-dead-target aura must land on a dead victim"
        );
    }

    // PARITY-PROBE JEF-539 negative companion (coordinator red leg):
    // the 17th debuff must evict (C++ DebuffLimit 16 at 1.12.1).
    #[test]
    fn probe_539_full_negative_range_evicts() {
        use mangos_entities::aura::{AuraHolder, NULL_AURA_SLOT};

        let (mut map, paladin, _, _) = three_player_map();
        for i in 0..17u32 {
            map.add_aura_holder(
                paladin,
                AuraHolder::new(92000 + i, paladin, 60, 60000, false, true),
            );
        }
        let holders = map.aura_holders(paladin);
        assert_eq!(
            holders.len(),
            16,
            "17th debuff must evict one holder, got {} (overflow)",
            holders.len()
        );
        assert!(
            holders.iter().all(|h| h.slot != NULL_AURA_SLOT),
            "every held debuff must own a visible slot post-eviction"
        );
    }

    // JEF-539: a newcomer scoring below every held buff
    // loses (C++ evicts possibly-the-newcomer,
    // `Unit.cpp:3504-3506`).
    #[test]
    fn evict_539_newcomer_loses_to_higher_scores() {
        use mangos_entities::aura::{AuraHolder, NULL_AURA_SLOT};

        let (mut map, paladin, _, _) = three_player_map();
        // Permanent self buffs score 3 (duration -1).
        for i in 0..32u32 {
            let id = 91_000 + i;
            map.add_aura_holder(paladin, AuraHolder::new(id, paladin, 60, -1, true, true));
        }
        // Timed self-cast newcomer scores 0.
        map.add_aura_holder(
            paladin,
            AuraHolder::new(91_032, paladin, 60, 60000, true, true),
        );
        let holders = map.aura_holders(paladin);
        assert_eq!(holders.len(), 32);
        assert!(
            !holders.iter().any(|h| h.spell_id == 91_032),
            "lowest-score newcomer must be evicted"
        );
        assert!(holders.iter().all(|h| h.slot != NULL_AURA_SLOT));
    }

    // JEF-539: score beats recency — the lowest-score
    // holder loses even when it is the oldest.
    #[test]
    fn evict_539_score_beats_recency() {
        use mangos_entities::aura::AuraHolder;

        let (mut map, paladin, _, _) = three_player_map();
        map.add_aura_holder(
            paladin,
            AuraHolder::new(91_000, paladin, 60, 60000, true, true),
        );
        for i in 1..32u32 {
            let id = 91_000 + i;
            map.add_aura_holder(paladin, AuraHolder::new(id, paladin, 60, -1, true, true));
        }
        map.add_aura_holder(
            paladin,
            AuraHolder::new(91_032, paladin, 60, 60000, true, true),
        );
        let holders = map.aura_holders(paladin);
        assert_eq!(holders.len(), 32);
        assert!(
            !holders.iter().any(|h| h.spell_id == 91_000),
            "score-0 oldest must lose to the score-0 newcomer by id"
        );
        assert!(holders.iter().any(|h| h.spell_id == 91_032));
    }

    // JEF-539: among equal scores the oldest loses, even
    // when the newcomer has the lowest spell id.
    #[test]
    fn evict_539_oldest_loses_time_tie() {
        use mangos_entities::aura::AuraHolder;

        let (mut map, paladin, _, _) = three_player_map();
        for (k, id) in (91_001..=91_032).enumerate() {
            map.now_ms = k as u32;
            map.add_aura_holder(paladin, AuraHolder::new(id, paladin, 60, 60000, true, true));
        }
        map.now_ms = 32;
        map.add_aura_holder(
            paladin,
            AuraHolder::new(91_000, paladin, 60, 60000, true, true),
        );
        let holders = map.aura_holders(paladin);
        assert_eq!(holders.len(), 32);
        assert!(
            !holders.iter().any(|h| h.spell_id == 91_001),
            "oldest holder must lose the time tie"
        );
        assert!(holders.iter().any(|h| h.spell_id == 91_000));
    }

    // PARITY-PROBE JEF-589 (coordinator pre-fix red leg; fixer adopts):
    // a same-spell HoT from another caster must displace the held
    // holder (C++ `Unit::RemoveNoStackAurasDueToAuraHolder`,
    // `Unit.cpp:3668-3672`: new-side PERIODIC_HEAL sets
    // `firstInChain` at `:3594-3599`).
    #[test]
    fn probe_589_same_spell_hot() {
        let (mut map, first, second, victim) = three_player_map();
        apply(&mut map, first, HOT_SAME, victim);
        assert_eq!(holder_ids(&map, victim), vec![HOT_SAME]);
        apply(&mut map, second, HOT_SAME, victim);
        let holders = map.aura_holders(victim);
        assert_eq!(
            holders.len(),
            1,
            "same-spell HoT cross-caster must displace to 1 holder, got {}",
            holders.len()
        );
        assert_eq!(
            holders[0].caster, second,
            "the second caster must survive the displacement"
        );
    }

    // PARITY-PROBE JEF-588: ALLOW vs SEPARATE, same MOD_STAT
    // shape bit-swapped. SEPARATE (0x1000) coexists to 2
    // (`Unit.cpp:3382-3383`, P-AUR-2, GREEN control); ALLOW
    // (0x001) replaces cross-caster to 1 (`Unit.cpp:3347`,
    // refresh impossible cross-caster `SpellAuras.cpp:383-384`).
    #[test]
    fn probe_588_allow_vs_separate() {
        let (mut map, first, second, victim) = three_player_map();
        apply(&mut map, first, SEPARATE_SAME, victim);
        assert_eq!(holder_ids(&map, victim), vec![SEPARATE_SAME]);
        apply(&mut map, second, SEPARATE_SAME, victim);
        assert_eq!(
            map.aura_holders(victim).len(),
            2,
            "SEPARATE cross-caster must coexist to 2 holders"
        );
        let (mut map, first, second, victim) = three_player_map();
        apply(&mut map, first, ALLOW_SAME, victim);
        assert_eq!(holder_ids(&map, victim), vec![ALLOW_SAME]);
        apply(&mut map, second, ALLOW_SAME, victim);
        let holders = map.aura_holders(victim);
        assert_eq!(
            holders.len(),
            1,
            "ALLOW cross-caster same-spell must replace to 1 holder, got {}",
            holders.len()
        );
        assert_eq!(
            holders[0].caster, second,
            "the second caster must survive the ALLOW displacement"
        );
    }

    // JEF-539: the debuff limit honors `MapConfig`
    // (`DebuffLimit`, `World.cpp:980-989`).
    #[test]
    fn evict_539_debuff_limit_config() {
        use mangos_entities::aura::AuraHolder;

        let (mut map, paladin, _, _) = three_player_map();
        map.config.debuff_limit = 8;
        for i in 0..9u32 {
            map.add_aura_holder(
                paladin,
                AuraHolder::new(92_000 + i, paladin, 60, 60000, false, true),
            );
        }
        let holders = map.aura_holders(paladin);
        assert_eq!(holders.len(), 8);
        assert!(!holders.iter().any(|h| h.spell_id == 92_000));
    }

    // JEF-539: passive holders do not participate in the
    // limit (need-slot gate): one lands slotless beside
    // a full range without evicting, and a later buff
    // still evicts a buff, never the passive.
    #[test]
    fn evict_539_passive_ignored_by_limit() {
        use mangos_entities::aura::{AuraHolder, NULL_AURA_SLOT};

        let (mut map, paladin, _, _) = three_player_map();
        Arc::get_mut(&mut map.stores)
            .expect("sole stores owner")
            .spells
            .spells
            .insert(
                91_100,
                SpellEntry {
                    id: 91_100,
                    attributes: 0x40,
                    ..Default::default()
                },
            );
        for i in 0..32u32 {
            let id = 91_000 + i;
            map.add_aura_holder(paladin, AuraHolder::new(id, paladin, 60, 60000, true, true));
        }
        map.add_aura_holder(
            paladin,
            AuraHolder::new(91_100, paladin, 60, 60000, true, true),
        );
        let holders = map.aura_holders(paladin);
        assert_eq!(holders.len(), 33);
        assert!(
            holders
                .iter()
                .any(|h| h.spell_id == 91_100 && h.slot == NULL_AURA_SLOT),
            "passive must land slotless without evicting"
        );
        map.add_aura_holder(
            paladin,
            AuraHolder::new(91_033, paladin, 60, 60000, true, true),
        );
        let holders = map.aura_holders(paladin);
        assert_eq!(holders.len(), 33);
        assert!(holders.iter().any(|h| h.spell_id == 91_100));
        assert!(!holders.iter().any(|h| h.spell_id == 91_000));
    }

    // JEF-539: an other-caster buff scores 2, so it
    // survives a full self-cast range.
    #[test]
    fn evict_539_other_caster_newcomer_survives() {
        use mangos_entities::aura::AuraHolder;

        let (mut map, paladin, ally, _) = three_player_map();
        for i in 0..32u32 {
            let id = 91_000 + i;
            map.add_aura_holder(paladin, AuraHolder::new(id, paladin, 60, 60000, true, true));
        }
        map.add_aura_holder(
            paladin,
            AuraHolder::new(91_032, ally, 60, 60000, true, true),
        );
        let holders = map.aura_holders(paladin);
        assert_eq!(holders.len(), 32);
        assert!(holders.iter().any(|h| h.spell_id == 91_032));
        assert!(!holders.iter().any(|h| h.spell_id == 91_000));
    }

    #[test]
    fn judgement_consumes_the_active_seal() {
        let (mut map, paladin, _, victim) = three_player_map();
        apply(&mut map, paladin, SEAL_A, paladin);
        apply(&mut map, paladin, SEAL_B, paladin);
        let cast = map
            .stores
            .spells
            .get(JUDGE_CAST)
            .cloned()
            .expect("stand-in spell");
        map.effect_script_effect(paladin, &cast, victim, 0.0, None);
        let _ = map.drain_events();
        assert!(
            holder_ids(&map, paladin).is_empty(),
            "judgement must consume the active seal: {:?}",
            holder_ids(&map, paladin)
        );
        assert_eq!(
            holder_ids(&map, victim),
            vec![JUDGE_AURA_B],
            "judgement must release the swapped-in seal's judgement"
        );
    }

    #[test]
    fn stronger_blessing_rank_replaces_weaker_same_caster() {
        let (mut map, paladin, _, _) = three_player_map();
        apply(&mut map, paladin, MIGHT_R1, paladin);
        apply(&mut map, paladin, MIGHT_R2, paladin);
        assert_eq!(holder_ids(&map, paladin), vec![MIGHT_R2]);
        apply(&mut map, paladin, MIGHT_R1, paladin);
        assert_eq!(
            holder_ids(&map, paladin),
            vec![MIGHT_R2],
            "a weaker rank must not displace the held stronger rank"
        );
    }

    #[test]
    fn different_blessing_same_caster_replaces() {
        let (mut map, paladin, _, _) = three_player_map();
        apply(&mut map, paladin, MIGHT_R2, paladin);
        apply(&mut map, paladin, WISDOM, paladin);
        assert_eq!(
            holder_ids(&map, paladin),
            vec![WISDOM],
            "one blessing per caster per target (blessing is single per caster)"
        );
    }

    #[test]
    fn stronger_curse_rank_wins_across_casters() {
        let (mut map, caster_a, caster_b, victim) = three_player_map();
        apply(&mut map, caster_a, AGONY_R1, victim);
        apply(&mut map, caster_b, AGONY_R2, victim);
        assert_eq!(holder_ids(&map, victim), vec![AGONY_R2]);
        let (mut map, caster_a, caster_b, victim) = three_player_map();
        apply(&mut map, caster_a, AGONY_R2, victim);
        apply(&mut map, caster_b, AGONY_R1, victim);
        assert_eq!(
            holder_ids(&map, victim),
            vec![AGONY_R2],
            "a weaker same-chain rank must not displace the held stronger rank"
        );
    }

    #[test]
    fn same_spell_from_another_caster_replaces_buff() {
        let (mut map, caster_a, caster_b, _) = three_player_map();
        apply(&mut map, caster_a, MIGHT_R2, caster_a);
        apply(&mut map, caster_b, MIGHT_R2, caster_a);
        let holders = map.aura_holders(caster_a);
        assert_eq!(
            holders.len(),
            1,
            "same buff from two casters must not stack"
        );
        assert_eq!(
            holders[0].caster, caster_b,
            "the newer application must win"
        );
    }

    #[test]
    fn stronger_snare_displaces_weaker() {
        let (mut map, caster_a, caster_b, victim) = three_player_map();
        apply(&mut map, caster_a, SNARE_WEAK, victim);
        apply(&mut map, caster_b, SNARE_STRONG, victim);
        assert_eq!(holder_ids(&map, victim), vec![SNARE_STRONG]);
        let (mut map, caster_a, caster_b, victim) = three_player_map();
        apply(&mut map, caster_a, SNARE_STRONG, victim);
        apply(&mut map, caster_b, SNARE_WEAK, victim);
        assert_eq!(
            holder_ids(&map, victim),
            vec![SNARE_STRONG],
            "a weaker snare must not displace the held stronger snare"
        );
    }
}

#[cfg(test)]
mod spell_crit_dispatch_tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use mangos_db::character_load::{CharacterLoad, CharacterRow};
    use mangos_entities::aura::{AuraEffectState, AuraHolder};
    use mangos_entities::player::{MaterializeInputs, Player, RestRates};
    use mangos_guid::ObjectGuid;
    use mangos_spells::defines::aura as aura_type;
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
    };

    use crate::WorldRng;
    use crate::map::{Map, MapConfig};
    use crate::stores::WorldStores;

    const CRIT57_SPELL: u32 = 99057;
    const CRIT71_SPELL: u32 = 99071;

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
                name: format!("Crit{guid}"),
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
                power3: 100,
                power4: 0,
                power5: 0,
                explored_zones: String::new(),
                ammo_id: 0,
                action_bars: 0,
                world_phase_mask: 1,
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

    fn setup() -> (Map, ObjectGuid) {
        let infos = test_infos();
        let stores = Arc::new(WorldStores::empty());
        let mut map = Map::new(0, 0, MapConfig::default(), stores, WorldRng::from_seed(21));
        let inputs = MaterializeInputs {
            infos: &infos,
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
        let player = Player::materialize(test_load(7), &inputs).expect("materialize");
        let guid = player.unit.guid();
        let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
        map.add_player(player, &respawns, 1_800_000_000, 0);
        let _ = map.drain_events();
        (map, guid)
    }

    fn store(map: &Map, guid: ObjectGuid) -> [f32; 7] {
        map.unit_base(guid).expect("unit").spell_crit_chance
    }

    fn spell_crit_holder(
        spell: u32,
        caster: ObjectGuid,
        aura: u32,
        amount: i32,
        misc: i32,
    ) -> AuraHolder {
        let mut holder = AuraHolder::new(spell, caster, 60, -1, true, false);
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

    /// Aura-57/71 apply/remove through the real dispatch must move
    /// the maintained spell-crit store (the `has_pct` gate runs the
    /// refresh, which recomputes the store from the live holders;
    /// JEF-505: 57 unmasked on every magic school, 71 on its masked
    /// schools only).
    #[test]
    fn aura57_71_apply_remove_moves_store() {
        let (mut map, guid) = setup();
        let before = store(&map, guid)[1];
        map.add_aura_holder(
            guid,
            spell_crit_holder(CRIT57_SPELL, guid, aura_type::MOD_SPELL_CRIT_CHANCE, 9, 0),
        );
        // Fire-masked 71 (school 2) lands on fire, not holy.
        map.add_aura_holder(
            guid,
            spell_crit_holder(
                CRIT71_SPELL,
                guid,
                aura_type::MOD_SPELL_CRIT_CHANCE_SCHOOL,
                6,
                1 << 2,
            ),
        );
        let applied = store(&map, guid);
        assert!(
            (applied[1] - (before + 9.0)).abs() < 1e-5,
            "57 apply must add 9 on holy, got {}",
            applied[1]
        );
        assert!(
            (applied[2] - (before + 9.0 + 6.0)).abs() < 1e-5,
            "57 + fire-masked 71 must add 15 on fire, got {}",
            applied[2]
        );
        assert!(applied[0].abs() < 1e-6, "normal school stays forced 0");
        for spell in [CRIT71_SPELL, CRIT57_SPELL] {
            let idx = map
                .unit_base(guid)
                .expect("unit")
                .auras
                .iter()
                .position(|h| h.spell_id == spell)
                .expect("landed holder");
            map.remove_aura_at(guid, idx);
        }
        let removed = store(&map, guid);
        assert!(
            (removed[1] - before).abs() < 1e-5 && (removed[2] - before).abs() < 1e-5,
            "57/71 remove must restore {before}, got {removed:?}"
        );
    }
}
