//! Unit/spell helpers, cooldowns, spell mods and bot spell helpers.

#[allow(clippy::wildcard_imports)]
use super::*;

/// `SPELLCATEGORY_GLOBAL` (`SpellDefines.h:1153`): the GCD category
/// the CD-5 re-arm emplaces (`Player.cpp:21981`).
const SPELLCATEGORY_GLOBAL: u32 = 133;

/// `SCF_COOLDOWN_IS_GLOBAL` (`SpellDefines.h:1235`): the category
/// flag routing a category cooldown back into the GCD
/// (`Player.cpp:21979`).
const SCF_COOLDOWN_IS_GLOBAL: u32 = 0x2;

/// `SPELL_ATTR_USES_RANGED_SLOT` (`SpellDefines.h:778`): ranged-slot
/// spells add the unit's `UNIT_FIELD_RANGEDATTACKTIME` to the spell
/// recovery (EXC-CD-10, `Player.cpp:21929-21930`).
const ATTR_USES_RANGED_SLOT: u32 = 0x0000_0002;

/// `SPELL_ATTR_EX2_DO_NOT_RESET_COMBAT_TIMERS` (`SpellDefines.h:870`):
/// exempts the ranged-slot recovery bonus (autoshoot never takes it).
const ATTR_EX2_DO_NOT_RESET_COMBAT_TIMERS: u32 = 0x0002_0000;

/// Category flags (`SpellCategory.dbc` col 2; Rust loads no
/// category store): first-hand 1.12.1 read — 166 rows, exactly
/// one flagged (category 351: Shoot 1485/5019/19881, all
/// zero-recovery). Unknown categories read 0 (C++ misses the
/// lookup the same way: no entry, no arm).
fn spell_category_flags(category: u32) -> u32 {
    if category == 351 {
        SCF_COOLDOWN_IS_GLOBAL
    } else {
        0
    }
}

/// Whether a category cooldown re-arms the GCD (EXC-CD-5,
/// `Player.cpp:21975-21981`).
fn spell_category_is_global(category: u32) -> bool {
    spell_category_flags(category) & SCF_COOLDOWN_IS_GLOBAL != 0
}

/// Whether this add takes the ranged-slot recovery bonus (EXC-CD-10,
/// `Player.cpp:21923-21931`): unforced, non-permanent, player caster,
/// ranged-slot spell without the no-reset bit. Forced takes the
/// duration verbatim and permanent returns before
/// (`Player.cpp:21917-21924`), so both skip the bonus; creatures ride
/// `Creature::AddCooldown` (`Creature.cpp:3131-3151`) with no such term.
fn ranged_bonus_applies(
    caster: ObjectGuid,
    spell: &SpellEntry,
    forced: bool,
    permanent: bool,
) -> bool {
    !forced
        && !permanent
        && caster.is_player()
        && spell.attributes & ATTR_USES_RANGED_SLOT != 0
        && spell.attributes_ex2 & ATTR_EX2_DO_NOT_RESET_COMBAT_TIMERS == 0
}

impl Map {
    pub(crate) fn spell_rng(&mut self) -> &mut dyn mangos_spells::SpellRng {
        &mut self.rng
    }

    /// The unit's ranged attack time in ms (EXC-CD-10,
    /// `GetFloatValue(UNIT_FIELD_RANGEDATTACKTIME)` at
    /// `Player.cpp:21930`). Truncation toward zero is the C++ `(uint32)`
    /// cast semantic. A missing record reads 0.0 (players materialize
    /// 2000.0, `player.rs:2357`; creatures default 2000.0).
    fn ranged_attack_ms(&self, caster: ObjectGuid) -> u32 {
        #[allow(clippy::cast_possible_truncation)]
        {
            self.unit_value_f32(caster, offsets::UNIT_FIELD_RANGEDATTACKTIME) as u32
        }
    }

    /// Base spell recovery for an add (EXC-CD-10,
    /// `Player.cpp:21923-21931`): the forced duration verbatim, else
    /// the spell recovery plus the ranged-slot bonus when it applies
    /// (unforced, non-permanent, player caster, ranged-slot spell
    /// without the no-reset bit).
    fn base_recovery_ms(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        forced: Option<u32>,
        permanent: bool,
    ) -> u32 {
        let mut base = forced.unwrap_or(spell.recovery_time);
        if ranged_bonus_applies(caster, spell, forced.is_some(), permanent) {
            base = base.saturating_add(self.ranged_attack_ms(caster));
        }
        base
    }

    /// Level dispatch: units read `UNIT_FIELD_LEVEL`;
    /// gameobjects read the info level (chest/trap),
    /// else the object level, else the max player
    /// level. Victim-side callers only ever pass unit
    /// guids.
    pub(crate) fn unit_level(&self, guid: ObjectGuid) -> u32 {
        if guid.is_game_object() {
            return self.gameobjects.get(&guid).map_or(0, |go| {
                let info_level = match go.info.go_type {
                    3 => go.info.data_u32(9), // chest.level
                    6 => go.info.data_u32(1), // trap.level
                    _ => 0,
                };
                let level = if info_level != 0 {
                    info_level
                } else {
                    go.world.object.values().get_u32(offsets::GAMEOBJECT_LEVEL)
                };
                if level > 0 { level } else { 60 }
            });
        }
        self.unit_value_u32(guid, offsets::UNIT_FIELD_LEVEL)
    }

    pub(crate) fn unit_value_u32(&self, guid: ObjectGuid, index: u16) -> u32 {
        if let Some(entry) = self.players.get(&guid) {
            return entry.player.unit.world.object.values().get_u32(index);
        }
        self.creatures
            .get(&guid)
            .map_or(0, |c| c.unit.world.object.values().get_u32(index))
    }

    /// Signed counterpart (`GetInt32Value`): missing records
    /// read 0.
    pub(crate) fn unit_value_i32(&self, guid: ObjectGuid, index: u16) -> i32 {
        if let Some(entry) = self.players.get(&guid) {
            return entry.player.unit.world.object.values().get_i32(index);
        }
        self.creatures
            .get(&guid)
            .map_or(0, |c| c.unit.world.object.values().get_i32(index))
    }

