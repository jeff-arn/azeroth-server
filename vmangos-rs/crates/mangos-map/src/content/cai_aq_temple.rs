//! Temple of Ahn'Qiraj creature scripts (twins move as one unit).
//!
//! Lane `cai_aq_temple`: per-script consts + state (34 `*Ai` structs, incl.
//! shared `BugTrioBase` / `TwinsBase` / `CthunPortalBase` /
//! `ClawTentacleBase`) and the `Map` bodies for the AQ40 creature scripts.
//! Shared content-script dispatch (`CreatureScriptAi` variants, `for_script`
//! arms, `creature_script_*` arms) stays in the parent `content` module and
//! routes here.
//!
//! Covers the AQ40 bosses — Huhuran, Skeram, Fankriss, the bug trio,
//! Sartura, Ouro, Viscidus, the twin emperors and C'Thun with their adds
//! (census below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_aq_temple (consts + state) =====
// cai_aq_temple: Temple of Ahn'Qiraj creature AI.
// Integration landed: `CreatureScriptAi` variants + `for_script` arms +
// local `*_state_mut` accessors + `creature_script_*` dispatcher arms all
// present (parent routes here).
//
// Per script {script_name, variant, state struct, hooks}:
// - boss_huhuran -> Huhuran, HuhuranAi, reset/aggro/just_died/just_reached_home/move_in_line_of_sight/update.
// - boss_skeram -> Skeram, SkeramAi, reset/killed_unit/just_died/aggro/just_reached_home/move_in_line_of_sight/update/just_summoned + cancel_fulfillment/unison_blink/cast_blink helpers.
// - creature_spawn_fankriss -> SpawnFankriss, SpawnFankrissAi, reset/update.
// - creature_vekniss_hatchling -> VeknissHatchling, VeknissHatchlingAi, reset/attacked_by/attack_start/move_in_line_of_sight/update (+ enter_combat NO-DISP, aggro base no-op dropped).
// - boss_fankriss -> Fankriss, FankrissAi, reset/move_in_line_of_sight/aggro/just_reached_home/just_died/just_summoned/summoned_creature_just_died/update + reinitialize_web_timers/get_hatchling_spawn_amount/summon_hatchling/handle_hatchlings/summon_worm helpers.
// - boss_kri -> Kri, KriAi, reset/just_died/update (+ shared bug-trio base: reset/just_reached_home/enter_evade/aggro/move_in_line_of_sight/just_died/corpse_removed(NODISP)/movement_inform + trigger_devour/leash_encounter helpers).
// - boss_yauj -> Yauj, YaujAi, reset/spell_hit/just_died/just_summoned/update (+ trio base).
// - boss_vem -> Vem, VemAi, reset/just_died/spell_hit_target/update (+ trio base).
// - boss_sartura -> Sartura, SarturaAi, reset/move_in_line_of_sight/enter_evade/aggro/killed_unit/just_died/just_reached_home/update + assign_random_threat/leash_encounter helpers.
// - mob_sartura_royal_guard -> SarturaRoyalGuard, SarturaRoyalGuardAi, reset/aggro/update + assign_random_threat/leash_encounter helpers.
// - mob_vekniss_guardian -> VeknissGuardian, VeknissGuardianAi, reset/aggro/move_in_line_of_sight/enter_evade/movement_inform/damage_taken/update + impale_assist helper.
// - boss_ouro -> Ouro, OuroAi, reset/aggro/just_reached_home/just_died/just_summoned/spell_hit_target/update + despawn_creatures/submerge helpers.
// - npc_ouro_spawner -> OuroSpawner, OuroSpawnerAi, reset/move_in_line_of_sight/just_summoned (UpdateAI empty, dropped).
// - npc_dirt_mound -> DirtMound, DirtMoundAi, just_respawned/reset/move_in_line_of_sight/update.
// - npc_ouro_scarab -> OuroScarab, OuroScarabAi, reset/move_in_line_of_sight/update.
// - mob_viscidus_glob -> ViscidusGlob, ViscidusGlobAi, reset(empty)/attack_start(no-op)/move_in_line_of_sight(no-op)/update.
// - mob_viscidus_trigger -> ViscidusTrigger, ViscidusTriggerAi, reset(empty)/attack_start(no-op)/move_in_line_of_sight(no-op)/update.
// - boss_viscidus -> Viscidus, ViscidusAi, reset/move_in_line_of_sight/aggro/just_reached_home/just_died/just_summoned/summoned_creature_just_died/summoned_movement_inform/spell_hit/update + reset_viscidus_state/reset_frozen_phase/hacky_scale_update helpers.
// - mob_twins_bug -> TwinsBug, TwinsBugAi, reset/just_died/update + go_be_bad_bug helper.
// - boss_veklor -> Veklor, VeklorAi, reset/move_in_line_of_sight(shared)/attacked_by(shared)/damage_taken(shared)/aggro(shared)/just_died(shared)/just_reached_home/attack_start/update + shared twins helpers (shared_reset/on_start_teleport/on_end_teleport/handle_bug_spell/check_enrage/get_player_in_p2p_range, veklor: update_teleport_to_my_brother/try_heal_brother/update_blizzard/update_arcane_burst) + healed_by NO-DISP.
// - boss_veknilash -> Veknilash, VeknilashAi, reset/just_reached_home/killed_unit/attack_start(update passthrough)/update(shared+UpdateEmperor) + get_player_in_melee_range helper.
// - mob_eye_tentacle -> EyeTentacle, EyeTentacleAi, reset/attack_start/update.
// - mob_claw_tentacle -> ClawTentacle, ClawTentacleAi, reset/update.
// - mob_giant_claw_tentacle -> GiantClawTentacle, GiantClawTentacleAi, reset/update.
// - mob_giant_eye_tentacle -> GiantEyeTentacle, GiantEyeTentacleAi, reset/update.
// - mob_giant_flesh_tentacle -> FleshTentacle, FleshTentacleAi (unit struct, no
// state accessor — stateless in effect), reset/update.
// - boss_eye_of_cthun -> EyeOfCthun, EyeOfCthunAi, reset/aggro/attack_start(no-op)/update + pull/update_green_beam_phase/enter_dark_glare_phase/remove_glare_phase_spells/cast_green_beam helpers.
// - boss_cthun -> Cthun, CthunAi, reset/attack_start/just_reached_home/just_died/just_summoned/summoned_creature_just_died/summoned_creature_despawn/update + despawn_all_tentacles/check_respawn_eye/restart_unvulnerable_phase/unit_should_pull/aggro_radius/check_if_all_dead/update_tentacles_p1/update_transition_phase/update_invulnerable_phase/update_weakened_phase/spawn_flesh_tentacles/update_stomach_grab/update_tentacles_p2/spawn_eye_tentacles/spawn_tentacle_if_ready helpers.
// - mob_qiraji_mindslayer -> QirajiMindslayer, QirajiMindslayerAi, reset/just_died/update.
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
// for `CF_TRIGGERED` casts.
//
// ---- `boss_huhuran`: ----
const HUHURAN_EMOTE_GENERIC_FRENZY_KILL: i32 = 7797;
const HUHURAN_EMOTE_GENERIC_BERSERK: i32 = 4428;
const HUHURAN_SPELL_ACIDSPIT: u32 = 26_050;
const HUHURAN_SPELL_FRENZY: u32 = 26_051;
const HUHURAN_SPELL_NOXIOUSPOISON: u32 = 26_053;
const HUHURAN_SPELL_BERSERK: u32 = 26_068;
const HUHURAN_SPELL_WYVERNSTING: u32 = 26_180;

/// `HuhuranAi` state (member order).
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

// ---- `boss_skeram`: ----
// `SPELL_TF_CANCEL`: and `FULFILLMENT_RANGE` (90.0): never read by a
// implemented body (see unresolved); dropped.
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

/// `SkeramAi` state (member order; `Creature*` images as guids).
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

// ---- `boss_fankriss`: ----
// `SPELL_SPAWN_ENRAGE`: is shared by the spawn and the hatchling-cap
// note below; defined once here. `aEntangleSpells` (commented out)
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
/// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT`.
const FANKRISS_TEMPSUMMON_TIMED_OOC: u32 = 4;

/// `SpawnFankrissAi` state.
pub(crate) struct SpawnFankrissAi {
    enrage_timer_ms: u32,
}

impl SpawnFankrissAi {
    pub(super) fn new() -> Self {
        Self { enrage_timer_ms: 0 }
    }
}

/// `VeknissHatchlingAi` state (member order).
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

/// `FankrissAi` state: `Worm[3]` flattened (`should/have/enrage/spawn`
/// x3), `entangleTimers[3]` flattened, `entangleSpells` shuffle kept as an
/// order-index triple into the tables below, `vIndex` worm-loc order triple.
#[allow(clippy::struct_excessive_bools)] // member-for-member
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

// ---- `boss_bug_trio`: ----
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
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
// Room-center LOS point (-8590.0, 2138.0, 0.0; `boss_bug_trio.cpp:298`):
// only read by the room-evade LOS check. Recorded deviation (S19b): the
// center-point geometry LOS has no seam; the supported behavior is the 2D
// leash box in `bug_trio_update_leash`.

/// Shared `boss_bug_trioAI` base fields, duplicated into each trio struct.
pub(crate) struct BugTrioBase {
    devour_timer_ms: u32,
    evade_check_timer_ms: u32,
    is_eating: bool,
}

/// `KriAi` state (base + member order).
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

/// `YaujAi` state (base + member order).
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

/// `VemAi` state (base + member order).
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

// ---- `boss_sartura`: ----
// `m_bAttackOff` (set false, never read): dropped (see unresolved).
// `SOUND_CHARGE` (3330, `boss_sartura.cpp:419,484`): only read by the
// `PlayDistanceSound` call in `ImpaleAssist`. Recorded deviation (S19b):
// distance sounds have no seam; the supported behavior is the speed +
// point-move in `vekniss_guardian_impale_assist`.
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
/// `NPC_BATTLEGUARD_SARTURA` (`temple_of_ahnqiraj.h:57`).
const SARTURA_NPC_BATTLEGUARD: u32 = 15_516;
/// `NPC_SARTURA_S_ROYAL_GUARD` (`temple_of_ahnqiraj.h:73`).
const SARTURA_NPC_ROYAL_GUARD: u32 = 15_984;
/// GUID-lows permitted to emote on aggro (`boss_sartura.cpp` guardian aggro
/// gate). Recorded deviation (S19b): spawn GUID-lows have no seam (see
/// `vekniss_guardian_aggro`); the supported behavior is that the 2500 ms
/// emote timer never arms while aggro still fires.
const SARTURA_GUARDIAN_EMOTE_GUIDS: [u32; 8] = [
    87_595, 87_671, 87_610, 87_611, 87_618, 87_627, 87_628, 87_641,
];

/// `SarturaAi` state (member order, minus the attack-off flag).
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

/// `SarturaRoyalGuardAi` state (member order).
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

/// `VeknissGuardianAi` state (member order; the impale timer is
/// always 0 — dead countdown — and the is-alone flag is a `DamageTaken`
/// local, both dropped, see unresolved).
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

// ---- `mob_anubisath_sentinel`: ----
const SENTINEL_SPELL_MENDING_BUFF: u32 = 2147;
const SENTINEL_SPELL_KNOCK_BUFF: u32 = 21_737;
const SENTINEL_SPELL_KNOCK: u32 = 23_382;
const SENTINEL_SPELL_MANAB_BUFF: u32 = 812;
// `SPELL_MANAB`:, `SPELL_THUNDER`:, `SPELL_MSTRIKE`:,
// `SPELL_STORM`:: cast by aura procs, never read by a implemented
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

/// `AnubisathSentinelAi` state. The `nearby` set +
/// gather-others-when-aggro are kept; the alone flag is a `JustDied`
/// local — dropped, see unresolved. Ability-spell id 0 means "no
/// ability yet" (constructor default 0).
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

// ---- `boss_ouro`: ----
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
// `UNIT_FLAG_NOT_SELECTABLE | UNIT_FLAG_SPAWNING` (`/542`);
// read-modify-write through `UNIT_FIELD_FLAGS`:.
const OURO_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const OURO_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;

/// `OuroAi` state (member order; `WorldLocation` start loc dropped,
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

/// `OuroSpawnerAi` state.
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

/// `DirtMoundAi` state (member order).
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

/// `OuroScarabAi` state.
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

// ---- `boss_viscidus`: ----
// `EMOTE_SLOW/FREEZE/FROZEN` (11343/11345/11695) and the slowed/freeze aura
// consts below: only read by the frost-hit counter. Recorded deviation
// (S19b, `boss_viscidus.cpp:363-425`): frost-hit counting needs
// `SpellEntry.School` + the attacker's wand item, neither visible here, so
// the frozen phase is unreachable; the supported behavior is the explode
// branch in `viscidus_spell_hit` (physical path to exploded/globs).
const VISCIDUS_SPELL_POISON_SHOCK: u32 = 25_993;
const VISCIDUS_SPELL_POISONBOLT_VOLLEY: u32 = 25_991;
const VISCIDUS_SPELL_TOXIN: u32 = 26_575;
const VISCIDUS_SPELL_TOXIN_CLOUD: u32 = 25_989;
/// `UNIT_FLAG_NOT_ATTACKABLE_1` for the
/// toxin-cloud arm.
const VISCIDUS_UNIT_FLAG_NOT_ATTACKABLE_1: u32 = 0x0000_0080;
/// `UNIT_FLAG_NOT_SELECTABLE` for the
/// toxin visual arm.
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
// `SPELL_VISCIDUS_TELEPORT`:: visibility-off reposition.
const VISCIDUS_SPELL_TELEPORT: u32 = 25_904;
// `UNIT_FLAG_SPAWNING` ;
// `UNIT_DYNFLAG_DEAD`.
const VISCIDUS_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const VISCIDUS_UNIT_DYNFLAG_DEAD: u32 = 0x20;
const VISCIDUS_SPELL_GLOB_SPEED: u32 = 26_633;
// `SPELL_WAND_SHOOT` (5019, `boss_viscidus.cpp:84,369-385`): only read by
// the frost-hit wand check. Recorded deviation (S19b): no item-proto seam;
// the supported behavior is the explode branch in `viscidus_spell_hit`.
/// Toxin visual for the trigger cast.
const VISCIDUS_SPELL_TOXIN_VISUAL: u32 = 26_601;
const VISCIDUS_NPC_GLOB: u32 = 15_667;
const VISCIDUS_NPC_TRIGGER: u32 = 15_922;
const VISCIDUS_PHASE_NORMAL: u8 = 1;
// `PHASE_FROZEN`:: only set by the NEEDS-gated frost branch ;
// dropped (see unresolved).
const VISCIDUS_PHASE_EXPLODED: u8 = 3;
/// `TEMPSUMMON_TIMED_DESPAWN`.
const VISCIDUS_TEMPSUMMON_TIMED: u32 = 3;
/// Glob summon spells.
const VISCIDUS_GLOB_SUMMON_SPELLS: [u32; 20] = [
    25_865, 25_866, 25_867, 25_868, 25_869, 25_870, 25_871, 25_872, 25_873, 25_874, 25_875, 25_876,
    25_877, 25_878, 25_879, 25_880, 25_881, 25_882, 25_883, 25_884,
];

