//! Naxxramas creature scripts.
//!
//! Lane `cai_naxx`: per-script consts + state (38 `*Ai` structs) and the
//! `Map` bodies for the Naxxramas creature scripts. Shared content-script
//! dispatch (`CreatureScriptAi` variants, `for_script` arms,
//! `creature_script_*` arms) stays in the parent `content` module and routes here.
//! The 4H shared-base helpers (`hm4_shared_*`) and the Stalagg/Feugen adds
//! base move with the lane as one unit.
//!
//! Covers the Naxxramas boss scripts (census below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_naxx (consts + state) =====
#[allow(dead_code)] // used by undispatched hooks
const KT_SAY_SUMMON_MINIONS: i32 = 12_999;
// Naxxramas creature AI: Anub'Rekhan, Faerlina, the Four Horsemen, Gluth,
// Gothik, Grobbulus, Heigan, Kel'Thuzad, Loatheb, Maexxna, Noth, Patchwerk,
// Razuvious, Sapphiron and Thaddius, plus 5 instance mobs.
// Integration landed: `CreatureScriptAi` variants + `for_script` arms +
// local `*_state_mut` accessors (+ `ai.rs` per-variant accessors where
// present) + `creature_script_*` dispatcher arms all present (parent
// routes here; GothikTrigger is stateless).
//
// Per-script census ({script name, suggested variant, state, hooks}).
// `anubrekhan`/`cryptguards`/`faerlina`/4HM/gluth/zombie/gothik/
// trigger/grobbulus/heigan/kelthuzad+4 adds/loatheb+3 adds/
// maexxna/webwrap/noth/patchwerk/razuvious/understudy/sapphiron/
// blizzard/stalagg/feugen/tesla/thaddius + 5 instance mobs: all
// covered below. Hook suffixes: r=reset a=aggro u=update
// d=just_died k=killed_unit s=just_summoned sd=summoned_died
// m=movement_inform e=enter_evade dt=damage_taken sh=spell_hit
// sht=spell_hit_target ml=movement_in_line_of_sight(as)
// jrh=just_reached_home jresp=just_respawned ec=enter_combat.
// Former hook stubs are dispatched (S19d); owned remainders below carry
// S19d oracle cites.
//  1. boss_anubrekhan -> Anubrekhan(AnubrekhanAi) r/a/u/d/k/sd/ml
//  2. mob_cryptguards -> Cryptguard(CryptguardAi) r/a/u
//  3. boss_faerlina -> Faerlina(FaerlinaAi) r/a/u/d/k/sh/jrh
//  4. boss_lady_blaumeux -> Blaumeux(BlaumeuxAi) r/a/u/d/k/sht/ml
//  5. boss_highlord_mograine -> Mograine(MograineAi) r/a/u/d/k/sht/ml
//  6. boss_thane_korthazz -> Korthazz(KorthazzAi) r/a/u/d/k/sht/ml
//  7. boss_sir_zeliek -> Zeliek(ZeliekAi) r/a/u/d/k/sht/ml
//  8. boss_gluth -> Gluth(GluthAi) r/a/u/d/sh/ml/jrh
//  9. mob_zombie_chow -> ZombieChow(ZombieChowAi) r/u/sh(+as gate)
// 10. boss_gothik -> Gothik(GothikAi) r/a/u/d/k/sd/e/ml(+as gate,jrh)
// 11. spell_anchor -> GothikTrigger STATELESS r
// 12. boss_grobbulus -> Grobbulus(GrobbulusAi) r/a/u/d/sht/jrh
// 13. boss_heigan -> Heigan(HeiganAi) r/a/u/d/k/ml(+as gate,jrh)
// 14. boss_kelthuzad -> Kelthuzad(KelthuzadAi) r/u/d/k(+as gate,jrh)
// 15. unstoppable_abomination_ai -> KtAbom(KtAbomAi) r/u(+p1 ml/as/sh)
// 16. soldier_frozen_wastes_ai -> KtSoldier(KtSoldierAi) r/u(+p1 hooks)
// 17. soul_weaver_ai -> KtSoulweaver(KtSoulweaverAi) r/u(+p1 hooks)
// 18. mob_guardian_icecrownAI -> KtGuardian(KtGuardianAi) r/u/sh/jrh
// 19. mob_shadow_fissure -> KtShadowFissure(KtShadowFissureAi) r/u
// 20. boss_loatheb -> Loatheb(LoathebAi) r/a/u/d/e/sd/jrh
// 21. mob_rotting_maggot -> RottingMaggot(RottingMaggotAi) r/u/a/ml
// 22. mob_diseased_maggot -> DiseasedMaggot(RottingMaggotAi) r/u/a/ml
// 23. mob_eye_stalk -> EyeStalk(EyeStalkAi) r/u/ml
// 24. boss_maexxna -> Maexxna(MaexxnaAi) r/a/u/d/s/ml/jrh
// 25. mob_webwrap -> Webwrap(WebwrapAi) r/u/d
// 26. boss_noth -> Noth(NothAi) r/a/u/d/k/s/sd/dt(+as gate,jrh)
// 27. boss_patchwerk -> Patchwerk(PatchwerkAi) r/a/u/d/k/jrh
// 28. boss_razuvious -> Razuvious(RazuviousAi) r/a/u/d/k/m/jrh
// 29. deathknight_understudy_ai -> DkUnderstudy(DkUnderstudyAi) r/u/a
// 30. boss_sapphiron -> Sapphiron(SapphironAi) r/a/u/d/m/dt(+as gate)
// 31. npc_sapphiron_blizzard -> SapphironBlizzard(SapphironBlizzardAi)
//     r/u/m
// 32. boss_stalagg -> Stalagg(StalaggAi: shared adds base) r/a/u/d/k
// 33. boss_feugen -> Feugen(FeugenAi: shared adds base) r/a/u/d/k
// 34. npc_tesla_coil -> TeslaCoil(TeslaCoilAi) r/u
// 35. boss_thaddius -> Thaddius(ThaddiusAi) r/u/d/k/jrh
// 36. spirit_of_naxxramas_ai -> SpiritOfNaxxramas(SpiritOfNaxxramasAi)
//     r/u/d
// 37. naxxramas_gargoyle_ai -> NaxxGargoyle(NaxxGargoyleAi)
//     r/u/a/ml/jrh
// 38. naxxramas_plague_slime_ai -> NaxxPlagueSlime(NaxxPlagueSlimeAi)
//     r/u/a
// 39. toxic_tunnel_ai -> ToxicTunnel(ToxicTunnelAi) r/u/ec
// 40. dark_touched_warriorAI -> DarkTouchedWarrior(DarkTouchedWarriorAi)
//     r/u
//
// Shared consts reused from content.rs (NOT redefined here):
// IN_PROGRESS, DONE, NAX_TYPE_* (all 15), NAX_NOT_STARTED,
// NAX_FAIL, NAX_SPECIAL, NAX_NPC_* (bosses, adds, GO-adjacent NPC
// ids), NAX_GO_* (all doors/gates/portals/teslas), GO_STATE_ACTIVE,
// GO_STATE_READY, TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
// STAND_STATE_STAND/KNEEL, SHEATH_UNARMED/SHEATH_MELEE,
// RFD_TEMPSUMMON_DEAD_DESPAWN.
// Global mapping notes: `cast_spell(target, spell, true)` /
// `CF_TRIGGERED` casts are implemented as
// `do_cast_spell_if_can` (self-aura upkeep as `apply_aura_by_id`);
// the integrator threads the triggered flag.
// `HandleEvadeOutOfHome` failure arms map to
// `naxx_handle_evade_out_of_home` (home-range model). `DoResetThreat`
// maps to `Map::do_reset_threat`. `AttackStart`
// overrides map to `<snake>_attack_start` helpers
// (dispatched, S19d). `EnterCombat` override maps to
// `<snake>_enter_combat` (dispatched, S19d).

// ---- enums (AnubrekhanData) ----
const ANUB_SAY_AGGRO1: i32 = 13_000;
const ANUB_SAY_AGGRO2: i32 = 13_002;
const ANUB_SAY_AGGRO3: i32 = 13_003;
const ANUB_SAY_SLAY: i32 = 13_005;
// Recorded remainder (S19d, `boss_anubrekhan.cpp:39,43-46,548,560-583`):
// the `anub_doorAI::OnUse` arm (first-use intro taunt
// `PickRandomValue(SAY_GREET 13004, SAY_TAUNT1-4 13006-13009)` on a living
// Anub'Rekhan + `GO_FLAG_NO_INTERACT` on the door) is unmodeled; the seam
// is the `go_ai_on_use` dispatch (`content/go_ai.rs`), which has no
// Anub-door arm. The supported behavior opens the door without the intro
// taunt.
const ANUB_EMOTE_GENERIC_ENRAGE: i32 = 7798;
const ANUB_SPELL_IMPALE: u32 = 28_783;
const ANUB_SPELL_LOCUSTSWARM: u32 = 28_785;
const ANUB_SPELL_SELF_SPAWN_10: u32 = 28_864;
const ANUB_SPELL_CRYPTGUARD_ENRAGE: u32 = 28_747;
const ANUB_SPELL_CRYPTGUARD_CLEAVE: u32 = 26_350;
const ANUB_SPELL_CRYPTGUARD_WEB: u32 = 28_991;
const ANUB_SPELL_CRYPTGUARD_ACID: u32 = 28_969;
const ANUB_NPC_CRYPT_GUARD: u32 = 16_573;
const ANUB_NPC_CORPSE_SCARAB: u32 = 16_698;
// `CGs` ; third row is the in-fight spawn point.
const ANUB_CG_POS: [[f32; 4]; 3] = [
    [3291.26, -3502.08, 287.26, 2.14],
    [3285.29, -3446.64, 287.26, 4.2],
    [3316.46, -3476.23, 287.26, 3.18],
];
const ANUB_CRYPTGUARD_CLEAVE_CD: u32 = 6000;
const ANUB_CRYPTGUARD_WEB_CD: u32 = 12_000;
const ANUB_CRYPTGUARD_ACID_CD: u32 = 5000;
const ANUB_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;
const ANUB_TEMPSUMMON_CORPSE_DESPAWN: u32 = 5;

// ---- enums (FaerlinaData) ----
const FAER_SAY_PULL: i32 = 12_856;
const FAER_SAY_ENRAGE1: i32 = 12_857;
const FAER_SAY_ENRAGE2: i32 = 12_858;
const FAER_SAY_ENRAGE3: i32 = 12_859;
const FAER_SAY_SLAY1: i32 = 12_854;
const FAER_SAY_SLAY2: i32 = 12_855;
const FAER_SAY_DEATH: i32 = 12_853;
const FAER_SPELL_POSIONBOLT_VOLLEY: u32 = 28_796;
const FAER_SPELL_ENRAGE: u32 = 28_798;
const FAER_SPELL_RAINOFFIRE: u32 = 28_794;
const FAER_SPELL_WIDOWS_EMBRACE: u32 = 28_732;
const FAER_INITIAL_POISONBOLT_VOLLEY_CD: u32 = 8000;
const FAER_RAINOFFIRE_INITIAL_CD: u32 = 16_000;

// ---- enums (FourHorsemenData) ----
const HM4_SPELL_SHIELDWALL: u32 = 29_061;
const HM4_SPELL_SUMMON_PLAYER: u32 = 25_104;
const BLAU_SAY_AGGRO: i32 = 13_010;
const BLAU_SAY_SPECIAL: i32 = 13_013;
const BLAU_SAY_SLAY: i32 = 13_012;
const BLAU_SAY_DEATH: i32 = 13_011;
const BLAU_SPELL_MARK_OF_BLAUMEUX: u32 = 28_833;
const BLAU_SPELL_SPIRIT_OF_BLAUMEUX: u32 = 28_931;
const BLAU_SPELL_VOIDZONE: u32 = 28_863;
const MOG_SAY_AGGRO1: i32 = 13_051;
const MOG_SAY_AGGRO2: i32 = 13_052;
const MOG_SAY_AGGRO3: i32 = 13_053;
const MOG_SAY_SLAY1: i32 = 13_055;
const MOG_SAY_SLAY2: i32 = 13_056;
const MOG_SAY_SPECIAL: i32 = 13_057;
const MOG_SAY_DEATH: i32 = 13_054;
const MOG_SPELL_MARK_OF_MOGRAINE: u32 = 28_834;
const MOG_SPELL_SPIRIT_OF_MOGRAINE: u32 = 28_928;
const MOG_SPELL_RIGHTEOUS_FIRE: u32 = 28_881;
const MOG_SPELL_RIGHTEOUS_FIRE_TRIGGER: u32 = 28_882;
const KORT_SAY_AGGRO: i32 = 13_034;
const KORT_SAY_SPECIAL: i32 = 13_037;
const KORT_SAY_SLAY: i32 = 13_036;
const KORT_SAY_DEATH: i32 = 13_035;
const KORT_SPELL_MARK_OF_KORTHAZZ: u32 = 28_832;
const KORT_SPELL_SPIRIT_OF_KORTHAZZ: u32 = 28_932;
const KORT_SPELL_METEOR: u32 = 28_884;
const ZELI_SAY_AGGRO: i32 = 13_097;
const ZELI_SAY_SPECIAL: i32 = 13_100;
const ZELI_SAY_SLAY: i32 = 13_099;
const ZELI_SAY_DEATH: i32 = 13_098;
const ZELI_SPELL_MARK_OF_ZELIEK: u32 = 28_835;
const ZELI_SPELL_SPIRIT_OF_ZELIEK: u32 = 28_934;
const ZELI_SPELL_HOLY_WRATH: u32 = 28_883;
// `SPELL_MARK` (`boss_four_horsemen.cpp:32`): the detonation spell cast
// with the computed stack damage.
const HM_SPELL_MARK: u32 = 28_836;

// ---- enums (GluthData) ----
const GLUTH_EMOTE_FRENZY: i32 = 1191;
const GLUTH_SPELL_MORTALWOUND: u32 = 25_646;
const GLUTH_SPELL_DECIMATE: u32 = 28_374;
const GLUTH_SPELL_DECIMATE_OTHER: u32 = 28_375;
const GLUTH_SPELL_FRENZY: u32 = 28_371;
const GLUTH_SPELL_BERSERK: u32 = 26_662;
const GLUTH_SPELL_TERRIFYING_ROAR: u32 = 29_685;
const GLUTH_NPC_ZOMBIE_CHOW: u32 = 16_360;
const GLUTH_SPELL_INFECTED_WOUND: u32 = 29_307;
const GLUTH_ZOMBIE_SUMMON_LOC: [[f32; 3]; 3] = [
    [3267.9, -3172.1, 297.42],
    [3253.2, -3132.3, 297.42],
    [3308.3, -3185.8, 297.42],
];
const GLUTH_MORTAL_WOUND_CD: u32 = 10_000;
const GLUTH_DECIMATE_CD: u32 = 105_000;
const GLUTH_FRENZY_CD: u32 = 10_000;
const GLUTH_SUMMON_CD: u32 = 6000;
const GLUTH_BERSERK_CD: u32 = 330_000;
const GLUTH_FEAR_CD: u32 = 20_000;
const GLUTH_ZOMBIE_SEARCH_CD: u32 = 3000;
const GLUTH_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;

// ---- enums (GothikData) ----
const GOTH_SAY_SPEECH_1: i32 = 13_029;
const GOTH_SAY_SPEECH_2: i32 = 13_031;
const GOTH_SAY_SPEECH_3: i32 = 13_032;
const GOTH_SAY_SPEECH_4: i32 = 13_033;
const GOTH_SAY_KILL: i32 = 13_027;
const GOTH_SAY_DEATH: i32 = 13_026;
const GOTH_SAY_TELEPORT: i32 = 13_028;
// Negative broadcast-text ids (`EMOTE_TO_FRAY`/`EMOTE_GATE`).
const GOTH_EMOTE_TO_FRAY: i32 = -1_533_138;
const GOTH_EMOTE_GATE: i32 = -1_533_139;
const GOTH_PHASE_SPEECH: u8 = 0;
const GOTH_PHASE_BALCONY: u8 = 1;
const GOTH_PHASE_GROUND: u8 = 2;
const GOTH_MAX_WAVES: u8 = 18;
const GOTH_SPELL_TELEPORT_LEFT: u32 = 28_025;
const GOTH_SPELL_TELEPORT_RIGHT: u32 = 28_026;
const GOTH_SPELL_HARVESTSOUL: u32 = 28_679;
const GOTH_SPELL_SHADOWBOLT: u32 = 29_317;
const GOTH_SPELL_IMMUNE_ALL: u32 = 29_230;
/// `TELEPORT_PACIFY_TIMER` (`boss_gothik.cpp:54`).
const GOTH_TELEPORT_PACIFY_MS: u32 = 1200;
const GOTH_NPC_UNREL_TRAINEE: u32 = 16_124;
const GOTH_NPC_UNREL_DEATH_KNIGHT: u32 = 16_125;
const GOTH_NPC_UNREL_RIDER: u32 = 16_126;
const GOTH_NPC_SPECT_TRAINEE: u32 = 16_127;
const GOTH_NPC_SPECT_DEATH_KNIGTH: u32 = 16_148;
const GOTH_NPC_SPECT_RIDER: u32 = 16_150;
const GOTH_NPC_SPECT_HORSE: u32 = 16_149;
const GOTH_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;
// `auiSummonData` wave table : entry x3 + timer ms.
const GOTH_WAVES: [[u32; 4]; 18] = [
    [16_124, 0, 0, 20_000],
    [16_124, 0, 0, 20_000],
    [16_124, 0, 0, 10_000],
    [16_125, 0, 0, 10_000],
    [16_124, 0, 0, 15_000],
    [16_125, 0, 0, 5000],
    [16_124, 0, 0, 20_000],
    [16_125, 16_124, 0, 10_000],
    [16_126, 0, 0, 10_000],
    [16_124, 0, 0, 5000],
    [16_125, 0, 0, 15_000],
    [16_124, 16_126, 0, 10_000],
    [16_125, 0, 0, 10_000],
    [16_124, 0, 0, 10_000],
    [16_126, 0, 0, 5000],
    [16_125, 0, 0, 5000],
    [16_124, 0, 0, 20_000],
    [16_126, 16_125, 16_124, 50_000],
];

// ---- enums (GrobbulusData) ----
const GROB_SPELL_SLIME_STREAM: u32 = 28_137;
const GROB_SPELL_MUTATING_INJECTION: u32 = 28_169;
const GROB_SPELL_SLIME_SPRAY: u32 = 28_157;
const GROB_SPELL_BERSERK: u32 = 26_662;
const GROB_SPELL_POISON_CLOUD: u32 = 28_240;
const GROB_NPC_FALLOUT_SLIME: u32 = 16_290;
const GROB_BERSERK_TIMER: u32 = 720_000;
const GROB_SLIMESTREAM_REPEAT_CD: u32 = 1500;
const GROB_TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT: u32 = 4;

// ---- enums (HeiganData) ----
const HEIG_PHASE_FIGHT: u8 = 1;
const HEIG_PHASE_DANCE: u8 = 2;
const HEIG_SAY_AGGRO1: i32 = 13_041;
const HEIG_SAY_AGGRO2: i32 = 13_042;
const HEIG_SAY_AGGRO3: i32 = 13_043;
const HEIG_SAY_SLAY: i32 = 13_045;
const HEIG_SAY_TAUNT1: i32 = 13_046;
const HEIG_SAY_TAUNT2: i32 = 13_047;
const HEIG_SAY_TAUNT3: i32 = 13_048;
const HEIG_SAY_TAUNT4: i32 = 13_050;
const HEIG_SAY_CHANNELING: i32 = 13_049;
const HEIG_SAY_DEATH: i32 = -1_533_118;
const HEIG_SPELL_ERUPTION: u32 = 29_371;
const HEIG_SPELL_PLAGUE_WAVE: u32 = 30_243;
const HEIG_SPELL_DECREPIT_FEVER: u32 = 29_998;
const HEIG_SPELL_PLAGUE_CLOUD: u32 = 29_350;
const HEIG_SPELL_TELEPORT_SELF: u32 = 30_211;
const HEIG_SPELL_MANABURN: u32 = 29_310;
const HEIG_NPC_PLAGUE_WAVE: u32 = 17_293;
const HEIG_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
/// `GO_FLAG_NO_INTERACT` (`GameObjectDefines.h:79`): set on the Heigan
/// entrance door while it is closed.
const NAX_GO_FLAG_NO_INTERACT: u32 = 0x10;
const HEIG_SAFE_SPOT_FISSURES: [[f32; 3]; 3] = [
    [2747.0, -3754.0, 274.0],
    [2805.8, -3695.88, 273.61],
    [2812.95, -3703.52, 273.61],
];
const HEIG_SECT1_SAFE_SPOT: [[f32; 3]; 3] = [
    [2799.5, -3691.0, 273.62],
    [2810.67, -3706.06, 275.0],
    [2803.51, -3697.42, 274.1],
];
const HEIG_SECT2_SAFE_SPOT: [f32; 3] = [2790.51, -3690.45, 273.622];
const HEIG_SECT3_SAFE_SPOT: [f32; 3] = [2778.4, -3702.645, 273.621];
const HEIG_SECT4_SAFE_SPOT: [[f32; 3]; 3] = [
    [2777.2, -3712.41, 273.63],
    [2783.06, -3717.7, 273.63],
    [2791.62, -3726.04, 273.63],
];
// Shared with the Loatheb arm (same eye-stalk positions).
const NAX_EYE_STALK_POSITIONS: [[f32; 4]; 20] = [
    [2761.28, -3765.37, 275.08, 1.24],
    [2770.17, -3782.11, 275.08, 1.33],
    [2798.11, -3788.94, 275.08, 2.35],
    [2797.91, -3776.86, 275.08, 2.25],
    [2792.06, -3762.52, 275.08, 2.9],
    [2789.87, -3752.15, 275.08, 2.74],
    [2804.21, -3757.96, 275.08, 3.9],
    [2821.16, -3759.75, 275.08, 4.47],
    [2834.64, -3751.23, 275.08, 4.27],
    [2843.54, -3768.08, 275.08, 3.06],
    [2862.4, -3758.3, 275.08, 4.8],
    [2877.8, -3762.46, 275.08, 4.8],
    [2894.11, -3757.89, 275.08, 4.56],
    [2895.25, -3779.5, 275.08, 2.4],
    [2881.59, -3782.22, 275.08, 2.79],
    [2867.2, -3778.21, 275.08, 3.01],
    [2851.39, -3776.54, 275.08, 2.69],
    [2846.16, -3789.13, 275.08, 1.79],
    [2830.09, -3776.49, 275.08, 0.94],
    [2813.34, -3780.97, 275.08, 1.84],
];

// ---- enums (KelthuzadData + AddSpells) ----
const KT_SAY_AGGRO1: i32 = 12_995;
const KT_SAY_AGGRO2: i32 = 12_996;
const KT_SAY_AGGRO3: i32 = 12_997;
const KT_SAY_SLAY1: i32 = 13_021;
const KT_EMOTE_SLAY: i32 = 13_022;
const KT_SAY_DEATH: i32 = 13_019;
const KT_SAY_CHAIN1: i32 = 13_017;
const KT_SAY_CHAIN2: i32 = 13_018;
const KT_SAY_FROST_BLAST: i32 = 13_020;
const KT_SAY_REQUEST_AID: i32 = 12_998;
const KT_SAY_SPECIAL1_MANA_DET: i32 = 13_492;
const KT_SAY_SPECIAL2_DISPELL: i32 = -1_533_108;
const KT_SPELL_VISUAL_CHANNEL: u32 = 29_423;
const KT_SPELL_FROST_BOLT: u32 = 28_478;
const KT_SPELL_FROST_BOLT_NOVA: u32 = 28_479;
const KT_SPELL_CHAINS_OF_KELTHUZAD: u32 = 28_408;
const KT_SPELL_MANA_DETONATION: u32 = 27_819;
const KT_SPELL_SHADOW_FISSURE: u32 = 27_810;
const KT_SPELL_VOID_BLAST: u32 = 27_812;
const KT_SPELL_FROST_BLAST: u32 = 27_808;
const KT_SPELL_BERSERK: u32 = 28_498;
const KT_SPELL_BLOOD_TAP: u32 = 28_470;
const KT_SPELL_MORTAL_WOUND: u32 = 28_467;
const KT_NPC_SOLDIER_FROZEN: u32 = 16_427;
const KT_NPC_UNSTOPPABLE_ABOM: u32 = 16_428;
const KT_NPC_SOUL_WEAVER: u32 = 16_429;
const KT_NPC_GUARDIAN: u32 = 16_441;
const KT_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
const KT_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const KT_ALCOVES: [[f32; 2]; 7] = [
    [3768.4, -5072.0],
    [3729.3, -5044.1],
    [3683.0, -5054.05],
    [3654.15, -5093.48],
    [3664.55, -5140.5],
    [3704.0, -5170.0],
    [3751.95, -5158.9],
];
const KT_ALCOVE_Z: f32 = 143.5;
const KT_ABOMINATION_SPAWN_MS: [u32; 14] = [
    44_000, 72_000, 100_000, 130_000, 153_000, 176_000, 193_000, 212_000, 232_000, 252_000,
    268_000, 285_000, 300_000, 318_000,
];
const KT_SOULWEAVER_SPAWN_MS: [u32; 14] = [
    44_000, 68_000, 97_000, 130_000, 155_000, 170_000, 190_000, 213_000, 235_000, 256_000, 271_000,
    285_000, 294_000, 300_000,
];
const KT_WINDOW_PORTALS: [[f32; 2]; 4] = [
    [3760.57, -5173.93],
    [3700.14, -5185.68],
    [3732.62, -5027.67],
    [3783.36, -5062.35],
];
const KT_ALCOVE_ADD_PULL_RADIUS: f32 = 30.0;
const KT_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;
const KT_TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT: u32 = 4;
const KT_SHACKLE_1: u32 = 9484;
const KT_SHACKLE_2: u32 = 9485;
const KT_SHACKLE_3: u32 = 10_955;

// ---- enums (LoathebData) ----
const LOAT_SPELL_CORRUPTED_MIND: u32 = 29_201;
const LOAT_SPELL_POISON_AURA: u32 = 29_865;
const LOAT_SPELL_INEVITABLE_DOOM: u32 = 29204;
const LOAT_SPELL_REMOVE_CURSE: u32 = 30_281;
const LOAT_NPC_SPORE: u32 = 16_286;
/// `SPELL_FUNGAL_BLOOM` (`boss_loatheb.cpp:26`): cast by spores, stripped on
/// wipe.
const LOAT_SPELL_FUNGAL_BLOOM: u32 = 29_232;
const LOAT_NPC_EYE_STALK: u32 = 16_236;
const LOAT_SPORE_LOCS: [[f32; 3]; 2] = [[2951.0, -4016.0, 274.0], [2870.0, -3978.0, 274.0]];
const LOAT_MAX_STALKS_UP: usize = 6;
const LOAT_TEMPSUMMON_CORPSE_TIMED_DESPAWN: u32 = 6;
const LOAT_TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT: u32 = 4;
const MAGGOT_SPELL_RETCHING_PLAGUE: u32 = 30_079;
const ESTALK_SPELL_MIND_FLAY: u32 = 29_407;
const ESTALK_SPELL_SUBMERGE: u32 = 26_234;

// ---- enums (MaexxnaData) ----
const MAEX_EMOTE_BOSS_GENERIC_ENRAGE: i32 = 2384;
const MAEX_SPELL_WEBWRAP: u32 = 28_622;
const MAEX_SPELL_WEBSPRAY: u32 = 29_484;
const MAEX_SPELL_POISONSHOCK: u32 = 28_741;
const MAEX_SPELL_NECROTICPOISON: u32 = 28_776;
const MAEX_SPELL_ENRAGE: u32 = 28_747;
const MAEX_SPELL_SUMMON_SPIDERLING: u32 = 29_434;
const MAEX_SPELL_SUMMON_WEB_WRAP: u32 = 28_627;
const MAEX_NPC_SPIDERLING: u32 = 17_055;
/// `NPC_WEB_WRAP`.
const MAEX_NPC_WEB_WRAP: u32 = 16_486;
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`.
const MAEX_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;
const MAEX_WEB_WRAP_LOCS: [[f32; 3]; 8] = [
    [3562.4, -3890.35, 314.3],
    [3560.78, -3878.1, 316.18],
    [3554.95, -3863.24, 314.46],
    [3549.02, -3855.07, 311.58],
    [3538.34, -3844.68, 314.21],
    [3526.43, -3838.73, 317.1],
    [3507.84, -3832.71, 319.0],
    [3493.35, -3834.06, 318.71],
];

// ---- enums (eSpell/eScriptText/eNPCs) ----
const NOTH_SPELL_TP_CENTER: u32 = 29_231;
const NOTH_SPELL_TP_BALC: u32 = 29_216;
const NOTH_SPELL_CRIPPLE: u32 = 29_212;
const NOTH_SPELL_CURSE_PLAGUEBRINGER: u32 = 29_213;
const NOTH_SPELL_IMMUNE_ALL: u32 = 29_230;
const NOTH_SPELL_BLINK_1: u32 = 29_208;
const NOTH_SPELL_BLINK_2: u32 = 29_209;
const NOTH_SPELL_BLINK_3: u32 = 29_210;
const NOTH_SPELL_BLINK_4: u32 = 29_211;
const NOTH_SPELL_SUM_WARR_SW: u32 = 29_247;
const NOTH_SPELL_SUM_WARR_NW: u32 = 29_248;
const NOTH_SPELL_SUM_WARR_NE: u32 = 29_249;
const NOTH_CHAMPION_SPELLS: [u32; 10] = [
    29_217, 29_224, 29_225, 29_227, 29_238, 29_255, 29_267, 29_257, 29_258, 29_262,
];
const NOTH_SPELL_SUM_GUARD_NE: u32 = 29_226;
const NOTH_SPELL_SUM_GUARD_NW: u32 = 29_239;
const NOTH_SPELL_SUM_GUARD_SW1: u32 = 29_256;
const NOTH_SPELL_SUM_GUARD_SW2: u32 = 29_268;
const NOTH_NPC_PLAGUED_GUARDIAN: u32 = 16_981;
const NOTH_NPC_PLAGUED_CONSTRUCT: u32 = 16_982;
const NOTH_NPC_PLAGUED_CHAMPION: u32 = 16_983;
const NOTH_NPC_PLAGUED_WARRIOR: u32 = 16_984;
const NOTH_SAY_AGGRO1: i32 = 13_061;
const NOTH_SAY_AGGRO2: i32 = 13_062;
const NOTH_SAY_AGGRO3: i32 = 13_063;
const NOTH_SAY_SUMMON: i32 = 13_067;
const NOTH_SAY_SLAY1: i32 = 13_065;
const NOTH_SAY_SLAY2: i32 = 13_066;
const NOTH_SAY_DEATH: i32 = 13_064;
const NOTH_CONSTRUCT_POS: [[f32; 4]; 3] = [
    [2649.0, -3456.0, 264.0, 5.0],
    [2727.0, -3458.0, 263.5, 3.8],
    [2727.0, -3534.0, 268.0, 0.1],
];
const NOTH_TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT: u32 = 4;

// ---- enums (PatchwerkData) ----
const PATCH_SAY_AGGRO1: i32 = 13_068;
const PATCH_SAY_AGGRO2: i32 = 13_069;
const PATCH_SAY_SLAY: i32 = 13_071;
const PATCH_SAY_DEATH: i32 = 13_070;
const PATCH_EMOTE_BERSERK: i32 = 4428;
const PATCH_EMOTE_ENRAGE: i32 = 2384;
const PATCH_SPELL_HATEFUL_STRIKE: u32 = 28_308;
const PATCH_SPELL_ENRAGE: u32 = 28_131;
const PATCH_SPELL_BERSERK: u32 = 27_680;
const PATCH_SPELL_SLIMEBOLT: u32 = 32_309;
const PATCH_BERSERK_TIMER: u32 = 420_000;
const PATCH_HATEFUL_CD: u32 = 1200;
const PATCH_SLIMEBOLT_INITIAL: u32 = 450_000;
const PATCH_SLIMEBOLT_REPEAT_CD: u32 = 5000;

// ---- enums (RazuviousData) ----
const RAZ_SAY_AGGRO1: i32 = 13_072;
const RAZ_SAY_AGGRO2: i32 = 13_073;
const RAZ_SAY_AGGRO3: i32 = 13_074;
const RAZ_SAY_SLAY1: i32 = 13_080;
const RAZ_SAY_SLAY2: i32 = 13_081;
const RAZ_SAY_COMMAND1: i32 = 13_075;
const RAZ_SAY_COMMAND2: i32 = 13_076;
const RAZ_SAY_COMMAND3: i32 = 13_077;
const RAZ_SAY_COMMAND4: i32 = 13_078;
const RAZ_SAY_DEATH: i32 = 13_079;
const RAZ_EMOTE_SHOUT: i32 = 13_082;
const RAZ_SPELL_UNBALANCING_STRIKE: u32 = 26_613;
const RAZ_SPELL_DISRUPTING_SHOUT: u32 = 29_107;
const RAZ_SPELL_HOPELESS: u32 = 29_125;
const RAZ_NPC_DK_UNDERSTUDY: u32 = 16_803;
const RAZ_ADD_POSITIONS: [[f32; 4]; 4] = [
    [2757.48, -3111.52, 267.768, 3.92699],
    [2762.05, -3084.47, 267.768, 2.1293],
    [2778.91, -3114.14, 267.768, 5.28835],
    [2781.87, -3088.19, 267.768, 0.907_571],
];
const RAZ_TEMPSUMMON_CORPSE_TIMED_DESPAWN: u32 = 6;

// ---- enums (SapphironData) ----
const SAPP_EMOTE_ENRAGE: i32 = 2384;
const SAPP_PHASE_GROUND: u8 = 1;
const SAPP_PHASE_LIFT_OFF: u8 = 2;
const SAPP_PHASE_AIR_BOLTS: u8 = 3;
const SAPP_PHASE_LANDING: u8 = 5;
const SAPP_SPELL_ICEBOLT: u32 = 28_522;
const SAPP_SPELL_FROST_BREATH: u32 = 28_524;
const SAPP_SPELL_FROST_BREATH_DUMMY: u32 = 30_101;
const SAPP_SPELL_FROST_AURA: u32 = 28_529;
const SAPP_SPELL_LIFE_DRAIN: u32 = 28_542;
const SAPP_SPELL_BESERK: u32 = 26_662;
const SAPP_SPELL_CLEAVE: u32 = 19_983;
const SAPP_SPELL_TAIL_SWEEP: u32 = 15_847;
const SAPP_SPELL_PERIODIC_BUFFET: u32 = 29_327;
const SAPP_SPELL_SAPPHIRON_DIES: u32 = 29_357;
const SAPP_MOVE_POINT_LIFTOFF: u32 = 1;
const SAPP_NPC_WING_BUFFET: u32 = 17_025;
const SAPP_AURA_STUN_IMMUNE_EXTRA: u32 = 17_131;
const SAPP_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;
/// `GO_ICEBLOCK` (ice-block spawn).
pub(crate) const SAPP_GO_ICEBLOCK: u32 = 181_247;

// ---- enums ----
const THAD_SAY_STAL_AGGRO: i32 = 13_083;
const THAD_SAY_STAL_SLAY: i32 = 13_085;
const THAD_SAY_STAL_DEATH: i32 = 13_084;
const THAD_SAY_FEUG_AGGRO: i32 = 13_023;
const THAD_SAY_FEUG_SLAY: i32 = 13_025;
const THAD_SAY_FEUG_DEATH: i32 = 13_024;
const THAD_SPELL_WARSTOMP: u32 = 28_125;
const THAD_SPELL_STATIC_FIELD: u32 = 28_135;
const THAD_SPELL_POWERSURGE: u32 = 28_134;
const THAD_SPELL_MAGNETIC_PULL: u32 = 28_337;
const THAD_SAY_SLAY: i32 = 13_096;
const THAD_SAY_ELECT: i32 = 13_090;
const THAD_SAY_DEATH: i32 = 13_089;
const THAD_SPELL_THADIUS_SPAWN: u32 = 28_160;
/// `UNIT_STAND_STATE_DEAD` for the fake-death tableau.
const THAD_STAND_STATE_DEAD: u8 = 7;
const THAD_SPELL_THADIUS_LIGHTNING_VISUAL: u32 = 28_136;
const THAD_SPELL_BALL_LIGHTNING: u32 = 28_299;
const THAD_SPELL_CHAIN_LIGHTNING: u32 = 28_167;
/// `SPELL_POSITIVE_CHARGE_APPLY` (`boss_thaddius.cpp:81`).
const THAD_SPELL_POSITIVE_CHARGE_APPLY: u32 = 28_059;
/// `SPELL_POSITIVE_CHARGE_TICK` (`boss_thaddius.cpp:82`).
const THAD_SPELL_POSITIVE_CHARGE_TICK: u32 = 28_062;
/// `SPELL_POSITIVE_CHARGE_AMP` (`boss_thaddius.cpp:83`).
const THAD_SPELL_POSITIVE_CHARGE_AMP: u32 = 29_659;
/// `SPELL_NEGATIVE_CHARGE_APPLY` (`boss_thaddius.cpp:85`).
const THAD_SPELL_NEGATIVE_CHARGE_APPLY: u32 = 28_084;
/// `SPELL_NEGATIVE_CHARGE_TICK` (`boss_thaddius.cpp:86`).
const THAD_SPELL_NEGATIVE_CHARGE_TICK: u32 = 28_085;
/// `SPELL_NEGATIVE_CHARGE_AMP` (`boss_thaddius.cpp:87`).
const THAD_SPELL_NEGATIVE_CHARGE_AMP: u32 = 29_660;
const THAD_SPELL_BESERK: u32 = 27_680;
const THAD_SPELL_POLARITY_SHIFT: u32 = 28_089;
const THAD_EMOTE_LOSING_LINK: i32 = 12_156;
const THAD_EMOTE_TESLA_OVERLOAD: i32 = 12_178;
const THAD_SPELL_FEUGEN_CHAIN: u32 = 28_111;
const THAD_SPELL_STALAGG_CHAIN: u32 = 28_096;
const THAD_SPELL_SHOCK_OVERLOAD: u32 = 28_159;
const THAD_SPELL_SHOCK: u32 = 28_099;
/// `UNIT_STAND_STATE_STAND` for the fake-death undo.
const THAD_STAND_STATE_STAND: u8 = 0;
const THAD_PHASE_NOT_STARTED: u8 = 0;
const THAD_PHASE1: u8 = 1;
const THAD_PHASE_TRANSITION: u8 = 2;
const THAD_PHASE2: u8 = 3;
const THAD_ENRAGE_TIMER: u32 = 300_000;
const THAD_MAGNETIC_PULL_TIMER: u32 = 20_500;
const THAD_NPC_STALAGG: u32 = 15_929;
const THAD_NPC_FEUGEN: u32 = 15_930;
const THAD_NPC_TESLA_COIL: u32 = 16_218;
const THAD_ADD_POSITIONS: [[f32; 4]; 2] = [
    [3449.03, -2934.74, 312.18, 5.41],
    [3508.85, -2994.08, 312.18, 2.33],
];
const THAD_TESLA_COIL_POSITIONS: [[f32; 3]; 2] =
    [[3487.1, -2911.5, 319.526], [3527.81, -2952.38, 319.526]];
const THAD_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const THAD_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;

// ---- mob enums ----
const SPIRIT_SPELL_STEALTH_DETECT: u32 = 18_950;
const SPIRIT_SPELL_PORTAL_VISUAL: u32 = 28_383;
const SPIRIT_SPELL_PORTAL_SHADOW: u32 = 28_384;
const SPIRIT_SPELL_SHADOWBOLT_VOLLEY: u32 = 28_599;
const SPIRIT_NPC_PORTAL: u32 = 16_420;
const SPIRIT_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
const GARG_SPELL_INVISIBILITY_STEALTH_DETECTION: u32 = 18_950;
const GARG_SPELL_STONESKIN: u32 = 28_995;
const GARG_SPELL_GARGOYLE_STONEFORM_VISUAL: u32 = 29_153;
const GARG_SPELL_ACID_VOLLEY: u32 = 29_325;
const GARG_BCT_STRANGE_NOISE: i32 = 10_755;
const GARG_NPC_STONESKIN_ENTRY: u32 = 16_168;
const TOXIC_SPELL_POISON_AURA: u32 = 28_370;
const DTW_NPC_DEATHCHARGER_STEED: u32 = 16_067;

// ---- State structs (member order) ----

pub(crate) struct AnubrekhanAi {
    impale_timer_ms: u32,
    locust_swarm_timer_ms: u32,
    corpse_explosion_timer_ms: u32,
    restore_target_timer_ms: u32,
    first_blood: bool,
    dead_crypt_guards: Vec<ObjectGuid>,
    summoned_crypt_guards: Vec<ObjectGuid>,
}

impl AnubrekhanAi {
    pub(super) fn new() -> Self {
        Self {
            impale_timer_ms: 0,
            locust_swarm_timer_ms: 0,
            corpse_explosion_timer_ms: 0,
            restore_target_timer_ms: 0,
            first_blood: false,
            dead_crypt_guards: Vec::new(),
            summoned_crypt_guards: Vec::new(),
        }
    }
}

pub(crate) struct CryptguardAi {
    is_enraged: bool,
    web_timer_ms: u32,
    acid_spit_timer_ms: u32,
    cleave_timer_ms: u32,
}

impl CryptguardAi {
    pub(super) fn new() -> Self {
        Self {
            is_enraged: false,
            web_timer_ms: 0,
            acid_spit_timer_ms: 0,
            cleave_timer_ms: 0,
        }
    }
}

#[allow(clippy::struct_field_names)]
pub(crate) struct FaerlinaAi {
    poison_bolt_volley_timer_ms: u32,
    rain_of_fire_timer_ms: u32,
    enrage_timer_ms: u32,
}

impl FaerlinaAi {
    pub(super) fn new() -> Self {
        Self {
            poison_bolt_volley_timer_ms: 0,
            rain_of_fire_timer_ms: 0,
            enrage_timer_ms: 0,
        }
    }
}

// Shared 4HM base fields, inlined per horseman (
// `boss_four_horsemen_shared`; spirit entries
// 16775/16776/16778/16777 summon scriptless in the oracle (recorded
// deviation, S19d: the supported behavior drives the dormant AIs).
pub(crate) struct BlaumeuxAi {
    is_spirit: bool,
    shield_wall_1: bool,
    shield_wall_2: bool,
    mark_timer_ms: u32,
    shield_wall_timer_ms: u32,
    pull_check_ms: u32,
    kill_say_cooldown_ms: u32,
    ability_timer_ms: u32,
}

impl BlaumeuxAi {
    pub(super) fn new() -> Self {
        Self {
            is_spirit: false,
            shield_wall_1: false,
            shield_wall_2: false,
            mark_timer_ms: 0,
            shield_wall_timer_ms: 0,
            pull_check_ms: 0,
            kill_say_cooldown_ms: 0,
            ability_timer_ms: 0,
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
pub(crate) struct MograineAi {
    is_spirit: bool,
    shield_wall_1: bool,
    shield_wall_2: bool,
    mark_timer_ms: u32,
    shield_wall_timer_ms: u32,
    pull_check_ms: u32,
    kill_say_cooldown_ms: u32,
    aggro_text_timer_ms: u32,
    aggro_text_pending: bool,
    special_say_cooldown_ms: u32,
}

impl MograineAi {
    pub(super) fn new() -> Self {
        Self {
            is_spirit: false,
            shield_wall_1: false,
            shield_wall_2: false,
            mark_timer_ms: 0,
            shield_wall_timer_ms: 0,
            pull_check_ms: 0,
            kill_say_cooldown_ms: 0,
            aggro_text_timer_ms: 0,
            aggro_text_pending: false,
            special_say_cooldown_ms: 0,
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
pub(crate) struct KorthazzAi {
    is_spirit: bool,
    shield_wall_1: bool,
    shield_wall_2: bool,
    mark_timer_ms: u32,
    shield_wall_timer_ms: u32,
    pull_check_ms: u32,
    kill_say_cooldown_ms: u32,
    aggro_text_timer_ms: u32,
    aggro_text_pending: bool,
    ability_timer_ms: u32,
}

impl KorthazzAi {
    pub(super) fn new() -> Self {
        Self {
            is_spirit: false,
            shield_wall_1: false,
            shield_wall_2: false,
            mark_timer_ms: 0,
            shield_wall_timer_ms: 0,
            pull_check_ms: 0,
            kill_say_cooldown_ms: 0,
            aggro_text_timer_ms: 0,
            aggro_text_pending: false,
            ability_timer_ms: 0,
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
pub(crate) struct ZeliekAi {
    is_spirit: bool,
    shield_wall_1: bool,
    shield_wall_2: bool,
    mark_timer_ms: u32,
    shield_wall_timer_ms: u32,
    pull_check_ms: u32,
    kill_say_cooldown_ms: u32,
    aggro_text_timer_ms: u32,
    aggro_text_pending: bool,
    ability_timer_ms: u32,
}

impl ZeliekAi {
    pub(super) fn new() -> Self {
        Self {
            is_spirit: false,
            shield_wall_1: false,
            shield_wall_2: false,
            mark_timer_ms: 0,
            shield_wall_timer_ms: 0,
            pull_check_ms: 0,
            kill_say_cooldown_ms: 0,
            aggro_text_timer_ms: 0,
            aggro_text_pending: false,
            ability_timer_ms: 0,
        }
    }
}

pub(crate) struct GluthAi {
    mortal_wound_timer_ms: u32,
    decimate_timer_ms: u32,
    frenzy_timer_ms: u32,
    summon_timer_ms: u32,
    berserk_timer_ms: u32,
    terrifying_roar_timer_ms: u32,
    zombie_search_timer_ms: u32,
    evade_check_timer_ms: u32,
    five_percent: u32,
}

impl GluthAi {
    pub(super) fn new() -> Self {
        Self {
            mortal_wound_timer_ms: 0,
            decimate_timer_ms: 0,
            frenzy_timer_ms: 0,
            summon_timer_ms: 0,
            berserk_timer_ms: 0,
            terrifying_roar_timer_ms: 0,
            zombie_search_timer_ms: 0,
            evade_check_timer_ms: 0,
            five_percent: 0,
        }
    }
}

pub(crate) struct ZombieChowAi {
    is_hit_by_decimate: bool,
}

impl ZombieChowAi {
    pub(super) fn new() -> Self {
        Self {
            is_hit_by_decimate: false,
        }
    }
}

pub(crate) struct GothikAi {
    phase: u8,
    speech_count: u8,
    speech_timer_ms: u32,
    summon_count: u8,
    summon_timer_ms: u32,
    teleport_timer_ms: u32,
    teleport_cast_delay_ms: u32,
    shadowbolt_timer_ms: u32,
    harvest_soul_timer_ms: u32,
    num_tp: u32,
    check_side_timer_ms: u32,
    gates_opened: bool,
    just_teleported: bool,
    /// `m_bRightSide` (`boss_gothik.cpp:98`, reset false at
    /// `:118`): latched at each teleport landing, drives the
    /// ground-phase teleport spell choice.
    right_side: bool,
}

impl GothikAi {
    pub(super) fn new() -> Self {
        Self {
            phase: 0,
            speech_count: 0,
            speech_timer_ms: 0,
            summon_count: 0,
            summon_timer_ms: 0,
            teleport_timer_ms: 0,
            teleport_cast_delay_ms: 0,
            shadowbolt_timer_ms: 0,
            harvest_soul_timer_ms: 0,
            num_tp: 0,
            check_side_timer_ms: 0,
            gates_opened: false,
            just_teleported: false,
            right_side: false,
        }
    }
}

#[allow(clippy::struct_field_names)]
pub(crate) struct GrobbulusAi {
    slime_stream_timer_ms: u32,
    mutating_injection_timer_ms: u32,
    poison_cloud_timer_ms: u32,
    slime_spray_timer_ms: u32,
    berserk_timer_ms: u32,
}

impl GrobbulusAi {
    pub(super) fn new() -> Self {
        Self {
            slime_stream_timer_ms: 0,
            mutating_injection_timer_ms: 0,
            poison_cloud_timer_ms: 0,
            slime_spray_timer_ms: 0,
            berserk_timer_ms: 0,
        }
    }
}

pub(crate) struct HeiganAi {
    current_phase: u8,
    eruption_phase: u8,
    kill_cooldown_ms: u32,
    fever_timer_ms: u32,
    erupt_timer_ms: u32,
    dance_timer_ms: u32,
    dance_end_timer_ms: u32,
    dance_end_pending: bool,
    taunt_timer_ms: u32,
    door_close_timer_ms: u32,
    door_close_pending: bool,
    manaburn_timer_ms: u32,
    port_player_timer_ms: u32,
    ported_this_phase: Vec<ObjectGuid>,
}

impl HeiganAi {
    pub(super) fn new() -> Self {
        Self {
            current_phase: 0,
            eruption_phase: 0,
            kill_cooldown_ms: 0,
            fever_timer_ms: 0,
            erupt_timer_ms: 0,
            dance_timer_ms: 0,
            dance_end_timer_ms: 0,
            dance_end_pending: false,
            taunt_timer_ms: 0,
            door_close_timer_ms: 0,
            door_close_pending: false,
            manaburn_timer_ms: 0,
            port_player_timer_ms: 0,
            ported_this_phase: Vec::new(),
        }
    }
}

pub(crate) struct KelthuzadAi {
    p1_adds: Vec<ObjectGuid>,
    p1_timer_ms: i32,
    has_put_in_combat: bool,
    p3_started: bool,
    num_summoned_guardians: u32,
    num_skeletons: u32,
    abom_spawn_idx: usize,
    soul_spawn_idx: usize,
    skeleton_timer_ms: u32,
    enrage_timer_ms: u32,
    time_since_last_frost_blast_ms: u32,
    time_since_last_shadow_fissure_ms: u32,
    time_since_last_ae_frost_bolt_ms: u32,
    kill_say_timer_ms: u32,
    frostbolt_timer_ms: u32,
    shadow_fissure_timer_ms: u32,
    detonate_mana_timer_ms: u32,
    frostbolt_volley_timer_ms: u32,
    frost_blast_timer_ms: u32,
    chains_timer_ms: u32,
    summon_guardian_timer_ms: u32,
    summon_guardian_pending: bool,
}

impl KelthuzadAi {
    pub(super) fn new() -> Self {
        Self {
            p1_adds: Vec::new(),
            p1_timer_ms: 0,
            has_put_in_combat: false,
            p3_started: false,
            num_summoned_guardians: 0,
            num_skeletons: 0,
            abom_spawn_idx: 0,
            soul_spawn_idx: 0,
            skeleton_timer_ms: 0,
            enrage_timer_ms: 0,
            time_since_last_frost_blast_ms: 0,
            time_since_last_shadow_fissure_ms: 0,
            time_since_last_ae_frost_bolt_ms: 0,
            kill_say_timer_ms: 0,
            frostbolt_timer_ms: 0,
            shadow_fissure_timer_ms: 0,
            detonate_mana_timer_ms: 0,
            frostbolt_volley_timer_ms: 0,
            frost_blast_timer_ms: 0,
            chains_timer_ms: 0,
            summon_guardian_timer_ms: 0,
            summon_guardian_pending: false,
        }
    }
}

// Shared `kt_p1AddAI` base: only the aggro latch (`Reset`
// is pure virtual; derived timers below).
pub(crate) struct KtAbomAi {
    has_aggroed: bool,
    mortal_wound_timer_ms: u32,
}

impl KtAbomAi {
    pub(super) fn new() -> Self {
        Self {
            has_aggroed: false,
            mortal_wound_timer_ms: 0,
        }
    }
}

pub(crate) struct KtSoldierAi {
    has_aggroed: bool,
}

impl KtSoldierAi {
    pub(super) fn new() -> Self {
        Self { has_aggroed: false }
    }
}

pub(crate) struct KtSoulweaverAi {
    has_aggroed: bool,
}

impl KtSoulweaverAi {
    pub(super) fn new() -> Self {
        Self { has_aggroed: false }
    }
}

pub(crate) struct KtGuardianAi {
    blood_tap_timer_ms: u32,
}

impl KtGuardianAi {
    pub(super) fn new() -> Self {
        Self {
            blood_tap_timer_ms: 0,
        }
    }
}

pub(crate) struct KtShadowFissureAi {
    timer_ms: u32,
    have_casted: bool,
}

impl KtShadowFissureAi {
    pub(super) fn new() -> Self {
        Self {
            timer_ms: 0,
            have_casted: false,
        }
    }
}

pub(crate) struct LoathebAi {
    summon_timer_ms: u32,
    corrupted_mind_timer_ms: u32,
    poison_aura_timer_ms: u32,
    inevitable_doom_timer_ms: u32,
    remove_curse_timer_ms: u32,
    num_dooms: u32,
    spore_loc: [f32; 3],
    stalk_timer_ms: [u32; 6],
    stalk_state: [u8; 6],
    stalk_guid: [ObjectGuid; 6],
    stalk_index: [u8; 6],
    available_eye_locs: Vec<u8>,
    spore_guids: Vec<ObjectGuid>,
}

impl LoathebAi {
    pub(super) fn new() -> Self {
        Self {
            summon_timer_ms: 0,
            corrupted_mind_timer_ms: 0,
            poison_aura_timer_ms: 0,
            inevitable_doom_timer_ms: 0,
            remove_curse_timer_ms: 0,
            num_dooms: 0,
            spore_loc: [0.0; 3],
            stalk_timer_ms: [0; 6],
            stalk_state: [0; 6],
            stalk_guid: [ObjectGuid::EMPTY; 6],
            stalk_index: [0; 6],
            available_eye_locs: Vec::new(),
            spore_guids: Vec::new(),
        }
    }
}

pub(crate) struct RottingMaggotAi {
    is_diseased: bool,
    aggro_position: Position,
    has_aggro_position: bool,
}

impl RottingMaggotAi {
    pub(super) fn new() -> Self {
        Self {
            is_diseased: false,
            aggro_position: Position::default(),
            has_aggro_position: false,
        }
    }

    pub(super) fn new_diseased() -> Self {
        Self {
            is_diseased: true,
            aggro_position: Position::default(),
            has_aggro_position: false,
        }
    }
}

pub(crate) struct EyeStalkAi {
    time_since_spawn_ms: u32,
    have_submerged: bool,
    have_cast_submerge: bool,
}

impl EyeStalkAi {
    pub(super) fn new() -> Self {
        Self {
            time_since_spawn_ms: 0,
            have_submerged: false,
            have_cast_submerge: false,
        }
    }
}

pub(crate) struct MaexxnaAi {
    web_wrap_timer_ms: u32,
    web_spray_timer_ms: u32,
    poison_shock_timer_ms: u32,
    necrotic_poison_timer_ms: u32,
    summon_spiderling_timer_ms: u32,
    enraged: bool,
    wraps: Vec<(u32, ObjectGuid)>,
    wraps2: Vec<(u32, ObjectGuid)>,
}

impl MaexxnaAi {
    pub(super) fn new() -> Self {
        Self {
            web_wrap_timer_ms: 0,
            web_spray_timer_ms: 0,
            poison_shock_timer_ms: 0,
            necrotic_poison_timer_ms: 0,
            summon_spiderling_timer_ms: 0,
            enraged: false,
            wraps: Vec::new(),
            wraps2: Vec::new(),
        }
    }
}

pub(crate) struct WebwrapAi {
    victim_guid: ObjectGuid,
    has_victim: bool,
}

impl WebwrapAi {
    pub(super) fn new() -> Self {
        Self {
            victim_guid: ObjectGuid::EMPTY,
            has_victim: false,
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
pub(crate) struct NothAi {
    phase_counter: u8,
    kill_say_cooldown_ms: u32,
    blink_timer_ms: u32,
    curse_timer_ms: u32,
    tp_balc_timer_ms: u32,
    tp_ground_timer_ms: u32,
    tp_ground_pending: bool,
    remove_vulnerability_timer_ms: u32,
    remove_vulnerability_pending: bool,
    balc_adds_timer_ms: u32,
    balc_adds_pending: bool,
    balc_adds_extra_timer_ms: u32,
    balc_adds_extra_pending: bool,
    warriors_timer_ms: u32,
    is_on_balc: bool,
}

impl NothAi {
    pub(super) fn new() -> Self {
        Self {
            phase_counter: 0,
            kill_say_cooldown_ms: 0,
            blink_timer_ms: 0,
            curse_timer_ms: 0,
            tp_balc_timer_ms: 0,
            tp_ground_timer_ms: 0,
            tp_ground_pending: false,
            remove_vulnerability_timer_ms: 0,
            remove_vulnerability_pending: false,
            balc_adds_timer_ms: 0,
            balc_adds_pending: false,
            balc_adds_extra_timer_ms: 0,
            balc_adds_extra_pending: false,
            warriors_timer_ms: 0,
            is_on_balc: false,
        }
    }
}

pub(crate) struct PatchwerkAi {
    berserk_timer_ms: u32,
    hateful_strike_timer_ms: u32,
    slimebolt_timer_ms: u32,
    enraged: bool,
    previous_target: ObjectGuid,
}

impl PatchwerkAi {
    pub(super) fn new() -> Self {
        Self {
            berserk_timer_ms: 0,
            hateful_strike_timer_ms: 0,
            slimebolt_timer_ms: 0,
            enraged: false,
            previous_target: ObjectGuid::EMPTY,
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
pub(crate) struct RazuviousAi {
    unbalancing_strike_timer_ms: u32,
    disrupting_shout_timer_ms: u32,
    command_timer_ms: u32,
    summoned_adds: Vec<ObjectGuid>,
    rp_buddy: ObjectGuid,
    rp_turn_to_trainee_pending: bool,
    rp_turn_to_trainee_timer_ms: u32,
    rp_emote_shout_pending: bool,
    rp_emote_shout_timer_ms: u32,
    rp_add_turn_pending: bool,
    rp_add_turn_timer_ms: u32,
    rp_add_talk_pending: bool,
    rp_add_talk_timer_ms: u32,
    rp_add_salute_pending: bool,
    rp_add_salute_timer_ms: u32,
    rp_add_turn_back_pending: bool,
    rp_add_turn_back_timer_ms: u32,
    rp_add_attack_pending: bool,
    rp_add_attack_timer_ms: u32,
}

impl RazuviousAi {
    pub(super) fn new() -> Self {
        Self {
            unbalancing_strike_timer_ms: 0,
            disrupting_shout_timer_ms: 0,
            command_timer_ms: 0,
            summoned_adds: Vec::new(),
            rp_buddy: ObjectGuid::EMPTY,
            rp_turn_to_trainee_pending: false,
            rp_turn_to_trainee_timer_ms: 0,
            rp_emote_shout_pending: false,
            rp_emote_shout_timer_ms: 0,
            rp_add_turn_pending: false,
            rp_add_turn_timer_ms: 0,
            rp_add_talk_pending: false,
            rp_add_talk_timer_ms: 0,
            rp_add_salute_pending: false,
            rp_add_salute_timer_ms: 0,
            rp_add_turn_back_pending: false,
            rp_add_turn_back_timer_ms: 0,
            rp_add_attack_pending: false,
            rp_add_attack_timer_ms: 0,
        }
    }
}

pub(crate) struct DkUnderstudyAi {
    attack_timer_ms: u32,
    run_attack: bool,
}

impl DkUnderstudyAi {
    pub(super) fn new() -> Self {
        Self {
            attack_timer_ms: 0,
            run_attack: false,
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
pub(crate) struct SapphironAi {
    icebolt_count: u32,
    berserk_timer_ms: u32,
    move_to_fly_timer_ms: u32,
    liftoff_timer_ms: u32,
    liftoff_pending: bool,
    land_timer_ms: u32,
    land_pending: bool,
    landed_timer_ms: u32,
    landed_pending: bool,
    icebolt_timer_ms: u32,
    blizzard_timer_ms: u32,
    life_drain_timer_ms: u32,
    tail_sweep_timer_ms: u32,
    cleave_timer_ms: u32,
    frost_breath_dummy_timer_ms: u32,
    frost_breath_dummy_pending: bool,
    frost_breath_cast_timer_ms: u32,
    frost_breath_cast_pending: bool,
    icebolt_targets: Vec<ObjectGuid>,
    wing_buffet_creature: ObjectGuid,
    force_target_update_timer_ms: u32,
    /// Ground-phase chase-reachability accumulator.
    unreachable_timer_ms: u32,
    phase: u8,
}

impl SapphironAi {
    pub(super) fn new() -> Self {
        Self {
            icebolt_count: 0,
            berserk_timer_ms: 0,
            move_to_fly_timer_ms: 0,
            liftoff_timer_ms: 0,
            liftoff_pending: false,
            land_timer_ms: 0,
            land_pending: false,
            landed_timer_ms: 0,
            landed_pending: false,
            icebolt_timer_ms: 0,
            blizzard_timer_ms: 0,
            life_drain_timer_ms: 0,
            tail_sweep_timer_ms: 0,
            cleave_timer_ms: 0,
            frost_breath_dummy_timer_ms: 0,
            frost_breath_dummy_pending: false,
            frost_breath_cast_timer_ms: 0,
            frost_breath_cast_pending: false,
            icebolt_targets: Vec::new(),
            wing_buffet_creature: ObjectGuid::EMPTY,
            force_target_update_timer_ms: 0,
            unreachable_timer_ms: 0,
            phase: 0,
        }
    }
}

pub(crate) struct SapphironBlizzardAi {
    event_timer_ms: u32,
    previous_targets: Vec<ObjectGuid>,
}

impl SapphironBlizzardAi {
    pub(super) fn new() -> Self {
        Self {
            event_timer_ms: 0,
            previous_targets: Vec::new(),
        }
    }
}

// Shared `boss_thaddiusAddsAI` base, inlined per add (
// member order; `m_SorF` folds into `is_stalagg`).
pub(crate) struct StalaggAi {
    fake_death: bool,
    fake_death_timer_ms: u32,
    both_death: bool,
    time_since_pull_ms: u32,
    warstomp_timer_ms: u32,
    powersurge_timer_ms: u32,
    magnetic_pull_timer_ms: u32,
    other_add: ObjectGuid,
}

impl StalaggAi {
    pub(super) fn new() -> Self {
        Self {
            fake_death: false,
            fake_death_timer_ms: 0,
            both_death: false,
            time_since_pull_ms: 0,
            warstomp_timer_ms: 0,
            powersurge_timer_ms: 0,
            magnetic_pull_timer_ms: 0,
            other_add: ObjectGuid::EMPTY,
        }
    }
}

pub(crate) struct FeugenAi {
    fake_death: bool,
    fake_death_timer_ms: u32,
    both_death: bool,
    time_since_pull_ms: u32,
    warstomp_timer_ms: u32,
    static_field_timer_ms: u32,
    other_add: ObjectGuid,
}

impl FeugenAi {
    pub(super) fn new() -> Self {
        Self {
            fake_death: false,
            fake_death_timer_ms: 0,
            both_death: false,
            time_since_pull_ms: 0,
            warstomp_timer_ms: 0,
            static_field_timer_ms: 0,
            other_add: ObjectGuid::EMPTY,
        }
    }
}

pub(crate) struct TeslaCoilAi {
    to_feugen: bool,
    linked_guid: ObjectGuid,
    shock_timer_ms: u32,
    had_link: bool,
}

impl TeslaCoilAi {
    pub(super) fn new() -> Self {
        Self {
            to_feugen: false,
            linked_guid: ObjectGuid::EMPTY,
            shock_timer_ms: 0,
            had_link: false,
        }
    }
}

pub(crate) struct ThaddiusAi {
    ball_lightning_timer_ms: u32,
    phase: u8,
    add_guids: [ObjectGuid; 2],
    coil_guids: [ObjectGuid; 2],
    kill_say_cooldown_ms: u32,
    transition_step: u8,
    transition_timer_ms: u32,
    polarity_shift_timer_ms: u32,
    polarity_change_timer_ms: u32,
    polarity_change_pending: bool,
    chain_lightning_timer_ms: u32,
    thaddius_berserk_timer_ms: u32,
}

impl ThaddiusAi {
    pub(super) fn new() -> Self {
        Self {
            ball_lightning_timer_ms: 0,
            phase: 0,
            add_guids: [ObjectGuid::EMPTY; 2],
            coil_guids: [ObjectGuid::EMPTY; 2],
            kill_say_cooldown_ms: 0,
            transition_step: 0,
            transition_timer_ms: 0,
            polarity_shift_timer_ms: 0,
            polarity_change_timer_ms: 0,
            polarity_change_pending: false,
            chain_lightning_timer_ms: 0,
            thaddius_berserk_timer_ms: 0,
        }
    }
}

pub(crate) struct SpiritOfNaxxramasAi {
    portal: ObjectGuid,
    portal_timer_ms: u32,
    shadowbolt_volley_timer_ms: u32,
}

impl SpiritOfNaxxramasAi {
    pub(super) fn new() -> Self {
        Self {
            portal: ObjectGuid::EMPTY,
            portal_timer_ms: 0,
            shadowbolt_volley_timer_ms: 0,
        }
    }
}

pub(crate) struct NaxxGargoyleAi {
    acid_volley_timer_ms: u32,
}

impl NaxxGargoyleAi {
    pub(super) fn new() -> Self {
        Self {
            acid_volley_timer_ms: 0,
        }
    }
}

pub(crate) struct NaxxPlagueSlimeAi {
    color_change_timer_ms: u32,
    prev_spell: u32,
}

impl NaxxPlagueSlimeAi {
    pub(super) fn new() -> Self {
        Self {
            color_change_timer_ms: 0,
            prev_spell: 0,
        }
    }
}

pub(crate) struct ToxicTunnelAi {
    checktime_ms: u32,
    evade_timer_ms: u32,
}

impl ToxicTunnelAi {
    pub(super) fn new() -> Self {
        Self {
            checktime_ms: 0,
            evade_timer_ms: 0,
        }
    }
}

pub(crate) struct DarkTouchedWarriorAi {
    has_fled: bool,
}

impl DarkTouchedWarriorAi {
    pub(super) fn new() -> Self {
        Self { has_fled: false }
    }
}

impl Map {
    // ---- State accessors (skip: stateless GothikTrigger) ----
    fn anubrekhan_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AnubrekhanAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Anubrekhan(s)) => Some(s),
            _ => None,
        })
    }

    fn cryptguard_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CryptguardAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Cryptguard(s)) => Some(s),
            _ => None,
        })
    }

    fn faerlina_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FaerlinaAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Faerlina(s)) => Some(s),
            _ => None,
        })
    }

    fn blaumeux_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BlaumeuxAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Blaumeux(s)) => Some(s),
            _ => None,
        })
    }

    fn mograine_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MograineAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Mograine(s)) => Some(s),
            _ => None,
        })
    }

    fn korthazz_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KorthazzAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Korthazz(s)) => Some(s),
            _ => None,
        })
    }

    fn zeliek_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ZeliekAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Zeliek(s)) => Some(s),
            _ => None,
        })
    }

    fn gluth_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GluthAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Gluth(s)) => Some(s),
            _ => None,
        })
    }

    fn zombie_chow_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ZombieChowAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ZombieChow(s)) => Some(s),
            _ => None,
        })
    }

    fn gothik_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GothikAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Gothik(s)) => Some(s),
            _ => None,
        })
    }

    fn grobbulus_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GrobbulusAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Grobbulus(s)) => Some(s),
            _ => None,
        })
    }

    fn heigan_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HeiganAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Heigan(s)) => Some(s),
            _ => None,
        })
    }

    fn kelthuzad_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KelthuzadAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Kelthuzad(s)) => Some(s),
            _ => None,
        })
    }

    fn kt_abom_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KtAbomAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::KtAbom(s)) => Some(s),
            _ => None,
        })
    }

    fn kt_soldier_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KtSoldierAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::KtSoldier(s)) => Some(s),
            _ => None,
        })
    }

    fn kt_soulweaver_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KtSoulweaverAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::KtSoulweaver(s)) => Some(s),
            _ => None,
        })
    }

    fn kt_guardian_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KtGuardianAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::KtGuardian(s)) => Some(s),
            _ => None,
        })
    }

    fn kt_shadow_fissure_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KtShadowFissureAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::KtShadowFissure(s)) => Some(s),
            _ => None,
        })
    }

    fn loatheb_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut LoathebAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Loatheb(s)) => Some(s),
            _ => None,
        })
    }

    fn rotting_maggot_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RottingMaggotAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::RottingMaggot(s)) => Some(s),
            _ => None,
        })
    }

    fn diseased_maggot_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RottingMaggotAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DiseasedMaggot(s)) => Some(s),
            _ => None,
        })
    }

    fn eye_stalk_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EyeStalkAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::EyeStalk(s)) => Some(s),
            _ => None,
        })
    }

    fn maexxna_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MaexxnaAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Maexxna(s)) => Some(s),
            _ => None,
        })
    }

    fn webwrap_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut WebwrapAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Webwrap(s)) => Some(s),
            _ => None,
        })
    }

    fn noth_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut NothAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Noth(s)) => Some(s),
            _ => None,
        })
    }

    fn patchwerk_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PatchwerkAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Patchwerk(s)) => Some(s),
            _ => None,
        })
    }

    fn razuvious_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RazuviousAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Razuvious(s)) => Some(s),
            _ => None,
        })
    }

    fn dk_understudy_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DkUnderstudyAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DkUnderstudy(s)) => Some(s),
            _ => None,
        })
    }

    fn sapphiron_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SapphironAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Sapphiron(s)) => Some(s),
            _ => None,
        })
    }

    fn sapphiron_blizzard_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut SapphironBlizzardAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SapphironBlizzard(s)) => Some(s),
            _ => None,
        })
    }

    fn stalagg_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut StalaggAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Stalagg(s)) => Some(s),
            _ => None,
        })
    }

    fn feugen_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FeugenAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Feugen(s)) => Some(s),
            _ => None,
        })
    }

    fn tesla_coil_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TeslaCoilAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TeslaCoil(s)) => Some(s),
            _ => None,
        })
    }

    fn thaddius_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ThaddiusAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Thaddius(s)) => Some(s),
            _ => None,
        })
    }

    fn spirit_of_naxxramas_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut SpiritOfNaxxramasAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SpiritOfNaxxramas(s)) => Some(s),
            _ => None,
        })
    }

    fn naxx_gargoyle_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut NaxxGargoyleAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::NaxxGargoyle(s)) => Some(s),
            _ => None,
        })
    }

    fn naxx_plague_slime_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut NaxxPlagueSlimeAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::NaxxPlagueSlime(s)) => Some(s),
            _ => None,
        })
    }

    fn toxic_tunnel_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ToxicTunnelAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ToxicTunnel(s)) => Some(s),
            _ => None,
        })
    }

    fn dark_touched_warrior_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut DarkTouchedWarriorAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DarkTouchedWarrior(s)) => Some(s),
            _ => None,
        })
    }

    // ---- boss_anubrekhan (`boss_anubrekhanAI`) ----
    pub(super) fn anubrekhan_reset(&mut self, guid: ObjectGuid) {
        let impale = self.rng.urand(12_000, 18_000);
        let locust = self.rng.urand(80_000, 120_000);
        let corpse = self.rng.urand(20_000, 80_000);
        if let Some(s) = self.anubrekhan_state_mut(guid) {
            s.impale_timer_ms = impale;
            s.locust_swarm_timer_ms = locust;
            s.corpse_explosion_timer_ms = corpse;
            s.first_blood = false;
            s.restore_target_timer_ms = 0;
        }
        // Cull corpse scarabs past the 31-cap.
        let me = self.unit_position(guid).unwrap_or_default();
        let mut scarabs: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != ANUB_NPC_CORPSE_SCARAB {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 300.0 * 300.0 {
                    scarabs.push(*g);
                }
            }
        }
        if scarabs.len() > 31 {
            let extra = scarabs.len() - 31;
            for g in scarabs.into_iter().take(extra) {
                self.despawn_creature_now(g, 0);
            }
        }
        // Ctor-spawned initial guards: respawn when the list is
        // empty and the encounter is not DONE.
        let done = self.instance_get_data(NAX_TYPE_ANUB_REKHAN) == Some(DONE);
        let empty = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Anubrekhan(s)) => Some(s.summoned_crypt_guards.is_empty()),
                _ => None,
            })
            .unwrap_or(false);
        if !done && empty {
            let mut spawned = Vec::new();
            for row in ANUB_CG_POS.iter().take(2) {
                let pos = Position::new(row[0], row[1], row[2], row[3]);
                if let Some(cg) = self.summon_creature(
                    ANUB_NPC_CRYPT_GUARD,
                    pos,
                    guid,
                    ANUB_TEMPSUMMON_MANUAL_DESPAWN,
                    0,
                ) {
                    spawned.push(cg);
                }
            }
            if let Some(s) = self.anubrekhan_state_mut(guid) {
                s.summoned_crypt_guards.extend(spawned);
            }
        }
    }

    pub(super) fn anubrekhan_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_ANUB_REKHAN, IN_PROGRESS);
        self.set_in_combat_with_zone(guid);
        // Pull the two crypt guards onto the puller.
        let guards = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Anubrekhan(s)) => Some(s.summoned_crypt_guards.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for g in guards {
            if self.creatures.contains_key(&g) {
                self.attack_start(g, who);
                self.set_in_combat_with_zone(g);
            }
        }
        let say = match self.rng.urand(0, 2) {
            0 => ANUB_SAY_AGGRO1,
            1 => ANUB_SAY_AGGRO2,
            _ => ANUB_SAY_AGGRO3,
        };
        self.do_script_text(say, guid, None, -1);
    }

    pub(super) fn anubrekhan_just_died(&mut self, _guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_ANUB_REKHAN, DONE);
    }

    pub(super) fn anubrekhan_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        // `TYPEID_PLAYER` gate.
        if !self.players.contains_key(&victim) {
            return;
        }
        let (first_blood, roll) = (
            self.ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Anubrekhan(s)) => Some(s.first_blood),
                    _ => None,
                })
                .unwrap_or(true),
            self.rng.urand(0, 4),
        );
        if !first_blood {
            self.do_script_text(ANUB_SAY_SLAY, guid, None, -1);
            if let Some(s) = self.anubrekhan_state_mut(guid) {
                s.first_blood = true;
            }
            return;
        }
        if roll != 0 {
            // Recorded deviation (S19d, `boss_anubrekhan.cpp:283-286`): the
            // oracle only plays `SAY_SLAY` on first blood, so repeat player
            // kills have no oracle text source (`SAY_TAUNT1-4` belong to the
            // door-open arm, see the `anub_doorAI::OnUse` remainder above);
            // the supported behavior keeps the first-kill say only.
            let _ = roll;
        }
    }
    pub(super) fn anubrekhan_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        if self.creatures.get(&victim).map(|c| c.info.entry) != Some(ANUB_NPC_CRYPT_GUARD) {
            return;
        }
        if let Some(s) = self.anubrekhan_state_mut(guid) {
            s.dead_crypt_guards.push(victim);
        }
    }

    pub(super) fn anubrekhan_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 55yd custom pull (`boss_anubrekhan.cpp:320`):
        // player, out of combat, 3D range, feign-death
        // exempt, then `attack_start`.
        self.custom_aggro_pull(guid, who, 55.0, false);
    }

    pub(super) fn anubrekhan_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_ANUB_REKHAN, NAX_FAIL);
        // Despawn summoned + dead guards.
        let (summoned, dead) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Anubrekhan(s)) => {
                    Some((s.summoned_crypt_guards.clone(), s.dead_crypt_guards.clone()))
                }
                _ => None,
            })
            .unwrap_or_default();
        for g in summoned.into_iter().chain(dead) {
            if self.creatures.contains_key(&g) {
                self.despawn_creature_now(g, 0);
            }
        }
        if let Some(s) = self.anubrekhan_state_mut(guid) {
            s.summoned_crypt_guards.clear();
            s.dead_crypt_guards.clear();
        }
        // Routed via `creature_script_just_reached_home`; initial-guard
        // respawn lives in `anubrekhan_reset`.
    }

    fn anubrekhan_explode_one_dead_crypt_guard(&mut self, guid: ObjectGuid) -> bool {
        let idx = {
            let len = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Anubrekhan(s)) => Some(s.dead_crypt_guards.len()),
                    _ => None,
                })
                .unwrap_or(0);
            if len == 0 {
                return false;
            }
            usize::try_from(
                self.rng
                    .urand(0, u32::try_from(len).unwrap_or(1).saturating_sub(1)),
            )
            .unwrap_or(0)
        };
        let dead = match self.anubrekhan_state_mut(guid) {
            Some(s) if idx < s.dead_crypt_guards.len() => s.dead_crypt_guards.remove(idx),
            _ => return false,
        };
        let Some(pos) = self.unit_position(dead) else {
            return false;
        };
        if !self.creatures.contains_key(&dead) {
            return false;
        }
        // Visual only (`SendSpellGo` + manual summons).
        self.send_spell_go_simple(dead, ANUB_SPELL_SELF_SPAWN_10, dead);
        for _ in 0..10 {
            if let Some(cs) = self.summon_creature(
                ANUB_NPC_CORPSE_SCARAB,
                Position::new(pos.x, pos.y, pos.z, 0.0),
                guid,
                ANUB_TEMPSUMMON_CORPSE_DESPAWN,
                0,
            ) {
                self.set_in_combat_with_zone(cs);
                // Random-target stick (`boss_anubrekhan.cpp:355`):
                // `AttackStart` + 5000 threat on the pick.
                if let Some(target) = self.select_attacking_target(cs, 0, 0, 0x100) {
                    self.attack_start(cs, target);
                    self.add_threat(cs, target, 5000.0);
                }
            }
        }
        self.despawn_creature_now(dead, 0);
        true
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn anubrekhan_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // 130 yd home leash via the home-range model (replaces the
        // `should_leash_evade` approximation).
        if !self.naxx_handle_evade_out_of_home(guid) {
            return;
        }
        // Restore-target 1s window.
        let restore_due = {
            let Some(s) = self.anubrekhan_state_mut(guid) else {
                return;
            };
            if s.restore_target_timer_ms == 0 {
                false
            } else if s.restore_target_timer_ms <= diff_ms {
                s.restore_target_timer_ms = 0;
                true
            } else {
                s.restore_target_timer_ms -= diff_ms;
                false
            }
        };
        if restore_due {
            // `set_in_front` restore onto the victim.
            self.set_facing_to_object(guid, victim);
            // `set_target_guid` restore onto the victim.
            self.bot_set_target(guid, victim);
        }
        // Impale (paused while locust swarm aura / non-melee
        // cast active; `< diff` semantics kept).
        let locust_active = self.unit_has_aura(guid, ANUB_SPELL_LOCUSTSWARM);
        let casting = self.bot_casting_spell(guid).is_some();
        if !locust_active && !casting {
            let due = {
                let Some(s) = self.anubrekhan_state_mut(guid) else {
                    return;
                };
                if s.impale_timer_ms < diff_ms {
                    true
                } else {
                    s.impale_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // Random-target impale (`boss_anubrekhan.cpp:403`):
                // face + retarget onto the pick, then cast.
                if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                    self.set_facing_to_object(guid, target);
                    self.bot_set_target(guid, target);
                    if self.do_cast_spell_if_can(guid, ANUB_SPELL_IMPALE, CastTarget::Unit(target))
                    {
                        let next = self.rng.urand(12_000, 18_000);
                        if let Some(s) = self.anubrekhan_state_mut(guid) {
                            s.impale_timer_ms = next;
                            s.restore_target_timer_ms = 1000;
                        }
                    }
                }
            }
        }
        // Corpse explosion.
        let corpse_due = {
            let Some(s) = self.anubrekhan_state_mut(guid) else {
                return;
            };
            if s.corpse_explosion_timer_ms < diff_ms {
                true
            } else {
                s.corpse_explosion_timer_ms -= diff_ms;
                false
            }
        };
        if corpse_due {
            let next = if self.anubrekhan_explode_one_dead_crypt_guard(guid) {
                self.rng.urand(20_000, 80_000)
            } else {
                self.rng.urand(10_000, 20_000)
            };
            if let Some(s) = self.anubrekhan_state_mut(guid) {
                s.corpse_explosion_timer_ms = next;
            }
        }
        // Locust Swarm.
        let swarm_due = {
            let Some(s) = self.anubrekhan_state_mut(guid) else {
                return;
            };
            if s.locust_swarm_timer_ms < diff_ms {
                true
            } else {
                s.locust_swarm_timer_ms -= diff_ms;
                false
            }
        };
        if swarm_due {
            if let Some(s) = self.anubrekhan_state_mut(guid) {
                s.restore_target_timer_ms = 0;
            }
            if self.do_cast_spell_if_can(guid, ANUB_SPELL_LOCUSTSWARM, CastTarget::SelfCast) {
                let next = self.rng.urand(90_000, 110_000);
                if let Some(s) = self.anubrekhan_state_mut(guid) {
                    s.locust_swarm_timer_ms = next;
                }
                let row = ANUB_CG_POS[2];
                if let Some(cg) = self.summon_creature(
                    ANUB_NPC_CRYPT_GUARD,
                    Position::new(row[0], row[1], row[2], row[3]),
                    guid,
                    ANUB_TEMPSUMMON_MANUAL_DESPAWN,
                    0,
                ) {
                    if let Some(s) = self.anubrekhan_state_mut(guid) {
                        s.summoned_crypt_guards.push(cg);
                    }
                    self.set_in_combat_with_zone(cg);
                    // Random-target stick on the guard itself
                    // (`boss_anubrekhan.cpp:446`).
                    if let Some(target) = self.select_attacking_target(cg, 0, 0, 0x100) {
                        self.attack_start(cg, target);
                    }
                }
            }
        }
    }

    // ---- mob_cryptguards (`mob_cryptguardsAI`) ----
    pub(super) fn cryptguard_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.cryptguard_state_mut(guid) {
            s.is_enraged = false;
            s.web_timer_ms = ANUB_CRYPTGUARD_WEB_CD;
            s.acid_spit_timer_ms = ANUB_CRYPTGUARD_ACID_CD;
            s.cleave_timer_ms = ANUB_CRYPTGUARD_CLEAVE_CD;
        }
    }

    pub(super) fn cryptguard_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Pull Anub'Rekhan too.
        if let Some(anub) = self.find_creature_by_entry(NAX_NPC_ANUB_REKHAN) {
            self.attack_start(anub, who);
        }
        let _ = guid;
    }

    pub(super) fn cryptguard_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Enrage at 50%.
        let enraged = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Cryptguard(s)) => Some(s.is_enraged),
                _ => None,
            })
            .unwrap_or(true);
        if !enraged
            && self.creature_health_percent(guid) <= 50.0
            && self.do_cast_spell_if_can(guid, ANUB_SPELL_CRYPTGUARD_ENRAGE, CastTarget::SelfCast)
        {
            self.do_script_text(ANUB_EMOTE_GENERIC_ENRAGE, guid, None, -1);
            if let Some(s) = self.cryptguard_state_mut(guid) {
                s.is_enraged = true;
            }
        }
        // Web (also `DoResetThreat` on success).
        let web_due = {
            let Some(s) = self.cryptguard_state_mut(guid) else {
                return;
            };
            if s.web_timer_ms < diff_ms {
                true
            } else {
                s.web_timer_ms -= diff_ms;
                false
            }
        };
        if web_due
            && self.do_cast_spell_if_can(guid, ANUB_SPELL_CRYPTGUARD_WEB, CastTarget::SelfCast)
        {
            self.do_reset_threat(guid);
            if let Some(s) = self.cryptguard_state_mut(guid) {
                s.web_timer_ms = ANUB_CRYPTGUARD_WEB_CD;
            }
        }
        // Cleave.
        let cleave_due = {
            let Some(s) = self.cryptguard_state_mut(guid) else {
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
            && self.do_cast_spell_if_can(
                guid,
                ANUB_SPELL_CRYPTGUARD_CLEAVE,
                CastTarget::Unit(victim),
            )
        {
            if let Some(s) = self.cryptguard_state_mut(guid) {
                s.cleave_timer_ms = ANUB_CRYPTGUARD_CLEAVE_CD;
            }
        }
        // Acid spit.
        let acid_due = {
            let Some(s) = self.cryptguard_state_mut(guid) else {
                return;
            };
            if s.acid_spit_timer_ms < diff_ms {
                true
            } else {
                s.acid_spit_timer_ms -= diff_ms;
                false
            }
        };
        if acid_due
            && self.do_cast_spell_if_can(guid, ANUB_SPELL_CRYPTGUARD_ACID, CastTarget::Unit(victim))
        {
            if let Some(s) = self.cryptguard_state_mut(guid) {
                s.acid_spit_timer_ms = ANUB_CRYPTGUARD_ACID_CD;
            }
        }
    }

    // ---- boss_faerlina (`boss_faerlinaAI`) ----
    pub(super) fn faerlina_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.faerlina_state_mut(guid) {
            s.poison_bolt_volley_timer_ms = FAER_INITIAL_POISONBOLT_VOLLEY_CD;
            s.rain_of_fire_timer_ms = FAER_RAINOFFIRE_INITIAL_CD;
            s.enrage_timer_ms = 60_000;
        }
    }

    pub(super) fn faerlina_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(FAER_SAY_PULL, guid, None, -1);
        self.instance_set_data(NAX_TYPE_FAERLINA, IN_PROGRESS);
    }

    pub(super) fn faerlina_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_FAERLINA, NAX_FAIL);
        let _ = guid;
    }

    pub(super) fn faerlina_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if !self.players.contains_key(&victim) {
            return;
        }
        let say = if self.rng.urand(0, 1) == 0 {
            FAER_SAY_SLAY1
        } else {
            FAER_SAY_SLAY2
        };
        self.do_script_text(say, guid, None, -1);
    }

    pub(super) fn faerlina_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(FAER_SAY_DEATH, guid, None, -1);
        self.instance_set_data(NAX_TYPE_FAERLINA, DONE);
    }

    pub(super) fn faerlina_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        // Widow's embrace: delay enrage, strip enrage aura.
        if spell_id != FAER_SPELL_WIDOWS_EMBRACE {
            return;
        }
        if let Some(s) = self.faerlina_state_mut(guid) {
            s.enrage_timer_ms = s.enrage_timer_ms.max(30_000);
        }
        self.remove_auras_due_to_spell(guid, FAER_SPELL_ENRAGE);
    }

    pub(super) fn faerlina_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Z > 266 evade: the helper evades internally and returns `false`.
        if !self.naxx_handle_evade_out_of_home(guid) {
            return;
        }
        // Poison Bolt Volley.
        let volley_due = {
            let Some(s) = self.faerlina_state_mut(guid) else {
                return;
            };
            if s.poison_bolt_volley_timer_ms < diff_ms {
                true
            } else {
                s.poison_bolt_volley_timer_ms -= diff_ms;
                false
            }
        };
        if volley_due {
            if self.unit_has_aura(guid, FAER_SPELL_WIDOWS_EMBRACE) {
                if let Some(s) = self.faerlina_state_mut(guid) {
                    s.poison_bolt_volley_timer_ms = 2500;
                }
            } else if self.do_cast_spell_if_can(
                guid,
                FAER_SPELL_POSIONBOLT_VOLLEY,
                CastTarget::Unit(victim),
            ) {
                let next = self.rng.urand(10_000, 12_000);
                if let Some(s) = self.faerlina_state_mut(guid) {
                    s.poison_bolt_volley_timer_ms = next;
                }
            }
        }
        // Rain of Fire on a random target.
        let rain_due = {
            let Some(s) = self.faerlina_state_mut(guid) else {
                return;
            };
            if s.rain_of_fire_timer_ms < diff_ms {
                true
            } else {
                s.rain_of_fire_timer_ms -= diff_ms;
                false
            }
        };
        if rain_due {
            // Random-target rain (`boss_faerlina.cpp:176`):
            // the timer only resets on a landed cast.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100)
                && self.do_cast_spell_if_can(guid, FAER_SPELL_RAINOFFIRE, CastTarget::Unit(target))
            {
                let next = self.rng.urand(8000, 12_000);
                if let Some(s) = self.faerlina_state_mut(guid) {
                    s.rain_of_fire_timer_ms = next;
                }
            }
        }
        // Enrage.
        let enrage_due = {
            let Some(s) = self.faerlina_state_mut(guid) else {
                return;
            };
            if s.enrage_timer_ms < diff_ms {
                true
            } else {
                s.enrage_timer_ms -= diff_ms;
                false
            }
        };
        if enrage_due
            && !self.unit_has_aura(guid, FAER_SPELL_WIDOWS_EMBRACE)
            && self.do_cast_spell_if_can(guid, FAER_SPELL_ENRAGE, CastTarget::SelfCast)
        {
            if let Some(s) = self.faerlina_state_mut(guid) {
                s.enrage_timer_ms = 60_000;
            }
            let say = match self.rng.urand(0, 2) {
                0 => FAER_SAY_ENRAGE1,
                1 => FAER_SAY_ENRAGE2,
                _ => FAER_SAY_ENRAGE3,
            };
            self.do_script_text(say, guid, None, -1);
        }
    }

    // ---- Four Horsemen shared base ----
    // `boss_four_horsemen_shared` fields live in each horseman
    // struct; the spirit latch (`m_bIsSpirit`) folds into
    // `is_spirit` (dormant: spirits summon scriptless in the oracle;
    // recorded deviation, S19d). `Reset`'s spirit branch re-reads the boss's
    // mark timer via the matching cross-AI accessor.
    fn hm4_shared_aggro_pull(&mut self, guid: ObjectGuid, who: ObjectGuid, entry: u32) {
        // Pull the other three horsemen.
        for npc in [
            NAX_NPC_THANE,
            NAX_NPC_MOGRAINE,
            NAX_NPC_ZELIEK,
            NAX_NPC_BLAUMEUX,
        ] {
            if npc == entry {
                continue;
            }
            if let Some(other) = self.find_creature_by_entry(npc) {
                self.attack_start(other, who);
            }
        }
        self.instance_set_data(NAX_TYPE_FOUR_HORSEMEN, IN_PROGRESS);
        let _ = guid;
    }

    fn hm4_shared_just_died(&mut self, guid: ObjectGuid, ghost_id: u32) {
        // `CastSpell(m_creature, ghost, true)` trigger-summon.
        if ghost_id != 0 {
            self.do_cast_spell_if_can(guid, ghost_id, CastTarget::SelfCast);
        }
        self.instance_set_data(NAX_TYPE_FOUR_HORSEMEN, NAX_SPECIAL);
    }

    #[allow(dead_code)] // dispatched (S19d)
    fn hm4_shared_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_FOUR_HORSEMEN, NAX_FAIL);
        let _ = guid;
    }

    // Shield-wall + mark core . `mark_id` selects
    // the horseman's mark spell.
    #[allow(clippy::too_many_arguments)]
    fn hm4_shared_update(
        &mut self,
        guid: ObjectGuid,
        diff_ms: u32,
        mark_id: u32,
        mark_timer_ms: &mut u32,
        shield_wall_1: &mut bool,
        shield_wall_2: &mut bool,
        shield_wall_timer_ms: &mut u32,
    ) {
        // Recorded deviation (S19d, `boss_four_horsemen.cpp:133`): the
        // `GetMapId != MAP_NAXXRAMAS` early return is unmodeled (this lane
        // only serves Naxxramas); the supported behavior keeps the
        // script-type gate below.
        if !self.ai.get(&guid).is_some_and(|ai| {
            matches!(
                &ai.script,
                Some(
                    CreatureScriptAi::Blaumeux(_)
                        | CreatureScriptAi::Mograine(_)
                        | CreatureScriptAi::Korthazz(_)
                        | CreatureScriptAi::Zeliek(_)
                )
            )
        }) {
            return;
        }
        // Summon-player leash on the victim.
        // Recorded deviation (S19d, `boss_four_horsemen.cpp:338`): the flat
        // 100yd check approximates the `VISIBILITY_DISTANCE_NORMAL` leash;
        // the exact visibility constant has no lane seam, so this is an
        // approximation, not an equivalence.
        if let (Some(me), Some(v)) = (
            self.unit_position(guid),
            self.unit_victim(guid).and_then(|v| self.unit_position(v)),
        ) {
            let dx = me.x - v.x;
            let dy = me.y - v.y;
            if dx * dx + dy * dy > 100.0 * 100.0 {
                if let Some(victim) = self.unit_victim(guid) {
                    self.do_cast_spell_if_can(
                        victim,
                        HM4_SPELL_SUMMON_PLAYER,
                        CastTarget::SelfCast,
                    );
                }
            }
        }
        // Shield Wall at 50% / 20%.
        let hp = self.creature_health_percent(guid);
        if *shield_wall_1 && hp < 50.0 {
            if self.do_cast_spell_if_can(guid, HM4_SPELL_SHIELDWALL, CastTarget::SelfCast) {
                *shield_wall_1 = false;
                *shield_wall_timer_ms = 0;
            }
        } else if *shield_wall_2
            && hp < 20.0
            && (*shield_wall_timer_ms < 30_000
                || self.do_cast_spell_if_can(guid, HM4_SPELL_SHIELDWALL, CastTarget::SelfCast))
        {
            *shield_wall_2 = false;
        }
        *shield_wall_timer_ms = shield_wall_timer_ms.saturating_add(diff_ms);
        // Mark + 50% threat cut on the whole list.
        if *mark_timer_ms < diff_ms {
            if self.do_cast_spell_if_can(guid, mark_id, CastTarget::SelfCast) {
                *mark_timer_ms = 12_000;
                for t in self.threat_targets_sorted(guid) {
                    self.modify_threat_percent_of(guid, t, -50);
                }
            }
        } else {
            *mark_timer_ms = mark_timer_ms.saturating_sub(diff_ms);
        }
    }

    #[allow(dead_code)] // dispatched (S19d)
    #[allow(clippy::unused_self)]
    fn hm4_shared_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
        mark_id: u32,
    ) {
        // Mark-stack detonation (`SpellHitTarget`,
        // `boss_four_horsemen.cpp:300-325`, S16): stacks 0-1 skip;
        // damage 250 / 1000 / 3000 / 1000*stacks, cast triggered
        // with the damage as base point 0 and attributed to the
        // mark aura (`triggeredByAura`, effect 0 — skips the power
        // take like the oracle).
        if spell_id != mark_id {
            return;
        }
        let stacks = self.unit_aura_stack_count(target, mark_id);
        if stacks <= 1 {
            return;
        }
        let damage: i32 = match stacks {
            2 => 250,
            3 => 1000,
            4 => 3000,
            n => 1000 * i32::try_from(n).unwrap_or(i32::MAX / 1000),
        };
        let _ = self.cast_spell(
            guid,
            HM_SPELL_MARK,
            CastTarget::Unit(target),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                triggered_by_aura_spell: mark_id,
                custom_base_points: [Some(damage), None, None],
                ..Default::default()
            },
        );
    }

    // Large-radius pull helper (`boss_four_horsemen.cpp:130`):
    // 74yd scan, 1s cadence. Takes/stores the caller's
    // `pull_check_ms` by value (borrow-safe); the full gate
    // set fires per player. Visibility detection is
    // unmodeled (every unit reads visible).
    fn hm4_aggro_radius(&mut self, guid: ObjectGuid, pull_check_ms: u32, diff_ms: u32) -> u32 {
        if pull_check_ms >= diff_ms {
            return pull_check_ms.saturating_sub(diff_ms);
        }
        // Large aggro scan (`boss_four_horsemen.cpp:130`):
        // Naxxramas-only (`MAP_NAXXRAMAS`, 533), skipped once
        // the encounter starts or fails; visibility detection
        // is unmodeled (every unit reads visible).
        if self.id() != 533 {
            return 1000;
        }
        if let Some(data) = self.instance_get_data(NAX_TYPE_FOUR_HORSEMEN)
            && data != NAX_NOT_STARTED
            && data != NAX_FAIL
        {
            return 1000;
        }
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for p in players {
            if self.custom_gated_pull(guid, p, Some(74.0)) {
                break;
            }
        }
        1000
    }

    pub(super) fn blaumeux_reset(&mut self, guid: ObjectGuid) {
        let mark = self.find_creature_by_entry(NAX_NPC_BLAUMEUX).and_then(|b| {
            match &self.ai.get(&b)?.script {
                Some(CreatureScriptAi::Blaumeux(s)) => Some(s.mark_timer_ms),
                _ => None,
            }
        });
        if let Some(s) = self.blaumeux_state_mut(guid) {
            s.shield_wall_1 = true;
            s.shield_wall_2 = true;
            s.shield_wall_timer_ms = 0;
            s.mark_timer_ms = 20_000;
            s.kill_say_cooldown_ms = 0;
            s.pull_check_ms = 1000;
            s.ability_timer_ms = 0;
            if s.is_spirit {
                if let Some(m) = mark {
                    s.mark_timer_ms = m;
                }
            } else {
                // Implemented (S19d, `boss_four_horsemen.cpp:252`): despawn
                // the matching spirit.
                let spirit = self.ai.iter().find_map(|(g, ai)| {
                    matches!(&ai.script, Some(CreatureScriptAi::Blaumeux(s)) if s.is_spirit)
                        .then_some(*g)
                });
                if let Some(sp) = spirit {
                    self.despawn_creature_now(sp, 0);
                }
            }
        }
    }

    pub(super) fn blaumeux_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Blaumeux(s)) if s.is_spirit),
        ) {
            return;
        }
        self.hm4_shared_aggro_pull(guid, who, NAX_NPC_BLAUMEUX);
        self.do_script_text(BLAU_SAY_AGGRO, guid, None, -1);
        if let Some(s) = self.blaumeux_state_mut(guid) {
            s.ability_timer_ms = 12_000;
        }
    }

    pub(super) fn blaumeux_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let ready = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Blaumeux(s)) => {
                    Some(!s.is_spirit && s.kill_say_cooldown_ms == 0)
                }
                _ => None,
            })
            .unwrap_or(false);
        if ready {
            self.do_script_text(BLAU_SAY_SLAY, guid, None, -1);
            if let Some(s) = self.blaumeux_state_mut(guid) {
                s.kill_say_cooldown_ms = 5000;
            }
        }
    }

    pub(super) fn blaumeux_just_died(&mut self, guid: ObjectGuid) {
        if self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Blaumeux(s)) if s.is_spirit),
        ) {
            return;
        }
        self.hm4_shared_just_died(guid, BLAU_SPELL_SPIRIT_OF_BLAUMEUX);
        self.do_script_text(BLAU_SAY_DEATH, guid, None, -1);
    }

    pub(super) fn blaumeux_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        self.hm4_shared_spell_hit_target(guid, target, spell_id, BLAU_SPELL_MARK_OF_BLAUMEUX);
    }

    pub(super) fn blaumeux_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 75yd custom pull shared by all horsemen
        // (`boss_four_horsemen.cpp:183`): Naxxramas-only with
        // the initiate/targetable/hostile/accessible/LOS gates
        // and the dungeon threat-add arm.
        if self.id() != 533 {
            return;
        }
        self.custom_gated_pull(guid, who, Some(75.0));
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn blaumeux_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let is_spirit = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Blaumeux(s)) => Some(s.is_spirit),
                _ => None,
            })
            .unwrap_or(false);
        // 74yd pull scan + kill-say decay (runs both every
        // update).
        let pull = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Blaumeux(s)) => {
                    Some((s.pull_check_ms, s.kill_say_cooldown_ms))
                }
                _ => None,
            })
            .unwrap_or((1000, 0));
        let next_pull = self.hm4_aggro_radius(guid, pull.0, diff_ms);
        if let Some(s) = self.blaumeux_state_mut(guid) {
            s.pull_check_ms = next_pull;
            s.kill_say_cooldown_ms = pull.1.saturating_sub(diff_ms);
        }
        if !is_spirit {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
            if self.should_leash_evade(guid) {
                return;
            }
        }
        let (mut mark, mut sw1, mut sw2, mut swt) = (0, false, false, 0);
        if let Some(s) = self.blaumeux_state_mut(guid) {
            mark = s.mark_timer_ms;
            sw1 = s.shield_wall_1;
            sw2 = s.shield_wall_2;
            swt = s.shield_wall_timer_ms;
        }
        self.hm4_shared_update(
            guid,
            diff_ms,
            BLAU_SPELL_MARK_OF_BLAUMEUX,
            &mut mark,
            &mut sw1,
            &mut sw2,
            &mut swt,
        );
        if let Some(s) = self.blaumeux_state_mut(guid) {
            s.mark_timer_ms = mark;
            s.shield_wall_1 = sw1;
            s.shield_wall_2 = sw2;
            s.shield_wall_timer_ms = swt;
        }
        // Void zone (EVENT_BOSS_ABILITY, 12s).
        let ability_due = {
            let Some(s) = self.blaumeux_state_mut(guid) else {
                return;
            };
            if is_spirit {
                false
            } else if s.ability_timer_ms < diff_ms {
                true
            } else {
                s.ability_timer_ms = s.ability_timer_ms.saturating_sub(diff_ms);
                false
            }
        };
        if ability_due {
            // Targets `SelectAttackingTarget(RANDOM, 0,
            // SPELL_VOIDZONE, SELECT_FLAG_IN_LOS |
            // SELECT_FLAG_PLAYER)`, floors the height (min
            // 241.35), and summons `NPC_VOID_ZONE`.
            if let Some(target) = self.select_attacking_target_for_spell(
                guid,
                0,
                0,
                Some(BLAU_SPELL_VOIDZONE),
                0x001 | 0x002,
            ) {
                let pos = self.unit_position(target).unwrap_or_default();
                let height = (self.ground_z(pos.x, pos.y, pos.z) + 0.2).max(241.35);
                if let Some(voidzone) = self.summon_creature(
                    NAX_NPC_VOID_ZONE,
                    Position::new(pos.x, pos.y, height, 0.0),
                    guid,
                    NAX_TEMPSUMMON_TIMED_DESPAWN,
                    90_000,
                ) {
                    // Wander distance 0.1 + 0.1 run/walk speed +
                    // `MoveRandom`.
                    if let Some(c) = self.creatures.get_mut(&voidzone) {
                        c.wander_distance = 0.1;
                    }
                    self.set_speed_rate(voidzone, mangos_entities::unit::MOVE_RUN, 0.1);
                    self.set_speed_rate(voidzone, mangos_entities::unit::MOVE_WALK, 0.1);
                    self.creature_move_random(voidzone, true, 0.0, 0);
                    self.do_script_text(BLAU_SAY_SPECIAL, guid, None, -1);
                    if let Some(s) = self.blaumeux_state_mut(guid) {
                        s.ability_timer_ms = 12_000;
                    }
                } else if let Some(s) = self.blaumeux_state_mut(guid) {
                    s.ability_timer_ms = 100;
                }
            } else if let Some(s) = self.blaumeux_state_mut(guid) {
                s.ability_timer_ms = 100;
            }
        }
    }

    pub(super) fn mograine_reset(&mut self, guid: ObjectGuid) {
        let mark = self.find_creature_by_entry(NAX_NPC_MOGRAINE).and_then(|b| {
            match &self.ai.get(&b)?.script {
                Some(CreatureScriptAi::Mograine(s)) => Some(s.mark_timer_ms),
                _ => None,
            }
        });
        if let Some(s) = self.mograine_state_mut(guid) {
            s.shield_wall_1 = true;
            s.shield_wall_2 = true;
            s.shield_wall_timer_ms = 0;
            s.mark_timer_ms = 20_000;
            s.kill_say_cooldown_ms = 0;
            s.pull_check_ms = 1000;
            s.special_say_cooldown_ms = 12_000;
            s.aggro_text_pending = false;
            s.aggro_text_timer_ms = 0;
            if s.is_spirit {
                if let Some(m) = mark {
                    s.mark_timer_ms = m;
                }
            }
        }
    }

    pub(super) fn mograine_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Mograine(s)) if s.is_spirit),
        ) {
            return;
        }
        self.hm4_shared_aggro_pull(guid, who, NAX_NPC_MOGRAINE);
        if let Some(s) = self.mograine_state_mut(guid) {
            s.aggro_text_timer_ms = 7000;
            s.aggro_text_pending = true;
        }
        // `CastSpell(m_creature, SPELL_RIGHTEOUS_FIRE, true)`
        // aura on pull.
        self.apply_aura_by_id(guid, MOG_SPELL_RIGHTEOUS_FIRE, guid);
    }

    pub(super) fn mograine_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let ready = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Mograine(s)) => {
                    Some(!s.is_spirit && s.kill_say_cooldown_ms == 0)
                }
                _ => None,
            })
            .unwrap_or(false);
        if ready {
            let say = if self.rng.urand(0, 1) == 0 {
                MOG_SAY_SLAY1
            } else {
                MOG_SAY_SLAY2
            };
            self.do_script_text(say, guid, None, -1);
            if let Some(s) = self.mograine_state_mut(guid) {
                s.kill_say_cooldown_ms = 5000;
            }
        }
    }

    pub(super) fn mograine_just_died(&mut self, guid: ObjectGuid) {
        if self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Mograine(s)) if s.is_spirit),
        ) {
            return;
        }
        self.hm4_shared_just_died(guid, MOG_SPELL_SPIRIT_OF_MOGRAINE);
        self.do_script_text(MOG_SAY_DEATH, guid, None, -1);
    }

    pub(super) fn mograine_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        // Righteous-fire trigger say.
        if spell_id == MOG_SPELL_RIGHTEOUS_FIRE_TRIGGER {
            let ready = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Mograine(s)) => Some(s.special_say_cooldown_ms == 0),
                    _ => None,
                })
                .unwrap_or(false);
            if ready {
                self.do_script_text(MOG_SAY_SPECIAL, guid, None, -1);
                if let Some(s) = self.mograine_state_mut(guid) {
                    s.special_say_cooldown_ms = 12_000;
                }
            }
        }
        self.hm4_shared_spell_hit_target(guid, target, spell_id, MOG_SPELL_MARK_OF_MOGRAINE);
    }

    pub(super) fn mograine_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Shared 75yd horsemen pull (see
        // `blaumeux_move_in_line_of_sight`).
        if self.id() != 533 {
            return;
        }
        self.custom_gated_pull(guid, who, Some(75.0));
    }

    pub(super) fn mograine_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let is_spirit = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Mograine(s)) => Some(s.is_spirit),
                _ => None,
            })
            .unwrap_or(false);
        let pull = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Mograine(s)) => {
                    Some((s.pull_check_ms, s.kill_say_cooldown_ms))
                }
                _ => None,
            })
            .unwrap_or((1000, 0));
        let next_pull = self.hm4_aggro_radius(guid, pull.0, diff_ms);
        if let Some(s) = self.mograine_state_mut(guid) {
            s.pull_check_ms = next_pull;
            s.kill_say_cooldown_ms = pull.1.saturating_sub(diff_ms);
        }
        if !is_spirit {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
            if self.should_leash_evade(guid) {
                return;
            }
        }
        let (mut mark, mut sw1, mut sw2, mut swt) = (0, false, false, 0);
        if let Some(s) = self.mograine_state_mut(guid) {
            mark = s.mark_timer_ms;
            sw1 = s.shield_wall_1;
            sw2 = s.shield_wall_2;
            swt = s.shield_wall_timer_ms;
        }
        self.hm4_shared_update(
            guid,
            diff_ms,
            MOG_SPELL_MARK_OF_MOGRAINE,
            &mut mark,
            &mut sw1,
            &mut sw2,
            &mut swt,
        );
        if let Some(s) = self.mograine_state_mut(guid) {
            s.mark_timer_ms = mark;
            s.shield_wall_1 = sw1;
            s.shield_wall_2 = sw2;
            s.shield_wall_timer_ms = swt;
            s.special_say_cooldown_ms = s.special_say_cooldown_ms.saturating_sub(diff_ms);
        }
        // Aggro text (one-shot, 7s).
        let aggro_due = {
            let Some(s) = self.mograine_state_mut(guid) else {
                return;
            };
            if s.aggro_text_pending && s.aggro_text_timer_ms <= diff_ms {
                s.aggro_text_pending = false;
                true
            } else {
                if s.aggro_text_pending {
                    s.aggro_text_timer_ms -= diff_ms;
                }
                false
            }
        };
        if aggro_due {
            let say = match self.rng.urand(0, 2) {
                0 => MOG_SAY_AGGRO1,
                1 => MOG_SAY_AGGRO2,
                _ => MOG_SAY_AGGRO3,
            };
            self.do_script_text(say, guid, None, -1);
        }
    }

    pub(super) fn korthazz_reset(&mut self, guid: ObjectGuid) {
        let mark = self.find_creature_by_entry(NAX_NPC_THANE).and_then(|b| {
            match &self.ai.get(&b)?.script {
                Some(CreatureScriptAi::Korthazz(s)) => Some(s.mark_timer_ms),
                _ => None,
            }
        });
        if let Some(s) = self.korthazz_state_mut(guid) {
            s.shield_wall_1 = true;
            s.shield_wall_2 = true;
            s.shield_wall_timer_ms = 0;
            s.mark_timer_ms = 20_000;
            s.kill_say_cooldown_ms = 0;
            s.pull_check_ms = 1000;
            s.aggro_text_pending = false;
            s.aggro_text_timer_ms = 0;
            s.ability_timer_ms = 0;
            if s.is_spirit {
                if let Some(m) = mark {
                    s.mark_timer_ms = m;
                }
            }
        }
    }

    pub(super) fn korthazz_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Korthazz(s)) if s.is_spirit),
        ) {
            return;
        }
        self.hm4_shared_aggro_pull(guid, who, NAX_NPC_THANE);
        if let Some(s) = self.korthazz_state_mut(guid) {
            s.aggro_text_timer_ms = 4000;
            s.aggro_text_pending = true;
            s.ability_timer_ms = 30_000;
        }
    }

    pub(super) fn korthazz_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let ready = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Korthazz(s)) => {
                    Some(!s.is_spirit && s.kill_say_cooldown_ms == 0)
                }
                _ => None,
            })
            .unwrap_or(false);
        if ready {
            self.do_script_text(KORT_SAY_SLAY, guid, None, -1);
            if let Some(s) = self.korthazz_state_mut(guid) {
                s.kill_say_cooldown_ms = 5000;
            }
        }
    }

    pub(super) fn korthazz_just_died(&mut self, guid: ObjectGuid) {
        if self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Korthazz(s)) if s.is_spirit),
        ) {
            return;
        }
        self.hm4_shared_just_died(guid, KORT_SPELL_SPIRIT_OF_KORTHAZZ);
        self.do_script_text(KORT_SAY_DEATH, guid, None, -1);
    }

    pub(super) fn korthazz_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        self.hm4_shared_spell_hit_target(guid, target, spell_id, KORT_SPELL_MARK_OF_KORTHAZZ);
    }

    pub(super) fn korthazz_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Shared 75yd horsemen pull (see
        // `blaumeux_move_in_line_of_sight`).
        if self.id() != 533 {
            return;
        }
        self.custom_gated_pull(guid, who, Some(75.0));
    }

    #[allow(clippy::too_many_lines)] //-mandated per-ability legs.
    pub(super) fn korthazz_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let is_spirit = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Korthazz(s)) => Some(s.is_spirit),
                _ => None,
            })
            .unwrap_or(false);
        let pull = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Korthazz(s)) => {
                    Some((s.pull_check_ms, s.kill_say_cooldown_ms))
                }
                _ => None,
            })
            .unwrap_or((1000, 0));
        let next_pull = self.hm4_aggro_radius(guid, pull.0, diff_ms);
        if let Some(s) = self.korthazz_state_mut(guid) {
            s.pull_check_ms = next_pull;
            s.kill_say_cooldown_ms = pull.1.saturating_sub(diff_ms);
        }
        if !is_spirit {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
            if self.should_leash_evade(guid) {
                return;
            }
        }
        let (mut mark, mut sw1, mut sw2, mut swt) = (0, false, false, 0);
        if let Some(s) = self.korthazz_state_mut(guid) {
            mark = s.mark_timer_ms;
            sw1 = s.shield_wall_1;
            sw2 = s.shield_wall_2;
            swt = s.shield_wall_timer_ms;
        }
        self.hm4_shared_update(
            guid,
            diff_ms,
            KORT_SPELL_MARK_OF_KORTHAZZ,
            &mut mark,
            &mut sw1,
            &mut sw2,
            &mut swt,
        );
        if let Some(s) = self.korthazz_state_mut(guid) {
            s.mark_timer_ms = mark;
            s.shield_wall_1 = sw1;
            s.shield_wall_2 = sw2;
            s.shield_wall_timer_ms = swt;
        }
        let aggro_due = {
            let Some(s) = self.korthazz_state_mut(guid) else {
                return;
            };
            if s.aggro_text_pending && s.aggro_text_timer_ms <= diff_ms {
                s.aggro_text_pending = false;
                true
            } else {
                if s.aggro_text_pending {
                    s.aggro_text_timer_ms -= diff_ms;
                }
                false
            }
        };
        if aggro_due {
            self.do_script_text(KORT_SAY_AGGRO, guid, None, -1);
        }
        // Meteor (12-15s repeats).
        let ability_due = {
            let Some(s) = self.korthazz_state_mut(guid) else {
                return;
            };
            if is_spirit {
                false
            } else if s.ability_timer_ms < diff_ms {
                true
            } else {
                s.ability_timer_ms = s.ability_timer_ms.saturating_sub(diff_ms);
                false
            }
        };
        if ability_due {
            // Targets `SelectAttackingTarget(RANDOM, 0,
            // SPELL_METEOR, SELECT_FLAG_IN_LOS |
            // SELECT_FLAG_PLAYER)` and casts at the target
            //.
            if let Some(target) = self.select_attacking_target_for_spell(
                guid,
                0,
                0,
                Some(KORT_SPELL_METEOR),
                0x001 | 0x002,
            ) && self.do_cast_spell_if_can(guid, KORT_SPELL_METEOR, CastTarget::Unit(target))
            {
                self.do_script_text(KORT_SAY_SPECIAL, guid, None, -1);
                let next = self.rng.urand(12_000, 15_000);
                if let Some(s) = self.korthazz_state_mut(guid) {
                    s.ability_timer_ms = next;
                }
            } else if let Some(s) = self.korthazz_state_mut(guid) {
                s.ability_timer_ms = 100;
            }
        }
    }

    pub(super) fn zeliek_reset(&mut self, guid: ObjectGuid) {
        let mark = self.find_creature_by_entry(NAX_NPC_ZELIEK).and_then(|b| {
            match &self.ai.get(&b)?.script {
                Some(CreatureScriptAi::Zeliek(s)) => Some(s.mark_timer_ms),
                _ => None,
            }
        });
        if let Some(s) = self.zeliek_state_mut(guid) {
            s.shield_wall_1 = true;
            s.shield_wall_2 = true;
            s.shield_wall_timer_ms = 0;
            s.mark_timer_ms = 20_000;
            s.kill_say_cooldown_ms = 0;
            s.pull_check_ms = 1000;
            s.aggro_text_pending = false;
            s.aggro_text_timer_ms = 0;
            s.ability_timer_ms = 0;
            if s.is_spirit {
                if let Some(m) = mark {
                    s.mark_timer_ms = m;
                }
            }
        }
    }

    pub(super) fn zeliek_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Zeliek(s)) if s.is_spirit),
        ) {
            return;
        }
        self.hm4_shared_aggro_pull(guid, who, NAX_NPC_ZELIEK);
        if let Some(s) = self.zeliek_state_mut(guid) {
            s.aggro_text_timer_ms = 2000;
            s.aggro_text_pending = true;
            s.ability_timer_ms = 12_000;
        }
    }

    pub(super) fn zeliek_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let ready = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Zeliek(s)) => {
                    Some(!s.is_spirit && s.kill_say_cooldown_ms == 0)
                }
                _ => None,
            })
            .unwrap_or(false);
        if ready {
            self.do_script_text(ZELI_SAY_SLAY, guid, None, -1);
            if let Some(s) = self.zeliek_state_mut(guid) {
                s.kill_say_cooldown_ms = 5000;
            }
        }
    }

    pub(super) fn zeliek_just_died(&mut self, guid: ObjectGuid) {
        if self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Zeliek(s)) if s.is_spirit),
        ) {
            return;
        }
        self.hm4_shared_just_died(guid, ZELI_SPELL_SPIRIT_OF_ZELIEK);
        self.do_script_text(ZELI_SAY_DEATH, guid, None, -1);
    }

    pub(super) fn zeliek_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        self.hm4_shared_spell_hit_target(guid, target, spell_id, ZELI_SPELL_MARK_OF_ZELIEK);
    }

    pub(super) fn zeliek_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Shared 75yd horsemen pull (see
        // `blaumeux_move_in_line_of_sight`).
        if self.id() != 533 {
            return;
        }
        self.custom_gated_pull(guid, who, Some(75.0));
    }

    pub(super) fn zeliek_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let is_spirit = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Zeliek(s)) => Some(s.is_spirit),
                _ => None,
            })
            .unwrap_or(false);
        let pull = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Zeliek(s)) => {
                    Some((s.pull_check_ms, s.kill_say_cooldown_ms))
                }
                _ => None,
            })
            .unwrap_or((1000, 0));
        let next_pull = self.hm4_aggro_radius(guid, pull.0, diff_ms);
        if let Some(s) = self.zeliek_state_mut(guid) {
            s.pull_check_ms = next_pull;
            s.kill_say_cooldown_ms = pull.1.saturating_sub(diff_ms);
        }
        if !is_spirit {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
            if self.should_leash_evade(guid) {
                return;
            }
        }
        let (mut mark, mut sw1, mut sw2, mut swt) = (0, false, false, 0);
        if let Some(s) = self.zeliek_state_mut(guid) {
            mark = s.mark_timer_ms;
            sw1 = s.shield_wall_1;
            sw2 = s.shield_wall_2;
            swt = s.shield_wall_timer_ms;
        }
        self.hm4_shared_update(
            guid,
            diff_ms,
            ZELI_SPELL_MARK_OF_ZELIEK,
            &mut mark,
            &mut sw1,
            &mut sw2,
            &mut swt,
        );
        if let Some(s) = self.zeliek_state_mut(guid) {
            s.mark_timer_ms = mark;
            s.shield_wall_1 = sw1;
            s.shield_wall_2 = sw2;
            s.shield_wall_timer_ms = swt;
        }
        let aggro_due = {
            let Some(s) = self.zeliek_state_mut(guid) else {
                return;
            };
            if s.aggro_text_pending && s.aggro_text_timer_ms <= diff_ms {
                s.aggro_text_pending = false;
                true
            } else {
                if s.aggro_text_pending {
                    s.aggro_text_timer_ms -= diff_ms;
                }
                false
            }
        };
        if aggro_due {
            self.do_script_text(ZELI_SAY_AGGRO, guid, None, -1);
        }
        // Holy Wrath (10-14s repeats).
        let ability_due = {
            let Some(s) = self.zeliek_state_mut(guid) else {
                return;
            };
            if !is_spirit && s.ability_timer_ms < diff_ms {
                true
            } else {
                s.ability_timer_ms = s.ability_timer_ms.saturating_sub(diff_ms);
                false
            }
        };
        if ability_due {
            // Targets `SelectAttackingTarget(RANDOM, 0,
            // SPELL_HOLY_WRATH, SELECT_FLAG_IN_LOS)` and casts
            // at the target.
            if let Some(target) = self.select_attacking_target_for_spell(
                guid,
                0,
                0,
                Some(ZELI_SPELL_HOLY_WRATH),
                0x001,
            ) && self.do_cast_spell_if_can(guid, ZELI_SPELL_HOLY_WRATH, CastTarget::Unit(target))
            {
                let next = self.rng.urand(10_000, 14_000);
                if let Some(s) = self.zeliek_state_mut(guid) {
                    s.ability_timer_ms = next;
                }
                self.do_script_text(ZELI_SAY_SPECIAL, guid, None, -1);
            } else if let Some(s) = self.zeliek_state_mut(guid) {
                s.ability_timer_ms = 100;
            }
        }
    }

    // ---- boss_gluth (`boss_gluthAI`) ----
    pub(super) fn gluth_reset(&mut self, guid: ObjectGuid) {
        // `five_percent` is ctor-computed ;
        // recomputed here since `new` has no health access.
        let max_hp = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        if let Some(s) = self.gluth_state_mut(guid) {
            s.mortal_wound_timer_ms = 0;
            s.decimate_timer_ms = 0;
            s.frenzy_timer_ms = 0;
            s.summon_timer_ms = 0;
            s.berserk_timer_ms = 0;
            s.terrifying_roar_timer_ms = 0;
            s.zombie_search_timer_ms = 0;
            s.evade_check_timer_ms = 0;
            s.five_percent = max_hp / 20; // `uint32(max * 0.05f)`.
        }
        // Despawn all zombies.
        let me = self.unit_position(guid).unwrap_or_default();
        let mut zombies: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != GLUTH_NPC_ZOMBIE_CHOW {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 200.0 * 200.0 {
                    zombies.push(*g);
                }
            }
        }
        for z in zombies {
            self.despawn_creature_now(z, 0);
        }
    }

    pub(super) fn gluth_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_GLUTH, IN_PROGRESS);
        if let Some(s) = self.gluth_state_mut(guid) {
            s.mortal_wound_timer_ms = GLUTH_MORTAL_WOUND_CD;
            s.decimate_timer_ms = GLUTH_DECIMATE_CD;
            s.frenzy_timer_ms = GLUTH_FRENZY_CD;
            s.summon_timer_ms = GLUTH_SUMMON_CD;
            s.berserk_timer_ms = GLUTH_BERSERK_CD;
            s.terrifying_roar_timer_ms = GLUTH_FEAR_CD;
            s.zombie_search_timer_ms = GLUTH_ZOMBIE_SEARCH_CD;
            s.evade_check_timer_ms = 5000;
        }
    }

    pub(super) fn gluth_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_GLUTH, NAX_FAIL);
        let _ = guid;
    }

    pub(super) fn gluth_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_GLUTH, DONE);
        // Despawn all zombies (shared with reset).
        let me = self.unit_position(guid).unwrap_or_default();
        let mut zombies: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != GLUTH_NPC_ZOMBIE_CHOW {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 200.0 * 200.0 {
                    zombies.push(*g);
                }
            }
        }
        for z in zombies {
            self.despawn_creature_now(z, 0);
        }
    }

    pub(super) fn gluth_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 49yd sewer-pipe pull (`boss_gluth.cpp:109`):
        // player, out of combat, 3D range, feign-death
        // exempt, then `attack_start`.
        self.custom_aggro_pull(guid, who, 49.0, false);
    }

    pub(super) fn gluth_spell_hit(&mut self, guid: ObjectGuid, _caster: ObjectGuid, spell_id: u32) {
        // Decimate splash: every living player takes
        // SPELL_DECIMATE_OTHER.
        if spell_id != GLUTH_SPELL_DECIMATE {
            return;
        }
        // Decimate splash (`boss_gluth.cpp:140`): every
        // living player takes the splash spell.
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for p in players {
            if self.unit_is_alive(p) {
                self.do_cast_spell_if_can(p, GLUTH_SPELL_DECIMATE_OTHER, CastTarget::Unit(p));
            }
        }
        let _ = guid;
    }

    fn gluth_search_zombie_chow(&mut self, guid: ObjectGuid) {
        let five = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Gluth(s)) => Some(s.five_percent),
                _ => None,
            })
            .unwrap_or(0);
        let me = self.unit_position(guid).unwrap_or_default();
        let mut chow: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != GLUTH_NPC_ZOMBIE_CHOW {
                continue;
            }
            if !self.unit_is_alive(*g) {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy < 15.0 * 15.0 {
                    chow.push(*g);
                }
            }
        }
        for z in chow {
            // `set_facing_to_object`.
            self.set_facing_to_object(guid, z);
            // `deal_damage`s the zombie dead (kill credit/loot path;
            // Majordomo-ragers precedent).
            let lethal = self.unit_value_u32(z, offsets::UNIT_FIELD_HEALTH);
            self.deal_damage(guid, z, lethal, false);
        }
        if five > 0 {
            let cur = self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_HEALTH),
                cur.saturating_add(five),
            );
        }
    }

    fn gluth_summon_add(&mut self, guid: ObjectGuid) {
        let idx = usize::try_from(self.rng.urand(0, 2)).unwrap_or(0);
        let base = GLUTH_ZOMBIE_SUMMON_LOC[idx];
        let jx = self.rng.frand(-7.0, 7.0);
        let jy = self.rng.frand(-7.0, 7.0);
        if let Some(z) = self.summon_creature(
            GLUTH_NPC_ZOMBIE_CHOW,
            Position::new(base[0] + jx, base[1] + jy, base[2], 0.0),
            guid,
            GLUTH_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
            300_000,
        ) {
            self.set_in_combat_with_zone(z);
            // Random-target stick, selected on Gluth
            // (`boss_gluth.cpp:293`).
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                self.attack_start(z, target);
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    #[allow(clippy::impossible_comparisons)] // Verbatim (dead too)
    pub(super) fn gluth_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Mortal Wound.
        let due = {
            let Some(s) = self.gluth_state_mut(guid) else {
                return;
            };
            if s.mortal_wound_timer_ms < diff_ms {
                true
            } else {
                s.mortal_wound_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, GLUTH_SPELL_MORTALWOUND, CastTarget::Unit(victim)) {
                if let Some(s) = self.gluth_state_mut(guid) {
                    s.mortal_wound_timer_ms = GLUTH_MORTAL_WOUND_CD;
                }
            } else if let Some(s) = self.gluth_state_mut(guid) {
                s.mortal_wound_timer_ms = 100;
            }
        }
        // Decimate (splash handled in `gluth_spell_hit`).
        let due = {
            let Some(s) = self.gluth_state_mut(guid) else {
                return;
            };
            if s.decimate_timer_ms < diff_ms {
                true
            } else {
                s.decimate_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, GLUTH_SPELL_DECIMATE, CastTarget::SelfCast) {
                if let Some(s) = self.gluth_state_mut(guid) {
                    s.decimate_timer_ms = GLUTH_DECIMATE_CD;
                }
            } else if let Some(s) = self.gluth_state_mut(guid) {
                s.decimate_timer_ms = 100;
            }
        }
        // Frenzy.
        let due = {
            let Some(s) = self.gluth_state_mut(guid) else {
                return;
            };
            if s.frenzy_timer_ms < diff_ms {
                true
            } else {
                s.frenzy_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, GLUTH_SPELL_FRENZY, CastTarget::SelfCast) {
                self.do_script_text(GLUTH_EMOTE_FRENZY, guid, None, -1);
                if let Some(s) = self.gluth_state_mut(guid) {
                    s.frenzy_timer_ms = GLUTH_FRENZY_CD;
                }
            } else if let Some(s) = self.gluth_state_mut(guid) {
                s.frenzy_timer_ms = 100;
            }
        }
        // Summon.
        let due = {
            let Some(s) = self.gluth_state_mut(guid) else {
                return;
            };
            if s.summon_timer_ms < diff_ms {
                true
            } else {
                s.summon_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.gluth_summon_add(guid);
            if let Some(s) = self.gluth_state_mut(guid) {
                s.summon_timer_ms = GLUTH_SUMMON_CD;
            }
        }
        // Berserk (repeats at 300s once up).
        let due = {
            let Some(s) = self.gluth_state_mut(guid) else {
                return;
            };
            if s.berserk_timer_ms < diff_ms {
                true
            } else {
                s.berserk_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, GLUTH_SPELL_BERSERK, CastTarget::SelfCast) {
                if let Some(s) = self.gluth_state_mut(guid) {
                    s.berserk_timer_ms = 300_000;
                }
            } else if let Some(s) = self.gluth_state_mut(guid) {
                s.berserk_timer_ms = 100;
            }
        }
        // Terrifying Roar.
        let due = {
            let Some(s) = self.gluth_state_mut(guid) else {
                return;
            };
            if s.terrifying_roar_timer_ms < diff_ms {
                true
            } else {
                s.terrifying_roar_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, GLUTH_SPELL_TERRIFYING_ROAR, CastTarget::SelfCast) {
                if let Some(s) = self.gluth_state_mut(guid) {
                    s.terrifying_roar_timer_ms = GLUTH_FEAR_CD;
                }
            } else if let Some(s) = self.gluth_state_mut(guid) {
                s.terrifying_roar_timer_ms = 100;
            }
        }
        // Zombie search.
        let due = {
            let Some(s) = self.gluth_state_mut(guid) else {
                return;
            };
            if s.zombie_search_timer_ms < diff_ms {
                true
            } else {
                s.zombie_search_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.gluth_search_zombie_chow(guid);
            if let Some(s) = self.gluth_state_mut(guid) {
                s.zombie_search_timer_ms = GLUTH_ZOMBIE_SEARCH_CD;
            }
        }
        // Evade check (; the `curZ < 293 && curZ >
        // 300` arm is literally unsatisfiable — kept).
        let due = {
            let Some(s) = self.gluth_state_mut(guid) else {
                return;
            };
            if s.evade_check_timer_ms < diff_ms {
                true
            } else {
                s.evade_check_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(s) = self.gluth_state_mut(guid) {
                s.evade_check_timer_ms = 5000;
            }
            let z = self.unit_position(guid).map_or(0.0, |p| p.z);
            if z < 293.0 && z > 300.0 {
                self.enter_evade_mode(guid);
            }
            // Home-distance arm (`GetDistance2d(GetHomePosition)`
            // > 150, ; the Z arm above is
            // implemented exactly as written, dead condition included).
            self.evade_if_far_from_home(guid, 150.0);
        }
    }

    // ---- mob_zombieChow (`mob_zombieChow`) ----
    pub(super) fn zombie_chow_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.zombie_chow_state_mut(guid) {
            s.is_hit_by_decimate = false;
        }
        // `CastSpell(m_creature, SPELL_INFECTED_WOUND, true)`
        // upkeep aura.
        self.apply_aura_by_id(guid, GLUTH_SPELL_INFECTED_WOUND, guid);
    }

    pub(super) fn zombie_chow_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != GLUTH_SPELL_DECIMATE {
            return;
        }
        if self.creatures.get(&caster).map(|c| c.info.entry) != Some(NAX_NPC_GLUTH) {
            return;
        }
        if self.zombie_chow_chase_gluth(guid) {
            self.do_cast_spell_if_can(guid, GLUTH_SPELL_DECIMATE_OTHER, CastTarget::SelfCast);
            if let Some(s) = self.zombie_chow_state_mut(guid) {
                s.is_hit_by_decimate = true;
            }
        }
    }

    fn zombie_chow_chase_gluth(&mut self, guid: ObjectGuid) -> bool {
        if let Some(gluth) = self.find_creature_by_entry(NAX_NPC_GLUTH) {
            // `MoveFollow(gluth, ATTACK_DISTANCE, 0)` + clear
            // target.
            self.creature_move_chase(guid, gluth, 0.0, 0.0);
            self.bot_set_target(guid, ObjectGuid::EMPTY);
            true
        } else {
            false
        }
    }

    #[allow(clippy::unused_self)]
    pub(super) fn zombie_chow_attack_start(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Gated while decimated ; engine attack
        // initiation otherwise (gate unmodeled; routed via
        // `creature_script_attack_start`).
        let _ = guid;
    }

    pub(super) fn zombie_chow_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let decimated = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ZombieChow(s)) => Some(s.is_hit_by_decimate),
                _ => None,
            })
            .unwrap_or(false);
        if decimated {
            // Re-chase Gluth if the chase generator dropped.
            if self.motion_type_of(guid) != crate::motion::CHASE_MOTION_TYPE {
                self.zombie_chow_chase_gluth(guid);
            }
            return;
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = diff_ms;
    }

    // ---- boss_gothik (`boss_gothikAI`) ----
    pub(super) fn gothik_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.gothik_state_mut(guid) {
            s.phase = GOTH_PHASE_SPEECH;
            s.speech_count = 0;
            s.speech_timer_ms = 5000;
            s.summon_count = 0;
            s.summon_timer_ms = 4000;
            s.teleport_timer_ms = 15_000;
            s.shadowbolt_timer_ms = 1000;
            s.harvest_soul_timer_ms = 1000;
            s.check_side_timer_ms = 1000;
            s.teleport_cast_delay_ms = 0;
            s.num_tp = 0;
            s.gates_opened = false;
            s.just_teleported = false;
        }
        // Despawn all adds in 1000yd.
        let me = self.unit_position(guid).unwrap_or_default();
        let entries = [
            GOTH_NPC_UNREL_TRAINEE,
            GOTH_NPC_UNREL_DEATH_KNIGHT,
            GOTH_NPC_UNREL_RIDER,
            GOTH_NPC_SPECT_TRAINEE,
            GOTH_NPC_SPECT_DEATH_KNIGTH,
            GOTH_NPC_SPECT_RIDER,
            GOTH_NPC_SPECT_HORSE,
        ];
        let mut adds: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if !entries.contains(&c.info.entry) {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 1000.0 * 1000.0 {
                    adds.push(*g);
                }
            }
        }
        for a in adds {
            self.despawn_creature_now(a, 0);
        }
        // NOTE: `SetCasterChaseDistance(40)` needs a drive consult (the
        // drive always chases to melee) — named remainder, owned by the
        // Naxx (Gothik) lane.
    }

    /// `instance_naxxramas::SetGothTriggers`
    /// (`instance_naxxramas.cpp:1118-1136`): classify every collected
    /// sub-boss trigger against Gothik (high anchor when the trigger
    /// sits no more than 5.0 below Gothik) and the combat gate
    /// (right side when the gate's Y is at/above the trigger's Y).
    /// Missing Gothik leaves the map empty, as in the oracle.
    pub(crate) fn set_goth_triggers(&mut self) {
        let goth_pos = self
            .creatures
            .values()
            .find(|c| c.info.entry == NAX_NPC_GOTHIK)
            .map(|c| c.unit.world.position());
        let Some(goth_pos) = goth_pos else {
            return;
        };
        let list = self
            .naxxramas()
            .map_or(Vec::new(), |s| s.goth_trigger_list.clone());
        let mut map = Vec::with_capacity(list.len());
        for trigger in list {
            if !self.creatures.contains_key(&trigger) {
                continue;
            }
            let Some(pos) = self.object_position(trigger) else {
                continue;
            };
            map.push((
                trigger,
                GothTriggerSpot {
                    anchor_high: pos.z >= goth_pos.z - 5.0,
                    right_side: self.is_in_right_side_goth_area(trigger),
                },
            ));
        }
        self.set_goth_trigger_map(map);
    }

    /// `instance_naxxramas::IsInRightSideGothArea`
    /// (`instance_naxxramas.cpp:1178-1185`): right side when the
    /// combat gate's Y is at/above the unit's Y. A missing gate
    /// reads true (the oracle logs an error; no log facility
    /// exists on this path).
    pub(crate) fn is_in_right_side_goth_area(&self, unit: ObjectGuid) -> bool {
        let gate = self.naxx_goth_combat_gate();
        let (Some(gate_pos), Some(unit_pos)) =
            (self.object_position(gate), self.object_position(unit))
        else {
            return true;
        };
        gate_pos.y >= unit_pos.y
    }

    /// `instance_naxxramas::GetGothSummonPointCreatures`
    /// (`instance_naxxramas.cpp:1163-1176`): live low triggers on the
    /// requested side, nearest-Gothik first (the `ObjectDistanceOrder`
    /// sort the wave arm applies).
    pub(crate) fn goth_summon_point_creatures(&self, right_side: bool) -> Vec<ObjectGuid> {
        let goth_pos = self
            .creatures
            .values()
            .find(|c| c.info.entry == NAX_NPC_GOTHIK)
            .map(|c| c.unit.world.position());
        let Some(goth_pos) = goth_pos else {
            return Vec::new();
        };
        let mut out: Vec<(ObjectGuid, f32)> = self
            .naxxramas()
            .map_or(Vec::new(), |s| s.goth_trigger_map.clone())
            .into_iter()
            .filter(|(_, spot)| !spot.anchor_high && spot.right_side == right_side)
            .filter_map(|(guid, _)| {
                self.object_position(guid).map(|pos| {
                    let dx = pos.x - goth_pos.x;
                    let dy = pos.y - goth_pos.y;
                    let dz = pos.z - goth_pos.z;
                    (guid, dx * dx + dy * dy + dz * dz)
                })
            })
            .collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out.into_iter().map(|(guid, _)| guid).collect()
    }

    /// `instance_naxxramas::GetClosestAnchorForGoth`
    /// (`instance_naxxramas.cpp:1138-1161`): nearest live high anchor
    /// on the requested side.
    pub(crate) fn goth_closest_anchor(
        &self,
        source: ObjectGuid,
        right_side: bool,
    ) -> Option<ObjectGuid> {
        let source_pos = self.object_position(source)?;
        self.naxxramas()
            .map_or(Vec::new(), |s| s.goth_trigger_map.clone())
            .into_iter()
            .filter(|(_, spot)| spot.anchor_high && spot.right_side == right_side)
            .filter_map(|(guid, _)| {
                self.object_position(guid).map(|pos| {
                    let dx = pos.x - source_pos.x;
                    let dy = pos.y - source_pos.y;
                    let dz = pos.z - source_pos.z;
                    (guid, dx * dx + dy * dy + dz * dz)
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(guid, _)| guid)
    }

    pub(super) fn gothik_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
        self.do_script_text(GOTH_SAY_SPEECH_1, guid, None, -1);
        self.instance_set_data(NAX_TYPE_GOTHIK, IN_PROGRESS);
        // `SetGothTriggers` (`boss_gothik.cpp:141`); then
        // `creature_move_idle` + `attack_stop` (motion idle + attack stop).
        self.set_goth_triggers();
        self.creature_move_idle(guid);
        self.attack_stop(guid);
        self.apply_aura_by_id(guid, GOTH_SPELL_IMMUNE_ALL, guid);
    }

    #[allow(clippy::unused_self)]
    pub(super) fn gothik_attack_start(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Gated while immune (; gate unmodeled; routed via
        // `creature_script_attack_start`).
        let _ = guid;
    }

    pub(super) fn gothik_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if self.players.contains_key(&victim) {
            self.do_script_text(GOTH_SAY_KILL, guid, None, -1);
        }
    }

    pub(super) fn gothik_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(GOTH_SAY_DEATH, guid, None, -1);
        self.gothik_open_the_gate(guid);
        self.instance_set_data(NAX_TYPE_GOTHIK, DONE);
    }

    pub(super) fn gothik_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_GOTHIK, NAX_FAIL);
        let _ = guid;
    }

    pub(super) fn gothik_enter_evade(&mut self, guid: ObjectGuid) {
        // `respawn` + `NearTeleportTo(home)` before the base
        // evade ; the dispatcher calls reset after this.
        self.respawn_creature(guid);
        self.teleport_home(guid);
    }
    pub(super) fn gothik_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        const GOTH_SPELL_A_TO_ANCHOR: u32 = 27_892;
        const GOTH_SPELL_B_TO_ANCHOR: u32 = 27_928;
        const GOTH_SPELL_C_TO_ANCHOR: u32 = 27_935;
        const GOTH_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
        // Spectral deaths are ignored (`boss_gothik.cpp:273-280`).
        let entry = self.creatures.get(&victim).map_or(0, |c| c.info.entry);
        match entry {
            GOTH_NPC_SPECT_DEATH_KNIGTH
            | GOTH_NPC_SPECT_HORSE
            | GOTH_NPC_SPECT_RIDER
            | GOTH_NPC_SPECT_TRAINEE => return,
            _ => {}
        }
        // Anchor arm (`boss_gothik.cpp:282-307`): nearest high right
        // anchor for the corpse, temp trigger at the corpse, then the
        // per-entry anchor spell from the trigger with the corpse as
        // the original caster (the Elysium temp-caster workaround).
        let Some(anchor) = self.goth_closest_anchor(victim, true) else {
            return;
        };
        let Some(pos) = self.object_position(victim) else {
            return;
        };
        let Some(trigger) = self.summon_creature(
            NAX_NPC_SUB_BOSS_TRIGGER,
            pos,
            guid,
            GOTH_TEMPSUMMON_TIMED_DESPAWN,
            15_000,
        ) else {
            return;
        };
        let spell = match entry {
            GOTH_NPC_UNREL_TRAINEE => GOTH_SPELL_A_TO_ANCHOR,
            GOTH_NPC_UNREL_DEATH_KNIGHT => GOTH_SPELL_B_TO_ANCHOR,
            GOTH_NPC_UNREL_RIDER => GOTH_SPELL_C_TO_ANCHOR,
            _ => return,
        };
        self.cast_spell_with_original_caster(
            trigger,
            victim,
            spell,
            CastTarget::Unit(anchor),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    #[allow(clippy::many_single_char_names)] // Coordinate params
    pub(crate) fn gothik_summon_add(
        &mut self,
        guid: ObjectGuid,
        entry: u32,
        x: f32,
        y: f32,
        z: f32,
        o: f32,
    ) {
        // `SummonAdd` gate (`boss_gothik.cpp:184`): summon unless out of
        // combat AND alive (a dead Gothik keeps summoning).
        if !self.ai_in_combat(guid) && self.unit_is_alive(guid) {
            return;
        }
        let summoned = self.summon_creature(
            entry,
            Position::new(x, y, z, o),
            guid,
            GOTH_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
            420_000,
        );
        let gates_opened = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Gothik(s)) => Some(s.gates_opened),
                _ => None,
            })
            .unwrap_or(false);
        if let Some(add) = summoned {
            // `SetCorpseDelay(10)` (`boss_gothik.cpp:189`) via the S6
            // corpse-delay stage.
            self.set_corpse_delay(add, 10);
            if gates_opened {
                self.set_in_combat_with_zone(add);
            }
            // Recorded deviation (S19d, `boss_gothik.cpp:198-231`; still
            // blocked S6b, verified 2026-12-08): side-based `SetInCombatWith`
            // / 100-threat assignment over the map player list
            // (`IsInRightSideGothArea`) then `AttackStart` is unmodeled (no
            // side-gated instance player query); the supported behavior keeps
            // the zone-wide engage for gate-opened adds above.
        }
    }

    /// `boss_gothik::SummonAdds` (`boss_gothik.cpp:234-266`): summon
    /// at the classified trigger points, nearest-Gothik first: death
    /// knight takes first + last, trainee first + second + fourth,
    /// rider second. Empty point list summons nothing. Called by
    /// the balcony wave scheduler (S12 trigger-store dispatch).
    fn gothik_summon_adds(&mut self, guid: ObjectGuid, right_side: bool, entry: u32) {
        let points = self.goth_summon_point_creatures(right_side);
        if points.is_empty() {
            return;
        }
        // Positions resolve before the summons (the oracle reads the
        // trigger positions, then summons).
        let positions: Vec<Position> = points
            .iter()
            .filter_map(|p| self.object_position(*p))
            .collect();
        if positions.is_empty() {
            return;
        }
        let mut summon_at = |i: usize| {
            let pos = positions[i % positions.len()];
            self.gothik_summon_add(guid, entry, pos.x, pos.y, pos.z, pos.o);
        };
        match entry {
            GOTH_NPC_UNREL_DEATH_KNIGHT => {
                summon_at(0);
                // Single-point lists summon point 0 twice, matching
                // the oracle first + last index dance.
                if positions.len() > 1 {
                    summon_at(positions.len() - 1);
                }
            }
            GOTH_NPC_UNREL_TRAINEE => {
                summon_at(0);
                if positions.len() > 1 {
                    summon_at(1);
                }
                if positions.len() > 3 {
                    summon_at(3);
                }
            }
            // `++itr` past a one-point list summons point 0 again;
            // the guard keeps the single-point wave silent instead.
            GOTH_NPC_UNREL_RIDER if positions.len() > 1 => {
                summon_at(1);
            }
            _ => {}
        }
    }

    pub(crate) fn gothik_open_the_gate(&mut self, guid: ObjectGuid) {
        // Stateless reads as never-opened: script AI materializes
        // lazily, and a fresh Gothik has not opened its gates (the
        // C++ AI object always exists, so the oracle has no miss
        // arm).
        let opened = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Gothik(s)) => Some(s.gates_opened),
                _ => None,
            })
            .unwrap_or(false);
        if opened {
            return;
        }
        self.do_script_text(GOTH_EMOTE_GATE, guid, None, -1);
        if let Some(s) = self.gothik_state_mut(guid) {
            s.gates_opened = true;
        }
        // Combat-gate write (`boss_gothik.cpp:310-314`): the stored
        // `GO_MILI_GOTH_COMBAT_GATE` goes `ACTIVE`; a missing gate
        // (never created) skips, as in the oracle null check.
        let combat_gate = self.naxx_goth_combat_gate();
        if !combat_gate.is_empty() {
            let _ = self.object_set_field(
                combat_gate,
                u32::from(offsets::GAMEOBJECT_STATE),
                GO_STATE_ACTIVE,
            );
        }
        // 300 yd adds sweep: 2D distance here; the oracle grid
        // search (`GetCreatureListWithEntryInGrid`) is ~3D, so a high
        // add directly overhead (or deep below) counts here but may
        // not there. No such vertical split exists in the wing.
        let me = self.unit_position(guid).unwrap_or_default();
        let entries = [
            GOTH_NPC_UNREL_TRAINEE,
            GOTH_NPC_UNREL_DEATH_KNIGHT,
            GOTH_NPC_UNREL_RIDER,
            GOTH_NPC_SPECT_TRAINEE,
            GOTH_NPC_SPECT_DEATH_KNIGTH,
            GOTH_NPC_SPECT_RIDER,
            GOTH_NPC_SPECT_HORSE,
        ];
        let mut adds: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if !entries.contains(&c.info.entry) {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 300.0 * 300.0 {
                    adds.push(*g);
                }
            }
        }
        for a in adds {
            self.set_in_combat_with_zone(a);
        }
    }

    /// `boss_gothik::HasLessPlayersPerSide` (`boss_gothik.cpp:329-365`,
    /// S12 instance trigger dispatch): live, non-feigning players
    /// within 100 of the stored combat gate, outside the 0.5 gate
    /// band, split by gate side; true when either side is under
    /// count. No gate (never created) counts nobody, as in the
    /// oracle null path.
    pub(crate) fn gothik_has_less_players_per_side(
        &mut self,
        guid: ObjectGuid,
        count: u32,
    ) -> bool {
        const SPELL_FEIGN_DEATH: u32 = 5_384;
        let _ = guid;
        let gate_pos = {
            let gate = self.naxx_goth_combat_gate();
            self.object_position(gate)
        };
        let Some(gate_pos) = gate_pos else {
            return true;
        };
        let mut left = 0u32;
        let mut right = 0u32;
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for p in players {
            if !self.unit_is_alive(p) || self.unit_has_aura(p, SPELL_FEIGN_DEATH) {
                continue;
            }
            let Some(pos) = self.unit_position(p) else {
                continue;
            };
            let dx = pos.x - gate_pos.x;
            let dy = pos.y - gate_pos.y;
            let dz = pos.z - gate_pos.z;
            if dx * dx + dy * dy + dz * dz > 100.0 * 100.0 {
                continue;
            }
            if (pos.y - gate_pos.y).abs() < 0.5 {
                continue;
            }
            if gate_pos.y >= pos.y {
                right += 1;
            } else {
                left += 1;
            }
        }
        left < count || right < count
    }

    fn gothik_reset_threat_and_attack_nearest(&mut self, guid: ObjectGuid) {
        // `DoResetThreat` + nearest in-LOS target `AttackStart` +
        // 300 threat.
        self.do_reset_threat(guid);
        let target = self.select_attacking_target(guid, 3, 0, 0x001);
        if let Some(t) = target {
            self.attack_start(guid, t);
            self.add_threat(guid, t, 300.0);
        }
    }

    /// Test seam (`#[cfg(test)]` only): drop Gothik straight into
    /// the ground phase with the teleport timer due, so the
    /// ground-phase teleport bundle (`boss_gothik.cpp:505-524`)
    /// executes without driving 4 speeches + 18 balcony waves
    /// (the speech gate needs 10 players per side, and each wave
    /// needs its add templates).
    #[cfg(test)]
    pub(crate) fn gothik_force_ground_teleport_due(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.gothik_state_mut(guid) {
            s.phase = GOTH_PHASE_GROUND;
            s.teleport_timer_ms = 0;
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn gothik_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Aura-gated head : immune -> threat-empty
        // evade; corporeal -> normal drive + leash.
        let immune = self.unit_has_aura(guid, GOTH_SPELL_IMMUNE_ALL);
        if immune {
            if self.threat_targets_sorted(guid).is_empty() {
                self.enter_evade_mode(guid);
            }
        } else {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
            // Home-range evade check.
            if !self.naxx_handle_evade_out_of_home(guid) {
                return;
            }
        }
        let phase = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Gothik(s)) => Some(s.phase),
                _ => None,
            })
            .unwrap_or(GOTH_PHASE_SPEECH);
        match phase {
            GOTH_PHASE_SPEECH => {
                let due = {
                    let Some(s) = self.gothik_state_mut(guid) else {
                        return;
                    };
                    if s.speech_timer_ms < diff_ms {
                        true
                    } else {
                        s.speech_timer_ms -= diff_ms;
                        false
                    }
                };
                if !due {
                    return;
                }
                if self.gothik_has_less_players_per_side(guid, 10) {
                    self.enter_evade_mode(guid);
                    return;
                }
                if let Some(s) = self.gothik_state_mut(guid) {
                    s.speech_timer_ms = 5000;
                    s.speech_count = s.speech_count.saturating_add(1);
                }
                let count = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Gothik(s)) => Some(s.speech_count),
                        _ => None,
                    })
                    .unwrap_or(0);
                match count {
                    1 => self.do_script_text(GOTH_SAY_SPEECH_2, guid, None, -1),
                    2 => self.do_script_text(GOTH_SAY_SPEECH_3, guid, None, -1),
                    3 => self.do_script_text(GOTH_SAY_SPEECH_4, guid, None, -1),
                    _ => {
                        if let Some(s) = self.gothik_state_mut(guid) {
                            s.phase = GOTH_PHASE_BALCONY;
                        }
                    }
                }
            }
            GOTH_PHASE_BALCONY => {
                let due = {
                    let Some(s) = self.gothik_state_mut(guid) else {
                        return;
                    };
                    if s.summon_timer_ms < diff_ms {
                        true
                    } else {
                        s.summon_timer_ms -= diff_ms;
                        false
                    }
                };
                if !due {
                    return;
                }
                let count = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Gothik(s)) => Some(s.summon_count),
                        _ => None,
                    })
                    .unwrap_or(0);
                if count >= GOTH_MAX_WAVES {
                    self.do_script_text(GOTH_SAY_TELEPORT, guid, None, -1);
                    self.do_script_text(GOTH_EMOTE_TO_FRAY, guid, None, -1);
                    if self.do_cast_spell_if_can(
                        guid,
                        GOTH_SPELL_TELEPORT_RIGHT,
                        CastTarget::SelfCast,
                    ) {
                        if let Some(s) = self.gothik_state_mut(guid) {
                            s.just_teleported = true;
                        }
                        // Balcony-to-ground teleport pacify
                        // (`boss_gothik.cpp:431`,
                        // `TELEPORT_PACIFY_TIMER` = 1200).
                        self.set_temp_pacified(guid, GOTH_TELEPORT_PACIFY_MS);
                        if self.gothik_has_less_players_per_side(guid, 1) {
                            self.gothik_open_the_gate(guid);
                        } else {
                            // gates already open; nothing to do.
                        }
                        self.remove_auras_due_to_spell(guid, GOTH_SPELL_IMMUNE_ALL);
                        if let Some(s) = self.gothik_state_mut(guid) {
                            s.phase = GOTH_PHASE_GROUND;
                        }
                    }
                    return;
                }
                // Balcony waves summon on the right side
                // (`boss_gothik.cpp:449-454`, `SummonAdds(true, ...)`):
                // the S12 trigger store resolves the positions.
                let wave = GOTH_WAVES[count as usize];
                for e in [wave[0], wave[1], wave[2]] {
                    if e != 0 {
                        self.gothik_summon_adds(guid, true, e);
                    }
                }
                // `m_uiSummonTimer += wave[3] - diff` (keeps
                // overshoot; saturating add approximates).
                if let Some(s) = self.gothik_state_mut(guid) {
                    s.summon_timer_ms = s
                        .summon_timer_ms
                        .saturating_add(wave[3].saturating_sub(diff_ms));
                    s.summon_count = s.summon_count.saturating_add(1);
                }
            }
            _ => {
                // Ground phase (`GOTH_PHASE_GROUND`).
                let just_tp = {
                    let Some(s) = self.gothik_state_mut(guid) else {
                        return;
                    };
                    if s.just_teleported {
                        s.just_teleported = false;
                        true
                    } else {
                        false
                    }
                };
                if just_tp {
                    // Side latch (`boss_gothik.cpp:469`): remember
                    // which side the teleport landed on.
                    let right = self.is_in_right_side_goth_area(guid);
                    if let Some(s) = self.gothik_state_mut(guid) {
                        s.right_side = right;
                    }
                    self.gothik_reset_threat_and_attack_nearest(guid);
                }
                let gates_opened = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Gothik(s)) => Some(s.gates_opened),
                        _ => None,
                    })
                    .unwrap_or(true);
                if !gates_opened {
                    // Cross-side threat wipe (`boss_gothik.cpp:487-494`,
                    // S16): a victim on the other side of the room
                    // (DoT aggro through the gate) loses all threat
                    // and Gothik reselects.
                    if let Some(victim) = self.unit_victim(guid) {
                        let gothik_right = self.is_in_right_side_goth_area(guid);
                        if self.is_in_right_side_goth_area(victim) != gothik_right {
                            self.modify_threat_percent_of(guid, victim, -100);
                            if let Some(next) = self.select_attacking_target(guid, 3, 0, 0x001) {
                                self.attack_start(guid, next);
                            }
                        }
                    }
                    if self.creature_health_percent(guid) < 30.0 {
                        self.gothik_open_the_gate(guid);
                    }
                    let check_due = {
                        let Some(s) = self.gothik_state_mut(guid) else {
                            return;
                        };
                        if s.check_side_timer_ms < diff_ms {
                            s.check_side_timer_ms = 1000;
                            true
                        } else {
                            s.check_side_timer_ms -= diff_ms;
                            false
                        }
                    };
                    if check_due && self.gothik_has_less_players_per_side(guid, 1) {
                        self.gothik_open_the_gate(guid);
                    }
                    let tp_due = {
                        let Some(s) = self.gothik_state_mut(guid) else {
                            return;
                        };
                        if s.teleport_timer_ms < diff_ms {
                            true
                        } else {
                            s.teleport_timer_ms -= diff_ms;
                            false
                        }
                    };
                    if tp_due {
                        // Side-dependent teleport spell with the
                        // ClearTarget + StopMoving/Clear + pacify
                        // bundle (`boss_gothik.cpp:505-524`, S16).
                        let teleport_spell = self
                            .ai
                            .get(&guid)
                            .and_then(|ai| match &ai.script {
                                Some(CreatureScriptAi::Gothik(s)) => Some(if s.right_side {
                                    GOTH_SPELL_TELEPORT_LEFT
                                } else {
                                    GOTH_SPELL_TELEPORT_RIGHT
                                }),
                                _ => None,
                            })
                            .unwrap_or(GOTH_SPELL_TELEPORT_LEFT);
                        if self.do_cast_spell_if_can(guid, teleport_spell, CastTarget::SelfCast) {
                            // Teleport bundle: ClearTarget +
                            // StopMoving + motion Clear + pacify
                            // (`boss_gothik.cpp:518-522`).
                            self.attack_stop(guid);
                            self.stop_moving(guid);
                            self.motion_clear(guid);
                            self.set_temp_pacified(guid, GOTH_TELEPORT_PACIFY_MS);
                            let next = self.rng.urand(15_000, 20_000);
                            if let Some(s) = self.gothik_state_mut(guid) {
                                s.teleport_timer_ms = next;
                                s.shadowbolt_timer_ms = 1000;
                                s.teleport_cast_delay_ms = 300;
                                s.num_tp += 1;
                                s.just_teleported = true;
                                if s.num_tp >= 4 {
                                    // Gate opens from here; the
                                    // borrow ends before the call.
                                }
                            }
                            let open_at_four = self
                                .ai
                                .get(&guid)
                                .and_then(|ai| match &ai.script {
                                    Some(CreatureScriptAi::Gothik(s)) => {
                                        Some(s.num_tp >= 4 && !s.gates_opened)
                                    }
                                    _ => None,
                                })
                                .unwrap_or(false);
                            if open_at_four {
                                self.gothik_open_the_gate(guid);
                            }
                        }
                    }
                    // Teleport-proximity cast delay.
                    let tp_close = self
                        .ai
                        .get(&guid)
                        .and_then(|ai| match &ai.script {
                            Some(CreatureScriptAi::Gothik(s)) => Some(s.teleport_timer_ms <= 3000),
                            _ => None,
                        })
                        .unwrap_or(false);
                    if tp_close {
                        if let Some(s) = self.gothik_state_mut(guid) {
                            s.teleport_cast_delay_ms = 3000;
                        }
                    }
                }
                // Shadowbolt / Harvest Soul under the cast delay.
                let delay_ready = {
                    let Some(s) = self.gothik_state_mut(guid) else {
                        return;
                    };
                    if s.teleport_cast_delay_ms <= diff_ms {
                        true
                    } else {
                        s.teleport_cast_delay_ms -= diff_ms;
                        false
                    }
                };
                if delay_ready {
                    let sb_due = {
                        let Some(s) = self.gothik_state_mut(guid) else {
                            return;
                        };
                        if s.shadowbolt_timer_ms <= diff_ms {
                            true
                        } else {
                            s.shadowbolt_timer_ms -= diff_ms;
                            false
                        }
                    };
                    if sb_due {
                        // Targets `SelectAttackingTarget(RANDOM, 0,
                        // SPELL_SHADOWBOLT, SELECT_FLAG_IN_LOS)` and
                        // casts at the target.
                        if let Some(target) = self.select_attacking_target_for_spell(
                            guid,
                            0,
                            0,
                            Some(GOTH_SPELL_SHADOWBOLT),
                            0x001,
                        ) && self.do_cast_spell_if_can(
                            guid,
                            GOTH_SPELL_SHADOWBOLT,
                            CastTarget::Unit(target),
                        ) {
                            let next = self.rng.urand(1600, 2000);
                            if let Some(s) = self.gothik_state_mut(guid) {
                                s.shadowbolt_timer_ms = next;
                            }
                        }
                    }
                    let hs_due = {
                        let Some(s) = self.gothik_state_mut(guid) else {
                            return;
                        };
                        if s.harvest_soul_timer_ms <= diff_ms {
                            true
                        } else {
                            s.harvest_soul_timer_ms -= diff_ms;
                            false
                        }
                    };
                    if hs_due
                        && self.do_cast_spell_if_can(
                            guid,
                            GOTH_SPELL_HARVESTSOUL,
                            CastTarget::SelfCast,
                        )
                    {
                        if let Some(s) = self.gothik_state_mut(guid) {
                            s.harvest_soul_timer_ms = 20_000;
                            if s.teleport_timer_ms <= 1000 {
                                s.teleport_timer_ms += 1200;
                            }
                        }
                    }
                }
            }
        }
    }

    // ---- gothikTrigger (`gothikTriggerAI`) ----
    // STATELESS: no member fields; MovementInform/Aggro/
    // AttackStart/UpdateAI are noops.
    #[allow(clippy::unused_self)]
    #[allow(dead_code)] // dispatched (S19d)
    fn gothik_trigger_reset(&mut self, guid: ObjectGuid) {
        // `SetWanderDistance(0.01)` + `SetDefaultMovementType(RANDOM)` +
        // motion `Initialize`.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.wander_distance = 0.01;
            c.default_movement_type = crate::motion::RANDOM_MOTION_TYPE;
        }
        self.motion_clear(guid);
    }

    // ---- boss_grobbulus (`boss_grobbulusAI`) ----
    pub(super) fn grobbulus_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.grobbulus_state_mut(guid) {
            s.slime_stream_timer_ms = 5000;
            s.mutating_injection_timer_ms = 0;
            s.poison_cloud_timer_ms = 0;
            s.slime_spray_timer_ms = 0;
            s.berserk_timer_ms = 0;
        }
        let _ = guid;
    }

    pub(super) fn grobbulus_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_GROBBULUS, IN_PROGRESS);
        let roll_14 = self.rng.urand(20_000, 30_000);
        if let Some(s) = self.grobbulus_state_mut(guid) {
            s.mutating_injection_timer_ms = 12_000;
            s.poison_cloud_timer_ms = 15_000;
            s.slime_spray_timer_ms = roll_14;
            s.berserk_timer_ms = GROB_BERSERK_TIMER;
        }
    }

    pub(super) fn grobbulus_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_GROBBULUS, DONE);
        let _ = guid;
    }

    pub(super) fn grobbulus_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_GROBBULUS, NAX_FAIL);
        let _ = guid;
    }

    fn grobbulus_cast_mutagen_injection(&mut self, guid: ObjectGuid) -> bool {
        // Custom selector (`boss_grobbulus.cpp:120`): only
        // players without the injection aura, skipped while
        // the boss itself casts.
        if self.bot_casting_spell(guid).is_some() {
            return false;
        }
        let no_aura: Vec<ObjectGuid> = self
            .threat_targets_sorted(guid)
            .into_iter()
            .filter(|t| {
                self.players.contains_key(t)
                    && !self.unit_has_aura(*t, GROB_SPELL_MUTATING_INJECTION)
            })
            .collect();
        if no_aura.is_empty() {
            return false;
        }
        let idx = self.rng.urand(
            0,
            u32::try_from(no_aura.len()).unwrap_or(1).saturating_sub(1),
        ) as usize;
        self.do_cast_spell_if_can(
            guid,
            GROB_SPELL_MUTATING_INJECTION,
            CastTarget::Unit(no_aura[idx]),
        )
    }

    pub(super) fn grobbulus_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        // Slime Spray spawns a fallout slime on players.
        if spell_id != GROB_SPELL_SLIME_SPRAY || !self.players.contains_key(&target) {
            return;
        }
        if let (Some(tpos), true) = (self.unit_position(target), self.unit_is_alive(target)) {
            if let Some(slime) = self.summon_creature(
                GROB_NPC_FALLOUT_SLIME,
                Position::new(tpos.x, tpos.y, tpos.z, 0.0),
                guid,
                GROB_TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                10_000,
            ) {
                // `SpellHitTarget` puts the slime in combat with the zone
                // (`boss_grobbulus.cpp:153-156`; the `summon_creature`
                // return value carries the guid).
                self.set_in_combat_with_zone(slime);
            }
        }
    }

    fn grobbulus_update_slime_stream(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Reach reset (`boss_grobbulus.cpp:158`): in melee
        // reach the timer just re-arms.
        if self
            .unit_victim(guid)
            .is_some_and(|v| self.can_reach_melee(guid, v))
        {
            if let Some(s) = self.grobbulus_state_mut(guid) {
                s.slime_stream_timer_ms = GROB_SLIMESTREAM_REPEAT_CD;
            }
            return;
        }
        let due = {
            let Some(s) = self.grobbulus_state_mut(guid) else {
                return;
            };
            if s.slime_stream_timer_ms < diff_ms {
                true
            } else {
                s.slime_stream_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, GROB_SPELL_SLIME_STREAM, CastTarget::SelfCast) {
            if let Some(s) = self.grobbulus_state_mut(guid) {
                s.slime_stream_timer_ms = GROB_SLIMESTREAM_REPEAT_CD;
            }
        }
    }

    pub(super) fn grobbulus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Home-range evade check.
        if !self.naxx_handle_evade_out_of_home(guid) {
            return;
        }
        self.grobbulus_update_slime_stream(guid, diff_ms);
        // Mutating Injection (30%+ branch 7-13s, else 3-7s).
        let due = {
            let Some(s) = self.grobbulus_state_mut(guid) else {
                return;
            };
            if s.mutating_injection_timer_ms < diff_ms {
                true
            } else {
                s.mutating_injection_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.grobbulus_cast_mutagen_injection(guid) {
                let next = if self.creature_health_percent(guid) > 30.0 {
                    self.rng.urand(7000, 13_000)
                } else {
                    self.rng.urand(3000, 7000)
                };
                if let Some(s) = self.grobbulus_state_mut(guid) {
                    s.mutating_injection_timer_ms = next;
                }
            } else if let Some(s) = self.grobbulus_state_mut(guid) {
                s.mutating_injection_timer_ms = 100;
            }
        }
        // Poison Cloud.
        let due = {
            let Some(s) = self.grobbulus_state_mut(guid) else {
                return;
            };
            if s.poison_cloud_timer_ms < diff_ms {
                true
            } else {
                s.poison_cloud_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, GROB_SPELL_POISON_CLOUD, CastTarget::SelfCast) {
                if let Some(s) = self.grobbulus_state_mut(guid) {
                    s.poison_cloud_timer_ms = 15_000;
                }
            } else if let Some(s) = self.grobbulus_state_mut(guid) {
                s.poison_cloud_timer_ms = 100;
            }
        }
        // Slime Spray.
        let due = {
            let Some(s) = self.grobbulus_state_mut(guid) else {
                return;
            };
            if s.slime_spray_timer_ms < diff_ms {
                true
            } else {
                s.slime_spray_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, GROB_SPELL_SLIME_SPRAY, CastTarget::Unit(victim)) {
                let next = self.rng.urand(30_000, 35_000);
                if let Some(s) = self.grobbulus_state_mut(guid) {
                    s.slime_spray_timer_ms = next;
                }
            } else if let Some(s) = self.grobbulus_state_mut(guid) {
                s.slime_spray_timer_ms = 100;
            }
        }
        // Berserk.
        let due = {
            let Some(s) = self.grobbulus_state_mut(guid) else {
                return;
            };
            if s.berserk_timer_ms < diff_ms {
                true
            } else {
                s.berserk_timer_ms -= diff_ms;
                false
            }
        };
        // Single shot (consumes the event); repeats the
        // check at 100ms only while the cast fails.
        if due {
            if self.do_cast_spell_if_can(guid, GROB_SPELL_BERSERK, CastTarget::SelfCast) {
                if let Some(s) = self.grobbulus_state_mut(guid) {
                    s.berserk_timer_ms = u32::MAX;
                }
            } else if let Some(s) = self.grobbulus_state_mut(guid) {
                s.berserk_timer_ms = 100;
            }
        }
    }

    // ---- boss_heigan (`boss_heiganAI`) ----
    pub(super) fn heigan_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.heigan_state_mut(guid) {
            s.ported_this_phase.clear();
            s.kill_cooldown_ms = 10_000;
            s.current_phase = HEIG_PHASE_FIGHT;
            s.eruption_phase = 0;
            s.fever_timer_ms = 0;
            s.erupt_timer_ms = 0;
            s.dance_timer_ms = 0;
            s.dance_end_timer_ms = 0;
            s.dance_end_pending = false;
            s.taunt_timer_ms = 0;
            s.door_close_timer_ms = 0;
            s.door_close_pending = false;
            s.manaburn_timer_ms = 0;
            s.port_player_timer_ms = 0;
        }
        let _ = guid;
    }

    pub(super) fn heigan_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
        let taunt = self.rng.urand(20_000, 70_000);
        if let Some(s) = self.heigan_state_mut(guid) {
            s.eruption_phase = 0;
            s.current_phase = HEIG_PHASE_FIGHT;
            s.fever_timer_ms = 30_000;
            s.dance_timer_ms = 90_000;
            s.erupt_timer_ms = 15_000;
            s.manaburn_timer_ms = 15_000;
            s.taunt_timer_ms = taunt;
            s.door_close_timer_ms = 15_000;
            s.door_close_pending = true;
            s.port_player_timer_ms = 40_000;
        }
        let say = match self.rng.urand(0, 2) {
            0 => HEIG_SAY_AGGRO1,
            1 => HEIG_SAY_AGGRO2,
            _ => HEIG_SAY_AGGRO3,
        };
        self.do_script_text(say, guid, None, -1);
        self.instance_set_data(NAX_TYPE_HEIGAN, IN_PROGRESS);
    }

    #[allow(clippy::unused_self)]
    pub(super) fn heigan_attack_start(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Gated during the dance phase (; gate unmodeled; routed via
        // `creature_script_attack_start`).
        let _ = guid;
    }

    pub(super) fn heigan_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Dance-phase blind + x > 2825 cutoff, then the full
        // gate set with no radius arm (`boss_heigan.cpp:155`).
        let dancing = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Heigan(s)) => Some(s.current_phase == HEIG_PHASE_DANCE),
                _ => None,
            })
            .unwrap_or(false);
        if dancing {
            return;
        }
        let past_cutoff = match self.unit_position(who) {
            Some(p) => p.x > 2825.0,
            None => true,
        };
        if past_cutoff {
            return;
        }
        self.custom_gated_pull(guid, who, None);
    }

    pub(super) fn heigan_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let ready = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Heigan(s)) => Some(s.kill_cooldown_ms == 0),
                _ => None,
            })
            .unwrap_or(false);
        if ready {
            self.do_script_text(HEIG_SAY_SLAY, guid, None, -1);
        }
    }

    pub(super) fn heigan_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(HEIG_SAY_DEATH, guid, None, -1);
        self.instance_set_data(NAX_TYPE_HEIGAN, DONE);
        // Implemented (S19d, `boss_heigan.cpp:200`): entrance-door sync.
        self.heigan_sync_entry_door(DONE);
    }

    pub(super) fn heigan_just_reached_home(&mut self, _guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_HEIGAN, NAX_FAIL);
        // Implemented (S19d, `boss_heigan.cpp:209`): entrance-door sync.
        self.heigan_sync_entry_door(NAX_FAIL);
    }

    /// Entrance-door sync (S19d, `boss_heigan.cpp:200,209,451`,
    /// `instance_naxxramas.cpp:237-257`): opening rides `use_door`; closing
    /// an ACTIVE door writes `GO_STATE_READY` (`use_door` only opens) plus
    /// `GO_FLAG_NO_INTERACT`. `FAIL` opens the door (oracle else-arm); the
    /// `NO_INTERACT` clear stays commented out there, so the flag is kept.
    fn heigan_sync_entry_door(&mut self, data: u32) {
        let door = self.naxx_heig_entry_door();
        if door.is_empty() {
            return;
        }
        if data == IN_PROGRESS {
            let _ = self.object_add_flag(
                door,
                u32::from(offsets::GAMEOBJECT_FLAGS),
                NAX_GO_FLAG_NO_INTERACT,
            );
            if self.go_state(door) == GO_STATE_ACTIVE {
                let _ = self.object_set_field(
                    door,
                    u32::from(offsets::GAMEOBJECT_STATE),
                    GO_STATE_READY,
                );
            }
        } else {
            self.use_door(door);
        }
    }

    fn heigan_send_erupt_custom_location(&mut self, guid: ObjectGuid, x: f32, y: f32, z: f32) {
        // Fissure creature casts ERUPTION on itself.
        if let Some(fissure) = self.summon_creature(
            HEIG_NPC_PLAGUE_WAVE,
            Position::new(x, y, z, 0.0),
            guid,
            HEIG_TEMPSUMMON_TIMED_DESPAWN,
            50,
        ) {
            self.do_cast_spell_if_can(fissure, HEIG_SPELL_ERUPTION, CastTarget::SelfCast);
        }
    }

    fn heigan_update_eruption(&mut self, guid: ObjectGuid) {
        // Recorded deviation (S19d, `boss_heigan.cpp:238`): the instance
        // `m_alHeiganTrapGuids` trap list + `Use`/`SendGameObjectCustomAnim`
        // on the fissure creature is unmodeled (no instance trap-list /
        // GO-use seam); the supported behavior is the safe-spot eruptions
        // below.
        let dancing = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Heigan(s)) => Some(s.current_phase == HEIG_PHASE_DANCE),
                _ => None,
            })
            .unwrap_or(false);
        let phase = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Heigan(s)) => Some(s.eruption_phase),
                _ => None,
            })
            .unwrap_or(0);
        for ui_area in 0..4u8 {
            if ui_area == phase % 6 || ui_area == 6 - (phase % 6) {
                continue;
            }
            match ui_area {
                0 => {
                    for spot in HEIG_SECT1_SAFE_SPOT {
                        self.heigan_send_erupt_custom_location(guid, spot[0], spot[1], spot[2]);
                    }
                }
                1 => {
                    self.heigan_send_erupt_custom_location(
                        guid,
                        HEIG_SECT2_SAFE_SPOT[0],
                        HEIG_SECT2_SAFE_SPOT[1],
                        HEIG_SECT2_SAFE_SPOT[2],
                    );
                }
                2 => {
                    self.heigan_send_erupt_custom_location(
                        guid,
                        HEIG_SECT3_SAFE_SPOT[0],
                        HEIG_SECT3_SAFE_SPOT[1],
                        HEIG_SECT3_SAFE_SPOT[2],
                    );
                }
                _ => {
                    for spot in HEIG_SECT4_SAFE_SPOT {
                        self.heigan_send_erupt_custom_location(guid, spot[0], spot[1], spot[2]);
                    }
                }
            }
        }
        if dancing {
            for spot in HEIG_SAFE_SPOT_FISSURES {
                self.heigan_send_erupt_custom_location(guid, spot[0], spot[1], spot[2]);
            }
        }
        if let Some(s) = self.heigan_state_mut(guid) {
            s.eruption_phase = phase.wrapping_add(1);
        }
    }

    fn heigan_summon_plague_wave(&mut self, guid: ObjectGuid, x: f32, y: f32, z: f32, o: f32) {
        if let Some(cloud) = self.summon_creature(
            HEIG_NPC_PLAGUE_WAVE,
            Position::new(x, y, z, o),
            guid,
            HEIG_TEMPSUMMON_TIMED_DESPAWN,
            45_000,
        ) {
            self.do_cast_spell_if_can(cloud, HEIG_SPELL_PLAGUE_WAVE, CastTarget::SelfCast);
        }
    }

    fn heigan_event_start_dance(&mut self, guid: ObjectGuid) {
        if self.do_cast_spell_if_can(guid, HEIG_SPELL_TELEPORT_SELF, CastTarget::SelfCast) {
            // Dance-phase head: passive react first (the state
            // borrow below cannot overlap the `&mut self` call);
            // motion `MoveIdle`, the plague-cloud area cast (implemented
            // SelfCast), and the taunt-timer stash stay (motion seam +
            // unmodeled timer read).
            self.unit_set_react_state(guid, REACT_PASSIVE);
            if let Some(s) = self.heigan_state_mut(guid) {
                s.ported_this_phase.clear();
                s.current_phase = HEIG_PHASE_DANCE;
                s.dance_end_timer_ms = 45_000;
                s.dance_end_pending = true;
                s.erupt_timer_ms = 4000;
                s.eruption_phase = 0;
            }
            self.do_cast_spell_if_can(guid, HEIG_SPELL_PLAGUE_CLOUD, CastTarget::SelfCast);
            for pos in NAX_EYE_STALK_POSITIONS {
                self.heigan_summon_plague_wave(guid, pos[0], pos[1], pos[2], pos[3]);
            }
            self.do_script_text(HEIG_SAY_CHANNELING, guid, None, -1);
        }
    }

    fn heigan_event_dance_end(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.heigan_state_mut(guid) {
            s.current_phase = HEIG_PHASE_FIGHT;
            s.fever_timer_ms = 5000;
            s.dance_timer_ms = 90_000;
            s.erupt_timer_ms = 10_000;
            s.manaburn_timer_ms = 10_000;
            s.port_player_timer_ms = 18_000;
            s.eruption_phase = 0;
            // Implemented (S19d, `boss_heigan.cpp:320-331`): dance-end
            // interrupt + aggressive react-state. Recorded deviation: the
            // second `EVENT_PORT_PLAYER` at 48s folds into the single 18s
            // timer slot.
            self.interrupt_non_melee_spells(guid, false, 0);
            self.unit_set_react_state(guid, REACT_AGGRESSIVE);
        }
        // NOTE: the re-chases the victim (`MoveChase`) when a
        // hostile target exists — subsumed by the combat drive, which
        // keeps the chase synced every tick.
    }

    fn heigan_event_port_player(&mut self, guid: ObjectGuid) {
        // Skip the tank, pick up to 3 random alive players not
        // yet teleported this phase.
        // Implemented in part (S19d, `boss_heigan.cpp:341-371`): the alive
        // player filter over the raw threat list already runs above.
        // Recorded deviation: the `SendSpellGo` visuals on both ends are
        // unmodeled (no teleport-visual seam); the supported behavior
        // teleports without the visual.
        let ported = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Heigan(s)) => Some(s.ported_this_phase.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let mut candidates: Vec<ObjectGuid> = Vec::new();
        let mut first = true;
        for t in self.threat_targets_sorted(guid) {
            if first {
                first = false;
                continue;
            }
            if self.players.contains_key(&t) && self.unit_is_alive(t) && !ported.contains(&t) {
                candidates.push(t);
            }
        }
        for _ in 0..3 {
            if candidates.is_empty() {
                break;
            }
            let idx = self.rng.urand(
                0,
                u32::try_from(candidates.len())
                    .unwrap_or(1)
                    .saturating_sub(1),
            ) as usize;
            let target = candidates.remove(idx);
            if let Some(s) = self.heigan_state_mut(guid) {
                s.ported_this_phase.push(target);
            }
            // Implemented (S19d, `boss_heigan.cpp:372`): port to the dance
            // area (visuals per the deviation above; PI stands in for the
            // oracle 3.1415 orientation).
            self.teleport_unit_within_map(
                target,
                Position::new(2917.43, -3769.18, 273.62, core::f32::consts::PI),
            );
        }
    }

    fn heigan_event_taunt(&mut self, guid: ObjectGuid) {
        let say = match self.rng.urand(0, 3) {
            0 => HEIG_SAY_TAUNT1,
            1 => HEIG_SAY_TAUNT2,
            2 => HEIG_SAY_TAUNT3,
            _ => HEIG_SAY_TAUNT4,
        };
        self.do_script_text(say, guid, None, -1);
        let next = self.rng.urand(20_000, 70_000);
        if let Some(s) = self.heigan_state_mut(guid) {
            s.taunt_timer_ms = next;
        }
    }

    fn heigan_check_manausers(&mut self, guid: ObjectGuid) {
        // Mana-user scan (`boss_heigan.cpp:383`): alive
        // `POWER_MANA` players within 28yd 3D gate the
        // self-cast; 3s repeat when found, 1s otherwise.
        let me = self.unit_position(guid).unwrap_or_default();
        let mut found = false;
        for t in self.threat_targets_sorted(guid) {
            if !self.players.contains_key(&t)
                || !self.unit_is_alive(t)
                || self.unit_power_type(t) != 0
            {
                continue;
            }
            if self
                .unit_position(t)
                .is_some_and(|p| crate::visibility::dist3d(me, p) < 28.0)
            {
                found = true;
                break;
            }
        }
        if found && self.do_cast_spell_if_can(guid, HEIG_SPELL_MANABURN, CastTarget::SelfCast) {
            if let Some(s) = self.heigan_state_mut(guid) {
                s.manaburn_timer_ms = 3000;
            }
        } else if let Some(s) = self.heigan_state_mut(guid) {
            s.manaburn_timer_ms = 1000;
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn heigan_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let dancing = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Heigan(s)) => Some(s.current_phase == HEIG_PHASE_DANCE),
                _ => None,
            })
            .unwrap_or(false);
        if !dancing {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
            // Home-range evade check.
            if !self.naxx_handle_evade_out_of_home(guid) {
                return;
            }
        } else if self.threat_targets_sorted(guid).is_empty() {
            self.heigan_event_dance_end(guid);
        }
        // Fever.
        let due = {
            let Some(s) = self.heigan_state_mut(guid) else {
                return;
            };
            if s.fever_timer_ms < diff_ms {
                true
            } else {
                s.fever_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `DoCastAOE(SPELL_DECREPIT_FEVER)`.
            self.do_cast_spell_if_can(guid, HEIG_SPELL_DECREPIT_FEVER, CastTarget::SelfCast);
            let next = self.rng.urand(20_000, 25_000);
            if let Some(s) = self.heigan_state_mut(guid) {
                s.fever_timer_ms = next;
            }
        }
        // Dance.
        let due = {
            let Some(s) = self.heigan_state_mut(guid) else {
                return;
            };
            if s.dance_timer_ms < diff_ms {
                true
            } else {
                s.dance_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.heigan_event_start_dance(guid);
        }
        // Dance end (phase-gated one-shot).
        let dance_end_due = {
            let Some(s) = self.heigan_state_mut(guid) else {
                return;
            };
            if s.dance_end_pending && s.dance_end_timer_ms <= diff_ms {
                s.dance_end_pending = false;
                true
            } else {
                if s.dance_end_pending {
                    s.dance_end_timer_ms -= diff_ms;
                }
                false
            }
        };
        if dance_end_due {
            self.heigan_event_dance_end(guid);
        }
        // Erupt (10s fight / 3s dance).
        let due = {
            let Some(s) = self.heigan_state_mut(guid) else {
                return;
            };
            if s.erupt_timer_ms < diff_ms {
                true
            } else {
                s.erupt_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.heigan_update_eruption(guid);
            let dancing_now = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Heigan(s)) => Some(s.current_phase == HEIG_PHASE_DANCE),
                    _ => None,
                })
                .unwrap_or(false);
            if let Some(s) = self.heigan_state_mut(guid) {
                s.erupt_timer_ms = if dancing_now { 3000 } else { 10_000 };
            }
        }
        // Taunt.
        let due = {
            let Some(s) = self.heigan_state_mut(guid) else {
                return;
            };
            if s.taunt_timer_ms < diff_ms {
                true
            } else {
                s.taunt_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.heigan_event_taunt(guid);
        }
        // Door close (one-shot, 15s).
        let door_due = {
            let Some(s) = self.heigan_state_mut(guid) else {
                return;
            };
            if s.door_close_pending && s.door_close_timer_ms <= diff_ms {
                s.door_close_pending = false;
                true
            } else {
                if s.door_close_pending {
                    s.door_close_timer_ms -= diff_ms;
                }
                false
            }
        };
        if door_due {
            // Implemented (S19d, `boss_heigan.cpp:451`): entrance-door sync.
            self.heigan_sync_entry_door(IN_PROGRESS);
        }
        // Mana burn.
        let due = {
            let Some(s) = self.heigan_state_mut(guid) else {
                return;
            };
            if s.manaburn_timer_ms < diff_ms {
                true
            } else {
                s.manaburn_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.heigan_check_manausers(guid);
        }
        // Port player.
        let due = {
            let Some(s) = self.heigan_state_mut(guid) else {
                return;
            };
            if s.port_player_timer_ms < diff_ms {
                true
            } else {
                s.port_player_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.heigan_event_port_player(guid);
            if let Some(s) = self.heigan_state_mut(guid) {
                // Schedules a second wave at +48s on dance
                // end (single timer slot; repeats at 18s here).
                s.port_player_timer_ms = 18_000;
            }
        }
        // Kill-say cooldown.
        if let Some(s) = self.heigan_state_mut(guid) {
            s.kill_cooldown_ms = s.kill_cooldown_ms.saturating_sub(diff_ms);
        }
    }

    // ---- Shared kt_p1AddAI base ----
    // `ActualAttack` + the aggro latch shared by abom /
    // soldier / soulweaver.
    fn kt_p1_actual_attack(&mut self, guid: ObjectGuid, target: ObjectGuid) {
        self.add_threat(guid, target, 300.0);
        self.attack_start(guid, target);
        // Latch set by the caller (per-add state type).
    }

    #[allow(dead_code)] // dispatched (S19d)
    fn kt_p1_attack_start(&mut self, guid: ObjectGuid, who: ObjectGuid, has_aggroed: bool) -> bool {
        // Latch-attack (`boss_kelthuzad.cpp:176`): engaged
        // adds attack directly, else 2D proximity under
        // `ALCOVE_ADD_PULL_RADIUS` fires `ActualAttack`
        // (300 threat + attack).
        if has_aggroed {
            self.attack_start(guid, who);
            return true;
        }
        let close = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < KT_ALCOVE_ADD_PULL_RADIUS * KT_ALCOVE_ADD_PULL_RADIUS
            }
            _ => false,
        };
        if close {
            self.kt_p1_actual_attack(guid, who);
            true
        } else {
            false
        }
    }

    fn kt_p1_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
        has_aggroed: bool,
    ) {
        // Both arms delegate to the scripted base, which is
        // an empty virtual (`CreatureAI.h:66`), so a gated
        // no-op either way (`boss_kelthuzad.cpp:187`).
        if has_aggroed {
            return;
        }
        let close = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < KT_ALCOVE_ADD_PULL_RADIUS * KT_ALCOVE_ADD_PULL_RADIUS
            }
            _ => false,
        };
        if close && self.unit_hostile_to(guid, who) {
            // Empty base pull.
        }
    }

    #[allow(dead_code)] // dispatched (S19d)
    fn kt_p1_spell_hit(&mut self, guid: ObjectGuid, caster: ObjectGuid, has_aggroed: bool) -> bool {
        // Returns true when `ActualAttack` fired.
        if !has_aggroed && self.unit_is_alive(caster) {
            self.kt_p1_actual_attack(guid, caster);
            true
        } else {
            false
        }
    }

    // ---- boss_kelthuzad (`boss_kelthuzadAI`) ----
    pub(super) fn kelthuzad_reset(&mut self, guid: ObjectGuid) {
        let max_hp = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max_hp);
        self.remove_auras_due_to_spell(guid, KT_SPELL_VISUAL_CHANNEL);
        // `SetFlag(IMMUNE_TO_PLAYER | NOT_SELECTABLE)`.
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | KT_UNIT_FLAG_IMMUNE_TO_PLAYER | KT_UNIT_FLAG_NOT_SELECTABLE,
        );
        if let Some(s) = self.kelthuzad_state_mut(guid) {
            s.enrage_timer_ms = 1_140_000;
            s.num_skeletons = 0;
            s.abom_spawn_idx = 0;
            s.soul_spawn_idx = 0;
            s.p3_started = false;
            s.num_summoned_guardians = 0;
            s.time_since_last_frost_blast_ms = 0;
            s.time_since_last_shadow_fissure_ms = 0;
            s.time_since_last_ae_frost_bolt_ms = 0;
            s.kill_say_timer_ms = 0;
            s.has_put_in_combat = false;
        }
        // `EvadeAllGuardians`: every guardian shares the
        // summon entry, so an entry scan replaces the guid vector.
        self.evade_all_guardians(KT_NPC_GUARDIAN);
        // NOTE: pull-portal `SummonGameObject` + scale 2 + map re-add
        // needs GO spawn/scale helpers — named remainder, owned by the
        // Naxx (KT) lane.
    }

    #[allow(clippy::unused_self)]
    pub(super) fn kelthuzad_attack_start(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Gated while immune-flagged (; gate unmodeled; routed via
        // `creature_script_attack_start`).
        let _ = guid;
    }

    pub(super) fn kelthuzad_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let ready = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Kelthuzad(s)) => Some(s.kill_say_timer_ms == 0),
                _ => None,
            })
            .unwrap_or(false);
        if ready {
            let say = if self.rng.urand(0, 1) == 0 {
                KT_SAY_SLAY1
            } else {
                KT_EMOTE_SLAY
            };
            self.do_script_text(say, guid, None, -1);
            if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.kill_say_timer_ms = 5000;
            }
        }
    }

    pub(super) fn kelthuzad_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(KT_SAY_DEATH, guid, None, -1);
        self.instance_set_data(NAX_TYPE_KELTHUZAD, DONE);
        // `EvadeAllGuardians`.
        self.evade_all_guardians(KT_NPC_GUARDIAN);
    }

    pub(super) fn kelthuzad_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_KELTHUZAD, NAX_NOT_STARTED);
        // Narrowed (S16, instance-GO lane): `ToggleKelThuzadWindows(false)`
        // x2 is instance GO machinery, owned by the Naxx (KT) lane.
        // `DespawnAllIntroCreatures` + `EvadeAllGuardians`.
        self.kelthuzad_despawn_all_intro_creatures(guid);
        self.evade_all_guardians(KT_NPC_GUARDIAN);
    }

    #[allow(dead_code)] // dispatched (S19d)
    pub(crate) fn kelthuzad_start_encounter(&mut self, guid: ObjectGuid) {
        // Called from the KT areatrigger.
        // dispatched (S19d) (not a CreatureAI hook).
        // Narrowed (S16, instance-GO lane): `ToggleKelThuzadWindows(false)`,
        // `DoUseDoorOrButton(pullPortalGuid)`, `SummonGameObject`
        // portal + scale + map re-add, `SetHomePosition` /
        // `SetWanderDistance` on intro adds.
        self.instance_set_data(NAX_TYPE_KELTHUZAD, IN_PROGRESS);
        self.do_script_text(KT_SAY_SUMMON_MINIONS, guid, None, -1);
        // `DoCastAOE(SPELL_VISUAL_CHANNEL)`.
        self.do_cast_spell_if_can(guid, KT_SPELL_VISUAL_CHANNEL, CastTarget::SelfCast);
        // Narrowed (S16, encounter-data remainder): the p1 pre-spawn
        // of 10 skeletons per alcove + abom/soulweaver positions;
        // the wave schedules below spawn the same entries through
        // `kelthuzad_spawn_and_send_p1_creature` and record into
        // `p1_adds`, so the fight composition converges.
        if let Some(s) = self.kelthuzad_state_mut(guid) {
            s.p1_timer_ms = 320_000;
            s.skeleton_timer_ms = 20_000;
            s.has_put_in_combat = false;
        }
    }

    #[allow(clippy::approx_constant)]
    fn kelthuzad_spawn_and_send_p1_creature(&mut self, guid: ObjectGuid, entry: u32) -> bool {
        // Targets a random player (`SelectAttackingTarget(RANDOM, 0,
        // nullptr, SELECT_FLAG_PLAYER)`).
        let Some(target) = self.select_attacking_target(guid, 0, 0, 0x002) else {
            return false;
        };
        let alcove = KT_ALCOVES[usize::try_from(self.rng.urand(0, 6)).unwrap_or(0)];
        // `spawnAng = 3.14 + target->GetAngle(spawnLoc)`.
        let ang = match self.unit_position(target) {
            Some(tp) => 3.14 + (alcove[1] - tp.y).atan2(alcove[0] - tp.x),
            None => 0.0,
        };
        if let Some(add) = self.summon_creature(
            entry,
            Position::new(alcove[0], alcove[1], KT_ALCOVE_Z, ang),
            guid,
            KT_TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
            1000,
        ) {
            // P1-add engage (`boss_kelthuzad.cpp`, `kt_p1AddAI` latch,
            // S16): the add zones into combat and actually attacks
            // the wave target; the guid rides `p1_adds` for the
            // intro-creature despawn sweep.
            if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.p1_adds.push(add);
            }
            self.set_in_combat_with_zone(add);
            self.attack_start(add, target);
            true
        } else {
            false
        }
    }

    fn kelthuzad_despawn_all_intro_creatures(&mut self, guid: ObjectGuid) {
        let adds = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Kelthuzad(s)) => Some(s.p1_adds.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for a in adds {
            if self.creatures.contains_key(&a) {
                self.despawn_creature_now(a, 0);
            }
        }
        if let Some(s) = self.kelthuzad_state_mut(guid) {
            s.p1_adds.clear();
        }
    }

    #[allow(clippy::too_many_lines)]
    fn kelthuzad_update_p1(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.instance_get_data(NAX_TYPE_KELTHUZAD) != Some(IN_PROGRESS) {
            return;
        }
        // p1 countdown (int ms).
        let step = i32::try_from(diff_ms).unwrap_or(i32::MAX);
        if let Some(s) = self.kelthuzad_state_mut(guid) {
            s.p1_timer_ms = s.p1_timer_ms.saturating_sub(step);
        }
        // 20s combat latch (`EVENT_HAS_PUT_IN_COMBAT`).
        let elapsed = 320_000i32
            - self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Kelthuzad(s)) => Some(s.p1_timer_ms),
                    _ => None,
                })
                .unwrap_or(320_000);
        let unlatched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Kelthuzad(s)) => Some(!s.has_put_in_combat),
                _ => None,
            })
            .unwrap_or(false);
        if unlatched && elapsed >= 20_000 {
            self.set_in_combat_with_zone(guid);
            if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.has_put_in_combat = true;
            }
        }
        // `elapsed` (computed above) drives the array schedules.
        // Despawn portal (7s one-shot); has_put_in_combat (20s).
        // Narrowed (S16, instance-GO lane): GO portal delete
        // (`GetGameObject(pullPortalGuid)->Delete`).
        // Skeleton wave (120 cap, 3750-25*n floor 2000).
        let (num_skel, skel_due) = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
                return;
            };
            if s.skeleton_timer_ms < diff_ms {
                (s.num_skeletons, true)
            } else {
                s.skeleton_timer_ms -= diff_ms;
                (s.num_skeletons, false)
            }
        };
        if skel_due && num_skel < 120 {
            if self.kelthuzad_spawn_and_send_p1_creature(guid, KT_NPC_SOLDIER_FROZEN) {
                let next = (3750u32.saturating_sub(25 * num_skel)).max(2000);
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.skeleton_timer_ms = next;
                    s.num_skeletons += 1;
                }
            } else if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.skeleton_timer_ms = 100;
            }
        }
        // Abomination / soulweaver array schedules.
        let abom_due = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
                return;
            };
            if s.abom_spawn_idx < KT_ABOMINATION_SPAWN_MS.len()
                && i64::from(elapsed) >= i64::from(KT_ABOMINATION_SPAWN_MS[s.abom_spawn_idx])
            {
                s.abom_spawn_idx += 1;
                true
            } else {
                false
            }
        };
        if abom_due {
            self.kelthuzad_spawn_and_send_p1_creature(guid, KT_NPC_UNSTOPPABLE_ABOM);
        }
        let soul_due = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
                return;
            };
            if s.soul_spawn_idx < KT_SOULWEAVER_SPAWN_MS.len()
                && i64::from(elapsed) >= i64::from(KT_SOULWEAVER_SPAWN_MS[s.soul_spawn_idx])
            {
                s.soul_spawn_idx += 1;
                true
            } else {
                false
            }
        };
        if soul_due {
            self.kelthuzad_spawn_and_send_p1_creature(guid, KT_NPC_SOUL_WEAVER);
        }
        // Phase-two intro at 320s (`EVENT_PHASE_TWO_INTRO`,
        // 5min20s; p1_timer expiry stands in for it here).
        let intro_due = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Kelthuzad(s)) => Some(s.p1_timer_ms <= 0),
                _ => None,
            })
            .unwrap_or(false);
        if intro_due {
            let say = match self.rng.urand(0, 2) {
                0 => KT_SAY_AGGRO1,
                1 => KT_SAY_AGGRO2,
                _ => KT_SAY_AGGRO3,
            };
            self.do_script_text(say, guid, None, -1);
            self.remove_auras_due_to_spell(guid, KT_SPELL_VISUAL_CHANNEL);
            self.kelthuzad_despawn_all_intro_creatures(guid);
            if let Some(s) = self.kelthuzad_state_mut(guid) {
                // Engage timers. NOTE: waits
                // 15s (`EVENT_PHASE_TWO_START`) before engaging;
                // collapsed here (recorded deviation, S19d,
                // `boss_kelthuzad.cpp:505-529`).
                s.frostbolt_timer_ms = 10_000;
                s.shadow_fissure_timer_ms = 14_000;
                s.detonate_mana_timer_ms = 20_000;
                s.frostbolt_volley_timer_ms = 30_000;
                s.frost_blast_timer_ms = 50_000;
                s.chains_timer_ms = 60_000;
            }
            self.remove_auras_due_to_spell(guid, KT_SPELL_VISUAL_CHANNEL);
            // Engage : clear immune
            // flags, zone combat, nearest attack.
            let _ = self.object_remove_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                KT_UNIT_FLAG_IMMUNE_TO_PLAYER | KT_UNIT_FLAG_NOT_SELECTABLE,
            );
            self.interrupt_non_melee_spells(guid, true, 0);
            self.do_reset_threat(guid);
            self.set_in_combat_with_zone(guid);
            if let Some(near) = self.select_attacking_target(guid, 3, 0, 0x100) {
                self.attack_start(guid, near);
            }
        }
    }

    fn kelthuzad_do_chains(&mut self, guid: ObjectGuid) {
        if self.do_cast_spell_if_can(guid, KT_SPELL_CHAINS_OF_KELTHUZAD, CastTarget::SelfCast) {
            self.do_reset_threat(guid);
            let say = if self.rng.urand(0, 1) == 0 {
                KT_SAY_CHAIN1
            } else {
                KT_SAY_CHAIN2
            };
            self.do_script_text(say, guid, None, -1);
            let next = self.rng.urand(60_000, 75_000);
            if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.chains_timer_ms = next;
            }
        } else if let Some(s) = self.kelthuzad_state_mut(guid) {
            s.chains_timer_ms = 2000;
        }
    }

    #[allow(clippy::too_many_lines)]
    fn kelthuzad_update_p2p3(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if let Some(s) = self.kelthuzad_state_mut(guid) {
            s.time_since_last_frost_blast_ms =
                s.time_since_last_frost_blast_ms.saturating_add(diff_ms);
            s.time_since_last_shadow_fissure_ms =
                s.time_since_last_shadow_fissure_ms.saturating_add(diff_ms);
            s.time_since_last_ae_frost_bolt_ms =
                s.time_since_last_ae_frost_bolt_ms.saturating_add(diff_ms);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Phase 3 at 40%.
        let p3 = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Kelthuzad(s)) => Some(s.p3_started),
                _ => None,
            })
            .unwrap_or(true);
        if !p3 && self.creature_health_percent(guid) < 40.0 {
            self.do_script_text(KT_SAY_REQUEST_AID, guid, None, -1);
            // Recorded deviation (S19d, `boss_kelthuzad.cpp:581,591`): the
            // instance lich-king say (`DoOrSimulateScriptTextForThisInstance`)
            // + `ToggleKelThuzadWindows(true)` are unmodeled (no instance
            // script-text / window-toggle seam); the supported behavior keeps
            // the request-aid say, the phase-3 latch, and the guardian
            // summons.
            if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.p3_started = true;
                s.summon_guardian_timer_ms = 5000;
                s.summon_guardian_pending = true;
            }
        }
        // Guardian summon (5 total, 7s apart).
        let guardian_due = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
                return;
            };
            if s.summon_guardian_pending && s.summon_guardian_timer_ms <= diff_ms {
                s.summon_guardian_pending = s.num_summoned_guardians + 1 < 5;
                s.summon_guardian_timer_ms = 7000;
                true
            } else {
                if s.summon_guardian_pending {
                    s.summon_guardian_timer_ms -= diff_ms;
                }
                false
            }
        };
        if guardian_due {
            let portal_idx = usize::try_from(self.rng.urand(0, 3)).unwrap_or(0);
            let pos = KT_WINDOW_PORTALS[portal_idx];
            let summoned = self.summon_creature(
                KT_NPC_GUARDIAN,
                Position::new(pos[0], pos[1], KT_ALCOVE_Z, 0.0),
                guid,
                KT_TEMPSUMMON_MANUAL_DESPAWN,
                0,
            );
            // NOTE: the records `(guid, portalIndex)` into `guardians`
            // for `EvadeAllGuardians`; the port evades by summon-entry
            // scan (`evade_all_guardians`) instead, so no guid vector is
            // needed.
            if let Some(add) = summoned {
                self.set_in_combat_with_zone(add);
                if let Some(t) = self.select_random_hostile(guid) {
                    self.attack_start(add, t);
                }
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.num_summoned_guardians += 1;
                    s.summon_guardian_pending = s.num_summoned_guardians < 5;
                }
            } else if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.summon_guardian_timer_ms = 100;
                s.summon_guardian_pending = true;
            }
        }
        // Frostbolt Volley (5s gaps from blast/fissure).
        let fb_ok = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Kelthuzad(s)) => Some((
                    s.time_since_last_frost_blast_ms,
                    s.time_since_last_shadow_fissure_ms,
                )),
                _ => None,
            })
            .unwrap_or((0, 0));
        let volley_due = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
                return;
            };
            if s.frostbolt_volley_timer_ms < diff_ms {
                true
            } else {
                s.frostbolt_volley_timer_ms -= diff_ms;
                false
            }
        };
        if volley_due {
            if fb_ok.0 < 5000 {
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.frostbolt_volley_timer_ms = 5000 - fb_ok.0;
                }
            } else if fb_ok.1 < 5000 {
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.frostbolt_volley_timer_ms = 5000 - fb_ok.1;
                }
            } else if self.do_cast_spell_if_can(
                guid,
                KT_SPELL_FROST_BOLT_NOVA,
                CastTarget::SelfCast,
            ) {
                let next = self.rng.urand(15_000, 17_000);
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.frostbolt_volley_timer_ms = next;
                    s.time_since_last_ae_frost_bolt_ms = 0;
                }
            } else if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.frostbolt_volley_timer_ms = 1000;
            }
        }
        // Frost Blast (random non-tank target).
        let blast_due = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
                return;
            };
            if s.frost_blast_timer_ms < diff_ms {
                true
            } else {
                s.frost_blast_timer_ms -= diff_ms;
                false
            }
        };
        if blast_due {
            let gates = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Kelthuzad(s)) => Some((
                        s.time_since_last_shadow_fissure_ms,
                        s.time_since_last_ae_frost_bolt_ms,
                    )),
                    _ => None,
                })
                .unwrap_or((0, 0));
            if gates.0 < 5000 {
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.frost_blast_timer_ms = 5000 - gates.0;
                }
            } else if gates.1 < 8000 {
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.frost_blast_timer_ms = 8000 - gates.1;
                }
            } else if self.bot_casting_spell(guid).is_some() {
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.frost_blast_timer_ms = 1000;
                }
            } else {
                // Random non-tank pick
                // (`boss_kelthuzad.cpp:658`: `RANDOM, 1`).
                if let Some(t) = self.select_attacking_target(guid, 0, 1, 0x100) {
                    if self.do_cast_spell_if_can(guid, KT_SPELL_FROST_BLAST, CastTarget::Unit(t)) {
                        let next = self.rng.urand(30_000, 60_000);
                        if let Some(s) = self.kelthuzad_state_mut(guid) {
                            s.frost_blast_timer_ms = next;
                            s.time_since_last_frost_blast_ms = 0;
                        }
                        if self.rng.urand(0, 1) == 1 {
                            self.do_script_text(KT_SAY_FROST_BLAST, guid, None, -1);
                        }
                    } else if let Some(s) = self.kelthuzad_state_mut(guid) {
                        s.frost_blast_timer_ms = 1000;
                    }
                } else if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.frost_blast_timer_ms = 1000;
                }
            }
        }
        // Frostbolt.
        let due = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
                return;
            };
            if s.frostbolt_timer_ms < diff_ms {
                true
            } else {
                s.frostbolt_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let roll_13 = self.rng.urand(5000, 7000);
            if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.frostbolt_timer_ms = roll_13;
            }
            self.do_cast_spell_if_can(guid, KT_SPELL_FROST_BOLT, CastTarget::Unit(victim));
        }
        // Shadow Fissure.
        let fissure_due = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
                return;
            };
            if s.shadow_fissure_timer_ms < diff_ms {
                true
            } else {
                s.shadow_fissure_timer_ms -= diff_ms;
                false
            }
        };
        if fissure_due {
            let gates = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Kelthuzad(s)) => Some((
                        s.time_since_last_frost_blast_ms,
                        s.time_since_last_ae_frost_bolt_ms,
                    )),
                    _ => None,
                })
                .unwrap_or((0, 0));
            if gates.0 < 5000 {
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.shadow_fissure_timer_ms = 5000 - gates.0;
                }
            } else if gates.1 < 8000 {
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.shadow_fissure_timer_ms = 8000 - gates.1;
                }
            } else if self.bot_casting_spell(guid).is_some() {
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.shadow_fissure_timer_ms = 2000;
                }
            } else if let Some(t) = self.select_random_hostile(guid) {
                if self.do_cast_spell_if_can(guid, KT_SPELL_SHADOW_FISSURE, CastTarget::Unit(t)) {
                    let next = self.rng.urand(10_000, 20_000);
                    if let Some(s) = self.kelthuzad_state_mut(guid) {
                        s.shadow_fissure_timer_ms = next;
                        s.time_since_last_shadow_fissure_ms = 0;
                    }
                } else if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.shadow_fissure_timer_ms = 1000;
                }
            } else if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.shadow_fissure_timer_ms = 1000;
            }
        }
        // Detonate Mana (mana users only).
        let due = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
                return;
            };
            if s.detonate_mana_timer_ms < diff_ms {
                true
            } else {
                s.detonate_mana_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.bot_casting_spell(guid).is_some() {
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.detonate_mana_timer_ms = 2000;
                }
            } else {
                let roll_12 = self.rng.urand(20_000, 25_000);
                if let Some(s) = self.kelthuzad_state_mut(guid) {
                    s.detonate_mana_timer_ms = roll_12;
                }
                // Targets a random mana-user player
                // (`SELECT_FLAG_POWER_MANA |
                // SELECT_FLAG_PLAYER`).
                if let Some(t) = self.select_attacking_target_for_spell(
                    guid,
                    0,
                    0,
                    Some(KT_SPELL_MANA_DETONATION),
                    0x004 | 0x002,
                ) {
                    if self.do_cast_spell_if_can(
                        guid,
                        KT_SPELL_MANA_DETONATION,
                        CastTarget::Unit(t),
                    ) && self.rng.urand(0, 1) == 1
                    {
                        self.do_script_text(KT_SAY_SPECIAL1_MANA_DET, guid, None, -1);
                    }
                }
            }
        }
        // Chains.
        let due = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
                return;
            };
            if s.chains_timer_ms < diff_ms {
                true
            } else {
                s.chains_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.kelthuzad_do_chains(guid);
        }
    }

    pub(super) fn kelthuzad_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let immune = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS)
            & KT_UNIT_FLAG_IMMUNE_TO_PLAYER
            != 0;
        if self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Kelthuzad(s)) => Some(s.has_put_in_combat),
                _ => None,
            })
            .unwrap_or(false)
        {
            // Head-alive check (`boss_kelthuzad.cpp:313`):
            // alive non-GM players in 75yd get threat and
            // combat on both sides; the encounter idles while
            // nobody is near.
            let me = self.unit_position(guid).unwrap_or_default();
            for p in self.players.keys().copied().collect::<Vec<_>>() {
                if !self.unit_is_alive(p) || self.player_is_game_master(p) {
                    continue;
                }
                if self
                    .unit_position(p)
                    .is_some_and(|pp| crate::visibility::dist3d(me, pp) <= 75.0)
                {
                    self.add_threat(guid, p, 0.0);
                    self.set_in_combat_flag(guid, true);
                    self.set_in_combat_flag(p, true);
                }
            }
            if (!immune || self.threat_targets_sorted(guid).is_empty())
                && self.script_combat_drive(guid, true).is_none()
            {
                return;
            }
        }
        if self.instance_get_data(NAX_TYPE_KELTHUZAD) != Some(IN_PROGRESS) {
            return;
        }
        if let Some(s) = self.kelthuzad_state_mut(guid) {
            s.kill_say_timer_ms = s.kill_say_timer_ms.saturating_sub(diff_ms);
        }
        // Enrage (19min; recast at 300s).
        let due = {
            let Some(s) = self.kelthuzad_state_mut(guid) else {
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
            self.do_cast_spell_if_can(guid, KT_SPELL_BERSERK, CastTarget::SelfCast);
            if let Some(s) = self.kelthuzad_state_mut(guid) {
                s.enrage_timer_ms = 300_000;
            }
        }
        if immune {
            self.kelthuzad_update_p1(guid, diff_ms);
        } else {
            // Home-range evade check.
            if !self.naxx_handle_evade_out_of_home(guid) {
                return;
            }
            self.kelthuzad_update_p2p3(guid, diff_ms);
        }
    }

    // ---- mob_abomAI ----
    pub(super) fn kt_abom_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.kt_abom_state_mut(guid) {
            s.has_aggroed = false;
            s.mortal_wound_timer_ms = 7500;
        }
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_MAXHEALTH), 90_000);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), 90_000);
    }

    pub(super) fn kt_abom_attack_start(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let latched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KtAbom(s)) => Some(s.has_aggroed),
                _ => None,
            })
            .unwrap_or(false);
        if self.kt_p1_attack_start(guid, who, latched) {
            if let Some(s) = self.kt_abom_state_mut(guid) {
                s.has_aggroed = true;
            }
        }
    }

    pub(super) fn kt_abom_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let latched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KtAbom(s)) => Some(s.has_aggroed),
                _ => None,
            })
            .unwrap_or(false);
        self.kt_p1_move_in_line_of_sight(guid, who, latched);
    }

    pub(super) fn kt_abom_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        _spell_id: u32,
    ) {
        let latched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KtAbom(s)) => Some(s.has_aggroed),
                _ => None,
            })
            .unwrap_or(true);
        if self.kt_p1_spell_hit(guid, caster, latched) {
            if let Some(s) = self.kt_abom_state_mut(guid) {
                s.has_aggroed = true;
            }
        }
    }

    pub(super) fn kt_abom_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Mortal Wound needs melee-auto-attack reach.
        let due = {
            let Some(s) = self.kt_abom_state_mut(guid) else {
                return;
            };
            if s.mortal_wound_timer_ms < diff_ms {
                true
            } else {
                s.mortal_wound_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.can_reach_melee(guid, victim)
            && self.do_cast_spell_if_can(guid, KT_SPELL_MORTAL_WOUND, CastTarget::Unit(victim))
        {
            if let Some(s) = self.kt_abom_state_mut(guid) {
                s.mortal_wound_timer_ms = 7500;
            }
        }
    }

    // ---- mob_soldierAI ----
    pub(super) fn kt_soldier_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.kt_soldier_state_mut(guid) {
            s.has_aggroed = false;
        }
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_MAXHEALTH), 2000);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), 2000);
    }

    pub(super) fn kt_soldier_attack_start(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let latched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KtSoldier(s)) => Some(s.has_aggroed),
                _ => None,
            })
            .unwrap_or(false);
        if self.kt_p1_attack_start(guid, who, latched) {
            if let Some(s) = self.kt_soldier_state_mut(guid) {
                s.has_aggroed = true;
            }
        }
    }

    pub(super) fn kt_soldier_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let latched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KtSoldier(s)) => Some(s.has_aggroed),
                _ => None,
            })
            .unwrap_or(false);
        self.kt_p1_move_in_line_of_sight(guid, who, latched);
    }

    pub(super) fn kt_soldier_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        _spell_id: u32,
    ) {
        let latched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KtSoldier(s)) => Some(s.has_aggroed),
                _ => None,
            })
            .unwrap_or(true);
        if self.kt_p1_spell_hit(guid, caster, latched) {
            if let Some(s) = self.kt_soldier_state_mut(guid) {
                s.has_aggroed = true;
            }
        }
    }

    pub(super) fn kt_soldier_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Melee-range re-target: when the victim leaves
        // melee-auto-attack reach, stick the nearest unit in
        // reach instead.
        if self.can_reach_melee(guid, victim) {
            return;
        }
        let me = self.unit_position(guid).unwrap_or_default();
        let mut best: Option<(ObjectGuid, f32)> = None;
        for t in self.threat_targets_sorted(guid) {
            if !self.unit_is_alive(t) || !self.can_reach_melee(guid, t) {
                continue;
            }
            if let Some(tp) = self.unit_position(t) {
                let d = crate::visibility::dist3d(me, tp);
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((t, d));
                }
            }
        }
        if let Some((target, _)) = best {
            self.attack_start(guid, target);
        }
        let _ = diff_ms;
    }

    // ---- mob_soulweaverAI ----
    pub(super) fn kt_soulweaver_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.kt_soulweaver_state_mut(guid) {
            s.has_aggroed = false;
        }
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_MAXHEALTH), 70_000);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), 70_000);
    }

    pub(super) fn kt_soulweaver_attack_start(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let latched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KtSoulweaver(s)) => Some(s.has_aggroed),
                _ => None,
            })
            .unwrap_or(false);
        if self.kt_p1_attack_start(guid, who, latched) {
            if let Some(s) = self.kt_soulweaver_state_mut(guid) {
                s.has_aggroed = true;
            }
        }
    }

    pub(super) fn kt_soulweaver_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        let latched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KtSoulweaver(s)) => Some(s.has_aggroed),
                _ => None,
            })
            .unwrap_or(false);
        self.kt_p1_move_in_line_of_sight(guid, who, latched);
    }

    pub(super) fn kt_soulweaver_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        _spell_id: u32,
    ) {
        let latched = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KtSoulweaver(s)) => Some(s.has_aggroed),
                _ => None,
            })
            .unwrap_or(true);
        if self.kt_p1_spell_hit(guid, caster, latched) {
            if let Some(s) = self.kt_soulweaver_state_mut(guid) {
                s.has_aggroed = true;
            }
        }
    }

    pub(super) fn kt_soulweaver_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Same nearest-reach re-target as soldier.
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = victim;
        let _ = diff_ms;
        // NOTE: `has_hit_someone` is write-only; dropped.
    }

    // ---- mob_guardian_icecrownAI ----
    pub(super) fn kt_guardian_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.kt_guardian_state_mut(guid) {
            s.blood_tap_timer_ms = 15_000;
        }
        let _ = guid;
    }

    pub(super) fn kt_guardian_just_reached_home(&mut self, guid: ObjectGuid) {
        // `DeleteLater` on reaching home.
        self.despawn_creature_now(guid, 0);
    }

    pub(super) fn kt_guardian_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        // Shackle release above 3 shackled guardians.
        match spell_id {
            KT_SHACKLE_1 | KT_SHACKLE_2 | KT_SHACKLE_3 => {}
            _ => return,
        }
        let me = self.unit_position(guid).unwrap_or_default();
        let mut shackled: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != KT_NPC_GUARDIAN {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 130.0 * 130.0
                    && (self.unit_has_aura(*g, KT_SHACKLE_1)
                        || self.unit_has_aura(*g, KT_SHACKLE_2)
                        || self.unit_has_aura(*g, KT_SHACKLE_3))
                {
                    shackled.push(*g);
                }
            }
        }
        if shackled.len() > 3 {
            if let Some(kt) = self.find_creature_by_entry(NAX_NPC_KELTHUZAD) {
                self.do_script_text(KT_SAY_SPECIAL2_DISPELL, kt, None, -1);
            }
            for g in shackled {
                self.remove_auras_due_to_spell(g, KT_SHACKLE_1);
                self.remove_auras_due_to_spell(g, KT_SHACKLE_2);
                self.remove_auras_due_to_spell(g, KT_SHACKLE_3);
            }
        }
    }

    pub(super) fn kt_guardian_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.kt_guardian_state_mut(guid) else {
                return;
            };
            if s.blood_tap_timer_ms < diff_ms {
                true
            } else {
                s.blood_tap_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, KT_SPELL_BLOOD_TAP, CastTarget::Unit(victim)) {
            if let Some(s) = self.kt_guardian_state_mut(guid) {
                s.blood_tap_timer_ms = 15_000;
            }
        }
    }

    // ---- mob_shadow_fissureAI ----
    // Aggro/AttackStart/MoveInLineOfSight are noops.
    pub(super) fn kt_shadow_fissure_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.kt_shadow_fissure_state_mut(guid) {
            s.timer_ms = 3000;
            s.have_casted = false;
        }
        let _ = guid;
    }

    pub(super) fn kt_shadow_fissure_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let done = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KtShadowFissure(s)) => Some(s.have_casted),
                _ => None,
            })
            .unwrap_or(true);
        if done {
            return;
        }
        let due = {
            let Some(s) = self.kt_shadow_fissure_state_mut(guid) else {
                return;
            };
            if s.timer_ms < diff_ms {
                true
            } else {
                s.timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `CastSpell(m_creature, SPELL_VOID_BLAST, true)` +
            // `ForcedDespawn(2250)`.
            self.do_cast_spell_if_can(guid, KT_SPELL_VOID_BLAST, CastTarget::SelfCast);
            if let Some(s) = self.kt_shadow_fissure_state_mut(guid) {
                s.have_casted = true;
            }
            self.despawn_creature_now(guid, 2);
        }
    }

    // ---- boss_loatheb (`boss_loathebAI`) ----
    pub(super) fn loatheb_reset(&mut self, guid: ObjectGuid) {
        // Ctor stalk/sport rolls run here per the
        // house RNG-in-reset pattern (deviation noted).
        let rand_loc = usize::try_from(self.rng.urand(0, 1)).unwrap_or(0);
        let loc = LOAT_SPORE_LOCS[rand_loc];
        let mut timers = [0u32; 6];
        for t in &mut timers {
            *t = self.rng.urand(0, 10_000);
        }
        let mut locs: Vec<u8> = Vec::new();
        for i in 0..LOAT_MAX_STALKS_UP {
            locs.push(u8::try_from(i).unwrap_or(u8::MAX));
        }
        if let Some(s) = self.loatheb_state_mut(guid) {
            s.summon_timer_ms = 0;
            s.corrupted_mind_timer_ms = 0;
            s.poison_aura_timer_ms = 0;
            s.inevitable_doom_timer_ms = 0;
            s.remove_curse_timer_ms = 0;
            s.num_dooms = 0;
            s.spore_loc = loc;
            s.stalk_timer_ms = timers;
            s.stalk_state = [0; 6];
            s.stalk_guid = [ObjectGuid::EMPTY; 6];
            s.stalk_index = [0; 6];
            s.available_eye_locs = locs;
        }
        let _ = guid;
    }

    pub(super) fn loatheb_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if let Some(s) = self.loatheb_state_mut(guid) {
            s.num_dooms = 0;
            s.summon_timer_ms = 13_000;
            s.corrupted_mind_timer_ms = 5000;
            s.poison_aura_timer_ms = 5000;
            s.inevitable_doom_timer_ms = 120_000;
            s.remove_curse_timer_ms = 5000;
        }
        self.instance_set_data(NAX_TYPE_LOATHEB, IN_PROGRESS);
        let _ = guid;
    }

    pub(super) fn loatheb_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_LOATHEB, DONE);
        let _ = guid;
    }

    pub(super) fn loatheb_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_LOATHEB, NAX_FAIL);
        let _ = guid;
    }

    pub(super) fn loatheb_enter_evade(&mut self, guid: ObjectGuid) {
        // Despawn spores + strip fungal bloom, then base
        // (dispatcher calls reset after this).
        let spores = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Loatheb(s)) => Some(s.spore_guids.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for spore in spores {
            if self.creatures.contains_key(&spore) {
                self.despawn_creature_now(spore, 0);
            }
        }
        if let Some(s) = self.loatheb_state_mut(guid) {
            s.spore_guids.clear();
        }
        // Implemented in part (S19d, `boss_loatheb.cpp:279-282`): strip
        // `SPELL_FUNGAL_BLOOM` from all alive players. Recorded deviation:
        // the `MAX_VISIBILITY_DISTANCE` range gate is unmodeled (no
        // visibility-distance const in this lane); the supported behavior
        // strips map-wide.
        for player in self.players.keys().copied().collect::<Vec<_>>() {
            if self.unit_is_alive(player) {
                self.cancel_aura(player, LOAT_SPELL_FUNGAL_BLOOM);
            }
        }
    }

    fn loatheb_whack_a_stalk(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Eye-stalk rotation : 6 slots, COOLDOWN
        // (0) / UP (1) in `stalk_state`.
        for slot in 0..LOAT_MAX_STALKS_UP {
            let (timer, state) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Loatheb(s)) => {
                        Some((s.stalk_timer_ms[slot], s.stalk_state[slot]))
                    }
                    _ => None,
                })
                .unwrap_or((0, 0));
            // Decrements then compares `< diff`;
            // `<=` keeps the cadence.
            let fire = timer <= diff_ms;
            let next_timer = timer.saturating_sub(diff_ms);
            if let Some(s) = self.loatheb_state_mut(guid) {
                s.stalk_timer_ms[slot] = next_timer;
            }
            if state == 0 {
                // COOLDOWN: summon a new eye.
                if !fire {
                    continue;
                }
                let avail = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Loatheb(s)) => Some(s.available_eye_locs.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                if avail.is_empty() {
                    continue;
                }
                let pick = self
                    .rng
                    .urand(0, u32::try_from(avail.len()).unwrap_or(1).saturating_sub(1))
                    as usize;
                let eye_idx = avail[pick];
                let pos = NAX_EYE_STALK_POSITIONS[eye_idx as usize];
                let summoned = self.summon_creature(
                    LOAT_NPC_EYE_STALK,
                    Position::new(pos[0], pos[1], pos[2], pos[3]),
                    guid,
                    LOAT_TEMPSUMMON_CORPSE_TIMED_DESPAWN,
                    5000,
                );
                if let Some(stalk) = summoned {
                    let roll_11 = self.rng.urand(15_000, 20_000);
                    if let Some(s) = self.loatheb_state_mut(guid) {
                        s.available_eye_locs.remove(pick);
                        s.stalk_index[slot] = eye_idx;
                        s.stalk_guid[slot] = stalk;
                        s.stalk_state[slot] = 1;
                        s.stalk_timer_ms[slot] = roll_11;
                    }
                }
            } else {
                // UP: unsummon when expired and idle.
                if !fire {
                    continue;
                }
                let stalk_guid = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Loatheb(s)) => Some(s.stalk_guid[slot]),
                        _ => None,
                    })
                    .unwrap_or(ObjectGuid::EMPTY);
                if !self.creatures.contains_key(&stalk_guid) {
                    continue;
                }
                // `WhackAStalk` UP arm (`boss_loatheb.cpp:339-356`): skip the
                // unsummon while the stalk is casting
                // (`IsNonMeleeSpellCasted`), else latch `have_submerged`
                // on the stalk AI and `UnSummon(1100)` (delayed, in ms).
                if !self.unit_is_alive(stalk_guid) || self.bot_casting_spell(stalk_guid).is_none() {
                    if let Some(s) = self.eye_stalk_state_mut(stalk_guid) {
                        s.have_submerged = true;
                    }
                    self.despawn_creature_after(stalk_guid, 1_100, u32::MAX);
                    // Stalk Despawned replies via
                    // `loatheb_summoned_creature_despawn`.
                }
            }
        }
    }
    pub(super) fn loatheb_summoned_creature_despawn(
        &mut self,
        guid: ObjectGuid,
        despawned: ObjectGuid,
    ) {
        // Eye-stalk despawn bookkeeping.
        // dispatched (S19d). Integrator: gate on the
        // despawned `NPC_EyeStalk` entry at the dispatch site.
        for slot in 0..LOAT_MAX_STALKS_UP {
            let matches = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Loatheb(s)) => Some(s.stalk_guid[slot] == despawned),
                    _ => None,
                })
                .unwrap_or(false);
            if matches {
                let roll_10 = self.rng.urand(1000, 5000);
                if let Some(s) = self.loatheb_state_mut(guid) {
                    if s.stalk_state[slot] != 0 {
                        s.stalk_state[slot] = 0;
                        s.stalk_timer_ms[slot] = roll_10;
                    }
                    s.stalk_guid[slot] = ObjectGuid::EMPTY;
                    s.available_eye_locs.push(s.stalk_index[slot]);
                }
                break;
            }
        }
    }
    pub(super) fn loatheb_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        // Killed stalks take +20s extra cooldown.
        // dispatched (S19d) (integrator: gate on EyeStalk entry).
        for slot in 0..LOAT_MAX_STALKS_UP {
            let matches = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Loatheb(s)) => Some(s.stalk_guid[slot] == victim),
                    _ => None,
                })
                .unwrap_or(false);
            if matches {
                let roll_9 = self.rng.urand(1000, 5000);
                if let Some(s) = self.loatheb_state_mut(guid) {
                    s.stalk_state[slot] = 0;
                    s.stalk_timer_ms[slot] = roll_9 + 20_000;
                }
                break;
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn loatheb_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Stalk rotation runs targetless.
        self.loatheb_whack_a_stalk(guid, diff_ms);
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Home-range evade check.
        if !self.naxx_handle_evade_out_of_home(guid) {
            return;
        }
        // Spore summon.
        let due = {
            let Some(s) = self.loatheb_state_mut(guid) else {
                return;
            };
            if s.summon_timer_ms < diff_ms {
                true
            } else {
                s.summon_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let loc = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Loatheb(s)) => Some(s.spore_loc),
                    _ => None,
                })
                .unwrap_or([0.0; 3]);
            if let Some(spore) = self.summon_creature(
                LOAT_NPC_SPORE,
                Position::new(loc[0], loc[1], loc[2], 0.0),
                guid,
                LOAT_TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                5000,
            ) {
                // Implemented (S19d, `boss_loatheb.cpp:438-440`): the record
                // into `spore_guids` already runs; threat on a random target
                // is added here.
                if let Some(s) = self.loatheb_state_mut(guid) {
                    s.spore_guids.push(spore);
                }
                if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                    self.add_threat(spore, target, 0.0);
                }
            }
            if let Some(s) = self.loatheb_state_mut(guid) {
                s.summon_timer_ms = 13_000;
            }
        }
        // Corrupted Mind.
        let due = {
            let Some(s) = self.loatheb_state_mut(guid) else {
                return;
            };
            if s.corrupted_mind_timer_ms < diff_ms {
                true
            } else {
                s.corrupted_mind_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, LOAT_SPELL_CORRUPTED_MIND, CastTarget::SelfCast) {
                if let Some(s) = self.loatheb_state_mut(guid) {
                    s.corrupted_mind_timer_ms = 10_000;
                }
            } else if let Some(s) = self.loatheb_state_mut(guid) {
                s.corrupted_mind_timer_ms = 100;
            }
        }
        // Poison Aura.
        let due = {
            let Some(s) = self.loatheb_state_mut(guid) else {
                return;
            };
            if s.poison_aura_timer_ms < diff_ms {
                true
            } else {
                s.poison_aura_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, LOAT_SPELL_POISON_AURA, CastTarget::SelfCast) {
                if let Some(s) = self.loatheb_state_mut(guid) {
                    s.poison_aura_timer_ms = 12_000;
                }
            } else if let Some(s) = self.loatheb_state_mut(guid) {
                s.poison_aura_timer_ms = 100;
            }
        }
        // Inevitable Doom (30s, 15s after 6 dooms).
        let due = {
            let Some(s) = self.loatheb_state_mut(guid) else {
                return;
            };
            if s.inevitable_doom_timer_ms < diff_ms {
                true
            } else {
                s.inevitable_doom_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, LOAT_SPELL_INEVITABLE_DOOM, CastTarget::SelfCast) {
                if let Some(s) = self.loatheb_state_mut(guid) {
                    s.num_dooms += 1;
                    s.inevitable_doom_timer_ms = if s.num_dooms > 6 { 15_000 } else { 30_000 };
                }
            } else if let Some(s) = self.loatheb_state_mut(guid) {
                s.inevitable_doom_timer_ms = 100;
            }
        }
        // Remove Curse.
        let due = {
            let Some(s) = self.loatheb_state_mut(guid) else {
                return;
            };
            if s.remove_curse_timer_ms < diff_ms {
                true
            } else {
                s.remove_curse_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, LOAT_SPELL_REMOVE_CURSE, CastTarget::SelfCast) {
                if let Some(s) = self.loatheb_state_mut(guid) {
                    s.remove_curse_timer_ms = 30_000;
                }
            } else if let Some(s) = self.loatheb_state_mut(guid) {
                s.remove_curse_timer_ms = 100;
            }
        }
    }

    // ---- mob_rottingMaggotAI (; both scripts) ----
    // Both maggot scripts share one struct (ctor flag
    // `is_diseased`); thin per-variant hooks delegate to the
    // `maggot_*_inner` helpers.
    pub(super) fn rotting_maggot_reset(&mut self, guid: ObjectGuid) {
        self.maggot_reset_inner(guid);
    }

    pub(super) fn diseased_maggot_reset(&mut self, guid: ObjectGuid) {
        self.maggot_reset_inner(guid);
    }

    #[allow(clippy::unused_self)]
    fn maggot_reset_inner(&mut self, guid: ObjectGuid) {
        // `SetNoCallAssistance(true)` unmodeled (/86).
        let _ = guid;
    }

    pub(super) fn rotting_maggot_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.maggot_aggro_inner(guid, who);
    }

    pub(super) fn diseased_maggot_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.maggot_aggro_inner(guid, who);
    }

    fn maggot_aggro_inner(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if let Some(pos) = self.unit_position(guid) {
            if let Some(s) = self.rotting_maggot_state_mut(guid) {
                s.aggro_position = pos;
                s.has_aggro_position = true;
            } else if let Some(s) = self.diseased_maggot_state_mut(guid) {
                s.aggro_position = pos;
                s.has_aggro_position = true;
            }
        }
    }

    pub(super) fn rotting_maggot_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        self.maggot_move_in_line_of_sight_inner(guid, who);
    }

    pub(super) fn diseased_maggot_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        self.maggot_move_in_line_of_sight_inner(guid, who);
    }

    fn maggot_move_in_line_of_sight_inner(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 1.5yd custom pull with the full gate set
        // (`boss_loatheb.cpp:76`).
        self.custom_gated_pull(guid, who, Some(1.5));
    }

    pub(super) fn rotting_maggot_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.maggot_update_inner(guid, diff_ms);
    }

    pub(super) fn diseased_maggot_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.maggot_update_inner(guid, diff_ms);
    }

    fn maggot_update_inner(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let diseased = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::RottingMaggot(s) | CreatureScriptAi::DiseasedMaggot(s)) => {
                    Some(s.is_diseased)
                }
                _ => None,
            })
            .unwrap_or(false);
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if diseased && !self.unit_has_aura(guid, MAGGOT_SPELL_RETCHING_PLAGUE) {
            self.do_cast_spell_if_can(guid, MAGGOT_SPELL_RETCHING_PLAGUE, CastTarget::SelfCast);
        }
        // 40yd leash to the aggro spot.
        let anchored = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::RottingMaggot(s) | CreatureScriptAi::DiseasedMaggot(s)) => {
                    Some((s.aggro_position, s.has_aggro_position))
                }
                _ => None,
            })
            .unwrap_or((Position::default(), false));
        if anchored.1 {
            if let Some(me) = self.unit_position(guid) {
                let dx = me.x - anchored.0.x;
                let dy = me.y - anchored.0.y;
                if dx * dx + dy * dy > 40.0 * 40.0 {
                    self.enter_evade_mode(guid);
                    return;
                }
            }
        }
        let _ = diff_ms;
    }

    // ---- mob_eyeStalkAI ----
    pub(super) fn eye_stalk_reset(&mut self, guid: ObjectGuid) {
        // Root + stop; root gates motion per the herod pattern.
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        self.stop_moving(guid);
        if let Some(s) = self.eye_stalk_state_mut(guid) {
            s.time_since_spawn_ms = 0;
            s.have_submerged = false;
            s.have_cast_submerge = false;
        }
        // Proven equivalent (S19d, `boss_loatheb.cpp` eye-stalk): no
        // `call_assistance` site exists for EyeStalk, so
        // `SetNoCallAssistance(true)` is vacuous; the rooted-inline +
        // custom-gated pull above is the whole arm.
    }

    pub(super) fn eye_stalk_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 3s arming + 19yd pull with the full gate set
        // (`boss_loatheb.cpp:149`).
        let armed = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::EyeStalk(s)) => Some(s.time_since_spawn_ms >= 3000),
                _ => None,
            })
            .unwrap_or(false);
        if !armed {
            return;
        }
        self.custom_gated_pull(guid, who, Some(19.0));
    }

    pub(super) fn eye_stalk_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Proven equivalent (S19d): per-tick `SetNoCallAssistance(true)` is
        // vacuous (see reset note above); the tick only advances the arming
        // timer.
        // `+= min(diff, u32::MAX - t)`.
        if let Some(s) = self.eye_stalk_state_mut(guid) {
            s.time_since_spawn_ms = s.time_since_spawn_ms.saturating_add(diff_ms);
        }
        let (submerged, cast_submerge) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::EyeStalk(s)) => {
                    Some((s.have_submerged, s.have_cast_submerge))
                }
                _ => None,
            })
            .unwrap_or((true, true));
        if submerged {
            if !cast_submerge {
                if let Some(s) = self.eye_stalk_state_mut(guid) {
                    s.have_cast_submerge = true;
                }
                self.do_cast_spell_if_can(guid, ESTALK_SPELL_SUBMERGE, CastTarget::SelfCast);
            }
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // `is_non_melee_spell_casted` gate (; reduced
        // active-cast check) + 35yd mind-flay range + `DoStopAttack`
        // fallback.
        // Implemented (S19d, `boss_loatheb.cpp` eye-stalk): 35yd mind-flay
        // range with `DoStopAttack` fallback.
        let in_range = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 35.0 * 35.0
            }
            _ => true,
        };
        if !in_range {
            self.attack_stop(guid);
            return;
        }
        let eye_casting = self.bot_casting_spell(guid).is_some();
        if !eye_casting
            && self.do_cast_spell_if_can(guid, ESTALK_SPELL_MIND_FLAY, CastTarget::Unit(victim))
        {
            // Single-shot per combat pass; re-checks range
            // every tick.
        }
    }

    // ---- boss_maexxna (`boss_maexxnaAI`) ----
    pub(super) fn maexxna_reset(&mut self, guid: ObjectGuid) {
        // Necrotic-poison cooldown is a flat 15s; only the shock roll is RNG here.
        let poison = self.rng.urand(9000, 11_000);
        if let Some(s) = self.maexxna_state_mut(guid) {
            s.web_wrap_timer_ms = 20_000;
            s.web_spray_timer_ms = 40_000;
            s.poison_shock_timer_ms = poison;
            s.necrotic_poison_timer_ms = 15_000;
            s.summon_spiderling_timer_ms = 30_000;
            s.enraged = false;
            s.wraps.clear();
            s.wraps2.clear();
        }
        let _ = guid;
    }

    pub(super) fn maexxna_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_MAEXXNA, IN_PROGRESS);
        let _ = guid;
    }

    pub(super) fn maexxna_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_MAEXXNA, DONE);
        let _ = guid;
    }

    pub(super) fn maexxna_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_MAEXXNA, NAX_FAIL);
        // Despawn spiderlings in 100yd.
        let me = self.unit_position(guid).unwrap_or_default();
        let mut adds: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != MAEX_NPC_SPIDERLING {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 100.0 * 100.0 {
                    adds.push(*g);
                }
            }
        }
        for a in adds {
            self.despawn_creature_now(a, 0);
        }
    }

    pub(super) fn maexxna_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 40yd custom pull with the full gate set
        // (`boss_maexxna.cpp:190`).
        self.custom_gated_pull(guid, who, Some(40.0));
    }

    pub(super) fn maexxna_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(MAEX_NPC_SPIDERLING) {
            return;
        }
        // Random-target stick on the spiderling, selected on
        // Maexxna (`boss_maexxna.cpp:287`): 100 threat.
        if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
            self.add_threat(created, target, 100.0);
            self.attack_start(created, target);
        }
    }

    fn maexxna_cast_web_wrap(&mut self, guid: ObjectGuid) -> bool {
        // Skip tank; wrap up to 3 alive, unwrapped players in
        // LOS.
        // Implemented in part (S19d, `boss_maexxna.cpp:278-280`): raw
        // threat-list iteration (skip first) with player-type + alive +
        // aura + LOS filtering. Recorded deviation: the `SetLaunched`
        // anticheat flag + `KnockBack` physics are unmodeled (no knockback
        // seam); the supported behavior stages the wrap in place.
        let list = self.threat_targets_sorted(guid);
        if list.len() < 2 {
            return false;
        }
        let mut candidates: Vec<ObjectGuid> = Vec::new();
        for t in list.into_iter().skip(1) {
            if self.players.contains_key(&t)
                && self.unit_is_alive(t)
                && !self.unit_has_aura(t, MAEX_SPELL_WEBWRAP)
                && self.units_in_line_of_sight(guid, t)
            {
                candidates.push(t);
            }
        }
        if candidates.is_empty() {
            return false;
        }
        // Fisher-Yates over the 8 wrap points.
        let mut locs = MAEX_WEB_WRAP_LOCS.to_vec();
        for i in (1..locs.len()).rev() {
            let j = usize::try_from(self.rng.urand(0, u32::try_from(i).unwrap_or(u32::MAX)))
                .unwrap_or(0);
            locs.swap(i, j);
        }
        for wrap_loc in locs.iter().take(3) {
            if candidates.is_empty() {
                break;
            }
            let pick = if candidates.len() > 1 {
                self.rng.urand(
                    0,
                    u32::try_from(candidates.len())
                        .unwrap_or(1)
                        .saturating_sub(1),
                ) as usize
            } else {
                0
            };
            let target = candidates.remove(pick);
            if let Some(s) = self.maexxna_state_mut(guid) {
                s.wraps.push((2000, target));
            }
            let _ = wrap_loc;
            // Recorded deviation (S19d, `boss_maexxna.cpp:270-280`):
            // knockback toward the wrap point (horizontal/vertical speed
            // math) is unmodeled (no knockback-physics seam); the supported
            // behavior wraps the target in place.
        }
        true
    }

    fn maexxna_update_wraps(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Two-stage wrap pipeline (; clears the
        // whole stage vector when any entry fires — kept).
        let stage2: Vec<(u32, ObjectGuid)> = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Maexxna(s)) => Some(s.wraps2.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let mut fired2 = false;
        let mut keep2: Vec<(u32, ObjectGuid)> = Vec::new();
        for (t, p) in stage2 {
            if t < diff_ms {
                // `UpdateWraps` stage 2 (`boss_maexxna.cpp:300-324`): the
                // player summons the wrap at its own position
                // (`TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`, 57000), then the wrap
                // AI takes the victim (motion half wired in
                // `webwrap_set_victim`; see its S9 aura marker).
                let at = self.unit_position(p).unwrap_or_default();
                if let Some(created) = self.summon_creature(
                    MAEX_NPC_WEB_WRAP,
                    Position::new(at.x, at.y, at.z, 0.0),
                    p,
                    MAEX_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                    57_000,
                ) {
                    self.webwrap_set_victim(created, p);
                }
                fired2 = true;
            } else {
                keep2.push((t.saturating_sub(diff_ms), p));
            }
        }
        if let Some(s) = self.maexxna_state_mut(guid) {
            s.wraps2 = if fired2 { Vec::new() } else { keep2 };
        }
        let stage1: Vec<(u32, ObjectGuid)> = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Maexxna(s)) => Some(s.wraps.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let mut fired1 = false;
        let mut keep1: Vec<(u32, ObjectGuid)> = Vec::new();
        for (t, p) in stage1 {
            if t < diff_ms {
                if self.players.contains_key(&p) {
                    self.do_cast_spell_if_can(p, MAEX_SPELL_WEBWRAP, CastTarget::Unit(p));
                    if let Some(s) = self.maexxna_state_mut(guid) {
                        s.wraps2.push((3000, p));
                    }
                }
                fired1 = true;
            } else {
                keep1.push((t.saturating_sub(diff_ms), p));
            }
        }
        if let Some(s) = self.maexxna_state_mut(guid) {
            s.wraps = if fired1 { Vec::new() } else { keep1 };
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn maexxna_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        self.maexxna_update_wraps(guid, diff_ms);
        // Web Wrap (always re-armed, even on failure).
        let due = {
            let Some(s) = self.maexxna_state_mut(guid) else {
                return;
            };
            if s.web_wrap_timer_ms < diff_ms {
                true
            } else {
                s.web_wrap_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.maexxna_cast_web_wrap(guid);
            if let Some(s) = self.maexxna_state_mut(guid) {
                s.web_wrap_timer_ms = 40_000;
            }
        }
        // Web Spray.
        let due = {
            let Some(s) = self.maexxna_state_mut(guid) else {
                return;
            };
            if s.web_spray_timer_ms < diff_ms {
                true
            } else {
                s.web_spray_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, MAEX_SPELL_WEBSPRAY, CastTarget::Unit(victim)) {
            if let Some(s) = self.maexxna_state_mut(guid) {
                s.web_spray_timer_ms = 40_000;
            }
        }
        // Poison Shock.
        let due = {
            let Some(s) = self.maexxna_state_mut(guid) else {
                return;
            };
            if s.poison_shock_timer_ms < diff_ms {
                true
            } else {
                s.poison_shock_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, MAEX_SPELL_POISONSHOCK, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(9000, 11_000);
            if let Some(s) = self.maexxna_state_mut(guid) {
                s.poison_shock_timer_ms = next;
            }
        }
        // Necrotic Poison.
        let due = {
            let Some(s) = self.maexxna_state_mut(guid) else {
                return;
            };
            if s.necrotic_poison_timer_ms < diff_ms {
                true
            } else {
                s.necrotic_poison_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, MAEX_SPELL_NECROTICPOISON, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(5000, 10_000);
            if let Some(s) = self.maexxna_state_mut(guid) {
                s.necrotic_poison_timer_ms = next;
            }
        }
        // Summon Spiderling.
        let due = {
            let Some(s) = self.maexxna_state_mut(guid) else {
                return;
            };
            if s.summon_spiderling_timer_ms < diff_ms {
                true
            } else {
                s.summon_spiderling_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, MAEX_SPELL_SUMMON_SPIDERLING, CastTarget::SelfCast)
        {
            if let Some(s) = self.maexxna_state_mut(guid) {
                s.summon_spiderling_timer_ms = 40_000;
            }
        }
        // Enrage below 30%.
        let enraged = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Maexxna(s)) => Some(s.enraged),
                _ => None,
            })
            .unwrap_or(true);
        if !enraged
            && self.creature_health_percent(guid) < 30.0
            && self.do_cast_spell_if_can(guid, MAEX_SPELL_ENRAGE, CastTarget::SelfCast)
        {
            self.do_script_text(MAEX_EMOTE_BOSS_GENERIC_ENRAGE, guid, None, -1);
            if let Some(s) = self.maexxna_state_mut(guid) {
                s.enraged = true;
            }
        }
    }

    // ---- mob_webwrapAI ----
    // MoveInLineOfSight/AttackStart are noops.
    pub(super) fn webwrap_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.webwrap_state_mut(guid) {
            // `m_uiWebWrapTimer`/`webWrapDone` are
            // write-only; only the victim latch is kept.
            s.victim_guid = ObjectGuid::EMPTY;
            s.has_victim = false;
        }
        let _ = guid;
    }

    fn webwrap_set_victim(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        // `SetVictim` motion half (`boss_maexxna.cpp:93-104`):
        // `MovePoint(0, victim, FLY|CYCLIC)` pursuit; the player-only guard
        // is kept.
        // Implemented (S19d, S9, `boss_maexxna.cpp:101`):
        // `AddAura(SPELL_SUMMON_WEB_WRAP)` on the victim.
        self.apply_aura_by_id(victim, MAEX_SPELL_SUMMON_WEB_WRAP, victim);
        if victim.is_player()
            && let Some(pos) = self.unit_position(victim)
        {
            self.creature_move_point(
                guid,
                0,
                pos,
                crate::motion::MOVE_FLY_MODE | crate::motion::MOVE_CYCLIC,
                0.0,
                0.0,
            );
        }
        if let Some(s) = self.webwrap_state_mut(guid) {
            s.victim_guid = victim;
            s.has_victim = true;
        }
    }

    pub(super) fn webwrap_just_died(&mut self, guid: ObjectGuid) {
        // Frees the wrapped player (the oracle `IsAlive` gate on the strip
        // is accepted as-is per S5b review; the strip runs unconditionally).
        let victim = self.ai.get(&guid).and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::Webwrap(s)) => {
                if s.has_victim {
                    Some(s.victim_guid)
                } else {
                    None
                }
            }
            _ => None,
        });
        if let Some(p) = victim {
            if self.players.contains_key(&p) {
                self.remove_auras_due_to_spell(p, MAEX_SPELL_WEBWRAP);
                self.remove_auras_due_to_spell(p, MAEX_SPELL_SUMMON_WEB_WRAP);
            }
        }
        // `DespawnOrUnsummon(1)` (`boss_maexxna.cpp:119`) on the
        // `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` wrap: `TemporarySummon::UnSummon`
        // removes with no respawn staging.
        self.despawn_creature_now(guid, u32::MAX);
    }

    pub(super) fn webwrap_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        // Victim-dead check ; the MovePoint upkeep
        // is commented out.
        let victim = self.ai.get(&guid).and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::Webwrap(s)) => {
                if s.has_victim {
                    Some(s.victim_guid)
                } else {
                    None
                }
            }
            _ => None,
        });
        let Some(p) = victim else { return };
        let dead = !self.unit_is_alive(p);
        let gone = !self.players.contains_key(&p);
        if dead || gone {
            // `Kill(m_creature, nullptr)` self-kill
            // (`boss_maexxna.cpp:127-132`): routes through `JustDied`
            // (victim aura strip + unsummon) instead of despawning
            // directly. A full `kill_unit` is wrong here: `JustDied`
            // already removes the summon, so the kill tail would fall
            // into its respawn-staging arm and reintroduce the
            // synthetic respawn row this fix removes.
            self.webwrap_just_died(guid);
        }
    }

    // ---- boss_noth (`boss_nothAI`) ----
    pub(super) fn noth_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.noth_state_mut(guid) {
            s.is_on_balc = false;
            s.phase_counter = 0;
            s.blink_timer_ms = 0;
            s.curse_timer_ms = 0;
            s.tp_balc_timer_ms = 0;
            s.tp_ground_timer_ms = 0;
            s.tp_ground_pending = false;
            s.remove_vulnerability_timer_ms = 0;
            s.remove_vulnerability_pending = false;
            s.balc_adds_timer_ms = 0;
            s.balc_adds_pending = false;
            s.balc_adds_extra_timer_ms = 0;
            s.balc_adds_extra_pending = false;
            s.warriors_timer_ms = 0;
            s.kill_say_cooldown_ms = 5000;
        }
        let _ = guid;
    }

    pub(super) fn noth_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_NOTH, NAX_FAIL);
        // Despawn all adds in 150yd.
        let me = self.unit_position(guid).unwrap_or_default();
        let entries = [
            NOTH_NPC_PLAGUED_GUARDIAN,
            NOTH_NPC_PLAGUED_CONSTRUCT,
            NOTH_NPC_PLAGUED_CHAMPION,
            NOTH_NPC_PLAGUED_WARRIOR,
        ];
        let mut adds: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if !entries.contains(&c.info.entry) {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 150.0 * 150.0 {
                    adds.push(*g);
                }
            }
        }
        for a in adds {
            self.despawn_creature_now(a, 0);
        }
    }

    pub(super) fn noth_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
        let curse = self.rng.urand(8000, 12_000);
        let blink = self.rng.urand(30_000, 40_000);
        if let Some(s) = self.noth_state_mut(guid) {
            s.curse_timer_ms = curse;
            s.blink_timer_ms = blink;
            s.warriors_timer_ms = 10_000;
            s.tp_balc_timer_ms = 90_000;
        }
        let say = match self.rng.urand(0, 2) {
            0 => NOTH_SAY_AGGRO1,
            1 => NOTH_SAY_AGGRO2,
            _ => NOTH_SAY_AGGRO3,
        };
        self.do_script_text(say, guid, None, -1);
        self.instance_set_data(NAX_TYPE_NOTH, IN_PROGRESS);
    }

    #[allow(clippy::unused_self)]
    pub(super) fn noth_attack_start(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Gated on the balcony (; gate unmodeled; routed via
        // `creature_script_attack_start`).
        let _ = guid;
    }

    pub(super) fn noth_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        // Immune on the balcony.
        let on_balc = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Noth(s)) => Some(s.is_on_balc),
                _ => None,
            })
            .unwrap_or(false);
        if on_balc && *damage > 0 {
            *damage = 0;
        }
    }

    pub(super) fn noth_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        self.set_in_combat_with_zone(created);
        let _ = guid;
    }
    pub(super) fn noth_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        // `ForcedDespawn(3000)`.
        self.despawn_creature_now(victim, 3);
        let _ = guid;
    }

    pub(super) fn noth_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let ready = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Noth(s)) => Some(s.kill_say_cooldown_ms == 0),
                _ => None,
            })
            .unwrap_or(false);
        if ready {
            let say = if self.rng.urand(0, 1) == 0 {
                NOTH_SAY_SLAY1
            } else {
                NOTH_SAY_SLAY2
            };
            self.do_script_text(say, guid, None, -1);
            if let Some(s) = self.noth_state_mut(guid) {
                s.kill_say_cooldown_ms = 5000;
            }
        }
    }

    pub(super) fn noth_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(NOTH_SAY_DEATH, guid, None, -1);
        self.instance_set_data(NAX_TYPE_NOTH, DONE);
        let _ = guid;
    }

    fn noth_spawn_warriors_and_repeat(&mut self, guid: ObjectGuid) {
        self.do_script_text(NOTH_SAY_SUMMON, guid, None, -1);
        // Triggered summon casts.
        self.do_cast_spell_if_can(guid, NOTH_SPELL_SUM_WARR_SW, CastTarget::SelfCast);
        self.do_cast_spell_if_can(guid, NOTH_SPELL_SUM_WARR_NW, CastTarget::SelfCast);
        self.do_cast_spell_if_can(guid, NOTH_SPELL_SUM_WARR_NE, CastTarget::SelfCast);
        if let Some(s) = self.noth_state_mut(guid) {
            s.warriors_timer_ms = 30_000;
        }
    }

    fn noth_blink_and_repeat(&mut self, guid: ObjectGuid) {
        // Cripple + random blink, then re-target random.
        // Triggered + force-cast.
        self.do_cast_spell_if_can(guid, NOTH_SPELL_CRIPPLE, CastTarget::SelfCast);
        let blink = match self.rng.urand(0, 3) {
            0 => NOTH_SPELL_BLINK_1,
            1 => NOTH_SPELL_BLINK_2,
            2 => NOTH_SPELL_BLINK_3,
            _ => NOTH_SPELL_BLINK_4,
        };
        self.do_cast_spell_if_can(guid, blink, CastTarget::SelfCast);
        let next = self.rng.urand(30_000, 40_000);
        if let Some(s) = self.noth_state_mut(guid) {
            s.blink_timer_ms = next;
        }
        self.do_reset_threat(guid);
        if let Some(t) = self.select_random_hostile(guid) {
            self.attack_start(guid, t);
        }
    }

    fn noth_curse_and_repeat(&mut self, guid: ObjectGuid) {
        if let Some(victim) = self.unit_victim(guid) {
            self.do_cast_spell_if_can(
                guid,
                NOTH_SPELL_CURSE_PLAGUEBRINGER,
                CastTarget::Unit(victim),
            );
            let next = self.rng.urand(50_000, 60_000);
            if let Some(s) = self.noth_state_mut(guid) {
                s.curse_timer_ms = next;
            }
        } else if let Some(s) = self.noth_state_mut(guid) {
            s.curse_timer_ms = 100;
        }
    }

    fn noth_teleport_to_balc(&mut self, guid: ObjectGuid) {
        if !self.do_cast_spell_if_can(guid, NOTH_SPELL_TP_BALC, CastTarget::SelfCast) {
            if let Some(s) = self.noth_state_mut(guid) {
                s.tp_balc_timer_ms = 100;
            }
            return;
        }
        let first = self.rng.urand(5000, 7000);
        let extra_roll = self.rng.urand(0, 5000);
        if let Some(s) = self.noth_state_mut(guid) {
            s.is_on_balc = true;
            let ground = 70_000 + 25_000 * u32::from(s.phase_counter);
            s.tp_ground_timer_ms = ground;
            s.tp_ground_pending = true;
            s.balc_adds_timer_ms = first;
            s.balc_adds_pending = true;
            let extra = match s.phase_counter {
                0 => Some(first + 25_000 + extra_roll),
                1 => Some(first + 44_000 + extra_roll),
                2 => Some(first + 57_000 + extra_roll),
                _ => None,
            };
            if let Some(ms) = extra {
                s.balc_adds_extra_timer_ms = ms;
                s.balc_adds_extra_pending = true;
            }
        }
        self.apply_aura_by_id(guid, NOTH_SPELL_IMMUNE_ALL, guid);
        // Motion `MoveIdle` + `DoStopAttack`.
        self.creature_move_idle(guid);
        self.attack_stop(guid);
    }

    fn noth_teleport_from_balc(&mut self, guid: ObjectGuid) {
        if !self.do_cast_spell_if_can(guid, NOTH_SPELL_TP_CENTER, CastTarget::SelfCast) {
            if let Some(s) = self.noth_state_mut(guid) {
                s.tp_ground_timer_ms = 100;
                s.tp_ground_pending = true;
            }
            return;
        }
        if let Some(s) = self.noth_state_mut(guid) {
            s.tp_ground_pending = false;
            s.remove_vulnerability_timer_ms = 2000;
            s.remove_vulnerability_pending = true;
        }
    }

    fn noth_summon_4_champions(&mut self, guid: ObjectGuid) {
        // One random champion per group + a fourth from the
        // remainder.
        let mut champs = NOTH_CHAMPION_SPELLS.to_vec();
        let c1 = champs[usize::try_from(self.rng.urand(0, 3)).unwrap_or(0)];
        let c2 = champs[4 + usize::try_from(self.rng.urand(0, 3)).unwrap_or(0)];
        let c3 = champs[8 + usize::try_from(self.rng.urand(0, 1)).unwrap_or(0)];
        champs.retain(|c| *c != c1 && *c != c2 && *c != c3);
        self.do_cast_spell_if_can(guid, c1, CastTarget::SelfCast);
        self.do_cast_spell_if_can(guid, c2, CastTarget::SelfCast);
        self.do_cast_spell_if_can(guid, c3, CastTarget::SelfCast);
        if !champs.is_empty() {
            let c4 = champs[self.rng.urand(
                0,
                u32::try_from(champs.len()).unwrap_or(1).saturating_sub(1),
            ) as usize];
            self.do_cast_spell_if_can(guid, c4, CastTarget::SelfCast);
        }
    }

    fn noth_summon_2_guardians(&mut self, guid: ObjectGuid) {
        let sw = if self.rng.urand(0, 1) == 0 {
            NOTH_SPELL_SUM_GUARD_SW1
        } else {
            NOTH_SPELL_SUM_GUARD_SW2
        };
        let other = if self.rng.urand(0, 1) == 0 {
            NOTH_SPELL_SUM_GUARD_NE
        } else {
            NOTH_SPELL_SUM_GUARD_NW
        };
        self.do_cast_spell_if_can(guid, sw, CastTarget::SelfCast);
        self.do_cast_spell_if_can(guid, other, CastTarget::SelfCast);
    }

    fn noth_summon_3_constructs(&mut self, guid: ObjectGuid) {
        for row in NOTH_CONSTRUCT_POS {
            self.summon_creature(
                NOTH_NPC_PLAGUED_CONSTRUCT,
                Position::new(row[0], row[1], row[2], row[3]),
                guid,
                NOTH_TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                25_000,
            );
        }
    }

    fn noth_spawn_balc_adds(&mut self, guid: ObjectGuid) {
        self.do_script_text(NOTH_SAY_SUMMON, guid, None, -1);
        let phase = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Noth(s)) => Some(s.phase_counter),
                _ => None,
            })
            .unwrap_or(0);
        match phase {
            0 => self.noth_summon_4_champions(guid),
            1 => {
                self.noth_summon_4_champions(guid);
                self.noth_summon_2_guardians(guid);
            }
            _ => {
                self.noth_summon_4_champions(guid);
                self.noth_summon_2_guardians(guid);
                self.noth_summon_3_constructs(guid);
            }
        }
    }

    fn noth_on_remove_vulnerability(&mut self, guid: ObjectGuid) {
        // `DoResetThreat` + random-target `AttackStart`.
        self.do_reset_threat(guid);
        if let Some(t) = self.select_random_hostile(guid) {
            self.attack_start(guid, t);
        }
        let blink = self.rng.urand(2000, 10_000);
        let curse = self.rng.urand(2000, 10_000);
        let warriors = self.rng.urand(2000, 10_000);
        if let Some(s) = self.noth_state_mut(guid) {
            s.is_on_balc = false;
            s.blink_timer_ms = blink;
            s.curse_timer_ms = curse;
            s.warriors_timer_ms = warriors;
            s.phase_counter = s.phase_counter.saturating_add(1);
            let tp = match s.phase_counter {
                1 => 110_000,
                _ => 180_000,
            };
            s.tp_balc_timer_ms = tp;
        }
        self.remove_auras_due_to_spell(guid, NOTH_SPELL_IMMUNE_ALL);
        if let Some(t) = self.select_random_hostile(guid) {
            self.attack_start(guid, t);
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn noth_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let on_balc = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Noth(s)) => Some(s.is_on_balc),
                _ => None,
            })
            .unwrap_or(false);
        if !on_balc {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
            // Home-range evade check.
            if !self.naxx_handle_evade_out_of_home(guid) {
                return;
            }
        } else if self.threat_targets_sorted(guid).is_empty() {
            // Wipe during balcony: TP down instead of walking
            // (; time-until-event check unmodeled).
            self.noth_teleport_from_balc(guid);
        }
        if let Some(s) = self.noth_state_mut(guid) {
            s.kill_say_cooldown_ms = s.kill_say_cooldown_ms.saturating_sub(diff_ms);
        }
        // Blink.
        let due = {
            let Some(s) = self.noth_state_mut(guid) else {
                return;
            };
            if on_balc {
                false
            } else if s.blink_timer_ms < diff_ms {
                true
            } else {
                s.blink_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.noth_blink_and_repeat(guid);
        }
        // Curse.
        let due = {
            let Some(s) = self.noth_state_mut(guid) else {
                return;
            };
            if on_balc {
                false
            } else if s.curse_timer_ms < diff_ms {
                true
            } else {
                s.curse_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.noth_curse_and_repeat(guid);
        }
        // TP to balcony.
        let due = {
            let Some(s) = self.noth_state_mut(guid) else {
                return;
            };
            if on_balc {
                false
            } else if s.tp_balc_timer_ms < diff_ms {
                true
            } else {
                s.tp_balc_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.noth_teleport_to_balc(guid);
        }
        // TP to ground.
        let due = {
            let Some(s) = self.noth_state_mut(guid) else {
                return;
            };
            if s.tp_ground_pending && s.tp_ground_timer_ms <= diff_ms {
                s.tp_ground_pending = false;
                true
            } else {
                if s.tp_ground_pending {
                    s.tp_ground_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            self.noth_teleport_from_balc(guid);
        }
        // Remove vulnerability.
        let due = {
            let Some(s) = self.noth_state_mut(guid) else {
                return;
            };
            if s.remove_vulnerability_pending && s.remove_vulnerability_timer_ms <= diff_ms {
                s.remove_vulnerability_pending = false;
                true
            } else {
                if s.remove_vulnerability_pending {
                    s.remove_vulnerability_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            self.noth_on_remove_vulnerability(guid);
        }
        // Balcony adds (both one-shots).
        let due = {
            let Some(s) = self.noth_state_mut(guid) else {
                return;
            };
            if s.balc_adds_pending && s.balc_adds_timer_ms <= diff_ms {
                s.balc_adds_pending = false;
                true
            } else {
                if s.balc_adds_pending {
                    s.balc_adds_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            self.noth_spawn_balc_adds(guid);
        }
        let due = {
            let Some(s) = self.noth_state_mut(guid) else {
                return;
            };
            if s.balc_adds_extra_pending && s.balc_adds_extra_timer_ms <= diff_ms {
                s.balc_adds_extra_pending = false;
                true
            } else {
                if s.balc_adds_extra_pending {
                    s.balc_adds_extra_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            self.noth_spawn_balc_adds(guid);
        }
        // Warriors (ground only).
        let due = {
            let Some(s) = self.noth_state_mut(guid) else {
                return;
            };
            if on_balc {
                false
            } else if s.warriors_timer_ms < diff_ms {
                true
            } else {
                s.warriors_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.noth_spawn_warriors_and_repeat(guid);
        }
    }

    // ---- boss_patchwerk (`boss_patchwerkAI`) ----
    pub(super) fn patchwerk_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.patchwerk_state_mut(guid) {
            s.berserk_timer_ms = 0;
            s.hateful_strike_timer_ms = 0;
            s.slimebolt_timer_ms = 0;
            s.enraged = false;
            s.previous_target = ObjectGuid::EMPTY;
        }
        let _ = guid;
    }

    pub(super) fn patchwerk_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_PATCHWERK, NAX_FAIL);
        let _ = guid;
    }

    pub(super) fn patchwerk_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        if self.rng.urand(0, 4) == 0 {
            return;
        }
        self.do_script_text(PATCH_SAY_SLAY, guid, None, -1);
    }

    pub(super) fn patchwerk_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(PATCH_SAY_DEATH, guid, None, -1);
        self.instance_set_data(NAX_TYPE_PATCHWERK, DONE);
        let _ = guid;
    }

    pub(super) fn patchwerk_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let say = if self.rng.urand(0, 1) == 0 {
            PATCH_SAY_AGGRO1
        } else {
            PATCH_SAY_AGGRO2
        };
        self.do_script_text(say, guid, None, -1);
        self.instance_set_data(NAX_TYPE_PATCHWERK, IN_PROGRESS);
        if let Some(s) = self.patchwerk_state_mut(guid) {
            s.berserk_timer_ms = PATCH_BERSERK_TIMER;
            s.hateful_strike_timer_ms = PATCH_HATEFUL_CD;
            // 1.12.1 slimebolt kiting counter (`#if`,
            // assumed active; recorded deviation, S19d).
            s.slimebolt_timer_ms = PATCH_SLIMEBOLT_INITIAL;
        }
    }

    fn patchwerk_do_hateful_strike(&mut self, guid: ObjectGuid) {
        // Highest-HP target in melee among the top-4 threat
        // entries, excluding the main tank.
        // Implemented in part (S19d, `boss_patchwerk.cpp:130-195`): the
        // melee-reach gate runs via `can_reach_melee` (unreachable
        // candidates are skipped); `SetInFront` facing +
        // `SetTargetGuid` already run below. Recorded deviation: the
        // immunity-to-spell check + `SPELL_FAILED_OUT_OF_RANGE` fail-code
        // plumbing (failed-cast summon at 3 fails) are unmodeled (no
        // fail-code seam).
        let main_tank = self.unit_victim(guid);
        let mut best: Option<ObjectGuid> = None;
        let mut best_hp: u32 = 0;
        let mut rank: u8 = 0;
        for t in self.threat_targets_sorted(guid) {
            if rank > 3 {
                break;
            }
            if !self.players.contains_key(&t) {
                continue;
            }
            if !self.can_reach_melee(guid, t) {
                continue;
            }
            rank += 1;
            if Some(t) == main_tank {
                continue;
            }
            let hp = self.unit_value_u32(t, offsets::UNIT_FIELD_HEALTH);
            if hp > best_hp {
                best_hp = hp;
                best = Some(t);
            }
        }
        let target = best.or(main_tank);
        if let Some(t) = target {
            let prev = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Patchwerk(s)) => Some(s.previous_target),
                    _ => None,
                })
                .unwrap_or(ObjectGuid::EMPTY);
            if t != prev {
                // `set_in_front`.
                self.set_facing_to_object(guid, t);
                // `set_in_front` + `SetTargetGuid` on hateful target switch.
                self.bot_set_target(guid, t);
                if let Some(s) = self.patchwerk_state_mut(guid) {
                    s.previous_target = t;
                }
            }
            self.do_cast_spell_if_can(guid, PATCH_SPELL_HATEFUL_STRIKE, CastTarget::Unit(t));
            // NOTE: counts `SPELL_FAILED_OUT_OF_RANGE`
            // fails and summons the player at 3
            // (`SPELL_SUMMON_PLAYER` 20477); no fail-code
            // plumbing (recorded deviation, S19d).
        }
    }

    pub(super) fn patchwerk_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Taunt-immune target stick (`boss_patchwerk.cpp:208`):
        // alive gate, raw threat head, CC gates (unit states
        // plus the fear/confuse aura halves), swing check,
        // then face + attack on a switch.
        if !self.unit_is_alive(guid) {
            return;
        }
        let Some(victim) = self.get_hostile_target(guid) else {
            return;
        };
        let unit_cc = self.unit_base(guid).is_some_and(|u| {
            u.has_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED)
                || u.has_unit_state(mangos_entities::unit::UNIT_STATE_FEIGN_DEATH)
                || u.has_unit_state(mangos_entities::unit::UNIT_STATE_CONFUSED)
                || u.has_unit_state(mangos_entities::unit::UNIT_STATE_FLEEING)
        });
        let aura_cc = self.unit_has_aura_type(guid, mangos_spells::defines::aura::MOD_CONFUSE)
            || (self.unit_has_aura_type(guid, mangos_spells::defines::aura::MOD_FEAR)
                && !self.unit_has_aura_type(guid, 92));
        if !unit_cc && !aura_cc {
            let swing_ready = self
                .unit_base(guid)
                .is_some_and(|u| u.attack_timers[0] == 0);
            if swing_ready || !self.can_reach_melee(guid, victim) {
                if self.unit_victim(guid) != Some(victim) {
                    self.set_facing_to_object(guid, victim);
                    self.bot_set_target(guid, victim);
                }
                self.attack_start(guid, victim);
            }
        }
        // Soft enrage at 5%.
        let enraged = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Patchwerk(s)) => Some(s.enraged),
                _ => None,
            })
            .unwrap_or(true);
        if !enraged && self.creature_health_percent(guid) < 5.0 {
            self.do_cast_spell_if_can(guid, PATCH_SPELL_ENRAGE, CastTarget::SelfCast);
            self.do_script_text(PATCH_EMOTE_ENRAGE, guid, None, -1);
            if let Some(s) = self.patchwerk_state_mut(guid) {
                s.enraged = true;
            }
        }
        // Berserk.
        let due = {
            let Some(s) = self.patchwerk_state_mut(guid) else {
                return;
            };
            if s.berserk_timer_ms < diff_ms {
                true
            } else {
                s.berserk_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, PATCH_SPELL_BERSERK, CastTarget::SelfCast) {
                self.do_script_text(PATCH_EMOTE_BERSERK, guid, None, -1);
                // Single shot (consumes the event).
                if let Some(s) = self.patchwerk_state_mut(guid) {
                    s.berserk_timer_ms = u32::MAX;
                }
            } else if let Some(s) = self.patchwerk_state_mut(guid) {
                s.berserk_timer_ms = 100;
            }
        }
        // Hateful Strike.
        let due = {
            let Some(s) = self.patchwerk_state_mut(guid) else {
                return;
            };
            if s.hateful_strike_timer_ms < diff_ms {
                true
            } else {
                s.hateful_strike_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.patchwerk_do_hateful_strike(guid);
            if let Some(s) = self.patchwerk_state_mut(guid) {
                s.hateful_strike_timer_ms = PATCH_HATEFUL_CD;
            }
        }
        // Slimebolt (1.12.1 kiting counter).
        let due = {
            let Some(s) = self.patchwerk_state_mut(guid) else {
                return;
            };
            if s.slimebolt_timer_ms < diff_ms {
                true
            } else {
                s.slimebolt_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, PATCH_SPELL_SLIMEBOLT, CastTarget::Unit(victim)) {
                if let Some(s) = self.patchwerk_state_mut(guid) {
                    s.slimebolt_timer_ms = PATCH_SLIMEBOLT_REPEAT_CD;
                }
            } else if let Some(s) = self.patchwerk_state_mut(guid) {
                s.slimebolt_timer_ms = 100;
            }
        }
    }

    // ---- mob_deathknightUnderstudyAI ----
    pub(super) fn dk_understudy_reset(&mut self, guid: ObjectGuid) {
        // Ready pose :
        // `EMOTE_STATE_READY1H` = 333, state arm.
        let _ = self.unit_set_emote_state(guid, 333);
        let roll = self.rng.urand(5000, 10_000);
        if let Some(s) = self.dk_understudy_state_mut(guid) {
            s.attack_timer_ms = roll;
            s.run_attack = true;
        }
    }

    pub(super) fn dk_understudy_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if let Some(s) = self.dk_understudy_state_mut(guid) {
            s.run_attack = false;
        }
        // `CallForHelp(30)`.
        self.call_assistance(guid, 30.0);
    }

    pub(super) fn dk_understudy_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Out-of-combat attack emote (;
        // `EMOTE_ONESHOT_ATTACK1H` = 36, one-shot arm).
        let run = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::DkUnderstudy(s)) => Some(s.run_attack),
                _ => None,
            })
            .unwrap_or(false);
        if run {
            let due = {
                let Some(s) = self.dk_understudy_state_mut(guid) else {
                    return;
                };
                if s.attack_timer_ms < diff_ms {
                    true
                } else {
                    s.attack_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.handle_emote_command(guid, 36);
                let next = self.rng.urand(5000, 10_000);
                if let Some(s) = self.dk_understudy_state_mut(guid) {
                    s.attack_timer_ms = next;
                }
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    // ---- boss_razuvious (`boss_razuviousAI`) ----
    #[allow(clippy::unused_self)]
    pub(super) fn razuvious_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    fn razuvious_respawn_adds(&mut self, guid: ObjectGuid) {
        // Ctor + JustReachedHome add seeding.
        if self.instance_get_data(NAX_TYPE_RAZUVIOUS) == Some(DONE) {
            return;
        }
        let old: Vec<ObjectGuid> = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Razuvious(s)) => Some(s.summoned_adds.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for o in old {
            if self.creatures.contains_key(&o) {
                self.despawn_creature_now(o, 0);
            }
        }
        if let Some(s) = self.razuvious_state_mut(guid) {
            s.summoned_adds.clear();
        }
        for (i, row) in RAZ_ADD_POSITIONS.iter().enumerate() {
            if let Some(add) = self.summon_creature(
                RAZ_NPC_DK_UNDERSTUDY,
                Position::new(row[0], row[1], row[2], row[3]),
                guid,
                RAZ_TEMPSUMMON_CORPSE_TIMED_DESPAWN,
                60_000,
            ) {
                if let Some(s) = self.razuvious_state_mut(guid) {
                    if i == 1 {
                        s.rp_buddy = add;
                    }
                    s.summoned_adds.push(add);
                }
                // Ready-pose on the add (`UNIT_NPC_EMOTESTATE`,
                // `EMOTE_STATE_READY1H` = 333).
                let _ = self.unit_set_emote_state(add, 333);
            }
        }
    }

    pub(super) fn razuvious_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // 33yd custom pull with the full gate set
        // (`boss_razuvious.cpp:136`).
        self.custom_gated_pull(guid, who, Some(33.0));
    }

    pub(super) fn razuvious_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_RAZUVIOUS, NAX_FAIL);
        self.razuvious_respawn_adds(guid);
    }

    pub(super) fn razuvious_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        if self.rng.urand(0, 3) == 0 {
            return;
        }
        let say = if self.rng.urand(0, 1) == 0 {
            RAZ_SAY_SLAY1
        } else {
            RAZ_SAY_SLAY2
        };
        self.do_script_text(say, guid, None, -1);
    }

    pub(super) fn razuvious_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(RAZ_SAY_DEATH, guid, None, -1);
        self.do_cast_spell_if_can(guid, RAZ_SPELL_HOPELESS, CastTarget::SelfCast);
        self.instance_set_data(NAX_TYPE_RAZUVIOUS, DONE);
    }

    pub(super) fn razuvious_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let say = match self.rng.urand(0, 2) {
            0 => RAZ_SAY_AGGRO1,
            1 => RAZ_SAY_AGGRO2,
            _ => RAZ_SAY_AGGRO3,
        };
        self.do_script_text(say, guid, None, -1);
        self.instance_set_data(NAX_TYPE_RAZUVIOUS, IN_PROGRESS);
        if let Some(s) = self.razuvious_state_mut(guid) {
            s.unbalancing_strike_timer_ms = 30_000;
            s.disrupting_shout_timer_ms = 15_000;
            s.command_timer_ms = 40_000;
        }
        // Implemented (S19d, `boss_razuvious.cpp:95`): `CallForHelp(30)`
        // via `call_assistance` (same Basic/EventAI-only approximation as
        // the understudy aggro arm).
        self.call_assistance(guid, 30.0);
    }

    pub(super) fn razuvious_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Waypoint 6 triggers the RP chain.
        // Recorded deviation (S19d, `boss_razuvious.cpp` RP chain): the
        // `WAYPOINT_MOTION_TYPE` gate is unmodeled (the dispatcher carries
        // only the point id); the supported behavior gates on point 6.
        if point_id != 6 {
            return;
        }
        if let Some(s) = self.razuvious_state_mut(guid) {
            s.rp_turn_to_trainee_timer_ms = 0;
            s.rp_turn_to_trainee_pending = true;
            s.rp_emote_shout_timer_ms = 1000;
            s.rp_emote_shout_pending = true;
            s.rp_add_turn_timer_ms = 1750;
            s.rp_add_turn_pending = true;
            s.rp_add_talk_timer_ms = 3500;
            s.rp_add_talk_pending = true;
            s.rp_add_salute_timer_ms = 8000;
            s.rp_add_salute_pending = true;
            s.rp_add_turn_back_timer_ms = 12_000;
            s.rp_add_turn_back_pending = true;
            s.rp_add_attack_timer_ms = 12_500;
            s.rp_add_attack_pending = true;
        }
    }

    fn razuvious_rp_buddy(&mut self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let buddy = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Razuvious(s)) => Some(s.rp_buddy),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if buddy == ObjectGuid::EMPTY || !self.creatures.contains_key(&buddy) {
            None
        } else {
            Some(buddy)
        }
    }

    #[allow(clippy::too_many_lines)] // long update body
    fn razuvious_update_rp(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // RP emote arms : numeric
        // emote ids resolved from the buddy latch writes through the
        // `DkUnderstudy` accessor. Facing turns implemented.
        let fire = |pending: bool, timer: u32| pending && timer <= diff_ms;
        let buddy = self.razuvious_rp_buddy(guid);
        // TURN_TO_TRAINEE.
        let go = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Razuvious(s)) => Some(fire(
                    s.rp_turn_to_trainee_pending,
                    s.rp_turn_to_trainee_timer_ms,
                )),
                _ => None,
            })
            .unwrap_or(false);
        if go {
            if let Some(s) = self.razuvious_state_mut(guid) {
                s.rp_turn_to_trainee_pending = false;
            }
            // `set_facing_to_object(b)`.
            if let Some(b) = buddy {
                self.set_facing_to_object(guid, b);
            }
        }
        // Decrement pending RP timers. Emotes and the buddy latch
        // fire below, outside the state borrow (`&mut self` calls).
        let (mut face_buddy_turn, mut face_buddy_turn_back) = (false, false);
        let (mut shout, mut talk, mut salute, mut attack) = (false, false, false, false);
        if let Some(s) = self.razuvious_state_mut(guid) {
            for (p, t) in [
                (
                    &mut s.rp_turn_to_trainee_pending,
                    &mut s.rp_turn_to_trainee_timer_ms,
                ),
                (
                    &mut s.rp_emote_shout_pending,
                    &mut s.rp_emote_shout_timer_ms,
                ),
                (&mut s.rp_add_turn_pending, &mut s.rp_add_turn_timer_ms),
                (&mut s.rp_add_talk_pending, &mut s.rp_add_talk_timer_ms),
                (&mut s.rp_add_salute_pending, &mut s.rp_add_salute_timer_ms),
                (
                    &mut s.rp_add_turn_back_pending,
                    &mut s.rp_add_turn_back_timer_ms,
                ),
                (&mut s.rp_add_attack_pending, &mut s.rp_add_attack_timer_ms),
            ] {
                if *p {
                    *t = t.saturating_sub(diff_ms);
                }
            }
            // ADD_TURN latches the buddy understudy out of its
            // attack emote ; ADD_ATTACK restores it
            // . Facing fires below, outside the
            // state borrow.
            if s.rp_add_turn_pending && s.rp_add_turn_timer_ms == 0 {
                s.rp_add_turn_pending = false;
                face_buddy_turn = true;
            }
            if s.rp_emote_shout_pending && s.rp_emote_shout_timer_ms == 0 {
                s.rp_emote_shout_pending = false;
                shout = true;
            }
            if s.rp_add_talk_pending && s.rp_add_talk_timer_ms == 0 {
                s.rp_add_talk_pending = false;
                talk = true;
            }
            if s.rp_add_salute_pending && s.rp_add_salute_timer_ms == 0 {
                s.rp_add_salute_pending = false;
                salute = true;
            }
            if s.rp_add_turn_back_pending && s.rp_add_turn_back_timer_ms == 0 {
                s.rp_add_turn_back_pending = false;
                face_buddy_turn_back = true;
            }
            if s.rp_add_attack_pending && s.rp_add_attack_timer_ms == 0 {
                s.rp_add_attack_pending = false;
                attack = true;
            }
        }
        // Shout : exclamation on
        // Razuvious himself (`EMOTE_ONESHOT_EXCLAMATION` = 5).
        if shout {
            self.handle_emote_command(guid, 5);
        }
        // `set_facing_to_object(m_creature)` + turn latch
        // stop the buddy's attack
        // emote, stand pose.
        if face_buddy_turn {
            if let Some(b) = buddy {
                self.set_facing_to_object(b, guid);
                if let Some(u) = self.dk_understudy_state_mut(b) {
                    u.attack_timer_ms = 0;
                    u.run_attack = false;
                }
                let _ = self.unit_set_emote_state(b, 26);
            }
        }
        // Talk/salute : one-shots on
        // the buddy (`EMOTE_ONESHOT_TALK` = 1, `SALUTE` = 66).
        if talk {
            if let Some(b) = buddy {
                self.handle_emote_command(b, 1);
            }
        }
        if salute {
            if let Some(b) = buddy {
                self.handle_emote_command(b, 66);
            }
        }
        // `set_facing_to_object(16211-anchor)`
        //.
        if face_buddy_turn_back {
            if let Some(b) = buddy {
                if let Some(other) = self.nearest_creature_with_entry(b, 16_211, 5.0) {
                    self.set_facing_to_object(b, other);
                }
            }
        }
        // Re-attack : ready pose
        // plus the latch restart on the buddy.
        if attack {
            if let Some(b) = buddy {
                let _ = self.unit_set_emote_state(b, 333);
                if let Some(u) = self.dk_understudy_state_mut(b) {
                    u.attack_timer_ms = 500;
                    u.run_attack = true;
                }
            }
        }
    }

    pub(super) fn razuvious_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.ai_in_combat(guid) {
            self.razuvious_update_rp(guid, diff_ms);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Home-range evade check.
        if !self.naxx_handle_evade_out_of_home(guid) {
            return;
        }
        // Unbalancing Strike.
        let due = {
            let Some(s) = self.razuvious_state_mut(guid) else {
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
            self.do_cast_spell_if_can(guid, RAZ_SPELL_UNBALANCING_STRIKE, CastTarget::Unit(victim));
            if let Some(s) = self.razuvious_state_mut(guid) {
                s.unbalancing_strike_timer_ms = 30_000;
            }
        }
        // Disrupting Shout.
        let due = {
            let Some(s) = self.razuvious_state_mut(guid) else {
                return;
            };
            if s.disrupting_shout_timer_ms < diff_ms {
                true
            } else {
                s.disrupting_shout_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.do_cast_spell_if_can(guid, RAZ_SPELL_DISRUPTING_SHOUT, CastTarget::Unit(victim));
            self.do_script_text(RAZ_EMOTE_SHOUT, guid, None, -1);
            if let Some(s) = self.razuvious_state_mut(guid) {
                s.disrupting_shout_timer_ms = 25_000;
            }
        }
        // Command.
        let due = {
            let Some(s) = self.razuvious_state_mut(guid) else {
                return;
            };
            if s.command_timer_ms < diff_ms {
                true
            } else {
                s.command_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let say = match self.rng.urand(0, 3) {
                0 => RAZ_SAY_COMMAND1,
                1 => RAZ_SAY_COMMAND2,
                2 => RAZ_SAY_COMMAND3,
                _ => RAZ_SAY_COMMAND4,
            };
            self.do_script_text(say, guid, None, -1);
            let next = self.rng.urand(30_000, 60_000);
            if let Some(s) = self.razuvious_state_mut(guid) {
                s.command_timer_ms = next;
            }
        }
    }

    // ---- boss_sapphiron (`boss_sapphironAI`) ----
    pub(super) fn sapphiron_reset(&mut self, guid: ObjectGuid) {
        self.remove_auras_due_to_spell(guid, SAPP_SPELL_FROST_AURA);
        self.remove_auras_due_to_spell(guid, SAPP_AURA_STUN_IMMUNE_EXTRA);
        self.sapphiron_unsummon_wing_buffet(guid);
        self.sapphiron_delete_ice_blocks(guid);
        // Recorded deviation (S19d, `boss_sapphiron.cpp:287`): the
        // `setHover(false, onReset=true)` hover reset is unmodeled (no hover
        // seam); the supported behavior keeps the `SetCombatMovement(true)`
        // write below.
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = true;
        }
        if let Some(s) = self.sapphiron_state_mut(guid) {
            s.phase = SAPP_PHASE_GROUND;
            s.berserk_timer_ms = 900_000;
            s.icebolt_count = 0;
            s.icebolt_targets.clear();
            s.wing_buffet_creature = ObjectGuid::EMPTY;
            s.force_target_update_timer_ms = 0;
            s.move_to_fly_timer_ms = 0;
            s.liftoff_timer_ms = 0;
            s.liftoff_pending = false;
            s.land_timer_ms = 0;
            s.land_pending = false;
            s.landed_timer_ms = 0;
            s.landed_pending = false;
            s.icebolt_timer_ms = 0;
            s.blizzard_timer_ms = 0;
            s.life_drain_timer_ms = 0;
            s.tail_sweep_timer_ms = 0;
            s.cleave_timer_ms = 0;
            s.frost_breath_dummy_timer_ms = 0;
            s.frost_breath_dummy_pending = false;
            s.frost_breath_cast_timer_ms = 0;
            s.frost_breath_cast_pending = false;
        }
        if self.instance_get_data(NAX_TYPE_SAPPHIRON) != Some(DONE) {
            self.instance_set_data(NAX_TYPE_SAPPHIRON, NAX_NOT_STARTED);
        }
    }

    fn sapphiron_unsummon_wing_buffet(&mut self, guid: ObjectGuid) {
        let buffet = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Sapphiron(s)) => Some(s.wing_buffet_creature),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if buffet != ObjectGuid::EMPTY && self.creatures.contains_key(&buffet) {
            self.despawn_creature_now(buffet, 0);
        }
        if let Some(s) = self.sapphiron_state_mut(guid) {
            s.wing_buffet_creature = ObjectGuid::EMPTY;
        }
    }

    fn sapphiron_delete_ice_blocks(&mut self, guid: ObjectGuid) {
        // Gameobject delete (`DeleteLater` on `GO_ICEBLOCK` 181247 in
        // 300yd): despawn each in range (GO seam).
        let me = self.unit_position(guid).unwrap_or_default();
        let mut blocks = Vec::new();
        for (g, go) in &self.gameobjects {
            if go.info.id != SAPP_GO_ICEBLOCK {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 300.0 * 300.0 {
                    blocks.push(*g);
                }
            }
        }
        for b in blocks {
            self.despawn_gameobject_now(b);
        }
    }

    #[allow(clippy::unused_self)]
    pub(super) fn sapphiron_attack_start(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Gated outside the ground phase (; gate unmodeled; routed via
        // `creature_script_attack_start`).
        let _ = guid;
    }

    #[allow(clippy::unused_self)]
    pub(super) fn sapphiron_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        // Melee-Z-limit stop : when hover lifts
        // the Z limit, attackers that can reach stop their swing.
        // Recorded deviation (S19d, `boss_sapphiron.cpp:162-166`): the
        // melee-Z-limit stop (`GetMeleeZLimit` /
        // `CanReachWithMeleeSpellAttack` / `SendMeleeAttackStop`) is
        // unmodeled (no Z-limit seam); the supported behavior lets the
        // damage gate fall through.
        let _ = guid;
    }

    pub(super) fn sapphiron_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let ground = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Sapphiron(s)) => Some(s.phase == SAPP_PHASE_GROUND),
                _ => None,
            })
            .unwrap_or(false);
        if !ground {
            return;
        }
        self.instance_set_data(NAX_TYPE_SAPPHIRON, IN_PROGRESS);
        if let Some(s) = self.sapphiron_state_mut(guid) {
            s.life_drain_timer_ms = 12_000;
            s.blizzard_timer_ms = 10_000;
            s.move_to_fly_timer_ms = 40_000;
            s.tail_sweep_timer_ms = 12_000;
            s.cleave_timer_ms = 5000;
        }
    }

    pub(super) fn sapphiron_just_died(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, SAPP_SPELL_SAPPHIRON_DIES, CastTarget::SelfCast);
        self.sapphiron_unsummon_wing_buffet(guid);
        self.sapphiron_delete_ice_blocks(guid);
        self.instance_set_data(NAX_TYPE_SAPPHIRON, DONE);
    }

    pub(super) fn sapphiron_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Liftoff arrival schedules the liftoff event.
        if point_id != SAPP_MOVE_POINT_LIFTOFF {
            return;
        }
        let lifting = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Sapphiron(s)) => Some(s.phase == SAPP_PHASE_LIFT_OFF),
                _ => None,
            })
            .unwrap_or(false);
        if lifting {
            if let Some(s) = self.sapphiron_state_mut(guid) {
                s.liftoff_timer_ms = 250;
                s.liftoff_pending = true;
            }
        }
    }

    fn sapphiron_reschedule_icebolt(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.sapphiron_state_mut(guid) {
            if s.icebolt_count + 1 < 5 {
                s.icebolt_count += 1;
                s.icebolt_timer_ms = 3500;
            } else {
                s.frost_breath_dummy_timer_ms = 1500;
                s.frost_breath_dummy_pending = true;
            }
        }
    }

    fn sapphiron_do_ice_bolt(&mut self, guid: ObjectGuid) {
        // Icebolt up to 5 distinct threat-list players: alive
        // players not already targeted, random pick.
        let targeted: Vec<ObjectGuid> = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Sapphiron(s)) => Some(s.icebolt_targets.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let list = self.threat_targets_sorted(guid);
        if list.len() <= targeted.len() {
            self.sapphiron_reschedule_icebolt(guid);
            return;
        }
        let mut suitable: Vec<ObjectGuid> = Vec::new();
        for t in list {
            if !self.players.contains_key(&t) || !self.unit_is_alive(t) || targeted.contains(&t) {
                continue;
            }
            suitable.push(t);
        }
        if suitable.is_empty() {
            self.sapphiron_reschedule_icebolt(guid);
            return;
        }
        let n = u32::try_from(suitable.len()).unwrap_or(1).saturating_sub(1);
        let target = suitable[usize::try_from(self.rng.urand(0, n)).unwrap_or(0)];
        if let Some(s) = self.sapphiron_state_mut(guid) {
            s.icebolt_targets.push(target);
        }
        // `set_facing_to_object` on the target.
        self.set_facing_to_object(guid, target);
        self.do_cast_spell_if_can(guid, SAPP_SPELL_ICEBOLT, CastTarget::Unit(target));
        self.sapphiron_reschedule_icebolt(guid);
    }

    fn sapphiron_set_hover(&mut self, guid: ObjectGuid, on: bool, on_reset: bool) {
        // Recorded deviation (S19d, `boss_sapphiron.cpp:270-287`): the hover
        // dance remainder (`RemoveAllAttackers`, `REACT_*` swaps,
        // liftoff/land emotes, `SetHover`, melee-Z-limit set/clear,
        // `UpdateCombatState`) is unmodeled; the supported behavior keeps
        // the interrupt + attack-stop + combat-movement mirror below.
        // Combat movement is mirrored on the ai field:
        if on {
            self.interrupt_non_melee_spells(guid, false, 0);
            self.attack_stop(guid);
        }
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = !on;
        }
        let _ = on_reset;
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn sapphiron_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let phase = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Sapphiron(s)) => Some(s.phase),
                _ => None,
            })
            .unwrap_or(SAPP_PHASE_GROUND);
        if phase == SAPP_PHASE_GROUND {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
            // `UpdateReachable`: chase-reachability evade
            // at 10 s. The max-chase-distance + LOS arms are
            // unmodeled (named remainder); the motion-master
            // reachability drives the timer.
            let chasing = self.motion_type_of(guid) == crate::motion::CHASE_MOTION_TYPE;
            let over = if chasing && !self.chase_reachable_of(guid) {
                let next = self
                    .sapphiron_state_mut(guid)
                    .map_or(diff_ms, |s| s.unreachable_timer_ms.saturating_add(diff_ms));
                if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.unreachable_timer_ms = next;
                }
                next > 10_000
            } else {
                if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.unreachable_timer_ms = 0;
                }
                false
            };
            if over {
                self.enter_evade_mode(guid);
                return;
            }
            let force = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Sapphiron(s)) => Some(s.force_target_update_timer_ms),
                    _ => None,
                })
                .unwrap_or(0);
            if force > 0 {
                if let Some(s) = self.sapphiron_state_mut(guid) {
                    if force < diff_ms {
                        s.force_target_update_timer_ms = 0;
                    } else {
                        s.force_target_update_timer_ms -= diff_ms;
                    }
                }
                // Recorded deviation (S19d, `boss_sapphiron.cpp:333`): the
                // forced `ForceValuesUpdateAtIndex(UNIT_FIELD_TARGET)`
                // visibility hack is unmodeled (client-visibility only); the
                // supported behavior keeps threat-driven targeting.
            }
        } else if self.threat_targets_sorted(guid).is_empty() {
            self.enter_evade_mode(guid);
            return;
        }
        // Frost aura upkeep.
        if !self.unit_has_aura(guid, SAPP_SPELL_FROST_AURA) {
            self.do_cast_spell_if_can(guid, SAPP_SPELL_FROST_AURA, CastTarget::SelfCast);
        }
        // MOVE_TO_FLY (skipped below 10%).
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.phase != SAPP_PHASE_GROUND {
                false
            } else if s.move_to_fly_timer_ms < diff_ms {
                true
            } else {
                s.move_to_fly_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.creature_health_percent(guid) > 10.0 {
            // Implemented (S19d, `boss_sapphiron.cpp:365`): motion
            // clear + `MovePoint(LIFTOFF)` to (3521.3, -5237.56, 138.261)
            // with `SetTargetGuid(0)`. Recorded deviation: the
            // `ClearUnitState(MELEE_ATTACKING)` half is unmodeled (no
            // melee-attacking state seam).
            self.motion_clear(guid);
            self.creature_move_point(
                guid,
                SAPP_MOVE_POINT_LIFTOFF,
                Position::new(3521.3, -5237.56, 138.261, 0.0),
                crate::motion::MOVE_FLY_MODE,
                0.0,
                0.0,
            );
            self.bot_set_target(guid, ObjectGuid::EMPTY);
            if let Some(s) = self.sapphiron_state_mut(guid) {
                s.phase = SAPP_PHASE_LIFT_OFF;
            }
        }
        // LIFTOFF.
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.liftoff_pending && s.liftoff_timer_ms <= diff_ms {
                s.liftoff_pending = false;
                true
            } else {
                if s.liftoff_pending {
                    s.liftoff_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            if let Some(s) = self.sapphiron_state_mut(guid) {
                s.phase = SAPP_PHASE_AIR_BOLTS;
                s.icebolt_count = 0;
                s.icebolt_timer_ms = 6000;
            }
            if let Some(wg) = self.summon_creature(
                SAPP_NPC_WING_BUFFET,
                self.unit_position(guid).unwrap_or_default(),
                guid,
                SAPP_TEMPSUMMON_MANUAL_DESPAWN,
                0,
            ) {
                // `wing_buffet_creature` records the summon above.
                self.do_cast_spell_if_can(wg, SAPP_SPELL_PERIODIC_BUFFET, CastTarget::SelfCast);
                if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.wing_buffet_creature = wg;
                }
            }
            self.sapphiron_set_hover(guid, true, false);
        }
        // LAND.
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.land_pending && s.land_timer_ms <= diff_ms {
                s.land_pending = false;
                true
            } else {
                if s.land_pending {
                    s.land_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            // Implemented (S19d, `boss_sapphiron.cpp:390`): re-wait 100ms
            // while a non-melee cast is running; land otherwise.
            if self.bot_casting_spell(guid).is_some() {
                if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.land_pending = true;
                    s.land_timer_ms = 100;
                }
                return;
            }
            self.sapphiron_delete_ice_blocks(guid);
            self.sapphiron_set_hover(guid, false, false);
            if let Some(s) = self.sapphiron_state_mut(guid) {
                s.phase = SAPP_PHASE_LANDING;
                s.landed_timer_ms = 4000;
                s.landed_pending = true;
            }
        }
        // LANDED.
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.landed_pending && s.landed_timer_ms <= diff_ms {
                s.landed_pending = false;
                true
            } else {
                if s.landed_pending {
                    s.landed_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            self.sapphiron_delete_ice_blocks(guid);
            let roll_8 = self.rng.urand(50_000, 70_000);
            if let Some(s) = self.sapphiron_state_mut(guid) {
                s.life_drain_timer_ms = 3000;
                s.blizzard_timer_ms = 1000;
                s.move_to_fly_timer_ms = roll_8;
                s.tail_sweep_timer_ms = 12_000;
                s.cleave_timer_ms = 5000;
                s.phase = SAPP_PHASE_GROUND;
            }
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = true;
            }
            // `Clear(false)` + `SelectHostileTarget`: victim
            // selection rides the combat drive; the motion reset is explicit.
            self.motion_clear(guid);
        }
        // ICEBOLT.
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.icebolt_timer_ms != 0 && s.icebolt_timer_ms < diff_ms {
                s.icebolt_timer_ms = 0;
                true
            } else {
                if s.icebolt_timer_ms != 0 {
                    s.icebolt_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            self.sapphiron_do_ice_bolt(guid);
        }
        // FROST_BREATH_DUMMY.
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.frost_breath_dummy_pending && s.frost_breath_dummy_timer_ms <= diff_ms {
                s.frost_breath_dummy_pending = false;
                true
            } else {
                if s.frost_breath_dummy_pending {
                    s.frost_breath_dummy_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            self.sapphiron_unsummon_wing_buffet(guid);
            if self.do_cast_spell_if_can(guid, SAPP_SPELL_FROST_BREATH_DUMMY, CastTarget::SelfCast)
            {
                if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.frost_breath_cast_timer_ms = 500;
                    s.frost_breath_cast_pending = true;
                }
            } else if let Some(s) = self.sapphiron_state_mut(guid) {
                s.frost_breath_dummy_timer_ms = 100;
                s.frost_breath_dummy_pending = true;
            }
        }
        // FROST_BREATH_CAST.
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.frost_breath_cast_pending && s.frost_breath_cast_timer_ms <= diff_ms {
                s.frost_breath_cast_pending = false;
                true
            } else {
                if s.frost_breath_cast_pending {
                    s.frost_breath_cast_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, SAPP_SPELL_FROST_BREATH, CastTarget::SelfCast) {
                if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.land_timer_ms = 7000;
                    s.land_pending = true;
                }
            } else if let Some(s) = self.sapphiron_state_mut(guid) {
                s.frost_breath_cast_timer_ms = 100;
                s.frost_breath_cast_pending = true;
            }
        }
        // BLIZZARD.
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.blizzard_timer_ms < diff_ms {
                true
            } else {
                s.blizzard_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Targets a random player
            // (`SELECT_FLAG_PLAYER_NOT_GM`), offsets the summon
            // by a 5yd random angle, and summons `NPC_BLIZZARD`
            // at z=138.0.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x200) {
                let pos = self.unit_position(target).unwrap_or_default();
                let angle = self.rng.frand(0.0, core::f32::consts::PI * 2.0);
                let summoned = self.summon_creature(
                    NAX_NPC_BLIZZARD,
                    Position::new(
                        pos.x + angle.cos() * 5.0,
                        pos.y + angle.sin() * 5.0,
                        138.0,
                        0.0,
                    ),
                    guid,
                    NAX_TEMPSUMMON_TIMED_DESPAWN,
                    30_000,
                );
                if summoned.is_some() {
                    if let Some(s) = self.sapphiron_state_mut(guid) {
                        s.blizzard_timer_ms = 20_000;
                    }
                } else if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.blizzard_timer_ms = 100;
                }
            } else if let Some(s) = self.sapphiron_state_mut(guid) {
                s.blizzard_timer_ms = 100;
            }
        }
        // LIFE DRAIN.
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.life_drain_timer_ms < diff_ms {
                true
            } else {
                s.life_drain_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, SAPP_SPELL_LIFE_DRAIN, CastTarget::SelfCast) {
                if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.life_drain_timer_ms = 24_000;
                }
            } else if let Some(s) = self.sapphiron_state_mut(guid) {
                s.life_drain_timer_ms = 100;
            }
        }
        // TAIL SWEEP.
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.tail_sweep_timer_ms < diff_ms {
                true
            } else {
                s.tail_sweep_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, SAPP_SPELL_TAIL_SWEEP, CastTarget::SelfCast) {
                let next = self.rng.urand(7000, 10_000);
                if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.tail_sweep_timer_ms = next;
                }
            } else if let Some(s) = self.sapphiron_state_mut(guid) {
                s.tail_sweep_timer_ms = 100;
            }
        }
        // CLEAVE.
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(victim) = self.unit_victim(guid) {
                if self.do_cast_spell_if_can(guid, SAPP_SPELL_CLEAVE, CastTarget::Unit(victim)) {
                    let next = self.rng.urand(5000, 10_000);
                    if let Some(s) = self.sapphiron_state_mut(guid) {
                        s.cleave_timer_ms = next;
                    }
                } else if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.cleave_timer_ms = 100;
                }
            } else if let Some(s) = self.sapphiron_state_mut(guid) {
                s.cleave_timer_ms = 100;
            }
        }
        // Berserk (any phase; repeats at 300s).
        let due = {
            let Some(s) = self.sapphiron_state_mut(guid) else {
                return;
            };
            if s.berserk_timer_ms < diff_ms {
                true
            } else {
                s.berserk_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, SAPP_SPELL_BESERK, CastTarget::SelfCast) {
                self.do_script_text(SAPP_EMOTE_ENRAGE, guid, None, -1);
                if let Some(s) = self.sapphiron_state_mut(guid) {
                    s.berserk_timer_ms = 300_000;
                }
            } else if let Some(s) = self.sapphiron_state_mut(guid) {
                s.berserk_timer_ms = 100;
            }
        }
        let ground_now = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Sapphiron(s)) => Some(s.phase == SAPP_PHASE_GROUND),
                _ => None,
            })
            .unwrap_or(false);
        if ground_now {
            // Melee swings tick globally; nothing to do here.
        }
    }

    // ---- npc_sapphiron_blizzardAI ----
    // Reset/JustRespawned/AttackStart/MoveInLineOfSight/Aggro
    // are noops.
    pub(super) fn sapphiron_blizzard_reset(&mut self, guid: ObjectGuid) {
        // Reset : wander distance plus passive
        // react.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.wander_distance = 60.0;
        }
        self.unit_set_react_state(guid, REACT_PASSIVE);
        if let Some(s) = self.sapphiron_blizzard_state_mut(guid) {
            s.event_timer_ms = 10;
            s.previous_targets.clear();
        }
        let _ = guid;
    }

    pub(super) fn sapphiron_blizzard_movement_inform(&mut self, guid: ObjectGuid, _point_id: u32) {
        self.sapphiron_blizzard_pick_new_target(guid);
        if let Some(s) = self.sapphiron_blizzard_state_mut(guid) {
            s.event_timer_ms = 8000;
        }
    }

    fn sapphiron_blizzard_set_random_move(&mut self, guid: ObjectGuid) {
        // Motion clear + `MoveRandom` when the generator is not
        // already random.
        if self.motion_type_of(guid) == crate::motion::RANDOM_MOTION_TYPE {
            return;
        }
        self.motion_clear(guid);
        self.creature_move_random(guid, true, 0.0, 0);
    }

    fn sapphiron_blizzard_pick_new_target(&mut self, guid: ObjectGuid) {
        // Semi-far target pick : player-only threat
        // filtering (skip tank), 15 yd minimum distance,
        // `MovePoint(1, x, y, z, MOVE_PATHFINDING)` below.
        let sapp = self.find_creature_by_entry(NAX_NPC_SAPPHIRON);
        if sapp.is_none() {
            self.sapphiron_blizzard_set_random_move(guid);
            return;
        }
        let list = self.threat_targets_sorted(sapp.unwrap_or(guid));
        if list.len() < 2 {
            self.sapphiron_blizzard_set_random_move(guid);
            return;
        }
        let targeted: Vec<ObjectGuid> = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::SapphironBlizzard(s)) => Some(s.previous_targets.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let mut suitable: Vec<ObjectGuid> = Vec::new();
        for t in list.into_iter().skip(1) {
            if !self.players.contains_key(&t) || targeted.contains(&t) {
                continue;
            }
            if let (Some(me), Some(tp)) = (self.unit_position(guid), self.unit_position(t)) {
                let dx = me.x - tp.x;
                let dy = me.y - tp.y;
                if dx * dx + dy * dy < 15.0 * 15.0 {
                    continue;
                }
            }
            suitable.push(t);
        }
        if suitable.is_empty() {
            self.sapphiron_blizzard_set_random_move(guid);
            return;
        }
        let n = u32::try_from(suitable.len()).unwrap_or(1).saturating_sub(1);
        let target = suitable[usize::try_from(self.rng.urand(0, n)).unwrap_or(0)];
        if let Some(s) = self.sapphiron_blizzard_state_mut(guid) {
            s.previous_targets.push(target);
        }
        if let Some(tp) = self.unit_position(target) {
            self.creature_move_point(guid, 1, tp, crate::motion::MOVE_PATHFINDING, 0.0, 0.0);
        }
    }

    pub(super) fn sapphiron_blizzard_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.sapphiron_blizzard_state_mut(guid) else {
                return;
            };
            if s.event_timer_ms != 0 && s.event_timer_ms <= diff_ms {
                true
            } else {
                if s.event_timer_ms != 0 {
                    s.event_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            self.sapphiron_blizzard_pick_new_target(guid);
            let next = self.rng.urand(8000, 10_000);
            if let Some(s) = self.sapphiron_blizzard_state_mut(guid) {
                s.event_timer_ms = next;
            }
        }
    }

    // ---- npc_tesla_coilAI ----
    pub(super) fn tesla_coil_reset(&mut self, guid: ObjectGuid) {
        // `SetWanderDistance(0.01)` + `SetDefaultMovementType(RANDOM)` +
        // motion `Initialize`.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.wander_distance = 0.01;
            c.default_movement_type = crate::motion::RANDOM_MOTION_TYPE;
        }
        self.motion_clear(guid);
        if let Some(s) = self.tesla_coil_state_mut(guid) {
            s.shock_timer_ms = 0;
            s.had_link = true;
        }
    }

    #[allow(dead_code)] // dispatched (S19d)
    fn tesla_coil_reapply_chain(&mut self, guid: ObjectGuid, entry: u32, linked: ObjectGuid) {
        if let Some(s) = self.tesla_coil_state_mut(guid) {
            s.linked_guid = linked;
            s.to_feugen = entry == THAD_NPC_FEUGEN;
        }
        let chain = if entry == THAD_NPC_FEUGEN {
            THAD_SPELL_FEUGEN_CHAIN
        } else {
            THAD_SPELL_STALAGG_CHAIN
        };
        self.do_cast_spell_if_can(guid, chain, CastTarget::SelfCast);
    }

    pub(super) fn tesla_coil_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (linked, to_feugen) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::TeslaCoil(s)) => Some((s.linked_guid, s.to_feugen)),
                _ => None,
            })
            .unwrap_or((ObjectGuid::EMPTY, false));
        let Some(add) = Some(linked).filter(|g| self.creatures.contains_key(g)) else {
            return;
        };
        if self.ai_in_combat(add) && !self.ai_in_combat(guid) {
            self.set_in_combat_with_zone(guid);
        }
        // 60yd link check.
        let far = match (self.unit_position(guid), self.unit_position(add)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy > 60.0 * 60.0
            }
            _ => false,
        };
        if far {
            // `interrupt_non_melee_spells` (tesla link-loss).
            self.interrupt_non_melee_spells(guid, true, 0);
            if self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::TeslaCoil(s)) => Some(s.had_link),
                    _ => None,
                })
                .unwrap_or(false)
            {
                self.do_script_text(THAD_EMOTE_LOSING_LINK, guid, None, -1);
                if let Some(s) = self.tesla_coil_state_mut(guid) {
                    s.had_link = false;
                }
            }
            let due = {
                let Some(s) = self.tesla_coil_state_mut(guid) else {
                    return;
                };
                if s.shock_timer_ms < diff_ms {
                    s.shock_timer_ms = 1500;
                    true
                } else {
                    s.shock_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // Targets the nearest player (`ATTACKING_TARGET_NEAREST`,
                // `SELECT_FLAG_PLAYER`).
                if let Some(t) = self.select_attacking_target(guid, 3, 0, 0x002) {
                    self.do_cast_spell_if_can(guid, THAD_SPELL_SHOCK, CastTarget::Unit(t));
                }
            }
        } else {
            if let Some(s) = self.tesla_coil_state_mut(guid) {
                s.shock_timer_ms = 0;
                s.had_link = true;
            }
            // `is_non_melee_spell_casted(true)` re-cast gate (;
            // reduced active-cast check).
            if self.bot_casting_spell(guid).is_none() {
                self.do_cast_spell_if_can(
                    guid,
                    if to_feugen {
                        THAD_SPELL_FEUGEN_CHAIN
                    } else {
                        THAD_SPELL_STALAGG_CHAIN
                    },
                    CastTarget::SelfCast,
                );
            }
        }
    }

    // ---- Shared boss_thaddiusAddsAI base ----
    // `is_stalagg` selects Stalagg vs Feugen lines (
    // `m_SorF`); the two derived AIs share these helpers.
    fn thaddius_adds_reset(&mut self, guid: ObjectGuid, is_stalagg: bool) {
        if is_stalagg {
            if let Some(s) = self.stalagg_state_mut(guid) {
                s.fake_death = false;
                s.fake_death_timer_ms = 0;
                s.both_death = false;
                s.time_since_pull_ms = 0;
                s.warstomp_timer_ms = 0;
                s.powersurge_timer_ms = 0;
                s.magnetic_pull_timer_ms = 0;
            }
        } else if let Some(s) = self.feugen_state_mut(guid) {
            s.fake_death = false;
            s.fake_death_timer_ms = 0;
            s.both_death = false;
            s.time_since_pull_ms = 0;
            s.warstomp_timer_ms = 0;
            s.static_field_timer_ms = 0;
        }
        // Fake-death undo :
        // unflag, full-health restore, stand state.
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            THAD_UNIT_FLAG_NOT_SELECTABLE,
        );
        let max_hp = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max_hp);
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, THAD_STAND_STATE_STAND);
    }

    fn thaddius_adds_other_add(
        &mut self,
        guid: ObjectGuid,
        is_stalagg: bool,
    ) -> Option<ObjectGuid> {
        let other = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Stalagg(s)) => Some(s.other_add),
                Some(CreatureScriptAi::Feugen(s)) => Some(s.other_add),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        let _ = is_stalagg;
        if other == ObjectGuid::EMPTY || !self.creatures.contains_key(&other) {
            None
        } else {
            Some(other)
        }
    }

    fn thaddius_adds_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid, is_stalagg: bool) {
        let fake = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Stalagg(s)) => Some(s.fake_death),
                Some(CreatureScriptAi::Feugen(s)) => Some(s.fake_death),
                _ => None,
            })
            .unwrap_or(true);
        if fake {
            return;
        }
        self.set_in_combat_with_zone(guid);
        self.instance_set_data(NAX_TYPE_THADDIUS, IN_PROGRESS);
        if let Some(other) = self.thaddius_adds_other_add(guid, is_stalagg) {
            if !self.ai_in_combat(other) {
                self.attack_start(other, who);
            }
        }
        // Per-add event schedules.
        // Feugen never schedules magnetic pull (stalagg drives it).
        let warstomp = self.rng.urand(15_000, 20_000);
        let powersurge = self.rng.urand(25_000, 30_000);
        if is_stalagg {
            if let Some(s) = self.stalagg_state_mut(guid) {
                s.warstomp_timer_ms = warstomp;
                s.powersurge_timer_ms = powersurge;
                s.magnetic_pull_timer_ms = THAD_MAGNETIC_PULL_TIMER;
            }
        } else if let Some(s) = self.feugen_state_mut(guid) {
            s.warstomp_timer_ms = warstomp;
            s.static_field_timer_ms = 6000;
        }
    }

    #[allow(dead_code)] // dispatched (S19d)
    fn thaddius_adds_just_reached_home(&mut self, guid: ObjectGuid, is_stalagg: bool) {
        self.instance_set_data(NAX_TYPE_THADDIUS, NAX_FAIL);
        let _ = (guid, is_stalagg);
    }

    #[allow(dead_code)] // dispatched (S19d)
    fn thaddius_adds_just_respawned(&mut self, guid: ObjectGuid, is_stalagg: bool) {
        // `JustRespawned` re-runs `Reset`.
        self.thaddius_adds_reset(guid, is_stalagg);
    }

    #[allow(dead_code)] // dispatched (S19d)
    #[allow(clippy::unused_self)]
    #[allow(dead_code)] // dispatched (S19d)
    fn thaddius_adds_attack_start(&mut self, guid: ObjectGuid, _who: ObjectGuid, is_stalagg: bool) {
        // Gated while fake-dead.
        // dispatched (S19d).
        let _ = (guid, is_stalagg);
    }

    #[allow(dead_code)] // dispatched (S19d)
    pub(super) fn thaddius_adds_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
        is_stalagg: bool,
    ) {
        // Fake-death on lethal damage.
        let hp = self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
        if *damage < hp {
            return;
        }
        let fake = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Stalagg(s)) => Some(s.fake_death),
                Some(CreatureScriptAi::Feugen(s)) => Some(s.fake_death),
                _ => None,
            })
            .unwrap_or(true);
        if fake {
            *damage = 0;
            return;
        }
        if let Some(other) = self.thaddius_adds_other_add(guid, is_stalagg) {
            let other_fake = self
                .ai
                .get(&other)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Stalagg(s)) => Some(s.fake_death),
                    Some(CreatureScriptAi::Feugen(s)) => Some(s.fake_death),
                    _ => None,
                })
                .unwrap_or(false);
            if other_fake {
                if is_stalagg {
                    if let Some(s) = self.stalagg_state_mut(guid) {
                        s.both_death = true;
                    }
                    if let Some(s) = self.feugen_state_mut(other) {
                        s.both_death = true;
                    }
                } else {
                    if let Some(s) = self.feugen_state_mut(guid) {
                        s.both_death = true;
                    }
                    if let Some(s) = self.stalagg_state_mut(other) {
                        s.both_death = true;
                    }
                }
                self.instance_set_data(NAX_TYPE_THADDIUS, NAX_SPECIAL);
            }
        }
        if is_stalagg {
            self.do_script_text(THAD_SAY_STAL_DEATH, guid, None, -1);
        } else {
            self.do_script_text(THAD_SAY_FEUG_DEATH, guid, None, -1);
        }
        *damage = 0;
        // Implemented (S19d, `boss_thaddius.cpp` adds `DamageTaken`): the
        // fake-death tableau: health 0, stop, `RemoveAllAurasOnDeath`,
        // `NOT_SELECTABLE`, motion clear+idle, `UNIT_STAND_STATE_DEAD`,
        // `AttackStop`. Recorded deviation: `ClearComboPointHolders` /
        // `ClearAllReactives` are unmodeled (no combo/reactive seam).
        self.interrupt_non_melee_spells(guid, false, 0);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), 0);
        self.stop_moving(guid);
        self.remove_all_auras(guid);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | THAD_UNIT_FLAG_NOT_SELECTABLE,
        );
        self.motion_clear(guid);
        self.creature_move_idle(guid);
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, THAD_STAND_STATE_DEAD);
        self.attack_stop(guid);
        if let Some(s) = self.stalagg_state_mut(guid) {
            if is_stalagg {
                s.fake_death_timer_ms = 5000;
                s.fake_death = true;
            }
        }
        if let Some(s) = self.feugen_state_mut(guid) {
            if !is_stalagg {
                s.fake_death_timer_ms = 5000;
                s.fake_death = true;
            }
        }
    }

    fn thaddius_adds_handle_revive(&mut self, guid: ObjectGuid, is_stalagg: bool) {
        self.thaddius_adds_reset(guid, is_stalagg);
        // `DoResetThreat` ; revive re-aggros the
        // nearest target like a fresh pull.
        self.do_reset_threat(guid);
        if let Some(t) = self.select_random_hostile(guid) {
            self.thaddius_adds_aggro(guid, t, is_stalagg);
        }
    }

    #[allow(clippy::too_many_lines)]
    fn thaddius_adds_handle_magnetic_pull(&mut self, guid: ObjectGuid, is_stalagg: bool) -> bool {
        let fake = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Stalagg(s)) => Some(s.fake_death),
                Some(CreatureScriptAi::Feugen(s)) => Some(s.fake_death),
                _ => None,
            })
            .unwrap_or(true);
        if fake {
            return false;
        }
        let my_victim = self.unit_victim(guid);
        let other = self.thaddius_adds_other_add(guid, is_stalagg);
        let Some(other_add) = other else {
            return false;
        };
        let other_fake = self
            .ai
            .get(&other_add)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Stalagg(s)) => Some(s.fake_death),
                Some(CreatureScriptAi::Feugen(s)) => Some(s.fake_death),
                _ => None,
            })
            .unwrap_or(true);
        if other_fake {
            return false;
        }
        let (Some(mine), Some(theirs)) = (my_victim, self.unit_victim(other_add)) else {
            return false;
        };
        // Threat swap (adds signed deltas; `add_threat`
        // takes f32 — integrator to confirm negative handling).
        let my_tank = self.threat_on(guid, mine);
        let my_other = self.threat_on(guid, theirs);
        let other_tank = self.threat_on(other_add, theirs);
        let other_mine = self.threat_on(other_add, mine);
        self.add_threat(guid, theirs, other_tank - my_other);
        self.add_threat(guid, mine, other_mine - my_tank);
        self.add_threat(other_add, mine, my_tank - other_mine);
        self.add_threat(other_add, theirs, my_other - other_tank);
        // `interrupt_non_melee_spells` x2 (magnetic pull).
        self.interrupt_non_melee_spells(guid, true, 0);
        self.interrupt_non_melee_spells(other_add, true, 0);
        self.do_cast_spell_if_can(guid, THAD_SPELL_MAGNETIC_PULL, CastTarget::Unit(theirs));
        self.do_cast_spell_if_can(other_add, THAD_SPELL_MAGNETIC_PULL, CastTarget::Unit(mine));
        self.attack_start(guid, theirs);
        self.attack_start(other_add, mine);
        true
    }

    #[allow(clippy::too_many_arguments)]
    #[allow(
        clippy::too_many_lines,
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools
    )] // long update body
    fn thaddius_adds_update(
        &mut self,
        guid: ObjectGuid,
        diff_ms: u32,
        is_stalagg: bool,
        warstomp: bool,
        static_field: bool,
        powersurge: bool,
        magnetic_pull: bool,
    ) {
        // Fake-death countdown.
        let fake = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Stalagg(s)) => {
                    Some((s.fake_death, s.fake_death_timer_ms, s.both_death))
                }
                Some(CreatureScriptAi::Feugen(s)) => {
                    Some((s.fake_death, s.fake_death_timer_ms, s.both_death))
                }
                _ => None,
            })
            .unwrap_or((false, 0, true));
        if fake.0 {
            let revive = if fake.1 < diff_ms {
                !fake.2
            } else {
                if is_stalagg {
                    if let Some(s) = self.stalagg_state_mut(guid) {
                        s.fake_death_timer_ms -= diff_ms;
                    }
                } else if let Some(s) = self.feugen_state_mut(guid) {
                    s.fake_death_timer_ms -= diff_ms;
                }
                false
            };
            if revive {
                self.thaddius_adds_handle_revive(guid, is_stalagg);
            }
            return;
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // `timeSincePull` accrues on combat ticks only here
        // (accrues before `events.Update`, same thing).
        if is_stalagg {
            if let Some(s) = self.stalagg_state_mut(guid) {
                s.time_since_pull_ms = s.time_since_pull_ms.saturating_add(diff_ms);
            }
        } else if let Some(s) = self.feugen_state_mut(guid) {
            s.time_since_pull_ms = s.time_since_pull_ms.saturating_add(diff_ms);
        }
        // Warstomp (pull-grace: delay to 5s after pull).
        if warstomp {
            let since_pull = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Stalagg(s)) => Some(s.time_since_pull_ms),
                    Some(CreatureScriptAi::Feugen(s)) => Some(s.time_since_pull_ms),
                    _ => None,
                })
                .unwrap_or(5000);
            let due = {
                let mut out = false;
                if is_stalagg {
                    if let Some(s) = self.stalagg_state_mut(guid) {
                        if s.warstomp_timer_ms < diff_ms {
                            out = true;
                        } else {
                            s.warstomp_timer_ms -= diff_ms;
                        }
                    }
                } else if let Some(s) = self.feugen_state_mut(guid) {
                    if s.warstomp_timer_ms < diff_ms {
                        out = true;
                    } else {
                        s.warstomp_timer_ms -= diff_ms;
                    }
                }
                out
            };
            if due {
                if since_pull < 5000 {
                    let wait = 5000 - since_pull;
                    if is_stalagg {
                        if let Some(s) = self.stalagg_state_mut(guid) {
                            s.warstomp_timer_ms = wait;
                        }
                    } else if let Some(s) = self.feugen_state_mut(guid) {
                        s.warstomp_timer_ms = wait;
                    }
                } else if self.do_cast_spell_if_can(guid, THAD_SPELL_WARSTOMP, CastTarget::SelfCast)
                {
                    let next = self.rng.urand(15_000, 20_000);
                    if is_stalagg {
                        if let Some(s) = self.stalagg_state_mut(guid) {
                            s.warstomp_timer_ms = next;
                        }
                    } else if let Some(s) = self.feugen_state_mut(guid) {
                        s.warstomp_timer_ms = next;
                    }
                } else if is_stalagg {
                    if let Some(s) = self.stalagg_state_mut(guid) {
                        s.warstomp_timer_ms = 100;
                    }
                } else if let Some(s) = self.feugen_state_mut(guid) {
                    s.warstomp_timer_ms = 100;
                }
            }
        }
        // Static Field (Feugen only).
        if static_field {
            let due = {
                let Some(s) = self.feugen_state_mut(guid) else {
                    return;
                };
                if s.static_field_timer_ms < diff_ms {
                    true
                } else {
                    s.static_field_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if self.do_cast_spell_if_can(guid, THAD_SPELL_STATIC_FIELD, CastTarget::SelfCast) {
                    if let Some(s) = self.feugen_state_mut(guid) {
                        s.static_field_timer_ms = 6000;
                    }
                } else if let Some(s) = self.feugen_state_mut(guid) {
                    s.static_field_timer_ms = 100;
                }
            }
        }
        // Power Surge (Stalagg only).
        if powersurge {
            let due = {
                let Some(s) = self.stalagg_state_mut(guid) else {
                    return;
                };
                if s.powersurge_timer_ms < diff_ms {
                    true
                } else {
                    s.powersurge_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if self.do_cast_spell_if_can(guid, THAD_SPELL_POWERSURGE, CastTarget::SelfCast) {
                    let next = self.rng.urand(25_000, 30_000);
                    if let Some(s) = self.stalagg_state_mut(guid) {
                        s.powersurge_timer_ms = next;
                    }
                } else if let Some(s) = self.stalagg_state_mut(guid) {
                    s.powersurge_timer_ms = 100;
                }
            }
        }
        // Magnetic Pull (stalagg only; feugen never schedules it).
        if magnetic_pull && is_stalagg {
            let due = {
                let Some(s) = self.stalagg_state_mut(guid) else {
                    return;
                };
                if s.magnetic_pull_timer_ms < diff_ms {
                    true
                } else {
                    s.magnetic_pull_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if self.thaddius_adds_handle_magnetic_pull(guid, is_stalagg) {
                    if let Some(s) = self.stalagg_state_mut(guid) {
                        s.magnetic_pull_timer_ms = THAD_MAGNETIC_PULL_TIMER;
                        s.time_since_pull_ms = 0;
                    }
                } else if let Some(s) = self.stalagg_state_mut(guid) {
                    s.magnetic_pull_timer_ms = 100;
                }
            }
        }
    }

    // ---- boss_stalaggAI ----
    pub(super) fn stalagg_reset(&mut self, guid: ObjectGuid) {
        self.thaddius_adds_reset(guid, true);
    }

    pub(super) fn stalagg_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.do_script_text(THAD_SAY_STAL_AGGRO, guid, None, -1);
        self.thaddius_adds_aggro(guid, who, true);
    }

    pub(super) fn stalagg_just_died(&mut self, guid: ObjectGuid) {
        // `bothDeath` + not-yet-SPECIAL sets SPECIAL (
        // `JustDied`; the fake-death path in
        // `DamageTaken` sets the flags — this arm only fires for
        // real deaths).
        let both = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Stalagg(s)) => Some(s.both_death),
                _ => None,
            })
            .unwrap_or(false);
        if both && self.instance_get_data(NAX_TYPE_THADDIUS) != Some(NAX_SPECIAL) {
            self.instance_set_data(NAX_TYPE_THADDIUS, NAX_SPECIAL);
        }
        let _ = guid;
    }

    pub(super) fn stalagg_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if self.players.contains_key(&victim) {
            self.do_script_text(THAD_SAY_STAL_SLAY, guid, None, -1);
        }
    }

    pub(super) fn stalagg_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.thaddius_adds_update(guid, diff_ms, true, true, false, true, true);
    }

    // ---- boss_feugenAI ----
    pub(super) fn feugen_reset(&mut self, guid: ObjectGuid) {
        self.thaddius_adds_reset(guid, false);
    }

    pub(super) fn feugen_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.do_script_text(THAD_SAY_FEUG_AGGRO, guid, None, -1);
        self.thaddius_adds_aggro(guid, who, false);
    }

    pub(super) fn feugen_just_died(&mut self, guid: ObjectGuid) {
        let both = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Feugen(s)) => Some(s.both_death),
                _ => None,
            })
            .unwrap_or(false);
        if both && self.instance_get_data(NAX_TYPE_THADDIUS) != Some(NAX_SPECIAL) {
            self.instance_set_data(NAX_TYPE_THADDIUS, NAX_SPECIAL);
        }
        let _ = guid;
    }

    pub(super) fn feugen_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if self.players.contains_key(&victim) {
            self.do_script_text(THAD_SAY_FEUG_SLAY, guid, None, -1);
        }
    }

    pub(super) fn feugen_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.thaddius_adds_update(guid, diff_ms, false, true, true, false, false);
    }

    // ---- boss_thaddiusAI ----
    pub(super) fn thaddius_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.thaddius_state_mut(guid) {
            s.ball_lightning_timer_ms = 1000;
            s.phase = THAD_PHASE_NOT_STARTED;
            s.kill_say_cooldown_ms = 0;
            s.transition_step = 0;
            s.transition_timer_ms = 0;
            s.polarity_shift_timer_ms = 0;
            s.polarity_change_timer_ms = 0;
            s.polarity_change_pending = false;
            s.chain_lightning_timer_ms = 0;
            s.thaddius_berserk_timer_ms = 0;
        }
        // Ctor add/coil seeding runs here when the
        // slots are empty and the encounter is not DONE.
        let empty = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Thaddius(s)) => Some(
                    s.add_guids == [ObjectGuid::EMPTY; 2] && s.coil_guids == [ObjectGuid::EMPTY; 2],
                ),
                _ => None,
            })
            .unwrap_or(false);
        if empty && self.instance_get_data(NAX_TYPE_THADDIUS) != Some(DONE) {
            self.thaddius_check_spawn_adds(guid);
        }
        if !self.unit_has_aura(guid, THAD_SPELL_THADIUS_SPAWN) {
            self.apply_aura_by_id(guid, THAD_SPELL_THADIUS_SPAWN, guid);
        }
        // Ctor `NOT_SELECTABLE` flag.
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | THAD_UNIT_FLAG_NOT_SELECTABLE,
        );
    }

    pub(super) fn thaddius_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(NAX_TYPE_THADDIUS, NAX_FAIL);
        self.thaddius_check_spawn_adds(guid);
        // Implemented (S19d, `boss_thaddius.cpp:698-712`): spawn aura
        // re-apply + `NOT_SELECTABLE` re-flag (same arms as the reset path).
        if !self.unit_has_aura(guid, THAD_SPELL_THADIUS_SPAWN) {
            self.apply_aura_by_id(guid, THAD_SPELL_THADIUS_SPAWN, guid);
        }
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | THAD_UNIT_FLAG_NOT_SELECTABLE,
        );
    }

    pub(super) fn thaddius_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if !self.players.contains_key(&victim) {
            return;
        }
        let ready = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Thaddius(s)) => Some(s.kill_say_cooldown_ms == 0),
                _ => None,
            })
            .unwrap_or(false);
        if ready {
            self.do_script_text(THAD_SAY_SLAY, guid, None, -1);
            if let Some(s) = self.thaddius_state_mut(guid) {
                s.kill_say_cooldown_ms = 5000;
            }
        }
    }

    pub(super) fn thaddius_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(THAD_SAY_DEATH, guid, None, -1);
        self.instance_set_data(NAX_TYPE_THADDIUS, DONE);
    }

    fn thaddius_handle_check_spawn_add(&mut self, guid: ObjectGuid, which: usize) {
        // Respawn the add + its tesla coil.
        let (add_guid, coil_guid) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Thaddius(s)) => {
                    Some((s.add_guids[which], s.coil_guids[which]))
                }
                _ => None,
            })
            .unwrap_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY));
        if add_guid != ObjectGuid::EMPTY && self.creatures.contains_key(&add_guid) {
            self.despawn_creature_now(add_guid, 0);
        }
        let entry = if which == 0 {
            THAD_NPC_STALAGG
        } else {
            THAD_NPC_FEUGEN
        };
        let pos = THAD_ADD_POSITIONS[which];
        let new_add = self.summon_creature(
            entry,
            Position::new(pos[0], pos[1], pos[2], pos[3]),
            guid,
            THAD_TEMPSUMMON_MANUAL_DESPAWN,
            0,
        );
        if coil_guid != ObjectGuid::EMPTY && self.creatures.contains_key(&coil_guid) {
            self.despawn_creature_now(coil_guid, 0);
        }
        let coil_pos = THAD_TESLA_COIL_POSITIONS[which];
        let new_coil = self.summon_creature(
            THAD_NPC_TESLA_COIL,
            Position::new(coil_pos[0], coil_pos[1], coil_pos[2], 0.0),
            guid,
            THAD_TEMPSUMMON_MANUAL_DESPAWN,
            0,
        );
        // Recorded deviation (S19d, `boss_thaddius.cpp` tesla arms): the
        // coil `SetGoState(ACTIVE)` is unmodeled (the oracle coils are
        // gameobjects; this lane models them as creatures with the
        // `linked_guid` chain above); the supported behavior keeps the
        // creature chain without GO sync.
        if let (Some(a), Some(c)) = (new_add, new_coil) {
            if let Some(s) = self.thaddius_state_mut(guid) {
                s.add_guids[which] = a;
                s.coil_guids[which] = c;
            }
            // Chain the coil to its add.
            if let Some(ts) = self.tesla_coil_state_mut(c) {
                ts.linked_guid = a;
                ts.to_feugen = which == 1;
            }
            self.do_cast_spell_if_can(
                c,
                if which == 1 {
                    THAD_SPELL_FEUGEN_CHAIN
                } else {
                    THAD_SPELL_STALAGG_CHAIN
                },
                CastTarget::SelfCast,
            );
        }
    }

    fn thaddius_check_spawn_adds(&mut self, guid: ObjectGuid) {
        // Respawn both adds + coils; link the adds.
        if self.instance_get_data(NAX_TYPE_THADDIUS) == Some(DONE) {
            return;
        }
        self.thaddius_handle_check_spawn_add(guid, 0);
        self.thaddius_handle_check_spawn_add(guid, 1);
        // Link adds to each other.
        let adds = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Thaddius(s)) => Some(s.add_guids),
                _ => None,
            })
            .unwrap_or([ObjectGuid::EMPTY; 2]);
        if adds[0] != ObjectGuid::EMPTY {
            if let Some(s) = self.stalagg_state_mut(adds[0]) {
                s.other_add = adds[1];
            } else if let Some(s) = self.feugen_state_mut(adds[0]) {
                s.other_add = adds[1];
            }
        }
        if adds[1] != ObjectGuid::EMPTY {
            if let Some(s) = self.feugen_state_mut(adds[1]) {
                s.other_add = adds[0];
            } else if let Some(s) = self.stalagg_state_mut(adds[1]) {
                s.other_add = adds[0];
            }
        }
    }

    fn thaddius_handle_unsummon_coil(&mut self, guid: ObjectGuid, which: usize) {
        let coil = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Thaddius(s)) => Some(s.coil_guids[which]),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if coil != ObjectGuid::EMPTY && self.creatures.contains_key(&coil) {
            self.despawn_creature_now(coil, 0);
        }
        if let Some(s) = self.thaddius_state_mut(guid) {
            s.coil_guids[which] = ObjectGuid::EMPTY;
        }
        // Recorded deviation (S19d): coil `SetGoState(READY)` unmodeled
        // (coils are creatures here, see the ACTIVE note above).
    }

    fn thaddius_handle_unsummon_add(&mut self, guid: ObjectGuid, which: usize) {
        let add = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Thaddius(s)) => Some(s.add_guids[which]),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if add != ObjectGuid::EMPTY && self.creatures.contains_key(&add) {
            self.despawn_creature_now(add, 0);
        }
        if let Some(s) = self.thaddius_state_mut(guid) {
            s.add_guids[which] = ObjectGuid::EMPTY;
        }
    }

    #[allow(clippy::unused_self)]
    pub(super) fn thaddius_summoned_creature_despawn(
        &mut self,
        guid: ObjectGuid,
        _despawned: ObjectGuid,
    ) {
        // Body is commented out — dropped; routed via
        // `creature_script_summoned_creature_despawn`.
        let _ = guid;
    }

    fn thaddius_transition_to_phase(&mut self, guid: ObjectGuid, phase: u8) {
        if let Some(s) = self.thaddius_state_mut(guid) {
            s.phase = phase;
        }
        match phase {
            THAD_PHASE_NOT_STARTED => {
                // Recorded deviation (S19d, `boss_thaddius.cpp:755`):
                // `OnLeaveCombat` is unmodeled (no combat-leave seam); the
                // supported behavior resets the phase (adds re-seed on home).
            }
            THAD_PHASE1 => {
                self.set_in_combat_with_zone(guid);
            }
            THAD_PHASE_TRANSITION => {
                // One-shot step machine replaces the three
                // transition events (10s / 13s / 14s).
                if let Some(s) = self.thaddius_state_mut(guid) {
                    s.transition_step = 0;
                    s.transition_timer_ms = 10_000;
                }
            }
            _ => {
                self.do_reset_threat(guid);
                let shift = self.rng.urand(10_000, 15_000);
                let chain = self.rng.urand(10_000, 15_000);
                if let Some(t) = self.select_random_hostile(guid) {
                    self.attack_start(guid, t);
                }
                if let Some(s) = self.thaddius_state_mut(guid) {
                    s.thaddius_berserk_timer_ms = THAD_ENRAGE_TIMER;
                    s.polarity_shift_timer_ms = shift;
                    s.chain_lightning_timer_ms = chain;
                    s.ball_lightning_timer_ms = 1000;
                }
            }
        }
    }

    fn thaddius_transition_coil(&mut self, guid: ObjectGuid, which: usize) -> Option<ObjectGuid> {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Thaddius(s)) => Some(s.coil_guids[which]),
                _ => None,
            })
            .filter(|c| *c != ObjectGuid::EMPTY && self.creatures.contains_key(c))
    }

    fn thaddius_update_transition_phase(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (step, fire) = {
            let Some(s) = self.thaddius_state_mut(guid) else {
                return;
            };
            if s.transition_timer_ms <= diff_ms {
                (s.transition_step, true)
            } else {
                s.transition_timer_ms -= diff_ms;
                (s.transition_step, false)
            }
        };
        if !fire {
            return;
        }
        match step {
            // TRANSITION_1: unsummon adds + coil overload emotes.
            0 => {
                self.thaddius_handle_unsummon_add(guid, 0);
                self.thaddius_handle_unsummon_add(guid, 1);
                for which in 0..2 {
                    if let Some(coil) = self.thaddius_transition_coil(guid, which) {
                        self.do_script_text(THAD_EMOTE_TESLA_OVERLOAD, coil, None, -1);
                    }
                }
                if let Some(s) = self.thaddius_state_mut(guid) {
                    s.transition_step = 1;
                    s.transition_timer_ms = 3000;
                }
            }
            // TRANSITION_2: coils zap thaddius, spawn aura off,
            // flag off, lightning visual.
            1 => {
                for which in 0..2 {
                    if let Some(coil) = self.thaddius_transition_coil(guid, which) {
                        self.do_cast_spell_if_can(
                            coil,
                            THAD_SPELL_SHOCK_OVERLOAD,
                            CastTarget::Unit(guid),
                        );
                    }
                }
                self.remove_auras_due_to_spell(guid, THAD_SPELL_THADIUS_SPAWN);
                let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags & !THAD_UNIT_FLAG_NOT_SELECTABLE,
                );
                // Triggered (`CastSpell(..., true)`).
                self.do_cast_spell_if_can(
                    guid,
                    THAD_SPELL_THADIUS_LIGHTNING_VISUAL,
                    CastTarget::SelfCast,
                );
                if let Some(s) = self.thaddius_state_mut(guid) {
                    s.transition_step = 2;
                    s.transition_timer_ms = 1000;
                }
            }
            // TRANSITION_3: unsummon coils, engage.
            _ => {
                self.thaddius_handle_unsummon_coil(guid, 0);
                self.thaddius_handle_unsummon_coil(guid, 1);
                // Recorded deviation (S19d): coil `SetGoState(READY)` x2
                // unmodeled (coils are creatures here; the oracle block is
                // commented out anyway).
                self.thaddius_transition_to_phase(guid, THAD_PHASE2);
            }
        }
    }

    fn thaddius_do_polarity_shift(&mut self, guid: ObjectGuid) {
        self.do_script_text(THAD_SAY_ELECT, guid, None, -1);
        // Implemented (S19d, `boss_thaddius.cpp:829-873`): shuffle the
        // alive map player list, strip all six charge auras, and cast
        // POSITIVE (28059) on the first half / NEGATIVE (28084) on the rest
        // with each player as caster.
        let mut players: Vec<ObjectGuid> = self
            .players
            .keys()
            .copied()
            .filter(|p| self.unit_is_alive(*p))
            .collect();
        for i in (1..players.len()).rev() {
            let j = usize::try_from(self.rng.urand(0, u32::try_from(i).unwrap_or(u32::MAX)))
                .unwrap_or(0);
            players.swap(i, j);
        }
        let half = players.len() / 2;
        for (idx, p) in players.iter().enumerate() {
            self.remove_auras_due_to_spell(*p, THAD_SPELL_POSITIVE_CHARGE_AMP);
            self.remove_auras_due_to_spell(*p, THAD_SPELL_POSITIVE_CHARGE_APPLY);
            self.remove_auras_due_to_spell(*p, THAD_SPELL_POSITIVE_CHARGE_TICK);
            self.remove_auras_due_to_spell(*p, THAD_SPELL_NEGATIVE_CHARGE_AMP);
            self.remove_auras_due_to_spell(*p, THAD_SPELL_NEGATIVE_CHARGE_APPLY);
            self.remove_auras_due_to_spell(*p, THAD_SPELL_NEGATIVE_CHARGE_TICK);
            let spell = if idx < half {
                THAD_SPELL_POSITIVE_CHARGE_APPLY
            } else {
                THAD_SPELL_NEGATIVE_CHARGE_APPLY
            };
            let _ = self.cast_spell(
                *p,
                spell,
                CastTarget::Unit(*p),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    fn thaddius_do_spell_chain(&mut self, guid: ObjectGuid) -> bool {
        // Returns true when a cast was attempted (checks
        // `CAST_OK`; no fail-code plumbing (recorded deviation, S19d)).
        if let Some(t) = self.select_random_hostile(guid) {
            self.do_cast_spell_if_can(guid, THAD_SPELL_CHAIN_LIGHTNING, CastTarget::Unit(t));
            true
        } else {
            false
        }
    }

    #[allow(clippy::too_many_lines)]
    fn thaddius_update_p2(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Polarity Shift (30s; interrupt-previous).
        let due = {
            let Some(s) = self.thaddius_state_mut(guid) else {
                return;
            };
            if s.polarity_shift_timer_ms < diff_ms {
                true
            } else {
                s.polarity_shift_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, THAD_SPELL_POLARITY_SHIFT, CastTarget::SelfCast) {
                if let Some(s) = self.thaddius_state_mut(guid) {
                    s.polarity_shift_timer_ms = 30_000;
                    s.polarity_change_timer_ms = 3000;
                    s.polarity_change_pending = true;
                }
            } else if let Some(s) = self.thaddius_state_mut(guid) {
                s.polarity_shift_timer_ms = 100;
            }
        }
        // Polarity Change (applies the charges, 3s).
        let due = {
            let Some(s) = self.thaddius_state_mut(guid) else {
                return;
            };
            if s.polarity_change_pending && s.polarity_change_timer_ms <= diff_ms {
                s.polarity_change_pending = false;
                true
            } else {
                if s.polarity_change_pending {
                    s.polarity_change_timer_ms -= diff_ms;
                }
                false
            }
        };
        if due {
            self.thaddius_do_polarity_shift(guid);
        }
        // Chain Lightning.
        let due = {
            let Some(s) = self.thaddius_state_mut(guid) else {
                return;
            };
            if s.chain_lightning_timer_ms < diff_ms {
                true
            } else {
                s.chain_lightning_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.thaddius_do_spell_chain(guid) {
                let next = self.rng.urand(10_000, 15_000);
                if let Some(s) = self.thaddius_state_mut(guid) {
                    s.chain_lightning_timer_ms = next;
                }
            } else if let Some(s) = self.thaddius_state_mut(guid) {
                s.chain_lightning_timer_ms = 100;
            }
        }
        // Berserk (single shot; repeats at 100ms only on failure).
        let due = {
            let Some(s) = self.thaddius_state_mut(guid) else {
                return;
            };
            if s.thaddius_berserk_timer_ms < diff_ms {
                true
            } else {
                s.thaddius_berserk_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.do_cast_spell_if_can(guid, THAD_SPELL_BESERK, CastTarget::SelfCast) {
                if let Some(s) = self.thaddius_state_mut(guid) {
                    s.thaddius_berserk_timer_ms = u32::MAX;
                }
            } else if let Some(s) = self.thaddius_state_mut(guid) {
                s.thaddius_berserk_timer_ms = 100;
            }
        }
        // Ball lightning when melee is unreachable.
        // Proven equivalent (S19d): the 5yd position check stands in for the
        // melee-attack-ready swing state (no swing-timer seam), and the
        // `bot_casting_spell` gate below covers `IsNonMeleeSpellCasted`.
        let in_melee = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 5.0 * 5.0
            }
            _ => true,
        };
        if in_melee {
            if let Some(s) = self.thaddius_state_mut(guid) {
                s.ball_lightning_timer_ms = 1000;
            }
        } else if let Some(s) = self.thaddius_state_mut(guid) {
            s.ball_lightning_timer_ms = s.ball_lightning_timer_ms.saturating_sub(diff_ms);
        }
        let ball_ready = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Thaddius(s)) => Some(s.ball_lightning_timer_ms < diff_ms),
                _ => None,
            })
            .unwrap_or(false);
        // Ball lightning only out of cast
        // (`!IsNonMeleeSpellCasted`).
        if ball_ready
            && self.bot_casting_spell(guid).is_none()
            && self.do_cast_spell_if_can(guid, THAD_SPELL_BALL_LIGHTNING, CastTarget::Unit(victim))
        {
            if let Some(s) = self.thaddius_state_mut(guid) {
                s.ball_lightning_timer_ms = 1500;
            }
        }
        let _ = diff_ms;
    }

    pub(super) fn thaddius_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if let Some(s) = self.thaddius_state_mut(guid) {
            s.kill_say_cooldown_ms = s.kill_say_cooldown_ms.saturating_sub(diff_ms);
        }
        let phase = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Thaddius(s)) => Some(s.phase),
                _ => None,
            })
            .unwrap_or(THAD_PHASE_NOT_STARTED);
        match phase {
            THAD_PHASE_NOT_STARTED => {
                if self.ai_in_combat(guid) {
                    self.thaddius_transition_to_phase(guid, THAD_PHASE_NOT_STARTED);
                } else if self.instance_get_data(NAX_TYPE_THADDIUS) == Some(IN_PROGRESS) {
                    self.thaddius_transition_to_phase(guid, THAD_PHASE1);
                }
            }
            THAD_PHASE1 => {
                if self.instance_get_data(NAX_TYPE_THADDIUS) == Some(NAX_FAIL) {
                    self.thaddius_transition_to_phase(guid, THAD_PHASE_NOT_STARTED);
                } else if self.instance_get_data(NAX_TYPE_THADDIUS) == Some(NAX_SPECIAL) {
                    self.thaddius_transition_to_phase(guid, THAD_PHASE_TRANSITION);
                }
            }
            THAD_PHASE_TRANSITION => {
                self.thaddius_update_transition_phase(guid, diff_ms);
            }
            _ => {
                self.thaddius_update_p2(guid, diff_ms);
            }
        }
    }

    // ---- instance_naxxramas mobs ----
    // mob_spiritOfNaxxramasAI.
    pub(super) fn spirit_of_naxxramas_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.spirit_of_naxxramas_state_mut(guid) {
            s.portal_timer_ms = 5000;
            s.shadowbolt_volley_timer_ms = 6000;
        }
        self.spirit_of_naxxramas_despawn_portal(guid);
        // Ctor stealth-detection aura.
        self.apply_aura_by_id(guid, SPIRIT_SPELL_STEALTH_DETECT, guid);
    }

    fn spirit_of_naxxramas_despawn_portal(&mut self, guid: ObjectGuid) {
        let portal = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::SpiritOfNaxxramas(s)) => Some(s.portal),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if portal != ObjectGuid::EMPTY && self.creatures.contains_key(&portal) {
            self.despawn_creature_now(portal, 0);
        }
        if let Some(s) = self.spirit_of_naxxramas_state_mut(guid) {
            s.portal = ObjectGuid::EMPTY;
        }
    }

    pub(super) fn spirit_of_naxxramas_just_died(&mut self, guid: ObjectGuid) {
        self.spirit_of_naxxramas_despawn_portal(guid);
    }

    pub(super) fn spirit_of_naxxramas_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Portal of shadows (one-shot, 5s).
        let due = {
            let Some(s) = self.spirit_of_naxxramas_state_mut(guid) else {
                return;
            };
            if s.portal_timer_ms == 0 {
                false
            } else if s.portal_timer_ms < diff_ms {
                s.portal_timer_ms = 0;
                true
            } else {
                s.portal_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(portal) = self.summon_creature(
                SPIRIT_NPC_PORTAL,
                self.unit_position(guid).unwrap_or_default(),
                guid,
                SPIRIT_TEMPSUMMON_TIMED_DESPAWN,
                60_000,
            ) {
                // `SendSpellGo` visual for the manual summon
                //.
                self.send_spell_go_simple(guid, SPIRIT_SPELL_PORTAL_VISUAL, guid);
                if let Some(s) = self.spirit_of_naxxramas_state_mut(guid) {
                    s.portal = portal;
                }
                // Portal casts the shadow aura on itself.
                self.do_cast_spell_if_can(portal, SPIRIT_SPELL_PORTAL_SHADOW, CastTarget::SelfCast);
            }
        }
        // Shadowbolt volley (10s).
        let due = {
            let Some(s) = self.spirit_of_naxxramas_state_mut(guid) else {
                return;
            };
            if s.shadowbolt_volley_timer_ms < diff_ms {
                true
            } else {
                s.shadowbolt_volley_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, SPIRIT_SPELL_SHADOWBOLT_VOLLEY, CastTarget::SelfCast)
        {
            if let Some(s) = self.spirit_of_naxxramas_state_mut(guid) {
                s.shadowbolt_volley_timer_ms = 10_000;
            }
        }
    }

    // mob_naxxramasGarboyleAI.
    fn naxx_gargoyle_enter_stoneform(&mut self, guid: ObjectGuid) {
        // Recorded deviation (S19d, `instance_naxxramas.cpp:1520,1526`):
        // the `GetDefaultMovementType == IDLE_MOTION_TYPE` half of the gate
        // is unmodeled (no default-movement seam); the supported behavior
        // keeps the entry-16168 gate.
        if self.creatures.get(&guid).map(|c| c.info.entry) == Some(GARG_NPC_STONESKIN_ENTRY) {
            self.apply_aura_by_id(guid, GARG_SPELL_GARGOYLE_STONEFORM_VISUAL, guid);
            self.apply_aura_by_id(guid, GARG_SPELL_INVISIBILITY_STEALTH_DETECTION, guid);
        }
    }

    pub(super) fn naxx_gargoyle_reset(&mut self, guid: ObjectGuid) {
        let roll = self.rng.urand(2800, 6500);
        if let Some(s) = self.naxx_gargoyle_state_mut(guid) {
            s.acid_volley_timer_ms = roll;
        }
        // Ctor also enters stoneform.
        self.naxx_gargoyle_enter_stoneform(guid);
    }

    pub(super) fn naxx_gargoyle_just_reached_home(&mut self, guid: ObjectGuid) {
        self.naxx_gargoyle_enter_stoneform(guid);
    }

    pub(super) fn naxx_gargoyle_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if self.unit_has_aura(guid, GARG_SPELL_GARGOYLE_STONEFORM_VISUAL) {
            // `RemoveAurasDueToSpellByCancel`.
            self.remove_auras_due_to_spell(guid, GARG_SPELL_GARGOYLE_STONEFORM_VISUAL);
        }
    }

    pub(super) fn naxx_gargoyle_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        // Stoneform-gated 17yd pull (`instance_naxxramas.cpp:1536`):
        // player, out of combat, 3D range, LOS-clear, no
        // feign-death or unattackable
        // (`SPELL_AURA_MOD_UNATTACKABLE`, 93 — no Rust aura
        // const yet) aura on the target. The un-stoneformed
        // arm calls the scripted base, which is an empty
        // virtual (`CreatureAI.h:66`).
        if self.unit_has_aura(guid, GARG_SPELL_GARGOYLE_STONEFORM_VISUAL) {
            let dist_ok = match (self.unit_position(guid), self.unit_position(who)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    let dz = a.z - b.z;
                    dx * dx + dy * dy + dz * dz <= 17.0 * 17.0
                }
                _ => false,
            };
            if self.players.contains_key(&who)
                && !self.ai_in_combat(guid)
                && dist_ok
                && self.object_los_clear(guid, who)
                && !self.unit_has_aura_type(who, mangos_spells::defines::aura::FEIGN_DEATH)
                && !self.unit_has_aura_type(who, 93)
            {
                self.attack_start(guid, who);
            }
        }
    }

    pub(super) fn naxx_gargoyle_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Stoneskin at 30% (double-casts + emote).
        if self.creature_health_percent(guid) < 30.0
            && !self.unit_has_aura(guid, GARG_SPELL_STONESKIN)
            && self.bot_casting_spell(guid).is_none()
            && self.do_cast_spell_if_can(guid, GARG_SPELL_STONESKIN, CastTarget::SelfCast)
        {
            // Implemented (S19d): STONESKIN re-cast (triggered) after the
            // DoCast, then the emote.
            let _ = self.cast_spell(
                guid,
                GARG_SPELL_STONESKIN,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            self.do_script_text(GARG_BCT_STRANGE_NOISE, guid, None, -1);
        }
        // `IsNonMeleeSpellCasted` gate via the bot-cast check
        // (the cast table only tracks spell casts).
        let casting = self.bot_casting_spell(guid).is_some();
        let due = {
            let Some(s) = self.naxx_gargoyle_state_mut(guid) else {
                return;
            };
            if s.acid_volley_timer_ms < diff_ms && !casting {
                true
            } else {
                s.acid_volley_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Recorded deviation (S19d): the DB-guid 88095 exemption is
            // unmodeled (no spawn-guid seam); the supported behavior lets all
            // gargoyles volley.
            if self.do_cast_spell_if_can(guid, GARG_SPELL_ACID_VOLLEY, CastTarget::SelfCast) {
                if let Some(s) = self.naxx_gargoyle_state_mut(guid) {
                    s.acid_volley_timer_ms = 8000;
                }
            }
        }
        let _ = victim;
    }

    // mob_naxxramasPlagueSlimeAI.
    fn naxx_plague_slime_change_color(&mut self, guid: ObjectGuid) {
        // `change_color`: the
        // rolled color spell's `EffectMiscValue[0]` is the entry morph
        // (guarded by the template lookup, like `summon_creature`),
        // then scale 2.0 (the entry morph resets it). Aura half
        // implemented above.
        let spell = self.rng.urand(28_987, 28_990);
        let entry = self
            .stores
            .spells
            .get(spell)
            .and_then(|s| s.effects.first())
            .map(|e| e.misc_value)
            .and_then(|m| u32::try_from(m).ok())
            .unwrap_or(0);
        if entry != 0 {
            self.creature_update_entry(guid, entry);
        }
        let prev = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::NaxxPlagueSlime(s)) => Some(s.prev_spell),
                _ => None,
            })
            .unwrap_or(0);
        if prev != 0 {
            self.remove_auras_due_to_spell(guid, prev);
        }
        self.do_cast_spell_if_can(guid, spell, CastTarget::SelfCast);
        let _ = self.object_set_float_value(guid, u32::from(offsets::OBJECT_FIELD_SCALE_X), 2.0);
        if let Some(s) = self.naxx_plague_slime_state_mut(guid) {
            s.prev_spell = spell;
        }
    }

    pub(super) fn naxx_plague_slime_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.naxx_plague_slime_state_mut(guid) {
            s.color_change_timer_ms = 0;
        }
        self.naxx_plague_slime_change_color(guid);
    }

    pub(super) fn naxx_plague_slime_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // `CallForHelp(10)`.
        self.call_assistance(guid, 10.0);
    }

    pub(super) fn naxx_plague_slime_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.naxx_plague_slime_state_mut(guid) else {
                return;
            };
            if s.color_change_timer_ms < diff_ms {
                true
            } else {
                s.color_change_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let next = self.rng.urand(9000, 12_000);
            if let Some(s) = self.naxx_plague_slime_state_mut(guid) {
                s.color_change_timer_ms = next;
            }
            self.naxx_plague_slime_change_color(guid);
        }
    }

    // mob_toxic_tunnelAI.
    // AttackStart/MoveInLineOfSight are noops.
    pub(super) fn toxic_tunnel_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.toxic_tunnel_state_mut(guid) {
            s.checktime_ms = 0;
            s.evade_timer_ms = 0;
        }
        let _ = guid;
    }
    pub(super) fn toxic_tunnel_enter_combat(&mut self, guid: ObjectGuid) {
        // Poison aura tick hit: evade in 5s (; routed via
        // `creature_script_aggro`, enter-combat pattern).
        if let Some(s) = self.toxic_tunnel_state_mut(guid) {
            if s.evade_timer_ms == 0 {
                s.evade_timer_ms = 5000;
            }
        }
    }

    pub(super) fn toxic_tunnel_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.toxic_tunnel_state_mut(guid) else {
                return;
            };
            if s.evade_timer_ms == 0 {
                false
            } else if s.evade_timer_ms <= diff_ms {
                s.evade_timer_ms = 0;
                true
            } else {
                s.evade_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.enter_evade_mode(guid);
            return;
        }
        // Poison-aura upkeep.
        let due = {
            let Some(s) = self.toxic_tunnel_state_mut(guid) else {
                return;
            };
            if s.checktime_ms <= diff_ms {
                s.checktime_ms = 5000;
                true
            } else {
                s.checktime_ms -= diff_ms;
                false
            }
        };
        if due && !self.unit_has_aura(guid, TOXIC_SPELL_POISON_AURA) {
            self.do_cast_spell_if_can(guid, TOXIC_SPELL_POISON_AURA, CastTarget::SelfCast);
        }
    }

    // mob_dark_touched_warriorAI.
    pub(super) fn dark_touched_warrior_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.dark_touched_warrior_state_mut(guid) {
            s.has_fled = false;
        }
        let _ = guid;
    }

    fn dark_touched_warrior_flee_to_horse(&mut self, guid: ObjectGuid) {
        // Flee gate (`instance_naxxramas.cpp:1696`): needs a
        // victim and no prevents-fleeing aura (`92`, no Rust
        // const yet); the seek-assistance flight, run-speed
        // restore, and movement interrupts stay unmodeled
        // (movement family). Nearest live deathcharger steed:
        if self.unit_victim(guid).is_none() || self.unit_has_aura_type(guid, 92) {
            return;
        }
        let me = self.unit_position(guid).unwrap_or_default();
        let mut best: Option<(ObjectGuid, f32)> = None;
        for (g, c) in &self.creatures {
            if c.info.entry != DTW_NPC_DEATHCHARGER_STEED || !self.unit_is_alive(*g) {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                let d2 = dx * dx + dy * dy;
                if d2 <= 100.0 * 100.0 && best.is_none_or(|(_, b)| d2 < b) {
                    best = Some((*g, d2));
                }
            }
        }
        if best.is_some() {
            self.bot_set_target(guid, ObjectGuid::EMPTY);
        }
    }

    pub(super) fn dark_touched_warrior_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let fled = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::DarkTouchedWarrior(s)) => Some(s.has_fled),
                _ => None,
            })
            .unwrap_or(true);
        if !fled && self.creature_health_percent(guid) < 50.0 {
            if let Some(s) = self.dark_touched_warrior_state_mut(guid) {
                s.has_fled = true;
            }
            self.dark_touched_warrior_flee_to_horse(guid);
        }
        let _ = diff_ms;
    }
}

#[cfg(test)]
mod s5b_webwrap_tests {
    //! S5b must-fix regression: the webwrap self-kill paths route through
    //! `JustDied` with no respawn staging (`DespawnOrUnsummon(1)` on the
    //! `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` wrap).
    use std::sync::Arc;

    use mangos_guid::ObjectGuid;
    use mangos_movement::movement_info::Position;
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

    use crate::WorldRng;
    use crate::map::{Map, MapConfig, MapEvent};
    use crate::stores::WorldStores;

    const WRAP_ENTRY: u32 = 16_486;
    const VICTIM_ENTRY: u32 = 16_487;

    fn template(entry: u32, script_name: &str) -> CreatureInfo {
        CreatureInfo {
            entry,
            faction: 100,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            detection_range: 25.0,
            level_min: 60,
            level_max: 60,
            inhabit_type: 1,
            script_name: script_name.to_string(),
            ..Default::default()
        }
    }

    fn setup() -> (Map, ObjectGuid, ObjectGuid) {
        let mut stores = WorldStores::empty();
        stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
            template(WRAP_ENTRY, "mob_webwrap"),
            template(VICTIM_ENTRY, ""),
        ]);
        stores.display_addons =
            DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
                display_id: 100,
                ..Default::default()
            }]);
        let stores = Arc::new(stores);
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::clone(&stores),
            WorldRng::from_seed(99),
        );
        let wrap = map
            .summon_creature(
                WRAP_ENTRY,
                Position::new(0.0, 0.0, 0.0, 0.0),
                ObjectGuid::EMPTY,
                1,
                57_000,
            )
            .expect("wrap summon");
        let victim = map
            .summon_creature(
                VICTIM_ENTRY,
                Position::new(10.0, 0.0, 0.0, 0.0),
                ObjectGuid::EMPTY,
                0,
                0,
            )
            .expect("victim summon");
        map.kill_unit(victim, None);
        assert!(!map.unit_is_alive(victim));
        map.webwrap_set_victim(wrap, victim);
        (map, wrap, victim)
    }

    /// The update-path self-kill (dead victim) routes through `JustDied`:
    /// the wrap is gone with no respawn staged for the synthetic guid.
    #[test]
    fn update_path_self_kill_stages_no_respawn() {
        let (mut map, wrap, _) = setup();
        map.webwrap_update(wrap, 0);
        assert!(!map.creatures.contains_key(&wrap));
        assert!(!map.respawns_due.contains_key(&wrap));
        let stored: Vec<MapEvent> = map
            .drain_events()
            .into_iter()
            .filter(|e| matches!(e, MapEvent::StoreCreatureRespawn { .. }))
            .collect();
        assert!(stored.is_empty());
    }

    /// Direct `JustDied` also leaves no respawn behind.
    #[test]
    fn just_died_stages_no_respawn() {
        let (mut map, wrap, _) = setup();
        map.webwrap_just_died(wrap);
        assert!(!map.creatures.contains_key(&wrap));
        assert!(!map.respawns_due.contains_key(&wrap));
        let stored: Vec<MapEvent> = map
            .drain_events()
            .into_iter()
            .filter(|e| matches!(e, MapEvent::StoreCreatureRespawn { .. }))
            .collect();
        assert!(stored.is_empty());
    }
}