    fn unit_power_index_of(power_type: u32) -> Option<u16> {
        Some(match power_type {
            power::MANA => offsets::UNIT_FIELD_POWER1,
            power::RAGE => offsets::UNIT_FIELD_POWER2,
            power::FOCUS => offsets::UNIT_FIELD_POWER3,
            power::ENERGY => offsets::UNIT_FIELD_POWER4,
            power::HAPPINESS => offsets::UNIT_FIELD_POWER5,
            _ => return None,
        })
    }

    fn unit_max_power_index_of(power_type: u32) -> Option<u16> {
        Some(match power_type {
            power::MANA => offsets::UNIT_FIELD_MAXPOWER1,
            power::RAGE => offsets::UNIT_FIELD_MAXPOWER2,
            power::FOCUS => offsets::UNIT_FIELD_MAXPOWER3,
            power::ENERGY => offsets::UNIT_FIELD_MAXPOWER4,
            power::HAPPINESS => offsets::UNIT_FIELD_MAXPOWER5,
            _ => return None,
        })
    }

    pub(crate) fn unit_power(&self, guid: ObjectGuid, power_type: u32) -> u32 {
        if power_type == power::HEALTH {
            return self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
        }
        Self::unit_power_index_of(power_type).map_or(0, |i| self.unit_value_u32(guid, i))
    }

    pub(crate) fn unit_max_power(&self, guid: ObjectGuid, power_type: u32) -> u32 {
        if power_type == power::HEALTH {
            return self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        }
        Self::unit_max_power_index_of(power_type).map_or(0, |i| self.unit_value_u32(guid, i))
    }

    pub(crate) fn unit_set_power(&mut self, guid: ObjectGuid, power_type: u32, value: u32) {
        let index = if power_type == power::HEALTH {
            offsets::UNIT_FIELD_HEALTH
        } else if let Some(i) = Self::unit_power_index_of(power_type) {
            i
        } else {
            return;
        };
        if let Some(unit) = self.unit_base_mut(guid) {
            unit.values().set_u32(index, value);
        }
    }

    /// Kind-xor hostility proxy (EXC-GAT-20 CLOSED):
    /// player-versus-creature is hostile, same-kind is
    /// not. The explicit-unit gate consults this as its
    /// reaction input (`GetReactionTo` needs faction
    /// data, which does not exist here); duel, PvP/FFA,
    /// neutral at-war, reputation, and targetable
    /// refinements (`Object.cpp:3570-3674`) are named
    /// residuals. Every other caller (loot, `AoE` fill,
    /// totems, traps, scripts, interrupts, dispel
    /// votes, GAT-19 positivity) keeps this same proxy.
    pub(crate) fn is_hostile_pair(a: ObjectGuid, b: ObjectGuid) -> bool {
        a.is_player() != b.is_player()
    }

    pub(crate) fn send_to_player(&mut self, guid: ObjectGuid, packet: WorldPacket) {
        if guid.is_player() {
            self.events.push(MapEvent::Packet { to: guid, packet });
        }
    }

    /// Cast-result send (`Spell::SendCastResult`,
    /// `Spell.cpp:4536-4576`): `u32 id + u8 status` (`2` =
    /// fail, `0` = OK-or-DNR) `+ u8 problem` on the fail
    /// arm, plus the `NOT_READY + COOLDOWN_ON_EVENT` `u32`
    /// stored permanent-hold flag (present ? flag : false).
    /// Rust's internal `OK` is
    /// the wire `0` itself (the success call passes it
    /// directly; C++ branches on the internal-only
    /// `SPELL_CAST_OK = 0xFF`, `SpellDefines.h:525`, and
    /// likewise sends `0`). Attribute lookup is inside:
    /// every call site already passes the requested spell
    /// id. Unknown ids read zero attrs (plain fail
    /// shape). The FOCUS/AREA/EQUIPPED arg words stay
    /// unimplemented: those verdicts have no
    /// `cast_result` const and are unproducible.
    pub(crate) fn send_cast_result(&mut self, caster: ObjectGuid, spell_id: u32, result: u8) {
        const ATTR_PASSIVE: u32 = 0x40;
        const ATTR_EX2_DO_NOT_REPORT_SPELL_FAILURE: u32 = 0x80;
        let (passive, dnr, on_event) =
            self.stores
                .spells
                .get(spell_id)
                .map_or((false, false, false), |spell| {
                    (
                        spell.attributes & ATTR_PASSIVE != 0,
                        spell.attributes_ex2 & ATTR_EX2_DO_NOT_REPORT_SPELL_FAILURE != 0,
                        spell.attributes & ATTR_COOLDOWN_ON_EVENT != 0,
                    )
                });
        let mut payload = PacketWriter::new();
        payload.write_u32_le(spell_id);
        if result != 0 && !dnr {
            payload.write_u8(2);
            payload.write_u8(if passive {
                cast_result::FAILED_DONT_REPORT
            } else {
                result
            });
            if result == cast_result::FAILED_NOT_READY && on_event {
                // Present ? stored flag : false
                // (`SpellCaster.cpp:2240-2248`: only
                // present-and-not-expired reads the flag;
                // permanent never expires
                // (`SpellCaster.h:123-128`), so no expiry
                // term — a live non-permanent hold sends 0.
                let permanent = self
                    .cooldowns
                    .get(&(caster, spell_id))
                    .is_some_and(|entry| entry.permanent);
                payload.write_u32_le(u32::from(permanent));
            }
        } else {
            payload.write_u8(0);
        }
        let packet = WorldPacket::with_body(op::SMSG_CAST_RESULT, payload.into_vec());
        self.send_to_player(caster, packet);
    }

