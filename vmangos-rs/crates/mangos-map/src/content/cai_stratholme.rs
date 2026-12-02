//! Stratholme creature scripts.
//!
//! Lane `cai_stratholme`: per-script consts + state (15 `*Ai` structs) and
//! the `Map` bodies for the Stratholme creature scripts. Shared
//! content-script dispatch (`CreatureScriptAi` variants, `for_script` arms,
//! `creature_script_*` arms) stays in the parent `content` module and routes here.
//!
//! Fork: `vmangos/src/scripts/eastern_kingdoms/eastern_plaguelands/stratholme/`
//! (per-script files cited in the moved census header below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_stratholme (consts + state) =====
// Stratholme CreatureAI transcription (mechanical, VMaNGOS -> vmangos-rs).
// Sources: boss_baroness_anastari.cpp, boss_cannon_master_willey.cpp,
// boss_dathrohan_balnazzar.cpp, boss_magistrate_barthilas.cpp,
// boss_maleki_the_pallid.cpp, boss_nerubenkan.cpp,
// boss_order_of_silver_hand.cpp, boss_postmaster_malown.cpp,
// boss_ramstein_the_gorger.cpp, boss_timmy_the_cruel.cpp, stratholme.cpp.
// Shapes mirror `boss_herod` / `mob_scarlet_trainee` in content.rs:
// per-script state struct + `new`, `impl Map` hook methods named
// `<snake>_<hook>`, `script_combat_drive` head, `do_cast_spell_if_can`
// casts, `do_script_text(id, guid, None, -1)`.
// Reused from content.rs (NOT redefined): DONE, IN_PROGRESS, GO_STATE_READY,
// GO_STATE_ACTIVE, STRAT_TYPE_BARONESS/NERUB/PALLID/RAMSTEIN/CRISTAL_DIE/
// CRISTAL_ALL_DIE/SH_QUEST/SH_CATHELA/SH_GREGOR/SH_NEMAS/SH_VICAR/SH_AELMAR,
// STRAT_FAIL, STRAT_SPECIAL, STRAT_TEMPSUMMON_DEAD_DESPAWN,
// TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT, STRAT_UNIT_FLAG_SPAWNING,
// STRAT_UNIT_FLAG_NOT_SELECTABLE.
// Per-script census {script_name, variant, state, hooks}:
// - boss_baroness_anastari -> BaronessAnastari, BaronessAnastariAi,
//   reset/just_died/damage_taken/update.
// - boss_cannon_master_willey -> CannonMasterWilley, CannonMasterWilleyAi,
//   reset/aggro/just_died/just_summoned/enter_evade/update.
// - boss_dathrohan_balnazzar -> DathrohanBalnazzar, DathrohanBalnazzarAi,
//   reset/aggro/just_died/update.
// - boss_magistrate_barthilas -> MagistrateBarthilas, MagistrateBarthilasAi,
//   reset/move_in_line_of_sight/just_died/update.
// - boss_maleki_the_pallid -> MalekiThePallid, MalekiThePallidAi,
//   reset/just_died/update.
// - boss_nerubenkan -> Nerubenkan, NerubenkanAi, reset/just_died/update.
// - boss_silver_hand_bosses -> SilverHandBosses, SilverHandBossesAi,
//   reset/just_died/update.
// - boss_postmaster_malown -> PostmasterMalown, PostmasterMalownAi,
//   reset/aggro/killed_unit/update.
// - boss_ramstein_the_gorger -> RamsteinTheGorger, RamsteinTheGorgerAi,
//   reset/aggro/just_died/update.
// - boss_timmy_the_cruel -> TimmyTheCruel, TimmyTheCruelAi,
//   reset/update/corpse_removed(N).
// - npc_crimson_guardsman -> CrimsonGuardsman, CrimsonGuardsmanAi,
//   reset/just_died/update.
// - mob_freed_soul -> FreedSoul, STATELESS, reset.
// - mob_restless_soul -> RestlessSoul, RestlessSoulAi,
//   reset/spell_hit/just_summoned/just_died/update.
// - mobs_spectral_ghostly_citizen -> SpectralGhostlyCitizen,
//   SpectralGhostlyCitizenAi,
//   reset/spell_hit/just_died/update/receive_emote(N).
// - mobs_cristal_zuggurat -> CristalZiggurat, CristalZigguratAi,
//   reset/just_died/update.
// - mobs_rat_pestifere -> RatPestifere, RatPestifereAi,
//   reset/receive_emote(N)/update (fork AddSC commented out).
// (N) = transcribed, needs new dispatcher (see unresolved).

// ---- `boss_baroness_anastari` (`boss_baroness_anastari.cpp`) ----
const ANASTARI_SPELL_BANSHEEWAIL: u32 = 16_565;
const ANASTARI_SPELL_BANSHEECURSE: u32 = 16_867;
const ANASTARI_SPELL_SILENCE: u32 = 18_327;
const ANASTARI_SPELL_POSSESS: u32 = 17_244;

/// `boss_baroness_anastariAI` state (fork member order; `old_Position`
/// folds into `old_position`, `Position_memorized` into
/// `position_memorized`). Fork arrays are `[10]` but only indexes `0..5`
/// are ever touched.
pub(crate) struct BaronessAnastariAi {
    banshee_wail_timer_ms: u32,
    banshee_curse_timer_ms: u32,
    silence_timer_ms: u32,
    possess_timer_ms: u32,
    check_possess_timer_ms: u32,
    possessed_player: ObjectGuid,
    possessed: bool,
    position_memorized: bool,
    player_guids: [ObjectGuid; 10],
    player_aggro: [f32; 10],
    old_position: Position,
    player_health_pct: f32,
}

impl BaronessAnastariAi {
    pub(super) fn new() -> Self {
        Self {
            banshee_wail_timer_ms: 0,
            banshee_curse_timer_ms: 0,
            silence_timer_ms: 0,
            possess_timer_ms: 0,
            check_possess_timer_ms: 0,
            possessed_player: ObjectGuid::EMPTY,
            possessed: false,
            position_memorized: false,
            player_guids: [ObjectGuid::EMPTY; 10],
            player_aggro: [0.0; 10],
            old_position: Position::default(),
            player_health_pct: 0.0,
        }
    }
}

// ---- `boss_cannon_master_willey` (`boss_cannon_master_willey.cpp`) ----
const WILLEY_SPELL_KNOCK_AWAY: u32 = 10_101;
const WILLEY_SPELL_PUMMEL: u32 = 15_615;
const WILLEY_SPELL_SHOOT: u32 = 20_463;
const WILLEY_NPC_CRIMSON_RIFLEMAN: u32 = 11_054;
const WILLEY_GO_WILLEY_GATE: u32 = 175_969;
const WILLEY_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;

/// `boss_cannon_master_willeyAI` state (fork member order).
pub(crate) struct CannonMasterWilleyAi {
    in_melee: bool,
    knock_away_timer_ms: u32,
    pummel_timer_ms: u32,
    shoot_timer_ms: u32,
    summon_rifleman_timer_ms: u32,
}

impl CannonMasterWilleyAi {
    pub(super) fn new() -> Self {
        Self {
            in_melee: true,
            knock_away_timer_ms: 0,
            pummel_timer_ms: 0,
            shoot_timer_ms: 0,
            summon_rifleman_timer_ms: 0,
        }
    }
}

// ---- `boss_dathrohan_balnazzar` (`boss_dathrohan_balnazzar.cpp`) ----
const DATHROHAN_SPELL_CRUSADERS_HAMMER: u32 = 17_286;
const DATHROHAN_SPELL_CRUSADER_STRIKE: u32 = 17_281;
const DATHROHAN_SPELL_HOLY_STRIKE: u32 = 17_284;
const DATHROHAN_SPELL_BALNAZZAR_TRANSFORM: u32 = 17_288;
const DATHROHAN_SPELL_SHADOWSHOCK: u32 = 17_399;
const DATHROHAN_SPELL_MINDBLAST: u32 = 17_287;
const DATHROHAN_SPELL_PSYCHIC_SCREAM: u32 = 13_704;
const DATHROHAN_SPELL_SLEEP: u32 = 12_098;
const DATHROHAN_SPELL_MINDCONTROL: u32 = 17_405;
// `NPC_DATHROHAN` (10812) / `NPC_BALNAZZAR` (10813, cpp 44-45) are only
// used by the unmodeled `UpdateEntry` arms; see the NEEDS comments.
const DATHROHAN_NPC_SKEL_BERSERKER: u32 = 10_391;
const DATHROHAN_NPC_SKEL_GUARDIAN: u32 = 10_390;
const DATHROHAN_SAY_AGGRO: i32 = 6441;
const DATHROHAN_SAY_TRANSFORM: i32 = 6447;
const DATHROHAN_SAY_DEATH: i32 = 6442;
// Reuses `STRAT_TEMPSUMMON_DEAD_DESPAWN` (= 7) from content.rs.
/// `m_aSummonPoint` (cpp 60-100): 32 post-death summon spots.
const DATHROHAN_SUMMON_POINTS: [(f32, f32, f32, f32); 32] = [
    (3444.156, -3090.626, 135.002, 2.24),
    (3449.123, -3087.009, 135.002, 2.24),
    (3446.246, -3093.466, 135.002, 2.24),
    (3451.16, -3089.904, 135.002, 2.24),
    (3457.995, -3080.916, 135.002, 3.784),
    (3454.302, -3076.33, 135.002, 3.784),
    (3460.975, -3078.901, 135.002, 3.784),
    (3457.338, -3073.979, 135.002, 3.784),
    (3479.995, -3062.916, 135.002, 3.784),
    (3476.302, -3058.33, 135.002, 3.784),
    (3482.975, -3060.901, 135.002, 3.784),
    (3479.338, -3055.979, 135.002, 3.784),
    (3501.995, -3074.916, 134.997, 3.784),
    (3498.302, -3070.33, 134.997, 3.784),
    (3504.975, -3072.901, 134.997, 3.784),
    (3501.338, -3067.979, 134.997, 3.784),
    (3530.995, -3053.916, 134.997, 3.784),
    (3527.302, -3049.33, 134.997, 3.784),
    (3533.975, -3051.901, 134.997, 3.784),
    (3530.338, -3046.979, 134.997, 3.784),
    (3559.995, -3065.916, 134.997, 3.784),
    (3556.302, -3061.33, 134.997, 3.784),
    (3562.975, -3063.901, 134.997, 3.784),
    (3559.338, -3058.979, 134.997, 3.784),
    (3591.995, -3085.916, 135.664, 3.784),
    (3588.302, -3081.33, 135.664, 3.784),
    (3594.975, -3083.901, 135.664, 3.784),
    (3591.338, -3078.979, 135.664, 3.784),
    (3624.995, -3091.916, 134.122, 3.784),
    (3621.302, -3087.33, 134.122, 3.784),
    (3627.975, -3089.901, 134.122, 3.784),
    (3624.338, -3084.979, 134.122, 3.784),
];

/// `boss_dathrohan_balnazzarAI` state (fork member order).
pub(crate) struct DathrohanBalnazzarAi {
    crusaders_hammer_timer_ms: u32,
    crusader_strike_timer_ms: u32,
    mind_blast_timer_ms: u32,
    holy_strike_timer_ms: u32,
    shadowshock_timer_ms: u32,
    psychic_scream_timer_ms: u32,
    deep_sleep_timer_ms: u32,
    mind_control_timer_ms: u32,
    transform_timer_ms: u32,
    transformed: bool,
    mind_control_player: ObjectGuid,
    mind_control_aggro: f32,
    sleep_player: ObjectGuid,
    sleep_aggro: f32,
}

impl DathrohanBalnazzarAi {
    pub(super) fn new() -> Self {
        Self {
            crusaders_hammer_timer_ms: 0,
            crusader_strike_timer_ms: 0,
            mind_blast_timer_ms: 0,
            holy_strike_timer_ms: 0,
            shadowshock_timer_ms: 0,
            psychic_scream_timer_ms: 0,
            deep_sleep_timer_ms: 0,
            mind_control_timer_ms: 0,
            transform_timer_ms: 0,
            transformed: false,
            mind_control_player: ObjectGuid::EMPTY,
            mind_control_aggro: 0.0,
            sleep_player: ObjectGuid::EMPTY,
            sleep_aggro: 0.0,
        }
    }
}

// ---- `boss_magistrate_barthilas` (`boss_magistrate_barthilas.cpp`) ----
const BARTHILAS_SPELL_DRAINING_BLOW: u32 = 16_793;
const BARTHILAS_SPELL_CROWD_PUMMEL: u32 = 10_887;
const BARTHILAS_SPELL_MIGHTY_BLOW: u32 = 14_099;
const BARTHILAS_SPELL_FURIOUS_ANGER: u32 = 16_791;
const BARTHILAS_MODEL_NORMAL: u32 = 10_433;
const BARTHILAS_MODEL_HUMAN: u32 = 3637;

/// `boss_magistrate_barthilasAI` state (fork member order).
pub(crate) struct MagistrateBarthilasAi {
    draining_blow_timer_ms: u32,
    crowd_pummel_timer_ms: u32,
    mighty_blow_timer_ms: u32,
    furious_anger_timer_ms: u32,
    anger_count: u32,
}

impl MagistrateBarthilasAi {
    pub(super) fn new() -> Self {
        Self {
            draining_blow_timer_ms: 0,
            crowd_pummel_timer_ms: 0,
            mighty_blow_timer_ms: 0,
            furious_anger_timer_ms: 0,
            anger_count: 0,
        }
    }
}

// Unconditional (non-`IfCan`) self cast used by Barthilas' Furious Anger
// (cpp 65) and the Silver Hand heals (DoCast precedent: `cast_spell`
// with the `do_cast_spell_if_can` options).
fn cai_triggered_cast_options(triggered: bool) -> crate::spells::CastOptions {
    crate::spells::CastOptions {
        triggered,
        skip_known: true,
        ..Default::default()
    }
}

