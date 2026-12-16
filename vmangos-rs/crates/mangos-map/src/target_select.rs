//! Target/hostility/accessibility/LOS-selection helper family (S4).
//!
//! One home for the map-scan selection primitives the scripted
//! content (`cai_*`) calls through, ported from the C++ oracle
//! (cited per helper). Threat-list selection already lives on
//! `Map` (`select_attacking_target`, `select_random_hostile` in
//! `ai.rs`); the helpers here cover everything those do not:
//! faction-template hostility, targetability, accessibility,
//! the base and custom proximity pulls, and the map-scan
//! nearest/random/farthest selectors.
//!
//! Recorded subset deviations (all arms below are explicit, not
//! open markers):
//! - duel/`PvP`/forced-rank arms of `IsValidAttackTarget` and
//!   the non-reputation arms of `GetReactionTo` are unmodeled,
//!   except the creature-vs-player reputation path which
//!   reuses `creature_hostile_to_player` (`vendor.rs`);
//!   player-vs-player hostility is template masks only.
//! - forced-reaction auras (`SPELL_AURA_FORCE_REACTION`) are
//!   unmodeled (same omission as `vendor.rs` records).
//! - stealth/invisibility detection (`CanBeDetected`,
//!   `IsVisibleForOrDetect`) is unmodeled: every alive unit
//!   reads as detectable/visible.
//! - guard summoning (`CanSummonGuards`) in the base pull is
//!   unmodeled: no guard manager exists; the pull only fires
//!   the attack arm.
//! - the water arm of `IsInAccessablePlaceFor` is unmodeled:
//!   `Map` has no swimmable/liquid query, so the target reads
//!   as on ground (`CanWalk || CanFly`).
//! - distances ignore bounding radii (`SizeFactor::None` in the
//!   oracle call sites is matched; call sites that pass
//!   `BoundingRadius` read slightly longer here).
//! - `PlayerAtMinimumRangeAway` keeps the oracle's last-match
//!   (visit order) shape over map iteration order.
//! - threat-list order for the victim-range trio is
//!   threat-descending (`threat_targets_sorted`), not the
//!   oracle's raw insertion order; nearest/farthest agree
//!   regardless, first-in-range may differ.
//! - `UNIT_STATE_PENDING_STUNNED` has no Rust counterpart and
//!   is not checked in the initiate arm.
//! - temporary pacification (`SetTempPacified`) rides
//!   `CreatureAi::pacified_until_ms`, checked in
//!   `creature_attack_ready` (S16).

use mangos_entities::creature::SpawnRng;
use mangos_entities::unit::{UNIT_STATE_FEIGN_DEATH, UNIT_STATE_STUNNED};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::aura as aura_type;

use crate::map::Map;
use crate::visibility;

/// `UNIT_FLAG_SPAWNING` (`UnitDefines.h:542`).
const UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
/// `UNIT_FLAG_NOT_ATTACKABLE_1` (`UnitDefines.h:548`).
const UNIT_FLAG_NOT_ATTACKABLE_1: u32 = 0x0000_0080;
/// `UNIT_FLAG_IMMUNE_TO_PLAYER` (`UnitDefines.h:549`).
const UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x0000_0100;
/// `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
/// `UNIT_FLAG_NON_ATTACKABLE_2` (`UnitDefines.h:555`).
const UNIT_FLAG_NON_ATTACKABLE_2: u32 = 0x0001_0000;
/// `UNIT_FLAG_TAXI_FLIGHT` (`UnitDefines.h:559`).
const UNIT_FLAG_TAXI_FLIGHT: u32 = 0x0010_0000;
/// `UNIT_FLAG_NOT_SELECTABLE` (`UnitDefines.h:562`).
const UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
/// `REACT_AGGRESSIVE` (matches `pets.rs:55`).
const REACT_AGGRESSIVE: u8 = 2;
/// `MAX_VISIBILITY_DISTANCE` (`ObjectDefines.h:29` via
/// `SIZE_OF_GRIDS`, `GridDefines.h:40`).
const MAX_VISIBILITY_DISTANCE: f32 = 533.3333;
/// `INHABIT_GROUND` (bit 0 of `INHABIT_ANYWHERE = 7`).
const INHABIT_GROUND: u32 = 1;
/// `INHABIT_WATER` (bit 1).
const INHABIT_WATER: u32 = 2;
/// `INHABIT_AIR` (bit 2).
const INHABIT_AIR: u32 = 4;
/// `PLAYER_FLAGS_CONTESTED_PVP` (same value as
/// `vendor.rs`, the contested-guard arm).
const PLAYER_FLAGS_CONTESTED_PVP: u32 = 0x0000_0100;

