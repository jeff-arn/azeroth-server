//! Blackwing Lair creature scripts.
//!
//! Lane `cai_bwl`: per-script consts + state (13 `*Ai` structs) and the
//! `Map` bodies for the BWL creature scripts. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*`
//! arms) stays in the parent `content` module and routes here.
//!
//! Covers the Blackwing Lair boss scripts (census below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_bwl (consts + state) =====
#[allow(dead_code)] // used by dispatched hooks
pub(crate) const BWL_NOT_STARTED: u32 = 0;
#[allow(dead_code)] // used by dispatched hooks
const VAEL_SAY_LINE_1: i32 = 9886;
// Blackwing Lair creature AI: Broodlord, Chromaggus, Ebonroc, Firemaw,
// Flamegor, Nefarian, Razorgore, Vaelastrasz, Victor Nefarius.
// Shared conventions: content.rs CreatureScriptAi/for_script,
// HerodAi/ScarletTrainee patterns, script_combat_drive,
// do_cast_spell_if_can, instance_* accessors.
//
// Per script: {script_name, suggested CreatureScriptAi variant, state struct, hooks}
// - boss_broodlord        -> Broodlord          -> BroodlordAi          -> reset, aggro, just_died, just_reached_home(*), move_in_line_of_sight(*), spell_hit(*), update
// - boss_chromaggus -> Chromaggus -> ChromaggusAi -> reset, aggro, just_died, just_reached_home(*), movement_inform, update (SpellHitTarget body is empty)
// - boss_ebonroc          -> Ebonroc            -> EbonrocAi            -> reset, aggro, just_died, just_reached_home(*), spell_hit(*), update
// - boss_firemaw          -> Firemaw            -> FiremawAi            -> reset, aggro, just_died, just_reached_home(*), spell_hit(*), update
// - boss_flamegor         -> Flamegor           -> FlamegorAi           -> reset, aggro, just_died, just_reached_home(*), spell_hit(*), update
// - boss_nefarian         -> Nefarian           -> NefarianAi           -> reset, killed_unit, just_died, enter_evade, just_summoned, movement_inform, update
// - npc_corrupted_totem   -> CorruptedTotem     -> CorruptedTotemAi     -> reset, aggro, just_died, update
// - boss_razorgore        -> Razorgore          -> RazorgoreAi          -> reset, enter_combat(*), just_died, just_reached_home(*), spell_hit(*), attack_start(*), update
// - trigger_orb_of_command -> TriggerOrbOfCommand -> TriggerOrbAi       -> reset, update
// - boss_vaelastrasz      -> Vaelastrasz        -> VaelastraszAi        -> reset, killed_unit, aggro, just_died, just_reached_home(*), update (+ begin_speech helper, gossip-driven)
// - npc_death_talon_Captain -> DeathTalonCaptain -> DeathTalonCaptainAi -> reset, aggro, just_died, move_in_line_of_sight(*), update
// - npc_death_talon_Seether -> DeathTalonSeether -> DeathTalonSeetherAi -> reset, update
// - boss_victor_nefarius  -> VictorNefarius     -> VictorNefariusAi     -> reset, aggro, just_reached_home(*), just_summoned, summoned_creature_just_died(*), update
// (*) = implemented and dispatched (S19d); every starred hook routes via the
// parent `content` dispatcher arms.
//
// Reused from content.rs (NOT redefined): DONE, IN_PROGRESS, GO_STATE_ACTIVE,
//   BWL_TYPE_* (all 10), BWL_DATA_* guid/door consts, BWL_NPC_* (entries that
//   exist), BWL_FAIL, BWL_MOVE_PATHFINDING, BWL_UNIT_FLAG_SPAWNING,
//   BWL_UNIT_FLAG_IMMUNE_TO_NPC, BWL_UNIT_FLAG_NOT_SELECTABLE, BWL_EGGS_COUNT,
//   STAND_STATE_STAND, CastTarget, CastOptions, CastOutcome, Position, offsets,
//   script_combat_drive, do_cast_spell_if_can, do_script_text, summon_creature,
//   instance_set_data, instance_get_data, instance_get_data64, set_in_combat_with_zone,
//   attack_start, add_threat, modify_threat_percent_of, threat_on,
//   unit_victim, unit_is_alive, unit_position, object_position, object_get_field,
//   object_set_field, unit_set_byte, unit_base_mut, object_entry, bot_has_aura,
//   bot_casting_spell, apply_aura_by_id, cancel_aura, cast_spell,
//   set_walk, stop_moving, creature_move_point, creature_move_chase,
//   creature_move_home, can_reach_melee, handle_emote_command,
// teleport_unit_within_map, enter_evade_mode, ai_in_combat, blackwing_lair,
//   go_state.

// Shared EncounterState values with no BWL const in content.rs (BWL_FAIL
// precedent: shared BWL_ const, not per-script).
/// `EncounterState::SPECIAL` ; content.rs only defines
/// `IN_PROGRESS`/`DONE` (plus per-instance `*_SPECIAL`).
pub(crate) const BWL_SPECIAL: u32 = 4;
// ---- `boss_broodlord` ----
const BROODLORD_SAY_AGGRO: i32 = 9967;
const BROODLORD_SAY_LEASH: i32 = 9968;
/// `EnterEvadeIfOutOfCombatArea` file-local entries
///.
pub(crate) const COMBAT_AREA_NPC_BROODLORD: u32 = 12_017;
pub(crate) const COMBAT_AREA_NPC_VISCIDUS: u32 = 15_299;
pub(crate) const COMBAT_AREA_NPC_SYLVANAS: u32 = 10_181;
pub(crate) const COMBAT_AREA_NPC_VARIMATHRAS: u32 = 2425;
/// `CONTACT_DISTANCE`.
pub(crate) const CONTACT_DISTANCE: f32 = 0.5;
const BROODLORD_SPELL_CLEAVE: u32 = 15_284;
const BROODLORD_SPELL_KNOCK_AWAY: u32 = 18_670;
const BROODLORD_SPELL_BLAST_WAVE: u32 = 23_331;
// `SUPPORTED_CLIENT_BUILD > CLIENT_BUILD_1_7_1` arm (1.12 data); the 1.7 arm
// used 23847.
const BROODLORD_SPELL_MORTAL_STRIKE: u32 = 24_573;

/// `BroodlordAi` state (member order).
pub(crate) struct BroodlordAi {
    cleave_timer_ms: u32,
    blast_wave_timer_ms: u32,
    mortal_strike_timer_ms: u32,
    knock_away_timer_ms: u32,
    in_combat_timer_ms: u32,
    mobs_desactives: bool,
}

impl BroodlordAi {
    pub(super) fn new() -> Self {
        Self {
            cleave_timer_ms: 8000,
            blast_wave_timer_ms: 20_000,
            mortal_strike_timer_ms: 25_000,
            knock_away_timer_ms: 0, // rolled by `broodlord_reset` (needs RNG)
            in_combat_timer_ms: 2000,
            mobs_desactives: false,
        }
    }
}

// ---- `boss_chromaggus` ----
const CHROMAGGUS_EMOTE_FRENZY_KILL: i32 = 7797;
const CHROMAGGUS_EMOTE_SHIMMER: i32 = 9793;
const CHROMAGGUS_SPELL_FIRE_VULN: u32 = 22_277;
const CHROMAGGUS_SPELL_FROST_VULN: u32 = 22_278;
const CHROMAGGUS_SPELL_SHADOW_VULN: u32 = 22_279;
const CHROMAGGUS_SPELL_NATURE_VULN: u32 = 22_280;
const CHROMAGGUS_SPELL_ARCANE_VULN: u32 = 22_281;
// Also names this id `SPELL_BROOD_AFFLICTION_RED` ; same spell.
const CHROMAGGUS_SPELL_CHROMA_HEAL: u32 = 23_168;
/// `boss_chromaggus.cpp:36-40` breath table (`aPossibleBreaths`).
const CHROMAGGUS_SPELL_INCINERATE: u32 = 23_308;
/// `boss_chromaggus.cpp:36-40` breath table (`aPossibleBreaths`).
const CHROMAGGUS_SPELL_TIME_LAPSE: u32 = 23_310;
/// `boss_chromaggus.cpp:36-40` breath table (`aPossibleBreaths`).
const CHROMAGGUS_SPELL_CORROSIVE_ACID: u32 = 23_313;
/// `boss_chromaggus.cpp:36-40` breath table (`aPossibleBreaths`).
const CHROMAGGUS_SPELL_IGNITE_FLESH: u32 = 23_315;
/// `boss_chromaggus.cpp:36-40` breath table (`aPossibleBreaths`).
const CHROMAGGUS_SPELL_FROST_BURN: u32 = 23_187;
// Implemented (S19d, `boss_chromaggus.cpp:75-80`): `chromaggus_reset` rolls
// the pair from the instance `DATA_CHROM_BREATH` scalar via
// `bwl_chrom_breath()` and reads these consts.
const CHROMAGGUS_SPELL_BROODAF_BLUE: u32 = 23_153;
const CHROMAGGUS_SPELL_BROODAF_BLACK: u32 = 23_154;
const CHROMAGGUS_SPELL_BROODAF_RED: u32 = 23_155;
const CHROMAGGUS_SPELL_BROODAF_BRONZE: u32 = 23_170;
const CHROMAGGUS_SPELL_BROODAF_GREEN: u32 = 23_169;
const CHROMAGGUS_SPELL_CHROMATIC_MUT_1: u32 = 23_174;
const CHROMAGGUS_SPELL_CHROMATIC_MUT_ONE: u32 = 23_175;
const CHROMAGGUS_SPELL_CHROMATIC_MUT_TWO: u32 = 23_177;
const CHROMAGGUS_SPELL_FRENZY: u32 = 23_128;
const CHROMAGGUS_SPELL_ENRAGE: u32 = 28_747;
/// `ChromaggusAi` state (member order; the breath pair comes from
/// the ctor's instance read, see `chromaggus_reset`).
pub(crate) struct ChromaggusAi {
    moveto_lever_timer_ms: u32,
    pub(crate) breath_one_spell: u32,
    pub(crate) breath_two_spell: u32,
    current_vulnerability_spell: u32,
    shimmer_timer_ms: u32,
    breath_one_timer_ms: u32,
    breath_two_timer_ms: u32,
    affliction_timer_ms: u32,
    frenzy_timer_ms: u32,
    enraged: bool,
    engaged_once: bool,
    red_affliction_guids: Vec<ObjectGuid>,
    chromatic_guids: Vec<ObjectGuid>,
}

impl ChromaggusAi {
    pub(super) fn new() -> Self {
        Self {
            moveto_lever_timer_ms: 2000,
            breath_one_spell: 0, // ctor instance read (see reset)
            breath_two_spell: 0, // ctor instance read (see reset)
            current_vulnerability_spell: 0,
            shimmer_timer_ms: 0,
            breath_one_timer_ms: 30_000,
            breath_two_timer_ms: 60_000,
            affliction_timer_ms: 7500,
            frenzy_timer_ms: 15_000,
            enraged: false,
            engaged_once: false,
            red_affliction_guids: Vec::new(),
            chromatic_guids: Vec::new(),
        }
    }
}

// ---- `boss_nefarian` ----
const NEFARIAN_SAY_AGGRO: i32 = 9973;
const NEFARIAN_SAY_SHADOWFLAME: i32 = 9974;
const NEFARIAN_SAY_RAISE_SKELETONS: i32 = 9883;
const NEFARIAN_SAY_SLAY: i32 = 9972;
const NEFARIAN_SAY_DEATH: i32 = 9971;
const NEFARIAN_SAY_MAGE: i32 = 9850;
const NEFARIAN_SAY_WARRIOR: i32 = 9855;
const NEFARIAN_SAY_DRUID: i32 = 9851;
const NEFARIAN_SAY_PRIEST: i32 = 9848;
const NEFARIAN_SAY_PALADIN: i32 = 9853;
const NEFARIAN_SAY_SHAMAN: i32 = 9854;
const NEFARIAN_SAY_WARLOCK: i32 = 9852;
const NEFARIAN_SAY_HUNTER: i32 = 9849;
const NEFARIAN_SAY_ROGUE: i32 = 9856;
const NEFARIAN_SPELL_SHADOWFLAME_PASSIV: u32 = 22_992;
const NEFARIAN_SPELL_SHADOWFLAME: u32 = 22_539;
const NEFARIAN_SPELL_BELLOWING_ROAR: u32 = 22_686;
const NEFARIAN_SPELL_VEIL_OF_SHADOW: u32 = 22_687;
const NEFARIAN_SPELL_CLEAVE: u32 = 20_691;
const NEFARIAN_SPELL_TAIL_LASH: u32 = 23_364;
const NEFARIAN_SPELL_RAISE_DRAKONID: u32 = 23_362;
const NEFARIAN_SPELL_MAGE: u32 = 23_410;
const NEFARIAN_SPELL_WARRIOR: u32 = 23_397;
const NEFARIAN_SPELL_DRUID: u32 = 23_398;
const NEFARIAN_SPELL_PRIEST: u32 = 23_401;
const NEFARIAN_SPELL_PALADIN: u32 = 23_418;
const NEFARIAN_SPELL_SHAMAN: u32 = 23_425;
const NEFARIAN_SPELL_WARLOCK: u32 = 23_427;
const NEFARIAN_SPELL_HUNTER: u32 = 23_436;
const NEFARIAN_SPELL_ROGUE: u32 = 23_414;
const NEFARIAN_SPELL_HOVER: u32 = 17_131;
const NEFARIAN_SPELL_WINDFURY_PASSIVE: u32 = 10_612;
const NEFARIAN_SPELL_WINDFURY: u32 = 10_610;
// `Classes.dbc` ids for the class-call table.
const NEFARIAN_CLASS_WARRIOR: u8 = 1;
const NEFARIAN_CLASS_PALADIN: u8 = 2;
const NEFARIAN_CLASS_HUNTER: u8 = 3;
const NEFARIAN_CLASS_ROGUE: u8 = 4;
const NEFARIAN_CLASS_PRIEST: u8 = 5;
const NEFARIAN_CLASS_SHAMAN: u8 = 7;
const NEFARIAN_CLASS_MAGE: u8 = 8;
const NEFARIAN_CLASS_WARLOCK: u8 = 9;
const NEFARIAN_CLASS_DRUID: u8 = 11;
/// `EMOTE_ONESHOT_LAND`.
const NEFARIAN_EMOTE_LAND: u32 = 293;
/// `NefarianAi` state (member order).
pub(crate) struct NefarianAi {
    shadow_flame_timer_ms: u32,
    bellowing_roar_timer_ms: u32,
    veil_of_shadow_timer_ms: u32,
    cleave_timer_ms: u32,
    tail_lash_timer_ms: u32,
    class_call_timer_ms: u32,
    phase3: bool,
    transition_stage: u8,
    transition_timer_ms: u32,
    transition_done: bool,
    warrior_stance: bool,
    possible_calls: Vec<(u8, i32)>,
}

impl NefarianAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_flame_timer_ms: 0,   // rolled by `nefarian_reset` (needs RNG)
            bellowing_roar_timer_ms: 0, // rolled by `nefarian_reset`
            veil_of_shadow_timer_ms: 15_000,
            cleave_timer_ms: 0, // rolled by `nefarian_reset`
            tail_lash_timer_ms: 10_000,
            class_call_timer_ms: 0, // rolled by `nefarian_reset`
            phase3: false,
            transition_stage: 0,
            transition_timer_ms: 100,
            // Ctor: `GetMapId != MAP_BLACKWING_LAIR`; resolved in reset.
            transition_done: false,
            warrior_stance: false,
            possible_calls: vec![
                (NEFARIAN_CLASS_WARRIOR, NEFARIAN_SAY_WARRIOR),
                (NEFARIAN_CLASS_PALADIN, NEFARIAN_SAY_PALADIN),
                (NEFARIAN_CLASS_HUNTER, NEFARIAN_SAY_HUNTER),
                (NEFARIAN_CLASS_ROGUE, NEFARIAN_SAY_ROGUE),
                (NEFARIAN_CLASS_PRIEST, NEFARIAN_SAY_PRIEST),
                (NEFARIAN_CLASS_SHAMAN, NEFARIAN_SAY_SHAMAN),
                (NEFARIAN_CLASS_MAGE, NEFARIAN_SAY_MAGE),
                (NEFARIAN_CLASS_WARLOCK, NEFARIAN_SAY_WARLOCK),
                (NEFARIAN_CLASS_DRUID, NEFARIAN_SAY_DRUID),
            ],
        }
    }
}

// ---- `npc_corrupted_totem` ----
const TOTEM_SPELL_ROOT_SELF: u32 = 17_507;
const TOTEM_SPELL_AVOIDANCE: u32 = 23_198;
const TOTEM_SPELL_STONESKIN: u32 = 10_405;
const TOTEM_SPELL_HEALING_STREAM: u32 = 10_461;
const TOTEM_SPELL_FIRE_NOVA: u32 = 11_311;
// `NPC_CORRUPTED_INFERNAL`: intentionally has no const: infernals are
// summoned by the warlock class-call spell script (not implemented).
const TOTEM_NPC_STONESKIN_VI: u32 = 14_663;
const TOTEM_NPC_HEALING_STREAM_V: u32 = 14_664;
const TOTEM_NPC_WINDFURY_III: u32 = 14_666;
const TOTEM_NPC_FIRE_NOVA_V: u32 = 14_662;
const TOTEM_NPC_BONE_CONSTRUCT: u32 = 14_605;
const TOTEM_NPC_BRONZE_DRAKANOID: u32 = 14_263;
const TOTEM_NPC_BLUE_DRAKANOID: u32 = 14_261;
const TOTEM_NPC_RED_DRAKANOID: u32 = 14_264;
const TOTEM_NPC_GREEN_DRAKANOID: u32 = 14_262;
const TOTEM_NPC_BLACK_DRAKANOID: u32 = 14_265;
const TOTEM_NPC_CHROMATIC_DRAKANOID: u32 = 14_302;

/// `CorruptedTotemAi` state (member order; entry/HP come from the
/// ctor, see `corrupted_totem_reset`).
pub(crate) struct CorruptedTotemAi {
    pub(crate) creature_entry: u32,
    check_timer_ms: u32,
    aura_added: bool,
}

impl CorruptedTotemAi {
    pub(super) fn new() -> Self {
        Self {
            creature_entry: 0, // ctor `GetEntry` (see reset)
            check_timer_ms: 1000,
            aura_added: false,
        }
    }
}

// ---- `boss_ebonroc` ----
const EBONROC_SPELL_SHADOW_FLAME: u32 = 22_539;
const EBONROC_SPELL_WING_BUFFET: u32 = 23_339;
const EBONROC_SPELL_SHADOW_OF_EBONROC: u32 = 23_340;
const EBONROC_SPELL_THRASH: u32 = 3391;

/// `EbonrocAi` state (member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct EbonrocAi {
    shadow_flame_timer_ms: u32,
    wing_buffet_timer_ms: u32,
    shadow_of_ebonroc_timer_ms: u32,
}

impl EbonrocAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_flame_timer_ms: 16_000,
            wing_buffet_timer_ms: 30_000,
            shadow_of_ebonroc_timer_ms: 8000,
        }
    }
}

// ---- `boss_firemaw` ----
const FIREMAW_SPELL_SHADOW_FLAME: u32 = 22_539;
const FIREMAW_SPELL_WING_BUFFET: u32 = 23_339;
const FIREMAW_SPELL_FLAME_BUFFET: u32 = 23_341;
const FIREMAW_SPELL_THRASH: u32 = 3391;

/// `FiremawAi` state (member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct FiremawAi {
    shadow_flame_timer_ms: u32,
    wing_buffet_timer_ms: u32,
    flame_buffet_timer_ms: u32,
}

impl FiremawAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_flame_timer_ms: 16_000,
            wing_buffet_timer_ms: 30_000,
            flame_buffet_timer_ms: 2000,
        }
    }
}

// ---- `boss_flamegor` ----
const FLAMEGOR_EMOTE_FRENZY: i32 = 1191;
const FLAMEGOR_SPELL_SHADOW_FLAME: u32 = 22_539;
const FLAMEGOR_SPELL_WING_BUFFET: u32 = 23_339;
const FLAMEGOR_SPELL_FRENZY: u32 = 23_342;
const FLAMEGOR_SPELL_THRASH: u32 = 3391;

/// `FlamegorAi` state (member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct FlamegorAi {
    shadow_flame_timer_ms: u32,
    wing_buffet_timer_ms: u32,
    frenzy_timer_ms: u32,
}

impl FlamegorAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_flame_timer_ms: 16_000,
            wing_buffet_timer_ms: 30_000,
            frenzy_timer_ms: 10_000,
        }
    }
}

