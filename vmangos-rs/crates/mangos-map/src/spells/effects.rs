//! Spell target collection and `DoAllEffectOnTarget` effect arms.

#[allow(clippy::wildcard_imports)]
use super::*;

/// Area victim modes (fill-time check-target scope):
/// the per-effect main-target exclusion applies to these,
/// never to explicit-unit modes (push-target bypasses the
/// fill-time script check for the explicit unit target).
fn is_area_target_mode(mode: u32) -> bool {
    matches!(
        mode,
        tgt::ENEMY_AOE_AT_SRC_LOC_SCRIPT
            | tgt::ENUM_UNITS_SCRIPT_AOE_AT_DEST_LOC
            | tgt::ENUM_UNITS_ENEMY_AOE_AT_DEST_LOC
            | tgt::ENUM_UNITS_ENEMY_AOE_AT_SRC_LOC
            | tgt::ENUM_UNITS_ENEMY_IN_CONE
            | tgt::ENUM_UNITS_ENEMY_IN_CONE_54
            | tgt::ENUM_UNITS_PARTY_WITHIN_CASTER_RANGE
            | tgt::ENUM_UNITS_PARTY_AOE_AT_SRC_LOC
            | tgt::ENUM_UNITS_PARTY_AOE_AT_DEST_LOC
            | tgt::ENUM_UNITS_RAID_WITHIN_CASTER_RANGE
            | tgt::ENUM_UNITS_ENEMY_WITHIN_CASTER_RANGE
            | tgt::UNIT_FRIEND_AND_PARTY
            | tgt::LOCATION_CASTER_SRC
            | tgt::ENUM_UNITS_ENEMY_AOE_AT_DYNOBJ_LOCATION
            | tgt::ENUM_UNITS_FRIEND_AOE_AT_DYNOBJ_LOCATION
            | tgt::ENUM_UNITS_FRIEND_AOE_AT_DEST_LOC
            | tgt::ENUM_UNITS_FRIEND_AOE_AT_SRC_LOC
    )
}

impl Map {
    /// Effect-radius data half: radius entry
    /// for one effect (spellmod applied by callers
    /// that need it).
    pub(crate) fn effect_radius(&self, spell: &SpellEntry, i: usize) -> f32 {
        self.stores
            .spells
            .tables
            .radii
            .get(&spell.effects[i].radius_index)
            .copied()
            .unwrap_or(0.0)
    }

    /// Units within `radius` (2D) of `center`
    /// hostile (`enemy`) or friendly to `caster`;
    /// the ground-enumeration victim search.
    pub(crate) fn units_around(
        &self,
        caster: ObjectGuid,
        center: Position,
        radius: f32,
        enemy: bool,
    ) -> Vec<ObjectGuid> {
        let mut out = Vec::new();
        let within = |pos: Position| {
            (pos.x - center.x).powi(2) + (pos.y - center.y).powi(2) <= radius * radius
        };
        for (guid, creature) in &self.creatures {
            if !creature.unit.is_alive() {
                continue;
            }
            if Self::is_hostile_pair(caster, *guid) == enemy
                && within(creature.unit.world.position())
            {
                out.push(*guid);
            }
        }
        for guid in self.players.keys() {
            if !self.unit_is_alive(*guid) {
                continue;
            }
            if Self::is_hostile_pair(caster, *guid) == enemy
                && self.unit_position(*guid).is_some_and(within)
            {
                out.push(*guid);
            }
        }
        out
    }

    /// Party/raid fill (`FillRaidOrPartyTargets`,
    /// `Spell.cpp:8215`): group members (and their pets
    /// when `with_pets`) sharing the anchor's group
    /// within `radius` of the caster. The anchor is the
    /// caster for players, the player owner for
    /// pets/charms. Ungrouped anchors resolve to
    /// themselves (plus pet). `with_caster` carries the
    /// oracle's `withcaster` flag: only the raid
    /// shape (56, `Spell.cpp:2631`) excludes an
    /// out-of-radius caster (and an ungrouped one).
    /// Recorded deviations: no subgroup split (flat
    /// `group_id`), no duel/enemy-control arm beyond
    /// the pair hostility check.
    pub(crate) fn group_fill_targets(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        radius: f32,
        raid: bool,
        with_pets: bool,
        with_caster: bool,
    ) -> Vec<ObjectGuid> {
        let anchor = if caster.is_player() {
            caster
        } else {
            self.pet_owner(caster)
                .filter(|o| o.is_player())
                .unwrap_or(caster)
        };
        let group_id = self.player(anchor).and_then(|p| p.group_id);
        let mut out = Vec::new();
        // The fill lists dead members
        // (`FillRaidOrPartyTargets`, `Spell.cpp:8229`:
        // the gate is null + raid/subgroup + level +
        // hostility only, no alive check). The
        // execute-time backstops skip the dead at arm
        // time (aura `:1611`, damage `:297`, heal
        // `:1748`, energize `:1958`, threat `:3403`),
        // so the fill stays dead-inclusive.
        let usable = |guid: ObjectGuid| !Self::is_hostile_pair(caster, guid);
        let in_radius = |map: &Self, guid: ObjectGuid| {
            if guid == caster {
                // `withcaster` (`Spell.cpp:8243`): the
                // caster rides only when the shape keeps
                // it (every shape but the 56 raid one).
                return with_caster;
            }
            map.unit_position(guid)
                .zip(map.unit_position(caster))
                .is_some_and(|(p, c)| (p.x - c.x).powi(2) + (p.y - c.y).powi(2) <= radius * radius)
        };
        // Spell-level gate (`target level + 10 >=
        // spellLevel`, `Spell.cpp:8235`); pets ride
        // without it, like the oracle.
        let level_ok =
            |map: &Self, guid: ObjectGuid| map.unit_level(guid) + 10 >= spell.spell_level;
        let push_pet = |map: &Self, out: &mut Vec<ObjectGuid>, member: ObjectGuid| {
            if with_pets
                && let Some(pet) = map.pet_of(member)
                && usable(pet)
                && in_radius(map, pet)
                && !out.contains(&pet)
            {
                out.push(pet);
            }
        };
        if let Some(group_id) = group_id {
            // Raid and party both scan the whole group:
            // subgroups are unmodeled, so `raid` only
            // documents the call site.
            let _ = raid;
            for guid in self.players.keys().copied().collect::<Vec<_>>() {
                if self.player(guid).and_then(|p| p.group_id) != Some(group_id) {
                    continue;
                }
                if !usable(guid) || !level_ok(self, guid) || !in_radius(self, guid) {
                    continue;
                }
                if !out.contains(&guid) {
                    out.push(guid);
                }
                let member = guid;
                push_pet(self, &mut out, member);
            }
            if out.is_empty() && with_caster {
                out.push(caster);
            }
            return out;
        }
        if usable(anchor) && in_radius(self, anchor) {
            out.push(anchor);
        } else if with_caster {
            // Far-or-hostile anchors keep the old
            // caster-only fallback (dead anchors now
            // fill directly, like the oracle).
            out.push(caster);
        }
        let member = anchor;
        push_pet(self, &mut out, member);
        out
    }

    /// B-side area fill for the A/B target combos
    /// (`FillTargetMap`, `Spell.cpp:438-588`): when the
    /// first nonzero effect's B is an area shape, fill
    /// it around the B center (dest for 16/31, src for
    /// 15/30, caster for the party shapes). Returns
    /// `None` when B is not an area shape, keeping the
    /// A-side custom fill. The (6,16) B-union is consumed
    /// by the A=6 explicit-unit arm (S16); this helper
    /// also serves the A in {0,18,17} arm.
    fn b_area_fill(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
        target: CastTarget,
        radius: f32,
    ) -> Option<Vec<ObjectGuid>> {
        let b = spell.effects[eff_index].implicit_target_b;
        match b {
            tgt::ENUM_UNITS_ENEMY_AOE_AT_SRC_LOC => {
                let center = self.world_object_position(caster).unwrap_or_default();
                let mut found = self.units_around(caster, center, radius, true);
                self.retain_aoe_los_visible(caster, spell, &mut found);
                Some(found)
            }
            tgt::ENUM_UNITS_FRIEND_AOE_AT_SRC_LOC => {
                let center = self.world_object_position(caster).unwrap_or_default();
                let mut found = self.units_around(caster, center, radius, false);
                self.retain_aoe_los_visible(caster, spell, &mut found);
                Some(found)
            }
            tgt::ENUM_UNITS_ENEMY_AOE_AT_DEST_LOC => {
                let center = self.cast_dest(caster, spell, target);
                let mut found = self.units_around(caster, center, radius, true);
                self.retain_aoe_los_visible(caster, spell, &mut found);
                Some(found)
            }
            tgt::ENUM_UNITS_FRIEND_AOE_AT_DEST_LOC => {
                let center = self.cast_dest(caster, spell, target);
                let mut found = self.units_around(caster, center, radius, false);
                self.retain_aoe_los_visible(caster, spell, &mut found);
                Some(found)
            }
            tgt::ENUM_UNITS_PARTY_AOE_AT_SRC_LOC | tgt::ENUM_UNITS_PARTY_AOE_AT_DEST_LOC => {
                Some(self.group_fill_targets(caster, spell, radius, false, true, true))
            }
            _ => None,
        }
    }

    /// AoE-fill LOS skip (`FillAreaTargets`,
    /// `Spell.cpp:8208-8212`, via the notifier gate at
    /// `:7977/:7994` and the `:8152` skip): drops
    /// candidates the affective caster cannot see, unless
    /// the spell ignores LOS. Party/raid fills ride
    /// `FillRaidOrPartyTargets` (`:8215`), which has no
    /// such gate, and stay unfiltered — as do the
    /// chain-jump arms, which gate LOS per jump.
    fn retain_aoe_los_visible(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        targets: &mut Vec<ObjectGuid>,
    ) {
        if spell.ignore_line_of_sight() {
            return;
        }
        targets.retain(|candidate| self.object_los_clear(caster, *candidate));
    }