impl Map {
    /// Faction-template id carried by a unit (0 when unknown).
    fn unit_template_id(&self, guid: ObjectGuid) -> u32 {
        self.unit_base(guid)
            .map_or(0, mangos_entities::unit::UnitBase::faction_template)
    }

    /// Owner in the charm/pet chain, if the unit is a pet.
    fn unit_owner(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        self.is_pet(guid).then(|| self.pet_owner(guid)).flatten()
    }

    /// Whether the unit counts as player-controlled
    /// (`IsCharmerOrOwnerPlayerOrPlayerItself`): players,
    /// and pets/charms owned by players. The charm arm rides
    /// the pet map (charmed units persist there); mind-control
    /// auras with no pet-map entry read uncontrolled.
    pub(crate) fn attacker_is_player_controlled(&self, attacker: ObjectGuid) -> bool {
        if attacker.is_player() {
            return true;
        }
        self.unit_owner(attacker)
            .is_some_and(mangos_guid::ObjectGuid::is_player)
    }

    /// `Unit::IsHostileTo` (`Unit.cpp:4628`,
    /// `GetReactionTo <= REP_HOSTILE`): same-owner pairs are
    /// never hostile; creature-vs-player reuses the
    /// reputation-aware check; player-vs-creature uses the
    /// player-view reputation arm (at-war hostile, rep
    /// factions friendly otherwise) else the player template
    /// one way; everything else compares the source template
    /// against the target template one way. Forced
    /// reactions, duels, groups, and `PvP` flags are unmodeled
    /// (module docs).
    pub(crate) fn unit_hostile_to(&self, source: ObjectGuid, target: ObjectGuid) -> bool {
        if source == target {
            return false;
        }
        if self.unit_owner(source).is_some_and(|o| o == target) {
            return false;
        }
        if self.unit_owner(target).is_some_and(|o| o == source) {
            return false;
        }
        if let (Some(a), Some(b)) = (self.unit_owner(source), self.unit_owner(target))
            && a == b
        {
            return false;
        }
        if source.is_creature() && target.is_player() {
            return self.creature_hostile_to_player(source, target);
        }
        if source.is_player() && target.is_creature() {
            return self.player_view_hostile_to_creature(source, target);
        }
        let (Some(a), Some(b)) = (
            self.stores.factions.template(self.unit_template_id(source)),
            self.stores.factions.template(self.unit_template_id(target)),
        ) else {
            return false;
        };
        a.is_hostile_to(&b)
    }

    /// Player-view hostility toward a creature
    /// (`WorldObject::GetReactionTo`, `Object.cpp:3505`):
    /// contested guards stay hostile under contested `PvP`;
    /// reputation factions are hostile only at war (and
    /// friendly otherwise — see `unit_friendly_to`); plain
    /// templates compare one way.
    fn player_view_hostile_to_creature(&self, player: ObjectGuid, creature: ObjectGuid) -> bool {
        let Some(entry) = self.creatures.get(&creature) else {
            return false;
        };
        let Some(pentry) = self.players.get(&player) else {
            return false;
        };
        let Some(mtpl) = self.stores.factions.template(entry.unit.faction_template()) else {
            return false;
        };
        if mtpl.is_contested_guard_faction()
            && pentry
                .player
                .unit
                .world
                .object
                .values()
                .has_flag(offsets::PLAYER_FLAGS, PLAYER_FLAGS_CONTESTED_PVP)
        {
            return true;
        }
        if self
            .stores
            .factions
            .get(mtpl.faction)
            .is_some_and(|f| f.reputation_index >= 0)
        {
            return self.reputation_at_war(&pentry.player, mtpl.faction);
        }
        self.stores
            .factions
            .template(self.unit_template_id(player))
            .is_some_and(|ptpl| ptpl.is_hostile_to(&mtpl))
    }