    /// Cooldown-event sends (`Player::AddCooldown` have-to-send-event
    /// tail, `Player.cpp:21949-21971`): replacing an existing entry
    /// with a timed add emits `SMSG_COOLDOWN_EVENT` for the spell, and
    /// first for the category's current owner when the spell carries
    /// `COOLDOWN_ON_EVENT` on a nonzero picked category owned by a
    /// different spell (the client tracks category cooldowns by the
    /// original spell id). Body: `u32 spell + u64 caster guid`
    /// (12 bytes, raw guid per the `(4 + 8)` size hint). Player-only:
    /// `Creature::AddCooldown` never sends (its only send is the
    /// mind-control 308 below).
    pub(crate) fn send_cooldown_event(
        &mut self,
        caster: ObjectGuid,
        spell_id: u32,
        category: u32,
        on_event: bool,
    ) {
        if !caster.is_player() {
            return;
        }
        if on_event
            && category != 0
            && let Some(owner) = self
                .cooldowns
                .get(&(caster, category | 0x8000_0000))
                .map(|entry| entry.spell_id)
            && owner != spell_id
        {
            let mut holder = PacketWriter::new();
            holder.write_u32_le(owner);
            holder.write_u64_le(caster.raw());
            self.send_to_player(
                caster,
                WorldPacket::with_body(op::SMSG_COOLDOWN_EVENT, holder.into_vec()),
            );
        }
        let mut payload = PacketWriter::new();
        payload.write_u32_le(spell_id);
        payload.write_u64_le(caster.raw());
        self.send_to_player(
            caster,
            WorldPacket::with_body(op::SMSG_COOLDOWN_EVENT, payload.into_vec()),
        );
    }

    /// Shared edge-send gate for the plain and item adds: the 309
    /// replace path (`Player.cpp:21949-21971`) plus the 308 charm
    /// arm (`Creature.cpp:3147-3154`), kept out of line for the
    /// gate. Creature 309 replaces stay silent via the player-only
    /// send gate.
    fn send_edge_events(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        category: u32,
        permanent: bool,
        replaced: Option<bool>,
        recorded: bool,
    ) {
        if !permanent
            && let Some(was_permanent) = replaced
            && (recorded || was_permanent)
        {
            self.send_cooldown_event(
                caster,
                spell.id,
                category,
                spell.attributes & ATTR_COOLDOWN_ON_EVENT != 0,
            );
        }
        self.maybe_apply_charm_cooldown(caster, spell, recorded);
    }

    /// Mind-control 308 arm for the plain add (`Creature::AddCooldown`,
    /// `Creature.cpp:3147-3154`): a player-charmed non-pet creature
    /// casting an instant spell with zero spell and category recovery
    /// takes a forced 10 s cooldown AND the 308 to its charmer (target
    /// = the creature). Normal creature cooldowns stay silent. The
    /// oracle ignores the permanent flag on this path, so a zero-write
    /// add is the only store trigger. The instant check mirrors
    /// `GetCastTime` with a null spell (`SpellEntry.cpp:454-509`).
    fn maybe_apply_charm_cooldown(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        recorded: bool,
    ) {
        if recorded
            || caster.is_player()
            || !self.unit_base(caster).is_some_and(|u| {
                u.world
                    .object
                    .values()
                    .get_guid(offsets::UNIT_FIELD_CHARMEDBY)
                    .is_player()
            })
            || self.is_pet(caster)
            || {
                let base = spell.cast_time_ms_for_rank(
                    &self.stores.spells.tables,
                    self.cast_time_rank(caster, spell),
                );
                let ranged = spell.attributes & SPELL_ATTR_USES_RANGED_SLOT != 0;
                let row_present = self
                    .stores
                    .spells
                    .tables
                    .cast_times
                    .contains_key(&spell.casting_time_index);
                base.saturating_add(u32::from(ranged && row_present) * 500) != 0
            }
        {
            return;
        }
        self.cooldowns.insert(
            (caster, spell.id),
            CooldownEntry {
                expiry_ms: self.now_ms + 10_000,
                item_id: 0,
                permanent: false,
                category: 0,
                spell_id: spell.id,
            },
        );
        let charmer = self.unit_base(caster).map_or(ObjectGuid::EMPTY, |u| {
            u.world
                .object
                .values()
                .get_guid(offsets::UNIT_FIELD_CHARMEDBY)
        });
        let mut payload = PacketWriter::new();
        payload.write_u64_le(caster.raw());
        payload.write_u32_le(spell.id);
        payload.write_u32_le(10_000);
        self.send_to_player(
            charmer,
            WorldPacket::with_body(op::SMSG_SPELL_COOLDOWN, payload.into_vec()),
        );
    }

    /// Item-spell row for one spell on an item
    /// prototype.
    fn item_spell_row(
        &self,
        item_entry: u32,
        spell_id: u32,
    ) -> Option<mangos_world_data::item_prototype::ItemSpell> {
        self.stores
            .item_prototypes
            .get(item_entry)?
            .spells
            .iter()
            .find(|row| row.spell_id == spell_id)
            .copied()
    }

    /// Add-cooldown duration pick: an item spell row
    /// overrides the category (when nonzero), the
    /// spell cooldown (when >= 0), and the category
    /// cooldown (when >= 0). Returns (recovery,
    /// category, `category_recovery`, `item_id`).
    fn cooldown_durations(
        &self,
        spell: &SpellEntry,
        item_entry: Option<u32>,
    ) -> (u32, u32, u32, u32) {
        if let Some(entry) = item_entry
            && let Some(row) = self.item_spell_row(entry, spell.id)
        {
            #[allow(clippy::cast_sign_loss)]
            return (
                if row.cooldown >= 0 {
                    row.cooldown as u32
                } else {
                    spell.recovery_time
                },
                if row.category != 0 {
                    row.category
                } else {
                    spell.category
                },
                if row.category_cooldown >= 0 {
                    row.category_cooldown as u32
                } else {
                    spell.category_recovery_time
                },
                entry,
            );
        }
        (
            spell.recovery_time,
            spell.category,
            spell.category_recovery_time,
            0,
        )
    }

    /// `SPELLMOD_COOLDOWN` as a duration.
    fn modded_cooldown(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        raw: u32,
        applied: Option<&mut Vec<(u32, u8)>>,
    ) -> u32 {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        {
            self.apply_spell_mod(caster, spell, spellmod::COOLDOWN, raw as f32, true, applied)
                .max(0.0) as u32
        }
    }

    pub(crate) fn has_cooldown(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        cast_item: Option<CastItemCtx>,
    ) -> bool {
        // Cooldown-expiry check: a permanent
        // (cooldown-on-event) hold never expires
        // until converted.
        let now = self.now_ms;
        let active = |e: &CooldownEntry| e.permanent || e.expiry_ms > now;
        let spell_cd = self.cooldowns.get(&(caster, spell.id)).is_some_and(active);
        let category = self
            .cooldown_durations(spell, cast_item.map(|item| item.item_entry))
            .1;
        let cat_cd = category != 0
            && self
                .cooldowns
                .get(&(caster, category | 0x8000_0000))
                .is_some_and(active);
        spell_cd || cat_cd
    }