// ---- `boss_maleki_the_pallid` (`boss_maleki_the_pallid.cpp`) ----
const MALEKI_SPELL_FROSTBOLT: u32 = 17_503;
const MALEKI_SPELL_DRAIN_LIFE: u32 = 17_238;
const MALEKI_SPELL_DRAIN_MANA: u32 = 17_243;
const MALEKI_SPELL_ICETOMB: u32 = 16_869;

/// `boss_maleki_the_pallidAI` state (fork member order).
pub(crate) struct MalekiThePallidAi {
    frostbolt_timer_ms: u32,
    ice_tomb_timer_ms: u32,
    drain_timer_ms: u32,
    iced_player: ObjectGuid,
    iced_aggro: f32,
    need_move_closer: bool,
}

impl MalekiThePallidAi {
    pub(super) fn new() -> Self {
        Self {
            frostbolt_timer_ms: 0,
            ice_tomb_timer_ms: 0,
            drain_timer_ms: 0,
            iced_player: ObjectGuid::EMPTY,
            iced_aggro: 0.0,
            need_move_closer: false,
        }
    }
}

// ---- `boss_nerubenkan` (`boss_nerubenkan.cpp`) ----
// `CryptScarab_Timer` (cpp 44) is declared but never read; dropped.
const NERUBENKAN_SPELL_ENCASING_WEBS: u32 = 4962;
const NERUBENKAN_SPELL_PIERCE_ARMOR: u32 = 6016;
// `SPELL_RAISEUNDEADSCARAB` (17235, cpp 29) is defined but never cast;
// dropped.
const NERUBENKAN_NPC_CRYPT_SCARAB: u32 = 10_577;
const NERUBENKAN_NPC_UNDEAD_SCARAB: u32 = 10_876;
// Reuses `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT` (= 4) from content.rs.

/// `boss_nerubenkanAI` state (fork member order).
pub(crate) struct NerubenkanAi {
    encasing_webs_timer_ms: u32,
    pierce_armor_timer_ms: u32,
    raise_undead_scarab_timer_ms: u32,
    webbed_player: ObjectGuid,
    webbed_aggro: f32,
}

impl NerubenkanAi {
    pub(super) fn new() -> Self {
        Self {
            encasing_webs_timer_ms: 0,
            pierce_armor_timer_ms: 0,
            raise_undead_scarab_timer_ms: 0,
            webbed_player: ObjectGuid::EMPTY,
            webbed_aggro: 0.0,
        }
    }
}

// ---- `boss_order_of_silver_hand` (`boss_order_of_silver_hand.cpp`) ----
const SILVER_HAND_ENTRY_GREGOR: u32 = 17_910;
const SILVER_HAND_ENTRY_CATHELA: u32 = 17_911;
const SILVER_HAND_ENTRY_NEMAS: u32 = 17_912;
const SILVER_HAND_ENTRY_AELMAR: u32 = 17_913;
const SILVER_HAND_ENTRY_VICAR: u32 = 17_914;
// `SH_QUEST_CREDIT` (17915, cpp 39) is only used by the killer-credit arm;
// see the NEEDS comment in `silver_hand_just_died`.
const SILVER_HAND_SPELL_HOLY_LIGHT: u32 = 25_263;
const SILVER_HAND_SPELL_DIVINE_SHIELD: u32 = 13_874;

/// `boss_silver_hand_bossesAI` state (fork member order).
pub(crate) struct SilverHandBossesAi {
    holy_light_timer_ms: u32,
    divine_shield_timer_ms: u32,
}

impl SilverHandBossesAi {
    pub(super) fn new() -> Self {
        Self {
            holy_light_timer_ms: 0,
            divine_shield_timer_ms: 0,
        }
    }
}

// ---- `boss_postmaster_malown` (`boss_postmaster_malown.cpp`) ----
const POSTMASTER_SAY_AGGRO: i32 = 6504;
const POSTMASTER_SAY_KILLED: i32 = 6530;
const POSTMASTER_SPELL_WAILING_DEAD: u32 = 7713;
const POSTMASTER_SPELL_BACKHAND: u32 = 6253;
const POSTMASTER_SPELL_CURSE_OF_WEAKNESS: u32 = 8552;
const POSTMASTER_SPELL_CURSE_OF_TONGUES: u32 = 12_889;
const POSTMASTER_SPELL_CALL_OF_THE_GRAVE: u32 = 17_831;

/// `boss_postmaster_malownAI` state (fork member order; `HasYelled` is
/// initialized but never read in the fork, so it is dropped).
#[allow(clippy::struct_field_names)]
pub(crate) struct PostmasterMalownAi {
    wailing_dead_timer_ms: u32,
    backhand_timer_ms: u32,
    curse_of_weakness_timer_ms: u32,
    curse_of_tongues_timer_ms: u32,
    call_of_the_grave_timer_ms: u32,
}

impl PostmasterMalownAi {
    pub(super) fn new() -> Self {
        Self {
            wailing_dead_timer_ms: 0,
            backhand_timer_ms: 0,
            curse_of_weakness_timer_ms: 0,
            curse_of_tongues_timer_ms: 0,
            call_of_the_grave_timer_ms: 0,
        }
    }
}

// ---- `boss_ramstein_the_gorger` (`boss_ramstein_the_gorger.cpp`) ----
const RAMSTEIN_SPELL_TRAMPLE: u32 = 5568;
const RAMSTEIN_SPELL_KNOCKOUT: u32 = 17_307;

/// `boss_ramstein_the_gorgerAI` state (fork member order).
pub(crate) struct RamsteinTheGorgerAi {
    trample_timer_ms: u32,
    knockout_timer_ms: u32,
    engaged: bool,
}

impl RamsteinTheGorgerAi {
    pub(super) fn new() -> Self {
        Self {
            trample_timer_ms: 0,
            knockout_timer_ms: 0,
            engaged: false,
        }
    }
}

// ---- `boss_timmy_the_cruel` (`boss_timmy_the_cruel.cpp`) ----
const TIMMY_SAY_SPAWN: i32 = 6150;
const TIMMY_SPELL_RAVENOUS_CLAW: u32 = 17_470;
pub(crate) const TIMMY_SPELL_ENRAGE: u32 = 8599;
const TIMMY_ENTRY: u32 = 10_808;
// Reused by `npc_crimson_guardsman` (same file) for the spawn yell; noted
// there.

/// `boss_timmy_the_cruelAI` state (fork member order).
pub(crate) struct TimmyTheCruelAi {
    ravenous_claw_timer_ms: u32,
}

impl TimmyTheCruelAi {
    pub(super) fn new() -> Self {
        Self {
            ravenous_claw_timer_ms: 0,
        }
    }
}

/// `npc_crimson_guardsmanAI` state (fork member order).
pub(crate) struct CrimsonGuardsmanAi {
    has_fled: bool,
    is_timmy_spawner: bool,
    disarm_timer_ms: u32,
    shield_bash_timer_ms: u32,
    shield_charge_timer_ms: u32,
}

impl CrimsonGuardsmanAi {
    pub(super) fn new() -> Self {
        Self {
            has_fled: false,
            is_timmy_spawner: false,
            disarm_timer_ms: 0,
            shield_bash_timer_ms: 0,
            shield_charge_timer_ms: 0,
        }
    }
}

// Fork magic spell numbers (cpp 122/130/138).
const GUARDSMAN_SPELL_DISARM: u32 = 6713;
const GUARDSMAN_SPELL_SHIELD_BASH: u32 = 11_972;
const GUARDSMAN_SPELL_SHIELD_CHARGE: u32 = 15_749;
const GUARDSMAN_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;
// `GetDBTableGUIDLow() == 54070` marks the Timmy spawner (cpp 73).
const GUARDSMAN_TIMMY_SPAWNER_DB_GUID: u32 = 54_070;
/// Viewing-room trigger student (`boss_vectus.cpp:236`).
pub(crate) const STUDENT_TRIGGER_DB_GUID: u32 = 48_949;
const GUARDSMAN_TIMMY_POS: (f32, f32, f32, f32) = (3614.7, -3187.64, 131.406, 0.0);

// ---- `stratholme.cpp` mobs ----
// `mob_freed_soul` (`mob_freed_soulAI`, cpp 73-83) is stateless: Reset only
// says a random text. `PickRandomValue` is `spell_rng().irand`.
//
// `mob_restless_soul` (`mob_restless_soulAI`, cpp 97-151):
const RESTLESS_SOUL_SPELL_EGAN_BLASTER: u32 = 17_368;
const RESTLESS_SOUL_SPELL_SOUL_FREED: u32 = 17_370;
// `QUEST_RESTLESS_SOUL` (5282, cpp 94) is only used by the missing
// quest-status gate; see the NEEDS comment in `restless_soul_spell_hit`.
const RESTLESS_SOUL_ENTRY_RESTLESS: u32 = 11_122;
const RESTLESS_SOUL_ENTRY_FREED: u32 = 11_136;
const RESTLESS_SOUL_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
// `PET_FOLLOW_DIST/ANGLE` (Pet.h: `2.0f`, `M_PI_F / 2.0f`) are only used by
// the unmodeled `MoveFollow`; see the NEEDS comment in
// `restless_soul_just_summoned`.

/// `mob_restless_soulAI` state (fork member order).
pub(crate) struct RestlessSoulAi {
    tagger: ObjectGuid,
    die_timer_ms: u32,
    tagged: bool,
}

impl RestlessSoulAi {
    pub(super) fn new() -> Self {
        Self {
            tagger: ObjectGuid::EMPTY,
            die_timer_ms: 0,
            tagged: false,
        }
    }
}

// `mobs_spectral_ghostly_citizen` (`mobs_spectral_ghostly_citizenAI`, cpp
// 166-262):
const SPECTRAL_SPELL_HAUNTING_PHANTOM: u32 = 16_336;
const SPECTRAL_SPELL_SLAP: u32 = 6754;
const SPECTRAL_TEMPSUMMON_CORPSE_DESPAWN: u32 = 5;
// Reuses `RESTLESS_SOUL_ENTRY_RESTLESS` (= 11122, same file).
// `TextEmotes` (SharedDefines.h): dance 34, rude 77, wave 101, bow 17,
// kiss 58. `Emotes`: state-dance 10, oneshot-rude 14, oneshot-wave 3,
// oneshot-bow 2, oneshot-flex 23.
const SPECTRAL_TEXTEMOTE_DANCE: u32 = 34;
const SPECTRAL_TEXTEMOTE_RUDE: u32 = 77;
const SPECTRAL_TEXTEMOTE_WAVE: u32 = 101;
const SPECTRAL_TEXTEMOTE_BOW: u32 = 17;
const SPECTRAL_TEXTEMOTE_KISS: u32 = 58;
const SPECTRAL_EMOTE_STATE_DANCE: u32 = 10;
const SPECTRAL_EMOTE_ONESHOT_RUDE: u32 = 14;
const SPECTRAL_EMOTE_ONESHOT_WAVE: u32 = 3;
const SPECTRAL_EMOTE_ONESHOT_BOW: u32 = 2;
const SPECTRAL_EMOTE_ONESHOT_FLEX: u32 = 23;

// `mobs_cristal_zuggurat` (`mobs_cristal_zugguratAI`, cpp 270-329):
const CRISTAL_SAY_CRYSTAL_DESTROYED: i32 = 6527;
const CRISTAL_SAY_ALL_CRYSTALS_DESTROYED: i32 = 6289;
const CRISTAL_NPC_ACOLYTE: u32 = 10_399;
const CRISTAL_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;

/// `mobs_spectral_ghostly_citizenAI` state (fork member order;
/// `hasEvadedOnce` is ctor-only, so `reset` does not touch it).
pub(crate) struct SpectralGhostlyCitizenAi {
    die_timer_ms: u32,
    haunting_timer_ms: u32,
    tagged: bool,
    has_evaded_once: bool,
}

impl SpectralGhostlyCitizenAi {
    pub(super) fn new() -> Self {
        Self {
            die_timer_ms: 0,
            haunting_timer_ms: 0,
            tagged: false,
            has_evaded_once: false,
        }
    }
}

/// `mobs_cristal_zugguratAI` state (fork member order; `Reset` is empty).
pub(crate) struct CristalZigguratAi {
    update_timer_ms: u32,
    acolytes: Vec<ObjectGuid>,
}

impl CristalZigguratAi {
    pub(super) fn new() -> Self {
        Self {
            update_timer_ms: 2000,
            acolytes: Vec::new(),
        }
    }
}

// `mobs_rat_pestifere` (`AI_mobs_rat_pestifere`, cpp 337-592): the fork
// `AddSC` registration is commented out (cpp 710-715), so no script name
// ever binds this AI; transcribed for completeness, marked unregistered in
// unresolved.
const RAT_DISPLAY_ID: u32 = 1418;

/// `AI_mobs_rat_pestifere` state. `m_xDest/m_yDest/m_zDest` and
/// `m_xOrigine/m_yOrigine/m_zOrigine` belong to the unmodeled `Deplacement`
/// engine (see unresolved) and are dropped.
pub(crate) struct RatPestifereAi {
    id_rat: u32,
    mvt_id: u32,
    mvt_timer_ms: u32,
}

impl RatPestifereAi {
    pub(super) fn new() -> Self {
        Self {
            id_rat: 0,
            mvt_id: 0,
            mvt_timer_ms: 0,
        }
    }
}