    /// `Unit::IsFriendlyTo` (`Unit.cpp:4630`): same unit and
    /// shared-owner pairs are friendly; a player querier
    /// reads reputation factions friendly unless at war
    /// (`Object.cpp:3505`); otherwise either template
    /// direction grants friendship.
    pub(crate) fn unit_friendly_to(&self, a: ObjectGuid, b: ObjectGuid) -> bool {
        if a == b {
            return true;
        }
        if self.unit_owner(a).is_some_and(|o| o == b) {
            return true;
        }
        if self.unit_owner(b).is_some_and(|o| o == a) {
            return true;
        }
        if let (Some(x), Some(y)) = (self.unit_owner(a), self.unit_owner(b))
            && x == y
        {
            return true;
        }
        if a.is_player()
            && b.is_creature()
            && let Some(entry) = self.creatures.get(&b)
            && let Some(mtpl) = self.stores.factions.template(entry.unit.faction_template())
            && self
                .stores
                .factions
                .get(mtpl.faction)
                .is_some_and(|f| f.reputation_index >= 0)
            && let Some(pentry) = self.players.get(&a)
        {
            return !self.reputation_at_war(&pentry.player, mtpl.faction);
        }
        let (Some(ta), Some(tb)) = (
            self.stores.factions.template(self.unit_template_id(a)),
            self.stores.factions.template(self.unit_template_id(b)),
        ) else {
            return false;
        };
        ta.is_friendly_to(&tb) || tb.is_friendly_to(&ta)
    }

    /// Whether the unit carries an aura with the given aura
    /// type (`HasAuraType`, e.g. the stoneform LOS gate,
    /// `instance_naxxramas.cpp:1540`, and the C'Thun CC
    /// gate, `boss_cthun.cpp:432`).
    pub(crate) fn unit_has_aura_type(&self, guid: ObjectGuid, aura: u32) -> bool {
        self.aura_holders(guid)
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .any(|e| e.aura_type == aura)
    }

    /// Casters of the unit's taunt auras, newest holder
    /// first (the C'Thun taunt head iterates
    /// `GetAurasByType(SPELL_AURA_MOD_TAUNT)` in reverse,
    /// `boss_cthun.cpp:398`). `SPELL_AURA_MOD_TAUNT` is 11.
    pub(crate) fn taunt_aura_casters(&self, guid: ObjectGuid) -> Vec<ObjectGuid> {
        const MOD_TAUNT: u32 = 11;
        self.aura_holders(guid)
            .iter()
            .rev()
            .filter(|h| h.effects.iter().flatten().any(|e| e.aura_type == MOD_TAUNT))
            .map(|h| h.caster)
            .collect()
    }

    /// Taunt-first selection head (`Unit::SelectHostileTarget`,
    /// `Unit.cpp:7666` over `GetTauntTarget`, `:7632-45`): the newest
    /// taunt-aura caster first; the first targetable one wins. The
    /// filter is `unit_targetable_by` (the C'Thun precedent,
    /// `boss_cthun.cpp:406`), NOT `IsValidAttackTarget` (deliberate:
    /// sidesteps the EXC-THR-12 reaction/faction/`PvP` arms — the
    /// delta between `Object.cpp:3570` and `Unit.cpp:6275`); the alive
    /// arm doubles as the dead-taunter skip (a live taunter preempts
    /// the dead-front abort by consult order, dead taunters never
    /// win). No table gate (the oracle consults holders regardless of
    /// threat-table presence); GM taunters skip via the existing GM
    /// screen (`player_is_game_master`).
    pub(crate) fn select_taunt_target(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        self.taunt_aura_casters(guid)
            .into_iter()
            .find(|caster| self.unit_targetable_by(*caster, guid))
    }

    /// Power type id carried by the unit (`GetPowerType`;
    /// `POWER_MANA` is 0). Powers the Heigan mana-user scan
    /// (`boss_heigan.cpp:393`).
    pub(crate) fn unit_power_type(&self, guid: ObjectGuid) -> u8 {
        self.unit_base(guid)
            .map_or(7, mangos_entities::unit::UnitBase::power_type)
    }

    /// Faction template id carried by a unit (0 when
    /// unknown). Powers identity comparisons such as the
    /// necrotic-shard chip-damage gate
    /// (`scourge_invasion.cpp:614`).
    pub(crate) fn unit_faction_template_id(&self, guid: ObjectGuid) -> u32 {
        self.unit_template_id(guid)
    }

    /// Whether the unit currently feigns death: the unit state
    /// or a `SPELL_AURA_FEIGN_DEATH` aura (oracle checks the
    /// aura type in the custom pulls, e.g.
    /// `boss_anubrekhan.cpp:322`, and the unit state in
    /// `IsTargetableBy`, `Unit.cpp:6318`).
    pub(crate) fn unit_feigning_death(&self, guid: ObjectGuid) -> bool {
        if self
            .unit_base(guid)
            .is_some_and(|u| u.has_unit_state(UNIT_STATE_FEIGN_DEATH))
        {
            return true;
        }
        self.aura_holders(guid)
            .iter()
            .flat_map(|h| h.effects.iter().flatten())
            .any(|e| e.aura_type == aura_type::FEIGN_DEATH)
    }