    pub(crate) fn add_cooldowns(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        applied_mods: &mut Vec<(u32, u8)>,
        forced: Option<u32>,
    ) {
        // Cooldown sends never record passives
        // (the proc forced add calls the add path
        // directly and stays ungated).
        const ATTR_PASSIVE: u32 = 0x40;
        if forced.is_none() && spell.attributes & ATTR_PASSIVE != 0 {
            return;
        }
        // Already-existing guard: an unexpired
        // non-permanent entry (spell or its recorded
        // category) is left untouched — a triggered
        // recast executes but does not refresh its own
        // running cooldown.
        // JEF-472: pre-guard replace witness for the edge sends.
        let replaced = self.cooldowns.get(&(caster, spell.id)).map(|e| e.permanent);
        let now = self.now_ms;
        if let Some(entry) = self.cooldowns.get(&(caster, spell.id)).copied()
            && !entry.permanent
        {
            let category_active = entry.category != 0
                && self
                    .cooldowns
                    .get(&(caster, entry.category | 0x8000_0000))
                    .is_some_and(|c| c.permanent || c.expiry_ms > now);
            if entry.expiry_ms > now || category_active {
                return;
            }
        }
        // Cooldown-on-event spells enter a permanent
        // hold at cast; the timed cooldown only starts
        // when the aura fades (conversion in
        // `remove_aura_at`). The would-be expiry is
        // still recorded. Forced adds pass
        // `permanent=false` explicitly.
        let permanent = forced.is_none() && spell.attributes & ATTR_COOLDOWN_ON_EVENT != 0;
        let base_recovery = self.base_recovery_ms(caster, spell, forced, permanent);
        if permanent && base_recovery == 0 && spell.category_recovery_time > 0 {
            // Category-only recovery (Stealth): still
            // records a spell-key permanent entry, and
            // the fade conversion keys off it. Without
            // it the permanent category entry below
            // never converts and blocks recasts forever.
            self.cooldowns.insert(
                (caster, spell.id),
                CooldownEntry {
                    expiry_ms: self.now_ms + spell.category_recovery_time,
                    item_id: 0,
                    permanent: true,
                    category: spell.category,
                    spell_id: spell.id,
                },
            );
        }
        // EXC-CD-8 CLOSED (JEF-558): blizzlike choosing
        // (`Player.cpp:21933-21937`): mod exactly one of
        // (rec, catRec) — `rec` when nonzero, else the
        // category time when present.
        let mut spell_recovery = 0;
        // JEF-472: timed-write witness for the edge sends.
        let mut recorded = false;
        if base_recovery > 0 {
            let recovery = self.modded_cooldown(caster, spell, base_recovery, Some(applied_mods));
            if recovery > 0 {
                self.cooldowns.insert(
                    (caster, spell.id),
                    CooldownEntry {
                        expiry_ms: self.now_ms + recovery,
                        item_id: 0,
                        permanent,
                        category: spell.category,
                        spell_id: spell.id,
                    },
                );
                recorded = true;
                spell_recovery = recovery;
            }
            if spell.category != 0 && spell.category_recovery_time > 0 {
                let recovery = spell.category_recovery_time;
                if recovery > 0 {
                    self.cooldowns.insert(
                        (caster, spell.category | 0x8000_0000),
                        CooldownEntry {
                            expiry_ms: self.now_ms + recovery,
                            item_id: 0,
                            permanent,
                            category: 0,
                            spell_id: spell.id,
                        },
                    );
                    recorded = true;
                }
            }
        } else if spell.category != 0 && spell.category_recovery_time > 0 {
            let recovery = self.modded_cooldown(
                caster,
                spell,
                spell.category_recovery_time,
                Some(applied_mods),
            );
            if recovery > 0 {
                self.cooldowns.insert(
                    (caster, spell.category | 0x8000_0000),
                    CooldownEntry {
                        expiry_ms: self.now_ms + recovery,
                        item_id: 0,
                        permanent,
                        category: 0,
                        spell_id: spell.id,
                    },
                );
                recorded = true;
            }
        }
        // JEF-472 edge sends (309 replace + 308 charm).
        self.send_edge_events(caster, spell, spell.category, permanent, replaced, recorded);
        // EXC-CD-5 tail lives in `rearm_global_gcd` (kept out of
        // line: `add_cooldowns` sits at the gate limit).
        self.rearm_global_gcd(caster, spell, permanent, spell_recovery, now);
    }

    /// EXC-CD-5 CLOSED (JEF-558): category cooldowns flagged
    /// global re-arm the GCD (the `Player::AddCooldown` tail,
    /// `Player.cpp:21974-21981`): `spellCategory && recTime`
    /// emplaces the GLOBAL GCD at `recTime + now` — no haste,
    /// no clamp, no map-update subtraction. On-event holds
    /// skip (C++ returns before the tail for permanent adds);
    /// the item-path tail rides the CD-8/CD-10 follow-ups
    /// (named residual). The emplace preserves an ACTIVE 133
    /// expiry and tracks the legacy scalar max, mirroring the
    /// start-GCD arm. Verbatim move out of `add_cooldowns`
    /// (gate limit); behavior unchanged.
    fn rearm_global_gcd(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        permanent: bool,
        spell_recovery: u32,
        now: u32,
    ) {
        if !permanent
            && caster.is_player()
            && spell.category != 0
            && spell_category_is_global(spell.category)
            && spell_recovery > 0
        {
            let until = now + spell_recovery;
            if let Some(u) = self.unit_base_mut(caster) {
                let exp = match u.gcd_map.get(&SPELLCATEGORY_GLOBAL) {
                    Some(active) if *active > now => *active,
                    _ => {
                        u.gcd_map.insert(SPELLCATEGORY_GLOBAL, until);
                        until
                    }
                };
                u.gcd_until_ms = u.gcd_until_ms.max(exp);
            }
        }
    }