// ---- `boss_razorgore` ----
const RAZORGORE_SAY_FREE: i32 = 7980;
/// `EMOTE_FLEE` (`boss_razorgore.cpp:24`): the phase-switch flee broadcast.
const RAZORGORE_EMOTE_FLEE: i32 = 9592;
// Proven equivalent (S19d, `boss_razorgore.cpp:372`): the flee broadcast
// runs as script-text on this id in `trigger_orb_phase_switch` (same audible
// text; the `MonsterTextEmote` packet form has no map helper).
const RAZORGORE_SPELL_CLEAVE: u32 = 19_632;
const RAZORGORE_SPELL_WARSTOMP: u32 = 24_375;
const RAZORGORE_SPELL_FIREBALL_VOLLEY: u32 = 22_425;
const RAZORGORE_SPELL_CONFLAGRATION: u32 = 23_023;
const RAZORGORE_SPELL_SUMMON_PLAYER: u32 = 25_104;
const RAZORGORE_SPELL_EXPLOSION: u32 = 20_038;
const RAZORGORE_SPELL_POSSESS: u32 = 19_832;
/// `SPELL_POSSESS_VISUAL` for the trigger channel arm.
const RAZORGORE_SPELL_POSSESS_VISUAL: u32 = 23_014;
/// `MODEL_INVISIBLE` for the trigger channel arm.
const RAZORGORE_MODEL_INVISIBLE: u32 = 11_686;
/// `UNIT_FLAG_NOT_SELECTABLE` for the trigger channel arm.
const RAZORGORE_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
// The possess-visual/model consts above are read by the trigger channel arms
// (`boss_razorgore.cpp:200-208`); dispatched (S19d).
const RAZORGORE_MAX_HEALTH_DURING_POSSESSION: u32 = 450_000;
const RAZORGORE_NPC_LEGIONNAIRE: u32 = 12_416;
const RAZORGORE_NPC_MAGE: u32 = 12_420;
const RAZORGORE_NPC_DRAGONSPAWN: u32 = 12_422;
/// `UNIT_FLAG_PACIFIED`.
const RAZORGORE_UNIT_FLAG_PACIFIED: u32 = 0x0002_0000;
/// `UNIT_FLAG_SILENCED`.
const RAZORGORE_UNIT_FLAG_SILENCED: u32 = 0x0000_2000;
/// `GO_FLAG_NO_INTERACT`.
const RAZORGORE_GO_FLAG_NO_INTERACT: u32 = 0x0000_0010;
const RAZORGORE_TEMPSUMMON_CORPSE_DESPAWN: u32 = 5;
const RAZORGORE_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;

/// `RazorgoreAi` state (member order).
pub(crate) struct RazorgoreAi {
    cleave_timer_ms: u32,
    war_stomp_timer_ms: u32,
    fireball_volley_timer_ms: u32,
    conflagration_timer_ms: u32,
    init_timer_ms: u32,
    out_of_reach_timer_ms: u32,
    init_done: bool,
    evade_troops_timer_ms: u32,
}

impl RazorgoreAi {
    pub(super) fn new() -> Self {
        Self {
            cleave_timer_ms: 9000,
            war_stomp_timer_ms: 22_000,
            conflagration_timer_ms: 12_000,
            fireball_volley_timer_ms: 7000,
            out_of_reach_timer_ms: 10_000,
            init_timer_ms: 5000,
            init_done: false,
            evade_troops_timer_ms: 5000,
        }
    }
}

/// `TriggerOrbAi` state (member order).
pub(crate) struct TriggerOrbAi {
    pop_timer_ms: u32,
    razorgore_phase: bool,
    combat_started: bool,
    possesseur_guid: ObjectGuid,
}

impl TriggerOrbAi {
    pub(super) fn new() -> Self {
        Self {
            pop_timer_ms: 45_000,
            razorgore_phase: true,
            combat_started: false,
            possesseur_guid: ObjectGuid::EMPTY,
        }
    }
}

// ---- `boss_vaelastrasz` ----
const VAEL_SAY_LINE_2: i32 = 9887;
const VAEL_SAY_LINE_3: i32 = 9888;
const VAEL_SAY_HALFLIFE: i32 = 9965;
const VAEL_SAY_KILLTARGET: i32 = 9964;
const VAEL_SAY_NEFARIUS_CORRUPT_1: i32 = 9794;
const VAEL_SAY_NEFARIUS_CORRUPT_2: i32 = 9844;
const VAEL_SPELL_ESSENCE_OF_THE_RED: u32 = 23_513;
const VAEL_SPELL_FLAME_BREATH: u32 = 23_461;
const VAEL_SPELL_FIRE_NOVA: u32 = 23_462;
const VAEL_SPELL_TAIL_SWEEP: u32 = 15_847;
const VAEL_SPELL_BURNING_ADRENALINE: u32 = 23_620;
const VAEL_SPELL_CLEAVE: u32 = 19_983;
/// `SPELL_BANISHEMENT_OF_SCALE` (`boss_vaelastrasz.cpp:53`): Nefarius
/// channels this on Vaelastrasz in intro phase 1.
const VAEL_SPELL_BANISHEMENT_OF_SCALE: u32 = 16_404;
/// `MODEL_INVISIBLE` (`boss_vaelastrasz.cpp:56`): trigger display.
/// Recorded deviation (S19d): hover-removal and display writes are unmodeled
/// (no hover/display seam on `Map`); the supported behavior keeps the aura +
/// script-text halves and the channel writes (see `vaelastrasz_update`).
const VAEL_SPELL_NEFARIUS_CORRUPTION: u32 = 23_642;
const VAEL_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
/// `UNIT_STAND_STATE_DEAD`.
const VAEL_STAND_STATE_DEAD: u8 = 7;
/// `UNIT_NPC_FLAG_GOSSIP`.
const VAEL_UNIT_NPC_FLAG_GOSSIP: u32 = 0x0000_0001;
/// `UNIT_NPC_FLAG_QUESTGIVER`.
const VAEL_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x0000_0002;

/// `VaelastraszAi` state (member order).
#[allow(clippy::struct_excessive_bools)] // member-for-member
pub(crate) struct VaelastraszAi {
    speech_timer_ms: u32,
    speech_num: u32,
    cleave_timer_ms: u32,
    flame_breath_timer_ms: u32,
    fire_nova_timer_ms: u32,
    ba_caster_timer_ms: u32,
    ba_tank_timer_ms: u32,
    tail_sweep_timer_ms: u32,
    selectable_timer_ms: u32,
    init_timer_ms: u32,
    intro_timer_ms: u32,
    intro_phase: u32,
    intro_event: bool,
    has_yelled: bool,
    doing_speech: bool,
    casted_essence: bool,
    casted_banishment: bool,
    flag_set: bool,
    engaged: bool,
    player_guid: ObjectGuid,
    nefarius_guid: ObjectGuid,
}

impl VaelastraszAi {
    pub(super) fn new() -> Self {
        Self {
            speech_timer_ms: 0,
            speech_num: 0,
            cleave_timer_ms: 6000,
            flame_breath_timer_ms: 8000,
            ba_caster_timer_ms: 15_000,
            ba_tank_timer_ms: 45_000,
            fire_nova_timer_ms: 4000,
            tail_sweep_timer_ms: 8000,
            selectable_timer_ms: 0,
            intro_timer_ms: 0,
            intro_phase: 0,
            // Ctor reads instance `TYPE_VAEL_EVENT == DONE`; resolved in reset.
            intro_event: false,
            has_yelled: false,
            doing_speech: false,
            casted_essence: false,
            casted_banishment: false,
            flag_set: false,
            engaged: false,
            init_timer_ms: 2000,
            player_guid: ObjectGuid::EMPTY,
            nefarius_guid: ObjectGuid::EMPTY,
        }
    }
}

// ---- `npc_death_talon_Captain` ----
const CAPTAIN_SPELL_MARK_DETONATION: u32 = 22_438;
const CAPTAIN_SPELL_MARK_FLAMES: u32 = 25_050;
const CAPTAIN_SPELL_COMMANDING_SHOUT: u32 = 22_440;
const CAPTAIN_SPELL_CLEAVE: u32 = 15_496;
const CAPTAIN_SPELL_AURA_FLAMES: u32 = 22_436;

/// `DeathTalonCaptainAi` state (member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct DeathTalonCaptainAi {
    mark_detonation_timer_ms: u32,
    mark_flames_timer_ms: u32,
    commanding_shout_timer_ms: u32,
    cleave_timer_ms: u32,
}

impl DeathTalonCaptainAi {
    pub(super) fn new() -> Self {
        Self {
            mark_detonation_timer_ms: 10_000,
            mark_flames_timer_ms: 6000,
            commanding_shout_timer_ms: 0, // rolled by `captain_reset`
            cleave_timer_ms: 0,           // rolled by `captain_reset`
        }
    }
}

// ---- `npc_death_talon_Seether` ----
const SEETHER_SPELL_FRENZY: u32 = 22_428;
const SEETHER_SPELL_FLAME_BUFFET: u32 = 22_433;
const SEETHER_EMOTE_FRENZY: i32 = 7797;

/// `DeathTalonSeetherAi` state (member order).
pub(crate) struct DeathTalonSeetherAi {
    flame_buffet_timer_ms: u32,
    frenzy_timer_ms: u32,
    engaged: bool,
}

impl DeathTalonSeetherAi {
    pub(super) fn new() -> Self {
        Self {
            flame_buffet_timer_ms: 0, // rolled by `seether_reset` (needs RNG)
            frenzy_timer_ms: 15_000,
            engaged: false,
        }
    }
}

// ---- `boss_victor_nefarius` ----
const NEFARIUS_SAY_GAMESBEGIN_1: i32 = 9907;
const NEFARIUS_SAY_GAMESBEGIN_2: i32 = 9845;
const NEFARIUS_SAY_SCEPTER_RUN_START: i32 = 11_267;
const NEFARIUS_SAY_SCEPTER_TAUNT_0: i32 = 11_214;
const NEFARIUS_SAY_SCEPTER_TAUNT_1: i32 = 11_215;
const NEFARIUS_SAY_SCEPTER_TAUNT_2: i32 = 11_216;
const NEFARIUS_SAY_SCEPTER_TAUNT_3: i32 = 11_217;
const NEFARIUS_SAY_SCEPTER_TAUNT_4: i32 = 11_218;
const NEFARIUS_SAY_SCEPTER_RUN_LAUGHTER: i32 = 11_230;
const NEFARIUS_SAY_SCEPTER_FAIL_LAUGHTER: i32 = 11_231;
const NEFARIUS_SAY_SCEPTER_FAIL: i32 = 11_219;
const NEFARIUS_MAX_DRAKE_KILLED: u32 = 42;
const NEFARIUS_SPELL_BARRIER: u32 = 22_663;
const NEFARIUS_SPELL_SHADOWBOLT: u32 = 22_677;
const NEFARIUS_SPELL_SHADOWBOLT_VOLLEY: u32 = 22_665;
const NEFARIUS_SPELL_FEAR: u32 = 22_678;
const NEFARIUS_SPELL_SILENCE: u32 = 22_666;
const NEFARIUS_SPELL_SHADOW_COMMAND: u32 = 22_667;
const NEFARIUS_SPELL_ROOT: u32 = 17_507;
/// `SPELL_VISUAL_EFFECT` (`boss_victor_nefarius.cpp:52`): shadow-blink poof.
const NEFARIUS_SPELL_VISUAL_EFFECT: u32 = 24_180;
const NEFARIUS_SPELL_HOVER: u32 = 17_131;
/// Drake table (`blackwing_lair.h:85-89`, rolled in
/// `boss_victor_nefarius.cpp:95-104`).
const NEFARIUS_NPC_BRONZE_DRAKANOID: u32 = 14_263;
/// Drake table (`blackwing_lair.h:85-89`, rolled in
/// `boss_victor_nefarius.cpp:95-104`).
const NEFARIUS_NPC_BLUE_DRAKANOID: u32 = 14_261;
/// Drake table (`blackwing_lair.h:85-89`, rolled in
/// `boss_victor_nefarius.cpp:95-104`).
const NEFARIUS_NPC_RED_DRAKANOID: u32 = 14_264;
/// Drake table (`blackwing_lair.h:85-89`, rolled in
/// `boss_victor_nefarius.cpp:95-104`).
const NEFARIUS_NPC_GREEN_DRAKANOID: u32 = 14_262;
/// Drake table (`blackwing_lair.h:85-89`, rolled in
/// `boss_victor_nefarius.cpp:95-104`).
const NEFARIUS_NPC_BLACK_DRAKANOID: u32 = 14_265;
// Implemented (S19d): `victor_nefarius_reset` rolls the pair from the
// instance `DATA_NEF_COLOR` scalar via `bwl_nef_color()` and reads these
// consts; the blink arms emit the visual via `send_spell_go_simple`.
const NEFARIUS_NPC_CHROMATIC_DRAKANOID: u32 = 14_302;
const NEFARIUS_GO_DRAKONID_BONES: u32 = 179_804;
// `5 * HOUR * IN_MILLISECONDS`.
const NEFARIUS_SCEPTER_RUN_TIME: u32 = 18_000_000;
const NEFARIUS_SCEPTER_TAUNT_INTERVAL: u32 = 3_000_000;
const NEFARIUS_SCEPTER_TAUNT_OFFSET: u32 = 1_500_000;
const NEFARIUS_TEMPSUMMON_TIMED_OOC_DESPAWN: u32 = 4;
const NEFARIUS_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;
/// `UNIT_FLAG_IMMUNE_TO_PLAYER`.
const NEFARIUS_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x0000_0100;
/// `UNIT_STAND_STATE_SIT_LOW_CHAIR`.
const NEFARIUS_STAND_STATE_SIT_LOW_CHAIR: u8 = 4;

/// `VictorNefariusAi` state (member order; drake pair comes from
/// the ctor's instance read, see `nefarius_reset`).
#[allow(clippy::struct_excessive_bools)] // member-for-member
pub(crate) struct VictorNefariusAi {
    killed_adds: u32,
    add_spawn_timer_ms: u32,
    add_chroma_spawn_timer_ms: u32,
    shadow_bolt_timer_ms: u32,
    shadow_bolt_volley_timer_ms: u32,
    fear_timer_ms: u32,
    silence_timer_ms: u32,
    mind_control_timer_ms: u32,
    shadow_blink_timer_ms: u32,
    pub(crate) drake_type_one: u32,
    pub(crate) drake_type_two: u32,
    event_timer_ms: u32,
    blabla_count: u32,
    scepter_run_time_ms: u32,
    next_scepter_taunt_ms: u32,
    scepter_taunt_id: u32,
    pub(super) nefa_event_start: bool,
    phase1: bool,
    phase2: bool,
    phase2bis: bool,
    smoke: bool,
    scepter_run: bool,
    watch_scepter_run: bool,
    mind_controlled_guid: ObjectGuid,
    mind_controlled_aggro: f32,
}

impl VictorNefariusAi {
    pub(super) fn new() -> Self {
        Self {
            killed_adds: 0,
            add_spawn_timer_ms: 6000,
            add_chroma_spawn_timer_ms: 0, // rolled by `nefarius_reset`
            shadow_bolt_timer_ms: 5000,
            shadow_bolt_volley_timer_ms: 15_000,
            fear_timer_ms: 8000,
            silence_timer_ms: 20_000,
            mind_control_timer_ms: 25_000,
            shadow_blink_timer_ms: 1000,
            drake_type_one: 0, // ctor instance read (see reset)
            drake_type_two: 0, // ctor instance read (see reset)
            event_timer_ms: 1000,
            blabla_count: 0,
            scepter_run_time_ms: 0,
            next_scepter_taunt_ms: 0,
            scepter_taunt_id: 0,
            nefa_event_start: false,
            phase1: false,
            phase2: false,
            phase2bis: false,
            smoke: false,
            scepter_run: false,
            watch_scepter_run: false,
            mind_controlled_guid: ObjectGuid::EMPTY,
            mind_controlled_aggro: 0.0,
        }
    }
}

