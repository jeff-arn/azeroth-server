//! Temple of Ahn'Qiraj creature scripts (twins move as one unit).
//!
//! Lane `cai_aq_temple`: per-script consts + state (34 `*Ai` structs, incl.
//! shared `BugTrioBase` / `TwinsBase` / `CthunPortalBase` /
//! `ClawTentacleBase`) and the `Map` bodies for the AQ40 creature scripts.
//! Shared content-script dispatch (`CreatureScriptAi` variants, `for_script`
//! arms, `creature_script_*` arms) stays in the parent `content` module and
//! routes here.
//!
//! Fork: `vmangos/src/scripts/kalimdor/silithus/temple_of_ahnqiraj/`
//! (`boss_huhuran.cpp`, `boss_skeram.cpp`, `boss_fankriss.cpp`,
//! `boss_bug_trio.cpp`, `boss_sartura.cpp`, `mob_anubisath_sentinel.cpp`,
//! `boss_ouro.cpp`, `boss_viscidus.cpp`, `boss_twinemperors.cpp`,
//! `boss_cthun.cpp`; per-script files cited in the moved census header below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_aq_temple (consts + state) =====
// cai_aq_temple: Temple of Ahn'Qiraj CreatureAI transcriptions (scratch, Tier 3).
// Integration landed: `CreatureScriptAi` variants + `for_script` arms +
// local `*_state_mut` accessors + `creature_script_*` dispatcher arms all
// present (parent routes here).
//
// Per script {script_name, variant, state struct, hooks}:
// - boss_huhuran -> Huhuran, HuhuranAi, reset/aggro/just_died/just_reached_home/move_in_line_of_sight/update (boss_huhuran.cpp 42-161).
// - boss_skeram -> Skeram, SkeramAi, reset/killed_unit/just_died/aggro/just_reached_home/move_in_line_of_sight/update/just_summoned + cancel_fulfillment/unison_blink/cast_blink helpers (boss_skeram.cpp 63-381).
// - creature_spawn_fankriss -> SpawnFankriss, SpawnFankrissAi, reset/update (boss_fankriss.cpp 77-111).
// - creature_vekniss_hatchling -> VeknissHatchling, VeknissHatchlingAi, reset/attacked_by/attack_start/move_in_line_of_sight/update (+ enter_combat NO-DISP, aggro base no-op dropped) (boss_fankriss.cpp 113-190).
// - boss_fankriss -> Fankriss, FankrissAi, reset/move_in_line_of_sight/aggro/just_reached_home/just_died/just_summoned/summoned_creature_just_died/update + reinitialize_web_timers/get_hatchling_spawn_amount/summon_hatchling/handle_hatchlings/summon_worm helpers (boss_fankriss.cpp 192-520).
// - boss_kri -> Kri, KriAi, reset/just_died/update (+ shared bug-trio base: reset/just_reached_home/enter_evade/aggro/move_in_line_of_sight/just_died/corpse_removed(NODISP)/movement_inform + trigger_devour/leash_encounter helpers) (boss_bug_trio.cpp 213-266).
// - boss_yauj -> Yauj, YaujAi, reset/spell_hit/just_died/just_summoned/update (+ trio base) (boss_bug_trio.cpp 272-363).
// - boss_vem -> Vem, VemAi, reset/just_died/spell_hit_target/update (+ trio base) (boss_bug_trio.cpp 369-441).
// - boss_sartura -> Sartura, SarturaAi, reset/move_in_line_of_sight/enter_evade/aggro/killed_unit/just_died/just_reached_home/update + assign_random_threat/leash_encounter helpers (boss_sartura.cpp 59-267).
// - mob_sartura_royal_guard -> SarturaRoyalGuard, SarturaRoyalGuardAi, reset/aggro/update + assign_random_threat/leash_encounter helpers (boss_sartura.cpp 273-407).
// - mob_vekniss_guardian -> VeknissGuardian, VeknissGuardianAi, reset/aggro/move_in_line_of_sight/enter_evade/movement_inform/damage_taken/update + impale_assist helper (boss_sartura.cpp 426-575).
// - boss_ouro -> Ouro, OuroAi, reset/aggro/just_reached_home/just_died/just_summoned/spell_hit_target/update + despawn_creatures/submerge helpers (boss_ouro.cpp 77-422).
// - npc_ouro_spawner -> OuroSpawner, OuroSpawnerAi, reset/move_in_line_of_sight/just_summoned (UpdateAI empty, dropped) (boss_ouro.cpp 426-466).
// - npc_dirt_mound -> DirtMound, DirtMoundAi, just_respawned/reset/move_in_line_of_sight/update (boss_ouro.cpp 470-536).
// - npc_ouro_scarab -> OuroScarab, OuroScarabAi, reset/move_in_line_of_sight/update (boss_ouro.cpp 540-570).
// - mob_viscidus_glob -> ViscidusGlob, ViscidusGlobAi, reset(empty)/attack_start(no-op)/move_in_line_of_sight(no-op)/update (boss_viscidus.cpp 92-128).
// - mob_viscidus_trigger -> ViscidusTrigger, ViscidusTriggerAi, reset(empty)/attack_start(no-op)/move_in_line_of_sight(no-op)/update (boss_viscidus.cpp 135-170).
// - boss_viscidus -> Viscidus, ViscidusAi, reset/move_in_line_of_sight/aggro/just_reached_home/just_died/just_summoned/summoned_creature_just_died/summoned_movement_inform/spell_hit/update + reset_viscidus_state/reset_frozen_phase/hacky_scale_update helpers (boss_viscidus.cpp 177-543).
// - mob_twins_bug -> TwinsBug, TwinsBugAi, reset/just_died/update + go_be_bad_bug helper (boss_twinemperors.cpp 133-188).
// - boss_veklor -> Veklor, VeklorAi, reset/move_in_line_of_sight(shared)/attacked_by(shared)/damage_taken(shared)/aggro(shared)/just_died(shared)/just_reached_home/attack_start/update + shared twins helpers (shared_reset/on_start_teleport/on_end_teleport/handle_bug_spell/check_enrage/get_player_in_p2p_range, veklor: update_teleport_to_my_brother/try_heal_brother/update_blizzard/update_arcane_burst) + healed_by NO-DISP (boss_twinemperors.cpp 604-880).
// - boss_veknilash -> Veknilash, VeknilashAi, reset/just_reached_home/killed_unit/attack_start(update passthrough)/update(shared+UpdateEmperor) + get_player_in_melee_range helper (boss_twinemperors.cpp 882-1005).
// - mob_eye_tentacle -> EyeTentacle, EyeTentacleAi, reset/attack_start/update (boss_cthun.cpp 756-835).
// - mob_claw_tentacle -> ClawTentacle, ClawTentacleAi, reset/update (boss_cthun.cpp 837-844).
// - mob_giant_claw_tentacle -> GiantClawTentacle, GiantClawTentacleAi, reset/update (boss_cthun.cpp 846-868).
// - mob_giant_eye_tentacle -> GiantEyeTentacle, GiantEyeTentacleAi, reset/update (boss_cthun.cpp 870-936).
// - mob_giant_flesh_tentacle -> FleshTentacle, FleshTentacleAi (unit struct, no
//   state accessor — stateless in effect), reset/update (boss_cthun.cpp 938-947).
// - boss_eye_of_cthun -> EyeOfCthun, EyeOfCthunAi, reset/aggro/attack_start(no-op)/update + pull/update_green_beam_phase/enter_dark_glare_phase/remove_glare_phase_spells/cast_green_beam helpers (boss_cthun.cpp 949-1202).
// - boss_cthun -> Cthun, CthunAi, reset/attack_start/just_reached_home/just_died/just_summoned/summoned_creature_just_died/summoned_creature_despawn/update + despawn_all_tentacles/check_respawn_eye/restart_unvulnerable_phase/unit_should_pull/aggro_radius/check_if_all_dead/update_tentacles_p1/update_transition_phase/update_invulnerable_phase/update_weakened_phase/spawn_flesh_tentacles/update_stomach_grab/update_tentacles_p2/spawn_eye_tentacles/spawn_tentacle_if_ready helpers (boss_cthun.cpp 1204-1834).
// - mob_qiraji_mindslayer -> QirajiMindslayer, QirajiMindslayerAi, reset/just_died/update (instance_temple_of_ahnqiraj.cpp 805-907).
//
// Reused from content.rs (NOT redefined): IN_PROGRESS, DONE, GO_STATE_ACTIVE,
// GO_STATE_READY, AQ40_TYPE_SKERAM, AQ40_TYPE_SARTURA, AQ40_TYPE_FANKRISS,
// AQ40_TYPE_HUHURAN, AQ40_TYPE_TWINS, AQ40_TYPE_CTHUN, AQ40_TYPE_BUG_TRIO,
// AQ40_TYPE_VISCIDUS, AQ40_TYPE_OURO, AQ40_NOT_STARTED, AQ40_FAIL,
// AQ40_SPECIAL, AQ40_NPC_OURO_SCARAB (15_718), AQ40_NPC_OURO_SPAWNER (15_957),
// AQ40_NPC_CTHUN (15_727), AQ40_GO_SKERAM_GATE, AQ40_GO_TWINS_ENTER_DOOR,
// AQ40_GO_TWINS_EXIT_DOOR.
//
// Shared scratch helper: `aq_triggered_cast` (malgen_triggered_cast shape)
// for fork `CF_TRIGGERED` casts.
//
// ---- `boss_huhuran` (`boss_huhuran.cpp` 30-40) ----
const HUHURAN_EMOTE_GENERIC_FRENZY_KILL: i32 = 7797;
const HUHURAN_EMOTE_GENERIC_BERSERK: i32 = 4428;
const HUHURAN_SPELL_ACIDSPIT: u32 = 26_050;
const HUHURAN_SPELL_FRENZY: u32 = 26_051;
const HUHURAN_SPELL_NOXIOUSPOISON: u32 = 26_053;
const HUHURAN_SPELL_BERSERK: u32 = 26_068;
const HUHURAN_SPELL_WYVERNSTING: u32 = 26_180;

/// `boss_huhuranAI` state (fork member order).
pub(crate) struct HuhuranAi {
    frenzy_timer_ms: u32,
    wyvern_timer_ms: u32,
    spit_timer_ms: u32,
    noxious_poison_timer_ms: u32,
    berserk_timer_ms: u32,
    berserk: bool,
}

impl HuhuranAi {
    pub(super) fn new() -> Self {
        Self {
            frenzy_timer_ms: 0,
            wyvern_timer_ms: 0,
            spit_timer_ms: 0,
            noxious_poison_timer_ms: 0,
            berserk_timer_ms: 0,
            berserk: false,
        }
    }
}

// ---- `boss_skeram` (`boss_skeram.cpp` 9-35) ----
// `SPELL_TF_CANCEL` (26589) and `FULFILLMENT_RANGE` (90.0): never read by a
// transcribed body (see unresolved); dropped.
const SKERAM_SAY_AGGRO_1: i32 = 11_445;
const SKERAM_SAY_AGGRO_2: i32 = -1_531_001;
const SKERAM_SAY_AGGRO_3: i32 = -1_531_002;
const SKERAM_SAY_SLAY_1: i32 = 11_446;
const SKERAM_SAY_SLAY_2: i32 = -1_531_004;
const SKERAM_SAY_SLAY_3: i32 = -1_531_005;
const SKERAM_SAY_SPLIT: i32 = -1_531_006;
const SKERAM_SAY_DEATH: i32 = 11_447;
const SKERAM_SPELL_ARCANE_EXPLOSION: u32 = 26_192;
const SKERAM_SPELL_EARTH_SHOCK: u32 = 26_194;
const SKERAM_SPELL_TRUE_FULFILLMENT: u32 = 785;
const SKERAM_SPELL_TF_HASTE: u32 = 2313;
const SKERAM_SPELL_TF_MOD_HEAL: u32 = 26_525;
const SKERAM_SPELL_TF_IMMUNITY: u32 = 26_526;
const SKERAM_SPELL_BLINK_0: u32 = 4801;
const SKERAM_SPELL_BLINK_1: u32 = 8195;
const SKERAM_SPELL_BLINK_2: u32 = 20_449;
const SKERAM_SPELL_SUMMON_IMAGES: u32 = 747;

/// `boss_skeramAI` state (fork member order; `Creature*` images as guids).
pub(crate) struct SkeramAi {
    arcane_explosion_timer_ms: u32,
    earth_shock_timer_ms: u32,
    fulfillment_timer_ms: u32,
    blink_timer_ms: u32,
    next_split_percent: f32,
    image_a: ObjectGuid,
    image_b: ObjectGuid,
    controlled_player: ObjectGuid,
    max_melee_allowed: u32,
    is_image: bool,
}

impl SkeramAi {
    pub(super) fn new() -> Self {
        Self {
            arcane_explosion_timer_ms: 0,
            earth_shock_timer_ms: 2000,
            fulfillment_timer_ms: 0,
            blink_timer_ms: 0,
            next_split_percent: 75.0,
            image_a: ObjectGuid::EMPTY,
            image_b: ObjectGuid::EMPTY,
            controlled_player: ObjectGuid::EMPTY,
            max_melee_allowed: 0,
            is_image: false,
        }
    }
}

// ---- `boss_fankriss` (`boss_fankriss.cpp` 18-50) ----
// `SPELL_SPAWN_ENRAGE` (26662) is shared by the spawn and the hatchling-cap
// note below; defined once here. `aEntangleSpells` (commented out, cpp 45)
// is dropped.
const FANKRISS_SPELL_MORTAL_WOUND: u32 = 25_646;
const FANKRISS_SPELL_ENTANGLE_1: u32 = 720;
const FANKRISS_SPELL_ENTANGLE_2: u32 = 731;
const FANKRISS_SPELL_ENTANGLE_3: u32 = 1121;
const FANKRISS_SPELL_SPAWN_ENRAGE: u32 = 26_662;
const FANKRISS_NPC_SPAWN: u32 = 15_630;
const FANKRISS_NPC_HATCHLING: u32 = 15_962;
const FANKRISS_MAX_HATCHLINGS: usize = 20;
const FANKRISS_MAX_HATCHLINGS_PER_WEB: usize = 4;
const FANKRISS_HATCHLINGS_ATTACK_DELAY_MS: u32 = 2500;
const FANKRISS_WORM_ENRAGE_BASE_MS: u32 = 15_000;
const FANKRISS_WORM_ENRAGE_ADDITION_MS: u32 = 5000;
const FANKRISS_PULL_DISTANCE: f32 = 80.0;
/// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT` (`ObjectDefines.h`).
const FANKRISS_TEMPSUMMON_TIMED_OOC: u32 = 4;

/// `creature_spawn_fankrissAI` state.
pub(crate) struct SpawnFankrissAi {
    enrage_timer_ms: u32,
}

impl SpawnFankrissAi {
    pub(super) fn new() -> Self {
        Self { enrage_timer_ms: 0 }
    }
}

/// `creature_vekniss_hatchlingAI` state (fork member order).
pub(crate) struct VeknissHatchlingAi {
    engage_timer_ms: u32,
    has_engaged: bool,
    was_attacked: bool,
}

impl VeknissHatchlingAi {
    pub(super) fn new() -> Self {
        Self {
            engage_timer_ms: 0,
            has_engaged: false,
            was_attacked: false,
        }
    }
}

/// `boss_fankrissAI` state: fork `Worm[3]` flattened (`should/have/enrage/spawn`
/// x3), `entangleTimers[3]` flattened, `entangleSpells` shuffle kept as an
/// order-index triple into the tables below, `vIndex` worm-loc order triple.
#[allow(clippy::struct_excessive_bools)] // fork member-for-member
pub(crate) struct FankrissAi {
    mortal_wound_timer_ms: u32,
    evade_check_timer_ms: u32,
    entangle_rotation_timer_ms: u32,
    entangle_timer_0_ms: u32,
    entangle_timer_1_ms: u32,
    entangle_timer_2_ms: u32,
    entangle_cast_0: bool,
    entangle_cast_1: bool,
    entangle_cast_2: bool,
    entangle_order_0: u8,
    entangle_order_1: u8,
    entangle_order_2: u8,
    worm_should_0: bool,
    worm_should_1: bool,
    worm_should_2: bool,
    worm_spawned_0: bool,
    worm_spawned_1: bool,
    worm_spawned_2: bool,
    worm_enrage_0_ms: u32,
    worm_enrage_1_ms: u32,
    worm_enrage_2_ms: u32,
    worm_spawn_0_ms: u32,
    worm_spawn_1_ms: u32,
    worm_spawn_2_ms: u32,
    worm_loc_order_0: u8,
    worm_loc_order_1: u8,
    worm_loc_order_2: u8,
    num_worms_last_wave: u32,
    alive_hatchlings: u32,
    hatchling_batches: Vec<Vec<ObjectGuid>>,
}

impl FankrissAi {
    pub(super) fn new() -> Self {
        Self {
            mortal_wound_timer_ms: 0,
            evade_check_timer_ms: 0,
            entangle_rotation_timer_ms: 0,
            entangle_timer_0_ms: 0,
            entangle_timer_1_ms: 0,
            entangle_timer_2_ms: 0,
            entangle_cast_0: false,
            entangle_cast_1: false,
            entangle_cast_2: false,
            entangle_order_0: 0,
            entangle_order_1: 1,
            entangle_order_2: 2,
            worm_should_0: false,
            worm_should_1: false,
            worm_should_2: false,
            worm_spawned_0: false,
            worm_spawned_1: false,
            worm_spawned_2: false,
            worm_enrage_0_ms: 0,
            worm_enrage_1_ms: 0,
            worm_enrage_2_ms: 0,
            worm_spawn_0_ms: 0,
            worm_spawn_1_ms: 0,
            worm_spawn_2_ms: 0,
            worm_loc_order_0: 0,
            worm_loc_order_1: 1,
            worm_loc_order_2: 2,
            num_worms_last_wave: 0,
            alive_hatchlings: 0,
            hatchling_batches: Vec::new(),
        }
    }
}

// ---- `boss_bug_trio` (`boss_bug_trio.cpp` 15-36) ----
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const BUGTRIO_EMOTE_DEVOUR: i32 = 11_115;
const BUGTRIO_SPELL_THRASH: u32 = 3391;
const BUGTRIO_SPELL_CLEAVE: u32 = 19_983;
const BUGTRIO_SPELL_TOXIC_VOLLEY: u32 = 25_812;
const BUGTRIO_SPELL_SUMMON_CLOUD: u32 = 25_786;
const BUGTRIO_SPELL_RAVAGE: u32 = 24_213;
const BUGTRIO_SPELL_HEAL: u32 = 25_807;
const BUGTRIO_SPELL_FEAR: u32 = 19_408;
const BUGTRIO_SPELL_CHARGE: u32 = 26_561;
const BUGTRIO_SPELL_KNOCKBACK: u32 = 18_813;
const BUGTRIO_SPELL_KNOCKDOWN: u32 = 19_128;
const BUGTRIO_SPELL_VENGEANCE: u32 = 25_790;
const BUGTRIO_NPC_KRI: u32 = 15_511;
const BUGTRIO_NPC_YAUJ: u32 = 15_543;
const BUGTRIO_NPC_VEM: u32 = 15_544;
const BUGTRIO_NPC_YAUJ_BROOD: u32 = 15_621;
// Room-center LOS point (-8590, 2138, 0; cpp 298) is only read by the
// NEEDS-MAP-HELPER LOS check (see unresolved); dropped.

/// Shared `boss_bug_trioAI` base fields, duplicated into each trio struct.
pub(crate) struct BugTrioBase {
    devour_timer_ms: u32,
    evade_check_timer_ms: u32,
    is_eating: bool,
}

/// `boss_kriAI` state (base + fork member order).
pub(crate) struct KriAi {
    base: BugTrioBase,
    cleave_timer_ms: u32,
    thrash_timer_ms: u32,
    toxic_volley_timer_ms: u32,
}

impl KriAi {
    pub(super) fn new() -> Self {
        Self {
            base: BugTrioBase {
                devour_timer_ms: 0,
                evade_check_timer_ms: 0,
                is_eating: false,
            },
            cleave_timer_ms: 0,
            thrash_timer_ms: 0,
            toxic_volley_timer_ms: 0,
        }
    }
}

/// `boss_yaujAI` state (base + fork member order).
pub(crate) struct YaujAi {
    base: BugTrioBase,
    heal_timer_ms: u32,
    fear_timer_ms: u32,
    ravage_timer_ms: u32,
}

impl YaujAi {
    pub(super) fn new() -> Self {
        Self {
            base: BugTrioBase {
                devour_timer_ms: 0,
                evade_check_timer_ms: 0,
                is_eating: false,
            },
            heal_timer_ms: 0,
            fear_timer_ms: 0,
            ravage_timer_ms: 0,
        }
    }
}

/// `boss_vemAI` state (base + fork member order).
pub(crate) struct VemAi {
    base: BugTrioBase,
    charge_timer_ms: u32,
    knockback_timer_ms: u32,
    knockdown_timer_ms: u32,
}

impl VemAi {
    pub(super) fn new() -> Self {
        Self {
            base: BugTrioBase {
                devour_timer_ms: 0,
                evade_check_timer_ms: 0,
                is_eating: false,
            },
            charge_timer_ms: 0,
            knockback_timer_ms: 0,
            knockdown_timer_ms: 0,
        }
    }
}

// ---- `boss_sartura` (`boss_sartura.cpp` 33-53, 413-424) ----
// `m_bAttackOff` (cpp 78, set false, never read): dropped (see unresolved).
// `SOUND_CHARGE` (3330) is only read by the NEEDS-MAP-HELPER distance-sound
// call; dropped.
const SARTURA_SAY_AGGRO: i32 = 11_442;
const SARTURA_SAY_SLAY: i32 = 11_443;
const SARTURA_SAY_DEATH: i32 = 11_444;
const SARTURA_SPELL_WHIRLWIND: u32 = 26_083;
const SARTURA_SPELL_CLEAVE: u32 = 25_174;
const SARTURA_SPELL_ENRAGE: u32 = 26_527;
const SARTURA_SPELL_ENRAGEHARD: u32 = 27_680;
const SARTURA_EMOTE_ENRAGE: i32 = 2384;
const SARTURA_EMOTE_ENRAGEHARD: i32 = 4428;
const SARTURA_GUARD_SPELL_KNOCKBACK: u32 = 19_813;
const SARTURA_GUARD_SPELL_WHIRLWIND: u32 = 26_038;
const SARTURA_GUARDIAN_SPELL_IMPALE: u32 = 26_025;
const SARTURA_GUARDIAN_SPELL_FRENZY: u32 = 8599;
const SARTURA_GUARDIAN_EMOTE_EMIT: i32 = 10_755;
const SARTURA_GUARDIAN_EMOTE_FRENZY: i32 = 10_645;
const SARTURA_GUARDIAN_NPC_ASSIST: u32 = 15_233;
/// GUID-lows permitted to emote on aggro (cpp 424); the GUID-low read is a
/// NEEDS-MAP-HELPER (see `vekniss_guardian_aggro`).
const SARTURA_GUARDIAN_EMOTE_GUIDS: [u32; 8] = [
    87_595, 87_671, 87_610, 87_611, 87_618, 87_627, 87_628, 87_641,
];

/// `boss_sarturaAI` state (fork member order, minus `m_bAttackOff`).
pub(crate) struct SarturaAi {
    cleave_timer_ms: u32,
    whirlwind_timer_ms: u32,
    whirlwind_end_timer_ms: u32,
    aggro_reset_timer_ms: u32,
    enrage_hard_timer_ms: u32,
    evade_check_timer_ms: u32,
    is_enraged: bool,
}

impl SarturaAi {
    pub(super) fn new() -> Self {
        Self {
            cleave_timer_ms: 0,
            whirlwind_timer_ms: 0,
            whirlwind_end_timer_ms: 0,
            aggro_reset_timer_ms: 0,
            enrage_hard_timer_ms: 0,
            evade_check_timer_ms: 0,
            is_enraged: false,
        }
    }
}

/// `mob_sartura_royal_guardAI` state (fork member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct SarturaRoyalGuardAi {
    knockback_timer_ms: u32,
    whirlwind_timer_ms: u32,
    whirlwind_end_timer_ms: u32,
    aggro_reset_timer_ms: u32,
    evade_check_timer_ms: u32,
}

impl SarturaRoyalGuardAi {
    pub(super) fn new() -> Self {
        Self {
            knockback_timer_ms: 0,
            whirlwind_timer_ms: 0,
            whirlwind_end_timer_ms: 0,
            aggro_reset_timer_ms: 0,
            evade_check_timer_ms: 0,
        }
    }
}

/// `mob_vekniss_guardianAI` state (fork member order; `m_uiImpaleTimer` is
/// always 0 in the fork — dead countdown — and `m_bIsAlone` is a `DamageTaken`
/// local (cpp 503-520), both dropped, see unresolved).
pub(crate) struct VeknissGuardianAi {
    emote_timer_ms: u32,
    evade_check_timer_ms: u32,
    called_for_help: bool,
    frenzied: bool,
}

impl VeknissGuardianAi {
    pub(super) fn new() -> Self {
        Self {
            emote_timer_ms: 0,
            evade_check_timer_ms: 0,
            called_for_help: false,
            frenzied: false,
        }
    }
}

// ---- `mob_anubisath_sentinel` (`mob_anubisath_sentinel.cpp` 26-56) ----
const SENTINEL_SPELL_MENDING_BUFF: u32 = 2147;
const SENTINEL_SPELL_KNOCK_BUFF: u32 = 21_737;
const SENTINEL_SPELL_KNOCK: u32 = 23_382;
const SENTINEL_SPELL_MANAB_BUFF: u32 = 812;
// `SPELL_MANAB` (25779), `SPELL_THUNDER` (23931), `SPELL_MSTRIKE` (24573),
// `SPELL_STORM` (26546): cast by aura procs, never read by a transcribed
// body (see unresolved); dropped.
const SENTINEL_SPELL_REFLECTAF_BUFF: u32 = 13_022;
const SENTINEL_SPELL_REFLECTSFR_BUFF: u32 = 19_595;
const SENTINEL_SPELL_THORNS_BUFF: u32 = 25_777;
const SENTINEL_SPELL_THUNDER_BUFF: u32 = 2834;
const SENTINEL_SPELL_MSTRIKE_BUFF: u32 = 9347;
const SENTINEL_SPELL_STORM_BUFF: u32 = 2148;
const SENTINEL_SPELL_ENRAGE: u32 = 24_318;
const SENTINEL_EMOTE_ENRAGE: i32 = 2384;
const SENTINEL_SPELL_TRANSFER: u32 = 2400;
const SENTINEL_EMOTE_TRANSFER: i32 = -1_388_101;
const SENTINEL_SPELL_HEAL_BRETHREN: u32 = 26_565;
const SENTINEL_NPC_SENTINEL: u32 = 15_264;

/// `aqsentinelAI` state. The fork `nearby` set + `gatherOthersWhenAggro` are
/// kept; `m_bAlone` is a `JustDied` local (cpp 277-297) — dropped, see
/// unresolved. `m_abilitySpellId` 0 means "no ability yet" (fork ctor 0).
pub(crate) struct AnubisathSentinelAi {
    ability_spell_id: u32,
    knock_timer_ms: u32,
    enraged: bool,
    gather_others_when_aggro: bool,
    nearby: Vec<ObjectGuid>,
}

impl AnubisathSentinelAi {
    pub(super) fn new() -> Self {
        Self {
            ability_spell_id: 0,
            knock_timer_ms: 0,
            enraged: false,
            gather_others_when_aggro: false,
            nearby: Vec::new(),
        }
    }
}

// ---- `boss_ouro` (`boss_ouro.cpp` 30-76) ----
// `NPC_OURO_SCARAB` reuses `AQ40_NPC_OURO_SCARAB`; `NPC_OURO_SPAWNER` reuses
// `AQ40_NPC_OURO_SPAWNER` (both already in content.rs).
const OURO_SPELL_SWEEP: u32 = 26_103;
const OURO_SPELL_SANDBLAST: u32 = 26_102;
const OURO_SPELL_BOULDER: u32 = 26_616;
const OURO_SPELL_BERSERK: u32 = 26_615;
const OURO_SPELL_BIRTH: u32 = 26_262;
const OURO_SPELL_GROUND_RUPTURE: u32 = 26_100;
const OURO_SPELL_SUMMON_BASE: u32 = 26_133;
const OURO_SPELL_DESPAWN_BASE: u32 = 26_594;
const OURO_SPELL_SUBMERGE_VISUAL: u32 = 26_063;
const OURO_SPELL_SUMMON_OURO_MOUNDS: u32 = 26_058;
const OURO_SPELL_SUMMON_TRIGGER: u32 = 26_284;
const OURO_SPELL_SUMMON_OURO: u32 = 26_061;
const OURO_SPELL_SUMMON_SCARABS: u32 = 26_060;
const OURO_SPELL_DIRTMOUND_PASSIVE: u32 = 26_092;
const OURO_SPELL_SUMMON_OURO_MOUND: u32 = 26_617;
const OURO_NPC_TRIGGER: u32 = 15_717;
const OURO_NPC_DIRT_MOUND: u32 = 15_712;
const OURO_NPC_OURO: u32 = 15_517;
const OURO_SUBMERGE_ANIMATION_INVIS_MS: u32 = 2000;
const OURO_SWEEP_TIMER_MS: u32 = 20_500;
// `UNIT_FLAG_NOT_SELECTABLE | UNIT_FLAG_SPAWNING` (`UnitDefines.h:566/542`);
// read-modify-write through `UNIT_FIELD_FLAGS` (cpp 213, 367, 378, 481).
const OURO_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const OURO_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;

/// `boss_ouroAI` state (fork member order; `WorldLocation` start loc dropped,
/// never read — see unresolved).
pub(crate) struct OuroAi {
    sweep_timer_ms: u32,
    sandblast_timer_ms: u32,
    restore_target_timer_ms: u32,
    submerge_timer_ms: u32,
    summon_base: bool,
    no_melee_timer_ms: u32,
    submerge_invis_timer_ms: u32,
    just_emerged_grace_timer_ms: u32,
    summon_mound_timer_ms: u32,
    enraged: bool,
    submerged: bool,
    trigger_guid: ObjectGuid,
}