    /// Reduced `Unit::IsTargetableBy` (`Unit.cpp:6275`):
    /// untargetable flags, alive, player-GM screen, the
    /// attacker-kind immunity arms, and feign death against
    /// non-player attackers. Detection, cinematic, and taxi
    /// arms are unmodeled (module docs).
    pub(crate) fn unit_targetable_by(&self, target: ObjectGuid, attacker: ObjectGuid) -> bool {
        const MASK: u32 = UNIT_FLAG_SPAWNING
            | UNIT_FLAG_TAXI_FLIGHT
            | UNIT_FLAG_NOT_ATTACKABLE_1
            | UNIT_FLAG_NOT_SELECTABLE;
        let flags = self.unit_value_u32(target, offsets::UNIT_FIELD_FLAGS);
        if flags & UNIT_FLAG_NON_ATTACKABLE_2 != 0 {
            return false;
        }
        if !self.unit_is_alive(target) {
            return false;
        }
        if flags & MASK != 0 {
            return false;
        }
        if target.is_player() && self.player_is_game_master(target) {
            return false;
        }
        if self.attacker_is_player_controlled(attacker) {
            if flags & UNIT_FLAG_IMMUNE_TO_PLAYER != 0 {
                return false;
            }
        } else {
            if flags & UNIT_FLAG_IMMUNE_TO_NPC != 0 {
                return false;
            }
            if self.unit_feigning_death(target) {
                return false;
            }
        }
        true
    }

    /// Reduced `WorldObject::IsValidAttackTarget`
    /// (`Object.cpp:3570`): not self, targetable, then the
    /// reaction arms — `CvC` (neither side player-controlled,
    /// pets included) needs hostility either way
    /// (`Object.cpp:3588`); with a player-controlled side,
    /// friendship either way bars, hostility either way
    /// admits, and neutral-neutral admits only at war or
    /// with no reputation state for the creature side's
    /// faction (`Object.cpp:3599`). Same-map, duel, `PvP`
    /// and forced-rank arms are unmodeled (module docs).
    pub(crate) fn unit_valid_attack_target(
        &self,
        attacker: ObjectGuid,
        target: ObjectGuid,
    ) -> bool {
        if attacker == target {
            return false;
        }
        if !self.unit_is_alive(attacker) {
            return false;
        }
        if !self.unit_targetable_by(target, attacker) {
            return false;
        }
        let attacker_pc = self.attacker_is_player_controlled(attacker);
        let target_pc = self.attacker_is_player_controlled(target);
        // CvC: hostile either way.
        if !attacker_pc && !target_pc {
            return self.unit_hostile_to(attacker, target)
                || self.unit_hostile_to(target, attacker);
        }
        // Friendship either way bars.
        if self.unit_friendly_to(attacker, target) || self.unit_friendly_to(target, attacker) {
            return false;
        }
        // Hostility either way admits.
        if self.unit_hostile_to(attacker, target) || self.unit_hostile_to(target, attacker) {
            return true;
        }
        // Neutral-neutral: split the (player, creature)
        // pair; valid at war, or with no reputation state
        // for the creature side's faction (the oracle falls
        // through to the `PvP` checks, which admit CvP/PvC).
        let (player_guid, creature) = if attacker.is_creature() && !target.is_creature() {
            let pg = if target.is_player() {
                Some(target)
            } else {
                self.unit_owner(target).filter(|o| o.is_player())
            };
            (pg, attacker)
        } else if target.is_creature() && !attacker.is_creature() {
            let pg = if attacker.is_player() {
                Some(attacker)
            } else {
                self.unit_owner(attacker).filter(|o| o.is_player())
            };
            (pg, target)
        } else {
            // Both sides players (or pet-pet): duel/`PvP`
            // gates unmodeled.
            (None, attacker)
        };
        let (Some(pguid), Some(faction)) = (
            player_guid,
            self.stores
                .factions
                .template(self.unit_template_id(creature))
                .map(|t| t.faction),
        ) else {
            // No reputation state can exist without both a
            // player and a faction id.
            return player_guid.is_some();
        };
        let has_rep_state = self
            .stores
            .factions
            .get(faction)
            .is_some_and(|e| e.reputation_index >= 0);
        if !has_rep_state {
            return true;
        }
        self.players
            .get(&pguid)
            .is_some_and(|e| self.reputation_at_war(&e.player, faction))
    }