/// Rat waypoint `(id, step) -> (x, y, z)` (cpp 414-585). `m_mvt_id` starts
/// at 0 and no arm matches step 0, so the fork never advances (quirk
/// preserved).
fn rat_next_waypoint(id_rat: u32, mvt_id: u32) -> Option<(f32, f32, f32)> {
    match (id_rat, mvt_id) {
        (1, 1) => Some((3631.9, -3330.0, 123.7)),
        (1, 2) => Some((3629.8, -3331.2, 123.2)),
        (1, 3) => Some((3619.5, -3332.9, 123.5)),
        (1, 4) => Some((3617.3, -3331.8, 123.7)),
        (1, 5) => Some((3615.7, -3329.3, 123.8)),
        (2, 1) => Some((3631.3, -3330.0, 123.7)),
        (2, 2) => Some((3629.1, -3331.8, 123.1)),
        (2, 3) => Some((3619.5, -3333.5, 123.5)),
        (2, 4) => Some((2615.5, -3331.5, 123.8)),
        (3, 1) => Some((3632.7, -3330.0, 123.7)),
        (3, 2) => Some((3627.2, -3333.5, 123.0)),
        (3, 3) => Some((3615.2, -3333.5, 123.8)),
        (4, 1) => Some((3631.9, -3341.5, 123.8)),
        (4, 2) => Some((3623.2, -3335.2, 123.1)),
        (4, 3) => Some((3615.2, -3335.2, 123.8)),
        (5, 1) => Some((3632.3, -3341.5, 123.8)),
        (5, 2) => Some((3625.1, -3336.6, 123.4)),
        (5, 3) => Some((3625.1, -3336.6, 124.0)),
        (6, 1) => Some((3632.7, -3341.5, 123.8)),
        (6, 2) => Some((3630.1, -3340.1, 124.3)),
        (6, 3) => Some((3619.0, -337.6, 123.7)),
        (6, 4) => Some((3616.8, -3337.2, 123.9)),
        (6, 5) => Some((3615.1, -3338.1, 124.2)),
        (7, 1) => Some((3613.0, -3337.3, 124.3)),
        (8, 1) => Some((3613.0, -3335.2, 124.0)),
        (9, 1) => Some((3613.0, -3333.7, 123.9)),
        (10, 1) => Some((3613.0, -3331.4, 123.92)),
        _ => None,
    }
}

