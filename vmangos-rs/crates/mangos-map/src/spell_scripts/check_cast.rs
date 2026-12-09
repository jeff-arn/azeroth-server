//! Spell-script `OnCheckCast` arms + dispatch (cast-validation tail).

#[allow(clippy::wildcard_imports)]
use super::*;

impl Map {
    /// `spell_script_on_check_cast` dispatch: `Some(reason)` fails
    /// the cast with that `SpellCastResult` byte.
    pub(crate) fn spell_script_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) -> Option<u8> {
        match spell.script_name.as_str() {
            "spell_paladin_holy_shock" => self.holy_shock_on_check_cast(caster, target),
            "spell_warlock_conflagrate" => {
                self.warlock_conflagrate_on_check_cast(caster, spell, target)
            }
            "spell_warlock_life_tap" => self.warlock_life_tap_on_check_cast(caster, spell, target),
            "spell_warlock_create_healthstone" => {
                self.warlock_create_healthstone_on_check_cast(caster, spell, target)
            }
            "spell_warlock_ritual_of_summoning" => {
                self.warlock_ritual_of_summoning_on_check_cast(caster, spell, target)
            }
            "spell_hunter_mongoose_bite" => self.hunter_mongoose_bite_on_check_cast(caster, target),
            "spell_hunter_counterattack" => self.hunter_counterattack_on_check_cast(caster, target),
            "spell_druid_swiftmend" => self.druid_swiftmend_on_check_cast(caster, target),
            "spell_heavy_armor_kit" => self.heavy_armor_kit_on_check_cast(caster, target),
            "spell_reindeer_transformation" => {
                self.reindeer_transformation_on_check_cast(caster, target)
            }
            "spell_bag_of_gold" => self.bag_of_gold_on_check_cast(caster, target),
            "spell_kodo_kombobulator" => self.kodo_kombobulator_on_check_cast(caster, target),
            "spell_melodius_rapture" => self.melodius_rapture_on_check_cast(caster, target),
            "spell_purify_and_place_food" => {
                self.purify_and_place_food_on_check_cast(caster, target)
            }
            "spell_summon_black_qiraji_battle_tank" => {
                self.summon_black_qiraji_battle_tank_on_check_cast(caster, target)
            }
            _ => None,
        }
    }

    /// `spell_paladin_holy_shock`: hostile target must be in
    /// front of the caster.
    fn holy_shock_on_check_cast(&mut self, caster: ObjectGuid, target: CastTarget) -> Option<u8> {
        let unit_target = Self::script_unit_target(target)?;
        if !Self::script_is_friendly(caster, unit_target)
            && !self.is_facing_target(caster, unit_target)
        {
            return Some(mangos_spells::defines::cast_result::FAILED_UNIT_NOT_INFRONT);
        }
        None
    }

    // ===== spell_warlock_conflagrate spells: 17962, 18930, 18931, 18932

    /// `spell_warlock_conflagrate`: requires the caster's own Immolate on the target.
    fn warlock_conflagrate_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) -> Option<u8> {
        let _ = spell;
        let Some(unit_target) = Self::script_unit_target(target) else {
            return Some(mangos_spells::defines::cast_result::FAILED_BAD_IMPLICIT_TARGETS);
        };
        // for caster applied auras only
        if self
            .warlock_conflagrate_immolate_id(caster, unit_target)
            .is_none()
        {
            // Host cast-result constant (5875 table).
            return Some(mangos_spells::defines::cast_result::FAILED_TARGET_AURASTATE);
        }
        None
    }

    // ===== spell_warlock_life_tap spells: 1454, 1455, 1456, 11687, 11688, 11689

    /// `spell_warlock_life_tap`: fizzles when the health cost would kill the caster.
    fn warlock_life_tap_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) -> Option<u8> {
        let _ = target;
        // Health cost through the cost spellmod
        // (`spell_warlock.cpp:112`): apply without
        // drop — the cast-time power path owns the
        // charge drop (`cast.rs`), and this lane
        // carries no applied list. Damage-bonus
        // Done/Taken on the cost stay unmodeled.
        #[allow(clippy::cast_precision_loss)]
        let cost = self.apply_spell_mod(
            caster,
            spell,
            mangos_spells::defines::spellmod::COST,
            spell.effects[0].base_points as f32,
            false,
            None,
        );
        let health = self
            .unit_base(caster)
            .map(mangos_entities::unit::UnitBase::health)?;
        // use ceil as dithering might round up later.
        if i64::from(health) <= cost.ceil() as i64 {
            // Host cast-result constant (5875 table).
            return Some(mangos_spells::defines::cast_result::FAILED_FIZZLE);
        }
        None
    }

    // ===== spell_warlock_create_healthstone spells: 5699, 6201, 6202, 11729, 11730

    /// `spell_warlock_create_healthstone`.
    /// NOTE quirk: `if (!pCaster) SPELL_CAST_OK;`
    /// is a discarded expression, not a return — a null caster falls through.
    /// `spell_warlock_create_healthstone`
    /// (`spell_warlock.cpp:290`): bag-space gate — the
    /// equip error rides the packet seam and the cast
    /// fails silently. Rank lookup is modeled in the
    /// helper above.
    fn warlock_create_healthstone_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) -> Option<u8> {
        let _ = target;
        // Non-player casters fall through in the
        // oracle (the no-op `SPELL_CAST_OK;`,
        // `spell_warlock.cpp:294`).
        if !caster.is_player() {
            return None;
        }
        let item_id = self.warlock_create_healthstone_item_id(caster, spell.id);
        if item_id == 0 {
            return None;
        }
        let err = {
            let (Some(p), Some(proto)) = (
                self.player(caster),
                self.stores.item_prototypes.get(item_id),
            ) else {
                return None;
            };
            self.can_store_auto(
                p,
                crate::inventory::NULL_BAG,
                crate::inventory::NULL_SLOT,
                proto,
                1,
                false,
                None,
            )
            .err()
        };
        if let Some(e) = err {
            self.send_equip_error(caster, e);
            return Some(mangos_spells::defines::cast_result::FAILED_DONT_REPORT);
        }
        None
    }

    // ===== spell_warlock_ritual_of_summoning spells: 698

    /// `spell_warlock_ritual_of_summoning` (`spell_warlock.cpp:347`):
    /// NARROWED per half — caster player + selection guid + same-raid
    /// check need player-selection runtime (no slice queued; filing
    /// candidate); target-in-combat (122), same-map-in-dungeon (141), and
    /// battleground (61) failure codes have no host constants. The combat
    /// gate belongs with unit-combat state, the dungeon-map gate with S12
    /// (instance plumbing), the BG gate with S15 (BG/PvP).
    // UNMODELED gates (S19f; JEF-290: player-selection runtime for the
    // caster/selection/same-raid halves + host fail-code constants for
    // combat(122)/dungeon-map(141)/BG(61); lane halves named in the doc above).
    #[allow(clippy::unused_self)]
    fn warlock_ritual_of_summoning_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) -> Option<u8> {
        let _ = (caster, spell, target);
        None
    }

    // ===== spell_warlock_curse_of_idiocy spells: 1010
    // (Wired via `aura_script_on_periodic_trigger`.)

    // ===== spell_hunter_mongoose_bite spells: 1495, 14269, 14270, 14271
    // `OnCheckCast`: fails with `SPELL_FAILED_BAD_TARGETS` unless the unit
    // target is the caster's current `REACTIVE_DEFENSE` target (dodge proc).
    // (in `spell_script_on_check_cast` match on `spell.script_name.as_str`;
    // `caster`, `target` in scope):
    /// `spell_hunter_mongoose_bite`.
    fn hunter_mongoose_bite_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        target: CastTarget,
    ) -> Option<u8> {
        // Converted (`spell_hunter.cpp:97`): the unit
        // target must be the caster's current
        // `REACTIVE_DEFENSE` target (dodge proc) with
        // a live window — read through the shared
        // aura-state seam (`aura_state_target`, JEF-289).
        let CastTarget::Unit(victim) = target else {
            return Some(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS);
        };
        let ok = self.aura_state_target(caster, mangos_spells::defines::aura_state::DEFENSE)
            == Some(victim);
        if ok {
            None
        } else {
            Some(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS)
        }
    }

    // ===== spell_hunter_counterattack spells: 19306, 20909, 20910
    // `OnCheckCast`: fails with `SPELL_FAILED_BAD_TARGETS` unless the unit
    // target is the caster's current `REACTIVE_HUNTER_PARRY` target (parry proc).
    /// `spell_hunter_counterattack`.
    fn hunter_counterattack_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        target: CastTarget,
    ) -> Option<u8> {
        // Converted (`spell_hunter.cpp:109`): the unit
        // target must be the caster's current
        // `REACTIVE_HUNTER_PARRY` target (parry proc)
        // with a live window — same shared seam as above.
        let CastTarget::Unit(victim) = target else {
            return Some(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS);
        };
        let ok = self.aura_state_target(caster, mangos_spells::defines::aura_state::HUNTER_PARRY)
            == Some(victim);
        if ok {
            None
        } else {
            Some(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS)
        }
    }

    // ===== spell_druid_swiftmend spells: 18562
    // (`#if SUPPORTED_CLIENT_BUILD > CLIENT_BUILD_1_10_2`): `OnCheckCast`
    // fails with `SPELL_FAILED_TARGET_AURASTATE` unless the unit target carries a
    // `SPELL_AURA_PERIODIC_HEAL` aura of `SPELLFAMILY_DRUID` with family mask
    // `0x50` (Rejuvenation / Regrowth). `OnEffectExecute` eff 0 with a unit
    // target: picks the shortest-duration Rejuvenation-or-Regrowth periodic-heal
    // aura on the target (family `CF_DRUID_REJUVENATION` / `CF_DRUID_REGROWTH`),
    // counts its ticks (Regrowth 6 ticks per "18 sec", Rejuvenation 4 per
    // "12 sec"), consumes the aura, and adds `tickheal * tickcount` to
    // the effect damage (rides the `script_damage` channel). Missing aura after a
    // passing check logs and returns false.
    // if spell.script_name == "spell_druid_swiftmend" {
    //     return self.druid_swiftmend_on_effect_execute(
    //         caster, spell, victim, eff_index, script_damage,
    //     );
    /// `spell_druid_swiftmend`.
    /// `target` is the raw `SpellTargets` unit target (may be absent).
    fn druid_swiftmend_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        target: CastTarget,
    ) -> Option<u8> {
        let _ = caster;
        let CastTarget::Unit(victim) = target else {
            return Some(mangos_spells::defines::cast_result::FAILED_TARGET_AURASTATE);
        };
        // A periodic-heal effect on a druid-family aura (mask 0x50) whose
        // affect mask covers Rejuvenation (bit 4, 0x10) / Regrowth (bit 6,
        // 0x40);.
        if self.unit_has_family_heal(victim) {
            None
        } else {
            Some(mangos_spells::defines::cast_result::FAILED_TARGET_AURASTATE)
        }
    }

    /// Borrow-safe two-phase scan: collect candidate holder spell ids under a
    /// short shared borrow, then resolve family data from the stores.
    fn unit_has_family_heal(&self, victim: ObjectGuid) -> bool {
        let mut periodic_heal_holders: [u32; 48] = [0; 48];
        let mut count: usize = 0;
        if let Some(unit) = self.unit_base(victim) {
            for holder in &unit.auras {
                if holder
                    .effects
                    .iter()
                    .flatten()
                    .any(|e| e.aura_type == mangos_spells::defines::aura::PERIODIC_HEAL)
                    && count < periodic_heal_holders.len()
                {
                    periodic_heal_holders[count] = holder.spell_id;
                    count += 1;
                }
            }
        }
        periodic_heal_holders[..count].iter().any(|id| {
            self.stores.spells.get(*id).is_some_and(|entry| {
                entry.spell_family_name == 7 // SPELLFAMILY_DRUID
                    && (entry.spell_family_flags & 0x50) != 0
            })
        })
    }

    // ===== spell_heavy_armor_kit spells: 2833

    /// `spell_heavy_armor_kit`: target
    /// item must be at least item level 15.
    /// (`spell_item.cpp:19-31`: the spell's item target's
    /// proto `ItemLevel < 15` fails `SPELL_FAILED_LOWLEVEL`
    /// (43).) The item target rides `CastTarget::Item`
    /// (F2/D47: parsed from `TARGET_FLAG_ITEM` /
    /// `TARGET_FLAG_TRADE_ITEM`, resolved against the
    /// caster's live inventory + the item-proto store).
    /// A non-item target or an unresolvable item fails
    /// closed (`FAILED_BAD_TARGETS`): the oracle
    /// dereferences the target blindly, which only a real
    /// item target on the wire can satisfy.
    fn heavy_armor_kit_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        target: CastTarget,
    ) -> Option<u8> {
        use mangos_spells::defines::cast_result;
        let CastTarget::Item(item_guid) = target else {
            return Some(cast_result::FAILED_BAD_TARGETS);
        };
        let Some(player) = self.player(caster) else {
            return Some(cast_result::FAILED_BAD_TARGETS);
        };
        let Some(row) = player
            .deferred
            .inventory
            .iter()
            .find(|row| row.item.item_guid == item_guid.counter())
        else {
            return Some(cast_result::FAILED_BAD_TARGETS);
        };
        let Some(proto) = self.stores.item_prototypes.get(row.item.item_id) else {
            return Some(cast_result::FAILED_BAD_TARGETS);
        };
        if proto.item_level < 15 {
            return Some(cast_result::FAILED_LOWLEVEL);
        }
        None
    }

    // ===== spell_deviate_fish spells: 8063
    // (insert before the final `else` in `spell_script_on_effect_execute`)

    // ===== spell_reindeer_transformation spells: 25860

    /// `spell_reindeer_transformation`
    /// Fresh/Preserved Holly): requires the caster to be mounted.
    fn reindeer_transformation_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        target: CastTarget,
    ) -> Option<u8> {
        let _ = target;
        // Fails when `!m_casterUnit || !HasAuraType(SPELL_AURA_MOUNTED)`.
        // `defines::aura::MOUNTED` name to be verified against
        // `mangos-spells/src/defines.rs` at integration time.
        let mounted = self.unit_base(caster).is_some_and(|u| {
            u.auras.iter().any(|h| {
                h.effects
                    .iter()
                    .flatten()
                    .any(|e| e.aura_type == mangos_spells::defines::aura::MOUNTED)
            })
        });
        if !mounted {
            return Some(83); // SPELL_FAILED_ONLY_MOUNTED
        }
        None
    }

    // ===== spell_bag_of_gold spells: 25720 (quest 8606 Decoy!)

    // ===== spell_bag_of_gold spells: 25720 (quest 8606 Decoy!)

    /// `spell_bag_of_gold`: the (affective)
    /// caster must wear Narain's Turban (aura 25688).
    fn bag_of_gold_on_check_cast(&mut self, caster: ObjectGuid, target: CastTarget) -> Option<u8> {
        let _ = target;
        // Checks the affective caster (charm owner) as a player; the lane
        // has no charm-owner or player/creature split, so the caster is checked.
        let has_turban = self
            .unit_base(caster)
            .is_some_and(|u| u.auras.iter().any(|h| h.spell_id == 25688));
        if !has_turban {
            return Some(mangos_spells::defines::cast_result::FAILED_TARGET_AURASTATE);
        }
        None
    }

    // ===== spell_kodo_kombobulator spells: 18153

    /// `spell_kodo_kombobulator`: refuses
    /// while the quest-credit aura (18172) is still present.
    fn kodo_kombobulator_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        target: CastTarget,
    ) -> Option<u8> {
        let _ = target;
        // Only fails when a caster unit exists AND carries the credit aura;
        // a missing unit passes (the `&&` short-circuits), matched by `is_some_and`.
        let has_credit = self.unit_base(caster).is_some_and(|u| {
            u.auras.iter().any(|h| h.spell_id == 18172) // SPELL_KODO_KOMBOBULATOR_QEUST_CREDIT
        });
        if has_credit {
            return Some(40); // SPELL_FAILED_ITEM_NOT_READY
        }
        None
    }

    // ===== spell_melodius_rapture spells: 21050 (Rat Catcher's Flute)

    // ===== spell_melodius_rapture spells: 21050 (Rat Catcher's Flute)

    /// `spell_melodius_rapture`: the unit
    /// target must be a Deeprun Rat (entry 13016).
    fn melodius_rapture_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        target: CastTarget,
    ) -> Option<u8> {
        let _ = caster;
        // Fails with `SPELL_FAILED_BAD_TARGETS` when
        // there is no unit target at all or its
        // entry is not the Deeprun Rat.
        let Some(victim) = Self::script_unit_target(target) else {
            return Some(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS);
        };
        // `NPC_DEEPRUN_RAT`; players carry entry 0.
        let entry = if victim.is_player() {
            0
        } else {
            self.creatures.get(&victim).map_or(0, |c| c.info.entry)
        };
        if entry != 13016 {
            return Some(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS);
        }
        None
    }

    // ===== spell_purify_and_place_food spells: 16072 (Filled Cleansing Bowl)

    // ===== spell_purify_and_place_food spells: 16072 (Filled Cleansing Bowl)

    /// `spell_purify_and_place_food` (`spell_item.cpp:577-589`):
    /// quest The Blackwood Corrupted — refuse with `NOT_READY`
    /// while scripted map-event 3938 already runs (the S12
    /// trigger-store read of the S10b map-event store).
    fn purify_and_place_food_on_check_cast(
        &self,
        caster: ObjectGuid,
        target: CastTarget,
    ) -> Option<u8> {
        const MAP_EVENT_BLACKWOOD_CORRUPTED: u32 = 3_938;
        let _ = (caster, target);
        // `spell->m_caster->GetMap()->GetScriptedMapEvent(3938)`; the
        // oracle checks the spell id at the call site, which the
        // script-name dispatch above already guarantees (16072).
        self.scripted_event_active(MAP_EVENT_BLACKWOOD_CORRUPTED)
            .then_some(mangos_spells::defines::cast_result::FAILED_NOT_READY)
    }

    // ===== spell_summon_black_qiraji_battle_tank spells: 26656

    // ===== spell_summon_black_qiraji_battle_tank spells: 26656

    /// `spell_summon_black_qiraji_battle_tank` (Black Qiraji Resonating
    /// Crystal): mount-only rules, dismounting first.
    // UNMODELED body (S19f; JEF-290: mounted/water/transport/map/area/form
    // gates need the lane APIs named below; supported behavior is pass
    // (returns `None`) — mount rules unenforced until the host wiring lands).
    #[allow(clippy::unused_self)]
    fn summon_black_qiraji_battle_tank_on_check_cast(
        &mut self,
        caster: ObjectGuid,
        target: CastTarget,
    ) -> Option<u8> {
        let _ = (caster, target);
        // S19g follow-up JEF-290: mounted/water/transport/map/area/form lane
        // APIs — the whole body keys off state with no lane API (see above);
        // `IsMounted` (true branch also calls `RemoveSpellsCausingAura(MOUNTED)`
        // then returns `SPELL_FAILED_DONT_REPORT` (23)); `IsInWater` (+
        // `IsPlayer`/`IsInHighLiquid`) -> `SPELL_FAILED_ONLY_ABOVEWATER` (80);
        // `GetTransport` -> `SPELL_FAILED_NO_MOUNTS_ALLOWED`;
        // `GetMapId != MAP_AHN_QIRAJ_TEMPLE && !IsMountAllowed &&
        // !IsTriggered` -> `SPELL_FAILED_NO_MOUNTS_ALLOWED`;
        // `GetAreaId == 35` -> `SPELL_FAILED_NO_MOUNTS_ALLOWED`;
        // `IsInDisallowedMountForm` -> `SPELL_FAILED_NOT_SHAPESHIFT` (61).
        // Only the mount-presence half is lane-readable (aura-type scan, as in
        // `reindeer_transformation_on_check_cast`), but the dismount side effect
        // has no lane API, so even that is left to the host wiring.
        None
    }
}