    /// Reduced `Unit::IsInAccessablePlaceFor`
    /// (`Unit.cpp:3051`): walkers and flyers reach a ground
    /// target; swimmers-only do not. The water arm is
    /// unmodeled (module docs).
    pub(crate) fn unit_in_accessible_place_for(
        &self,
        creature: ObjectGuid,
        target: ObjectGuid,
    ) -> bool {
        if self.unit_position(target).is_none() {
            return false;
        }
        let Some(entry) = self.creatures.get(&creature) else {
            return false;
        };
        let inhabit = entry.info.inhabit_type;
        Self::inhabit_can_walk(inhabit) || Self::inhabit_can_fly(inhabit)
    }

    /// Reduced `Creature::CanInitiateAttack`
    /// (`Creature.cpp:2517`): alive, reacting, aggressive,
    /// templated hostile-to-something, and not
    /// temporarily pacified (S16; pending-stun stays
    /// unmodeled, module docs).
    pub(crate) fn creature_attack_ready(&self, creature: ObjectGuid) -> bool {
        let Some(entry) = self.creatures.get(&creature) else {
            return false;
        };
        if !entry.unit.is_alive() {
            return false;
        }
        if entry
            .unit
            .has_unit_state(UNIT_STATE_STUNNED | UNIT_STATE_FEIGN_DEATH)
        {
            return false;
        }
        // Temporary pacify (`Creature::CanInitiateAttack`
        // pacify arm, `Creature.cpp:2534`; S16).
        if self.is_temp_pacified(creature) {
            return false;
        }
        let flags = self.unit_value_u32(creature, offsets::UNIT_FIELD_FLAGS);
        if flags & (UNIT_FLAG_SPAWNING | UNIT_FLAG_NOT_SELECTABLE) != 0 {
            return false;
        }
        if self.react_state_of(creature) != REACT_AGGRESSIVE {
            return false;
        }
        self.stores
            .factions
            .template(entry.unit.faction_template())
            .is_some_and(|t| !t.is_neutral_to_all())
    }

    /// Reduced `BasicAI::MoveInLineOfSight` (`BasicAI.cpp:44`):
    /// the proximity gate (no victim, victim re-entry, or
    /// already in combat standing in for the dungeon/no-leash
    /// arms), the initiate arm, the flyer Z check, attack
    /// distance, then targetable/hostile/LOS/accessible, ending
    /// in `enter_combat`. Guard summoning is unmodeled.
    /// Returns whether the pull fired.
    /// Staged S4 family API: no in-slice content caller yet;
    /// kept for the S16 encounter-tail slice
    /// (exercised by `target_select_tests`).
    #[allow(dead_code)]
    pub(crate) fn base_mlos_pull(&mut self, creature: ObjectGuid, who: ObjectGuid) -> bool {
        let victim = self.unit_victim(creature);
        if victim.is_some_and(|v| v != who) && !self.ai_in_combat(creature) {
            return false;
        }
        if victim.is_some_and(|v| v == who) {
            return false;
        }
        if !self.creature_attack_ready(creature) {
            return false;
        }
        let (Some(cp), Some(tp)) = (self.unit_position(creature), self.unit_position(who)) else {
            return false;
        };
        let Some(entry) = self.creatures.get(&creature) else {
            return false;
        };
        if entry.info.inhabit_type & INHABIT_AIR == 0 && (cp.z - tp.z).abs() > 3.0 {
            return false;
        }
        let max_dist = self.attack_distance(creature, who);
        if visibility::dist3d(cp, tp) > max_dist {
            return false;
        }
        if !self.unit_targetable_by(who, creature) {
            return false;
        }
        if !self.unit_hostile_to(creature, who) {
            return false;
        }
        if !self.object_los_clear(creature, who) {
            return false;
        }
        if !self.unit_in_accessible_place_for(creature, who) {
            return false;
        }
        self.enter_combat(creature, who);
        true
    }