    /// Add-cooldown with a cast item: item duration
    /// overrides from `cooldown_durations`,
    /// spellmod-cooldown on the spell recovery when
    /// nonzero else the category recovery, and the
    /// spell-key entry records the item id +
    /// effective category.
    pub(crate) fn add_cooldowns_item(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        item: CastItemCtx,
        applied_mods: &mut Vec<(u32, u8)>,
    ) {
        // Same passive gate and already-existing guard
        // as the plain path.
        const ATTR_PASSIVE: u32 = 0x40;
        if spell.attributes & ATTR_PASSIVE != 0 {
            return;
        }
        // JEF-472 edge-send arm: capture the replaced entry before
        // the guard, like the plain path.
        let replaced = self.cooldowns.get(&(caster, spell.id)).map(|e| e.permanent);
        let now = self.now_ms;
        if let Some(entry) = self.cooldowns.get(&(caster, spell.id)).copied()
            && !entry.permanent
        {
            let category_active = entry.category != 0
                && self
                    .cooldowns
                    .get(&(caster, entry.category | 0x8000_0000))
                    .is_some_and(|c| c.permanent || c.expiry_ms > now);
            if entry.expiry_ms > now || category_active {
                return;
            }
        }
        let permanent = spell.attributes & ATTR_COOLDOWN_ON_EVENT != 0;
        let (rec, category, cat_rec, item_id) =
            self.cooldown_durations(spell, Some(item.item_entry));
        // EXC-CD-10 CLOSED (JEF-558) item half: the shared
        // `Player::AddCooldown` adds the ranged time on the picked
        // spell recovery too (`Player.cpp:21929-21930`); on-event
        // holds return before it (`:21917-21921`). This path has no
        // forced variant.
        let rec = if ranged_bonus_applies(caster, spell, false, permanent) {
            rec.saturating_add(self.ranged_attack_ms(caster))
        } else {
            rec
        };
        let (rec, cat_rec) = if rec > 0 {
            (
                self.modded_cooldown(caster, spell, rec, Some(applied_mods)),
                cat_rec,
            )
        } else if category != 0 && cat_rec > 0 {
            (
                rec,
                self.modded_cooldown(caster, spell, cat_rec, Some(applied_mods)),
            )
        } else {
            (rec, cat_rec)
        };
        if permanent && rec == 0 && cat_rec > 0 {
            // Same category-only permanent hold as the plain
            // path: record the spell-key entry the fade
            // conversion keys off.
            self.cooldowns.insert(
                (caster, spell.id),
                CooldownEntry {
                    expiry_ms: self.now_ms + cat_rec,
                    item_id,
                    permanent: true,
                    category,
                    spell_id: spell.id,
                },
            );
        }
        // JEF-472: `recorded` feeds the 309 send (same oracle tail
        // as the plain path).
        let mut recorded = false;
        if rec > 0 {
            self.cooldowns.insert(
                (caster, spell.id),
                CooldownEntry {
                    expiry_ms: self.now_ms + rec,
                    item_id,
                    permanent,
                    category,
                    spell_id: spell.id,
                },
            );
            recorded = true;
        }
        if category != 0 && cat_rec > 0 {
            self.cooldowns.insert(
                (caster, category | 0x8000_0000),
                CooldownEntry {
                    expiry_ms: self.now_ms + cat_rec,
                    item_id: 0,
                    permanent,
                    category: 0,
                    spell_id: spell.id,
                },
            );
            recorded = true;
        }
        // JEF-472 edge sends (picked durations): same gate as the
        // plain path.
        self.send_edge_events(caster, spell, category, permanent, replaced, recorded);
        // EXC-CD-5 item tail LANDS here (JEF-558 CD-10 landing): the
        // shared `Player::AddCooldown` tail (`Player.cpp:21974-21981`)
        // runs for item casts too — same gate as the plain path over
        // the PICKED durations: non-permanent, player caster, nonzero
        // picked category, flagged category, and a recorded spell
        // recovery (post-ranged, post-mod, so a ranged flagged spell
        // re-arms with its augmented time). The emplace preserves an
        // ACTIVE 133 expiry and tracks the legacy scalar max,
        // mirroring the start-GCD arm.
        if !permanent
            && caster.is_player()
            && category != 0
            && spell_category_is_global(category)
            && rec > 0
        {
            let until = now + rec;
            if let Some(u) = self.unit_base_mut(caster) {
                let exp = match u.gcd_map.get(&SPELLCATEGORY_GLOBAL) {
                    Some(active) if *active > now => *active,
                    _ => {
                        u.gcd_map.insert(SPELLCATEGORY_GLOBAL, until);
                        until
                    }
                };
                u.gcd_until_ms = u.gcd_until_ms.max(exp);
            }
        }
    }

    /// Convert a permanent cooldown-on-event hold
    /// into the timed cooldown (add at aura fade,
    /// aura holder cleanup): fresh recovery from now,
    /// spellmod applied with no spell pointer (value
    /// applies, no charge drop). No-op without a
    /// permanent spell-key hold.
    pub(super) fn start_event_cooldown(&mut self, caster: ObjectGuid, spell: &SpellEntry) {
        let Some(held) = self
            .cooldowns
            .get(&(caster, spell.id))
            .copied()
            .filter(|e| e.permanent)
        else {
            return;
        };
        self.cooldowns.remove(&(caster, spell.id));
        // Re-picks item cooldown durations from the
        // held entry's item when the hold came from an
        // item cast.
        let (rec, category, cat_rec, item_id) =
            self.cooldown_durations(spell, (held.item_id != 0).then_some(held.item_id));
        let held_category = if held.category != 0 {
            held.category
        } else {
            category
        };
        if held_category != 0 {
            self.cooldowns
                .remove(&(caster, held_category | 0x8000_0000));
        }
        // EXC-CD-8 CLOSED (JEF-558) fade fold-in: same blizzlike
        // choosing on the re-add (`Player.cpp:21933-21937`
        // via the `haveToSendEvent` re-add): mod exactly one
        // of (rec, catRec).
        // EXC-CD-10 CLOSED (JEF-558) fade half: the conversion
        // re-adds through `Player::AddCooldown`
        // (`SpellAuras.cpp:6752-6758`), so the re-picked spell
        // recovery takes the ranged bonus too (the conversion is
        // never permanent nor forced).
        let mut rec = rec;
        if ranged_bonus_applies(caster, spell, false, false) {
            rec = rec.saturating_add(self.ranged_attack_ms(caster));
        }
        if rec > 0 {
            let recovery = self.modded_cooldown(caster, spell, rec, None);
            if recovery > 0 {
                self.cooldowns.insert(
                    (caster, spell.id),
                    CooldownEntry {
                        expiry_ms: self.now_ms + recovery,
                        item_id,
                        permanent: false,
                        category,
                        spell_id: spell.id,
                    },
                );
            }
            if category != 0 && cat_rec > 0 {
                let cat_recovery = cat_rec;
                if cat_recovery > 0 {
                    self.cooldowns.insert(
                        (caster, category | 0x8000_0000),
                        CooldownEntry {
                            spell_id: spell.id,
                            ..CooldownEntry::timed(self.now_ms + cat_recovery)
                        },
                    );
                }
            }
        } else if category != 0 && cat_rec > 0 {
            let cat_recovery = self.modded_cooldown(caster, spell, cat_rec, None);
            if cat_recovery > 0 {
                self.cooldowns.insert(
                    (caster, category | 0x8000_0000),
                    CooldownEntry {
                        spell_id: spell.id,
                        ..CooldownEntry::timed(self.now_ms + cat_recovery)
                    },
                );
            }
        }
        // JEF-472 309 edge sends: the conversion always replaces a
        // permanent hold (`haveToSendEvent` + `wasPermanent`), so the
        // oracle sends unconditionally here
        // (`Player.cpp:21949-21971`), even when both re-picked
        // durations are zero. The holder lookup runs post-add, as in
        // C++.
        self.send_cooldown_event(
            caster,
            spell.id,
            category,
            spell.attributes & ATTR_COOLDOWN_ON_EVENT != 0,
        );
    }