impl OuroAi {
    pub(super) fn new() -> Self {
        Self {
            sweep_timer_ms: 0,
            sandblast_timer_ms: 0,
            restore_target_timer_ms: 0,
            submerge_timer_ms: 0,
            summon_base: false,
            no_melee_timer_ms: 0,
            submerge_invis_timer_ms: 0,
            just_emerged_grace_timer_ms: 0,
            summon_mound_timer_ms: 0,
            enraged: false,
            submerged: false,
            trigger_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `npc_ouro_spawnerAI` state.
pub(crate) struct OuroSpawnerAi {
    has_summoned: bool,
}

impl OuroSpawnerAi {
    pub(super) fn new() -> Self {
        Self {
            has_summoned: false,
        }
    }
}

/// `npc_dirt_moundAI` state (fork member order).
pub(crate) struct DirtMoundAi {
    change_target_timer_ms: u32,
    despawn_timer_ms: u32,
    target_guid: ObjectGuid,
    current_target_guid: ObjectGuid,
}

impl DirtMoundAi {
    pub(super) fn new() -> Self {
        Self {
            change_target_timer_ms: 0,
            despawn_timer_ms: 0,
            target_guid: ObjectGuid::EMPTY,
            current_target_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `npc_ouro_scarabAI` state.
pub(crate) struct OuroScarabAi {
    despawn_timer_ms: u32,
}

impl OuroScarabAi {
    pub(super) fn new() -> Self {
        Self {
            despawn_timer_ms: 0,
        }
    }
}

// ---- `boss_viscidus` (`boss_viscidus.cpp` 31-87) ----
// `EMOTE_SLOW/FREEZE/FROZEN` (11343/11345/11695) and the slowed/freeze
// aura consts below: only read by the NEEDS-MAP-HELPER frost-hit counter
// (cpp 360-415); dropped (see unresolved).
const VISCIDUS_SPELL_POISON_SHOCK: u32 = 25_993;
const VISCIDUS_SPELL_POISONBOLT_VOLLEY: u32 = 25_991;
const VISCIDUS_SPELL_TOXIN: u32 = 26_575;
const VISCIDUS_SPELL_TOXIN_CLOUD: u32 = 25_989;
/// `UNIT_FLAG_NOT_ATTACKABLE_1` (`UnitDefines.h:548`) for the
/// toxin-cloud arm (S-41F; (`boss_viscidus.cpp:156`)).
const VISCIDUS_UNIT_FLAG_NOT_ATTACKABLE_1: u32 = 0x0000_0080;
/// `UNIT_FLAG_NOT_SELECTABLE` (`UnitDefines.h:566`) for the
/// toxin visual arm (S-41F; boss_viscidus.cpp:523-532).
const VISCIDUS_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const VISCIDUS_SPELL_REJOIN: u32 = 25_896;
const VISCIDUS_SPELL_EXPLODE: u32 = 25_938;
const VISCIDUS_SPELL_SUICIDE: u32 = 26_003;
const VISCIDUS_SPELL_DESPAWN_GLOBS: u32 = 26_608;
const VISCIDUS_SPELL_MEMBRANE: u32 = 25_994;
const VISCIDUS_SPELL_WEAKNESS: u32 = 25_926;
const VISCIDUS_SPELL_SHRINKS: u32 = 25_893;
const VISCIDUS_SPELL_SHRINKS_HP: u32 = 27_934;
const VISCIDUS_SPELL_GROWS: u32 = 25_897;
// `SPELL_VISCIDUS_TELEPORT` (25904): visibility-off reposition (cpp 275).
const VISCIDUS_SPELL_TELEPORT: u32 = 25_904;
// `UNIT_FLAG_SPAWNING` (`UnitDefines.h:542`);
// `UNIT_DYNFLAG_DEAD` (`SharedDefines.h:1171`).
const VISCIDUS_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const VISCIDUS_UNIT_DYNFLAG_DEAD: u32 = 0x20;
const VISCIDUS_SPELL_GLOB_SPEED: u32 = 26_633;
// `SPELL_WAND_SHOOT` (5019): only read by NEEDS-MAP-HELPER sites
// (cpp 369-383); dropped (see unresolved).
/// Toxin visual for the trigger cast (S-41F; (`boss_viscidus.cpp:528`)).
const VISCIDUS_SPELL_TOXIN_VISUAL: u32 = 26_601;
const VISCIDUS_NPC_GLOB: u32 = 15_667;
const VISCIDUS_NPC_TRIGGER: u32 = 15_922;
const VISCIDUS_PHASE_NORMAL: u8 = 1;
// `PHASE_FROZEN` (2): only set by the NEEDS-gated frost branch (cpp 391);
// dropped (see unresolved).
const VISCIDUS_PHASE_EXPLODED: u8 = 3;
/// `TEMPSUMMON_TIMED_DESPAWN` (`ObjectDefines.h`).
const VISCIDUS_TEMPSUMMON_TIMED: u32 = 3;
/// Glob summon spells (cpp 87).
const VISCIDUS_GLOB_SUMMON_SPELLS: [u32; 20] = [
    25_865, 25_866, 25_867, 25_868, 25_869, 25_870, 25_871, 25_872, 25_873, 25_874, 25_875, 25_876,
    25_877, 25_878, 25_879, 25_880, 25_881, 25_882, 25_883, 25_884,
];

/// `mob_viscidus_globAI` state.
pub(crate) struct ViscidusGlobAi {
    acceleration_timer_ms: u32,
    spell_cast: bool,
}

impl ViscidusGlobAi {
    pub(super) fn new() -> Self {
        Self {
            acceleration_timer_ms: 4000,
            spell_cast: false,
        }
    }
}

/// `mob_viscidus_triggerAI` state.
pub(crate) struct ViscidusTriggerAi {
    toxin_delay_timer_ms: u32,
    spell_cast: bool,
}

impl ViscidusTriggerAi {
    pub(super) fn new() -> Self {
        Self {
            toxin_delay_timer_ms: 3000,
            spell_cast: false,
        }
    }
}

/// `boss_viscidusAI` state (fork member order; `m_uiGrowTimer` u16 widened to
/// u32; `track` bitset<20> as u32 mask; `m_initialScale` (ctor
/// `GetObjectScale`) has no scale getter on `Map` — dropped, see unresolved).
pub(crate) struct ViscidusAi {
    restore_target_timer_ms: u32,
    hit_count: u32,
    toxin_timer_ms: u32,
    explode_delay_timer_ms: u32,
    poison_shock_timer_ms: u32,
    poisonbolt_volley_timer_ms: u32,
    grow_timer_ms: u32,
    phase: u8,
    grow_count: u8,
    glob_guids: Vec<ObjectGuid>,
    track_mask: u32,
}

impl ViscidusAi {
    pub(super) fn new() -> Self {
        Self {
            restore_target_timer_ms: 0,
            hit_count: 0,
            toxin_timer_ms: 0,
            explode_delay_timer_ms: 0,
            poison_shock_timer_ms: 0,
            poisonbolt_volley_timer_ms: 0,
            grow_timer_ms: 0,
            phase: 0,
            grow_count: 0,
            glob_guids: Vec::new(),
            track_mask: 0,
        }
    }
}

// ---- `boss_twinemperors` (`boss_twinemperors.cpp` 32-131) ----
// `SPELL_TWIN_TELEPORT_SCRIPT` (799, no script effect, never cast, cpp 36):
// dropped (see unresolved). `TRY_HEAL_FREQUENCY`/`SUCCESS_HEAL_FREQUENCY`
// inlined (0/1500). `Scarabs_Timer` (veknilash, never read): dropped.
const TWINS_SPELL_BERSERK: u32 = 26_662;
const TWINS_SPELL_TWIN_TELEPORT_MSG: u32 = 800;
const TWINS_SPELL_TWIN_TELEPORT_VISUAL: u32 = 26_638;
const TWINS_SPELL_HEAL_BROTHER: u32 = 7393;
const TWINS_SPELL_UPPERCUT: u32 = 26_007;
const TWINS_SPELL_UNBALANCING_STRIKE: u32 = 26_613;
const TWINS_SPELL_MUTATE_BUG: u32 = 802;
// `SPELL_DOUBLE_ATTACK` (18943): only read by the NEEDS-MAP-HELPER aura
// gate (cpp 961-962); dropped (see unresolved).
const TWINS_SPELL_SHADOWBOLT: u32 = 26_006;
const TWINS_SPELL_BLIZZARD: u32 = 26_607;
const TWINS_SPELL_ARCANEBURST: u32 = 568;
const TWINS_SPELL_EXPLODEBUG: u32 = 804;
const TWINS_SPELL_PIERCE_ARMOR: u32 = 6016;
const TWINS_SPELL_ACID_SPIT: u32 = 26_050;
const TWINS_BUG_TYPE_1: u32 = 15_316;
const TWINS_BUG_TYPE_2: u32 = 15_317;
const TWINS_NPC_VEKLOR: u32 = 15_276;
const TWINS_NPC_VEKNILASH: u32 = 15_275;
const TWINS_NPC_ANUBISATH_DEFENDER: u32 = 15_277;
const TWINS_SAY_VEKLOR_AGGRO_1: i32 = -1_531_019;
const TWINS_SAY_VEKLOR_AGGRO_2: i32 = 11_453;
// `SAY_VEKLOR_KILL_1/2/3` (-1531020..22): never read by a transcribed body
// (fork `KilledUnit` says the Veknilash slay text; death text is
// instance-owned, cpp 84-87); dropped (see unresolved).
const TWINS_SAY_VEKLOR_SPECIAL: i32 = -1_531_025;
const TWINS_SAY_VEKNILASH_AGGRO_1: i32 = -1_531_026;
const TWINS_SAY_VEKNILASH_AGGRO_2: i32 = -1_531_027;
const TWINS_SAY_VEKNILASH_AGGRO_3: i32 = -1_531_028;
const TWINS_SAY_VEKNILASH_AGGRO_4: i32 = -1_531_029;
const TWINS_SAY_VEKNILASH_SLAY: i32 = 11_455;
const TWINS_SAY_VEKNILASH_SPECIAL: i32 = -1_531_032;
const TWINS_PULL_RANGE: f32 = 50.0;
const TWINS_ENRAGE_TIMER_MS: u32 = 3_600_000;
const TWINS_JUST_TELEPORTED_FREEZE_MS: u32 = 2000;
const TWINS_AFTER_TELEPORT_THREAT: f32 = 3000.0;
const TWINS_TELEPORTTIME_MIN_MS: u32 = 30_000;
const TWINS_TELEPORTTIME_MAX_MS: u32 = 40_000;
const TWINS_HEAL_BROTHER_RANGE: f32 = 60.0;
// `RESPAWN_BUG_FREQUENCY` (10000): `respawnBugTimer` is write-only in the
// fork (`HandleDeadBugs` commented out, cpp 451); dropped (see unresolved).
const TWINS_BUG_SPELL_MAX_DIST: f32 = 20.0;
const TWINS_UPPERCUT_MIN_MS: u32 = 14_000;
const TWINS_UPPERCUT_MAX_MS: u32 = 29_000;
const TWINS_UNBALANCING_MIN_MS: u32 = 8000;
const TWINS_UNBALANCING_MAX_MS: u32 = 18_000;
const TWINS_MUTATE_BUG_MIN_MS: u32 = 10_000;
const TWINS_MUTATE_BUG_MAX_MS: u32 = 15_000;
const TWINS_ARCANE_BURST_RANGE: f32 = 10.0;
const TWINS_ARCANE_BURST_MIN_MS: u32 = 5000;
const TWINS_ARCANE_BURST_MAX_MS: u32 = 10_000;
const TWINS_BLIZZARD_MIN_MS: u32 = 15_000;
const TWINS_BLIZZARD_MAX_MS: u32 = 20_000;
// `VEKLOR_DIST` (20): only read by the NEEDS-MAP-HELPER chase-distance
// branches (cpp 659-670); dropped (see unresolved).
const TWINS_SHADOWBOLT_RANGED_MIN_MS: u32 = 1800;
const TWINS_SHADOWBOLT_RANGED_MAX_MS: u32 = 2500;
const TWINS_SHADOWBOLT_MELEE_MIN_MS: u32 = 2000;
const TWINS_SHADOWBOLT_MELEE_MAX_MS: u32 = 10_000;
const TWINS_VEKLOR_PULL_YELL_DELAY_MS: u32 = 3000;
const TWINS_EXPLODE_BUG_MIN_MS: u32 = 7000;
const TWINS_EXPLODE_BUG_MAX_MS: u32 = 10_000;

/// `mob_TwinsBug` state.
pub(crate) struct TwinsBugAi {
    pierce_armor_timer_ms: u32,
    acid_spit_timer_ms: u32,
}

impl TwinsBugAi {
    pub(super) fn new() -> Self {
        Self {
            pierce_armor_timer_ms: 0,
            acid_spit_timer_ms: 0,
        }
    }
}

/// Shared `boss_twinemperorsAI` base fields, duplicated into each twin struct.
pub(crate) struct TwinsBase {
    enrage_timer_ms: u32,
    just_teleported_timer_ms: u32,
    just_teleported: bool,
    did_pull_dialogue: bool,
    bug_mutation_timer_ms: u32,
    kill_say_cooldown_ms: u32,
    closest_target_after_tp: ObjectGuid,
}

/// `boss_veklorAI` state (base + fork member order; `shadowboltRange` only
/// feeds the NEEDS-MAP-HELPER chase-distance call — dropped; `blizzardRange`
/// keeps the 45.0 spell-range literal, see unresolved).
pub(crate) struct VeklorAi {
    base: TwinsBase,
    blizzard_range: f32,
    shadowbolt_timer_ms: u32,
    blizzard_timer_ms: u32,
    arcane_burst_timer_ms: u32,
    pull_dialogue_timer_ms: u32,
    teleport_timer_ms: u32,
    heal_timer_ms: u32,
    time_since_last_sb_ms: u32,
}

impl VeklorAi {
    pub(super) fn new() -> Self {
        Self {
            base: TwinsBase {
                enrage_timer_ms: 0,
                just_teleported_timer_ms: 0,
                just_teleported: false,
                did_pull_dialogue: false,
                bug_mutation_timer_ms: 0,
                kill_say_cooldown_ms: 0,
                closest_target_after_tp: ObjectGuid::EMPTY,
            },
            blizzard_range: 45.0,
            shadowbolt_timer_ms: 0,
            blizzard_timer_ms: 0,
            arcane_burst_timer_ms: 0,
            pull_dialogue_timer_ms: 0,
            teleport_timer_ms: 0,
            heal_timer_ms: 0,
            time_since_last_sb_ms: 0,
        }
    }
}

/// `boss_veknilashAI` state (base + fork member order).
pub(crate) struct VeknilashAi {
    base: TwinsBase,
    uppercut_timer_ms: u32,
    unbalancing_strike_timer_ms: u32,
}

impl VeknilashAi {
    pub(super) fn new() -> Self {
        Self {
            base: TwinsBase {
                enrage_timer_ms: 0,
                just_teleported_timer_ms: 0,
                just_teleported: false,
                did_pull_dialogue: false,
                bug_mutation_timer_ms: 0,
                kill_say_cooldown_ms: 0,
                closest_target_after_tp: ObjectGuid::EMPTY,
            },
            uppercut_timer_ms: 0,
            unbalancing_strike_timer_ms: 0,
        }
    }
}

// ---- `boss_cthun` (`boss_cthun.cpp` 32-84, 228-301) ----
// `SPELL_DIGESTIVE_ACID_TELEPORT`/`SPELL_QUAKE` (commented, cpp 80/51),
// `MAX_INITIAL_PULLER_HITS` (commented, cpp 234), `CLAW_TENTACLE_FIRST_MELEE`
// (commented, cpp 265): dropped. `PUNT_CREATURE` (15922) reuses the stomach
// trigger const already in content.rs (`AQ40_PUNT_CREATURE`); `SPELL_QUAKE`
// (26093) reuses `AQ40_SPELL_QUAKE`.
const CTHUN_EMOTE_WEAKENED: i32 = 11_476;
const CTHUN_MOB_EYE_TENTACLE: u32 = 15_726;
const CTHUN_MOB_CLAW_TENTACLE: u32 = 15_725;
const CTHUN_MOB_GIANT_CLAW_TENTACLE: u32 = 15_728;
const CTHUN_MOB_GIANT_EYE_TENTACLE: u32 = 15_334;
const CTHUN_MOB_FLESH_TENTACLE: u32 = 15_802;
// `MOB_CTHUN_PORTAL` (15896): only read by the ctor `DoSpawnCreature`
// (no summon-in-ctor helper, see `cthun_reset`); dropped (see unresolved).
const CTHUN_NPC_EYE_OF_CTHUN: u32 = 15_589;
/// `UNIT_FLAG_SPAWNING` (`UnitDefines.h:542`) for the eye/emerge
/// unflags (S-41F).
const CTHUN_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
/// `SPELL_TRANSFORM` (`boss_cthun.cpp:81`) for the transition double
/// cast (S-41F).
const CTHUN_SPELL_TRANSFORM: u32 = 26_232;
/// `UNIT_FLAG_NOT_SELECTABLE` (`UnitDefines.h:566`) for the
/// transition unflag (S-41F).
const CTHUN_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const CTHUN_MOB_SMALL_PORTAL: u32 = 15_904;
const CTHUN_MOB_GIANT_PORTAL: u32 = 15_910;
const CTHUN_SPELL_FREEZE_ANIMATION: u32 = 16_245;
const CTHUN_SPELL_ROTATE_TRIGGER: u32 = 26_137;
const CTHUN_SPELL_ROTATE_NEGATIVE_360: u32 = 26_136;
const CTHUN_SPELL_ROTATE_POSITIVE_360: u32 = 26_009;
const CTHUN_SPELL_GREEN_EYE_BEAM: u32 = 26_134;
const CTHUN_SPELL_THRASH: u32 = 3391;
const CTHUN_SPELL_GROUND_TREMOR: u32 = 6524;
const CTHUN_SPELL_TENTACLE_BIRTH: u32 = 26_262;
const CTHUN_SPELL_SUBMERGE_VISUAL: u32 = 26_234;
const CTHUN_SPELL_SUBMERGE_EFFECT: u32 = 21_859;
const CTHUN_SPELL_GROUND_RUPTURE_PHYSICAL: u32 = 26_139;
const CTHUN_SPELL_HAMSTRING: u32 = 26_141;
const CTHUN_SPELL_MIND_FLAY: u32 = 26_143;
const CTHUN_SPELL_GROUND_RUPTURE_NATURE: u32 = 26_478;
const CTHUN_SPELL_CARAPACE: u32 = 26_156;
// `SPELL_TRANSFORM` (26232): only read by NEEDS-MAP-HELPER aura-strip /
// double-cast sites (cpp 1342-1343, 1532-1534); dropped (see unresolved).
const CTHUN_SPELL_VULNERABLE: u32 = 26_235;
const CTHUN_SPELL_MOUTH_TENTACLE: u32 = 26_332;
const CTHUN_P1_EYE_RESPAWN_MS: u32 = 45_000;
const CTHUN_ROTATE_TRIGGER_CAST_MS: u32 = 3000;
const CTHUN_GREEN_BEAM_PHASE_MS: u32 = 45_000;
const CTHUN_DARK_GLARE_PHASE_MS: u32 = 38_000;
const CTHUN_DARK_GLARE_COOLING_MS: u32 = 1000;
const CTHUN_P1_GREEN_BEAM_CD_MS: u32 = 3000;
const CTHUN_P1_CLAW_RESPAWN_MS: u32 = 5000;
const CTHUN_EYE_DEAD_TO_BODY_EMERGE_MS: u32 = 4000;
const CTHUN_EMERGE_ANIM_MS: u32 = 8000;
const CTHUN_P2_EYE_RESPAWN_MS: u32 = 30_000;
const CTHUN_GIANT_CLAW_RESPAWN_MS: u32 = 60_000;
const CTHUN_STOMACH_GRAB_CD_MS: u32 = 10_000;
const CTHUN_GIANT_EYE_RESPAWN_MS: u32 = 60_000;
const CTHUN_STOMACH_GRAB_DURATION_MS: u32 = 3250;
const CTHUN_WEAKNESS_DURATION_MS: u32 = 45_000;
const CTHUN_P2_FIRST_GIANT_CLAW_MS: u32 = 8000;
const CTHUN_P2_FIRST_EYE_MS: u32 = 38_000;
const CTHUN_P2_FIRST_GIANT_EYE_MS: u32 = 38_000;
const CTHUN_P2_FIRST_STOMACH_GRAB_MS: u32 = 14_750;
const CTHUN_HAMSTRING_INITIAL_CD_MS: u32 = 2000;
const CTHUN_HAMSTRING_RESET_CD_MS: u32 = 5000;
const CTHUN_CLAW_EVADE_PORT_CD_MS: u32 = 5000;
const CTHUN_TENTACLE_BIRTH_MS: u32 = 3000;
const CTHUN_GIANT_EYE_BEAM_CD_MS: u32 = 2500;
const CTHUN_MIND_FLAY_RESIST_CD_MS: u32 = 1500;
const CTHUN_TELEPORT_BURIED_MS: u32 = 1000;
const CTHUN_DELAYED_COMBAT_MS: u32 = 9000;
const CTHUN_EYE_PHASE_GREEN_BEAM: u8 = 0;
const CTHUN_EYE_PHASE_DARK_GLARE_CAST: u8 = 1;
const CTHUN_EYE_PHASE_DARK_GLARE: u8 = 2;
const CTHUN_EYE_PHASE_DARK_GLARE_COOLING: u8 = 3;
const CTHUN_PHASE_EYE_NORMAL: u8 = 0;
const CTHUN_PHASE_EYE_DARK_GLARE: u8 = 1;
const CTHUN_PHASE_PRE_TRANSITION: u8 = 2;
const CTHUN_PHASE_TRANSITION: u8 = 3;
const CTHUN_PHASE_INVULNERABLE: u8 = 4;
const CTHUN_PHASE_WEAKENED: u8 = 5;
const CTHUN_PHASE_DONE: u8 = 6;
const CTHUN_CLAW_STATE_NORMAL: u8 = 0;
const CTHUN_CLAW_STATE_FEIGN: u8 = 1;
const CTHUN_CLAW_STATE_BURIED: u8 = 2;
/// `TEMPSUMMON_CORPSE_TIMED_DESPAWN` (`ObjectDefines.h`).
const CTHUN_TEMPSUMMON_CORPSE_TIMED: u32 = 6;
// `TEMPSUMMON_CORPSE_DESPAWN` (5): only the eye/portal ctor spawns use it
// (both NEEDS-MAP-HELPER); dropped (see unresolved).

/// Shared `cthunPortalTentacle` fields (birth anim + one-shot ground
/// rupture; `defaultOrientation` + ctor-spawned `portalGuid` have no helper —
/// dropped, see unresolved).
pub(crate) struct CthunPortalBase {
    birth_timer_ms: u32,
    ground_rupture_done: bool,
}

/// `eye_tentacleAI` state.
pub(crate) struct EyeTentacleAi {
    portal: CthunPortalBase,
    next_mf_attempt_ms: u32,
}

impl EyeTentacleAi {
    pub(super) fn new() -> Self {
        Self {
            portal: CthunPortalBase {
                birth_timer_ms: 0,
                ground_rupture_done: false,
            },
            next_mf_attempt_ms: 0,
        }
    }
}

/// Shared `clawTentacle` fields.
pub(crate) struct ClawTentacleBase {
    portal: CthunPortalBase,
    evade_timer_ms: u32,
    hamstring_timer_ms: u32,
    teleport_buried_timer_ms: u32,
    feign_death_timer_ms: u32,
    claw_state: u8,
}

/// `claw_tentacleAI` state.
pub(crate) struct ClawTentacleAi {
    claw: ClawTentacleBase,
}

impl ClawTentacleAi {
    pub(super) fn new() -> Self {
        Self {
            claw: ClawTentacleBase {
                portal: CthunPortalBase {
                    birth_timer_ms: 0,
                    ground_rupture_done: false,
                },
                evade_timer_ms: 0,
                hamstring_timer_ms: 0,
                teleport_buried_timer_ms: 0,
                feign_death_timer_ms: 0,
                claw_state: 0,
            },
        }
    }
}

/// `giant_claw_tentacleAI` state.
pub(crate) struct GiantClawTentacleAi {
    claw: ClawTentacleBase,
    ground_tremor_timer_ms: u32,
    thrash_timer_ms: u32,
}

impl GiantClawTentacleAi {
    pub(super) fn new() -> Self {
        Self {
            claw: ClawTentacleBase {
                portal: CthunPortalBase {
                    birth_timer_ms: 0,
                    ground_rupture_done: false,
                },
                evade_timer_ms: 0,
                hamstring_timer_ms: 0,
                teleport_buried_timer_ms: 0,
                feign_death_timer_ms: 0,
                claw_state: 0,
            },
            ground_tremor_timer_ms: 0,
            thrash_timer_ms: 0,
        }
    }
}

/// `giant_eye_tentacleAI` state.
pub(crate) struct GiantEyeTentacleAi {
    portal: CthunPortalBase,
    beam_timer_ms: u32,
    is_casting: bool,
}

impl GiantEyeTentacleAi {
    pub(super) fn new() -> Self {
        Self {
            portal: CthunPortalBase {
                birth_timer_ms: 0,
                ground_rupture_done: false,
            },
            beam_timer_ms: 0,
            is_casting: false,
        }
    }
}

/// `flesh_tentacleAI` state: fork holds only the tentacle base
/// (`defaultOrientation`, no helper — dropped), so the transcribed state is
/// empty (never STATELESS: the variant still routes hooks).
pub(crate) struct FleshTentacleAi;

impl FleshTentacleAi {
    pub(super) fn new() -> Self {
        Self
    }
}

/// `eye_of_cthunAI` state (`initialPuller`/`eyeBeamCastCount` only feed the
/// disabled non-prenerf pull branch (cpp 1129-1140) — dropped, see unresolved).
pub(crate) struct EyeOfCthunAi {
    already_pulled: bool,
    eye_beam_cooldown_ms: u32,
    phase: u8,
    green_beam_phase_timer_ms: u32,
    dark_glare_cast_timer_ms: u32,
    dark_glare_timer_ms: u32,
    dark_glare_cooling_timer_ms: u32,
}

impl EyeOfCthunAi {
    pub(super) fn new() -> Self {
        Self {
            already_pulled: false,
            eye_beam_cooldown_ms: 0,
            phase: 0,
            green_beam_phase_timer_ms: 0,
            dark_glare_cast_timer_ms: 0,
            dark_glare_timer_ms: 0,
            dark_glare_cooling_timer_ms: 0,
        }
    }
}

/// `cthunAI` state (fork member order; `puntCreatureGuid` never read —
/// dropped, see unresolved).
pub(crate) struct CthunAi {
    in_progress: bool,
    phase: u8,
    eye_tentacle_timer_p1_ms: u32,
    claw_tentacle_timer_p1_ms: u32,
    weakness_timer_ms: u32,
    eye_tentacle_timer_ms: u32,
    emerge_timer_ms: u32,
    giant_eye_timer_ms: u32,
    stomach_port_timer_ms: u32,
    giant_claw_timer_ms: u32,
    next_stomach_grab_timer_ms: u32,
    delayed_combat_timer_ms: u32,
    in_combat_with_zone: bool,
    eye_guid: ObjectGuid,
    stomach_target: ObjectGuid,
    flesh_tentacles: Vec<ObjectGuid>,
    wipe_respawn_eye_timer_ms: u32,
}

impl CthunAi {
    pub(super) fn new() -> Self {
        Self {
            in_progress: false,
            phase: 0,
            eye_tentacle_timer_p1_ms: 0,
            claw_tentacle_timer_p1_ms: 0,
            weakness_timer_ms: 0,
            eye_tentacle_timer_ms: 0,
            emerge_timer_ms: 0,
            giant_eye_timer_ms: 0,
            stomach_port_timer_ms: 0,
            giant_claw_timer_ms: 0,
            next_stomach_grab_timer_ms: 0,
            delayed_combat_timer_ms: 0,
            in_combat_with_zone: false,
            eye_guid: ObjectGuid::EMPTY,
            stomach_target: ObjectGuid::EMPTY,
            flesh_tentacles: Vec::new(),
            wipe_respawn_eye_timer_ms: 0,
        }
    }
}

// ---- `mob_qiraji_mindslayer` (`instance_temple_of_ahnqiraj.cpp` 805-907) ----
const MINDSLAYER_SPELL_INSANITY: u32 = 26_079;
const MINDSLAYER_SPELL_MIND_BLAST: u32 = 26_048;
const MINDSLAYER_SPELL_MIND_FLAY: u32 = 26_044;
const MINDSLAYER_SPELL_MANABURN: u32 = 26_049;

/// `AI_QirajiMindslayer` state (fork member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct QirajiMindslayerAi {
    insanity_timer_ms: u32,
    mind_blast_timer_ms: u32,
    mind_flay_timer_ms: u32,
}

impl QirajiMindslayerAi {
    pub(super) fn new() -> Self {
        Self {
            insanity_timer_ms: 0,
            mind_blast_timer_ms: 0,
            mind_flay_timer_ms: 0,
        }
    }
}

// ---- `impl Map` creature-script bodies ----

impl Map {
    /// Fork `CF_TRIGGERED` casts (`DoCastSpellIfCan(..., CF_TRIGGERED)`,
    /// `CastSpell(..., true)`; `malgen_triggered_cast` shape).
    fn aq_triggered_cast(&mut self, guid: ObjectGuid, spell_id: u32, target: CastTarget) -> bool {
        self.cast_spell(
            guid,
            spell_id,
            target,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        ) == CastOutcome::Started
    }

    fn huhuran_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HuhuranAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Huhuran(s)) => Some(s),
            _ => None,
        })
    }

    /// `boss_huhuranAI::Reset`.
    pub(super) fn huhuran_reset(&mut self, guid: ObjectGuid) {
        let frenzy = self.rng.urand(25_000, 35_000);
        let wyvern = self.rng.urand(18_000, 28_000);
        let noxious = self.rng.urand(10_000, 20_000);
        if let Some(s) = self.huhuran_state_mut(guid) {
            s.frenzy_timer_ms = frenzy;
            s.wyvern_timer_ms = wyvern;
            s.spit_timer_ms = 8000;
            s.noxious_poison_timer_ms = noxious;
            s.berserk_timer_ms = 300_000;
            s.berserk = false;
        }
    }

    /// `boss_huhuranAI::Aggro`.
    pub(super) fn huhuran_aggro(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_HUHURAN, IN_PROGRESS);
    }