    /// Hand-written override pull (player type, out of
    /// combat, 3D range, optional LOS, feign-death exempt,
    /// then `attack_start`, which routes through
    /// `enter_combat` for the dungeon threat-add path).
    /// The LOS-free shape is Anub'Rekhan, Gluth, Skeram,
    /// and Fankriss (`boss_anubrekhan.cpp:322`,
    /// `boss_gluth.cpp:112`, `boss_skeram.cpp:125`,
    /// `boss_fankriss.cpp:257`); the LOS shape is the bug
    /// trio, Sartura, the sentinel, and the vekniss
    /// guardian (`boss_bug_trio.cpp:82`,
    /// `boss_sartura.cpp:95`,
    /// `mob_anubisath_sentinel.cpp:115`). The full-gate
    /// variants (horsemen scan + MLOS, Loatheb maggot,
    /// eye-stalk, Maexxna, Razuvious, Heigan, infantry,
    /// Saurfang) live in `custom_gated_pull`. Returns
    /// whether the pull fired.
    pub(crate) fn custom_aggro_pull(
        &mut self,
        creature: ObjectGuid,
        who: ObjectGuid,
        radius: f32,
        need_los: bool,
    ) -> bool {
        if !who.is_player() {
            return false;
        }
        if self.ai_in_combat(creature) {
            return false;
        }
        let (Some(cp), Some(tp)) = (self.unit_position(creature), self.unit_position(who)) else {
            return false;
        };
        if visibility::dist3d(cp, tp) > radius {
            return false;
        }
        if need_los && !self.object_los_clear(creature, who) {
            return false;
        }
        if self.unit_feigning_death(who) {
            return false;
        }
        self.attack_start(creature, who);
        true
    }

    /// Full-gate hand-written pull shared by the dungeon
    /// bosses (`boss_razuvious.cpp:136`,
    /// `boss_maexxna.cpp:190`, `boss_loatheb.cpp:76/149`,
    /// `boss_four_horsemen.cpp:183`, `boss_heigan.cpp:155`,
    /// and the same shape for the plain infantry,
    /// `world_event_wareffort.cpp:860`): initiate,
    /// targetable, hostile, accessible, and LOS gates, then
    /// `attack_start` without a victim or the dungeon
    /// threat-add arm (`SetInCombatWith` + `AddThreat`,
    /// e.g. `boss_razuvious.cpp:145-152`) when the map is
    /// instanced. `SetNoCallAssistance` has no Rust state
    /// and is skipped. `radius` caps the pull distance
    /// (3D); `None` skips the radius arm (Heigan).
    /// Returns whether the pull fired.
    pub(crate) fn custom_gated_pull(
        &mut self,
        creature: ObjectGuid,
        who: ObjectGuid,
        radius: Option<f32>,
    ) -> bool {
        if let Some(r) = radius {
            let (Some(cp), Some(tp)) = (self.unit_position(creature), self.unit_position(who))
            else {
                return false;
            };
            if visibility::dist3d(cp, tp) > r {
                return false;
            }
        }
        if !self.creature_attack_ready(creature) {
            return false;
        }
        if !self.unit_targetable_by(who, creature) {
            return false;
        }
        if !self.unit_hostile_to(creature, who) {
            return false;
        }
        if !self.unit_in_accessible_place_for(creature, who) {
            return false;
        }
        if !self.object_los_clear(creature, who) {
            return false;
        }
        if self.unit_victim(creature).is_none() {
            self.attack_start(creature, who);
        } else if self.instance_id != 0 {
            self.set_in_combat_flag(who, true);
            self.add_threat(creature, who, 0.0);
        } else {
            return false;
        }
        true
    }

    /// All map units (players first, then creatures) for the
    /// map-scan selectors below, in a stable order.
    fn scan_units(&self) -> Vec<ObjectGuid> {
        let mut out: Vec<ObjectGuid> = self.players.keys().copied().collect();
        out.sort_by_key(|g| g.raw());
        let mut creatures: Vec<ObjectGuid> = self.creatures.keys().copied().collect();
        creatures.sort_by_key(|g| g.raw());
        out.extend(creatures);
        out
    }

    /// `Unit::SelectNearestTarget` (`Unit.cpp:10965`):
    /// nearest hostile unit in range passing the
    /// valid-attack-target screen. Zero or over-max range
    /// clamps to `MAX_VISIBILITY_DISTANCE`.
    /// S4 family selector, wired by the S4b encounter conversions
    /// (exercised by `target_select_tests`).
    pub(crate) fn select_nearest_target(
        &self,
        searcher: ObjectGuid,
        dist: f32,
    ) -> Option<ObjectGuid> {
        let max = if dist == 0.0 || dist > MAX_VISIBILITY_DISTANCE {
            MAX_VISIBILITY_DISTANCE
        } else {
            dist
        };
        let sp = self.unit_position(searcher)?;
        let mut best: Option<(ObjectGuid, f32)> = None;
        for u in self.scan_units() {
            if u == searcher || !self.unit_is_alive(u) {
                continue;
            }
            if !self.unit_hostile_to(searcher, u) {
                continue;
            }
            if !self.unit_valid_attack_target(searcher, u) {
                continue;
            }
            let Some(pp) = self.unit_position(u) else {
                continue;
            };
            let d = visibility::dist3d(sp, pp);
            if d > max {
                continue;
            }
            let better = best.is_none_or(|(_, bd)| d < bd);
            if better {
                best = Some((u, d));
            }
        }
        best.map(|(u, _)| u)
    }