impl Map {
    fn broodlord_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BroodlordAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Broodlord(s)) => Some(s),
            _ => None,
        })
    }

    fn chromaggus_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ChromaggusAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Chromaggus(s)) => Some(s),
            _ => None,
        })
    }

    fn ebonroc_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EbonrocAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Ebonroc(s)) => Some(s),
            _ => None,
        })
    }

    fn firemaw_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FiremawAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Firemaw(s)) => Some(s),
            _ => None,
        })
    }

    fn flamegor_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FlamegorAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Flamegor(s)) => Some(s),
            _ => None,
        })
    }

    fn nefarian_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut NefarianAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Nefarian(s)) => Some(s),
            _ => None,
        })
    }

    fn corrupted_totem_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CorruptedTotemAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::CorruptedTotem(s)) => Some(s),
            _ => None,
        })
    }

    fn razorgore_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RazorgoreAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Razorgore(s)) => Some(s),
            _ => None,
        })
    }

    fn trigger_orb_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TriggerOrbAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TriggerOrbOfCommand(s)) => Some(s),
            _ => None,
        })
    }

    fn vaelastrasz_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VaelastraszAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s),
            _ => None,
        })
    }

    fn death_talon_captain_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut DeathTalonCaptainAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DeathTalonCaptain(s)) => Some(s),
            _ => None,
        })
    }

    fn death_talon_seether_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut DeathTalonSeetherAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DeathTalonSeether(s)) => Some(s),
            _ => None,
        })
    }

    pub(super) fn victor_nefarius_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut VictorNefariusAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::VictorNefarius(s)) => Some(s),
            _ => None,
        })
    }

    /// `broodlord_reset`.
    pub(super) fn broodlord_reset(&mut self, guid: ObjectGuid) {
        let knock_away = self.rng.urand(20_000, 25_000);
        if let Some(s) = self.broodlord_state_mut(guid) {
            s.cleave_timer_ms = 8000;
            s.blast_wave_timer_ms = 20_000;
            s.mortal_strike_timer_ms = 25_000;
            s.knock_away_timer_ms = knock_away;
            s.in_combat_timer_ms = 2000;
        }
    }

    /// `broodlord_aggro`.
    pub(super) fn broodlord_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_LASHLAYER, IN_PROGRESS);
        if self.unit_is_alive(guid) {
            self.broodlord_set_mobs_desactivated(guid, true);
            self.do_script_text(BROODLORD_SAY_AGGRO, guid, None, -1);
            self.set_in_combat_with_zone(guid);
        }
    }

    /// `broodlord_just_died`.
    pub(super) fn broodlord_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_LASHLAYER, DONE);
        self.broodlord_set_mobs_desactivated(guid, false);
    }

    /// `broodlord_just_reached_home` . dispatched (S19d).
    pub(super) fn broodlord_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_LASHLAYER, BWL_FAIL);
        self.broodlord_set_mobs_desactivated(guid, false);
    }

    /// `broodlord_move_in_line_of_sight` . dispatched (S19d).
    pub(super) fn broodlord_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Gates (`boss_broodlord_lashlayer.cpp:97`): player, dist
        // 40.0, LOS, not in combat, accessible, no stealth aura.
        // The stealth arm is unmodelable (detection reads every
        // alive unit as visible; `target_select.rs` module docs).
        if !who.is_player() {
            return;
        }
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 40.0 * 40.0
            }
            _ => false,
        };
        if near
            && self.unit_victim(guid).is_none()
            && self.units_in_line_of_sight(guid, who)
            && self.unit_in_accessible_place_for(guid, who)
        {
            self.set_in_combat_with_zone(guid);
        }
    }

    /// `broodlord_spell_hit` . First param is the
    /// hit target. Routed via `creature_script_spell_hit` (parent dispatcher).
    pub(super) fn broodlord_spell_hit(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == BROODLORD_SPELL_KNOCK_AWAY {
            self.modify_threat_percent_of(guid, target, -50);
        }
    }

    /// `broodlord_set_mobs_desactivated`: flag/unflag the
    /// four Blackwing mob entries within 300.0 (uses the shared BWL flag
    /// consts; entries reuse the shared `BWL_NPC`_* consts).
    fn broodlord_set_mobs_desactivated(&mut self, guid: ObjectGuid, on: bool) {
        let active = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Broodlord(s)) => Some(s.mobs_desactives),
                _ => None,
            })
            .unwrap_or(false);
        if active == on {
            return;
        }
        let center = self.object_position(guid).unwrap_or_default();
        let mut mobs: Vec<ObjectGuid> = Vec::new();
        for entry in [
            BWL_NPC_BLACKWING_WARLOCK,
            BWL_NPC_BLACKWING_TECHNICIAN,
            BWL_NPC_BLACKWING_SPELLBINDER,
            BWL_NPC_DEATH_TALON_OVERSEER,
        ] {
            mobs.extend(self.creatures.values().filter_map(|c| {
                if c.info.entry != entry {
                    return None;
                }
                let d = crate::visibility::dist3d(c.unit.world.position(), center);
                if d <= 300.0 {
                    Some(c.unit.guid())
                } else {
                    None
                }
            }));
        }
        let mask =
            BWL_UNIT_FLAG_NOT_SELECTABLE | BWL_UNIT_FLAG_SPAWNING | BWL_UNIT_FLAG_IMMUNE_TO_NPC;
        for mob in mobs {
            let flags = self.object_get_field(mob, offsets::UNIT_FIELD_FLAGS);
            let next = if on { flags | mask } else { flags & !mask };
            let _ = self.object_set_field(mob, u32::from(offsets::UNIT_FIELD_FLAGS), next);
        }
        if let Some(s) = self.broodlord_state_mut(guid) {
            s.mobs_desactives = on;
        }
    }

    /// `broodlord_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn broodlord_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // In-combat zone re-pulse.
        let repulse = {
            let Some(s) = self.broodlord_state_mut(guid) else {
                return;
            };
            if s.in_combat_timer_ms < diff_ms {
                s.in_combat_timer_ms = 2000;
                true
            } else {
                s.in_combat_timer_ms -= diff_ms;
                false
            }
        };
        if repulse {
            self.set_in_combat_with_zone(guid);
        }
        let cleave_due = {
            let Some(s) = self.broodlord_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if cleave_due
            && self.do_cast_spell_if_can(guid, BROODLORD_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(13_000, 20_000);
            if let Some(s) = self.broodlord_state_mut(guid) {
                s.cleave_timer_ms = next;
            }
        }
        let blast_due = {
            let Some(s) = self.broodlord_state_mut(guid) else {
                return;
            };
            if s.blast_wave_timer_ms < diff_ms {
                true
            } else {
                s.blast_wave_timer_ms -= diff_ms;
                false
            }
        };
        if blast_due
            && self.do_cast_spell_if_can(guid, BROODLORD_SPELL_BLAST_WAVE, CastTarget::SelfCast)
        {
            let next = self.rng.urand(20_000, 35_000);
            if let Some(s) = self.broodlord_state_mut(guid) {
                s.blast_wave_timer_ms = next;
            }
        }
        let mortal_due = {
            let Some(s) = self.broodlord_state_mut(guid) else {
                return;
            };
            if s.mortal_strike_timer_ms < diff_ms {
                true
            } else {
                s.mortal_strike_timer_ms -= diff_ms;
                false
            }
        };
        if mortal_due
            && self.do_cast_spell_if_can(
                guid,
                BROODLORD_SPELL_MORTAL_STRIKE,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(20_000, 30_000);
            if let Some(s) = self.broodlord_state_mut(guid) {
                s.mortal_strike_timer_ms = next;
            }
        }
        let knock_due = {
            let Some(s) = self.broodlord_state_mut(guid) else {
                return;
            };
            if s.knock_away_timer_ms < diff_ms {
                true
            } else {
                s.knock_away_timer_ms -= diff_ms;
                false
            }
        };
        if knock_due
            && self.do_cast_spell_if_can(guid, BROODLORD_SPELL_KNOCK_AWAY, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(12_000, 25_000);
            if let Some(s) = self.broodlord_state_mut(guid) {
                s.knock_away_timer_ms = next;
            }
        }
        // `EnterEvadeIfOutOfCombatArea(uiDiff)` + `SAY_LEASH`.
        if self.enter_evade_if_out_of_combat_area(guid, diff_ms) {
            self.do_script_text(BROODLORD_SAY_LEASH, guid, None, -1);
        }
    }

    /// Chromaggus reset + the constructor breath-pair roll: the pair reads
    /// the instance `DATA_CHROM_BREATH` scalar via `bwl_chrom_breath()`
    /// (S19d, `boss_chromaggus.cpp:75-80`); the roll runs here when both
    /// breaths are still 0.
    /// The ctor `SetFlag(NOT_SELECTABLE | SPAWNING | IMMUNE_TO_NPC)` is
    /// bind-time work (`for_script` has no map); Reset re-applies from the door.
    pub(super) fn chromaggus_reset(&mut self, guid: ObjectGuid) {
        // Implemented (S19d, `boss_chromaggus.cpp:75-80`): breath pair from
        // the instance `DATA_CHROM_BREATH` scalar (`bwl_chrom_breath()`).
        {
            let (one0, two0) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Chromaggus(s)) => {
                        Some((s.breath_one_spell, s.breath_two_spell))
                    }
                    _ => None,
                })
                .unwrap_or((0, 0));
            if one0 == 0 && two0 == 0 {
                const BREATHS: [u32; 5] = [
                    CHROMAGGUS_SPELL_INCINERATE,
                    CHROMAGGUS_SPELL_TIME_LAPSE,
                    CHROMAGGUS_SPELL_CORROSIVE_ACID,
                    CHROMAGGUS_SPELL_IGNITE_FLESH,
                    CHROMAGGUS_SPELL_FROST_BURN,
                ];
                let breaths = self.bwl_chrom_breath();
                let one = BREATHS[(breaths % 5) as usize];
                let mut idx2 = breaths / 5;
                if idx2 >= breaths % 5 {
                    idx2 += 1;
                }
                let two = BREATHS[(idx2 % 5) as usize];
                if let Some(s) = self.chromaggus_state_mut(guid) {
                    s.breath_one_spell = one;
                    s.breath_two_spell = two;
                }
            }
        }
        if let Some(s) = self.chromaggus_state_mut(guid) {
            s.moveto_lever_timer_ms = 2000;
            s.current_vulnerability_spell = 0;
            s.shimmer_timer_ms = 0;
            s.breath_one_timer_ms = 30_000;
            s.breath_two_timer_ms = 60_000;
            s.affliction_timer_ms = 7500;
            s.frenzy_timer_ms = 15_000;
            s.enraged = false;
            s.red_affliction_guids.clear();
        }
        // Chromatic-list wipe : kill mutated players still
        // tracked, then clear.
        let chromatic = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Chromaggus(s)) => Some(s.chromatic_guids.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for player in chromatic {
            if self.unit_is_alive(player) {
                self.cancel_aura(player, CHROMAGGUS_SPELL_CHROMATIC_MUT_ONE);
                self.cancel_aura(player, CHROMAGGUS_SPELL_CHROMATIC_MUT_TWO);
                // Implemented (S19d, `boss_chromaggus.cpp:128`): full-health
                // self-damage kills the mutated player.
                self.kill_unit(player, None);
            }
        }
        if let Some(s) = self.chromaggus_state_mut(guid) {
            s.chromatic_guids.clear();
        }
        // Side-door flag sync.
        let door_open = self
            .instance_get_data64(BWL_DATA_DOOR_CHROMAGGUS_SIDE)
            .is_some_and(|go| self.go_state(go) == GO_STATE_ACTIVE);
        let mask =
            BWL_UNIT_FLAG_NOT_SELECTABLE | BWL_UNIT_FLAG_SPAWNING | BWL_UNIT_FLAG_IMMUNE_TO_NPC;
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let next = if door_open {
            flags & !mask
        } else {
            flags | mask
        };
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FLAGS), next);
    }

    /// `chromaggus_move_in_line_of_sight` . dispatched (S19d).
    pub(super) fn chromaggus_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        let engaged = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Chromaggus(s)) => Some(s.engaged_once),
                _ => None,
            })
            .unwrap_or(false);
        if !engaged || !who.is_player() {
            return;
        }
        // Also gates on dist2d < 55.0, LOS, targetable, accessible
        // (`boss_chromaggus.cpp:147`).
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 55.0 * 55.0
            }
            _ => false,
        };
        if near
            && self.units_in_line_of_sight(guid, who)
            && self.unit_targetable_by(who, guid)
            && self.unit_in_accessible_place_for(guid, who)
        {
            self.attack_start(guid, who);
        }
    }

    /// `chromaggus_aggro`.
    pub(super) fn chromaggus_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_CHROMAGGUS, IN_PROGRESS);
        let mask =
            BWL_UNIT_FLAG_NOT_SELECTABLE | BWL_UNIT_FLAG_SPAWNING | BWL_UNIT_FLAG_IMMUNE_TO_NPC;
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FLAGS), flags & !mask);
        self.set_in_combat_with_zone(guid);
    }

    /// `chromaggus_just_died`.
    pub(super) fn chromaggus_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(BWL_TYPE_CHROMAGGUS, DONE);
    }

    /// `chromaggus_just_reached_home` . dispatched (S19d).
    pub(super) fn chromaggus_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(BWL_TYPE_CHROMAGGUS, BWL_FAIL);
    }

    /// `chromaggus_movement_inform`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn chromaggus_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        match point_id {
            0 => self.creature_move_point(
                guid,
                1,
                Position::new(-7379.223, -1002.1122, 477.0402, 0.0),
                0,
                0.0,
                3.766_2,
            ),
            1 => self.creature_move_point(
                guid,
                2,
                Position::new(-7484.6094, -1075.6781, 477.1446, 0.0),
                0,
                0.0,
                0.616_172,
            ),
            2 => self.creature_move_home(guid),
            _ => {}
        }
    }

    /// `chromaggus_update`.
    #[allow(clippy::similar_names)]
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn chromaggus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Pre-drive lever walk : runs while out of combat and
        // never engaged.
        let engaged = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Chromaggus(s)) => Some(s.engaged_once),
                _ => None,
            })
            .unwrap_or(false);
        if !self.ai_in_combat(guid) && !engaged {
            let door_open = self
                .instance_get_data64(BWL_DATA_DOOR_CHROMAGGUS_SIDE)
                .is_some_and(|go| self.go_state(go) == GO_STATE_ACTIVE);
            if door_open {
                let due = {
                    let Some(s) = self.chromaggus_state_mut(guid) else {
                        return;
                    };
                    if s.moveto_lever_timer_ms < diff_ms {
                        true
                    } else {
                        s.moveto_lever_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    if let Some(c) = self.creatures.get_mut(&guid) {
                        c.home_position =
                            Position::new(-7484.6094, -1075.6781, 477.1446, 0.616_172);
                    }
                    self.set_walk(guid, true);
                    self.creature_move_point(
                        guid,
                        0,
                        Position::new(-7484.6094, -1075.6781, 477.1446, 0.0),
                        BWL_MOVE_PATHFINDING,
                        0.0,
                        0.0,
                    );
                    let mask = BWL_UNIT_FLAG_NOT_SELECTABLE
                        | BWL_UNIT_FLAG_SPAWNING
                        | BWL_UNIT_FLAG_IMMUNE_TO_NPC;
                    let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags & !mask,
                    );
                    if let Some(s) = self.chromaggus_state_mut(guid) {
                        s.engaged_once = true;
                    }
                }
            } else {
                let mask = BWL_UNIT_FLAG_NOT_SELECTABLE;
                if self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS) & mask == 0 {
                    let full = BWL_UNIT_FLAG_NOT_SELECTABLE
                        | BWL_UNIT_FLAG_SPAWNING
                        | BWL_UNIT_FLAG_IMMUNE_TO_NPC;
                    let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags | full,
                    );
                }
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Shimmer : no re-roll while due; timer resets only on
        // a successful cast.
        let shimmer_due = {
            let Some(s) = self.chromaggus_state_mut(guid) else {
                return;
            };
            if s.shimmer_timer_ms < diff_ms {
                true
            } else {
                s.shimmer_timer_ms -= diff_ms;
                false
            }
        };
        if shimmer_due {
            let old = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Chromaggus(s)) => Some(s.current_vulnerability_spell),
                    _ => None,
                })
                .unwrap_or(0);
            if old != 0 {
                self.cancel_aura(guid, old);
            }
            // `PickRandomValue` over the five vulnerabilities.
            let spell = match self.spell_rng().irand(0, 4) {
                0 => CHROMAGGUS_SPELL_FIRE_VULN,
                1 => CHROMAGGUS_SPELL_FROST_VULN,
                2 => CHROMAGGUS_SPELL_SHADOW_VULN,
                3 => CHROMAGGUS_SPELL_NATURE_VULN,
                _ => CHROMAGGUS_SPELL_ARCANE_VULN,
            };
            if self.do_cast_spell_if_can(guid, spell, CastTarget::SelfCast) {
                if let Some(s) = self.chromaggus_state_mut(guid) {
                    s.current_vulnerability_spell = spell;
                    s.shimmer_timer_ms = 20_000;
                }
                self.do_script_text(CHROMAGGUS_EMOTE_SHIMMER, guid, None, -1);
            }
        }
        // Breath one.
        let breath_one = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Chromaggus(s)) => Some(s.breath_one_spell),
                _ => None,
            })
            .unwrap_or(0);
        let breath_due = {
            let Some(s) = self.chromaggus_state_mut(guid) else {
                return;
            };
            if s.breath_one_timer_ms < diff_ms {
                true
            } else {
                s.breath_one_timer_ms -= diff_ms;
                false
            }
        };
        if breath_due
            && breath_one != 0
            && self.do_cast_spell_if_can(guid, breath_one, CastTarget::SelfCast)
            && let Some(s) = self.chromaggus_state_mut(guid)
        {
            s.breath_one_timer_ms = 60_000;
        }
        // Breath two.
        let breath_two = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Chromaggus(s)) => Some(s.breath_two_spell),
                _ => None,
            })
            .unwrap_or(0);
        let breath_two_due = {
            let Some(s) = self.chromaggus_state_mut(guid) else {
                return;
            };
            if s.breath_two_timer_ms < diff_ms {
                true
            } else {
                s.breath_two_timer_ms -= diff_ms;
                false
            }
        };
        if breath_two_due
            && breath_two != 0
            && self.do_cast_spell_if_can(guid, breath_two, CastTarget::SelfCast)
            && let Some(s) = self.chromaggus_state_mut(guid)
        {
            s.breath_two_timer_ms = 60_000;
        }
        // Affliction : `PickRandomValue` over the five
        // afflictions, applied 11-15 times to random targets.
        let affliction_due = {
            let Some(s) = self.chromaggus_state_mut(guid) else {
                return;
            };
            if s.affliction_timer_ms < diff_ms {
                true
            } else {
                s.affliction_timer_ms -= diff_ms;
                false
            }
        };
        if affliction_due {
            let afflict = match self.spell_rng().irand(0, 4) {
                0 => CHROMAGGUS_SPELL_BROODAF_BLUE,
                1 => CHROMAGGUS_SPELL_BROODAF_BLACK,
                2 => CHROMAGGUS_SPELL_BROODAF_RED,
                3 => CHROMAGGUS_SPELL_BROODAF_BRONZE,
                _ => CHROMAGGUS_SPELL_BROODAF_GREEN,
            };
            if afflict == CHROMAGGUS_SPELL_BROODAF_RED
                && let Some(s) = self.chromaggus_state_mut(guid)
            {
                s.red_affliction_guids.clear();
            }
            // Rolls `urand(11, 15)` on EVERY loop check , so the
            // trip count is re-drawn per iteration, not fixed up front.
            let mut afflicted = 0u32;
            while afflicted < self.rng.urand(11, 15) {
                // `++i` runs even on `continue`.
                afflicted += 1;
                // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
                let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) else {
                    continue;
                };
                if self.bot_has_aura(target, CHROMAGGUS_SPELL_CHROMATIC_MUT_1) {
                    continue;
                }
                let cast = self.cast_spell(
                    guid,
                    afflict,
                    CastTarget::Unit(target),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                ) == CastOutcome::Started;
                if cast && afflict == CHROMAGGUS_SPELL_BROODAF_RED && target.is_player() {
                    if let Some(s) = self.chromaggus_state_mut(guid) {
                        s.red_affliction_guids.push(target);
                    }
                }
                if self.bot_has_aura(target, CHROMAGGUS_SPELL_BROODAF_BLUE)
                    && self.bot_has_aura(target, CHROMAGGUS_SPELL_BROODAF_BLACK)
                    && self.bot_has_aura(target, CHROMAGGUS_SPELL_BROODAF_RED)
                    && self.bot_has_aura(target, CHROMAGGUS_SPELL_BROODAF_BRONZE)
                    && self.bot_has_aura(target, CHROMAGGUS_SPELL_BROODAF_GREEN)
                {
                    self.cancel_aura(target, CHROMAGGUS_SPELL_BROODAF_BLUE);
                    self.cancel_aura(target, CHROMAGGUS_SPELL_BROODAF_BLACK);
                    self.cancel_aura(target, CHROMAGGUS_SPELL_BROODAF_RED);
                    self.cancel_aura(target, CHROMAGGUS_SPELL_BROODAF_BRONZE);
                    self.cancel_aura(target, CHROMAGGUS_SPELL_BROODAF_GREEN);
                    if target.is_player() {
                        // `add_aura` caster form: applier is Chromaggus.
                        self.apply_aura_by_id(guid, CHROMAGGUS_SPELL_CHROMATIC_MUT_1, target);
                        self.apply_aura_by_id(guid, CHROMAGGUS_SPELL_CHROMATIC_MUT_ONE, target);
                        self.apply_aura_by_id(guid, CHROMAGGUS_SPELL_CHROMATIC_MUT_TWO, target);
                        if let Some(s) = self.chromaggus_state_mut(guid) {
                            s.chromatic_guids.push(target);
                        }
                    } else {
                        // Implemented (S19d, `boss_chromaggus.cpp:317`):
                        // full-health self-damage kills the mutated pet.
                        self.kill_unit(target, None);
                    }
                }
            }
            if let Some(s) = self.chromaggus_state_mut(guid) {
                s.affliction_timer_ms = 7500;
            }
        }
        // Red-affliction deaths heal Chromaggus.
        let red_list = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Chromaggus(s)) => Some(s.red_affliction_guids.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let mut red_idx = 0;
        while red_idx < red_list.len() {
            let player = red_list[red_idx];
            let alive = self.unit_is_alive(player);
            let has = self.bot_has_aura(player, CHROMAGGUS_SPELL_BROODAF_RED);
            if alive && !has {
                if let Some(s) = self.chromaggus_state_mut(guid) {
                    s.red_affliction_guids.retain(|g| *g != player);
                }
                continue;
            }
            if !alive {
                if self.do_cast_spell_if_can(
                    guid,
                    CHROMAGGUS_SPELL_CHROMA_HEAL,
                    CastTarget::SelfCast,
                ) && let Some(s) = self.chromaggus_state_mut(guid)
                {
                    s.red_affliction_guids.retain(|g| *g != player);
                }
                break;
            }
            red_idx += 1;
        }
        // Chromatic-mutation deaths; the casts
        // `SPELL_BROOD_AFFLICTION_RED` (== `SPELL_CHROMA_HEAL`, 23168).
        let chromatic = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Chromaggus(s)) => Some(s.chromatic_guids.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for player in chromatic {
            if !self.unit_is_alive(player) {
                self.cancel_aura(player, CHROMAGGUS_SPELL_CHROMATIC_MUT_ONE);
                self.cancel_aura(player, CHROMAGGUS_SPELL_CHROMATIC_MUT_TWO);
                if self.do_cast_spell_if_can(
                    guid,
                    CHROMAGGUS_SPELL_CHROMA_HEAL,
                    CastTarget::SelfCast,
                ) && let Some(s) = self.chromaggus_state_mut(guid)
                {
                    s.chromatic_guids.retain(|g| *g != player);
                }
                break;
            }
        }
        // Frenzy.
        let frenzy_due = {
            let Some(s) = self.chromaggus_state_mut(guid) else {
                return;
            };
            if s.frenzy_timer_ms < diff_ms {
                true
            } else {
                s.frenzy_timer_ms -= diff_ms;
                false
            }
        };
        if frenzy_due
            && self.do_cast_spell_if_can(guid, CHROMAGGUS_SPELL_FRENZY, CastTarget::SelfCast)
        {
            self.do_script_text(CHROMAGGUS_EMOTE_FRENZY_KILL, guid, None, -1);
            if let Some(s) = self.chromaggus_state_mut(guid) {
                s.frenzy_timer_ms = 15_000;
            }
        }
        // Enrage below 20%.
        let enraged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Chromaggus(s)) if s.enraged),
        );
        if !enraged
            && self.creature_health_percent(guid) < 20.0
            && self.do_cast_spell_if_can(guid, CHROMAGGUS_SPELL_ENRAGE, CastTarget::SelfCast)
            && let Some(s) = self.chromaggus_state_mut(guid)
        {
            s.enraged = true;
        }
        let _ = victim;
    }

    /// `ebonroc_reset`.
    pub(super) fn ebonroc_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ebonroc_state_mut(guid) {
            s.shadow_flame_timer_ms = 16_000;
            s.wing_buffet_timer_ms = 30_000;
            s.shadow_of_ebonroc_timer_ms = 8000;
        }
    }

    /// `ebonroc_aggro`.
    pub(super) fn ebonroc_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_EBONROC, IN_PROGRESS);
        self.set_in_combat_with_zone(guid);
    }

    /// `ebonroc_just_died`.
    pub(super) fn ebonroc_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(BWL_TYPE_EBONROC, DONE);
    }

    /// `ebonroc_just_reached_home` . dispatched (S19d).
    pub(super) fn ebonroc_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(BWL_TYPE_EBONROC, BWL_FAIL);
    }

    /// `ebonroc_spell_hit`: wing-buffet threat cut
    /// only for tracked players. dispatched (S19d).
    pub(super) fn ebonroc_spell_hit(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != EBONROC_SPELL_WING_BUFFET {
            return;
        }
        if !target.is_player() {
            return;
        }
        if self.threat_on(guid, target) != 0.0 {
            self.modify_threat_percent_of(guid, target, -50);
        }
    }

    /// `ebonroc_update`.
    pub(super) fn ebonroc_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let shadow_due = {
            let Some(s) = self.ebonroc_state_mut(guid) else {
                return;
            };
            if s.shadow_flame_timer_ms < diff_ms {
                true
            } else {
                s.shadow_flame_timer_ms -= diff_ms;
                false
            }
        };
        if shadow_due
            && self.do_cast_spell_if_can(guid, EBONROC_SPELL_SHADOW_FLAME, CastTarget::SelfCast)
            && let Some(s) = self.ebonroc_state_mut(guid)
        {
            s.shadow_flame_timer_ms = 16_000;
        }
        let buffet_due = {
            let Some(s) = self.ebonroc_state_mut(guid) else {
                return;
            };
            if s.wing_buffet_timer_ms < diff_ms {
                true
            } else {
                s.wing_buffet_timer_ms -= diff_ms;
                false
            }
        };
        if buffet_due
            && self.do_cast_spell_if_can(guid, EBONROC_SPELL_WING_BUFFET, CastTarget::Unit(victim))
            && let Some(s) = self.ebonroc_state_mut(guid)
        {
            s.wing_buffet_timer_ms = 30_000;
        }
        // `CF_AURA_NOT_PRESENT`: only cast (and re-arm) when the
        // victim lacks the aura.
        let shadow_of_due = {
            let Some(s) = self.ebonroc_state_mut(guid) else {
                return;
            };
            if s.shadow_of_ebonroc_timer_ms < diff_ms {
                true
            } else {
                s.shadow_of_ebonroc_timer_ms -= diff_ms;
                false
            }
        };
        if shadow_of_due
            && !self.bot_has_aura(victim, EBONROC_SPELL_SHADOW_OF_EBONROC)
            && self.do_cast_spell_if_can(
                guid,
                EBONROC_SPELL_SHADOW_OF_EBONROC,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.ebonroc_state_mut(guid)
        {
            s.shadow_of_ebonroc_timer_ms = 8000;
        }
        // `IsAttackReady && !urand(0, 2)` thrash.
        // Recorded deviation (S19d, `boss_ebonroc.cpp:112`): the
        // `IsAttackReady` swing gate is unmodeled (no swing-timer seam on
        // `Map`); the supported behavior keeps the `urand` roll, so Thrash
        // procs slightly more often than the oracle.
        if self.rng.urand(0, 2) == 0 {
            self.do_cast_spell_if_can(guid, EBONROC_SPELL_THRASH, CastTarget::SelfCast);
        }
    }

    /// `firemaw_reset`.
    pub(super) fn firemaw_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.firemaw_state_mut(guid) {
            s.shadow_flame_timer_ms = 16_000;
            s.wing_buffet_timer_ms = 30_000;
            s.flame_buffet_timer_ms = 2000;
        }
    }

    /// `firemaw_aggro`.
    pub(super) fn firemaw_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_FIREMAW, IN_PROGRESS);
        self.set_in_combat_with_zone(guid);
    }

    /// `firemaw_just_died`.
    pub(super) fn firemaw_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(BWL_TYPE_FIREMAW, DONE);
    }

    /// `firemaw_just_reached_home` . dispatched (S19d).
    pub(super) fn firemaw_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(BWL_TYPE_FIREMAW, BWL_FAIL);
    }

    /// `firemaw_spell_hit` . dispatched (S19d).
    pub(super) fn firemaw_spell_hit(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != FIREMAW_SPELL_WING_BUFFET {
            return;
        }
        if !target.is_player() {
            return;
        }
        if self.threat_on(guid, target) != 0.0 {
            self.modify_threat_percent_of(guid, target, -50);
        }
    }

    /// `firemaw_update`.
    pub(super) fn firemaw_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let shadow_due = {
            let Some(s) = self.firemaw_state_mut(guid) else {
                return;
            };
            if s.shadow_flame_timer_ms < diff_ms {
                true
            } else {
                s.shadow_flame_timer_ms -= diff_ms;
                false
            }
        };
        if shadow_due
            && self.do_cast_spell_if_can(guid, FIREMAW_SPELL_SHADOW_FLAME, CastTarget::SelfCast)
            && let Some(s) = self.firemaw_state_mut(guid)
        {
            s.shadow_flame_timer_ms = 16_000;
        }
        let buffet_due = {
            let Some(s) = self.firemaw_state_mut(guid) else {
                return;
            };
            if s.wing_buffet_timer_ms < diff_ms {
                true
            } else {
                s.wing_buffet_timer_ms -= diff_ms;
                false
            }
        };
        if buffet_due
            && self.do_cast_spell_if_can(guid, FIREMAW_SPELL_WING_BUFFET, CastTarget::Unit(victim))
            && let Some(s) = self.firemaw_state_mut(guid)
        {
            s.wing_buffet_timer_ms = 30_000;
        }
        let flame_due = {
            let Some(s) = self.firemaw_state_mut(guid) else {
                return;
            };
            if s.flame_buffet_timer_ms < diff_ms {
                true
            } else {
                s.flame_buffet_timer_ms -= diff_ms;
                false
            }
        };
        if flame_due
            && self.do_cast_spell_if_can(guid, FIREMAW_SPELL_FLAME_BUFFET, CastTarget::SelfCast)
        {
            let next = self.rng.urand(1800, 3000);
            if let Some(s) = self.firemaw_state_mut(guid) {
                s.flame_buffet_timer_ms = next;
            }
        }
        // `IsAttackReady && IsNonMeleeSpellCasted(true)` thrash ;
        // the reduced active-cast check is `bot_casting_spell`.
        // Recorded deviation (S19d, `boss_firemaw.cpp:112`): the
        // `IsAttackReady` swing gate is unmodeled (no swing-timer seam);
        // the supported behavior keeps the active-cast + `urand` gates.
        if self.bot_casting_spell(guid).is_some() && self.rng.urand(0, 2) == 0 {
            self.do_cast_spell_if_can(guid, FIREMAW_SPELL_THRASH, CastTarget::SelfCast);
        }
    }

    /// `flamegor_reset`.
    pub(super) fn flamegor_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.flamegor_state_mut(guid) {
            s.shadow_flame_timer_ms = 16_000;
            s.wing_buffet_timer_ms = 30_000;
            s.frenzy_timer_ms = 10_000;
        }
    }

    /// `flamegor_aggro`.
    pub(super) fn flamegor_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_FLAMEGOR, IN_PROGRESS);
        self.set_in_combat_with_zone(guid);
    }

    /// `flamegor_just_died`.
    pub(super) fn flamegor_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(BWL_TYPE_FLAMEGOR, DONE);
    }

    /// `flamegor_just_reached_home` . dispatched (S19d).
    pub(super) fn flamegor_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(BWL_TYPE_FLAMEGOR, BWL_FAIL);
    }

    /// `flamegor_spell_hit` . dispatched (S19d).
    pub(super) fn flamegor_spell_hit(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != FLAMEGOR_SPELL_WING_BUFFET {
            return;
        }
        if !target.is_player() {
            return;
        }
        if self.threat_on(guid, target) != 0.0 {
            self.modify_threat_percent_of(guid, target, -50);
        }
    }

    /// `flamegor_update`.
    pub(super) fn flamegor_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let shadow_due = {
            let Some(s) = self.flamegor_state_mut(guid) else {
                return;
            };
            if s.shadow_flame_timer_ms < diff_ms {
                true
            } else {
                s.shadow_flame_timer_ms -= diff_ms;
                false
            }
        };
        if shadow_due
            && self.do_cast_spell_if_can(guid, FLAMEGOR_SPELL_SHADOW_FLAME, CastTarget::SelfCast)
            && let Some(s) = self.flamegor_state_mut(guid)
        {
            s.shadow_flame_timer_ms = 16_000;
        }
        let buffet_due = {
            let Some(s) = self.flamegor_state_mut(guid) else {
                return;
            };
            if s.wing_buffet_timer_ms < diff_ms {
                true
            } else {
                s.wing_buffet_timer_ms -= diff_ms;
                false
            }
        };
        if buffet_due
            && self.do_cast_spell_if_can(guid, FLAMEGOR_SPELL_WING_BUFFET, CastTarget::Unit(victim))
            && let Some(s) = self.flamegor_state_mut(guid)
        {
            s.wing_buffet_timer_ms = 30_000;
        }
        let frenzy_due = {
            let Some(s) = self.flamegor_state_mut(guid) else {
                return;
            };
            if s.frenzy_timer_ms < diff_ms {
                true
            } else {
                s.frenzy_timer_ms -= diff_ms;
                false
            }
        };
        if frenzy_due
            && self.do_cast_spell_if_can(guid, FLAMEGOR_SPELL_FRENZY, CastTarget::SelfCast)
        {
            self.do_script_text(FLAMEGOR_EMOTE_FRENZY, guid, None, -1);
            if let Some(s) = self.flamegor_state_mut(guid) {
                s.frenzy_timer_ms = 10_000;
            }
        }
        // `IsAttackReady && !urand(0, 2)` thrash.
        // Recorded deviation (S19d, `boss_flamegor.cpp:112`): the
        // `IsAttackReady` swing gate is unmodeled (no swing-timer seam);
        // the supported behavior keeps the `urand` roll.
        if self.rng.urand(0, 2) == 0 {
            self.do_cast_spell_if_can(guid, FLAMEGOR_SPELL_THRASH, CastTarget::SelfCast);
        }
    }

    /// `nefarian_reset`.
    pub(super) fn nefarian_reset(&mut self, guid: ObjectGuid) {
        let shadow_flame = self.rng.urand(18_000, 25_000);
        let roar = self.rng.urand(25_000, 30_000);
        let cleave = self.rng.urand(7000, 10_000);
        let class_call = self.rng.urand(25_000, 35_000);
        // Recorded deviation (S19d, `boss_nefarian.cpp:111`): the
        // `GetMapId != MAP_BLACKWING_LAIR` ctor gate is unmodeled (this lane
        // only serves map 469); the supported behavior always runs the
        // BWL-transition init.
        if let Some(s) = self.nefarian_state_mut(guid) {
            s.shadow_flame_timer_ms = shadow_flame;
            s.bellowing_roar_timer_ms = roar;
            s.veil_of_shadow_timer_ms = 15_000;
            s.cleave_timer_ms = cleave;
            s.tail_lash_timer_ms = 10_000;
            s.class_call_timer_ms = class_call;
            s.phase3 = false;
            s.warrior_stance = false;
            s.transition_stage = 0;
            s.transition_timer_ms = 100;
            s.possible_calls = vec![
                (NEFARIAN_CLASS_WARRIOR, NEFARIAN_SAY_WARRIOR),
                (NEFARIAN_CLASS_PALADIN, NEFARIAN_SAY_PALADIN),
                (NEFARIAN_CLASS_HUNTER, NEFARIAN_SAY_HUNTER),
                (NEFARIAN_CLASS_ROGUE, NEFARIAN_SAY_ROGUE),
                (NEFARIAN_CLASS_PRIEST, NEFARIAN_SAY_PRIEST),
                (NEFARIAN_CLASS_SHAMAN, NEFARIAN_SAY_SHAMAN),
                (NEFARIAN_CLASS_MAGE, NEFARIAN_SAY_MAGE),
                (NEFARIAN_CLASS_WARLOCK, NEFARIAN_SAY_WARLOCK),
                (NEFARIAN_CLASS_DRUID, NEFARIAN_SAY_DRUID),
            ];
        }
    }

    /// `nefarian_killed_unit`: 1-in-5 slay yell.
    pub(super) fn nefarian_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if self.rng.urand(0, 4) != 0 {
            return;
        }
        self.do_script_text(NEFARIAN_SAY_SLAY, guid, Some(victim), -1);
    }

    /// `nefarian_just_died`.
    pub(super) fn nefarian_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(NEFARIAN_SAY_DEATH, guid, None, -1);
        self.instance_set_data(BWL_TYPE_NEFARIAN, DONE);
    }

    /// `nefarian_enter_evade`: pre-base work ONLY
    /// (the dispatcher calls reset after).
    pub(super) fn nefarian_enter_evade(&mut self, guid: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_NEFARIAN, BWL_FAIL);
        if let Some(nefarius) = self.instance_get_data64(BWL_DATA_NEFARIUS_GUID) {
            self.enter_evade_mode(nefarius);
        }
        // `delete_later` self-removal: despawn, no respawn (Razorgore
        // precedent).
        self.despawn_creature_now(guid, u32::MAX);
    }

    /// `nefarian_just_summoned`.
    pub(super) fn nefarian_just_summoned(&mut self, _guid: ObjectGuid, created: ObjectGuid) {
        self.set_in_combat_with_zone(created);
    }

    /// `nefarian_movement_inform`.
    pub(super) fn nefarian_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        match point_id {
            1 => {
                self.creature_move_point(
                    guid,
                    2,
                    Position::new(-7495.964, -1252.402, 476.795, 0.0),
                    crate::motion::MOVE_FORCE_DESTINATION,
                    17.0,
                    0.0,
                );
                if let Some(s) = self.nefarian_state_mut(guid) {
                    s.transition_timer_ms = 0;
                }
            }
            2 => {
                // `MoveIdle`.
                self.creature_move_idle(guid);
                if let Some(s) = self.nefarian_state_mut(guid) {
                    s.transition_timer_ms = 100;
                }
            }
            _ => {}
        }
    }

    /// `nefarian_handle_class_call` . Returns whether a
    /// living player of the class was found; sets `warrior_stance`.
    fn nefarian_handle_class_call(&mut self, guid: ObjectGuid, class: u8) -> bool {
        if class == 0 {
            return false;
        }
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        let mut found = false;
        for player in players {
            if !self.unit_is_alive(player) {
                continue;
            }
            // Implemented in part (S19d, `boss_nefarian.cpp:191-193`): class
            // readout via `unit_class_of`. Recorded deviation: the
            // `IsGameMaster` screen is unmodeled (no GM-flag seam), so all
            // alive players are eligible.
            let player_class: u8 = self.unit_class_of(player) as u8;
            if player_class != class {
                continue;
            }
            found = true;
            match class {
                NEFARIAN_CLASS_WARRIOR => {
                    self.apply_aura_by_id(guid, NEFARIAN_SPELL_WARRIOR, player);
                }
                NEFARIAN_CLASS_PALADIN => {
                    let _ = self.cast_spell(
                        player,
                        NEFARIAN_SPELL_PALADIN,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                }
                NEFARIAN_CLASS_HUNTER => {
                    let _ = self.cast_spell(
                        player,
                        NEFARIAN_SPELL_HUNTER,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                }
                NEFARIAN_CLASS_ROGUE => {
                    let _ = self.cast_spell(
                        player,
                        NEFARIAN_SPELL_ROGUE,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                }
                NEFARIAN_CLASS_PRIEST => self.apply_aura_by_id(guid, NEFARIAN_SPELL_PRIEST, player),
                NEFARIAN_CLASS_SHAMAN => self.apply_aura_by_id(guid, NEFARIAN_SPELL_SHAMAN, player),
                NEFARIAN_CLASS_MAGE => {
                    let _ = self.cast_spell(
                        player,
                        NEFARIAN_SPELL_MAGE,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                }
                NEFARIAN_CLASS_WARLOCK => {
                    let _ = self.cast_spell(
                        player,
                        NEFARIAN_SPELL_WARLOCK,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                }
                NEFARIAN_CLASS_DRUID => self.apply_aura_by_id(guid, NEFARIAN_SPELL_DRUID, player),
                _ => {}
            }
        }
        let warrior = found && class == NEFARIAN_CLASS_WARRIOR;
        if let Some(s) = self.nefarian_state_mut(guid) {
            s.warrior_stance = warrior;
        }
        found
    }

    /// `nefarian_update`.
    #[allow(clippy::cast_possible_truncation)] // `pool.len as u32` class pick
    #[allow(clippy::too_many_lines)]
    pub(super) fn nefarian_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Landing transition : runs before (and without) the
        // drive; `<= diff` semantics with the stage bump after the switch.
        let (timer, done) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Nefarian(s)) => {
                    Some((s.transition_timer_ms, s.transition_done))
                }
                _ => None,
            })
            .unwrap_or((0, true));
        if timer != 0 && !done {
            let stage = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Nefarian(s)) => Some(s.transition_stage),
                    _ => None,
                })
                .unwrap_or(0);
            if timer <= diff_ms {
                match stage {
                    0 => {
                        if let Some(ai) = self.ai.get_mut(&guid) {
                            ai.combat_movement = false;
                        }
                        self.set_in_combat_with_zone(guid);
                        // `set_fly(true)`.
                        self.unit_set_fly(guid, true);
                        self.do_script_text(NEFARIAN_SAY_AGGRO, guid, None, -1);
                        self.creature_move_point(
                            guid,
                            1,
                            Position::new(-7449.145, -1320.647, 476.795, 0.0),
                            0,
                            0.0,
                            0.0,
                        );
                        // `MonsterMoveWithSpeed` raw push after the `MovePoint`
                        // (`boss_nefarian.cpp:268` issues both).
                        self.monster_move_with_speed(
                            guid,
                            Position::new(-7449.145, -1320.647, 476.795, -10.0),
                            17.0,
                            crate::motion::MOVE_FORCE_DESTINATION,
                        );
                        if let Some(s) = self.nefarian_state_mut(guid) {
                            s.transition_timer_ms = 0;
                        }
                    }
                    1 => {
                        // `set_fly(false)`.
                        self.unit_set_fly(guid, false);
                        self.do_script_text(NEFARIAN_SAY_SHADOWFLAME, guid, None, -1);
                        self.handle_emote_command(guid, NEFARIAN_EMOTE_LAND);
                        if let Some(s) = self.nefarian_state_mut(guid) {
                            s.transition_timer_ms = 1000;
                        }
                    }
                    2 => {
                        self.set_walk(guid, true);
                        self.cancel_aura(guid, NEFARIAN_SPELL_HOVER);
                        if let Some(target) = self.unit_victim(guid) {
                            self.creature_move_chase(guid, target, 0.0, 0.0);
                            if let Some(ai) = self.ai.get_mut(&guid) {
                                ai.combat_movement = true;
                            }
                            let _ = self.cast_spell(
                                guid,
                                NEFARIAN_SPELL_SHADOWFLAME_PASSIV,
                                CastTarget::Unit(target),
                                CastOptions {
                                    triggered: true,
                                    skip_known: true,
                                    ..Default::default()
                                },
                            );
                        }
                        if let Some(s) = self.nefarian_state_mut(guid) {
                            s.transition_done = true;
                        }
                    }
                    _ => {}
                }
                if let Some(s) = self.nefarian_state_mut(guid) {
                    s.transition_stage = s.transition_stage.saturating_add(1);
                }
            } else if let Some(s) = self.nefarian_state_mut(guid) {
                s.transition_timer_ms -= diff_ms;
            }
        }
        let done = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Nefarian(s)) => Some(s.transition_done),
                _ => None,
            })
            .unwrap_or(true);
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if !done {
            return;
        }
        let shadow_due = {
            let Some(s) = self.nefarian_state_mut(guid) else {
                return;
            };
            if s.shadow_flame_timer_ms < diff_ms {
                true
            } else {
                s.shadow_flame_timer_ms -= diff_ms;
                false
            }
        };
        if shadow_due
            && self.do_cast_spell_if_can(guid, NEFARIAN_SPELL_SHADOWFLAME, CastTarget::SelfCast)
        {
            let next = self.rng.urand(18_000, 25_000);
            if let Some(s) = self.nefarian_state_mut(guid) {
                s.shadow_flame_timer_ms = next;
            }
        }
        let roar_due = {
            let Some(s) = self.nefarian_state_mut(guid) else {
                return;
            };
            if s.bellowing_roar_timer_ms < diff_ms {
                true
            } else {
                s.bellowing_roar_timer_ms -= diff_ms;
                false
            }
        };
        if roar_due
            && self.do_cast_spell_if_can(guid, NEFARIAN_SPELL_BELLOWING_ROAR, CastTarget::SelfCast)
        {
            let next = self.rng.urand(25_000, 30_000);
            if let Some(s) = self.nefarian_state_mut(guid) {
                s.bellowing_roar_timer_ms = next;
            }
        }
        let veil_due = {
            let Some(s) = self.nefarian_state_mut(guid) else {
                return;
            };
            if s.veil_of_shadow_timer_ms < diff_ms {
                true
            } else {
                s.veil_of_shadow_timer_ms -= diff_ms;
                false
            }
        };
        if veil_due
            && self.do_cast_spell_if_can(
                guid,
                NEFARIAN_SPELL_VEIL_OF_SHADOW,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(10_000, 15_000);
            if let Some(s) = self.nefarian_state_mut(guid) {
                s.veil_of_shadow_timer_ms = next;
            }
        }
        let cleave_due = {
            let Some(s) = self.nefarian_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if cleave_due
            && self.do_cast_spell_if_can(guid, NEFARIAN_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(7000, 10_000);
            if let Some(s) = self.nefarian_state_mut(guid) {
                s.cleave_timer_ms = next;
            }
        }
        let lash_due = {
            let Some(s) = self.nefarian_state_mut(guid) else {
                return;
            };
            if s.tail_lash_timer_ms < diff_ms {
                true
            } else {
                s.tail_lash_timer_ms -= diff_ms;
                false
            }
        };
        if lash_due
            && self.do_cast_spell_if_can(guid, NEFARIAN_SPELL_TAIL_LASH, CastTarget::SelfCast)
        {
            let next = self.rng.urand(4000, 8000);
            if let Some(s) = self.nefarian_state_mut(guid) {
                s.tail_lash_timer_ms = next;
            }
        }
        // Class call : re-arms only when a living player of the
        // picked class exists; otherwise that class is dropped from the pool.
        let class_due = {
            let Some(s) = self.nefarian_state_mut(guid) else {
                return;
            };
            if s.class_call_timer_ms < diff_ms {
                true
            } else {
                s.class_call_timer_ms -= diff_ms;
                false
            }
        };
        if class_due {
            let pool = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Nefarian(s)) => Some(s.possible_calls.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            if !pool.is_empty() {
                let idx = self.rng.urand(0, pool.len() as u32 - 1) as usize;
                let (class, yell) = pool[idx];
                if self.nefarian_handle_class_call(guid, class) {
                    self.do_script_text(yell, guid, None, -1);
                    let next = self.rng.urand(25_000, 35_000);
                    if let Some(s) = self.nefarian_state_mut(guid) {
                        s.class_call_timer_ms = next;
                    }
                } else if let Some(s) = self.nefarian_state_mut(guid) {
                    s.possible_calls.remove(idx);
                }
            }
        }
        // Phase 3 below 20% : self-cast, triggered.
        let phase3 = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Nefarian(s)) if s.phase3),
        );
        if !phase3 && self.creature_health_percent(guid) < 20.0 {
            if let Some(s) = self.nefarian_state_mut(guid) {
                s.phase3 = true;
            }
            self.do_script_text(NEFARIAN_SAY_RAISE_SKELETONS, guid, None, -1);
            let _ = self.cast_spell(
                guid,
                NEFARIAN_SPELL_RAISE_DRAKONID,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        // `DoMeleeAttackIfReady` ticks globally; only the windfury bonus
        // roll is implemented.
        if self.bot_has_aura(guid, NEFARIAN_SPELL_WINDFURY_PASSIVE)
            && !self.bot_has_aura(guid, NEFARIAN_SPELL_WINDFURY)
            && self.rng.urand(0, 4) == 0
        {
            let _ = self.cast_spell(
                guid,
                NEFARIAN_SPELL_WINDFURY,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `corrupted_totem_reset`: entry/HP come from the
    /// ctor.
    pub(super) fn corrupted_totem_reset(&mut self, guid: ObjectGuid) {
        // Implemented (S19d, `boss_nefarian.cpp:392-402`): entry readout plus
        // the rolled max/health.
        if let Some(entry) = self.object_entry(guid) {
            if let Some(s) = self.corrupted_totem_state_mut(guid) {
                s.creature_entry = entry;
            }
        }
        let hp = self.rng.urand(200, 2000);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_MAXHEALTH), hp);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), hp);
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        // ROOT does not gate Rust motion yet and the relies on root to
        // hold the totem still: stop alongside (herod-whirlwind pattern).
        self.stop_moving(guid);
        if !self.bot_has_aura(guid, TOTEM_SPELL_ROOT_SELF) {
            self.apply_aura_by_id(guid, TOTEM_SPELL_ROOT_SELF, guid);
        }
        self.apply_aura_by_id(guid, TOTEM_SPELL_AVOIDANCE, guid);
        if let Some(s) = self.corrupted_totem_state_mut(guid) {
            s.check_timer_ms = 1000;
        }
    }

    /// `corrupted_totem_aggro`.
    pub(super) fn corrupted_totem_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `corrupted_totem_just_died`.
    pub(super) fn corrupted_totem_just_died(&mut self, guid: ObjectGuid) {
        let entry = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::CorruptedTotem(s)) => Some(s.creature_entry),
                _ => None,
            })
            .unwrap_or(0);
        let aura = match entry {
            TOTEM_NPC_STONESKIN_VI => TOTEM_SPELL_STONESKIN,
            TOTEM_NPC_HEALING_STREAM_V => TOTEM_SPELL_HEALING_STREAM,
            TOTEM_NPC_WINDFURY_III => NEFARIAN_SPELL_WINDFURY_PASSIVE,
            _ => 0,
        };
        if aura != 0 {
            self.corrupted_totem_set_aura(guid, false, aura);
        }
    }

    /// `corrupted_totem_set_aura`.
    fn corrupted_totem_set_aura(&mut self, guid: ObjectGuid, on: bool, spell_id: u32) {
        let center = self.object_position(guid).unwrap_or_default();
        let mut mobs: Vec<ObjectGuid> = Vec::new();
        for entry in [
            BWL_NPC_NEFARIAN,
            TOTEM_NPC_BONE_CONSTRUCT,
            TOTEM_NPC_BRONZE_DRAKANOID,
            TOTEM_NPC_BLUE_DRAKANOID,
            TOTEM_NPC_RED_DRAKANOID,
            TOTEM_NPC_GREEN_DRAKANOID,
            TOTEM_NPC_BLACK_DRAKANOID,
            TOTEM_NPC_CHROMATIC_DRAKANOID,
        ] {
            mobs.extend(self.creatures.values().filter_map(|c| {
                if c.info.entry != entry || !c.unit.is_alive() {
                    return None;
                }
                let d = crate::visibility::dist3d(c.unit.world.position(), center);
                if d <= 55.0 { Some(c.unit.guid()) } else { None }
            }));
        }
        let alive = self.unit_is_alive(guid);
        for mob in mobs {
            if on && alive {
                let near = match (self.unit_position(guid), self.unit_position(mob)) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        let dz = a.z - b.z;
                        (dx * dx + dy * dy + dz * dz).sqrt() <= 40.0
                    }
                    _ => false,
                };
                if near {
                    if !self.bot_has_aura(mob, spell_id) {
                        // `CastCustomSpell` damage/bonus arms.
                        let custom: [Option<i32>; 3] = match spell_id {
                            TOTEM_SPELL_STONESKIN => [Some(-310), None, None],
                            TOTEM_SPELL_HEALING_STREAM => [Some(14_000), None, None],
                            _ => [None, None, None],
                        };
                        if custom == [None, None, None] {
                            self.apply_aura_by_id(mob, spell_id, mob);
                        } else {
                            let _ = self.cast_spell(
                                mob,
                                spell_id,
                                CastTarget::Unit(mob),
                                CastOptions {
                                    triggered: true,
                                    skip_known: true,
                                    custom_base_points: custom,
                                    ..Default::default()
                                },
                            );
                        }
                    }
                } else {
                    self.cancel_aura(mob, spell_id);
                }
            } else {
                self.cancel_aura(mob, spell_id);
            }
        }
    }

    /// `corrupted_totem_update`.
    pub(super) fn corrupted_totem_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.bot_has_aura(guid, TOTEM_SPELL_ROOT_SELF) {
            self.apply_aura_by_id(guid, TOTEM_SPELL_ROOT_SELF, guid);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = victim;
        let entry = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::CorruptedTotem(s)) => Some(s.creature_entry),
                _ => None,
            })
            .unwrap_or(0);
        // Fire nova totem: aura once, then `DeleteLater`.
        if entry == TOTEM_NPC_FIRE_NOVA_V {
            let added = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::CorruptedTotem(s)) => Some(s.aura_added),
                    _ => None,
                })
                .unwrap_or(true);
            if !added {
                self.apply_aura_by_id(guid, TOTEM_SPELL_FIRE_NOVA, guid);
                if let Some(s) = self.corrupted_totem_state_mut(guid) {
                    s.aura_added = true;
                }
                // `delete_later`: despawn, no respawn.
                self.despawn_creature_now(guid, u32::MAX);
                return;
            }
        }
        let add_aura = match entry {
            TOTEM_NPC_STONESKIN_VI => TOTEM_SPELL_STONESKIN,
            TOTEM_NPC_HEALING_STREAM_V => TOTEM_SPELL_HEALING_STREAM,
            TOTEM_NPC_WINDFURY_III => NEFARIAN_SPELL_WINDFURY_PASSIVE,
            _ => 0,
        };
        if add_aura == 0 {
            return;
        }
        let due = {
            let Some(s) = self.corrupted_totem_state_mut(guid) else {
                return;
            };
            if s.check_timer_ms < diff_ms {
                s.check_timer_ms = 1000;
                true
            } else {
                s.check_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.corrupted_totem_set_aura(guid, true, add_aura);
        }
    }

    /// `razorgore_reset` . The ctor `SetUseAiAtControl` is bind-time work
    /// (S19d: `for_script` has no map at bind time, so the supported behavior
    /// keeps the flag at its default; recorded deviation).
    pub(super) fn razorgore_reset(&mut self, guid: ObjectGuid) {
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = true;
        }
        if let Some(s) = self.razorgore_state_mut(guid) {
            s.cleave_timer_ms = 9000;
            s.war_stomp_timer_ms = 22_000;
            s.conflagration_timer_ms = 12_000;
            s.fireball_volley_timer_ms = 7000;
            s.out_of_reach_timer_ms = 10_000;
            s.init_timer_ms = 5000;
            s.evade_troops_timer_ms = 5000;
        }
    }

    /// `razorgore_spell_hit` . dispatched (S19d).
    pub(super) fn razorgore_spell_hit(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == RAZORGORE_SPELL_WARSTOMP {
            self.modify_threat_percent_of(guid, target, -30);
        }
    }

    /// `razorgore_attack_start`: charm-command attack
    /// bypasses the `ScriptedAI` form. dispatched (S19d).
    pub(super) fn razorgore_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        // Recorded deviation (S19d, `boss_razorgore.cpp:586-598`): the charm
        // command-attack path (charmer-gated target screen) is unmodeled (no
        // charmer-guid seam); the supported behavior is the plain
        // `attack_start`.
        self.attack_start(guid, victim);
    }

    /// `razorgore_enter_combat` (`EnterCombat`, not
    /// `Aggro`). dispatched (S19d).
    pub(super) fn razorgore_enter_combat(&mut self, guid: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_RAZORGORE, IN_PROGRESS);
        if let Some(trigger) = self.instance_get_data64(BWL_DATA_TRIGGER_GUID) {
            // `set_u_int64_value(UNIT_FIELD_CHANNEL_OBJECT, 0)`.
            let _ = self.object_set_u64_value(
                trigger,
                u32::from(offsets::UNIT_FIELD_CHANNEL_OBJECT),
                0,
            );
            let _ = self.object_set_field(trigger, u32::from(offsets::UNIT_CHANNEL_SPELL), 0);
        }
        self.set_in_combat_with_zone(guid);
    }

    /// `razorgore_mort_phase_un`: wipe the raid with
    /// `SPELL_EXPLOSION`, fail the instance, respawn and reset the room.
    fn razorgore_mort_phase_un(&mut self, guid: ObjectGuid) {
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            if self.unit_is_alive(player) {
                let _ = self.cast_spell(
                    player,
                    RAZORGORE_SPELL_EXPLOSION,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
        }
        self.instance_set_data(BWL_TYPE_RAZORGORE, BWL_FAIL);
        // `Respawn` self-respawn : Razorgore is alive here,
        // so the re-materialization is a no-op by helper contract.
        self.respawn_creature(guid);
        self.razorgore_situation_initiale(guid);
    }

    /// `razorgore_just_died`.
    pub(super) fn razorgore_just_died(&mut self, guid: ObjectGuid) {
        // `GetData64(DATA_EGG) == DONE`: the egg slot has no ObjectGuid form;
        // the instance implementation tracks it as `how_egg >= EGGS_COUNT`.
        let eggs_done = self
            .blackwing_lair()
            .is_some_and(|s| s.how_egg >= BWL_EGGS_COUNT);
        if eggs_done {
            self.instance_set_data(BWL_TYPE_RAZORGORE, DONE);
            return;
        }
        self.razorgore_mort_phase_un(guid);
    }

    /// `razorgore_just_reached_home` . dispatched (S19d).
    pub(super) fn razorgore_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_RAZORGORE, BWL_FAIL);
        self.razorgore_situation_initiale(guid);
        self.do_script_text(RAZORGORE_SAY_FREE, guid, None, -1);
    }

    /// `razorgore_situation_initiale`.
    fn razorgore_situation_initiale(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.razorgore_state_mut(guid) {
            s.init_done = true;
        }
        if self.instance_get_data(BWL_TYPE_RAZORGORE) != Some(IN_PROGRESS) {
            // Delete the phase-1 packs : `delete_later`
            // each in 250yd; never respawn (no death timer staged).
            let center = self.object_position(guid).unwrap_or_default();
            for entry in [
                RAZORGORE_NPC_LEGIONNAIRE,
                RAZORGORE_NPC_MAGE,
                RAZORGORE_NPC_DRAGONSPAWN,
            ] {
                for pack in self.creatures_with_entry_in_radius(entry, center, 250.0) {
                    self.despawn_creature_now(pack, u32::MAX);
                }
            }
            if let Some(orb) = self.instance_get_data64(BWL_DATA_ORB_DOMINATION_GUID) {
                let orb_pos = self.object_position(orb).unwrap_or_default();
                if let Some(trigger) = self.instance_get_data64(BWL_DATA_TRIGGER_GUID) {
                    self.enter_evade_mode(trigger);
                    // Trigger channel :
                    // channel back to Razorgore, possess visual, invisible
                    // model, unselectable.
                    let _ = self.object_set_u64_value(
                        trigger,
                        u32::from(offsets::UNIT_FIELD_CHANNEL_OBJECT),
                        guid.raw(),
                    );
                    let _ = self.object_set_field(
                        trigger,
                        u32::from(offsets::UNIT_CHANNEL_SPELL),
                        RAZORGORE_SPELL_POSSESS_VISUAL,
                    );
                    let _ = self.unit_set_display_id(trigger, RAZORGORE_MODEL_INVISIBLE);
                    let _ = self.object_add_flag(
                        trigger,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        RAZORGORE_UNIT_FLAG_NOT_SELECTABLE,
                    );
                } else if let Some(summoned) = self.summon_creature(
                    BWL_NPC_ORB_OF_DOMINATION,
                    orb_pos,
                    guid,
                    RAZORGORE_TEMPSUMMON_MANUAL_DESPAWN,
                    86_400_000,
                ) {
                    // Same channel/display/flag writes on the fresh
                    // summon.
                    let _ = self.object_set_u64_value(
                        summoned,
                        u32::from(offsets::UNIT_FIELD_CHANNEL_OBJECT),
                        guid.raw(),
                    );
                    let _ = self.object_set_field(
                        summoned,
                        u32::from(offsets::UNIT_CHANNEL_SPELL),
                        RAZORGORE_SPELL_POSSESS_VISUAL,
                    );
                    let _ = self.unit_set_display_id(summoned, RAZORGORE_MODEL_INVISIBLE);
                    let _ = self.object_add_flag(
                        summoned,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        RAZORGORE_UNIT_FLAG_NOT_SELECTABLE,
                    );
                }
            }
            // Respawn the guards/controller : dead ones
            // return now; the controller channels `SPELL_POSSESS`.
            for entry in [BWL_NPC_BLACKWING_GUARDSMAN, BWL_NPC_GRETHOK_THE_CONTROLLER] {
                for guard in self.creatures_with_entry_in_radius(entry, center, 150.0) {
                    if !self.unit_is_alive(guard) {
                        self.respawn_creature(guard);
                    }
                    if entry == BWL_NPC_GRETHOK_THE_CONTROLLER {
                        let _ = self.object_set_field(
                            guard,
                            u32::from(offsets::UNIT_CHANNEL_SPELL),
                            RAZORGORE_SPELL_POSSESS,
                        );
                    }
                }
            }
            // Orb `RemoveFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)`
            //.
            if let Some(orb) = self.instance_get_data64(BWL_DATA_ORB_DOMINATION_GUID) {
                let flags = self.object_get_field(orb, offsets::GAMEOBJECT_FLAGS);
                let _ = self.object_set_field(
                    orb,
                    u32::from(offsets::GAMEOBJECT_FLAGS),
                    flags & !RAZORGORE_GO_FLAG_NO_INTERACT,
                );
            }
        }
        // `GetRespawnCoord` + `NearTeleportTo` home snap.
        self.teleport_home(guid);
    }

    /// `razorgore_evade_troops`.
    fn razorgore_evade_troops(&mut self, guid: ObjectGuid) {
        let center = self.object_position(guid).unwrap_or_default();
        let mut troops: Vec<ObjectGuid> = Vec::new();
        for entry in [
            RAZORGORE_NPC_LEGIONNAIRE,
            RAZORGORE_NPC_MAGE,
            RAZORGORE_NPC_DRAGONSPAWN,
        ] {
            troops.extend(self.creatures.values().filter_map(|c| {
                if c.info.entry != entry {
                    return None;
                }
                let d = crate::visibility::dist3d(c.unit.world.position(), center);
                if d <= 250.0 {
                    Some(c.unit.guid())
                } else {
                    None
                }
            }));
        }
        for troop in troops {
            if self.unit_is_alive(troop) {
                self.enter_evade_mode(troop);
            }
        }
    }

    /// `razorgore_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn razorgore_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Implemented (S19d, `boss_razorgore.cpp:248`): possessed Razorgore
        // runs the melee drive only (no spells).
        let possessed = self
            .unit_base(guid)
            .is_some_and(|u| u.has_unit_state(mangos_entities::unit::UNIT_STATE_POSSESSED));
        if possessed {
            let _ = self.script_combat_drive(guid, true);
            return;
        }
        let init = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Razorgore(s)) => Some(s.init_done),
                _ => None,
            })
            .unwrap_or(false);
        if !init {
            let due = {
                let Some(s) = self.razorgore_state_mut(guid) else {
                    return;
                };
                if s.init_timer_ms < diff_ms {
                    true
                } else {
                    s.init_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.razorgore_situation_initiale(guid);
            }
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Backup troop evade once the eggs are gone (`<=`).
        let eggs_done = self
            .blackwing_lair()
            .is_some_and(|s| s.how_egg >= BWL_EGGS_COUNT);
        if eggs_done {
            let pending = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Razorgore(s)) => Some(s.evade_troops_timer_ms),
                    _ => None,
                })
                .unwrap_or(0);
            if pending != 0 {
                if pending <= diff_ms {
                    self.razorgore_evade_troops(guid);
                    if let Some(s) = self.razorgore_state_mut(guid) {
                        s.evade_troops_timer_ms = 0;
                    }
                } else if let Some(s) = self.razorgore_state_mut(guid) {
                    s.evade_troops_timer_ms -= diff_ms;
                }
            }
        }
        // 1.8+ out-of-reach summon (`boss_razorgore.cpp:280-294`, patch
        // gate statically true on 1.12): `CantPathToVictim`
        // (`Unit.cpp:3040`) = victim held + top generator is a chase +
        // chase unreadable; on fire the `TryToCast(...,
        // CF_TRIGGERED, 100)` is a triggered summon cast
        // (`Creature.cpp:3800-3894`, uiChance 100 always attempts).
        if self.unit_victim(guid).is_some()
            && self.motion_type_of(guid) == crate::motion::CHASE_MOTION_TYPE
            && !self.chase_reachable_of(guid)
        {
            let out_of_reach_due = {
                let Some(s) = self.razorgore_state_mut(guid) else {
                    return;
                };
                if s.out_of_reach_timer_ms < diff_ms {
                    true
                } else {
                    s.out_of_reach_timer_ms -= diff_ms;
                    false
                }
            };
            if out_of_reach_due {
                if let Some(victim) = self.unit_victim(guid) {
                    if self.cast_spell(
                        guid,
                        RAZORGORE_SPELL_SUMMON_PLAYER,
                        CastTarget::Unit(victim),
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    ) == CastOutcome::Started
                        && let Some(s) = self.razorgore_state_mut(guid)
                    {
                        s.out_of_reach_timer_ms = 10_000;
                    }
                }
            }
        }
        let cleave_due = {
            let Some(s) = self.razorgore_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if cleave_due
            && self.do_cast_spell_if_can(guid, RAZORGORE_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(5000, 10_000);
            if let Some(s) = self.razorgore_state_mut(guid) {
                s.cleave_timer_ms = next;
            }
        }
        let stomp_due = {
            let Some(s) = self.razorgore_state_mut(guid) else {
                return;
            };
            if s.war_stomp_timer_ms < diff_ms {
                true
            } else {
                s.war_stomp_timer_ms -= diff_ms;
                false
            }
        };
        if stomp_due
            && self.do_cast_spell_if_can(guid, RAZORGORE_SPELL_WARSTOMP, CastTarget::SelfCast)
        {
            let next = self.rng.urand(25_000, 45_000);
            if let Some(s) = self.razorgore_state_mut(guid) {
                s.war_stomp_timer_ms = next;
            }
        }
        let volley_due = {
            let Some(s) = self.razorgore_state_mut(guid) else {
                return;
            };
            if s.fireball_volley_timer_ms < diff_ms {
                true
            } else {
                s.fireball_volley_timer_ms -= diff_ms;
                false
            }
        };
        if volley_due
            && self.do_cast_spell_if_can(
                guid,
                RAZORGORE_SPELL_FIREBALL_VOLLEY,
                CastTarget::SelfCast,
            )
        {
            let next = self.rng.urand(15_000, 20_000);
            if let Some(s) = self.razorgore_state_mut(guid) {
                s.fireball_volley_timer_ms = next;
            }
        }
        let confl_due = {
            let Some(s) = self.razorgore_state_mut(guid) else {
                return;
            };
            if s.conflagration_timer_ms < diff_ms {
                true
            } else {
                s.conflagration_timer_ms -= diff_ms;
                false
            }
        };
        if confl_due
            && self.do_cast_spell_if_can(guid, RAZORGORE_SPELL_CONFLAGRATION, CastTarget::SelfCast)
        {
            let next = self.rng.urand(15_000, 25_000);
            if let Some(s) = self.razorgore_state_mut(guid) {
                s.conflagration_timer_ms = next;
            }
        }
    }

    /// `trigger_orb_reset`.
    pub(super) fn trigger_orb_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.trigger_orb_state_mut(guid) {
            s.pop_timer_ms = 45_000;
            s.razorgore_phase = true;
            s.combat_started = false;
            s.possesseur_guid = ObjectGuid::EMPTY;
        }
    }

    /// `trigger_orb_phase_switch`.
    fn trigger_orb_phase_switch(&mut self, guid: ObjectGuid) {
        // Flee the phase-1 packs.
        let center = self.object_position(guid).unwrap_or_default();
        let mut packs: Vec<ObjectGuid> = Vec::new();
        for entry in [
            RAZORGORE_NPC_LEGIONNAIRE,
            RAZORGORE_NPC_MAGE,
            RAZORGORE_NPC_DRAGONSPAWN,
        ] {
            packs.extend(self.creatures.values().filter_map(|c| {
                if c.info.entry != entry {
                    return None;
                }
                let d = crate::visibility::dist3d(c.unit.world.position(), center);
                if d <= 250.0 {
                    Some(c.unit.guid())
                } else {
                    None
                }
            }));
        }
        for pack in packs {
            if !self.unit_is_alive(pack) {
                continue;
            }
            // Flee emote : broadcast-text
            // `EMOTE_FLEE`: on the pack member (row present in
            // test DB; missing rows stay silent, same as before).
            self.do_script_text(RAZORGORE_EMOTE_FLEE, pack, Some(pack), -1);
            if let Some(c) = self.creatures.get_mut(&pack) {
                c.home_position = Position::new(-7555.55, -1025.16, 408.491_4, 0.65);
            }
            let mask = BWL_UNIT_FLAG_IMMUNE_TO_NPC
                | BWL_UNIT_FLAG_SPAWNING
                | RAZORGORE_UNIT_FLAG_PACIFIED
                | RAZORGORE_UNIT_FLAG_SILENCED;
            let flags = self.object_get_field(pack, offsets::UNIT_FIELD_FLAGS);
            let _ = self.object_set_field(pack, u32::from(offsets::UNIT_FIELD_FLAGS), flags | mask);
            self.enter_evade_mode(pack);
        }
        // Implemented (S19d): channel-object/channel-spell clear on self
        // (same seam as `razorgore_enter_combat`).
        let _ = self.object_set_u64_value(guid, u32::from(offsets::UNIT_FIELD_CHANNEL_OBJECT), 0);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_CHANNEL_SPELL), 0);
        if let Some(s) = self.trigger_orb_state_mut(guid) {
            s.razorgore_phase = false;
        }
        if let Some(orb) = self.instance_get_data64(BWL_DATA_ORB_DOMINATION_GUID) {
            let flags = self.object_get_field(orb, offsets::GAMEOBJECT_FLAGS);
            let _ = self.object_set_field(
                orb,
                u32::from(offsets::GAMEOBJECT_FLAGS),
                flags | RAZORGORE_GO_FLAG_NO_INTERACT,
            );
        }
        // Restore Razorgore onto the possessor.
        if let Some(razorgore) = self.instance_get_data64(BWL_DATA_RAZORGORE_GUID) {
            // `SetCombatMovement(true)`.
            if let Some(ai) = self.ai.get_mut(&razorgore) {
                ai.combat_movement = true;
            }
            self.do_reset_threat(razorgore);
            let possesseur = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::TriggerOrbOfCommand(s)) => Some(s.possesseur_guid),
                    _ => None,
                })
                .unwrap_or(ObjectGuid::EMPTY);
            if !possesseur.is_empty() && self.unit_is_alive(possesseur) {
                self.attack_start(razorgore, possesseur);
                self.creature_move_chase(razorgore, possesseur, 0.0, 0.0);
                self.add_threat(razorgore, possesseur, 1_000_000.0);
            }
            self.set_in_combat_with_zone(razorgore);
        }
        // `delete_later` self-removal : despawn, no respawn.
        self.despawn_creature_now(guid, u32::MAX);
    }

    /// `trigger_orb_pop_add`: spawn one (or two)
    /// pack mob(s) at side `uiHow`:.
    fn trigger_orb_pop_add(&mut self, guid: ObjectGuid, how: u32) {
        let Some(razorgore) = self.instance_get_data64(BWL_DATA_RAZORGORE_GUID) else {
            return;
        };
        let center = self.object_position(guid).unwrap_or_default();
        let mut drakes = 0u32;
        for c in self.creatures.values() {
            let d = crate::visibility::dist3d(c.unit.world.position(), center);
            if d > 250.0 {
                continue;
            }
            // NOTE: the counts all three entries into `lDrake` and never
            // fills `lOrc` , so the `lOrc.size >= 40` arms are
            // dead and the `drakes >= 12` early return does NOT apply.
            match c.info.entry {
                RAZORGORE_NPC_DRAGONSPAWN | RAZORGORE_NPC_LEGIONNAIRE | RAZORGORE_NPC_MAGE => {
                    drakes += 1;
                }
                _ => {}
            }
        }
        let kind = if drakes >= 12 {
            self.rng.urand(1, 2)
        } else {
            self.rng.urand(1, 3)
        };
        let (entry, spawn_two) = match kind {
            1 => (RAZORGORE_NPC_LEGIONNAIRE, self.rng.urand(0, 1) != 0),
            2 => (RAZORGORE_NPC_MAGE, self.rng.urand(0, 1) != 0),
            _ => (RAZORGORE_NPC_DRAGONSPAWN, false),
        };
        // Spawn corners (; `BIS` alternates).
        let side = self.rng.urand(0, 1) != 0;
        let spots: [(f32, f32, f32); 4] = [
            (-7530.407, -1062.4177, 407.2),
            (-7659.713, -1043.3569, 407.2),
            (-7607.4643, -1116.4702, 407.2),
            (-7584.3247, -990.5787, 407.2),
        ];
        let spots_bis: [(f32, f32, f32); 4] = [
            (-7547.8886, -1041.3544, 407.206),
            (-7643.7973, -1065.2515, 407.207),
            (-7623.4433, -1094.6033, 407.206),
            (-7567.9516, -1012.5256, 407.206),
        ];
        let idx = (how as usize).min(3);
        let (x, y, z) = if spawn_two || side {
            spots[idx]
        } else {
            spots_bis[idx]
        };
        let (xb, yb, zb) = spots_bis[idx];
        if let Some(summoned) = self.summon_creature(
            entry,
            Position::new(x, y, z, 0.0),
            guid,
            RAZORGORE_TEMPSUMMON_CORPSE_DESPAWN,
            0,
        ) {
            self.set_in_combat_with_zone(summoned);
            self.attack_start(summoned, razorgore);
            self.add_threat(summoned, razorgore, 10.0);
        }
        if spawn_two
            && let Some(summoned) = self.summon_creature(
                entry,
                Position::new(xb, yb, zb, 0.0),
                guid,
                RAZORGORE_TEMPSUMMON_CORPSE_DESPAWN,
                0,
            )
        {
            self.set_in_combat_with_zone(summoned);
            self.attack_start(summoned, razorgore);
            self.add_threat(summoned, razorgore, 10.0);
        }
    }

    /// `trigger_orb_update`: no hostile-target
    /// drive; the trigger never melees.
    #[allow(clippy::too_many_lines)]
    pub(super) fn trigger_orb_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (phase, started) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::TriggerOrbOfCommand(s)) => {
                    Some((s.razorgore_phase, s.combat_started))
                }
                _ => None,
            })
            .unwrap_or((false, true));
        if !started && self.instance_get_data(BWL_TYPE_RAZORGORE) == Some(IN_PROGRESS) {
            if let Some(razorgore) = self.instance_get_data64(BWL_DATA_RAZORGORE_GUID) {
                let eggs_done = self
                    .blackwing_lair()
                    .is_some_and(|s| s.how_egg >= BWL_EGGS_COUNT);
                if !eggs_done && let Some(s) = self.trigger_orb_state_mut(guid) {
                    s.razorgore_phase = true;
                }
                if let Some(s) = self.trigger_orb_state_mut(guid) {
                    s.combat_started = true;
                }
                self.set_in_combat_with_zone(guid);
                self.set_in_combat_with_zone(razorgore);
                // Aggro the room guards; drop Grethok's possess channel.
                let center = self.object_position(guid).unwrap_or_default();
                let mut guards: Vec<ObjectGuid> = Vec::new();
                for entry in [BWL_NPC_BLACKWING_GUARDSMAN, BWL_NPC_GRETHOK_THE_CONTROLLER] {
                    guards.extend(self.creatures.values().filter_map(|c| {
                        if c.info.entry != entry {
                            return None;
                        }
                        let d = crate::visibility::dist3d(c.unit.world.position(), center);
                        if d <= 150.0 {
                            Some(c.unit.guid())
                        } else {
                            None
                        }
                    }));
                }
                for guard in guards {
                    if self.unit_victim(guard).is_none() {
                        self.set_in_combat_with_zone(guard);
                        // `set_u_int32_value(UNIT_CHANNEL_SPELL, 0)` on
                        // Grethok.
                        let _ =
                            self.object_set_field(guard, u32::from(offsets::UNIT_CHANNEL_SPELL), 0);
                    }
                }
            }
        }
        if !(phase && started) {
            return;
        }
        let eggs_done = self
            .blackwing_lair()
            .is_some_and(|s| s.how_egg >= BWL_EGGS_COUNT);
        if eggs_done {
            self.trigger_orb_phase_switch(guid);
            return;
        }
        let Some(razorgore) = self.instance_get_data64(BWL_DATA_RAZORGORE_GUID) else {
            return;
        };
        // Possess bookkeeping.
        if self.bot_has_aura(razorgore, RAZORGORE_SPELL_POSSESS) {
            let possesseur = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::TriggerOrbOfCommand(s)) => Some(s.possesseur_guid),
                    _ => None,
                })
                .unwrap_or(ObjectGuid::EMPTY);
            if possesseur.is_empty() {
                // Recorded deviation (S19d, `boss_razorgore.cpp:590`): the
                // `GetCharmerGuid` possess-owner latch is unmodeled (no
                // charmer-guid seam); the supported behavior tracks the owner
                // from the POSSESS aura latch instead.
                if let Some(s) = self.trigger_orb_state_mut(guid) {
                    s.possesseur_guid = ObjectGuid::EMPTY;
                }
                // `SetCombatMovement(false)` + `MotionMaster::Initialize`
                // + `StopMoving`: re-init the motion stack.
                // Implemented (S19d, `boss_razorgore.cpp:596`): possess-start
                // max-health bump.
                if let Some(razorgore) = self.instance_get_data64(BWL_DATA_RAZORGORE_GUID) {
                    let _ = self.object_set_field(
                        razorgore,
                        u32::from(offsets::UNIT_FIELD_MAXHEALTH),
                        225_000,
                    );
                }
                if let Some(ai) = self.ai.get_mut(&guid) {
                    ai.combat_movement = false;
                }
                self.motion_clear(guid);
                self.stop_moving(guid);
            }
            // Recorded deviation (S19d, `boss_razorgore.cpp:586-598`):
            // channeler-death unpossess + threat-list retarget onto the
            // channeler is unmodeled (no channeler-death event seam); the
            // supported behavior keeps the non-empty-arm wipe + re-chase.
        } else {
            let possesseur = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::TriggerOrbOfCommand(s)) => Some(s.possesseur_guid),
                    _ => None,
                })
                .unwrap_or(ObjectGuid::EMPTY);
            if !possesseur.is_empty() {
                // Implemented (S19d, `boss_razorgore.cpp:623`): max-health
                // restore to `RAZORGORE_MAX_HEALTH_DURING_POSSESSION`
                // (motion re-init already runs below).
                if let Some(razorgore) = self.instance_get_data64(BWL_DATA_RAZORGORE_GUID) {
                    let _ = self.object_set_field(
                        razorgore,
                        u32::from(offsets::UNIT_FIELD_MAXHEALTH),
                        RAZORGORE_MAX_HEALTH_DURING_POSSESSION,
                    );
                }
                if let Some(s) = self.trigger_orb_state_mut(guid) {
                    s.possesseur_guid = ObjectGuid::EMPTY;
                }
                // Threat wipe + re-chase with 1000000 threat.
                if let Some(razorgore) = self.instance_get_data64(BWL_DATA_RAZORGORE_GUID) {
                    self.do_reset_threat(razorgore);
                    self.attack_start(razorgore, possesseur);
                    self.add_threat(razorgore, possesseur, 1_000_000.0);
                }
            }
        }
        let due = {
            let Some(s) = self.trigger_orb_state_mut(guid) else {
                return;
            };
            if s.pop_timer_ms < diff_ms {
                s.pop_timer_ms = 15_000;
                true
            } else {
                s.pop_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            for side in 0..4 {
                self.trigger_orb_pop_add(guid, side);
            }
        }
    }

    /// `vaelastrasz_reset` + the ctor `TYPE_VAEL_EVENT` read
    /// (resolved here when still false).
    pub(super) fn vaelastrasz_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.vaelastrasz_state_mut(guid) {
            s.speech_timer_ms = 0;
            s.speech_num = 0;
            s.cleave_timer_ms = 6000;
            s.flame_breath_timer_ms = 8000;
            s.ba_caster_timer_ms = 15_000;
            s.ba_tank_timer_ms = 45_000;
            s.fire_nova_timer_ms = 4000;
            s.tail_sweep_timer_ms = 8000;
            s.selectable_timer_ms = 0;
            s.intro_timer_ms = 0;
            s.intro_phase = 0;
            s.has_yelled = false;
            s.doing_speech = false;
            s.casted_essence = false;
            s.casted_banishment = false;
            s.flag_set = false;
            s.engaged = false;
            s.init_timer_ms = 2000;
            s.player_guid = ObjectGuid::EMPTY;
            s.nefarius_guid = ObjectGuid::EMPTY;
        }
        // Ctor work (bind-time; for_script has no instance): latch once.
        let latched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.intro_event),
                _ => None,
            })
            .unwrap_or(true);
        if !latched && self.instance_get_data(BWL_TYPE_VAEL_EVENT) == Some(DONE) {
            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.intro_event = true;
            }
        }
        // Implemented (S19d, `boss_vaelastrasz.cpp:128`): clamp to 30% of max.
        {
            let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
            let hp = max * 30 / 100;
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), hp);
        }
    }

    /// `vaelastrasz_begin_speech`: gossip-driven (`GossipSelect_boss_vael` 1002).
    pub(crate) fn vaelastrasz_begin_speech(&mut self, guid: ObjectGuid, target: ObjectGuid) {
        if let Some(s) = self.vaelastrasz_state_mut(guid) {
            s.player_guid = target;
        }
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let mask = VAEL_UNIT_NPC_FLAG_QUESTGIVER | VAEL_UNIT_NPC_FLAG_GOSSIP;
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), flags & !mask);
        self.do_script_text(VAEL_SAY_LINE_1, guid, None, -1);
        if let Some(s) = self.vaelastrasz_state_mut(guid) {
            s.speech_timer_ms = 10_000;
            s.speech_num = 0;
            s.doing_speech = true;
        }
        if self.instance_get_data(BWL_TYPE_SCEPTER_RUN) == Some(BWL_NOT_STARTED) {
            self.instance_set_data(BWL_TYPE_SCEPTER_RUN, BWL_FAIL);
        }
    }

    /// `vaelastrasz_killed_unit`: player victims, 1-in-5 yell.
    pub(super) fn vaelastrasz_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if !victim.is_player() {
            return;
        }
        if self.rng.urand(0, 4) != 0 {
            return;
        }
        self.do_script_text(VAEL_SAY_KILLTARGET, guid, Some(victim), -1);
    }

    /// `vaelastrasz_aggro`.
    pub(super) fn vaelastrasz_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let casted = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.casted_essence),
                _ => None,
            })
            .unwrap_or(true);
        if !casted {
            // Ignores the cast result.
            self.do_cast_spell_if_can(guid, VAEL_SPELL_ESSENCE_OF_THE_RED, CastTarget::SelfCast);
            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.casted_essence = true;
            }
        }
        self.set_in_combat_with_zone(guid);
        self.instance_set_data(BWL_TYPE_VAELASTRASZ, IN_PROGRESS);
        let engaged = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.engaged),
                _ => None,
            })
            .unwrap_or(true);
        if !engaged {
            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.engaged = true;
            }
            // Pre-1.8 one-hour despawn arm dead on 1.12 data — patch gate,
            // respawn-delay set and forced despawn (3600000) intentionally
            // not modeled.
        }
    }

    /// `vaelastrasz_just_died`.
    pub(super) fn vaelastrasz_just_died(&mut self, guid: ObjectGuid) {
        // `SetRespawnDelay(7 * DAY)`.
        self.set_creature_respawn_delay(guid, 7 * 24 * 3_600);
        self.instance_set_data(BWL_TYPE_VAELASTRASZ, DONE);
    }

    /// `vaelastrasz_just_reached_home` . dispatched (S19d).
    pub(super) fn vaelastrasz_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_VAELASTRASZ, BWL_FAIL);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 14);
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | BWL_UNIT_FLAG_IMMUNE_TO_NPC,
        );
        let npc = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let mask = VAEL_UNIT_NPC_FLAG_QUESTGIVER | VAEL_UNIT_NPC_FLAG_GOSSIP;
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), npc & !mask);
    }

    /// `vaelastrasz_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn vaelastrasz_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Intro event latch (`<=` via the intro timer below).
        let intro_event = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.intro_event),
                _ => None,
            })
            .unwrap_or(true);
        if !intro_event && self.instance_get_data(BWL_TYPE_VAEL_EVENT) == Some(DONE) {
            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.intro_timer_ms = 1000;
                s.intro_event = true;
            }
        }
        // Nefarius corruption intro (`<=`).
        let intro_timer = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.intro_timer_ms),
                _ => None,
            })
            .unwrap_or(0);
        if intro_timer != 0 {
            let phase = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.intro_phase),
                    _ => None,
                })
                .unwrap_or(0);
            if intro_timer <= diff_ms {
                match phase {
                    0 => {
                        let at = Position::new(-7466.16, -1040.8, 412.053, 2.146_75);
                        if let Some(summoned) = self.summon_creature(
                            BWL_NPC_LORD_NEFARIAN,
                            at,
                            guid,
                            VAEL_TEMPSUMMON_TIMED_DESPAWN,
                            25_000,
                        ) {
                            // Summon init `MoveIdle` (the null-AI override
                            // is unmodeled — named remainder, owned by the
                            // BWL lane).
                            self.creature_move_idle(summoned);
                            let flags = self.object_get_field(summoned, offsets::UNIT_FIELD_FLAGS);
                            let _ = self.object_set_field(
                                summoned,
                                u32::from(offsets::UNIT_FIELD_FLAGS),
                                flags | BWL_UNIT_FLAG_NOT_SELECTABLE,
                            );
                            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                                s.nefarius_guid = summoned;
                            }
                        }
                        if let Some(s) = self.vaelastrasz_state_mut(guid) {
                            s.intro_timer_ms = 1000;
                        }
                    }
                    1 => {
                        let nefarius = self
                            .ai
                            .get(&guid)
                            .and_then(|ai| match &ai.script {
                                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.nefarius_guid),
                                _ => None,
                            })
                            .unwrap_or(ObjectGuid::EMPTY);
                        if !nefarius.is_empty() && self.creatures.contains_key(&nefarius) {
                            // Implemented in part (S19d,
                            // `boss_vaelastrasz.cpp:240-247`): channel
                            // Nefarius back to Vaelastrasz with the
                            // banishment spell, then apply the corruption
                            // aura. Recorded deviation: the 24000ms aura
                            // duration override is unmodeled
                            // (`apply_aura_by_id` takes no duration, so the
                            // spell DB duration applies).
                            let _ = self.object_set_u64_value(
                                nefarius,
                                u32::from(offsets::UNIT_FIELD_CHANNEL_OBJECT),
                                guid.raw(),
                            );
                            let _ = self.object_set_field(
                                nefarius,
                                u32::from(offsets::UNIT_CHANNEL_SPELL),
                                VAEL_SPELL_BANISHEMENT_OF_SCALE,
                            );
                            self.apply_aura_by_id(nefarius, VAEL_SPELL_NEFARIUS_CORRUPTION, guid);
                            self.do_script_text(VAEL_SAY_NEFARIUS_CORRUPT_1, nefarius, None, -1);
                        }
                        if let Some(s) = self.vaelastrasz_state_mut(guid) {
                            s.intro_timer_ms = 15_750;
                        }
                    }
                    2 => {
                        let nefarius = self
                            .ai
                            .get(&guid)
                            .and_then(|ai| match &ai.script {
                                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.nefarius_guid),
                                _ => None,
                            })
                            .unwrap_or(ObjectGuid::EMPTY);
                        if !nefarius.is_empty() && self.creatures.contains_key(&nefarius) {
                            self.do_script_text(VAEL_SAY_NEFARIUS_CORRUPT_2, nefarius, None, -1);
                        }
                        if let Some(s) = self.vaelastrasz_state_mut(guid) {
                            s.selectable_timer_ms = 8250;
                            s.casted_banishment = true;
                        }
                        self.instance_set_data(BWL_TYPE_VAELASTRASZ, BWL_SPECIAL);
                        if let Some(s) = self.vaelastrasz_state_mut(guid) {
                            s.intro_timer_ms = 0;
                        }
                    }
                    _ => {}
                }
                if let Some(s) = self.vaelastrasz_state_mut(guid) {
                    s.intro_phase = s.intro_phase.saturating_add(1);
                }
            } else if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.intro_timer_ms -= diff_ms;
            }
        }
        // Out-of-combat faction/stand/flag init (`<`).
        let flag_set = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.flag_set),
                _ => None,
            })
            .unwrap_or(true);
        if !self.ai_in_combat(guid) && !flag_set {
            let due = {
                let Some(s) = self.vaelastrasz_state_mut(guid) else {
                    return;
                };
                if s.init_timer_ms < diff_ms {
                    true
                } else {
                    s.init_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                let faction = if self.instance_get_data(BWL_TYPE_VAEL_EVENT) == Some(DONE) {
                    14
                } else {
                    35
                };
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                    faction,
                );
                self.unit_set_byte(
                    guid,
                    offsets::UNIT_FIELD_BYTES_1,
                    0,
                    if faction == 35 {
                        VAEL_STAND_STATE_DEAD
                    } else {
                        STAND_STATE_STAND
                    },
                );
                let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags | BWL_UNIT_FLAG_IMMUNE_TO_NPC,
                );
                let npc = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
                let mask = VAEL_UNIT_NPC_FLAG_QUESTGIVER | VAEL_UNIT_NPC_FLAG_GOSSIP;
                let _ =
                    self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), npc & !mask);
                if let Some(s) = self.vaelastrasz_state_mut(guid) {
                    s.flag_set = true;
                }
            }
        }
        // Selectable timer (`<`).
        let banishment = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.casted_banishment),
                _ => None,
            })
            .unwrap_or(false);
        if banishment {
            let due = {
                let Some(s) = self.vaelastrasz_state_mut(guid) else {
                    return;
                };
                if s.selectable_timer_ms < diff_ms {
                    true
                } else {
                    s.selectable_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if let Some(s) = self.vaelastrasz_state_mut(guid) {
                    s.casted_banishment = false;
                }
                let npc = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
                let mask = VAEL_UNIT_NPC_FLAG_QUESTGIVER | VAEL_UNIT_NPC_FLAG_GOSSIP;
                let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), npc | mask);
            }
        }
        // Speech (`<`).
        let doing_speech = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.doing_speech),
                _ => None,
            })
            .unwrap_or(false);
        if doing_speech {
            let (timer, num) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Vaelastrasz(s)) => {
                        Some((s.speech_timer_ms, s.speech_num))
                    }
                    _ => None,
                })
                .unwrap_or((0, 99));
            if timer < diff_ms {
                match num {
                    0 => {
                        self.do_script_text(VAEL_SAY_LINE_2, guid, None, -1);
                        if let Some(s) = self.vaelastrasz_state_mut(guid) {
                            s.speech_timer_ms = 16_000;
                            s.speech_num = 1;
                        }
                    }
                    1 => {
                        self.do_script_text(VAEL_SAY_LINE_3, guid, None, -1);
                        if let Some(s) = self.vaelastrasz_state_mut(guid) {
                            s.speech_timer_ms = 10_000;
                            s.speech_num = 2;
                        }
                    }
                    2 => {
                        let _ = self.object_set_field(
                            guid,
                            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                            14,
                        );
                        let player = self
                            .ai
                            .get(&guid)
                            .and_then(|ai| match &ai.script {
                                Some(CreatureScriptAi::Vaelastrasz(s)) => Some(s.player_guid),
                                _ => None,
                            })
                            .unwrap_or(ObjectGuid::EMPTY);
                        if !player.is_empty() {
                            self.attack_start(guid, player);
                            // Ignores the cast result.
                            self.do_cast_spell_if_can(
                                guid,
                                VAEL_SPELL_ESSENCE_OF_THE_RED,
                                CastTarget::SelfCast,
                            );
                            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                                s.casted_essence = true;
                            }
                        }
                        if let Some(s) = self.vaelastrasz_state_mut(guid) {
                            s.speech_timer_ms = 0;
                            s.doing_speech = false;
                        }
                    }
                    _ => {}
                }
            } else if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.speech_timer_ms -= diff_ms;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Burning Adrenaline on a random mana caster
        // (`boss_vaelastrasz.cpp:352`): alive players on the threat
        // list with `POWER_MANA` and without the aura self-cast it
        // triggered. Threat order is descending, not the oracle's
        // raw insertion order, but the pick is uniform-random over
        // the pool either way.
        let ba_caster_due = {
            let Some(s) = self.vaelastrasz_state_mut(guid) else {
                return;
            };
            if s.ba_caster_timer_ms < diff_ms {
                true
            } else {
                s.ba_caster_timer_ms -= diff_ms;
                false
            }
        };
        if ba_caster_due {
            let mut pool: Vec<ObjectGuid> = Vec::new();
            for t in self.threat_targets_sorted(guid) {
                if t.is_player()
                    && self.unit_is_alive(t)
                    && usize::from(self.unit_power_type(t)) == mangos_entities::unit::POWER_MANA
                    && !self.bot_has_aura(t, VAEL_SPELL_BURNING_ADRENALINE)
                {
                    pool.push(t);
                }
            }
            if !pool.is_empty() {
                let n = u32::try_from(pool.len() - 1).unwrap_or(0);
                let idx = usize::try_from(self.rng.urand(0, n)).unwrap_or(0);
                if let Some(target) = pool.get(idx).copied() {
                    let _ = self.cast_spell(
                        target,
                        VAEL_SPELL_BURNING_ADRENALINE,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                }
            }
            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.ba_caster_timer_ms = 15_000;
            }
        }
        // Burning Adrenaline on the tank.
        let ba_tank_due = {
            let Some(s) = self.vaelastrasz_state_mut(guid) else {
                return;
            };
            if s.ba_tank_timer_ms < diff_ms {
                true
            } else {
                s.ba_tank_timer_ms -= diff_ms;
                false
            }
        };
        if ba_tank_due
            && !self.bot_has_aura(victim, VAEL_SPELL_BURNING_ADRENALINE)
            && self.unit_is_alive(victim)
        {
            // Has the victim self-cast (triggered) so the third-effect
            // aura lands on the player, not Vael.
            let _ = self.cast_spell(
                victim,
                VAEL_SPELL_BURNING_ADRENALINE,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.ba_tank_timer_ms = 45_000;
            }
        }
        // Half-life yell.
        let has_yelled = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Vaelastrasz(s)) if s.has_yelled),
        );
        if self.creature_health_percent(guid) < 15.0 && !has_yelled {
            self.do_script_text(VAEL_SAY_HALFLIFE, guid, None, -1);
            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.has_yelled = true;
            }
        }
        let cleave_due = {
            let Some(s) = self.vaelastrasz_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if cleave_due
            && self.do_cast_spell_if_can(guid, VAEL_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(5000, 10_000);
            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.cleave_timer_ms = next;
            }
        }
        let breath_due = {
            let Some(s) = self.vaelastrasz_state_mut(guid) else {
                return;
            };
            if s.flame_breath_timer_ms < diff_ms {
                true
            } else {
                s.flame_breath_timer_ms -= diff_ms;
                false
            }
        };
        if breath_due
            && self.do_cast_spell_if_can(guid, VAEL_SPELL_FLAME_BREATH, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(5000, 10_000);
            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.flame_breath_timer_ms = next;
            }
        }
        let nova_due = {
            let Some(s) = self.vaelastrasz_state_mut(guid) else {
                return;
            };
            if s.fire_nova_timer_ms < diff_ms {
                true
            } else {
                s.fire_nova_timer_ms -= diff_ms;
                false
            }
        };
        if nova_due
            && self.do_cast_spell_if_can(guid, VAEL_SPELL_FIRE_NOVA, CastTarget::SelfCast)
            && let Some(s) = self.vaelastrasz_state_mut(guid)
        {
            s.fire_nova_timer_ms = 2000;
        }
        let sweep_due = {
            let Some(s) = self.vaelastrasz_state_mut(guid) else {
                return;
            };
            if s.tail_sweep_timer_ms < diff_ms {
                true
            } else {
                s.tail_sweep_timer_ms -= diff_ms;
                false
            }
        };
        if sweep_due && self.do_cast_spell_if_can(guid, VAEL_SPELL_TAIL_SWEEP, CastTarget::SelfCast)
        {
            let next = self.rng.urand(4000, 6000);
            if let Some(s) = self.vaelastrasz_state_mut(guid) {
                s.tail_sweep_timer_ms = next;
            }
        }
    }

    /// `death_talon_captain_reset`.
    pub(super) fn death_talon_captain_reset(&mut self, guid: ObjectGuid) {
        let shout = self.rng.urand(12_000, 25_000);
        let cleave = self.rng.urand(4000, 8000);
        if let Some(s) = self.death_talon_captain_state_mut(guid) {
            s.mark_detonation_timer_ms = 10_000;
            s.mark_flames_timer_ms = 6000;
            s.commanding_shout_timer_ms = shout;
            s.cleave_timer_ms = cleave;
        }
        // `CF_AURA_NOT_PRESENT`.
        if !self.bot_has_aura(guid, CAPTAIN_SPELL_AURA_FLAMES) {
            self.do_cast_spell_if_can(guid, CAPTAIN_SPELL_AURA_FLAMES, CastTarget::SelfCast);
        }
        self.death_talon_captain_set_aura_flames(guid, false);
    }

    /// `death_talon_captain_move_in_line_of_sight`.
    /// dispatched (S19d).
    pub(super) fn death_talon_captain_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        if !who.is_player() {
            return;
        }
        // Also gates on dist2d < 29.0, LOS, targetable, accessible
        // (`boss_vaelastrasz.cpp:548`, death-talon-captain arm).
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 29.0 * 29.0
            }
            _ => false,
        };
        if near
            && self.units_in_line_of_sight(guid, who)
            && self.unit_targetable_by(who, guid)
            && self.unit_in_accessible_place_for(guid, who)
        {
            self.attack_start(guid, who);
        }
    }

    /// `death_talon_captain_aggro`.
    pub(super) fn death_talon_captain_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if !self.bot_has_aura(guid, CAPTAIN_SPELL_AURA_FLAMES) {
            self.apply_aura_by_id(guid, CAPTAIN_SPELL_AURA_FLAMES, guid);
        }
        let _ = self.cast_spell(
            guid,
            CAPTAIN_SPELL_COMMANDING_SHOUT,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `death_talon_captain_just_died`.
    pub(super) fn death_talon_captain_just_died(&mut self, guid: ObjectGuid) {
        self.death_talon_captain_set_aura_flames(guid, false);
    }

    /// `death_talon_captain_set_aura_flames`.
    fn death_talon_captain_set_aura_flames(&mut self, guid: ObjectGuid, on: bool) {
        let center = self.object_position(guid).unwrap_or_default();
        let mut kin: Vec<ObjectGuid> = Vec::new();
        for entry in [
            BWL_NPC_DEATH_TALON_FLAMESCALE,
            BWL_NPC_DEATH_TALON_WYRMKIN,
            BWL_NPC_DEATH_TALON_SEETHER,
        ] {
            kin.extend(self.creatures.values().filter_map(|c| {
                if c.info.entry != entry {
                    return None;
                }
                let d = crate::visibility::dist3d(c.unit.world.position(), center);
                if d <= 50.0 { Some(c.unit.guid()) } else { None }
            }));
        }
        let alive = self.unit_is_alive(guid);
        for other in kin {
            if !self.unit_is_alive(other) {
                continue;
            }
            if on && alive {
                let near = match (self.unit_position(guid), self.unit_position(other)) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        let dz = a.z - b.z;
                        (dx * dx + dy * dy + dz * dz).sqrt() <= 15.0
                    }
                    _ => false,
                };
                if near {
                    if !self.bot_has_aura(other, CAPTAIN_SPELL_AURA_FLAMES) {
                        self.apply_aura_by_id(guid, CAPTAIN_SPELL_AURA_FLAMES, other);
                    }
                } else {
                    self.cancel_aura(other, CAPTAIN_SPELL_AURA_FLAMES);
                }
            } else {
                self.cancel_aura(other, CAPTAIN_SPELL_AURA_FLAMES);
            }
        }
    }

    /// `death_talon_captain_update`.
    pub(super) fn death_talon_captain_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Refreshes the flames auras before the timers.
        self.death_talon_captain_set_aura_flames(guid, true);
        let cleave_due = {
            let Some(s) = self.death_talon_captain_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if cleave_due
            && self.do_cast_spell_if_can(guid, CAPTAIN_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(4000, 8000);
            if let Some(s) = self.death_talon_captain_state_mut(guid) {
                s.cleave_timer_ms = next;
            }
        }
        let shout_due = {
            let Some(s) = self.death_talon_captain_state_mut(guid) else {
                return;
            };
            if s.commanding_shout_timer_ms < diff_ms {
                true
            } else {
                s.commanding_shout_timer_ms -= diff_ms;
                false
            }
        };
        if shout_due
            && self.do_cast_spell_if_can(guid, CAPTAIN_SPELL_COMMANDING_SHOUT, CastTarget::SelfCast)
        {
            let next = self.rng.urand(12_000, 25_000);
            if let Some(s) = self.death_talon_captain_state_mut(guid) {
                s.commanding_shout_timer_ms = next;
            }
        }
        let flames_due = {
            let Some(s) = self.death_talon_captain_state_mut(guid) else {
                return;
            };
            if s.mark_flames_timer_ms < diff_ms {
                true
            } else {
                s.mark_flames_timer_ms -= diff_ms;
                false
            }
        };
        if flames_due {
            // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
            // Leaves the due timer armed when no target casts.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                if self.do_cast_spell_if_can(
                    guid,
                    CAPTAIN_SPELL_MARK_FLAMES,
                    CastTarget::Unit(target),
                ) && let Some(s) = self.death_talon_captain_state_mut(guid)
                {
                    s.mark_flames_timer_ms = 15_000;
                }
            }
        }
        let detonation_due = {
            let Some(s) = self.death_talon_captain_state_mut(guid) else {
                return;
            };
            if s.mark_detonation_timer_ms < diff_ms {
                true
            } else {
                s.mark_detonation_timer_ms -= diff_ms;
                false
            }
        };
        if detonation_due {
            // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                if self.unit_is_alive(target) {
                    // Has the victim self-cast (triggered).
                    let _ = self.cast_spell(
                        target,
                        CAPTAIN_SPELL_MARK_DETONATION,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                    if let Some(s) = self.death_talon_captain_state_mut(guid) {
                        s.mark_detonation_timer_ms = 20_000;
                    }
                }
            }
        }
    }

    /// `death_talon_seether_reset`.
    pub(super) fn death_talon_seether_reset(&mut self, guid: ObjectGuid) {
        let buffet = self.rng.urand(5000, 10_000);
        if let Some(s) = self.death_talon_seether_state_mut(guid) {
            s.flame_buffet_timer_ms = buffet;
            s.frenzy_timer_ms = 15_000;
            s.engaged = false;
        }
    }

    /// `death_talon_seether_update`.
    pub(super) fn death_talon_seether_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let frenzy_due = {
            let Some(s) = self.death_talon_seether_state_mut(guid) else {
                return;
            };
            if s.frenzy_timer_ms < diff_ms {
                true
            } else {
                s.frenzy_timer_ms -= diff_ms;
                false
            }
        };
        if frenzy_due && self.do_cast_spell_if_can(guid, SEETHER_SPELL_FRENZY, CastTarget::SelfCast)
        {
            self.do_script_text(SEETHER_EMOTE_FRENZY, guid, None, -1);
            if let Some(s) = self.death_talon_seether_state_mut(guid) {
                s.frenzy_timer_ms = 15_000;
            }
        }
        let engaged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::DeathTalonSeether(s)) if s.engaged),
        );
        if engaged {
            let buffet_due = {
                let Some(s) = self.death_talon_seether_state_mut(guid) else {
                    return;
                };
                if s.flame_buffet_timer_ms < diff_ms {
                    true
                } else {
                    s.flame_buffet_timer_ms -= diff_ms;
                    false
                }
            };
            if buffet_due
                && self.do_cast_spell_if_can(
                    guid,
                    SEETHER_SPELL_FLAME_BUFFET,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(8000, 12_000);
                if let Some(s) = self.death_talon_seether_state_mut(guid) {
                    s.flame_buffet_timer_ms = next;
                }
            }
        } else if self.can_reach_melee(guid, victim) {
            if let Some(s) = self.death_talon_seether_state_mut(guid) {
                s.engaged = true;
            }
        }
    }

    /// `victor_nefarius_reset` + the ctor drake-pair roll (S19d,
    /// `boss_victor_nefarius.cpp:95-104`): the pair reads the instance
    /// `DATA_NEF_COLOR` scalar via `bwl_nef_color()`; the roll runs here when
    /// both drakes are still 0. Ends with `LoadScepterRun`.
    pub(super) fn victor_nefarius_reset(&mut self, guid: ObjectGuid) {
        // Implemented (S19d, `boss_victor_nefarius.cpp:95-104`): drake pair
        // from the instance `DATA_NEF_COLOR` scalar (`bwl_nef_color()`).
        {
            let (one0, two0) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::VictorNefarius(s)) => {
                        Some((s.drake_type_one, s.drake_type_two))
                    }
                    _ => None,
                })
                .unwrap_or((0, 0));
            if one0 == 0 && two0 == 0 {
                const DRAKES: [u32; 5] = [
                    NEFARIUS_NPC_BRONZE_DRAKANOID,
                    NEFARIUS_NPC_BLUE_DRAKANOID,
                    NEFARIUS_NPC_RED_DRAKANOID,
                    NEFARIUS_NPC_GREEN_DRAKANOID,
                    NEFARIUS_NPC_BLACK_DRAKANOID,
                ];
                let color = self.bwl_nef_color();
                let one = DRAKES[(color % 5) as usize];
                let mut idx2 = color / 5;
                if idx2 == color % 5 {
                    idx2 += 1;
                }
                let two = DRAKES[(idx2 % 5) as usize];
                if let Some(s) = self.victor_nefarius_state_mut(guid) {
                    s.drake_type_one = one;
                    s.drake_type_two = two;
                }
            }
        }
        let chroma = self.rng.urand(7000, 9000);
        if let Some(s) = self.victor_nefarius_state_mut(guid) {
            s.killed_adds = 0;
            s.add_spawn_timer_ms = 6000;
            s.add_chroma_spawn_timer_ms = chroma;
            s.shadow_bolt_timer_ms = 5000;
            s.shadow_bolt_volley_timer_ms = 15_000;
            s.fear_timer_ms = 8000;
            s.silence_timer_ms = 20_000;
            s.mind_control_timer_ms = 25_000;
            s.shadow_blink_timer_ms = 1000;
            s.scepter_run_time_ms = 0;
            s.next_scepter_taunt_ms = 0;
            s.scepter_taunt_id = 0;
            s.mind_controlled_guid = ObjectGuid::EMPTY;
            s.mind_controlled_aggro = 0.0;
            s.event_timer_ms = 1000;
            s.blabla_count = 0;
            s.nefa_event_start = false;
            s.phase1 = false;
            s.phase2 = false;
            s.phase2bis = false;
            s.smoke = false;
            s.scepter_run = false;
            s.watch_scepter_run = false;
        }
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
        self.unit_set_byte(
            guid,
            offsets::UNIT_FIELD_BYTES_1,
            0,
            NEFARIUS_STAND_STATE_SIT_LOW_CHAIR,
        );
        let npc = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            npc | VAEL_UNIT_NPC_FLAG_GOSSIP,
        );
        // Make visible if needed.
        if self.get_visibility(guid) != UnitVisibility::On {
            self.set_visibility(guid, UnitVisibility::On);
        }
        self.victor_nefarius_load_scepter_run(guid);
    }

    /// `victor_nefarius_load_scepter_run`.
    fn victor_nefarius_load_scepter_run(&mut self, guid: ObjectGuid) {
        if self.instance_get_data(BWL_TYPE_SCEPTER_RUN) == Some(BWL_FAIL) {
            return;
        }
        if let Some(s) = self.victor_nefarius_state_mut(guid) {
            s.watch_scepter_run = true;
        }
        if self.instance_get_data(BWL_TYPE_SCEPTER_RUN) == Some(IN_PROGRESS) {
            // Implemented (S19d, `boss_victor_nefarius.cpp:193-205`): the
            // `DATA_SCEPTER_RUN_TIME` scalar rides `bwl_scepter_run_time()`
            // (same class as `DATA_EGG`, which rides `how_egg`).
            let run_time = self.bwl_scepter_run_time();
            if let Some(s) = self.victor_nefarius_state_mut(guid) {
                s.scepter_run = true;
                let elapsed = NEFARIUS_SCEPTER_RUN_TIME
                    .saturating_sub(run_time)
                    .saturating_add(NEFARIUS_SCEPTER_TAUNT_OFFSET);
                s.scepter_taunt_id = elapsed / NEFARIUS_SCEPTER_TAUNT_INTERVAL;
                s.next_scepter_taunt_ms =
                    NEFARIUS_SCEPTER_TAUNT_INTERVAL - (elapsed % NEFARIUS_SCEPTER_TAUNT_INTERVAL);
            }
        }
    }

    /// `victor_nefarius_start_scepter_run`.
    fn victor_nefarius_start_scepter_run(&mut self, guid: ObjectGuid) {
        self.do_script_text(NEFARIUS_SAY_SCEPTER_RUN_START, guid, None, -1);
        if let Some(s) = self.victor_nefarius_state_mut(guid) {
            s.scepter_taunt_id = 0;
            s.next_scepter_taunt_ms = NEFARIUS_SCEPTER_TAUNT_OFFSET;
            s.scepter_run_time_ms = NEFARIUS_SCEPTER_RUN_TIME;
            s.scepter_run = true;
        }
        self.instance_set_data(BWL_TYPE_SCEPTER_RUN, IN_PROGRESS);
    }

    /// `victor_nefarius_aggro`.
    pub(super) fn victor_nefarius_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(BWL_TYPE_NEFARIAN, IN_PROGRESS);
        self.set_in_combat_with_zone(guid);
    }

    /// `victor_nefarius_just_reached_home`.
    /// dispatched (S19d).
    pub(super) fn victor_nefarius_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !BWL_UNIT_FLAG_NOT_SELECTABLE,
        );
        self.instance_set_data(BWL_TYPE_NEFARIAN, BWL_FAIL);
        // Recorded deviation (S19d, `boss_victor_nefarius.cpp:241`): the
        // `GetGameObjectListWithEntryInGrid(GO_DRAKONID_BONES, 250.0)` sweep +
        // `DeleteLater` is unmodeled (no GO-grid iteration seam; only the
        // creature-respawn family exists); the supported behavior leaves the
        // bones in place.
        let _ = NEFARIUS_GO_DRAKONID_BONES;
        // `SetRespawnDelay(10)` + `DisappearAndDie`.
        self.set_creature_respawn_delay(guid, 10);
        self.disappear_and_die(guid);
    }

    /// `victor_nefarius_just_summoned`.
    pub(super) fn victor_nefarius_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
        if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
            self.set_in_combat_with_zone(created);
            self.attack_start(created, target);
        }
        // `SetRespawnDelay(7 * DAY)` on the summon.
        self.set_creature_respawn_delay(created, 7 * 24 * 3_600);
    }

    /// `victor_nefarius_summoned_creature_just_died`.
    /// dispatched (S19d).
    /// (dispatcher wired in step-3 batch)
    pub(super) fn victor_nefarius_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        if self.object_entry(victim) == Some(BWL_NPC_NEFARIAN) {
            let run = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::VictorNefarius(s)) => Some(s.scepter_run),
                    _ => None,
                })
                .unwrap_or(false);
            // Recorded deviation (S19d, `boss_victor_nefarius.cpp:276-277`):
            // the `QUEST_NEFARIUS_CORRUPTION` incomplete-check on the
            // `DATA_SCEPTER_CHAMPION` player is unmodeled (no quest-status
            // seam); the supported behavior always takes the `FAIL` path here.
            let _ = (run, BWL_DATA_SCEPTER_CHAMPION);
            self.instance_set_data(BWL_TYPE_SCEPTER_RUN, BWL_FAIL);
            // `SetRespawnDelay(7 * DAY)` + `ForcedDespawn`:
            // despawn now, back on the staged delay.
            self.set_creature_respawn_delay(guid, 7 * 24 * 3_600);
            self.despawn_creature_now(guid, 7 * 24 * 3_600);
        } else if let Some(s) = self.victor_nefarius_state_mut(guid) {
            s.killed_adds += 1;
        }
    }

    /// `victor_nefarius_handle_scepter_run`.
    fn victor_nefarius_handle_scepter_run(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.victor_nefarius_state_mut(guid) else {
                return;
            };
            if s.next_scepter_taunt_ms <= diff_ms {
                true
            } else {
                s.next_scepter_taunt_ms -= diff_ms;
                false
            }
        };
        if due {
            let id = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::VictorNefarius(s)) => Some(s.scepter_taunt_id),
                    _ => None,
                })
                .unwrap_or(99);
            match id {
                0 => {
                    self.do_script_text(NEFARIUS_SAY_SCEPTER_TAUNT_0, guid, None, -1);
                    self.do_script_text(NEFARIUS_SAY_SCEPTER_RUN_LAUGHTER, guid, None, -1);
                }
                1 => {
                    self.do_script_text(NEFARIUS_SAY_SCEPTER_TAUNT_1, guid, None, -1);
                }
                2 => {
                    self.do_script_text(NEFARIUS_SAY_SCEPTER_TAUNT_2, guid, None, -1);
                }
                3 => {
                    self.do_script_text(NEFARIUS_SAY_SCEPTER_TAUNT_3, guid, None, -1);
                }
                4 => {
                    self.do_script_text(NEFARIUS_SAY_SCEPTER_TAUNT_4, guid, None, -1);
                }
                _ => {}
            }
            if let Some(s) = self.victor_nefarius_state_mut(guid) {
                s.scepter_taunt_id += 1;
                s.next_scepter_taunt_ms = NEFARIUS_SCEPTER_TAUNT_INTERVAL;
            }
        }
        // Overall run timer (`<=`).
        let expired = {
            let Some(s) = self.victor_nefarius_state_mut(guid) else {
                return;
            };
            if s.scepter_run_time_ms <= diff_ms {
                true
            } else {
                s.scepter_run_time_ms -= diff_ms;
                false
            }
        };
        if expired {
            self.victor_nefarius_fail_scepter_run(guid);
        }
        let remaining = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::VictorNefarius(s)) => Some(s.scepter_run_time_ms),
                _ => None,
            })
            .unwrap_or(0);
        self.instance_set_data(BWL_DATA_SCEPTER_RUN_TIME, remaining);
    }

    /// `victor_nefarius_fail_scepter_run`.
    fn victor_nefarius_fail_scepter_run(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.victor_nefarius_state_mut(guid) {
            s.scepter_run = false;
            s.watch_scepter_run = false;
        }
        self.instance_set_data(BWL_TYPE_SCEPTER_RUN, BWL_FAIL);
        self.do_script_text(NEFARIUS_SAY_SCEPTER_FAIL, guid, None, -1);
        self.do_script_text(NEFARIUS_SAY_SCEPTER_FAIL_LAUGHTER, guid, None, -1);
    }

    /// `victor_nefarius_update`.
    #[allow(clippy::cast_precision_loss)] // `urand(0, 8) as f32` blink offsets
    #[allow(clippy::too_many_lines)]
    pub(super) fn victor_nefarius_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Gossip-started intro (`<`).
        let (started, phase1) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::VictorNefarius(s)) => Some((s.nefa_event_start, s.phase1)),
                _ => None,
            })
            .unwrap_or((false, true));
        if started && !phase1 {
            let due = {
                let Some(s) = self.victor_nefarius_state_mut(guid) else {
                    return;
                };
                if s.event_timer_ms < diff_ms {
                    true
                } else {
                    s.event_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                let count = {
                    let Some(s) = self.victor_nefarius_state_mut(guid) else {
                        return;
                    };
                    s.blabla_count += 1;
                    s.blabla_count
                };
                match count {
                    1 => {
                        self.do_script_text(NEFARIUS_SAY_GAMESBEGIN_1, guid, None, -1);
                        if let Some(s) = self.victor_nefarius_state_mut(guid) {
                            s.event_timer_ms = 7000;
                        }
                    }
                    2 => {
                        self.do_script_text(NEFARIUS_SAY_GAMESBEGIN_2, guid, None, -1);
                        if let Some(s) = self.victor_nefarius_state_mut(guid) {
                            s.event_timer_ms = 4000;
                        }
                    }
                    3 => {
                        self.do_cast_spell_if_can(
                            guid,
                            NEFARIUS_SPELL_BARRIER,
                            CastTarget::SelfCast,
                        );
                        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                        let _ = self.object_set_field(
                            guid,
                            u32::from(offsets::UNIT_FIELD_FLAGS),
                            flags & !NEFARIUS_UNIT_FLAG_IMMUNE_TO_PLAYER,
                        );
                        let _ = self.object_set_field(
                            guid,
                            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                            14,
                        );
                        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
                        for player in players {
                            if self.unit_is_alive(player) {
                                self.add_threat(guid, player, 10_000.0);
                            }
                        }
                        let _ = self.cast_spell(
                            guid,
                            NEFARIUS_SPELL_ROOT,
                            CastTarget::SelfCast,
                            CastOptions {
                                triggered: true,
                                skip_known: true,
                                ..Default::default()
                            },
                        );
                    }
                    _ => {}
                }
            } else {
                // Decrements in the else ; handled above.
            }
        }
        // Scepter-run watch.
        let (watch, run) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::VictorNefarius(s)) => {
                    Some((s.watch_scepter_run, s.scepter_run))
                }
                _ => None,
            })
            .unwrap_or((false, false));
        if watch {
            if run {
                self.victor_nefarius_handle_scepter_run(guid, diff_ms);
            } else {
                let status = self.instance_get_data(BWL_TYPE_SCEPTER_RUN).unwrap_or(0);
                if status == BWL_FAIL {
                    if let Some(s) = self.victor_nefarius_state_mut(guid) {
                        s.watch_scepter_run = false;
                    }
                } else if status == BWL_SPECIAL {
                    self.victor_nefarius_start_scepter_run(guid);
                }
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let phase2bis = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::VictorNefarius(s)) => Some(s.phase2bis),
                _ => None,
            })
            .unwrap_or(false);
        if phase2bis {
            return;
        }
        let (killed, phase2) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::VictorNefarius(s)) => Some((s.killed_adds, s.phase2)),
                _ => None,
            })
            .unwrap_or((0, true));
        if killed >= NEFARIUS_MAX_DRAKE_KILLED {
            if let Some(s) = self.victor_nefarius_state_mut(guid) {
                s.phase2bis = true;
            }
            if phase2 {
                return;
            }
        }
        // Add spawns (`<`).
        let spawn_due = {
            let Some(s) = self.victor_nefarius_state_mut(guid) else {
                return;
            };
            if s.add_spawn_timer_ms < diff_ms {
                true
            } else {
                s.add_spawn_timer_ms -= diff_ms;
                false
            }
        };
        if spawn_due {
            let (one, two) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::VictorNefarius(s)) => {
                        Some((s.drake_type_one, s.drake_type_two))
                    }
                    _ => None,
                })
                .unwrap_or((0, 0));
            if one != 0 {
                self.summon_creature(
                    one,
                    Position::new(-7599.32, -1191.72, 475.545, 5.0),
                    guid,
                    NEFARIUS_TEMPSUMMON_TIMED_OOC_DESPAWN,
                    10_000,
                );
            }
            if two != 0 {
                self.summon_creature(
                    two,
                    Position::new(-7526.27, -1135.04, 473.445, 5.0),
                    guid,
                    NEFARIUS_TEMPSUMMON_TIMED_OOC_DESPAWN,
                    10_000,
                );
            }
            let next = self.rng.urand(6000, 7000);
            if let Some(s) = self.victor_nefarius_state_mut(guid) {
                s.add_spawn_timer_ms = next;
            }
        }
        let chroma_due = {
            let Some(s) = self.victor_nefarius_state_mut(guid) else {
                return;
            };
            if s.add_chroma_spawn_timer_ms < diff_ms {
                true
            } else {
                s.add_chroma_spawn_timer_ms -= diff_ms;
                false
            }
        };
        if chroma_due {
            self.summon_creature(
                NEFARIUS_NPC_CHROMATIC_DRAKANOID,
                Position::new(-7599.32, -1191.72, 475.545, 5.0),
                guid,
                NEFARIUS_TEMPSUMMON_TIMED_OOC_DESPAWN,
                10_000,
            );
            self.summon_creature(
                NEFARIUS_NPC_CHROMATIC_DRAKANOID,
                Position::new(-7526.27, -1135.04, 473.445, 5.0),
                guid,
                NEFARIUS_TEMPSUMMON_TIMED_OOC_DESPAWN,
                10_000,
            );
            if let Some(s) = self.victor_nefarius_state_mut(guid) {
                s.add_chroma_spawn_timer_ms = 35_000;
            }
        }
        if phase2 {
            return;
        }
        // Begin phase 2 by spawning Nefarian.
        if killed >= NEFARIUS_MAX_DRAKE_KILLED - 2 {
            // `InterruptNonMeleeSpells(false)`.
            self.interrupt_non_melee_spells(guid, false, 0);
            let _ = self.cast_spell(
                guid,
                NEFARIUS_SPELL_ROOT,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            // Make super invis : Victor himself,
            // not the summon below.
            if self.get_visibility(guid) != UnitVisibility::Off {
                self.set_visibility(guid, UnitVisibility::Off);
            }
            if let Some(summoned) = self.summon_creature(
                BWL_NPC_NEFARIAN,
                Position::new(-7515.644, -1222.698, 534.716_9, 0.0),
                guid,
                NEFARIUS_TEMPSUMMON_MANUAL_DESPAWN,
                0,
            ) {
                let _ = self.cast_spell(
                    summoned,
                    NEFARIUS_SPELL_HOVER,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                // `set_fly(true)` on the summon.
                self.unit_set_fly(summoned, true);
            }
            if let Some(s) = self.victor_nefarius_state_mut(guid) {
                s.phase2 = true;
            }
            return;
        }
        let bolt_due = {
            let Some(s) = self.victor_nefarius_state_mut(guid) else {
                return;
            };
            if s.shadow_bolt_timer_ms < diff_ms {
                true
            } else {
                s.shadow_bolt_timer_ms -= diff_ms;
                false
            }
        };
        if bolt_due
            && self.do_cast_spell_if_can(guid, NEFARIUS_SPELL_SHADOWBOLT, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(3000, 10_000);
            if let Some(s) = self.victor_nefarius_state_mut(guid) {
                s.shadow_bolt_timer_ms = next;
            }
        }
        let volley_due = {
            let Some(s) = self.victor_nefarius_state_mut(guid) else {
                return;
            };
            if s.shadow_bolt_volley_timer_ms < diff_ms {
                true
            } else {
                s.shadow_bolt_volley_timer_ms -= diff_ms;
                false
            }
        };
        if volley_due
            && self.do_cast_spell_if_can(
                guid,
                NEFARIUS_SPELL_SHADOWBOLT_VOLLEY,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.victor_nefarius_state_mut(guid)
        {
            s.shadow_bolt_volley_timer_ms = 15_000;
        }
        let fear_due = {
            let Some(s) = self.victor_nefarius_state_mut(guid) else {
                return;
            };
            if s.fear_timer_ms < diff_ms {
                true
            } else {
                s.fear_timer_ms -= diff_ms;
                false
            }
        };
        if fear_due {
            // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                if self.do_cast_spell_if_can(guid, NEFARIUS_SPELL_FEAR, CastTarget::Unit(target)) {
                    let next = self.rng.urand(15_000, 25_000);
                    if let Some(s) = self.victor_nefarius_state_mut(guid) {
                        s.fear_timer_ms = next;
                    }
                }
            }
        }
        let silence_due = {
            let Some(s) = self.victor_nefarius_state_mut(guid) else {
                return;
            };
            if s.silence_timer_ms < diff_ms {
                true
            } else {
                s.silence_timer_ms -= diff_ms;
                false
            }
        };
        if silence_due {
            // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                if self.do_cast_spell_if_can(guid, NEFARIUS_SPELL_SILENCE, CastTarget::Unit(target))
                {
                    let next = self.rng.urand(25_000, 40_000);
                    if let Some(s) = self.victor_nefarius_state_mut(guid) {
                        s.silence_timer_ms = next;
                    }
                }
            }
        }
        // Shadow blink (`<`).
        let blink_due = {
            let Some(s) = self.victor_nefarius_state_mut(guid) else {
                return;
            };
            if s.shadow_blink_timer_ms < diff_ms {
                true
            } else {
                s.shadow_blink_timer_ms -= diff_ms;
                false
            }
        };
        if blink_due {
            let smoke = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::VictorNefarius(s)) => Some(s.smoke),
                    _ => None,
                })
                .unwrap_or(false);
            if smoke {
                // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
                if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                    if let Some(pos) = self.unit_position(target) {
                        let ox = self.rng.urand(0, 8) as f32;
                        let oy = self.rng.urand(0, 8) as f32;
                        let o = self.unit_position(guid).map_or(0.0, |p| p.o);
                        self.teleport_unit_within_map(
                            guid,
                            Position::new(pos.x + ox, pos.y + oy, pos.z, o),
                        );
                    }
                    // Implemented (S19d, `boss_victor_nefarius.cpp:461,468`):
                    // blink visual via the bare GO send.
                    self.send_spell_go_simple(guid, NEFARIUS_SPELL_VISUAL_EFFECT, target);
                    self.attack_start(guid, target);
                    self.set_in_combat_with_zone(guid);
                    let _ = self.cast_spell(
                        guid,
                        NEFARIUS_SPELL_ROOT,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                    let bolt = self.rng.urand(3000, 6000);
                    let blink = self.rng.urand(20_000, 25_000);
                    if let Some(s) = self.victor_nefarius_state_mut(guid) {
                        s.shadow_bolt_timer_ms = bolt;
                        s.shadow_blink_timer_ms = blink;
                        s.smoke = false;
                    }
                }
            } else {
                // `InterruptNonMeleeSpells(false)`
                // + `SendSpellGo(VISUAL_EFFECT)` (S19d,
                // `boss_victor_nefarius.cpp:461`: bare GO send).
                self.send_spell_go_simple(guid, NEFARIUS_SPELL_VISUAL_EFFECT, guid);
                self.interrupt_non_melee_spells(guid, false, 0);
                if let Some(s) = self.victor_nefarius_state_mut(guid) {
                    s.shadow_blink_timer_ms = 1000;
                    s.smoke = true;
                }
            }
        }
        // Mind-control aggro restore.
        let mind_guid = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::VictorNefarius(s)) => Some(s.mind_controlled_guid),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if !mind_guid.is_empty() {
            if self.creatures.contains_key(&mind_guid) || self.players.contains_key(&mind_guid) {
                if !self.bot_has_aura(mind_guid, NEFARIUS_SPELL_SHADOW_COMMAND) {
                    let saved = self
                        .ai
                        .get(&guid)
                        .and_then(|ai| match &ai.script {
                            Some(CreatureScriptAi::VictorNefarius(s)) => {
                                Some(s.mind_controlled_aggro)
                            }
                            _ => None,
                        })
                        .unwrap_or(0.0);
                    self.modify_threat_percent_of(guid, mind_guid, -100);
                    self.add_threat(guid, mind_guid, saved);
                    let _ = self.cast_spell(
                        guid,
                        NEFARIUS_SPELL_ROOT,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                    if let Some(s) = self.victor_nefarius_state_mut(guid) {
                        s.mind_controlled_guid = ObjectGuid::EMPTY;
                        s.mind_controlled_aggro = 0.0;
                    }
                }
            } else if let Some(s) = self.victor_nefarius_state_mut(guid) {
                s.mind_controlled_guid = ObjectGuid::EMPTY;
                s.mind_controlled_aggro = 0.0;
            }
        }
        // Mind control (`<`).
        let mc_due = {
            let Some(s) = self.victor_nefarius_state_mut(guid) else {
                return;
            };
            if s.mind_control_timer_ms < diff_ms {
                true
            } else {
                s.mind_control_timer_ms -= diff_ms;
                false
            }
        };
        if mc_due {
            // SelectAttackingTarget(RANDOM, 1), default flags (NO_TOTEM) —.
            if let Some(target) = self.select_attacking_target(guid, 0, 1, 0x100) {
                let threat = self.threat_on(guid, target);
                if let Some(s) = self.victor_nefarius_state_mut(guid) {
                    s.mind_controlled_guid = target;
                    s.mind_controlled_aggro = threat;
                }
                // `CF_AURA_NOT_PRESENT`.
                if !self.bot_has_aura(target, NEFARIUS_SPELL_SHADOW_COMMAND)
                    && self.do_cast_spell_if_can(
                        guid,
                        NEFARIUS_SPELL_SHADOW_COMMAND,
                        CastTarget::Unit(target),
                    )
                {
                    let next = self.rng.urand(25_000, 40_000);
                    if let Some(s) = self.victor_nefarius_state_mut(guid) {
                        s.mind_control_timer_ms = next;
                    }
                }
            }
        }
    }
}