/// `ViscidusGlobAi` state.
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

/// `ViscidusTriggerAi` state.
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

/// `ViscidusAi` state (member order; `m_uiGrowTimer` u16 widened to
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

// ---- `boss_twinemperors`: ----
// `SPELL_TWIN_TELEPORT_SCRIPT` (799, no script effect, never cast):
// dropped (see unresolved). `TRY_HEAL_FREQUENCY`/`SUCCESS_HEAL_FREQUENCY`
// inlined (0/1500). `Scarabs_Timer` (veknilash, never read): dropped.
const TWINS_SPELL_BERSERK: u32 = 26_662;
const TWINS_SPELL_TWIN_TELEPORT_MSG: u32 = 800;
const TWINS_SPELL_TWIN_TELEPORT_VISUAL: u32 = 26_638;
const TWINS_SPELL_HEAL_BROTHER: u32 = 7393;
const TWINS_SPELL_UPPERCUT: u32 = 26_007;
const TWINS_SPELL_UNBALANCING_STRIKE: u32 = 26_613;
const TWINS_SPELL_MUTATE_BUG: u32 = 802;
// `SPELL_DOUBLE_ATTACK` (18943, `boss_twinemperors.cpp:47,961-962`):
// upkeep cast wired in `veknilash_update_emperor` below.
const TWINS_SPELL_DOUBLE_ATTACK: u32 = 18_943;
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
// `SAY_VEKLOR_KILL_1/2/3` (-1531020..22): never read by a implemented body
// (`KilledUnit` says the Veknilash slay text; death text is
// instance-owned); dropped (see unresolved).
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
// `RESPAWN_BUG_FREQUENCY`:: `respawnBugTimer` is write-only in the
// (`HandleDeadBugs` commented out); dropped (see unresolved).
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
// `VEKLOR_DIST` (20.0, `boss_twinemperors.cpp:123,654-665`): Vek'lor holds
// position inside 20 yd; wired in `veklor_attack_start` below.
const TWINS_VEKLOR_DIST: f32 = 20.0;
/// `shadowboltRange` (45.0, `boss_twinemperors.cpp:611-613`): release
/// distance for the Vek'lor chase hold; wired in `veklor_attack_start`.
/// (`sSpellRangeStore` lookups stay unmodeled — the 45.0 literal is the
/// 1.12 `SPELL_SHADOWBOLT` range the oracle falls back to.)
const TWINS_SHADOWBOLT_RANGE: f32 = 45.0;
/// `UNIT_STAND_STATE_STAND` (0) for the Vek'lor shadowbolt stand arm.
const TWINS_STAND_STATE_STAND: u8 = 0;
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

/// `VeklorAi` state (base + member order; `shadowboltRange` is the
/// `TWINS_SHADOWBOLT_RANGE` const feeding the chase hold in
/// `veklor_attack_start`; `blizzardRange` keeps the 45.0 spell-range
/// literal, see `veklor_update_blizzard`).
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

/// `VeknilashAi` state (base + member order).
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

// ---- `boss_cthun`: ----
// `SPELL_DIGESTIVE_ACID_TELEPORT`/`SPELL_QUAKE` (commented/51),
// `MAX_INITIAL_PULLER_HITS` (commented), `CLAW_TENTACLE_FIRST_MELEE`
// (commented): dropped. `PUNT_CREATURE`: reuses the stomach
// trigger const already in content.rs (`AQ40_PUNT_CREATURE`); `SPELL_QUAKE`
// (26093) reuses `AQ40_SPELL_QUAKE`.
const CTHUN_EMOTE_WEAKENED: i32 = 11_476;
const CTHUN_MOB_EYE_TENTACLE: u32 = 15_726;
const CTHUN_MOB_CLAW_TENTACLE: u32 = 15_725;
const CTHUN_MOB_GIANT_CLAW_TENTACLE: u32 = 15_728;
const CTHUN_MOB_GIANT_EYE_TENTACLE: u32 = 15_334;
const CTHUN_MOB_FLESH_TENTACLE: u32 = 15_802;
// `MOB_CTHUN_PORTAL`:: only read by the ctor `DoSpawnCreature`
// (no summon-in-ctor helper, see `cthun_reset`); dropped (see unresolved).
const CTHUN_NPC_EYE_OF_CTHUN: u32 = 15_589;
/// `UNIT_FLAG_SPAWNING` for the eye/emerge
/// unflags.
const CTHUN_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
/// `SPELL_TRANSFORM` for the transition double
/// cast.
const CTHUN_SPELL_TRANSFORM: u32 = 26_232;
/// `UNIT_FLAG_NOT_SELECTABLE` for the
/// transition unflag.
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
// `SPELL_TRANSFORM` (26232, `boss_cthun.cpp:81,1342-1343,1532-1534`): the
// transition double cast is wired in `cthun_notify_despawned`; the reset
// strip lands in `cthun_reset` below.
const CTHUN_SPELL_VULNERABLE: u32 = 26_235;
const CTHUN_SPELL_MOUTH_TENTACLE: u32 = 26_332;
/// `CANNOT_CAST_SPELL_MASK` (`boss_cthun.cpp:88`): SILENCED | PACIFIED |
/// STUNNED | CONFUSED | FLEEING.
const CTHUN_CANNOT_CAST_SPELL_MASK: u32 =
    0x0000_2000 | 0x0002_0000 | 0x0004_0000 | 0x0040_0000 | 0x0080_0000;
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
/// `TEMPSUMMON_CORPSE_TIMED_DESPAWN`.
const CTHUN_TEMPSUMMON_CORPSE_TIMED: u32 = 6;
// `TEMPSUMMON_CORPSE_DESPAWN` (`boss_cthun.cpp` eye/portal ctor spawns):
// only read by the unmodeled ctor-spawn shape. Recorded deviation (S19b):
// the lane spawns eye/portals with live `TEMPSUMMON` kinds instead; the
// supported behavior is the same summon-then-update flow.

/// Shared `cthunPortalTentacle` fields (birth anim + one-shot ground
/// rupture; `defaultOrientation` + ctor-spawned `portalGuid` have no helper —
/// dropped, see unresolved).
pub(crate) struct CthunPortalBase {
    birth_timer_ms: u32,
    ground_rupture_done: bool,
}

/// `EyeTentacleAi` state.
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

/// `ClawTentacleAi` state.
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

/// `GiantClawTentacleAi` state.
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

/// `GiantEyeTentacleAi` state.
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

/// `FleshTentacleAi` state: holds only the tentacle base
/// (`defaultOrientation`, no helper — dropped), so the implemented state is
/// empty (never STATELESS: the variant still routes hooks).
pub(crate) struct FleshTentacleAi;

impl FleshTentacleAi {
    pub(super) fn new() -> Self {
        Self
    }
}

/// `EyeOfCthunAi` state (`initialPuller`/`eyeBeamCastCount` only feed the
/// disabled non-prenerf pull branch — dropped, see unresolved).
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

/// `CthunAi` state (member order; `puntCreatureGuid` never read —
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

// ---- `mob_qiraji_mindslayer`: ----
const MINDSLAYER_SPELL_INSANITY: u32 = 26_079;
const MINDSLAYER_SPELL_MIND_BLAST: u32 = 26_048;
const MINDSLAYER_SPELL_MIND_FLAY: u32 = 26_044;
const MINDSLAYER_SPELL_MANABURN: u32 = 26_049;

