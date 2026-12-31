//! Spell cast preparation, execution, channels and cast ticking.

#[allow(clippy::wildcard_imports)]
use super::*;

/// `SPELL_RANGE_IDX_COMBAT` (`SpellDefines.h:205`,
/// melee combat range): drives the facing gate.
const SPELL_RANGE_IDX_COMBAT: u32 = 2;
/// `ATTACK_DISTANCE` (`ObjectDefines.h:25`): base for
/// the combat-range spellmod diff.
const ATTACK_DISTANCE: f32 = 5.0;
/// Strict cast-time range bonus for player casters
/// (`CheckRange(true)`, `Spell.cpp:6982-6983`):
/// +1.25; creature casters get +0.
const STRICT_PLAYER_RANGE_BONUS: f32 = 1.25;
/// Landing (non-strict) range bonus for player casters
/// (`CheckRange(false)`, `Spell.cpp:6982-6983`):
/// +6.25, the strict +1.25 plus the +5.0 landing give.
/// Runs at landing (`Spell::cast`, `Spell.cpp:3765`
/// → `CheckCast(false)`); EXC-GAT-33.
const LANDING_PLAYER_RANGE_BONUS: f32 = 6.25;
/// Landing (non-strict) range bonus for creature casters
/// (`CheckRange(false)`, `Spell.cpp:6982-6983`): +2.25.
/// The +5.0 landing give is player-only; creatures land
/// at strict +0 plus +2.25. EXC-GAT-33.
const LANDING_CREATURE_RANGE_BONUS: f32 = 2.25;
/// `SPELL_CUSTOM_FACE_TARGET` (`SpellDefines.h:955`):
/// the custom-bit half of the facing gate.
const SPELL_CUSTOM_FACE_TARGET: u32 = 0x080;
/// `SPELL_ATTR_ON_NEXT_SWING` (`SpellDefines.h:787`,
/// D5): next-swing spells skip the range/facing tail.
const SPELL_ATTR_ON_NEXT_SWING: u32 = 0x0000_0400;
/// `SPELL_ATTR_ON_NEXT_SWING_NO_DAMAGE`
/// (`SpellDefines.h:779`, D5).
const SPELL_ATTR_ON_NEXT_SWING_NO_DAMAGE: u32 = 0x0000_0004;
/// `SPELL_ATTR_PASSIVE` (`SpellDefines.h:783`, D6):
/// dead-gate and spell-cooldown bypass.
const SPELL_ATTR_PASSIVE: u32 = 0x0000_0040;
/// `SPELL_ATTR_EX2_AUTO_REPEAT` (`SpellDefines.h:858`,
/// bit 5): wand-autorepeat half of
/// `SpellEntry::IsAutoRepeatRangedSpell`
/// (`SpellEntry.h:952`); the other half reuses
/// `SPELL_ATTR_USES_RANGED_SLOT` via `super::*`.
const SPELL_ATTR_EX2_AUTO_REPEAT: u32 = 0x0000_0020;
/// `SPELL_ATTR_ALLOW_CAST_WHILE_DEAD`
/// (`SpellDefines.h:800`, D23): dead-gate bypass.
const SPELL_ATTR_ALLOW_CAST_WHILE_DEAD: u32 = 0x0080_0000;
/// `ITEM_CLASS_CONSUMABLE` (`ItemPrototype.h:137`): the
/// consumable full-health/full-power scan runs only for
/// cast items of this class.
const ITEM_CLASS_CONSUMABLE: u32 = 0;
/// `SPELL_ATTR_EX2_ENCHANT_OWN_ITEM_ONLY`
/// (`SpellDefines.h:866`): enchants carrying this bit fail
/// `NOT_TRADEABLE` on trade-slot items
/// (`Spell.cpp:7407-7408,7428-7429`).
const SPELL_ATTR_EX2_ENCHANT_OWN_ITEM_ONLY: u32 = 0x0000_2000;
/// `ENCHANTMENT_CAN_SOULBOUND` (`ItemDefines.h:173`): a
/// misc-selected enchant id carrying this `m_flags` slot bit
/// fails `NOT_TRADEABLE` on trade-slot items
/// (`Spell.cpp:7414-7415,7435-7436`).
const ENCHANTMENT_CAN_SOULBOUND: u32 = 0x01;
/// `ITEM_FLAG_NO_DISENCHANT` (`ItemPrototype.h:79`): a
/// flagged template fails `CANT_BE_DISENCHANTED` even with
/// a nonzero `DisenchantID` (`Spell.cpp:7457`).
const ITEM_FLAG_NO_DISENCHANT: u32 = 0x0000_8000;
/// `SPELLCATEGORY_GLOBAL` (`SpellDefines.h:1153`): the only
/// `StartRecoveryCategory` whose GCD hastes
/// (`Player::AddGCD`, `Player.cpp:21842`).
const SPELLCATEGORY_GLOBAL: u32 = 133;
/// `SPELL_ATTR_IS_ABILITY` (`SpellDefines.h:781`): hastes never
/// (`Player.cpp:21842`).
const SPELL_ATTR_IS_ABILITY: u32 = 0x0000_0010;
/// `SPELL_ATTR_IS_TRADESKILL` (`SpellDefines.h:782`): trade spells
/// skip the cast-speed arm exactly like abilities
/// (`SpellEntry.cpp:493`).
const SPELL_ATTR_IS_TRADESKILL: u32 = 0x0000_0020;
/// `MapUpdateInterval` (`World.cpp:573`): the map-update tick the
/// GCD arm subtracts (`Player.cpp:21856-21860`), default 100
/// (min 50). Rust has no equivalent knob (`MapConfig` carries
/// only the distinct `UpdatePlayersDiff`, `map.rs:217-218`), so
/// the oracle default is pinned here.
const MAP_UPDATE_INTERVAL_MS: u32 = 100;

/// `CREATE_ITEM` gate denial (`Spell::CheckItems`,
/// `Spell.cpp:7378-7388`): a non-player target fails loud
/// (`BAD_TARGETS`), a full bag fails silent (`DONT_REPORT`,
/// carrying the victim plus the equip-error code so the
/// caller can send the oracle `SendEquipError` while
/// suppressing `SMSG_CAST_RESULT`).
enum CreateItemDeny {
    BadTargets,
    NoSpace { victim: ObjectGuid, err: u8 },
}

/// Minimum-roll gate dice (`SpellRng`): gate-time effect
/// values roll the minimum (`irand` takes the low end,
/// `frand01` reads zero, so `ditheru` floors). The gate has
/// no `&mut` RNG; execution re-rolls live dice.
struct MinGateRoll;

impl mangos_spells::SpellRng for MinGateRoll {
    fn irand(&mut self, min: i32, _max: i32) -> i32 {
        min
    }

    fn frand01(&mut self) -> f32 {
        0.0
    }
}

impl Map {
    /// Power-cost spell rank (`Unit::GetSpellRank`,
    /// `Unit.cpp:5332`): creatures and pets read the caster
    /// level capped at `maxLevel * 5`. Players read 0 — the C++
    /// `Player::GetSpellRank` skill value (`Player.cpp:20270`)
    /// with no skill data modeled — and every other guid kind
    /// keeps rank 0 too (the oracle takes a `Unit*`, so GO
    /// levels never scale cost).
    fn power_cost_rank(&self, caster: ObjectGuid, spell: &SpellEntry) -> u32 {
        if !caster.is_creature_or_pet() {
            return 0;
        }
        let level = self.unit_level(caster);
        if spell.max_level > 0 && level >= spell.max_level * 5 {
            spell.max_level * 5
        } else {
            level
        }
    }

    /// Cast-time spell rank (`Unit::GetSpellRank`,
    /// `Unit.cpp:5332`): creatures and pets read the caster
    /// level capped at `maxLevel * 5`. Players read 0 — the C++
    /// `Player::GetSpellRank` skill value (`Player.cpp:20270`)
    /// with no skill data modeled — and every other guid kind
    /// keeps rank 0 too (the oracle takes a `Unit*`, so GO
    /// levels never scale time). Downranked casts keep this
    /// full rank (the oracle reads the caster, never the
    /// chain), so no chain lookup happens here.
    pub(crate) fn cast_time_rank(&self, caster: ObjectGuid, spell: &SpellEntry) -> u32 {
        if !caster.is_creature_or_pet() {
            return 0;
        }
        let level = self.unit_level(caster);
        if spell.max_level > 0 && level >= spell.max_level * 5 {
            spell.max_level * 5
        } else {
            level
        }
    }

    /// Power-cost school flat modifier
    /// (`GetInt32Value(UNIT_FIELD_POWER_COST_MODIFIER +
    /// school)`, `Spell.cpp:7080`): the school is the spell's
    /// DBC school (`GetFirstSchoolInMask` over the single
    /// school bit), clamped to the 7 school slots
    /// (`spell_crit_percent` precedent). Missing records read
    /// 0; aura maintenance of the field is unmodeled.
    fn power_cost_flat_mod(&self, caster: ObjectGuid, school: u32) -> i32 {
        let slot = usize::try_from(school)
            .unwrap_or(0)
            .min(MAX_SPELL_SCHOOL - 1);
        let index = offsets::UNIT_FIELD_POWER_COST_MODIFIER + slot as u16;
        self.unit_value_i32(caster, index)
    }

    /// Power-cost school percent multiplier
    /// (`GetFloatValue(UNIT_FIELD_POWER_COST_MULTIPLIER +
    /// school)`, `Spell.cpp:7093`): same slot clamp and
    /// read-only convention as the flat mod. Missing
    /// records read 0.0 (the identity).
    fn power_cost_pct_mult(&self, caster: ObjectGuid, school: u32) -> f32 {
        let slot = usize::try_from(school)
            .unwrap_or(0)
            .min(MAX_SPELL_SCHOOL - 1);
        let index = offsets::UNIT_FIELD_POWER_COST_MULTIPLIER + slot as u16;
        self.unit_value_f32(caster, index)
    }