    /// `Creature::SelectNearestHostileUnitInAggroRange`
    /// (`Creature.cpp:3743`): nearest unit inside the
    /// per-target attack distance that is targetable,
    /// hostile, and (non-civilian when asked); LOS applies
    /// when asked. Detection is unmodeled (all visible).
    /// Consumed by the S8 D20 evade re-acquire arms
    /// (exercised by `target_select_tests`).
    pub(crate) fn select_nearest_hostile_in_aggro_range(
        &mut self,
        creature: ObjectGuid,
        use_los: bool,
        ignore_civilians: bool,
    ) -> Option<ObjectGuid> {
        let cp = self.unit_position(creature)?;
        let mut best: Option<(ObjectGuid, f32)> = None;
        for u in self.scan_units() {
            if u == creature || !self.unit_is_alive(u) {
                continue;
            }
            if ignore_civilians
                && u.is_creature()
                && self.creatures.get(&u).is_some_and(|c| c.info.civilian)
            {
                continue;
            }
            if !self.unit_targetable_by(u, creature) {
                continue;
            }
            if !self.unit_hostile_to(creature, u) {
                continue;
            }
            let Some(pp) = self.unit_position(u) else {
                continue;
            };
            let limit = self.attack_distance(creature, u);
            let ceiling = best.map_or(limit, |(_, bd)| bd.min(limit));
            if visibility::dist3d(cp, pp) > ceiling {
                continue;
            }
            if use_los && !self.object_los_clear(creature, u) {
                continue;
            }
            best = Some((u, visibility::dist3d(cp, pp)));
        }
        best.map(|(u, _)| u)
    }