/// `AI_QirajiMindslayer` state (member order).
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
    /// `CF_TRIGGERED` casts (`DoCastSpellIfCan(..., CF_TRIGGERED)`,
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

    /// `huhuran_reset`.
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

    /// `huhuran_aggro`.
    pub(super) fn huhuran_aggro(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_HUHURAN, IN_PROGRESS);
    }

    /// `huhuran_just_reached_home`.
    pub(super) fn huhuran_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_HUHURAN, AQ40_FAIL);
    }

    /// `huhuran_just_died`.
    pub(super) fn huhuran_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_HUHURAN, DONE);
    }

    /// `huhuran_move_in_line_of_sight` (80yd pull + base).
    pub(super) fn huhuran_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // `CanAttack` pull (`boss_huhuran.cpp:63`): hostile +
        // targetable, then the player/out-of-combat/range/
        // feign-death shape. The invisibility arms of
        // `CanAttack` are unmodeled, and the port keeps the
        // player-type gate where the oracle attacks any
        // hostile unit.
        if !self.unit_hostile_to(guid, who) {
            return;
        }
        if !self.unit_targetable_by(who, guid) {
            return;
        }
        self.custom_aggro_pull(guid, who, 80.0, false);
    }

    /// `huhuran_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn huhuran_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Frenzy (`<` + `!HasAura(SPELL_FRENZY)` gate).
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

    /// `skeram_reset`.
    pub(super) fn skeram_reset(&mut self, guid: ObjectGuid) {
        let arcane = self.rng.urand(6000, 8000);
        let fulfill = self.rng.urand(10_000, 15_000);
        let blink = self.rng.urand(15_000, 20_000);
        // `SetVisibility(VISIBILITY_ON)`.
        self.set_visibility(guid, UnitVisibility::On);
        if let Some(s) = self.skeram_state_mut(guid) {
            s.arcane_explosion_timer_ms = arcane;
            s.earth_shock_timer_ms = 2000;
            s.fulfillment_timer_ms = fulfill;
            s.blink_timer_ms = blink;
            s.next_split_percent = 75.0;
            s.image_a = ObjectGuid::EMPTY;
            // Clears `ImageA` twice and never `ImageB` ;
            // kept as a no-op.
            s.controlled_player = ObjectGuid::EMPTY;
            // Recorded deviation (S19b, `boss_skeram.cpp:108`):
            // `SetMeleeZReach(74.0f)` has no seam; melee reach is 2D
            // (`can_reach_melee`), so the Z-reach write is unobservable on
            // this flat arena.
        }
    }

    /// `skeram_cancel_fulfillment`.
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

    /// `skeram_move_in_line_of_sight` (28yd player pull + base).
    pub(super) fn skeram_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 3D 28yd player pull (`boss_skeram.cpp:125`).
        self.custom_aggro_pull(guid, who, 28.0, false);
    }

    /// `skeram_killed_unit`.
    pub(super) fn skeram_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        match self.rng.urand(0, 8) {
            0 => self.do_script_text(SKERAM_SAY_SLAY_1, guid, None, -1),
            1 => self.do_script_text(SKERAM_SAY_SLAY_2, guid, None, -1),
            2 => self.do_script_text(SKERAM_SAY_SLAY_3, guid, None, -1),
            _ => {}
        }
    }

    /// `skeram_just_died`.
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
        // `SetRespawnDelay(7 * DAY)` ; `BindToInstanceOrRaid`
        // stays a remainder (instance binding has no `Map` helper).
        self.set_creature_respawn_delay(guid, 7 * 24 * 3_600);
        self.aq40_set_data(AQ40_TYPE_SKERAM, DONE);
    }

    /// `skeram_aggro`.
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
        // 1.12 melee cap (`boss_skeram.cpp:181`): map players
        // except GMs, divided by 10 (a 40-raid reads 4, the
        // pre-1.12 default the port used to hard-code).
        let count = self
            .players
            .keys()
            .copied()
            .filter(|p| !self.player_is_game_master(*p))
            .count();
        if let Some(s) = self.skeram_state_mut(guid) {
            s.max_melee_allowed = u32::try_from(count / 10).unwrap_or(0);
        }
    }

    /// `skeram_just_reached_home`.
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

    /// `skeram_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn skeram_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Images despawn instantly once the true prophet died.
        let is_image = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Skeram(s)) if s.is_image),
        );
        if is_image && self.aq40_encounter(AQ40_TYPE_SKERAM as usize) == DONE {
            self.kill_unit(guid, None);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Arcane Explosion, gated on melee-range player count (`<`).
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
            // `GetPlayersWithinRange(GetMeleeReach)`: threat members within melee reach via the motion helper.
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
            // `FindNearestHostilePlayer(40.0f)`: nearest hostile
            // player in range passing the hostile + valid-target
            // screens (the manual alive-only scan it replaces
            // was weaker).
            // `CF_AURA_NOT_PRESENT` folds into the IfCan cast.
            if let Some(target) = self.find_nearest_hostile_player(guid, 40.0)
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
        // Split: summon images every 25% HP (`HealthPercent < NextSplit`).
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

    /// `skeram_just_summoned`.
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
        // `SetMaxHealth(GetMaxHealth * pct)` + `SetHealthPercent(healthPct)`
        // (`boss_skeram.cpp:304-305`): field writes through the update
        // fields (S19b).
        let max = u64::from(self.unit_value_u32(created, offsets::UNIT_FIELD_MAXHEALTH));
        let new_max = (max * (max_pct * 100.0) as u64 / 100).max(1) as u32;
        let _ = self.object_set_field(
            created,
            u32::from(offsets::UNIT_FIELD_MAXHEALTH),
            new_max.max(1),
        );
        let new_hp = (u64::from(new_max) * (health_pct as u64) / 100).max(1) as u32;
        let _ = self.object_set_field(
            created,
            u32::from(offsets::UNIT_FIELD_HEALTH),
            new_hp.max(1),
        );
        self.set_in_combat_with_zone(created);
        // `SetVisibility(VISIBILITY_OFF)` on the image.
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

    /// `skeram_unison_blink`.
    fn skeram_unison_blink(&mut self, guid: ObjectGuid) {
        // `ClearTargetIcon` stays a recorded deviation (S19b,
        // `boss_skeram.cpp:327`): raid-target icons have no seam, so
        // trackers keep their last icon through the blink.
        // `RemoveAllAttackers` (`:330`) lands as a threat-list wipe (S19b).
        self.remove_all_auras(guid);
        self.delete_threat_list(guid);
        self.clear_combo_point_holders(guid);
        self.interrupt_spells_casted_on_me(guid, true);
        // `SetVisibility(VISIBILITY_OFF)` on self.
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

    /// `skeram_cast_blink`.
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
        // `SetVisibility(VISIBILITY_ON)` on the caster.
        self.set_visibility(caster, UnitVisibility::On);
        let _ = guid;
    }

    fn spawn_fankriss_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SpawnFankrissAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SpawnFankriss(s)) => Some(s),
            _ => None,
        })
    }

    /// `spawn_fankriss_reset`.
    pub(super) fn spawn_fankriss_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.spawn_fankriss_state_mut(guid) {
            s.enrage_timer_ms = 10_000;
        }
    }

    /// `spawn_fankriss_update`.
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
            // Gates on `sWorld.GetWowPatch >= WOW_PATCH_110`: 1.12 assumed.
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

    /// `vekniss_hatchling_reset`.
    pub(super) fn vekniss_hatchling_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.vekniss_hatchling_state_mut(guid) {
            s.engage_timer_ms = FANKRISS_HATCHLINGS_ATTACK_DELAY_MS;
            s.has_engaged = false;
            s.was_attacked = false;
        }
    }

    /// `vekniss_hatchling_attacked_by` (; base
    /// `AttackedBy` enters combat).
    pub(super) fn vekniss_hatchling_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        if let Some(s) = self.vekniss_hatchling_state_mut(guid) {
            s.engage_timer_ms = 0;
            s.was_attacked = true;
        }
        self.enter_combat(guid, attacker);
    }

    /// `vekniss_hatchling_attack_start` override.
    /// Presence replaces the drive chase sync.
    pub(super) fn vekniss_hatchling_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let engaged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::VeknissHatchling(s)) if s.has_engaged),
        );
        if engaged {
            self.attack_start(guid, victim);
        }
    }

    /// `vekniss_hatchling_move_in_line_of_sight` gate.
    pub(super) fn vekniss_hatchling_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        let engaged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::VeknissHatchling(s)) if s.has_engaged),
        );
        if engaged {
            // Base base `move_in_line_of_sight` (standard proximity
            // aggro); `creature_script_has_move_in_line_of_sight` is false
            // for this variant so the drive skips its own MLO pass.
            self.try_proximity_aggro(guid);
            let _ = who;
        }
    }
    // NO-DISPATCHER-YET (iv, S19e; JEF-290): hatchling engaged gate and
    // `Aggro` gate (base no-op) — no engaged-check dispatch shape.

    /// `vekniss_hatchling_update` (; `<=`).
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
                    // `SelectAttackingTarget(NEAREST, 0)`.
                    if let Some(target) = self.select_attacking_target(guid, 3, 0, 0) {
                        // Bails when the target is >200yd out.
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

    /// `fankriss_reinitialize_web_timers`.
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

    /// `fankriss_reset`.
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

    /// `fankriss_move_in_line_of_sight` (100yd pull + base).
    pub(super) fn fankriss_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 3D 100yd player pull, feign-death exempt
        // (`boss_fankriss.cpp:257`); the trailing scripted-base
        // call is dropped (empty virtual, `CreatureAI.h:66`).
        self.custom_aggro_pull(guid, who, 100.0, false);
    }

    /// `fankriss_aggro`.
    pub(super) fn fankriss_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_FANKRISS, IN_PROGRESS);
    }

    /// `fankriss_just_reached_home`.
    pub(super) fn fankriss_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_FANKRISS, AQ40_FAIL);
    }

    /// `fankriss_just_died`.
    pub(super) fn fankriss_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_FANKRISS, DONE);
    }

    /// `fankriss_just_summoned`.
    pub(super) fn fankriss_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let entry = self.creatures.get(&created).map(|c| c.info.entry);
        if entry == Some(FANKRISS_NPC_HATCHLING) {
            if let Some(s) = self.fankriss_state_mut(guid) {
                s.alive_hatchlings += 1;
            }
        } else if entry == Some(FANKRISS_NPC_SPAWN) {
            self.set_in_combat_with_zone(created);
            // `SelectAttackingTarget(RANDOM, 0)`.
            if let Some(target) = self.select_random_hostile(guid) {
                self.attack_start(created, target);
            }
        }
    }

    /// `fankriss_summoned_creature_just_died`.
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

    /// `fankriss_hatchling_spawn_amount`.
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

    /// `fankriss_summon_hatchling`.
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

    /// `fankriss_handle_hatchlings` (;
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
            // Set only when this tick fires the web (spawns the batch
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
                //.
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

    /// `fankriss_summon_worm`.
    fn fankriss_summon_worm(&mut self, guid: ObjectGuid, x: f32, y: f32, z: f32, enrage_ms: u32) {
        if let Some(created) = self.summon_creature(
            FANKRISS_NPC_SPAWN,
            Position::new(x, y, z, 0.0),
            guid,
            FANKRISS_TEMPSUMMON_TIMED_OOC,
            50_000,
        ) {
            // `dynamic_cast` + error log : no-op on mismatch.
            if let Some(ai) = self.ai.get_mut(&created) {
                if let Some(CreatureScriptAi::SpawnFankriss(s)) = &mut ai.script {
                    s.enrage_timer_ms = enrage_ms;
                }
            }
        }
    }

    /// `fankriss_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn fankriss_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Out-of-combat zone-in pull check
        // (`boss_fankriss.cpp:424`): alive non-GM players
        // below -70 z within 80yd 3D of the pull center and
        // LOS-clear attack-start (every passer, no break).
        if !self.ai_in_combat(guid) {
            let center = Position::new(-8_074.88, 1193.64, -92.11, 0.0);
            let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
            for p in players {
                if !self.unit_is_alive(p) || self.player_is_game_master(p) {
                    continue;
                }
                let Some(pp) = self.unit_position(p) else {
                    continue;
                };
                if pp.z > -70.0 {
                    continue;
                }
                if crate::visibility::dist3d(center, pp) < FANKRISS_PULL_DISTANCE
                    && self.object_los_clear(guid, p)
                {
                    self.attack_start(guid, p);
                }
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
        // Worm waves.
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
        // Leash: evade past the tunnel mouth.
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
            // `GetPositionY` 2D evade gate (: y > 1400 → evade); the
            // position read is `unit_position` (already implemented).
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

    /// Shared `bug_trio_base_reset` base fields.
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

    /// `kri_reset` (+ trio base).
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

    /// `yauj_reset` (+ trio base).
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

    /// `vem_reset` (+ trio base).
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

    /// Shared `bug_trio_just_reached_home`.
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

    /// Shared `bug_trio_enter_evade` pre-base.
    fn bug_trio_enter_evade(&mut self, guid: ObjectGuid) {
        // `UpdateSpeed(MOVE_RUN, false)` restore : template run speed.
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

    /// Shared `bug_trio_aggro`: slain-bug count reset on pull.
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

    /// Shared `bug_trio_move_in_line_of_sight` (60yd + LOS pull).
    fn bug_trio_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 3D 60yd LOS pull (`boss_bug_trio.cpp:82`).
        self.custom_aggro_pull(guid, who, 60.0, true);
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

    /// Shared `bug_trio_just_died`.
    fn bug_trio_just_died(&mut self, guid: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_BUG_TRIO, AQ40_SPECIAL);
        if self.aq40_encounter(AQ40_TYPE_BUG_TRIO as usize) != DONE {
            // `SetLootRecipient(nullptr)` stays a recorded deviation
            // (S19b, `boss_bug_trio.cpp:95`): the loot-tap lane has no
            // recipient-clear write, so the corpse keeps its tap.
            // `ForcedDespawn(4000)` (`:96`, S19b): delayed despawn.
            self.despawn_creature_after(guid, 4000, u32::MAX);
            for entry in [BUGTRIO_NPC_KRI, BUGTRIO_NPC_YAUJ, BUGTRIO_NPC_VEM] {
                if let Some(mate) = self.find_creature_by_entry(entry) {
                    if mate != guid {
                        self.bug_trio_trigger_devour(mate, guid);
                    }
                }
            }
        }
    }

    /// Shared `bug_trio_trigger_devour`.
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
        // `UpdateSpeed(MOVE_RUN, true, 2.7f)` + `SetTargetGuid` ;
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

    /// Shared `bug_trio_leash_encounter`.
    fn bug_trio_leash_encounter(&mut self, guid: ObjectGuid) {
        let _ = guid;
        for entry in [BUGTRIO_NPC_KRI, BUGTRIO_NPC_YAUJ, BUGTRIO_NPC_VEM] {
            if let Some(mate) = self.find_creature_by_entry(entry) {
                if self.unit_is_alive(mate) {
                    self.enter_evade_mode(mate);
                } else {
                    // `Respawn` on the mate.
                    self.respawn_creature(mate);
                }
            }
        }
    }

    /// Shared base `UpdateAI` head: devour phase . Returns false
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
            // `SetHealth(GetMaxHealth)` + `SetTargetGuid(victim)` +
            // `UpdateSpeed(MOVE_RUN, false)` (`boss_bug_trio.cpp:179-181`,
            // S19b): full-heal field write, target latch, and run-speed
            // restore; chase itself:
            let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
            if let Some(v) = victim {
                self.bot_set_target(guid, v);
                self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, 1.0);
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

    /// Shared base `UpdateAI` tail: room leash.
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
            // 2D leash-box read via `unit_position` (already implemented).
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

    /// `kri_just_died`.
    pub(super) fn kri_just_died(&mut self, guid: ObjectGuid) {
        self.aq_triggered_cast(guid, BUGTRIO_SPELL_SUMMON_CLOUD, CastTarget::SelfCast);
        self.bug_trio_just_died(guid);
    }

    /// `yauj_just_died`.
    pub(super) fn yauj_just_died(&mut self, guid: ObjectGuid) {
        // Brood scatter (`boss_bug_trio.cpp:294-310`): `GetRandomPoint`
        // (40.0) re-rolled while the point is not in LOS of the room
        // center (`aCenterLoc`, `:298`); the summon rides the existing
        // random-point + summon seams, and `JustSummoned` puts each
        // brood in combat with the zone (`:317`).
        let me = self.unit_position(guid).unwrap_or_default();
        for _ in 0..10 {
            // Room-center LOS re-roll (`:303-307`): the oracle `--i`
            // retry is unbounded; this bounds it at 100 rolls per brood
            // and summons the first in-LOS roll (fail-open with no vmaps,
            // so unit tests take the first roll).
            let mut at = None;
            for _ in 0..100 {
                let p = self.random_point(me, 40.0).unwrap_or(me);
                if self.is_in_line_of_sight(-8_590.0, 2_138.0, 0.0, p.x, p.y, p.z, false) {
                    at = Some(p);
                    break;
                }
            }
            if let Some(p) = at {
                if let Some(brood) = self.summon_creature(
                    BUGTRIO_NPC_YAUJ_BROOD,
                    Position::new(p.x, p.y, p.z, 0.0),
                    guid,
                    FANKRISS_TEMPSUMMON_TIMED_OOC,
                    10_000,
                ) {
                    self.set_in_combat_with_zone(brood);
                }
            }
        }
        self.bug_trio_just_died(guid);
    }

    /// `vem_just_died`.
    pub(super) fn vem_just_died(&mut self, guid: ObjectGuid) {
        self.aq_triggered_cast(guid, BUGTRIO_SPELL_VENGEANCE, CastTarget::SelfCast);
        self.bug_trio_just_died(guid);
    }

    // NO-DISPATCHER-YET (iv, S19e; JEF-290): `bug_trio_corpse_removed`
    // `DoScriptText(EMOTE_DEVOUR)`) — no `corpse_removed` dispatcher.
    #[allow(dead_code)] // NO-DISPATCHER-YET (iv, S19e; JEF-290)
    fn bug_trio_corpse_removed(&mut self, guid: ObjectGuid) {
        self.do_script_text(BUGTRIO_EMOTE_DEVOUR, guid, None, -1);
    }

    /// Shared `bug_trio_movement_inform`.
    #[allow(clippy::unused_self)]
    fn bug_trio_movement_inform(&mut self, guid: ObjectGuid, _point_id: u32) {
        // `MoveIdle` after reaching the corpse.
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

    /// `yauj_spell_hit`.
    pub(super) fn yauj_spell_hit(&mut self, guid: ObjectGuid, _caster: ObjectGuid, _spell_id: u32) {
        // `has_aura_type`/`RemoveSpellsCausingAura(MOD_CASTING_SPEED_NOT_STACK)`
        // (; Curse of Tongues / Mind-Numbing immunity).
        self.remove_spells_causing_aura(
            guid,
            mangos_spells::defines::aura::MOD_CASTING_SPEED_NOT_STACK,
        );
    }

    /// `yauj_just_summoned`.
    pub(super) fn yauj_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let _ = guid;
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(BUGTRIO_NPC_YAUJ_BROOD) {
            return;
        }
        self.set_in_combat_with_zone(created);
    }

    /// `vem_spell_hit_target`.
    pub(super) fn vem_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != BUGTRIO_SPELL_KNOCKBACK {
            return;
        }
        // Gates on `pTarget->GetTypeId == TYPEID_PLAYER`.
        if !self.players.contains_key(&target) {
            return;
        }
        if let Some(victim) = self.unit_victim(guid) {
            self.modify_threat_percent_of(guid, victim, -80);
        }
    }

    /// `kri_update` via `UpdateBugAI` (+ 235-265).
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

    /// `yauj_update` via `UpdateBugAI` (+ 320-362).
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
            } else if let Some(target) = self.lowest_hp_friendly(guid, 100.0, 1, None)
                && self.do_cast_spell_if_can(guid, BUGTRIO_SPELL_HEAL, CastTarget::Unit(target))
                && let Some(s) = self.yauj_state_mut(guid)
            {
                // Lowest-HP friendly heal (`boss_bug_trio.cpp:343`):
                // the helper scans alive same-kind creatures;
                // the oracle's victim-attacker arm agrees while
                // the trio shares one victim.
                s.heal_timer_ms = 12_000;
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

    /// `vem_update` via `UpdateBugAI` (+ 400-440).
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
            // SELECT_FLAG_NOT_IN_MELEE_RANGE)`.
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
            // Victim `!HasUnitState(UNIT_STATE_STUNNED)` gate.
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
            // SELECT_FLAG_IN_MELEE_RANGE)` : existence check only —
            // Still casts on the victim.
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

    /// `sartura_reset`.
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

    /// `sartura_move_in_line_of_sight` (85yd + LOS pull).
    pub(super) fn sartura_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 3D 85yd LOS pull (`boss_sartura.cpp:95`).
        self.custom_aggro_pull(guid, who, 85.0, true);
    }

    /// `sartura_enter_evade` pre-base.
    pub(super) fn sartura_enter_evade(&mut self, guid: ObjectGuid) {
        self.sartura_leash_encounter(guid);
    }

    /// `sartura_aggro`.
    pub(super) fn sartura_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(SARTURA_SAY_AGGRO, guid, None, -1);
        self.set_in_combat_with_zone(guid);
        self.aq40_set_data(AQ40_TYPE_SARTURA, IN_PROGRESS);
    }

    /// `sartura_killed_unit`.
    pub(super) fn sartura_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        self.do_script_text(SARTURA_SAY_SLAY, guid, None, -1);
    }

    /// `sartura_just_died`.
    pub(super) fn sartura_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(SARTURA_SAY_DEATH, guid, None, -1);
        self.aq40_set_data(AQ40_TYPE_SARTURA, DONE);
    }

    /// `sartura_just_reached_home`.
    pub(super) fn sartura_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_SARTURA, AQ40_FAIL);
    }

    /// `sartura_assign_random_threat`.
    #[allow(clippy::cast_precision_loss)]
    fn sartura_assign_random_threat(&mut self, guid: ObjectGuid) {
        // `IsWithinDist(pTarget, VISIBLE_RANGE)` : visibility-range
        // `IsWithinDist` visibility-range check unmodeled.
        self.do_reset_threat(guid);
        if let Some(target) = self.select_random_hostile(guid) {
            let amount = self.rng.urand(1000, 2000) as f32;
            self.add_threat(guid, target, amount);
        }
    }

    /// Shared `LeashEncounter` mate sweep (`boss_sartura.cpp:143-158`,
    /// S19b): the instance guard list has no seam, so the sweep is
    /// entry-gated (`NPC_SARTURA_S_ROYAL_GUARD`, `temple_of_ahnqiraj.h:73`).
    fn sartura_leash_mates(&mut self) {
        let mates: Vec<ObjectGuid> = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == SARTURA_NPC_ROYAL_GUARD)
            .map(|(g, _)| *g)
            .collect();
        for mate in mates {
            if self.unit_is_alive(mate) {
                self.enter_evade_mode(mate);
            } else {
                self.respawn_creature(mate);
            }
        }
    }

    /// `sartura_leash_encounter`.
    fn sartura_leash_encounter(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.sartura_leash_mates();
    }

    /// `sartura_update`.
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
            // `<=` end-of-whirlwind.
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
                // Recorded deviation (S19b, `boss_sartura.cpp:184-185`):
                // `ApplyAttackTimePercentMod(BASE_ATTACK, 0, true)` +
                // `SetAttackTimer(BASE_ATTACK, 100)` have no attack-speed
                // seam; the supported behavior is the 15 s whirlwind window
                // above (swing pacing itself is unchanged).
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
        // Soft enrage below 20% (triggered while whirlwinding).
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
        // Hard enrage after 10 minutes (`<=`).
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
        // Leash past the throne room.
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
            // 2D leash-line read via `unit_position` (already implemented).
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

    /// `sartura_royal_guard_reset`.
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

    /// `sartura_royal_guard_aggro`.
    pub(super) fn sartura_royal_guard_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `sartura_royal_guard_assign_random_threat`.
    #[allow(clippy::cast_precision_loss)]
    fn sartura_royal_guard_assign_random_threat(&mut self, guid: ObjectGuid) {
        self.do_reset_threat(guid);
        if let Some(target) = self.select_random_hostile(guid) {
            let amount = self.rng.urand(1000, 2000) as f32;
            self.add_threat(guid, target, amount);
        }
    }

    /// `sartura_royal_guard_leash_encounter` (`boss_sartura.cpp:311-330`,
    /// S19b): Sartura herself evades first (entry-gated
    /// `GetSingleCreatureFromStorage` equivalent), then the shared mate
    /// sweep.
    fn sartura_royal_guard_leash_encounter(&mut self, guid: ObjectGuid) {
        let _ = guid;
        if let Some(sartura) = self.find_creature_by_entry(SARTURA_NPC_BATTLEGUARD)
            && self.unit_is_alive(sartura)
        {
            self.enter_evade_mode(sartura);
        }
        self.sartura_leash_mates();
    }

    /// `sartura_royal_guard_update`.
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
            // `<=` end-of-whirlwind.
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
            // Knockback (melee-range only).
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
        // Leash.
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
            // 2D leash-line read via `unit_position` (already implemented).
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

    /// `vekniss_guardian_reset`.
    pub(super) fn vekniss_guardian_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.vekniss_guardian_state_mut(guid) {
            s.called_for_help = false;
            s.frenzied = false;
            s.emote_timer_ms = 0;
            s.evade_check_timer_ms = 2500;
        }
    }

    /// `vekniss_guardian_aggro`.
    #[allow(clippy::unused_self)]
    pub(super) fn vekniss_guardian_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Recorded deviation (S19b, `boss_sartura.cpp` guardian aggro):
        // `GetGUIDLow` membership in `SARTURA_GUARDIAN_EMOTE_GUIDS` has no
        // seam, so the 2500 ms emote timer never arms; aggro itself fires
        // through the dispatcher.
        let _ = (guid, SARTURA_GUARDIAN_EMOTE_GUIDS);
    }

    /// `vekniss_guardian_move_in_line_of_sight` (50yd + LOS pull).
    pub(super) fn vekniss_guardian_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        // 3D 50yd LOS pull (vekniss guardian aggro shape).
        self.custom_aggro_pull(guid, who, 50.0, true);
    }

    /// `vekniss_guardian_enter_evade` pre-base.
    pub(super) fn vekniss_guardian_enter_evade(&mut self, guid: ObjectGuid) {
        // `UpdateSpeed(MOVE_RUN, false)` restore : template run speed.
        let run = self.creatures.get(&guid).map_or(0.0, |c| c.info.speed_run);
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, run);
    }

    /// `vekniss_guardian_impale_assist`.
    fn vekniss_guardian_impale_assist(&mut self, guid: ObjectGuid, target: ObjectGuid) {
        // `UpdateSpeed(MOVE_RUN, true, 2.5)` (; `PlayDistanceSound`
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

    /// `vekniss_guardian_movement_inform`.
    pub(super) fn vekniss_guardian_movement_inform(&mut self, guid: ObjectGuid, _point_id: u32) {
        // Dispatcher filters non-point motion; also checks the type.
        self.do_cast_spell_if_can(guid, SARTURA_GUARDIAN_SPELL_IMPALE, CastTarget::SelfCast);
        // `UpdateSpeed(MOVE_RUN, false)` restore + `DoStartMovement`
        // chase sync.
        let run = self.creatures.get(&guid).map_or(0.0, |c| c.info.speed_run);
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, run);
        if let Some(victim) = self.unit_victim(guid) {
            self.creature_move_chase(guid, victim, 0.0, 0.0);
        }
    }

    /// `vekniss_guardian_damage_taken`.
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
            // `GetCreatureListWithEntryInGrid(15233, 45.0f)` + LOS :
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
            // `is_within_los_in_map` gate.
            let mut live = Vec::new();
            for mate in mates {
                if self.units_in_line_of_sight(guid, mate) {
                    live.push(mate);
                }
            }
            // Checks `m_bIsAlone` only after the loop; the impale-assist
            // calls run per mate :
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

    /// `vekniss_guardian_update`.
    pub(super) fn vekniss_guardian_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Evade-mode relocate.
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
            // `IsInEvadeMode` + `Relocate` onto the victim.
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

    /// `sentinel_select_ability`.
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

    /// `anubisath_sentinel_move_in_line_of_sight` (45yd + LOS pull).
    pub(super) fn anubisath_sentinel_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        // 3D 45yd LOS pull (`mob_anubisath_sentinel.cpp:115`).
        self.custom_aggro_pull(guid, who, 45.0, true);
    }

    /// `sentinel_add_buddy`.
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

    /// `sentinel_give_buddy_my_list`.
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
            // Resolves the buddy creature before adding.
            if self.creatures.contains_key(&other) {
                self.sentinel_add_buddy(buddy, other);
            }
        }
        self.sentinel_add_buddy(buddy, guid);
    }

    /// `sentinel_send_list_to_buddies`.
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

    /// `sentinel_call_buddies_to_attack`.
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
            // Proven equivalent (S19b, `mob_anubisath_sentinel.cpp:172`):
            // `SetNoCallAssistance(true)` suppresses automatic assistance
            // calls, which this lane never generates; the explicit buddy
            // pull via `enter_combat` above is the observable arm.
            self.enter_combat(buddy, who);
        }
    }

    /// `sentinel_add_near`.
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

    /// `sentinel_pick_ability_random` (; `rand % 9` start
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

    /// `sentinel_get_other_sentinels`.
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
            // Clears the buddy's gather flag so it keeps its assigned
            // ability instead of re-gathering on its own aggro.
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

    /// `anubisath_sentinel_reset`.
    pub(super) fn anubisath_sentinel_reset(&mut self, guid: ObjectGuid) {
        // Dead buddies respawn.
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
                // `Respawn` on the buddy.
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

    /// `anubisath_sentinel_spell_hit_target`: Knock Away threat cut.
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

    /// `anubisath_sentinel_aggro`.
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

    /// `anubisath_sentinel_just_died`: transfer powers to buddies.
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
            // Hands the buddy our ability directly.
            if ability != 0 {
                self.apply_aura_by_id(guid, ability, buddy);
            }
        }
        if !alone {
            self.do_script_text(SENTINEL_EMOTE_TRANSFER, guid, None, -1);
        }
    }

    /// `anubisath_sentinel_update`.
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

    /// Patch-gated `SandBlast` window : 1.12 assumed.
    fn ouro_sandblast_window(&mut self) -> (u32, u32) {
        let _ = self;
        (20_000, 25_000)
    }

    /// Patch-gated submerge period : 1.12 assumed (90s).
    fn ouro_submerge_period(&mut self) -> u32 {
        let _ = self;
        90_000
    }

    /// `ouro_reset`.
    pub(super) fn ouro_reset(&mut self, guid: ObjectGuid) {
        // Proven equivalent (S19b, `boss_ouro.cpp:114-116`):
        // `AddUnitState(UNIT_STATE_ROOT)` is mapped below and
        // `SetRooted(true)` has no separate seam; root state + the stop
        // below are the observable motion half.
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

    /// `ouro_aggro`.
    pub(super) fn ouro_aggro(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_OURO, IN_PROGRESS);
        // NOTE: `GetPosition(m_StartingLoc)` records the aggro
        // position — covered by the `combat_start` seat in `enter_combat`.
    }

    /// `ouro_despawn_creatures`.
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

    /// `ouro_just_reached_home`.
    pub(super) fn ouro_just_reached_home(&mut self, guid: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_OURO, AQ40_FAIL);
        self.ouro_despawn_creatures(guid, true);
        self.aq_triggered_cast(guid, OURO_SPELL_DESPAWN_BASE, CastTarget::SelfCast);
        self.ouro_submerge(guid, true);
        self.despawn_creature_now(guid, 2);
    }

    /// `ouro_just_died`.
    pub(super) fn ouro_just_died(&mut self, guid: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_OURO, DONE);
        self.aq_triggered_cast(guid, OURO_SPELL_DESPAWN_BASE, CastTarget::SelfCast);
    }

    /// `ouro_just_summoned`.
    pub(super) fn ouro_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(OURO_NPC_TRIGGER) {
            return;
        }
        if let Some(s) = self.ouro_state_mut(guid) {
            s.trigger_guid = created;
        }
        // `SelectAttackingTarget(RANDOM, 0)` + `MoveFollow`.
        if let Some(target) = self.select_random_hostile(guid) {
            // `MoveFollow(target, 0, 0)` on the trigger.
            self.creature_move_follow(created, target, 0.0, 0.0);
        }
    }

    /// `ouro_spell_hit_target`: Sand Blast threat wipe.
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

    /// `ouro_submerge`.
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
            // Submerge head : unselectable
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

    /// `ouro_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn ouro_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Rooted-evade juggling . `IsInEvadeMode` folds into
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
            // Submerged: re-emerge.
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
                // ; teleport itself:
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
                    // UNIT_FLAG_NOT_SELECTABLE)`.
                    let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags & !OURO_UNIT_FLAG_NOT_SELECTABLE,
                    );
                    // Ground Rupture on threat members within 20yd
                    // 2D (`boss_ouro.cpp:381`): triggered cast per
                    // member.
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
                    // `SetHomePosition` to the emerge point.
                    let here = self.unit_position(guid).unwrap_or_default();
                    self.creature_set_home_position(
                        guid,
                        Position::new(here.x, here.y, here.z, here.o),
                    );
                }
            } else {
                // `GetVisibility == VISIBILITY_ON` gate :
                // the invis timer only ticks while visible.
                let invis = self
                    .ouro_state_mut(guid)
                    .map_or(0, |s| s.submerge_invis_timer_ms);
                if invis < diff_ms && self.get_visibility(guid) != UnitVisibility::Off {
                    // `SetVisibility(VISIBILITY_OFF)`.
                    self.set_visibility(guid, UnitVisibility::Off);
                    if let Some(s) = self.ouro_state_mut(guid) {
                        s.submerge_invis_timer_ms = 0;
                    }
                } else if let Some(s) = self.ouro_state_mut(guid) {
                    s.submerge_invis_timer_ms -= diff_ms;
                }
                // Decrements the submerge timer again here :
                // already decremented above — implemented once (see unresolved).
            }
        } else {
            // Sandworm base summon.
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
            // Sand Blast at top aggro (`<=` targeting: TOPAGGRO +
            // SPELL_SANDBLAST + PLAYER).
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
                    // `set_in_front` + `SetTargetGuid`.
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
            // Visual target restore (`<=`).
            let restore = self
                .ouro_state_mut(guid)
                .map_or(0, |s| s.restore_target_timer_ms);
            if restore != 0 {
                if restore <= diff_ms {
                    // `set_in_front` + `SetTargetGuid` back to the
                    // victim.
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
                // Enrage at 20% (early return after cast).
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
            // Rooted target handling.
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
                        // `SelectAttackingTarget(RANDOM, 0)`.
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
            // Emerge-grace countdown (saturating).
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

    /// `ouro_spawner_reset`.
    pub(super) fn ouro_spawner_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ouro_spawner_state_mut(guid) {
            s.has_summoned = false;
        }
        self.aq_triggered_cast(guid, OURO_SPELL_DIRTMOUND_PASSIVE, CastTarget::SelfCast);
        // S5/D19 recorded deviation (open marker closed):
        // `EnableMoveInLosEvent` (`Creature.h:507`) only flips
        // unit states (`UnitDefines.h:430-432`), not a
        // motion-master arm. Rust models none of those states
        // and arms MLOS statically per script type;
        // `OuroSpawner` is in
        // `creature_script_has_move_in_line_of_sight`, so the
        // drive already delivers it (`boss_ouro.cpp:437` arm).
        // S7 owns any drive change.
    }

    /// `ouro_spawner_move_in_line_of_sight`.
    pub(super) fn ouro_spawner_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let has = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::OuroSpawner(s)) if s.has_summoned),
        );
        // Also gates on player-not-GM : GM check unmodeled.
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

    /// `ouro_spawner_just_summoned`.
    pub(super) fn ouro_spawner_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(OURO_NPC_OURO) {
            return;
        }
        self.aq_triggered_cast(created, OURO_SPELL_BIRTH, CastTarget::SelfCast);
        self.set_in_combat_with_zone(created);
        self.despawn_creature_now(guid, 0);
    }
    // NOTE: ouro-spawner update is empty — no hook.

    fn dirt_mound_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DirtMoundAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DirtMound(s)) => Some(s),
            _ => None,
        })
    }

    /// `dirt_mound_just_respawned`.
    pub(super) fn dirt_mound_just_respawned(&mut self, guid: ObjectGuid) {
        // Mound arm.
        let _ = self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            OURO_UNIT_FLAG_NOT_SELECTABLE | OURO_UNIT_FLAG_SPAWNING,
        );
    }

    /// `dirt_mound_reset`.
    pub(super) fn dirt_mound_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.dirt_mound_state_mut(guid) {
            s.despawn_timer_ms = 30_000;
            s.target_guid = ObjectGuid::EMPTY;
            s.current_target_guid = ObjectGuid::EMPTY;
        }
        self.aq_triggered_cast(guid, OURO_SPELL_DIRTMOUND_PASSIVE, CastTarget::SelfCast);
    }

    /// `dirt_mound_move_in_line_of_sight`.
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

    /// `dirt_mound_update`.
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
        // `is_dead` + `IsImmuneToDamage(NATURE)` target-swap gate
        //.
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
                // `MoveFollow(target, 0, 0)`.
                self.creature_move_follow(guid, target, 0.0, 0.0);
                if let Some(s) = self.dirt_mound_state_mut(guid) {
                    s.current_target_guid = target;
                    s.target_guid = ObjectGuid::EMPTY;
                }
            } else {
                // `MoveRandom`.
                self.creature_move_random(guid, true, 0.0, 0);
            }
            let next = self.rng.urand(0, 10_000);
            if let Some(s) = self.dirt_mound_state_mut(guid) {
                s.change_target_timer_ms = next;
            }
        } else if let Some(s) = self.dirt_mound_state_mut(guid) {
            s.change_target_timer_ms -= diff_ms;
        }
        // Despawn + scarab shower (`<`).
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

    /// `ouro_scarab_reset`.
    pub(super) fn ouro_scarab_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ouro_scarab_state_mut(guid) {
            s.despawn_timer_ms = 45_000;
        }
        // S5/D19 recorded deviation (open marker closed):
        // `EnableMoveInLosEvent` (`Creature.h:507`) only flips
        // unit states (`UnitDefines.h:430-432`), not a
        // motion-master arm. Rust models none of those states
        // and arms MLOS statically per script type;
        // `OuroScarab` is in
        // `creature_script_has_move_in_line_of_sight`, so the
        // drive already delivers it (`boss_ouro.cpp:549` arm).
        // S7 owns any drive change.
    }

    /// `ouro_scarab_move_in_line_of_sight`.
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

    /// `viscidus_glob_reset`: empty.
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_glob_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    /// `viscidus_glob_attack_start` override : no-op.
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_glob_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    /// `viscidus_glob_move_in_line_of_sight` override : no-op.
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_glob_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        _who: ObjectGuid,
    ) {
        let _ = guid;
    }

    /// `viscidus_glob_update` (; `<=`).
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

    /// `viscidus_trigger_reset`: empty.
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_trigger_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    /// `viscidus_trigger_attack_start` override : no-op.
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_trigger_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    /// `viscidus_trigger_move_in_line_of_sight` override : no-op.
    #[allow(clippy::unused_self)]
    pub(super) fn viscidus_trigger_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        _who: ObjectGuid,
    ) {
        let _ = guid;
    }

    /// `viscidus_trigger_update` (; `<=`).
    pub(super) fn viscidus_trigger_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let timer = self
            .viscidus_trigger_state_mut(guid)
            .map_or(0, |s| s.toxin_delay_timer_ms);
        if timer <= diff_ms {
            let cast = self.ai.get(&guid).is_some_and(|ai| {
                matches!(&ai.script, Some(CreatureScriptAi::ViscidusTrigger(s)) if !s.spell_cast)
            });
            if cast {
                // `set_faction_template_id(14)`.
                let _ =
                    self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 14);
                // Toxin-cloud arm.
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

    /// `viscidus_reset`.
    pub(super) fn viscidus_reset(&mut self, guid: ObjectGuid) {
        let toxin = self.rng.urand(30_000, 40_000);
        let shock = self.rng.urand(7000, 12_000);
        let volley = self.rng.urand(10_000, 15_000);
        // Restore : initial (spawn) scale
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

    /// `viscidus_move_in_line_of_sight`.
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

    /// `viscidus_aggro`.
    pub(super) fn viscidus_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_VISCIDUS, IN_PROGRESS);
    }

    /// `viscidus_just_reached_home`.
    pub(super) fn viscidus_just_reached_home(&mut self, guid: ObjectGuid) {
        self.aq40_set_data(AQ40_TYPE_VISCIDUS, AQ40_FAIL);
        self.aq_triggered_cast(guid, VISCIDUS_SPELL_DESPAWN_GLOBS, CastTarget::SelfCast);
    }

    /// `viscidus_just_died`.
    pub(super) fn viscidus_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_VISCIDUS, DONE);
    }

    /// `viscidus_just_summoned`.
    pub(super) fn viscidus_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(VISCIDUS_NPC_GLOB) {
            return;
        }
        // `MovePoint(1, ..., MOVE_FORCE_DESTINATION | MOVE_PATHFINDING |
        // MOVE_RUN_MODE)` (`boss_viscidus.cpp:265`); the force-destination
        // uninterruptible half stays unmodeled (recorded on
        // `monster_move_with_speed`), the bit selects the path arm.
        self.creature_move_point(
            created,
            1,
            Position::new(-7_993.956, 926.309, -52.699, 0.0),
            crate::motion::MOVE_FORCE_DESTINATION
                | crate::motion::MOVE_PATHFINDING
                | crate::motion::MOVE_RUN_MODE,
            0.0,
            0.0,
        );
        if let Some(s) = self.viscidus_state_mut(guid) {
            s.glob_guids.push(created);
        }
    }

    /// `viscidus_reset_state`.
    fn viscidus_reset_state(&mut self, guid: ObjectGuid) {
        // Visibility-off reposition : teleport only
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
        // `RemoveFlag(UNIT_FIELD_FLAGS, SPAWNING)`.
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

    /// `viscidus_reset_frozen_phase` (; called from the
    /// freeze-aura-dummy spell script — spell kind, see census).
    /// NO-DISPATCHER-YET (iv, S19e; JEF-290: no spell-script-to-boss hook).
    #[allow(dead_code)] // NO-DISPATCHER-YET (iv, S19e; JEF-290)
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

    /// `viscidus_summoned_creature_just_died`.
    pub(super) fn viscidus_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        if self.creatures.get(&victim).map(|c| c.info.entry) != Some(VISCIDUS_NPC_GLOB) {
            return;
        }
        if self.aq_triggered_cast(guid, VISCIDUS_SPELL_SHRINKS_HP, CastTarget::SelfCast) {
            // Each dead glob costs 5% of max health, floor 1%.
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
                // Proven equivalent (S19b, `boss_viscidus.cpp:304`):
                // `SetHealthPercent(1.0f)` lands as a 1%-of-max field
                // write (floored at 1), the exact observable shape.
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

    /// `viscidus_summoned_movement_inform`.
    pub(super) fn viscidus_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        created: ObjectGuid,
        point_id: u32,
    ) {
        // Also gates on `uiType == POINT_MOTION_TYPE`.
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

    /// `viscidus_spell_hit`. Recorded deviation (S19b,
    /// `boss_viscidus.cpp:363-425`): frost-hit counting keys on
    /// `SpellEntry.School` + the attacker's wand item, neither visible
    /// here; only the explode branch (spell-id gated) is implemented.
    #[allow(clippy::needless_range_loop)]
    pub(super) fn viscidus_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != VISCIDUS_SPELL_EXPLODE {
            return;
        }
        if self.creature_health_percent(guid) < 5.0 {
            // Recorded deviation (S19b, `boss_viscidus.cpp:341-344`):
            // `SetInvincibilityHpThreshold(0)` has no threshold seam.
            // Damage itself (`DealDamage(self, health)`) lands as a
            // self-kill, the exact observable shape:
            self.set_visibility(guid, UnitVisibility::On);
            if self.aq_triggered_cast(guid, VISCIDUS_SPELL_SUICIDE, CastTarget::SelfCast) {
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

    /// `viscidus_hacky_scale_update`.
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

    /// `viscidus_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn viscidus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        self.viscidus_hacky_scale_update(guid);
        // Grow ticks (`<=`).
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
                // Growth : +0.04 on the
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
        // Explode invisibility delay (`<=`).
        let explode = self
            .viscidus_state_mut(guid)
            .map_or(0, |s| s.explode_delay_timer_ms);
        if explode != 0 {
            if explode <= diff_ms {
                // `SetVisibility(VISIBILITY_OFF)` ;
                // `SetObjectScale(-0.04 * glob_count)`
                // unmodeled — no scale seam.
                self.set_visibility(guid, UnitVisibility::Off);
                if let Some(s) = self.viscidus_state_mut(guid) {
                    s.explode_delay_timer_ms = 0;
                }
            } else if let Some(s) = self.viscidus_state_mut(guid) {
                s.explode_delay_timer_ms -= diff_ms;
            }
        }
        // Toxin-target visual restore (`<=`).
        let restore = self
            .viscidus_state_mut(guid)
            .map_or(0, |s| s.restore_target_timer_ms);
        if restore != 0 {
            if restore <= diff_ms {
                // `set_in_front` + `SetTargetGuid` back to the
                // victim.
                self.set_facing_to_object(guid, victim);
                self.bot_set_target(guid, victim);
                if let Some(s) = self.viscidus_state_mut(guid) {
                    s.restore_target_timer_ms = 0;
                }
            } else if let Some(s) = self.viscidus_state_mut(guid) {
                s.restore_target_timer_ms -= diff_ms;
            }
        }
        // Only the normal phase casts.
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
        // Toxin trigger summon (random LOS target).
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
            //.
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
                    // Toxin visual :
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
        // `EnterEvadeIfOutOfCombatArea`: Z < -30 pit evade.
        self.enter_evade_if_out_of_combat_area(guid, diff_ms);
    }

    fn twins_bug_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TwinsBugAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TwinsBug(s)) => Some(s),
            _ => None,
        })
    }

    /// `mob_TwinsBug::Reset`.
    pub(super) fn twins_bug_reset(&mut self, guid: ObjectGuid) {
        // `set_faction_template_id(7)`.
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 7);
        self.remove_all_auras(guid);
        if let Some(s) = self.twins_bug_state_mut(guid) {
            s.pierce_armor_timer_ms = 5000;
            s.acid_spit_timer_ms = 6000;
        }
    }

    /// `mob_TwinsBug::JustDied`.
    pub(super) fn twins_bug_just_died(&mut self, guid: ObjectGuid) {
        // `set_faction_template_id(7)`.
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 7);
        self.remove_all_auras(guid);
    }

    /// `mob_TwinsBug::GoBeBadBug`.
    fn twins_bug_go_be_bad_bug(&mut self, guid: ObjectGuid, aura: u32) {
        self.apply_aura_by_id(guid, aura, guid);
        // `set_faction_template_id(14)`.
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 14);
        self.set_in_combat_with_zone(guid);
        if aura == TWINS_SPELL_MUTATE_BUG {
            // `SetFullHealth` (`boss_twinemperors.cpp:147`, S19b): full-heal
            // field write.
            let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
        }
    }

    /// `mob_TwinsBug::UpdateAI`.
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

    /// `twins_other_boss`.
    fn twins_other_boss(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let entry = self.creatures.get(&guid).map(|c| c.info.entry)?;
        let other = if entry == TWINS_NPC_VEKLOR {
            TWINS_NPC_VEKNILASH
        } else {
            TWINS_NPC_VEKLOR
        };
        self.find_creature_by_entry(other)
    }

    /// `twins_shared_reset`.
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
        // `clear_unit_state(UNIT_STATE_STUNNED)`.
        if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED);
        }
    }

    /// `veklor_reset`.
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
        // Recorded deviation (S19b, `boss_twinemperors.cpp:645`):
        // `ApplySpellImmune(0, IMMUNITY_DAMAGE, NORMAL)` has no immunity
        // seam; the 45.0 range literals above are kept instead of the
        // `sSpellRangeStore` lookups. The dead-twin respawn (`:647-652`)
        // is wired below.
        self.twins_respawn_dead_twin(guid);
    }

    /// `veknilash_reset`.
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
        // Recorded deviation (S19b, `boss_twinemperors.cpp:898`):
        // `ApplySpellImmune(0, IMMUNITY_DAMAGE, SPELL)` has no immunity
        // seam. The dead-twin respawn (`:900-905`) is wired below.
        self.twins_respawn_dead_twin(guid);
    }

    /// Twin-respawn half of both resets (`boss_twinemperors.cpp:647-652`,
    /// `:900-905`, S19b): `GetOtherBoss` rides `twins_other_boss`.
    fn twins_respawn_dead_twin(&mut self, guid: ObjectGuid) {
        if let Some(other) = self.twins_other_boss(guid)
            && !self.unit_is_alive(other)
        {
            self.respawn_creature(other);
        }
    }

    /// Shared `twins_move_in_line_of_sight`.
    fn twins_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Gated pull (`boss_twinemperors.cpp:247`): no victim
        // and out of combat, then targetable + accessible +
        // hostile, 3D range under `max(attackDistance,
        // PULL_RANGE)` with the 7yd Z window for the stairs.
        if self.unit_victim(guid).is_some() || self.ai_in_combat(guid) {
            return;
        }
        if !self.players.contains_key(&who) {
            return;
        }
        if !self.unit_targetable_by(who, guid) {
            return;
        }
        if !self.unit_in_accessible_place_for(guid, who) {
            return;
        }
        if !self.unit_hostile_to(guid, who) {
            return;
        }
        let (dist_ok, z_ok) = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => (
                crate::visibility::dist3d(a, b)
                    <= self.attack_distance(guid, who).max(TWINS_PULL_RANGE),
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

    /// Shared `twins_attacked_by`.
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

    /// Shared `twins_damage_taken`: twin health mirror.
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
        // Recorded deviation (S19b, `boss_twinemperors.cpp:290`):
        // `CountDamageTaken(uiTwinDamage, true)` feeds damage-taken
        // statistics with no reader in this lane; the supported behavior is
        // the mirrored HP write above.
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

    // NO-DISPATCHER-YET (iv, S19e; JEF-290): `twins_healed_by`
    // twin-health mirror — no `healed_by` dispatcher.
    #[allow(dead_code)] // NO-DISPATCHER-YET (iv, S19e; JEF-290)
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

    /// Shared `twins_just_died`.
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

    /// Shared `twins_aggro`.
    fn twins_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.aq40_encounter(AQ40_TYPE_TWINS as usize) == IN_PROGRESS {
            return;
        }
        self.aq40_set_data(AQ40_TYPE_TWINS, IN_PROGRESS);
        // Anubisath defenders join (800yd).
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
            // Proven equivalent (S19b, `boss_twinemperors.cpp:335`):
            // `SetActiveObjectState(true)` only pins grid activity; every
            // map creature ticks in `update_ai`, so the zone-combat +
            // attack pair below is the observable arm.
            self.set_in_combat_with_zone(d);
            self.attack_start(d, who);
            opened = true;
        }
        if !opened {
            // `DoResetDoor` on `GO_TWINS_ENTER_DOOR`
            // (`boss_twinemperors.cpp:342-343`, S19b): close the enter door
            // via a `READY` state write.
            if let Some(door) =
                self.find_gameobject(super::cai_states::AQ40_GO_TWINS_ENTER_DOOR, None)
            {
                let _ = self.object_set_field(
                    door,
                    u32::from(offsets::GAMEOBJECT_STATE),
                    GO_STATE_READY,
                );
            }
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

    /// Shared `twins_just_reached_home`.
    fn twins_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_TWINS, AQ40_FAIL);
    }

    /// `veklor_just_reached_home` (wipe yell + shared).
    pub(super) fn veklor_just_reached_home(&mut self, guid: ObjectGuid) {
        self.do_script_text(TWINS_SAY_VEKLOR_SPECIAL, guid, None, -1);
        self.twins_just_reached_home(guid);
    }

    /// `veknilash_just_reached_home` (wipe yell + shared).
    pub(super) fn veknilash_just_reached_home(&mut self, guid: ObjectGuid) {
        self.do_script_text(TWINS_SAY_VEKNILASH_SPECIAL, guid, None, -1);
        self.twins_just_reached_home(guid);
    }

    /// `veklor_killed_unit` (; says the Veknilash slay
    /// text, kept as a no-op).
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

    /// `veknilash_killed_unit`.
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

    /// `veklor_attack_start` override (`boss_twinemperors.cpp:654-665`,
    /// S19b). Presence replaces the drive chase sync. The caster chase
    /// distance rides the drive's `combat_movement` gate: inside
    /// `TWINS_VEKLOR_DIST` the hold suppresses the chase, past
    /// `TWINS_SHADOWBOLT_RANGE` it re-arms it, and the mid band keeps the
    /// prior state (no arm, as in the oracle). Stop distances stay a
    /// recorded deviation — the drive only chases to melee, not to 20/45.
    pub(super) fn veklor_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let dist = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => crate::visibility::dist3d(a, b),
            _ => f32::MAX,
        };
        if dist <= TWINS_VEKLOR_DIST {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = false;
            }
        } else if dist > TWINS_SHADOWBOLT_RANGE {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = true;
            }
        }
        self.attack_start(guid, victim);
    }

    /// `veknilash_attack_start` override : base passthrough.
    pub(super) fn veknilash_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        self.attack_start(guid, victim);
    }

    /// Shared `OnStartTeleport`.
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
        // `StopMoving` ; teleport itself:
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

    /// Shared `OnEndTeleport` + `OnEndTeleportVirtual` (759-766,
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
        // Vek'lor virtual: shadowbolt reset ; Vek'nilash: none.
        if let Some(ai) = self.ai.get_mut(&guid) {
            if let Some(CreatureScriptAi::Veklor(s)) = &mut ai.script {
                s.shadowbolt_timer_ms = 0;
            }
        }
    }

    /// Shared `HandleBugSpell`.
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
            // `has_aura(MUTATE/EXPLODE)` skip.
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

    /// `twins_check_enrage`.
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
        // `!HasAura(SPELL_BERSERK)` gate.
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

    /// `twins_player_in_p2p_range` : center-distance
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
            // `IsInRange` band (`Object.cpp:1670`, 3D by
            // default; bounding radii excluded, see the
            // family module docs).
            let ok = match self.unit_position(t) {
                Some(p) => {
                    let d = crate::visibility::dist3d(me, p);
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

    /// Shared `UpdateAI` skeleton ; `UpdateEmperor` is per twin.
    /// Returns `(run_shared, victim)`: `run_shared` false stops the whole
    /// tick (evade/death/no-victim outside the teleport freeze).
    fn twins_update_shared(
        &mut self,
        guid: ObjectGuid,
        diff_ms: u32,
    ) -> (bool, Option<ObjectGuid>) {
        // Evade above the throne room.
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
            // First post-TP tick selects the nearest victim in
            // range (`Creature::GetNearestVictimInRange(0, 300)`)
            // with 3000 threat.
            let has = self.ai.get(&guid).is_some_and(|ai| match &ai.script {
                Some(CreatureScriptAi::Veklor(s)) => !s.base.closest_target_after_tp.is_empty(),
                Some(CreatureScriptAi::Veknilash(s)) => !s.base.closest_target_after_tp.is_empty(),
                _ => true,
            });
            if !has {
                self.set_in_combat_with_zone(guid);
                if let Some(closest) = self.nearest_victim_in_range(guid, 0.0, 300.0) {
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
            // Kill-say cooldown (plain `-=`).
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
        // TP-stunned ticks still run enrage/bug/heal but skip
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

    /// `veklor_update_teleport` (; `>=`).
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
        // Swaps positions keeping each facing.
        self.twins_on_start_teleport(
            guid,
            ox,
            oy,
            oz,
            self.unit_position(guid).map_or(0.0, |p| p.o),
        );
        self.twins_on_start_teleport(other, mx, my, mz, oo);
    }

    /// `veklor_try_heal_brother`.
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

    /// `veklor_update_blizzard`.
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

    /// `veklor_update_arcane_burst`.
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

    /// `veklor_update_emperor` emperor part.
    fn veklor_update_emperor(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Pull yell (`<`).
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
        // `IsWithinLOSInMap` + stand-state churn (`boss_twinemperors.cpp:827,
        // :844-847`, S19b): LOS rides `object_los_clear`, the moving gate
        // rides `unit_is_moving`, stand rides `set_stand_state`. Melee reach
        // itself:
        let is_melee = self.can_reach_melee(guid, victim);
        let is_in_los = self.object_los_clear(guid, victim);
        let since = self
            .veklor_state_mut(guid)
            .map_or(0, |s| s.time_since_last_sb_ms);
        if !is_melee && since > TWINS_SHADOWBOLT_RANGED_MAX_MS {
            if let Some(s) = self.veklor_state_mut(guid) {
                s.shadowbolt_timer_ms = 0;
            }
        }
        if is_melee && is_in_los && self.bot_casting_spell(guid).is_none() {
            // Melees then waits a tick (`DoMeleeAttackIfReady` rides the
            // global swing lane); swings global.
            if let Some(s) = self.veklor_state_mut(guid) {
                s.shadowbolt_timer_ms = s.shadowbolt_timer_ms.saturating_sub(diff_ms);
            }
        } else if !self.unit_is_moving(guid) {
            self.set_stand_state(guid, TWINS_STAND_STATE_STAND);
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

    /// `veklor_update` (+ 802-879).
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

    /// `veknilash_player_in_melee_range` (; picks the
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

    /// `veknilash_update_emperor`.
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
        // `HasAura(DOUBLE_ATTACK)` upkeep (`boss_twinemperors.cpp:961-962`,
        // S19b): aura-gated self-cast.
        if !self.unit_has_aura(guid, TWINS_SPELL_DOUBLE_ATTACK) {
            let _ = self.cast_spell(
                guid,
                TWINS_SPELL_DOUBLE_ATTACK,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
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

    /// `veknilash_update` (+ 952-993).
    pub(super) fn veknilash_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (run_shared, victim) = self.twins_update_shared(guid, diff_ms);
        if !run_shared {
            return;
        }
        // Vek'nilash has no teleport/heal arm (`UpdateTeleportToMyBrother` /
        // `TryHealBrother` base no-ops).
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

    /// Shared `cthunTentacle::Reset` : root + zone combat.
    fn cthun_tentacle_base_reset(&mut self, guid: ObjectGuid) {
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        self.stop_moving(guid);
        // Proven equivalent (S19b, `boss_cthun.cpp:319-321`): `SetRooted`
        // rides the root state + stop above (no separate seam).
        self.set_in_combat_with_zone(guid);
    }

    /// Shared portal birth countdown : updated birth timer and
    /// whether the birth animation finished this tick.
    fn cthun_portal_birth_tick(birth_ms: u32, diff_ms: u32) -> (u32, bool) {
        if birth_ms > diff_ms {
            (birth_ms - diff_ms, false)
        } else {
            (0, true)
        }
    }

    /// Shared `UpdateCthunTentacle`: no-player wipe check +
    /// root re-apply. Returns false when the tick is consumed.
    fn cthun_tentacle_tick(&mut self, guid: ObjectGuid) -> bool {
        // `GetPlayerInMap(true, false)` wipe check (`boss_cthun.cpp:336-348`,
        // S19b): with no live player the temp-summon unsummons (the
        // commented-out evade arms stay out). `SetRooted(true)` rides the
        // root state + stop below (proven equivalent: no separate seam).
        let anyone = self.players.keys().copied().any(|p| self.unit_is_alive(p));
        if !anyone {
            self.despawn_creature_now(guid, 0);
            return false;
        }
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        self.stop_moving(guid);
        true
    }

    /// Shared `UpdatePortalTentacle` birth/rupture gate.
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

    /// `eye_tentacle_reset`.
    pub(super) fn eye_tentacle_reset(&mut self, guid: ObjectGuid) {
        self.cthun_tentacle_base_reset(guid);
        if let Some(s) = self.eye_tentacle_state_mut(guid) {
            s.portal.ground_rupture_done = false;
            s.portal.birth_timer_ms = CTHUN_TENTACLE_BIRTH_MS;
            s.next_mf_attempt_ms = 0;
        }
    }

    /// `eye_tentacle_attack_start` override : no motion update
    /// while channeling. Presence replaces the drive chase sync.
    pub(super) fn eye_tentacle_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if self.bot_casting_spell(guid).is_none() {
            self.attack_start(guid, victim);
        }
    }

    /// `eye_tentacle_update`.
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
        // Mind Flay attempt cooldown (`>`).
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
        // Cast gates (`boss_cthun.cpp:794-800`, S19b):
        // `CANNOT_CAST_SPELL_MASK` rides the flags field; the
        // channeled-vs-generic `GetCurrentSpell` split stays an
        // approximation — `bot_casting_spell` gates on any cast, which is
        // the conservative half of the oracle gate.
        let cc_free = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS)
            & CTHUN_CANNOT_CAST_SPELL_MASK
            == 0;
        if cc_free && self.bot_casting_spell(guid).is_none() {
            let ready = self
                .eye_tentacle_state_mut(guid)
                .is_some_and(|s| s.next_mf_attempt_ms == 0);
            let mut did_cast = false;
            if ready {
                // `SelectRandomAliveNotStomach`: stomach exclusion
                // unmodeled, random hostile used.
                if let Some(target) = self.select_random_hostile(guid) {
                    if self.do_cast_spell_if_can(
                        guid,
                        CTHUN_SPELL_MIND_FLAY,
                        CastTarget::Unit(target),
                    ) {
                        // `set_facing_to_object` + `SetTargetGuid`.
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
                // `UpdateMelee(false)` : melee-range retarget below.
                self.cthun_update_melee(guid, false);
            }
        } else {
            // Channel-break on stomach teleport rides the port arm
            // (`cthun_update_stomach_grab`, S19b); nothing to do here while
            // a cast is in flight.
        }
    }

    /// Test anchor for the threat trace DRT (the opcode slice's
    /// anchor precedent): drives the private C'Thun melee update
    /// (taunt-aura head) directly.
    #[cfg(test)]
    pub(crate) fn cthun_update_melee_for_tests(&mut self, guid: ObjectGuid) -> bool {
        self.cthun_update_melee(guid, false)
    }

    /// Shared melee update: melee-range hostile retarget.
    /// Returns true when a target is held.
    fn cthun_update_melee(&mut self, guid: ObjectGuid, reset_orientation: bool) -> bool {
        // Melee retarget (`boss_cthun.cpp:360`): a cast in
        // progress short-circuits true; the taunt-aura head
        // runs first, then the random melee-range pick with
        // the old-victim threat reset, then the CC-gated
        // face + attack.
        if self.bot_casting_spell(guid).is_some() {
            return true;
        }
        let Some(victim) = self.unit_victim(guid) else {
            if reset_orientation {
                // `set_orientation(defaultOrientation)`: the spawn O, i.e.
                // the spawn-home O.
                let o = self.creatures.get(&guid).map_or(0.0, |c| c.home_position.o);
                self.set_orientation(guid, o);
            }
            return false;
        };
        if !self.can_reach_melee(guid, victim) {
            // Taunt head: the newest reachable taunt caster
            // wins; unreachable ones lose all threat.
            let mut target: Option<ObjectGuid> = None;
            for caster in self.taunt_aura_casters(guid) {
                if self.unit_targetable_by(caster, guid) && self.can_reach_melee(guid, caster) {
                    target = Some(caster);
                    break;
                }
                self.modify_threat_percent_of(guid, caster, -100);
            }
            if target.is_none()
                && let Some(tmp) = self.select_attacking_target(guid, 0, 0, 0x040)
            {
                // Threatlist fallback : reset the old victim's
                // threat when a different pick left melee;
                // refresh via the hostile target.
                if Some(tmp) != Some(victim) && !self.can_reach_melee(victim, guid) {
                    self.modify_threat_percent_of(guid, victim, -100);
                }
                target = self.get_hostile_target(guid);
            }
            if let Some(t) = target {
                // CC gate (`boss_cthun.cpp:432`): unit states
                // plus the fear/confuse aura halves
                // (`MOD_FEAR` 7 unless `PREVENTS_FLEEING` 92,
                // `MOD_CONFUSE` 5; no Rust const for 92 yet).
                let unit_cc = self.unit_base(guid).is_some_and(|u| {
                    u.has_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED)
                        || u.has_unit_state(mangos_entities::unit::UNIT_STATE_FEIGN_DEATH)
                        || u.has_unit_state(mangos_entities::unit::UNIT_STATE_CONFUSED)
                        || u.has_unit_state(mangos_entities::unit::UNIT_STATE_FLEEING)
                });
                let aura_cc = self
                    .unit_has_aura_type(guid, mangos_spells::defines::aura::MOD_CONFUSE)
                    || (self.unit_has_aura_type(guid, mangos_spells::defines::aura::MOD_FEAR)
                        && !self.unit_has_aura_type(guid, 92));
                if !unit_cc && !aura_cc {
                    self.set_facing_to_object(guid, t);
                    self.attack_start(guid, t);
                }
                return true;
            }
            return false;
        }
        true
    }

    /// `claw_tentacle_reset`.
    pub(super) fn claw_tentacle_reset(&mut self, guid: ObjectGuid) {
        self.cthun_tentacle_base_reset(guid);
        // `AttackStop(true)` (`boss_cthun.cpp:490`) + `SetFullHealth`
        // (`:607`, S19b): full-heal field write.
        self.attack_stop(guid);
        let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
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

    /// Shared `UpdateClawTentacle` state machine ; returns true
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
                // `UpdateMelee(false)` decides evade-vs-hamstring.
                if self.cthun_update_melee(guid, false) {
                    // Hamstring on the victim (`retryOnFail`).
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
                // `updateFeign`.
                if feign_ms < diff_ms {
                    // `setVisibility(false)` : self OFF;
                    // the portal twin has no Rust guid (recorded),
                    // and the buried-expiry ON has no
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
                // `updateBurried` (`boss_cthun.cpp:697-717`): teleport onto
                // a new random target; no target keeps the claw buried.
                if buried_ms < diff_ms {
                    // `TeleportOnNewRandomTarget` (`:719-736`):
                    // `SelectRandomAliveNotStomach` rides
                    // `select_random_hostile` (stomach exclusion unmodeled,
                    // recorded at the eye) + `GetRandomPoint(0.5)` +
                    // `NearTeleportTo`.
                    // Recorded deviation (S19b, `boss_cthun.cpp:520-560`):
                    // the portal-twin `FixPortalPosition` half has no Rust
                    // guid (no ctor-spawned portal link, no map-height
                    // sampler; re-verified still blocked 2026-12-08). The
                    // claw still teleports onto the target below.
                    if let Some(target) = self.select_random_hostile(guid) {
                        if let Some(tpos) = self.unit_position(target) {
                            let at = self.random_point(tpos, 0.5).unwrap_or(tpos);
                            self.teleport_creature_in_map(
                                guid,
                                Position::new(at.x, at.y, at.z, 0.0),
                            );
                        }
                        self.do_reset_threat(guid);
                        self.remove_auras_due_to_spell(guid, CTHUN_SPELL_SUBMERGE_VISUAL);
                        self.set_visibility(guid, UnitVisibility::On);
                        self.remove_auras_due_to_spell(guid, CTHUN_SPELL_SUBMERGE_EFFECT);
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
                    return (
                        birth,
                        done,
                        evade_ms,
                        hamstring_ms,
                        0,
                        feign_ms,
                        state,
                        false,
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

    /// `claw_tentacle_update`.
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

    /// `giant_claw_tentacle_reset`.
    pub(super) fn giant_claw_tentacle_reset(&mut self, guid: ObjectGuid) {
        self.cthun_tentacle_base_reset(guid);
        // `AttackStop(true)` (`boss_cthun.cpp:490`) + `SetFullHealth`
        // (`:607`, S19b, shared claw shape): full-heal field write.
        self.attack_stop(guid);
        let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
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

    /// `giant_claw_tentacle_update`.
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
        // Ground Tremor + Thrash (`retryOnFail` spell timers/865-866).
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

    /// `giant_eye_tentacle_reset`.
    pub(super) fn giant_eye_tentacle_reset(&mut self, guid: ObjectGuid) {
        self.cthun_tentacle_base_reset(guid);
        if let Some(s) = self.giant_eye_state_mut(guid) {
            s.portal.ground_rupture_done = false;
            s.portal.birth_timer_ms = CTHUN_TENTACLE_BIRTH_MS;
            s.beam_timer_ms = 0;
            s.is_casting = false;
        }
    }

    /// `giant_eye_tentacle_update`.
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
        // Cast-end detect (`boss_cthun.cpp:891-917`, S19b):
        // `GetCurrentSpell(CURRENT_GENERIC_SPELL)` rides the
        // `bot_casting_spell` approximation (conservative any-cast half).
        if self.bot_casting_spell(guid).is_none() {
            if let Some(s) = self.giant_eye_state_mut(guid) {
                s.is_casting = false;
            }
        }
        let timer = self
            .giant_eye_state_mut(guid)
            .map_or(0, |s| s.beam_timer_ms);
        if timer < diff_ms {
            // `CANNOT_CAST_SPELL_MASK` rides the flags field (S19b).
            // `SelectRandomAliveNotStomach`: stomach exclusion unmodeled.
            let cc_free = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS)
                & CTHUN_CANNOT_CAST_SPELL_MASK
                == 0;
            if cc_free
                && let Some(target) = self.select_random_hostile(guid)
                && self.do_cast_spell_if_can(
                    guid,
                    CTHUN_SPELL_GREEN_EYE_BEAM,
                    CastTarget::Unit(target),
                )
                && let Some(s) = self.giant_eye_state_mut(guid)
            {
                s.is_casting = true;
                s.beam_timer_ms = CTHUN_GIANT_EYE_BEAM_CD_MS;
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

    /// `flesh_tentacle_reset`.
    pub(super) fn flesh_tentacle_reset(&mut self, guid: ObjectGuid) {
        self.cthun_tentacle_base_reset(guid);
    }

    /// `flesh_tentacle_update`.
    pub(super) fn flesh_tentacle_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        self.cthun_update_melee(guid, true);
    }

    fn eye_of_cthun_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EyeOfCthunAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::EyeOfCthun(s)) => Some(s),
            _ => None,
        })
    }

    /// `eye_of_cthun_reset`.
    pub(super) fn eye_of_cthun_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.eye_of_cthun_state_mut(guid) {
            s.phase = CTHUN_EYE_PHASE_GREEN_BEAM;
            s.eye_beam_cooldown_ms = CTHUN_P1_GREEN_BEAM_CD_MS;
            s.green_beam_phase_timer_ms = CTHUN_GREEN_BEAM_PHASE_MS;
            s.already_pulled = false;
        }
        // Eye reset : unflag plus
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

    /// `eye_of_cthun_pull` (; called from the body `AttackStart`).
    fn eye_of_cthun_pull(&mut self, guid: ObjectGuid, puller: ObjectGuid) {
        // `m_creature->SetFactionTemporary(14)` (`boss_cthun.cpp:1002`,
        // default `TEMPFACTION_ALL` arm) via the S6 temporary-faction
        // stage.
        self.set_faction_temporary(guid, 14, crate::state::TEMPFACTION_ALL);
        if let Some(s) = self.eye_of_cthun_state_mut(guid) {
            s.already_pulled = true;
        }
        self.eye_of_cthun_cast_green_beam(guid, puller);
    }

    /// `eye_of_cthun_aggro`: delegate to the body.
    pub(super) fn eye_of_cthun_aggro(&mut self, guid: ObjectGuid, puller: ObjectGuid) {
        if !self.ai_in_combat(guid) {
            if let Some(body) = self.find_creature_by_entry(AQ40_NPC_CTHUN) {
                self.attack_start(body, puller);
            }
        }
    }

    /// `eye_of_cthun_attack_start` override : no-op.
    #[allow(clippy::unused_self)]
    pub(super) fn eye_of_cthun_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    /// `eye_of_cthun_cast_green_beam`.
    fn eye_of_cthun_cast_green_beam(&mut self, guid: ObjectGuid, target: ObjectGuid) -> bool {
        if self.do_cast_spell_if_can(guid, CTHUN_SPELL_GREEN_EYE_BEAM, CastTarget::Unit(target)) {
            // `set_target_guid`.
            self.bot_set_target(guid, target);
            if let Some(s) = self.eye_of_cthun_state_mut(guid) {
                s.eye_beam_cooldown_ms = CTHUN_P1_GREEN_BEAM_CD_MS;
            }
            return true;
        }
        false
    }

    /// `eye_of_cthun_update_green_beam` (;
    /// `USE_POSTFIX_PRENERF_PULL_LOGIC` defined).
    fn eye_of_cthun_update_green_beam(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Proven equivalent (S19b, `boss_cthun.cpp:1120-1121`):
        // `RemoveAurasDueToSpell(FREEZE_ANIMATION)` guarded on presence is
        // the unconditional strip — removal is a no-op when absent.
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

    /// `eye_of_cthun_enter_dark_glare`.
    fn eye_of_cthun_enter_dark_glare(&mut self, guid: ObjectGuid) -> bool {
        // `InterruptNonMeleeSpells(false)`.
        self.interrupt_non_melee_spells(guid, false, 0);
        // `SelectAttackingTarget(RANDOM, 0)`.
        let Some(target) = self.select_random_hostile(guid) else {
            return false;
        };
        // `DoStopAttack` ; face + clear.
        self.attack_stop(guid);
        self.set_facing_to_object(guid, target);
        if self.do_cast_spell_if_can(guid, CTHUN_SPELL_ROTATE_TRIGGER, CastTarget::SelfCast) {
            self.aq_triggered_cast(guid, CTHUN_SPELL_FREEZE_ANIMATION, CastTarget::SelfCast);
            // `set_target_guid(ObjectGuid)`.
            self.bot_set_target(guid, ObjectGuid::EMPTY);
            return true;
        }
        false
    }

    /// `eye_of_cthun_remove_glare_spells`.
    fn eye_of_cthun_remove_glare_spells(&mut self, guid: ObjectGuid) {
        // Removes whichever rotate aura is present.
        self.remove_auras_due_to_spell(guid, CTHUN_SPELL_ROTATE_NEGATIVE_360);
        self.remove_auras_due_to_spell(guid, CTHUN_SPELL_ROTATE_POSITIVE_360);
    }

    /// `eye_of_cthun_update`.
    pub(super) fn eye_of_cthun_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let pulled = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::EyeOfCthun(s)) if s.already_pulled),
        );
        if !pulled {
            // `set_target_guid(0)`.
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

    /// `cthun_attack_start` override (;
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

    /// `cthun_despawn_all_tentacles`.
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
        // Recorded deviation (S19b, `boss_cthun.cpp:469-500`): per-tentacle
        // `DespawnPortal` child-first ordering needs the tentacle→portal
        // child links (no helper). The sweep above already covers every
        // portal entry, so only the child-first ordering stays open.
        for g in dead {
            self.despawn_creature_now(g, 0);
        }
    }

    /// `cthun_just_reached_home`.
    pub(super) fn cthun_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.aq40_set_data(AQ40_TYPE_CTHUN, AQ40_FAIL);
    }

    /// `cthun_reset`.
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
        // Reset visibility dance (`boss_cthun.cpp:1336-1360`, S19b): OFF +
        // interrupt, VULNERABLE + TRANSFORM strips, flag writes, then ON +
        // full heal. `DeMorph` stays a recorded deviation (no morph seam;
        // the visibility dance covers the burrowed-model swap). The ctor
        // `DoSpawnCreature` (`MOB_CTHUN_PORTAL`) is NOT repeated here
        // (ctor runs once; Reset runs per evade).
        self.set_visibility(guid, UnitVisibility::Off);
        self.interrupt_non_melee_spells(guid, false, 0);
        self.remove_auras_due_to_spell(guid, CTHUN_SPELL_VULNERABLE);
        self.remove_auras_due_to_spell(guid, CTHUN_SPELL_TRANSFORM);
        let _ = self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            CTHUN_UNIT_FLAG_NOT_SELECTABLE | CTHUN_UNIT_FLAG_SPAWNING,
        );
        self.set_visibility(guid, UnitVisibility::On);
        if self.unit_is_alive(guid) {
            let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
        }
        // Skips the eye check while a wipe respawn is pending.
        let wipe = self
            .cthun_state_mut(guid)
            .map_or(0, |s| s.wipe_respawn_eye_timer_ms);
        if wipe == 0 {
            self.cthun_check_respawn_eye(guid);
        }
        self.cthun_despawn_all_tentacles(guid);
    }

    /// `cthun_check_respawn_eye`.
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
            // Eye `ForcedDespawn` when the body is dead :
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
                // `Respawn` + eye `Reset`.
                self.respawn_creature(eye);
                self.creature_script_reset(eye);
            }
        } else {
            // `DoSpawnCreature(NPC_EYE_OF_C_THUN, ...)` with orientation
            // 3.44 via the summon approximation below:
            let me = self.unit_position(guid).unwrap_or_default();
            if let Some(created) = self.summon_creature(
                CTHUN_NPC_EYE_OF_CTHUN,
                Position::new(me.x, me.y, me.z, 3.44),
                guid,
                CTHUN_TEMPSUMMON_CORPSE_TIMED,
                CTHUN_EYE_DEAD_TO_BODY_EMERGE_MS,
            ) {
                // Spawns `NPC_EYE_OF_C_THUN` (the eye guid is tracked
                // for the phase transitions even though the summon needs a
                // script-bound entry, see unresolved):
                if let Some(s) = self.cthun_state_mut(guid) {
                    s.eye_guid = created;
                }
            }
        }
    }

    /// `cthun_summoned_creature_just_died`.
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

    /// `cthun_just_summoned`.
    pub(super) fn cthun_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(CTHUN_MOB_FLESH_TENTACLE) {
            return;
        }
        if let Some(s) = self.cthun_state_mut(guid) {
            s.flesh_tentacles.push(created);
        }
    }

    /// `cthun_summoned_creature_despawn`.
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
            // Transition : unflag plus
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

    /// `cthun_just_died`.
    pub(super) fn cthun_just_died(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.cthun_state_mut(guid) {
            s.phase = CTHUN_PHASE_DONE;
        }
        self.aq40_set_data(AQ40_TYPE_CTHUN, DONE);
        self.cthun_despawn_all_tentacles(guid);
    }

    /// `cthun_restart_unvulnerable_phase`.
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

    /// `cthun_unit_should_pull` (`boss_cthun.cpp:1570`): Z
    /// band around 100, 3D center distance under 95yd, and
    /// a clear line of sight. Bounding radii are excluded
    /// (see the family module docs).
    fn cthun_unit_should_pull(&mut self, guid: ObjectGuid, unit: ObjectGuid) -> bool {
        let (Some(a), Some(b)) = (self.unit_position(guid), self.unit_position(unit)) else {
            return false;
        };
        (b.z - 100.0).abs() < 10.0
            && crate::visibility::dist3d(a, b) < 95.0
            && self.object_los_clear(guid, unit)
    }

    /// `cthun_aggro_radius`.
    fn cthun_aggro_radius(&mut self, guid: ObjectGuid) -> bool {
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for p in players {
            if self.unit_is_alive(p) && self.cthun_unit_should_pull(guid, p) {
                self.cthun_attack_start(guid, p);
                return true;
            }
            // Pet branch : the owner's pet pulls too,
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

    /// `CheckIfAllDead` (`boss_cthun.cpp:1610-1619`): with no hostile
    /// target left, kill the stomach-listed players, then leave combat.
    /// (`SelectRandomAliveNotStomach`: stomach exclusion unmodeled.)
    fn cthun_check_if_all_dead(&mut self, guid: ObjectGuid) -> bool {
        if self.select_random_hostile(guid).is_none() {
            // `KillPlayersInStomach` (`instance_temple_of_ahnqiraj.cpp:649`,
            // god-mode carve-out unmodeled per the helper docs) always
            // drains the list; evade is the `OnLeaveCombat` arm.
            if self.aq40_kill_players_in_stomach() {
                self.enter_evade_mode(guid);
                return true;
            }
        }
        false
    }

    /// `cthun_spawn_tentacle_if_ready`.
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
                // `GetRandomPoint(0.5)` (`boss_cthun.cpp:1819`): roll
                // around the target, falling back on-target.
                let pos = self
                    .unit_position(target)
                    .and_then(|t| self.random_point(t, 0.5))
                    .or_else(|| self.unit_position(target))
                    .unwrap_or_default();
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

    /// `cthun_spawn_eye_tentacles`.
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

    /// `cthun_update_tentacles_p1`.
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

    /// `cthun_update_tentacles_p2`.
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

    /// `cthun_spawn_flesh_tentacles`.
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

    /// `cthun_update_stomach_grab`.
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
                // `UpdateStomachGrab` (`boss_cthun.cpp:1723-1745`):
                // `DoTeleportPlayer` motion half (`ScriptedAI.cpp:106-117`,
                // player-only same-map teleport) to `stomachPortPosition`
                // (`:90`).
                if target.is_player() {
                    // `stomachPortPosition` (`boss_cthun.cpp:90`).
                    let stomach = Position::new(-8_562.0, 2_037.0, -96.0, 5.05);
                    self.teleport_player_in_map(target, stomach);
                    // `RemoveAurasDueToSpell(MOUTH_TENTACLE)` (`:1733`,
                    // S19b).
                    self.remove_auras_due_to_spell(target, CTHUN_SPELL_MOUTH_TENTACLE);
                    // `AddPlayerToStomach` (`boss_cthun.cpp:1735`)
                    // via the existing instance helper
                    // (`cai_states.rs`); oracle order (teleport,
                    // strip, list-add) kept.
                    self.aq40_add_player_to_stomach(target);
                    // Eye-tentacle Mind Flay channels on the grabbed victim
                    // break when the victim leaves (S19b).
                    let eyes: Vec<ObjectGuid> = self
                        .creatures
                        .iter()
                        .filter(|(_, c)| c.info.entry == CTHUN_MOB_EYE_TENTACLE)
                        .map(|(g, _)| *g)
                        .collect();
                    for eye in eyes {
                        if self.bot_casting_spell(eye) == Some(CTHUN_SPELL_MIND_FLAY) {
                            self.interrupt_non_melee_spells(eye, false, 0);
                        }
                    }
                }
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
                // Victim `InterruptNonMeleeSpells(false)` ; the victim-cast
                // MOUTH_TENTACLE channeled by the body (`boss_cthun.cpp:1752`,
                // S19b) stays a recorded deviation — no victim-as-caster
                // seam — so the port timer below is the grab arm.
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

    /// `cthun_update_transition_phase`.
    fn cthun_update_transition_phase(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.cthun_update_tentacles_p2(guid, diff_ms);
        self.cthun_update_stomach_grab(guid, diff_ms);
        let emerge = self.cthun_state_mut(guid).map_or(0, |s| s.emerge_timer_ms);
        if emerge < diff_ms {
            // Emerge.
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

    /// `cthun_update_invulnerable_phase`.
    fn cthun_update_invulnerable_phase(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let empty = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Cthun(s)) if s.flesh_tentacles.is_empty())
        });
        if empty {
            if let Some(s) = self.cthun_state_mut(guid) {
                s.weakness_timer_ms = CTHUN_WEAKNESS_DURATION_MS;
            }
            self.do_script_text(CTHUN_EMOTE_WEAKENED, guid, None, -1);
            // Grabbed-player release.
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

    /// `cthun_update_weakened_phase`.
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

    /// `cthun_update` (;
    /// `USE_POSTFIX_PRENERF_PULL_LOGIC` defined).
    #[allow(clippy::match_same_arms)]
    /// Wipe eye-respawn delay + pull/wipe gate: returns whether the
    /// phase arms below should run.
    fn cthun_update_encounter_gate(&mut self, guid: ObjectGuid, diff_ms: u32) -> bool {
        // Wipe eye-respawn delay (mixed saturating/plain dec).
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
            // Wipe arm (`boss_cthun.cpp:1459-1465`, S19b): with no live
            // player outside the transition pair, the pull drops, the eye
            // re-arms on a 5 s timer, and the body evades (reset runs
            // through `cthun_reset`, as the oracle routes evade to Reset).
            let phase = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Cthun(s)) => Some(s.phase),
                    _ => None,
                })
                .unwrap_or(CTHUN_PHASE_DONE);
            let anyone = self.players.keys().copied().any(|p| self.unit_is_alive(p));
            if !anyone && phase != CTHUN_PHASE_TRANSITION && phase != CTHUN_PHASE_PRE_TRANSITION {
                if let Some(s) = self.cthun_state_mut(guid) {
                    s.in_progress = false;
                    s.wipe_respawn_eye_timer_ms = 5000;
                }
                self.enter_evade_mode(guid);
                self.cthun_reset(guid);
                return false;
            }
            true
        } else {
            // Pull gate (`boss_cthun.cpp:1446-1454`, S19b): the aggro radius
            // waits while an eye wipe-respawn is pending.
            if wipe == 0 && self.cthun_aggro_radius(guid) {
                if let Some(s) = self.cthun_state_mut(guid) {
                    s.in_progress = true;
                }
                true
            } else {
                false
            }
        }
    }

    pub(super) fn cthun_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.unit_is_alive(guid) {
            return;
        }
        if !self.cthun_update_encounter_gate(guid, diff_ms) {
            return;
        }
        // Delayed zone-combat entry (; `<`).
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
        // `set_target_guid(0)`.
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

    /// `AI_QirajiMindslayer::Reset`.
    pub(super) fn qiraji_mindslayer_reset(&mut self, guid: ObjectGuid) {
        let flay = self.rng.urand(12_000, 15_000);
        if let Some(s) = self.qiraji_mindslayer_state_mut(guid) {
            s.insanity_timer_ms = 10_000;
            s.mind_blast_timer_ms = 5000;
            s.mind_flay_timer_ms = flay;
        }
    }

    /// `AI_QirajiMindslayer::JustDied`.
    pub(super) fn qiraji_mindslayer_just_died(&mut self, guid: ObjectGuid) {
        // Closest live player, any distance.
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
        // `CF_TRIGGERED | CF_INTERRUPT_PREVIOUS` : triggered
        // shape, interrupt-previous unmodeled.
        if let Some((closest, _)) = best {
            self.aq_triggered_cast(guid, MINDSLAYER_SPELL_MANABURN, CastTarget::Unit(closest));
        }
    }

    /// `AI_QirajiMindslayer::UpdateAI`.
    pub(super) fn qiraji_mindslayer_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Skips the hostile-target check while channeling.
        if self.bot_casting_spell(guid).is_none() {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
        }
        // Mind Flay (random, spell 26044 + PLAYER + LOS).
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
        // Mind Blast (top aggro, spell 26048 + PLAYER + LOS).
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
        // Insanity (random, spell 26079 + PLAYER + LOS).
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
    /// `ouro_scarab_update`.
    pub(super) fn ouro_scarab_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Melees without a hostile-target check ; swings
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