    /// Chain-jump target fill (`FillTargetMap`,
    /// `Spell.cpp:2183-2301`): candidates around the
    /// caster within `radius + jumps * 10`, a random
    /// initial target from those inside `radius`, then
    /// nearest-first jumps within 10 yards of the
    /// previous target. Out-of-range breaks the chain;
    /// LOS-blocked candidates are skipped (the
    /// `ONLY_ON_PLAYER` gate lives only in the
    /// explicit-target arm, `:2318-2378`, never in the
    /// near-caster arms — verified by grep, so no such
    /// gate here). Enemy candidates pass the
    /// valid-attack-target filter (the oracle's
    /// visible-target check); friend candidates take
    /// every living unit of matching hostility, caster
    /// included. Distances are 2D, like `units_around`.
    fn chain_jump_targets(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        radius: f32,
        max_targets: u32,
        enemy: bool,
    ) -> Vec<ObjectGuid> {
        const CHAIN_SPELL_JUMP_RADIUS: f32 = 10.0;
        const ATTR_EX2_IGNORE_LOS: u32 = 0x4;
        let Some(origin) = self.world_object_position(caster) else {
            return Vec::new();
        };
        #[allow(clippy::cast_precision_loss)]
        let max_range = radius + max_targets as f32 * CHAIN_SPELL_JUMP_RADIUS;
        let dist2 = |a: Position, b: Position| (a.x - b.x).powi(2) + (a.y - b.y).powi(2);
        let mut pool: Vec<ObjectGuid> = self
            .units_around(caster, origin, max_range, enemy)
            .into_iter()
            .filter(|g| {
                if enemy {
                    self.unit_valid_attack_target(caster, *g)
                } else {
                    true
                }
            })
            .collect();
        // Initial target: random among those inside
        // the effect radius (`rand() % t`).
        let mut near: Vec<ObjectGuid> = pool
            .iter()
            .copied()
            .filter(|g| {
                self.unit_position(*g)
                    .is_some_and(|p| dist2(p, origin) <= radius * radius)
            })
            .collect();
        if near.is_empty() {
            return Vec::new();
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_possible_wrap
        )]
        let first = near.remove(self.spell_rng().irand(0, near.len() as i32 - 1) as usize);
        pool.retain(|g| *g != first);
        let mut out = vec![first];
        let ignore_los = spell.attributes_ex2 & ATTR_EX2_IGNORE_LOS != 0;
        let mut remaining = max_targets.saturating_sub(1);
        while remaining > 0 {
            let Some(prev_pos) = self.unit_position(*out.last().expect("nonempty")) else {
                break;
            };
            pool.sort_by(|a, b| {
                let da = self
                    .unit_position(*a)
                    .map_or(f32::MAX, |p| dist2(p, prev_pos));
                let db = self
                    .unit_position(*b)
                    .map_or(f32::MAX, |p| dist2(p, prev_pos));
                da.total_cmp(&db)
            });
            let mut advanced = false;
            let mut i = 0;
            while i < pool.len() {
                let guid = pool[i];
                let Some(pos) = self.unit_position(guid) else {
                    pool.remove(i);
                    continue;
                };
                if dist2(pos, prev_pos) > CHAIN_SPELL_JUMP_RADIUS * CHAIN_SPELL_JUMP_RADIUS {
                    break;
                }
                if !ignore_los && !self.object_los_clear(*out.last().expect("nonempty"), guid) {
                    i += 1;
                    continue;
                }
                pool.remove(i);
                out.push(guid);
                advanced = true;
                break;
            }
            if !advanced {
                break;
            }
            remaining -= 1;
        }
        out
    }

    /// Explicit-target chain jumps (`FillTargetMap` explicit
    /// arms, `Spell.cpp:2318-2419` for A=6 and `:2949-3005`
    /// for A=45, S16): starting from the explicit `first`
    #[allow(clippy::too_many_arguments)] // jump shape rides one call like the near-caster arm
    /// target, nearest-first jumps within 10 yards of the
    /// previous target, up to `max_targets` total. Enemy
    /// jumps pass the valid-attack-target filter (the
    /// oracle's visible-target check); friend jumps take
    /// living friendlies, skipping the full-health ones
    /// for chain heal (the oracle's full-health skip).
    /// LOS-blocked candidates are skipped (same
    /// `ATTRIBUTESEX2_IGNORE_LOS` gate as the near-caster
    /// arm). Recorded deltas, not ridden: magnet redirect
    /// (no magnet runtime), the melee `max_range` hack, the
    /// `ONLY_ON_PLAYER` gate (6), caster-prepend and
    /// `ChainHealingOrder` sort (45).
    fn explicit_chain_jumps(
        &mut self,
        caster: ObjectGuid,
        first: ObjectGuid,
        spell: &SpellEntry,
        _radius: f32,
        max_targets: u32,
        enemy: bool,
        skip_healthy: bool,
    ) -> Vec<ObjectGuid> {
        const CHAIN_SPELL_JUMP_RADIUS: f32 = 10.0;
        const ATTR_EX2_IGNORE_LOS: u32 = 0x4;
        if self.unit_position(first).is_none() {
            return vec![first];
        }
        let ignore_los = spell.attributes_ex2 & ATTR_EX2_IGNORE_LOS != 0;
        let mut out = vec![first];
        let mut remaining = max_targets.saturating_sub(1);
        while remaining > 0 {
            let Some(prev_pos) = self.unit_position(*out.last().expect("nonempty")) else {
                break;
            };
            let dist2 = |a: Position, b: Position| (a.x - b.x).powi(2) + (a.y - b.y).powi(2);
            let mut best: Option<(ObjectGuid, f32)> = None;
            for candidate in self.units_around(caster, prev_pos, CHAIN_SPELL_JUMP_RADIUS, enemy) {
                if out.contains(&candidate) || !self.unit_is_alive(candidate) {
                    continue;
                }
                if enemy && !self.unit_valid_attack_target(caster, candidate) {
                    continue;
                }
                if skip_healthy && self.unit_health_full(candidate) {
                    continue;
                }
                if !ignore_los && !self.object_los_clear(*out.last().expect("nonempty"), candidate)
                {
                    continue;
                }
                let d = self
                    .unit_position(candidate)
                    .map_or(f32::MAX, |p| dist2(p, prev_pos));
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((candidate, d));
                }
            }
            let Some((next, _)) = best else {
                break;
            };
            out.push(next);
            remaining -= 1;
        }
        out
    }

    /// Full-health check for the chain-heal jump skip
    /// (`Spell.cpp:2949-3005`).
    fn unit_health_full(&self, guid: ObjectGuid) -> bool {
        let health = self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
        let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        max != 0 && health >= max
    }

    /// Script-AoE bounds post-filter for target-map
    /// build (shared by the src/dest/cone script-AoE
    /// arms): when the spell has `spell_script_target`
    /// rows, an area candidate survives only on a row
    /// whose effect mask leaves `eff_index` open,
    /// whose entry matches, and whose type/alive rule
    /// holds (the first match wins; GO-type rows never
    /// validate a unit, and `conditionId` is never
    /// consulted here). With no rows the area list
    /// passes through.
    fn filter_script_aoe_targets(
        &self,
        spell_id: u32,
        eff_index: usize,
        candidates: Vec<ObjectGuid>,
    ) -> Vec<ObjectGuid> {
        use mangos_world_data::spell_script_target::target_type;
        let bounds = self.stores.spell_script_targets.get(spell_id);
        if bounds.is_empty() {
            return candidates;
        }
        candidates
            .into_iter()
            .filter(|guid| {
                // Players carry entry 0.
                let entry = if guid.is_player() {
                    0
                } else {
                    self.creatures.get(guid).map_or(0, |c| c.info.entry)
                };
                let alive = self.unit_is_alive(*guid);
                bounds.iter().any(|row| {
                    if row.masked_out(eff_index) || entry != row.target_entry {
                        return false;
                    }
                    match row.target_type {
                        target_type::CREATURE | target_type::PLAYER => alive,
                        // No shipped row uses DEAD (census:
                        // 0 of 109 rows) and creature-corpse
                        // state is unmodeled, so no match.
                        _ => false,
                    }
                })
            })
            .collect()
    }

    /// Nearest script-target creature for the
    /// single-select shapes (`CheckScriptTargeting`,
    /// `Spell.cpp:650-665`, D37(1)): nearest living
    /// creature whose entry matches a row for
    /// `spell_id` with the effect mask open. GO rows
    /// resolve via `nearest_script_target_go` (S12 GO
    /// entity, D37(3): GO search; the unit victim list
    /// still carries no GO victims — the GO containers
    /// 23/26/40/51/52 need a `CastTarget::GameObject`
    /// pipeline lane, follow-up outside S12);
    /// player/dead rows have no search runtime
    /// (recorded). Distance is 3D (the oracle ranks by
    /// `GetDistance`); admission rides the lane
    /// 2D-radius helper, and bounding radii plus
    /// `conditionId` are unmodeled (recorded).
    /// Nearest `GAMEOBJECT`-row `spell_script_target` entry in radius
    /// (S12 GO entity, D37(3)): the GO twin of
    /// `nearest_script_target_creature`, for the 40/51/52 container
    /// shapes. GO victims cannot ride the unit victim list, so this
    /// serves the check path and direct GO-target arms only (see the
    /// narrowed remainder at the victim fill).
    pub(crate) fn nearest_script_target_go(
        &self,
        caster: ObjectGuid,
        spell_id: u32,
        eff_index: usize,
        radius: f32,
    ) -> Option<ObjectGuid> {
        use mangos_world_data::spell_script_target::target_type;
        let bounds = self.stores.spell_script_targets.get(spell_id);
        if bounds.is_empty() {
            return None;
        }
        bounds
            .iter()
            .filter(|row| !row.masked_out(eff_index) && row.target_type == target_type::GAMEOBJECT)
            .filter_map(|row| {
                self.nearest_gameobject_with_entry(caster, row.target_entry, radius)
                    .and_then(|found| {
                        self.object_position(found).map(|pos| {
                            let origin = self.object_position(caster).unwrap_or_default();
                            let d = (pos.x - origin.x).powi(2)
                                + (pos.y - origin.y).powi(2)
                                + (pos.z - origin.z).powi(2);
                            (found, d)
                        })
                    })
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(found, _)| found)
    }

    pub(super) fn nearest_script_target_creature(
        &self,
        caster: ObjectGuid,
        spell_id: u32,
        eff_index: usize,
        radius: f32,
    ) -> Option<ObjectGuid> {
        use mangos_world_data::spell_script_target::target_type;
        let bounds = self.stores.spell_script_targets.get(spell_id);
        if bounds.is_empty() {
            return None;
        }
        bounds
            .iter()
            .filter(|row| !row.masked_out(eff_index) && row.target_type == target_type::CREATURE)
            .filter_map(|row| {
                self.nearest_creature_with_entry(caster, row.target_entry, radius)
                    .and_then(|found| {
                        self.unit_position(found).map(|pos| {
                            let origin = self.unit_position(caster).unwrap_or_default();
                            let d = (pos.x - origin.x).powi(2)
                                + (pos.y - origin.y).powi(2)
                                + (pos.z - origin.z).powi(2);
                            (found, d)
                        })
                    })
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(found, _)| found)
    }

    /// Script-near-caster dest (`Spell.cpp:778-789`, D37(1) +
    /// S12 GO entity): the nearest script-target creature's
    /// position, falling back to the nearest GO row (`else if
    /// (goScriptTarget)`), for the 46 dest-from-entry shapes.
    pub(crate) fn script_near_caster_dest(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
        radius: f32,
    ) -> Option<Position> {
        if let Some(found) =
            self.nearest_script_target_creature(caster, spell.id, eff_index, radius)
        {
            return self.unit_position(found);
        }
        let found = self.nearest_script_target_go(caster, spell.id, eff_index, radius)?;
        self.object_position(found)
    }

    #[allow(
        clippy::too_many_lines,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        clippy::cast_possible_truncation
    )] // one target-map path
    pub(crate) fn collect_targets(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) -> Vec<ObjectGuid> {
        let eff_index = spell
            .effects
            .iter()
            .position(|e| e.effect != effect::NONE)
            .unwrap_or(0);
        let mut mode = spell.effects[eff_index].implicit_target_a;
        if spell.effects[eff_index].effect == effect::NONE {
            mode = tgt::UNIT_CASTER;
        }
        // Skinning always lands on the explicit unit
        // target (the corpse), independent of the DBC
        // implicit target (unit-target capture; the cast
        // check already requires `CastTarget::Unit`).
        // Pickpocket shares the shape: the live victim
        // is the explicit unit target. Skin-player-corpse
        // rides the same capture: a corpse guid takes
        // the corpse arm, a dead-player guid the
        // insignia-removal arm.
        if spell.effects.iter().any(|e| {
            e.effect == effect::SKINNING
                || e.effect == effect::PICKPOCKET
                || e.effect == effect::SKIN_PLAYER_CORPSE
        }) {
            mode = tgt::UNIT;
        }
        // Script on-set-target-map hook: script may
        // override mode/radius/max-targets/closest
        // before the target switch. Radius starts at
        // the effect radius the arms below used
        // before this seam (the max-range fallback for
        // radius_index 0 is a pre-existing subset gap).
        // The cone arm keeps its own radius computation.
        // Radius spellmod at target build
        // (`Spell.cpp:2149`, `SetTargetMap`): shapes
        // collect over the modded radius.
        let mut radius = self.apply_spell_mod(
            caster,
            spell,
            spellmod::RADIUS,
            self.effect_radius(spell, 0),
            false,
            None,
        );
        let mut max_targets = spell.max_affected_targets;
        let mut select_closest = false;
        self.spell_script_on_set_target_map(
            caster,
            spell,
            eff_index,
            &mut mode,
            &mut radius,
            &mut max_targets,
            &mut select_closest,
        );
        let mut targets = match mode {
            // Explicit-unit fill with the (6,16) B-union
            // (`FillTargetMap` default arm, `Spell.cpp:585-596`):
            // A=6 also fills B, and the dest center is the
            // explicit unit's position (`SpellCastTargets::
            // setUnitTarget` copies unit pos into dest,
            // `Spell.cpp:73-82`, mirrored by `cast_dest`).
            // S16: B area shapes union into the explicit target
            // (deduped); non-area B keeps the explicit-only
            // result. `EffectChainTarget > 1` extends the
            // explicit target with execution-time jumps
            // (`Spell.cpp:2318-2419`).
            tgt::UNIT_ENEMY => {
                let first = match target {
                    CastTarget::Unit(g) => g,
                    CastTarget::Corpse(g) => {
                        self.corpses.get(&g).map_or(caster, |corpse| corpse.owner)
                    }
                    CastTarget::SelfCast | CastTarget::Dest(_) | CastTarget::Item(_) => caster,
                };
                let mut out = if spell.effects[eff_index].chain_target > 1 {
                    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                    let max_targets = self
                        .apply_spell_mod(
                            caster,
                            spell,
                            spellmod::JUMP_TARGETS,
                            spell.effects[eff_index].chain_target.max(1) as f32,
                            false,
                            None,
                        )
                        .max(1.0) as u32;
                    self.explicit_chain_jumps(
                        caster,
                        first,
                        spell,
                        radius,
                        max_targets,
                        true,
                        false,
                    )
                } else {
                    vec![first]
                };
                if let Some(filled) = self.b_area_fill(caster, spell, eff_index, target, radius) {
                    for g in filled {
                        if !out.contains(&g) {
                            out.push(g);
                        }
                    }
                }
                out
            }
            tgt::UNIT_FRIEND | tgt::UNIT | tgt::UNIT_RAID => match target {
                CastTarget::Unit(g) => vec![g],
                CastTarget::Corpse(g) => self
                    .corpses
                    .get(&g)
                    .map(|corpse| vec![corpse.owner])
                    .unwrap_or_default(),
                CastTarget::SelfCast | CastTarget::Dest(_) | CastTarget::Item(_) => vec![caster],
            },
            // Chain-heal jumps (`Spell.cpp:2949-3005`): the
            // explicit unit target plus nearest-first jumps,
            // skipping full-health friendlies.
            tgt::UNIT_FRIEND_CHAIN_HEAL => {
                let first = match target {
                    CastTarget::Unit(g) => g,
                    CastTarget::Corpse(g) => {
                        self.corpses.get(&g).map_or(caster, |corpse| corpse.owner)
                    }
                    CastTarget::SelfCast | CastTarget::Dest(_) | CastTarget::Item(_) => caster,
                };
                if spell.effects[eff_index].chain_target > 1 {
                    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                    let max_targets = self
                        .apply_spell_mod(
                            caster,
                            spell,
                            spellmod::JUMP_TARGETS,
                            spell.effects[eff_index].chain_target.max(1) as f32,
                            false,
                            None,
                        )
                        .max(1.0) as u32;
                    self.explicit_chain_jumps(
                        caster,
                        first,
                        spell,
                        radius,
                        max_targets,
                        false,
                        true,
                    )
                } else {
                    vec![first]
                }
            }
            tgt::ENUM_UNITS_ENEMY_AOE_AT_DEST_LOC | tgt::ENUM_UNITS_ENEMY_AOE_AT_SRC_LOC => {
                let center = if mode == tgt::ENUM_UNITS_ENEMY_AOE_AT_SRC_LOC {
                    self.world_object_position(caster).unwrap_or_default()
                } else {
                    self.cast_dest(caster, spell, target)
                };
                let mut found = self.units_around(caster, center, radius, true);
                self.retain_aoe_los_visible(caster, spell, &mut found);
                found
            }
            tgt::ENUM_UNITS_ENEMY_IN_CONE | tgt::ENUM_UNITS_ENEMY_IN_CONE_54 => {
                // Cone fill (`Spell.cpp:2710` covers 24;
                // 54 shares the shape, with the eight
                // Shadow Bolt Whirl slice arcs recorded
                // as a deviation on the target const):
                // enemies within radius (effect radius,
                // else max range) inside the spell's
                // cone arc (negative arc = back cone).
                let center = self.world_object_position(caster).unwrap_or_default();
                let radius = if spell.effects[0].radius_index != 0 {
                    self.effect_radius(spell, 0)
                } else {
                    spell.range_max(&self.stores.spells.tables)
                };
                let angle = self.stores.spells.cone_angle(spell.id);
                let mut found = self
                    .units_around(caster, center, radius, true)
                    .into_iter()
                    .filter(|g| {
                        if angle > 0.0 {
                            self.has_in_arc(caster, *g, angle)
                        } else if angle < 0.0 {
                            !self.has_in_arc(caster, *g, std::f32::consts::TAU + angle)
                        } else {
                            false
                        }
                    })
                    .collect::<Vec<_>>();
                self.retain_aoe_los_visible(caster, spell, &mut found);
                found
            }
            tgt::ENUM_UNITS_FRIEND_AOE_AT_DEST_LOC | tgt::ENUM_UNITS_FRIEND_AOE_AT_SRC_LOC => {
                let center = if mode == tgt::ENUM_UNITS_FRIEND_AOE_AT_SRC_LOC {
                    self.world_object_position(caster).unwrap_or_default()
                } else {
                    self.cast_dest(caster, spell, target)
                };
                let mut found = self.units_around(caster, center, radius, false);
                self.retain_aoe_los_visible(caster, spell, &mut found);
                found
            }
            // Unit-party: the explicit unit target when it
            // shares the caster's group — never the caster
            // (party-only, e.g. Fire Shield).
            // Ungrouped/self casts keep the legacy caster
            // fallback (fizzles with an empty list
            // elsewhere; no row casts a 35-targeted spell
            // ungrouped, so the delta is recorded, not
            // ridden). The pet arms (own pet, pet-on-owner,
            // member's pet) are likewise recorded, not
            // ridden.
            tgt::UNIT_PARTY => {
                let in_group = match target {
                    CastTarget::Unit(g) if g != caster => self
                        .player(g)
                        .and_then(|ally| ally.group_id)
                        .is_some_and(|group| {
                            self.player(caster).and_then(|p| p.group_id) == Some(group)
                        }),
                    _ => false,
                };
                match target {
                    CastTarget::Unit(g) if g != caster && in_group => vec![g],
                    _ => vec![caster],
                }
            }
            tgt::ENUM_UNITS_PARTY_WITHIN_CASTER_RANGE
            | tgt::UNIT_FRIEND_AND_PARTY
            | tgt::ENUM_UNITS_PARTY_AOE_AT_SRC_LOC
            | tgt::ENUM_UNITS_PARTY_AOE_AT_DEST_LOC => {
                // Party shapes (`Spell.cpp:2625`): group
                // members (and pets) around the caster.
                // Ungrouped casts keep the old
                // caster-only result (Battle Shout
                // self-buff evidence).
                self.group_fill_targets(caster, spell, radius, false, true, true)
            }
            tgt::ENUM_UNITS_RAID_WITHIN_CASTER_RANGE => {
                // Raid shape (`Spell.cpp:2631`): like the
                // party shapes, but the caster rides only
                // inside the radius (raid damage such as
                // the Plague Effect spells must not hit
                // their own caster).
                self.group_fill_targets(caster, spell, radius, true, true, false)
            }
            tgt::ENUM_UNITS_ENEMY_WITHIN_CASTER_RANGE => {
                // Hostiles around the caster
                // (`Spell.cpp:2647`).
                let center = self.world_object_position(caster).unwrap_or_default();
                let mut found = self.units_around(caster, center, radius, true);
                self.retain_aoe_los_visible(caster, spell, &mut found);
                found
            }
            tgt::UNIT_ENEMY_NEAR_CASTER | tgt::UNIT_FRIEND_NEAR_CASTER => {
                // Chain-jump select (`Spell.cpp:2183` /
                // `:2245`, S9x1): a random initial
                // target inside the effect radius, then
                // nearest-first jumps within 10 yards.
                // The jump count rides the JUMP_TARGETS
                // spellmod (`Spell.cpp:2153`,
                // `SetTargetMap`).
                let enemy = mode == tgt::UNIT_ENEMY_NEAR_CASTER;
                #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                let max_targets = self
                    .apply_spell_mod(
                        caster,
                        spell,
                        spellmod::JUMP_TARGETS,
                        spell.effects[eff_index].chain_target.max(1) as f32,
                        false,
                        None,
                    )
                    .max(1.0) as u32;
                self.chain_jump_targets(caster, spell, radius, max_targets, enemy)
            }
            tgt::UNIT_SCRIPT_NEAR_CASTER => {
                // Single-unit script shape (`Spell.cpp:2932`,
                // D37(1)): the explicit unit target when
                // its entry matches a row (effect mask
                // open) and it is inside the effect
                // radius, else no victims; a targetless
                // cast takes the nearest row creature.
                // Rowless casts never reach the fill
                // (the check fails closed). Area-B
                // combos on 38 stay unmodeled
                // (S16, same owner as D38).
                match target {
                    CastTarget::Unit(g) => {
                        // 3D radius (`IsWithinDistInMap`, default
                        // `is3D`; S9d review).
                        let in_radius = self.unit_position(g).is_some_and(|pos| {
                            let origin = self.unit_position(caster).unwrap_or_default();
                            (pos.x - origin.x).powi(2)
                                + (pos.y - origin.y).powi(2)
                                + (pos.z - origin.z).powi(2)
                                <= radius * radius
                        });
                        if in_radius {
                            self.filter_script_aoe_targets(spell.id, eff_index, vec![g])
                        } else {
                            Vec::new()
                        }
                    }
                    CastTarget::Corpse(g) => self
                        .corpses
                        .get(&g)
                        .map(|corpse| {
                            self.filter_script_aoe_targets(spell.id, eff_index, vec![corpse.owner])
                        })
                        .unwrap_or_default(),
                    CastTarget::SelfCast | CastTarget::Dest(_) | CastTarget::Item(_) => self
                        .nearest_script_target_creature(caster, spell.id, eff_index, radius)
                        .map_or_else(Vec::new, |found| vec![found]),
                }
            }
            tgt::LOCATION_CASTER_TARGET_POSITION => {
                // Single-unit dest shape (`Spell.cpp:3013`):
                // the explicit unit target, or no
                // victims — never the caster, and no
                // row validation by design.
                match target {
                    CastTarget::Unit(g) => vec![g],
                    CastTarget::Corpse(g) => self
                        .corpses
                        .get(&g)
                        .map(|corpse| vec![corpse.owner])
                        .unwrap_or_default(),
                    CastTarget::SelfCast | CastTarget::Dest(_) | CastTarget::Item(_) => Vec::new(),
                }
            }
            tgt::LOCATION_SCRIPT_NEAR_CASTER => {
                // Script-near-caster shape
                // (`Spell.cpp:2932-2943`, D37(1)): the
                // nearest row creature becomes the unit
                // victim (its position is the dest, via
                // `cast_dest`); GO rows need GO-target
                // runtime (S12). Area-B combos stay
                // unmodeled (S16, same owner as D38).
                self.nearest_script_target_creature(caster, spell.id, eff_index, radius)
                    .map_or_else(Vec::new, |found| vec![found])
            }
            // No-fill shapes: the oracle pushes no units
            // for these (`FillTargetMap` has no case for
            // 4/11/19/58/59/62; mode 4 is S9x1 — the old
            // caster fallback wrongly self-hit) or sets
            // only the dest (63, `Spell.cpp:2619`); the
            // old caster fallback hit the wrong unit.
            tgt::UNIT_NEAR_CASTER
            | tgt::UNIT_RAID_NEAR_CASTER
            | tgt::ENUM_UNITS_FRIEND_IN_CONE
            | tgt::PLAYER_RAID_NYI
            | tgt::TARGET_UNK_19
            | tgt::LOCATION_UNIT_POSITION => Vec::new(),
            tgt::UNIT_RAID_AND_CLASS => {
                // Greater Blessings: the explicit unit
                // target, expanded to
                // every member of the *target's* group
                // sharing the target's class within the
                // effect radius of the target and not
                // hostile to the caster. No group (or a
                // non-player target) keeps the single
                // target.
                let unit_target = match target {
                    CastTarget::Unit(g) => g,
                    CastTarget::Corpse(g) => {
                        self.corpses.get(&g).map_or(caster, |corpse| corpse.owner)
                    }
                    CastTarget::SelfCast | CastTarget::Dest(_) | CastTarget::Item(_) => caster,
                };
                let group_id = self.player(unit_target).and_then(|p| p.group_id);
                match group_id {
                    None => vec![unit_target],
                    Some(group_id) => {
                        let target_class = self.unit_class_of(unit_target);
                        let Some(tpos) = self.unit_position(unit_target) else {
                            return Vec::new();
                        };
                        self.players
                            .keys()
                            .copied()
                            .filter(|g| {
                                self.unit_is_alive(*g)
                                    && self.player(*g).and_then(|p| p.group_id) == Some(group_id)
                                    && self.unit_class_of(*g) == target_class
                                    && !Self::is_hostile_pair(caster, *g)
                                    && self.unit_position(*g).is_some_and(|pos| {
                                        (pos.x - tpos.x).powi(2) + (pos.y - tpos.y).powi(2)
                                            <= radius * radius
                                    })
                            })
                            .collect()
                    }
                }
            }
            tgt::LOCATION_CASTER_SRC | tgt::ENEMY_AOE_AT_SRC_LOC_SCRIPT => {
                // A names the caster as the area source; B
                // selects the units there. Script AoE (`7`)
                // fills all targets around the source and
                // drops the caster, then applies the
                // `spell_script_target` bounds when the
                // spell has rows (rowless spells fill
                // unfiltered).
                let center = self.world_object_position(caster).unwrap_or_default();
                let radius = radius;
                let target_b = spell
                    .effects
                    .iter()
                    .find(|e| e.effect != effect::NONE)
                    .map_or(0, |e| e.implicit_target_b);
                if mode == tgt::ENEMY_AOE_AT_SRC_LOC_SCRIPT
                    || target_b == tgt::ENEMY_AOE_AT_SRC_LOC_SCRIPT
                {
                    let mut all = self.units_around(caster, center, radius, true);
                    all.extend(self.units_around(caster, center, radius, false));
                    all.retain(|g| *g != caster);
                    self.retain_aoe_los_visible(caster, spell, &mut all);
                    self.filter_script_aoe_targets(spell.id, eff_index, all)
                } else if target_b == tgt::ENUM_UNITS_ENEMY_AOE_AT_SRC_LOC {
                    let mut found = self.units_around(caster, center, radius, true);
                    self.retain_aoe_los_visible(caster, spell, &mut found);
                    found
                } else if target_b == tgt::ENUM_UNITS_FRIEND_AOE_AT_SRC_LOC {
                    let mut found = self.units_around(caster, center, radius, false);
                    self.retain_aoe_los_visible(caster, spell, &mut found);
                    found
                } else if target_b == tgt::ENUM_UNITS_PARTY_AOE_AT_SRC_LOC
                    || target_b == tgt::ENUM_UNITS_PARTY_AOE_AT_DEST_LOC
                {
                    // Party B-combos (`Spell.cpp:516-534`
                    // default arm): the party fill around
                    // the caster.
                    self.group_fill_targets(caster, spell, radius, false, true, true)
                } else {
                    vec![caster]
                }
            }
            tgt::ENUM_UNITS_SCRIPT_AOE_AT_DEST_LOC => {
                // Dest-center script AoE (`Spell.cpp:2495`,
                // S9c): like the src arm but around the
                // dest. The summon effects keep the
                // caster and persistent-area auras fill
                // no units; without script rows the area
                // list passes through (the oracle's
                // targetable+alive filter is unmodeled
                // there, same as the src arm).
                let eff = &spell.effects[eff_index];
                if eff.effect == effect::PERSISTENT_AREA_AURA {
                    Vec::new()
                } else if eff.effect == effect::SUMMON
                    || eff.effect == effect::SUMMON_WILD
                    || eff.effect == effect::SUMMON_OBJECT_WILD
                {
                    vec![caster]
                } else {
                    let center = self.cast_dest(caster, spell, target);
                    let mut all = self.units_around(caster, center, radius, true);
                    all.extend(self.units_around(caster, center, radius, false));
                    all.retain(|g| *g != caster);
                    self.retain_aoe_los_visible(caster, spell, &mut all);
                    self.filter_script_aoe_targets(spell.id, eff_index, all)
                }
            }
            // No-target (A=0,B=0 routes here too),
            // caster-dest, and database-dest: the
            // per-effect custom fill. A/B combos whose B
            // is an area shape (Hellfire Effect 5857:
            // A=18/B=16) fill the B shape around its
            // center instead (`Spell.cpp:479-498`,
            // S9c). Modeled groups: the learn/create/
            // resurrect family takes the explicit unit
            // target, trigger/skill effects take the
            // caster, modifier auras take the caster,
            // dummy defaults to the unit target.
            // Recorded deviation S19g: the remaining fills (summons,
            // enchants, cannibalize and kin) keep the caster fallback; no
            // per-effect custom fill exists for them in this lane.
            tgt::NONE | tgt::LOCATION_CASTER_DEST | tgt::LOCATION_DATABASE => {
                if let Some(filled) = self.b_area_fill(caster, spell, eff_index, target, radius) {
                    filled
                } else {
                    let eff = &spell.effects[eff_index];
                    let unit_target = match target {
                        CastTarget::Unit(g) => g,
                        CastTarget::Corpse(g) => {
                            self.corpses.get(&g).map_or(caster, |corpse| corpse.owner)
                        }
                        CastTarget::SelfCast | CastTarget::Dest(_) | CastTarget::Item(_) => caster,
                    };
                    match eff.effect {
                        // Unit-target group: BIND,
                        // PARRY, BLOCK, CREATE_ITEM,
                        // TRIGGER_MISSILE, LEARN_SPELL,
                        // SKILL_STEP, ADD_HONOR,
                        // PROFICIENCY, SUMMON_POSSESSED,
                        // SUMMON_OBJECT_WILD,
                        // SELF_RESURRECT, REPUTATION,
                        // SEND_TAXI, plus SUMMON_PLAYER,
                        // RESURRECT and DUMMY's default.
                        11
                        | 22
                        | 23
                        | 24
                        | 32
                        | 36
                        | 44
                        | 45
                        | 60
                        | 73
                        | 76
                        | 85
                        | 94
                        | 103
                        | 123
                        | effect::DUMMY
                        | effect::RESURRECT
                        | effect::RESURRECT_NEW => {
                            vec![unit_target]
                        }
                        // Caster group: TRIGGER_SPELL
                        // (in the unit-target group but
                        // self-cast), SUMMON_CHANGE_ITEM,
                        // SUMMON_GUARDIAN, ADD_FARSIGHT,
                        // STUCK, DESTROY_ALL_TOTEMS,
                        // CREATE_HOUSE, SKILL.
                        34 | 42 | 72 | 81 | 84 | 110 | effect::TRIGGER_SPELL | effect::SKILL => {
                            vec![caster]
                        }
                        effect::APPLY_AURA => {
                            // Flat/pct spell-modifier auras
                            // land on the caster; other
                            // auras take the unit target.
                            if eff.apply_aura_name == aura_type::ADD_FLAT_MODIFIER
                                || eff.apply_aura_name == aura_type::ADD_PCT_MODIFIER
                            {
                                vec![caster]
                            } else {
                                vec![unit_target]
                            }
                        }
                        // Direct damage on a dest target with no
                        // area B has no fill (dest-switch
                        // default breaks with no targets).
                        // The caster fallback would wrongly
                        // self-hit.
                        effect::SCHOOL_DAMAGE if matches!(target, CastTarget::Dest(_)) => {
                            Vec::new()
                        }
                        _ => vec![caster],
                    }
                }
            }
            // The caster's pet or nothing: pet, else
            // charm, else no target. Charm fallback is
            // unmodeled; an empty victim list skips the
            // effect exactly.
            tgt::UNIT_CASTER_PET => self.pet_of(caster).map_or_else(Vec::new, |pet| vec![pet]),
            // The caster's owner or nothing: the pet's
            // master; a player caster has none, so the
            // effect skips exactly — e.g. Voidwalker
            // Sacrifice shields the owner).
            tgt::UNIT_CASTER_MASTER => self
                .pet_owner(caster)
                .map_or_else(Vec::new, |owner| vec![owner]),
            // Unmodeled location modes and the fishing
            // spot: the caster fallback.
            _ => vec![caster],
        };
        // Script on-check-target per-candidate filter
        // (during target-map fill; eff-index granularity
        // is the first-effect subset of this merged
        // victim list). The explicit unit target always
        // survives: it rides the separate main-target
        // path, which bypasses the fill-time script
        // check, so unit-targeted effects (Intimidating
        // Shout's 20511 trigger) still land on it; area
        // effects exclude it per effect below instead.
        let main_target = Self::script_unit_target(target);
        // Creature-type victim filter (inside the fill):
        // non-caster victims outside the spell's
        // creature-type mask take no effects. The
        // explicit main target already passed the cast
        // gate.
        targets.retain(|v| *v == caster || self.check_target_creature_type(spell, *v));
        targets.retain(|v| {
            Some(*v) == main_target
                || self.spell_script_on_check_target(caster, spell, main_target, *v, eff_index)
        });
        // Max-target trim: closest-first when the
        // script asked, else random erasure; the
        // explicit unit target is kept (handled on the
        // separate main-target path).
        if max_targets > 0 && targets.len() > max_targets as usize {
            if select_closest {
                let cpos = self.unit_position(caster).unwrap_or_default();
                targets.sort_by(|a, b| {
                    let da = self.unit_position(*a).map_or(f32::MAX, |p| {
                        (p.x - cpos.x).powi(2) + (p.y - cpos.y).powi(2)
                    });
                    let db = self.unit_position(*b).map_or(f32::MAX, |p| {
                        (p.x - cpos.x).powi(2) + (p.y - cpos.y).powi(2)
                    });
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                });
                targets.truncate(max_targets as usize);
            } else {
                while targets.len() > max_targets as usize {
                    let candidates: Vec<usize> = targets
                        .iter()
                        .enumerate()
                        .filter(|(_, g)| Some(**g) != main_target)
                        .map(|(i, _)| i)
                        .collect();
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let pick = if candidates.is_empty() {
                        self.spell_rng().irand(0, targets.len() as i32 - 1) as usize
                    } else {
                        candidates[self.spell_rng().irand(0, candidates.len() as i32 - 1) as usize]
                    };
                    targets.remove(pick);
                }
            }
        }
        targets
    }

    #[allow(clippy::cast_possible_truncation)]
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)] // one effect-application path
    pub(crate) fn apply_effects(
        &mut self,
        caster: ObjectGuid,
        affective_caster: ObjectGuid,
        caster_level: u32,
        spell: &SpellEntry,
        victim: ObjectGuid,
        client_dest: Option<Position>,
        main_target: Option<ObjectGuid>,
        mut applied_mods: Option<&mut Vec<(u32, u8)>>,
        proc_ctx: Option<&ProcRaiseCtx>,
        bp: [Option<i32>; 3],
        cast_item: Option<CastItemCtx>,
        triggered: bool,
        triggered_by_aura_spell: u32,
        triggered_by_spell: u32,
        script_effect_pick: Option<u32>,
        damage_multiplier: f32,
    ) -> bool {
        // EventAI SpellHit hooks, once per hit target.
        if victim.is_creature() && victim != caster {
            self.eventai_on_spell_hit(victim, caster, spell.id, spell.school);
        }
        if victim.is_creature() {
            self.creature_script_spell_hit(victim, caster, spell.id);
        }
        // Zone-script on-creature-spell-hit, beside the
        // EventAI hooks above (both fire at the end of
        // the effect pass).
        if victim.is_creature() {
            self.instance_on_creature_spell_hit(caster, victim, spell.id);
        }
        // Instance custom-spell-casted: the only call
        // site is the spell 27517 dummy arm (BRD
        // Theldren).
        if spell.id == 27_517 {
            self.instance_custom_spell_casted(spell.id, caster);
        }
        if caster.is_creature() && victim != caster {
            self.eventai_on_spell_hit_target(caster, victim, spell.id, spell.school);
        }
        if caster.is_creature() {
            self.creature_script_spell_hit_target(caster, victim, spell.id);
        }
        if !self.unit_is_alive(victim) && victim.is_creature() {
            // The hit hook may have despawned the
            // target (scripts); applies to a live
            // object only.
            if !self.creatures.contains_key(&victim) {
                return true;
            }
        }
        // Script on-hit hook (hit path — the miss
        // path fires from finish_cast).
        if proc_ctx.is_some_and(|c| c.can_trigger) {
            self.spell_script_on_hit(caster, spell, victim, true);
        }
        // Per-effect mechanic resist (`Unit::IsEffectResist` strip,
        // `DoSpellHitOnUnit`, `Spell.cpp:1714-1721`): rolled up
        // front in index order for every slot — including `NONE`
        // slots, which still consume the roll in the oracle — after
        // the hit hooks above (the oracle fires `SpellHit` /
        // `SpellHitTarget` before the strip, `Spell.cpp:1653-1697`).
        // Resisted indices skip below, auras included (the shared
        // holder builds only from surviving indices).
        let effect_resisted: [bool; 3] = core::array::from_fn(|i| {
            self.is_effect_resist(victim, spell.mechanic, spell.effects[i].mechanic)
        });
        // In-combat flags (DealDamage side effects land
        // with effects too via combat in ApplyAura).
        let mut holder_applied = false;
        // Script damage channel for this victim's
        // effect pass.
        let mut script_damage = 0.0f32;
        // Finish inside an effect aborts the cast (the
        // fishing water gate); the flag rides out
        // through `execute_cast`, which then skips the
        // channel start and the successful-finish tail
        // (the arm already sent the fail packet).
        let mut effects_ok = true;
        for i in 0..3 {
            let eff = spell.effects[i];
            if eff.effect == effect::NONE {
                continue;
            }
            // Per-effect mechanic resist (EXC-CBT-18): a resisted
            // index takes no effect — the oracle clears its bit
            // from the effect mask before any handling.
            if effect_resisted[i] {
                continue;
            }
            // Per-effect target map: a caster-targeted
            // effect lands on the caster even inside a
            // mixed spell whose victim list came from
            // another effect's mode (Sacrifice: shield
            // on the master via effect 1, suicide on the
            // pet itself via effect 2). The merged
            // victim list otherwise stays the subset
            // shape.
            let victim = if eff.implicit_target_a == tgt::UNIT_CASTER {
                caster
            } else {
                victim
            };
            // Per-effect main-target exclusion: area
            // effects skip the explicit unit target when
            // the script rejects it (Intimidating Shout
            // 5246: the main target is stunned by the
            // trigger, never feared). Unit-mode effects
            // always land on it — the merged list keeps
            // it unconditionally above. Script-less
            // spells return true here, so nothing else
            // changes.
            if Some(victim) == main_target
                && is_area_target_mode(eff.implicit_target_a)
                && !self.spell_script_on_check_target(caster, spell, main_target, victim, i)
            {
                continue;
            }
            // Per-effect immunity.
            if self.is_immune_to_spell_effect(victim, spell, i, victim == caster) {
                continue;
            }
            if !self.spell_script_on_effect_execute(
                caster,
                spell,
                victim,
                i,
                &mut script_damage,
                triggered_by_aura_spell,
                triggered_by_spell,
                script_effect_pick,
                cast_item,
                caster_level,
                bp,
            ) {
                continue;
            }
            match eff.effect {
                // Dispel (`EffectDispel`,
                // SpellEffects.cpp:2389-2537): candidates are
                // holders whose spell dispel type is in the
                // effect's mask — the all-mask covers
                // MAGIC/CURSE/DISEASE/POISON only
                // (`DISPEL_ALL_MASK`, SpellDefines.h:687);
                // for MAGIC/POISON, positive auras stay on
                // friendly targets and negative on hostile —
                // unless the dispel is a warlock spellstone
                // (`WARLOCK`/`SPELLSTONE`, :2400-2403), which
                // sets `checkFaction = false` and skips that
                // rule. A zero effect value still attempts one
                // dispel (:2443-2444), and each attempt —
                // hit or resisted — is consumed (:2445-2469),
                // so a resisted pick never free-skips to the
                // next holder. (Stored order, not random; no
                // fail log; no charm priority — all recorded.)
                effect::DISPEL => {
                    // Shield Slam 50% gate (:2391-2393): a
                    // missed coin skips this effect only
                    // (oracle `return` from `EffectDispel`);
                    // the hit loop continues.
                    if spell.spell_family_name == 4
                        && spell.spell_family_flags & (1u64 << 32) != 0
                        && !self.roll_chance_i(50)
                    {
                        continue;
                    }
                    let dispel_mask: u32 = if eff.misc_value < 0 || eff.misc_value == 7 {
                        0x1E
                    } else if eff.misc_value < 31 {
                        1u32 << eff.misc_value
                    } else {
                        0
                    };
                    // Spellstone (:2400-2403): `checkFaction =
                    // false`, so the faction rule below is
                    // gone and `friendly` reads false (oracle
                    // `checkFaction && !isReflected ? ... :
                    // false`; reflection is unmodeled here).
                    let check_faction = !(spell.spell_family_name == 5
                        && spell.spell_family_flags & (1u64 << 17) != 0);
                    let friendly = check_faction && !Self::is_hostile_pair(caster, victim);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let count = self.effect_value_bp(
                        spell,
                        i,
                        caster_level,
                        bp[i],
                        Some(caster),
                        applied_mods.as_deref_mut(),
                    ) as usize;
                    // Oracle 0->1 clamp (:2443-2444).
                    let mut attempts = count.max(1);
                    let mut remove: Vec<usize> = Vec::new();
                    let holders = self.aura_holders(victim);
                    {
                        for (idx, holder) in holders.iter().enumerate() {
                            if attempts == 0 {
                                break;
                            }
                            let Some(entry) = self.stores.spells.get(holder.spell_id).cloned()
                            else {
                                continue;
                            };
                            if entry.dispel >= 32 || (1u32 << entry.dispel) & dispel_mask == 0 {
                                continue;
                            }
                            if check_faction
                                && matches!(entry.dispel, 1 | 4)
                                && holder.positive == friendly
                            {
                                continue;
                            }
                            // The pick consumes the loop attempt even
                            // when the roll below resists it
                            // (`SpellEffects.cpp:2445-2469`: the stack
                            // copy is decremented before the roll, so a
                            // resist still spends the iteration).
                            attempts -= 1;
                            // Dispel resist
                            // (`SpellEffects.cpp:2477`): the aura
                            // caster's resist-dispel spellmod over
                            // a zero base; a won roll keeps the
                            // aura. (Stored order, not random; no
                            // fail log; no charm priority — all
                            // recorded.)
                            let resist = self.apply_spell_mod(
                                holder.caster,
                                &entry,
                                spellmod::RESIST_DISPEL_CHANCE,
                                0.0,
                                false,
                                None,
                            );
                            #[allow(clippy::cast_precision_loss)]
                            if resist > 0.0 && self.spell_rng().frand01() * 100.0 < resist {
                                continue;
                            }
                            remove.push(idx);
                        }
                    }
                    let dispelled_any = !remove.is_empty();
                    // ARM2 (JEF-537): oracle `RemoveAuraHolderFromStack`
                    // decrements one stack per successful pick
                    // (`SpellEffects.cpp:2463` + `Unit.cpp:3883-3897`):
                    // the holder survives at stack-1 (`SetStackAmount`
                    // rescale, no clock refresh on decrease `:6847-6849`)
                    // and exits via the funnel only at 0 (`ModStackAmount`,
                    // `SpellAuras.cpp:6789-6810`). Non-stackable protos
                    // always remove whole (`!protoStackAmount` returns
                    // true `:6793-6795`).
                    let mut decremented: Vec<(usize, u32)> = Vec::new();
                    let mut stripped: Vec<usize> = Vec::new();
                    for idx in remove {
                        let shaped = self
                            .unit_base(victim)
                            .and_then(|unit| unit.auras.get(idx))
                            .and_then(|holder| {
                                self.stores
                                    .spells
                                    .get(holder.spell_id)
                                    .map(|spell| (holder.stack, spell.stack_amount))
                            });
                        match shaped {
                            Some((stack, cap)) if cap != 0 && stack > 1 => {
                                decremented.push((idx, stack - 1));
                            }
                            _ => stripped.push(idx),
                        }
                    }
                    // Decrements first: they never shift holder
                    // indices, so every picked index stays valid.
                    for (idx, stack) in decremented {
                        let spell = self
                            .unit_base(victim)
                            .and_then(|unit| unit.auras.get(idx))
                            .and_then(|holder| self.stores.spells.get(holder.spell_id).cloned());
                        if let Some(spell) = spell {
                            self.set_aura_stack_at(victim, idx, &spell, stack);
                        }
                    }
                    for idx in stripped.into_iter().rev() {
                        self.remove_aura_at_mode(victim, idx, AuraRemoveMode::Dispel);
                    }
                    // Script successful-dispel hook.
                    if dispelled_any {
                        self.spell_script_on_successful_dispel(caster, spell, i);
                    }
                }
                // Learn-spell: teach the trigger spell
                // to a player victim. Runtime set =
                // `deferred.spells`, which the save diff
                // persists as `character_spell` inserts;
                // pet branch unmodeled (no pet runtime).
                // The taught spell also grants its trained
                // skills (`UpdateSpellTrainedSkills`).
                effect::LEARN_SPELL => {
                    if victim.is_player() && eff.trigger_spell != 0 {
                        let learned = eff.trigger_spell;
                        let fresh = self
                            .players
                            .get_mut(&victim)
                            .is_some_and(|entry| entry.player.learn_spell(learned));
                        if fresh {
                            if let Some(entry) = self.players.get_mut(&victim) {
                                entry.player.update_spell_trained_skills(
                                    learned,
                                    true,
                                    &self.stores.spells,
                                    Some(&self.stores.skills),
                                );
                            }
                            let mut payload = PacketWriter::new();
                            payload.write_u32_le(learned);
                            let packet =
                                WorldPacket::with_body(op::SMSG_LEARNED_SPELL, payload.into_vec());
                            self.send_to_player(victim, packet);
                        }
                    }
                }
                // Skill-step (`EffectLearnSkill`): the misc value
                // names the skill, the effect value the step;
                // negative values teach nothing.
                effect::SKILL_STEP => {
                    if victim.is_player() {
                        let skill = u32::try_from(eff.misc_value).unwrap_or(0);
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let value = self.effect_value_bp(
                            spell,
                            i,
                            caster_level,
                            bp[i],
                            Some(caster),
                            applied_mods.as_deref_mut(),
                        ) as i32;
                        if value >= 0
                            && let Some(entry) = self.players.get_mut(&victim)
                        {
                            entry.player.apply_skill_step(
                                skill,
                                value as u32,
                                Some(&self.stores.skills),
                            );
                        }
                    }
                }
                // Send-taxi: start the misc-value taxi path
                // for a player victim (nocheck activation).
                effect::SEND_TAXI => {
                    if victim.is_player()
                        && let Ok(path_id) = u32::try_from(eff.misc_value)
                        && let Some(path) = self.stores.taxi.path_by_id(path_id).copied()
                    {
                        self.activate_taxi_path_to(
                            victim,
                            &[path.from, path.to],
                            None,
                            spell.id,
                            true,
                        );
                    }
                }
                effect::INSTAKILL => {
                    let hp = self.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
                    if hp > 0 {
                        self.deal_damage(caster, victim, hp, false);
                    }
                }
                // Threat: flat threat from the effect value
                // on the victim's threat list. Dead victims
                // take nothing and dead casters threaten
                // nothing (`SpellEffects.cpp:3403`).
                effect::THREAT => {
                    if victim.is_creature()
                        && self.unit_is_alive(victim)
                        && self.unit_is_alive(caster)
                    {
                        let value = self.effect_value_bp(
                            spell,
                            i,
                            caster_level,
                            bp[i],
                            Some(caster),
                            applied_mods.as_deref_mut(),
                        );
                        self.add_threat(victim, caster, value);
                    }
                }
                // Taunt: the taunter's threat rises permanently
                // to the live victim's level, and the live victim
                // switches at once (`SpellEffects.cpp:3254-3293`,
                // live at build 1.12.1).
                effect::ATTACK_ME => {
                    // Null gates (`:3256-57`): a missing caster or
                    // victim skips the arm silently. Existence
                    // only — a dead caster still taunts (the add
                    // below dead-gates the taunter row itself,
                    // `ThreatManager.cpp:409`).
                    let present =
                        self.unit_base(caster).is_some() && self.unit_base(victim).is_some();
                    // Dont-report (`:3261-68`): a non-player
                    // already attacking the caster fails with
                    // `SPELL_FAILED_DONT_REPORT` and skips the rest
                    // of THIS effect only. The C++ return is
                    // handler-local — the hit loop continues, the
                    // taunt aura still lands (U2-YES), finish still
                    // runs — so `effects_ok` stays true.
                    // Packet-then-continue precedent: the Life Tap
                    // lethal fizzle
                    // (`spell_scripts/effect_execute.rs:971`).
                    let already_on_caster =
                        !victim.is_player() && self.current_victim(victim) == Some(caster);
                    if present && already_on_caster {
                        self.send_cast_result(caster, spell.id, cast_result::FAILED_DONT_REPORT);
                    } else if present && victim.is_creature() && self.unit_is_alive(victim) {
                        // Threat-list gate (`:3271`, the
                        // `CanHaveThreatList` creature-plus-alive
                        // shape shared with the THREAT arm;
                        // totem/pet/charm/NO_THREAT_LIST
                        // refinements unmodeled) with a live victim:
                        // the permanent bump (`:3270-74`) first —
                        // it seats the taunter's row — then the
                        // 1.10.2+ instant aggro (`:3287-89`).
                        let bump = self.ai.get(&victim).and_then(|ai| {
                            ai.threat.current_victim().map(|current| {
                                (
                                    ai.threat.get_threat(current, true),
                                    ai.threat.get_threat(caster, false),
                                )
                            })
                        });
                        if let Some((level, own)) = bump {
                            self.add_threat(victim, caster, level - own);
                            self.set_current_victim_if_can(victim, caster);
                        }
                    }
                    // Execute log (`:3292`): unmodeled —
                    // `SMSG_SPELL_GO` carries no execute bytes
                    // anywhere in this port (all arms alike).
                }
                effect::SCHOOL_DAMAGE => {
                    let value = self.effect_value_bp(
                        spell,
                        i,
                        caster_level,
                        bp[i],
                        Some(caster),
                        applied_mods.as_deref_mut(),
                    );
                    // Dead victims take nothing
                    // (`SpellEffects.cpp:297`): the value
                    // above still computes (`Spell.cpp:5419`),
                    // the damage pipeline below does not run.
                    if self.unit_is_alive(victim) {
                        // Chain-jump falloff: the effect's
                        // damage scales by the jump-index
                        // power before bonuses
                        // (`Spell.cpp:2019`).
                        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
                        let base = mangos_spells::ditheru(
                            (value + script_damage) * damage_multiplier,
                            self.spell_rng(),
                        ) as i32;
                        self.school_damage(
                            caster,
                            spell,
                            victim,
                            base,
                            i as u32,
                            None,
                            applied_mods.as_deref_mut(),
                            proc_ctx,
                        );
                    }
                }
                // Weapon damage: bonus = sum of
                // weapon / noschool / normalized effect
                // values; weapon-percent multiplies the
                // whole swing; only the first weapon effect
                // executes (one swing per cast).
                // Deviations: main-hand only; AP
                // normalization unmodeled (unit fields bake
                // AP/speed already); avoidance rides the
                // spell hit roll, not the melee table.
                effect::WEAPON_DAMAGE
                | effect::WEAPON_DAMAGE_NOSCHOOL
                | effect::WEAPON_PERCENT_DAMAGE
                | effect::NORMALIZED_WEAPON_DMG => {
                    let is_weapon = |e: u32| {
                        matches!(
                            e,
                            effect::WEAPON_DAMAGE
                                | effect::WEAPON_DAMAGE_NOSCHOOL
                                | effect::WEAPON_PERCENT_DAMAGE
                                | effect::NORMALIZED_WEAPON_DMG
                        )
                    };
                    if !spell.effects[..i].iter().any(|e| is_weapon(e.effect)) {
                        let mut bonus = script_damage;
                        let mut pct = 1.0f32;
                        for (j, e) in spell.effects.iter().enumerate() {
                            let v = self.effect_value_bp(
                                spell,
                                j,
                                caster_level,
                                bp[j],
                                Some(caster),
                                applied_mods.as_deref_mut(),
                            );
                            match e.effect {
                                effect::WEAPON_DAMAGE
                                | effect::WEAPON_DAMAGE_NOSCHOOL
                                | effect::NORMALIZED_WEAPON_DMG => bonus += v,
                                effect::WEAPON_PERCENT_DAMAGE => pct *= v / 100.0,
                                _ => {}
                            }
                        }
                        let min_dmg = f32::from_bits(
                            self.unit_value_u32(caster, offsets::UNIT_FIELD_MINDAMAGE),
                        );
                        let max_dmg = f32::from_bits(
                            self.unit_value_u32(caster, offsets::UNIT_FIELD_MAXDAMAGE),
                        );
                        let (lo, hi) = if min_dmg > max_dmg {
                            (max_dmg, min_dmg)
                        } else {
                            (min_dmg, max_dmg)
                        };
                        let swing = self
                            .rng
                            .frand(lo.max(0.0), if hi == 0.0 { 5.0 } else { hi });
                        #[allow(clippy::cast_possible_wrap)]
                        let damage = mangos_spells::ditheru(
                            ((swing + bonus) * pct).max(0.0),
                            self.spell_rng(),
                        ) as i32;
                        if damage > 0 {
                            self.school_damage(
                                caster,
                                spell,
                                victim,
                                damage,
                                i as u32,
                                None,
                                applied_mods.as_deref_mut(),
                                proc_ctx,
                            );
                        }
                    }
                }
                effect::HEAL => {
                    // Script `spell->damage` adjustment
                    // (e.g. Swiftmend) rides the same
                    // additive channel as SCHOOL_DAMAGE,
                    // scaled by the chain-jump falloff
                    // like damage (`Spell.cpp:2019`).
                    let value = (self.effect_value_bp(
                        spell,
                        i,
                        caster_level,
                        bp[i],
                        Some(caster),
                        applied_mods.as_deref_mut(),
                    ) + script_damage)
                        * damage_multiplier;
                    // Dead victims take no heal
                    // (`SpellEffects.cpp:1748`): the gate
                    // sits above the bonus pipeline, like
                    // the oracle's (the value above still
                    // computes, `Spell.cpp:5419`).
                    if self.unit_is_alive(victim) {
                        // Heal: done bonus (coefficient on the
                        // advertised benefit, spellmod tail)
                        // then taken bonus.
                        let value = self.spell_healing_bonus_done(
                            caster,
                            spell,
                            i,
                            value,
                            false,
                            1,
                            applied_mods.as_deref_mut(),
                        );
                        let value = self.spell_healing_bonus_taken(
                            victim,
                            spell,
                            i,
                            value,
                            false,
                            1,
                            applied_mods.as_deref_mut(),
                        );
                        if value > 0.0 {
                            // Heal crit: direct heals crit x1.5
                            // after the done/taken bonuses; the
                            // crit chance carries the crit-chance
                            // mod inside `spell_crit_percent`.
                            let mut value = value;
                            let mut crit = false;
                            // CANT_CRIT spells never crit
                            // (`Unit.cpp:5391-5393`).
                            // IGNORE_CASTER_MODIFIERS still rolls —
                            // only the spell-mod is skipped inside
                            // `spell_crit_percent`.
                            if spell.attributes_ex2 & 0x2000_0000 == 0 {
                                let chance = self.spell_crit_percent(
                                    caster,
                                    victim,
                                    spell,
                                    applied_mods.as_deref_mut(),
                                );
                                if self.spell_rng().frand01() * 100.0 < chance {
                                    crit = true;
                                    value += value / 2.0;
                                }
                            }
                            let amount = mangos_spells::ditheru(value, self.spell_rng());
                            // Heal threat (`Spell.cpp:1515`): the
                            // actual gain (overheal excluded, as
                            // `DealHeal` returns) times the class
                            // modifier and spell-threat
                            // multiplier, assisted over the
                            // victim's haters.
                            #[allow(clippy::cast_precision_loss)]
                            let gain = if amount > 0 {
                                let current =
                                    self.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
                                let max =
                                    self.unit_value_u32(victim, offsets::UNIT_FIELD_MAXHEALTH);
                                amount.min(max.saturating_sub(current)) as f32
                            } else {
                                0.0
                            };
                            self.heal_unit(victim, amount);
                            self.heal_threat_assist(caster, victim, gain, spell);
                            // Deal-heal sends the heal log when the
                            // caster or the victim is a player; the
                            // log carries the applied amount even
                            // when the health gain clamps at max.
                            if amount > 0 && (caster.is_player() || victim.is_player()) {
                                self.send_heal_log(caster, victim, spell, amount, crit);
                            }
                            if let Some(ctx) = proc_ctx {
                                self.raise_damage_procs(
                                    caster,
                                    victim,
                                    Some(spell.id),
                                    ctx,
                                    if crit {
                                        proc_ex::CRITICAL_HIT
                                    } else {
                                        proc_ex::NORMAL_HIT
                                    },
                                    amount,
                                    amount,
                                );
                            }
                        }
                    }
                }
                effect::HEAL_MAX_HEALTH => {
                    // Heal-to-max-health: heal equals the
                    // caster's max health (the victim's when the
                    // caster unit is unavailable), through the
                    // done/taken percent modifiers only — no
                    // spellpower benefit, unlike HEAL.
                    // `heal_unit` clamps to max.
                    if self.unit_is_alive(victim) {
                        let value = self.heal_max_health_value(caster, victim);
                        if value > 0.0 {
                            let amount = mangos_spells::ditheru(value, self.spell_rng());
                            self.heal_unit(victim, amount);
                            if let Some(ctx) = proc_ctx {
                                self.raise_damage_procs(
                                    caster,
                                    victim,
                                    Some(spell.id),
                                    ctx,
                                    proc_ex::NORMAL_HIT,
                                    amount,
                                    amount,
                                );
                            }
                        }
                    }
                }
                // Energize: direct power gain (the energize
                // log rides the same deferral as heal's log
                // here). Dead victims take nothing
                // (`SpellEffects.cpp:1958`).
                effect::ENERGIZE => {
                    let value = self.effect_value_bp(
                        spell,
                        i,
                        caster_level,
                        bp[i],
                        Some(caster),
                        applied_mods.as_deref_mut(),
                    );
                    if self.unit_is_alive(victim)
                        && value > 0.0
                        && let Ok(power_type) = u32::try_from(eff.misc_value)
                        && power_type < 5
                    {
                        let amount = mangos_spells::ditheru(value, self.spell_rng());
                        let max_power = self.unit_max_power(victim, power_type);
                        if max_power > 0 {
                            let current = self.unit_power(victim, power_type);
                            self.unit_set_power(
                                victim,
                                power_type,
                                (current + amount).min(max_power),
                            );
                        }
                    }
                }
                // Power Drain (`SpellEffects.cpp:1634`):
                // drain the victim's power through the
                // direct-damage bonus pipeline, then
                // restore the caster's mana by the drained
                // amount times the modded multiple value
                // (0 reads as 1). Happiness drains only
                // pets (`POWER_HAPPINESS` is never a main
                // power); self-drains restore nothing.
                effect::POWER_DRAIN => {
                    if let Ok(drain_power) = u32::try_from(eff.misc_value)
                        && drain_power < 5
                        && self.unit_is_alive(victim)
                    {
                        let value = self.effect_value_bp(
                            spell,
                            i,
                            caster_level,
                            bp[i],
                            Some(caster),
                            applied_mods.as_deref_mut(),
                        ) * damage_multiplier;
                        if value >= 0.0
                            && (drain_power != 4
                                || victim.is_creature() && self.pets.contains_key(&victim)
                                || self.unit_power_type(victim) == 4)
                            && (drain_power == 4
                                || u32::from(self.unit_power_type(victim)) == drain_power)
                        {
                            let done = self.spell_damage_bonus_done(
                                caster,
                                victim,
                                spell,
                                i,
                                value,
                                false,
                                1,
                                applied_mods.as_deref_mut(),
                            );
                            let bonussed = self.spell_damage_bonus_taken(
                                victim,
                                spell,
                                i,
                                done,
                                false,
                                1,
                                applied_mods.as_deref_mut(),
                            );
                            #[allow(clippy::cast_possible_truncation)]
                            let drain = self
                                .unit_power(victim, drain_power)
                                .min(bonussed.max(0.0) as u32);
                            if drain > 0 {
                                let current = self.unit_power(victim, drain_power);
                                self.unit_set_power(
                                    victim,
                                    drain_power,
                                    current.saturating_sub(drain),
                                );
                                if drain_power == power::MANA && caster != victim {
                                    let mut multiplier = eff.multiple_value;
                                    if multiplier <= 0.0 {
                                        multiplier = 1.0;
                                    }
                                    multiplier = self.apply_spell_mod(
                                        caster,
                                        spell,
                                        spellmod::MULTIPLE_VALUE,
                                        multiplier,
                                        false,
                                        None,
                                    );
                                    #[allow(
                                        clippy::cast_possible_truncation,
                                        clippy::cast_precision_loss
                                    )]
                                    let gain = (drain as f32 * multiplier) as u32;
                                    if gain > 0 {
                                        let caster_current = self.unit_power(caster, power::MANA);
                                        let caster_max = self.unit_max_power(caster, power::MANA);
                                        if caster_max > 0 {
                                            self.unit_set_power(
                                                caster,
                                                power::MANA,
                                                (caster_current + gain).min(caster_max),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                // Power Burn (`SpellEffects.cpp:1727`): burn
                // the victim's power, then deal the burned
                // amount times the modded multiple value
                // (0 reads as 1) as spell damage through
                // the full bonus pipeline (a bonus-effect
                // spell, `SpellEntry.h:516`).
                effect::POWER_BURN => {
                    if let Ok(power_type) = u32::try_from(eff.misc_value)
                        && power_type < 5
                        && self.unit_is_alive(victim)
                        && u32::from(self.unit_power_type(victim)) == power_type
                    {
                        let value = self.effect_value_bp(
                            spell,
                            i,
                            caster_level,
                            bp[i],
                            Some(caster),
                            applied_mods.as_deref_mut(),
                        ) * damage_multiplier;
                        if value >= 0.0 {
                            #[allow(clippy::cast_possible_truncation)]
                            let burn = self
                                .unit_power(victim, power_type)
                                .min(value.max(0.0) as u32);
                            if burn > 0 {
                                let current = self.unit_power(victim, power_type);
                                self.unit_set_power(
                                    victim,
                                    power_type,
                                    current.saturating_sub(burn),
                                );
                                let mut multiplier = eff.multiple_value;
                                if multiplier <= 0.0 {
                                    multiplier = 1.0;
                                }
                                multiplier = self.apply_spell_mod(
                                    caster,
                                    spell,
                                    spellmod::MULTIPLE_VALUE,
                                    multiplier,
                                    false,
                                    None,
                                );
                                #[allow(
                                    clippy::cast_possible_truncation,
                                    clippy::cast_possible_wrap,
                                    clippy::cast_precision_loss
                                )]
                                let damage = mangos_spells::ditheru(
                                    burn as f32 * multiplier,
                                    self.spell_rng(),
                                ) as i32;
                                self.school_damage(
                                    caster,
                                    spell,
                                    victim,
                                    damage,
                                    i as u32,
                                    None,
                                    applied_mods.as_deref_mut(),
                                    proc_ctx,
                                );
                            }
                        }
                    }
                }
                // Health Leech (`SpellEffects.cpp:1796`):
                // the bonussed damage capped by the
                // victim's health heals the caster times
                // the modded multiple value (0 reads as
                // 1); the dealt damage is the unbonussed
                // base (`initialDamage` when instant),
                // logged and threat-rated like direct
                // damage.
                effect::HEALTH_LEECH => {
                    if self.unit_is_alive(victim) {
                        let value = self.effect_value_bp(
                            spell,
                            i,
                            caster_level,
                            bp[i],
                            Some(caster),
                            applied_mods.as_deref_mut(),
                        ) * damage_multiplier;
                        if value >= 0.0 {
                            let done = self.spell_damage_bonus_done(
                                caster,
                                victim,
                                spell,
                                i,
                                value,
                                false,
                                1,
                                applied_mods.as_deref_mut(),
                            );
                            let bonussed = self.spell_damage_bonus_taken(
                                victim,
                                spell,
                                i,
                                done,
                                false,
                                1,
                                applied_mods.as_deref_mut(),
                            );
                            let hp = self.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
                            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                            let capped = bonussed.max(0.0).min(hp as f32);
                            let mut multiplier = eff.multiple_value;
                            if multiplier <= 0.0 {
                                multiplier = 1.0;
                            }
                            multiplier = self.apply_spell_mod(
                                caster,
                                spell,
                                spellmod::MULTIPLE_VALUE,
                                multiplier,
                                false,
                                None,
                            );
                            #[allow(clippy::cast_possible_truncation)]
                            let heal = (capped * multiplier) as u32;
                            if heal > 0 && self.unit_is_alive(caster) {
                                self.heal_unit(caster, heal);
                                if caster.is_player() {
                                    self.send_heal_log(caster, caster, spell, heal, false);
                                }
                            }
                            #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
                            let dealt = mangos_spells::ditheru(value, self.spell_rng()) as i32;
                            if dealt > 0 {
                                self.send_damage_log(
                                    caster,
                                    victim,
                                    spell,
                                    dealt as u32,
                                    0,
                                    false,
                                    None,
                                );
                                let facts = Self::spell_threat_facts(spell, false);
                                self.deal_damage_school(
                                    caster,
                                    victim,
                                    dealt as u32,
                                    false,
                                    spell.school,
                                    Some(facts),
                                );
                                if let Some(ctx) = proc_ctx {
                                    self.raise_damage_procs(
                                        caster,
                                        victim,
                                        Some(spell.id),
                                        ctx,
                                        proc_ex::NORMAL_HIT,
                                        dealt as u32,
                                        dealt as u32,
                                    );
                                }
                            }
                        }
                    }
                }
                // Trigger-spell: cast the triggered spell
                // at the effect's victim through the
                // triggered pipeline (no cost, GCD,
                // cooldown, or known checks; the parent
                // cast already left `casts`, so the nested
                // cast can start and complete here).
                effect::TRIGGER_SPELL => {
                    if eff.trigger_spell != 0 {
                        self.cast_spell(
                            caster,
                            eff.trigger_spell,
                            CastTarget::Unit(victim),
                            CastOptions {
                                triggered: true,
                                triggered_by_aura: false,
                                skip_known: true,
                                cast_item: None,
                                custom_base_points: [None; 3],
                                triggered_by_aura_spell: 0,
                                triggered_by_spell: spell.id,
                            },
                        );
                    }
                }
                effect::APPLY_AURA | effect::APPLY_AREA_AURA_PARTY => {
                    // Dynobj-location aura effects (28/29,
                    // either implicit target slot) are
                    // delivered by the dynamic object
                    // updater (`dynobject_affect`), never
                    // directly at cast time. All aura
                    // effects ride one holder (built
                    // once); later non-aura effects still
                    // execute.
                    if !holder_applied
                        && eff.implicit_target_a != tgt::ENUM_UNITS_ENEMY_AOE_AT_DYNOBJ_LOCATION
                        && eff.implicit_target_a != tgt::ENUM_UNITS_FRIEND_AOE_AT_DYNOBJ_LOCATION
                    {
                        self.apply_spell_aura(
                            caster,
                            spell,
                            victim,
                            applied_mods.as_deref_mut(),
                            bp,
                            triggered,
                            cast_item.is_some(),
                            effect_resisted,
                        );
                        holder_applied = true;
                    }
                }
                // Summon / summon-wild / summon-guardian.
                28 | 41 | 42 if eff.misc_value > 0 => {
                    self.summon_effect(caster, caster_level, spell, victim, i, bp[i]);
                }
                // Summon-totem: ignores the effect victim
                // and summons for the caster; run once on
                // the caster's own hit.
                effect::SUMMON_TOTEM
                | effect::SUMMON_TOTEM_SLOT1
                | effect::SUMMON_TOTEM_SLOT2
                | effect::SUMMON_TOTEM_SLOT3
                | effect::SUMMON_TOTEM_SLOT4
                    if victim == caster && eff.misc_value > 0 =>
                {
                    self.summon_totem_effect(caster, caster_level, spell, i, bp[i]);
                }
                // Summon-pet: ignores the effect victim and
                // summons for the caster; run once on the
                // caster's own hit.
                effect::SUMMON_PET if victim == caster => {
                    #[allow(
                        clippy::cast_possible_wrap,
                        clippy::cast_sign_loss,
                        clippy::cast_possible_truncation
                    )]
                    let pet_level = if caster.is_player() {
                        caster_level
                    } else {
                        (caster_level as i32 + eff.multiple_value as i32).max(1) as u32
                    };
                    #[allow(clippy::cast_sign_loss)]
                    self.summon_pet_effect(
                        caster,
                        spell.id,
                        eff.misc_value.max(0) as u32,
                        pet_level,
                    );
                }
                // Summon-object-wild.
                effect::SUMMON_OBJECT_WILD => {
                    self.summon_object_wild_effect(caster, spell, i, client_dest);
                }
                // Summon-object slots 1-4.
                effect::SUMMON_OBJECT_SLOT1
                | effect::SUMMON_OBJECT_SLOT2
                | effect::SUMMON_OBJECT_SLOT3
                | effect::SUMMON_OBJECT_SLOT4 => {
                    self.summon_object_effect(caster, spell, i, client_dest);
                }
                // Learn-pet-spell.
                effect::LEARN_PET_SPELL
                    if victim == caster && caster.is_player() && eff.trigger_spell != 0 =>
                {
                    self.learn_pet_spell_effect(caster, eff.trigger_spell);
                }
                // Create-item.
                effect::CREATE_ITEM if victim.is_player() => {
                    self.create_item_effect(victim, spell, i, caster_level, bp[i]);
                }
                // Teleport-units / leap.
                effect::TELEPORT_UNITS => {
                    self.teleport_units_effect(caster, spell, i, victim, client_dest);
                }
                effect::TELEPORT_UNITS_FACE_CASTER => {
                    self.tele_units_face_caster_effect(caster, spell, i, victim, client_dest);
                }
                effect::LEAP => {
                    self.leap_effect(caster, spell, i, victim, client_dest);
                }
                // Knock-back / player-pull. Values:
                // horizontal = misc/10, vertical =
                // value/10; player-pull pulls toward the
                // caster with distance-clamped negative
                // horizontal speed and misc vertical.
                effect::KNOCK_BACK => {
                    #[allow(clippy::cast_precision_loss)]
                    let damage = self.effect_value_bp(
                        spell,
                        i,
                        caster_level,
                        bp[i],
                        Some(caster),
                        applied_mods.as_deref_mut(),
                    );
                    #[allow(clippy::cast_precision_loss)]
                    let horizontal = eff.misc_value as f32 / 10.0;
                    self.remove_auras_due_to_spell(victim, 24778);
                    self.knock_back_from(victim, caster, horizontal, damage / 10.0);
                }
                effect::PLAYER_PULL => {
                    #[allow(clippy::cast_precision_loss)]
                    let damage = self.effect_value_bp(
                        spell,
                        i,
                        caster_level,
                        bp[i],
                        Some(caster),
                        applied_mods.as_deref_mut(),
                    );
                    let dist = match (self.unit_position(victim), self.unit_position(caster)) {
                        (Some(v), Some(c)) => {
                            let d = ((v.x - c.x).powi(2) + (v.y - c.y).powi(2)).sqrt();
                            if damage != 0.0 && d > damage {
                                damage
                            } else {
                                d
                            }
                        }
                        _ => 0.0,
                    };
                    #[allow(clippy::cast_precision_loss)]
                    let vertical = eff.misc_value as f32 / 10.0;
                    self.knock_back_from(victim, caster, -dist, vertical);
                }
                // Dummy / script-effect: per-spell customs
                // (customs.rs); the value is the per-effect
                // calculated damage result.
                effect::DUMMY => {
                    let damage = self.effect_value_bp(
                        spell,
                        i,
                        caster_level,
                        bp[i],
                        Some(caster),
                        applied_mods.as_deref_mut(),
                    );
                    self.effect_dummy(
                        caster,
                        affective_caster,
                        spell,
                        i,
                        victim,
                        damage,
                        cast_item,
                        triggered_by_aura_spell,
                        triggered_by_spell,
                    );
                }
                effect::SCRIPT_EFFECT => {
                    let damage = self.effect_value_bp(
                        spell,
                        i,
                        caster_level,
                        bp[i],
                        Some(caster),
                        applied_mods.as_deref_mut(),
                    );
                    self.effect_script_effect(caster, spell, victim, damage, cast_item);
                }
                // Skinning: corpse window + flag clear +
                // gather gain.
                effect::SKINNING => {
                    self.effect_skinning(caster, victim);
                }
                // Pickpocket: live victim window; guards
                // inside.
                effect::PICKPOCKET => {
                    self.effect_pickpocket(caster, victim);
                }
                // Skin-player-corpse: corpse-guid convert
                // + insignia window, or the
                // insignia-removal dead-player arm; guards
                // inside.
                effect::SKIN_PLAYER_CORPSE => {
                    self.effect_skin_player_corpse(caster, victim);
                }
                // Trans-door: the fishing-node bobber arm plus
                // the generic transmitted-object summon
                // (Lightwell); a failed fishing water gate
                // aborts the cast exactly (`&=` keeps the arm
                // running for every effect slot, like the
                // effect loop).
                effect::TRANS_DOOR => {
                    effects_ok &= self.effect_transmitted(caster, spell, i, client_dest);
                }
                // Persistent area aura spawns once per cast
                // in finish_cast (it is not a per-victim
                // effect; mixed spells like Flamestrike
                // enumerate direct-hit victims too): no
                // per-victim work.
                // Add-combo-points: the count rides the
                // effect value; non-positive counts and
                // non-player casters do nothing. The combo
                // field write runs inside
                // `add_combo_points`.
                effect::ADD_COMBO_POINTS => {
                    #[allow(clippy::cast_possible_truncation)]
                    let count = self.effect_value_bp(
                        spell,
                        i,
                        caster_level,
                        bp[i],
                        Some(caster),
                        applied_mods.as_deref_mut(),
                    ) as i32;
                    if count > 0 && caster.is_player() {
                        self.add_combo_points(caster, victim, count);
                    }
                }
                // Resurrect / resurrect-new: dead players get
                // a resurrect offer (percent health/mana for
                // RESURRECT, flat health + misc mana for
                // RESURRECT_NEW); dead pets revive at the
                // caster. Living targets and already-offered
                // players do nothing.
                effect::RESURRECT | effect::RESURRECT_NEW => {
                    self.effect_resurrect(caster, spell, i, victim, caster_level, bp[i]);
                }
                _ => {}
            }
        }
        // Script on-after-hit hook (unit case, after
        // the effect pass and procs for this target).
        self.spell_script_on_after_hit(caster, spell, victim, cast_item);
        effects_ok
    }

    /// Near-teleport dispatch: players take the
    /// controller ACK train, creatures the observer
    /// teleport packets.
    fn near_teleport_unit(&mut self, victim: ObjectGuid, position: Position) {
        if victim.is_player() {
            self.teleport_player_in_map(victim, position);
        } else {
            self.teleport_creature_in_map(victim, position);
        }
    }

    /// Same-map near teleport or cross-map player
    /// transfer (teleport-units location arms;
    /// creatures are silently skipped cross-map).
    pub(crate) fn teleport_to_location(
        &mut self,
        victim: ObjectGuid,
        loc: mangos_world_data::spawns::WorldLocation,
    ) {
        if u32::from(loc.map_id) == self.map_id {
            self.near_teleport_unit(victim, loc.position());
        } else if victim.is_player() {
            self.emit_far_teleport(victim, u32::from(loc.map_id), loc.position());
        }
    }

    /// Object bounding radius (the unit field).
    fn object_bounding_radius(&self, guid: ObjectGuid) -> f32 {
        self.unit_base(guid).map_or(0.389, |u| {
            u.world
                .object
                .values()
                .get_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS)
        })
    }

    /// Tele-units-face-caster: teleport the victim
    /// to the cast destination when the target map
    /// carries one, else to the caster's close point
    /// at the effect radius (primary position; the
    /// crowding walk and its vmap line-of-sight
    /// retries ride the recorded vmap-manager
    /// remainder), facing `-caster orientation`
    /// (quirk, not +π). The no-leave-combat /
    /// no-unsummon-pet / spell (self) flags match
    /// `near_teleport_unit`'s existing behavior. The
    /// taxi-flight gate has no system behind it yet
    /// (same as teleport-units).
    fn tele_units_face_caster_effect(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        i: usize,
        victim: ObjectGuid,
        client_dest: Option<Position>,
    ) {
        let Some(caster_pos) = self.unit_position(caster) else {
            return;
        };
        if self.unit_position(victim).is_none() {
            return;
        }
        let mut dest = if let Some(dest) = client_dest {
            dest
        } else {
            let dis = self.effect_radius(spell, i);
            let reach =
                self.object_bounding_radius(caster) + self.object_bounding_radius(victim) + dis;
            // GetNearPoint2D + NormalizeMapCoord.
            let x =
                (caster_pos.x + reach * caster_pos.o.cos()).clamp(-MAX_MAP_COORD, MAX_MAP_COORD);
            let y =
                (caster_pos.y + reach * caster_pos.o.sin()).clamp(-MAX_MAP_COORD, MAX_MAP_COORD);
            // searcher == null: UpdateGroundPositionZ
            let z = self.ground_z(x, y, caster_pos.z);
            Position::new(x, y, z, caster_pos.o)
        };
        dest.o = -caster_pos.o;
        self.near_teleport_unit(victim, dest);
    }

    /// Teleport-units: switched on the effect's
    /// implicit target B. The taxi-flight gate has no
    /// system behind it yet.
    fn teleport_units_effect(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        i: usize,
        victim: ObjectGuid,
        client_dest: Option<Position>,
    ) {
        if self.unit_position(victim).is_none() {
            return;
        }
        match spell.effects[i].implicit_target_b {
            tgt::LOCATION_CASTER_HOME_BIND => {
                if !victim.is_player() {
                    return;
                }
                let Some(loc) = self
                    .players
                    .get(&victim)
                    .map(|entry| entry.player.homebind.location)
                else {
                    return;
                };
                self.teleport_to_location(victim, loc);
            }
            tgt::LOCATION_DATABASE | tgt::ENEMY_AOE_AT_SRC_LOC_SCRIPT => {
                let Some(loc) = self.stores.spell_target_positions.get(spell.id) else {
                    return;
                };
                self.teleport_to_location(victim, loc);
            }
            tgt::LOCATION_CASTER_DEST => {
                let (Some(mut dest), Some(caster_pos)) =
                    (self.unit_position(victim), self.unit_position(caster))
                else {
                    return;
                };
                dest.o = caster_pos.o;
                self.near_teleport_unit(caster, dest);
            }
            _ => {
                // 46 dest-from-entry (D37(1),
                // `Spell.cpp:778-789`): script-near-caster
                // teleports resolve the dest from the
                // nearest row creature; otherwise the
                // client dest.
                let dest = if spell.effects[i].implicit_target_a == tgt::LOCATION_SCRIPT_NEAR_CASTER
                    || spell.effects[i].implicit_target_b == tgt::LOCATION_SCRIPT_NEAR_CASTER
                {
                    self.script_near_caster_dest(caster, spell, i, self.effect_radius(spell, i))
                } else {
                    client_dest
                };
                let Some(mut dest) = dest else {
                    return;
                };
                if let Some(victim_pos) = self.unit_position(victim) {
                    dest.o = victim_pos.o;
                }
                self.near_teleport_unit(victim, dest);
            }
        }
    }

    /// Directional dest-fill angle offset.
    fn directional_offset(mode: u32) -> Option<f32> {
        use std::f32::consts::PI;
        match mode {
            tgt::LOCATION_CASTER_FRONT_LEFT | tgt::LOCATION_UNIT_MINION_POSITION => Some(PI * 0.25),
            tgt::LOCATION_CASTER_BACK_LEFT => Some(PI * 0.75),
            tgt::LOCATION_CASTER_BACK => Some(PI),
            tgt::LOCATION_CASTER_BACK_RIGHT => Some(PI * 1.25),
            tgt::LOCATION_CASTER_FRONT_RIGHT => Some(PI * 1.75),
            tgt::LOCATION_CASTER_LEFT => Some(PI / 2.0),
            tgt::LOCATION_CASTER_RIGHT => Some(-PI / 2.0),
            tgt::LOCATION_CASTER_FRONT | tgt::LOCATION_CASTER_FRONT_LEAP => Some(0.0),
            _ => None,
        }
    }

    /// Move-position-to-first-collision: navmesh path
    /// toward `from + dist·angle` (back point wins),
    /// allowed-position Z, the two vmap line-of-sight
    /// trims at collision-height offsets (−1.0
    /// horizontal, −0.5 vertical; static tree plus the
    /// dynamic gameobject half via `get_los_hit_position`),
    /// then the 10-step Z-safety walkback and
    /// coordinate normalization. The water-surface arm
    /// rides the same `ground_z` approximation as the
    /// rest of the motion code.
    fn first_collision_dest(
        &mut self,
        from: Position,
        angle: f32,
        mut dist: f32,
        half_height: f32,
    ) -> Position {
        /// Attack distance.
        const ATTACK_DISTANCE: f32 = 5.0;
        if dist <= 0.0 {
            return from;
        }
        let mut dest_x = from.x + dist * angle.cos();
        let mut dest_y = from.y + dist * angle.sin();
        let mut dest_z = from.z;
        let end = Position::new(dest_x, dest_y, dest_z + half_height, from.o);
        let path = self.find_path_points(from, end, false, true);
        if let Some(back) = path.points.last() {
            dest_x = back.x;
            dest_y = back.y;
            dest_z = back.z;
        }
        dest_z = self.ground_z(dest_x, dest_y, dest_z);
        // Horizontal trim at eye level, then the
        // vertical probe onto the destination.
        if let Some((hx, hy, hz)) = self.get_los_hit_position(
            from.x,
            from.y,
            from.z + half_height,
            dest_x,
            dest_y,
            dest_z + half_height,
            -1.0,
        ) {
            dest_x = hx;
            dest_y = hy;
            dest_z = hz - half_height;
            dist = ((from.x - dest_x).powi(2) + (from.y - dest_y).powi(2)).sqrt();
        }
        if let Some((_, _, hz)) = self.get_los_hit_position(
            dest_x,
            dest_y,
            dest_z + half_height,
            dest_x,
            dest_y,
            dest_z,
            -0.5,
        ) {
            dest_z = hz;
        }
        // Z-safety probe: step back toward the source
        // in tenths until the terrain Z is within
        // attack distance of the source Z. A
        // step-to-step cliff (> attack distance/2)
        // marks the full destination unsafe; a fully
        // safe probe restores the full destination.
        let step = dist / 10.0;
        let full = (dest_x, dest_y, dest_z);
        let mut result = from;
        let mut z_safe = true;
        for _ in 0..10 {
            if (from.z - dest_z).abs() <= ATTACK_DISTANCE {
                result = Position::new(dest_x, dest_y, dest_z, from.o);
                break;
            }
            let previous_z = dest_z;
            dest_x -= step * angle.cos();
            dest_y -= step * angle.sin();
            dest_z = self.ground_z(dest_x, dest_y, dest_z);
            if (previous_z - dest_z).abs() > ATTACK_DISTANCE * 0.5 {
                z_safe = false;
            }
        }
        if z_safe {
            result = Position::new(full.0, full.1, full.2, from.o);
        }
        result.x = result.x.clamp(-MAX_MAP_COORD, MAX_MAP_COORD);
        result.y = result.y.clamp(-MAX_MAP_COORD, MAX_MAP_COORD);
        result.z = self.ground_z(result.x, result.y, result.z);
        result
    }

    /// Leap forward: with the directional destination
    /// fill from target-map build (client dest wins
    /// when present).
    fn leap_effect(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        i: usize,
        victim: ObjectGuid,
        client_dest: Option<Position>,
    ) {
        let dest = if let Some(dest) = client_dest {
            dest
        } else {
            let Some(from) = self.unit_position(caster) else {
                return;
            };
            let eff = spell.effects[i];
            let offset = Self::directional_offset(eff.implicit_target_b)
                .or_else(|| Self::directional_offset(eff.implicit_target_a))
                .unwrap_or(0.0);
            let radius = if eff.radius_index == 0 {
                0.0
            } else {
                self.effect_radius(spell, i)
            };
            // Collision height (model height already
            // scale-ratioed at display set).
            let half_height = self
                .unit_base(caster)
                .map_or(2.0, |u| u.model_collision_height);
            self.first_collision_dest(from, from.o + offset, radius, half_height)
        };
        let mut dest = dest;
        if let Some(victim_pos) = self.unit_position(victim) {
            dest.o = victim_pos.o;
        }
        self.near_teleport_unit(victim, dest);
    }

    /// Knock-back from: stunned/rooted or mid-spline
    /// units ignore it; only player-moved units launch
    /// here (creatures and pets are a deliberate
    /// no-op). The controller packet carries negated
    /// vertical speed, and the pending change stores
    /// the wire values.
    pub(crate) fn knock_back_from(
        &mut self,
        victim: ObjectGuid,
        source: ObjectGuid,
        horizontal_speed: f32,
        vertical_speed: f32,
    ) {
        let Some(victim_pos) = self.unit_position(victim) else {
            return;
        };
        let angle = if victim == source {
            victim_pos.o + std::f32::consts::PI
        } else {
            let Some(source_pos) = self.unit_position(source) else {
                return;
            };
            (victim_pos.y - source_pos.y).atan2(victim_pos.x - source_pos.x)
        };
        self.knock_back_along(victim, angle, horizontal_speed, vertical_speed);
    }

    /// Angle-explicit knockback (`S9d`): the launch
    /// half of `knock_back_from` for arms whose travel
    /// is point-directed rather than away-from-source
    /// (Maexxna's web pulls toward the caster). The
    /// anticheat-immune launched flag has no Rust
    /// runtime (recorded deviation).
    pub(crate) fn knock_back_along(
        &mut self,
        victim: ObjectGuid,
        angle: f32,
        horizontal_speed: f32,
        vertical_speed: f32,
    ) {
        use mangos_entities::unit::{
            KnockbackInfo, MOVEMENT_CHANGE_KNOCK_BACK, PendingMovementChange, UNIT_STATE_ROOT,
            UNIT_STATE_STUNNED,
        };
        if self.unit_position(victim).is_none() {
            return;
        }
        let blocked = self.unit_base_mut(victim).is_some_and(|unit| {
            unit.has_unit_state(UNIT_STATE_STUNNED | UNIT_STATE_ROOT) || !unit.spline.finalized()
        });
        if blocked {
            return;
        }
        // Cast interrupt runs for every unit kind
        // before the player branch.
        self.cancel_cast(victim, true);
        if !victim.is_player() {
            return;
        }
        let info = KnockbackInfo {
            vcos: angle.cos(),
            vsin: angle.sin(),
            speed_xy: horizontal_speed,
            speed_z: -vertical_speed,
        };
        let Some(counter) = self.unit_base_mut(victim).map(|unit| {
            let counter = unit.movement_counter_and_inc();
            unit.pending_movement_changes
                .push_back(PendingMovementChange {
                    movement_counter: counter,
                    change_type: MOVEMENT_CHANGE_KNOCK_BACK,
                    new_value: 0.0,
                    apply: false,
                    knockback: Some(info),
                });
            counter
        }) else {
            return;
        };
        let mut payload = PacketWriter::new();
        payload.write_bytes(&Self::packed_guid_bytes(victim));
        payload.write_u32_le(counter);
        payload.write_f32_le(info.vcos);
        payload.write_f32_le(info.vsin);
        payload.write_f32_le(info.speed_xy);
        payload.write_f32_le(info.speed_z);
        let packet = WorldPacket::with_body(op::SMSG_MOVE_KNOCK_BACK, payload.into_vec());
        self.events.push(MapEvent::Packet { to: victim, packet });
        self.events.push(MapEvent::KnockBack {
            player: victim,
            vertical_speed,
        });
    }

    /// Equip-error send (result byte, two empty item
    /// GUIDs, zero byte).
    pub(crate) fn send_equip_error(&mut self, player: ObjectGuid, result: u8) {
        let mut payload = PacketWriter::new();
        payload.write_u8(result);
        payload.write_u64_le(0);
        payload.write_u64_le(0);
        payload.write_u8(0);
        let packet = WorldPacket::with_body(op::SMSG_INVENTORY_CHANGE_FAILURE, payload.into_vec());
        self.send_to_player(player, packet);
    }

    /// Do-create-item map half: count from the effect
    /// value clamped to `[1, Stackable]`; unknown
    /// prototypes fail with item-not-found (23). The
    /// store itself crosses to the world actor as
    /// [`MapEvent::CreateItem`] (inventory baseline
    /// and DB writes live there); battleground-mark
    /// mail overflow and craft-skill update are
    /// recorded as unmodeled.
    fn create_item_effect(
        &mut self,
        victim: ObjectGuid,
        spell: &SpellEntry,
        i: usize,
        caster_level: u32,
        bp: Option<i32>,
    ) {
        #[allow(clippy::cast_possible_truncation)]
        let item_id = spell.effects[i].item_type as u32;
        self.do_create_item(victim, item_id, spell, i, caster_level, bp);
    }

    /// Do-create-item with an explicit item id
    /// (script-computed creates like healthstones,
    /// whose stone rank depends on the caster's
    /// talent aura).
    pub(crate) fn do_create_item(
        &mut self,
        victim: ObjectGuid,
        item_id: u32,
        spell: &SpellEntry,
        i: usize,
        caster_level: u32,
        bp: Option<i32>,
    ) {
        let Some(stackable) = self
            .stores
            .item_prototypes
            .get(item_id)
            .map(|proto| proto.stackable.max(1))
        else {
            self.send_equip_error(victim, 23);
            return;
        };
        let value = self.effect_value_bp(spell, i, caster_level, bp, None, None);
        let rolled = mangos_spells::ditheru(value, self.spell_rng());
        let count = rolled.clamp(1, stackable);
        self.events.push(MapEvent::CreateItem {
            player: victim,
            item_id,
            count,
        });
    }

    /// First packed GUID of the spell-start/go: the
    /// cast item for item casts, else the caster.
    pub(super) fn cast_first_guid(caster: ObjectGuid, cast: &ActiveCast) -> ObjectGuid {
        match cast.cast_item {
            Some(item) => ObjectGuid::with_entry(mangos_guid::HighGuid::ITEM, 0, item.item_guid),
            None => caster,
        }
    }

    /// Take-cast-item: walk every prototype spell
    /// with charges — negative proto charges mark the
    /// item expendable, each use steps charges one
    /// toward 0 (written back only when `Stackable < 2`;
    /// without-charges is overwritten per charged
    /// spell) — and an expendable item out of charges
    /// loses one count. Baseline edits land here;
    /// DB writes cross as events.
    pub(super) fn take_cast_item(&mut self, caster: ObjectGuid, item: CastItemCtx) {
        let Some(proto) = self.stores.item_prototypes.get(item.item_entry).cloned() else {
            return;
        };
        let mut events = Vec::new();
        {
            let Some(entry) = self.players.get_mut(&caster) else {
                return;
            };
            let inv = &mut entry.player.deferred.inventory;
            let Some(idx) = inv
                .iter()
                .position(|row| row.item.item_guid == item.item_guid)
            else {
                return;
            };
            let mut charges: Vec<i32> = inv[idx]
                .item
                .charges
                .split_whitespace()
                .map(|token| token.parse().unwrap_or(0))
                .collect();
            charges.resize(5, 0);
            let mut expendable = false;
            let mut without_charges = false;
            let mut changed = false;
            for (i, spell_row) in proto.spells.iter().enumerate() {
                if spell_row.spell_id == 0 || spell_row.charges == 0 {
                    continue;
                }
                if spell_row.charges < 0 {
                    expendable = true;
                }
                let mut charge = charges[i];
                if charge != 0 {
                    charge += if charge > 0 { -1 } else { 1 };
                    if proto.stackable < 2 {
                        charges[i] = charge;
                        changed = true;
                    }
                }
                without_charges = charge == 0;
            }
            if changed {
                let text = format!(
                    "{} {} {} {} {} ",
                    charges[0], charges[1], charges[2], charges[3], charges[4]
                );
                inv[idx].item.charges.clone_from(&text);
                events.push(MapEvent::SetItemCharges {
                    item_guid: item.item_guid,
                    charges: text,
                });
            }
            if expendable && without_charges {
                let remaining = inv[idx].item.count.saturating_sub(1);
                if remaining == 0 {
                    inv.remove(idx);
                } else {
                    inv[idx].item.count = remaining;
                }
                events.push(MapEvent::SetItemCount {
                    item_guid: item.item_guid,
                    count: remaining,
                });
            }
        }
        self.events.extend(events);
    }

    /// Summon-type: temp-summon kind from effect +
    /// duration, scattered around the victim (caster
    /// fallback).
    fn summon_effect(
        &mut self,
        caster: ObjectGuid,
        caster_level: u32,
        spell: &SpellEntry,
        victim: ObjectGuid,
        i: usize,
        bp: Option<i32>,
    ) {
        let eff = spell.effects[i];
        // No cast-applied list here (summon setup, not
        // the cast pipeline), so no caster mods apply.
        let value = self.effect_value_bp(spell, i, caster_level, bp, None, None);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let amount = if value > 0.0 {
            (value as u32).clamp(1, 16)
        } else {
            1
        };
        let duration = spell.calculate_duration_ms(&self.stores.spells.tables);
        #[allow(clippy::cast_sign_loss)]
        let duration_ms = if duration > 0 { duration as u32 } else { 0 };
        let kind = match eff.effect {
            41 => {
                if duration_ms == 0 {
                    7 // TEMPSUMMON_DEAD_DESPAWN
                } else {
                    11 // TEMPSUMMON_TIMED_DEATH_AND_DEAD_DESPAWN
                }
            }
            42 => {
                if duration_ms == 0 {
                    7
                } else {
                    1 // TEMPSUMMON_TIMED_OR_DEAD_DESPAWN
                }
            }
            _ => {
                if duration_ms == 0 {
                    7
                } else {
                    3 // TEMPSUMMON_TIMED_DESPAWN
                }
            }
        };
        let center = self
            .unit_position(victim)
            .or_else(|| self.unit_position(caster))
            .unwrap_or_default();
        for n in 0..amount {
            let pos = if n == 0 {
                center
            } else {
                self.random_point(center, 3.0).unwrap_or(center)
            };
            if let Some(summon) =
                self.summon_creature(eff.misc_value as u32, pos, caster, kind, duration_ms)
            {
                self.spell_script_on_summon(caster, summon, spell);
            }
        }
    }
}