    /// `WorldObject::FindNearestHostilePlayer`
    /// (`Object.cpp:2987`): nearest hostile player in range
    /// passing the hostile + valid-target screens.
    /// Staged S4 family API: no in-slice content caller yet;
    /// kept for the S16 encounter-tail slice
    /// (exercised by `target_select_tests`).
    #[allow(dead_code)]
    pub(crate) fn find_nearest_hostile_player(
        &self,
        searcher: ObjectGuid,
        range: f32,
    ) -> Option<ObjectGuid> {
        let sp = self.unit_position(searcher)?;
        let mut players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        players.sort_by_key(|g| g.raw());
        let mut best: Option<(ObjectGuid, f32)> = None;
        for p in players {
            if !self.unit_is_alive(p) {
                continue;
            }
            if !self.unit_hostile_to(searcher, p) {
                continue;
            }
            if !self.unit_valid_attack_target(searcher, p) {
                continue;
            }
            let Some(pp) = self.unit_position(p) else {
                continue;
            };
            let d = visibility::dist3d(sp, pp);
            if d > range {
                continue;
            }
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((p, d));
            }
        }
        best.map(|(p, _)| p)
    }

    /// `ScriptedAI::GetPlayerAtMinimumRange`
    /// (`ScriptedAI.cpp:143`): a non-GM alive player at or
    /// beyond the minimum 2D range. The oracle's
    /// `PlayerSearcher` keeps the last match, so this keeps
    /// the last in iteration order too.
    /// S4 family selector, wired by the S4b encounter conversions
    /// (exercised by `target_select_tests`).
    pub(crate) fn player_at_minimum_range(
        &self,
        searcher: ObjectGuid,
        min_range: f32,
    ) -> Option<ObjectGuid> {
        let sp = self.unit_position(searcher)?;
        let mut players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        players.sort_by_key(|g| g.raw());
        let mut found = None;
        for p in players {
            if self.player_is_game_master(p) || !self.unit_is_alive(p) {
                continue;
            }
            let Some(pp) = self.unit_position(p) else {
                continue;
            };
            if visibility::dist2d(sp, pp) < min_range {
                continue;
            }
            found = Some(p);
        }
        found
    }

    /// `Creature::GetFarthestVictimInRange`
    /// (`Creature.cpp:3609`): farthest threat-list entry
    /// with `min < dist < max` (3D center distance).
    /// S4 family selector, wired by the S4b encounter conversions
    /// (exercised by `target_select_tests`).
    pub(crate) fn farthest_victim_in_range(
        &self,
        creature: ObjectGuid,
        min: f32,
        max: f32,
    ) -> Option<ObjectGuid> {
        let cp = self.unit_position(creature)?;
        let mut best: Option<(ObjectGuid, f32)> = None;
        for t in self.threat_targets_sorted(creature) {
            let Some(pp) = self.unit_position(t) else {
                continue;
            };
            let d = visibility::dist3d(cp, pp);
            if d > min && d < max && best.is_none_or(|(_, bd)| d > bd) {
                best = Some((t, d));
            }
        }
        best.map(|(t, _)| t)
    }

    /// `Creature::GetNearestVictimInRange`
    /// (`Creature.cpp:3584`): nearest threat-list entry
    /// with `min <= dist <= max`.
    pub(crate) fn nearest_victim_in_range(
        &self,
        creature: ObjectGuid,
        min: f32,
        max: f32,
    ) -> Option<ObjectGuid> {
        let cp = self.unit_position(creature)?;
        let mut best: Option<(ObjectGuid, f32)> = None;
        for t in self.threat_targets_sorted(creature) {
            let Some(pp) = self.unit_position(t) else {
                continue;
            };
            let d = visibility::dist3d(cp, pp);
            if d >= min && d <= max && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((t, d));
            }
        }
        best.map(|(t, _)| t)
    }

    /// `Creature::GetVictimInRange` (`Creature.cpp:3634`):
    /// first threat-list entry with `min <= dist <= max`.
    /// S4 family selector, wired by the S4b encounter conversions
    /// (exercised by `target_select_tests`).
    pub(crate) fn victim_in_range(
        &self,
        creature: ObjectGuid,
        min: f32,
        max: f32,
    ) -> Option<ObjectGuid> {
        let cp = self.unit_position(creature)?;
        for t in self.threat_targets_sorted(creature) {
            let Some(pp) = self.unit_position(t) else {
                continue;
            };
            let d = visibility::dist3d(cp, pp);
            if d >= min && d <= max {
                return Some(t);
            }
        }
        None
    }

    /// `Unit::SelectRandomUnfriendlyTarget`
    /// (`Unit.cpp:9555`): random alive unit in radius that
    /// is not friendly (one direction), LOS-clear, inside
    /// the front arc when asked (`HasInArc(PI/2)`,
    /// `Object.cpp:1803`), and optionally passing the
    /// valid-attack-target screen. The `PvP` arm is unmodeled.
    ///
    /// Named `screened` because the proc-roll helper of the
    /// same oracle name (`procs.rs`) is the unscreened
    /// variant (no LOS/valid-target/front arms) kept for
    /// proc behavior stability; S9 may unify the two.
    pub(crate) fn select_random_unfriendly_screened(
        &mut self,
        searcher: ObjectGuid,
        except: Option<ObjectGuid>,
        radius: f32,
        check_valid: bool,
        in_front: bool,
    ) -> Option<ObjectGuid> {
        let sp = self.unit_position(searcher)?;
        let mut pool = Vec::new();
        for u in self.scan_units() {
            if u == searcher || Some(u) == except {
                continue;
            }
            if !self.unit_is_alive(u) {
                continue;
            }
            let Some(pp) = self.unit_position(u) else {
                continue;
            };
            if visibility::dist3d(sp, pp) > radius {
                continue;
            }
            if self.unit_friendly_to(searcher, u) {
                continue;
            }
            if !self.object_los_clear(searcher, u) {
                continue;
            }
            if in_front && !self.has_in_arc(searcher, u, std::f32::consts::PI / 2.0) {
                continue;
            }
            if check_valid && !self.unit_valid_attack_target(searcher, u) {
                continue;
            }
            pool.push(u);
        }
        if pool.is_empty() {
            return None;
        }
        let hi = u32::try_from(pool.len() - 1).unwrap_or(0);
        let idx = self.rng.urand(0, hi) as usize;
        pool.get(idx).copied()
    }

    /// Whether the inhabit mask can fly (`CanFly`,
    /// `Creature.h:171`).
    fn inhabit_can_fly(inhabit: u32) -> bool {
        inhabit & INHABIT_AIR != 0
    }

    /// Whether the inhabit mask can walk (`CanWalk`,
    /// `Creature.h:169`).
    fn inhabit_can_walk(inhabit: u32) -> bool {
        inhabit & INHABIT_GROUND != 0
    }

    /// Whether the inhabit mask can swim (`CanSwim`,
    /// `Creature.h:170`).
    #[allow(dead_code)]
    fn inhabit_can_swim(inhabit: u32) -> bool {
        inhabit & INHABIT_WATER != 0
    }
}