#[cfg(test)]
mod s6b_cthun_all_dead_tests {
    //! S6b: `CheckIfAllDead` drains the stomach list and evades when no
    //! hostile target remains (oracle `boss_cthun.cpp:1610-1619`).
    use std::sync::Arc;

    use mangos_guid::ObjectGuid;
    use mangos_movement::movement_info::Position;
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

    use crate::WorldRng;
    use crate::content::InstanceState;
    use crate::map::{Map, MapConfig};
    use crate::stores::WorldStores;

    use super::AQ40_NPC_CTHUN;

    fn fixture() -> (Map, ObjectGuid) {
        let mut stores = WorldStores::empty();
        stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
            entry: AQ40_NPC_CTHUN,
            faction: 14,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            detection_range: 25.0,
            level_min: 60,
            level_max: 60,
            inhabit_type: 1,
            script_name: "boss_cthun".to_string(),
            ..Default::default()
        }]);
        stores.display_addons =
            DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
                display_id: 100,
                ..Default::default()
            }]);
        let mut map = Map::new(
            0,
            1,
            MapConfig::default(),
            Arc::new(stores),
            WorldRng::from_seed(7),
        );
        map.instance = InstanceState::for_script("instance_temple_of_ahnqiraj");
        let cthun = map
            .summon_creature(
                AQ40_NPC_CTHUN,
                Position::new(0.0, 0.0, 0.0, 0.0),
                ObjectGuid::EMPTY,
                0,
                0,
            )
            .expect("summon cthun");
        map.ensure_ai(cthun);
        (map, cthun)
    }

    /// No hostile target and an empty stomach: the check kills nobody,
    /// drains trivially, evades, and reports done.
    #[test]
    fn check_if_all_dead_evades_on_empty_map() {
        let (mut map, cthun) = fixture();
        assert!(map.cthun_check_if_all_dead(cthun));
        assert!(
            map.ai.get(&cthun).is_some_and(|ai| ai.evading),
            "C'Thun evades after the stomach drain"
        );
        assert!(
            !map.aq40_player_in_stomach(ObjectGuid::EMPTY),
            "empty stomach stays empty"
        );
    }
}