impl Map {
    fn anastari_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BaronessAnastariAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.anastari_mut())
    }

    /// `boss_baroness_anastariAI::Reset` (cpp 64-91).
    pub(super) fn anastari_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.anastari_state_mut(guid) {
            s.banshee_wail_timer_ms = 1000;
            s.banshee_curse_timer_ms = 11_000;
            s.silence_timer_ms = 13_000;
            s.possess_timer_ms = 20_000;
            s.check_possess_timer_ms = 1000;
            s.player_health_pct = 0.0;
            s.possessed_player = ObjectGuid::EMPTY;
            s.possessed = false;
            s.position_memorized = false;
            s.player_guids = [ObjectGuid::EMPTY; 10];
            s.player_aggro = [0.0; 10];
        }
        // `SetVisibility(VISIBILITY_ON)`.
        self.set_visibility(guid, UnitVisibility::On);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !STRAT_UNIT_FLAG_NOT_SELECTABLE,
        );
        // NEEDS-MAP-HELPER: `ApplySpellImmune(0, IMMUNITY_DAMAGE,
        // SPELL_SCHOOL_MASK_ALL, false)` (no spell-immune helper on `Map`).
        if let Some(pos) = self.unit_position(guid) {
            if let Some(s) = self.anastari_state_mut(guid) {
                s.old_position = Position::new(pos.x, pos.y, pos.z, 0.0);
            }
        }
    }

    /// `boss_baroness_anastariAI::JustDied` (cpp 93-104).
    pub(super) fn anastari_just_died(&mut self, guid: ObjectGuid) {
        self.strat_set_data(STRAT_TYPE_BARONESS, DONE);
        // `SetVisibility(VISIBILITY_ON)`.
        self.set_visibility(guid, UnitVisibility::On);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !STRAT_UNIT_FLAG_NOT_SELECTABLE,
        );
        let guids = self
            .anastari_state_mut(guid)
            .map_or([ObjectGuid::EMPTY; 10], |s| s.player_guids);
        for &target in guids.iter().take(5) {
            if target.is_empty() {
                continue;
            }
            // NEEDS-MAP-HELPER: `RestoreFaction` player arm (creature arm
            // below restores the template faction from `info.faction`).
            if self.creatures.contains_key(&target) || self.players.contains_key(&target) {
                let faction = self.creatures.get(&target).map_or(0, |c| c.info.faction);
                if self.creatures.contains_key(&target) {
                    let _ = self.object_set_field(
                        target,
                        u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                        faction,
                    );
                }
            }
        }
    }

    /// `boss_baroness_anastariAI::DamageTaken` (cpp 105-110; routed via
    /// `creature_script_damage_taken`).
    pub(super) fn anastari_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        let possessed = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.anastari())
            .is_some_and(|s| s.possessed);
        if possessed {
            *damage = 0;
        }
    }

    /// `boss_baroness_anastariAI::UpdateAI` (cpp 111-265).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn anastari_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let possessed = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.anastari())
            .is_some_and(|s| s.possessed);
        if possessed {
            self.anastari_possessed_update(guid, victim, diff_ms);
            return;
        }
        // `if (GetVisibility() != VISIBILITY_ON) SetVisibility(VISIBILITY_ON)`
        // (cpp 164-165).
        if self.get_visibility(guid) != UnitVisibility::On {
            self.set_visibility(guid, UnitVisibility::On);
        }
        // Possess (cpp 167-235): needs 2+ players (TOPAGGRO,1 present),
        // then a random target above 30% health.
        let mut start_possess = false;
        let possess_due = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.anastari())
            .is_some_and(|s| s.possess_timer_ms < diff_ms);
        if possess_due {
            let has_second = self.threat_targets_sorted(guid).get(1).is_some();
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — boss_baroness_anastari.cpp:172.
            let target = if has_second {
                self.select_attacking_target(guid, 0, 0, 0x100)
            } else {
                None
            };
            if let Some(target) = target
                && target.is_player()
                && self.creature_health_percent(target) > 30.0
            {
                start_possess = true;
                if let Some(s) = self.anastari_state_mut(guid) {
                    s.possessed_player = target;
                }
            }
        } else if let Some(s) = self.anastari_state_mut(guid) {
            s.possess_timer_ms -= diff_ms;
        }
        // Fork only `return`s when the possess cast lands (cpp 214-229);
        // otherwise it falls through to the regular spells.
        if start_possess && self.anastari_start_possess(guid) {
            return;
        }
        // BansheeWail (cpp 237-245).
        let wail_due = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.anastari())
            .is_some_and(|s| s.banshee_wail_timer_ms < diff_ms);
        if wail_due {
            if self.do_cast_spell_if_can(guid, ANASTARI_SPELL_BANSHEEWAIL, CastTarget::Unit(victim))
            {
                if let Some(s) = self.anastari_state_mut(guid) {
                    s.banshee_wail_timer_ms = 4000;
                }
            }
        } else if let Some(s) = self.anastari_state_mut(guid) {
            s.banshee_wail_timer_ms = s.banshee_wail_timer_ms.saturating_sub(diff_ms);
        }
        // BansheeCurse (cpp 247-253, `CF_AURA_NOT_PRESENT` unmodeled).
        let curse_due = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.anastari())
            .is_some_and(|s| s.banshee_curse_timer_ms < diff_ms);
        if curse_due {
            if self.do_cast_spell_if_can(
                guid,
                ANASTARI_SPELL_BANSHEECURSE,
                CastTarget::Unit(victim),
            ) {
                if let Some(s) = self.anastari_state_mut(guid) {
                    s.banshee_curse_timer_ms = 18_000;
                }
            }
        } else if let Some(s) = self.anastari_state_mut(guid) {
            s.banshee_curse_timer_ms = s.banshee_curse_timer_ms.saturating_sub(diff_ms);
        }
        // Silence (cpp 255-262).
        let silence_due = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.anastari())
            .is_some_and(|s| s.silence_timer_ms < diff_ms);
        if silence_due {
            if self.do_cast_spell_if_can(guid, ANASTARI_SPELL_SILENCE, CastTarget::SelfCast) {
                let next = self.rng.urand(13_000, 18_000);
                if let Some(s) = self.anastari_state_mut(guid) {
                    s.silence_timer_ms = next;
                }
            }
        } else if let Some(s) = self.anastari_state_mut(guid) {
            s.silence_timer_ms = s.silence_timer_ms.saturating_sub(diff_ms);
        }
    }

    /// Possessed branch of `UpdateAI` (cpp 116-162).
    fn anastari_possessed_update(&mut self, guid: ObjectGuid, _victim: ObjectGuid, diff_ms: u32) {
        let due = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.anastari())
            .is_some_and(|s| s.check_possess_timer_ms < diff_ms);
        if !due {
            if let Some(s) = self.anastari_state_mut(guid) {
                s.check_possess_timer_ms = s.check_possess_timer_ms.saturating_sub(diff_ms);
            }
            return;
        }
        let possessed_player = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.anastari())
            .map_or(ObjectGuid::EMPTY, |s| s.possessed_player);
        let release = if self.players.contains_key(&possessed_player) {
            self.creature_health_percent(possessed_player) < 25.0
                || !self.bot_has_aura(possessed_player, ANASTARI_SPELL_POSSESS)
        } else {
            false
        };
        if !release {
            if let Some(s) = self.anastari_state_mut(guid) {
                s.check_possess_timer_ms = 1000;
            }
            return;
        }
        // End possess (cpp 121-154).
        self.remove_auras_due_to_spell(possessed_player, ANASTARI_SPELL_POSSESS);
        // NEEDS-MAP-HELPER: `RestoreFaction` player arm (see JustDied).
        let old = self.ai.get(&guid).and_then(|ai| ai.anastari()).map_or(
            (Position::default(), 0.0, [ObjectGuid::EMPTY; 10], [0.0; 10]),
            |s| {
                (
                    s.old_position,
                    s.player_health_pct,
                    s.player_guids,
                    s.player_aggro,
                )
            },
        );
        self.teleport_creature_in_map(guid, old.0);
        // Fork `SetHealthPercent(PlayerHealth)` (end-possess restore, cpp 121-154):
        // max health scaled by the saved player-health percent.
        let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_HEALTH),
            (max as f64 * f64::from(old.1) / 100.0) as u32,
        );
        // `SetVisibility(VISIBILITY_ON)`.
        self.set_visibility(guid, UnitVisibility::On);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !STRAT_UNIT_FLAG_NOT_SELECTABLE,
        );
        // NEEDS-MAP-HELPER: `ApplySpellImmune(0, IMMUNITY_DAMAGE,
        // SPELL_SCHOOL_MASK_ALL, false)`.
        for i in 0..5 {
            let target = old.2[i];
            if target.is_empty() {
                continue;
            }
            // Fork `GetUnit` resolves any unit; threat restores for any
            // resolved unit, combat only for live ones.
            let present =
                self.creatures.contains_key(&target) || self.players.contains_key(&target);
            if present {
                self.add_threat(guid, target, old.3[i]);
            }
            if self.unit_is_alive(target) {
                self.enter_combat(guid, target);
            }
        }
        self.attack_start(guid, possessed_player);
        if self.do_cast_spell_if_can(guid, ANASTARI_SPELL_SILENCE, CastTarget::SelfCast) {
            if let Some(s) = self.anastari_state_mut(guid) {
                s.silence_timer_ms = 13_000;
            }
        }
        let next = self.rng.urand(13_000, 18_000);
        if let Some(s) = self.anastari_state_mut(guid) {
            s.possess_timer_ms = next;
            s.possessed = false;
            s.check_possess_timer_ms = 1000;
        }
    }

    /// Possess setup (cpp 168-229). Called with `s.possessed_player` set.
    /// Returns whether the possess cast landed (fork `return`s only then).
    fn anastari_start_possess(&mut self, guid: ObjectGuid) -> bool {
        let target = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.anastari())
            .map_or(ObjectGuid::EMPTY, |s| s.possessed_player);
        // Snapshot the player threat list (cpp 184-198). Fork fills every
        // empty slot per ref (no `break`), so all slots end up holding the
        // first player ref; replicated here.
        let refs: Vec<(ObjectGuid, f32)> = self
            .ai
            .get(&guid)
            .map(|ai| {
                ai.threat
                    .threat_list()
                    .iter()
                    .filter(|r| {
                        r.online() && r.target().is_player() && self.unit_is_alive(r.target())
                    })
                    .map(|r| (r.target(), r.threat()))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(s) = self.anastari_state_mut(guid) {
            s.player_guids = [ObjectGuid::EMPTY; 10];
            s.player_aggro = [0.0; 10];
            for (player, aggro) in refs {
                for i in 0..10 {
                    if s.player_guids[i].is_empty() {
                        s.player_guids[i] = player;
                        s.player_aggro[i] = aggro;
                    }
                }
            }
        }
        let memorized = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.anastari())
            .is_some_and(|s| s.position_memorized);
        if !memorized {
            if let Some(pos) = self.unit_position(guid) {
                let pct = self.creature_health_percent(target);
                if let Some(s) = self.anastari_state_mut(guid) {
                    s.old_position = Position::new(pos.x, pos.y, pos.z, 0.0);
                    s.player_health_pct = pct;
                    s.position_memorized = true;
                }
            }
        }
        // `NearTeleportTo(target->GetPosition())` (cpp 213).
        if let Some(pos) = self.unit_position(target) {
            self.teleport_creature_in_map(guid, pos);
        }
        if self.do_cast_spell_if_can(guid, ANASTARI_SPELL_POSSESS, CastTarget::Unit(target)) {
            // NEEDS-MAP-HELPER: `ApplySpellImmune(0, IMMUNITY_DAMAGE,
            // SPELL_SCHOOL_MASK_ALL, true)`.
            let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                flags | STRAT_UNIT_FLAG_NOT_SELECTABLE,
            );
            // `SetVisibility(VISIBILITY_OFF)`.
            self.set_visibility(guid, UnitVisibility::Off);
            let snap = self.ai.get(&guid).and_then(|ai| ai.anastari()).map_or(
                ([ObjectGuid::EMPTY; 10], [0.0; 10], ObjectGuid::EMPTY),
                |s| (s.player_guids, s.player_aggro, s.possessed_player),
            );
            for i in 0..5 {
                if snap.0[i] == snap.2 || snap.0[i].is_empty() {
                    continue;
                }
                // Fork passes the raw `GetUnit` pointer (possibly null);
                // dead/missing units are skipped here.
                if self.unit_is_alive(snap.0[i]) {
                    self.add_threat(guid, snap.0[i], snap.1[i]);
                }
            }
            if let Some(s) = self.anastari_state_mut(guid) {
                s.possessed = true;
                s.check_possess_timer_ms = 2000;
            }
            return true;
        }
        false
    }
    fn willey_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CannonMasterWilleyAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.willey_mut())
    }

    /// `boss_cannon_master_willeyAI::Reset` (cpp 110-121).
    pub(super) fn willey_reset(&mut self, guid: ObjectGuid) {
        self.willey_toggle_gate(guid, true);
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = true;
        }
        let knock = self.rng.urand(15_000, 20_000);
        let pummel = self.rng.urand(5000, 10_000);
        if let Some(s) = self.willey_state_mut(guid) {
            s.in_melee = true;
            s.knock_away_timer_ms = knock;
            s.pummel_timer_ms = pummel;
            s.shoot_timer_ms = 1000;
            s.summon_rifleman_timer_ms = 5000;
        }
    }

    /// `boss_cannon_master_willeyAI::ToggleGate` (cpp 127-136).
    fn willey_toggle_gate(&mut self, guid: ObjectGuid, open: bool) {
        let Some(go) = self.nearest_gameobject_with_entry(guid, WILLEY_GO_WILLEY_GATE, 200.0)
        else {
            return;
        };
        if open && self.go_state(go) == GO_STATE_READY {
            self.use_door(go);
        }
        if !open && self.go_state(go) == GO_STATE_ACTIVE {
            // `DoUseDoorOrButton` toggles; `use_door` only opens, so the
            // close arm writes `READY` directly (naxx door precedent).
            let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
        }
    }

    /// `boss_cannon_master_willeyAI::Aggro` (cpp 123).
    pub(super) fn willey_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.willey_toggle_gate(guid, false);
    }

    /// `boss_cannon_master_willeyAI::JustDied` (cpp 125).
    pub(super) fn willey_just_died(&mut self, guid: ObjectGuid) {
        self.willey_toggle_gate(guid, true);
    }

    /// `boss_cannon_master_willeyAI::JustSummoned` (cpp 138).
    pub(super) fn willey_just_summoned(&mut self, _guid: ObjectGuid, created: ObjectGuid) {
        self.set_in_combat_with_zone(created);
    }

    /// `boss_cannon_master_willeyAI::EnterEvadeMode` pre-base (cpp 140-148;
    /// the dispatcher calls reset after).
    pub(super) fn willey_enter_evade(&mut self, guid: ObjectGuid) {
        let me = self.object_position(guid).unwrap_or_default();
        let riflemen: Vec<ObjectGuid> = self
            .creatures
            .values()
            .filter(|c| {
                c.info.entry == WILLEY_NPC_CRIMSON_RIFLEMAN
                    && crate::visibility::dist2d(me, c.unit.world.position()) <= 200.0
            })
            .map(|c| c.unit.guid())
            .collect();
        // Fork `ForcedDespawn` (herod myrmidon-despawn precedent).
        for rifleman in riflemen {
            self.despawn_creature_now(rifleman, 0);
        }
    }

    /// Rifleman post `1..=9` (fork `ADD_*` defines, cpp 30-73; floats
    /// truncated to f32-exact, herod-coords style).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn willey_summon_post(post: u8) -> Position {
        match post {
            1 => Position::new(3537.2725, -2958.18, 125.001, 0.592),
            2 => Position::new(3542.2063, -2_965.93, 125.001, 0.592),
            3 => Position::new(3539.4175, -2959.6672, 125.001, 0.592),
            4 => Position::new(3540.6519, -2964.519, 125.001, 0.592),
            5 => Position::new(3531.9272, -2962.9773, 125.001, 0.592),
            6 => Position::new(3538.0947, -2963.1233, 125.001, 0.592),
            7 => Position::new(3535.7275, -2969.7761, 125.001, 0.592),
            8 => Position::new(3532.1562, -2966.1624, 125.001, 0.592),
            _ => Position::new(3533.2021, -2969.4377, 125.001, 0.592),
        }
    }

    /// `boss_cannon_master_willeyAI::UpdateAI` (cpp 150-262).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn willey_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Pummel (cpp 156-164).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.willey())
            .is_some_and(|s| s.pummel_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(guid, WILLEY_SPELL_PUMMEL, CastTarget::Unit(victim)) {
                if let Some(s) = self.willey_state_mut(guid) {
                    s.pummel_timer_ms = 12_000;
                }
            }
        } else if let Some(s) = self.willey_state_mut(guid) {
            s.pummel_timer_ms = s.pummel_timer_ms.saturating_sub(diff_ms);
        }
        // Knock Away (cpp 166-173).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.willey())
            .is_some_and(|s| s.knock_away_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(guid, WILLEY_SPELL_KNOCK_AWAY, CastTarget::Unit(victim)) {
                let next = self.rng.urand(15_000, 20_000);
                if let Some(s) = self.willey_state_mut(guid) {
                    s.knock_away_timer_ms = next;
                }
            }
        } else if let Some(s) = self.willey_state_mut(guid) {
            s.knock_away_timer_ms = s.knock_away_timer_ms.saturating_sub(diff_ms);
        }
        // Summon Rifleman (cpp 175-229).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.willey())
            .is_some_and(|s| s.summon_rifleman_timer_ms < diff_ms)
        {
            let roll = self.rng.urand(0, 8);
            let posts: [u8; 3] = match roll {
                0 => [1, 2, 4],
                1 => [2, 3, 5],
                2 => [3, 4, 6],
                3 => [4, 5, 7],
                4 => [5, 6, 8],
                5 => [6, 7, 9],
                6 => [7, 8, 1],
                7 => [8, 9, 2],
                _ => [9, 1, 3],
            };
            for post in posts {
                self.summon_creature(
                    WILLEY_NPC_CRIMSON_RIFLEMAN,
                    Self::willey_summon_post(post),
                    guid,
                    WILLEY_TEMPSUMMON_TIMED_DESPAWN,
                    240_000,
                );
            }
            if let Some(s) = self.willey_state_mut(guid) {
                s.summon_rifleman_timer_ms = 10_000;
            }
        } else if let Some(s) = self.willey_state_mut(guid) {
            s.summon_rifleman_timer_ms = s.summon_rifleman_timer_ms.saturating_sub(diff_ms);
        }
        // Shoot (cpp 231-238).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.willey())
            .is_some_and(|s| s.shoot_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(guid, WILLEY_SPELL_SHOOT, CastTarget::Unit(victim)) {
                let next = self.rng.urand(2500, 3500);
                if let Some(s) = self.willey_state_mut(guid) {
                    s.shoot_timer_ms = next;
                }
            }
        } else if let Some(s) = self.willey_state_mut(guid) {
            s.shoot_timer_ms = s.shoot_timer_ms.saturating_sub(diff_ms);
        }
        // Melee/range dance (cpp 240-259): `IsCombatMovementEnabled`
        // is `ai.combat_movement`; `IsWithinLOSInMap` has no helper and is
        // folded out (distance-only; see unresolved).
        let in_melee = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.willey())
            .is_some_and(|s| s.in_melee);
        let combat_movement = self.ai.get(&guid).is_some_and(|ai| ai.combat_movement);
        let dist2d = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                (dx * dx + dy * dy).sqrt()
            }
            _ => 0.0,
        };
        if !combat_movement {
            if !in_melee && (dist2d < 8.0 || dist2d > 27.0) {
                if let Some(ai) = self.ai.get_mut(&guid) {
                    ai.combat_movement = true;
                }
                self.creature_move_chase(guid, victim, 0.0, 0.0);
                if let Some(s) = self.willey_state_mut(guid) {
                    s.in_melee = true;
                }
            }
        } else if in_melee && (8.0..=27.0).contains(&dist2d) {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = false;
            }
            // `DoStartNoMovement(victim)` (facing the victim is unmodeled).
            self.stop_moving(guid);
            if let Some(s) = self.willey_state_mut(guid) {
                s.in_melee = false;
            }
        }
    }
    fn dathrohan_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DathrohanBalnazzarAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.dathrohan_mut())
    }

    /// `boss_dathrohan_balnazzarAI::Reset` (cpp 122-142).
    pub(super) fn dathrohan_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.dathrohan_state_mut(guid) {
            s.crusaders_hammer_timer_ms = 8000;
            s.crusader_strike_timer_ms = 12_000;
            s.mind_blast_timer_ms = 6000;
            s.holy_strike_timer_ms = 18_000;
            s.shadowshock_timer_ms = 3000;
            s.psychic_scream_timer_ms = 12_000;
            s.deep_sleep_timer_ms = 9000;
            s.mind_control_timer_ms = 18_000;
            s.transform_timer_ms = 0;
            s.transformed = false;
            s.mind_control_player = ObjectGuid::EMPTY;
            s.mind_control_aggro = 0.0;
            s.sleep_player = ObjectGuid::EMPTY;
            s.sleep_aggro = 0.0;
        }
        // Fork reset morph (cpp 138-142): back to Dathrohan when
        // currently Balnazzar.
        if self.object_entry(guid) == Some(DATHROHAN_NPC_BALNAZZAR) {
            self.creature_update_entry(guid, STRAT_NPC_DATHROHAN);
        }
    }

    /// `boss_dathrohan_balnazzarAI::JustDied` (cpp 144-162).
    pub(super) fn dathrohan_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(DATHROHAN_SAY_DEATH, guid, None, -1);
        // `HOUR * IN_MILLISECONDS` = 3_600_000.
        for &(x, y, z, o) in &DATHROHAN_SUMMON_POINTS {
            let entry = if self.rng.urand(0, 1) == 0 {
                DATHROHAN_NPC_SKEL_BERSERKER
            } else {
                DATHROHAN_NPC_SKEL_GUARDIAN
            };
            self.summon_creature(
                entry,
                Position::new(x, y, z, o),
                guid,
                STRAT_TEMPSUMMON_DEAD_DESPAWN,
                3_600_000,
            );
        }
    }

    /// `boss_dathrohan_balnazzarAI::Aggro` (cpp 164).
    pub(super) fn dathrohan_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(DATHROHAN_SAY_AGGRO, guid, None, -1);
    }

    /// `boss_dathrohan_balnazzarAI::UpdateAI` (cpp 166-344).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn dathrohan_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let transformed = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .is_some_and(|s| s.transformed);
        if transformed {
            self.dathrohan_update_transformed(guid, victim, diff_ms);
        } else {
            self.dathrohan_update_untransformed(guid, victim, diff_ms);
        }
    }

    /// Untransformed arm (cpp 172-223).
    fn dathrohan_update_untransformed(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
        diff_ms: u32,
    ) {
        // MindBlast (cpp 174-181).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .is_some_and(|s| s.mind_blast_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(guid, DATHROHAN_SPELL_MINDBLAST, CastTarget::Unit(victim))
            {
                let next = self.rng.urand(15_000, 20_000);
                if let Some(s) = self.dathrohan_state_mut(guid) {
                    s.mind_blast_timer_ms = next;
                }
            }
        } else if let Some(s) = self.dathrohan_state_mut(guid) {
            s.mind_blast_timer_ms = s.mind_blast_timer_ms.saturating_sub(diff_ms);
        }
        // CrusadersHammer (cpp 183-190).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .is_some_and(|s| s.crusaders_hammer_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(
                guid,
                DATHROHAN_SPELL_CRUSADERS_HAMMER,
                CastTarget::SelfCast,
            ) {
                if let Some(s) = self.dathrohan_state_mut(guid) {
                    s.crusaders_hammer_timer_ms = 12_000;
                }
            }
        } else if let Some(s) = self.dathrohan_state_mut(guid) {
            s.crusaders_hammer_timer_ms = s.crusaders_hammer_timer_ms.saturating_sub(diff_ms);
        }
        // CrusaderStrike (cpp 192-199).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .is_some_and(|s| s.crusader_strike_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(
                guid,
                DATHROHAN_SPELL_CRUSADER_STRIKE,
                CastTarget::Unit(victim),
            ) {
                if let Some(s) = self.dathrohan_state_mut(guid) {
                    s.crusader_strike_timer_ms = 15_000;
                }
            }
        } else if let Some(s) = self.dathrohan_state_mut(guid) {
            s.crusader_strike_timer_ms = s.crusader_strike_timer_ms.saturating_sub(diff_ms);
        }
        // HolyStrike (cpp 201-208).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .is_some_and(|s| s.holy_strike_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(
                guid,
                DATHROHAN_SPELL_HOLY_STRIKE,
                CastTarget::Unit(victim),
            ) {
                if let Some(s) = self.dathrohan_state_mut(guid) {
                    s.holy_strike_timer_ms = 15_000;
                }
            }
        } else if let Some(s) = self.dathrohan_state_mut(guid) {
            s.holy_strike_timer_ms = s.holy_strike_timer_ms.saturating_sub(diff_ms);
        }
        // BalnazzarTransform (cpp 210-222).
        if self.creature_health_percent(guid) < 40.0 {
            if self.bot_casting_spell(guid).is_some() {
                self.cancel_cast(guid, false);
            }
            // `DoCastSpellIfCan(m_creature, SPELL_BALNAZZARTRANSFORM)` (no
            // `== CAST_OK` check in the fork).
            self.do_cast_spell_if_can(
                guid,
                DATHROHAN_SPELL_BALNAZZAR_TRANSFORM,
                CastTarget::SelfCast,
            );
            // Fork transform (cpp 211-222): entry morph to Balnazzar
            // (template/display/faction follow the new template).
            self.creature_update_entry(guid, DATHROHAN_NPC_BALNAZZAR);
            if let Some(s) = self.dathrohan_state_mut(guid) {
                s.transform_timer_ms = 4000;
                s.transformed = true;
            }
        }
    }

    /// Transformed arm (cpp 224-341).
    #[allow(clippy::too_many_lines)]
    fn dathrohan_update_transformed(&mut self, guid: ObjectGuid, victim: ObjectGuid, diff_ms: u32) {
        // Transform stun window (cpp 226-238).
        let transform_left = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .map_or(0, |s| s.transform_timer_ms);
        if transform_left != 0 {
            if transform_left <= diff_ms {
                self.do_script_text(DATHROHAN_SAY_TRANSFORM, guid, None, -1);
                if let Some(s) = self.dathrohan_state_mut(guid) {
                    s.transform_timer_ms = 0;
                }
            } else {
                if let Some(s) = self.dathrohan_state_mut(guid) {
                    s.transform_timer_ms = transform_left - diff_ms;
                }
                return;
            }
        }
        // MindControl threat restore (cpp 240-258).
        self.dathrohan_restore_threat(guid, true);
        // Sleep threat restore (cpp 259-277).
        self.dathrohan_restore_threat(guid, false);
        // MindBlast (cpp 278-285).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .is_some_and(|s| s.mind_blast_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(guid, DATHROHAN_SPELL_MINDBLAST, CastTarget::Unit(victim))
            {
                let next = self.rng.urand(15_000, 20_000);
                if let Some(s) = self.dathrohan_state_mut(guid) {
                    s.mind_blast_timer_ms = next;
                }
            }
        } else if let Some(s) = self.dathrohan_state_mut(guid) {
            s.mind_blast_timer_ms = s.mind_blast_timer_ms.saturating_sub(diff_ms);
        }
        // ShadowShock (cpp 287-294; fork ignores the cast result and always
        // resets the timer).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .is_some_and(|s| s.shadowshock_timer_ms < diff_ms)
        {
            self.do_cast_spell_if_can(guid, DATHROHAN_SPELL_SHADOWSHOCK, CastTarget::Unit(victim));
            if let Some(s) = self.dathrohan_state_mut(guid) {
                s.shadowshock_timer_ms = 11_000;
            }
        } else if let Some(s) = self.dathrohan_state_mut(guid) {
            s.shadowshock_timer_ms = s.shadowshock_timer_ms.saturating_sub(diff_ms);
        }
        // PsychicScream (cpp 296-303).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .is_some_and(|s| s.psychic_scream_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(guid, DATHROHAN_SPELL_PSYCHIC_SCREAM, CastTarget::SelfCast)
            {
                if let Some(s) = self.dathrohan_state_mut(guid) {
                    s.psychic_scream_timer_ms = 20_000;
                }
            }
        } else if let Some(s) = self.dathrohan_state_mut(guid) {
            s.psychic_scream_timer_ms = s.psychic_scream_timer_ms.saturating_sub(diff_ms);
        }
        // DeepSleep (cpp 305-323): random target without the sleep aura.
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .is_some_and(|s| s.deep_sleep_timer_ms < diff_ms)
        {
            // Fork: SelectAttackingTarget(RANDOM, 1), default flags (NO_TOTEM) — boss_dathrohan_balnazzar.cpp:308.
            if let Some(target) = self.select_attacking_target(guid, 0, 1, 0x100)
                && !self.bot_has_aura(target, DATHROHAN_SPELL_SLEEP)
            {
                let aggro = self.threat_on(guid, target);
                if self.do_cast_spell_if_can(guid, DATHROHAN_SPELL_SLEEP, CastTarget::Unit(target))
                {
                    if let Some(s) = self.dathrohan_state_mut(guid) {
                        s.sleep_player = target;
                        s.sleep_aggro = aggro;
                    }
                    self.modify_threat_percent_of(guid, target, -100);
                    if let Some(s) = self.dathrohan_state_mut(guid) {
                        s.deep_sleep_timer_ms = 15_000;
                    }
                }
            }
        } else if let Some(s) = self.dathrohan_state_mut(guid) {
            s.deep_sleep_timer_ms = s.deep_sleep_timer_ms.saturating_sub(diff_ms);
        }
        // MindControl (cpp 325-340): second-top-aggro target without sleep.
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.dathrohan())
            .is_some_and(|s| s.mind_control_timer_ms < diff_ms)
        {
            if let Some(target) = self.threat_targets_sorted(guid).get(1).copied()
                && !self.bot_has_aura(target, DATHROHAN_SPELL_SLEEP)
            {
                let aggro = self.threat_on(guid, target);
                if self.do_cast_spell_if_can(
                    guid,
                    DATHROHAN_SPELL_MINDCONTROL,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(25_000, 30_000);
                    if let Some(s) = self.dathrohan_state_mut(guid) {
                        s.mind_control_player = target;
                        s.mind_control_aggro = aggro;
                        s.mind_control_timer_ms = next;
                    }
                }
            }
        } else if let Some(s) = self.dathrohan_state_mut(guid) {
            s.mind_control_timer_ms = s.mind_control_timer_ms.saturating_sub(diff_ms);
        }
    }

    /// MC/Sleep aura-loss threat restore (cpp 240-277). `mind_control` picks
    /// the field pair; fork clears only on a live aura check or an empty
    /// slot, and keeps a stale guid when the player left the map.
    fn dathrohan_restore_threat(&mut self, guid: ObjectGuid, mind_control: bool) {
        let (stored, spell) =
            self.ai
                .get(&guid)
                .and_then(|ai| ai.dathrohan())
                .map_or((ObjectGuid::EMPTY, 0), |s| {
                    if mind_control {
                        (s.mind_control_player, DATHROHAN_SPELL_MINDCONTROL)
                    } else {
                        (s.sleep_player, DATHROHAN_SPELL_SLEEP)
                    }
                });
        if stored.is_empty() {
            return;
        }
        let Some(_player) = self.players.get(&stored) else {
            return;
        };
        if !self.bot_has_aura(stored, spell) {
            let aggro = self
                .ai
                .get(&guid)
                .and_then(|ai| ai.dathrohan())
                .map_or(0.0, |s| {
                    if mind_control {
                        s.mind_control_aggro
                    } else {
                        s.sleep_aggro
                    }
                });
            self.modify_threat_percent_of(guid, stored, -100);
            self.add_threat(guid, stored, aggro);
            if let Some(s) = self.dathrohan_state_mut(guid) {
                if mind_control {
                    s.mind_control_player = ObjectGuid::EMPTY;
                    s.mind_control_aggro = 0.0;
                } else {
                    s.sleep_player = ObjectGuid::EMPTY;
                    s.sleep_aggro = 0.0;
                }
            }
        }
    }
    fn barthilas_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MagistrateBarthilasAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.barthilas_mut())
    }

    /// `boss_magistrate_barthilasAI::Reset` (cpp 28-40).
    pub(super) fn barthilas_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.barthilas_state_mut(guid) {
            s.draining_blow_timer_ms = 16_000;
            s.crowd_pummel_timer_ms = 12_000;
            s.mighty_blow_timer_ms = 8000;
            s.furious_anger_timer_ms = 5000;
            s.anger_count = 0;
        }
        // Fork branches on `IsAlive()` (ctor vs evade display).
        let model = if self.unit_is_alive(guid) {
            BARTHILAS_MODEL_NORMAL
        } else {
            BARTHILAS_MODEL_HUMAN
        };
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_DISPLAYID), model);
    }

    /// `boss_magistrate_barthilasAI::MoveInLineOfSight` (cpp 42-49; routed via
    /// `creature_script_move_in_line_of_sight`).
    pub(super) fn barthilas_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if who.is_player()
            && self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS) & STRAT_UNIT_FLAG_SPAWNING
                != 0
        {
            let me = self.object_position(guid).unwrap_or_default();
            let other = self.object_position(who).unwrap_or_default();
            if crate::visibility::dist3d(me, other) <= 10.0 {
                let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags & !STRAT_UNIT_FLAG_SPAWNING,
                );
            }
        }
        // Base `ScriptedAI::MoveInLineOfSight` proximity handling has no
        // hook here; the generic aggro tick covers it.
    }

    /// `boss_magistrate_barthilasAI::JustDied` (cpp 51).
    pub(super) fn barthilas_just_died(&mut self, guid: ObjectGuid) {
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_DISPLAYID),
            BARTHILAS_MODEL_HUMAN,
        );
    }

    /// `boss_magistrate_barthilasAI::UpdateAI` (cpp 53-98).
    pub(super) fn barthilas_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // FuriousAnger (cpp 58-68): re-arms every tick while due; past 25
        // stacks the fork `return`s before melee.
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.barthilas())
            .is_some_and(|s| s.furious_anger_timer_ms < diff_ms)
        {
            if let Some(s) = self.barthilas_state_mut(guid) {
                s.furious_anger_timer_ms = 4000;
            }
            // Fork checks `> 25` before incrementing (cpp 61-64).
            let over = self
                .ai
                .get(&guid)
                .and_then(|ai| ai.barthilas())
                .is_some_and(|s| s.anger_count > 25);
            if over {
                return;
            }
            if let Some(s) = self.barthilas_state_mut(guid) {
                s.anger_count = s.anger_count.saturating_add(1);
            }
            let _ = self.cast_spell(
                guid,
                BARTHILAS_SPELL_FURIOUS_ANGER,
                CastTarget::SelfCast,
                cai_triggered_cast_options(false),
            );
        } else if let Some(s) = self.barthilas_state_mut(guid) {
            s.furious_anger_timer_ms = s.furious_anger_timer_ms.saturating_sub(diff_ms);
        }
        // DrainingBlow (cpp 70-77; fork ignores the cast result).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.barthilas())
            .is_some_and(|s| s.draining_blow_timer_ms < diff_ms)
        {
            self.do_cast_spell_if_can(
                guid,
                BARTHILAS_SPELL_DRAINING_BLOW,
                CastTarget::Unit(victim),
            );
            if let Some(s) = self.barthilas_state_mut(guid) {
                s.draining_blow_timer_ms = 15_000;
            }
        } else if let Some(s) = self.barthilas_state_mut(guid) {
            s.draining_blow_timer_ms = s.draining_blow_timer_ms.saturating_sub(diff_ms);
        }
        // CrowdPummel (cpp 79-86; fork ignores the cast result).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.barthilas())
            .is_some_and(|s| s.crowd_pummel_timer_ms < diff_ms)
        {
            self.do_cast_spell_if_can(guid, BARTHILAS_SPELL_CROWD_PUMMEL, CastTarget::Unit(victim));
            if let Some(s) = self.barthilas_state_mut(guid) {
                s.crowd_pummel_timer_ms = 15_000;
            }
        } else if let Some(s) = self.barthilas_state_mut(guid) {
            s.crowd_pummel_timer_ms = s.crowd_pummel_timer_ms.saturating_sub(diff_ms);
        }
        // MightyBlow (cpp 88-95; fork ignores the cast result).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.barthilas())
            .is_some_and(|s| s.mighty_blow_timer_ms < diff_ms)
        {
            self.do_cast_spell_if_can(guid, BARTHILAS_SPELL_MIGHTY_BLOW, CastTarget::Unit(victim));
            if let Some(s) = self.barthilas_state_mut(guid) {
                s.mighty_blow_timer_ms = 20_000;
            }
        } else if let Some(s) = self.barthilas_state_mut(guid) {
            s.mighty_blow_timer_ms = s.mighty_blow_timer_ms.saturating_sub(diff_ms);
        }
    }
    fn maleki_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MalekiThePallidAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.maleki_mut())
    }

    /// Mana percent (`GetManaPercent`, cpp 69) via the power-1 fields.
    fn maleki_mana_percent(&self, guid: ObjectGuid) -> f32 {
        let cur = f64::from(self.object_get_field(guid, offsets::UNIT_FIELD_POWER1));
        let max = f64::from(self.object_get_field(guid, offsets::UNIT_FIELD_MAXPOWER1));
        if max == 0.0 {
            return 0.0;
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            (cur * 100.0 / max) as f32
        }
    }

    /// `boss_maleki_the_pallidAI::Reset` (cpp 51-61).
    pub(super) fn maleki_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.maleki_state_mut(guid) {
            s.frostbolt_timer_ms = 1000;
            s.ice_tomb_timer_ms = 12_000;
            s.drain_timer_ms = 4000;
            s.iced_player = ObjectGuid::EMPTY;
            s.iced_aggro = 0.0;
            s.need_move_closer = false;
        }
    }

    /// `boss_maleki_the_pallidAI::JustDied` (cpp 63-67).
    pub(super) fn maleki_just_died(&mut self, _guid: ObjectGuid) {
        self.strat_set_data(STRAT_TYPE_PALLID, DONE);
    }

    /// `boss_maleki_the_pallidAI::UpdateAI` (cpp 71-156).
    #[allow(clippy::too_many_lines)]
    pub(super) fn maleki_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Iced-player threat restore (cpp 76-92).
        let iced = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.maleki())
            .map_or(ObjectGuid::EMPTY, |s| s.iced_player);
        if !iced.is_empty() {
            if self.players.contains_key(&iced) && !self.bot_has_aura(iced, MALEKI_SPELL_ICETOMB) {
                let aggro = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| ai.maleki())
                    .map_or(0.0, |s| s.iced_aggro);
                self.add_threat(guid, iced, aggro);
                if let Some(s) = self.maleki_state_mut(guid) {
                    s.iced_player = ObjectGuid::EMPTY;
                    s.iced_aggro = 0.0;
                }
            } else if !self.players.contains_key(&iced) {
                // Fork clears when the player left the map (cpp 87-91).
                if let Some(s) = self.maleki_state_mut(guid) {
                    s.iced_player = ObjectGuid::EMPTY;
                    s.iced_aggro = 0.0;
                }
            }
        }
        // Frostbolt (cpp 94-101).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.maleki())
            .is_some_and(|s| s.frostbolt_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(guid, MALEKI_SPELL_FROSTBOLT, CastTarget::Unit(victim)) {
                let next = self.rng.urand(3500, 4500);
                if let Some(s) = self.maleki_state_mut(guid) {
                    s.frostbolt_timer_ms = next;
                }
            }
        } else if let Some(s) = self.maleki_state_mut(guid) {
            s.frostbolt_timer_ms = s.frostbolt_timer_ms.saturating_sub(diff_ms);
        }
        // IceTomb (cpp 103-118).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.maleki())
            .is_some_and(|s| s.ice_tomb_timer_ms < diff_ms)
        {
            let aggro = self.threat_on(guid, victim);
            if self.do_cast_spell_if_can(guid, MALEKI_SPELL_ICETOMB, CastTarget::Unit(victim)) {
                let next = self.rng.urand(20_000, 25_000);
                if let Some(s) = self.maleki_state_mut(guid) {
                    s.iced_player = victim;
                    s.iced_aggro = aggro;
                    s.ice_tomb_timer_ms = next;
                }
                self.modify_threat_percent_of(guid, victim, -100);
            }
        } else if let Some(s) = self.maleki_state_mut(guid) {
            s.ice_tomb_timer_ms = s.ice_tomb_timer_ms.saturating_sub(diff_ms);
        }
        // DrainLife/DrainMana gate (cpp 120-137).
        let hp_pct = self.creature_health_percent(guid);
        let mana_pct = self.maleki_mana_percent(guid);
        if hp_pct < 60.0 || mana_pct < 50.0 {
            if let Some(s) = self.maleki_state_mut(guid) {
                s.need_move_closer = true;
            }
            if self
                .ai
                .get(&guid)
                .and_then(|ai| ai.maleki())
                .is_some_and(|s| s.drain_timer_ms < diff_ms)
            {
                let mana_target = self.object_get_field(victim, offsets::UNIT_FIELD_POWER1) != 0;
                let spell = if mana_target {
                    MALEKI_SPELL_DRAIN_MANA
                } else {
                    MALEKI_SPELL_DRAIN_LIFE
                };
                if self.do_cast_spell_if_can(guid, spell, CastTarget::Unit(victim)) {
                    let next = self.rng.urand(12_000, 18_000);
                    if let Some(s) = self.maleki_state_mut(guid) {
                        s.drain_timer_ms = next;
                    }
                }
            } else if let Some(s) = self.maleki_state_mut(guid) {
                s.drain_timer_ms = s.drain_timer_ms.saturating_sub(diff_ms);
            }
        } else if let Some(s) = self.maleki_state_mut(guid) {
            s.need_move_closer = false;
        }
        // Range handling (cpp 139-155): chase when far or oom, idle in
        // cast range. `SetCombatMovement` is `ai.combat_movement`.
        let need_closer = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.maleki())
            .is_some_and(|s| s.need_move_closer);
        let mana_now = self.maleki_mana_percent(guid);
        let dist2d = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                (dx * dx + dy * dy).sqrt()
            }
            _ => 0.0,
        };
        let chase_range = if need_closer { 20.0 } else { 40.0 };
        if dist2d > chase_range || mana_now < 10.0 {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = true;
            }
            self.creature_move_chase(guid, victim, 0.0, 0.0);
        } else {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = false;
            }
            self.creature_move_idle(guid);
        }
    }
    fn nerubenkan_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut NerubenkanAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.nerubenkan_mut())
    }

    /// `boss_nerubenkanAI::Reset` (cpp 50-58).
    pub(super) fn nerubenkan_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.nerubenkan_state_mut(guid) {
            s.encasing_webs_timer_ms = 7000;
            s.pierce_armor_timer_ms = 15_000;
            s.raise_undead_scarab_timer_ms = 3000;
            s.webbed_player = ObjectGuid::EMPTY;
            s.webbed_aggro = 0.0;
        }
    }

    /// `boss_nerubenkanAI::RaiseUndeadScarab` (cpp 60-90).
    /// `DoSpawnCreature(entry, 10.0f, ...)` scatters around the caster; the
    /// fork scatter helper is unmodeled, so the offsets use the herod
    /// `frand` scatter precedent (square, not disc; see unresolved).
    fn nerubenkan_raise_undead_scarab(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
        crypt: bool,
    ) {
        if crypt {
            let amount = match self.rng.urand(0, 2) {
                0 => 4,
                1 => 6,
                _ => 8,
            };
            for _ in 0..amount {
                let jx = self.rng.frand(-10.0, 10.0);
                let jy = self.rng.frand(-10.0, 10.0);
                let me = self.unit_position(guid).unwrap_or_default();
                if let Some(summoned) = self.summon_creature(
                    NERUBENKAN_NPC_CRYPT_SCARAB,
                    Position::new(me.x + jx, me.y + jy, me.z, 0.0),
                    guid,
                    TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                    10_000,
                ) {
                    self.attack_start(summoned, victim);
                }
            }
        } else {
            let jx = self.rng.frand(-10.0, 10.0);
            let jy = self.rng.frand(-10.0, 10.0);
            let me = self.unit_position(guid).unwrap_or_default();
            if let Some(summoned) = self.summon_creature(
                NERUBENKAN_NPC_UNDEAD_SCARAB,
                Position::new(me.x + jx, me.y + jy, me.z, 0.0),
                guid,
                TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                10_000,
            ) {
                self.attack_start(summoned, victim);
            }
        }
    }

    /// `boss_nerubenkanAI::JustDied` (cpp 92-96).
    pub(super) fn nerubenkan_just_died(&mut self, _guid: ObjectGuid) {
        self.strat_set_data(STRAT_TYPE_NERUB, DONE);
    }

    /// `boss_nerubenkanAI::UpdateAI` (cpp 98-160).
    pub(super) fn nerubenkan_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Webbed-player threat restore (cpp 103-119).
        let webbed = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.nerubenkan())
            .map_or(ObjectGuid::EMPTY, |s| s.webbed_player);
        if !webbed.is_empty() {
            if self.players.contains_key(&webbed)
                && !self.bot_has_aura(webbed, NERUBENKAN_SPELL_ENCASING_WEBS)
            {
                let aggro = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| ai.nerubenkan())
                    .map_or(0.0, |s| s.webbed_aggro);
                self.add_threat(guid, webbed, aggro);
                if let Some(s) = self.nerubenkan_state_mut(guid) {
                    s.webbed_player = ObjectGuid::EMPTY;
                    s.webbed_aggro = 0.0;
                }
            } else if !self.players.contains_key(&webbed) {
                if let Some(s) = self.nerubenkan_state_mut(guid) {
                    s.webbed_player = ObjectGuid::EMPTY;
                    s.webbed_aggro = 0.0;
                }
            }
        }
        // EncasingWebs (cpp 121-136).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.nerubenkan())
            .is_some_and(|s| s.encasing_webs_timer_ms < diff_ms)
        {
            let aggro = self.threat_on(guid, victim);
            if self.do_cast_spell_if_can(
                guid,
                NERUBENKAN_SPELL_ENCASING_WEBS,
                CastTarget::Unit(victim),
            ) {
                let next = self.rng.urand(10_000, 15_000);
                if let Some(s) = self.nerubenkan_state_mut(guid) {
                    s.webbed_player = victim;
                    s.webbed_aggro = aggro;
                    s.encasing_webs_timer_ms = next;
                }
                self.modify_threat_percent_of(guid, victim, -100);
            }
        } else if let Some(s) = self.nerubenkan_state_mut(guid) {
            s.encasing_webs_timer_ms = s.encasing_webs_timer_ms.saturating_sub(diff_ms);
        }
        // PierceArmor (cpp 138-145).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.nerubenkan())
            .is_some_and(|s| s.pierce_armor_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(
                guid,
                NERUBENKAN_SPELL_PIERCE_ARMOR,
                CastTarget::Unit(victim),
            ) {
                let next = self.rng.urand(15_000, 20_000);
                if let Some(s) = self.nerubenkan_state_mut(guid) {
                    s.pierce_armor_timer_ms = next;
                }
            }
        } else if let Some(s) = self.nerubenkan_state_mut(guid) {
            s.pierce_armor_timer_ms = s.pierce_armor_timer_ms.saturating_sub(diff_ms);
        }
        // RaiseUndeadScarab (cpp 147-157).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.nerubenkan())
            .is_some_and(|s| s.raise_undead_scarab_timer_ms < diff_ms)
        {
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — boss_nerubenkan.cpp:150.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                let crypt = self.rng.urand(0, 1) != 0;
                self.nerubenkan_raise_undead_scarab(guid, target, crypt);
                let next = self.rng.urand(6000, 10_000);
                if let Some(s) = self.nerubenkan_state_mut(guid) {
                    s.raise_undead_scarab_timer_ms = next;
                }
            }
        } else if let Some(s) = self.nerubenkan_state_mut(guid) {
            s.raise_undead_scarab_timer_ms = s.raise_undead_scarab_timer_ms.saturating_sub(diff_ms);
        }
    }
    fn silver_hand_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SilverHandBossesAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.silver_hand_mut())
    }

    /// Instance field for this boss' entry (cpp 64-82, 88-106).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn silver_hand_type_for(entry: u32) -> Option<u32> {
        match entry {
            SILVER_HAND_ENTRY_AELMAR => Some(STRAT_TYPE_SH_AELMAR),
            SILVER_HAND_ENTRY_CATHELA => Some(STRAT_TYPE_SH_CATHELA),
            SILVER_HAND_ENTRY_GREGOR => Some(STRAT_TYPE_SH_GREGOR),
            SILVER_HAND_ENTRY_NEMAS => Some(STRAT_TYPE_SH_NEMAS),
            SILVER_HAND_ENTRY_VICAR => Some(STRAT_TYPE_SH_VICAR),
            _ => None,
        }
    }

    /// `boss_silver_hand_bossesAI::Reset` (cpp 57-83).
    pub(super) fn silver_hand_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.silver_hand_state_mut(guid) {
            s.holy_light_timer_ms = 20_000;
            s.divine_shield_timer_ms = 20_000;
        }
        if let Some(field) = self.object_entry(guid).and_then(Self::silver_hand_type_for) {
            self.strat_set_data(field, 0);
        }
    }

    /// `boss_silver_hand_bossesAI::JustDied` (cpp 85-110). The killer credit
    /// needs the killer guid, which the dispatch shape does not forward;
    /// see unresolved.
    pub(super) fn silver_hand_just_died(&mut self, guid: ObjectGuid) {
        if let Some(field) = self.object_entry(guid).and_then(Self::silver_hand_type_for) {
            self.strat_set_data(field, 2);
        }
        // NEEDS-MAP-HELPER: killer forwarding — fork does
        // `if (GetData(TYPE_SH_QUEST) && Killer->GetTypeId() == TYPEID_PLAYER)
        // ((Player*)Killer)->KilledMonsterCredit(SH_QUEST_CREDIT, GetGUID())`.
        // With the killer available: `quest_kill_credit_one(killer, guid,
        // 17915)` gated on
        // `strat_get_data(STRAT_TYPE_SH_QUEST).is_some_and(|v| v != 0)`
        // and `killer.is_player()`.
    }

    /// `boss_silver_hand_bossesAI::UpdateAI` (cpp 112-141).
    pub(super) fn silver_hand_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // HolyLight (cpp 118-127): due but healthy just retries next tick.
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.silver_hand())
            .is_some_and(|s| s.holy_light_timer_ms < diff_ms)
        {
            if self.creature_health_percent(guid) < 20.0 {
                let _ = self.cast_spell(
                    guid,
                    SILVER_HAND_SPELL_HOLY_LIGHT,
                    CastTarget::SelfCast,
                    cai_triggered_cast_options(false),
                );
                if let Some(s) = self.silver_hand_state_mut(guid) {
                    s.holy_light_timer_ms = 20_000;
                }
            }
        } else if let Some(s) = self.silver_hand_state_mut(guid) {
            s.holy_light_timer_ms = s.holy_light_timer_ms.saturating_sub(diff_ms);
        }
        // DivineShield (cpp 129-138): same retry shape.
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.silver_hand())
            .is_some_and(|s| s.divine_shield_timer_ms < diff_ms)
        {
            if self.creature_health_percent(guid) < 5.0 {
                let _ = self.cast_spell(
                    guid,
                    SILVER_HAND_SPELL_DIVINE_SHIELD,
                    CastTarget::SelfCast,
                    cai_triggered_cast_options(false),
                );
                if let Some(s) = self.silver_hand_state_mut(guid) {
                    s.divine_shield_timer_ms = 40_000;
                }
            }
        } else if let Some(s) = self.silver_hand_state_mut(guid) {
            s.divine_shield_timer_ms = s.divine_shield_timer_ms.saturating_sub(diff_ms);
        }
    }
    fn postmaster_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PostmasterMalownAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.postmaster_mut())
    }

    /// `boss_postmaster_malownAI::Reset` (cpp 52-60).
    pub(super) fn postmaster_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.postmaster_state_mut(guid) {
            s.wailing_dead_timer_ms = 19_000;
            s.backhand_timer_ms = 8000;
            s.curse_of_weakness_timer_ms = 20_000;
            s.curse_of_tongues_timer_ms = 22_000;
            s.call_of_the_grave_timer_ms = 25_000;
        }
    }

    /// `boss_postmaster_malownAI::Aggro` (cpp 62-66).
    pub(super) fn postmaster_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(POSTMASTER_SAY_AGGRO, guid, None, -1);
    }

    /// `boss_postmaster_malownAI::KilledUnit` (cpp 68-72).
    pub(super) fn postmaster_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        self.do_script_text(POSTMASTER_SAY_KILLED, guid, None, -1);
    }

    /// Chance-gated cast (`rand() % 100 < pct`, cpp 84/96/108/120/132).
    /// Fork `rand() % 100` is `urand(0, 99)`.
    #[allow(clippy::too_many_arguments)]
    fn postmaster_chance_cast(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
        timer_ms: u32,
        diff_ms: u32,
        chance_pct: u32,
        spell: u32,
        rearm_ms: u32,
    ) -> u32 {
        if timer_ms < diff_ms {
            if self.rng.urand(0, 99) < chance_pct {
                self.do_cast_spell_if_can(guid, spell, CastTarget::Unit(victim));
            }
            rearm_ms
        } else {
            timer_ms.saturating_sub(diff_ms)
        }
    }

    /// `boss_postmaster_malownAI::UpdateAI` (cpp 74-141).
    pub(super) fn postmaster_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // WailingDead (cpp 80-90, 65%).
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.postmaster())
            .map_or(0, |s| s.wailing_dead_timer_ms);
        let timer = self.postmaster_chance_cast(
            guid,
            victim,
            timer,
            diff_ms,
            65,
            POSTMASTER_SPELL_WAILING_DEAD,
            19_000,
        );
        if let Some(s) = self.postmaster_state_mut(guid) {
            s.wailing_dead_timer_ms = timer;
        }
        // Backhand (cpp 92-102, 45%).
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.postmaster())
            .map_or(0, |s| s.backhand_timer_ms);
        let timer = self.postmaster_chance_cast(
            guid,
            victim,
            timer,
            diff_ms,
            45,
            POSTMASTER_SPELL_BACKHAND,
            8000,
        );
        if let Some(s) = self.postmaster_state_mut(guid) {
            s.backhand_timer_ms = timer;
        }
        // CurseOfWeakness (cpp 104-114, 3%).
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.postmaster())
            .map_or(0, |s| s.curse_of_weakness_timer_ms);
        let timer = self.postmaster_chance_cast(
            guid,
            victim,
            timer,
            diff_ms,
            3,
            POSTMASTER_SPELL_CURSE_OF_WEAKNESS,
            20_000,
        );
        if let Some(s) = self.postmaster_state_mut(guid) {
            s.curse_of_weakness_timer_ms = timer;
        }
        // CurseOfTongues (cpp 116-126, 3%).
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.postmaster())
            .map_or(0, |s| s.curse_of_tongues_timer_ms);
        let timer = self.postmaster_chance_cast(
            guid,
            victim,
            timer,
            diff_ms,
            3,
            POSTMASTER_SPELL_CURSE_OF_TONGUES,
            22_000,
        );
        if let Some(s) = self.postmaster_state_mut(guid) {
            s.curse_of_tongues_timer_ms = timer;
        }
        // CallOfTheGrave (cpp 128-138, 5%).
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.postmaster())
            .map_or(0, |s| s.call_of_the_grave_timer_ms);
        let timer = self.postmaster_chance_cast(
            guid,
            victim,
            timer,
            diff_ms,
            5,
            POSTMASTER_SPELL_CALL_OF_THE_GRAVE,
            25_000,
        );
        if let Some(s) = self.postmaster_state_mut(guid) {
            s.call_of_the_grave_timer_ms = timer;
        }
    }
    fn ramstein_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RamsteinTheGorgerAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.ramstein_mut())
    }

    /// `boss_ramstein_the_gorgerAI::Reset` (cpp 48-55). The ctor sets
    /// `Engaged = false` before `Reset()`; `new()` covers that.
    pub(super) fn ramstein_reset(&mut self, guid: ObjectGuid) {
        let was_engaged = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.ramstein())
            .is_some_and(|s| s.engaged);
        if let Some(s) = self.ramstein_state_mut(guid) {
            s.trample_timer_ms = 3000;
            s.knockout_timer_ms = 12_000;
            s.engaged = false;
        }
        if was_engaged {
            self.strat_set_data(STRAT_TYPE_RAMSTEIN, STRAT_FAIL);
        }
    }

    /// `boss_ramstein_the_gorgerAI::Aggro` (cpp 57-62).
    pub(super) fn ramstein_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if let Some(s) = self.ramstein_state_mut(guid) {
            s.engaged = true;
        }
        self.strat_set_data(STRAT_TYPE_RAMSTEIN, IN_PROGRESS);
    }

    /// `boss_ramstein_the_gorgerAI::JustDied` (cpp 64-68).
    pub(super) fn ramstein_just_died(&mut self, _guid: ObjectGuid) {
        self.strat_set_data(STRAT_TYPE_RAMSTEIN, DONE);
    }

    /// `boss_ramstein_the_gorgerAI::UpdateAI` (cpp 70-97).
    pub(super) fn ramstein_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Trample (cpp 75-82; fork ignores the cast result).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.ramstein())
            .is_some_and(|s| s.trample_timer_ms < diff_ms)
        {
            self.do_cast_spell_if_can(guid, RAMSTEIN_SPELL_TRAMPLE, CastTarget::SelfCast);
            if let Some(s) = self.ramstein_state_mut(guid) {
                s.trample_timer_ms = 7000;
            }
        } else if let Some(s) = self.ramstein_state_mut(guid) {
            s.trample_timer_ms = s.trample_timer_ms.saturating_sub(diff_ms);
        }
        // Knockout (cpp 84-94).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.ramstein())
            .is_some_and(|s| s.knockout_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(guid, RAMSTEIN_SPELL_KNOCKOUT, CastTarget::Unit(victim)) {
                self.modify_threat_percent_of(guid, victim, -100);
                if let Some(s) = self.ramstein_state_mut(guid) {
                    s.knockout_timer_ms = 10_000;
                }
            }
        } else if let Some(s) = self.ramstein_state_mut(guid) {
            s.knockout_timer_ms = s.knockout_timer_ms.saturating_sub(diff_ms);
        }
    }
    fn timmy_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TimmyTheCruelAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.timmy_mut())
    }

    fn guardsman_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CrimsonGuardsmanAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.guardsman_mut())
    }

    /// `boss_timmy_the_cruelAI::Reset` (cpp 40).
    pub(super) fn timmy_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.timmy_state_mut(guid) {
            s.ravenous_claw_timer_ms = 7000;
        }
    }

    /// `boss_timmy_the_cruelAI::UpdateAI` (cpp 42-60).
    pub(super) fn timmy_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // RavenousClaw (cpp 48-55).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.timmy())
            .is_some_and(|s| s.ravenous_claw_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(guid, TIMMY_SPELL_RAVENOUS_CLAW, CastTarget::Unit(victim))
            {
                if let Some(s) = self.timmy_state_mut(guid) {
                    s.ravenous_claw_timer_ms = 12_000;
                }
            }
        } else if let Some(s) = self.timmy_state_mut(guid) {
            s.ravenous_claw_timer_ms = s.ravenous_claw_timer_ms.saturating_sub(diff_ms);
        }
        // Enrage at 10% (cpp 57-58; unconditional triggered cast).
        if self.creature_health_percent(guid) < 10.0 && !self.bot_has_aura(guid, TIMMY_SPELL_ENRAGE)
        {
            let _ = self.cast_spell(
                guid,
                TIMMY_SPELL_ENRAGE,
                CastTarget::SelfCast,
                cai_triggered_cast_options(true),
            );
        }
    }

    /// `boss_timmy_the_cruelAI::CorpseRemoved` (cpp 64).
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn timmy_corpse_removed(&mut self, guid: ObjectGuid) {
        // Fork `DeleteLater()`; the ZG `SetRespawnTime(never)` precedent maps
        // never-respawn to `u32::MAX` here.
        self.despawn_creature_now(guid, u32::MAX);
    }

    /// `npc_crimson_guardsmanAI::Reset` (cpp 82-88). The ctor DB-guid check
    /// is idempotent per guid, so it runs here too.
    pub(super) fn guardsman_reset(&mut self, guid: ObjectGuid) {
        // Fork reads the spawn-table guid (`GetDBTableGUIDLow() == 54070`);
        // `guid.counter()` is the materialized-guid stand-in.
        let is_spawner = guid.counter() == GUARDSMAN_TIMMY_SPAWNER_DB_GUID;
        if let Some(s) = self.guardsman_state_mut(guid) {
            s.has_fled = false;
            s.is_timmy_spawner = is_spawner;
            s.disarm_timer_ms = 6000;
            s.shield_bash_timer_ms = 4000;
            s.shield_charge_timer_ms = 1000;
        }
    }

    /// `npc_crimson_guardsmanAI::JustDied` (cpp 90-105). `pKiller` is only
    /// the yell target; the dispatch shape carries no killer, so the yell
    /// uses no target (see unresolved).
    pub(super) fn guardsman_just_died(&mut self, guid: ObjectGuid) {
        let is_spawner = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.guardsman())
            .is_some_and(|s| s.is_timmy_spawner);
        if !is_spawner {
            return;
        }
        if let Some(timmy) = self.summon_creature(
            TIMMY_ENTRY,
            Position::new(
                GUARDSMAN_TIMMY_POS.0,
                GUARDSMAN_TIMMY_POS.1,
                GUARDSMAN_TIMMY_POS.2,
                GUARDSMAN_TIMMY_POS.3,
            ),
            guid,
            GUARDSMAN_TEMPSUMMON_MANUAL_DESPAWN,
            0,
        ) {
            // Reuses `TIMMY_SAY_SPAWN` (same file).
            self.do_script_text(TIMMY_SAY_SPAWN, timmy, None, -1);
            // `SetRespawnTime(9999999)`: Timmy stays out ~115 days.
            self.set_creature_respawn_time(timmy, 9_999_999);
        }
        if let Some(s) = self.guardsman_state_mut(guid) {
            s.is_timmy_spawner = false;
        }
        // Fork `DeleteLater()`.
        self.despawn_creature_now(guid, u32::MAX);
    }

    /// `npc_crimson_guardsmanAI::UpdateAI` (cpp 107-145).
    pub(super) fn guardsman_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Flee at 15% (cpp 113-118).
        let fled = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.guardsman())
            .is_some_and(|s| s.has_fled);
        if !fled && self.creature_health_percent(guid) < 15.0 {
            if let Some(s) = self.guardsman_state_mut(guid) {
                s.has_fled = true;
            }
            self.do_flee(guid, false);
            return;
        }
        // Disarm (cpp 120-126).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.guardsman())
            .is_some_and(|s| s.disarm_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(guid, GUARDSMAN_SPELL_DISARM, CastTarget::Unit(victim)) {
                if let Some(s) = self.guardsman_state_mut(guid) {
                    s.disarm_timer_ms = 15_000;
                }
            }
        } else if let Some(s) = self.guardsman_state_mut(guid) {
            s.disarm_timer_ms = s.disarm_timer_ms.saturating_sub(diff_ms);
        }
        // ShieldBash (cpp 128-134).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.guardsman())
            .is_some_and(|s| s.shield_bash_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(
                guid,
                GUARDSMAN_SPELL_SHIELD_BASH,
                CastTarget::Unit(victim),
            ) {
                if let Some(s) = self.guardsman_state_mut(guid) {
                    s.shield_bash_timer_ms = 8000;
                }
            }
        } else if let Some(s) = self.guardsman_state_mut(guid) {
            s.shield_bash_timer_ms = s.shield_bash_timer_ms.saturating_sub(diff_ms);
        }
        // ShieldCharge (cpp 136-144).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.guardsman())
            .is_some_and(|s| s.shield_charge_timer_ms < diff_ms)
        {
            if self.do_cast_spell_if_can(
                guid,
                GUARDSMAN_SPELL_SHIELD_CHARGE,
                CastTarget::Unit(victim),
            ) {
                if let Some(s) = self.guardsman_state_mut(guid) {
                    s.shield_charge_timer_ms = 12_000;
                }
            }
        } else if let Some(s) = self.guardsman_state_mut(guid) {
            s.shield_charge_timer_ms = s.shield_charge_timer_ms.saturating_sub(diff_ms);
        }
    }
    /// `mob_freed_soulAI::Reset` (cpp 77-82). STATELESS: no state struct,
    /// no accessor.
    pub(super) fn freed_soul_reset(&mut self, guid: ObjectGuid) {
        // `PickRandomValue(6451, 6452, 6453, 6454, 6455)`.
        let text = self.spell_rng().irand(6451, 6455);
        self.do_script_text(text, guid, None, -1);
    }

    fn restless_soul_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RestlessSoulAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.restless_soul_mut())
    }

    /// `mob_restless_soulAI::Reset` (cpp 105-110).
    pub(super) fn restless_soul_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.restless_soul_state_mut(guid) {
            s.tagger = ObjectGuid::EMPTY;
            s.die_timer_ms = 5000;
            s.tagged = false;
        }
    }

    /// `mob_restless_soulAI::SpellHit` (cpp 112-122; routed via
    /// `creature_script_spell_hit`).
    pub(super) fn restless_soul_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        let tagged = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.restless_soul())
            .is_some_and(|s| s.tagged);
        // NEEDS-MAP-HELPER: fork also requires
        // `((Player*)caster)->GetQuestStatus(QUEST_RESTLESS_SOUL) ==
        // QUEST_STATUS_INCOMPLETE` (5282; no quest-status helper on `Map`).
        if !tagged && spell_id == RESTLESS_SOUL_SPELL_EGAN_BLASTER && caster.is_player() {
            if let Some(s) = self.restless_soul_state_mut(guid) {
                s.tagged = true;
                s.tagger = caster;
            }
        }
    }

    /// `mob_restless_soulAI::JustSummoned` (cpp 124-129).
    pub(super) fn restless_soul_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let _ = self.cast_spell(
            created,
            RESTLESS_SOUL_SPELL_SOUL_FREED,
            CastTarget::SelfCast,
            cai_triggered_cast_options(false),
        );
        // `summoned->MoveFollow(temp, PET_FOLLOW_DIST, PET_FOLLOW_ANGLE)`
        // for the live `Tagger` unit (cpp 127-128).
        let tagger = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.restless_soul())
            .map_or(ObjectGuid::EMPTY, |s| s.tagger);
        if !tagger.is_empty()
            && (self.creatures.contains_key(&tagger) || self.players.contains_key(&tagger))
        {
            self.creature_move_follow(created, tagger, PET_FOLLOW_DIST, PET_FOLLOW_ANGLE);
        }
    }

    /// `mob_restless_soulAI::JustDied` (cpp 131-135).
    pub(super) fn restless_soul_just_died(&mut self, guid: ObjectGuid) {
        let tagged = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.restless_soul())
            .is_some_and(|s| s.tagged);
        if tagged {
            // Fork spawns at the literal `(0.0, 0.0, 0.0, 0.0)`.
            self.summon_creature(
                RESTLESS_SOUL_ENTRY_FREED,
                Position::new(0.0, 0.0, 0.0, 0.0),
                guid,
                RESTLESS_SOUL_TEMPSUMMON_TIMED_DESPAWN,
                300_000,
            );
        }
    }

    /// `mob_restless_soulAI::UpdateAI` (cpp 137-150): tagged countdown only;
    /// the fork never runs the combat drive here.
    #[allow(clippy::similar_names)]
    pub(super) fn restless_soul_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (tagged, tagger) = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.restless_soul())
            .map_or((false, ObjectGuid::EMPTY), |s| (s.tagged, s.tagger));
        if !tagged {
            return;
        }
        let due = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.restless_soul())
            .is_some_and(|s| s.die_timer_ms < diff_ms);
        if due {
            self.quest_kill_credit(guid, Some(tagger));
            let hp = self.object_get_field(guid, offsets::UNIT_FIELD_HEALTH);
            self.deal_damage(guid, guid, hp, false);
        } else if let Some(s) = self.restless_soul_state_mut(guid) {
            s.die_timer_ms = s.die_timer_ms.saturating_sub(diff_ms);
        }
    }
    fn spectral_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SpectralGhostlyCitizenAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.spectral_mut())
    }

    fn cristal_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CristalZigguratAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.cristal_mut())
    }

    /// `mobs_spectral_ghostly_citizenAI::Reset` (cpp 178-183).
    pub(super) fn spectral_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.spectral_state_mut(guid) {
            s.die_timer_ms = 5000;
            s.haunting_timer_ms = 20_000;
            s.tagged = false;
        }
    }

    /// `mobs_spectral_ghostly_citizenAI::SpellHit` (cpp 185-189; routed via
    /// `creature_script_spell_hit`).
    pub(super) fn spectral_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        let tagged = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.spectral())
            .is_some_and(|s| s.tagged);
        if !tagged && spell_id == RESTLESS_SOUL_SPELL_EGAN_BLASTER {
            if let Some(s) = self.spectral_state_mut(guid) {
                s.tagged = true;
            }
        }
    }

    /// `mobs_spectral_ghostly_citizenAI::JustDied` (cpp 191-206).
    /// `GetRandomPoint(20.0f)` scatter is approximated with the herod
    /// `frand` offsets (square, not disc; see unresolved).
    pub(super) fn spectral_just_died(&mut self, guid: ObjectGuid) {
        let tagged = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.spectral())
            .is_some_and(|s| s.tagged);
        if !tagged {
            return;
        }
        let me = self.object_position(guid).unwrap_or_default();
        for i in 1..=4u32 {
            let jx = self.rng.frand(-20.0, 20.0);
            let jy = self.rng.frand(-20.0, 20.0);
            // Fork `100%, 50%, 33%, 25%` gate (`urand(1, i) == 1`).
            if self.rng.urand(1, i) == 1 {
                self.summon_creature(
                    RESTLESS_SOUL_ENTRY_RESTLESS,
                    Position::new(me.x + jx, me.y + jy, me.z, 0.0),
                    guid,
                    SPECTRAL_TEMPSUMMON_CORPSE_DESPAWN,
                    600_000,
                );
            }
        }
    }

    /// `mobs_spectral_ghostly_citizenAI::UpdateAI` (cpp 208-230).
    pub(super) fn spectral_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Tagged countdown (cpp 210-216): no drive here.
        let tagged = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.spectral())
            .is_some_and(|s| s.tagged);
        if tagged {
            let due = self
                .ai
                .get(&guid)
                .and_then(|ai| ai.spectral())
                .is_some_and(|s| s.die_timer_ms < diff_ms);
            if due {
                let hp = self.object_get_field(guid, offsets::UNIT_FIELD_HEALTH);
                self.deal_damage(guid, guid, hp, false);
            } else if let Some(s) = self.spectral_state_mut(guid) {
                s.die_timer_ms = s.die_timer_ms.saturating_sub(diff_ms);
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Haunting phantom (cpp 221-227; unconditional cast).
        if self
            .ai
            .get(&guid)
            .and_then(|ai| ai.spectral())
            .is_some_and(|s| s.haunting_timer_ms < diff_ms)
        {
            // Fork `m_creature->CastSpell(m_creature->GetVictim(), ...)`
            // (cpp 223).
            let _ = self.cast_spell(
                guid,
                SPECTRAL_SPELL_HAUNTING_PHANTOM,
                CastTarget::Unit(victim),
                cai_triggered_cast_options(false),
            );
            if let Some(s) = self.spectral_state_mut(guid) {
                s.haunting_timer_ms = 20_000;
            }
        } else if let Some(s) = self.spectral_state_mut(guid) {
            s.haunting_timer_ms = s.haunting_timer_ms.saturating_sub(diff_ms);
        }
    }

    /// `mobs_spectral_ghostly_citizenAI::ReceiveEmote` (cpp 232-260).
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn spectral_receive_emote(&mut self, guid: ObjectGuid, player: ObjectGuid, emote: u32) {
        match emote {
            SPECTRAL_TEXTEMOTE_DANCE => {
                let in_combat = self.ai_in_combat(guid);
                let evaded = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| ai.spectral())
                    .is_some_and(|s| s.has_evaded_once);
                if in_combat && !evaded {
                    self.enter_evade_mode(guid);
                    if let Some(s) = self.spectral_state_mut(guid) {
                        s.has_evaded_once = true;
                    }
                } else {
                    self.handle_emote_command(guid, SPECTRAL_EMOTE_STATE_DANCE);
                }
            }
            SPECTRAL_TEXTEMOTE_RUDE => {
                if self.can_reach_melee(guid, player) {
                    // Fork `m_creature->CastSpell(pPlayer, SPELL_SLAP, false)`
                    // (cpp 250).
                    let _ = self.cast_spell(
                        guid,
                        SPECTRAL_SPELL_SLAP,
                        CastTarget::Unit(player),
                        cai_triggered_cast_options(false),
                    );
                } else {
                    self.handle_emote_command(guid, SPECTRAL_EMOTE_ONESHOT_RUDE);
                }
            }
            SPECTRAL_TEXTEMOTE_WAVE => {
                self.handle_emote_command(guid, SPECTRAL_EMOTE_ONESHOT_WAVE);
            }
            SPECTRAL_TEXTEMOTE_BOW => {
                self.handle_emote_command(guid, SPECTRAL_EMOTE_ONESHOT_BOW);
            }
            SPECTRAL_TEXTEMOTE_KISS => {
                // Fork answers kiss with `EMOTE_ONESHOT_FLEX` (cpp 259).
                self.handle_emote_command(guid, SPECTRAL_EMOTE_ONESHOT_FLEX);
            }
            _ => {}
        }
    }

    /// `mobs_cristal_zugguratAI::Reset` (cpp 284): fork Reset is empty.
    #[allow(clippy::unused_self)]
    pub(super) fn cristal_reset(&mut self, _guid: ObjectGuid) {}

    /// `mobs_cristal_zugguratAI::JustDied` (cpp 285-297).
    pub(super) fn cristal_just_died(&mut self, guid: ObjectGuid) {
        let me = self.object_position(guid).unwrap_or_default();
        // Fork `TEMPSUMMON_TIMED_DESPAWN, 1` and `GetPositionZ() - 100`.
        if let Some(pop) = self.summon_creature(
            CRISTAL_NPC_ACOLYTE,
            Position::new(me.x, me.y, me.z - 100.0, 0.0),
            guid,
            CRISTAL_TEMPSUMMON_TIMED_DESPAWN,
            1,
        ) {
            // Fork `MonsterYellToZone` (zone delivery follows the DB text
            // type, DM Immol'Thar precedent).
            self.do_script_text(CRISTAL_SAY_CRYSTAL_DESTROYED, pop, None, -1);
            self.strat_set_data(STRAT_TYPE_CRISTAL_DIE, IN_PROGRESS);
            if self.strat_get_data(STRAT_TYPE_CRISTAL_ALL_DIE) == Some(DONE) {
                self.do_script_text(CRISTAL_SAY_ALL_CRYSTALS_DESTROYED, pop, None, -1);
            }
        }
    }

    /// `mobs_cristal_zugguratAI::UpdateAI` (cpp 299-328).
    pub(super) fn cristal_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.unit_is_alive(guid) {
            return;
        }
        // 2s cadence (cpp 304-310).
        let due = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.cristal())
            .is_some_and(|s| s.update_timer_ms <= diff_ms);
        if !due {
            if let Some(s) = self.cristal_state_mut(guid) {
                s.update_timer_ms = s.update_timer_ms.saturating_sub(diff_ms);
            }
            return;
        }
        if let Some(s) = self.cristal_state_mut(guid) {
            s.update_timer_ms = 2000;
        }
        // Collect the 50-yard acolytes once (cpp 312-320).
        let known = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.cristal())
            .is_some_and(|s| !s.acolytes.is_empty());
        if !known {
            let me = self.object_position(guid).unwrap_or_default();
            let found: Vec<ObjectGuid> = self
                .creatures
                .values()
                .filter(|c| {
                    c.info.entry == CRISTAL_NPC_ACOLYTE
                        && self
                            .object_position(c.unit.guid())
                            .is_some_and(|p| crate::visibility::dist3d(me, p) <= 50.0)
                })
                .map(|c| c.unit.guid())
                .collect();
            if let Some(s) = self.cristal_state_mut(guid) {
                s.acolytes = found;
            }
            return;
        }
        // Suicide once every tracked acolyte is dead (cpp 322-327).
        let any_alive = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.cristal())
            .map(|s| s.acolytes.clone())
            .unwrap_or_default()
            .iter()
            .any(|a| self.unit_is_alive(*a));
        if !any_alive {
            let hp = self.object_get_field(guid, offsets::UNIT_FIELD_HEALTH);
            self.deal_damage(guid, guid, hp, false);
        }
    }
    fn rat_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RatPestifereAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.rat_mut())
    }

    /// `AI_mobs_rat_pestifere::Reset` (cpp 361-367). The ctor display roll
    /// (`urand(1, 3) == 2 -> SetDisplayId(1418)`, cpp 340-348) runs here;
    /// the fork does it once at create (see unresolved).
    pub(super) fn rat_reset(&mut self, guid: ObjectGuid) {
        if self.spell_rng().irand(1, 3) == 2 {
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_DISPLAYID),
                RAT_DISPLAY_ID,
            );
        }
        if let Some(s) = self.rat_state_mut(guid) {
            s.id_rat = 0;
            s.mvt_id = 0;
            s.mvt_timer_ms = 0;
        }
    }

    /// `AI_mobs_rat_pestifere::ReceiveEmote` (cpp 368-383).
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn rat_receive_emote(&mut self, guid: ObjectGuid, _player: ObjectGuid, emote: u32) {
        if emote < 1000 {
            return;
        }
        let id_rat = emote - 999;
        if let Some(s) = self.rat_state_mut(guid) {
            s.id_rat = id_rat;
        }
        // Fork `CreatureRelocation` to the per-id staging point (cpp 376-384).
        let staging: Option<(f32, f32, f32)> = match id_rat {
            1..=3 => Some((3632.05, -3327.71, 123.7)),
            4..=6 => Some((3633.7, -3345.3, 126.0)),
            7..=8 => Some((3616.1, -3339.1, 124.2)),
            9..=10 => Some((3617.6, -3332.4, 123.6)),
            _ => None,
        };
        if let Some((x, y, z)) = staging {
            self.teleport_creature_in_map(guid, Position::new(x, y, z, 0.0));
        }
    }

    /// `AI_mobs_rat_pestifere::UpdateAI` (cpp 408-589).
    #[allow(clippy::cast_possible_truncation)]
    pub(super) fn rat_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (id_rat, mvt_id, mvt_timer_ms) = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.rat())
            .map_or((0, 0, 0), |s| (s.id_rat, s.mvt_id, s.mvt_timer_ms));
        if mvt_timer_ms >= diff_ms || id_rat == 0 {
            if let Some(s) = self.rat_state_mut(guid) {
                s.mvt_timer_ms = mvt_timer_ms.saturating_sub(diff_ms);
            }
            return;
        }
        // `Deplacement` (cpp 385-406): journey to the next
        // `rat_next_waypoint(id, step)` over a `GetSpeed(MOVE_RUN)`
        // duration, `m_mvt_id += 1`; on no waypoint the fork resets
        // `m_idRat = 0`. The fork's `MonsterMove` spline burst rides
        // the motion `MovePoint` instead (spline core untouched), and
        // the relocate-to-origin teleport is a no-op against synced
        // motion positions.
        if let Some((x, y, z)) = rat_next_waypoint(id_rat, mvt_id) {
            let dest = Position::new(x, y, z, 0.0);
            self.creature_move_point(guid, 0, dest, 0, 0.0, 0.0);
            let run = self.move_speed_of(guid, mangos_entities::unit::MOVE_RUN);
            let leg = match self.unit_position(guid) {
                Some(p) => ((p.x - x).powi(2) + (p.y - y).powi(2)).sqrt(),
                None => 0.0,
            };
            let timer = if run > 0.0 { leg / (run * 0.001) } else { 0.0 };
            let timer = timer as u32;
            if let Some(s) = self.rat_state_mut(guid) {
                s.mvt_id = mvt_id.saturating_add(1);
                s.mvt_timer_ms = timer;
            }
        } else if let Some(s) = self.rat_state_mut(guid) {
            s.id_rat = 0;
        }
    }
}