    /// `boss_huhuranAI::JustReachedHome`.
    pub(super) fn huhuran_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_HUHURAN, AQ40_FAIL);
    }

    /// `boss_huhuranAI::JustDied`.
    pub(super) fn huhuran_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_HUHURAN, DONE);
    }

    /// `boss_huhuranAI::MoveInLineOfSight` (80yd pull + base).
    pub(super) fn huhuran_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // NEEDS-MAP-HELPER: feign-death aura check
        // (`SPELL_AURA_FEIGN_DEATH`); proximity pull itself:
        let in_combat = self.ai_in_combat(guid);
        let dist_ok = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 80.0 * 80.0
            }
            _ => false,
        };
        if self.players.contains_key(&who) && !in_combat && dist_ok {
            self.attack_start(guid, who);
        }
    }

    /// `boss_huhuranAI::UpdateAI` (cpp 99-161).
    #[allow(clippy::too_many_lines)]
    pub(super) fn huhuran_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Frenzy (fork `<` + `!HasAura(SPELL_FRENZY)` gate).
        let has_frenzy = self.bot_has_aura(guid, HUHURAN_SPELL_FRENZY);
        let frenzy_due = {
            let Some(s) = self.huhuran_state_mut(guid) else {
                return;
            };
            if s.frenzy_timer_ms < diff_ms && !has_frenzy {
                true
            } else {
                s.frenzy_timer_ms = s.frenzy_timer_ms.saturating_sub(diff_ms);
                false
            }
        };
        if frenzy_due && self.do_cast_spell_if_can(guid, HUHURAN_SPELL_FRENZY, CastTarget::SelfCast)
        {
            self.do_script_text(HUHURAN_EMOTE_GENERIC_FRENZY_KILL, guid, None, -1);
            let next = self.rng.urand(25_000, 35_000);
            if let Some(s) = self.huhuran_state_mut(guid) {
                s.frenzy_timer_ms = next;
            }
        }
        // Wyvern Sting (suppressed while berserk).
        let berserk = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Huhuran(s)) if s.berserk),
        );
        if !berserk {
            let due = {
                let Some(s) = self.huhuran_state_mut(guid) else {
                    return;
                };
                if s.wyvern_timer_ms < diff_ms {
                    true
                } else {
                    s.wyvern_timer_ms -= diff_ms;
                    false
                }
            };
            let hoist86 = self.rng.urand(15_000, 32_000);
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    HUHURAN_SPELL_WYVERNSTING,
                    CastTarget::Unit(victim),
                )
                && let Some(s) = self.huhuran_state_mut(guid)
            {
                s.wyvern_timer_ms = hoist86;
            }
        }
        // Acid Spit.
        let due = {
            let Some(s) = self.huhuran_state_mut(guid) else {
                return;
            };
            if s.spit_timer_ms < diff_ms {
                true
            } else {
                s.spit_timer_ms -= diff_ms;
                false
            }
        };
        let hoist85 = self.rng.urand(5000, 10_000);
        if due
            && self.do_cast_spell_if_can(guid, HUHURAN_SPELL_ACIDSPIT, CastTarget::Unit(victim))
            && let Some(s) = self.huhuran_state_mut(guid)
        {
            s.spit_timer_ms = hoist85;
        }
        // Noxious Poison (random target).
        let due = {
            let Some(s) = self.huhuran_state_mut(guid) else {
                return;
            };
            if s.noxious_poison_timer_ms < diff_ms {
                true
            } else {
                s.noxious_poison_timer_ms -= diff_ms;
                false
            }
        };
        let hoist84 = self.rng.urand(12_000, 24_000);
        if due
            && let Some(target) = self.select_random_hostile(guid)
            && self.do_cast_spell_if_can(
                guid,
                HUHURAN_SPELL_NOXIOUSPOISON,
                CastTarget::Unit(target),
            )
            && let Some(s) = self.huhuran_state_mut(guid)
        {
            s.noxious_poison_timer_ms = hoist84;
        }
        // Berserk (`CF_AURA_NOT_PRESENT` folds into the IfCan cast).
        let berserk = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Huhuran(s)) if s.berserk),
        );
        if berserk {
            self.do_cast_spell_if_can(guid, HUHURAN_SPELL_BERSERK, CastTarget::SelfCast);
        } else if self.creature_health_percent(guid) < 31.0 {
            self.do_script_text(HUHURAN_EMOTE_GENERIC_BERSERK, guid, None, -1);
            if let Some(s) = self.huhuran_state_mut(guid) {
                s.berserk = true;
            }
        } else {
            let expired = {
                let Some(s) = self.huhuran_state_mut(guid) else {
                    return;
                };
                if s.berserk_timer_ms < diff_ms {
                    true
                } else {
                    s.berserk_timer_ms -= diff_ms;
                    false
                }
            };
            if expired {
                self.do_script_text(HUHURAN_EMOTE_GENERIC_BERSERK, guid, None, -1);
                if let Some(s) = self.huhuran_state_mut(guid) {
                    s.berserk = true;
                }
            }
        }
    }

    fn skeram_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SkeramAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Skeram(s)) => Some(s),
            _ => None,
        })
    }

    /// `boss_skeramAI::Reset` (cpp 87-109).
    pub(super) fn skeram_reset(&mut self, guid: ObjectGuid) {
        let arcane = self.rng.urand(6000, 8000);
        let fulfill = self.rng.urand(10_000, 15_000);
        let blink = self.rng.urand(15_000, 20_000);
        // `SetVisibility(VISIBILITY_ON)` (cpp 96).
        self.set_visibility(guid, UnitVisibility::On);
        if let Some(s) = self.skeram_state_mut(guid) {
            s.arcane_explosion_timer_ms = arcane;
            s.earth_shock_timer_ms = 2000;
            s.fulfillment_timer_ms = fulfill;
            s.blink_timer_ms = blink;
            s.next_split_percent = 75.0;
            s.image_a = ObjectGuid::EMPTY;
            // Fork clears `ImageA` twice and never `ImageB` (cpp 98-99);
            // transcribed as-is.
            s.controlled_player = ObjectGuid::EMPTY;
            // NEEDS-MAP-HELPER: `SetMeleeZReach(74.0f)`.
        }
    }

    /// `boss_skeramAI::CancelFulfillment` (cpp 111-120).
    fn skeram_cancel_fulfillment(&mut self, guid: ObjectGuid) {
        let target = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Skeram(s)) => Some(s.controlled_player),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if target.is_empty() {
            return;
        }
        self.remove_auras_due_to_spell(target, SKERAM_SPELL_TRUE_FULFILLMENT);
        self.remove_auras_due_to_spell(target, SKERAM_SPELL_TF_HASTE);
        self.remove_auras_due_to_spell(target, SKERAM_SPELL_TF_MOD_HEAL);
        self.remove_auras_due_to_spell(target, SKERAM_SPELL_TF_IMMUNITY);
    }

    /// `boss_skeramAI::MoveInLineOfSight` (28yd player pull + base, cpp 122-130).
    pub(super) fn skeram_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // NEEDS-MAP-HELPER: feign-death aura check
        // (`SPELL_AURA_FEIGN_DEATH`); proximity pull itself:
        let in_combat = self.ai_in_combat(guid);
        let dist_ok = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 28.0 * 28.0
            }
            _ => false,
        };
        if self.players.contains_key(&who) && !in_combat && dist_ok {
            self.attack_start(guid, who);
        }
    }

    /// `boss_skeramAI::KilledUnit` (cpp 132-146).
    pub(super) fn skeram_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        match self.rng.urand(0, 8) {
            0 => self.do_script_text(SKERAM_SAY_SLAY_1, guid, None, -1),
            1 => self.do_script_text(SKERAM_SAY_SLAY_2, guid, None, -1),
            2 => self.do_script_text(SKERAM_SAY_SLAY_3, guid, None, -1),
            _ => {}
        }
    }

    /// `boss_skeramAI::JustDied` (cpp 148-165).
    pub(super) fn skeram_just_died(&mut self, guid: ObjectGuid) {
        let is_image = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Skeram(s)) if s.is_image),
        );
        if is_image {
            self.skeram_cancel_fulfillment(guid);
            self.despawn_creature_now(guid, 0);
            return;
        }
        self.do_script_text(SKERAM_SAY_DEATH, guid, None, -1);
        // `SetRespawnDelay(7 * DAY)` (cpp 158); `BindToInstanceOrRaid`
        // stays a remainder (instance binding has no `Map` helper).
        self.set_creature_respawn_delay(guid, 7 * 24 * 3_600);
        self.aq40_set_data(AQ40_TYPE_SKERAM, DONE);
    }

    /// `boss_skeramAI::Aggro` (cpp 167-187).
    pub(super) fn skeram_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let is_image = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Skeram(s)) if s.is_image),
        );
        if is_image {
            return;
        }
        if self.aq40_encounter(AQ40_TYPE_SKERAM as usize) == IN_PROGRESS {
            return;
        }
        match self.spell_rng().irand(0, 2) {
            0 => self.do_script_text(SKERAM_SAY_AGGRO_1, guid, None, -1),
            1 => self.do_script_text(SKERAM_SAY_AGGRO_2, guid, None, -1),
            _ => self.do_script_text(SKERAM_SAY_AGGRO_3, guid, None, -1),
        }
        self.aq40_set_data(AQ40_TYPE_SKERAM, IN_PROGRESS);
        // NEEDS-MAP-HELPER: `GetPlayersCountExceptGMs` + 1.12-patch branch
        // (cpp 180-186); pre-1.12 default:
        if let Some(s) = self.skeram_state_mut(guid) {
            s.max_melee_allowed = 4;
        }
    }

    /// `boss_skeramAI::JustReachedHome` (cpp 189-198).
    pub(super) fn skeram_just_reached_home(&mut self, guid: ObjectGuid) {
        self.skeram_cancel_fulfillment(guid);
        let is_image = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Skeram(s)) if s.is_image),
        );
        if is_image {
            self.kill_unit(guid, None);
        }
        self.aq40_set_data(AQ40_TYPE_SKERAM, AQ40_FAIL);
    }

    /// `boss_skeramAI::UpdateAI` (cpp 200-282).
    #[allow(clippy::too_many_lines)]
    pub(super) fn skeram_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Images despawn instantly once the true prophet died (cpp 203-204).
        let is_image = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Skeram(s)) if s.is_image),
        );
        if is_image && self.aq40_encounter(AQ40_TYPE_SKERAM as usize) == DONE {
            self.kill_unit(guid, None);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Arcane Explosion, gated on melee-range player count (fork `<`).
        let arcane_due = {
            let Some(s) = self.skeram_state_mut(guid) else {
                return;
            };
            if s.arcane_explosion_timer_ms < diff_ms {
                true
            } else {
                s.arcane_explosion_timer_ms -= diff_ms;
                false
            }
        };
        if arcane_due {
            // `GetPlayersWithinRange(GetMeleeReach())` (cpp 214):
            // threat members within melee reach via the motion helper.
            let max = self
                .skeram_state_mut(guid)
                .map_or(0, |s| s.max_melee_allowed);
            let mut in_reach = 0u32;
            let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
            for p in players {
                if self.unit_is_alive(p) && self.can_reach_melee(guid, p) {
                    in_reach += 1;
                }
            }
            if in_reach > max {
                let hoist83 = self.rng.urand(6000, 14_000);
                if self.do_cast_spell_if_can(
                    guid,
                    SKERAM_SPELL_ARCANE_EXPLOSION,
                    CastTarget::Unit(victim),
                ) && let Some(s) = self.skeram_state_mut(guid)
                {
                    s.arcane_explosion_timer_ms = hoist83;
                }
            } else if let Some(s) = self.skeram_state_mut(guid) {
                s.arcane_explosion_timer_ms = 1000;
            }
        }
        // Earth Shock when the victim is out of melee range
        // (`DoMeleeAttackIfReady` ticks globally; dropped).
        if !self.can_reach_melee(guid, victim) {
            let due = {
                let Some(s) = self.skeram_state_mut(guid) else {
                    return;
                };
                if s.earth_shock_timer_ms < diff_ms {
                    true
                } else {
                    s.earth_shock_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    SKERAM_SPELL_EARTH_SHOCK,
                    CastTarget::Unit(victim),
                )
                && let Some(s) = self.skeram_state_mut(guid)
            {
                s.earth_shock_timer_ms = 2000;
            }
        }
        // True Fulfillment on the nearest hostile player (40yd).
        let due = {
            let Some(s) = self.skeram_state_mut(guid) else {
                return;
            };
            if s.fulfillment_timer_ms < diff_ms {
                true
            } else {
                s.fulfillment_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // NEEDS-MAP-HELPER: `FindNearestHostilePlayer(40.0f)`; nearest
            // live player within 40yd:
            let me = self.unit_position(guid).unwrap_or_default();
            let mut best: Option<(ObjectGuid, f32)> = None;
            let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
            for p in players {
                if !self.unit_is_alive(p) {
                    continue;
                }
                if let Some(pp) = self.unit_position(p) {
                    let dx = pp.x - me.x;
                    let dy = pp.y - me.y;
                    let d = dx * dx + dy * dy;
                    if d <= 40.0 * 40.0 && best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((p, d));
                    }
                }
            }
            // `CF_AURA_NOT_PRESENT` folds into the IfCan cast.
            if let Some((target, _)) = best
                && self.do_cast_spell_if_can(
                    guid,
                    SKERAM_SPELL_TRUE_FULFILLMENT,
                    CastTarget::Unit(target),
                )
            {
                self.skeram_cancel_fulfillment(guid);
                self.aq_triggered_cast(guid, SKERAM_SPELL_TF_HASTE, CastTarget::Unit(target));
                self.aq_triggered_cast(guid, SKERAM_SPELL_TF_MOD_HEAL, CastTarget::Unit(target));
                self.aq_triggered_cast(guid, SKERAM_SPELL_TF_IMMUNITY, CastTarget::Unit(target));
                let next = self.rng.urand(20_500, 25_000);
                if let Some(s) = self.skeram_state_mut(guid) {
                    s.fulfillment_timer_ms = next;
                    s.controlled_player = target;
                }
            }
        }
        // Blink.
        let due = {
            let Some(s) = self.skeram_state_mut(guid) else {
                return;
            };
            if s.blink_timer_ms < diff_ms {
                true
            } else {
                s.blink_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.skeram_cast_blink(guid, guid, 0x7);
            let next = self.rng.urand(10_000, 18_000);
            if let Some(s) = self.skeram_state_mut(guid) {
                s.blink_timer_ms = next;
            }
        }
        // Split: summon images every 25% HP (fork `HealthPercent < NextSplit`).
        let split_at = self
            .skeram_state_mut(guid)
            .map_or(100.0, |s| s.next_split_percent);
        let mut say_split = false;
        if !is_image
            && self.creature_health_percent(guid) < split_at
            && self.do_cast_spell_if_can(guid, SKERAM_SPELL_SUMMON_IMAGES, CastTarget::SelfCast)
            && let Some(s) = self.skeram_state_mut(guid)
        {
            if s.next_split_percent < 26.0 {
                say_split = true;
            }
            s.next_split_percent -= 25.0;
        }
        if say_split {
            self.do_script_text(SKERAM_SAY_SPLIT, guid, None, -1);
        }
    }

    /// `boss_skeramAI::JustSummoned` (cpp 284-316).
    pub(super) fn skeram_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let same_entry = self.creatures.get(&guid).map(|c| c.info.entry)
            == self.creatures.get(&created).map(|c| c.info.entry);
        if !same_entry {
            return;
        }
        if let Some(ai) = self.ai.get_mut(&created) {
            if let Some(CreatureScriptAi::Skeram(s)) = &mut ai.script {
                s.is_image = true;
            }
        }
        let health_pct = self.creature_health_percent(guid);
        let max_pct = if health_pct < 25.0 {
            0.50
        } else if health_pct < 50.0 {
            0.20
        } else {
            0.10
        };
        let _ = max_pct;
        // NEEDS-MAP-HELPER: `SetMaxHealth(GetMaxHealth() * pct)` +
        // `SetHealthPercent` on the image (cpp 304-305).
        self.set_in_combat_with_zone(created);
        // `SetVisibility(VISIBILITY_OFF)` on the image (cpp 307).
        self.set_visibility(created, UnitVisibility::Off);
        let full = self.ai.get(&guid).and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::Skeram(s)) => Some((s.image_a, s.image_b)),
            _ => None,
        });
        if let Some((a, b)) = full {
            if a.is_empty() {
                if let Some(s) = self.skeram_state_mut(guid) {
                    s.image_a = created;
                }
            } else {
                let _ = b;
                if let Some(s) = self.skeram_state_mut(guid) {
                    s.image_b = created;
                }
                self.skeram_unison_blink(guid);
            }
        }
    }

    /// `boss_skeramAI::UnisonBlink` (cpp 318-340).
    fn skeram_unison_blink(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `ClearTargetIcon` (cpp 327) and
        // `RemoveAllAttackers` (cpp 330) stay unmodeled.
        self.remove_all_auras(guid);
        self.clear_combo_point_holders(guid);
        self.interrupt_spells_casted_on_me(guid, true);
        // `SetVisibility(VISIBILITY_OFF)` on self (cpp 332).
        self.set_visibility(guid, UnitVisibility::Off);
        let (a, b) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Skeram(s)) => Some((s.image_a, s.image_b)),
                _ => None,
            })
            .unwrap_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY));
        self.skeram_cast_blink(a, a, 0x7);
        self.skeram_cast_blink(b, b, 0x7);
        self.skeram_cast_blink(guid, guid, 0x7);
        if let Some(s) = self.skeram_state_mut(guid) {
            s.image_a = ObjectGuid::EMPTY;
            s.image_b = ObjectGuid::EMPTY;
        }
    }

    /// `boss_skeramAI::CastBlink(Creature*)` (cpp 342-347).
    fn skeram_cast_blink(&mut self, guid: ObjectGuid, caster: ObjectGuid, mut mask: u32) {
        let mut pos = self.rng.urand(0, 2);
        while mask & (1 << pos) == 0 {
            pos = self.rng.urand(0, 2);
        }
        mask &= !(1 << pos);
        let _ = mask;
        self.attack_stop(caster);
        match pos {
            0 => {
                self.aq_triggered_cast(caster, SKERAM_SPELL_BLINK_0, CastTarget::SelfCast);
            }
            1 => {
                self.aq_triggered_cast(caster, SKERAM_SPELL_BLINK_1, CastTarget::SelfCast);
            }
            _ => {
                self.aq_triggered_cast(caster, SKERAM_SPELL_BLINK_2, CastTarget::SelfCast);
            }
        }
        self.do_reset_threat(caster);
        if let Some(ai) = self.ai.get_mut(&caster) {
            if let Some(CreatureScriptAi::Skeram(s)) = &mut ai.script {
                s.earth_shock_timer_ms = 2000;
            }
        }
        // `SetVisibility(VISIBILITY_ON)` on the caster (cpp 379).
        self.set_visibility(caster, UnitVisibility::On);
        let _ = guid;
    }

    fn spawn_fankriss_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SpawnFankrissAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SpawnFankriss(s)) => Some(s),
            _ => None,
        })
    }

    /// `creature_spawn_fankrissAI::Reset`.
    pub(super) fn spawn_fankriss_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.spawn_fankriss_state_mut(guid) {
            s.enrage_timer_ms = 10_000;
        }
    }

    /// `creature_spawn_fankrissAI::UpdateAI` (cpp 90-111).
    pub(super) fn spawn_fankriss_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.spawn_fankriss_state_mut(guid) else {
                return;
            };
            if s.enrage_timer_ms < diff_ms {
                true
            } else {
                s.enrage_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Fork gates on `sWorld.GetWowPatch() >= WOW_PATCH_110`
            // (cpp 101): 1.12 assumed.
            self.aq_triggered_cast(guid, FANKRISS_SPELL_SPAWN_ENRAGE, CastTarget::SelfCast);
            if let Some(s) = self.spawn_fankriss_state_mut(guid) {
                s.enrage_timer_ms = u32::MAX;
            }
        }
    }

    fn vekniss_hatchling_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VeknissHatchlingAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::VeknissHatchling(s)) => Some(s),
            _ => None,
        })
    }

    /// `creature_vekniss_hatchlingAI::Reset`.
    pub(super) fn vekniss_hatchling_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.vekniss_hatchling_state_mut(guid) {
            s.engage_timer_ms = FANKRISS_HATCHLINGS_ATTACK_DELAY_MS;
            s.has_engaged = false;
            s.was_attacked = false;
        }
    }

    /// `creature_vekniss_hatchlingAI::AttackedBy` (cpp 132-137; base
    /// `AttackedBy` enters combat).
    pub(super) fn vekniss_hatchling_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        if let Some(s) = self.vekniss_hatchling_state_mut(guid) {
            s.engage_timer_ms = 0;
            s.was_attacked = true;
        }
        self.enter_combat(guid, attacker);
    }

    /// `creature_vekniss_hatchlingAI::AttackStart` override (cpp 138-143).
    /// Presence replaces the drive chase sync.
    pub(super) fn vekniss_hatchling_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let engaged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::VeknissHatchling(s)) if s.has_engaged),
        );
        if engaged {
            self.attack_start(guid, victim);
        }
    }

    /// `creature_vekniss_hatchlingAI::MoveInLineOfSight` gate (cpp 148-152).
    pub(super) fn vekniss_hatchling_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        let engaged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::VeknissHatchling(s)) if s.has_engaged),
        );
        if engaged {
            // Fork base `ScriptedAI::MoveInLineOfSight` (standard proximity
            // aggro); `creature_script_has_move_in_line_of_sight` is false
            // for this variant so the drive skips its own MLO pass.
            self.try_proximity_aggro(guid);
            let _ = who;
        }
    }
    // NO-DISPATCHER-YET: `creature_vekniss_hatchlingAI::EnterCombat` gate
    // (cpp 144-147) and `Aggro` gate (cpp 153-157, base no-op) — no
    // `enter_combat`/`aggro`-gate dispatch shape for the engaged check.

    /// `creature_vekniss_hatchlingAI::UpdateAI` (cpp 159-190; fork `<=`).
    pub(super) fn vekniss_hatchling_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let engaged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::VeknissHatchling(s)) if s.has_engaged),
        );
        if !engaged {
            let timer = self
                .vekniss_hatchling_state_mut(guid)
                .map_or(0, |s| s.engage_timer_ms);
            if timer <= diff_ms {
                if let Some(s) = self.vekniss_hatchling_state_mut(guid) {
                    s.has_engaged = true;
                }
                self.set_in_combat_with_zone(guid);
                let was_attacked = self.ai.get(&guid).is_some_and(|ai| {
                    matches!(&ai.script, Some(CreatureScriptAi::VeknissHatchling(s)) if s.was_attacked)
                });
                if !was_attacked {
                    // `SelectAttackingTarget(NEAREST, 0)` (cpp 167).
                    if let Some(target) = self.select_attacking_target(guid, 3, 0, 0) {
                        // Fork bails when the target is >200yd out (cpp 169).
                        let far = match (self.unit_position(guid), self.unit_position(target)) {
                            (Some(a), Some(b)) => {
                                let dx = a.x - b.x;
                                let dy = a.y - b.y;
                                dx * dx + dy * dy > 200.0 * 200.0
                            }
                            _ => true,
                        };
                        if far {
                            return;
                        }
                        self.add_threat(guid, target, 1.0);
                        self.attack_start(guid, target);
                    }
                }
            } else {
                if let Some(s) = self.vekniss_hatchling_state_mut(guid) {
                    s.engage_timer_ms -= diff_ms;
                }
                return;
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    fn fankriss_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FankrissAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Fankriss(s)) => Some(s),
            _ => None,
        })
    }

    /// Fisher-Yates shuffle of a 3-slot order triple via the map RNG.
    fn fankriss_shuffle3(&mut self, a: &mut u8, b: &mut u8, c: &mut u8) {
        let mut slots = [*a, *b, *c];
        for i in (1..3).rev() {
            let j = self.rng.urand(0, i as u32) as usize;
            slots.swap(i, j);
        }
        *a = slots[0];
        *b = slots[1];
        *c = slots[2];
    }

    /// `boss_fankrissAI::ReinitializeWebTimers` (cpp 313-325).
    fn fankriss_reinitialize_web_timers(&mut self, guid: ObjectGuid, add_ms: u32) {
        let (o0, o1, o2) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Fankriss(s)) => {
                    Some((s.entangle_order_0, s.entangle_order_1, s.entangle_order_2))
                }
                _ => None,
            })
            .unwrap_or((0, 1, 2));
        let (mut a, mut b, mut c) = (o0, o1, o2);
        self.fankriss_shuffle3(&mut a, &mut b, &mut c);
        let t0 = self.rng.urand(2000 + add_ms, 18_000 + add_ms);
        let t1 = self.rng.urand(15_000 + add_ms, 28_000 + add_ms);
        let t2 = self.rng.urand(25_000 + add_ms, 45_000 + add_ms);
        if let Some(s) = self.fankriss_state_mut(guid) {
            s.entangle_order_0 = a;
            s.entangle_order_1 = b;
            s.entangle_order_2 = c;
            s.entangle_timer_0_ms = t0;
            s.entangle_timer_1_ms = t1;
            s.entangle_timer_2_ms = t2;
            s.entangle_cast_0 = false;
            s.entangle_cast_1 = false;
            s.entangle_cast_2 = false;
            s.entangle_rotation_timer_ms = 45_000 + add_ms;
        }
    }

    /// `boss_fankrissAI::Reset` (cpp 234-255).
    pub(super) fn fankriss_reset(&mut self, guid: ObjectGuid) {
        let mortal = self.rng.urand(4000, 8000);
        let worm0 = self.rng.urand(20_000, 30_000);
        if let Some(s) = self.fankriss_state_mut(guid) {
            s.mortal_wound_timer_ms = mortal;
            s.worm_should_0 = true;
            s.worm_spawned_0 = false;
            s.worm_spawn_0_ms = worm0;
            s.worm_enrage_0_ms = FANKRISS_WORM_ENRAGE_BASE_MS;
            s.worm_should_1 = false;
            s.worm_should_2 = false;
            s.num_worms_last_wave = 1;
            s.evade_check_timer_ms = 2500;
            s.alive_hatchlings = 0;
            s.hatchling_batches.clear();
        }
        self.fankriss_reinitialize_web_timers(guid, 8000);
        let (mut a, mut b, mut c) = (0u8, 1u8, 2u8);
        self.fankriss_shuffle3(&mut a, &mut b, &mut c);
        if let Some(s) = self.fankriss_state_mut(guid) {
            s.worm_loc_order_0 = a;
            s.worm_loc_order_1 = b;
            s.worm_loc_order_2 = c;
        }
    }

    /// `boss_fankrissAI::MoveInLineOfSight` (100yd pull + base, cpp 257-265).
    pub(super) fn fankriss_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // NEEDS-MAP-HELPER: feign-death aura check; proximity pull itself:
        let in_combat = self.ai_in_combat(guid);
        let dist_ok = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 100.0 * 100.0
            }
            _ => false,
        };
        if self.players.contains_key(&who) && !in_combat && dist_ok {
            self.attack_start(guid, who);
        }
    }

    /// `boss_fankrissAI::Aggro`.
    pub(super) fn fankriss_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_FANKRISS, IN_PROGRESS);
    }

    /// `boss_fankrissAI::JustReachedHome`.
    pub(super) fn fankriss_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_FANKRISS, AQ40_FAIL);
    }

    /// `boss_fankrissAI::JustDied`.
    pub(super) fn fankriss_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_FANKRISS, DONE);
    }

    /// `boss_fankrissAI::JustSummoned` (cpp 285-299).
    pub(super) fn fankriss_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let entry = self.creatures.get(&created).map(|c| c.info.entry);
        if entry == Some(FANKRISS_NPC_HATCHLING) {
            if let Some(s) = self.fankriss_state_mut(guid) {
                s.alive_hatchlings += 1;
            }
        } else if entry == Some(FANKRISS_NPC_SPAWN) {
            self.set_in_combat_with_zone(created);
            // `SelectAttackingTarget(RANDOM, 0)` (cpp 294).
            if let Some(target) = self.select_random_hostile(guid) {
                self.attack_start(created, target);
            }
        }
    }

    /// `boss_fankrissAI::SummonedCreatureJustDied` (cpp 301-311).
    pub(super) fn fankriss_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        let entry = self.creatures.get(&victim).map(|c| c.info.entry);
        if entry != Some(FANKRISS_NPC_HATCHLING) {
            return;
        }
        if let Some(s) = self.fankriss_state_mut(guid) {
            for batch in &mut s.hatchling_batches {
                batch.retain(|g| *g != victim);
            }
            s.alive_hatchlings = s.alive_hatchlings.saturating_sub(1);
        }
    }

    /// `boss_fankrissAI::GetHatchlingSpawnAmount` (cpp 327-334).
    fn fankriss_hatchling_spawn_amount(&mut self, guid: ObjectGuid) -> usize {
        let alive = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Fankriss(s)) => Some(s.alive_hatchlings as usize),
                _ => None,
            })
            .unwrap_or(0);
        let mut amount =
            FANKRISS_MAX_HATCHLINGS_PER_WEB.min(FANKRISS_MAX_HATCHLINGS.saturating_sub(alive));
        if amount > 2 {
            amount = self.rng.urand(2, amount as u32) as usize;
        }
        amount
    }

    /// `boss_fankrissAI::SummonHatchling` (cpp 335-341).
    fn fankriss_summon_hatchling(
        &mut self,
        guid: ObjectGuid,
        batch: &mut Vec<ObjectGuid>,
        x: f32,
        y: f32,
        z: f32,
    ) {
        if let Some(created) = self.summon_creature(
            FANKRISS_NPC_HATCHLING,
            Position::new(x, y, z, 0.0),
            guid,
            FANKRISS_TEMPSUMMON_TIMED_OOC,
            65_000,
        ) {
            batch.push(created);
        }
    }

    /// `boss_fankrissAI::HandleHatchlings` (cpp 343-405;
    /// `ALWAYS_HATCHLINGS_IN_3_LOCATIONS` defined).
    fn fankriss_handle_hatchlings(&mut self, guid: ObjectGuid, diff_ms: u32) {
        for i in 0..3u8 {
            let (cast, timer) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Fankriss(s)) => Some(match i {
                        0 => (s.entangle_cast_0, s.entangle_timer_0_ms),
                        1 => (s.entangle_cast_1, s.entangle_timer_1_ms),
                        _ => (s.entangle_cast_2, s.entangle_timer_2_ms),
                    }),
                    _ => None,
                })
                .unwrap_or((true, 0));
            if cast {
                continue;
            }
            // Set only when this tick fires the web (fork spawns the batch
            // in the same iteration, not on later ticks).
            let mut fired = false;
            if timer < diff_ms {
                let order = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Fankriss(s)) => Some(match i {
                            0 => s.entangle_order_0,
                            1 => s.entangle_order_1,
                            _ => s.entangle_order_2,
                        }),
                        _ => None,
                    })
                    .unwrap_or(0);
                let spell = match order {
                    0 => FANKRISS_SPELL_ENTANGLE_1,
                    1 => FANKRISS_SPELL_ENTANGLE_2,
                    _ => FANKRISS_SPELL_ENTANGLE_3,
                };
                // `SelectAttackingTarget(RANDOM, 0, nullptr, SELECT_FLAG_PLAYER)`
                // (cpp 355).
                if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x002)
                    && self.do_cast_spell_if_can(guid, spell, CastTarget::Unit(target))
                    && let Some(s) = self.fankriss_state_mut(guid)
                {
                    match i {
                        0 => s.entangle_cast_0 = true,
                        1 => s.entangle_cast_1 = true,
                        _ => s.entangle_cast_2 = true,
                    }
                    fired = true;
                }
            } else if let Some(s) = self.fankriss_state_mut(guid) {
                match i {
                    0 => s.entangle_timer_0_ms -= diff_ms,
                    1 => s.entangle_timer_1_ms -= diff_ms,
                    _ => s.entangle_timer_2_ms -= diff_ms,
                }
            }
            // Hatchlings in all 3 web locations per cast web.
            if fired {
                let mut batch = Vec::new();
                for (x, y, z) in [
                    (-8_043.01, 1254.2, -84.19),
                    (-8_003.0, 1222.9, -82.1),
                    (-8_022.68, 1150.08, -89.33),
                ] {
                    let amount = self.fankriss_hatchling_spawn_amount(guid);
                    for _ in 0..amount {
                        self.fankriss_summon_hatchling(guid, &mut batch, x, y, z);
                    }
                }
                if let Some(s) = self.fankriss_state_mut(guid) {
                    s.hatchling_batches.push(batch);
                }
            }
        }
        let all_cast = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Fankriss(s)) if s.entangle_cast_0 && s.entangle_cast_1 && s.entangle_cast_2)
        });
        let rotation_due = {
            let Some(s) = self.fankriss_state_mut(guid) else {
                return;
            };
            if all_cast && s.entangle_rotation_timer_ms < diff_ms {
                true
            } else {
                s.entangle_rotation_timer_ms = s.entangle_rotation_timer_ms.saturating_sub(diff_ms);
                false
            }
        };
        if rotation_due {
            self.fankriss_reinitialize_web_timers(guid, 0);
        }
    }

    /// `boss_fankrissAI::SummonWorm` (cpp 407-419).
    fn fankriss_summon_worm(&mut self, guid: ObjectGuid, x: f32, y: f32, z: f32, enrage_ms: u32) {
        if let Some(created) = self.summon_creature(
            FANKRISS_NPC_SPAWN,
            Position::new(x, y, z, 0.0),
            guid,
            FANKRISS_TEMPSUMMON_TIMED_OOC,
            50_000,
        ) {
            // Fork `dynamic_cast` + error log (cpp 411-416): no-op on mismatch.
            if let Some(ai) = self.ai.get_mut(&created) {
                if let Some(CreatureScriptAi::SpawnFankriss(s)) = &mut ai.script {
                    s.enrage_timer_ms = enrage_ms;
                }
            }
        }
    }

    /// `boss_fankrissAI::UpdateAI` (cpp 421-519).
    #[allow(clippy::too_many_lines)]
    pub(super) fn fankriss_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Out-of-combat zone-in pull check (cpp 423-443).
        if !self.ai_in_combat(guid) {
            // NEEDS-MAP-HELPER: player Z (`> -70` skip), 3D distance to the
            // pull center (-8074.88, 1193.64, -92.11) + LOS (cpp 434-437);
            // 2D proximity approximation:
            let me = self.unit_position(guid).unwrap_or_default();
            let dx = me.x - -8_074.88;
            let dy = me.y - 1193.64;
            let mut pull: Option<ObjectGuid> = None;
            if dx * dx + dy * dy <= FANKRISS_PULL_DISTANCE * FANKRISS_PULL_DISTANCE {
                let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
                for p in players {
                    if self.unit_is_alive(p) {
                        pull = Some(p);
                        break;
                    }
                }
            }
            if let Some(p) = pull {
                self.attack_start(guid, p);
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Mortal Wound.
        let due = {
            let Some(s) = self.fankriss_state_mut(guid) else {
                return;
            };
            if s.mortal_wound_timer_ms < diff_ms {
                true
            } else {
                s.mortal_wound_timer_ms -= diff_ms;
                false
            }
        };
        let hoist82 = self.rng.urand(4000, 8000);
        if due
            && self.do_cast_spell_if_can(
                guid,
                FANKRISS_SPELL_MORTAL_WOUND,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.fankriss_state_mut(guid)
        {
            s.mortal_wound_timer_ms = hoist82;
        }
        // Worm waves (cpp 460-504).
        let waves = self.ai.get(&guid).and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::Fankriss(s)) => Some((
                s.worm_should_0,
                s.worm_spawned_0,
                s.worm_spawn_0_ms,
                s.worm_enrage_0_ms,
                s.worm_loc_order_0,
                s.worm_should_1,
                s.worm_spawned_1,
                s.worm_spawn_1_ms,
                s.worm_enrage_1_ms,
                s.worm_loc_order_1,
                s.worm_should_2,
                s.worm_spawned_2,
                s.worm_spawn_2_ms,
                s.worm_enrage_2_ms,
                s.worm_loc_order_2,
            )),
            _ => None,
        });
        if let Some(w) = waves {
            let loc = |o: u8| -> (f32, f32, f32) {
                match o {
                    0 => (-8_076.53, 1120.37, -88.5),
                    1 => (-8_150.18, 1146.97, -87.45),
                    _ => (-8_023.31, 1242.42, -83.47),
                }
            };
            let mut all_spawned = true;
            let flags = [(w.0, w.1, w.2), (w.5, w.6, w.7), (w.10, w.11, w.12)];
            for (idx, (should, have, timer)) in flags.iter().enumerate() {
                if *should && !*have {
                    if *timer < diff_ms {
                        let (x, y, z) = loc(match idx {
                            0 => w.4,
                            1 => w.9,
                            _ => w.14,
                        });
                        let enrage = match idx {
                            0 => w.3,
                            1 => w.8,
                            _ => w.13,
                        };
                        self.fankriss_summon_worm(guid, x, y, z, enrage);
                        if let Some(s) = self.fankriss_state_mut(guid) {
                            match idx {
                                0 => s.worm_spawned_0 = true,
                                1 => s.worm_spawned_1 = true,
                                _ => s.worm_spawned_2 = true,
                            }
                        }
                    } else {
                        all_spawned = false;
                        if let Some(s) = self.fankriss_state_mut(guid) {
                            match idx {
                                0 => s.worm_spawn_0_ms -= diff_ms,
                                1 => s.worm_spawn_1_ms -= diff_ms,
                                _ => s.worm_spawn_2_ms -= diff_ms,
                            }
                        }
                    }
                }
            }
            if all_spawned {
                let (mut a, mut b, mut c) = (0u8, 1u8, 2u8);
                self.fankriss_shuffle3(&mut a, &mut b, &mut c);
                let count = self.rng.urand(1, 3);
                let last = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Fankriss(s)) => Some(s.num_worms_last_wave),
                        _ => None,
                    })
                    .unwrap_or(1);
                let mut prev = 0u32;
                for i in 0..3u32 {
                    let should = i < count;
                    let (enrage, spawn) = if should {
                        let e = FANKRISS_WORM_ENRAGE_BASE_MS + FANKRISS_WORM_ENRAGE_ADDITION_MS * i;
                        let sp = if i == 0 {
                            18_000 + (last.saturating_sub(1)) * 7000 + self.rng.urand(0, 5000)
                        } else {
                            prev + self.rng.urand(4000, 8000)
                        };
                        prev = sp;
                        (e, sp)
                    } else {
                        (0, 0)
                    };
                    if let Some(s) = self.fankriss_state_mut(guid) {
                        match i {
                            0 => {
                                s.worm_should_0 = should;
                                s.worm_spawned_0 = false;
                                s.worm_enrage_0_ms = enrage;
                                s.worm_spawn_0_ms = spawn;
                            }
                            1 => {
                                s.worm_should_1 = should;
                                s.worm_spawned_1 = false;
                                s.worm_enrage_1_ms = enrage;
                                s.worm_spawn_1_ms = spawn;
                            }
                            _ => {
                                s.worm_should_2 = should;
                                s.worm_spawned_2 = false;
                                s.worm_enrage_2_ms = enrage;
                                s.worm_spawn_2_ms = spawn;
                            }
                        }
                    }
                }
                if let Some(s) = self.fankriss_state_mut(guid) {
                    s.worm_loc_order_0 = a;
                    s.worm_loc_order_1 = b;
                    s.worm_loc_order_2 = c;
                    s.num_worms_last_wave = count;
                }
            }
        }
        self.fankriss_handle_hatchlings(guid, diff_ms);
        // Leash: evade past the tunnel mouth (cpp 511-518).
        let due = {
            let Some(s) = self.fankriss_state_mut(guid) else {
                return;
            };
            if s.evade_check_timer_ms < diff_ms {
                s.evade_check_timer_ms = 2500;
                true
            } else {
                s.evade_check_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `GetPositionY` 2D evade gate (fork: y > 1400 → evade); the
            // position read is `unit_position` (already ported).
            let y = self.unit_position(guid).map_or(0.0, |p| p.y);
            if y > 1400.0 {
                self.enter_evade_mode(guid);
            }
        }
    }

    fn kri_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KriAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Kri(s)) => Some(s),
            _ => None,
        })
    }

    fn yauj_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut YaujAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Yauj(s)) => Some(s),
            _ => None,
        })
    }

    fn vem_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VemAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Vem(s)) => Some(s),
            _ => None,
        })
    }

    /// Shared `boss_bug_trioAI::Reset` base fields.
    fn bug_trio_base_reset(&mut self, guid: ObjectGuid) {
        let apply = |base: &mut BugTrioBase| {
            base.is_eating = false;
            base.evade_check_timer_ms = 2500;
        };
        if let Some(ai) = self.ai.get_mut(&guid) {
            match &mut ai.script {
                Some(CreatureScriptAi::Kri(s)) => apply(&mut s.base),
                Some(CreatureScriptAi::Yauj(s)) => apply(&mut s.base),
                Some(CreatureScriptAi::Vem(s)) => apply(&mut s.base),
                _ => {}
            }
        }
    }

    /// `boss_kriAI::Reset` (+ trio base).
    pub(super) fn kri_reset(&mut self, guid: ObjectGuid) {
        self.bug_trio_base_reset(guid);
        let cleave = self.rng.urand(4000, 8000);
        let thrash = self.rng.urand(4000, 7000);
        let volley = self.rng.urand(8000, 10_000);
        if let Some(s) = self.kri_state_mut(guid) {
            s.cleave_timer_ms = cleave;
            s.thrash_timer_ms = thrash;
            s.toxic_volley_timer_ms = volley;
        }
    }

    /// `boss_yaujAI::Reset` (+ trio base).
    pub(super) fn yauj_reset(&mut self, guid: ObjectGuid) {
        self.bug_trio_base_reset(guid);
        let heal = self.rng.urand(10_000, 20_000);
        let fear = self.rng.urand(10_000, 20_000);
        let ravage = self.rng.urand(4000, 9000);
        if let Some(s) = self.yauj_state_mut(guid) {
            s.heal_timer_ms = heal;
            s.fear_timer_ms = fear;
            s.ravage_timer_ms = ravage;
        }
    }

    /// `boss_vemAI::Reset` (+ trio base).
    pub(super) fn vem_reset(&mut self, guid: ObjectGuid) {
        self.bug_trio_base_reset(guid);
        let charge = self.rng.urand(10_000, 15_000);
        let kb = self.rng.urand(15_000, 20_000);
        let kd = self.rng.urand(5000, 8000);
        if let Some(s) = self.vem_state_mut(guid) {
            s.charge_timer_ms = charge;
            s.knockback_timer_ms = kb;
            s.knockdown_timer_ms = kd;
        }
    }

    /// Shared `boss_bug_trioAI::JustReachedHome`.
    fn bug_trio_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_BUG_TRIO, AQ40_FAIL);
    }

    pub(super) fn kri_just_reached_home(&mut self, guid: ObjectGuid) {
        self.bug_trio_just_reached_home(guid);
    }

    pub(super) fn yauj_just_reached_home(&mut self, guid: ObjectGuid) {
        self.bug_trio_just_reached_home(guid);
    }

    pub(super) fn vem_just_reached_home(&mut self, guid: ObjectGuid) {
        self.bug_trio_just_reached_home(guid);
    }

    /// Shared `boss_bug_trioAI::EnterEvadeMode` pre-base (cpp 65-70).
    fn bug_trio_enter_evade(&mut self, guid: ObjectGuid) {
        // `UpdateSpeed(MOVE_RUN, false)` restore (cpp 68): template run speed.
        let run = self.creatures.get(&guid).map_or(0.0, |c| c.info.speed_run);
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, run);
    }

    pub(super) fn kri_enter_evade(&mut self, guid: ObjectGuid) {
        self.bug_trio_enter_evade(guid);
    }

    pub(super) fn yauj_enter_evade(&mut self, guid: ObjectGuid) {
        self.bug_trio_enter_evade(guid);
    }

    pub(super) fn vem_enter_evade(&mut self, guid: ObjectGuid) {
        self.bug_trio_enter_evade(guid);
    }

    /// Shared `boss_bug_trioAI::Aggro`: slain-bug count reset on pull.
    fn bug_trio_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_BUG_TRIO, IN_PROGRESS);
    }

    pub(super) fn kri_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.bug_trio_aggro(guid, who);
    }

    pub(super) fn yauj_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.bug_trio_aggro(guid, who);
    }

    pub(super) fn vem_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.bug_trio_aggro(guid, who);
    }

    /// Shared `boss_bug_trioAI::MoveInLineOfSight` (60yd + LOS pull, cpp 79-87).
    fn bug_trio_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // NEEDS-MAP-HELPER: feign-death aura check + `IsWithinLOSInMap`;
        // proximity pull itself:
        let in_combat = self.ai_in_combat(guid);
        let dist_ok = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 60.0 * 60.0
            }
            _ => false,
        };
        if self.players.contains_key(&who) && !in_combat && dist_ok {
            self.attack_start(guid, who);
        }
    }

    pub(super) fn kri_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.bug_trio_move_in_line_of_sight(guid, who);
    }

    pub(super) fn yauj_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.bug_trio_move_in_line_of_sight(guid, who);
    }

    pub(super) fn vem_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.bug_trio_move_in_line_of_sight(guid, who);
    }

    /// Shared `boss_bug_trioAI::JustDied` (cpp 89-108).
    fn bug_trio_just_died(&mut self, guid: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_BUG_TRIO, AQ40_SPECIAL);
        if self.aq40_encounter(AQ40_TYPE_BUG_TRIO as usize) != DONE {
            // NEEDS-MAP-HELPER: `SetLootRecipient(nullptr)` +
            // `ForcedDespawn(4000)` on self (cpp 95-96).
            for entry in [BUGTRIO_NPC_KRI, BUGTRIO_NPC_YAUJ, BUGTRIO_NPC_VEM] {
                if let Some(mate) = self.find_creature_by_entry(entry) {
                    if mate != guid {
                        self.bug_trio_trigger_devour(mate, guid);
                    }
                }
            }
        }
    }

    /// Shared `boss_bug_trioAI::TriggerDevour` (cpp 126-137).
    fn bug_trio_trigger_devour(&mut self, guid: ObjectGuid, corpse: ObjectGuid) {
        if !self.unit_is_alive(guid) {
            return;
        }
        let pos = self.unit_position(corpse).unwrap_or_default();
        let apply = |base: &mut BugTrioBase| {
            base.devour_timer_ms = 4000;
            base.is_eating = true;
        };
        if let Some(ai) = self.ai.get_mut(&guid) {
            match &mut ai.script {
                Some(CreatureScriptAi::Kri(s)) => apply(&mut s.base),
                Some(CreatureScriptAi::Yauj(s)) => apply(&mut s.base),
                Some(CreatureScriptAi::Vem(s)) => apply(&mut s.base),
                _ => {}
            }
        }
        // `UpdateSpeed(MOVE_RUN, true, 2.7f)` + `SetTargetGuid()` (cpp 133-136);
        // movement itself:
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, 2.7);
        self.bot_set_target(guid, ObjectGuid::EMPTY);
        self.creature_move_point(
            guid,
            1,
            Position::new(pos.x, pos.y, pos.z, 0.0),
            0,
            0.0,
            0.0,
        );
    }

    /// Shared `boss_bug_trioAI::LeashEncounter` (cpp 139-163).
    fn bug_trio_leash_encounter(&mut self, guid: ObjectGuid) {
        let _ = guid;
        for entry in [BUGTRIO_NPC_KRI, BUGTRIO_NPC_YAUJ, BUGTRIO_NPC_VEM] {
            if let Some(mate) = self.find_creature_by_entry(entry) {
                if self.unit_is_alive(mate) {
                    self.enter_evade_mode(mate);
                } else {
                    // `Respawn()` on the mate (cpp 144).
                    self.respawn_creature(mate);
                }
            }
        }
    }

    /// Shared base `UpdateAI` head: devour phase (cpp 172-189). Returns false
    /// when the tick is consumed (still devouring).
    fn bug_trio_update_devour(&mut self, guid: ObjectGuid, diff_ms: u32) -> bool {
        let eating = self.ai.get(&guid).is_some_and(|ai| match &ai.script {
            Some(CreatureScriptAi::Kri(s)) => s.base.is_eating,
            Some(CreatureScriptAi::Yauj(s)) => s.base.is_eating,
            Some(CreatureScriptAi::Vem(s)) => s.base.is_eating,
            _ => false,
        });
        if !eating {
            return true;
        }
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Kri(s)) => Some(s.base.devour_timer_ms),
                Some(CreatureScriptAi::Yauj(s)) => Some(s.base.devour_timer_ms),
                Some(CreatureScriptAi::Vem(s)) => Some(s.base.devour_timer_ms),
                _ => None,
            })
            .unwrap_or(0);
        if timer < diff_ms {
            self.do_reset_threat(guid);
            let victim = self.unit_victim(guid);
            let apply = |base: &mut BugTrioBase| {
                base.is_eating = false;
            };
            if let Some(ai) = self.ai.get_mut(&guid) {
                match &mut ai.script {
                    Some(CreatureScriptAi::Kri(s)) => apply(&mut s.base),
                    Some(CreatureScriptAi::Yauj(s)) => apply(&mut s.base),
                    Some(CreatureScriptAi::Vem(s)) => apply(&mut s.base),
                    _ => {}
                }
            }
            // NEEDS-MAP-HELPER: `SetHealth(GetMaxHealth())` (cpp 179);
            // `SetTargetGuid` + `UpdateSpeed(MOVE_RUN, false)` (cpp 180-181);
            // chase itself:
            if let Some(v) = victim {
                self.creature_move_chase(guid, v, 0.0, 0.0);
            }
        } else {
            let dec = |base: &mut BugTrioBase| {
                base.devour_timer_ms -= diff_ms;
            };
            if let Some(ai) = self.ai.get_mut(&guid) {
                match &mut ai.script {
                    Some(CreatureScriptAi::Kri(s)) => dec(&mut s.base),
                    Some(CreatureScriptAi::Yauj(s)) => dec(&mut s.base),
                    Some(CreatureScriptAi::Vem(s)) => dec(&mut s.base),
                    _ => {}
                }
            }
            return false;
        }
        true
    }

    /// Shared base `UpdateAI` tail: room leash (cpp 197-205).
    fn bug_trio_update_leash(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Kri(s)) => Some(s.base.evade_check_timer_ms),
                Some(CreatureScriptAi::Yauj(s)) => Some(s.base.evade_check_timer_ms),
                Some(CreatureScriptAi::Vem(s)) => Some(s.base.evade_check_timer_ms),
                _ => None,
            })
            .unwrap_or(0);
        if timer < diff_ms {
            let dec = |base: &mut BugTrioBase| {
                base.evade_check_timer_ms = 2500;
            };
            if let Some(ai) = self.ai.get_mut(&guid) {
                match &mut ai.script {
                    Some(CreatureScriptAi::Kri(s)) => dec(&mut s.base),
                    Some(CreatureScriptAi::Yauj(s)) => dec(&mut s.base),
                    Some(CreatureScriptAi::Vem(s)) => dec(&mut s.base),
                    _ => {}
                }
            }
            // 2D leash-box read via `unit_position` (already ported).
            let (x, y) = self.unit_position(guid).map_or((0.0, 0.0), |p| (p.x, p.y));
            if y < 2060.0 && x > -8600.0 {
                self.bug_trio_leash_encounter(guid);
            }
        } else {
            let dec = |base: &mut BugTrioBase| {
                base.evade_check_timer_ms -= diff_ms;
            };
            if let Some(ai) = self.ai.get_mut(&guid) {
                match &mut ai.script {
                    Some(CreatureScriptAi::Kri(s)) => dec(&mut s.base),
                    Some(CreatureScriptAi::Yauj(s)) => dec(&mut s.base),
                    Some(CreatureScriptAi::Vem(s)) => dec(&mut s.base),
                    _ => {}
                }
            }
        }
    }

    /// `boss_kriAI::JustDied` (cpp 228-234).
    pub(super) fn kri_just_died(&mut self, guid: ObjectGuid) {
        self.aq_triggered_cast(guid, BUGTRIO_SPELL_SUMMON_CLOUD, CastTarget::SelfCast);
        self.bug_trio_just_died(guid);
    }

    /// `boss_yaujAI::JustDied` (cpp 294-310).
    pub(super) fn yauj_just_died(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `GetRandomPoint(40.0f)` + room-center LOS check
        // (cpp 303-307); random-point approximation:
        let me = self.unit_position(guid).unwrap_or_default();
        for _ in 0..10 {
            let p = self.random_point(me, 40.0);
            let (x, y, z) = p.map_or((me.x, me.y, me.z), |q| (q.x, q.y, q.z));
            self.summon_creature(
                BUGTRIO_NPC_YAUJ_BROOD,
                Position::new(x, y, z, 0.0),
                guid,
                FANKRISS_TEMPSUMMON_TIMED_OOC,
                10_000,
            );
        }
        self.bug_trio_just_died(guid);
    }

    /// `boss_vemAI::JustDied` (cpp 384-389).
    pub(super) fn vem_just_died(&mut self, guid: ObjectGuid) {
        self.aq_triggered_cast(guid, BUGTRIO_SPELL_VENGEANCE, CastTarget::SelfCast);
        self.bug_trio_just_died(guid);
    }

    // NO-DISPATCHER-YET: `boss_bug_trioAI::CorpseRemoved` (cpp 110-114,
    // `DoScriptText(EMOTE_DEVOUR)`) — no `corpse_removed` dispatcher.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn bug_trio_corpse_removed(&mut self, guid: ObjectGuid) {
        self.do_script_text(BUGTRIO_EMOTE_DEVOUR, guid, None, -1);
    }

    /// Shared `boss_bug_trioAI::MovementInform` (cpp 116-123).
    #[allow(clippy::unused_self)]
    fn bug_trio_movement_inform(&mut self, guid: ObjectGuid, _point_id: u32) {
        // `MoveIdle` after reaching the corpse (cpp 122).
        self.creature_move_idle(guid);
    }

    pub(super) fn kri_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        self.bug_trio_movement_inform(guid, point_id);
    }

    pub(super) fn yauj_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        self.bug_trio_movement_inform(guid, point_id);
    }

    pub(super) fn vem_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        self.bug_trio_movement_inform(guid, point_id);
    }

    /// `boss_yaujAI::SpellHit` (cpp 287-293).
    pub(super) fn yauj_spell_hit(&mut self, guid: ObjectGuid, _caster: ObjectGuid, _spell_id: u32) {
        // Fork `HasAuraType`/`RemoveSpellsCausingAura(MOD_CASTING_SPEED_NOT_STACK)`
        // (boss_bug_trio.cpp:287-293; Curse of Tongues / Mind-Numbing immunity).
        self.remove_spells_causing_aura(
            guid,
            mangos_spells::defines::aura::MOD_CASTING_SPEED_NOT_STACK,
        );
    }

    /// `boss_yaujAI::JustSummoned` (cpp 312-318).
    pub(super) fn yauj_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let _ = guid;
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(BUGTRIO_NPC_YAUJ_BROOD) {
            return;
        }
        self.set_in_combat_with_zone(created);
    }

    /// `boss_vemAI::SpellHitTarget` (cpp 391-398).
    pub(super) fn vem_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != BUGTRIO_SPELL_KNOCKBACK {
            return;
        }
        // Fork gates on `pTarget->GetTypeId() == TYPEID_PLAYER` (cpp 393).
        if !self.players.contains_key(&target) {
            return;
        }
        if let Some(victim) = self.unit_victim(guid) {
            self.modify_threat_percent_of(guid, victim, -80);
        }
    }

    /// `boss_kriAI::UpdateAI` via `UpdateBugAI` (cpp 167-206 + 235-265).
    pub(super) fn kri_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if !self.bug_trio_update_devour(guid, diff_ms) {
            return;
        }
        let due = {
            let Some(s) = self.kri_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        let hoist81 = self.rng.urand(5000, 12_000);
        if due
            && self.do_cast_spell_if_can(guid, BUGTRIO_SPELL_CLEAVE, CastTarget::Unit(victim))
            && let Some(s) = self.kri_state_mut(guid)
        {
            s.cleave_timer_ms = hoist81;
        }
        let due = {
            let Some(s) = self.kri_state_mut(guid) else {
                return;
            };
            if s.toxic_volley_timer_ms < diff_ms {
                true
            } else {
                s.toxic_volley_timer_ms -= diff_ms;
                false
            }
        };
        let hoist80 = self.rng.urand(8000, 14_000);
        if due
            && self.do_cast_spell_if_can(guid, BUGTRIO_SPELL_TOXIC_VOLLEY, CastTarget::SelfCast)
            && let Some(s) = self.kri_state_mut(guid)
        {
            s.toxic_volley_timer_ms = hoist80;
        }
        let due = {
            let Some(s) = self.kri_state_mut(guid) else {
                return;
            };
            if s.thrash_timer_ms < diff_ms {
                true
            } else {
                s.thrash_timer_ms -= diff_ms;
                false
            }
        };
        let hoist79 = self.rng.urand(2000, 8000);
        if due
            && self.do_cast_spell_if_can(guid, BUGTRIO_SPELL_THRASH, CastTarget::SelfCast)
            && let Some(s) = self.kri_state_mut(guid)
        {
            s.thrash_timer_ms = hoist79;
        }
        self.bug_trio_update_leash(guid, diff_ms);
    }

    /// `boss_yaujAI::UpdateAI` via `UpdateBugAI` (cpp 167-206 + 320-362).
    pub(super) fn yauj_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if !self.bug_trio_update_devour(guid, diff_ms) {
            return;
        }
        // Fear + threat wipe.
        let due = {
            let Some(s) = self.yauj_state_mut(guid) else {
                return;
            };
            if s.fear_timer_ms < diff_ms {
                true
            } else {
                s.fear_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, BUGTRIO_SPELL_FEAR, CastTarget::SelfCast) {
            self.do_reset_threat(guid);
            if let Some(s) = self.yauj_state_mut(guid) {
                s.fear_timer_ms = 20_000;
            }
        }
        // Heal: self under 93%, else lowest-HP friendly in 100yd.
        let due = {
            let Some(s) = self.yauj_state_mut(guid) else {
                return;
            };
            if s.heal_timer_ms < diff_ms {
                true
            } else {
                s.heal_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.creature_health_percent(guid) <= 93.0 {
                if self.do_cast_spell_if_can(guid, BUGTRIO_SPELL_HEAL, CastTarget::Unit(guid))
                    && let Some(s) = self.yauj_state_mut(guid)
                {
                    s.heal_timer_ms = 12_000;
                }
            } else {
                // NEEDS-MAP-HELPER: `FindLowestHpFriendlyUnit(100.0f)`
                // (cpp 343); lowest-HP live friendly approximation skipped:
                // no heal target resolved this tick.
            }
        }
        // Ravage.
        let due = {
            let Some(s) = self.yauj_state_mut(guid) else {
                return;
            };
            if s.ravage_timer_ms < diff_ms {
                true
            } else {
                s.ravage_timer_ms -= diff_ms;
                false
            }
        };
        let hoist78 = self.rng.urand(12_000, 20_000);
        if due
            && self.do_cast_spell_if_can(guid, BUGTRIO_SPELL_RAVAGE, CastTarget::Unit(victim))
            && let Some(s) = self.yauj_state_mut(guid)
        {
            s.ravage_timer_ms = hoist78;
        }
        self.bug_trio_update_leash(guid, diff_ms);
    }

    /// `boss_vemAI::UpdateAI` via `UpdateBugAI` (cpp 167-206 + 400-440).
    pub(super) fn vem_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if !self.bug_trio_update_devour(guid, diff_ms) {
            return;
        }
        // Charge (random target outside melee range).
        let due = {
            let Some(s) = self.vem_state_mut(guid) else {
                return;
            };
            if s.charge_timer_ms < diff_ms {
                true
            } else {
                s.charge_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `SelectAttackingTarget(RANDOM, 0, SPELL_CHARGE,
            // SELECT_FLAG_NOT_IN_MELEE_RANGE)` (cpp 406).
            let hoist77 = self.rng.urand(15_000, 20_000);
            if let Some(target) = self.select_attacking_target_for_spell(
                guid,
                0,
                0,
                Some(BUGTRIO_SPELL_CHARGE),
                0x080,
            ) && self.do_cast_spell_if_can(guid, BUGTRIO_SPELL_CHARGE, CastTarget::Unit(target))
                && let Some(s) = self.vem_state_mut(guid)
            {
                s.charge_timer_ms = hoist77;
            }
        }
        // Knock Away (melee-range victim, not stunned).
        let due = {
            let Some(s) = self.vem_state_mut(guid) else {
                return;
            };
            if s.knockback_timer_ms < diff_ms {
                true
            } else {
                s.knockback_timer_ms -= diff_ms;
                false
            }
        };
        let hoist76 = self.rng.urand(10_000, 14_000);
        if due
            // Fork victim `!HasUnitState(UNIT_STATE_STUNNED)` gate (cpp 418).
            && self.can_reach_melee(guid, victim)
            && !self.unit_base(victim).is_some_and(|u| u.has_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED))
            && self.do_cast_spell_if_can(guid, BUGTRIO_SPELL_KNOCKBACK, CastTarget::Unit(victim))
            && let Some(s) = self.vem_state_mut(guid)
        {
            s.knockback_timer_ms = hoist76;
        }
        // Knockdown (random melee-range target, cast on victim).
        let due = {
            let Some(s) = self.vem_state_mut(guid) else {
                return;
            };
            if s.knockdown_timer_ms < diff_ms {
                true
            } else {
                s.knockdown_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `SelectAttackingTarget(RANDOM, 0, SPELL_KNOCKDOWN,
            // SELECT_FLAG_IN_MELEE_RANGE)` (cpp 430): existence check only —
            // fork still casts on the victim.
            let hoist75 = self.rng.urand(15_000, 20_000);
            if self
                .select_attacking_target_for_spell(guid, 0, 0, Some(BUGTRIO_SPELL_KNOCKDOWN), 0x040)
                .is_some()
                && self.do_cast_spell_if_can(
                    guid,
                    BUGTRIO_SPELL_KNOCKDOWN,
                    CastTarget::Unit(victim),
                )
                && let Some(s) = self.vem_state_mut(guid)
            {
                s.knockdown_timer_ms = hoist75;
            }
        }
        self.bug_trio_update_leash(guid, diff_ms);
    }

    fn sartura_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SarturaAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Sartura(s)) => Some(s),
            _ => None,
        })
    }

    /// `boss_sarturaAI::Reset` (cpp 79-91).
    pub(super) fn sartura_reset(&mut self, guid: ObjectGuid) {
        let whirlwind = self.rng.urand(8000, 12_000);
        let aggro = self.rng.urand(5000, 7500);
        if let Some(s) = self.sartura_state_mut(guid) {
            s.cleave_timer_ms = 4000;
            s.whirlwind_timer_ms = whirlwind;
            s.whirlwind_end_timer_ms = 0;
            s.aggro_reset_timer_ms = aggro;
            s.enrage_hard_timer_ms = 600_000;
            s.is_enraged = false;
            s.evade_check_timer_ms = 2500;
        }
    }

    /// `boss_sarturaAI::MoveInLineOfSight` (85yd + LOS pull, cpp 93-101).
    pub(super) fn sartura_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // NEEDS-MAP-HELPER: feign-death aura check + `IsWithinLOSInMap`;
        // proximity pull itself:
        let in_combat = self.ai_in_combat(guid);
        let dist_ok = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 85.0 * 85.0
            }
            _ => false,
        };
        if self.players.contains_key(&who) && !in_combat && dist_ok {
            self.attack_start(guid, who);
        }
    }

    /// `boss_sarturaAI::EnterEvadeMode` pre-base (cpp 103-107).
    pub(super) fn sartura_enter_evade(&mut self, guid: ObjectGuid) {
        self.sartura_leash_encounter(guid);
    }

    /// `boss_sarturaAI::Aggro` (cpp 109-116).
    pub(super) fn sartura_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(SARTURA_SAY_AGGRO, guid, None, -1);
        self.set_in_combat_with_zone(guid);
        self.aq40_set_data(AQ40_TYPE_SARTURA, IN_PROGRESS);
    }

    /// `boss_sarturaAI::KilledUnit`.
    pub(super) fn sartura_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        self.do_script_text(SARTURA_SAY_SLAY, guid, None, -1);
    }

    /// `boss_sarturaAI::JustDied` (cpp 120-126).
    pub(super) fn sartura_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(SARTURA_SAY_DEATH, guid, None, -1);
        self.aq40_set_data(AQ40_TYPE_SARTURA, DONE);
    }

    /// `boss_sarturaAI::JustReachedHome`.
    pub(super) fn sartura_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_SARTURA, AQ40_FAIL);
    }

    /// `boss_sarturaAI::AssignRandomThreat` (cpp 134-144).
    #[allow(clippy::cast_precision_loss)]
    fn sartura_assign_random_threat(&mut self, guid: ObjectGuid) {
        // `IsWithinDist(pTarget, VISIBLE_RANGE)` (cpp 138): visibility-range
        // `IsWithinDist` visibility-range check unmodeled (cpp 138).
        self.do_reset_threat(guid);
        if let Some(target) = self.select_random_hostile(guid) {
            let amount = self.rng.urand(1000, 2000) as f32;
            self.add_threat(guid, target, amount);
        }
    }

    /// `boss_sarturaAI::LeashEncounter` (cpp 146-160).
    #[allow(clippy::unused_self)]
    fn sartura_leash_encounter(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: instance royal-guard GUID list
        // (`GetRoyalGuardGUIDList`) + mate respawn/evade (cpp 148-159).
        let _ = guid;
    }

    /// `boss_sarturaAI::UpdateAI` (cpp 162-266).
    #[allow(clippy::too_many_lines)]
    pub(super) fn sartura_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let in_whirlwind = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Sartura(s)) if s.whirlwind_end_timer_ms != 0)
        });
        if in_whirlwind {
            let due = {
                let Some(s) = self.sartura_state_mut(guid) else {
                    return;
                };
                if s.aggro_reset_timer_ms < diff_ms {
                    true
                } else {
                    s.aggro_reset_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.sartura_assign_random_threat(guid);
                let next = self.rng.urand(1000, 2000);
                if let Some(s) = self.sartura_state_mut(guid) {
                    s.aggro_reset_timer_ms = next;
                }
            }
            // Fork `<=` end-of-whirlwind (cpp 179).
            let end_timer = self
                .sartura_state_mut(guid)
                .map_or(0, |s| s.whirlwind_end_timer_ms);
            if end_timer <= diff_ms {
                let whirlwind = self.rng.urand(5000, 10_000);
                let aggro = self.rng.urand(3000, 7000);
                if let Some(s) = self.sartura_state_mut(guid) {
                    s.whirlwind_end_timer_ms = 0;
                    s.whirlwind_timer_ms = whirlwind;
                    s.aggro_reset_timer_ms = aggro;
                }
                // NEEDS-MAP-HELPER: `ApplyAttackTimePercentMod(BASE_ATTACK, 0,
                // true)` + `SetAttackTimer(BASE_ATTACK, 100)` (cpp 185-186).
            } else if let Some(s) = self.sartura_state_mut(guid) {
                s.whirlwind_end_timer_ms -= diff_ms;
            }
        } else {
            // Enter whirlwind.
            let due = {
                let Some(s) = self.sartura_state_mut(guid) else {
                    return;
                };
                if s.whirlwind_timer_ms < diff_ms {
                    true
                } else {
                    s.whirlwind_timer_ms -= diff_ms;
                    false
                }
            };
            if due && self.do_cast_spell_if_can(guid, SARTURA_SPELL_WHIRLWIND, CastTarget::SelfCast)
            {
                self.sartura_assign_random_threat(guid);
                let aggro = self.rng.urand(1000, 2000);
                if let Some(s) = self.sartura_state_mut(guid) {
                    s.whirlwind_end_timer_ms = 15_000;
                    s.aggro_reset_timer_ms = aggro;
                }
            }
            // Periodic retarget.
            let due = {
                let Some(s) = self.sartura_state_mut(guid) else {
                    return;
                };
                if s.aggro_reset_timer_ms < diff_ms {
                    true
                } else {
                    s.aggro_reset_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.sartura_assign_random_threat(guid);
                let next = self.rng.urand(3000, 7000);
                if let Some(s) = self.sartura_state_mut(guid) {
                    s.aggro_reset_timer_ms = next;
                }
            }
            // Sundering Cleave.
            let due = {
                let Some(s) = self.sartura_state_mut(guid) else {
                    return;
                };
                if s.cleave_timer_ms < diff_ms {
                    true
                } else {
                    s.cleave_timer_ms -= diff_ms;
                    false
                }
            };
            let hoist74 = self.rng.urand(3000, 4000);
            if due
                && self.do_cast_spell_if_can(guid, SARTURA_SPELL_CLEAVE, CastTarget::Unit(victim))
                && let Some(s) = self.sartura_state_mut(guid)
            {
                s.cleave_timer_ms = hoist74;
            }
        }
        // Soft enrage below 20% (triggered while whirlwinding, cpp 229).
        let enraged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Sartura(s)) if s.is_enraged),
        );
        let in_whirlwind = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Sartura(s)) if s.whirlwind_end_timer_ms != 0)
        });
        if !enraged && self.creature_health_percent(guid) <= 20.0 {
            let cast_ok = if in_whirlwind {
                self.aq_triggered_cast(guid, SARTURA_SPELL_ENRAGE, CastTarget::SelfCast)
            } else {
                self.do_cast_spell_if_can(guid, SARTURA_SPELL_ENRAGE, CastTarget::SelfCast)
            };
            if cast_ok {
                self.do_script_text(SARTURA_EMOTE_ENRAGE, guid, None, -1);
                if let Some(s) = self.sartura_state_mut(guid) {
                    s.is_enraged = true;
                }
            }
        }
        // Hard enrage after 10 minutes (fork `<=`, cpp 240).
        let hard_timer = self
            .sartura_state_mut(guid)
            .map_or(0, |s| s.enrage_hard_timer_ms);
        if hard_timer != 0 {
            if hard_timer <= diff_ms {
                let cast_ok = if in_whirlwind {
                    self.aq_triggered_cast(guid, SARTURA_SPELL_ENRAGEHARD, CastTarget::SelfCast)
                } else {
                    self.do_cast_spell_if_can(guid, SARTURA_SPELL_ENRAGEHARD, CastTarget::SelfCast)
                };
                if cast_ok {
                    self.do_script_text(SARTURA_EMOTE_ENRAGEHARD, guid, None, -1);
                    if let Some(s) = self.sartura_state_mut(guid) {
                        s.enrage_hard_timer_ms = 0;
                        s.is_enraged = true;
                    }
                }
            } else if let Some(s) = self.sartura_state_mut(guid) {
                s.enrage_hard_timer_ms -= diff_ms;
            }
        }
        // Leash past the throne room (cpp 255-265).
        let due = {
            let Some(s) = self.sartura_state_mut(guid) else {
                return;
            };
            if s.evade_check_timer_ms < diff_ms {
                s.evade_check_timer_ms = 2500;
                true
            } else {
                s.evade_check_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // 2D leash-line read via `unit_position` (already ported).
            let y = self.unit_position(guid).map_or(0.0, |p| p.y);
            if y > 1780.0 {
                self.enter_evade_mode(guid);
                self.sartura_leash_encounter(guid);
            }
        }
    }

    fn sartura_royal_guard_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut SarturaRoyalGuardAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SarturaRoyalGuard(s)) => Some(s),
            _ => None,
        })
    }

    /// `mob_sartura_royal_guardAI::Reset` (cpp 289-296).
    pub(super) fn sartura_royal_guard_reset(&mut self, guid: ObjectGuid) {
        let knockback = self.rng.urand(6000, 12_000);
        let whirlwind = self.rng.urand(8000, 10_000);
        let aggro = self.rng.urand(5000, 7500);
        if let Some(s) = self.sartura_royal_guard_state_mut(guid) {
            s.knockback_timer_ms = knockback;
            s.whirlwind_timer_ms = whirlwind;
            s.whirlwind_end_timer_ms = 0;
            s.aggro_reset_timer_ms = aggro;
            s.evade_check_timer_ms = 2500;
        }
    }

    /// `mob_sartura_royal_guardAI::Aggro`.
    pub(super) fn sartura_royal_guard_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `mob_sartura_royal_guardAI::AssignRandomThreat` (cpp 300-307).
    #[allow(clippy::cast_precision_loss)]
    fn sartura_royal_guard_assign_random_threat(&mut self, guid: ObjectGuid) {
        self.do_reset_threat(guid);
        if let Some(target) = self.select_random_hostile(guid) {
            let amount = self.rng.urand(1000, 2000) as f32;
            self.add_threat(guid, target, amount);
        }
    }

    /// `mob_sartura_royal_guardAI::LeashEncounter` (cpp 309-331).
    #[allow(clippy::unused_self)]
    fn sartura_royal_guard_leash_encounter(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: instance `GetSingleCreatureFromStorage` (Sartura)
        // + royal-guard GUID list + mate respawn/evade (cpp 311-330).
        let _ = guid;
    }

    /// `mob_sartura_royal_guardAI::UpdateAI` (cpp 333-406).
    #[allow(clippy::too_many_lines)]
    pub(super) fn sartura_royal_guard_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let in_whirlwind = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::SarturaRoyalGuard(s)) if s.whirlwind_end_timer_ms != 0)
        });
        if in_whirlwind {
            let due = {
                let Some(s) = self.sartura_royal_guard_state_mut(guid) else {
                    return;
                };
                if s.aggro_reset_timer_ms < diff_ms {
                    true
                } else {
                    s.aggro_reset_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.sartura_royal_guard_assign_random_threat(guid);
                let next = self.rng.urand(1000, 2000);
                if let Some(s) = self.sartura_royal_guard_state_mut(guid) {
                    s.aggro_reset_timer_ms = next;
                }
            }
            // Fork `<=` end-of-whirlwind (cpp 351).
            let end_timer = self
                .sartura_royal_guard_state_mut(guid)
                .map_or(0, |s| s.whirlwind_end_timer_ms);
            if end_timer <= diff_ms {
                let whirlwind = self.rng.urand(2000, 6000);
                let aggro = self.rng.urand(3000, 7000);
                if let Some(s) = self.sartura_royal_guard_state_mut(guid) {
                    s.whirlwind_end_timer_ms = 0;
                    s.whirlwind_timer_ms = whirlwind;
                    s.aggro_reset_timer_ms = aggro;
                }
            } else if let Some(s) = self.sartura_royal_guard_state_mut(guid) {
                s.whirlwind_end_timer_ms -= diff_ms;
            }
        } else {
            let due = {
                let Some(s) = self.sartura_royal_guard_state_mut(guid) else {
                    return;
                };
                if s.whirlwind_timer_ms < diff_ms {
                    true
                } else {
                    s.whirlwind_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    SARTURA_GUARD_SPELL_WHIRLWIND,
                    CastTarget::SelfCast,
                )
            {
                self.sartura_royal_guard_assign_random_threat(guid);
                let aggro = self.rng.urand(1000, 2000);
                if let Some(s) = self.sartura_royal_guard_state_mut(guid) {
                    s.whirlwind_end_timer_ms = 8000;
                    s.aggro_reset_timer_ms = aggro;
                }
            }
            let due = {
                let Some(s) = self.sartura_royal_guard_state_mut(guid) else {
                    return;
                };
                if s.aggro_reset_timer_ms < diff_ms {
                    true
                } else {
                    s.aggro_reset_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.sartura_royal_guard_assign_random_threat(guid);
                let next = self.rng.urand(3000, 7000);
                if let Some(s) = self.sartura_royal_guard_state_mut(guid) {
                    s.aggro_reset_timer_ms = next;
                }
            }
            // Knockback (melee-range only, cpp 385-392).
            let due = {
                let Some(s) = self.sartura_royal_guard_state_mut(guid) else {
                    return;
                };
                if s.knockback_timer_ms < diff_ms {
                    true
                } else {
                    s.knockback_timer_ms -= diff_ms;
                    false
                }
            };
            let hoist73 = self.rng.urand(8000, 14_000);
            if due
                && self.can_reach_melee(guid, victim)
                && self.do_cast_spell_if_can(
                    guid,
                    SARTURA_GUARD_SPELL_KNOCKBACK,
                    CastTarget::Unit(victim),
                )
                && let Some(s) = self.sartura_royal_guard_state_mut(guid)
            {
                s.knockback_timer_ms = hoist73;
            }
        }
        // Leash (cpp 397-405).
        let due = {
            let Some(s) = self.sartura_royal_guard_state_mut(guid) else {
                return;
            };
            if s.evade_check_timer_ms < diff_ms {
                s.evade_check_timer_ms = 2500;
                true
            } else {
                s.evade_check_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // 2D leash-line read via `unit_position` (already ported).
            let y = self.unit_position(guid).map_or(0.0, |p| p.y);
            if y > 1780.0 {
                self.sartura_royal_guard_leash_encounter(guid);
            }
        }
    }

    fn vekniss_guardian_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VeknissGuardianAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::VeknissGuardian(s)) => Some(s),
            _ => None,
        })
    }

    /// `mob_vekniss_guardianAI::Reset` (cpp 445-451).
    pub(super) fn vekniss_guardian_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.vekniss_guardian_state_mut(guid) {
            s.called_for_help = false;
            s.frenzied = false;
            s.emote_timer_ms = 0;
            s.evade_check_timer_ms = 2500;
        }
    }

    /// `mob_vekniss_guardianAI::Aggro` (cpp 453-463).
    #[allow(clippy::unused_self)]
    pub(super) fn vekniss_guardian_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // NEEDS-MAP-HELPER: `GetGUIDLow` membership in
        // `SARTURA_GUARDIAN_EMOTE_GUIDS` (cpp 455-462). No GUID-low helper:
        // the 2500ms emote timer never arms (deviation noted).
        let _ = (guid, SARTURA_GUARDIAN_EMOTE_GUIDS);
    }

    /// `mob_vekniss_guardianAI::MoveInLineOfSight` (50yd + LOS pull, cpp 465-473).
    pub(super) fn vekniss_guardian_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        // NEEDS-MAP-HELPER: feign-death aura check + `IsWithinLOSInMap`;
        // proximity pull itself:
        let in_combat = self.ai_in_combat(guid);
        let dist_ok = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 50.0 * 50.0
            }
            _ => false,
        };
        if self.players.contains_key(&who) && !in_combat && dist_ok {
            self.attack_start(guid, who);
        }
    }

    /// `mob_vekniss_guardianAI::EnterEvadeMode` pre-base (cpp 475-479).
    pub(super) fn vekniss_guardian_enter_evade(&mut self, guid: ObjectGuid) {
        // `UpdateSpeed(MOVE_RUN, false)` restore (cpp 477): template run speed.
        let run = self.creatures.get(&guid).map_or(0.0, |c| c.info.speed_run);
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, run);
    }

    /// `mob_vekniss_guardianAI::ImpaleAssist` (cpp 481-486).
    fn vekniss_guardian_impale_assist(&mut self, guid: ObjectGuid, target: ObjectGuid) {
        // `UpdateSpeed(MOVE_RUN, true, 2.5)` (cpp 483-484; `PlayDistanceSound`
        // is unmodeled — named remainder); movement itself:
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, 2.5);
        let pos = self.unit_position(target).unwrap_or_default();
        self.creature_move_point(
            guid,
            1,
            Position::new(pos.x, pos.y, pos.z, 0.0),
            0,
            0.0,
            0.0,
        );
    }

    /// `mob_vekniss_guardianAI::MovementInform` (cpp 488-496).
    pub(super) fn vekniss_guardian_movement_inform(&mut self, guid: ObjectGuid, _point_id: u32) {
        // Dispatcher filters non-point motion; fork also checks the type.
        self.do_cast_spell_if_can(guid, SARTURA_GUARDIAN_SPELL_IMPALE, CastTarget::SelfCast);
        // `UpdateSpeed(MOVE_RUN, false)` restore (cpp 494) + `DoStartMovement`
        // chase sync (cpp 495-496).
        let run = self.creatures.get(&guid).map_or(0.0, |c| c.info.speed_run);
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, run);
        if let Some(victim) = self.unit_victim(guid) {
            self.creature_move_chase(guid, victim, 0.0, 0.0);
        }
    }

    /// `mob_vekniss_guardianAI::DamageTaken` (cpp 498-523).
    pub(super) fn vekniss_guardian_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        let called = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::VeknissGuardian(s)) if s.called_for_help)
        });
        if self.creature_health_percent(guid) < 25.0 && !called {
            if let Some(s) = self.vekniss_guardian_state_mut(guid) {
                s.called_for_help = true;
            }
            // `GetCreatureListWithEntryInGrid(15233, 45.0f)` + LOS (cpp 505):
            let me = self.unit_position(guid).unwrap_or_default();
            let mut mates: Vec<ObjectGuid> = Vec::new();
            for (g, c) in &self.creatures {
                if c.info.entry != SARTURA_GUARDIAN_NPC_ASSIST || *g == guid {
                    continue;
                }
                if !self.unit_is_alive(*g) {
                    continue;
                }
                let ok = match self.unit_position(*g) {
                    Some(p) => {
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        dx * dx + dy * dy <= 45.0 * 45.0
                    }
                    None => false,
                };
                if ok {
                    mates.push(*g);
                }
            }
            // Fork `IsWithinLOSInMap` gate (cpp 512).
            let mut live = Vec::new();
            for mate in mates {
                if self.units_in_line_of_sight(guid, mate) {
                    live.push(mate);
                }
            }
            // Fork checks `m_bIsAlone` only after the loop; the impale-assist
            // calls run per mate (cpp 507-519):
            let mut alone = true;
            for mate in live {
                alone = false;
                self.vekniss_guardian_impale_assist(mate, guid);
            }
            if alone {
                self.do_cast_spell_if_can(
                    guid,
                    SARTURA_GUARDIAN_SPELL_IMPALE,
                    CastTarget::SelfCast,
                );
            }
        }
    }

    /// `mob_vekniss_guardianAI::UpdateAI` (cpp 525-574).
    pub(super) fn vekniss_guardian_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Evade-mode relocate (cpp 530-541).
        let due = {
            let Some(s) = self.vekniss_guardian_state_mut(guid) else {
                return;
            };
            if s.evade_check_timer_ms < diff_ms {
                s.evade_check_timer_ms = 2500;
                true
            } else {
                s.evade_check_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `IsInEvadeMode` + `Relocate` onto the victim (cpp 533-537).
            if self.is_in_evade_mode(guid)
                && let Some(victim) = self.unit_victim(guid)
                && let Some(dest) = self.unit_position(victim)
            {
                self.relocate_unit(guid, dest);
            }
        }
        // Aggro emote countdown.
        let emote = self
            .vekniss_guardian_state_mut(guid)
            .map_or(0, |s| s.emote_timer_ms);
        if emote != 0 {
            if emote < diff_ms {
                self.do_script_text(SARTURA_GUARDIAN_EMOTE_EMIT, guid, None, -1);
                if let Some(s) = self.vekniss_guardian_state_mut(guid) {
                    s.emote_timer_ms = 0;
                }
            } else if let Some(s) = self.vekniss_guardian_state_mut(guid) {
                s.emote_timer_ms -= diff_ms;
            }
        }
        // Frenzy below 30%.
        let frenzied = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::VeknissGuardian(s)) if s.frenzied),
        );
        if self.creature_health_percent(guid) < 30.0
            && !frenzied
            && self.do_cast_spell_if_can(guid, SARTURA_GUARDIAN_SPELL_FRENZY, CastTarget::SelfCast)
        {
            self.do_script_text(SARTURA_GUARDIAN_EMOTE_FRENZY, guid, None, -1);
            if let Some(s) = self.vekniss_guardian_state_mut(guid) {
                s.frenzied = true;
            }
        }
    }

    fn anubisath_sentinel_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut AnubisathSentinelAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::AnubisathSentinel(s)) => Some(s),
            _ => None,
        })
    }

    /// `aqsentinelAI::selectAbility` (cpp 69-101).
    fn sentinel_select_ability(&mut self, guid: ObjectGuid, index: u32) {
        let spell = match index {
            0 => SENTINEL_SPELL_MENDING_BUFF,
            1 => SENTINEL_SPELL_MSTRIKE_BUFF,
            2 => SENTINEL_SPELL_STORM_BUFF,
            3 => SENTINEL_SPELL_REFLECTAF_BUFF,
            4 => SENTINEL_SPELL_REFLECTSFR_BUFF,
            5 => SENTINEL_SPELL_THORNS_BUFF,
            6 => SENTINEL_SPELL_THUNDER_BUFF,
            7 => SENTINEL_SPELL_KNOCK_BUFF,
            _ => SENTINEL_SPELL_MANAB_BUFF,
        };
        if let Some(s) = self.anubisath_sentinel_state_mut(guid) {
            s.ability_spell_id = spell;
        }
    }

    /// `aqsentinelAI::MoveInLineOfSight` (45yd + LOS pull, cpp 112-120).
    pub(super) fn anubisath_sentinel_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        // NEEDS-MAP-HELPER: feign-death aura check + `IsWithinLOSInMap`;
        // proximity pull itself:
        let in_combat = self.ai_in_combat(guid);
        let dist_ok = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 45.0 * 45.0
            }
            _ => false,
        };
        if self.players.contains_key(&who) && !in_combat && dist_ok {
            self.attack_start(guid, who);
        }
    }

    /// `aqsentinelAI::AddBuddyToList` (cpp 124-133).
    fn sentinel_add_buddy(&mut self, guid: ObjectGuid, buddy: ObjectGuid) {
        if buddy == guid {
            return;
        }
        if let Some(s) = self.anubisath_sentinel_state_mut(guid) {
            if !s.nearby.contains(&buddy) {
                s.nearby.push(buddy);
            }
        }
    }

    /// `aqsentinelAI::GiveBuddyMyList` (cpp 135-153).
    fn sentinel_give_buddy_my_list(&mut self, guid: ObjectGuid, buddy: ObjectGuid) {
        let nearby = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::AnubisathSentinel(s)) => Some(s.nearby.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for other in nearby {
            // Fork resolves the buddy creature before adding (cpp 144).
            if self.creatures.contains_key(&other) {
                self.sentinel_add_buddy(buddy, other);
            }
        }
        self.sentinel_add_buddy(buddy, guid);
    }

    /// `aqsentinelAI::SendMyListToBuddies` (cpp 155-161).
    fn sentinel_send_list_to_buddies(&mut self, guid: ObjectGuid) {
        let nearby = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::AnubisathSentinel(s)) => Some(s.nearby.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for buddy in nearby {
            self.sentinel_give_buddy_my_list(guid, buddy);
        }
    }

    /// `aqsentinelAI::CallBuddiesToAttack` (cpp 163-177).
    fn sentinel_call_buddies_to_attack(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let nearby = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::AnubisathSentinel(s)) => Some(s.nearby.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for buddy in nearby {
            if !self.creatures.contains_key(&buddy) || self.ai_in_combat(buddy) {
                continue;
            }
            // NEEDS-MAP-HELPER: `SetNoCallAssistance(true)` (cpp 172).
            self.enter_combat(buddy, who);
        }
    }

    /// `aqsentinelAI::AddSentinelsNear` (cpp 179-189).
    fn sentinel_add_near(&mut self, guid: ObjectGuid, source: ObjectGuid) {
        let me = self.unit_position(source).unwrap_or_default();
        let mut found: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != SENTINEL_NPC_SENTINEL {
                continue;
            }
            let ok = match self.unit_position(*g) {
                Some(p) => {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    dx * dx + dy * dy <= 90.0 * 90.0
                }
                None => false,
            };
            if ok {
                found.push(*g);
            }
        }
        for buddy in found {
            self.sentinel_add_buddy(guid, buddy);
        }
    }

    /// `aqsentinelAI::pickAbilityRandom` (cpp 191-205; fork `rand() % 9` start
    /// with wrap-around over the 9 unseen abilities).
    fn sentinel_pick_ability_random(&mut self, chosen: &mut [bool; 9]) -> u32 {
        let start = self.rng.urand(0, 8);
        for k in 0..9u32 {
            let i = (start + k) % 9;
            if !chosen[i as usize] {
                chosen[i as usize] = true;
                return i;
            }
        }
        for i in 0..9u32 {
            if !chosen[i as usize] {
                chosen[i as usize] = true;
                return i;
            }
        }
        0
    }

    /// `aqsentinelAI::GetOtherSentinels` (cpp 207-230).
    fn sentinel_get_other_sentinels(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let mut chosen = [false; 9];
        let mine = self.sentinel_pick_ability_random(&mut chosen);
        self.sentinel_select_ability(guid, mine);
        if let Some(s) = self.anubisath_sentinel_state_mut(guid) {
            s.nearby.clear();
        }
        self.sentinel_add_near(guid, guid);
        let nearby = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::AnubisathSentinel(s)) => Some(s.nearby.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for buddy in nearby {
            if !self.creatures.contains_key(&buddy) {
                continue;
            }
            self.sentinel_add_near(buddy, buddy);
            // Fork clears the buddy's gather flag so it keeps its assigned
            // ability instead of re-gathering on its own aggro (cpp 222).
            if let Some(ai) = self.ai.get_mut(&buddy) {
                if let Some(CreatureScriptAi::AnubisathSentinel(s)) = &mut ai.script {
                    s.gather_others_when_aggro = false;
                }
            }
            let pick = self.sentinel_pick_ability_random(&mut chosen);
            self.sentinel_select_ability(buddy, pick);
        }
        self.sentinel_send_list_to_buddies(guid);
        self.sentinel_call_buddies_to_attack(guid, who);
    }

    /// `aqsentinelAI::Reset` (cpp 232-250).
    pub(super) fn anubisath_sentinel_reset(&mut self, guid: ObjectGuid) {
        // Dead buddies respawn (cpp 234-244).
        let nearby = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::AnubisathSentinel(s)) => Some(s.nearby.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for buddy in nearby {
            if self.creatures.contains_key(&buddy) && !self.unit_is_alive(buddy) {
                // `Respawn()` on the buddy (cpp 241).
                self.respawn_creature(buddy);
            }
        }
        if let Some(s) = self.anubisath_sentinel_state_mut(guid) {
            s.nearby.clear();
            s.gather_others_when_aggro = true;
            s.knock_timer_ms = 13_000;
            s.enraged = false;
        }
    }

    /// `aqsentinelAI::SpellHitTarget` (cpp 256-262): Knock Away threat cut.
    pub(super) fn anubisath_sentinel_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != SENTINEL_SPELL_KNOCK {
            return;
        }
        if !self.players.contains_key(&target) {
            return;
        }
        if let Some(victim) = self.unit_victim(guid) {
            self.modify_threat_percent_of(guid, victim, -20);
        }
    }

    /// `aqsentinelAI::Aggro` (cpp 264-272).
    pub(super) fn anubisath_sentinel_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let gather = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::AnubisathSentinel(s)) if s.gather_others_when_aggro)
        });
        if gather {
            self.sentinel_get_other_sentinels(guid, who);
        }
        let ability = self
            .anubisath_sentinel_state_mut(guid)
            .map_or(0, |s| s.ability_spell_id);
        if ability != 0 {
            self.apply_aura_by_id(guid, ability, guid);
        }
        self.set_in_combat_with_zone(guid);
    }

    /// `aqsentinelAI::JustDied` (cpp 275-299): transfer powers to buddies.
    pub(super) fn anubisath_sentinel_just_died(&mut self, guid: ObjectGuid) {
        let (nearby, ability) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::AnubisathSentinel(s)) => {
                    Some((s.nearby.clone(), s.ability_spell_id))
                }
                _ => None,
            })
            .unwrap_or_default();
        let mut alone = true;
        for buddy in nearby {
            if !self.creatures.contains_key(&buddy) || !self.unit_is_alive(buddy) {
                continue;
            }
            alone = false;
            self.aq_triggered_cast(guid, SENTINEL_SPELL_TRANSFER, CastTarget::Unit(buddy));
            self.aq_triggered_cast(guid, SENTINEL_SPELL_HEAL_BRETHREN, CastTarget::Unit(buddy));
            // Fork hands the buddy our ability directly (cpp 290-294).
            if ability != 0 {
                self.apply_aura_by_id(guid, ability, buddy);
            }
        }
        if !alone {
            self.do_script_text(SENTINEL_EMOTE_TRANSFER, guid, None, -1);
        }
    }

    /// `aqsentinelAI::UpdateAI` (cpp 301-328).
    pub(super) fn anubisath_sentinel_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let ability = self
            .anubisath_sentinel_state_mut(guid)
            .map_or(0, |s| s.ability_spell_id);
        if ability == SENTINEL_SPELL_KNOCK_BUFF {
            let due = {
                let Some(s) = self.anubisath_sentinel_state_mut(guid) else {
                    return;
                };
                if s.knock_timer_ms < diff_ms {
                    true
                } else {
                    s.knock_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(guid, SENTINEL_SPELL_KNOCK, CastTarget::Unit(victim))
                && let Some(s) = self.anubisath_sentinel_state_mut(guid)
            {
                s.knock_timer_ms = 13_000;
            }
        }
        let enraged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::AnubisathSentinel(s)) if s.enraged),
        );
        if !enraged
            && self.creature_health_percent(guid) < 30.0
            && self.do_cast_spell_if_can(guid, SENTINEL_SPELL_ENRAGE, CastTarget::SelfCast)
        {
            self.do_script_text(SENTINEL_EMOTE_ENRAGE, guid, None, -1);
            if let Some(s) = self.anubisath_sentinel_state_mut(guid) {
                s.enraged = true;
            }
        }
    }

    fn ouro_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut OuroAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Ouro(s)) => Some(s),
            _ => None,
        })
    }

    /// Patch-gated `SandBlast` window (cpp 106-107): 1.12 assumed.
    fn ouro_sandblast_window(&mut self) -> (u32, u32) {
        let _ = self;
        (20_000, 25_000)
    }

    /// Patch-gated submerge period (cpp 108): 1.12 assumed (90s).
    fn ouro_submerge_period(&mut self) -> u32 {
        let _ = self;
        90_000
    }

    /// `boss_ouroAI::Reset` (cpp 110-136).
    pub(super) fn ouro_reset(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `AddUnitState(UNIT_STATE_ROOT)` (mapped below) +
        // `SetRooted(true)`; motion itself:
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        self.stop_moving(guid);
        let (sb_min, sb_max) = self.ouro_sandblast_window();
        let sandblast = self.rng.urand(sb_min, sb_max);
        let submerge = self.ouro_submerge_period();
        if let Some(s) = self.ouro_state_mut(guid) {
            s.sweep_timer_ms = OURO_SWEEP_TIMER_MS;
            s.sandblast_timer_ms = sandblast;
            s.restore_target_timer_ms = 0;
            s.submerge_timer_ms = submerge;
            s.summon_base = true;
            s.submerge_invis_timer_ms = OURO_SUBMERGE_ANIMATION_INVIS_MS;
            s.no_melee_timer_ms = 3000;
            s.just_emerged_grace_timer_ms = 10_000;
            s.summon_mound_timer_ms = 10_000;
            s.enraged = false;
            s.submerged = false;
            s.trigger_guid = ObjectGuid::EMPTY;
        }
    }

    /// `boss_ouroAI::Aggro` (cpp 138-144).
    pub(super) fn ouro_aggro(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_OURO, IN_PROGRESS);
        // NOTE: `GetPosition(m_StartingLoc)` (cpp 143) records the aggro
        // position — covered by the `combat_start` seat in `enter_combat`.
    }

    /// `boss_ouroAI::DespawnCreatures` (cpp 146-154).
    fn ouro_despawn_creatures(&mut self, guid: ObjectGuid, with_scarabs: bool) {
        let me = self.unit_position(guid).unwrap_or_default();
        let mut dead: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            let wanted = c.info.entry == OURO_NPC_DIRT_MOUND
                || (with_scarabs && c.info.entry == AQ40_NPC_OURO_SCARAB);
            if !wanted {
                continue;
            }
            let ok = match self.unit_position(*g) {
                Some(p) => {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    dx * dx + dy * dy <= 250.0 * 250.0
                }
                None => false,
            };
            if ok {
                dead.push(*g);
            }
        }
        for g in dead {
            self.despawn_creature_now(g, 0);
        }
    }

    /// `boss_ouroAI::JustReachedHome` (cpp 156-166).
    pub(super) fn ouro_just_reached_home(&mut self, guid: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_OURO, AQ40_FAIL);
        self.ouro_despawn_creatures(guid, true);
        self.aq_triggered_cast(guid, OURO_SPELL_DESPAWN_BASE, CastTarget::SelfCast);
        self.ouro_submerge(guid, true);
        self.despawn_creature_now(guid, 2);
    }

    /// `boss_ouroAI::JustDied` (cpp 168-174).
    pub(super) fn ouro_just_died(&mut self, guid: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_OURO, DONE);
        self.aq_triggered_cast(guid, OURO_SPELL_DESPAWN_BASE, CastTarget::SelfCast);
    }

    /// `boss_ouroAI::JustSummoned` (cpp 176-186).
    pub(super) fn ouro_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(OURO_NPC_TRIGGER) {
            return;
        }
        if let Some(s) = self.ouro_state_mut(guid) {
            s.trigger_guid = created;
        }
        // `SelectAttackingTarget(RANDOM, 0)` + `MoveFollow` (cpp 182-183).
        if let Some(target) = self.select_random_hostile(guid) {
            // `MoveFollow(target, 0, 0)` on the trigger.
            self.creature_move_follow(created, target, 0.0, 0.0);
        }
    }

    /// `boss_ouroAI::SpellHitTarget`: Sand Blast threat wipe (cpp 188-195).
    pub(super) fn ouro_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != OURO_SPELL_SANDBLAST {
            return;
        }
        self.modify_threat_percent_of(guid, target, -100);
    }

    /// `boss_ouroAI::Submerge` (cpp 197-224).
    fn ouro_submerge(&mut self, guid: ObjectGuid, is_reset: bool) {
        let period = self.ouro_submerge_period();
        if let Some(s) = self.ouro_state_mut(guid) {
            s.submerge_timer_ms = period;
        }
        if self.do_cast_spell_if_can(guid, OURO_SPELL_SUBMERGE_VISUAL, CastTarget::SelfCast) {
            if !is_reset {
                self.aq_triggered_cast(guid, OURO_SPELL_SUMMON_OURO_MOUNDS, CastTarget::SelfCast);
                self.aq_triggered_cast(guid, OURO_SPELL_SUMMON_TRIGGER, CastTarget::SelfCast);
            }
            // Fork submerge head (boss_ouro.cpp:213-214): unselectable
            // + spawning flags below; target-icon clear stays (no
            // target-icon helper on `Map`).
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                OURO_UNIT_FLAG_NOT_SELECTABLE | OURO_UNIT_FLAG_SPAWNING,
            );
            if let Some(s) = self.ouro_state_mut(guid) {
                s.submerged = true;
                s.submerge_timer_ms = 30_000;
                s.just_emerged_grace_timer_ms = 10_000;
                s.no_melee_timer_ms = 10_000;
                s.submerge_invis_timer_ms = OURO_SUBMERGE_ANIMATION_INVIS_MS;
            }
            self.do_reset_threat(guid);
        }
    }

    /// `boss_ouroAI::UpdateAI` (cpp 227-421).
    #[allow(clippy::too_many_lines)]
    pub(super) fn ouro_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Rooted-evade juggling (cpp 230-240). `IsInEvadeMode` folds into
        // the script evade flag; `SetRooted` is the unit-state
        // add/clear below (no separate helper needed).
        let evading = self.ai.get(&guid).is_some_and(|ai| ai.evading);
        if evading {
            if let Some(u) = self.unit_base_mut(guid) {
                u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
        } else {
            if let Some(u) = self.unit_base_mut(guid) {
                u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
            self.stop_moving(guid);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let submerged = self
            .ai
            .get(&guid)
            .is_some_and(|ai| matches!(&ai.script, Some(CreatureScriptAi::Ouro(s)) if s.submerged));
        if submerged {
            // Submerged: re-emerge (cpp 363-419).
            let due = {
                let Some(s) = self.ouro_state_mut(guid) else {
                    return;
                };
                if s.submerge_timer_ms < diff_ms {
                    true
                } else {
                    s.submerge_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // `SetVisibility(VISIBILITY_ON)` +
                // `RemoveFlag(UNIT_FIELD_FLAGS, NOT_SELECTABLE | SPAWNING)`
                // (cpp 366-367); teleport itself:
                self.set_visibility(guid, UnitVisibility::On);
                let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags & !(OURO_UNIT_FLAG_NOT_SELECTABLE | OURO_UNIT_FLAG_SPAWNING),
                );
                let trigger = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Ouro(s)) => Some(s.trigger_guid),
                        _ => None,
                    })
                    .unwrap_or(ObjectGuid::EMPTY);
                if !trigger.is_empty() {
                    if let Some(pos) = self.unit_position(trigger) {
                        self.teleport_creature_in_map(guid, pos);
                    }
                }
                if self.do_cast_spell_if_can(guid, OURO_SPELL_BIRTH, CastTarget::SelfCast) {
                    self.remove_auras_due_to_spell(guid, OURO_SPELL_SUBMERGE_VISUAL);
                    // `RemoveFlag(UNIT_FIELD_FLAGS,
                    // UNIT_FLAG_NOT_SELECTABLE)` (cpp 378).
                    let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags & !OURO_UNIT_FLAG_NOT_SELECTABLE,
                    );
                    // Ground Rupture on threat members within 20yd (cpp 380-390):
                    // NEEDS-MAP-HELPER: `CastSpell(target, 26100, true)` per
                    // member — triggered cast approximation:
                    let me = self.unit_position(guid).unwrap_or_default();
                    let mut close: Vec<ObjectGuid> = Vec::new();
                    for t in self.threat_targets_sorted(guid) {
                        let ok = match self.unit_position(t) {
                            Some(p) => {
                                let dx = p.x - me.x;
                                let dy = p.y - me.y;
                                dx * dx + dy * dy < 20.0 * 20.0
                            }
                            None => false,
                        };
                        if ok {
                            close.push(t);
                        }
                    }
                    for t in close {
                        self.aq_triggered_cast(
                            guid,
                            OURO_SPELL_GROUND_RUPTURE,
                            CastTarget::Unit(t),
                        );
                    }
                    let period = self.ouro_submerge_period();
                    let (sb_min, sb_max) = self.ouro_sandblast_window();
                    let sandblast = self.rng.urand(sb_min, sb_max);
                    if let Some(s) = self.ouro_state_mut(guid) {
                        s.submerged = false;
                        s.summon_base = true;
                        s.submerge_timer_ms = period;
                        s.submerge_invis_timer_ms = OURO_SUBMERGE_ANIMATION_INVIS_MS;
                        s.sweep_timer_ms = OURO_SWEEP_TIMER_MS;
                        s.sandblast_timer_ms = sandblast;
                    }
                    self.ouro_despawn_creatures(guid, false);
                    // `SetHomePosition` to the emerge point (cpp 401).
                    let here = self.unit_position(guid).unwrap_or_default();
                    self.creature_set_home_position(
                        guid,
                        Position::new(here.x, here.y, here.z, here.o),
                    );
                }
            } else {
                // `GetVisibility() == VISIBILITY_ON` gate (cpp 406):
                // the invis timer only ticks while visible.
                let invis = self
                    .ouro_state_mut(guid)
                    .map_or(0, |s| s.submerge_invis_timer_ms);
                if invis < diff_ms && self.get_visibility(guid) != UnitVisibility::Off {
                    // `SetVisibility(VISIBILITY_OFF)` (cpp 410).
                    self.set_visibility(guid, UnitVisibility::Off);
                    if let Some(s) = self.ouro_state_mut(guid) {
                        s.submerge_invis_timer_ms = 0;
                    }
                } else if let Some(s) = self.ouro_state_mut(guid) {
                    s.submerge_invis_timer_ms -= diff_ms;
                }
                // Fork decrements the submerge timer again here (cpp 418):
                // already decremented above — transcribed once (see unresolved).
            }
        } else {
            // Sandworm base summon (cpp 249-256).
            let summon_base = self.ai.get(&guid).is_some_and(
                |ai| matches!(&ai.script, Some(CreatureScriptAi::Ouro(s)) if s.summon_base),
            );
            if summon_base {
                self.aq_triggered_cast(guid, OURO_SPELL_SUMMON_BASE, CastTarget::SelfCast);
                self.aq_triggered_cast(guid, OURO_SPELL_DESPAWN_BASE, CastTarget::SelfCast);
                if let Some(s) = self.ouro_state_mut(guid) {
                    s.summon_base = false;
                }
            }
            // Sweep.
            let due = {
                let Some(s) = self.ouro_state_mut(guid) else {
                    return;
                };
                if s.sweep_timer_ms < diff_ms {
                    true
                } else {
                    s.sweep_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(guid, OURO_SPELL_SWEEP, CastTarget::SelfCast)
                && let Some(s) = self.ouro_state_mut(guid)
            {
                s.sweep_timer_ms = OURO_SWEEP_TIMER_MS;
            }
            // Sand Blast at top aggro (fork `<=` targeting: TOPAGGRO +
            // SPELL_SANDBLAST + PLAYER, cpp 270).
            let due = {
                let Some(s) = self.ouro_state_mut(guid) else {
                    return;
                };
                if s.sandblast_timer_ms < diff_ms {
                    true
                } else {
                    s.sandblast_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if let Some(target) = self.select_attacking_target_for_spell(
                    guid,
                    1,
                    0,
                    Some(OURO_SPELL_SANDBLAST),
                    0x002,
                ) {
                    // Fork `SetInFront` + `SetTargetGuid` (cpp 273-274).
                    self.set_facing_to_object(guid, target);
                    self.bot_set_target(guid, target);
                    if self.do_cast_spell_if_can(
                        guid,
                        OURO_SPELL_SANDBLAST,
                        CastTarget::Unit(target),
                    ) {
                        let (sb_min, sb_max) = self.ouro_sandblast_window();
                        let next = self.rng.urand(sb_min, sb_max);
                        if let Some(s) = self.ouro_state_mut(guid) {
                            s.sandblast_timer_ms = next;
                            s.restore_target_timer_ms = 2100;
                        }
                    }
                }
            }
            // Visual target restore (fork `<=`, cpp 287).
            let restore = self
                .ouro_state_mut(guid)
                .map_or(0, |s| s.restore_target_timer_ms);
            if restore != 0 {
                if restore <= diff_ms {
                    // Fork `SetInFront` + `SetTargetGuid` back to the
                    // victim (cpp 292-293).
                    self.set_facing_to_object(guid, victim);
                    self.bot_set_target(guid, victim);
                    if let Some(s) = self.ouro_state_mut(guid) {
                        s.restore_target_timer_ms = 0;
                    }
                } else if let Some(s) = self.ouro_state_mut(guid) {
                    s.restore_target_timer_ms -= diff_ms;
                }
            }
            let enraged = self.ai.get(&guid).is_some_and(
                |ai| matches!(&ai.script, Some(CreatureScriptAi::Ouro(s)) if s.enraged),
            );
            if enraged {
                // Enraged: mound every 10s.
                let due = {
                    let Some(s) = self.ouro_state_mut(guid) else {
                        return;
                    };
                    if s.summon_mound_timer_ms < diff_ms {
                        true
                    } else {
                        s.summon_mound_timer_ms -= diff_ms;
                        false
                    }
                };
                if due
                    && self.do_cast_spell_if_can(
                        guid,
                        OURO_SPELL_SUMMON_OURO_MOUND,
                        CastTarget::SelfCast,
                    )
                    && let Some(s) = self.ouro_state_mut(guid)
                {
                    s.summon_mound_timer_ms = 10_000;
                }
            } else {
                // Enrage at 20% (early return after cast, cpp 309).
                if self.creature_health_percent(guid) < 20.0
                    && self.do_cast_spell_if_can(guid, OURO_SPELL_BERSERK, CastTarget::SelfCast)
                {
                    if let Some(s) = self.ouro_state_mut(guid) {
                        s.enraged = true;
                    }
                    return;
                }
                // Submerge timer.
                let due = {
                    let Some(s) = self.ouro_state_mut(guid) else {
                        return;
                    };
                    if s.submerge_timer_ms < diff_ms {
                        true
                    } else {
                        s.submerge_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    self.ouro_submerge(guid, false);
                }
            }
            // Rooted target handling (cpp 333-359).
            if self.can_reach_melee(guid, victim) {
                let grace = self
                    .ouro_state_mut(guid)
                    .map_or(3000, |s| s.just_emerged_grace_timer_ms);
                if let Some(s) = self.ouro_state_mut(guid) {
                    s.no_melee_timer_ms = grace.max(3000);
                }
            } else {
                let enraged = self.ai.get(&guid).is_some_and(
                    |ai| matches!(&ai.script, Some(CreatureScriptAi::Ouro(s)) if s.enraged),
                );
                if enraged {
                    if self.bot_casting_spell(guid).is_none() {
                        // `SelectAttackingTarget(RANDOM, 0)` (cpp 346).
                        if let Some(target) = self.select_random_hostile(guid) {
                            self.do_cast_spell_if_can(
                                guid,
                                OURO_SPELL_BOULDER,
                                CastTarget::Unit(target),
                            );
                        }
                    }
                } else {
                    let no_melee = self.ouro_state_mut(guid).map_or(0, |s| s.no_melee_timer_ms);
                    let restore = self
                        .ouro_state_mut(guid)
                        .map_or(0, |s| s.restore_target_timer_ms);
                    if no_melee < diff_ms {
                        self.ouro_submerge(guid, false);
                    } else if restore == 0 {
                        if let Some(s) = self.ouro_state_mut(guid) {
                            s.no_melee_timer_ms -= diff_ms;
                        }
                    }
                }
            }
            // Emerge-grace countdown (fork saturating, cpp 359).
            if let Some(s) = self.ouro_state_mut(guid) {
                s.just_emerged_grace_timer_ms =
                    s.just_emerged_grace_timer_ms.saturating_sub(diff_ms);
            }
        }
    }

    fn ouro_spawner_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut OuroSpawnerAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::OuroSpawner(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_ouro_spawnerAI::Reset` (cpp 432-438).
    pub(super) fn ouro_spawner_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ouro_spawner_state_mut(guid) {
            s.has_summoned = false;
        }
        self.aq_triggered_cast(guid, OURO_SPELL_DIRTMOUND_PASSIVE, CastTarget::SelfCast);
        // NEEDS-MAP-HELPER: `EnableMoveInLosEvent` (cpp 437).
    }

    /// `npc_ouro_spawnerAI::MoveInLineOfSight` (cpp 440-451).
    pub(super) fn ouro_spawner_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let has = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::OuroSpawner(s)) if s.has_summoned),
        );
        // Fork also gates on player-not-GM (cpp 443): GM check unmodeled.
        if !has && self.players.contains_key(&who) {
            let dist_ok = match (self.unit_position(guid), self.unit_position(who)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    dx * dx + dy * dy <= 25.0 * 25.0
                }
                _ => false,
            };
            if dist_ok
                && self.do_cast_spell_if_can(guid, OURO_SPELL_SUMMON_OURO, CastTarget::SelfCast)
                && let Some(s) = self.ouro_spawner_state_mut(guid)
            {
                s.has_summoned = true;
            }
        }
    }

    /// `npc_ouro_spawnerAI::JustSummoned` (cpp 454-463).
    pub(super) fn ouro_spawner_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(OURO_NPC_OURO) {
            return;
        }
        self.aq_triggered_cast(created, OURO_SPELL_BIRTH, CastTarget::SelfCast);
        self.set_in_combat_with_zone(created);
        self.despawn_creature_now(guid, 0);
    }
    // NOTE: `npc_ouro_spawnerAI::UpdateAI` is empty (cpp 465) — no hook.

    fn dirt_mound_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DirtMoundAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DirtMound(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_dirt_moundAI::JustRespawned` (cpp 479-483).
    pub(super) fn dirt_mound_just_respawned(&mut self, guid: ObjectGuid) {
        // Fork mound arm (boss_ouro.cpp:481).
        let _ = self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            OURO_UNIT_FLAG_NOT_SELECTABLE | OURO_UNIT_FLAG_SPAWNING,
        );
    }

    /// `npc_dirt_moundAI::Reset` (cpp 485-492).
    pub(super) fn dirt_mound_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.dirt_mound_state_mut(guid) {
            s.despawn_timer_ms = 30_000;
            s.target_guid = ObjectGuid::EMPTY;
            s.current_target_guid = ObjectGuid::EMPTY;
        }
        self.aq_triggered_cast(guid, OURO_SPELL_DIRTMOUND_PASSIVE, CastTarget::SelfCast);
    }

    /// `npc_dirt_moundAI::MoveInLineOfSight` (cpp 494-500).
    pub(super) fn dirt_mound_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let has = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::DirtMound(s)) if !s.target_guid.is_empty())
        });
        if !has && self.players.contains_key(&who) {
            if let Some(s) = self.dirt_mound_state_mut(guid) {
                s.target_guid = who;
            }
        }
    }

    /// `npc_dirt_moundAI::UpdateAI` (cpp 502-535).
    pub(super) fn dirt_mound_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (current, change_timer) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::DirtMound(s)) => {
                    Some((s.current_target_guid, s.change_target_timer_ms))
                }
                _ => None,
            })
            .unwrap_or((ObjectGuid::EMPTY, 0));
        // Fork `IsDead` + `IsImmuneToDamage(NATURE)` target-swap gate
        // (boss_ouro.cpp:505).
        let force = current.is_empty()
            || !self.unit_is_alive(current)
            || self.is_immune_to_damage(
                current,
                1i32 << mangos_spells::defines::school::NATURE,
                None,
            );
        if force || change_timer < diff_ms {
            let target = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::DirtMound(s)) => Some(s.target_guid),
                    _ => None,
                })
                .unwrap_or(ObjectGuid::EMPTY);
            if !target.is_empty()
                && (self.creatures.contains_key(&target) || self.players.contains_key(&target))
            {
                // `MoveFollow(target, 0, 0)` (cpp 513).
                self.creature_move_follow(guid, target, 0.0, 0.0);
                if let Some(s) = self.dirt_mound_state_mut(guid) {
                    s.current_target_guid = target;
                    s.target_guid = ObjectGuid::EMPTY;
                }
            } else {
                // `MoveRandom` (cpp 519).
                self.creature_move_random(guid, true, 0.0, 0);
            }
            let next = self.rng.urand(0, 10_000);
            if let Some(s) = self.dirt_mound_state_mut(guid) {
                s.change_target_timer_ms = next;
            }
        } else if let Some(s) = self.dirt_mound_state_mut(guid) {
            s.change_target_timer_ms -= diff_ms;
        }
        // Despawn + scarab shower (fork `<`, cpp 526).
        let due = {
            let Some(s) = self.dirt_mound_state_mut(guid) else {
                return;
            };
            if s.despawn_timer_ms < diff_ms {
                true
            } else {
                s.despawn_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.aq_triggered_cast(guid, OURO_SPELL_SUMMON_SCARABS, CastTarget::SelfCast);
            self.despawn_creature_now(guid, 0);
        }
    }

    fn ouro_scarab_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut OuroScarabAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::OuroScarab(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_ouro_scarabAI::Reset` (cpp 546-550).
    pub(super) fn ouro_scarab_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ouro_scarab_state_mut(guid) {
            s.despawn_timer_ms = 45_000;
        }
        // NEEDS-MAP-HELPER: `EnableMoveInLosEvent` (cpp 549).
    }

    /// `npc_ouro_scarabAI::MoveInLineOfSight` (cpp 552-558).
    pub(super) fn ouro_scarab_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.players.contains_key(&who)
            && self.unit_victim(guid).is_none()
            && self.rng.urand(0, 5) == 0
        {
            self.attack_start(guid, who);
        }
    }

    fn viscidus_glob_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ViscidusGlobAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ViscidusGlob(s)) => Some(s),
            _ => None,
        })
    }

    /// `mob_viscidus_globAI::Reset`: fork empty (cpp 107).
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_glob_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    /// `mob_viscidus_globAI::AttackStart` override (cpp 108): no-op.
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_glob_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    /// `mob_viscidus_globAI::MoveInLineOfSight` override (cpp 109): no-op.
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_glob_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        _who: ObjectGuid,
    ) {
        let _ = guid;
    }

    /// `mob_viscidus_globAI::UpdateAI` (cpp 112-127; fork `<=`).
    pub(super) fn viscidus_glob_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let timer = self
            .viscidus_glob_state_mut(guid)
            .map_or(0, |s| s.acceleration_timer_ms);
        if timer <= diff_ms {
            let cast = self.ai.get(&guid).is_some_and(
                |ai| matches!(&ai.script, Some(CreatureScriptAi::ViscidusGlob(s)) if !s.spell_cast),
            );
            if cast {
                if let Some(s) = self.viscidus_glob_state_mut(guid) {
                    s.spell_cast = true;
                }
                self.aq_triggered_cast(guid, VISCIDUS_SPELL_GLOB_SPEED, CastTarget::SelfCast);
            }
        } else if let Some(s) = self.viscidus_glob_state_mut(guid) {
            s.acceleration_timer_ms -= diff_ms;
        }
    }

    fn viscidus_trigger_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ViscidusTriggerAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ViscidusTrigger(s)) => Some(s),
            _ => None,
        })
    }

    /// `mob_viscidus_triggerAI::Reset`: fork empty (cpp 144).
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_trigger_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    /// `mob_viscidus_triggerAI::AttackStart` override (cpp 145): no-op.
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_trigger_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    /// `mob_viscidus_triggerAI::MoveInLineOfSight` override (cpp 146): no-op.
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_trigger_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        _who: ObjectGuid,
    ) {
        let _ = guid;
    }

    /// `mob_viscidus_triggerAI::UpdateAI` (cpp 148-169; fork `<=`).
    pub(super) fn viscidus_trigger_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let timer = self
            .viscidus_trigger_state_mut(guid)
            .map_or(0, |s| s.toxin_delay_timer_ms);
        if timer <= diff_ms {
            let cast = self.ai.get(&guid).is_some_and(|ai| {
                matches!(&ai.script, Some(CreatureScriptAi::ViscidusTrigger(s)) if !s.spell_cast)
            });
            if cast {
                // Fork `SetFactionTemplateId(14)` (cpp 155).
                let _ =
                    self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 14);
                // Fork toxin-cloud arm (boss_viscidus.cpp:156).
                let _ = self.object_add_flag(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    VISCIDUS_UNIT_FLAG_NOT_ATTACKABLE_1,
                );
                if let Some(s) = self.viscidus_trigger_state_mut(guid) {
                    s.spell_cast = true;
                }
                self.aq_triggered_cast(guid, VISCIDUS_SPELL_TOXIN_CLOUD, CastTarget::SelfCast);
                self.aq_triggered_cast(guid, VISCIDUS_SPELL_TOXIN, CastTarget::SelfCast);
            }
        } else if let Some(s) = self.viscidus_trigger_state_mut(guid) {
            s.toxin_delay_timer_ms -= diff_ms;
        }
    }

    fn viscidus_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ViscidusAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Viscidus(s)) => Some(s),
            _ => None,
        })
    }

    /// `boss_viscidusAI::Reset` (cpp 205-225).
    pub(super) fn viscidus_reset(&mut self, guid: ObjectGuid) {
        let toxin = self.rng.urand(30_000, 40_000);
        let shock = self.rng.urand(7000, 12_000);
        let volley = self.rng.urand(10_000, 15_000);
        // Fork restore (boss_viscidus.cpp:218): initial (spawn) scale
        // (before the state borrow below).
        self.unit_reset_scale(guid);
        if let Some(s) = self.viscidus_state_mut(guid) {
            s.grow_timer_ms = 0;
            s.phase = VISCIDUS_PHASE_NORMAL;
            s.restore_target_timer_ms = 0;
            s.hit_count = 0;
            s.explode_delay_timer_ms = 0;
            s.toxin_timer_ms = toxin;
            s.poison_shock_timer_ms = shock;
            s.poisonbolt_volley_timer_ms = volley;
            s.grow_count = 0;
            s.track_mask = 0;
        }
        self.aq_triggered_cast(guid, VISCIDUS_SPELL_MEMBRANE, CastTarget::SelfCast);
        self.aq_triggered_cast(guid, VISCIDUS_SPELL_WEAKNESS, CastTarget::SelfCast);
        self.viscidus_reset_state(guid);
    }

    /// `boss_viscidusAI::MoveInLineOfSight` (cpp 227-235).
    pub(super) fn viscidus_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.players.contains_key(&who) && self.unit_victim(guid).is_none() {
            let dist_ok = match (self.unit_position(guid), self.unit_position(who)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    dx * dx + dy * dy <= 95.0 * 95.0
                }
                _ => false,
            };
            if dist_ok {
                self.attack_start(guid, who);
            }
        }
    }

    /// `boss_viscidusAI::Aggro`.
    pub(super) fn viscidus_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_VISCIDUS, IN_PROGRESS);
    }

    /// `boss_viscidusAI::JustReachedHome` (cpp 243-249).
    pub(super) fn viscidus_just_reached_home(&mut self, guid: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_VISCIDUS, AQ40_FAIL);
        self.aq_triggered_cast(guid, VISCIDUS_SPELL_DESPAWN_GLOBS, CastTarget::SelfCast);
    }

    /// `boss_viscidusAI::JustDied`.
    pub(super) fn viscidus_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_VISCIDUS, DONE);
    }

    /// `boss_viscidusAI::JustSummoned` (cpp 257-269).
    pub(super) fn viscidus_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(VISCIDUS_NPC_GLOB) {
            return;
        }
        // NEEDS-MAP-HELPER: `MOVE_FORCE_DESTINATION | MOVE_PATHFINDING |
        // MOVE_RUN_MODE` move flags (cpp 265).
        self.creature_move_point(
            created,
            1,
            Position::new(-7_993.956, 926.309, -52.699, 0.0),
            0,
            0.0,
            0.0,
        );
        if let Some(s) = self.viscidus_state_mut(guid) {
            s.glob_guids.push(created);
        }
    }

    /// `boss_viscidusAI::ResetViscidusState` (cpp 271-287).
    fn viscidus_reset_state(&mut self, guid: ObjectGuid) {
        // Visibility-off reposition (cpp 273-275): teleport only
        // when invisible.
        if self.get_visibility(guid) == UnitVisibility::Off {
            let _ = self.cast_spell(
                guid,
                VISCIDUS_SPELL_TELEPORT,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        // `SetVisibility(VISIBILITY_ON)`,
        // `ClearUnitState(FEIGN_DEATH)`, `RemoveFlag(DYNFLAG_DEAD)`,
        // `RemoveFlag(UNIT_FIELD_FLAGS, SPAWNING)` (cpp 279-282).
        self.set_visibility(guid, UnitVisibility::On);
        if let Some(unit) = self.unit_base_mut(guid) {
            unit.clear_unit_state(mangos_entities::unit::UNIT_STATE_FEIGN_DEATH);
        }
        let dynflags = self.object_get_field(guid, offsets::UNIT_DYNAMIC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_DYNAMIC_FLAGS),
            dynflags & !VISCIDUS_UNIT_DYNFLAG_DEAD,
        );
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !VISCIDUS_UNIT_FLAG_SPAWNING,
        );
        self.do_reset_threat(guid);
        if let Some(s) = self.viscidus_state_mut(guid) {
            s.phase = VISCIDUS_PHASE_NORMAL;
            s.hit_count = 0;
        }
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = true;
        }
    }

    /// `boss_viscidusAI::ResetFrozenPhase` (cpp 418-426; called from the
    /// freeze-aura-dummy spell script — spell kind, see census).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    pub(crate) fn viscidus_reset_frozen_phase(&mut self, guid: ObjectGuid) {
        let phase = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Viscidus(s)) => Some(s.phase),
                _ => None,
            })
            .unwrap_or(0);
        if phase == VISCIDUS_PHASE_EXPLODED {
            return;
        }
        if let Some(s) = self.viscidus_state_mut(guid) {
            s.phase = VISCIDUS_PHASE_NORMAL;
            s.hit_count = 0;
        }
    }

    /// `boss_viscidusAI::SummonedCreatureJustDied` (cpp 289-315).
    pub(super) fn viscidus_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        if self.creatures.get(&victim).map(|c| c.info.entry) != Some(VISCIDUS_NPC_GLOB) {
            return;
        }
        if self.aq_triggered_cast(guid, VISCIDUS_SPELL_SHRINKS_HP, CastTarget::SelfCast) {
            // Each dead glob costs 5% of max health, floor 1% (cpp 296-305).
            let hp = u64::from(self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH));
            let max = u64::from(self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH));
            let cost = max * 5 / 100;
            let new_hp = hp.saturating_sub(cost);
            if new_hp != 0 && new_hp <= max {
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_HEALTH),
                    new_hp as u32,
                );
            } else {
                // NEEDS-MAP-HELPER: `SetHealthPercent(1.0f)` exact-shape
                // fallback (cpp 304); field-write approximation:
                let one_pct = (max / 100).max(1) as u32;
                let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), one_pct);
            }
        }
        if let Some(s) = self.viscidus_state_mut(guid) {
            s.glob_guids.retain(|g| *g != victim);
        }
        let empty = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Viscidus(s)) if s.glob_guids.is_empty())
        });
        if empty {
            self.viscidus_reset_state(guid);
        }
    }

    /// `boss_viscidusAI::SummonedMovementInform` (cpp 317-331).
    pub(super) fn viscidus_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        created: ObjectGuid,
        point_id: u32,
    ) {
        // Fork also gates on `uiType == POINT_MOTION_TYPE` (cpp 319).
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(VISCIDUS_NPC_GLOB) {
            return;
        }
        if point_id == 0 {
            return;
        }
        if let Some(s) = self.viscidus_state_mut(guid) {
            s.glob_guids.retain(|g| *g != created);
        }
        self.aq_triggered_cast(created, VISCIDUS_SPELL_REJOIN, CastTarget::Unit(guid));
        self.despawn_creature_now(created, 1);
        let mut empty = false;
        if let Some(s) = self.viscidus_state_mut(guid) {
            s.grow_count = s.grow_count.saturating_add(1);
            empty = s.glob_guids.is_empty();
        }
        if empty {
            self.viscidus_reset_state(guid);
        }
    }

    /// `boss_viscidusAI::SpellHit` (cpp 333-416). The frost-school counting
    /// (cpp 360-415) keys on `SpellEntry.School` + the attacker's wand item,
    /// neither visible here (NEEDS-MAP-HELPER); only the explode branch
    /// (spell-id gated) is transcribed.
    #[allow(clippy::needless_range_loop)]
    pub(super) fn viscidus_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != VISCIDUS_SPELL_EXPLODE {
            // NEEDS-MAP-HELPER: frost-hit counting (`HITCOUNT_SLOW/SLOW_MORE/
            // FREEZE` + slowed emotes/auras, wand frost check, cpp 360-415).
            return;
        }
        if self.creature_health_percent(guid) < 5.0 {
            // `SetVisibility(VISIBILITY_ON)` (cpp 340);
            // `SetInvincibilityHpThreshold(0)` (cpp 341)
            // unmodeled — no threshold seam. Damage itself:
            self.set_visibility(guid, UnitVisibility::On);
            if self.aq_triggered_cast(guid, VISCIDUS_SPELL_SUICIDE, CastTarget::SelfCast) {
                // NEEDS-MAP-HELPER: `DealDamage(self, health)` exact-shape
                // self-kill (cpp 344).
                self.kill_unit(guid, None);
            }
            return;
        }
        if let Some(s) = self.viscidus_state_mut(guid) {
            s.phase = VISCIDUS_PHASE_EXPLODED;
            s.glob_guids.clear();
        }
        let globes = (self.creature_health_percent(guid) / 5.0) as usize;
        for i in 0..globes.min(VISCIDUS_GLOB_SUMMON_SPELLS.len()) {
            self.aq_triggered_cast(guid, VISCIDUS_GLOB_SUMMON_SPELLS[i], CastTarget::SelfCast);
        }
        if let Some(s) = self.viscidus_state_mut(guid) {
            s.explode_delay_timer_ms = 2500;
        }
    }

    /// `boss_viscidusAI::HackyScaleUpdate` (cpp 428-437).
    fn viscidus_hacky_scale_update(&mut self, guid: ObjectGuid) {
        let hp = (self.creature_health_percent(guid) / 5.0) as u32;
        if hp >= 32 {
            return;
        }
        let bit = 1u32 << hp;
        let known = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Viscidus(s)) => Some(s.track_mask),
                _ => None,
            })
            .unwrap_or(0);
        if hp as usize != 20 && known & bit == 0 {
            if let Some(s) = self.viscidus_state_mut(guid) {
                s.track_mask |= bit;
            }
            self.aq_triggered_cast(guid, VISCIDUS_SPELL_SHRINKS, CastTarget::SelfCast);
        }
    }

    /// `boss_viscidusAI::UpdateAI` (cpp 439-542).
    #[allow(clippy::too_many_lines)]
    pub(super) fn viscidus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        self.viscidus_hacky_scale_update(guid);
        // Grow ticks (fork `<=`, cpp 447).
        let grow_timer = self.viscidus_state_mut(guid).map_or(0, |s| s.grow_timer_ms);
        if grow_timer <= diff_ms {
            let count = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Viscidus(s)) => Some(s.grow_count),
                    _ => None,
                })
                .unwrap_or(0);
            if count != 0 {
                self.aq_triggered_cast(guid, VISCIDUS_SPELL_GROWS, CastTarget::SelfCast);
                // Fork growth (boss_viscidus.cpp:452): +0.04 on the
                // current scale.
                let scale = self.object_get_float_value(guid, offsets::OBJECT_FIELD_SCALE_X);
                let _ = self.object_set_float_value(
                    guid,
                    u32::from(offsets::OBJECT_FIELD_SCALE_X),
                    scale + 0.04,
                );
                if let Some(s) = self.viscidus_state_mut(guid) {
                    s.grow_count -= 1;
                }
            }
            if let Some(s) = self.viscidus_state_mut(guid) {
                s.grow_timer_ms = 150;
            }
        } else if let Some(s) = self.viscidus_state_mut(guid) {
            s.grow_timer_ms -= diff_ms;
        }
        // Explode invisibility delay (fork `<=`, cpp 460).
        let explode = self
            .viscidus_state_mut(guid)
            .map_or(0, |s| s.explode_delay_timer_ms);
        if explode != 0 {
            if explode <= diff_ms {
                // `SetVisibility(VISIBILITY_OFF)` (cpp 465-466);
                // `SetObjectScale(-0.04 * glob_count)` (cpp 469-470)
                // unmodeled — no scale seam.
                self.set_visibility(guid, UnitVisibility::Off);
                if let Some(s) = self.viscidus_state_mut(guid) {
                    s.explode_delay_timer_ms = 0;
                }
            } else if let Some(s) = self.viscidus_state_mut(guid) {
                s.explode_delay_timer_ms -= diff_ms;
            }
        }
        // Toxin-target visual restore (fork `<=`, cpp 479).
        let restore = self
            .viscidus_state_mut(guid)
            .map_or(0, |s| s.restore_target_timer_ms);
        if restore != 0 {
            if restore <= diff_ms {
                // Fork `SetInFront` + `SetTargetGuid` back to the
                // victim (cpp 484-485).
                self.set_facing_to_object(guid, victim);
                self.bot_set_target(guid, victim);
                if let Some(s) = self.viscidus_state_mut(guid) {
                    s.restore_target_timer_ms = 0;
                }
            } else if let Some(s) = self.viscidus_state_mut(guid) {
                s.restore_target_timer_ms -= diff_ms;
            }
        }
        // Only the normal phase casts (cpp 493).
        let phase = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Viscidus(s)) => Some(s.phase),
                _ => None,
            })
            .unwrap_or(0);
        if phase != VISCIDUS_PHASE_NORMAL {
            return;
        }
        // Poison Shock.
        let due = {
            let Some(s) = self.viscidus_state_mut(guid) else {
                return;
            };
            if s.poison_shock_timer_ms < diff_ms {
                true
            } else {
                s.poison_shock_timer_ms -= diff_ms;
                false
            }
        };
        let hoist72 = self.rng.urand(7000, 12_000);
        if due
            && self.do_cast_spell_if_can(guid, VISCIDUS_SPELL_POISON_SHOCK, CastTarget::SelfCast)
            && let Some(s) = self.viscidus_state_mut(guid)
        {
            s.poison_shock_timer_ms = hoist72;
        }
        // Poison Bolt Volley.
        let due = {
            let Some(s) = self.viscidus_state_mut(guid) else {
                return;
            };
            if s.poisonbolt_volley_timer_ms < diff_ms {
                true
            } else {
                s.poisonbolt_volley_timer_ms -= diff_ms;
                false
            }
        };
        let hoist71 = self.rng.urand(10_000, 15_000);
        if due
            && self.do_cast_spell_if_can(
                guid,
                VISCIDUS_SPELL_POISONBOLT_VOLLEY,
                CastTarget::SelfCast,
            )
            && let Some(s) = self.viscidus_state_mut(guid)
        {
            s.poisonbolt_volley_timer_ms = hoist71;
        }
        // Toxin trigger summon (random LOS target, cpp 512).
        let due = {
            let Some(s) = self.viscidus_state_mut(guid) else {
                return;
            };
            if s.toxin_timer_ms < diff_ms {
                true
            } else {
                s.toxin_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `SelectAttackingTarget(RANDOM, 0, nullptr, SELECT_FLAG_IN_LOS)`
            // (cpp 514).
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x001) {
                let pos = self.unit_position(target).unwrap_or_default();
                if let Some(trigger) = self.summon_creature(
                    VISCIDUS_NPC_TRIGGER,
                    Position::new(pos.x, pos.y, pos.z, pos.o),
                    guid,
                    VISCIDUS_TEMPSUMMON_TIMED,
                    180_000,
                ) {
                    let next = self.rng.urand(30_000, 40_000);
                    if let Some(s) = self.viscidus_state_mut(guid) {
                        s.toxin_timer_ms = next;
                    }
                    // Fork toxin visual (boss_viscidus.cpp:523-532):
                    // trigger unflag, face it, target it, immune-simulating
                    // cast, reflag.
                    let _ = self.object_remove_flag(
                        trigger,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        VISCIDUS_UNIT_FLAG_NOT_SELECTABLE,
                    );
                    self.set_facing_to_object(guid, trigger);
                    self.bot_set_target(guid, trigger);
                    let _ = self.cast_spell(
                        guid,
                        VISCIDUS_SPELL_TOXIN_VISUAL,
                        CastTarget::Unit(trigger),
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                    let _ = self.object_add_flag(
                        trigger,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        VISCIDUS_UNIT_FLAG_NOT_SELECTABLE,
                    );
                    if let Some(s) = self.viscidus_state_mut(guid) {
                        s.restore_target_timer_ms = 800;
                    }
                }
            }
        }
        // `EnterEvadeIfOutOfCombatArea` (cpp 541): Z < -30 pit evade.
        self.enter_evade_if_out_of_combat_area(guid, diff_ms);
    }

    fn twins_bug_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TwinsBugAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TwinsBug(s)) => Some(s),
            _ => None,
        })
    }

    /// `mob_TwinsBug::Reset` (cpp 157-163).
    pub(super) fn twins_bug_reset(&mut self, guid: ObjectGuid) {
        // Fork `SetFactionTemplateId(7)` (cpp 158).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 7);
        self.remove_all_auras(guid);
        if let Some(s) = self.twins_bug_state_mut(guid) {
            s.pierce_armor_timer_ms = 5000;
            s.acid_spit_timer_ms = 6000;
        }
    }

    /// `mob_TwinsBug::JustDied` (cpp 151-155).
    pub(super) fn twins_bug_just_died(&mut self, guid: ObjectGuid) {
        // Fork `SetFactionTemplateId(7)` (cpp 153).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 7);
        self.remove_all_auras(guid);
    }

    /// `mob_TwinsBug::GoBeBadBug` (cpp 140-149).
    fn twins_bug_go_be_bad_bug(&mut self, guid: ObjectGuid, aura: u32) {
        self.apply_aura_by_id(guid, aura, guid);
        // Fork `SetFactionTemplateId(14)` (cpp 143).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 14);
        self.set_in_combat_with_zone(guid);
        if aura == TWINS_SPELL_MUTATE_BUG {
            // NEEDS-MAP-HELPER: `SetFullHealth` (cpp 147).
        }
    }

    /// `mob_TwinsBug::UpdateAI` (cpp 165-187).
    pub(super) fn twins_bug_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.twins_bug_state_mut(guid) else {
                return;
            };
            if s.pierce_armor_timer_ms < diff_ms {
                true
            } else {
                s.pierce_armor_timer_ms -= diff_ms;
                false
            }
        };
        let hoist70 = self.rng.urand(5000, 9000);
        if due
            && self.do_cast_spell_if_can(guid, TWINS_SPELL_PIERCE_ARMOR, CastTarget::Unit(victim))
            && let Some(s) = self.twins_bug_state_mut(guid)
        {
            s.pierce_armor_timer_ms = hoist70;
        }
        let due = {
            let Some(s) = self.twins_bug_state_mut(guid) else {
                return;
            };
            if s.acid_spit_timer_ms < diff_ms {
                true
            } else {
                s.acid_spit_timer_ms -= diff_ms;
                false
            }
        };
        let hoist69 = self.rng.urand(6000, 12_000);
        if due
            && self.do_cast_spell_if_can(guid, TWINS_SPELL_ACID_SPIT, CastTarget::Unit(victim))
            && let Some(s) = self.twins_bug_state_mut(guid)
        {
            s.acid_spit_timer_ms = hoist69;
        }
    }

    fn veklor_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VeklorAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Veklor(s)) => Some(s),
            _ => None,
        })
    }

    fn veknilash_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VeknilashAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Veknilash(s)) => Some(s),
            _ => None,
        })
    }

    /// `boss_twinemperorsAI::GetOtherBoss` (cpp 460-465).
    fn twins_other_boss(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let entry = self.creatures.get(&guid).map(|c| c.info.entry)?;
        let other = if entry == TWINS_NPC_VEKLOR {
            TWINS_NPC_VEKNILASH
        } else {
            TWINS_NPC_VEKLOR
        };
        self.find_creature_by_entry(other)
    }

    /// `boss_twinemperorsAI::SharedReset` (cpp 237-245).
    fn twins_shared_reset(&mut self, guid: ObjectGuid) {
        let apply = |base: &mut TwinsBase| {
            base.enrage_timer_ms = TWINS_ENRAGE_TIMER_MS;
            base.just_teleported = false;
            base.did_pull_dialogue = false;
            base.kill_say_cooldown_ms = 0;
        };
        if let Some(ai) = self.ai.get_mut(&guid) {
            match &mut ai.script {
                Some(CreatureScriptAi::Veklor(s)) => apply(&mut s.base),
                Some(CreatureScriptAi::Veknilash(s)) => apply(&mut s.base),
                _ => {}
            }
        }
        // Fork `ClearUnitState(UNIT_STATE_STUNNED)` (cpp 244).
        if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED);
        }
    }

    /// `boss_veklorAI::Reset` (cpp 632-654).
    pub(super) fn veklor_reset(&mut self, guid: ObjectGuid) {
        self.twins_shared_reset(guid);
        let blizzard = self.rng.urand(TWINS_BLIZZARD_MIN_MS, TWINS_BLIZZARD_MAX_MS);
        let teleport = self
            .rng
            .urand(TWINS_TELEPORTTIME_MIN_MS, TWINS_TELEPORTTIME_MAX_MS);
        let bug = self
            .rng
            .urand(TWINS_EXPLODE_BUG_MIN_MS, TWINS_EXPLODE_BUG_MAX_MS);
        if let Some(s) = self.veklor_state_mut(guid) {
            s.shadowbolt_timer_ms = 0;
            s.arcane_burst_timer_ms = 0;
            s.base.bug_mutation_timer_ms = bug;
            s.blizzard_timer_ms = blizzard;
            s.teleport_timer_ms = teleport;
            s.heal_timer_ms = 0;
            s.pull_dialogue_timer_ms = TWINS_VEKLOR_PULL_YELL_DELAY_MS;
            s.time_since_last_sb_ms = TWINS_SHADOWBOLT_RANGED_MIN_MS;
        }
        // NEEDS-MAP-HELPER: `ApplySpellImmune(... IMMUNITY_DAMAGE, NORMAL)`
        // (cpp 645), twin respawn (cpp 647-653), `sSpellRangeStore` lookups
        // (cpp 612-616; 45.0 literals kept).
    }

    /// `boss_veknilashAI::Reset` (cpp 890-907).
    pub(super) fn veknilash_reset(&mut self, guid: ObjectGuid) {
        self.twins_shared_reset(guid);
        let uppercut = self.rng.urand(TWINS_UPPERCUT_MIN_MS, TWINS_UPPERCUT_MAX_MS);
        let unbal = self
            .rng
            .urand(TWINS_UNBALANCING_MIN_MS, TWINS_UNBALANCING_MAX_MS);
        let bug = self
            .rng
            .urand(TWINS_MUTATE_BUG_MIN_MS, TWINS_MUTATE_BUG_MAX_MS);
        if let Some(s) = self.veknilash_state_mut(guid) {
            s.base.bug_mutation_timer_ms = bug;
            s.uppercut_timer_ms = uppercut;
            s.unbalancing_strike_timer_ms = unbal;
        }
        // NEEDS-MAP-HELPER: `ApplySpellImmune(... IMMUNITY_DAMAGE, SPELL)`
        // (cpp 898), twin respawn (cpp 900-906).
    }

    /// Shared `boss_twinemperorsAI::MoveInLineOfSight` (cpp 247-263).
    fn twins_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // NEEDS-MAP-HELPER: `IsTargetableBy` + `IsInAccessablePlaceFor` +
        // `GetAttackDistance` + Z-window (`<= 7`, cpp 254-261); PULL_RANGE
        // fallback:
        if self.unit_victim(guid).is_some() || self.ai_in_combat(guid) {
            return;
        }
        if !self.players.contains_key(&who) {
            return;
        }
        let (dist_ok, z_ok) = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => (
                {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    dx * dx + dy * dy <= TWINS_PULL_RANGE * TWINS_PULL_RANGE
                },
                (a.z - b.z).abs() <= 7.0,
            ),
            _ => (false, false),
        };
        if dist_ok && z_ok {
            self.attack_start(guid, who);
        }
    }

    pub(super) fn veklor_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.twins_move_in_line_of_sight(guid, who);
    }

    pub(super) fn veknilash_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.twins_move_in_line_of_sight(guid, who);
    }

    /// Shared `boss_twinemperorsAI::AttackedBy` (cpp 265-273).
    fn twins_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        let frozen = self.ai.get(&guid).is_some_and(|ai| match &ai.script {
            Some(CreatureScriptAi::Veklor(s)) => s.base.just_teleported,
            Some(CreatureScriptAi::Veknilash(s)) => s.base.just_teleported,
            _ => false,
        });
        if !frozen {
            self.enter_combat(guid, attacker);
        }
    }

    pub(super) fn veklor_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        self.twins_attacked_by(guid, attacker);
    }

    pub(super) fn veknilash_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        self.twins_attacked_by(guid, attacker);
    }

    /// Shared `boss_twinemperorsAI::DamageTaken`: twin health mirror
    /// (cpp 275-293).
    fn twins_damage_taken(&mut self, guid: ObjectGuid, _attacker: ObjectGuid, damage: &mut u32) {
        let Some(other) = self.twins_other_boss(guid) else {
            return;
        };
        if !self.unit_is_alive(other) {
            return;
        }
        let self_max = u64::from(self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH));
        let other_max = u64::from(self.unit_value_u32(other, offsets::UNIT_FIELD_MAXHEALTH));
        if self_max == 0 {
            return;
        }
        let twin_damage = (u64::from(*damage)) * other_max / self_max;
        let other_hp = u64::from(self.unit_value_u32(other, offsets::UNIT_FIELD_HEALTH));
        let new_hp = other_hp.saturating_sub(twin_damage.min(other_hp));
        let _ = self.object_set_field(other, u32::from(offsets::UNIT_FIELD_HEALTH), new_hp as u32);
        // NEEDS-MAP-HELPER: `CountDamageTaken(uiTwinDamage, true)` (cpp 290).
    }

    pub(super) fn veklor_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        self.twins_damage_taken(guid, attacker, damage);
    }

    pub(super) fn veknilash_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        self.twins_damage_taken(guid, attacker, damage);
    }

    // NO-DISPATCHER-YET: `boss_twinemperorsAI::HealedBy` twin-health mirror
    // (cpp 363-375) — no `healed_by` dispatcher.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn twins_healed_by(&mut self, guid: ObjectGuid, healed_amount: u32) {
        let Some(other) = self.twins_other_boss(guid) else {
            return;
        };
        let self_max = u64::from(self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH));
        let other_max = u64::from(self.unit_value_u32(other, offsets::UNIT_FIELD_MAXHEALTH));
        if self_max == 0 {
            return;
        }
        let twin_heal = (u64::from(healed_amount)) * other_max / self_max;
        let other_hp = u64::from(self.unit_value_u32(other, offsets::UNIT_FIELD_HEALTH));
        let new_hp = (other_hp + twin_heal).min(other_max);
        let _ = self.object_set_field(other, u32::from(offsets::UNIT_FIELD_HEALTH), new_hp as u32);
    }

    /// Shared `boss_twinemperorsAI::JustDied` (cpp 295-316).
    fn twins_just_died(&mut self, guid: ObjectGuid) {
        if self.aq40_encounter(AQ40_TYPE_TWINS as usize) == DONE {
            return;
        }
        self.aq40_set_data(AQ40_TYPE_TWINS, DONE);
        if let Some(other) = self.twins_other_boss(guid) {
            self.kill_unit(other, Some(guid));
        }
    }

    pub(super) fn veklor_just_died(&mut self, guid: ObjectGuid) {
        self.twins_just_died(guid);
    }

    pub(super) fn veknilash_just_died(&mut self, guid: ObjectGuid) {
        self.twins_just_died(guid);
    }

    /// Shared `boss_twinemperorsAI::Aggro` (cpp 318-354).
    fn twins_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.aq40_encounter(AQ40_TYPE_TWINS as usize) == IN_PROGRESS {
            return;
        }
        self.aq40_set_data(AQ40_TYPE_TWINS, IN_PROGRESS);
        // Anubisath defenders join (800yd, cpp 330-339).
        let me = self.unit_position(guid).unwrap_or_default();
        let mut opened = false;
        let mut defenders: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != TWINS_NPC_ANUBISATH_DEFENDER {
                continue;
            }
            let ok = match self.unit_position(*g) {
                Some(p) => {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    dx * dx + dy * dy <= 800.0 * 800.0
                }
                None => false,
            };
            if ok && self.unit_is_alive(*g) {
                defenders.push(*g);
            }
        }
        for d in defenders {
            // NEEDS-MAP-HELPER: `SetActiveObjectState(true)` (cpp 335).
            self.set_in_combat_with_zone(d);
            self.attack_start(d, who);
            opened = true;
        }
        if !opened {
            // NEEDS-MAP-HELPER: `DoResetDoor` on `GO_TWINS_ENTER_DOOR`
            // (cpp 341-343).
        }
        self.set_in_combat_with_zone(guid);
        if let Some(other) = self.twins_other_boss(guid) {
            self.attack_start(other, who);
            self.set_in_combat_with_zone(other);
        }
    }

    pub(super) fn veklor_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.twins_aggro(guid, who);
    }

    pub(super) fn veknilash_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.twins_aggro(guid, who);
    }

    /// Shared `boss_twinemperorsAI::JustReachedHome` (cpp 356-360).
    fn twins_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_TWINS, AQ40_FAIL);
    }

    /// `boss_veklorAI::JustReachedHome` (wipe yell + shared, cpp 683-687).
    pub(super) fn veklor_just_reached_home(&mut self, guid: ObjectGuid) {
        self.do_script_text(TWINS_SAY_VEKLOR_SPECIAL, guid, None, -1);
        self.twins_just_reached_home(guid);
    }

    /// `boss_veknilashAI::JustReachedHome` (wipe yell + shared, cpp 909-913).
    pub(super) fn veknilash_just_reached_home(&mut self, guid: ObjectGuid) {
        self.do_script_text(TWINS_SAY_VEKNILASH_SPECIAL, guid, None, -1);
        self.twins_just_reached_home(guid);
    }

    /// `boss_veklorAI::KilledUnit` (cpp 674-681; fork says the Veknilash slay
    /// text, transcribed as-is).
    pub(super) fn veklor_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let cd = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Veklor(s)) => Some(s.base.kill_say_cooldown_ms),
                _ => None,
            })
            .unwrap_or(1);
        if cd == 0 {
            self.do_script_text(TWINS_SAY_VEKNILASH_SLAY, guid, None, -1);
            let next = self.rng.urand(5000, 10_000);
            if let Some(s) = self.veklor_state_mut(guid) {
                s.base.kill_say_cooldown_ms = next;
            }
        }
    }

    /// `boss_veknilashAI::KilledUnit` (cpp 995-1002).
    pub(super) fn veknilash_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let cd = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Veknilash(s)) => Some(s.base.kill_say_cooldown_ms),
                _ => None,
            })
            .unwrap_or(1);
        if cd == 0 {
            self.do_script_text(TWINS_SAY_VEKNILASH_SLAY, guid, None, -1);
            let next = self.rng.urand(5000, 10_000);
            if let Some(s) = self.veknilash_state_mut(guid) {
                s.base.kill_say_cooldown_ms = next;
            }
        }
    }

    /// `boss_veklorAI::AttackStart` override (cpp 656-672). Presence replaces
    /// the drive chase sync.
    pub(super) fn veklor_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        // NOTE: `SetCasterChaseDistance` branches (cpp 660-670) need a
        // drive consult (the drive always chases to melee) — named
        // remainder, owner S-42B AQ40 (twins) lane.
        self.attack_start(guid, victim);
    }

    /// `boss_veknilashAI::AttackStart` override (cpp 1004): base passthrough.
    pub(super) fn veknilash_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        self.attack_start(guid, victim);
    }

    /// Shared `OnStartTeleport` (cpp 468-480).
    #[allow(clippy::many_single_char_names)]
    fn twins_on_start_teleport(&mut self, guid: ObjectGuid, x: f32, y: f32, z: f32, o: f32) {
        let apply = |base: &mut TwinsBase| {
            base.just_teleported = true;
            base.just_teleported_timer_ms = TWINS_JUST_TELEPORTED_FREEZE_MS;
        };
        if let Some(ai) = self.ai.get_mut(&guid) {
            match &mut ai.script {
                Some(CreatureScriptAi::Veklor(s)) => apply(&mut s.base),
                Some(CreatureScriptAi::Veknilash(s)) => apply(&mut s.base),
                _ => {}
            }
        }
        // `InterruptNonMeleeSpells(true)` + `DoStopAttack` +
        // `StopMoving` (cpp 473-475); teleport itself:
        self.interrupt_non_melee_spells(guid, true, 0);
        self.attack_stop(guid);
        self.stop_moving(guid);
        self.do_reset_threat(guid);
        self.teleport_creature_in_map(guid, Position::new(x, y, z, o));
        if let Some(ai) = self.ai.get_mut(&guid) {
            match &mut ai.script {
                Some(CreatureScriptAi::Veklor(s)) => {
                    s.base.closest_target_after_tp = ObjectGuid::EMPTY;
                }
                Some(CreatureScriptAi::Veknilash(s)) => {
                    s.base.closest_target_after_tp = ObjectGuid::EMPTY;
                }
                _ => {}
            }
        }
        self.aq_triggered_cast(guid, TWINS_SPELL_TWIN_TELEPORT_MSG, CastTarget::SelfCast);
        self.aq_triggered_cast(guid, TWINS_SPELL_TWIN_TELEPORT_VISUAL, CastTarget::SelfCast);
    }

    /// Shared `OnEndTeleport` + `OnEndTeleportVirtual` (cpp 484-499, 759-766,
    /// 915-918).
    fn twins_on_end_teleport(&mut self, guid: ObjectGuid) {
        let apply = |base: &mut TwinsBase| {
            base.just_teleported = false;
        };
        if let Some(ai) = self.ai.get_mut(&guid) {
            match &mut ai.script {
                Some(CreatureScriptAi::Veklor(s)) => apply(&mut s.base),
                Some(CreatureScriptAi::Veknilash(s)) => apply(&mut s.base),
                _ => {}
            }
        }
        let closest = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Veklor(s)) => Some(s.base.closest_target_after_tp),
                Some(CreatureScriptAi::Veknilash(s)) => Some(s.base.closest_target_after_tp),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if !closest.is_empty() && self.players.contains_key(&closest) {
            self.attack_start(guid, closest);
        }
        // Vek'lor virtual: shadowbolt reset (cpp 759-766); Vek'nilash: none.
        if let Some(ai) = self.ai.get_mut(&guid) {
            if let Some(CreatureScriptAi::Veklor(s)) = &mut ai.script {
                s.shadowbolt_timer_ms = 0;
            }
        }
    }

    /// Shared `HandleBugSpell` (cpp 501-548).
    fn twins_handle_bug_spell(
        &mut self,
        guid: ObjectGuid,
        diff_ms: u32,
        bug_spell: u32,
        bug_cd: (u32, u32),
    ) {
        let frozen = self.ai.get(&guid).is_some_and(|ai| match &ai.script {
            Some(CreatureScriptAi::Veklor(s)) => s.base.just_teleported,
            Some(CreatureScriptAi::Veknilash(s)) => s.base.just_teleported,
            _ => false,
        });
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Veklor(s)) => Some(s.base.bug_mutation_timer_ms),
                Some(CreatureScriptAi::Veknilash(s)) => Some(s.base.bug_mutation_timer_ms),
                _ => None,
            })
            .unwrap_or(0);
        if timer < diff_ms {
            if frozen {
                return;
            }
            // Bugs of either type within 20yd, skipping used/dead ones.
            // Fork `HasAura(MUTATE/EXPLODE)` skip (cpp 520).
            let me = self.unit_position(guid).unwrap_or_default();
            let mut pool: Vec<ObjectGuid> = Vec::new();
            for (g, c) in &self.creatures {
                if c.info.entry != TWINS_BUG_TYPE_1 && c.info.entry != TWINS_BUG_TYPE_2 {
                    continue;
                }
                if !self.unit_is_alive(*g) {
                    continue;
                }
                if self.bot_has_aura(*g, TWINS_SPELL_MUTATE_BUG)
                    || self.bot_has_aura(*g, TWINS_SPELL_EXPLODEBUG)
                {
                    continue;
                }
                let ok = match self.unit_position(*g) {
                    Some(p) => {
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        dx * dx + dy * dy <= TWINS_BUG_SPELL_MAX_DIST * TWINS_BUG_SPELL_MAX_DIST
                    }
                    None => false,
                };
                if ok {
                    pool.push(*g);
                }
            }
            if pool.is_empty() {
                return;
            }
            let idx = self.rng.urand(0, pool.len() as u32 - 1) as usize;
            if let Some(bug) = pool.get(idx) {
                self.twins_bug_go_be_bad_bug(*bug, bug_spell);
            }
            let next = self.rng.urand(bug_cd.0, bug_cd.1);
            let apply = |base: &mut TwinsBase| {
                base.bug_mutation_timer_ms = next;
            };
            if let Some(ai) = self.ai.get_mut(&guid) {
                match &mut ai.script {
                    Some(CreatureScriptAi::Veklor(s)) => apply(&mut s.base),
                    Some(CreatureScriptAi::Veknilash(s)) => apply(&mut s.base),
                    _ => {}
                }
            }
        } else {
            let dec = |base: &mut TwinsBase| {
                base.bug_mutation_timer_ms -= diff_ms;
            };
            if let Some(ai) = self.ai.get_mut(&guid) {
                match &mut ai.script {
                    Some(CreatureScriptAi::Veklor(s)) => dec(&mut s.base),
                    Some(CreatureScriptAi::Veknilash(s)) => dec(&mut s.base),
                    _ => {}
                }
            }
        }
    }

    /// `boss_twinemperorsAI::CheckEnrage` (cpp 550-566).
    fn twins_check_enrage(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let frozen = self.ai.get(&guid).is_some_and(|ai| match &ai.script {
            Some(CreatureScriptAi::Veklor(s)) => s.base.just_teleported,
            Some(CreatureScriptAi::Veknilash(s)) => s.base.just_teleported,
            _ => false,
        });
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Veklor(s)) => Some(s.base.enrage_timer_ms),
                Some(CreatureScriptAi::Veknilash(s)) => Some(s.base.enrage_timer_ms),
                _ => None,
            })
            .unwrap_or(0);
        // Fork `!HasAura(SPELL_BERSERK)` gate (cpp 552).
        if timer < diff_ms && !self.bot_has_aura(guid, TWINS_SPELL_BERSERK) {
            if frozen {
                return;
            }
            self.aq_triggered_cast(guid, TWINS_SPELL_BERSERK, CastTarget::SelfCast);
            let apply = |base: &mut TwinsBase| {
                base.enrage_timer_ms = 300_000;
            };
            if let Some(ai) = self.ai.get_mut(&guid) {
                match &mut ai.script {
                    Some(CreatureScriptAi::Veklor(s)) => apply(&mut s.base),
                    Some(CreatureScriptAi::Veknilash(s)) => apply(&mut s.base),
                    _ => {}
                }
            }
        } else {
            let dec = |base: &mut TwinsBase| {
                base.enrage_timer_ms -= diff_ms;
            };
            if let Some(ai) = self.ai.get_mut(&guid) {
                match &mut ai.script {
                    Some(CreatureScriptAi::Veklor(s)) => dec(&mut s.base),
                    Some(CreatureScriptAi::Veknilash(s)) => dec(&mut s.base),
                    _ => {}
                }
            }
        }
    }

    /// `boss_twinemperorsAI::GetPlayerInP2PRange` (cpp 571-601): center-distance
    /// player pick on the threat list, optionally skipping top aggro.
    fn twins_player_in_p2p_range(
        &mut self,
        guid: ObjectGuid,
        min: f32,
        max: f32,
        skip_top_aggro: bool,
    ) -> Option<ObjectGuid> {
        let mut list = self.threat_targets_sorted(guid);
        if list.len() > 1 && skip_top_aggro {
            list.remove(0);
        }
        let me = self.unit_position(guid).unwrap_or_default();
        let mut pool: Vec<ObjectGuid> = Vec::new();
        for t in list {
            if !self.players.contains_key(&t) {
                continue;
            }
            // NEEDS-MAP-HELPER: `IsInRange` center-distance semantics
            // (cpp 592); 2D approximation:
            let ok = match self.unit_position(t) {
                Some(p) => {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    let d = (dx * dx + dy * dy).sqrt();
                    d >= min && d <= max
                }
                None => false,
            };
            if ok {
                pool.push(t);
            }
        }
        if pool.is_empty() {
            return None;
        }
        let idx = self.rng.urand(0, pool.len() as u32 - 1) as usize;
        pool.get(idx).copied()
    }

    /// Shared `UpdateAI` skeleton (cpp 377-458); `UpdateEmperor` is per twin.
    /// Returns `(run_shared, victim)`: `run_shared` false stops the whole
    /// tick (evade/death/no-victim outside the teleport freeze, cpp 384-437).
    fn twins_update_shared(
        &mut self,
        guid: ObjectGuid,
        diff_ms: u32,
    ) -> (bool, Option<ObjectGuid>) {
        // Evade above the throne room (cpp 384-392).
        let z = self.unit_position(guid).map_or(-100.0, |p| p.z);
        if z > -95.0 {
            if let Some(other) = self.twins_other_boss(guid) {
                self.enter_evade_mode(other);
            }
            self.enter_evade_mode(guid);
            return (false, None);
        }
        if !self.unit_is_alive(guid) {
            return (false, None);
        }
        let teleported = self.ai.get(&guid).is_some_and(|ai| match &ai.script {
            Some(CreatureScriptAi::Veklor(s)) => s.base.just_teleported,
            Some(CreatureScriptAi::Veknilash(s)) => s.base.just_teleported,
            _ => false,
        });
        if teleported {
            // First post-TP tick selects the nearest player (cpp 405-419).
            // NEEDS-MAP-HELPER: `GetNearestVictimInRange(0, 300)`; random
            // hostile approximation + 3000 threat:
            let has = self.ai.get(&guid).is_some_and(|ai| match &ai.script {
                Some(CreatureScriptAi::Veklor(s)) => !s.base.closest_target_after_tp.is_empty(),
                Some(CreatureScriptAi::Veknilash(s)) => !s.base.closest_target_after_tp.is_empty(),
                _ => true,
            });
            if !has {
                self.set_in_combat_with_zone(guid);
                if let Some(closest) = self.select_random_hostile(guid) {
                    self.add_threat(guid, closest, TWINS_AFTER_TELEPORT_THREAT);
                    let apply = |base: &mut TwinsBase| {
                        base.closest_target_after_tp = closest;
                    };
                    if let Some(ai) = self.ai.get_mut(&guid) {
                        match &mut ai.script {
                            Some(CreatureScriptAi::Veklor(s)) => apply(&mut s.base),
                            Some(CreatureScriptAi::Veknilash(s)) => apply(&mut s.base),
                            _ => {}
                        }
                    }
                }
            }
            let timer = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Veklor(s)) => Some(s.base.just_teleported_timer_ms),
                    Some(CreatureScriptAi::Veknilash(s)) => Some(s.base.just_teleported_timer_ms),
                    _ => None,
                })
                .unwrap_or(0);
            if timer <= diff_ms {
                self.twins_on_end_teleport(guid);
            } else {
                let dec = |base: &mut TwinsBase| {
                    base.just_teleported_timer_ms -= diff_ms;
                };
                if let Some(ai) = self.ai.get_mut(&guid) {
                    match &mut ai.script {
                        Some(CreatureScriptAi::Veklor(s)) => dec(&mut s.base),
                        Some(CreatureScriptAi::Veknilash(s)) => dec(&mut s.base),
                        _ => {}
                    }
                }
            }
        } else {
            let Some(victim) = self.script_combat_drive(guid, true) else {
                return (false, None);
            };
            // Kill-say cooldown (fork plain `-=`, cpp 439-443).
            let apply_cd = |base: &mut TwinsBase| {
                base.kill_say_cooldown_ms = base.kill_say_cooldown_ms.saturating_sub(diff_ms);
            };
            if let Some(ai) = self.ai.get_mut(&guid) {
                match &mut ai.script {
                    Some(CreatureScriptAi::Veklor(s)) => apply_cd(&mut s.base),
                    Some(CreatureScriptAi::Veknilash(s)) => apply_cd(&mut s.base),
                    _ => {}
                }
            }
            self.twins_check_enrage(guid, diff_ms);
            return (true, Some(victim));
        }
        // TP-stunned ticks still run enrage/bug/heal (cpp 447-450) but skip
        // the emperor spells (caller gates on `!justTeleported`).
        self.twins_check_enrage(guid, diff_ms);
        let apply_cd = |base: &mut TwinsBase| {
            base.kill_say_cooldown_ms = base.kill_say_cooldown_ms.saturating_sub(diff_ms);
        };
        if let Some(ai) = self.ai.get_mut(&guid) {
            match &mut ai.script {
                Some(CreatureScriptAi::Veklor(s)) => apply_cd(&mut s.base),
                Some(CreatureScriptAi::Veknilash(s)) => apply_cd(&mut s.base),
                _ => {}
            }
        }
        (true, self.unit_victim(guid))
    }

    /// `boss_veklorAI::UpdateTeleportToMyBrother` (cpp 693-724; fork `>=`).
    fn veklor_update_teleport(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let timer = self
            .veklor_state_mut(guid)
            .map_or(0, |s| s.teleport_timer_ms);
        if timer >= diff_ms {
            if let Some(s) = self.veklor_state_mut(guid) {
                s.teleport_timer_ms -= diff_ms;
            }
            return;
        }
        let next = self
            .rng
            .urand(TWINS_TELEPORTTIME_MIN_MS, TWINS_TELEPORTTIME_MAX_MS);
        if let Some(s) = self.veklor_state_mut(guid) {
            s.teleport_timer_ms = next;
        }
        let Some(other) = self.twins_other_boss(guid) else {
            return;
        };
        let (ox, oy, oz, oo) = self
            .unit_position(other)
            .map_or((0.0, 0.0, 0.0, 0.0), |p| (p.x, p.y, p.z, p.o));
        let (mx, my, mz, _) = self
            .unit_position(guid)
            .map_or((0.0, 0.0, 0.0, 0.0), |p| (p.x, p.y, p.z, p.o));
        // Fork swaps positions keeping each facing (cpp 719-723).
        self.twins_on_start_teleport(
            guid,
            ox,
            oy,
            oz,
            self.unit_position(guid).map_or(0.0, |p| p.o),
        );
        self.twins_on_start_teleport(other, mx, my, mz, oo);
    }

    /// `boss_veklorAI::TryHealBrother` (cpp 726-757).
    fn veklor_try_heal_brother(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let frozen = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Veklor(s)) if s.base.just_teleported),
        );
        if frozen {
            if let Some(s) = self.veklor_state_mut(guid) {
                s.heal_timer_ms = s.heal_timer_ms.saturating_sub(diff_ms);
            }
            return;
        }
        let timer = self.veklor_state_mut(guid).map_or(0, |s| s.heal_timer_ms);
        if timer < diff_ms {
            if let Some(other) = self.twins_other_boss(guid) {
                let close = match (self.unit_position(guid), self.unit_position(other)) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        dx * dx + dy * dy <= TWINS_HEAL_BROTHER_RANGE * TWINS_HEAL_BROTHER_RANGE
                    }
                    _ => false,
                };
                if self.unit_is_alive(other) && close {
                    if self.do_cast_spell_if_can(
                        guid,
                        TWINS_SPELL_HEAL_BROTHER,
                        CastTarget::Unit(other),
                    ) {
                        self.aq_triggered_cast(
                            other,
                            TWINS_SPELL_HEAL_BROTHER,
                            CastTarget::Unit(guid),
                        );
                        if let Some(s) = self.veklor_state_mut(guid) {
                            s.heal_timer_ms = 1500;
                        }
                    }
                } else if let Some(s) = self.veklor_state_mut(guid) {
                    s.heal_timer_ms = 0;
                }
            } else if let Some(s) = self.veklor_state_mut(guid) {
                s.heal_timer_ms = 0;
            }
        } else if let Some(s) = self.veklor_state_mut(guid) {
            s.heal_timer_ms -= diff_ms;
        }
    }

    /// `boss_veklorAI::UpdateBlizzard` (cpp 768-784).
    fn veklor_update_blizzard(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let range = self
            .veklor_state_mut(guid)
            .map_or(45.0, |s| s.blizzard_range);
        let timer = self
            .veklor_state_mut(guid)
            .map_or(0, |s| s.blizzard_timer_ms);
        if timer < diff_ms {
            if let Some(p) = self.twins_player_in_p2p_range(guid, 0.0, range, true) {
                if self.do_cast_spell_if_can(guid, TWINS_SPELL_BLIZZARD, CastTarget::Unit(p)) {
                    let next = self.rng.urand(TWINS_BLIZZARD_MIN_MS, TWINS_BLIZZARD_MAX_MS);
                    if let Some(s) = self.veklor_state_mut(guid) {
                        s.blizzard_timer_ms = next;
                    }
                }
            }
        } else if let Some(s) = self.veklor_state_mut(guid) {
            s.blizzard_timer_ms -= diff_ms;
        }
    }

    /// `boss_veklorAI::updateArcaneBurst` (cpp 786-800).
    fn veklor_update_arcane_burst(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let timer = self
            .veklor_state_mut(guid)
            .map_or(0, |s| s.arcane_burst_timer_ms);
        if timer < diff_ms {
            if let Some(p) =
                self.twins_player_in_p2p_range(guid, 0.0, TWINS_ARCANE_BURST_RANGE, false)
            {
                if self.do_cast_spell_if_can(guid, TWINS_SPELL_ARCANEBURST, CastTarget::Unit(p)) {
                    let next = self
                        .rng
                        .urand(TWINS_ARCANE_BURST_MIN_MS, TWINS_ARCANE_BURST_MAX_MS);
                    if let Some(s) = self.veklor_state_mut(guid) {
                        s.arcane_burst_timer_ms = next;
                    }
                }
            }
        } else if let Some(s) = self.veklor_state_mut(guid) {
            s.arcane_burst_timer_ms -= diff_ms;
        }
    }

    /// `boss_veklorAI::UpdateAI` emperor part (cpp 802-879).
    fn veklor_update_emperor(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Pull yell (fork `<`, cpp 808).
        let pulled = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Veklor(s)) if s.base.did_pull_dialogue)
        });
        if !pulled {
            let timer = self
                .veklor_state_mut(guid)
                .map_or(0, |s| s.pull_dialogue_timer_ms);
            if timer < diff_ms {
                if let Some(s) = self.veklor_state_mut(guid) {
                    s.base.did_pull_dialogue = true;
                }
                match self.spell_rng().irand(0, 1) {
                    0 => self.do_script_text(TWINS_SAY_VEKLOR_AGGRO_1, guid, None, -1),
                    _ => self.do_script_text(TWINS_SAY_VEKLOR_AGGRO_2, guid, None, -1),
                }
            } else if let Some(s) = self.veklor_state_mut(guid) {
                s.pull_dialogue_timer_ms -= diff_ms;
            }
        }
        self.veklor_update_blizzard(guid, diff_ms);
        self.veklor_update_arcane_burst(guid, diff_ms);
        let Some(victim) = self.unit_victim(guid) else {
            return;
        };
        // NEEDS-MAP-HELPER: `IsWithinLOSInMap` + `IsMoving` + stand-state
        // churn (cpp 827/844/846); melee reach itself:
        let is_melee = self.can_reach_melee(guid, victim);
        let since = self
            .veklor_state_mut(guid)
            .map_or(0, |s| s.time_since_last_sb_ms);
        if !is_melee && since > TWINS_SHADOWBOLT_RANGED_MAX_MS {
            if let Some(s) = self.veklor_state_mut(guid) {
                s.shadowbolt_timer_ms = 0;
            }
        }
        if is_melee && self.bot_casting_spell(guid).is_none() {
            // Fork melees then waits a tick (cpp 840-843); swings global.
            if let Some(s) = self.veklor_state_mut(guid) {
                s.shadowbolt_timer_ms = s.shadowbolt_timer_ms.saturating_sub(diff_ms);
            }
        } else {
            let timer = self
                .veklor_state_mut(guid)
                .map_or(0, |s| s.shadowbolt_timer_ms);
            if timer < diff_ms {
                if self.do_cast_spell_if_can(guid, TWINS_SPELL_SHADOWBOLT, CastTarget::Unit(victim))
                {
                    let next = if is_melee {
                        self.rng
                            .urand(TWINS_SHADOWBOLT_MELEE_MIN_MS, TWINS_SHADOWBOLT_MELEE_MAX_MS)
                    } else {
                        self.rng.urand(
                            TWINS_SHADOWBOLT_RANGED_MIN_MS,
                            TWINS_SHADOWBOLT_RANGED_MAX_MS,
                        )
                    };
                    if let Some(s) = self.veklor_state_mut(guid) {
                        s.shadowbolt_timer_ms = next;
                        s.time_since_last_sb_ms = 0;
                    }
                }
            } else if let Some(s) = self.veklor_state_mut(guid) {
                s.shadowbolt_timer_ms -= diff_ms;
            }
        }
        if let Some(s) = self.veklor_state_mut(guid) {
            s.time_since_last_sb_ms += diff_ms;
        }
    }

    /// `boss_veklorAI::UpdateAI` (cpp 377-458 + 802-879).
    pub(super) fn veklor_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (run_shared, victim) = self.twins_update_shared(guid, diff_ms);
        if !run_shared {
            return;
        }
        self.veklor_update_teleport(guid, diff_ms);
        self.twins_handle_bug_spell(
            guid,
            diff_ms,
            TWINS_SPELL_EXPLODEBUG,
            (TWINS_EXPLODE_BUG_MIN_MS, TWINS_EXPLODE_BUG_MAX_MS),
        );
        self.veklor_try_heal_brother(guid, diff_ms);
        let frozen = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Veklor(s)) if s.base.just_teleported),
        );
        if !frozen && victim.is_some() {
            self.veklor_update_emperor(guid, diff_ms);
        }
    }

    /// `boss_veknilashAI::GetPlayerInMeleeRange` (cpp 924-950; fork picks the
    /// LAST melee candidate).
    fn veknilash_player_in_melee_range(&mut self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let mut last: Option<ObjectGuid> = None;
        for t in self.threat_targets_sorted(guid) {
            if self.can_reach_melee(guid, t) {
                last = Some(t);
            }
        }
        last
    }

    /// `boss_veknilashAI::UpdateEmperor` (cpp 952-993).
    fn veknilash_update_emperor(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let pulled = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Veknilash(s)) if s.base.did_pull_dialogue)
        });
        if !pulled {
            if let Some(s) = self.veknilash_state_mut(guid) {
                s.base.did_pull_dialogue = true;
            }
            match self.spell_rng().irand(0, 3) {
                0 => self.do_script_text(TWINS_SAY_VEKNILASH_AGGRO_1, guid, None, -1),
                1 => self.do_script_text(TWINS_SAY_VEKNILASH_AGGRO_2, guid, None, -1),
                2 => self.do_script_text(TWINS_SAY_VEKNILASH_AGGRO_3, guid, None, -1),
                _ => self.do_script_text(TWINS_SAY_VEKNILASH_AGGRO_4, guid, None, -1),
            }
        }
        // NEEDS-MAP-HELPER: `HasAura(DOUBLE_ATTACK)` gate (cpp 961); upkeep
        // cast itself (re-cast each tick would spam — gate missing):
        // skipped until the aura check lands (see unresolved).
        let due = {
            let Some(s) = self.veknilash_state_mut(guid) else {
                return;
            };
            if s.unbalancing_strike_timer_ms < diff_ms {
                true
            } else {
                s.unbalancing_strike_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let next_unbalancing_ms = self
                .rng
                .urand(TWINS_UNBALANCING_MIN_MS, TWINS_UNBALANCING_MAX_MS);
            let victim = self.unit_victim(guid);
            if let Some(v) = victim
                && self.do_cast_spell_if_can(
                    guid,
                    TWINS_SPELL_UNBALANCING_STRIKE,
                    CastTarget::Unit(v),
                )
                && let Some(s) = self.veknilash_state_mut(guid)
            {
                s.unbalancing_strike_timer_ms = next_unbalancing_ms;
            }
        }
        let due = {
            let Some(s) = self.veknilash_state_mut(guid) else {
                return;
            };
            if s.uppercut_timer_ms < diff_ms {
                true
            } else {
                s.uppercut_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let next_uppercut_ms = self.rng.urand(TWINS_UPPERCUT_MIN_MS, TWINS_UPPERCUT_MAX_MS);
            if let Some(melee) = self.veknilash_player_in_melee_range(guid) {
                if self.do_cast_spell_if_can(guid, TWINS_SPELL_UPPERCUT, CastTarget::Unit(melee))
                    && let Some(s) = self.veknilash_state_mut(guid)
                {
                    s.uppercut_timer_ms = next_uppercut_ms;
                }
            }
        }
    }

    /// `boss_veknilashAI::UpdateAI` (cpp 377-458 + 952-993).
    pub(super) fn veknilash_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (run_shared, victim) = self.twins_update_shared(guid, diff_ms);
        if !run_shared {
            return;
        }
        // Vek'nilash has no teleport/heal arm (`UpdateTeleportToMyBrother` /
        // `TryHealBrother` base no-ops, cpp 210-211).
        self.twins_handle_bug_spell(
            guid,
            diff_ms,
            TWINS_SPELL_MUTATE_BUG,
            (TWINS_MUTATE_BUG_MIN_MS, TWINS_MUTATE_BUG_MAX_MS),
        );
        let frozen = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Veknilash(s)) if s.base.just_teleported)
        });
        if !frozen && victim.is_some() {
            self.veknilash_update_emperor(guid, diff_ms);
        }
    }

    // ---- C'thun tentacle shared helpers ----
    fn eye_tentacle_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EyeTentacleAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::EyeTentacle(s)) => Some(s),
            _ => None,
        })
    }

    fn claw_tentacle_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ClawTentacleAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ClawTentacle(s)) => Some(s),
            _ => None,
        })
    }

    fn giant_claw_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GiantClawTentacleAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::GiantClawTentacle(s)) => Some(s),
            _ => None,
        })
    }

    fn giant_eye_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GiantEyeTentacleAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::GiantEyeTentacle(s)) => Some(s),
            _ => None,
        })
    }

    /// Shared `cthunTentacle::Reset` (cpp 317-323): root + zone combat.
    fn cthun_tentacle_base_reset(&mut self, guid: ObjectGuid) {
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        self.stop_moving(guid);
        // NEEDS-MAP-HELPER: `SetRooted(true)` (cpp 321).
        self.set_in_combat_with_zone(guid);
    }

    /// Shared portal birth countdown (cpp 505-517): updated birth timer and
    /// whether the birth animation finished this tick.
    fn cthun_portal_birth_tick(birth_ms: u32, diff_ms: u32) -> (u32, bool) {
        if birth_ms > diff_ms {
            (birth_ms - diff_ms, false)
        } else {
            (0, true)
        }
    }

    /// Shared `UpdateCthunTentacle` (cpp 331-358): no-player wipe check +
    /// root re-apply. Returns false when the tick is consumed.
    fn cthun_tentacle_tick(&mut self, guid: ObjectGuid) -> bool {
        // NEEDS-MAP-HELPER: `GetPlayerInMap(true, false)` wipe check +
        // `TemporarySummon::UnSummon` (cpp 336-350).
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        self.stop_moving(guid);
        // NEEDS-MAP-HELPER: `SetRooted(true)` (cpp 356).
        true
    }

    /// Shared `UpdatePortalTentacle` birth/rupture gate (cpp 496-518).
    /// Runs the one-shot rupture + birth cast, then the countdown; returns
    /// true once the birth animation finished. Callers pass their portal
    /// fields by value and write the results back (borrow-safe).
    fn cthun_portal_tick(
        &mut self,
        guid: ObjectGuid,
        birth_ms: u32,
        rupture_done: bool,
        rupture_spell: u32,
        diff_ms: u32,
    ) -> (u32, bool, bool) {
        if !self.cthun_tentacle_tick(guid) {
            return (birth_ms, rupture_done, false);
        }
        if !rupture_done {
            self.aq_triggered_cast(guid, rupture_spell, CastTarget::SelfCast);
            if birth_ms == CTHUN_TENTACLE_BIRTH_MS {
                self.do_cast_spell_if_can(guid, CTHUN_SPELL_TENTACLE_BIRTH, CastTarget::SelfCast);
            }
        }
        let (birth, ready) = Self::cthun_portal_birth_tick(birth_ms, diff_ms);
        (birth, true, ready)
    }

    /// `eye_tentacleAI::Reset` (cpp 763-768).
    pub(super) fn eye_tentacle_reset(&mut self, guid: ObjectGuid) {
        self.cthun_tentacle_base_reset(guid);
        if let Some(s) = self.eye_tentacle_state_mut(guid) {
            s.portal.ground_rupture_done = false;
            s.portal.birth_timer_ms = CTHUN_TENTACLE_BIRTH_MS;
            s.next_mf_attempt_ms = 0;
        }
    }

    /// `eye_tentacleAI::AttackStart` override (cpp 770-777): no motion update
    /// while channeling. Presence replaces the drive chase sync.
    pub(super) fn eye_tentacle_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if self.bot_casting_spell(guid).is_none() {
            self.attack_start(guid, victim);
        }
    }

    /// `eye_tentacleAI::UpdateAI` (cpp 779-834).
    pub(super) fn eye_tentacle_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (birth, done) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::EyeTentacle(s)) => {
                    Some((s.portal.birth_timer_ms, s.portal.ground_rupture_done))
                }
                _ => None,
            })
            .unwrap_or((0, true));
        let (birth, done, born) = self.cthun_portal_tick(
            guid,
            birth,
            done,
            CTHUN_SPELL_GROUND_RUPTURE_PHYSICAL,
            diff_ms,
        );
        if let Some(s) = self.eye_tentacle_state_mut(guid) {
            s.portal.birth_timer_ms = birth;
            s.portal.ground_rupture_done = done;
        }
        if !born {
            return;
        }
        // Mind Flay attempt cooldown (fork `>`, cpp 784).
        let mf_timer = self
            .eye_tentacle_state_mut(guid)
            .map_or(0, |s| s.next_mf_attempt_ms);
        if mf_timer > diff_ms {
            if let Some(s) = self.eye_tentacle_state_mut(guid) {
                s.next_mf_attempt_ms -= diff_ms;
            }
        } else if let Some(s) = self.eye_tentacle_state_mut(guid) {
            s.next_mf_attempt_ms = 0;
        }
        // NEEDS-MAP-HELPER: channel/cast-end gates (`GetCurrentSpell` +
        // `CANNOT_CAST_SPELL_MASK`, cpp 794, 801); cast attempt itself follows.
        if self.bot_casting_spell(guid).is_none() {
            let ready = self
                .eye_tentacle_state_mut(guid)
                .is_some_and(|s| s.next_mf_attempt_ms == 0);
            let mut did_cast = false;
            if ready {
                // `SelectRandomAliveNotStomach` (cpp 805): stomach exclusion
                // unmodeled, random hostile used.
                if let Some(target) = self.select_random_hostile(guid) {
                    if self.do_cast_spell_if_can(
                        guid,
                        CTHUN_SPELL_MIND_FLAY,
                        CastTarget::Unit(target),
                    ) {
                        // Fork `SetFacingToObject` + `SetTargetGuid` (cpp 805-811).
                        self.set_facing_to_object(guid, target);
                        self.bot_set_target(guid, target);
                        if let Some(s) = self.eye_tentacle_state_mut(guid) {
                            s.next_mf_attempt_ms = CTHUN_MIND_FLAY_RESIST_CD_MS;
                        }
                        did_cast = true;
                    }
                }
            }
            if !did_cast {
                // `UpdateMelee(false)` (cpp 820): melee-range retarget below.
                self.cthun_update_melee(guid, false);
            }
        } else {
            // NEEDS-MAP-HELPER: interrupt the channel when the MF target is
            // ported to the stomach (cpp 826-832).
        }
    }

    /// Shared `UpdateMelee` (cpp 360-374): melee-range hostile retarget.
    /// Returns true when a target is held.
    fn cthun_update_melee(&mut self, guid: ObjectGuid, reset_orientation: bool) -> bool {
        // NEEDS-MAP-HELPER: `SelectHostileTargetMelee` taunt-aura head
        // (cpp 398-415; no aura-by-type query on Map) + `DoStopAttack`
        // + `SetOrientation` restore (cpp 364-366); threatlist
        // fallback (cpp 417-431) below is ported.
        let Some(victim) = self.unit_victim(guid) else {
            if reset_orientation {
                // Fork `SetOrientation(defaultOrientation)`
                // (boss_cthun.cpp:305-314,366): the spawn O, i.e.
                // the spawn-home O.
                let o = self.creatures.get(&guid).map_or(0.0, |c| c.home_position.o);
                self.set_orientation(guid, o);
            }
            return false;
        };
        if !self.can_reach_melee(guid, victim) {
            // Threatlist fallback (cpp 417-431): random melee-range
            // pick; reset the old victim's threat if it left melee;
            // refresh via the hostile target; face + `AttackStart`
            // unless CC'd.
            if self.select_attacking_target(guid, 0, 0, 0x040).is_some() {
                if !self.can_reach_melee(victim, guid) {
                    self.modify_threat_percent_of(guid, victim, -100);
                }
                if let Some(target) = self.get_hostile_target(guid) {
                    // NEEDS-MAP-HELPER: fear/confuse-aura half of the
                    // CC gate (cpp 434-438); unit-state half below.
                    let cc = self.unit_base(guid).is_some_and(|u| {
                        u.has_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED)
                            || u.has_unit_state(mangos_entities::unit::UNIT_STATE_FEIGN_DEATH)
                            || u.has_unit_state(mangos_entities::unit::UNIT_STATE_CONFUSED)
                            || u.has_unit_state(mangos_entities::unit::UNIT_STATE_FLEEING)
                    });
                    if !cc {
                        self.set_facing_to_object(guid, target);
                        self.attack_start(guid, target);
                    }
                    return true;
                }
            }
            return false;
        }
        true
    }

    /// `claw_tentacleAI::Reset`.
    pub(super) fn claw_tentacle_reset(&mut self, guid: ObjectGuid) {
        self.cthun_tentacle_base_reset(guid);
        // NEEDS-MAP-HELPER: `AttackStop(true)` (cpp 490) + `SetFullHealth`
        // (cpp 607).
        if let Some(s) = self.claw_tentacle_state_mut(guid) {
            s.claw.portal.ground_rupture_done = false;
            s.claw.portal.birth_timer_ms = CTHUN_TENTACLE_BIRTH_MS;
            s.claw.hamstring_timer_ms = CTHUN_HAMSTRING_INITIAL_CD_MS;
            s.claw.evade_timer_ms = CTHUN_CLAW_EVADE_PORT_CD_MS;
            s.claw.teleport_buried_timer_ms = 0;
            s.claw.claw_state = CTHUN_CLAW_STATE_NORMAL;
            s.claw.feign_death_timer_ms = 0;
        }
    }

    /// Shared `UpdateClawTentacle` state machine (cpp 613-636); returns true
    /// while in NORMAL state.
    #[allow(clippy::too_many_lines)]
    #[allow(clippy::too_many_arguments)]
    fn claw_tentacle_tick(
        &mut self,
        guid: ObjectGuid,
        birth_ms: u32,
        rupture_done: bool,
        rupture_spell: u32,
        evade_ms: u32,
        hamstring_ms: u32,
        buried_ms: u32,
        feign_ms: u32,
        state: u8,
        diff_ms: u32,
    ) -> (u32, bool, u32, u32, u32, u32, u8, bool) {
        let (birth, done, born) =
            self.cthun_portal_tick(guid, birth_ms, rupture_done, rupture_spell, diff_ms);
        if !born {
            return (
                birth,
                done,
                evade_ms,
                hamstring_ms,
                buried_ms,
                feign_ms,
                state,
                false,
            );
        }
        match state {
            CTHUN_CLAW_STATE_NORMAL => {
                // `UpdateMelee(false)` decides evade-vs-hamstring (cpp 641-659).
                if self.cthun_update_melee(guid, false) {
                    // Hamstring on the victim (`retryOnFail`, cpp 644).
                    if hamstring_ms < diff_ms {
                        if let Some(victim) = self.unit_victim(guid) {
                            if self.do_cast_spell_if_can(
                                guid,
                                CTHUN_SPELL_HAMSTRING,
                                CastTarget::Unit(victim),
                            ) {
                                return (
                                    birth,
                                    done,
                                    CTHUN_CLAW_EVADE_PORT_CD_MS,
                                    CTHUN_HAMSTRING_RESET_CD_MS,
                                    buried_ms,
                                    feign_ms,
                                    state,
                                    true,
                                );
                            }
                        }
                        return (
                            birth,
                            done,
                            evade_ms,
                            hamstring_ms,
                            buried_ms,
                            feign_ms,
                            state,
                            true,
                        );
                    }
                    (
                        birth,
                        done,
                        CTHUN_CLAW_EVADE_PORT_CD_MS,
                        hamstring_ms - diff_ms,
                        buried_ms,
                        feign_ms,
                        state,
                        true,
                    )
                } else if evade_ms < diff_ms {
                    self.aq_triggered_cast(guid, CTHUN_SPELL_SUBMERGE_VISUAL, CastTarget::SelfCast);
                    (
                        birth,
                        done,
                        evade_ms,
                        hamstring_ms,
                        buried_ms,
                        1000,
                        CTHUN_CLAW_STATE_FEIGN,
                        false,
                    )
                } else {
                    (
                        birth,
                        done,
                        evade_ms - diff_ms,
                        hamstring_ms,
                        buried_ms,
                        feign_ms,
                        state,
                        false,
                    )
                }
            }
            CTHUN_CLAW_STATE_FEIGN => {
                // `updateFeign` (cpp 683-695).
                if feign_ms < diff_ms {
                    // `setVisibility(false)` (cpp 689): self OFF;
                    // the portal twin has no Rust guid (recorded),
                    // and the buried-expiry ON (cpp 708) has no
                    // Rust tick arm.
                    self.set_visibility(guid, UnitVisibility::Off);
                    return (
                        birth,
                        done,
                        evade_ms,
                        hamstring_ms,
                        CTHUN_TELEPORT_BURIED_MS,
                        feign_ms,
                        CTHUN_CLAW_STATE_BURIED,
                        false,
                    );
                }
                (
                    birth,
                    done,
                    evade_ms,
                    hamstring_ms,
                    buried_ms,
                    feign_ms - diff_ms,
                    state,
                    false,
                )
            }
            _ => {
                // `updateBurried`: teleport onto a new random target (cpp 697-717).
                if buried_ms < diff_ms {
                    // `SelectRandomAliveNotStomach` + `GetRandomPoint(0.5)` +
                    // `NearTeleportTo` (cpp 721-727): NEEDS-MAP-HELPER for the
                    // random-point teleport; state restore itself:
                    // NEEDS-MAP-HELPER: visibility restores (cpp 708-709).
                    self.remove_auras_due_to_spell(guid, CTHUN_SPELL_SUBMERGE_VISUAL);
                    self.remove_auras_due_to_spell(guid, CTHUN_SPELL_SUBMERGE_EFFECT);
                    self.do_reset_threat(guid);
                    return (
                        CTHUN_TENTACLE_BIRTH_MS,
                        false,
                        CTHUN_CLAW_EVADE_PORT_CD_MS,
                        CTHUN_HAMSTRING_INITIAL_CD_MS,
                        0,
                        0,
                        CTHUN_CLAW_STATE_NORMAL,
                        true,
                    );
                }
                (
                    birth,
                    done,
                    evade_ms,
                    hamstring_ms,
                    buried_ms - diff_ms,
                    feign_ms,
                    state,
                    false,
                )
            }
        }
    }

    /// `claw_tentacleAI::UpdateAI` (cpp 843).
    pub(super) fn claw_tentacle_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let f = self.ai.get(&guid).and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::ClawTentacle(s)) => Some((
                s.claw.portal.birth_timer_ms,
                s.claw.portal.ground_rupture_done,
                s.claw.evade_timer_ms,
                s.claw.hamstring_timer_ms,
                s.claw.teleport_buried_timer_ms,
                s.claw.feign_death_timer_ms,
                s.claw.claw_state,
            )),
            _ => None,
        });
        if let Some((birth, done, evade, ham, buried, feign, state)) = f {
            let (birth, done, evade, ham, buried, feign, state, _) = self.claw_tentacle_tick(
                guid,
                birth,
                done,
                CTHUN_SPELL_GROUND_RUPTURE_PHYSICAL,
                evade,
                ham,
                buried,
                feign,
                state,
                diff_ms,
            );
            if let Some(s) = self.claw_tentacle_state_mut(guid) {
                s.claw.portal.birth_timer_ms = birth;
                s.claw.portal.ground_rupture_done = done;
                s.claw.evade_timer_ms = evade;
                s.claw.hamstring_timer_ms = ham;
                s.claw.teleport_buried_timer_ms = buried;
                s.claw.feign_death_timer_ms = feign;
                s.claw.claw_state = state;
            }
        }
    }

    /// `giant_claw_tentacleAI::Reset` (cpp 853-858).
    pub(super) fn giant_claw_tentacle_reset(&mut self, guid: ObjectGuid) {
        self.cthun_tentacle_base_reset(guid);
        // NEEDS-MAP-HELPER: `AttackStop(true)` + `SetFullHealth` (shared claw
        // reset remainder, cpp 605-607).
        let tremor = self.rng.urand(6000, 12_000);
        let thrash = self.rng.urand(6000, 12_000);
        if let Some(s) = self.giant_claw_state_mut(guid) {
            s.claw.portal.ground_rupture_done = false;
            s.claw.portal.birth_timer_ms = CTHUN_TENTACLE_BIRTH_MS;
            s.claw.hamstring_timer_ms = CTHUN_HAMSTRING_INITIAL_CD_MS;
            s.claw.evade_timer_ms = CTHUN_CLAW_EVADE_PORT_CD_MS;
            s.claw.teleport_buried_timer_ms = 0;
            s.claw.claw_state = CTHUN_CLAW_STATE_NORMAL;
            s.claw.feign_death_timer_ms = 0;
            s.ground_tremor_timer_ms = tremor;
            s.thrash_timer_ms = thrash;
        }
    }

    /// `giant_claw_tentacleAI::UpdateAI` (cpp 860-867).
    pub(super) fn giant_claw_tentacle_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let f = self.ai.get(&guid).and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::GiantClawTentacle(s)) => Some((
                s.claw.portal.birth_timer_ms,
                s.claw.portal.ground_rupture_done,
                s.claw.evade_timer_ms,
                s.claw.hamstring_timer_ms,
                s.claw.teleport_buried_timer_ms,
                s.claw.feign_death_timer_ms,
                s.claw.claw_state,
            )),
            _ => None,
        });
        if let Some((birth, done, evade, ham, buried, feign, state)) = f {
            let (birth, done, evade, ham, buried, feign, state, normal) = self.claw_tentacle_tick(
                guid,
                birth,
                done,
                CTHUN_SPELL_GROUND_RUPTURE_NATURE,
                evade,
                ham,
                buried,
                feign,
                state,
                diff_ms,
            );
            if let Some(s) = self.giant_claw_state_mut(guid) {
                s.claw.portal.birth_timer_ms = birth;
                s.claw.portal.ground_rupture_done = done;
                s.claw.evade_timer_ms = evade;
                s.claw.hamstring_timer_ms = ham;
                s.claw.teleport_buried_timer_ms = buried;
                s.claw.feign_death_timer_ms = feign;
                s.claw.claw_state = state;
            }
            if !normal {
                return;
            }
        }
        // Ground Tremor + Thrash (`retryOnFail` spell timers, cpp 851/865-866).
        let tremor = self
            .giant_claw_state_mut(guid)
            .map_or(0, |s| s.ground_tremor_timer_ms);
        if tremor < diff_ms {
            if let Some(victim) = self.unit_victim(guid) {
                if self.aq_triggered_cast(guid, CTHUN_SPELL_GROUND_TREMOR, CastTarget::Unit(victim))
                {
                    let next = self.rng.urand(6000, 12_000);
                    if let Some(s) = self.giant_claw_state_mut(guid) {
                        s.ground_tremor_timer_ms = next;
                    }
                }
            }
        } else if let Some(s) = self.giant_claw_state_mut(guid) {
            s.ground_tremor_timer_ms -= diff_ms;
        }
        let thrash = self
            .giant_claw_state_mut(guid)
            .map_or(0, |s| s.thrash_timer_ms);
        if thrash < diff_ms {
            if let Some(victim) = self.unit_victim(guid) {
                if self.do_cast_spell_if_can(guid, CTHUN_SPELL_THRASH, CastTarget::Unit(victim)) {
                    let next = self.rng.urand(6000, 12_000);
                    if let Some(s) = self.giant_claw_state_mut(guid) {
                        s.thrash_timer_ms = next;
                    }
                }
            }
        } else if let Some(s) = self.giant_claw_state_mut(guid) {
            s.thrash_timer_ms -= diff_ms;
        }
    }

    /// `giant_eye_tentacleAI::Reset` (cpp 876-881).
    pub(super) fn giant_eye_tentacle_reset(&mut self, guid: ObjectGuid) {
        self.cthun_tentacle_base_reset(guid);
        if let Some(s) = self.giant_eye_state_mut(guid) {
            s.portal.ground_rupture_done = false;
            s.portal.birth_timer_ms = CTHUN_TENTACLE_BIRTH_MS;
            s.beam_timer_ms = 0;
            s.is_casting = false;
        }
    }

    /// `giant_eye_tentacleAI::UpdateAI` (cpp 883-935).
    pub(super) fn giant_eye_tentacle_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let casting = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::GiantEyeTentacle(s)) if s.is_casting),
        );
        if !casting {
            let (birth, done) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::GiantEyeTentacle(s)) => {
                        Some((s.portal.birth_timer_ms, s.portal.ground_rupture_done))
                    }
                    _ => None,
                })
                .unwrap_or((0, true));
            let (birth, done, born) = self.cthun_portal_tick(
                guid,
                birth,
                done,
                CTHUN_SPELL_GROUND_RUPTURE_NATURE,
                diff_ms,
            );
            if let Some(s) = self.giant_eye_state_mut(guid) {
                s.portal.birth_timer_ms = birth;
                s.portal.ground_rupture_done = done;
            }
            if !born {
                return;
            }
        }
        // NEEDS-MAP-HELPER: `GetCurrentSpell(CURRENT_GENERIC_SPELL)` cast-end
        // detect (cpp 891); `bot_casting_spell` approximation:
        if self.bot_casting_spell(guid).is_none() {
            if let Some(s) = self.giant_eye_state_mut(guid) {
                s.is_casting = false;
            }
        }
        let timer = self
            .giant_eye_state_mut(guid)
            .map_or(0, |s| s.beam_timer_ms);
        if timer < diff_ms {
            // NEEDS-MAP-HELPER: `CANNOT_CAST_SPELL_MASK` flag check (cpp 901).
            // `SelectRandomAliveNotStomach`: stomach exclusion unmodeled.
            if let Some(target) = self.select_random_hostile(guid) {
                if self.do_cast_spell_if_can(
                    guid,
                    CTHUN_SPELL_GREEN_EYE_BEAM,
                    CastTarget::Unit(target),
                ) {
                    if let Some(s) = self.giant_eye_state_mut(guid) {
                        s.is_casting = true;
                        s.beam_timer_ms = CTHUN_GIANT_EYE_BEAM_CD_MS;
                    }
                }
            }
        } else if let Some(s) = self.giant_eye_state_mut(guid) {
            s.beam_timer_ms -= diff_ms;
        }
        let casting = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::GiantEyeTentacle(s)) if s.is_casting),
        );
        if !casting {
            self.cthun_update_melee(guid, false);
        }
    }

    /// `flesh_tentacleAI::Reset` (cpp 944).
    pub(super) fn flesh_tentacle_reset(&mut self, guid: ObjectGuid) {
        self.cthun_tentacle_base_reset(guid);
    }

    /// `flesh_tentacleAI::UpdateAI` (cpp 946).
    pub(super) fn flesh_tentacle_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        self.cthun_update_melee(guid, true);
    }

    fn eye_of_cthun_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EyeOfCthunAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::EyeOfCthun(s)) => Some(s),
            _ => None,
        })
    }

    /// `eye_of_cthunAI::Reset` (cpp 1023-1044).
    pub(super) fn eye_of_cthun_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.eye_of_cthun_state_mut(guid) {
            s.phase = CTHUN_EYE_PHASE_GREEN_BEAM;
            s.eye_beam_cooldown_ms = CTHUN_P1_GREEN_BEAM_CD_MS;
            s.green_beam_phase_timer_ms = CTHUN_GREEN_BEAM_PHASE_MS;
            s.already_pulled = false;
        }
        // Fork eye reset (boss_cthun.cpp:1035-1038): unflag plus
        // orientation restore. Glare-aura cleanup stays: no
        // aura-by-effect remover on `Map` (`RemoveGlarePhaseSpells`
        // is effect-targeted, `remove_all_auras` would over-clear).
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            CTHUN_UNIT_FLAG_SPAWNING,
        );
        self.set_orientation(guid, 3.44);
    }

    /// `eye_of_cthunAI::Pull` (cpp 999-1008; called from the body `AttackStart`).
    fn eye_of_cthun_pull(&mut self, guid: ObjectGuid, puller: ObjectGuid) {
        // NEEDS-MAP-HELPER: `SetFactionTemporary(14)` (cpp 1002).
        if let Some(s) = self.eye_of_cthun_state_mut(guid) {
            s.already_pulled = true;
        }
        self.eye_of_cthun_cast_green_beam(guid, puller);
    }

    /// `eye_of_cthunAI::Aggro` (cpp 1010-1021): delegate to the body.
    pub(super) fn eye_of_cthun_aggro(&mut self, guid: ObjectGuid, puller: ObjectGuid) {
        if !self.ai_in_combat(guid) {
            if let Some(body) = self.find_creature_by_entry(AQ40_NPC_CTHUN) {
                self.attack_start(body, puller);
            }
        }
    }

    /// `eye_of_cthunAI::AttackStart` override (cpp 1152-1155): no-op.
    #[allow(clippy::unused_self)]
    pub(super) fn eye_of_cthun_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    /// `eye_of_cthunAI::CastGreenBeam` (cpp 1191-1201).
    fn eye_of_cthun_cast_green_beam(&mut self, guid: ObjectGuid, target: ObjectGuid) -> bool {
        if self.do_cast_spell_if_can(guid, CTHUN_SPELL_GREEN_EYE_BEAM, CastTarget::Unit(target)) {
            // Fork `SetTargetGuid` (cpp 1195).
            self.bot_set_target(guid, target);
            if let Some(s) = self.eye_of_cthun_state_mut(guid) {
                s.eye_beam_cooldown_ms = CTHUN_P1_GREEN_BEAM_CD_MS;
            }
            return true;
        }
        false
    }

    /// `eye_of_cthunAI::UpdateGreenBeamPhase` (cpp 1118-1150;
    /// `USE_POSTFIX_PRENERF_PULL_LOGIC` defined).
    fn eye_of_cthun_update_green_beam(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // NEEDS-MAP-HELPER: `RemoveAurasDueToSpell(FREEZE_ANIMATION)` when the
        // freeze aura is present (cpp 1120-1121); removal itself:
        self.remove_auras_due_to_spell(guid, CTHUN_SPELL_FREEZE_ANIMATION);
        let due = {
            let Some(s) = self.eye_of_cthun_state_mut(guid) else {
                return;
            };
            if s.eye_beam_cooldown_ms < diff_ms {
                true
            } else {
                s.eye_beam_cooldown_ms -= diff_ms;
                false
            }
        };
        if due {
            // `SelectRandomAliveNotStomach`: stomach exclusion unmodeled.
            if let Some(target) = self.select_random_hostile(guid) {
                self.eye_of_cthun_cast_green_beam(guid, target);
            }
        }
    }

    /// `eye_of_cthunAI::EnterDarkGlarePhase` (cpp 1157-1177).
    fn eye_of_cthun_enter_dark_glare(&mut self, guid: ObjectGuid) -> bool {
        // `InterruptNonMeleeSpells(false)` (cpp 1159).
        self.interrupt_non_melee_spells(guid, false, 0);
        // `SelectAttackingTarget(RANDOM, 0)` (cpp 1161).
        let Some(target) = self.select_random_hostile(guid) else {
            return false;
        };
        // `DoStopAttack` (cpp 1164); face + clear per fork (cpp 1165-1172).
        self.attack_stop(guid);
        self.set_facing_to_object(guid, target);
        if self.do_cast_spell_if_can(guid, CTHUN_SPELL_ROTATE_TRIGGER, CastTarget::SelfCast) {
            self.aq_triggered_cast(guid, CTHUN_SPELL_FREEZE_ANIMATION, CastTarget::SelfCast);
            // Fork `SetTargetGuid(ObjectGuid())` (cpp 1172).
            self.bot_set_target(guid, ObjectGuid::EMPTY);
            return true;
        }
        false
    }

    /// `eye_of_cthunAI::RemoveGlarePhaseSpells` (cpp 1179-1189).
    fn eye_of_cthun_remove_glare_spells(&mut self, guid: ObjectGuid) {
        // Fork removes whichever rotate aura is present (cpp 1181-1188).
        self.remove_auras_due_to_spell(guid, CTHUN_SPELL_ROTATE_NEGATIVE_360);
        self.remove_auras_due_to_spell(guid, CTHUN_SPELL_ROTATE_POSITIVE_360);
    }

    /// `eye_of_cthunAI::UpdateAI` (cpp 1046-1116).
    pub(super) fn eye_of_cthun_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let pulled = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::EyeOfCthun(s)) if s.already_pulled),
        );
        if !pulled {
            // Fork `SetTargetGuid(0)` (cpp 1053).
            self.bot_set_target(guid, ObjectGuid::EMPTY);
            return;
        }
        let phase = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::EyeOfCthun(s)) => Some(s.phase),
                _ => None,
            })
            .unwrap_or(CTHUN_EYE_PHASE_GREEN_BEAM);
        match phase {
            CTHUN_EYE_PHASE_GREEN_BEAM => {
                let timer = self
                    .eye_of_cthun_state_mut(guid)
                    .map_or(0, |s| s.green_beam_phase_timer_ms);
                if timer < diff_ms {
                    if self.eye_of_cthun_enter_dark_glare(guid) {
                        if let Some(s) = self.eye_of_cthun_state_mut(guid) {
                            s.dark_glare_cast_timer_ms = CTHUN_ROTATE_TRIGGER_CAST_MS;
                            s.phase = CTHUN_EYE_PHASE_DARK_GLARE_CAST;
                        }
                    }
                } else {
                    if let Some(s) = self.eye_of_cthun_state_mut(guid) {
                        s.green_beam_phase_timer_ms -= diff_ms;
                    }
                    self.eye_of_cthun_update_green_beam(guid, diff_ms);
                }
            }
            CTHUN_EYE_PHASE_DARK_GLARE_CAST => {
                let timer = self
                    .eye_of_cthun_state_mut(guid)
                    .map_or(0, |s| s.dark_glare_cast_timer_ms);
                if timer < diff_ms {
                    if let Some(s) = self.eye_of_cthun_state_mut(guid) {
                        s.phase = CTHUN_EYE_PHASE_DARK_GLARE;
                        s.dark_glare_timer_ms = CTHUN_DARK_GLARE_PHASE_MS;
                    }
                } else if let Some(s) = self.eye_of_cthun_state_mut(guid) {
                    s.dark_glare_cast_timer_ms -= diff_ms;
                }
            }
            CTHUN_EYE_PHASE_DARK_GLARE => {
                let timer = self
                    .eye_of_cthun_state_mut(guid)
                    .map_or(0, |s| s.dark_glare_timer_ms);
                if timer < diff_ms {
                    self.eye_of_cthun_remove_glare_spells(guid);
                    if let Some(s) = self.eye_of_cthun_state_mut(guid) {
                        s.phase = CTHUN_EYE_PHASE_DARK_GLARE_COOLING;
                        s.dark_glare_cooling_timer_ms = CTHUN_DARK_GLARE_COOLING_MS;
                    }
                } else if let Some(s) = self.eye_of_cthun_state_mut(guid) {
                    s.dark_glare_timer_ms -= diff_ms;
                }
            }
            _ => {
                let timer = self
                    .eye_of_cthun_state_mut(guid)
                    .map_or(0, |s| s.dark_glare_cooling_timer_ms);
                if timer < diff_ms {
                    if let Some(s) = self.eye_of_cthun_state_mut(guid) {
                        s.phase = CTHUN_EYE_PHASE_GREEN_BEAM;
                        s.green_beam_phase_timer_ms = CTHUN_GREEN_BEAM_PHASE_MS;
                        s.eye_beam_cooldown_ms = 0;
                    }
                } else if let Some(s) = self.eye_of_cthun_state_mut(guid) {
                    s.dark_glare_cooling_timer_ms -= diff_ms;
                }
            }
        }
    }

    fn cthun_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CthunAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Cthun(s)) => Some(s),
            _ => None,
        })
    }

    /// `cthunAI::AttackStart` override (cpp 1264-1293;
    /// `USE_POSTFIX_PRENERF_PULL_LOGIC` defined). Presence replaces the drive
    /// chase sync.
    pub(super) fn cthun_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if self.ai_in_combat(guid) {
            self.attack_start(guid, victim);
        } else {
            let eye = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Cthun(s)) => Some(s.eye_guid),
                    _ => None,
                })
                .unwrap_or(ObjectGuid::EMPTY);
            if eye.is_empty() {
                return;
            }
            self.eye_of_cthun_pull(eye, victim);
            self.attack_start(guid, victim);
            self.enter_combat(guid, victim);
            self.enter_combat(eye, victim);
            self.aq40_set_data(AQ40_TYPE_CTHUN, IN_PROGRESS);
        }
    }

    /// `cthunAI::DespawnAllTentacles` (cpp 1295-1310).
    fn cthun_despawn_all_tentacles(&mut self, guid: ObjectGuid) {
        let me = self.unit_position(guid).unwrap_or_default();
        let mut dead: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            let wanted = matches!(
                c.info.entry,
                CTHUN_MOB_EYE_TENTACLE
                    | CTHUN_MOB_CLAW_TENTACLE
                    | CTHUN_MOB_GIANT_CLAW_TENTACLE
                    | CTHUN_MOB_GIANT_EYE_TENTACLE
                    | CTHUN_MOB_FLESH_TENTACLE
                    | CTHUN_MOB_SMALL_PORTAL
                    | CTHUN_MOB_GIANT_PORTAL
            );
            if !wanted {
                continue;
            }
            let ok = match self.unit_position(*g) {
                Some(p) => {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    dx * dx + dy * dy <= 350.0 * 350.0
                }
                None => false,
            };
            if ok {
                dead.push(*g);
            }
        }
        // NEEDS-MAP-HELPER: per-tentacle `DespawnPortal` (cpp 1301-1304)
        // needs the tentacle→portal child links (no helper; the
        // `portalGuid` gap noted at the rupture consts). The sweep itself
        // already covers every portal entry, so only the child-first
        // ordering stays open.
        for g in dead {
            self.despawn_creature_now(g, 0);
        }
    }

    /// `cthunAI::JustReachedHome`.
    pub(super) fn cthun_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_CTHUN, AQ40_FAIL);
    }

    /// `cthunAI::Reset` (cpp 1318-1363).
    pub(super) fn cthun_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.cthun_state_mut(guid) {
            s.delayed_combat_timer_ms = CTHUN_DELAYED_COMBAT_MS;
            s.in_combat_with_zone = false;
            s.in_progress = false;
            s.phase = CTHUN_PHASE_EYE_NORMAL;
            s.emerge_timer_ms = CTHUN_EMERGE_ANIM_MS;
            s.claw_tentacle_timer_p1_ms = CTHUN_P1_CLAW_RESPAWN_MS;
            s.eye_tentacle_timer_p1_ms = CTHUN_P1_EYE_RESPAWN_MS;
            s.weakness_timer_ms = 0;
            s.stomach_target = ObjectGuid::EMPTY;
            s.stomach_port_timer_ms = 0;
            s.next_stomach_grab_timer_ms = CTHUN_P2_FIRST_STOMACH_GRAB_MS;
            s.giant_claw_timer_ms = CTHUN_P2_FIRST_GIANT_CLAW_MS;
            s.eye_tentacle_timer_ms = CTHUN_P2_FIRST_EYE_MS;
            s.giant_eye_timer_ms = CTHUN_P2_FIRST_GIANT_EYE_MS;
        }
        // Reset visibility dance (cpp 1336-1346): OFF + interrupt,
        // VULNERABLE strip, then ON.
        // NEEDS-MAP-HELPER: TRANSFORM strip (26232, const dropped),
        // `DeMorph`, flag writes, `SetHealth(max)` (cpp 1342-1359).
        // The ctor `DoSpawnCreature` (`MOB_CTHUN_PORTAL`, cpp 1256-1260)
        // has no summon-in-ctor helper and is NOT repeated here
        // (fork ctor runs once; Reset runs per evade) — see unresolved.
        self.set_visibility(guid, UnitVisibility::Off);
        self.interrupt_non_melee_spells(guid, false, 0);
        self.remove_auras_due_to_spell(guid, CTHUN_SPELL_VULNERABLE);
        self.set_visibility(guid, UnitVisibility::On);
        // Fork skips the eye check while a wipe respawn is pending (cpp 1353).
        let wipe = self
            .cthun_state_mut(guid)
            .map_or(0, |s| s.wipe_respawn_eye_timer_ms);
        if wipe == 0 {
            self.cthun_check_respawn_eye(guid);
        }
        self.cthun_despawn_all_tentacles(guid);
    }

    /// `cthunAI::CheckRespawnEye` (cpp 1365-1402).
    fn cthun_check_respawn_eye(&mut self, guid: ObjectGuid) {
        let eye = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Cthun(s)) => Some(s.eye_guid),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if !self.unit_is_alive(guid) {
            // Eye `ForcedDespawn` when the body is dead (cpp 1371-1374):
            // never respawns on its own.
            if !eye.is_empty() {
                self.despawn_creature_now(eye, u32::MAX);
            }
            return;
        }
        if !eye.is_empty() && self.creatures.contains_key(&eye) {
            if self.unit_is_alive(eye) {
                self.enter_evade_mode(eye);
            } else {
                // `Respawn()` + eye `Reset` (cpp 1383-1386).
                self.respawn_creature(eye);
                self.creature_script_reset(eye);
            }
        } else {
            // `DoSpawnCreature(NPC_EYE_OF_C_THUN, ...)` with orientation
            // 3.44 (cpp 1393) via the summon approximation below:
            let me = self.unit_position(guid).unwrap_or_default();
            if let Some(created) = self.summon_creature(
                CTHUN_NPC_EYE_OF_CTHUN,
                Position::new(me.x, me.y, me.z, 3.44),
                guid,
                CTHUN_TEMPSUMMON_CORPSE_TIMED,
                CTHUN_EYE_DEAD_TO_BODY_EMERGE_MS,
            ) {
                // Fork spawns `NPC_EYE_OF_C_THUN` (the eye guid is tracked
                // for the phase transitions even though the summon needs a
                // script-bound entry, see unresolved):
                if let Some(s) = self.cthun_state_mut(guid) {
                    s.eye_guid = created;
                }
            }
        }
    }

    /// `cthunAI::SummonedCreatureJustDied` (cpp 1404-1416).
    pub(super) fn cthun_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        let entry = self.creatures.get(&victim).map(|c| c.info.entry);
        if entry == Some(CTHUN_MOB_FLESH_TENTACLE) {
            if let Some(s) = self.cthun_state_mut(guid) {
                s.flesh_tentacles.retain(|g| *g != victim);
            }
        } else if entry == Some(CTHUN_NPC_EYE_OF_CTHUN) {
            // Eye of C'Thun entry.
            if let Some(s) = self.cthun_state_mut(guid) {
                s.phase = CTHUN_PHASE_PRE_TRANSITION;
            }
        }
    }

    /// `cthunAI::JustSummoned` (cpp 1418-1428).
    pub(super) fn cthun_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(CTHUN_MOB_FLESH_TENTACLE) {
            return;
        }
        if let Some(s) = self.cthun_state_mut(guid) {
            s.flesh_tentacles.push(created);
        }
    }

    /// `cthunAI::SummonedCreatureDespawn` (cpp 1521-1542).
    pub(super) fn cthun_summoned_creature_despawn(
        &mut self,
        guid: ObjectGuid,
        despawned: ObjectGuid,
    ) {
        let entry = self.creatures.get(&despawned).map(|c| c.info.entry);
        if entry == Some(CTHUN_NPC_EYE_OF_CTHUN) {
            // Eye of C'Thun entry.
            if let Some(s) = self.cthun_state_mut(guid) {
                s.phase = CTHUN_PHASE_TRANSITION;
            }
            self.cthun_restart_unvulnerable_phase(guid, true);
            // Fork transition (boss_cthun.cpp:1530-1534): unflag plus
            // the double transform cast. Visibility toggles stay: no
            // visibility writer on `Map`.
            let _ = self.object_remove_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                CTHUN_UNIT_FLAG_NOT_SELECTABLE,
            );
            for _ in 0..2 {
                let _ = self.cast_spell(
                    guid,
                    CTHUN_SPELL_TRANSFORM,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
        } else if entry == Some(CTHUN_MOB_FLESH_TENTACLE) {
            if let Some(s) = self.cthun_state_mut(guid) {
                s.flesh_tentacles.retain(|g| *g != despawned);
            }
        }
    }

    /// `cthunAI::JustDied` (cpp 1544-1552).
    pub(super) fn cthun_just_died(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.cthun_state_mut(guid) {
            s.phase = CTHUN_PHASE_DONE;
        }
        self.aq40_set_data(AQ40_TYPE_CTHUN, DONE);
        self.cthun_despawn_all_tentacles(guid);
    }

    /// `cthunAI::ResetartUnvulnerablePhase` (cpp 1554-1568).
    fn cthun_restart_unvulnerable_phase(&mut self, guid: ObjectGuid, spawn_flesh: bool) {
        if let Some(s) = self.cthun_state_mut(guid) {
            s.giant_claw_timer_ms = CTHUN_P2_FIRST_GIANT_CLAW_MS;
            s.eye_tentacle_timer_ms = CTHUN_P2_FIRST_EYE_MS;
            s.giant_eye_timer_ms = CTHUN_P2_FIRST_GIANT_EYE_MS;
            s.stomach_target = ObjectGuid::EMPTY;
            s.stomach_port_timer_ms = 0;
            s.next_stomach_grab_timer_ms = CTHUN_P2_FIRST_STOMACH_GRAB_MS;
            s.weakness_timer_ms = 0;
        }
        if spawn_flesh {
            self.cthun_spawn_flesh_tentacles(guid);
        }
        self.aq_triggered_cast(guid, CTHUN_SPELL_CARAPACE, CastTarget::SelfCast);
    }

    /// `cthunAI::UnitShouldPull` (cpp 1570-1583).
    fn cthun_unit_should_pull(&mut self, guid: ObjectGuid, unit: ObjectGuid) -> bool {
        // NEEDS-MAP-HELPER: `GetDistance3dToCenter` + `IsWithinLOSInMap`
        // (cpp 1572-1576); 2D + height-band approximation:
        match (self.unit_position(guid), self.unit_position(unit)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                let z_dist = (b.z - 100.0).abs();
                z_dist < 10.0 && dx * dx + dy * dy < 95.0 * 95.0
            }
            _ => false,
        }
    }

    /// `cthunAI::AggroRadius` (cpp 1585-1610).
    fn cthun_aggro_radius(&mut self, guid: ObjectGuid) -> bool {
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for p in players {
            if self.unit_is_alive(p) && self.cthun_unit_should_pull(guid, p) {
                self.cthun_attack_start(guid, p);
                return true;
            }
            // Fork pet branch (cpp 1599-1606): the owner's pet pulls too,
            // straight for the owner.
            if let Some(pet) = self.pet_of(p) {
                if self.unit_is_alive(pet) && self.cthun_unit_should_pull(guid, pet) {
                    self.cthun_attack_start(guid, p);
                    return true;
                }
            }
        }
        false
    }

    /// `cthunAI::CheckIfAllDead` (cpp 1612-1623).
    fn cthun_check_if_all_dead(&mut self, guid: ObjectGuid) -> bool {
        // `SelectRandomAliveNotStomach`: stomach exclusion unmodeled.
        if self.select_random_hostile(guid).is_none() {
            // NEEDS-MAP-HELPER: `KillPlayersInStomach` + `OnLeaveCombat`
            // (cpp 1616-1619).
        }
        false
    }

    /// `cthunAI::SpawnTentacleIfReady` (cpp 1806-1833).
    fn cthun_spawn_tentacle_if_ready(
        &mut self,
        guid: ObjectGuid,
        timer_ms: u32,
        reset_ms: u32,
        entry: u32,
        diff_ms: u32,
    ) -> u32 {
        if timer_ms < diff_ms {
            // `SelectRandomAliveNotStomach`: stomach exclusion unmodeled.
            if let Some(target) = self.select_random_hostile(guid) {
                // NEEDS-MAP-HELPER: `GetRandomPoint(0.5)` (cpp 1819);
                // on-target approximation:
                let pos = self.unit_position(target).unwrap_or_default();
                if let Some(created) = self.summon_creature(
                    entry,
                    Position::new(pos.x, pos.y, pos.z, 0.0),
                    guid,
                    CTHUN_TEMPSUMMON_CORPSE_TIMED,
                    1500,
                ) {
                    self.set_in_combat_with_zone(created);
                    self.attack_start(created, target);
                }
                return reset_ms;
            }
        } else {
            return timer_ms - diff_ms;
        }
        timer_ms
    }

    /// `cthunAI::SpawnEyeTentacles` (cpp 1780-1804).
    fn cthun_spawn_eye_tentacles(&mut self, guid: ObjectGuid) {
        for (x, y, z) in [
            (-8_547.27, 1986.94, 100.49),
            (-8_556.048, 2008.145, 100.598),
            (-8_577.246, 2016.94, 100.32),
            (-8_598.457, 2008.178, 100.32),
            (-8_607.27, 1986.988, 100.49),
            (-8_598.525, 1965.769, 100.49),
            (-8_577.341, 1956.94, 100.537),
            (-8_556.115, 1965.668, 100.598),
        ] {
            if let Some(created) = self.summon_creature(
                CTHUN_MOB_EYE_TENTACLE,
                Position::new(x, y, z, 0.0),
                guid,
                CTHUN_TEMPSUMMON_CORPSE_TIMED,
                1500,
            ) {
                self.set_in_combat_with_zone(created);
            }
        }
    }

    /// `cthunAI::UpdateTentaclesP1` (cpp 1625-1639).
    fn cthun_update_tentacles_p1(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let claw = self
            .cthun_state_mut(guid)
            .map_or(0, |s| s.claw_tentacle_timer_p1_ms);
        let claw = self.cthun_spawn_tentacle_if_ready(
            guid,
            claw,
            CTHUN_P1_CLAW_RESPAWN_MS,
            CTHUN_MOB_CLAW_TENTACLE,
            diff_ms,
        );
        if let Some(s) = self.cthun_state_mut(guid) {
            s.claw_tentacle_timer_p1_ms = claw;
        }
        let eye = self
            .cthun_state_mut(guid)
            .map_or(0, |s| s.eye_tentacle_timer_p1_ms);
        if eye < diff_ms {
            self.cthun_spawn_eye_tentacles(guid);
            if let Some(s) = self.cthun_state_mut(guid) {
                s.eye_tentacle_timer_p1_ms = CTHUN_P1_EYE_RESPAWN_MS;
            }
        } else if let Some(s) = self.cthun_state_mut(guid) {
            s.eye_tentacle_timer_p1_ms -= diff_ms;
        }
    }

    /// `cthunAI::UpdateTentaclesP2` (cpp 1764-1778).
    fn cthun_update_tentacles_p2(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let giant_claw = self
            .cthun_state_mut(guid)
            .map_or(0, |s| s.giant_claw_timer_ms);
        let giant_claw = self.cthun_spawn_tentacle_if_ready(
            guid,
            giant_claw,
            CTHUN_GIANT_CLAW_RESPAWN_MS,
            CTHUN_MOB_GIANT_CLAW_TENTACLE,
            diff_ms,
        );
        if let Some(s) = self.cthun_state_mut(guid) {
            s.giant_claw_timer_ms = giant_claw;
        }
        let giant_eye = self
            .cthun_state_mut(guid)
            .map_or(0, |s| s.giant_eye_timer_ms);
        let giant_eye = self.cthun_spawn_tentacle_if_ready(
            guid,
            giant_eye,
            CTHUN_GIANT_EYE_RESPAWN_MS,
            CTHUN_MOB_GIANT_EYE_TENTACLE,
            diff_ms,
        );
        if let Some(s) = self.cthun_state_mut(guid) {
            s.giant_eye_timer_ms = giant_eye;
        }
        let eye = self
            .cthun_state_mut(guid)
            .map_or(0, |s| s.eye_tentacle_timer_ms);
        if eye < diff_ms {
            self.cthun_spawn_eye_tentacles(guid);
            if let Some(s) = self.cthun_state_mut(guid) {
                s.eye_tentacle_timer_ms = CTHUN_P2_EYE_RESPAWN_MS;
            }
        } else if let Some(s) = self.cthun_state_mut(guid) {
            s.eye_tentacle_timer_ms -= diff_ms;
        }
    }

    /// `cthunAI::SpawnFleshTentacles` (cpp 1709-1721).
    fn cthun_spawn_flesh_tentacles(&mut self, guid: ObjectGuid) {
        for (x, y, z, o) in [
            (-8_571.0, 1990.0, -98.0, 1.22),
            (-8_525.0, 1994.0, -98.0, 2.12),
        ] {
            self.summon_creature(
                CTHUN_MOB_FLESH_TENTACLE,
                Position::new(x, y, z, o),
                guid,
                CTHUN_TEMPSUMMON_CORPSE_TIMED,
                1500,
            );
        }
    }

    /// `cthunAI::UpdateStomachGrab` (cpp 1723-1762).
    fn cthun_update_stomach_grab(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let target = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Cthun(s)) => Some(s.stomach_target),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if !target.is_empty() {
            let timer = self
                .cthun_state_mut(guid)
                .map_or(0, |s| s.stomach_port_timer_ms);
            if timer < diff_ms {
                // NEEDS-MAP-HELPER: `DoTeleportPlayer` to the stomach + aura
                // strip + `AddPlayerToStomach` (cpp 1732-1735, instance-owned).
                if let Some(s) = self.cthun_state_mut(guid) {
                    s.stomach_target = ObjectGuid::EMPTY;
                    s.stomach_port_timer_ms = 0;
                }
            } else if let Some(s) = self.cthun_state_mut(guid) {
                s.stomach_port_timer_ms -= diff_ms;
            }
        }
        let grab = self
            .cthun_state_mut(guid)
            .map_or(0, |s| s.next_stomach_grab_timer_ms);
        if grab < diff_ms {
            // `SelectRandomAliveNotStomach`: stomach exclusion unmodeled.
            if let Some(target) = self.select_random_hostile(guid) {
                // Victim `InterruptNonMeleeSpells(false)` (cpp 1751);
                // victim-cast MOUTH_TENTACLE channeled by the body
                // (cpp 1752, NEEDS-MAP-HELPER).
                self.interrupt_non_melee_spells(target, false, 0);
                if let Some(s) = self.cthun_state_mut(guid) {
                    s.stomach_port_timer_ms = CTHUN_STOMACH_GRAB_DURATION_MS;
                    s.stomach_target = target;
                }
            }
            if let Some(s) = self.cthun_state_mut(guid) {
                s.next_stomach_grab_timer_ms = CTHUN_STOMACH_GRAB_CD_MS;
            }
        } else if let Some(s) = self.cthun_state_mut(guid) {
            s.next_stomach_grab_timer_ms -= diff_ms;
        }
    }

    /// `cthunAI::UpdateTransitionPhase` (cpp 1641-1657).
    fn cthun_update_transition_phase(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.cthun_update_tentacles_p2(guid, diff_ms);
        self.cthun_update_stomach_grab(guid, diff_ms);
        let emerge = self.cthun_state_mut(guid).map_or(0, |s| s.emerge_timer_ms);
        if emerge < diff_ms {
            // Fork emerge (boss_cthun.cpp:1648).
            let _ = self.object_remove_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                CTHUN_UNIT_FLAG_SPAWNING,
            );
            self.set_in_combat_with_zone(guid);
            if let Some(s) = self.cthun_state_mut(guid) {
                s.phase = CTHUN_PHASE_INVULNERABLE;
            }
        } else if let Some(s) = self.cthun_state_mut(guid) {
            s.emerge_timer_ms -= diff_ms;
        }
    }

    /// `cthunAI::UpdateInvulnerablePhase` (cpp 1659-1689).
    fn cthun_update_invulnerable_phase(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let empty = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Cthun(s)) if s.flesh_tentacles.is_empty())
        });
        if empty {
            if let Some(s) = self.cthun_state_mut(guid) {
                s.weakness_timer_ms = CTHUN_WEAKNESS_DURATION_MS;
            }
            self.do_script_text(CTHUN_EMOTE_WEAKENED, guid, None, -1);
            // Grabbed-player release (cpp 1668-1674).
            let target = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Cthun(s)) => Some(s.stomach_target),
                    _ => None,
                })
                .unwrap_or(ObjectGuid::EMPTY);
            if !target.is_empty() {
                self.remove_auras_due_to_spell(target, CTHUN_SPELL_MOUTH_TENTACLE);
            }
            self.aq_triggered_cast(guid, CTHUN_SPELL_VULNERABLE, CastTarget::SelfCast);
            self.remove_auras_due_to_spell(guid, CTHUN_SPELL_CARAPACE);
            if let Some(s) = self.cthun_state_mut(guid) {
                s.phase = CTHUN_PHASE_WEAKENED;
            }
        } else {
            self.cthun_update_tentacles_p2(guid, diff_ms);
            self.cthun_update_stomach_grab(guid, diff_ms);
        }
    }

    /// `cthunAI::UpdateWeakenedPhase` (cpp 1691-1707).
    fn cthun_update_weakened_phase(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let weakness = self
            .cthun_state_mut(guid)
            .map_or(0, |s| s.weakness_timer_ms);
        if weakness < diff_ms {
            self.cthun_restart_unvulnerable_phase(guid, true);
            self.remove_auras_due_to_spell(guid, CTHUN_SPELL_VULNERABLE);
            if let Some(s) = self.cthun_state_mut(guid) {
                s.phase = CTHUN_PHASE_INVULNERABLE;
            }
        } else if let Some(s) = self.cthun_state_mut(guid) {
            s.weakness_timer_ms -= diff_ms;
        }
    }

    /// `cthunAI::UpdateAI` (cpp 1430-1519;
    /// `USE_POSTFIX_PRENERF_PULL_LOGIC` defined).
    #[allow(clippy::match_same_arms)]
    pub(super) fn cthun_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.unit_is_alive(guid) {
            return;
        }
        // Wipe eye-respawn delay (fork mixed saturating/plain dec, cpp 1436-1444).
        let wipe = self
            .cthun_state_mut(guid)
            .map_or(0, |s| s.wipe_respawn_eye_timer_ms);
        if wipe != 0 {
            let dec = wipe.saturating_sub(diff_ms);
            if let Some(s) = self.cthun_state_mut(guid) {
                s.wipe_respawn_eye_timer_ms = dec;
            }
            if dec < diff_ms {
                self.cthun_check_respawn_eye(guid);
                if let Some(s) = self.cthun_state_mut(guid) {
                    s.wipe_respawn_eye_timer_ms = 0;
                }
            }
        }
        let in_progress = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Cthun(s)) if s.in_progress),
        );
        if in_progress {
            // NEEDS-MAP-HELPER: `GetPlayerInMap(true, false)` wipe check
            // (cpp 1459).
        } else {
            // NEEDS-MAP-HELPER (S-42B Naxx lane remainder): `wipeRespawnEyeTimer`
            // gate read (cpp 1449); threat-gate logic, not the spawn seam.
            // pull itself:
            if self.cthun_aggro_radius(guid) {
                if let Some(s) = self.cthun_state_mut(guid) {
                    s.in_progress = true;
                }
            } else {
                return;
            }
        }
        // Delayed zone-combat entry (cpp 1468-1483; fork `<`).
        let zoned = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Cthun(s)) if s.in_combat_with_zone),
        );
        if !zoned {
            let timer = self
                .cthun_state_mut(guid)
                .map_or(0, |s| s.delayed_combat_timer_ms);
            if timer < diff_ms {
                if let Some(s) = self.cthun_state_mut(guid) {
                    s.in_combat_with_zone = true;
                }
                self.set_in_combat_with_zone(guid);
                let eye = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Cthun(s)) => Some(s.eye_guid),
                        _ => None,
                    })
                    .unwrap_or(ObjectGuid::EMPTY);
                if !eye.is_empty() {
                    self.set_in_combat_with_zone(eye);
                }
            } else if let Some(s) = self.cthun_state_mut(guid) {
                s.delayed_combat_timer_ms -= diff_ms;
            }
        }
        // Fork `SetTargetGuid(0)` (cpp 1486).
        self.bot_set_target(guid, ObjectGuid::EMPTY);
        let phase = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Cthun(s)) => Some(s.phase),
                _ => None,
            })
            .unwrap_or(CTHUN_PHASE_EYE_NORMAL);
        match phase {
            CTHUN_PHASE_EYE_NORMAL | CTHUN_PHASE_EYE_DARK_GLARE => {
                self.cthun_update_tentacles_p1(guid, diff_ms);
            }
            CTHUN_PHASE_PRE_TRANSITION => {}
            CTHUN_PHASE_TRANSITION => {
                self.cthun_update_transition_phase(guid, diff_ms);
            }
            CTHUN_PHASE_INVULNERABLE => {
                self.cthun_update_invulnerable_phase(guid, diff_ms);
                self.cthun_check_if_all_dead(guid);
            }
            CTHUN_PHASE_WEAKENED => {
                self.cthun_update_weakened_phase(guid, diff_ms);
                self.cthun_check_if_all_dead(guid);
            }
            _ => {}
        }
    }

    fn qiraji_mindslayer_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut QirajiMindslayerAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::QirajiMindslayer(s)) => Some(s),
            _ => None,
        })
    }

    /// `AI_QirajiMindslayer::Reset` (cpp 814-819).
    pub(super) fn qiraji_mindslayer_reset(&mut self, guid: ObjectGuid) {
        let flay = self.rng.urand(12_000, 15_000);
        if let Some(s) = self.qiraji_mindslayer_state_mut(guid) {
            s.insanity_timer_ms = 10_000;
            s.mind_blast_timer_ms = 5000;
            s.mind_flay_timer_ms = flay;
        }
    }

    /// `AI_QirajiMindslayer::JustDied` (cpp 821-850).
    pub(super) fn qiraji_mindslayer_just_died(&mut self, guid: ObjectGuid) {
        // Closest live player, any distance (cpp 827-845).
        let me = self.unit_position(guid).unwrap_or_default();
        let mut best: Option<(ObjectGuid, f32)> = None;
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for p in players {
            if !self.unit_is_alive(p) {
                continue;
            }
            if let Some(pp) = self.unit_position(p) {
                let dx = pp.x - me.x;
                let dy = pp.y - me.y;
                let dz = pp.z - me.z;
                let d = dx * dx + dy * dy + dz * dz;
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((p, d));
                }
            }
        }
        // Fork `CF_TRIGGERED | CF_INTERRUPT_PREVIOUS` (cpp 848): triggered
        // shape, interrupt-previous unmodeled.
        if let Some((closest, _)) = best {
            self.aq_triggered_cast(guid, MINDSLAYER_SPELL_MANABURN, CastTarget::Unit(closest));
        }
    }

    /// `AI_QirajiMindslayer::UpdateAI` (cpp 852-906).
    pub(super) fn qiraji_mindslayer_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Fork skips the hostile-target check while channeling (cpp 854-858).
        if self.bot_casting_spell(guid).is_none() {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
        }
        // Mind Flay (random, spell 26044 + PLAYER + LOS, cpp 862).
        let due = {
            let Some(s) = self.qiraji_mindslayer_state_mut(guid) else {
                return;
            };
            if s.mind_flay_timer_ms < diff_ms {
                true
            } else {
                s.mind_flay_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(target) = self.select_attacking_target_for_spell(
                guid,
                0,
                0,
                Some(MINDSLAYER_SPELL_MIND_FLAY),
                0x002 | 0x001,
            ) {
                if self.do_cast_spell_if_can(
                    guid,
                    MINDSLAYER_SPELL_MIND_FLAY,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(12_000, 15_000);
                    if let Some(s) = self.qiraji_mindslayer_state_mut(guid) {
                        s.mind_flay_timer_ms = next;
                    }
                }
            }
        }
        // Mind Blast (top aggro, spell 26048 + PLAYER + LOS, cpp 877).
        let due = {
            let Some(s) = self.qiraji_mindslayer_state_mut(guid) else {
                return;
            };
            if s.mind_blast_timer_ms < diff_ms {
                true
            } else {
                s.mind_blast_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(target) = self.select_attacking_target_for_spell(
                guid,
                1,
                0,
                Some(MINDSLAYER_SPELL_MIND_BLAST),
                0x002 | 0x001,
            ) {
                if self.do_cast_spell_if_can(
                    guid,
                    MINDSLAYER_SPELL_MIND_BLAST,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(9000, 12_000);
                    if let Some(s) = self.qiraji_mindslayer_state_mut(guid) {
                        s.mind_blast_timer_ms = next;
                    }
                }
            }
        }
        // Insanity (random, spell 26079 + PLAYER + LOS, cpp 892).
        let due = {
            let Some(s) = self.qiraji_mindslayer_state_mut(guid) else {
                return;
            };
            if s.insanity_timer_ms < diff_ms {
                true
            } else {
                s.insanity_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(target) = self.select_attacking_target_for_spell(
                guid,
                0,
                0,
                Some(MINDSLAYER_SPELL_INSANITY),
                0x002 | 0x001,
            ) {
                if self.do_cast_spell_if_can(
                    guid,
                    MINDSLAYER_SPELL_INSANITY,
                    CastTarget::Unit(target),
                ) {
                    if let Some(s) = self.qiraji_mindslayer_state_mut(guid) {
                        s.insanity_timer_ms = 10_000;
                    }
                }
            }
        }
    }
    /// `npc_ouro_scarabAI::UpdateAI` (cpp 560-569).
    pub(super) fn ouro_scarab_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Fork melees without a hostile-target check (cpp 563-564); swings
        // tick globally here.
        let due = {
            let Some(s) = self.ouro_scarab_state_mut(guid) else {
                return;
            };
            if s.despawn_timer_ms < diff_ms {
                true
            } else {
                s.despawn_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.despawn_creature_now(guid, 0);
        }
    }
}