    #[allow(clippy::too_many_lines)] // one prepare path
    pub fn cast_spell(
        &mut self,
        caster: ObjectGuid,
        spell_id: u32,
        target: CastTarget,
        options: CastOptions,
    ) -> CastOutcome {
        let original_caster = self.next_original_caster.take();
        let Some(spell) = self.stores.spells.get(spell_id).cloned() else {
            return CastOutcome::UnknownSpell;
        };
        // Script init: per-cast script state, rolled
        // before checks.
        let mut script_effect_pick: Option<u32> = None;
        self.spell_script_on_init(caster, &spell, &mut script_effect_pick);
        // Failure packets carry the requested spell id;
        // the binding is fixed here, before the
        // downrank resolution below can shadow it.
        let requested_id = spell_id;
        // C++ sends triggered failures (`Spell::SendCastResult`,
        // `Spell.cpp:4522-4533`, silences ONLY `OK + triggered`).
        // Unknown spells stay silent via the early return above;
        // triggered successes stay silent at the execute-path
        // success send (`!cast.triggered`).
        let fail = |map: &mut Map, reason: u8| {
            map.send_cast_result(caster, requested_id, reason);
            CastOutcome::Failed(reason)
        };

        // Handler known-spell + passive gate (`SpellHandler.cpp:299-306`;
        // EXC-GAT-10 unknown-drop + passive halves CLOSED): a client-path cast
        // of an untaught or passive spell drops silently (no packet), like the
        // C++ handler return. Triggered casts skip (no known/passive
        // check in C++ `CheckCast`), as do item casts and
        // `skip_known` callers (self-res, internal). The passive arm is
        // player-only (the C++ handler is a player-session handler;
        // creatures cast direct and `player_knows_spell` already
        // exempts them from the known arm).
        let passive_drop = caster.is_player() && spell.attributes & SPELL_ATTR_PASSIVE != 0;
        if !options.triggered
            && !options.skip_known
            && options.cast_item.is_none()
            && (!self.player_knows_spell(caster, spell_id) || passive_drop)
        {
            return CastOutcome::UnknownSpell;
        }
        // Handler self-negative gate (`SpellHandler.cpp:316-328`;
        // EXC-GAT-10 self-negative half CLOSED): a client-path cast
        // of a negative explicit-unit spell at the caster's own
        // unit fails `BAD_TARGETS` (10) WITH a packet, like the
        // C++ handler arm. Runs after the silent-drop gate (an
        // untaught self-negative cast drops silent, as C++
        // :299-306 runs before :316-328) and before downrank
        // (the C++ check reads pre-rank `spellInfo`). Triggered,
        // item, and `skip_known` casts skip (internal self-negative
        // casts stay legal — the core uses them for mechanics),
        // as do creature casters (both C++ sites are client-opcode
        // handlers; creatures cast direct). Mode 25 (`TARGET_UNIT`)
        // is explicitly-selected but in neither GAT-20 mode set,
        // so this handler arm is its only cover. Self pairs read
        // friendly (`true`), matching C++ `IsFriendlyTo` on self
        // for the dispel leg (`SpellEntry.cpp:834-846`).
        if !options.triggered
            && !options.skip_known
            && options.cast_item.is_none()
            && caster.is_player()
            && matches!(target, CastTarget::Unit(victim) if victim == caster)
            && matches!(
                spell.effects[0].implicit_target_a,
                tgt::UNIT_ENEMY
                    | tgt::UNIT_FRIEND
                    | tgt::UNIT
                    | tgt::UNIT_PARTY
                    | tgt::UNIT_FRIEND_CHAIN_HEAL
                    | tgt::LOCATION_CASTER_TARGET_POSITION
                    | tgt::UNIT_RAID
                    | tgt::UNIT_RAID_AND_CLASS
            )
            && !spell.is_positive_spell_for(true)
        {
            return fail(self, cast_result::FAILED_BAD_TARGETS);
        }
        // Auto-downrank for low-level unit targets:
        // the resolved rank carries the power cost, GO
        // id, and aura; the failure packet keeps the
        // requested id. `None` (no rank qualifies) arms
        // the in-target-block LOWLEVEL miss for a
        // non-caster target — self-casts never arm
        // (`Spell.cpp:5611-5613`; JEF-579 arm B) — read
        // post-LOS/pre-alive (`Spell.cpp:5630-5635`,
        // before the `:5706+` run; EXC-GAT-11 CLOSED).
        let mut lowlevel_fail = false;
        let (spell_id, spell) = if caster.is_player()
            && !options.triggered
            && options.cast_item.is_none()
            && let CastTarget::Unit(victim) = target
            && {
                const ATTR_EX2_ALLOW_LOW_LEVEL_BUFF: u32 = 0x0000_0008;
                spell.attributes_ex2 & ATTR_EX2_ALLOW_LOW_LEVEL_BUFF == 0
            } {
            match self
                .stores
                .spells
                .select_aura_rank_for_level(spell.id, self.unit_level(victim))
            {
                Some(id) if id != spell.id => {
                    let resolved = self.stores.spells.get(id).cloned().unwrap_or(spell);
                    (id, resolved)
                }
                None => {
                    // Arm B: a self-cast never arms the
                    // miss (`Spell.cpp:5611-5613` gates
                    // the whole region on
                    // non_caster_target). The swap half
                    // above still runs for self — the
                    // handler selects for every unit
                    // target (`SpellHandler.cpp:331`).
                    if victim != caster {
                        lowlevel_fail = true;
                    }
                    (spell_id, spell)
                }
                Some(_) => (spell_id, spell),
            }
        } else {
            (spell_id, spell)
        };
        // Current-cast slot gate (`Spell::prepare`,
        // `Spell.cpp:3477-3486`; EXC-GAT-12 CLOSED): a
        // non-triggered cast fails
        // `SPELL_FAILED_SPELL_IN_PROGRESS` (97) while
        // the caster holds a non-channeled cast. The
        // holder arm mirrors
        // `IsNonMeleeSpellCasted(false, true, true)`
        // (`SpellCaster.cpp:1727-1745`): a channeled
        // holder never blocks, and a GO original
        // caster exempts the cast (`:3480`). Triggered
        // casts skip the gate, as in the oracle
        // (`!m_IsTriggeredSpell`). The autorepeat and
        // delayed exclusions are vacuous: no such slot
        // or state exists in Rust. The melee exclusion
        // holds structurally: the next-swing slot lives
        // in `melee_spells`, never in `casts`, so this
        // gate still reads non-melee only (JEF-474).
        if !options.triggered
            && self.casts.get(&caster).is_some_and(|held| !held.channeled)
            && !original_caster.is_some_and(ObjectGuid::is_game_object)
        {
            return fail(self, cast_result::FAILED_SPELL_IN_PROGRESS);
        }
        // Projectile spells (`speed > 0`) cast
        // normally; their per-target effects are
        // delayed at execution by distance/speed.
        // Charged spell modifiers dropped for this
        // cast.
        let mut applied_mods: Vec<(u32, u8)> = Vec::new();
        // Spell attribute bypasses read by the
        // cooldown and dead arms below (`CheckCast`
        // :5482 + :5489-5495).
        let passive = spell.attributes & SPELL_ATTR_PASSIVE != 0;
        // Autorepeat bypass (`IsAutoRepeatRangedSpell`,
        // `SpellEntry.h:952`): a wand-Shoot shape skips
        // the arm (its attack timer manages firing).
        let autorepeat = spell.attributes & SPELL_ATTR_USES_RANGED_SLOT != 0
            && spell.attributes_ex2 & SPELL_ATTR_EX2_AUTO_REPEAT != 0;
        // Spell-cooldown arm first (`CheckCast`
        // Spell.cpp:5481-5486, before the dead check
        // :5489-5495; EXC-GAT-2 CLOSED): a dead caster
        // with a live spell cooldown fails here.
        // Passive spells skip the arm (`:5482`; the
        // GCD arm below keeps no such exemption).
        // Player-only + autorepeat-exempt (`:5482`;
        // EXC-GATE-11 CLOSED by JEF-560).
        // EXC-GATE-7 CLOSED: an aura-triggered or
        // cooldown-on-event cast fails `DONT_REPORT`
        // (`:5485`), not `NOT_READY`.
        if !options.triggered
            && caster.is_player()
            && !passive
            && !autorepeat
            && self.has_cooldown(caster, &spell, options.cast_item)
        {
            let reason =
                if options.triggered_by_aura || spell.attributes & ATTR_COOLDOWN_ON_EVENT != 0 {
                    cast_result::FAILED_DONT_REPORT
                } else {
                    cast_result::FAILED_NOT_READY
                };
            return fail(self, reason);
        }
        // Dead-caster gate (`CheckCast` :5489-5495;
        // EXC-GAT-2 CLOSED): after the spell-cooldown
        // arm, before GCD. Passive and
        // allow-while-dead spells bypass, as do
        // triggered non-aura casts (EventAI DEATH
        // casts like Eject Sneed); a dead
        // aura-triggered cast fails `DONT_REPORT`
        // (EXC-GAT-9 CLOSED).
        let alive = self.unit_base_mut(caster).is_some_and(|u| u.is_alive());
        let dead_bypass = passive
            || spell.attributes & SPELL_ATTR_ALLOW_CAST_WHILE_DEAD != 0
            || (options.triggered && !options.triggered_by_aura);
        if !alive && !dead_bypass {
            let reason = if options.triggered_by_aura {
                cast_result::FAILED_DONT_REPORT
            } else {
                cast_result::FAILED_CASTER_DEAD
            };
            return fail(self, reason);
        }
        if !options.triggered {
            // GCD arm (`CheckCast` :5497-5502, after the
            // dead check; EXC-GAT-2 CLOSED): the fused
            // `gcd || has_cooldown` gate is sequenced
            // around the dead gate, spell-CD above.
            // EXC-GATE-7 CLOSED (GCD half, `:5502` — no
            // triggered-by-aura term there): a
            // cooldown-on-event cast fails `DONT_REPORT`.
            let now = self.now_ms;
            // Per-category GCD gate (`HasGCD` `SpellCaster.cpp:2120-2129`
            // checks only the spell's own `StartRecoveryCategory`;
            // EXC-GCD-2 CLOSED): when the per-category map is in use
            // (non-empty after a real arm), only that category blocks;
            // the legacy scalar path stays for direct `gcd_until_ms`
            // staging (holdouts). Swept observable (`UpdateCooldowns`
            // `:2138-2149`): expired entries read as inactive.
            let gcd_cat = spell.start_recovery_category;
            let gcd = self.unit_base(caster).is_some_and(|u| {
                if u.gcd_map.is_empty() {
                    u.gcd_until_ms > now
                } else {
                    u.gcd_map.get(&gcd_cat).is_some_and(|exp| *exp > now)
                }
            });
            if gcd {
                let reason = if spell.attributes & ATTR_COOLDOWN_ON_EVENT != 0 {
                    cast_result::FAILED_DONT_REPORT
                } else {
                    cast_result::FAILED_NOT_READY
                };
                return fail(self, reason);
            }
            // Shapeshifted-cast strict gate
            // (non-triggered only).
            if let Some(reason) = self.shapeshift_cast_error(caster, &spell) {
                return fail(self, reason);
            }
            // Power and loss-of-control run after the
            // target checks (EXC-GAT-4 CLOSED: C++
            // targets :5576-5800, items :5828, range
            // :5837, then power :5851 and LoC :5856).
        }
        // Reagents run inside `check_target` (between
        // the target arms and the range tail) and combo
        // runs after it (both EXC-GAT-4 CLOSED).
        // Behind-target gate (EXC-GAT-8 CLOSED): a
        // from-behind-only spell fails
        // `SPELL_FAILED_NOT_BEHIND` plus the
        // `FAILED_OTHER` broadcast (`Spell.cpp:5772-5777`)
        // inside `check_target` — the explicit-unit arm
        // (after the hostile-pair gate) and the (G)
        // gate (other modes) below.
        // Target-faces-caster gate (`Spell.cpp:5780`):
        // the exact-attribute shape (`Attributes ==
        // 0x150010`) fails `SPELL_FAILED_NOT_INFRONT`
        // unless the unit target has the caster in its
        // front arc. Orientation only; it runs inside
        // `check_target` (after the immunity gate, as in
        // the oracle).
        // Target validation (subset of CheckCast target
        // rules driven by effect 0's implicit target).
        if let CastOutcome::Failed(reason) = self.check_target(
            caster,
            &spell,
            target,
            &mut applied_mods,
            options.triggered,
            options.triggered_by_aura,
            options.triggered_by_spell,
            lowlevel_fail,
            options.cast_item,
        ) {
            // CREATE_ITEM silent arm (`CheckItems`
            // `Spell.cpp:7385-7389`): a non-triggered bag-full
            // fails `DONT_REPORT` with only the equip error on
            // the wire — no `SMSG_CAST_RESULT`. The pure arm is
            // recomputed here with the same literal the reagent
            // call sites build (triggered/cast-item/by-spell
            // plus defaults), so the verdict above and this
            // suppression cannot disagree; other `DONT_REPORT`
            // failures keep their packet (EXC-GAT-29).
            if reason == cast_result::FAILED_DONT_REPORT && !options.triggered {
                let reagent_opts = CastOptions {
                    triggered: options.triggered,
                    cast_item: options.cast_item,
                    triggered_by_spell: options.triggered_by_spell,
                    ..Default::default()
                };
                if let Some(CreateItemDeny::NoSpace { victim, err }) =
                    self.create_item_deny(caster, &spell, target, &reagent_opts)
                {
                    self.send_equip_error(victim, err);
                    return CastOutcome::Failed(reason);
                }
            }
            return fail(self, reason);
        }
        // Battleground check-spell-cast override
        // (`BattleGround::CheckSpellCast`,
        // `BattleGround.h:90`; EXC-GAT-28 CLOSED):
        // mid-chain after targets/range, before power
        // (`Spell.cpp:5840-5845`). Skipped for triggered
        // AND by-aura casts (`:5833-5836`), like
        // `CheckRange` above it. The match is exhaustive
        // over `BgKind`: only AV overrides the virtual
        // (`BattleGroundAV.cpp:1688-1710`, shredder
        // charms 21544/21565 fail `SPELL_UNAVAILABLE`
        // = 99 while the team owner still charms one),
        // and the base returns OK — WS/AB/None allow,
        // exactly like the C++ fallthrough. Position is
        // UNPROBED by design: the gate's rows are
        // cost-0/reagentless, so no probe can fail a
        // post-BG gate to discriminate it.
        if !options.triggered && !options.triggered_by_aura {
            let in_av = match self.bg.as_ref().map(|b| &b.kind) {
                Some(crate::battlegrounds::BgKind::Av(_)) => true,
                None
                | Some(
                    crate::battlegrounds::BgKind::None
                    | crate::battlegrounds::BgKind::Ws(_)
                    | crate::battlegrounds::BgKind::Ab(_),
                ) => false,
            };
            if in_av && !self.av_check_spell_cast(caster, spell.id) {
                return fail(self, cast_result::FAILED_SPELL_UNAVAILABLE);
            }
        }
        // Power after targets, items, range, and the
        // battleground gate
        // (`CheckPower`, `Spell.cpp:5851`; EXC-GAT-4
        // CLOSED). Item casts are free (power cost
        // returns 0 with a cast item); triggered casts
        // skip via the `!triggered` guard (`:5833`).
        if !options.triggered && options.cast_item.is_none() {
            // Unknown power types fail silently before any
            // amount check (`CheckPower`,
            // `Spell.cpp:7120-7125`: `powerType >=
            // MAX_POWERS` denies `DONT_REPORT`;
            // `MAX_POWERS` is 5,
            // `SharedDefines.h:160`). Health is exempt:
            // the oracle checks it first (`:7113-7118`)
            // and it never reaches the validity arm
            // (EXC-GAT-15 CLOSED).
            if spell.power_type != power::HEALTH && spell.power_type >= 5 {
                return fail(self, cast_result::FAILED_DONT_REPORT);
            }
            let cost = spell.power_cost(
                self.unit_power(caster, spell.power_type),
                self.unit_max_power(caster, spell.power_type),
                self.unit_value_u32(caster, offsets::UNIT_FIELD_HEALTH),
                self.unit_base(caster).map_or(0, |u| u.create_mana),
                self.unit_base(caster).map_or(0, |u| u.create_health),
                self.power_cost_rank(caster, &spell),
                self.power_cost_flat_mod(caster, spell.school),
                self.unit_level(caster),
                self.power_cost_pct_mult(caster, spell.school),
            );
            // Cost mods at the power check never
            // drop a charge (the take site does).
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let cost = self
                .apply_spell_mod(
                    caster,
                    &spell,
                    spellmod::COST,
                    cost as f32,
                    false,
                    Some(&mut applied_mods),
                )
                .max(0.0) as u32;
            // Health as power is checked first
            // (`:7113-7118`): `health <= cost` fails
            // `CASTER_AURASTATE`, else the cast passes
            // power outright, skipping the rest.
            if spell.power_type == power::HEALTH {
                if self.unit_power(caster, spell.power_type) <= cost {
                    return fail(self, cast_result::FAILED_CASTER_AURASTATE);
                }
            } else {
                // Creatures may cast spells needing a
                // power they lack (`:7128-7131`):
                // non-pet creatures skip the amount
                // check for non-mana powers, and for
                // mana when they hold no create-mana.
                // Pets are UNIT-high here
                // (`HighGuid::PET` is never minted),
                // so the registry read carries the
                // `!IsPet()` half.
                let create_mana = self.unit_base(caster).map_or(0, |u| u.create_mana);
                let lacks_power = match spell.power_type {
                    power::MANA => create_mana == 0,
                    _ => true,
                };
                let exempt = caster.is_creature() && !self.is_pet(caster) && lacks_power;
                if !exempt && self.unit_power(caster, spell.power_type) < cost {
                    return fail(self, cast_result::FAILED_NO_POWER);
                }
            }
        }
        // Cast prevention by loss-of-control flags,
        // post-power (`CheckCasterAuras`,
        // `Spell.cpp:5856`; triggered casts skip via
        // `:5833`; EXC-GAT-4 CLOSED rides with power).
        // Mechanic-immunity and stun-interrupt-flag
        // nuances unmodeled.
        if !options.triggered {
            let flags = self.unit_value_u32(caster, offsets::UNIT_FIELD_FLAGS);
            if flags & UNIT_FLAG_STUNNED != 0 {
                return fail(self, cast_result::FAILED_STUNNED);
            }
            if flags & UNIT_FLAG_CONFUSED != 0 {
                return fail(self, cast_result::FAILED_CONFUSED);
            }
            if flags & UNIT_FLAG_FLEEING != 0 {
                return fail(self, cast_result::FAILED_FLEEING);
            }
            if spell.prevention_type == 1 && flags & UNIT_FLAG_SILENCED != 0 {
                return fail(self, cast_result::FAILED_SILENCED);
            }
            if spell.prevention_type == 2 && flags & UNIT_FLAG_PACIFIED != 0 {
                return fail(self, cast_result::FAILED_PACIFIED);
            }
        }
        // Target-aura-state gate post-chain (`CheckCast`,
        // `Spell.cpp:5868-5876`, after power `:5851` and
        // loss-of-control `:5856`; EXC-GAT-7 CLOSED): a
        // HEALTHLESS_20 spell needs the unit target to
        // carry the maintained aura-state bit
        // (`HasAuraState`, `Unit.h:823`; tick
        // `Unit.cpp:312-313`, death `:7463`). No
        // triggered skip, as in the oracle (`:5868`
        // sits outside the `:5833` triggered guard).
        if spell.target_aura_state == aura_state::HEALTHLESS_20_PERCENT {
            match target {
                CastTarget::Unit(victim) => {
                    let has = self
                        .unit_base(victim)
                        .is_some_and(mangos_entities::unit::UnitBase::has_healthless_20_flag);
                    if !has {
                        return fail(self, cast_result::FAILED_BAD_TARGETS);
                    }
                }
                CastTarget::SelfCast
                | CastTarget::Dest(_)
                | CastTarget::Corpse(_)
                | CastTarget::Item(_) => {
                    return fail(self, cast_result::FAILED_BAD_IMPLICIT_TARGETS);
                }
            }
        }
        // Finisher combo gate after targets
        // (`CheckPower` :7108-7110 inside :5851;
        // EXC-GAT-4 CLOSED): a player finisher with an
        // explicitly selected unit target requires the
        // combo target to be that unit. Warriors read
        // `FAILED_BAD_TARGETS` (Overpower marking rides
        // the same path client-side, :7109). The gate
        // reads combo-target ONLY — no cast-time
        // reactive/deadline check (EXC-GAT-6 CLOSED by
        // 410-GAT-6): the 4s dodge window is enforced
        // purely by `update_reactives` expiry clearing
        // (`Unit.cpp:9496-9537`). Triggered casts
        // skip the gate (`CheckPower` :7105-7106
        // early-outs `m_IsTriggeredSpell`; EXC-GAT-5
        // CLOSED) — the guard is `!triggered` ONLY,
        // with no by-aura half (C++ checks the
        // triggered flag alone, so a non-triggered
        // by-aura cast still runs it).
        if !options.triggered && caster.is_player() && spell.needs_combo_points() {
            let explicit = matches!(
                spell.effects[0].implicit_target_a,
                tgt::UNIT_ENEMY
                    | tgt::UNIT_FRIEND
                    | tgt::UNIT
                    | tgt::UNIT_PARTY
                    | tgt::UNIT_FRIEND_CHAIN_HEAL
                    | tgt::LOCATION_CASTER_TARGET_POSITION
                    | tgt::UNIT_RAID
                    | tgt::UNIT_RAID_AND_CLASS
            );
            if explicit {
                let unit_target = match target {
                    CastTarget::Unit(g) => Some(g),
                    CastTarget::SelfCast
                    | CastTarget::Dest(_)
                    | CastTarget::Corpse(_)
                    | CastTarget::Item(_) => None,
                };
                let class = (self.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0) >> 8) & 0xFF;
                if unit_target != Some(self.combo_target(caster)) {
                    return fail(
                        self,
                        if class == 1 {
                            cast_result::FAILED_BAD_TARGETS
                        } else {
                            cast_result::FAILED_NO_COMBO_POINTS
                        },
                    );
                }
            }
        }
        // Deferred fallback for modes that never reach the
        // in-block arm: a non-unit-arm Unit+pending cast fails
        // LOWLEVEL here, as pre-fix (EXC-GAT-11 CLOSED).
        if lowlevel_fail {
            return fail(self, cast_result::FAILED_LOWLEVEL);
        }
        // Script check-cast hook (end of cast checks).
        if let Some(reason) = self.spell_script_on_check_cast(caster, &spell, target) {
            return fail(self, reason);
        }
        // Triggered casts keep their DBC cast time
        // (no triggered zeroing; the spell simply shows
        // no cast bar and ticks outside the current-cast
        // slot).
        let mut cast_time = {
            let raw = spell.cast_time_ms_for_rank(
                &self.stores.spells.tables,
                self.cast_time_rank(caster, &spell),
            );
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            {
                self.apply_spell_mod(
                    caster,
                    &spell,
                    spellmod::CASTING_TIME,
                    raw as f32,
                    true,
                    Some(&mut applied_mods),
                )
                .max(0.0) as u32
            }
        };
        // JEF-544: post-mod cast-speed scaling + ranged-slot `+500`
        // (`SpellEntry::GetCastTime`, `SpellEntry.cpp:493-509`).
        // Non-ability/non-tradeskill casts scale by the 1.12.1
        // `UNIT_MOD_CAST_SPEED` float; ability/tradeskill casts
        // that are ranged (and not auto-repeat) scale by the
        // ranged attack-speed pct instead; ranged-slot
        // non-autorepeat casts then add 500 ms. The `+500` rides
        // on a present DBC row (C++ returns 0 before it when the
        // row is missing, `:474-478`), and `IsAutoRepeat` is the
        // wand shape (`IsAutoRepeatRangedSpell`,
        // `SpellEntry.h:952`), already read as `autorepeat`
        // above. Triggered casts keep this full time (no
        // zeroing); the pending-list placement below is
        // unchanged (`Spell.cpp:3595-3607`).
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        {
            let ability_or_trade =
                spell.attributes & (SPELL_ATTR_IS_ABILITY | SPELL_ATTR_IS_TRADESKILL) != 0;
            let ranged = spell.attributes & SPELL_ATTR_USES_RANGED_SLOT != 0;
            if !ability_or_trade {
                let haste = self.unit_value_f32(caster, offsets::UNIT_MOD_CAST_SPEED);
                let haste = if haste > 0.0 { haste } else { 1.0 };
                cast_time = (cast_time as f32 * haste) as u32;
            } else if ranged && !autorepeat {
                let pct = self
                    .unit_base(caster)
                    .map_or(1.0, |u| u.mod_attack_speed_pct[2]);
                cast_time = (cast_time as f32 * pct) as u32;
            }
            if ranged
                && !autorepeat
                && self
                    .stores
                    .spells
                    .tables
                    .cast_times
                    .contains_key(&spell.casting_time_index)
            {
                cast_time = cast_time.saturating_add(500);
            }
        }
        // Script successful-start hook.
        self.spell_script_on_successful_start(caster, &spell, &mut cast_time);
        let position = self.unit_position(caster).unwrap_or_default();
        let from_proc = self.in_proc_cast;
        let (proc_attacker_flags, proc_victim_flags, can_trigger_procs) =
            crate::procs::spell_proc_context(
                &spell,
                options.triggered,
                from_proc,
                options.cast_item.is_some(),
                original_caster.is_some_and(ObjectGuid::is_game_object),
            );
        let mut cast = ActiveCast {
            spell_id,
            target,
            remaining_ms: i32::try_from(cast_time).unwrap_or(i32::MAX),
            total_ms: cast_time,
            triggered: options.triggered,
            triggered_by_aura: options.triggered_by_aura,
            delay_count: 0,
            channeled: spell.is_channeled(),
            channeling: false,
            channel_cost_ms: 1000,
            applied_mods,
            proc_attacker_flags,
            proc_victim_flags,
            can_trigger_procs,
            from_proc,
            cast_item: options.cast_item,
            custom_base_points: options.custom_base_points,
            triggered_by_aura_spell: options.triggered_by_aura_spell,
            triggered_by_spell: options.triggered_by_spell,
            script_effect_pick,
            position,
            original_caster,
        };
        if cast_time > 0 && !options.triggered {
            self.send_spell_start(caster, &cast, &spell);
        }
        // GCD at successful start (`Spell::prepare`,
        // `Spell.cpp:3593`: `SendSpellStart` then `AddGCD`
        // for every non-triggered cast). All failure gates
        // returned above, so reaching here arms exactly
        // once per cast — instants included — and
        // `execute_cast` no longer arms (EXC-GCD-1).
        // Faithful `AddGCD` port (`SpellCaster::AddGCD`
        // `SpellCaster.cpp:2111-2118` emplaces keyed by
        // `StartRecoveryCategory`; EXC-GCD-2 CLOSED): preserve an
        // ACTIVE same-category expiry (C++ `emplace` no-overwrite;
        // pinned by the GCD-4 latent pin in gate_trace_tests),
        // overwrite when expired-or-absent (swept observable).
        // Legacy scalar tracks the map max for golden
        // observability + holdout reads.
        if !options.triggered && spell.start_recovery_time > 0 {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let modded = self
                .apply_spell_mod(
                    caster,
                    &spell,
                    spellmod::GLOBAL_COOLDOWN,
                    spell.start_recovery_time as f32,
                    true,
                    Some(&mut cast.applied_mods),
                )
                .max(0.0);
            // EXC-GCD-3 CLOSED (JEF-557 GCD-3): haste-scale then
            // clamp to [1000, 1500], faithful to `Player::AddGCD`
            // (`Player.cpp:21842-21851`). The gate reads the modded
            // value exactly as C++ does (post-`ApplySpellMod`
            // `gcdDuration == 1500`): global category
            // (`SPELLCATEGORY_GLOBAL = 133`, `SpellDefines.h:1153`),
            // non-melee / non-ranged (`SPELL_DAMAGE_CLASS_MELEE = 2`,
            // `SPELL_DAMAGE_CLASS_RANGED = 3`, `SpellDefines.h:190-191`),
            // no `SPELL_ATTR_USES_RANGED_SLOT` (0x2, `:778`), no
            // `SPELL_ATTR_IS_ABILITY` (0x10, `:781`). Haste is the
            // 1.12.1 `GetFloatValue(UNIT_MOD_CAST_SPEED)` pin
            // (`UpdateFields_1_12_1.h:90`, float; the `> 1.11.2`
            // arm — the `else` int-percent arm is a dead branch at
            // this pin). Players-only: creature GCDs ride
            // `SpellCaster::AddGCD` (`SpellCaster.cpp:2111-2118`)
            // with no haste. A non-positive read (missing record)
            // fails open to 1.0 so default fixtures stay exact.
            let mut gcd = modded as u32;
            if spell.start_recovery_category == SPELLCATEGORY_GLOBAL
                && gcd == 1500
                && caster.is_player()
                && spell.dmg_class != dmg_class::MELEE
                && spell.dmg_class != dmg_class::RANGED
                && spell.attributes & SPELL_ATTR_USES_RANGED_SLOT == 0
                && spell.attributes & SPELL_ATTR_IS_ABILITY == 0
            {
                let haste = self.unit_value_f32(caster, offsets::UNIT_MOD_CAST_SPEED);
                let haste = if haste > 0.0 { haste } else { 1.0 };
                #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                {
                    gcd = ((gcd as f32 * haste) as u32).clamp(1000, 1500);
                }
            }
            // EXC-GCD-4 CLOSED (JEF-558): `Player::AddGCD` subtracts
            // the map update interval, min 1 (`Player.cpp:21856-21860`;
            // packets are handled on map update, so the interval is
            // pre-deducted). Creatures ride `SpellCaster::AddGCD`
            // with no subtraction (`SpellCaster.cpp:2111-2118`). A
            // duration modded to zero skips the subtraction and
            // records `now` exactly as before (the `< 1` early
            // return's observable outcome; EXC-GCD-6 agreement
            // preserved).
            if caster.is_player() && gcd >= 1 {
                gcd = gcd.saturating_sub(MAP_UPDATE_INTERVAL_MS).max(1);
            }
            let until = self.now_ms + gcd;
            let gcd_cat = spell.start_recovery_category;
            let now = self.now_ms;
            if let Some(u) = self.unit_base_mut(caster) {
                let exp = match u.gcd_map.get(&gcd_cat) {
                    Some(active) if *active > now => *active,
                    _ => {
                        u.gcd_map.insert(gcd_cat, until);
                        until
                    }
                };
                u.gcd_until_ms = u.gcd_until_ms.max(exp);
            }
        }
        // Slot placement: a triggered non-channeled
        // cast never occupies the current-cast slot —
        // timer 0 executes in this call point, timer > 0
        // ticks on the pending list. Channeled casts
        // take the slot.
        if options.triggered && !cast.channeled {
            if cast_time == 0 {
                self.execute_cast(caster, cast);
            } else {
                self.pending_triggered.push((caster, cast));
            }
            return CastOutcome::Started;
        }
        // Next-swing queue (`Spell::GetCurrentContainer`,
        // `Spell.cpp:7676-7679` → `CURRENT_MELEE_SPELL`;
        // JEF-474 slice A): a non-triggered next-swing
        // cast queues into the per-unit melee slot and
        // returns `Started` with no execution — power
        // was checked above and is taken at fire time
        // (`TakePower` in `Spell::cast`, `:3819`), and
        // the GCD was already armed at successful start.
        // Re-queueing replaces the occupant
        // (`SetCurrentCastedSpell` interrupts the old
        // slot content).
        if spell.attributes & (SPELL_ATTR_ON_NEXT_SWING | SPELL_ATTR_ON_NEXT_SWING_NO_DAMAGE) != 0 {
            self.melee_spells.insert(caster, cast);
            return CastOutcome::Started;
        }
        self.casts.insert(caster, cast);
        if cast_time == 0 {
            self.update_cast(caster, 0);
        }
        CastOutcome::Started
    }

    /// Cast-spell with an explicit original caster,
    /// used by the spirit-healer gossip arm.
    pub fn cast_spell_with_original_caster(
        &mut self,
        caster: ObjectGuid,
        original_caster: ObjectGuid,
        spell_id: u32,
        target: CastTarget,
        options: CastOptions,
    ) -> CastOutcome {
        let previous = self.next_original_caster.replace(original_caster);
        let outcome = self.cast_spell(caster, spell_id, target, options);
        if self.next_original_caster == Some(original_caster) {
            self.next_original_caster = previous;
        }
        outcome
    }

    /// Skinning branch: runs before every other
    /// target check — corpses fail the alive gate below
    /// by definition. The spell range still applies
    /// (range is checked at cast; loot send skips it
    /// for skinning). Returns `None` for non-skinning
    /// spells.
    #[allow(clippy::too_many_arguments)] // gated target context + cast item (GAT-16a)
    fn check_skinning_target(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
        applied_mods: &mut Vec<(u32, u8)>,
        triggered: bool,
        triggered_by_spell: u32,
        cast_item: Option<CastItemCtx>,
    ) -> Option<CastOutcome> {
        if !spell.effects.iter().any(|e| e.effect == effect::SKINNING) {
            return None;
        }
        let CastTarget::Unit(victim) = target else {
            return Some(CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS));
        };
        if self.unit_position(victim).is_none() {
            return Some(CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS));
        }
        // Alive-state for death-only skinning
        // (`Spell.cpp:5593-5594` + `:5706`, EXC-GAT-17
        // CLOSED): the oracle's unit block runs ahead
        // of the skinning effect arm (`:6069`), so a
        // death-only skinning shape (real 8613 carries
        // `Targets = UNIT|UNIT_DEAD`) on a living
        // victim fails `TARGET_NOT_DEAD`
        // non-triggered, `BAD_TARGETS` triggered.
        // Other shapes fall through to the loot arm
        // below (plain-shape dead victims reach it
        // where C++ `:5706` reads 10 — residual; the
        // production shape is death-only, so the
        // observable behavior matches).
        if spell.is_death_only_spell() && self.unit_base(victim).is_some_and(UnitBase::is_alive) {
            return Some(CastOutcome::Failed(if triggered {
                cast_result::FAILED_BAD_TARGETS
            } else {
                cast_result::FAILED_TARGET_NOT_DEAD
            }));
        }
        // Corrected range arm (EXC-GAT-25 shape (b),
        // the diverged counterpart of the `CheckRange`
        // generic max, `Spell.cpp:6982-7014`, for the
        // rangeIndex-12 row (min 0 / max 5): modded max
        // + the strict bonus (+1.25 player, +0
        // creature) + ability leeway, against the 3D
        // combat distance (reuses `combat_distance`).
        // Triggered casts keep the arm (pre-existing
        // residue: triggered runs range).
        let strict_bonus = if caster.is_player() {
            STRICT_PLAYER_RANGE_BONUS
        } else {
            0.0
        };
        let max_range = self.apply_spell_mod(
            caster,
            spell,
            spellmod::RANGE,
            spell.range_max(&self.stores.spells.tables),
            false,
            Some(applied_mods),
        ) + strict_bonus
            + self.leeway_bonus_range_ability(caster, victim);
        let dist = self.combat_distance(caster, victim);
        if dist > max_range {
            return Some(CastOutcome::Failed(cast_result::FAILED_OUT_OF_RANGE));
        }
        if let Some(reason) = self.skinning_cast_error(caster, victim, triggered) {
            return Some(CastOutcome::Failed(reason));
        }
        // Reagents before the skinning pass (round-trip:
        // pre-fix head reagents ran for every non-passive
        // cast; the arm returns Started outright, so items
        // run here or they are skipped).
        let reagent_opts = CastOptions {
            triggered,
            cast_item,
            triggered_by_spell,
            ..Default::default()
        };
        if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
            return Some(CastOutcome::Failed(reason));
        }
        Some(CastOutcome::Started)
    }

    /// Pickpocket branch: the victim-side pockets
    /// check. The alive/range/hostile gates stay in the
    /// generic unit arm below; this returns `None` for
    /// non-pickpocket spells and for victims that pass.
    /// Explicit non-goal: no in-combat gate (compiled
    /// out at 5875, 1.12.1 — usable in combat while
    /// stealthed).
    fn check_pickpocket_target(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) -> Option<CastOutcome> {
        if !spell.effects.iter().any(|e| e.effect == effect::PICKPOCKET) {
            return None;
        }
        let CastTarget::Unit(victim) = target else {
            return Some(CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS));
        };
        if let Some(reason) = self.pickpocket_cast_error(caster, victim) {
            return Some(CastOutcome::Failed(reason));
        }
        None
    }

    /// Skin-player-corpse branch: the effect carries
    /// its own corpse/dead-player resolution and has no
    /// range/LOS corpse gate — every other check (alive
    /// gates, range) would reject the corpse guid or the
    /// dead player, so the branch accepts any unit
    /// target here.
    fn check_insignia_target(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
        triggered: bool,
        triggered_by_spell: u32,
        cast_item: Option<CastItemCtx>,
    ) -> Option<CastOutcome> {
        if !spell
            .effects
            .iter()
            .any(|e| e.effect == effect::SKIN_PLAYER_CORPSE)
        {
            return None;
        }
        let CastTarget::Unit(_) = target else {
            return Some(CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS));
        };
        // Reagents before the insignia pass (round-trip:
        // same unconditional-items rule as skinning).
        let reagent_opts = CastOptions {
            triggered,
            cast_item,
            triggered_by_spell,
            ..Default::default()
        };
        if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
            return Some(CastOutcome::Failed(reason));
        }
        Some(CastOutcome::Started)
    }

    /// Spell-loot victim gates (skinning + pickpocket +
    /// insignia): run before every other target check —
    /// corpses fail the alive gate below by definition,
    /// and the pickpocket pockets check keys on the
    /// victim only. Returns `None` for other spells and
    /// passing victims.
    #[allow(clippy::too_many_arguments)] // gated loot context + cast item (GAT-16a)
    fn check_spell_loot_target(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
        applied_mods: &mut Vec<(u32, u8)>,
        triggered: bool,
        triggered_by_spell: u32,
        cast_item: Option<CastItemCtx>,
    ) -> Option<CastOutcome> {
        if let Some(outcome) = self.check_insignia_target(
            caster,
            spell,
            target,
            triggered,
            triggered_by_spell,
            cast_item,
        ) {
            return Some(outcome);
        }
        if let Some(outcome) = self.check_pickpocket_target(caster, spell, target) {
            return Some(outcome);
        }
        self.check_skinning_target(
            caster,
            spell,
            target,
            applied_mods,
            triggered,
            triggered_by_spell,
            cast_item,
        )
    }

    #[allow(clippy::too_many_lines)] // one check-target path
    /// Pet-target arm (`Spell.cpp:5679-5700`, D1):
    /// `Some(failure)` fails the cast, `None` passes.
    /// The charm fallback has no Rust runtime
    /// (recorded deviation).
    fn check_caster_pet_target(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        triggered_by_aura: bool,
    ) -> Option<CastOutcome> {
        let silent = || {
            CastOutcome::Failed(if triggered_by_aura {
                cast_result::FAILED_DONT_REPORT
            } else {
                cast_result::FAILED_NO_PET
            })
        };
        let Some(pet) = self.pet_of(caster) else {
            return Some(silent());
        };
        if !self.unit_is_alive(pet) {
            return Some(if triggered_by_aura {
                CastOutcome::Failed(cast_result::FAILED_DONT_REPORT)
            } else {
                CastOutcome::Failed(cast_result::FAILED_TARGETS_DEAD)
            });
        }
        if !spell.ignore_line_of_sight() && !self.unit_los_clear(pet, caster) {
            return Some(CastOutcome::Failed(cast_result::FAILED_LINE_OF_SIGHT));
        }
        None
    }

    /// Behind-only predicate (`IsBehindTarget`,
    /// `Unit.cpp:3025-3038`): strict victim-facing — a
    /// creature whose current victim is the caster
    /// counts as facing it unless incapacitated or
    /// itself casting; otherwise the PI arc decides.
    /// Shared by the explicit-unit arm and the (G)
    /// gate below (EXC-GAT-8 CLOSED).
    fn is_behind_unit_target(&self, caster: ObjectGuid, victim: ObjectGuid) -> bool {
        let flags = self.unit_value_u32(victim, offsets::UNIT_FIELD_FLAGS);
        let incapacitated = flags
            & (UNIT_FLAG_STUNNED | UNIT_FLAG_CONFUSED | UNIT_FLAG_FLEEING | UNIT_FLAG_POSSESSED)
            != 0
            || self.unit_base(victim).is_some_and(|u| {
                u.has_unit_state(mangos_entities::unit::UNIT_STATE_CAN_NOT_REACT_OR_LOST_CONTROL)
            });
        let creature_facing_caster = self.creatures.contains_key(&victim)
            && self.unit_base(victim).and_then(|u| u.melee_victim) == Some(caster)
            && !self.casts.contains_key(&victim)
            && !incapacitated;
        !creature_facing_caster && !self.has_in_arc(victim, caster, std::f32::consts::PI)
    }

    /// `SendInterrupted(2)` (`Spell.cpp:4905-4914`):
    /// `SMSG_SPELL_FAILED_OTHER` to the set — raw
    /// caster guid + spell id, no arg word. Fires
    /// unguarded: triggered behind-failures broadcast
    /// too, as in the oracle (EXC-GAT-8 CLOSED).
    fn send_spell_failed_other(&mut self, caster: ObjectGuid, spell_id: u32) {
        let mut payload = PacketWriter::new();
        payload.write_u64_le(caster.raw());
        payload.write_u32_le(spell_id);
        let packet = WorldPacket::with_body(op::SMSG_SPELL_FAILED_OTHER, payload.into_vec());
        self.broadcast_movement(caster, &packet);
    }

    #[allow(clippy::too_many_lines)] // one target-validation path
    #[allow(clippy::too_many_arguments)] // target context + reagents trigger (GAT-4) + downrank-miss flag (GAT-11)
    pub(crate) fn check_target(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
        applied_mods: &mut Vec<(u32, u8)>,
        triggered: bool,
        triggered_by_aura: bool,
        triggered_by_spell: u32,
        lowlevel_pending: bool,
        cast_item: Option<CastItemCtx>,
    ) -> CastOutcome {
        if let Some(outcome) = self.check_spell_loot_target(
            caster,
            spell,
            target,
            applied_mods,
            triggered,
            triggered_by_spell,
            cast_item,
        ) {
            return outcome;
        }
        // Resurrect corpse arm (`Spell.cpp:5907-5920`):
        // a corpse target must resolve to a corpse on
        // this map, then the LOS arm runs. There is no
        // range arm: corpse casts carry no unit target
        // (`setCorpseTarget` touches only the corpse
        // guid, `Spell.cpp:128`) and no dest flag, so
        // `CheckRange` cannot fire (EXC-GAT-25 CLOSED).
        // Unit/self shapes keep the generic arms below
        // (the effect itself no-ops on living targets).
        if spell
            .effects
            .iter()
            .any(|e| matches!(e.effect, effect::RESURRECT | effect::RESURRECT_NEW))
            && let CastTarget::Corpse(corpse_guid) = target
        {
            if !self.corpses.contains_key(&corpse_guid) {
                return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
            }
            // Resurrect-corpse LOS (`Spell.cpp:5916`):
            // the corpse must be in LOS of the caster
            // unless the spell ignores LOS.
            if !spell.ignore_line_of_sight() && !self.corpse_los_clear(corpse_guid, caster) {
                return CastOutcome::Failed(cast_result::FAILED_LINE_OF_SIGHT);
            }
            // Reagents before the resurrect pass
            // (round-trip: same unconditional-items rule;
            // the arm returns Started outright).
            let reagent_opts = CastOptions {
                triggered,
                cast_item,
                triggered_by_spell,
                ..Default::default()
            };
            if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
                return CastOutcome::Failed(reason);
            }
            return CastOutcome::Started;
        }
        // Pet-target presence/vitality/LOS (`Spell.cpp:5679-5700`,
        // D1): any effect aimed at the caster's pet needs a
        // living pet in LOS unless the spell ignores LOS. The
        // charm fallback (`GetCharm`) has no Rust runtime
        // (recorded deviation). Aura-triggered casts fail
        // silently (`DONT_REPORT`), like the oracle.
        if spell
            .effects
            .iter()
            .any(|e| e.implicit_target_a == tgt::UNIT_CASTER_PET)
            && let Some(pet_outcome) =
                self.check_caster_pet_target(caster, spell, triggered_by_aura)
        {
            return pet_outcome;
        }
        // Per-effect mode dispatch (EXC-GAT-34 CLOSED):
        // C++ validates per-effect loops over
        // `EffectImplicitTargetA` (pet/alive `:5677-5708`,
        // hostile/friendly `:5726-5748`) and ranges any
        // non-caster unit target (`CheckRange`,
        // `:6936-7030`), so a caster-mode effect 0 no
        // longer hides a later explicit-unit effect. The
        // first live effect still supplies the collapsed
        // mode for the caster/dest/script arms and for
        // self/non-unit targets (C++ `non_caster_target`,
        // `:5611`, skips those validations on self
        // casts); a non-caster unit target with any live
        // explicit-unit effect routes to the explicit-unit
        // arm under the first such effect's mode.
        // Multi-explicit polarity past the first explicit
        // mode keeps the first-mode read (named residual;
        // no staged shape distinguishes, U-GAT-2 owns the
        // real-spell scan).
        let first_mode = spell
            .effects
            .iter()
            .find(|e| e.effect != effect::NONE)
            .map_or(tgt::UNIT_CASTER, |e| e.implicit_target_a);
        let first_explicit_mode = spell
            .effects
            .iter()
            .find(|e| {
                e.effect != effect::NONE
                    && matches!(
                        e.implicit_target_a,
                        tgt::UNIT_ENEMY
                            | tgt::UNIT_FRIEND
                            | tgt::UNIT
                            | tgt::UNIT_FRIEND_CHAIN_HEAL
                            | tgt::UNIT_RAID
                            | tgt::UNIT_RAID_AND_CLASS
                            | tgt::UNIT_SCRIPT_NEAR_CASTER
                            | tgt::LOCATION_CASTER_TARGET_POSITION
                            | tgt::UNIT_PARTY
                    )
            })
            .map(|e| e.implicit_target_a);
        let mode = match target {
            CastTarget::Unit(victim) if victim != caster && first_explicit_mode.is_some() => {
                first_explicit_mode.unwrap_or(first_mode)
            }
            _ => first_mode,
        };
        // (G) behind gate for non-explicit modes
        // (EXC-GAT-8 CLOSED): C++ `:5576` runs the
        // unit block for ANY unit target, so a
        // behind-only spell with a caster/dest/script
        // mode fails 51 + the `FAILED_OTHER`
        // broadcast here — after loot/resurrect/pet,
        // before the mode dispatch (hence still
        // before reagents/range). Residuals: no
        // immunity runs before it on these modes
        // (the oracle fails 103 first, `:5768`);
        // skinning/insignia Started-outright shapes
        // skip it (unstaged combination;
        // pickpocket/pet-pass fall through to it).
        if !matches!(
            mode,
            tgt::UNIT_ENEMY
                | tgt::UNIT_FRIEND
                | tgt::UNIT
                | tgt::UNIT_FRIEND_CHAIN_HEAL
                | tgt::UNIT_RAID
                | tgt::UNIT_RAID_AND_CLASS
                | tgt::UNIT_SCRIPT_NEAR_CASTER
                | tgt::LOCATION_CASTER_TARGET_POSITION
                | tgt::UNIT_PARTY
        ) && let CastTarget::Unit(victim) = target
            && spell.is_from_behind_only()
            && !self.is_behind_unit_target(caster, victim)
        {
            self.send_spell_failed_other(caster, spell.id);
            return CastOutcome::Failed(cast_result::FAILED_NOT_BEHIND);
        }
        // Target mode 0 (NONE in DBC) behaves as
        // caster-targeted for check purposes.
        match mode {
            0 | tgt::UNIT_CASTER
            | tgt::UNIT_CASTER_MASTER
            | tgt::UNIT_CASTER_PET
            | tgt::ENUM_UNITS_PARTY_WITHIN_CASTER_RANGE
            | tgt::UNIT_FRIEND_AND_PARTY
            // Destination-at-caster spells (summons):
            // the destination is the caster position in
            // the subset, so no unit target is required.
            // Caster-centered AoE enumerations likewise
            // start (victim expansion is a recorded
            // gap; effects land on the caster target
            // slot). Unit-caster-master (Sacrifice)
            // resolves to the owner or nothing at fill
            // time with no check-time failure; the
            // caster's pet likewise starts while
            // execution resolves the pet server-side.
            // Player master/pet casts collect on the
            // caster/pet respectively.
            | tgt::LOCATION_CASTER_DEST
            | tgt::LOCATION_UNIT_MINION_POSITION
            | tgt::LOCATION_CASTER_SRC
            // Directional caster locations (Portal's
            // door at front): the destination is
            // computed server-side from caster position
            // + orientation, so no explicit target is
            // required and the check passes.
            | tgt::LOCATION_CASTER_FRONT
            | tgt::LOCATION_CASTER_BACK
            | tgt::LOCATION_CASTER_LEFT
            | tgt::LOCATION_CASTER_RIGHT
            | tgt::LOCATION_CASTER_FRONT_LEFT
            | tgt::LOCATION_CASTER_FRONT_RIGHT
            | tgt::LOCATION_CASTER_BACK_LEFT
            | tgt::LOCATION_CASTER_BACK_RIGHT
            | tgt::LOCATION_CASTER_FRONT_LEAP
            | tgt::ENUM_UNITS_ENEMY_IN_CONE
            // Script AoE at the caster: no explicit
            // target is required; victim selection runs
            // at fill time under script-target bounds.
            | tgt::ENEMY_AOE_AT_SRC_LOC_SCRIPT
            // S9c shapes: the 54 cone shares the 24
            // check; party/raid/self-range shapes are
            // caster-centered; the oracle-empty shapes
            // (11/19/58/59/62/63) start with no
            // victims.
            | tgt::ENUM_UNITS_ENEMY_IN_CONE_54
            | tgt::ENUM_UNITS_PARTY_AOE_AT_SRC_LOC
            | tgt::ENUM_UNITS_PARTY_AOE_AT_DEST_LOC
            | tgt::ENUM_UNITS_RAID_WITHIN_CASTER_RANGE
            | tgt::ENUM_UNITS_ENEMY_WITHIN_CASTER_RANGE
            // Chain near-caster selects (S9x1): the
            // initial target is picked server-side, so
            // no explicit target is required; mode 4 has
            // no fill case and lands on nobody.
            | tgt::UNIT_ENEMY_NEAR_CASTER
            | tgt::UNIT_FRIEND_NEAR_CASTER
            | tgt::UNIT_NEAR_CASTER
            | tgt::UNIT_RAID_NEAR_CASTER
            | tgt::ENUM_UNITS_FRIEND_IN_CONE
            | tgt::PLAYER_RAID_NYI
            | tgt::TARGET_UNK_19
            | tgt::LOCATION_UNIT_POSITION => {
                // Reagents for caster-centered modes
                // (EXC-GAT-4 CLOSED: targets-first; no
                // target arms or range here, so the
                // check runs before the pass-through).
                let reagent_opts = CastOptions {
                    triggered,
                    cast_item,
                    triggered_by_spell,
                    ..Default::default()
                };
                if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
                    return CastOutcome::Failed(reason);
                }
                CastOutcome::Started
            }
            // Ground enumerations: destination comes
            // from the client (or the caster for
            // scripted casts); range gates to the
            // destination. The fishing spot rides along:
            // the client sends the bobber destination
            // and the water gate runs in the effect
            // itself, so a non-dest target starts
            // unchecked here and the radius branch
            // places it there.
            tgt::ENUM_UNITS_ENEMY_AOE_AT_DEST_LOC
            | tgt::ENUM_UNITS_FRIEND_AOE_AT_DEST_LOC
            | tgt::ENUM_UNITS_ENEMY_AOE_AT_SRC_LOC
            | tgt::ENUM_UNITS_FRIEND_AOE_AT_SRC_LOC
            | tgt::ENUM_UNITS_ENEMY_AOE_AT_DYNOBJ_LOCATION
            | tgt::ENUM_UNITS_FRIEND_AOE_AT_DYNOBJ_LOCATION
            // S9c: the dest script AoE (8) and the
            // database-dest B-combos (17) range-gate a
            // client dest the same way; other targets
            // start and center server-side.
            | tgt::ENUM_UNITS_SCRIPT_AOE_AT_DEST_LOC
            | tgt::LOCATION_DATABASE
            | tgt::LOCATION_CASTER_FISHING_SPOT => {
                // Dest LOS first (JEF-578, oracle-verbatim):
                // C++ runs the `:5797` LOS block before
                // `CheckItems` (`:5826`) and `CheckRange`
                // (`:5837`), so a both-out-of-range-and-blocked
                // dest cast fails 42, and a reagent-missing
                // blocked dest cast fails 42 too. Guarded on
                // `Dest` + all-nonzero coords + player caster +
                // no-LOS-ignore; unguarded by triggered or
                // aura-triggered (`:5797` sits outside the
                // `:5833` skip).
                if let CastTarget::Dest(pos) = target {
                    if pos.x != 0.0 && pos.y != 0.0 && pos.z != 0.0
                        && caster.is_player()
                        && !spell.ignore_line_of_sight()
                        && !self.point_los_clear(caster, pos.x, pos.y, pos.z + 2.0)
                    {
                        return CastOutcome::Failed(cast_result::FAILED_LINE_OF_SIGHT);
                    }
                }
                // Reagents before dest range (EXC-GAT-4
                // CLOSED: items-before-range preserved;
                // the LOS arm above runs first per JEF-578).
                let reagent_opts = CastOptions {
                    triggered,
                    cast_item,
                    triggered_by_spell,
                    ..Default::default()
                };
                if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
                    return CastOutcome::Failed(reason);
                }
                if let CastTarget::Dest(pos) = target {
                    // Unset-dest skip (`CheckRange`,
                    // `Spell.cpp:7017`): the dest range arms
                    // run only when ALL THREE dest
                    // coords are nonzero. A zero in any
                    // slot (incl. the all-zero shape)
                    // skips range (the `:5797` LOS arm above
                    // carries the same nonzero condition) —
                    // the cast starts. (Retires the D6 note: a
                    // `Dest` target CAN carry zero
                    // coords.)
                    if pos.x != 0.0 && pos.y != 0.0 && pos.z != 0.0 {
                        // Triggered and aura-triggered
                        // casts skip the dest range arms
                        // with the rest of `CheckRange`
                        // (`Spell.cpp:5833-5835`); the LOS
                        // arm above stays unguarded
                        // (`:5797` sits outside the skip).
                        let check_range = !triggered && !triggered_by_aura;
                        // Dest range arm (`:7017-7023`,
                        // strict cast-time shape): the
                        // modded max plus the shared
                        // `:6995` range bonus (strict
                        // +1.25 player / +0 creature;
                        // the leeway term reads 0 with
                        // no unit target,
                        // `Object.cpp:1761-1771`),
                        // against the 3D center distance
                        // widened by the caster bounding
                        // radius (`IsWithinDist3d`,
                        // `Object.cpp:1578-1587`).
                        // Compared as squares, verbatim:
                        // strict-`<` fails equality on
                        // the max side.
                        let strict_bonus = if caster.is_player() {
                            STRICT_PLAYER_RANGE_BONUS
                        } else {
                            0.0
                        };
                        let radius = self.bounding_radius_of(caster);
                        let max_range = self.apply_spell_mod(
                            caster,
                            spell,
                            spellmod::RANGE,
                            spell.range_max(&self.stores.spells.tables),
                            false,
                            Some(applied_mods),
                        ) + strict_bonus
                            + radius;
                        let Some(cpos) = self.unit_position(caster) else {
                            return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                        };
                        let dx = cpos.x - pos.x;
                        let dy = cpos.y - pos.y;
                        let dz = cpos.z - pos.z;
                        let dist_sq = dx * dx + dy * dy + dz * dz;
                        if check_range && dist_sq >= max_range * max_range {
                            return CastOutcome::Failed(cast_result::FAILED_OUT_OF_RANGE);
                        }
                        // Dest min gate (`:7021-7022`):
                        // inside the DBC min fails
                        // `TOO_CLOSE`, measured by the
                        // same `IsWithinDist3d` (caster
                        // radius included; the `:7016`
                        // TODO questions it, behavior
                        // kept). Equality passes
                        // (strict-`<`).
                        let raw_min = spell.range_min(&self.stores.spells.tables);
                        if check_range && raw_min > 0.0 {
                            let min_dist = raw_min + radius;
                            if dist_sq < min_dist * min_dist {
                                return CastOutcome::Failed(cast_result::FAILED_TOO_CLOSE);
                            }
                        }
                        // (Ground-destination LOS ran above
                        // reagents per JEF-578; nothing
                        // follows the min gate.)
                    }
                }
                CastOutcome::Started
            }
            // Script-near-caster shapes (46, D37(1); 40, S12 GO
            // entity, D37(3)): rowless casts fail closed
            // (`CheckScriptTargeting`, `Spell.cpp:650-665`,
            // cast fails `:2936-2943`); with rows the cast starts
            // and the fill resolves the nearest row (creature rows
            // ride the unit victims; GO rows resolve via
            // `nearest_script_target_go` — GO victims cannot ride
            // the unit victim list, see the narrowed remainder at
            // the victim fill).
            tgt::LOCATION_SCRIPT_NEAR_CASTER | tgt::GAMEOBJECT_SCRIPT_NEAR_CASTER => {
                if self.stores.spell_script_targets.get(spell.id).is_empty() {
                    return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                }
                // Reagents after the rows check
                // (EXC-GAT-4 CLOSED: targets-first for
                // script shapes).
                let reagent_opts = CastOptions {
                    triggered,
                    cast_item,
                    triggered_by_spell,
                    ..Default::default()
                };
                if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
                    return CastOutcome::Failed(reason);
                }
                CastOutcome::Started
            }
            // S9c single-select shapes (38/53) ride the
            // explicit-unit arm: without a unit target
            // the cast fails instead of hitting the
            // caster. The 38 shape additionally fails
            // closed with no script rows
            // (`CheckScriptTargeting`, `Spell.cpp:650-665`,
            // cast fails `:2936-2943`); the fill
            // validates the row entry match (S9d).
            tgt::UNIT_ENEMY | tgt::UNIT_FRIEND | tgt::UNIT | tgt::UNIT_FRIEND_CHAIN_HEAL | tgt::UNIT_RAID | tgt::UNIT_RAID_AND_CLASS | tgt::UNIT_SCRIPT_NEAR_CASTER | tgt::LOCATION_CASTER_TARGET_POSITION | tgt::UNIT_PARTY => {
                // Script-rows gate (EXC-GAT-34 dispatch feeds
                // this arm the first explicit-unit mode, so a
                // later 38 effect routes here): rowless casts
                // fail closed (`CheckScriptTargeting`,
                // `Spell.cpp:650-665`). Multi-explicit shapes
                // past the first explicit mode keep the
                // first-mode read (named residual; no staged
                // shape distinguishes, U-GAT-2 owns the
                // real-spell scan).
                if mode == tgt::UNIT_SCRIPT_NEAR_CASTER
                    && self.stores.spell_script_targets.get(spell.id).is_empty()
                {
                    return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                }
                // Null-unit skip (GAT-18 sub-item, ported
                // for the GAT-4 unmasking): C++ unit
                // checks run only `if (Unit* target...)`
                // (`Spell.cpp:5576`); a self cast with a
                // friendly explicit-unit mode (self is a
                // valid friendly unit) skips them and runs
                // items next, with range and power deciding
                // later. (Mode 35 (`UNIT_PARTY`) rides
                // this arm (EXC-GAT-20 CLOSED): 35 is
                // explicit-positive
                // (`SpellEntry.h:233-248`) and carries
                // client unit targets
                // (`Spell.cpp:2658-2662`), so self-35
                // skips like its friendly siblings.)
                // Mask-failure half (JEF-408): all other
                // null-unit shapes (enemy or neutral modes
                // with self, any mode with dest/corpse/item)
                // fail `BAD_TARGETS` — C++ skips the block
                // and the mask check fails 10
                // (`ValidateExplicitTargetMask`, `:5515`,
                // `:6798`; the full port stays GAT-30).
                // Triggered null-unit shapes skip both
                // guards and run items next, as above.
                let CastTarget::Unit(victim) = target else {
                    // Item-target route (CheckItems target-item
                    // arm, `Spell.cpp:7257-7271`): player casters
                    // of item-demanding spells run the gate's
                    // item arms next (`check_reagents` carries
                    // them at the oracle position); enchant
                    // spells (`ENCHANT_ITEM` / temporary,
                    // `:7395-7439`) route the same way even
                    // when demand-less — the oracle mask passes
                    // item-targeted enchants into `CheckItems`,
                    // where the enchant arms (not the
                    // demand-scoped target-item arm) decide.
                    // Anything else keeps the mask failure
                    // below (the oracle's non-player arm at
                    // `:7260` is unreachable behind
                    // `:7176-7178` — green-both probe — and
                    // demand-less non-enchant explicit-mode
                    // rows keep their `deny:10` pins, e.g.
                    // `itemcast:6/8` ids 265/267).
                    if let CastTarget::Item(_) = target
                        && caster.is_player()
                        && (spell.equipped_item_class != -1
                            || spell.effects.iter().any(|e| {
                                e.effect == effect::ENCHANT_ITEM
                                    || e.effect == effect::ENCHANT_ITEM_TEMPORARY
                                    || e.effect == effect::DISENCHANT
                            }))
                    {
                        let reagent_opts = CastOptions {
                            triggered,
                            cast_item,
                            triggered_by_spell,
                            ..Default::default()
                        };
                        if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
                            return CastOutcome::Failed(reason);
                        }
                        return CastOutcome::Started;
                    }
                    // Triggered null-unit skip (GAT-18 mask
                    // half): triggered casts skip mask
                    // validation (`:5515` sits inside the
                    // `:5498` non-triggered guard) and the
                    // unit block (`:5576` null guard), so a
                    // triggered null-unit shape runs items
                    // next like the friendly-self skip.
                    if triggered {
                        let reagent_opts = CastOptions {
                            triggered,
                            cast_item,
                            triggered_by_spell,
                            ..Default::default()
                        };
                        if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
                            return CastOutcome::Failed(reason);
                        }
                        return CastOutcome::Started;
                    }
                    let friendly_self = matches!(target, CastTarget::SelfCast)
                        && matches!(
                            mode,
                            tgt::UNIT_FRIEND
                                | tgt::UNIT_PARTY
                                | tgt::UNIT_FRIEND_CHAIN_HEAL
                                | tgt::UNIT_RAID
                                | tgt::UNIT_RAID_AND_CLASS
                        );
                    if !friendly_self {
                        return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                    }
                    let reagent_opts = CastOptions {
                        triggered,
                        cast_item,
                        triggered_by_spell,
                        ..Default::default()
                    };
                    if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
                        return CastOutcome::Failed(reason);
                    }
                    return CastOutcome::Started;
                };
                if self.unit_position(victim).is_none() {
                    return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                }
                let alive = self
                    .creatures
                    .get(&victim)
                    .is_some_and(|c| c.unit.is_alive())
                    || self
                        .players
                        .get(&victim)
                        .is_some_and(|p| p.player.unit.is_alive());
                // Death-only on the living
                // (`Spell.cpp:5593-5594`, EXC-GAT-17
                // CLOSED): a non-triggered death-only
                // spell on a living explicit-unit target
                // fails `TARGET_NOT_DEAD`, ahead of LOS
                // as in the oracle.
                if !triggered && alive && spell.is_death_only_spell() {
                    return CastOutcome::Failed(cast_result::FAILED_TARGET_NOT_DEAD);
                }
                // Unit LOS gate (`Spell.cpp:5621`): a
                // non-triggered cast on another unit
                // needs static-tree LOS unless the spell
                // ignores LOS. Self casts skip, as in the
                // oracle (`non_caster_target`; D5: the
                // `IsSpellWithCasterSourceTargetsOnly`
                // exemption (`SpellEntry.h:296`) needs no
                // counterpart — none of this arm's modes
                // (enemy/friendly/unit/party/chain/raid/38/53)
                // is a caster-source mode, so the
                // exemption can never fire here; proved
                // equivalent).
                if !triggered
                    && victim != caster
                    && !spell.ignore_line_of_sight()
                    && !self.unit_los_clear(caster, victim)
                {
                    return CastOutcome::Failed(cast_result::FAILED_LINE_OF_SIGHT);
                }
                // Auto-downrank miss (`Spell.cpp:5630-5635`):
                // no chain rank qualifies for the target's
                // level, so the requested spell fails
                // LOWLEVEL here, post-LOS/pre-alive —
                // before the `:5706+` alive/ctype/hostile/
                // immunity/behind/faces run (EXC-GAT-11
                // CLOSED).
                if lowlevel_pending {
                    return CastOutcome::Failed(cast_result::FAILED_LOWLEVEL);
                }
                // Alive-state (`CanTargetAliveState`,
                // `SpellEntry.h:883-889`, at
                // `Spell.cpp:5706`, EXC-GAT-17 CLOSED):
                // an explicit-unit victim that fails its
                // alive state fails `BAD_TARGETS` — dead
                // victims of plain spells (101 is the pet
                // arm's code, `:5700`), living victims of
                // triggered death-only casts. Death-only
                // and allow-dead shapes still pass on
                // dead victims (resurrection offers ride
                // the corpse arm above, untouched).
                if !spell.can_target_alive_state(alive) {
                    return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                }
                // Creature-type gate: explicit non-caster
                // targets only; players get the dedicated
                // reason.
                if victim != caster && !self.check_target_creature_type(spell, victim) {
                    return CastOutcome::Failed(if victim.is_player() {
                        cast_result::FAILED_TARGET_IS_PLAYER
                    } else {
                        cast_result::FAILED_BAD_TARGETS
                    });
                }
                // Positive-spell immunity gate
                // (`Spell.cpp:5768-5770`, EXC-GAT-19 CLOSED):
                // two-argument dispel-aware positivity plus
                // spell immunity only, running even on self
                // (`Unit.cpp:5604` ignores `castOnSelf`).
                // Damage immunity never denies here — it
                // misses at execution (`:1174` for
                // non-positive, plus the unguarded delayed
                // recheck `:1724`, both OUT of the gate
                // seam). Instant positive damage-only casts
                // therefore start and HIT (no execution
                // gate on the instant path); the delayed
                // shape is the named GAT-19 residual.
                if spell.is_positive_spell_for(!Self::is_hostile_pair(caster, victim))
                    && self.is_immune_to_spell(victim, spell, victim == caster)
                {
                    return CastOutcome::Failed(cast_result::FAILED_TARGET_AURASTATE);
                }
                // Target-faces-caster gate
                // (`Spell.cpp:5780`): the exact-attribute
                // shape (`Attributes == 0x150010`) fails
                // `SPELL_FAILED_NOT_INFRONT` unless the
                // unit target has the caster in its front
                // arc. Orientation only.
                if victim != caster
                    && spell.attributes == 0x0015_0010
                    && !self.has_in_arc(victim, caster, std::f32::consts::PI)
                {
                    return CastOutcome::Failed(cast_result::FAILED_NOT_INFRONT);
                }
                // Explicit-enemy hostility gate
                // (`IsExplicitNegativeTarget {6,53}`,
                // `SpellEntry.h:250-262`, via
                // `IsValidAttackTarget`,
                // `Object.cpp:3570-3635`, EXC-GAT-20
                // CLOSED): an enemy-mode spell at a
                // non-hostile unit fails `BAD_TARGETS`.
                // Reaction rides the kind-xor proxy (no
                // faction data); duel/PvP/FFA, neutral
                // at-war, and targetable refinements are
                // named residuals (no such state); the
                // self-deny matches `:3575-3576` (self
                // is never hostile, so the xor denies).
                // Explicit-enemy hostility gate
                // (`IsExplicitNegativeTarget {6,53}`,
                // `SpellEntry.h:250-262`, via the C++
                // `:5726-5748` loop as voted by the routed
                // mode): an enemy-mode spell at a
                // non-hostile unit fails `BAD_TARGETS`.
                // (EXC-GAT-34 dispatch supplies the first
                // explicit-unit mode; later-effect polarity
                // past the first explicit mode is the named
                // residual above.)
                if (mode == tgt::UNIT_ENEMY || mode == tgt::LOCATION_CASTER_TARGET_POSITION)
                    && !Self::is_hostile_pair(caster, victim)
                {
                    return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                }
                // Chain heal is an explicit friendly unit target:
                // the single-target component is the unit target.
                // Explicit-friendly hostility gate
                // (`IsExplicitPositiveTarget
                // {21,35,45,57,61}`, `SpellEntry.h:233-248`,
                // via `IsValidHelpfulTarget`,
                // `Object.cpp:3637-3674`, EXC-GAT-20
                // CLOSED): a friendly-mode spell at a
                // hostile unit fails `BAD_TARGETS`.
                // Reaction rides the kind-xor proxy (no
                // faction data); duel/FFA, targetable,
                // and self-flag refinements are named
                // residuals (the gate passes self pairs,
                // matching the oracle's `non_caster_target`
                // skip, `:5611`).
                // Explicit-friendly hostility gate
                // (`IsExplicitPositiveTarget
                // {21,35,45,57,61}`, `SpellEntry.h:233-248`,
                // via the C++ `:5726-5748` loop as voted by
                // the routed mode): a friendly-mode spell at
                // a hostile unit fails `BAD_TARGETS`.
                // (Later-effect polarity past the first
                // explicit mode is the named residual above.)
                if (mode == tgt::UNIT_FRIEND
                    || mode == tgt::UNIT_PARTY
                    || mode == tgt::UNIT_FRIEND_CHAIN_HEAL
                    || mode == tgt::UNIT_RAID
                    || mode == tgt::UNIT_RAID_AND_CLASS)
                    && Self::is_hostile_pair(caster, victim)
                {
                    return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                }
                // Pet/charmed-caster positivity rule
                // (`Spell.cpp:5752-5766`, EXC-GAT-20
                // CLOSED): an owned/charmed creature
                // casting a non-dispel NON-explicit-mode
                // spell must target the spell's own side
                // — a positive spell at a hostile unit
                // fails, as does a negative spell at a
                // friendly unit. Hostility rides the
                // kind-xor proxy (`IsHostileTo` /
                // `IsFriendlyTo` need faction data);
                // explicit modes skip (their arm above
                // already voted). Runs after immunity
                // per this seam's settled order (C++
                // runs it before `:5768`; the overlap
                // shape keeps the immunity code).
                // Pet/charmed-caster positivity rule: an
                // owned/charmed creature casting a
                // non-dispel NON-explicit-mode spell (C++
                // `explicit_target_mode` from the
                // `:5726-5748` loop over {21,35,45,57,61} +
                // {6,53}, read here off the routed mode —
                // later-effect polarity past the first
                // explicit mode is the named residual above).
                if !matches!(
                    mode,
                    tgt::UNIT_ENEMY
                        | tgt::UNIT_FRIEND
                        | tgt::UNIT_PARTY
                        | tgt::UNIT_FRIEND_CHAIN_HEAL
                        | tgt::UNIT_RAID
                        | tgt::UNIT_RAID_AND_CLASS
                        | tgt::LOCATION_CASTER_TARGET_POSITION
                ) && caster.is_creature_or_pet()
                    && self.unit_base(caster).is_some_and(|unit| {
                        let values = unit.world.object.values();
                        !values
                            .get_guid(offsets::UNIT_FIELD_SUMMONEDBY)
                            .is_empty()
                            || !values
                                .get_guid(offsets::UNIT_FIELD_CHARMEDBY)
                                .is_empty()
                    })
                    && !spell
                        .effects
                        .iter()
                        .any(|e| e.effect == effect::DISPEL)
                {
                    let hostile = Self::is_hostile_pair(caster, victim);
                    let positive = spell.is_positive_spell();
                    if (positive && hostile) || (!positive && !hostile) {
                        return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                    }
                }
                // Aura-bounced failure (`Spell.cpp:5576-5590`,
                // EXC-GAT-21 CLOSED): the scope is a non-AoE
                // aura application (`:5578`); positivity
                // gates ONLY the bounce arm (`:5581`, the
                // 0-arg read `SpellEntry.h:902`, unlike the
                // `:5768` two-arg arm). The bounce vote is
                // the same-chain vote UNION the spell-group
                // powerful list (which catches non-chain
                // shapes such as HoTs the vote skips). No
                // triggered exemption (`:5581` reads no
                // trigger flag). The interrupt arms follow
                // in oracle order, ungated by positivity.
                if spell
                    .effects
                    .iter()
                    .any(|e| e.effect == effect::APPLY_AURA)
                    && !spell.effects.iter().any(|e| {
                        SpellEntry::is_area_effect_target(e.implicit_target_a)
                            || SpellEntry::is_area_effect_target(e.implicit_target_b)
                    })
                {
                    if spell.is_positive_spell()
                        && (self.chain_rank_compare(victim, spell).0
                            || self.has_more_powerful_spell_active(victim, spell.id))
                    {
                        return CastOutcome::Failed(cast_result::FAILED_AURA_BOUNCED);
                    }
                    if spell.aura_interrupt_flags
                        & aura_interrupt_flag::SHAPESHIFTING_CANCELS
                        != 0
                        && self.is_shape_shifted(victim)
                    {
                        return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                    }
                    if spell.aura_interrupt_flags & aura_interrupt_flag::MOUNT_CANCELS != 0
                        && self.unit_base(victim).is_some_and(|u| {
                            u.world
                                .object
                                .values()
                                .get_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID)
                                != 0
                        })
                    {
                        return CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS);
                    }
                }
                // Behind-target gate (`Spell.cpp:5772-5777`,
                // EXC-GAT-8 CLOSED): a from-behind-only
                // spell fails `SPELL_FAILED_NOT_BEHIND`
                // unless the caster is behind the unit
                // target, and broadcasts
                // `SMSG_SPELL_FAILED_OTHER`
                // (`SendInterrupted(2)`, `:5775`). Runs
                // after the hostile-pair gate (so xor
                // fires first) and the bounce gate
                // (`:5581` precedes `:5772`), before
                // reagents (`:5828`); no triggered
                // skip, as in the oracle.
                if spell.is_from_behind_only()
                    && !self.is_behind_unit_target(caster, victim)
                {
                    self.send_spell_failed_other(caster, spell.id);
                    return CastOutcome::Failed(cast_result::FAILED_NOT_BEHIND);
                }
                // Reagents between the target arms and
                // the range tail (EXC-GAT-4 CLOSED:
                // targets-first per `CheckCast`
                // :5576-5800 before `CheckItems` :5828,
                // items-before-range preserved per
                // :5828 before `CheckRange` :5837).
                let reagent_opts = CastOptions {
                    triggered,
                    cast_item,
                    triggered_by_spell,
                    ..Default::default()
                };
                if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
                    return CastOutcome::Failed(reason);
                }
                // Next-swing spells skip the range/facing
                // tail (`Spell.cpp:6957`, D5).
                let next_swing = spell.attributes
                    & (SPELL_ATTR_ON_NEXT_SWING | SPELL_ATTR_ON_NEXT_SWING_NO_DAMAGE)
                    != 0;
                // Facing gate (`CheckRange`,
                // `Spell.cpp:6936-7013`, reached only
                // when `!(triggered||by_aura)` per
                // `Spell.cpp:5833-5835`): melee combat-range
                // spells (any caster) and
                // face-target-custom player casts need
                // the caster facing the target. Pure
                // orientation math (`is_facing_target`,
                // the `IsFacingTarget` parity) — never
                // conflated with vmap LOS.
                let need_face = !triggered
                    && !triggered_by_aura
                    && (spell.range_index == SPELL_RANGE_IDX_COMBAT
                        || (caster.is_player()
                            && spell.custom & SPELL_CUSTOM_FACE_TARGET != 0));
                // D4: combat-range facing fails before
                // range (`Spell.cpp:6961` precedes
                // `:7017`); non-combat keeps the
                // oracle's range-then-face order.
                if !next_swing
                    && victim != caster
                    && spell.range_index == SPELL_RANGE_IDX_COMBAT
                    && need_face
                    && !self.is_facing_target(caster, victim)
                {
                    return CastOutcome::Failed(cast_result::FAILED_UNIT_NOT_INFRONT);
                }
                // Range tail (`CheckRange`,
                // `Spell.cpp:6936-7026`, strict cast-time
                // arm — range checks never drop charges).
                // Combat-range spells route to the melee
                // reach check; all others use the generic
                // max/min arms. The GO arm (`:6997-7002`)
                // is excluded: `CastTarget` has no GO
                // variant (named residual). Triggered
                // and aura-triggered casts skip the
                // whole tail (`Spell.cpp:5833-5835`).
                let check_range = !triggered && !triggered_by_aura;
                if !next_swing && check_range {
                    if spell.range_index == SPELL_RANGE_IDX_COMBAT {
                        // Combat-range arm (`:6953-6976`;
                        // facing already checked above,
                        // D4): self casts pass (`:6957`),
                        // otherwise the strict-2D melee
                        // reach check with flat 1.0 +
                        // the `SPELLMOD_RANGE` diff at
                        // base 5.0 (`:6970-6971`;
                        // `ApplySpellMod` returns the
                        // diff, `Player.cpp:22196-22198`,
                        // so the Rust modded base minus
                        // 5.0 recovers it).
                        if victim != caster {
                            let modded = self.apply_spell_mod(
                                caster,
                                spell,
                                spellmod::RANGE,
                                ATTACK_DISTANCE,
                                false,
                                Some(applied_mods),
                            );
                            let flat_mod = 1.0 + (modded - ATTACK_DISTANCE);
                            if !self.can_reach_melee_spell_with_flat(caster, victim, flat_mod) {
                                return CastOutcome::Failed(cast_result::FAILED_OUT_OF_RANGE);
                            }
                        }
                    } else {
                        // Generic arm (`:6982-7014`):
                        // modded max + the strict bonus
                        // (+1.25 player, +0 creature) +
                        // the ability leeway, against the
                        // 3D combat distance; then the RAW
                        // DBC min, skipped for self casts
                        // (`target != m_caster`).
                        let strict_bonus = if caster.is_player() {
                            STRICT_PLAYER_RANGE_BONUS
                        } else {
                            0.0
                        };
                        let max_range = self.apply_spell_mod(
                            caster,
                            spell,
                            spellmod::RANGE,
                            spell.range_max(&self.stores.spells.tables),
                            false,
                            Some(applied_mods),
                        ) + strict_bonus
                            + self.leeway_bonus_range_ability(caster, victim);
                        let dist = self.combat_distance(caster, victim);
                        if dist > max_range {
                            return CastOutcome::Failed(cast_result::FAILED_OUT_OF_RANGE);
                        }
                        let raw_min = spell.range_min(&self.stores.spells.tables);
                        if victim != caster && raw_min > 0.0 && dist < raw_min {
                            return CastOutcome::Failed(cast_result::FAILED_TOO_CLOSE);
                        }
                    }
                }
                if !next_swing
                    && victim != caster
                    && spell.range_index != SPELL_RANGE_IDX_COMBAT
                    && need_face
                    && !self.is_facing_target(caster, victim)
                {
                    return CastOutcome::Failed(cast_result::FAILED_UNIT_NOT_INFRONT);
                }
                CastOutcome::Started
            }
            _ => {
                // Reagents before the unknown-mode fail
                // (preserves the head order for the
                // Rust-only arm; no oracle order).
                let reagent_opts = CastOptions {
                    triggered,
                    cast_item,
                    triggered_by_spell,
                    ..Default::default()
                };
                if let Some(reason) = self.check_reagents(caster, spell, target, &reagent_opts) {
                    return CastOutcome::Failed(reason);
                }
                CastOutcome::Failed(cast_result::FAILED_UNKNOWN)
            }
        }
    }

    /// 1.12.1 `Spell::WriteSpellGoTargets` miss list: per miss
    /// entry the target guid + miss-condition byte, plus a
    /// trailing `reflectResult` byte when the condition is
    /// `SPELL_MISS_REFLECT` (`Spell.cpp:4770-4775`). The third
    /// tuple element carries that byte; the cast path produces
    /// it from the victim's reflect chance (computed at
    /// `Spell.cpp:1119-1140`), so a missing value falls back
    /// to the oracle default `SPELL_MISS_NONE`
    /// (`Spell.cpp:1145-1146`).
    pub(crate) fn write_go_miss_list(
        payload: &mut PacketWriter,
        misses: &[(ObjectGuid, u8, Option<u8>)],
    ) {
        for (target, condition, reflect) in misses {
            payload.write_u64_le(target.raw());
            payload.write_u8(*condition);
            if *condition == SPELL_MISS_REFLECT {
                payload.write_u8(reflect.unwrap_or(SPELL_MISS_NONE));
            }
        }
    }

    fn targets_write(target: CastTarget, _caster: ObjectGuid, payload: &mut PacketWriter) {
        // Cast-target write subset: u16 mask, with the
        // target bytes each mask arm implies. Unit and
        // corpse targets append a packed guid; the
        // destination appends three floats.
        match target {
            CastTarget::Unit(guid) => {
                payload.write_u16_le(0x0002); // TARGET_FLAG_UNIT
                payload.write_bytes(&Self::packed_guid_bytes(guid));
            }
            CastTarget::SelfCast => {
                // Self-target echo (`SpellCastTargets::write`,
                // `Spell.cpp:216-270`): `TARGET_FLAG_SELF`
                // (`SpellDefines.h:96`) is 0, so no target
                // arm fires and the mask goes out bare —
                // the client read arm (`Spell.cpp:156-164`)
                // returns on the mask alone. The old
                // `0x0002` + caster guid is the unit-target
                // encoding, which the client reads as
                // `TARGET_FLAG_UNIT` with a guid that is
                // not there in the oracle.
                payload.write_u16_le(0x0000); // TARGET_FLAG_SELF
            }
            CastTarget::Dest(pos) => {
                payload.write_u16_le(0x0040); // TARGET_FLAG_DEST_LOCATION
                payload.write_f32_le(pos.x);
                payload.write_f32_le(pos.y);
                payload.write_f32_le(pos.z);
            }
            CastTarget::Corpse(guid) => {
                payload.write_u16_le(0x8000); // TARGET_FLAG_CORPSE_ALLY
                payload.write_bytes(&Self::packed_guid_bytes(guid));
            }
            CastTarget::Item(guid) => {
                // `SpellCastTargets::write` (`Spell.cpp:216-270`):
                // `TARGET_FLAG_ITEM` (`SpellDefines.h:101`) is
                // 0x10, followed by the packed item guid. Trade-item
                // casts (0x1000) parse into the same variant and
                // echo 0x10 — a normalization, not the oracle
                // shape (the oracle echoes the original mask bit):
                // no trade-window cast reaches this path in the
                // port (the trade lane casts `SelfCast`), so the
                // bit is unobservable here.
                payload.write_u16_le(0x0010); // TARGET_FLAG_ITEM
                payload.write_bytes(&Self::packed_guid_bytes(guid));
            }
        }
    }

    /// 1.12.1 `Spell::WriteAmmoToPacket`: u32 ammo display id +
    /// u32 ammo inventory type, appended to `SMSG_SPELL_START` /
    /// `SMSG_SPELL_GO` when `CAST_FLAG_AMMO` is set. Player
    /// branch: the equipped ranged weapon (bag-0 slot 17)
    /// decides thrown-vs-ammo — thrown echoes the weapon
    /// itself, otherwise the `PLAYER_AMMO_ID` row resolves
    /// through the item store. Creature branch: virtual-item
    /// slots, with the bow/crossbow (5996) and gun (5998)
    /// hardcodes as `INVTYPE_AMMO`. Anything unequipped or
    /// unresolvable writes zeros — the oracle's fallthrough
    /// when its lookups miss.
    fn write_ammo_to_packet(&self, caster: ObjectGuid, payload: &mut PacketWriter) {
        const INVTYPE_AMMO: u32 = 24;
        const INVTYPE_THROWN: u32 = 25;
        const ITEM_CLASS_WEAPON: u8 = 2;
        const SUBCLASS_BOW: u8 = 2;
        const SUBCLASS_GUN: u8 = 3;
        const SUBCLASS_THROWN: u8 = 16;
        const SUBCLASS_CROSSBOW: u8 = 18;
        const EQUIPMENT_SLOT_RANGED: u8 = 17;
        const MAX_VIRTUAL_ITEM_SLOT: u16 = 3;
        const AMMO_DISPLAY_BOW: u32 = 5996;
        const AMMO_DISPLAY_GUN: u32 = 5998;
        let mut display = 0u32;
        let mut invtype = 0u32;
        if let Some(player) = self.player(caster) {
            let weapon = player
                .deferred
                .inventory
                .iter()
                .find(|row| row.bag == 0 && row.slot == EQUIPMENT_SLOT_RANGED)
                .map(|row| row.item.item_id);
            if let Some(proto) = weapon.and_then(|id| self.stores.item_prototypes.get(id)) {
                if proto.inventory_type == INVTYPE_THROWN {
                    display = proto.display_id;
                    invtype = INVTYPE_THROWN;
                } else {
                    let ammo_id = self.unit_value_u32(caster, offsets::PLAYER_AMMO_ID);
                    if let Some(ammo) = ammo_id
                        .ne(&0)
                        .then(|| self.stores.item_prototypes.get(ammo_id))
                        .flatten()
                    {
                        display = ammo.display_id;
                        invtype = ammo.inventory_type;
                    }
                }
            }
        } else {
            for i in 0..MAX_VIRTUAL_ITEM_SLOT {
                let info = self.unit_value_u32(caster, offsets::UNIT_VIRTUAL_ITEM_INFO + i * 2);
                if (info & 0xFF) as u8 != ITEM_CLASS_WEAPON {
                    continue;
                }
                match ((info >> 8) & 0xFF) as u8 {
                    SUBCLASS_THROWN => {
                        display = self
                            .unit_value_u32(caster, offsets::UNIT_VIRTUAL_ITEM_SLOT_DISPLAY + i);
                        invtype = info >> 24;
                    }
                    SUBCLASS_BOW | SUBCLASS_CROSSBOW => {
                        display = AMMO_DISPLAY_BOW;
                        invtype = INVTYPE_AMMO;
                    }
                    SUBCLASS_GUN => {
                        display = AMMO_DISPLAY_GUN;
                        invtype = INVTYPE_AMMO;
                    }
                    _ => continue,
                }
                if display != 0 {
                    break;
                }
            }
        }
        payload.write_u32_le(display);
        payload.write_u32_le(invtype);
    }

    fn send_spell_start(&mut self, caster: ObjectGuid, cast: &ActiveCast, spell: &SpellEntry) {
        // 1.12.1 `SendSpellStart`: item-or-caster guid, caster-unit
        // guid, spell id, u16 flags, cast time, targets. No cast
        // counter and no 32-bit flags: those shift every later
        // field, so the stock client reads a garbage spell id and
        // shows no cast bar (JEF-232). Ranged spells additionally
        // set `CAST_FLAG_AMMO` with the `WriteAmmoToPacket` tail
        // after targets (JEF-243).
        let mut payload = PacketWriter::new();
        payload.write_bytes(&Self::packed_guid_bytes(Self::cast_first_guid(
            caster, cast,
        )));
        payload.write_bytes(&Self::packed_guid_bytes(caster));
        payload.write_u32_le(spell.id);
        let mut flags = CAST_FLAG_START_BASE;
        if spell.attributes & SPELL_ATTR_USES_RANGED_SLOT != 0 {
            flags |= CAST_FLAG_AMMO;
        }
        payload.write_u16_le(flags);
        payload.write_u32_le(cast.total_ms);
        Self::targets_write(cast.target, caster, &mut payload);
        if flags & CAST_FLAG_AMMO != 0 {
            self.write_ammo_to_packet(caster, &mut payload);
        }
        let packet = WorldPacket::with_body(op::SMSG_SPELL_START, payload.into_vec());
        self.broadcast_movement(caster, &packet);
        // CL start beside the stock visual (S11/JEF-222): the
        // service times this cast for WNL sessions from the live
        // slot. Triggered/instant casts never reach here.
        self.push_cl_event(caster, cl::ClEventKind::Start);
    }

    /// `InterruptSpell` + cancel-cast: emits the failure
    /// packets for timed casts.
    pub fn cancel_cast(&mut self, caster: ObjectGuid, interrupted: bool) {
        // Channel interrupt closes the bar via
        // `MSG_CHANNEL_UPDATE(0)` in `end_channel`
        // (no failure family).
        if self.casts.get(&caster).is_some_and(|c| c.channeling) {
            self.end_channel(caster, true);
            return;
        }
        let Some(cast) = self.casts.remove(&caster) else {
            return;
        };
        // C++ `cancel()` in `PREPARING` resets the GCD
        // (`Spell.cpp:3632` via `ResetGCD`
        // `SpellCaster.cpp:2273-2283` per-category erase;
        // EXC-GCD-2 CLOSED). Only a preparing non-triggered
        // cast with a GCD base armed anything, so only that
        // shape erases its own category; other categories
        // stay armed. Legacy scalar tracks the map max (0
        // when the map empties, preserving the old
        // never-armed observable for single-category cases).
        if cast.total_ms > 0 && !cast.triggered {
            let armed_cat: Option<u32> = self.stores.spells.get(cast.spell_id).and_then(|spell| {
                (spell.start_recovery_time > 0).then_some(spell.start_recovery_category)
            });
            if let Some(cat) = armed_cat {
                if let Some(u) = self.unit_base_mut(caster) {
                    u.gcd_map.remove(&cat);
                    if u.gcd_map.is_empty() {
                        u.gcd_until_ms = 0;
                    } else {
                        u.gcd_until_ms = u.gcd_map.values().copied().max().unwrap_or(0);
                    }
                }
            }
        }
        if cast.total_ms == 0 {
            return;
        }
        // CL stop beside the stock failure visual (S11/JEF-222):
        // `interrupted` flashes the red bar, a silent cancel
        // (death, evade, loot release, dismiss) closes quietly.
        // Channeling casts delegate to `end_channel` above.
        self.push_cl_event(caster, cl::ClEventKind::Stop { interrupted });
        if interrupted {
            self.send_cast_result(caster, cast.spell_id, cast_result::FAILED_INTERRUPTED);
        }
        // SMSG_SPELL_FAILURE (caster session) +
        // SMSG_SPELL_FAILED_OTHER (set): raw GUID + id
        // (+ reason on FAILURE).
        let mut payload = PacketWriter::new();
        payload.write_u64_le(caster.raw());
        payload.write_u32_le(cast.spell_id);
        if interrupted {
            let mut with_reason = payload.clone();
            with_reason.write_u8(cast_result::FAILED_INTERRUPTED);
            let packet = WorldPacket::with_body(op::SMSG_SPELL_FAILURE, with_reason.into_vec());
            self.send_to_player(caster, packet);
        }
        let packet = WorldPacket::with_body(op::SMSG_SPELL_FAILED_OTHER, payload.into_vec());
        self.broadcast_movement(caster, &packet);
    }

    /// Interrupt-non-melee-spells: interrupts the
    /// single-slot cast when present, filtered by
    /// `spell_id` (0 = any). Recorded divergences:
    /// `with_delayed` is a no-op (there is no delayed
    /// spell state in this subset — delayed hits are
    /// a separate hit list, also not
    /// slot-interrupted); there is no autorepeat slot
    /// (hunter auto-shot lives elsewhere). The melee
    /// (next-swing) slot in `melee_spells` is untouched
    /// here, like the oracle's non-melee-only interrupt
    /// (JEF-474);
    /// channeled casts close via `end_channel` with no
    /// failed-other send (consistent with the existing
    /// channel convention); a preparing cast's GCD is
    /// reset on interrupt (`Spell.cpp:3632`) while a
    /// channeling cast keeps its own (C++ `CASTING`).
    /// Cancel-channeling handler: interrupt the current
    /// channeled spell (spell id in the packet is
    /// unused); triggered channels are immune. The
    /// remote-control mover arm has no slot here.
    pub fn interrupt_channeling(&mut self, caster: ObjectGuid) {
        let live = self
            .casts
            .get(&caster)
            .is_some_and(|cast| cast.channeling && !cast.triggered);
        if live {
            self.cancel_cast(caster, true);
        }
    }

    /// Channel-flag interrupt
    /// (`InterruptSpellsWithChannelFlags`,
    /// `SpellCaster.cpp:1775`): interrupts the caster's
    /// live channeled cast when its
    /// `ChannelInterruptFlags` carry `flags`
    /// (mount/dismount arms). Only the channeled slot
    /// is read — preparing casts are untouched like
    /// the oracle.
    pub(crate) fn interrupt_channeled_with_flags(&mut self, caster: ObjectGuid, flags: u32) {
        let hit = self.casts.get(&caster).is_some_and(|cast| {
            cast.channeling
                && self
                    .stores
                    .spells
                    .get(cast.spell_id)
                    .is_some_and(|spell| spell.channel_interrupt_flags & flags != 0)
        });
        if hit {
            self.end_channel(caster, true);
        }
    }

    pub fn interrupt_non_melee_spells(
        &mut self,
        caster: ObjectGuid,
        with_delayed: bool,
        spell_id: u32,
    ) {
        let _ = with_delayed;
        let hit = self
            .casts
            .get(&caster)
            .is_some_and(|cast| spell_id == 0 || cast.spell_id == spell_id);
        if !hit {
            return;
        }
        self.cancel_cast(caster, true);
    }

    /// Interrupt-spells-cast-on-me: interrupts every
    /// non-melee cast whose unit target is `target`.
    /// Flag mapping: the delayed-event half of
    /// `killDelayed` is a no-op (no delayed spell
    /// state in this subset); the friendliness skip
    /// rides the `is_hostile_pair` subset; the
    /// stalked exemption is unmodeled — no stalked
    /// tracking exists. Range is the 100m
    /// object-range check.
    pub(crate) fn interrupt_spells_casted_on_me(&mut self, target: ObjectGuid, kill_delayed: bool) {
        let _ = kill_delayed;
        let Some(center) = self.unit_position(target) else {
            return;
        };
        let casters: Vec<ObjectGuid> = self
            .casts
            .iter()
            .filter_map(|(caster, cast)| {
                if !matches!(cast.target, CastTarget::Unit(victim) if victim == target) {
                    return None;
                }
                if !Self::is_hostile_pair(*caster, target) {
                    return None;
                }
                let in_range = self.unit_position(*caster).is_some_and(|pos| {
                    let dx = pos.x - center.x;
                    let dy = pos.y - center.y;
                    let dz = pos.z - center.z;
                    dx * dx + dy * dy + dz * dz <= 100.0 * 100.0
                });
                in_range.then_some(*caster)
            })
            .collect();
        for caster in casters {
            self.interrupt_non_melee_spells(caster, true, 0);
        }
    }

    /// The shared pushback resist total (adds to the
    /// spellmod-adjusted 100 then subtracts 100, and
    /// spell mods are identity in this subset).
    fn pushback_resist_chance(&self, victim: ObjectGuid) -> i32 {
        self.aura_holders(victim)
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .filter(|e| e.aura_type == aura_type::RESIST_PUSHBACK)
            .map(|e| e.amount)
            .sum()
    }

    /// The pushback resist roll shared by
    /// delayed/delayed-channel: 100 through the
    /// not-lose-casting-time mod, plus the
    /// resist-pushback aura total, minus 100,
    /// vs `irand(0, 99)`.
    fn pushback_resisted(&mut self, victim: ObjectGuid, spell: &SpellEntry) -> bool {
        let mut applied = self
            .casts
            .get_mut(&victim)
            .map_or_else(Vec::new, |c| std::mem::take(&mut c.applied_mods));
        #[allow(clippy::cast_possible_truncation)]
        let modded = self.apply_spell_mod(
            victim,
            spell,
            spellmod::NOT_LOSE_CASTING_TIME,
            100.0,
            true,
            Some(&mut applied),
        ) as i32;
        if let Some(c) = self.casts.get_mut(&victim) {
            c.applied_mods = applied;
        }
        let resist_chance = modded + self.pushback_resist_chance(victim) - 100;
        resist_chance > self.spell_rng().irand(0, 99)
    }

    /// Damage-taken cast interference (the
    /// current-spell loop on damage): channeled casts
    /// take the delayed-channel/channel-cancel arm;
    /// preparing player casts take delayed pushback —
    /// damage-cancels interrupts, otherwise pushback
    /// gated by damage-pushback and the resist roll.
    /// The delayed-state arm is unreachable (no
    /// projectile delay), and creature casts are
    /// never pushed.
    pub(super) fn delay_spell_at_damage(&mut self, attacker: ObjectGuid, victim: ObjectGuid) {
        let Some((spell_id, channeling)) =
            self.casts.get(&victim).map(|c| (c.spell_id, c.channeling))
        else {
            return;
        };
        if channeling {
            let Some(spell) = self.stores.spells.get(spell_id) else {
                return;
            };
            let cflags = spell.channel_interrupt_flags;
            if cflags & aura_interrupt_flag::DAMAGE_CHANNEL_DURATION != 0 {
                // Self-damage never shortens a channel,
                // and `DelayedChannel` is players-only.
                if attacker != victim && self.players.contains_key(&victim) {
                    self.delay_channel(victim);
                }
            } else if cflags & aura_interrupt_flag::DAMAGE_CANCELS != 0 {
                self.end_channel(victim, true);
            }
            return;
        }
        if !self.players.contains_key(&victim) {
            return;
        }
        let Some(spell) = self.stores.spells.get(spell_id).cloned() else {
            return;
        };
        let flags = spell.interrupt_flags;
        if flags & spell_interrupt_flag::DAMAGE_CANCELS != 0 {
            self.cancel_cast(victim, true);
            return;
        }
        if flags & spell_interrupt_flag::DAMAGE_PUSHBACK == 0 {
            return;
        }
        if self.pushback_resisted(victim, &spell) {
            return;
        }
        let Some(cast) = self.casts.get_mut(&victim) else {
            return;
        };
        let mut delay_ms = next_delay_at_damage_ms(&mut cast.delay_count);
        #[allow(clippy::cast_possible_wrap)]
        let total_ms = cast.total_ms as i32;
        if cast.remaining_ms + delay_ms > total_ms {
            delay_ms = total_ms - cast.remaining_ms;
            cast.remaining_ms = total_ms;
        } else {
            cast.remaining_ms += delay_ms;
        }
        let mut payload = PacketWriter::new();
        payload.write_bytes(&Self::packed_guid_bytes(victim));
        #[allow(clippy::cast_sign_loss)]
        payload.write_u32_le(delay_ms as u32);
        let packet = WorldPacket::with_body(op::SMSG_SPELL_DELAYED, payload.into_vec());
        self.send_to_player(victim, packet);
        // CL pushback beside the stock delay visual (S11/JEF-222):
        // the service re-sends the bar with the new remaining
        // total so bars track duration changes. A hit at full
        // remaining clamps to zero delay (stock MaNGOS behavior)
        // and re-sends nothing — the bar did not move.
        if delay_ms > 0 {
            self.push_cl_event(victim, cl::ClEventKind::Pushback);
        }
    }

    /// Delayed channel: shorten the channel and its
    /// holders by the scheduled delay, then refresh
    /// the client bar (or interrupt when nothing
    /// remains).
    fn delay_channel(&mut self, victim: ObjectGuid) {
        let Some(spell_id) = self.casts.get(&victim).map(|c| c.spell_id) else {
            return;
        };
        let Some(spell) = self.stores.spells.get(spell_id).cloned() else {
            return;
        };
        if self.pushback_resisted(victim, &spell) {
            return;
        }
        let Some((spell_id, target, remaining_ms, delay_ms)) =
            self.casts.get_mut(&victim).map(|cast| {
                let mut delay_ms = next_delay_at_damage_ms(&mut cast.delay_count);
                if cast.remaining_ms < delay_ms {
                    delay_ms = cast.remaining_ms;
                    cast.remaining_ms = 0;
                } else {
                    cast.remaining_ms -= delay_ms;
                }
                (cast.spell_id, cast.target, cast.remaining_ms, delay_ms)
            })
        else {
            return;
        };
        if let CastTarget::Unit(unit) = target
            && unit != victim
        {
            self.delay_aura_holders(unit, spell_id, victim, delay_ms);
        }
        self.delay_aura_holders(victim, spell_id, victim, delay_ms);
        if remaining_ms <= 0 {
            self.end_channel(victim, true);
        } else {
            let mut payload = PacketWriter::new();
            #[allow(clippy::cast_sign_loss)]
            payload.write_u32_le(remaining_ms as u32);
            let packet = WorldPacket::with_body(op::MSG_CHANNEL_UPDATE, payload.into_vec());
            self.send_to_player(victim, packet);
            // CL pushback for the shortened channel (S11/JEF-222):
            // same re-send rule as preparing casts. A zeroed
            // channel ends above with its own stop instead.
            self.push_cl_event(victim, cl::ClEventKind::Pushback);
        }
    }

    /// Delay-aura-holders + periodic-timer refresh:
    /// shorten matching holders and realign their
    /// periodic timers to the new duration so the
    /// remaining tick count still divides evenly.
    fn delay_aura_holders(
        &mut self,
        victim: ObjectGuid,
        spell_id: u32,
        caster: ObjectGuid,
        delay_ms: i32,
    ) {
        let mut duration_packets: Vec<(u8, i32)> = Vec::new();
        if let Some(unit) = self.unit_base_mut(victim) {
            for holder in &mut unit.auras {
                if holder.spell_id != spell_id || holder.caster != caster || holder.duration_ms <= 0
                {
                    continue;
                }
                holder.duration_ms = if holder.duration_ms < delay_ms {
                    0
                } else {
                    holder.duration_ms - delay_ms
                };
                for eff in holder.effects.iter_mut().flatten() {
                    if !eff.is_periodic() || eff.period_ms == 0 {
                        continue;
                    }
                    #[allow(clippy::cast_possible_wrap)]
                    let period = eff.period_ms as i32;
                    let mut timer = if holder.duration_ms > period {
                        holder.duration_ms % period
                    } else {
                        holder.duration_ms
                    };
                    if timer == 0 {
                        timer = period;
                    }
                    eff.periodic_timer = timer;
                }
                duration_packets.push((holder.slot, holder.duration_ms));
            }
        }
        for (slot, duration) in duration_packets {
            self.send_aura_duration(victim, slot, duration);
        }
    }

    /// Cast update + execution subset.
    #[allow(clippy::too_many_lines)] // one cast path
    pub(crate) fn update_cast(&mut self, caster: ObjectGuid, diff_ms: u32) {
        if self.casts.get(&caster).is_some_and(|c| c.channeling) {
            self.update_channel(caster, diff_ms);
            return;
        }
        let done = match self.casts.get_mut(&caster) {
            Some(cast) => {
                cast.remaining_ms -= i32::try_from(diff_ms).unwrap_or(i32::MAX);
                cast.remaining_ms <= 0
            }
            None => return,
        };
        if !done {
            return;
        }
        let Some(cast) = self.casts.remove(&caster) else {
            return;
        };
        // CL finish on natural completion (S11/JEF-222): the quiet
        // close beside execution. Instant casts (total 0) never
        // showed a bar and record nothing.
        if cast.total_ms > 0 {
            self.push_cl_event(caster, cl::ClEventKind::Stop { interrupted: false });
        }
        self.execute_cast(caster, cast);
    }

    /// Per-target projectile flight time
    /// (`floor(dist / speed * 1000)`, center distance
    /// clamped to at least 5; self hits never delay).
    fn projectile_delay_ms(&self, caster: ObjectGuid, victim: ObjectGuid, speed: f32) -> i32 {
        if speed <= 0.0 || victim == caster {
            return 0;
        }
        let (Some(from), Some(to)) = (self.unit_position(caster), self.unit_position(victim))
        else {
            return 0;
        };
        let dist = ((from.x - to.x).powi(2) + (from.y - to.y).powi(2) + (from.z - to.z).powi(2))
            .sqrt()
            .max(5.0);
        #[allow(clippy::cast_possible_truncation)]
        let ms = (dist / speed * 1000.0).floor() as i32;
        ms
    }

    /// Land one projectile-delayed hit, then the
    /// cast's finish tail on its last scheduled hit.
    fn apply_delayed_hit(&mut self, mut hit: DelayedSpellHit) {
        let Some(spell) = self.stores.spells.get(hit.spell_id).cloned() else {
            return;
        };
        // The spell persists while its caster is in
        // the world (a dead caster's projectile still
        // lands); a caster removed from the map deletes
        // the spell, and a removed victim drops just
        // this hit.
        if self.unit_base(hit.caster).is_none() && !self.gameobjects.contains_key(&hit.caster) {
            return;
        }
        // Landing revalidation (`CheckAtDelay`,
        // `Spell.cpp:1158-1181`): immunity gained
        // mid-flight, an evading victim, or a failed
        // creature-type gate converts the hit to a
        // miss. The finish tail still runs; no second
        // GO packet is sent.
        let hostile = !spell_is_positive_for_target(&spell);
        #[allow(clippy::cast_possible_wrap)]
        let school_mask = 1i32 << spell.school;
        let delayed_miss = hit.victim != hit.caster
            && (self.is_immune_to_spell(hit.victim, &spell, false)
                || (hostile && self.is_immune_to_damage(hit.victim, school_mask, Some(&spell)))
                || !self.check_target_creature_type(&spell, hit.victim))
            || (hit.victim.is_creature() && self.is_in_evade_mode(hit.victim));
        if !delayed_miss && self.unit_base(hit.victim).is_some() {
            // Delayed hits never carry the aborting
            // arm (channeled casts land immediately),
            // so the flag is dropped here.
            let _ = self.apply_effects(
                hit.caster,
                hit.original_caster.unwrap_or(hit.caster),
                hit.caster_level,
                &spell,
                hit.victim,
                match hit.target {
                    CastTarget::Dest(pos) => Some(pos),
                    _ => None,
                },
                Self::script_unit_target(hit.target),
                Some(&mut hit.applied_mods),
                Some(&hit.ctx),
                hit.custom_base_points,
                hit.cast_item,
                hit.triggered,
                hit.triggered_by_aura_spell,
                hit.triggered_by_spell,
                hit.script_effect_pick,
                hit.damage_multiplier,
            );
        }
        if hit.finish {
            self.clear_combo_on_spell_finish(hit.caster, &spell, hit.missed_non_caster);
            self.spell_script_on_successful_finish(hit.caster, &spell, hit.target);
            self.remove_exhausted_spell_mods(hit.caster, &hit.applied_mods);
        }
    }

    /// The execution body for a cast whose timer has
    /// elapsed (also run inline for slot-less
    /// triggered casts: triggered timer 0 executes in
    /// the call point).
    #[allow(clippy::too_many_lines)] // one cast path (split from update_cast)
    /// Ignore-item-requirements: a triggered cast
    /// ignores item requirements unless its master
    /// spell exists and carries no reagent in slot 0
    /// — then the triggered cast pays its own. The
    /// traded-item-target arm has no row flag here.
    fn ignore_item_requirements(&self, triggered: bool, triggered_by_spell: u32) -> bool {
        if !triggered {
            return false;
        }
        !(triggered_by_spell != 0
            && self
                .stores
                .spells
                .get(triggered_by_spell)
                .is_some_and(|master| master.reagents[0] == 0))
    }

    /// Ammo arm (`Spell::CheckItems`,
    /// `Spell.cpp:7462-7526`): every `WEAPON_DAMAGE` (58)
    /// or `WEAPON_DAMAGE_NOSCHOOL` (17) effect runs the
    /// ranged check; non-ranged damage classes pass (the
    /// oracle `m_attackType != RANGED_ATTACK` break, via
    /// `GetWeaponAttackType`, `SpellEntry.cpp:431` — the
    /// same predicate as the equipped-item scan and
    /// `take_ammo`). The oracle non-player
    /// `TARGET_NOT_PLAYER` (`:7465`) is unreachable — the
    /// oracle returns `OK` for non-players at `:7176-7178`
    /// and this gate requires a player record above — so
    /// only the player half runs. A missing ranged weapon
    /// (`GetWeaponForAttack` null, `:7469-7471`) fails
    /// `EQUIPPED_ITEM`; a thrown weapon (16) fails
    /// `NO_AMMO` when its own entry count reads zero
    /// (`:7475-7479`); bows (2), guns (3), and crossbows
    /// (18) fail `NO_AMMO` on a zero ammo id or a null
    /// ammo prototype (`:7486-7492`), `NEED_EXOTIC_AMMO`
    /// when the spell carries the exotic bit and the ammo
    /// template lacks the flag (`:7494-7495`), `NO_AMMO`
    /// on a non-projectile class (`:7497-7498`), a
    /// weapon-vs-projectile mismatch — bows and crossbows
    /// take arrows (2), guns take bullets (3)
    /// (`:7501-7514`) — or a zero ammo count
    /// (`:7516-7517`). Wands (19) and every other
    /// subclass pass (`:7520-7523`).
    fn ammo_deny(&self, caster: ObjectGuid, spell: &SpellEntry) -> Option<u8> {
        // `SPELL_ATTR_NEED_EXOTIC_AMMO` (`SpellDefines.h:780`).
        const ATTR_NEED_EXOTIC_AMMO: u32 = 0x0000_0008;
        const EQUIPMENT_SLOT_RANGED: u8 = 17;
        const ITEM_CLASS_PROJECTILE: u32 = 6;
        // Item subclasses (`ItemPrototype.h:194-211,260-261`).
        const SUBCLASS_BOW: u32 = 2;
        const SUBCLASS_GUN: u32 = 3;
        const SUBCLASS_THROWN: u32 = 16;
        const SUBCLASS_CROSSBOW: u32 = 18;
        const SUBCLASS_ARROW: u32 = 2;
        const SUBCLASS_BULLET: u32 = 3;
        // `ITEM_FLAG_EXOTIC` (`ItemPrototype.h:67`).
        const ITEM_FLAG_EXOTIC: u32 = 0x0000_0008;
        // `SPELL_ATTR_EX2_AUTO_REPEAT` (wands),
        // `SpellDefines.h:858`.
        const ATTR_EX2_AUTO_REPEAT: u32 = 0x20;
        if !spell.effects.iter().any(|e| {
            e.effect == effect::WEAPON_DAMAGE || e.effect == effect::WEAPON_DAMAGE_NOSCHOOL
        }) {
            return None;
        }
        // Ranged-attack gate: `GetWeaponAttackType`
        // (`SpellEntry.cpp:431`) reads ranged for the ranged
        // damage class and for auto-repeat (wands).
        let ranged = spell.dmg_class == dmg_class::RANGED
            || spell.attributes_ex2 & ATTR_EX2_AUTO_REPEAT != 0;
        if !ranged {
            return None;
        }
        let player = self.player(caster)?;
        // Ranged-weapon lookup (`GetWeaponForAttack(
        // RANGED_ATTACK)`, `Player.cpp:8464-8493`): the slot
        // 17 row, if any.
        let row = player
            .deferred
            .inventory
            .iter()
            .find(|row| row.bag == 0 && row.slot == EQUIPMENT_SLOT_RANGED);
        let Some(row) = row else {
            return Some(cast_result::FAILED_EQUIPPED_ITEM);
        };
        let Some(proto) = self.stores.item_prototypes.get(row.item.item_id) else {
            return Some(cast_result::FAILED_EQUIPPED_ITEM);
        };
        match proto.subclass {
            SUBCLASS_THROWN => {
                if player.quest_item_count(row.item.item_id) < 1 {
                    return Some(cast_result::FAILED_NO_AMMO);
                }
            }
            SUBCLASS_GUN | SUBCLASS_BOW | SUBCLASS_CROSSBOW => {
                let ammo_id = self.unit_value_u32(caster, offsets::PLAYER_AMMO_ID);
                if ammo_id == 0 {
                    return Some(cast_result::FAILED_NO_AMMO);
                }
                let Some(ammo_proto) = self.stores.item_prototypes.get(ammo_id) else {
                    return Some(cast_result::FAILED_NO_AMMO);
                };
                if spell.attributes & ATTR_NEED_EXOTIC_AMMO != 0
                    && ammo_proto.flags & ITEM_FLAG_EXOTIC == 0
                {
                    return Some(cast_result::FAILED_NEED_EXOTIC_AMMO);
                }
                if ammo_proto.class != ITEM_CLASS_PROJECTILE {
                    return Some(cast_result::FAILED_NO_AMMO);
                }
                // Ammo-vs-weapon compatibility (`:7500-7514`).
                let compat = match proto.subclass {
                    SUBCLASS_BOW | SUBCLASS_CROSSBOW => ammo_proto.subclass == SUBCLASS_ARROW,
                    SUBCLASS_GUN => ammo_proto.subclass == SUBCLASS_BULLET,
                    _ => false,
                };
                if !compat {
                    return Some(cast_result::FAILED_NO_AMMO);
                }
                if player.quest_item_count(ammo_id) < 1 {
                    return Some(cast_result::FAILED_NO_AMMO);
                }
            }
            _ => {}
        }
        None
    }

    /// Creature-disarm arm (`Spell::CheckItems`,
    /// `Spell.cpp:7163-7174`): a creature caster that
    /// `HasWeapon` (`Creature.cpp:4081`: BASE virtual-item
    /// class is `ITEM_CLASS_WEAPON`) and cannot use it
    /// (`CanUseEquippedWeapon(BASE_ATTACK)`, `Unit.h:976-990`:
    /// disarmed via `UNIT_FLAG_DISARMED`,
    /// `UnitDefines.h:562`) fails `EQUIPPED_ITEM` when any
    /// spell effect is `WEAPON_DAMAGE` (58) or
    /// `WEAPON_DAMAGE_NOSCHOOL` (17). Non-creatures pass;
    /// unarmed, undis armed, and non-weapon casts pass and
    /// fall through to the non-player `OK` (`:7176-7178`)
    /// below. Gate-phase read: the damage-phase twin
    /// (`equipped_weapon_fits`, damage.rs) stays where it
    /// is; this arm reads the virtual-item class byte plus
    /// the maintained disarm flag directly.
    fn creature_disarm_deny(&self, caster: ObjectGuid, spell: &SpellEntry) -> Option<u8> {
        const UNIT_FLAG_DISARMED: u32 = 0x0020_0000;
        const ITEM_CLASS_WEAPON: u32 = 2;
        if !self.creatures.contains_key(&caster) {
            return None;
        }
        let has_weapon = self.unit_value_u32(caster, offsets::UNIT_VIRTUAL_ITEM_INFO) & 0xFF
            == ITEM_CLASS_WEAPON;
        if !has_weapon {
            return None;
        }
        let disarmed =
            self.unit_value_u32(caster, offsets::UNIT_FIELD_FLAGS) & UNIT_FLAG_DISARMED != 0;
        if !disarmed {
            return None;
        }
        if spell.effects.iter().any(|e| {
            e.effect == effect::WEAPON_DAMAGE || e.effect == effect::WEAPON_DAMAGE_NOSCHOOL
        }) {
            return Some(cast_result::FAILED_EQUIPPED_ITEM);
        }
        None
    }

    /// The cast-item + reagent + totem-item arms of the
    /// check-items rule (`Spell::CheckItems`,
    /// `Spell.cpp:7181-7198,7315-7366`): player casters
    /// only, passive spells skip. A trade-window cast item
    /// fails `ITEM_GONE`; a cast item whose entry is absent
    /// fails `ITEM_NOT_READY`, as does a missing prototype;
    /// a charged prototype slot reading zero on the instance
    /// fails `NO_CHARGES_REMAIN` (68). Missing reagent ->
    /// `ITEM_NOT_READY` (a cast item that is also its own
    /// reagent bumps the required count while its negative
    /// prototype slot is nearly spent, `:7327-7342`);
    /// missing totem item -> `ITEM_GONE`.
    #[allow(clippy::too_many_lines)] // one reagents path
    fn check_reagents(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
        options: &CastOptions,
    ) -> Option<u8> {
        const ATTR_PASSIVE: u32 = 0x0000_0040;
        /// `DEFAULT_WORLD_OBJECT_SIZE`
        /// (`0.388999998569489f`, `ObjectDefines.h:42`): the
        /// non-unit bounding radius the focus check adds to
        /// the caster's (`GameObject.cpp:2201`).
        const WORLD_OBJECT_SIZE: f32 = 0.389;
        const SPELL_ATTR_HELD_ITEM_ONLY: u32 = 0x0000_0200;
        const SPELL_ATTR_EX3_REQUIRES_MAIN_HAND_WEAPON: u32 = 0x0000_0400;
        const EQUIPMENT_SLOT_MAINHAND: u8 = 15;
        if spell.attributes & ATTR_PASSIVE != 0 {
            return None;
        }
        // Creature-disarm arm (`Spell.cpp:7163-7174`): ahead
        // of the player lookup, as in the oracle (creatures
        // that pass it fall through to the non-player `OK`
        // at `:7176-7178` via the `?` below).
        if let Some(reason) = self.creature_disarm_deny(caster, spell) {
            return Some(reason);
        }
        let player = self.player(caster)?;
        // Cast-item checks (`Spell.cpp:7181-7198`): ahead of the
        // triggered-master skip below, as in the oracle (only the
        // reagent half honors `IgnoreItemRequirements`).
        if let Some(cast_item) = options.cast_item {
            // Trade-window cast item (`:7183`).
            if self.in_trade_items.contains(&cast_item.item_guid) {
                return Some(cast_result::FAILED_ITEM_GONE);
            }
            // The row by instance guid is authoritative for the
            // entry; the caller entry covers a missing row.
            let row = player
                .deferred
                .inventory
                .iter()
                .find(|row| row.item.item_guid == cast_item.item_guid);
            let entry = row.map_or(cast_item.item_entry, |row| row.item.item_id);
            // Entry presence (`:7186-7188`).
            if player.quest_item_count(entry) < 1 {
                return Some(cast_result::FAILED_ITEM_NOT_READY);
            }
            // Missing prototype (`:7190-7192`).
            let Some(proto) = self.stores.item_prototypes.get(entry) else {
                return Some(cast_result::FAILED_ITEM_NOT_READY);
            };
            // Charge slots (`:7194-7197`): any prototype slot with
            // charges must read nonzero on the instance (same
            // whitespace-separated text `take_cast_item` writes).
            let charges: Vec<i32> = row.map_or(Vec::new(), |row| {
                row.item
                    .charges
                    .split_whitespace()
                    .map(|token| token.parse().unwrap_or(0))
                    .collect()
            });
            for (slot, spell_row) in proto.spells.iter().enumerate() {
                if spell_row.charges != 0 && charges.get(slot).copied().unwrap_or(0) == 0 {
                    return Some(cast_result::FAILED_NO_CHARGES_REMAIN);
                }
            }
        }
        // Consumable full-health/full-power scan
        // (`Spell.cpp:7204-7253`, inside the cast-item
        // block, post head, pre target-item): a
        // consumable-class cast item on a unit target scans
        // every effect — pet-aimed slots are skipped, a
        // full-health heal fails
        // `ALREADY_AT_FULL_HEALTH`, an out-of-range misc or
        // full-power energize fails
        // `ALREADY_AT_FULL_POWER`, and a not-full arm passes
        // the whole gate outright.
        if let (Some(cast_item), CastTarget::Unit(victim)) = (options.cast_item, target) {
            if let Some(reason) = self.check_consumable_full(caster, spell, victim, cast_item) {
                return Some(reason);
            }
        }
        // Target-item arm (`Spell.cpp:7257-7271`) plus the
        // equipped-item else arm (`:7272-7298`): after the
        // consumable scan, before the triggered-master skip
        // and the reagent loop, as in the oracle. The
        // target-item arm runs only for item-demanding spells
        // (`EquippedItemClass != -1`): demand-less rows pass
        // here, preserving the pre-existing allow on shapes the
        // targets phase already passed (notably `itemcast:5`
        // id264, caster-mode + item target). The `:7260`
        // non-player sub-arm is unreachable in practice — the
        // oracle returns `OK` for non-players at `:7176-7178`
        // and the explicit arm keeps `BAD_TARGETS` for them —
        // so only the player half runs below. Trade-window
        // items read `in_trade_items` (empty: trade plumbing is
        // unmodeled, so the bit is false everywhere staged),
        // the same source as the cast-item head.
        if let CastTarget::Item(item_guid) = target {
            if spell.equipped_item_class != -1 {
                // Triggered casts fail silent unless the item
                // target is a trade-slot item, on all four
                // returns below.
                let silent =
                    options.triggered && !self.in_trade_items.contains(&item_guid.counter());
                let row = player
                    .deferred
                    .inventory
                    .iter()
                    .find(|row| row.item.item_guid == item_guid.counter());
                let Some(row) = row else {
                    return Some(if silent {
                        cast_result::FAILED_DONT_REPORT
                    } else {
                        cast_result::FAILED_ITEM_GONE
                    });
                };
                let fits = self
                    .stores
                    .item_prototypes
                    .get(row.item.item_id)
                    .is_some_and(|proto| {
                        Self::item_fits_spell_requirements(
                            spell,
                            proto.class,
                            proto.subclass,
                            proto.inventory_type,
                        )
                    });
                if !fits {
                    return Some(if silent {
                        cast_result::FAILED_DONT_REPORT
                    } else {
                        cast_result::FAILED_EQUIPPED_ITEM_CLASS
                    });
                }
                if spell.attributes & SPELL_ATTR_HELD_ITEM_ONLY != 0
                    && row.slot != EQUIPMENT_SLOT_MAINHAND
                {
                    return Some(if silent {
                        cast_result::FAILED_DONT_REPORT
                    } else {
                        cast_result::FAILED_MAINHAND_EMPTY
                    });
                }
            }
        } else if !self.has_equipped_item_fit(caster, spell) {
            if options.triggered {
                return Some(cast_result::FAILED_DONT_REPORT);
            }
            if spell.attributes_ex3 & SPELL_ATTR_EX3_REQUIRES_MAIN_HAND_WEAPON != 0 {
                return Some(cast_result::FAILED_EQUIPPED_ITEM_CLASS_MAINHAND);
            }
            if spell.attributes_ex3 & ATTR_EX3_REQUIRES_OFFHAND_WEAPON != 0 {
                return Some(cast_result::FAILED_EQUIPPED_ITEM_CLASS_OFFHAND);
            }
            return Some(cast_result::FAILED_EQUIPPED_ITEM_CLASS);
        }
        // Spell-focus arm (`Spell.cpp:7300-7313`): a nonzero
        // `RequiresSpellFocus` fails `REQUIRES_SPELL_FOCUS`
        // unless a spawned spell-focus GO with the same focus
        // id is in range. The oracle's
        // `GameObjectFocusCheck` (`GridNotifiers.h:675-700`)
        // takes GO type `SPELL_FOCUS` (data0 = focus id) that
        // `isSpawned`, matches the focus id, and sits within
        // the GO's own `dist` (data1) — 3D center distance plus
        // both bounding radii (the caster's plus
        // `DEFAULT_WORLD_OBJECT_SIZE`, `ObjectDefines.h:42`;
        // `GameObject` does not override
        // `GetObjectBoundingRadius`, `GameObject.cpp:2201`) —
        // strict `<` (`IsWithinDistInMap` defaults, is3D).
        // Zero focus skips silently (the `if` is false). Ahead
        // of the triggered-master skip, as in the oracle (only
        // the reagent half honors `IgnoreItemRequirements`).
        if spell.requires_spell_focus != 0 {
            let caster_pos = self.unit_position(caster)?;
            let focus = spell.requires_spell_focus;
            let radius = self.bounding_radius_of(caster);
            #[allow(clippy::cast_precision_loss)]
            let found = self.gameobjects.values().any(|go| {
                go.info.go_type == TYPE_SPELL_FOCUS
                    && go.is_spawned()
                    && go.info.data_u32(0) == focus
                    && crate::visibility::dist3d(caster_pos, go.world.position())
                        < go.info.data_u32(1) as f32 + radius + WORLD_OBJECT_SIZE
            });
            if !found {
                return Some(cast_result::FAILED_REQUIRES_SPELL_FOCUS);
            }
        }
        if self.ignore_item_requirements(options.triggered, options.triggered_by_spell) {
            return None;
        }
        for (i, reagent) in spell.reagents.iter().enumerate() {
            if *reagent <= 0 {
                continue;
            }
            let mut required = spell.reagent_counts[i];
            // Cast item as its own reagent (`:7327-7342`): the item
            // is consumed by the cast and does not count toward the
            // reagent, so a nearly-spent negative-charge slot bumps
            // the requirement by one.
            if let Some(cast_item) = options.cast_item
                && cast_item.item_entry == *reagent as u32
            {
                let Some(proto) = self.stores.item_prototypes.get(*reagent as u32) else {
                    return Some(cast_result::FAILED_ITEM_NOT_READY);
                };
                let charges: Vec<i32> = player
                    .deferred
                    .inventory
                    .iter()
                    .find(|row| row.item.item_guid == cast_item.item_guid)
                    .map_or(Vec::new(), |row| {
                        row.item
                            .charges
                            .split_whitespace()
                            .map(|token| token.parse().unwrap_or(0))
                            .collect()
                    });
                for (slot, spell_row) in proto.spells.iter().enumerate() {
                    if spell_row.charges < 0
                        && charges.get(slot).copied().unwrap_or(0).unsigned_abs() < 2
                        && required > 1
                    {
                        required += 1;
                        break;
                    }
                }
            }
            if player.quest_item_count(*reagent as u32) < required {
                return Some(cast_result::FAILED_ITEM_NOT_READY);
            }
        }
        for totem in spell.totems {
            if totem != 0 && player.quest_item_count(totem) == 0 {
                return Some(cast_result::FAILED_ITEM_GONE);
            }
        }
        // CREATE_ITEM arm (`Spell::CheckItems`,
        // `Spell.cpp:7368-7394`): after reagents + totems, as
        // in the oracle.
        if let Some(deny) = self.create_item_deny(caster, spell, target, options) {
            match deny {
                CreateItemDeny::BadTargets => {
                    return Some(cast_result::FAILED_BAD_TARGETS);
                }
                CreateItemDeny::NoSpace { .. } => {
                    return Some(cast_result::FAILED_DONT_REPORT);
                }
            }
        }
        // Enchant arms (`Spell::CheckItems`,
        // `Spell.cpp:7395-7442`): after the create-item arm,
        // as in the oracle. Every permanent (`ENCHANT_ITEM`)
        // or temporary (`ENCHANT_ITEM_TEMPORARY`) effect
        // resolves the same item target the fix-3 target-item
        // arm reads: a missing row — or a non-item target,
        // the oracle `getItemTarget` null — fails `ITEM_GONE`
        // (`:7397-7399`, `:7421-7423`). Only the permanent
        // variant gates on level: a template `item_level`
        // below the spell `base_level` fails `LOWLEVEL`
        // (`:7401-7402`; the temporary arm, `:7419-7439`,
        // carries no such check). The trade-slot block
        // (`:7404-7416`, `:7425-7437`) fires on the
        // `ENCHANT_OWN_ITEM_ONLY` attribute bit. Trade
        // plumbing is unmodeled (`in_trade_items` is empty
        // everywhere staged — populating it stays JEF-581),
        // so any present item stands in for the trade slot
        // (probe-pinned simplification: an owned
        // own-item-only enchant passes in the oracle and
        // fails here — named residual). Past the
        // attribute bit, a trade-marked item resolves its
        // misc-selected enchant id in the DBC table: an
        // unknown id fails `ERROR` (`:7411-7413`,
        // `:7432-7434`); a known id whose `m_flags` slot
        // carries `ENCHANTMENT_CAN_SOULBOUND` fails
        // `NOT_TRADEABLE` (`:7414-7415`, `:7435-7436`),
        // otherwise it passes. `ENCHANT_HELD_ITEM` carries
        // no gate (`:7440-7442`).
        for eff in &spell.effects {
            if eff.effect != effect::ENCHANT_ITEM && eff.effect != effect::ENCHANT_ITEM_TEMPORARY {
                continue;
            }
            let row = match target {
                CastTarget::Item(item_guid) => player
                    .deferred
                    .inventory
                    .iter()
                    .find(|row| row.item.item_guid == item_guid.counter()),
                _ => None,
            };
            let Some(row) = row else {
                return Some(cast_result::FAILED_ITEM_GONE);
            };
            if eff.effect == effect::ENCHANT_ITEM
                && self
                    .stores
                    .item_prototypes
                    .get(row.item.item_id)
                    .is_some_and(|proto| proto.item_level < spell.base_level)
            {
                return Some(cast_result::FAILED_LOWLEVEL);
            }
            if spell.attributes_ex2 & SPELL_ATTR_EX2_ENCHANT_OWN_ITEM_ONLY != 0 {
                return Some(cast_result::FAILED_NOT_TRADEABLE);
            }
            if let CastTarget::Item(item_guid) = target
                && self.in_trade_items.contains(&item_guid.counter())
            {
                let entry = u32::try_from(eff.misc_value)
                    .ok()
                    .and_then(|id| self.stores.item_prototypes.item_enchantments().get(id));
                let Some(entry) = entry else {
                    return Some(cast_result::FAILED_ERROR);
                };
                if entry.slot & ENCHANTMENT_CAN_SOULBOUND != 0 {
                    return Some(cast_result::FAILED_NOT_TRADEABLE);
                }
            }
        }
        // Disenchant arms (`Spell::CheckItems`,
        // `Spell.cpp:7443-7461`): after the enchant arms,
        // as in the oracle. Every `DISENCHANT` (99) effect
        // resolves the same item target the fix-3 target-item
        // arm reads: a missing row — or a non-item target,
        // the oracle `getItemTarget` null (`:7445`) — fails
        // `CANT_BE_DISENCHANTED`; a loot-disabled instance
        // (`HasGeneratedLoot`, `:7445`) fails the same; a
        // trade-slot item (`GetOwnerGuid != caster`, `:7448-7450`,
        // `in_trade_items` here) fails the same; a null
        // prototype (`:7452-7454`) fails the same; a missing
        // `DisenchantID` or `NO_DISENCHANT` flag (`:7456-7458`)
        // fails the same. No handler, loot, or craft-skill
        // code here — gate only (handler stays JEF-484).
        for eff in &spell.effects {
            if eff.effect != effect::DISENCHANT {
                continue;
            }
            let row = match target {
                CastTarget::Item(item_guid) => player
                    .deferred
                    .inventory
                    .iter()
                    .find(|row| row.item.item_guid == item_guid.counter()),
                _ => None,
            };
            let Some(row) = row else {
                return Some(cast_result::FAILED_CANT_BE_DISENCHANTED);
            };
            if row.item.generated_loot != 0 {
                return Some(cast_result::FAILED_CANT_BE_DISENCHANTED);
            }
            if let CastTarget::Item(item_guid) = target
                && self.in_trade_items.contains(&item_guid.counter())
            {
                return Some(cast_result::FAILED_CANT_BE_DISENCHANTED);
            }
            let Some(proto) = self.stores.item_prototypes.get(row.item.item_id) else {
                return Some(cast_result::FAILED_CANT_BE_DISENCHANTED);
            };
            if proto.disenchant_id == 0 || proto.flags & ITEM_FLAG_NO_DISENCHANT != 0 {
                return Some(cast_result::FAILED_CANT_BE_DISENCHANTED);
            }
        }
        // Ammo arm (`Spell::CheckItems`,
        // `Spell.cpp:7462-7526`): after the disenchant arm,
        // as in the oracle.
        if let Some(reason) = self.ammo_deny(caster, spell) {
            return Some(reason);
        }
        None
    }

    /// `CREATE_ITEM` bag pre-check (`Spell::CheckItems`,
    /// `Spell.cpp:7372-7389`). Only the idx0 non-triggered
    /// create effect arms: later effect slots and triggered
    /// casts skip (`:7374`). A null unit target skips (the
    /// oracle `if (Unit* target = ...)` guard at `:7376`); a
    /// non-player target fails `BAD_TARGETS` (`:7378-7379`).
    /// Otherwise the created count (`max(1,
    /// dither(CalculateDamage))`, `:7381`) runs through the
    /// `CanStoreNewItem` equivalent (`can_store_auto` over the
    /// target's bags, `:7384`); a failure carries the victim
    /// plus the equip-error code so the caller can send the
    /// oracle `SendEquipError` (`:7387`) with the silent
    /// `DONT_REPORT` verdict (`:7388`).
    #[allow(clippy::cast_possible_truncation)] // `EffectItemType` to entry id, as in `do_create_item`
    fn create_item_deny(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
        options: &CastOptions,
    ) -> Option<CreateItemDeny> {
        if options.triggered {
            return None;
        }
        let eff = &spell.effects[0];
        if eff.effect != effect::CREATE_ITEM {
            return None;
        }
        // Target resolution (`:7376`): caster-aimed `B` reads
        // the caster, else the explicit unit target; dest,
        // corpse, and item targets carry no unit and skip.
        let victim = if eff.implicit_target_b == tgt::UNIT_CASTER {
            caster
        } else {
            match target {
                CastTarget::SelfCast => caster,
                CastTarget::Unit(victim) if self.unit_base(victim).is_some() => victim,
                _ => return None,
            }
        };
        if !victim.is_player() {
            return Some(CreateItemDeny::BadTargets);
        }
        let item_id = eff.item_type as u32;
        // Gate-time count: the minimum dice roll (no `&mut`
        // RNG at the gate; execution re-rolls live dice in
        // `do_create_item`). Exact for flat counts (all staged
        // shapes); a dice-spread residual on unstaged multi-die
        // creates may pass here and create more at execution.
        let level = self.unit_level(caster);
        let mut roll = MinGateRoll;
        let value =
            spell.calculate_effect_value_bp(0, level, 0, &mut roll, options.custom_base_points[0]);
        let count = if value < 0.0 {
            1
        } else {
            mangos_spells::ditheru(value, &mut roll).max(1)
        };
        let player = self.player(victim)?;
        let err = match self.stores.item_prototypes.get(item_id) {
            // Unknown created entry: the oracle's
            // `CanStoreNewItem` fails closed on a null
            // prototype (same shape as the execution twin
            // `do_create_item`).
            None => crate::inventory::ERR_ITEM_NOT_FOUND,
            Some(proto) => self
                .can_store_auto(
                    player,
                    crate::inventory::NULL_BAG,
                    crate::inventory::NULL_SLOT,
                    proto,
                    count,
                    false,
                    None,
                )
                .err()?,
        };
        Some(CreateItemDeny::NoSpace { victim, err })
    }

    /// Item/spell fit (`Item::IsFitToSpellRequirements`,
    /// `Item.cpp:939-966`): class with the 13419 cloak
    /// exception, subclass mask, and the inventory-type mask
    /// (item-target sources only, `TARGET_FLAG_ITEM`,
    /// `SpellDefines.h:101`). Shared by the target-item arm
    /// and the equipped scan below; the damage-phase twin
    /// (`equipped_weapon_fits`, damage.rs:468-503) stays where
    /// it is.
    #[allow(clippy::cast_possible_wrap)] // `int32(itemClass)`, as in the oracle
    fn item_fits_spell_requirements(
        spell: &SpellEntry,
        class: u32,
        subclass: u32,
        inventory_type: u32,
    ) -> bool {
        // `INVTYPE_CLOAK` (`ItemPrototype.h:118`); the 13419
        // exception (`Item.cpp:943-946`).
        const ENCHANT_CLOAK_MINOR_AGILITY: u32 = 13419;
        const INVTYPE_CLOAK: u32 = 16;
        const TARGET_FLAG_ITEM: u32 = 0x10;
        if spell.equipped_item_class != -1 {
            if spell.id == ENCHANT_CLOAK_MINOR_AGILITY && inventory_type == INVTYPE_CLOAK {
                return true;
            }
            if spell.equipped_item_class != class as i32 && spell.id != ENCHANT_CLOAK_MINOR_AGILITY
            {
                return false;
            }
            if spell.equipped_item_subclass_mask != 0
                && spell.equipped_item_subclass_mask & (1 << subclass) == 0
            {
                return false;
            }
        }
        if spell.equipped_item_inventory_mask != 0
            && spell.targets & TARGET_FLAG_ITEM != 0
            && spell.equipped_item_inventory_mask & (1 << inventory_type) == 0
        {
            return false;
        }
        true
    }

    /// Equipped-item scan
    /// (`Player::HasItemFitToSpellReqirements`,
    /// `Player.cpp:19535-19578`): weapon slots
    /// `MAINHAND..TABARD` minus the attack-type ignore, armor
    /// slots `HEAD..MAINHAND` plus offhand shield plus ranged.
    /// `GetWeaponAttackType` (`SpellEntry.cpp:431`): ranged
    /// damage class or auto-repeat wands read ranged (no
    /// ignore); off-hand-attributed melee ignores the main
    /// hand; everything else ignores the off hand
    /// (`GetWeaponForAttack` with the useable/broken checks
    /// off — a broken candidate still counts as the ignore
    /// weapon, while `IsBroken` items never satisfy the scan).
    #[allow(clippy::cast_possible_wrap)] // `int32(proto.Class)`, as in the oracle
    fn has_equipped_item_fit(&self, caster: ObjectGuid, spell: &SpellEntry) -> bool {
        // `EquipmentSlots` (`Player.h:483-503`); item classes
        // (`ItemPrototype.h:139-141`).
        const EQUIPMENT_SLOT_START: u8 = 0;
        const EQUIPMENT_SLOT_MAINHAND: u8 = 15;
        const EQUIPMENT_SLOT_OFFHAND: u8 = 16;
        const EQUIPMENT_SLOT_RANGED: u8 = 17;
        const EQUIPMENT_SLOT_TABARD: u8 = 18;
        const ITEM_CLASS_WEAPON: u32 = 2;
        const ITEM_CLASS_ARMOR: u32 = 4;
        // `SPELL_ATTR_EX2_AUTO_REPEAT` (wands),
        // `SpellDefines.h:858`.
        const ATTR_EX2_AUTO_REPEAT: u32 = 0x20;
        let Some(player) = self.player(caster) else {
            return true;
        };
        let ranged = spell.dmg_class == dmg_class::RANGED
            || spell.attributes_ex2 & ATTR_EX2_AUTO_REPEAT != 0;
        let ignore_slot = if ranged {
            None
        } else if spell.attributes_ex3 & ATTR_EX3_REQUIRES_OFFHAND_WEAPON != 0 {
            Some(EQUIPMENT_SLOT_MAINHAND)
        } else {
            Some(EQUIPMENT_SLOT_OFFHAND)
        };
        // `GetWeaponForAttack(attackType)` with both checks off
        // (`Player.cpp:8464-8493`): the slot weapon, if any,
        // regardless of breakage.
        let ignore_guid = ignore_slot.and_then(|slot| {
            player
                .deferred
                .inventory
                .iter()
                .find(|row| row.bag == 0 && row.slot == slot)
                .filter(|row| {
                    self.stores
                        .item_prototypes
                        .get(row.item.item_id)
                        .is_some_and(|proto| proto.class == ITEM_CLASS_WEAPON)
                })
                .map(|row| row.item.item_guid)
        });
        let fits_slot = |slot: u8| -> bool {
            let Some(row) = player
                .deferred
                .inventory
                .iter()
                .find(|row| row.bag == 0 && row.slot == slot)
            else {
                return false;
            };
            if Some(row.item.item_guid) == ignore_guid {
                return false;
            }
            let Some(proto) = self.stores.item_prototypes.get(row.item.item_id) else {
                return false;
            };
            // `Item::IsBroken` (`Item.h:74`): a max durability
            // with a zero reading never satisfies.
            if proto.max_durability > 0 && row.item.durability == 0 {
                return false;
            }
            Self::item_fits_spell_requirements(
                spell,
                proto.class,
                proto.subclass,
                proto.inventory_type,
            )
        };
        if spell.equipped_item_class == ITEM_CLASS_WEAPON as i32 {
            (EQUIPMENT_SLOT_MAINHAND..EQUIPMENT_SLOT_TABARD).any(&fits_slot)
        } else if spell.equipped_item_class == ITEM_CLASS_ARMOR as i32 {
            (EQUIPMENT_SLOT_START..EQUIPMENT_SLOT_MAINHAND).any(&fits_slot)
                || fits_slot(EQUIPMENT_SLOT_OFFHAND)
                || fits_slot(EQUIPMENT_SLOT_RANGED)
        } else {
            // Other classes log and fail in the oracle
            // (`Player.cpp:19572-19575`); class -1 returns true
            // before the switch (`:19537-19538`).
            spell.equipped_item_class < 0
        }
    }

    /// Consumable full-health/full-power scan body
    /// (`Spell.cpp:7204-7253`): resolves the cast-item
    /// entry from the instance row, then scans every
    /// effect as documented at the call site.
    fn check_consumable_full(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        cast_item: CastItemCtx,
    ) -> Option<u8> {
        let player = self.player(caster)?;
        let row = player
            .deferred
            .inventory
            .iter()
            .find(|row| row.item.item_guid == cast_item.item_guid);
        let entry = row.map_or(cast_item.item_entry, |row| row.item.item_id);
        if self
            .stores
            .item_prototypes
            .get(entry)
            .is_none_or(|proto| proto.class != ITEM_CLASS_CONSUMABLE)
        {
            return None;
        }
        let mut fail_reason: Option<u8> = None;
        for effect in &spell.effects {
            // Pet-aimed slots are skipped: the unit target
            // is not the real target (`:7211-7213`).
            if effect.implicit_target_a == tgt::UNIT_CASTER_PET {
                continue;
            }
            if effect.effect == effect::HEAL {
                if self.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH)
                    == self.unit_value_u32(victim, offsets::UNIT_FIELD_MAXHEALTH)
                {
                    fail_reason = Some(cast_result::FAILED_ALREADY_AT_FULL_HEALTH);
                } else {
                    fail_reason = None;
                    break;
                }
            }
            if effect.effect == effect::ENERGIZE {
                // Misc outside `0..MAX_POWERS` (`MAX_POWERS`
                // 5, `SharedDefines.h:160`) fails.
                if effect.misc_value < 0 || effect.misc_value >= 5 {
                    fail_reason = Some(cast_result::FAILED_ALREADY_AT_FULL_POWER);
                } else {
                    let power = effect.misc_value as u32;
                    if self.unit_power(victim, power) == self.unit_max_power(victim, power) {
                        fail_reason = Some(cast_result::FAILED_ALREADY_AT_FULL_POWER);
                    } else {
                        fail_reason = None;
                        break;
                    }
                }
            }
        }
        fail_reason
    }

    /// Cast-time LOS helpers (`Map::isInLineOfSight`
    /// static half, `Map.cpp:3041`; the dynamic-tree
    /// half is S3 and fails open here, exactly like a
    /// missing tile). Heights follow the oracle:
    /// caster collision height (`GetCollisionHeight`),
    /// unit/corpse target +1.0 (`GetLosCheckPosition`),
    /// ground destination +2.0 (the `IsWithinLOS`
    /// default). M2 models count (`ignoreM2Model`
    /// defaults true at the oracle seam). Vmap-wide
    /// gating is the helper's own fail-open
    /// (`vmap.enableLOS` off or no tiles → clear).
    /// Caster collision height (model height x scale;
    /// 1.0 for non-unit casters, as in
    /// `IsWithinLOSAtPosition`).
    fn los_caster_height(&self, caster: ObjectGuid) -> f32 {
        self.unit_base(caster)
            .map_or(1.0, |u| u.model_collision_height)
    }

    /// Unit-target LOS (`Spell.cpp:5621`).
    fn unit_los_clear(&mut self, caster: ObjectGuid, victim: ObjectGuid) -> bool {
        let (Some(cpos), Some(vpos)) = (self.unit_position(caster), self.unit_position(victim))
        else {
            return false;
        };
        self.is_in_line_of_sight(
            cpos.x,
            cpos.y,
            cpos.z + self.los_caster_height(caster),
            vpos.x,
            vpos.y,
            vpos.z + 1.0,
            true,
        )
    }

    /// Ground-destination LOS (`Spell.cpp:5797`).
    fn point_los_clear(&mut self, caster: ObjectGuid, x: f32, y: f32, z: f32) -> bool {
        let Some(cpos) = self.unit_position(caster) else {
            return false;
        };
        self.is_in_line_of_sight(
            cpos.x,
            cpos.y,
            cpos.z + self.los_caster_height(caster),
            x,
            y,
            z,
            true,
        )
    }

    /// Resurrect-corpse LOS (`Spell.cpp:5916`):
    /// corpse check position to caster check
    /// position, both +1.0.
    fn corpse_los_clear(&mut self, corpse: ObjectGuid, caster: ObjectGuid) -> bool {
        let (Some(corpse_pos), Some(caster_pos)) = (
            self.corpses.get(&corpse).map(|c| c.world.position()),
            self.unit_position(caster),
        ) else {
            return false;
        };
        self.is_in_line_of_sight(
            corpse_pos.x,
            corpse_pos.y,
            corpse_pos.z + 1.0,
            caster_pos.x,
            caster_pos.y,
            caster_pos.z + 1.0,
            true,
        )
    }

    /// Check-target-creature-type: aura 8179 exempts
    /// the target; Curse of Doom (603) refuses
    /// player-owned targets outright and widens to
    /// all types; Dismiss Pet (2641) and Taming Lesson
    /// (23356) clear the mask. A zero target mask
    /// (creature type NONE) passes any spell mask.
    pub(crate) fn check_target_creature_type(
        &self,
        spell: &SpellEntry,
        target: ObjectGuid,
    ) -> bool {
        if self.aura_holders(target).iter().any(|h| h.spell_id == 8179) {
            return true;
        }
        let mut mask = spell.target_creature_type;
        if spell.id == 603 {
            // Charmer/owner check via the
            // summoned-by/charmed-by fields.
            let player_owned = target.is_player()
                || self.unit_base(target).is_some_and(|unit| {
                    let values = unit.world.object.values();
                    let owner = values.get_guid(offsets::UNIT_FIELD_SUMMONEDBY);
                    let charmer = values.get_guid(offsets::UNIT_FIELD_CHARMEDBY);
                    owner.is_player() || charmer.is_player()
                });
            if player_owned {
                return false;
            }
            mask = 0x7FF;
        }
        if spell.id == 2641 || spell.id == 23356 {
            mask = 0;
        }
        if mask == 0 {
            return true;
        }
        let target_mask = self.creature_type_mask(target);
        target_mask == 0 || (i32::from_ne_bytes(mask.to_ne_bytes()) & target_mask) != 0
    }

    /// Take reagents (`Spell::TakeReagents`, `Spell.cpp:5275-5294`):
    /// destroy the reagent counts from the player caster's inventory;
    /// the actor persists the row changes from the emitted event. When
    /// the cast item is also a reagent, consume the gate-time bumped
    /// count (`:7327-7342` mirror: nearly-spent negative-charge slot
    /// bumps by one) and null the cast item so `TakeCastItem` is
    /// skipped, as in the oracle.
    fn take_reagents(&mut self, caster: ObjectGuid, spell: &SpellEntry, cast: &mut ActiveCast) {
        if !caster.is_player()
            || self.ignore_item_requirements(cast.triggered, cast.triggered_by_spell)
        {
            return;
        }
        let mut remaining_cast_item = cast.cast_item;
        let mut changes: Vec<(u32, u32)> = Vec::new();
        for (i, reagent) in spell.reagents.iter().enumerate() {
            if *reagent <= 0 || spell.reagent_counts[i] == 0 {
                continue;
            }
            let mut required = spell.reagent_counts[i];
            if let Some(ci) = remaining_cast_item
                && ci.item_entry == *reagent as u32
                && let Some(proto) = self.stores.item_prototypes.get(*reagent as u32)
                && proto.item_id == *reagent as u32
            {
                let cast_slot_reads: Vec<i32> = self.player(caster).map_or(Vec::new(), |player| {
                    player
                        .deferred
                        .inventory
                        .iter()
                        .find(|row| row.item.item_guid == ci.item_guid)
                        .map_or(Vec::new(), |row| {
                            row.item
                                .charges
                                .split_whitespace()
                                .map(|token| token.parse().unwrap_or(0))
                                .collect()
                        })
                });
                for (slot, spell_row) in proto.spells.iter().enumerate() {
                    if spell_row.charges < 0
                        && cast_slot_reads.get(slot).copied().unwrap_or(0).abs() < 2
                        && required > 1
                    {
                        required += 1;
                        break;
                    }
                }
                remaining_cast_item = None;
                cast.cast_item = None;
            }
            if let Some(player) = self.player_mut(caster) {
                changes.extend(player.destroy_item_count(*reagent as u32, required));
            }
        }
        if !changes.is_empty() {
            self.events.push(MapEvent::ItemCountsChanged {
                player: caster,
                changes,
            });
        }
    }

    /// Ammo consumption (`Spell.cpp:5304`, S9x1):
    /// player-only, exempt ids (Blind 2094, Net-o-Matic
    /// 13099/13119, Expose Weakness 23577), ranged
    /// attacks only. The ranged gate mirrors
    /// `GetWeaponAttackType` (`SpellEntry.cpp:431`):
    /// ranged damage class, or auto-repeat (wands) —
    /// never the uses-ranged-slot packet attribute.
    /// Wands take no ammo (the oracle early-returns —
    /// closes the D36 wand item). Stackable thrown
    /// loses one equipped round and pouch ammo is
    /// destroyed via the inventory. Non-stackable
    /// thrown loses 1 durability point on the equipped
    /// row (`Player.cpp:4933`, S9x2; zero-durability
    /// mod-stripping stays unmodeled).
    pub(crate) fn take_ammo(&mut self, caster: ObjectGuid, spell: &SpellEntry) {
        const EQUIPMENT_SLOT_RANGED: u8 = 17;
        const INVTYPE_THROWN: u32 = 25;
        const ITEM_CLASS_WEAPON: u32 = 2;
        const SUBCLASS_WAND: u32 = 19;
        // `SPELL_ATTR_EX2_AUTO_REPEAT` (wands),
        // `SpellDefines.h:858`.
        const ATTR_EX2_AUTO_REPEAT: u32 = 0x20;
        // Ranged-attack gate: `GetWeaponAttackType`
        // (`SpellEntry.cpp:431`) reads ranged for the
        // ranged damage class and for auto-repeat
        // (wands); everything else is main/off-hand.
        let ranged = spell.dmg_class == dmg_class::RANGED
            || spell.attributes_ex2 & ATTR_EX2_AUTO_REPEAT != 0;
        if !caster.is_player() || !ranged {
            return;
        }
        if matches!(spell.id, 2094 | 13099 | 13119 | 23577) {
            return;
        }
        let ranged_id = self.player(caster).and_then(|p| {
            p.deferred
                .inventory
                .iter()
                .find(|row| row.bag == 0 && row.slot == EQUIPMENT_SLOT_RANGED)
                .map(|row| row.item.item_id)
        });
        let Some(ranged_id) = ranged_id else {
            return;
        };
        let Some(weapon) = self.stores.item_prototypes.get(ranged_id) else {
            return;
        };
        // Wands don't have ammo.
        if weapon.class == ITEM_CLASS_WEAPON && weapon.subclass == SUBCLASS_WAND {
            return;
        }
        let mut changes: Vec<(u32, u32)> = Vec::new();
        if weapon.inventory_type == INVTYPE_THROWN {
            // Equipped-row mutation (the shared destroy
            // helper only scans carried slots): stackable
            // thrown loses one round; non-stackable
            // thrown loses 1 durability point
            // (`Player.cpp:4933`). Zero-durability
            // mod-stripping stays unmodeled (no
            // item-mod application runtime).
            if weapon.stackable > 1
                && let Some(player) = self.player_mut(caster)
            {
                let mut consumed = None;
                for rows in [&mut player.deferred.inventory, &mut player.saved.inventory] {
                    if let Some(row) = rows.iter_mut().find(|r| {
                        r.bag == 0 && r.slot == EQUIPMENT_SLOT_RANGED && r.item.item_id == ranged_id
                    }) && row.item.count > 0
                    {
                        row.item.count -= 1;
                        consumed = Some((row.item.item_guid, row.item.count));
                    }
                }
                if let Some(change) = consumed {
                    changes.push(change);
                }
                player.deferred.inventory.retain(|r| r.item.count != 0);
                player.saved.inventory.retain(|r| r.item.count != 0);
            } else if let Some(player) = self.player_mut(caster) {
                // `DurabilityPointLossForEquipSlot`:
                // 1 point off the equipped row,
                // clamped at zero.
                for rows in [&mut player.deferred.inventory, &mut player.saved.inventory] {
                    if let Some(row) = rows.iter_mut().find(|r| {
                        r.bag == 0 && r.slot == EQUIPMENT_SLOT_RANGED && r.item.item_id == ranged_id
                    }) {
                        row.item.durability = row.item.durability.saturating_sub(1);
                    }
                }
            }
        } else {
            let ammo_id = self.unit_value_u32(caster, offsets::PLAYER_AMMO_ID);
            if ammo_id != 0
                && let Some(player) = self.player_mut(caster)
            {
                changes.extend(player.destroy_item_count(ammo_id, 1));
            }
        }
        if !changes.is_empty() {
            self.events.push(MapEvent::ItemCountsChanged {
                player: caster,
                changes,
            });
        }
    }

    #[allow(clippy::too_many_lines)] // one cast path
    pub(crate) fn execute_cast(&mut self, caster: ObjectGuid, mut cast: ActiveCast) {
        let Some(spell) = self.stores.spells.get(cast.spell_id).cloned() else {
            return;
        };
        let alive = self.unit_base_mut(caster).is_some_and(|u| u.is_alive());
        // Triggered casts complete even from a dead
        // caster (death-event spells).
        if !alive && !cast.triggered {
            return;
        }

        // Landing range re-check (`Spell::cast`,
        // `Spell.cpp:3765` → `CheckCast(false)` →
        // `CheckRange(false)`, `:5837` + `:6982-6983`;
        // EXC-GAT-33 CLOSED): the generic unit-target max
        // re-runs at landing with the non-strict bonus
        // (+6.25 player, +2.25 creature) plus a fresh
        // ability leeway, against the 3D combat distance;
        // the RAW DBC min re-runs unchanged (no bonus,
        // like the strict arm). Skips mirror the strict
        // tail exactly: triggered / aura-triggered
        // (`:5833-5835`), next-swing (D5, `:6957`),
        // self casts (`target != m_caster`), combat-range
        // spells (own arm, no bonus split), and every
        // non-explicit-unit mode (the strict arm runs
        // inside that arm only). A failed landing
        // interrupts before any power take, cooldown,
        // reagent, or effect (`SendInterrupted(2)` +
        // `SendCastResult`, `:3766-3769`), so this sits
        // ahead of the power take below. Residuals:
        // dest re-check (static dests can never newly
        // fail), combat-range re-check at landing (no
        // bonus split there), face re-check at landing.
        let explicit_unit_mode = matches!(
            spell
                .effects
                .iter()
                .find(|e| e.effect != effect::NONE)
                .map_or(tgt::UNIT_CASTER, |e| e.implicit_target_a),
            tgt::UNIT_ENEMY
                | tgt::UNIT_FRIEND
                | tgt::UNIT
                | tgt::UNIT_FRIEND_CHAIN_HEAL
                | tgt::UNIT_RAID
                | tgt::UNIT_RAID_AND_CLASS
                | tgt::UNIT_SCRIPT_NEAR_CASTER
                | tgt::LOCATION_CASTER_TARGET_POSITION
                | tgt::UNIT_PARTY
        );
        if let CastTarget::Unit(victim) = cast.target
            && victim != caster
            && !cast.triggered
            && !cast.triggered_by_aura
            && spell.range_index != SPELL_RANGE_IDX_COMBAT
            && spell.attributes & (SPELL_ATTR_ON_NEXT_SWING | SPELL_ATTR_ON_NEXT_SWING_NO_DAMAGE)
                == 0
            && explicit_unit_mode
        {
            let landing_bonus = if caster.is_player() {
                LANDING_PLAYER_RANGE_BONUS
            } else {
                LANDING_CREATURE_RANGE_BONUS
            };
            let max_range = self.apply_spell_mod(
                caster,
                &spell,
                spellmod::RANGE,
                spell.range_max(&self.stores.spells.tables),
                false,
                Some(&mut cast.applied_mods),
            ) + landing_bonus
                + self.leeway_bonus_range_ability(caster, victim);
            let dist = self.combat_distance(caster, victim);
            if dist > max_range {
                self.send_spell_failed_other(caster, spell.id);
                self.send_cast_result(caster, spell.id, cast_result::FAILED_OUT_OF_RANGE);
                return;
            }
            let raw_min = spell.range_min(&self.stores.spells.tables);
            if raw_min > 0.0 && dist < raw_min {
                self.send_spell_failed_other(caster, spell.id);
                self.send_cast_result(caster, spell.id, cast_result::FAILED_TOO_CLOSE);
                return;
            }
        }

        // Power + cooldowns at execution, split:
        // power-take early-returns only for cast-item
        // and aura-triggered casts (a plain triggered
        // cast still pays, unchecked); the GCD was
        // already armed once at cast start
        // (`Spell::prepare`, `Spell.cpp:3593`) and is
        // never re-armed here; the cooldown send adds
        // the spell/category cooldown for every cast.
        if cast.cast_item.is_none()
            && !cast.triggered_by_aura
            && (caster.is_player() || caster.is_creature_or_pet())
        {
            let power_cost = spell.power_cost(
                self.unit_power(caster, spell.power_type),
                self.unit_max_power(caster, spell.power_type),
                self.unit_value_u32(caster, offsets::UNIT_FIELD_HEALTH),
                self.unit_base(caster).map_or(0, |u| u.create_mana),
                self.unit_base(caster).map_or(0, |u| u.create_health),
                self.power_cost_rank(caster, &spell),
                self.power_cost_flat_mod(caster, spell.school),
                self.unit_level(caster),
                self.power_cost_pct_mult(caster, spell.school),
            );
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let power_cost = self
                .apply_spell_mod(
                    caster,
                    &spell,
                    spellmod::COST,
                    power_cost as f32,
                    true,
                    Some(&mut cast.applied_mods),
                )
                .max(0.0) as u32;
            let current = self.unit_power(caster, spell.power_type);
            self.unit_set_power(caster, spell.power_type, current.saturating_sub(power_cost));
            // Take-power five-second timer: a positive
            // mana spend without the dont-block-mana-regen
            // flag (0x02000000) arms last-mana-use.
            if spell.power_type as usize == mangos_entities::unit::POWER_MANA
                && power_cost > 0
                && spell.attributes_ex2 & 0x0200_0000 == 0
                && let Some(u) = self.unit_base_mut(caster)
            {
                u.set_last_mana_use(spell.id);
            }
        }
        if let Some(item) = cast.cast_item {
            self.add_cooldowns_item(caster, &spell, item, &mut cast.applied_mods);
        } else {
            self.add_cooldowns(caster, &spell, &mut cast.applied_mods, None);
        }
        // Take reagents (before handle-effects so a
        // crafted item can land in the freed slot).
        self.take_reagents(caster, &spell, &mut cast);
        // Take ammo after reagents (oracle order).
        self.take_ammo(caster, &spell);
        // Script on-cast hook (after power/reagents).
        self.spell_script_on_cast(caster, &spell, cast.target);

        let victims = self.collect_targets(caster, &spell, cast.target);
        // Bonus-threat spells (immediate phase before
        // effects, `Spell.cpp:4044`).
        self.handle_threat_spells(caster, &spell, &victims);
        // Chain-jump falloff base (`Spell.cpp:2015`,
        // `SpellEntry.cpp:687`): the `DmgMultiplier`
        // through the EFFECT_PAST_FIRST spellmod,
        // adjusted once per cast so charge consumption
        // composes with the effect-value mods. Each
        // chain-fill hit takes this to its jump-index
        // power (`m_damageMultipliers` accumulation);
        // single-target fills stay at x1.0.
        let chain_falloff: Option<f32> = {
            let eff_index = spell
                .effects
                .iter()
                .position(|e| e.effect != effect::NONE)
                .unwrap_or(0);
            let eff = &spell.effects[eff_index];
            // S16: the explicit-target chain arms (A=6,
            // `Spell.cpp:2318-2419`; A=45, `:2949-3005`)
            // ride the same falloff as the near-caster
            // chain fills.
            let chain_fill = matches!(
                eff.implicit_target_a,
                tgt::UNIT_ENEMY_NEAR_CASTER
                    | tgt::UNIT_FRIEND_NEAR_CASTER
                    | tgt::UNIT_ENEMY
                    | tgt::UNIT_FRIEND_CHAIN_HEAL
            );
            if chain_fill && eff.chain_target > 1 {
                Some(self.apply_spell_mod(
                    caster,
                    &spell,
                    spellmod::EFFECT_PAST_FIRST,
                    eff.dmg_multiplier,
                    true,
                    Some(&mut cast.applied_mods),
                ))
            } else {
                None
            }
        };
        // Persistent area aura runs once per cast at
        // the destination (executed from the location
        // target list, not per unit victim).
        if let Some(eff_index) = spell
            .effects
            .iter()
            .position(|e| e.effect == effect::PERSISTENT_AREA_AURA)
        {
            let dest = self.cast_dest(caster, &spell, cast.target);
            self.spawn_dynobject(
                caster,
                &spell,
                eff_index,
                dest,
                Some(&mut cast.applied_mods),
            );
        }
        let caster_level = self.unit_level(caster);
        let mut hits: Vec<ObjectGuid> = Vec::new();
        let mut misses: Vec<(ObjectGuid, u8, Option<u8>)> = Vec::new();
        let mut hit_victims: Vec<ObjectGuid> = Vec::new();
        for victim in &victims {
            // Evade gate (`SpellCaster::SpellHitResult`,
            // `SpellCaster.cpp:169-171`): a creature in evade
            // mode misses every spell at launch, ahead of
            // immunity, reflection, and the hit rolls, with
            // no self exclusion.
            if victim.is_creature() && self.is_in_evade_mode(*victim) {
                misses.push((*victim, SPELL_MISS_EVADE, None));
                continue;
            }
            // Spell-level immunity (take-target miss
            // condition): damage-immune (hostile only)
            // or spell-immune -> immune miss.
            #[allow(clippy::cast_possible_wrap)]
            let school_mask = 1i32 << spell.school;
            if *victim != caster
                && ((!spell_is_positive_for_target(&spell)
                    && self.is_immune_to_damage(*victim, school_mask, Some(&spell)))
                    || self.is_immune_to_spell(*victim, &spell, false))
            {
                misses.push((*victim, 7, None)); // immune
                continue;
            }
            // Spell reflection (`SpellCaster::SpellHitResult`,
            // `SpellCaster.cpp:198-211`): a reflectable spell cast
            // at another unit rolls the victim's reflect chance
            // (flat `SPELL_AURA_REFLECT_SPELLS` plus the
            // school-masked `SPELL_AURA_REFLECT_SPELLS_SCHOOL`
            // list) before any hit/resist roll. Self casts and
            // positive spells never reflect (the oracle returns
            // `SPELL_MISS_NONE` for both before the roll).
            if *victim != caster && is_reflectable_spell(&spell) {
                #[allow(clippy::cast_possible_wrap)]
                let school_mask = 1i32 << spell.school;
                let chance = self.total_aura_modifier(*victim, aura_type::REFLECT_SPELLS, None)
                    + self.total_aura_modifier(
                        *victim,
                        aura_type::REFLECT_SPELLS_SCHOOL,
                        Some(school_mask),
                    );
                #[allow(clippy::cast_precision_loss)]
                if chance > 0 && self.spell_rng().frand01() * 100.0 < chance as f32 {
                    // Gameobject casters fizzle the chained hit
                    // (`Spell.cpp:1124-1131`, JEF-515): with no
                    // unit caster — or a gameobject original
                    // caster (trap shape) — the oracle stamps
                    // IMMUNE and never rolls against the caster,
                    // so the caster GO takes no effect pass
                    // (`Spell.cpp:1379-1385` runs the reflected
                    // hit on a unit caster only).
                    if caster.is_game_object()
                        || cast.original_caster.is_some_and(ObjectGuid::is_game_object)
                    {
                        misses.push((*victim, SPELL_MISS_REFLECT, Some(SPELL_MISS_IMMUNE)));
                        continue;
                    }
                    // Chained resolution (`Spell.cpp:1136-1139`):
                    // the reflected spell rolls to hit the caster,
                    // but the self-hit rule always yields NONE
                    // (`SpellCaster.cpp:179-180`), so a second
                    // REFLECT is unreachable; the oracle still
                    // degrades it to parry. The GO miss entry
                    // carries that byte (`Spell.cpp:4773-4774`);
                    // the effect pass below runs on the caster
                    // (`Spell.cpp:1379-1382`, delayed-launch twin
                    // at `:2000`). The caster joins the effect
                    // victims only, never the GO hit list.
                    misses.push((*victim, SPELL_MISS_REFLECT, Some(SPELL_MISS_NONE)));
                    hit_victims.push(caster);
                    continue;
                }
            }
            // Self casts always hit
            // (`SpellCaster::SpellHitResult`,
            // `SpellCaster.cpp:179-180`): the oracle
            // returns `SPELL_MISS_NONE` for
            // `pVictim == this` before positivity,
            // damage immunity, reflection, and the
            // class switch, for every damage class. It
            // sits here (after the immunity and
            // reflection arms, which already skip self
            // victims) rather than at the loop top so
            // the evade gate keeps its C++ first
            // position; the skipped arms are no-ops
            // for self victims either way.
            if *victim == caster {
                hits.push(*victim);
                hit_victims.push(*victim);
                continue;
            }
            // Target-aware positivity gate (EXC-CBT-14,
            // `SpellCaster::SpellHitResult`,
            // `SpellCaster.cpp:184`): a spell positive for this
            // victim auto-hits after the self arm, for every
            // damage class — positive melee/ranged spells take
            // the hit without rolling `meleeResult`. The verdict
            // reads the pair (`is_hostile_pair`, as at the
            // cast-time gate), not the target-agnostic spell
            // flag. Immunity and reflection keep their positions
            // above (both skip self victims; reflection keeps
            // the target-agnostic read, so a generally-positive
            // spell stays unreflectable).
            if spell.is_positive_spell_for(!Self::is_hostile_pair(caster, *victim)) {
                hits.push(*victim);
                hit_victims.push(*victim);
                continue;
            }
            if spell_meleedamage(spell.dmg_class) {
                // `MeleeSpellHitResult`
                // (`SpellCaster.cpp:375`): miss,
                // mechanic resist, dodge, parry, block.
                match self.melee_spell_hit_result(
                    caster,
                    *victim,
                    &spell,
                    Some(&mut cast.applied_mods),
                ) {
                    SPELL_MISS_NONE => {
                        hits.push(*victim);
                        hit_victims.push(*victim);
                    }
                    miss => {
                        misses.push((*victim, miss, None));
                    }
                }
            } else if spell.dmg_class == dmg_class::NONE {
                // `SPELL_DAMAGE_CLASS_NONE` auto-hits
                // (`SpellCaster::SpellHitResult`,
                // `SpellCaster.cpp:215-216`): the class
                // switch returns `SPELL_MISS_NONE`
                // without consulting the magic roll.
                hits.push(*victim);
                hit_victims.push(*victim);
            } else {
                // Magic auto-hit gates
                // (`SpellCaster::MagicSpellHitResult`,
                // `SpellCaster.cpp:493-504`, in oracle
                // order): dead victims (skinning and
                // friends), `IGNORE_RESISTANCES`
                // spells (custom flag, absent from the
                // 1.12 DBCs), and `NO_SPELL_DEFENSE`
                // creatures never roll.
                let no_spell_defense = victim.is_creature()
                    && self
                        .creature(*victim)
                        .is_some_and(|c| c.info.static_flags1 & STATIC_FLAG_NO_SPELL_DEFENSE != 0);
                if !self.unit_is_alive(*victim)
                    || spell.attributes_ex4 & ATTR_EX4_IGNORE_RESISTANCES != 0
                    || no_spell_defense
                {
                    hits.push(*victim);
                    hit_victims.push(*victim);
                    continue;
                }
                let hit_chance =
                    self.magic_hit_chance(caster, *victim, &spell, Some(&mut cast.applied_mods));
                let roll = self.spell_rng().frand01() * 100.0;
                if roll < hit_chance {
                    hits.push(*victim);
                    hit_victims.push(*victim);
                } else {
                    misses.push((*victim, 2, None)); // resist
                }
            }
        }

        // Success `SMSG_CAST_RESULT` (`Spell.cpp:3823`): spell id +
        // status 0, ahead of `SMSG_SPELL_GO`. Player casters only
        // (`send_to_player` drops non-players); never for triggered
        // casts. The stock client needs this to close the cast bar
        // (`SPELLCAST_STOP`); without it the bar holds full and the
        // next cast fails locally (JEF-299).
        if !cast.triggered {
            self.send_cast_result(caster, spell.id, 0);
        }
        self.send_spell_go(caster, &cast, &spell, &hits, &misses);
        // Script on-hit miss path.
        if cast.can_trigger_procs {
            for (victim, ..) in &misses {
                self.spell_script_on_hit(caster, &spell, *victim, false);
            }
        }
        // Do-spell-hit miss arm for pickpocket: a failed
        // pickpocket breaks stealth and pulls aggro; a
        // hit keeps stealth. Gated on the effect, not
        // the DBC attribute row.
        if spell.effects.iter().any(|e| e.effect == effect::PICKPOCKET) && !misses.is_empty() {
            self.remove_spells_causing_aura(caster, aura_type::MOD_STEALTH);
            for (victim, ..) in &misses {
                if victim.is_creature() && self.creatures.contains_key(victim) {
                    self.enter_combat(*victim, caster);
                }
            }
        }
        // Take-cast-item runs right after the GO send
        // (the item must outlive the GO packet's
        // cast-item GUID); triggered casts skip it
        // outside trade-item targets, which are
        // unmodeled.
        if let Some(item) = cast.cast_item
            && !cast.triggered
            && caster.is_player()
        {
            self.take_cast_item(caster, item);
        }
        // Weapon attack type (`GetWeaponAttackType`,
        // `SpellEntry.cpp:431`): ranged spells raise as
        // ranged; melee spells needing the off hand
        // raise as off hand; everything else is main
        // hand. Off-hand *swings* stay unmodeled (base
        // attack only, recorded).
        let cast_att_type = if spell.dmg_class == dmg_class::RANGED {
            proc_att_type::RANGED
        } else if spell.dmg_class == dmg_class::MELEE
            && spell.attributes_ex3 & ATTR_EX3_REQUIRES_OFFHAND_WEAPON != 0
        {
            proc_att_type::OFF
        } else {
            proc_att_type::BASE
        };
        // Cast-end proc raise (raised before effect
        // application).
        if cast.can_trigger_procs {
            let main_target = victims.first().copied();
            let ex = if main_target.is_none_or(|t| hit_victims.contains(&t)) {
                proc_ex::CAST_END | proc_ex::NORMAL_HIT
            } else {
                proc_ex::CAST_END | proc_ex::MISS
            };
            let args = ProcArgs {
                target: main_target,
                attacker_flags: cast.proc_attacker_flags,
                victim_flags: proc_flag::NONE,
                proc_ex: ex,
                amount: 1,
                original_amount: 1,
                att_type: cast_att_type,
                proc_spell_id: Some(spell.id),
                triggered_by_aura: cast.from_proc,
                proc_time_ms: self.now_ms,
                applied_mods: &cast.applied_mods,
            };
            self.proc_damage_and_spell(caster, args);
        }
        let ctx = ProcRaiseCtx {
            attacker_flags: cast.proc_attacker_flags,
            victim_flags: cast.proc_victim_flags,
            can_trigger: cast.can_trigger_procs,
            triggered_by_aura: cast.from_proc,
            att_type: cast_att_type,
            applied_mods: cast.applied_mods.clone(),
        };
        // Projectile delay: hits with a flight time are
        // scheduled and land in `update_casts`; the rest
        // apply now. Channeled casts keep the immediate
        // path (no channeled spell in the modeled subset
        // has a projectile speed).
        // Drop-flag input for the finisher tail: any
        // non-caster miss keeps the combo points.
        let missed_non_caster = misses.iter().any(|(missed, ..)| *missed != caster);
        // Single-reflect return flight
        // (`Spell.cpp:1140-1141`): the reflected
        // projectile flies back, adding half the
        // outbound flight again. Multi-reflect casts
        // (and a coexisting self-hit) keep the
        // immediate landing (recorded).
        let reflect_source = if hit_victims.iter().filter(|v| **v == caster).count() == 1 {
            misses
                .iter()
                .filter(|m| m.1 == SPELL_MISS_REFLECT)
                .map(|m| m.0)
                .next()
                .filter(|orig| *orig != caster)
        } else {
            None
        };
        let mut delayed: Vec<DelayedSpellHit> = Vec::new();
        // Chain-hit index in hit order (misses never
        // advance the oracle multiplier, so delayed and
        // immediate hits share one counter).
        let mut jump_index: u32 = 0;
        for victim in hit_victims {
            let falloff = chain_falloff.map_or(1.0, |base| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
                let power = jump_index as i32;
                base.powi(power)
            });
            if chain_falloff.is_some() {
                jump_index += 1;
            }
            let delay = if cast.channeled {
                0
            } else if victim == caster
                && let Some(orig) = reflect_source
            {
                let outbound = self.projectile_delay_ms(caster, orig, spell.speed);
                outbound + outbound / 2
            } else {
                self.projectile_delay_ms(caster, victim, spell.speed)
            };
            if delay > 0 {
                delayed.push(DelayedSpellHit {
                    caster,
                    spell_id: spell.id,
                    caster_level,
                    victim,
                    target: cast.target,
                    applied_mods: cast.applied_mods.clone(),
                    ctx: ctx.clone(),
                    custom_base_points: cast.custom_base_points,
                    cast_item: cast.cast_item,
                    triggered: cast.triggered,
                    triggered_by_aura_spell: cast.triggered_by_aura_spell,
                    triggered_by_spell: cast.triggered_by_spell,
                    script_effect_pick: cast.script_effect_pick,
                    original_caster: cast.original_caster,
                    remaining_ms: delay,
                    finish: false,
                    missed_non_caster,
                    damage_multiplier: falloff,
                });
                continue;
            }
            if !self.apply_effects(
                caster,
                cast.original_caster.unwrap_or(caster),
                caster_level,
                &spell,
                victim,
                match cast.target {
                    CastTarget::Dest(pos) => Some(pos),
                    _ => None,
                },
                Self::script_unit_target(cast.target),
                Some(&mut cast.applied_mods),
                Some(&ctx),
                cast.custom_base_points,
                cast.cast_item,
                cast.triggered,
                cast.triggered_by_aura_spell,
                cast.triggered_by_spell,
                cast.script_effect_pick,
                falloff,
            ) {
                // Finish inside an effect (the fishing
                // water gate): the arm already sent the
                // fail packet; the cast ends here with
                // no channel and no successful-finish
                // tail.
                return;
            }
        }
        // Start channeling. Effects are already applied
        // in this subset, so `MSG_CHANNEL_START` follows
        // their packets (sent first elsewhere).
        if cast.channeled && !cast.channeling {
            self.start_channel(caster, cast, &spell, &hits);
        } else if let Some(last) = delayed.last_mut() {
            // Finish runs when the last delayed target
            // lands.
            last.finish = true;
            self.pending_delayed.extend(delayed);
        } else {
            // Script successful-finish hook with the
            // finishing-move combo tail.
            self.clear_combo_on_spell_finish(caster, &spell, missed_non_caster);
            self.spell_script_on_successful_finish(caster, &spell, cast.target);
            self.remove_exhausted_spell_mods(caster, &cast.applied_mods);
        }
    }

    /// Channel start + state entry: fields, direct
    /// start packet to a player caster, cast retained
    /// with the channel duration as its timer.
    fn start_channel(
        &mut self,
        caster: ObjectGuid,
        mut cast: ActiveCast,
        spell: &SpellEntry,
        hits: &[ObjectGuid],
    ) {
        let duration = self.modded_duration_ms(caster, spell, Some(&mut cast.applied_mods));
        if duration <= 0 || !self.unit_is_alive(caster) {
            return;
        }
        // The channel object is the spell target (C++
        // `SendChannelStart`): usually the first non-caster
        // hit, but channeled self-aura spells (Arcane
        // Missiles: every hit is self) leave no such hit, so
        // a unit cast target fills the gap. Without this the
        // object stays null and periodic triggers cannot
        // resolve the channel target (JEF-258).
        let channel_target =
            hits.iter()
                .copied()
                .find(|g| *g != caster)
                .or_else(|| match cast.target {
                    CastTarget::Unit(g) if g != caster => Some(g),
                    _ => None,
                });
        cast.channeling = true;
        cast.remaining_ms = duration;
        #[allow(clippy::cast_sign_loss)]
        {
            cast.total_ms = duration as u32;
        }
        cast.channel_cost_ms = 1000;
        if let Some(u) = self.unit_base_mut(caster) {
            let values = u.values();
            // Channel start only touches the channel
            // object for a non-caster first hit; a null
            // target leaves the field alone, so an
            // effect-set object (the fishing bobber, set
            // after this point elsewhere and before it
            // here) survives.
            if let Some(target) = channel_target {
                values.set_u64(offsets::UNIT_FIELD_CHANNEL_OBJECT, target.raw());
            }
            values.set_u32(offsets::UNIT_CHANNEL_SPELL, spell.id);
        }
        if self.players.contains_key(&caster) {
            let mut payload = PacketWriter::new();
            payload.write_u32_le(spell.id);
            #[allow(clippy::cast_sign_loss)]
            payload.write_u32_le(duration as u32);
            let packet = WorldPacket::with_body(op::MSG_CHANNEL_START, payload.into_vec());
            self.send_to_player(caster, packet);
        }
        let applied = cast.applied_mods.clone();
        self.casts.insert(caster, cast);
        // CL channel start with the channel duration (S11/JEF-222):
        // countdown-style rendering client-side. Records after the
        // slot insert so the drain snapshot always resolves.
        self.push_cl_event(caster, cl::ClEventKind::Start);
        // Sweeps exhausted mods right after the channel
        // start.
        self.remove_exhausted_spell_mods(caster, &applied);
    }

    /// Channeled tick (update-casting arm + the holder
    /// cost/range arms, folded into the cast because
    /// holder ticking itself stays in `update_auras`
    /// here).
    fn update_channel(&mut self, caster: ObjectGuid, diff_ms: u32) {
        let Some((spell_id, target)) = self.casts.get(&caster).map(|c| (c.spell_id, c.target))
        else {
            return;
        };
        let Some(spell) = self.stores.spells.get(spell_id).cloned() else {
            self.end_channel(caster, true);
            return;
        };
        // Target validity + range (single-target subset
        // of the holder range removal).
        if let CastTarget::Unit(victim) = target
            && victim != caster
        {
            // Unlimited-range channels skip the range
            // re-check only (`SPELL_CUSTOM_CHAN_NO_DIST_LIMIT`,
            // `SpellDefines.h:952`) — the drain and the
            // remaining-time decrement below still run. C++
            // decrements duration + drain clock first
            // (`SpellAuras.cpp:7140-7176`) and the
            // `:7199-7201` unlimited-range return skips just
            // the distance test (JEF-322; the old whole-tick
            // early return froze the channel).
            const CHAN_NO_DIST_LIMIT: u32 = 0x008;
            if !self.unit_is_alive(victim) || self.unit_position(victim).is_none() {
                self.end_channel(caster, true);
                return;
            }
            if spell.custom & CHAN_NO_DIST_LIMIT == 0 {
                // Tolerance first, spellmod second
                // (`SpellAuras.cpp:7206`; flat mods sit
                // outside the hostile x1.33). No drop, no
                // spell — the cast-time roll already
                // consumed charges.
                let mut max_range = spell.range_max(&self.stores.spells.tables);
                if Self::is_hostile_pair(caster, victim) {
                    max_range *= 1.33;
                } else {
                    max_range += 1.25;
                }
                max_range =
                    self.apply_spell_mod(caster, &spell, spellmod::RANGE, max_range, false, None);
                let cpos = self.unit_position(caster).unwrap_or_default();
                let vpos = self.unit_position(victim).unwrap_or_default();
                let dist = ((cpos.x - vpos.x).powi(2) + (cpos.y - vpos.y).powi(2)).sqrt();
                if dist > max_range {
                    self.end_channel(caster, true);
                    return;
                }
            }
        }
        // Per-second drain (holder `m_timeCla`).
        let drain_due = match self.casts.get_mut(&caster) {
            Some(cast) => {
                cast.channel_cost_ms -= i32::try_from(diff_ms).unwrap_or(i32::MAX);
                if cast.channel_cost_ms <= 0 {
                    cast.channel_cost_ms = 1000;
                    true
                } else {
                    false
                }
            }
            None => return,
        };
        if drain_due {
            #[allow(clippy::cast_possible_wrap)]
            let amount = spell.mana_per_second as i32
                + spell.mana_per_second_per_level as i32 * self.unit_level(caster) as i32;
            if amount > 0 {
                #[allow(clippy::cast_sign_loss)]
                let amount = amount as u32;
                let current = self.unit_power(caster, spell.power_type);
                // Health-cost channels never pay the
                // last point.
                let can_pay = if spell.power_type == power::HEALTH {
                    current > amount
                } else {
                    current >= amount
                };
                if can_pay {
                    self.unit_set_power(caster, spell.power_type, current - amount);
                } else {
                    self.end_channel(caster, true);
                    if self.players.contains_key(&caster) {
                        self.send_cast_result(caster, spell_id, cast_result::FAILED_FIZZLE);
                    }
                    return;
                }
            }
        }
        let done = match self.casts.get_mut(&caster) {
            Some(cast) => {
                cast.remaining_ms -= i32::try_from(diff_ms).unwrap_or(i32::MAX);
                cast.remaining_ms <= 0
            }
            None => return,
        };
        if done {
            self.end_channel(caster, false);
        }
    }

    /// Remove one caster's holders of a spell from a
    /// unit.
    pub(crate) fn remove_auras_by_caster_spell(
        &mut self,
        victim: ObjectGuid,
        spell_id: u32,
        caster: ObjectGuid,
    ) {
        self.remove_auras_by_caster_spell_at_mode(
            victim,
            spell_id,
            caster,
            AuraRemoveMode::Default,
        );
    }

    /// Mode-threaded twin-strip core (JEF-538): same back-to-front
    /// loop at an explicit mode. Only the channel-end strips route
    /// non-Default (Channel, like the oracle `Spell.cpp:5003/5011`);
    /// every other caller rides the Default wrapper above.
    pub(crate) fn remove_auras_by_caster_spell_at_mode(
        &mut self,
        victim: ObjectGuid,
        spell_id: u32,
        caster: ObjectGuid,
        mode: crate::spells::AuraRemoveMode,
    ) {
        loop {
            let index = self.unit_base_mut(victim).and_then(|u| {
                u.auras
                    .iter()
                    .rposition(|h| h.spell_id == spell_id && h.caster == caster)
            });
            let Some(index) = index else { return };
            self.remove_aura_at_mode(victim, index, mode);
        }
    }

    /// Channel end (channel-update(0) + field
    /// reset). Interrupted channels strip their
    /// holders now; a natural finish leaves them for
    /// `update_auras` later this tick so the final
    /// periodic tick still lands (holders update
    /// inside the spell update first). The 1 s delayed
    /// field reset on natural finish is an immediate
    /// clear here.
    fn end_channel(&mut self, caster: ObjectGuid, interrupted: bool) {
        let Some(cast) = self.casts.remove(&caster) else {
            return;
        };
        // CL channel end (S11/JEF-222): natural finish closes
        // quietly, interrupts flash red. Every channel recorded
        // a start, so every end records its stop.
        self.push_cl_event(caster, cl::ClEventKind::Stop { interrupted });
        if interrupted {
            // Channel-end strips ride at Channel mode (oracle
            // `Spell.cpp:5003/5011`, JEF-538); the holders exit
            // through the same funnel, mode-blind today.
            if let CastTarget::Unit(victim) = cast.target
                && victim != caster
            {
                self.remove_auras_by_caster_spell_at_mode(
                    victim,
                    cast.spell_id,
                    caster,
                    AuraRemoveMode::Channel,
                );
            }
            self.remove_auras_by_caster_spell_at_mode(
                caster,
                cast.spell_id,
                caster,
                AuraRemoveMode::Channel,
            );
        }
        if let Some(u) = self.unit_base_mut(caster) {
            let values = u.values();
            values.set_u64(offsets::UNIT_FIELD_CHANNEL_OBJECT, 0);
            values.set_u32(offsets::UNIT_CHANNEL_SPELL, 0);
        }
        // Removes the dynobject at channel end (cancel
        // + finish paths).
        self.remove_dynobjects_by_spell(caster, cast.spell_id);
        if self.players.contains_key(&caster) {
            let mut payload = PacketWriter::new();
            payload.write_u32_le(0);
            let packet = WorldPacket::with_body(op::MSG_CHANNEL_UPDATE, payload.into_vec());
            self.send_to_player(caster, packet);
        }
    }

    /// Finish-channeled-spell: natural channel end for
    /// a non-spell caller. No-op when the caster
    /// channels nothing.
    pub(crate) fn finish_channeled_spell(&mut self, caster: ObjectGuid) {
        self.end_channel(caster, false);
    }

    /// Resolved cast destination: client destination,
    /// unit-target position, or the caster position
    /// (mask-0 fill).
    pub(super) fn cast_dest(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) -> Position {
        if let CastTarget::Dest(pos) = target {
            return pos;
        }
        // Database-location fill for non-teleport
        // effects: the store row supplies the dest when
        // it is on this map.
        if spell.effects.iter().any(|e| {
            e.implicit_target_a == tgt::LOCATION_DATABASE && e.effect != effect::TELEPORT_UNITS
        }) && let Some(loc) = self.stores.spell_target_positions.get(spell.id)
            && u32::from(loc.map_id) == self.map_id
        {
            return loc.position();
        }
        // Script-near-caster dest-from-entry (46,
        // D37(1), `Spell.cpp:778-789`): the nearest
        // row creature's position, for non-teleport
        // dest users (teleports read it in their own
        // arm below).
        if let Some((i, _)) = spell.effects.iter().enumerate().find(|(_, e)| {
            e.implicit_target_a == tgt::LOCATION_SCRIPT_NEAR_CASTER
                || e.implicit_target_b == tgt::LOCATION_SCRIPT_NEAR_CASTER
        }) && let Some(dest) =
            self.script_near_caster_dest(caster, spell, i, self.effect_radius(spell, i))
        {
            return dest;
        }
        match target {
            CastTarget::Dest(pos) => pos,
            CastTarget::Unit(g) => self
                .unit_position(g)
                .or_else(|| self.world_object_position(caster))
                .unwrap_or_default(),
            CastTarget::Corpse(g) => self
                .corpses
                .get(&g)
                .map(|corpse| corpse.world.position())
                .or_else(|| self.world_object_position(caster))
                .unwrap_or_default(),
            CastTarget::SelfCast | CastTarget::Item(_) => {
                self.world_object_position(caster).unwrap_or_default()
            }
        }
    }

    /// A bare spell-GO send for effect customs that
    /// re-emit the parent cast's GO (Shrink Ray):
    /// caster as first guid (cast-item first-guid
    /// unmodeled here), one hit, unit target.
    pub(crate) fn send_spell_go_simple(
        &mut self,
        caster: ObjectGuid,
        spell_id: u32,
        target: ObjectGuid,
    ) {
        // 1.12.1 `SendSpellGo` shape (no counter, u16 flags, no
        // timestamp). The single hit echoes the oracle target list
        // (one hit, no misses). Ranged spells additionally set
        // `CAST_FLAG_AMMO` with the `WriteAmmoToPacket` tail
        // after targets (JEF-243).
        let ranged = self
            .stores
            .spells
            .get(spell_id)
            .is_some_and(|s| s.attributes & SPELL_ATTR_USES_RANGED_SLOT != 0);
        let mut flags = CAST_FLAG_GO_BASE;
        if ranged {
            flags |= CAST_FLAG_AMMO;
        }
        let mut payload = PacketWriter::new();
        payload.write_bytes(&Self::packed_guid_bytes(caster));
        payload.write_bytes(&Self::packed_guid_bytes(caster));
        payload.write_u32_le(spell_id);
        payload.write_u16_le(flags);
        payload.write_u8(1);
        payload.write_u64_le(target.raw());
        payload.write_u8(0);
        Self::targets_write(CastTarget::Unit(target), caster, &mut payload);
        if flags & CAST_FLAG_AMMO != 0 {
            self.write_ammo_to_packet(caster, &mut payload);
        }
        let packet = WorldPacket::with_body(op::SMSG_SPELL_GO, payload.into_vec());
        self.broadcast_movement(caster, &packet);
    }

    fn send_spell_go(
        &mut self,
        caster: ObjectGuid,
        cast: &ActiveCast,
        spell: &SpellEntry,
        hits: &[ObjectGuid],
        misses: &[(ObjectGuid, u8, Option<u8>)],
    ) {
        // 1.12.1 `SendSpellGo` + `WriteSpellGoTargets`: item-or-caster
        // guid, caster-unit guid, spell id, u16 flags, hit/miss lists,
        // targets. Same counter/timestamp hazard as the start packet
        // (JEF-232). Ranged spells append the `WriteAmmoToPacket`
        // tail after targets (JEF-243). `REFLECT` miss entries carry
        // the trailing `reflectResult` byte (JEF-244).
        let mut payload = PacketWriter::new();
        payload.write_bytes(&Self::packed_guid_bytes(Self::cast_first_guid(
            caster, cast,
        )));
        payload.write_bytes(&Self::packed_guid_bytes(caster));
        payload.write_u32_le(spell.id);
        let mut flags = CAST_FLAG_GO_BASE;
        if spell.attributes & SPELL_ATTR_USES_RANGED_SLOT != 0 {
            flags |= CAST_FLAG_AMMO;
        }
        payload.write_u16_le(flags);
        payload.write_u8(hits.len() as u8);
        for h in hits {
            payload.write_u64_le(h.raw());
        }
        payload.write_u8(misses.len() as u8);
        Self::write_go_miss_list(&mut payload, misses);
        Self::targets_write(cast.target, caster, &mut payload);
        if flags & CAST_FLAG_AMMO != 0 {
            self.write_ammo_to_packet(caster, &mut payload);
        }
        let packet = WorldPacket::with_body(op::SMSG_SPELL_GO, payload.into_vec());
        self.broadcast_movement(caster, &packet);
    }

    /// Advance all in-progress casts (`Spell::update`).
    pub(crate) fn update_casts(&mut self, diff_ms: u32) {
        let casters: Vec<ObjectGuid> = self.casts.keys().copied().collect();
        for caster in casters {
            self.update_cast(caster, diff_ms);
        }
        // Slot-less triggered casts tick on their
        // own timers; they are not pushed back or
        // interrupted by movement.
        if !self.pending_triggered.is_empty() {
            let pending = std::mem::take(&mut self.pending_triggered);
            let mut keep = Vec::new();
            let mut due = Vec::new();
            for (caster, mut cast) in pending {
                // GO casters tick here too; elsewhere
                // their spells run from the gameobject
                // update.
                if self.unit_base(caster).is_none() && !self.gameobjects.contains_key(&caster) {
                    continue;
                }
                cast.remaining_ms -= i32::try_from(diff_ms).unwrap_or(i32::MAX);
                if cast.remaining_ms <= 0 {
                    due.push((caster, cast));
                } else {
                    keep.push((caster, cast));
                }
            }
            self.pending_triggered = keep;
            for (caster, cast) in due {
                self.execute_cast(caster, cast);
            }
        }
        // Projectile-delayed hits: each lands on its
        // own flight timer.
        if !self.pending_delayed.is_empty() {
            let pending = std::mem::take(&mut self.pending_delayed);
            let mut keep = Vec::new();
            let mut due = Vec::new();
            for mut hit in pending {
                hit.remaining_ms -= i32::try_from(diff_ms).unwrap_or(i32::MAX);
                if hit.remaining_ms <= 0 {
                    due.push(hit);
                } else {
                    keep.push(hit);
                }
            }
            self.pending_delayed = keep;
            for hit in due {
                self.apply_delayed_hit(hit);
            }
        }
    }
}