    /// Seed loaded cooldown rows at login
    /// (enforcement half: the client packet is built
    /// session-side; without this the server would not
    /// block).
    pub fn seed_cooldowns(&mut self, caster: ObjectGuid, rows: &[LoadedCooldown]) {
        // Login reload is authoritative: the cooldown
        // map lives on the player and dies at logout,
        // so any entries a previous session left in
        // this map are dropped before seeding from the
        // DB rows.
        self.cooldowns.retain(|(guid, _), _| *guid != caster);
        for row in rows {
            if row.spell_remaining_ms > 0 {
                self.cooldowns.insert(
                    (caster, row.spell),
                    CooldownEntry {
                        expiry_ms: self.now_ms + row.spell_remaining_ms,
                        item_id: row.item_id,
                        permanent: false,
                        category: row.category,
                        spell_id: row.spell,
                    },
                );
            }
            if row.category != 0 && row.category_remaining_ms > 0 {
                self.cooldowns.insert(
                    (caster, row.category | 0x8000_0000),
                    CooldownEntry {
                        spell_id: row.spell,
                        ..CooldownEntry::timed(self.now_ms + row.category_remaining_ms)
                    },
                );
            }
        }
    }

    /// Apply spell mod (players only): collect the
    /// caster's add-flat/add-pct modifier effects for
    /// `op`, filter by family name + affect mask,
    /// compose in order, and drop charges once per
    /// cast (`applied` dedupe; `None` applies but
    /// never drops and ignores the exhausted gate).
    /// Modifier state lives on the holder effects, so
    /// removal is inherently reversible.
    #[allow(
        clippy::float_cmp, // exact float comparison
        clippy::cast_precision_loss
    )]
    /// Effect-value calculation + creature-level
    /// scaling tail (class-1 melee-damage ratio).
    pub(crate) fn effect_value(
        &mut self,
        spell: &SpellEntry,
        eff_index: usize,
        caster_level: u32,
    ) -> f32 {
        self.effect_value_bp(spell, eff_index, caster_level, None, None, None)
    }

    /// [`Self::effect_value`] with a cast-custom
    /// base-points override. With a caster this
    /// carries the effect-value tail: when the caster
    /// has a spell-mod owner, all-effects applies to
    /// the effect value, so periodic, energize, and
    /// script-read values carry the talent delta.
    /// Target-only callers pass `None`, like the
    /// no-caster path.
    pub(crate) fn effect_value_bp(
        &mut self,
        spell: &SpellEntry,
        eff_index: usize,
        caster_level: u32,
        bp: Option<i32>,
        caster: Option<ObjectGuid>,
        applied: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        let value =
            spell.calculate_effect_value_bp(eff_index, caster_level, 0, self.spell_rng(), bp);
        let cls = &self.stores.cls;
        let value = spell.creature_level_scaled(eff_index, value, caster_level, &|level| {
            cls.get(1, level).melee_damage
        });
        match (caster, applied) {
            (Some(caster), Some(applied)) => {
                let value = self.apply_spell_mod(
                    caster,
                    spell,
                    spellmod::ALL_EFFECTS,
                    value,
                    true,
                    Some(applied),
                );
                // Speed-aura amounts through the speed
                // spellmod (`SpellCaster.cpp:934`; the
                // Curse of Exhaustion / Amplify Curse
                // fix).
                let is_speed_aura = spell.effects.get(eff_index).is_some_and(|eff| {
                    matches!(
                        eff.apply_aura_name,
                        aura_type::MOD_INCREASE_SPEED
                            | aura_type::MOD_SPEED_ALWAYS
                            | aura_type::MOD_SPEED_NOT_STACK
                            | aura_type::MOD_DECREASE_SPEED
                    )
                });
                if is_speed_aura {
                    self.apply_spell_mod(caster, spell, spellmod::SPEED, value, true, Some(applied))
                } else {
                    value
                }
            }
            _ => value,
        }
    }

    /// `Unit::GetSpellModOwner` (`Unit.cpp:9067-9082`):
    /// players read their own mods; pet and totem
    /// casters read their player owner's. Temp
    /// summons and charmed units never redirect (the
    /// C++ checks the pet/totem subtype only), and
    /// there is no alive requirement (`FindPlayer`
    /// finds dead owners too). A pet/totem whose
    /// owner is absent from the players map falls
    /// back to the raw caster, which the players
    /// gate turns into the base value.
    fn spell_mod_owner(&self, caster: ObjectGuid) -> ObjectGuid {
        if self.players.contains_key(&caster) {
            return caster;
        }
        if let Some(owner) = self.pets.get(&caster).map(|state| state.owner)
            && self.players.contains_key(&owner)
        {
            return owner;
        }
        if let Some(owner) = self.totems.get(&caster).map(|state| state.owner)
            && self.players.contains_key(&owner)
        {
            return owner;
        }
        caster
    }

    pub(crate) fn apply_spell_mod(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        op: u32,
        base: f32,
        drop_charge: bool,
        applied: Option<&mut Vec<(u32, u8)>>,
    ) -> f32 {
        // Pet/totem casters read their owner's mods
        // (see `spell_mod_owner`).
        let caster = self.spell_mod_owner(caster);
        // SPELL_ATTR_EX3_IGNORE_CASTER_MODIFIERS.
        if !self.players.contains_key(&caster) || spell.attributes_ex3 & 0x2000_0000 != 0 {
            return base;
        }
        // (holder index, source spell, effect index,
        // is_pct, value, charges)
        let mut hits: Vec<(usize, u32, u8, bool, i32, i32)> = Vec::new();
        for (holder_idx, holder) in self.aura_holders(caster).iter().enumerate() {
            let Some(source) = self.stores.spells.get(holder.spell_id) else {
                continue;
            };
            if source.spell_family_name != spell.spell_family_name {
                continue;
            }
            for (eff_idx, eff) in holder.effects.iter().enumerate() {
                let Some(state) = eff else { continue };
                let is_pct = match state.aura_type {
                    aura_type::ADD_FLAT_MODIFIER => false,
                    aura_type::ADD_PCT_MODIFIER => true,
                    _ => continue,
                };
                if u32::try_from(state.misc_value) != Ok(op) {
                    continue;
                }
                if spell.spell_family_flags & source.effects[eff_idx].item_type == 0 {
                    continue;
                }
                #[allow(clippy::cast_possible_truncation)]
                hits.push((
                    holder_idx,
                    holder.spell_id,
                    eff_idx as u8,
                    is_pct,
                    state.amount,
                    state.mod_charges,
                ));
            }
        }
        if hits.is_empty() {
            return base;
        }
        let mut applied = applied;
        let mut total_flat = 0.0f32;
        let mut total_pct = 0.0f32;
        let mut drops: Vec<(usize, u8)> = Vec::new();
        for (holder_idx, source_id, eff_idx, is_pct, value, charges) in hits {
            let key = (source_id, eff_idx);
            // Exhausted mods only still affect the cast
            // that consumed them.
            if charges == -1
                && let Some(list) = &applied
                && !list.contains(&key)
            {
                continue;
            }
            // Zero-base guard (JEF-545, EXC-TMR-13): C++ skips the whole
            // mod when `castTime == 0` (`SpellEntry.cpp:488-491`), so a
            // flat CASTING_TIME mod neither applies nor consumes charges.
            // The pct arm already skipped zero bases; the same skip now
            // covers flat CASTING_TIME hits, mirroring that guard shape.
            if base == 0.0 && (is_pct || op == spellmod::CASTING_TIME) {
                continue;
            }
            if is_pct {
                // Instant-cast mods never apply to
                // 10 s+ casts.
                if op == spellmod::CASTING_TIME && base >= 10_000.0 && value <= -100 {
                    continue;
                }
                #[allow(clippy::cast_precision_loss)]
                {
                    total_pct += value as f32;
                }
            } else {
                #[allow(clippy::cast_precision_loss)]
                {
                    total_flat += value as f32;
                }
            }
            if drop_charge
                && charges > 0
                && let Some(list) = &mut applied
                && !list.contains(&key)
            {
                list.push(key);
                drops.push((holder_idx, eff_idx));
            }
            // A -100% casting-time mod zeroes the cast
            // outright (Barkskin/Swiftness fix).
            if op == spellmod::CASTING_TIME && is_pct && value == -100 {
                total_pct = -100.0;
                total_flat = 0.0;
                break;
            }
        }
        if !drops.is_empty()
            && let Some(unit) = self.unit_base_mut(caster)
        {
            for (holder_idx, eff_idx) in drops {
                if let Some(state) = unit
                    .auras
                    .get_mut(holder_idx)
                    .and_then(|h| h.effects[usize::from(eff_idx)].as_mut())
                    && state.mod_charges > 0
                {
                    state.mod_charges -= 1;
                    if state.mod_charges == 0 {
                        state.mod_charges = -1;
                    }
                }
            }
        }
        spell_mod_apply(base, total_flat, total_pct)
    }

    /// `Player::RemoveSpellMods` subset: holders whose
    /// modifier this cast exhausted are removed.
    pub(crate) fn remove_exhausted_spell_mods(
        &mut self,
        caster: ObjectGuid,
        applied: &[(u32, u8)],
    ) {
        // Exhausted charges live on the mod owner:
        // pet/totem casts burn the owner's holder.
        let caster = self.spell_mod_owner(caster);
        let mut sources: Vec<u32> = Vec::new();
        for (source, _) in applied {
            if !sources.contains(source) {
                sources.push(*source);
            }
        }
        for source in sources {
            let exhausted = self
                .aura_holders(caster)
                .iter()
                .filter(|h| h.spell_id == source)
                .any(|h| h.effects.iter().flatten().any(|e| e.mod_charges == -1));
            if exhausted {
                self.cancel_aura(caster, source);
            }
        }
    }

    /// Spell duration with the duration mod applied
    /// (positive durations only; a modded result <= 0
    /// suppresses the aura where it would otherwise
    /// expire on the first update).
    pub(super) fn modded_duration_ms(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        applied: Option<&mut Vec<(u32, u8)>>,
    ) -> i32 {
        let raw = spell.calculate_duration_ms(&self.stores.spells.tables);
        if raw <= 0 {
            return raw;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        {
            self.apply_spell_mod(caster, spell, spellmod::DURATION, raw as f32, true, applied)
                as i32
        }
    }

    /// Known-spell check for players (active-spell
    /// subset over the deferred `character_spell`
    /// rows; creatures always pass).
    /// Bot query: `HasAura`.
    #[must_use]
    pub fn bot_has_aura(&self, guid: ObjectGuid, spell_id: u32) -> bool {
        self.aura_holders(guid)
            .iter()
            .any(|h| h.spell_id == spell_id)
    }

    /// Bot query: has periodic-heal aura.
    #[must_use]
    pub fn bot_has_periodic_heal(&self, guid: ObjectGuid) -> bool {
        self.aura_holders(guid).iter().any(|h| {
            h.effects
                .iter()
                .flatten()
                .any(|e| e.aura_type == mangos_spells::defines::aura::PERIODIC_HEAL)
        })
    }

    /// Bot query: loss-of-control state
    /// (approximated by holder aura types: confuse
    /// 5, fear 7, stun 12, root 26).
    #[must_use]
    pub fn bot_is_ccd(&self, guid: ObjectGuid) -> bool {
        self.aura_holders(guid).iter().any(|h| {
            h.effects
                .iter()
                .flatten()
                .any(|e| matches!(e.aura_type, 5 | 7 | 12 | 26))
        })
    }

    /// Bot query: has-aura-type.
    #[must_use]
    pub fn bot_has_aura_type(&self, guid: ObjectGuid, aura_type: u32) -> bool {
        self.aura_holders(guid)
            .iter()
            .any(|h| h.effects.iter().flatten().any(|e| e.aura_type == aura_type))
    }

    /// Bot verb: removes shapeshift auras.
    pub fn bot_remove_shapeshift(&mut self, guid: ObjectGuid) {
        let spells: Vec<u32> = self
            .aura_holders(guid)
            .iter()
            .filter(|h| h.effects.iter().flatten().any(|e| e.aura_type == 36))
            .map(|h| h.spell_id)
            .collect();
        for spell_id in spells {
            self.cancel_aura(guid, spell_id);
        }
    }

    /// Bot verb: faces an object.
    pub fn bot_face(&mut self, guid: ObjectGuid, target: ObjectGuid) {
        let (Some(from), Some(to)) = (self.unit_position(guid), self.unit_position(target)) else {
            return;
        };
        if let Some(unit) = self.unit_base_mut(guid) {
            unit.world.position.o = (to.y - from.y).atan2(to.x - from.x);
        }
    }

    /// Bot verb: attack stop (clears melee victim).
    pub fn bot_attack_stop(&mut self, guid: ObjectGuid) {
        if let Some(unit) = self.unit_base_mut(guid) {
            unit.melee_victim = None;
        }
    }

    /// Bot query: melee reach (plain 5y gate;
    /// combat reaches are not subtracted).
    #[must_use]
    pub fn bot_can_reach_melee(&self, attacker: ObjectGuid, target: ObjectGuid) -> bool {
        let (Some(a), Some(b)) = (self.unit_position(attacker), self.unit_position(target)) else {
            return false;
        };
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt() <= 5.0
    }

    /// In-progress cast spell id for a caster
    /// (reduced to the single active-cast store),
    /// for the bot situation snapshot.
    #[must_use]
    pub fn bot_casting_spell(&self, caster: ObjectGuid) -> Option<u32> {
        self.casts.get(&caster).map(|cast| cast.spell_id)
    }

    /// Active spellbook ids for a player (bot
    /// spell classification input).
    #[must_use]
    pub fn bot_spell_ids(&self, guid: ObjectGuid) -> Vec<u32> {
        self.players.get(&guid).map_or_else(Vec::new, |entry| {
            entry
                .player
                .deferred
                .spells
                .iter()
                .filter(|s| s.active != 0)
                .map(|s| s.spell)
                .collect()
        })
    }

    /// Known-spell check for Host API consumers.
    #[must_use]
    pub fn bot_knows_spell(&self, caster: ObjectGuid, spell_id: u32) -> bool {
        self.player_knows_spell(caster, spell_id)
    }

    pub(crate) fn player_knows_spell(&self, caster: ObjectGuid, spell_id: u32) -> bool {
        if !caster.is_player() {
            return true;
        }
        self.players.get(&caster).is_some_and(|entry| {
            // Known spells: persisted rows plus the
            // race/class defaults added as dependent
            // spells at create and at every load.
            // Dependent spells are never written to
            // `character_spell` (the save skips them),
            // so they cannot live in
            // `deferred.spells`; a character created
            // through the client knows only defaults
            // until its first trained spell.
            entry
                .player
                .deferred
                .spells
                .iter()
                .any(|s| s.spell == spell_id && s.active != 0)
                || self
                    .stores
                    .player_infos
                    .default_spells(
                        u32::from(entry.player.unit.race()),
                        u32::from(entry.player.unit.class()),
                    )
                    .contains(&spell_id)
        })
    }

    /// Cast-spell + prepare subset. Starts the cast
    /// (instant spells complete inside this call, like
    /// update(0) chaining). Shapeshifted-cast error
    /// check for the caster's current form byte.
    /// `None` is `SPELL_CAST_OK`.
    pub(super) fn shapeshift_cast_error(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
    ) -> Option<u8> {
        // Talent learn spells ignore stance requirements
        // (client-side stance display only).
        if spell
            .effects
            .iter()
            .any(|effect| effect.effect == effect::LEARN_SPELL)
            && self.stores.spells.talent_spell_cost(spell.id) > 0
        {
            return None;
        }
        let form = self
            .unit_base_mut(caster)
            .map_or(0, |u| u.values().get_byte(offsets::UNIT_FIELD_BYTES_1, 2));
        let stance_mask = if form == 0 {
            0
        } else {
            1u32 << (u32::from(form) - 1)
        };
        if stance_mask & spell.stances_not != 0 {
            return Some(cast_result::FAILED_NOT_SHAPESHIFT);
        }
        if stance_mask & spell.stances != 0 {
            return None;
        }
        let act_as_shifted = if form > 0 {
            // An unknown form logs and returns OK. This
            // also leaves test worlds without the DBC table on
            // their previous behavior for non-explicit forms;
            // production loads every form row.
            let flags1 = self
                .stores
                .shapeshift_forms
                .get(&u32::from(form))
                .copied()?;
            flags1 & SHAPESHIFT_FLAG_STANCE == 0
        } else {
            false
        };
        if act_as_shifted {
            if spell.attributes & ATTR_NOT_SHAPESHIFT != 0 {
                return Some(cast_result::FAILED_NOT_SHAPESHIFT);
            }
            if spell.stances != 0 {
                return Some(cast_result::FAILED_ONLY_SHAPESHIFT);
            }
        } else if spell.attributes_ex2 & ATTR_EX2_ALLOW_WHILE_NOT_SHAPESHIFTED == 0
            && spell.stances != 0
        {
            return Some(cast_result::FAILED_ONLY_SHAPESHIFT);
        }
        None
    }
}
