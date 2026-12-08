//! Kalimdor zone scripts + world custom NPCs (zone/world lane).
//!
//! Lane `cai_kal_zones`: per-script consts + state (31 `*Ai` zone structs
//! plus the `TrainingDummy` / `SummonDebug` custom NPCs, which live here)
//! and the `Map` bodies. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*`
//! arms) stays in the parent `content` module and routes here.
//!
//! Covers the Kalimdor zones (census below) plus the training-dummy and
//! summon-debug custom NPCs.

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_kal_zones (consts + state) =====
// Kalimdor-zone creature AI bodies, one per script.
// Shapes follow `boss_herod` / `mob_scarlet_trainee` in content.rs:
// per-script state struct + `new`, `impl Map` hook methods named
// `<snake>_<hook>`, `script_combat_drive` head, `do_cast_spell_if_can`
// casts, `do_script_text(id, speaker, Option<target>, -1)`.
// Reused from content.rs (NOT redefined): `DONE`, `IN_PROGRESS`,
// `GO_STATE_ACTIVE`, `GO_STATE_READY`, `STAND_STATE_STAND`,
// `STAND_STATE_KNEEL`, `NEFARIAN_CLASS_HUNTER` (u8 3),
// `RFD_TEMPSUMMON_DEAD_DESPAWN` (kind 7),
// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT` (kind 4),
// `MC_TEMPSUMMON_MANUAL_DESPAWN` (kind 8),
// `PHALANX_MOVE_PATHFINDING` bit (0x001) restated per script where read.
// Per script {script_name, variant, state struct, hooks}:
// - npc_enraged_foulweald -> EnragedFoulweald, EnragedFoulwealdAi,
//   reset/just_died/movement_inform/attack_start.
// - mob_maws -> Maws, MawsAi, reset/update/movement_inform/
//   damage_taken/just_died + maws_on_remove_from_world(N).
// - LazyPeons -> LazyPeon, LazyPeonAi, update/spell_hit/
//   movement_inform + lazy_peon_on_script_event(N).
// - npc_piznik -> Piznik, PiznikAi, just_respawned/just_summoned/
//   just_died/update/attack_start + piznik_start_event(quest glue).
// - npc_murkdeep -> Murkdeep, MurkdeepAi, reset/just_summoned/update
//   + murkdeep_begin_event/areatrigger glue.
// - npc_magrami_spetre -> MagramiSpectre, MagramiSpectreAi, reset/
//   movement_inform/just_reached_home/update/update_corpse(N)
//   + magrami_spetre_set_magnet(GO glue).
// - npc_archmage_tervosh -> ArchmageTervosh, ArchmageTervoshAi,
//   reset/update + tervosh_reset_despawn_delay/tervosh_current_phase
//   (areatrigger glue).
// - npc_lady_jaina_proudmoore -> LadyJaina, LadyJainaAi, reset/
//   enter_combat/update.
// - npc_emberstrife -> Emberstrife, EmberstrifeAi, reset/update.
// - npc_cursed_ooze -> CursedOoze, CursedOozeAi,
//   reset/spell_hit/update.
// - npc_tainted_ooze -> TaintedOoze, TaintedOozeAi,
//   reset/spell_hit/update.
// - boss_omen -> Omen, STATELESS, movement_inform/update/spell_hit/
//   just_died + omen_on_remove_from_world(N).
// - boss_eranikus -> Eranikus, EranikusAi, reset/enter_evade/
//   killed_unit/just_summoned/summoned_movement_inform/
//   movement_inform/update.
// - npc_solenor_the_slayer (script `npc_solenor`) -> Solenor, SolenorAi,
//   reset/aggro/enter_evade/just_summoned/just_died/spell_hit/update
//   + solenor_on_script_event(N)/solenor_begin_event/solenor_demon_despawn/
//   solenor_transform helpers.
// - npc_creeping_doom -> CreepingDoom, STATELESS, damage_taken.
// - npc_colossus -> Colossus, ColossusAi, reset/enter_evade/update/
//   just_died.
// - npc_Geologist_Larksbane -> GeologistLarksbane, GeologistLarksbaneAi,
//   reset/update + larksbane_quest_completed(quest glue).
// - npc_Emissary_Romankhan -> EmissaryRomankhan, EmissaryRomankhanAi,
//   reset/aggro/spell_hit_target/update.
// - npc_anachronos_the_ancient -> Anachronos, AnachronosAi, reset/
//   just_died/just_summoned/movement_inform/summoned_movement_inform/
//   update + scene helpers.
// - mob_HiveRegal_HunterKiller -> HiveRegalHunterKiller,
//   HiveRegalHunterKillerAi, reset/update.
// - npc_Krug_SkullSplit -> KrugSkullSplit, KrugSkullSplitAi, reset/
//   summoned_creature_just_died/summoned_creature_despawn/just_died/
//   update + krug_start_event/krug_reset_event/krug_complete_event helpers.
// - npc_Merok (script `npc_Merok`) -> Merok, MerokAi, reset/update.
// - npc_Shai (script `npc_Shai`) -> Shai, ShaiAi, reset/update.
// - mob_captured_felwood_ooze -> CapturedFelwoodOoze,
//   CapturedFelwoodOozeAi, reset/update/movement_inform.
// - npc_precious_the_devourer -> PreciousDevourer, PreciousDevourerAi,
//   reset/aggro/enter_evade/damage_taken/update.
// - npc_simone_seductress -> SimoneSeductress, SimoneSeductressAi, reset/
//   just_reached_home/aggro/just_died/damage_taken/spell_hit/update
//   + simone_seductress_demon_despawn helper.
// - npc_simone_the_inconspicuous -> SimoneInconspicuous,
//   SimoneInconspicuousAi, reset/update + simone_inconspicuous_begin_event/
//   simone_inconspicuous_transform helpers (gossip glue).
// - npc_artorius (scripts `npc_artorius`) -> Artorius, ArtoriusAi, reset/
//   aggro/just_died/spell_hit/update + artorius_on_script_event(N)/
//   artorius_begin_event/artorius_demon_despawn/artorius_transform helpers.
// - npc_umi_yeti -> UmiYeti, STATELESS, spell_hit (+ no-op
//   move_in_line_of_sight, see unresolved).
// - npc_polly -> Polly, PollyAi, reset/aggro.
// - npc_twiggy_flathead -> TwiggyFlathead, TwiggyFlatheadAi, reset/update
//   + twiggy_can_start_event/twiggy_set_challengers/
//   twiggy_set_challenger_ready helpers (areatrigger glue).
// - npc_mission_possible_but_not_probable -> MissionPossible, STATELESS,
//   spell_hit.
// - npc_sarilus_foulborne -> SarilusFoulborne, SarilusFoulborneAi,
//   reset/just_summoned/update.
// - npc_plucky_johnson -> PluckyJohnson, PluckyJohnsonAi, reset/
//   receive_emote(N)/update.
// - npc_grenka_bloodscreech -> GrenkaBloodscreech, GrenkaBloodscreechAi,
//   reset/just_summoned/summoned_creature_just_died/update.
// (N) = implemented, needs new dispatcher (see unresolved).
// Dropped consts/fields (unused = clippy error at integration) are listed
// in unresolved NOTE-DROPPED.

// ---- `npc_enraged_foulweald` (enum) ----
// QUEST_FREEDOM_TO_RUUL (6482), NPC_T_* (3921/3922/3926), SAY_RUUL_END
// (8265), FACTION_ESCORTEE (33): escort-quest glue only; dropped.
const FOULWEALD_SPELL_CORRUPTED_STRENGTH: u32 = 20_514;
// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` ; same kind value
// as `RFD_TEMPSUMMON_DEAD_DESPAWN`.
const FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;
const FOULWEALD_SAY_ATTACK_BANNER: i32 = 8398;
// SPELL_DESTROY_KARANG_S_BANNER_1 (20786): position-target cast, no
// helper; dropped (see unresolved).
const FOULWEALD_SPELL_DESTROY_BANNER_2: u32 = 20_783;
const FOULWEALD_GO_KARANG_BANNER: u32 = 178_205;
const FOULWEALD_GO_MOUND: u32 = 178_206;
// GO_KARANG_S_LIGHT (178207): GO-AI glue only; dropped.

// ---- `npc_mist` (enum) ----
const MIST_QUEST: u32 = 938;
const MIST_NPC_ARYNIA: u32 = 3_519;
const MIST_SAY_AT_HOME: i32 = 1_330;
const MIST_EMOTE_AT_HOME: i32 = 1_340;
/// `UNIT_FLAG_IMMUNE_TO_NPC`.
const MIST_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;

// ---- `mob_maws` (enum) ----
const MAWS_SPELL_DARK_WATER: u32 = 25_743;
const MAWS_SPELL_FRENZY: u32 = 19_812;
const MAWS_SPELL_RAMPAGE: u32 = 25_744;
const MAWS_GO_BAY_OF_STORMS: u32 = 180_670;
// EMOTE_THE_BEAST_RETURNS (11160): world broadcast, no helper; dropped
// (see unresolved).
/// `FACTION_MONSTER`: for the reset walk-mode read.
const MAWS_FACTION_MONSTER: u32 = 14;
// `ronde` out-of-combat waypoints.
const MAWS_RONDE: [(f32, f32, f32); 15] = [
    (3_525.413_3, -6_673.905_3, -20.0),
    (3_561.725, -6_647.203_6, -7.5),
    (3_569.491_2, -6_601.534_7, -7.5),
    (3_567.581_8, -6_601.534_7, -7.5),
    (3_556.089_8, -6_580.337_4, -7.5),
    (3_535.929_2, -6_566.03, -7.5),
    (3_512.707_3, -6_560.118, -7.5),
    (3_481.141, -6_564.093_3, -7.5),
    (3_471.087_2, -6_577.64, -7.5),
    (3_457.589_8, -6_601.106, -7.5),
    (3_455.857_7, -6_626.841, -7.5),
    (3_464.808_8, -6_650.078_6, -7.5),
    (3_482.844_2, -6_667.317_4, -7.5),
    (3_506.620_4, -6_675.02, -7.5),
    (3_525.413_3, -6_673.905_3, -20.0),
];

// ---- `LazyPeons` (enums) ----
// QUEST_LAZY_PEONS (5441), GO_LUMBERPILE (175784): quest/GO ids read via
// helpers below; GO id kept.
const LAZY_PEON_SPELL_BUFF_SLEEP: u32 = 17_743;
const LAZY_PEON_SPELL_AWAKEN_PEON: u32 = 19_938;
const LAZY_PEON_SAY_SPELL_HIT: i32 = 5774;
const LAZY_PEON_ENTRY: u32 = 10_556;
const LAZY_PEON_GO_LUMBERPILE: u32 = 175_784;
// EMOTE_WORKING (234 = EMOTE_STATE_WORK_CHOPWOOD):
// emote-state write has no helper; dropped (see unresolved).
// States.
const LAZY_PEON_STATE_SLEEPING: u8 = 0;
// STATE_START_MOVING_TO_LUMBERPILE (1) / STATE_MOVING_TO_LUMBERPILE (2):
// matched by position below; named consts unused by the port, dropped.
const LAZY_PEON_STATE_WORKING: u8 = 3;
const LAZY_PEON_STATE_MOVING_BACK: u8 = 4;
const LAZY_PEON_STATE_WAKEUP: u8 = 5;

// ---- `npc_piznik` ----
const PIZNIK_NPC_AMBUSHER_A: u32 = 3998;
const PIZNIK_NPC_AMBUSHER_B: u32 = 4001;
const PIZNIK_NPC_AMBUSHER_C: u32 = 4003;
/// `TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN`.
const PIZNIK_TEMPSUMMON_TIMED_OR_CORPSE: u32 = 2;
/// `MOVE_PATHFINDING` ; same bit as
/// `RFD_MOVE_PATHFINDING`, restated per-script.
const PIZNIK_MOVE_PATHFINDING: u32 = 0x001;
/// `UNIT_FLAG_IMMUNE_TO_NPC | UNIT_FLAG_PVP`
/// for the event flag flips.
const PIZNIK_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
const PIZNIK_UNIT_FLAG_PVP: u32 = 0x0000_1000;
/// `FACTION_ESCORT_N_FRIEND_ACTIVE` for the
/// sticky start-event faction.
const PIZNIK_FACTION_ESCORT_FRIEND_ACTIVE: u32 = 495;
// Event phases.
const PIZNIK_PHASE_INIT: u8 = 0;
const PIZNIK_PHASE_SECOND_WAVE: u8 = 1;
const PIZNIK_PHASE_THIRD_WAVE: u8 = 2;
const PIZNIK_PHASE_END: u8 = 3;

// ---- `npc_murkdeep` (enum) ----
// NPC_MURLOC_COATRUNNER (2202), NPC_MURLOC_WARRIOR,
// NPC_MURLOC_HUNTER (2206), NPC_MURKDEEP (10323): summon entries, read.
const MURKDEEP_NPC_COATRUNNER: u32 = 2202;
const MURKDEEP_NPC_WARRIOR: u32 = 2205;
const MURKDEEP_NPC_HUNTER: u32 = 2206;
// NPC_MURKDEEP (10323): areatrigger glue only; dropped.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const MURKDEEP_GO_BONFIRE: u32 = 61_927;
// AREATRIGGER_MURKDEEP (1966), QUEST_WANTED_MURKDEEP (4740): areatrigger
// glue only; dropped.
const MURKDEEP_SPELL_SUNDER_ARMOR: u32 = 11_971;
const MURKDEEP_SPELL_NET: u32 = 6533;
// `UNIT_FLAG_IMMUNE_TO_NPC/PLAYER`.
const MURKDEEP_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
const MURKDEEP_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x0000_0100;
// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` kind 1 reuses
// `FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD`; summon-coords table.
const MURKDEEP_SUMMON_POINTS: [(f32, f32, f32); 3] = [
    (4_984.772, 596.975, -1.172),
    (4_989.618, 599.53, -1.291),
    (4_979.62, 593.845, -0.881),
];

// ---- `npc_magrami_spetre` (enum) ----
// NPC_MAGRAMI_SPECTRE (11560), GO_GHOST_MAGNET,
// GO_GHOST_MAGNET_AURA (177749), SPELL_DESTROY_MAGNET,
// SPELL_PLACE_GHOST_MAGNET (19588): GO-AI glue only; dropped.
const MAGRAMI_SPELL_CURSE_OF_THE_FALLEN: u32 = 18_159;
const MAGRAMI_SPELL_BLUE_AURA: u32 = 17_327;
const MAGRAMI_SPELL_GREEN_AURA: u32 = 18_951;
/// `MOVE_PATHFINDING` ; same bit as
/// `RFD_MOVE_PATHFINDING`, restated per-script.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const MAGRAMI_MOVE_PATHFINDING: u32 = 0x001;
// FACTION_NEUTRAL (634), FACTION_ENNEMY (16): faction helper missing;
// dropped (see unresolved).

// ---- `npc_archmage_tervosh` (enum) ----
// QUEST_MISSING_DIPLO_PT14 (1265), QUEST_MISSING_DIPLO_PT16,
// NPC_TERVOSH (4967), NPC_SENTRY_POINT_GUARD is below, TERVOSH_SAY,
// SPELL_PROUDMOORES_DEFENSE (7120): quest-handler glue only; dropped.
const TERVOSH_SPAWN_DURATION_MS: u32 = 60_000;
const TERVOSH_SPELL_TELEPORT_VISUAL_1: u32 = 7141;
const TERVOSH_SPELL_TELEPORT_VISUAL_2: u32 = 7077;
/// `EMOTE_ONESHOT_SALUTE`:.
const TERVOSH_EMOTE_SALUTE: u32 = 66;
const TERVOSH_NPC_SENTRY_POINT_GUARD: u32 = 5085;
// Script phases.
const TERVOSH_PHASE_PREPARE_TO_ARRIVE: u32 = 0;
const TERVOSH_PHASE_ARRIVE: u32 = 1;
const TERVOSH_PHASE_GUARDS_SALUTE: u32 = 2;
const TERVOSH_PHASE_WAITING: u32 = 4;
const TERVOSH_PHASE_TELEPORT_BACK: u32 = 5;
// MDQP_GUARDS_RESTORE_MOVEMENT (3): unused; dropped.

// ---- `npc_lady_jaina_proudmoore` (enum) ----
// QUEST_JAINAS_AUTOGRAPH (558), QUEST_MISSING_DIPLO_PT17,
// NPC_SUMMONED_WATER_ELEMENTAL (10955): gossip/quest glue or NEEDS (guardian
// count); dropped (see unresolved).
const JAINA_SPELL_FIREBALL: u32 = 20_678;
const JAINA_SPELL_FIREBLAST: u32 = 20_679;
const JAINA_SPELL_BLIZZARD: u32 = 20_680;
const JAINA_SPELL_TELEPORT: u32 = 20_682;
// SPELL_JAINA_WATER_ELEMENTAL (20681): gated by guardian count (no helper);
// dropped (see unresolved).
// Enter-combat sound (5882): no sound helper; dropped (see unresolved).

// ---- `npc_emberstrife` (enum) ----
const EMBERSTRIFE_EMOTE_FRENZY_KILL: i32 = 7797;
const EMBERSTRIFE_EMOTE_WEAKENED: i32 = 11_476;
const EMBERSTRIFE_SPELL_FRENZY: u32 = 8269;
const EMBERSTRIFE_SPELL_CLEAVE: u32 = 19_983;
const EMBERSTRIFE_SPELL_FLAME_BREATH: u32 = 9573;

// ---- `npc_cursed_ooze` / `npc_tainted_ooze` (enum) ----
const OOZE_SPELL_CURSED: u32 = 13_483;
const OOZE_SPELL_TAINTED: u32 = 3335;
const OOZE_SPELL_QUEST_CURSED_JAR: u32 = 15_698;
const OOZE_SPELL_QUEST_TAINTED_JAR: u32 = 15_699;

// ---- `boss_omen` (enum, h 8-23) ----
// NPC_OMEN (15467): entry id, unused by hooks; dropped.
const OMEN_SPELL_ELUNES_CANDLE: u32 = 26_374;
const OMEN_SPELL_OMENS_MOONLIGHT: u32 = 26_392;
const OMEN_SPELL_SELF_DAMAGE: u32 = 26_544;
// SPELL_FIREWORK_EFFECT (25495), SPELL_CLEAVE (20677), SPELL_STARFALL
// (26540): DB spell-list / commented-out only; dropped.
// SOUND_CHARACTER_SPLASH (1097), SOUND_HYDRA_SPECIAL_AGGRO (8460):
// game-event glue only; dropped.
// GAME_EVENT_MINIONS_OF_OMEN (43): game-event system; dropped.
// Omen summon/home coords : game-event glue only;
// dropped (see unresolved).
// Movement chain.
const OMEN_MOVE_PATHFINDING: u32 = 0x001;
const OMEN_MOVE_RUN_MODE: u32 = 0x004;
const OMEN_HOME: (f32, f32, f32) = (7_542.5, -2_870.67, 459.498);

// ---- `boss_eranikus` (enums + 937-951) ----
const ERANIKUS_SPELL_ACID_BREATH: u32 = 24_839;
const ERANIKUS_SPELL_NOXIOUS_BREATH: u32 = 24_818;
const ERANIKUS_SPELL_SHADOWBOLT_VOLLEY: u32 = 25_586;
const ERANIKUS_SPELL_ARCANE_CHANNELING: u32 = 23_017;
const ERANIKUS_SPELL_ERANIKUS_REDEEMED: u32 = 25_846;
// SPELL_CONJURE_RIFT (25813), SPELL_HEALING_TOUCH (23381), SPELL_REGROWTH
// (20665), SPELL_REJUVENATION (20664), SPELL_STARFIRE,
// SPELL_THROW_NIGHTMARE_OBJECT (25004): escort-spell / quest-dummy glue;
// dropped.
const ERANIKUS_NPC_TYRANDE_WHISPERWIND: u32 = 15_633;
const ERANIKUS_NPC_ELUNE_PRIESTESS: u32 = 15_634;
// NPC_ERANIKUS_TYRANT (15491), NPC_NIGHTMARE_PHANTASM,
// NPC_REMULOS (11832), NPC_MALFURION (15362): escort glue; dropped.
const ERANIKUS_SAY_ERANIKUS_KILL: i32 = 11_027;
const ERANIKUS_SAY_TYRANDE_APPEAR: i32 = 11_309;
const ERANIKUS_SAY_TYRANDE_HEAL: i32 = 11_317;
const ERANIKUS_SAY_TYRANDE_FORGIVEN_1: i32 = 11_310;
const ERANIKUS_SAY_TYRANDE_FORGIVEN_2: i32 = 11_311;
const ERANIKUS_SAY_TYRANDE_FORGIVEN_3: i32 = 11_312;
const ERANIKUS_SAY_ERANIKUS_ATTACK_3: i32 = 11_306;
const ERANIKUS_SAY_ERANIKUS_DEFEAT_1: i32 = 11_314;
const ERANIKUS_SAY_ERANIKUS_DEFEAT_2: i32 = 11_315;
const ERANIKUS_SAY_ERANIKUS_DEFEAT_3: i32 = 11_316;
// EMOTE_ERANIKUS_REDEEM (11313): world broadcast, no helper; dropped
// (see unresolved).
const ERANIKUS_EMOTE_TYRANDE_KNEEL: i32 = 11_319;
const ERANIKUS_SAY_TYRANDE_REDEEMED: i32 = 11_320;
const ERANIKUS_SAY_REDEEMED_1: i32 = 11_323;
const ERANIKUS_SAY_REDEEMED_2: i32 = 11_324;
const ERANIKUS_SAY_REDEEMED_3: i32 = 11_326;
const ERANIKUS_SAY_REDEEMED_4: i32 = 11_327;
// Remulos outro / intro says (10866-10879, 11282-11303): escort glue;
// dropped.
const ERANIKUS_POINT_TYRANDE_HEAL: u32 = 5;
const ERANIKUS_POINT_TYRANDE_ABSOLUTION: u32 = 6;
const ERANIKUS_POINT_ERANIKUS_REDEEMED: u32 = 2;
/// `TEMPSUMMON_CORPSE_DESPAWN` ; same kind value as
/// `RAZORGORE_TEMPSUMMON_CORPSE_DESPAWN`.
const ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN: u32 = 5;
const ERANIKUS_MAX_PRIESTESS: u8 = 7;
const ERANIKUS_MOVE_PATHFINDING: u32 = 0x001;
const ERANIKUS_MOVE_RUN_MODE: u32 = 0x004;
const ERANIKUS_NPC_REMULOS: u32 = 11_832;
/// `UNIT_FLAG_SPAWNING | UNIT_FLAG_PACIFIED`
/// for the sub-20% evade arm.
const ERANIKUS_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const ERANIKUS_UNIT_FLAG_PACIFIED: u32 = 0x0002_0000;
/// `UNIT_STAND_STATE_DEAD` ; `STAND`/`KNEEL` reuse
/// `STAND_STATE_STAND`/`STAND_STATE_KNEEL`.
const ERANIKUS_STAND_STATE_DEAD: u8 = 7;
/// `EMOTE_ONESHOT_BOW`.
const ERANIKUS_EMOTE_ONESHOT_BOW: u32 = 2;
// FACTION_FRIENDLY (35): faction helper missing; dropped (see unresolved).
const ERANIKUS_TYRANDE_LOCS: [(f32, f32, f32); 7] = [
    (7_955.826, -2_369.380_9, 486.537_5),
    (7_972.299, -2_519.744_9, 487.863_2),
    (7_972.312_5, -2_521.717_8, 488.041_6),
    (7_976.151_4, -2_549.361, 490.079_8),
    (7_939.483_5, -2_577.44, 488.615_3),
    (7_888.32, -2_566.25, 487.02),
    (7_901.83, -2_565.24, 488.04),
];
const ERANIKUS_ERANIKUS_LOCS: [(f32, f32, f32); 4] = [
    (7_881.72, -2_651.23, 493.29),
    (7_929.86, -2_574.88, 505.35),
    (7_912.98, -2_568.99, 488.71),
    (7_906.57, -2_565.63, 488.39),
];

// ---- `npc_solenor` (enum) ----
// SPELL_FOOLS_PLIGHT (23504): quest spell cast by players, no hook
// reads it; dropped.
const SOLENOR_SPELL_SOUL_FLAME: u32 = 23_272;
const SOLENOR_SPELL_DREADFUL_FRIGHT: u32 = 23_275;
const SOLENOR_SPELL_CREEPING_DOOM: u32 = 23_589;
const SOLENOR_SPELL_CRIPPLING_CLIP: u32 = 23_279;
const SOLENOR_EMOTE_IMMOBILIZED: i32 = 9785;
/// `UNIT_NPC_FLAG_GOSSIP` (Nelson reset).
const SOLENOR_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
const SOLENOR_SPELL_FROST_TRAP: u32 = 13_810;
const SOLENOR_NPC_NELSON_THE_NICE: u32 = 14_536;
/// `NPC_SOLENOR_THE_SLAYER` for the transform
/// morph.
const SOLENOR_NPC_THE_SLAYER: u32 = 14_530;
const SOLENOR_NPC_SOLENOR_THE_SLAYER: u32 = 14_530;
const SOLENOR_NPC_THE_CLEANER: u32 = 14_503;
// QUEST_STAVE_OF_THE_ANCIENTS (7636): quest-gossip glue; dropped.
// Wing Clip rank 3 (14268): spell-hit gate id; read.
const SOLENOR_SPELL_WING_CLIP_R3: u32 = 14_268;
/// `EMOTE_ONESHOT_LAUGH`.
const SOLENOR_EMOTE_LAUGH: u32 = 11;

// ---- `npc_colossus` (enum) ----
const COLOSSUS_SPELL_COLOSSAL_SMASH: u32 = 26_167;
const COLOSSUS_NPC_ZORA: u32 = 15_740;
const COLOSSUS_NPC_REGAL: u32 = 15_741;
const COLOSSUS_NPC_ASHI: u32 = 15_742;
const COLOSSUS_TEXT_REGAL: i32 = 11_424;
const COLOSSUS_TEXT_ZORA: i32 = 11_425;
const COLOSSUS_TEXT_ASHI: i32 = 11_426;
// VAR_WE_HIVE_REWARD / WAR_EFFORT_* / WUPDATE_EVENTS: world-state glue;
// dropped (see unresolved).

// ---- `npc_Geologist_Larksbane` (enum, cpp ~636-642) ----
// GO_GLYPHED_CRYSTAL (180514) + crystal poses: `SummonGameObject` has no
// helper (see unresolved); dropped.
// Baristolth entry (15180): used by NEEDS-MAP-HELPER-adjacent say; kept
// because `nearest_creature_with_entry` is available.
const LARKSBANE_NPC_BARISTOLTH: u32 = 15_180;
/// `GO_GLYPHED_CRYSTAL`.
const LARKSBANE_GO_GLYPHED_CRYSTAL: u32 = 180_514;
/// Crystal poses : x, y, z, o, rot2, rot3.
const LARKSBANE_CRYSTAL_POSES: [(f32, f32, f32, f32, f32, f32); 3] = [
    (
        -6_825.29, 809.125, 51.869_9, 0.349_065, 0.173_648, 0.984_808,
    ),
    (-6_822.21, 808.584, 51.588_5, 2.775_07, 0.983_254, 0.182_238),
    (
        -6_823.57, 811.977, 51.442_6, 4.415_68, -0.803_857, 0.594_823,
    ),
];
// `UNIT_NPC_FLAGS` questgiver/gossip bits reuse the NAGMARA/WINDSOR
// precedent (`UNIT_NPC_FLAG_GOSSIP` 0x01 / `UNIT_NPC_FLAG_QUESTGIVER` 0x02
// via `UNIT_NPC_FLAGS`); restated per-script.
const LARKSBANE_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
const LARKSBANE_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
/// `EMOTE_ONESHOT_TALK`: / `EMOTE_ONESHOT_EXCLAMATION`:
///.
const LARKSBANE_EMOTE_TALK: u32 = 1;
const LARKSBANE_EMOTE_EXCLAMATION: u32 = 5;

// ---- `npc_Emissary_Romankhan` (enum) ----
const ROMANKHAN_SPELL_WILT: u32 = 23_772;
const ROMANKHAN_SPELL_SUFFERING_OF_SANITY: u32 = 23_773;
const ROMANKHAN_SPELL_SYSTEM_SHOCK: u32 = 23_774;
/// `SELECT_FLAG_NO_TOTEM`;
/// `SelectAttackingTarget` default.
const ROMANKHAN_SELECT_FLAG_NO_TOTEM: u32 = 0x100;

// ---- `npc_anachronos_the_ancient` (enum) ----
const ANACHRONOS_NPC_MERITHRA: u32 = 15_378;
/// `UNIT_FLAG_IMMUNE_TO_NPC` for the
/// qiraji-warrior summon arm.
const ANACHRONOS_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
const ANACHRONOS_NPC_CAELESTRASZ: u32 = 15_379;
const ANACHRONOS_NPC_ARYGOS: u32 = 15_380;
const ANACHRONOS_NPC_TRIGGER: u32 = 15_454;
const ANACHRONOS_NPC_FANDRAL: u32 = 15_382;
const ANACHRONOS_NPC_KALDOREI: u32 = 15_423;
const ANACHRONOS_NPC_WASP: u32 = 15_414;
const ANACHRONOS_NPC_DRONE: u32 = 15_421;
const ANACHRONOS_NPC_TANK: u32 = 15_422;
const ANACHRONOS_NPC_CONQUEROR: u32 = 15_424;
/// `UNIT_FLAG_SPAWNING` (anachronos reset).
const ANACHRONOS_UNIT_FLAG_SPAWNING: u32 = 0x02;
/// `UNIT_FLAG_NOT_SELECTABLE` (trigger flag arm).
const ANACHRONOS_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const ANACHRONOS_SAY_INTRO_1: i32 = 10_909;
const ANACHRONOS_SAY_FANDRAL_INTRO_2: i32 = 10_910;
const ANACHRONOS_SAY_MERITHRA_INTRO_3: i32 = 10_911;
const ANACHRONOS_EMOTE_ARYGOS_NOD: i32 = 10_913;
const ANACHRONOS_SAY_CAELESTRASZ_INTRO_4: i32 = 10_914;
const ANACHRONOS_EMOTE_MERITHRA_GLANCE: i32 = 10_912;
const ANACHRONOS_SAY_MERITHRA_INTRO_5: i32 = 10_908;
const ANACHRONOS_SAY_MERITHRA_ATTACK_1: i32 = 10_903;
const ANACHRONOS_SAY_ARYGOS_ATTACK_2: i32 = 10_904;
const ANACHRONOS_SAY_ARYGOS_ATTACK_3: i32 = 10_901;
const ANACHRONOS_SAY_CAELESTRASZ_ATTACK_4: i32 = 10_907;
const ANACHRONOS_SAY_CAELESTRASZ_ATTACK_5: i32 = 10_902;
const ANACHRONOS_SAY_SEAL_1: i32 = 10_915;
const ANACHRONOS_SAY_FANDRAL_SEAL_2: i32 = 10_916;
const ANACHRONOS_SAY_SEAL_3: i32 = 10_917;
const ANACHRONOS_SAY_SEAL_4: i32 = 10_930;
const ANACHRONOS_SAY_SEAL_5: i32 = 10_920;
const ANACHRONOS_SAY_FANDRAL_SEAL_6: i32 = 10_921;
const ANACHRONOS_EMOTE_FANDRAL_EXHAUSTED: i32 = 10_922;
const ANACHRONOS_SAY_EPILOGUE_1: i32 = 10_923;
const ANACHRONOS_SAY_EPILOGUE_2: i32 = 10_924;
const ANACHRONOS_SAY_EPILOGUE_3: i32 = 10_925;
// EMOTE_SCEPTER (10926): unused body; dropped.
const ANACHRONOS_SAY_FANDRAL_EPILOGUE_4: i32 = 10_927;
const ANACHRONOS_SAY_FANDRAL_EPILOGUE_5: i32 = 10_928;
const ANACHRONOS_EMOTE_FANDRAL_SHATTER: i32 = 10_929;
const ANACHRONOS_SAY_EPILOGUE_6: i32 = 10_931;
const ANACHRONOS_SAY_FANDRAL_EPILOGUE_7: i32 = 10_932;
const ANACHRONOS_EMOTE_DISAPPOINTED: i32 = 10_933;
const ANACHRONOS_EMOTE_PICKUP: i32 = 10_934;
const ANACHRONOS_SAY_EPILOGUE_8: i32 = 10_935;
/// `EMOTE_ONESHOT_LIFTOFF` animation id
/// for the epilogue liftoff.
const ANACHRONOS_EMOTE_ONESHOT_LIFTOFF: u32 = 254;
// ITEM_SCEPTER (20738): `SetVirtualItem` has no helper; dropped (see unresolved).
const ANACHRONOS_SPELL_MERITHRA_WAKE: u32 = 25_145;
const ANACHRONOS_GO_MERITHRA_WAKE: u32 = 180_604;
const ANACHRONOS_SPELL_ARYGOS_VENGEANCE: u32 = 25_149;
const ANACHRONOS_SPELL_MOLTEN_RAIN: u32 = 25_150;
const ANACHRONOS_SPELL_MOLTEN_RAIN_VISUAL: u32 = 25_169;
const ANACHRONOS_SPELL_MOLTEN_RAIN_DAMAGE: u32 = 25_170;
const ANACHRONOS_SPELL_TIME_STOP: u32 = 25_158;
const ANACHRONOS_SPELL_GLYPH_OF_WARDING: u32 = 25_166;
const ANACHRONOS_SPELL_PRISMATIC_BARRIER: u32 = 25_159;
const ANACHRONOS_SPELL_CALL_ANCIENTS: u32 = 25_167;
const ANACHRONOS_SPELL_SHATTER_HAMMER: u32 = 25_182;
// Unnamed `CastSpell(pTemp, 25171)` in `DoTimeStopArmy`.
const ANACHRONOS_SPELL_TIME_STOP_AURA: u32 = 25_171;
// Hover aura (17131/1741/1795).
const ANACHRONOS_SPELL_HOVER: u32 = 17_131;
const ANACHRONOS_POINT_DRAGON_ATTACK: u32 = 0;
const ANACHRONOS_POINT_EXIT: u32 = 1;
// POINT_ID_GATE (2): unused in implemented paths; dropped.
// POINT_ID_SCEPTER (3): `SummonGameObject` arm only; dropped.
const ANACHRONOS_POINT_SCEPTER_1: u32 = 4;
const ANACHRONOS_POINT_SCEPTER_2: u32 = 5;
const ANACHRONOS_MAX_KALDOREI: u8 = 20;
const ANACHRONOS_MAX_QIRAJI: u8 = 6;
const ANACHRONOS_GO_AQ_BARRIER: u32 = 176_146;
const ANACHRONOS_GO_AQ_GATE_ROOTS: u32 = 176_147;
const ANACHRONOS_GO_AQ_GATE_RUNES: u32 = 176_148;
// Gate phases.
const ANACHRONOS_AQ_OPEN_IF_CLOSED: u32 = 0;
const ANACHRONOS_AQ_PREPARE_CLOSE: u32 = 1;
const ANACHRONOS_AQ_CLOSE: u32 = 2;
const ANACHRONOS_AQ_RESET: u32 = 3;
const ANACHRONOS_AQ_CLOSE_QUIETLY: u32 = 4;
/// `TEMPSUMMON_CORPSE_DESPAWN` kind 5 reuses
/// `ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN`.
const ANACHRONOS_MOVE_PATHFINDING: u32 = 0x001;
const ANACHRONOS_MOVE_RUN_MODE: u32 = 0x004;
/// `EMOTE_ONESHOT_SHOUT` / `EMOTE_ONESHOT_YES` / `EMOTE_ONESHOT_LIFTOFF`
///.
const ANACHRONOS_EMOTE_SHOUT: u32 = 22;
const ANACHRONOS_EMOTE_YES: u32 = 273;
const ANACHRONOS_EMOTE_LIFTOFF: u32 = 254;
// UNIT_FLAG bits (SPAWNING/IMMUNE_TO_NPC/NOT_SELECTABLE): flag writes
// have no helper; dropped (see unresolved).
// Dragon spawn table.
const ANACHRONOS_DRAGONS: [(u32, f32, f32, f32, f32); 4] = [
    (15_382, -8_029.301, 1_534.612, 2.609, 3.121),
    (15_380, -8_034.227, 1_536.58, 2.609, 6.161),
    (15_379, -8_031.935, 1_532.658, 2.609, 1.012),
    (15_378, -8_034.106, 1_534.224, 2.609, 0.29),
];
// Conqueror anchors.
const ANACHRONOS_CONQUERORS: [(f32, f32, f32); 3] = [
    (-8_092.12, 1_508.32, 2.94),
    (-8_096.54, 1_525.84, 2.83),
    (-8_097.81, 1_541.74, 2.88),
];
// Movement table.
const ANACHRONOS_MOVEMENT: [(f32, f32, f32); 10] = [
    (-8_250.951, 1_500.241, 110.0),
    (-8_107.867, 1_526.102, 2.645),
    (-8_103.861, 1_525.923, 2.677),
    (-8_110.313, 1_522.049, 2.618),
    (-8_100.921, 1_527.74, 2.871),
    (-8_115.27, 1_515.926, 3.305),
    (-8_116.879, 1_530.615, 3.762),
    (-7_997.79, 1_548.664, 3.738),
    (-8_061.933, 1_496.196, 2.556),
    (-8_008.705, 1_446.063, 44.104),
];
// QUEST_A_PAWN_ON_THE_ETERNAL_BOARD (8519): quest glue; dropped.
// SCENE_BLOCK_TIME (15 * MINUTE * IN_MILLISECONDS = 900_000): delay arm of
// `ForcedDespawn` has no helper; cited in NEEDS comment, dropped.

// ---- Hunter-Killer / Krug event ----
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const HUNTERKILLER_NPC_HUNTERKILLER: u32 = 15_620;
const HUNTERKILLER_NPC_KRUG: u32 = 15_612;
// NPC_MEROK_LONGSTRIDE (15613), NPC_SHADOW_PRIESTESS_SHAI (15615): raw ids
// read in `InitOtherNPCsGuids`; kept.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const HUNTERKILLER_NPC_MEROK: u32 = 15_613;
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const HUNTERKILLER_NPC_SHAI: u32 = 15_615;
const HUNTERKILLER_NPC_GRUNT: u32 = 15_616;
const HUNTERKILLER_SAY_LINE_1: i32 = -1_780_131;
const HUNTERKILLER_SAY_LINE_2: i32 = -1_780_132;
const HUNTERKILLER_SAY_LINE_3: i32 = -1_780_133;
const HUNTERKILLER_SAY_LINE_4: i32 = -1_780_134;
const HUNTERKILLER_SAY_LINE_5: i32 = -1_780_135;
const HUNTERKILLER_SAY_LINE_6: i32 = -1_780_136;
const HUNTERKILLER_SAY_LINE_7: i32 = -1_780_137;
const HUNTERKILLER_SAY_LINE_8: i32 = -1_780_138;
const HUNTERKILLER_SAY_LINE_9: i32 = -1_780_139;
const HUNTERKILLER_SPELL_THUNDERCLAP: u32 = 15_588;
const HUNTERKILLER_SPELL_CHARGE: u32 = 25_821;
const HUNTERKILLER_SPELL_CLEAVE: u32 = 11_427;
const HUNTERKILLER_SPELL_FEAR: u32 = 25_815;
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const HUNTERKILLER_SPAWN: (f32, f32, f32, f32) = (-7_765.0, 536.0, -43.0, 0.8);
const HUNTERKILLER_WAYPOINTS: [(f32, f32, f32); 16] = [
    (-7_769.14, 549.365, -44.111_1),
    (-7_762.88, 564.709, -45.912_5),
    (-7_749.28, 589.14, -47.161_7),
    (-7_748.5, 622.853, -45.294_6),
    (-7_730.37, 643.343, -46.786_6),
    (-7_694.24, 660.321, -51.037_7),
    (-7_674.25, 671.264, -50.459_2),
    (-7_655.01, 671.601, -47.916_1),
    (-7_634.07, 672.497, -47.861_7),
    (-7_603.06, 667.321, -48.642_9),
    (-7_571.59, 665.263, -48.389_9),
    (-7_562.58, 687.328, -49.986_4),
    (-7_559.18, 689.958, -40.865_4),
    (-7_555.3, 692.953, -30.756_2),
    (-7_548.27, 697.037, -25.663_2),
    (-7_547.07, 706.949, -17.700_1),
];
// HUNTERKILLER_DEST_POS_* : unused body; dropped.
const KRUG_MEROK_SPAWN: (f32, f32, f32) = (-7_537.15, 731.184, -16.418_1);
const KRUG_MEROK_DEST: (f32, f32, f32) = (-7_542.45, 720.155, -15.680_1);
const KRUG_SHAI_SPAWN: (f32, f32, f32) = (-7_556.6, 749.007, -17.578_8);
const KRUG_SHAI_DEST: (f32, f32, f32) = (-7_553.46, 720.924, -16.715);
// QUEST_FIELD_DUTY (8731), QUEST_FIELD_DUTY_PAPERS (8732): gossip glue;
// dropped. Field-duty event states.
const KRUG_EVENT_NOT_STARTED: u8 = 0;
const KRUG_EVENT_STARTED: u8 = 1;
const KRUG_EVENT_COMPLETE: u8 = 2;
// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT` kind 4 reuses the shared const.

// ---- `npc_Merok` / `npc_Shai` ----
const MEROK_SPELL_HEALING_WAVE: u32 = 15_982;
const SHAI_SPELL_FLASH_HEAL: u32 = 17_138;

// ---- `mob_captured_felwood_ooze` (enum) ----
const OOZE_PRIMAL_SPELL_MERGING: u32 = 16_032;
const OOZE_PRIMAL_NPC_PRIMAL_OOZE: u32 = 6557;

// ---- Simone quests (enum) ----
// SPELL_FOOLS_PLIGHT (23504): quest spell cast by players, no hook reads
// it; dropped (see unresolved).
const SIMONE_SPELL_CHAIN_LIGHTNING: u32 = 23_206;
const SIMONE_SPELL_TEMPTRESS_KISS: u32 = 23_205;
const SIMONE_SPELL_SILENCE: u32 = 23_207;
const SIMONE_EMOTE_SILENCE: i32 = 9762;
// NPC_SIMONE_THE_INCONSPICUOUS (14527), NPC_SIMONE_THE_SEDUCTRESS (14533):
// own-script entries, unused by hooks; dropped.
const SIMONE_NPC_PRECIOUS: u32 = 14_528;
/// `NPC_SIMONE_THE_SEDUCTRESS`:: transform summon.
const SIMONE_NPC_SEDUCTRESS: u32 = 14_533;
/// `NPC_PRECIOUS_THE_DEVOURER`:: transform summon.
const SIMONE_NPC_DEVOURER: u32 = 14_538;
/// `NPC_THE_CLEANER`:: demon-despawn summon.
const SIMONE_NPC_THE_CLEANER: u32 = 14_503;
// QUEST_STAVE_OF_THE_ANCIENTS (7636): quest-gossip glue; dropped.
// Viper Sting rank 3 gate (14280): read.
const SIMONE_SPELL_VIPER_STING_R3: u32 = 14_280;
// `TEMPSUMMON_DEAD_DESPAWN` kind 7 reuses `RFD_TEMPSUMMON_DEAD_DESPAWN`.
// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` kind 1 reuses
// `FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD`.

// ---- `npc_artorius` (enum) ----
const ARTORIUS_SPELL_DEMONIC_FRENZY: u32 = 23_257;
const ARTORIUS_SPELL_DEMONIC_DOOM: u32 = 23_298;
const ARTORIUS_SPELL_STINGING_TRAUMA: u32 = 23_299;
const ARTORIUS_EMOTE_POISON: i32 = 9786;
const ARTORIUS_NPC_AMIABLE: u32 = 14_531;
const ARTORIUS_NPC_DOOMBRINGER: u32 = 14_535;
// NPC_THE_CLEANER (14503): reuses SOLENOR_NPC_THE_CLEANER.
// QUEST_STAVE_OF_THE_ANCIENTS (7636): dropped (above).
// Serpent Sting gates (Rank 8/9): read.
const ARTORIUS_SPELL_SERPENT_STING_R8: u32 = 13_555;
const ARTORIUS_SPELL_SERPENT_STING_R9: u32 = 25_295;
/// `EMOTE_ONESHOT_ROAR`.
const ARTORIUS_EMOTE_ROAR: u32 = 15;
/// `EMOTE_ONESHOT_SHOUT`.
const INCONSPICUOUS_EMOTE_SHOUT: u32 = 22;

// ---- `npc_umi_yeti` (enum) ----
const YETI_SPELL_UNSUMMON: u32 = 17_163;

// ---- `npc_polly` (enum) ----
const POLLY_SAY_CRACKER: i32 = 3167;
const POLLY_SAY_SQUAWK: i32 = 3165;

// ---- `npc_twiggy_flathead` (enum) ----
const TWIGGY_SAY_BIG_WILL_READY: i32 = 2421;
// SAY_BEGIN (2301) / SAY_FRAY (2318) / SAY_DOWN (2355) / SAY_OVER (2320):
// step-2 NEEDS arms only; dropped (see unresolved).
// NPC_TWIGGY (6248), NPC_BIG_WILL (6238): areatrigger glue only; dropped.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const TWIGGY_NPC_CHALLENGER: u32 = 6240;
/// `UNIT_FLAG_SPAWNING` for the
/// challenger-ready unflag.
const TWIGGY_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const TWIGGY_NPC_SPECTATOR: u32 = 6249;
/// `EMOTE_ONESHOT_ROAR` / `EMOTE_ONESHOT_CHEER` / `EMOTE_ONESHOT_RUDE`
///.
const TWIGGY_EMOTE_ROAR: u32 = 15;
const TWIGGY_EMOTE_CHEER: u32 = 4;
const TWIGGY_EMOTE_RUDE: u32 = 14;
// QUEST_AFFRAY (1719): areatrigger glue; dropped.
// FACTION_FRIENDLY (35), FACTION_MONSTER (16), FACTION_CREATURE (7):
// faction helper missing; dropped (see unresolved).
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` kind 1 reuses
/// `FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD`.
const TWIGGY_CHALLENGER_LOCS: [(f32, f32, f32, f32); 6] = [
    (-1_683.0, -4_326.0, 2.79, 0.0),
    (-1_682.0, -4_329.0, 2.79, 0.0),
    (-1_683.0, -4_330.0, 2.79, 0.0),
    (-1_680.0, -4_334.0, 2.79, 1.49),
    (-1_674.0, -4_326.0, 2.79, 3.49),
    (-1_677.0, -4_334.0, 2.79, 1.66),
];

// ---- `npc_mission_possible_but_not_probable` ----
const MISSION_NPC_DRONE: u32 = 7310;
const MISSION_NPC_PATROLLER: u32 = 7308;
const MISSION_NPC_LOOKOUT: u32 = 7307;
const MISSION_NPC_GALLYWIX: u32 = 7288;
const MISSION_SPELL_VEIN_RUPTURE: u32 = 10_265;
const MISSION_SPELL_LUNG_PUNCTURE: u32 = 10_266;
const MISSION_SPELL_SLUSH: u32 = 10_267;
const MISSION_SPELL_DECIMATE: u32 = 10_268;
// `SPELLFAMILY_ROGUE` + `CF_ROGUE_*` bits: spell-family match has no helper;
// cited in NEEDS comments, no consts emitted (see unresolved).

// ---- `npc_sarilus_foulborne` (enum) ----
const SARILUS_NPC_ELEMENTAL: u32 = 4479;
// SPELL_ELEMENTALS (6490), SPELL_FEED_PASSIVE (6498): gossip/quest glue;
// dropped.
const SARILUS_SPELL_ELEMENTALS_PASSIVE: u32 = 6488;
const SARILUS_SPELL_FROSTBOLT: u32 = 20_806;

// ---- `npc_plucky_johnson` (enum) ----
// FACTION_FRIENDLY (35): dropped (above).
/// `UNIT_FLAG_SPAWNING` for the reset
/// unflag.
const PLUCKY_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
// QUEST_SCOOP (1950): gossip glue; dropped.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const PLUCKY_SPELL_HUMAN: u32 = 9192;
const PLUCKY_SPELL_CHICKEN: u32 = 9220;
/// `TEXTEMOTE_BECKON`.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const PLUCKY_TEXTEMOTE_BECKON: u32 = 7;
/// `TEXTEMOTE_CHICKEN`.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const PLUCKY_TEXTEMOTE_CHICKEN: u32 = 22;
/// `EMOTE_ONESHOT_WAVE`.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const PLUCKY_EMOTE_WAVE: u32 = 3;
// `UNIT_NPC_FLAG_GOSSIP` bit reuses the NAGMARA precedent, restated.
const PLUCKY_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;

// ---- `npc_grenka_bloodscreech` ----
const GRENKA_NPC_GRENKA: u32 = 4490;
const GRENKA_NPC_HARPY: u32 = 4100;
// `UNIT_FLAG_SPAWNING | UNIT_FLAG_PACIFIED | UNIT_FLAG_IMMUNE_TO_NPC`
// (`/558/550`).
const GRENKA_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const GRENKA_UNIT_FLAG_PACIFIED: u32 = 0x0002_0000;
const GRENKA_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
const GRENKA_HARPIES: [(u32, f32, f32, f32, f32); 5] = [
    (GRENKA_NPC_HARPY, -5_587.69, -1_571.45, 11.21, 6.14),
    (GRENKA_NPC_HARPY, -5_587.69, -1_571.45, 11.21, 6.14),
    (GRENKA_NPC_HARPY, -5_589.63, -1_575.89, 11.75, 6.02),
    (GRENKA_NPC_HARPY, -5_587.69, -1_571.45, 11.21, 6.14),
    (GRENKA_NPC_GRENKA, -5_589.63, -1_575.89, 11.75, 6.02),
];

// ===== state structs (member order) =====

/// `EnragedFoulwealdAi` state.
/// `m_moundGUID` is GO-glue write-only (`SetMoundGuid`);
/// dropped (see unresolved).
pub(crate) struct EnragedFoulwealdAi {
    timer_ms: u32,
}

impl EnragedFoulwealdAi {
    pub(super) fn new() -> Self {
        Self { timer_ms: 0 }
    }
}

/// `npc_mistAI` state (`FollowerAI`-derived; `Reset` is
/// empty and the follow/credit lifecycle rides the
/// framework in `escort.rs`).
pub(crate) struct MistAi;

impl MistAi {
    pub(super) fn new() -> Self {
        Self
    }
}

/// `npc_kerlonianAI` state (`FollowerAI`-derived,
/// `darkshore.cpp:61-177`): fall-asleep timer only; the
/// follow/pause/complete lifecycle rides the framework.
pub(crate) struct KerlonianAi {
    fall_asleep_timer_ms: u32,
}

impl KerlonianAi {
    pub(super) fn new() -> Self {
        Self {
            fall_asleep_timer_ms: 0,
        }
    }
}

/// `npc_rabid_thistle_bearAI` state (`FollowerAI`-derived,
/// `darkshore.cpp:773-819`): capture despawn timer only (`None`
/// is the oracle's `-1` inactive sentinel).
pub(crate) struct RabidThistleBearAi {
    captured_timer_ms: Option<u32>,
}

impl RabidThistleBearAi {
    pub(crate) fn new() -> Self {
        Self {
            captured_timer_ms: None,
        }
    }
}

/// `npc_toogaAI` state (`FollowerAI`-derived,
/// `tanaris.cpp:56-173`): random-speech timer, post-event
/// timer/phase, and Torta's guid.
pub(crate) struct ToogaAi {
    check_speech_timer_ms: u32,
    post_event_timer_ms: u32,
    post_event_phase: u32,
    torta_guid: ObjectGuid,
}

impl ToogaAi {
    pub(super) fn new() -> Self {
        Self {
            check_speech_timer_ms: 0,
            post_event_timer_ms: 0,
            post_event_phase: 0,
            torta_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `npc_ringoAI` state (`FollowerAI`-derived,
/// `ungoro_crater.cpp:150-306`): faint timer, end-event
/// progress/timer, and Spraggle's unit pointer as guid.
pub(crate) struct RingoAi {
    faint_timer_ms: u32,
    end_event_progress: u32,
    end_event_timer_ms: u32,
    spraggle_guid: ObjectGuid,
}

impl RingoAi {
    pub(super) fn new() -> Self {
        Self {
            faint_timer_ms: 0,
            end_event_progress: 0,
            end_event_timer_ms: 0,
            spraggle_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `MawsAi` state.
pub(crate) struct MawsAi {
    last_waypoint: u32,
    rampage_timer_ms: u32,
    rampage_timer_max_ms: u32,
    frenzy_timer_ms: u32,
    frenzy_timer_max_ms: u32,
    dark_water_timer_ms: u32,
    leave_combat_timer_ms: u32,
    in_combat: bool,
    phase_two: bool,
}

impl MawsAi {
    pub(super) fn new() -> Self {
        Self {
            last_waypoint: 0,
            rampage_timer_ms: 0,
            rampage_timer_max_ms: 0,
            frenzy_timer_ms: 0,
            frenzy_timer_max_ms: 0,
            dark_water_timer_ms: 0,
            leave_combat_timer_ms: 0,
            in_combat: false,
            phase_two: false,
        }
    }
}

/// `LazyPeonAi` state.
pub(crate) struct LazyPeonAi {
    timer_before_sleep_ms: u32,
    timer_before_working_ms: u32,
    timer_before_moving_to_lumberpile_ms: u32,
    state: u8,
    player_guid: ObjectGuid,
}

impl LazyPeonAi {
    pub(super) fn new() -> Self {
        Self {
            timer_before_sleep_ms: 0,
            timer_before_working_ms: 3000,
            state: LAZY_PEON_STATE_SLEEPING,
            timer_before_moving_to_lumberpile_ms: 2000,
            player_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `PiznikAi` state.
/// `m_playerGUID` is gossip-glue write-only (quest reward has no
/// helper); dropped (see unresolved).
pub(crate) struct PiznikAi {
    in_event: bool,
    event_timer_ms: u32,
    event_phase: u8,
}

impl PiznikAi {
    pub(super) fn new() -> Self {
        Self {
            in_event: false,
            event_timer_ms: 0,
            event_phase: 0,
        }
    }
}

/// `MurkdeepAi` state.
pub(crate) struct MurkdeepAi {
    player_guid: ObjectGuid,
    bonfire_guid: ObjectGuid,
    has_fled: bool,
    event_state: bool,
    event_phase: u8,
    event_timer_ms: u32,
    sunder_armor_timer_ms: u32,
    net_timer_ms: u32,
}

impl MurkdeepAi {
    pub(super) fn new() -> Self {
        Self {
            player_guid: ObjectGuid::EMPTY,
            bonfire_guid: ObjectGuid::EMPTY,
            has_fled: false,
            event_state: false,
            event_phase: 0,
            event_timer_ms: 0,
            sunder_armor_timer_ms: 0,
            net_timer_ms: 0,
        }
    }
}

/// `MagramiSpectreAi` state.
/// `m_guidMagnet` is GO-glue write-only (`SetMagnetGuid` link has no
/// contact/home helper); dropped (see unresolved).
pub(crate) struct MagramiSpectreAi {
    #[allow(dead_code)] // read by NO-DISPATCHER update_corpse
    corpse_timer_ms: u32,
    timer_ms: u32,
    curse_timer_ms: u32,
    is_green: bool,
}

impl MagramiSpectreAi {
    pub(super) fn new() -> Self {
        Self {
            corpse_timer_ms: 20_000,
            timer_ms: 0,
            curse_timer_ms: 0,
            is_green: false,
        }
    }
}

/// `ArchmageTervoshAi` state.
pub(crate) struct ArchmageTervoshAi {
    event_started: bool,
    despawn_delay_timer_ms: u32,
    event_phase: u32,
    next_phase_delay_timer_ms: u32,
}

impl ArchmageTervoshAi {
    pub(super) fn new() -> Self {
        Self {
            event_started: false,
            event_phase: TERVOSH_PHASE_ARRIVE,
            next_phase_delay_timer_ms: 1000,
            despawn_delay_timer_ms: TERVOSH_SPAWN_DURATION_MS,
        }
    }
}

/// `LadyJainaAi` state.
pub(crate) struct LadyJainaAi {
    spell_timer_ms: u32,
    special_timer_ms: u32,
}

impl LadyJainaAi {
    pub(super) fn new() -> Self {
        Self {
            spell_timer_ms: 3000,
            special_timer_ms: 15_000,
        }
    }
}

/// `EmberstrifeAi` state.
pub(crate) struct EmberstrifeAi {
    cleave_timer_ms: u32,
    frenzy_timer_ms: u32,
    flame_breath_timer_ms: u32,
    weakened: bool,
}

impl EmberstrifeAi {
    pub(super) fn new() -> Self {
        Self {
            cleave_timer_ms: 0,
            frenzy_timer_ms: 0,
            flame_breath_timer_ms: 0,
            weakened: false,
        }
    }
}

/// `CursedOozeAi` state.
pub(crate) struct CursedOozeAi {
    spell_timer_ms: u32,
}

impl CursedOozeAi {
    pub(super) fn new() -> Self {
        Self {
            spell_timer_ms: 3000,
        }
    }
}

/// `TaintedOozeAi` state.
pub(crate) struct TaintedOozeAi {
    spell_timer_ms: u32,
}

impl TaintedOozeAi {
    pub(super) fn new() -> Self {
        Self {
            spell_timer_ms: 3000,
        }
    }
}

/// `EranikusAi` state.
pub(crate) struct EranikusAi {
    acid_breath_timer_ms: u32,
    noxious_breath_timer_ms: u32,
    shadowbolt_volley_timer_ms: u32,
    event_timer_ms: u32,
    tyrande_move_timer_ms: u32,
    event_phase: u8,
    health_check: u8,
    remulos_guid: ObjectGuid,
    tyrande_guid: ObjectGuid,
    priestess_guids: Vec<ObjectGuid>,
}

impl EranikusAi {
    pub(super) fn new() -> Self {
        Self {
            acid_breath_timer_ms: 10_000,
            noxious_breath_timer_ms: 3000,
            shadowbolt_volley_timer_ms: 5000,
            event_timer_ms: 0,
            tyrande_move_timer_ms: 0,
            event_phase: 0,
            health_check: 85,
            remulos_guid: ObjectGuid::EMPTY,
            tyrande_guid: ObjectGuid::EMPTY,
            priestess_guids: Vec::new(),
        }
    }
}

/// `SolenorAi` state.
pub(crate) struct SolenorAi {
    transform_timer_ms: u32,
    transform_emote_timer_ms: u32,
    transform: bool,
    hunter_guid: ObjectGuid,
    dreadful_fright_timer_ms: u32,
    creeping_doom_timer_ms: u32,
    cast_soul_flame_timer_ms: u32,
    despawn_timer_ms: u32,
}

impl SolenorAi {
    pub(super) fn new() -> Self {
        Self {
            transform_timer_ms: 0,
            transform_emote_timer_ms: 0,
            transform: false,
            hunter_guid: ObjectGuid::EMPTY,
            dreadful_fright_timer_ms: 0,
            creeping_doom_timer_ms: 0,
            cast_soul_flame_timer_ms: 0,
            despawn_timer_ms: 0,
        }
    }
}

/// `ColossusAi` state (plus ctor-text guard).
pub(crate) struct ColossusAi {
    colossal_smash_timer_ms: u32,
    colossal_smash_emote_timer_ms: u32,
    first_smash: bool,
    intro_said: bool,
}

impl ColossusAi {
    pub(super) fn new() -> Self {
        Self {
            colossal_smash_timer_ms: 60_000,
            colossal_smash_emote_timer_ms: 0,
            first_smash: true,
            intro_said: false,
        }
    }
}

/// `GeologistLarksbaneAi` state: crystal guids restored with the
/// summon-port list.
pub(crate) struct GeologistLarksbaneAi {
    next_action_timer_ms: u32,
    curr_action: u32,
    /// `lCrystalGUIDs`: the three summoned crystals.
    crystal_guids: [ObjectGuid; 3],
}

impl GeologistLarksbaneAi {
    pub(super) fn new() -> Self {
        Self {
            next_action_timer_ms: 0,
            curr_action: 0,
            crystal_guids: [ObjectGuid::EMPTY; 3],
        }
    }
}

/// `EmissaryRomankhanAi` state.
pub(crate) struct EmissaryRomankhanAi {
    wilt_timer_ms: u32,
    shock_timer_ms: u32,
    sanity_timer_ms: u32,
    check_player_timer_ms: u32,
    player_guids: [ObjectGuid; 60],
    need_check: bool,
}

impl EmissaryRomankhanAi {
    pub(super) fn new() -> Self {
        Self {
            wilt_timer_ms: 0,
            shock_timer_ms: 0,
            sanity_timer_ms: 1,
            check_player_timer_ms: 1000,
            player_guids: [ObjectGuid::EMPTY; 60],
            need_check: false,
        }
    }
}

/// `AnachronosAi` state (; GO
/// pointers re-resolved per use, no fields).
pub(crate) struct AnachronosAi {
    event_timer_ms: u32,
    event_stage: u32,
    fandral_guid: ObjectGuid,
    merithra_guid: ObjectGuid,
    caelestrasz_guid: ObjectGuid,
    arygos_guid: ObjectGuid,
    player_guid: ObjectGuid,
    trigger_guid: ObjectGuid,
    qiraji_warrior_guids: Vec<ObjectGuid>,
    aq_open: bool,
}

impl AnachronosAi {
    pub(super) fn new() -> Self {
        Self {
            event_timer_ms: 0,
            event_stage: 0,
            fandral_guid: ObjectGuid::EMPTY,
            merithra_guid: ObjectGuid::EMPTY,
            caelestrasz_guid: ObjectGuid::EMPTY,
            arygos_guid: ObjectGuid::EMPTY,
            player_guid: ObjectGuid::EMPTY,
            trigger_guid: ObjectGuid::EMPTY,
            qiraji_warrior_guids: Vec::new(),
            aq_open: true,
        }
    }
}

/// `HiveRegalHunterKillerAi` state.
pub(crate) struct HiveRegalHunterKillerAi {
    thunderclap_timer_ms: u32,
    charge_timer_ms: u32,
    cleave_timer_ms: u32,
    fear_timer_ms: u32,
    move_timer_ms: u32,
    waypoint: u32,
    reached_camp: bool,
}

impl HiveRegalHunterKillerAi {
    pub(super) fn new() -> Self {
        Self {
            thunderclap_timer_ms: 17_000,
            charge_timer_ms: 0,
            cleave_timer_ms: 0,
            fear_timer_ms: 0,
            move_timer_ms: 0,
            waypoint: 0,
            reached_camp: false,
        }
    }
}

/// `KrugSkullSplitAi` state.
pub(crate) struct KrugSkullSplitAi {
    event_status: u8,
    event_reset_timer_ms: u32,
    speech_num: u32,
    grunt_speech_timer_ms: u32,
    move_timer_ms: u32,
    speech_timer_ms: u32,
    already_moved: bool,
    doing_speech: bool,
    grunt_speech: bool,
    shai_guid: ObjectGuid,
    merok_guid: ObjectGuid,
    hunter_killer_guid: ObjectGuid,
}

impl KrugSkullSplitAi {
    pub(super) fn new() -> Self {
        Self {
            event_status: KRUG_EVENT_NOT_STARTED,
            event_reset_timer_ms: 120_000,
            speech_num: 0,
            grunt_speech_timer_ms: 0,
            move_timer_ms: 10_000,
            speech_timer_ms: 0,
            already_moved: true,
            doing_speech: false,
            grunt_speech: false,
            shai_guid: ObjectGuid::EMPTY,
            merok_guid: ObjectGuid::EMPTY,
            hunter_killer_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `MerokAi` state.
pub(crate) struct MerokAi {
    healing_wave_ms: u32,
}

impl MerokAi {
    pub(super) fn new() -> Self {
        Self {
            healing_wave_ms: 12_000,
        }
    }
}

/// `ShaiAi` state.
pub(crate) struct ShaiAi {
    flash_heal_ms: u32,
}

impl ShaiAi {
    pub(super) fn new() -> Self {
        Self {
            flash_heal_ms: 12_000,
        }
    }
}

/// `CapturedFelwoodOozeAi` state.
pub(crate) struct CapturedFelwoodOozeAi {
    initial_timer_ms: u32,
    merge_done: bool,
}

impl CapturedFelwoodOozeAi {
    pub(super) fn new() -> Self {
        Self {
            initial_timer_ms: 1000,
            merge_done: false,
        }
    }
}

/// `PreciousDevourerAi` state.
pub(crate) struct PreciousDevourerAi {
    simone_guid: ObjectGuid,
    split_check_timer_ms: u32,
}

impl PreciousDevourerAi {
    pub(super) fn new() -> Self {
        Self {
            simone_guid: ObjectGuid::EMPTY,
            split_check_timer_ms: 7500,
        }
    }
}

/// `SimoneSeductressAi` state.
pub(crate) struct SimoneSeductressAi {
    hunter_guid: ObjectGuid,
    simone_guid: ObjectGuid,
    precious_guid: ObjectGuid,
    temptress_kiss_timer_ms: u32,
    lighting_bolt_timer_ms: u32,
    threat_check_timer_ms: u32,
    split_check_timer_ms: u32,
    despawn_timer_ms: u32,
}

impl SimoneSeductressAi {
    pub(super) fn new() -> Self {
        Self {
            hunter_guid: ObjectGuid::EMPTY,
            simone_guid: ObjectGuid::EMPTY,
            precious_guid: ObjectGuid::EMPTY,
            temptress_kiss_timer_ms: 0,
            lighting_bolt_timer_ms: 0,
            threat_check_timer_ms: 5000,
            split_check_timer_ms: 7500,
            despawn_timer_ms: 1_200_000,
        }
    }
}

/// `SimoneInconspicuousAi` state (;
/// `pPrecious` raw pointer re-resolved per use, no field).
/// `m_uiFoolsPlightTimer` / `m_playerGUID` are write-only
/// (never ticked/read outside gossip glue); dropped (see unresolved).
pub(crate) struct SimoneInconspicuousAi {
    transform_timer_ms: u32,
    transform_emote_timer_ms: u32,
    transform: bool,
}

impl SimoneInconspicuousAi {
    pub(super) fn new() -> Self {
        Self {
            transform_timer_ms: 10_000,
            transform_emote_timer_ms: 5000,
            transform: false,
        }
    }
}

/// `ArtoriusAi` state.
pub(crate) struct ArtoriusAi {
    transform_timer_ms: u32,
    transform_emote_timer_ms: u32,
    transform: bool,
    hunter_guid: ObjectGuid,
    demonic_doom_timer_ms: u32,
    demonic_frenzy_timer_ms: u32,
    despawn_timer_ms: u32,
}

impl ArtoriusAi {
    pub(super) fn new() -> Self {
        Self {
            transform_timer_ms: 0,
            transform_emote_timer_ms: 0,
            transform: false,
            hunter_guid: ObjectGuid::EMPTY,
            demonic_doom_timer_ms: 0,
            demonic_frenzy_timer_ms: 0,
            despawn_timer_ms: 0,
        }
    }
}

/// `PollyAi` state.
pub(crate) struct PollyAi {
    said: bool,
}

impl PollyAi {
    pub(super) fn new() -> Self {
        Self { said: false }
    }
}

/// `TwiggyFlatheadAi` state.
/// `m_uiEventTimer` / `m_uiChallengerCount` / `m_uiChallengerDeath_Timer`
/// are write-only outside NEEDS arms; `m_bigWillGUID` is areatrigger glue
/// (+); all dropped (see unresolved).
pub(crate) struct TwiggyFlatheadAi {
    event_in_progress: bool,
    step: u32,
    emote_timer_ms: u32,
    player_guid: ObjectGuid,
    challengers: [ObjectGuid; 6],
}

impl TwiggyFlatheadAi {
    pub(super) fn new() -> Self {
        Self {
            event_in_progress: false,
            step: 0,
            emote_timer_ms: 1000,
            player_guid: ObjectGuid::EMPTY,
            challengers: [ObjectGuid::EMPTY; 6],
        }
    }
}

/// `SarilusFoulborneAi` state.
pub(crate) struct SarilusFoulborneAi {
    elementals_timer_ms: u32,
    frostbolt_timer_ms: u32,
}

impl SarilusFoulborneAi {
    pub(super) fn new() -> Self {
        Self {
            elementals_timer_ms: 0,
            frostbolt_timer_ms: 0,
        }
    }
}

/// `PluckyJohnsonAi` state (;
/// `m_normFaction` needs a faction read/write helper; dropped, see
/// unresolved).
pub(crate) struct PluckyJohnsonAi {
    reset_timer_ms: u32,
}

impl PluckyJohnsonAi {
    pub(super) fn new() -> Self {
        Self {
            reset_timer_ms: 120_000,
        }
    }
}

/// `GrenkaBloodscreechAi` state.
pub(crate) struct GrenkaBloodscreechAi {
    has_fled: bool,
    wave: u8,
    timer_ms: u32,
    pub(crate) player_guid: ObjectGuid,
}

impl GrenkaBloodscreechAi {
    pub(super) fn new() -> Self {
        Self {
            has_fled: false,
            wave: 0,
            timer_ms: 5000,
            player_guid: ObjectGuid::EMPTY,
        }
    }
}
/// `TrainingDummyAi` state.
/// `attackers` carries last-seen map-ms timestamps for the
/// 10 s prune (the map clock replaces wall time).
pub(crate) struct TrainingDummyAi {
    combat_timer_ms: u32,
    attackers: Vec<(ObjectGuid, u32)>,
}

impl TrainingDummyAi {
    pub(super) fn new() -> Self {
        Self {
            combat_timer_ms: 15_000,
            attackers: Vec::new(),
        }
    }
}

/// `SummonDebugAi` state.
pub(crate) struct SummonDebugAi {
    summon_count: u32,
    summons: Vec<ObjectGuid>,
}

impl SummonDebugAi {
    pub(super) fn new() -> Self {
        Self {
            summon_count: 0,
            summons: Vec::new(),
        }
    }
}

// customs: TrainingDummy + SummonDebug (world custom NPCs, Option-B).
// - custom_npc_training_dummy -> TrainingDummy, TrainingDummyAi, reset/aggro/attack_start(empty)/damage_taken/spell_hit/update.
// - custom_npc_summon_debugAI -> SummonDebug, SummonDebugAi, reset/just_died/update.

// ---- `impl Map` creature-script bodies ----

impl Map {
    fn enraged_foulweald_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EnragedFoulwealdAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::EnragedFoulweald(s)) => Some(s),
            _ => None,
        })
    }

    /// `enraged_foulweald_reset`.
    pub(super) fn enraged_foulweald_reset(&mut self, guid: ObjectGuid) {
        // `AddAura(SPELL_CORRUPTED_STRENGTH)` : self-aura upkeep.
        self.apply_aura_by_id(guid, FOULWEALD_SPELL_CORRUPTED_STRENGTH, guid);
        if let Some(s) = self.enraged_foulweald_state_mut(guid) {
            s.timer_ms = 0;
        }
    }

    /// `enraged_foulweald_just_died`.
    pub(super) fn enraged_foulweald_just_died(&mut self, guid: ObjectGuid) {
        // `GetGameObject(moundGuid)` cross-AI link + `DespawnOrUnsummon(60000)`
        // timed arm: narrowed, owner GO glue (S12): `m_moundGUID` stays
        // EMPTY on `Map` (write-only `SetMoundGuid`), so the S6 typed GO
        // lookup has no operand.
        self.despawn_creature_now(guid, 0);
    }

    /// `enraged_foulweald_movement_inform`.
    pub(super) fn enraged_foulweald_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `POINT_MOTION_TYPE`; the dispatcher passes only the
        // point id.
        if point_id != 2 {
            return;
        }
        self.enraged_foulweald_hit_banner(guid);
    }

    /// `enraged_foulweald_hit_banner`.
    fn enraged_foulweald_hit_banner(&mut self, guid: ObjectGuid) -> bool {
        let banner = self.nearest_gameobject_with_entry(guid, FOULWEALD_GO_KARANG_BANNER, 1.5);
        let Some(banner) = banner else {
            return false;
        };
        // NEEDS-MAP-HELPER: position-target `CastSpell(x, y, z,
        // SPELL_DESTROY_KARANG_S_BANNER_1, false)`.
        self.do_script_text(FOULWEALD_SAY_ATTACK_BANNER, guid, None, -1);
        if let Some(s) = self.enraged_foulweald_state_mut(guid) {
            s.timer_ms = 10_000;
        }
        let _ = banner;
        true
    }

    /// `enraged_foulweald_attack_start`.
    /// Its presence replaces the drive chase sync: channeled casts block
    /// the `enraged_foulweald_attack_start`.
    pub(super) fn enraged_foulweald_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        // Gates on `GetCurrentSpell(CURRENT_CHANNELED_SPELL)`; the port
        // uses the active-cast check.
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        self.attack_start(guid, victim);
    }

    /// `enraged_foulweald_update`.
    pub(super) fn enraged_foulweald_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // OOC banner work runs before the drive.
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        let has_victim = self.get_hostile_target(guid).is_some();
        if !has_victim {
            let due = {
                let Some(s) = self.enraged_foulweald_state_mut(guid) else {
                    return;
                };
                if s.timer_ms < diff_ms {
                    true
                } else {
                    s.timer_ms -= diff_ms;
                    false
                }
            };
            if due && !self.enraged_foulweald_hit_banner(guid) {
                let banner =
                    self.nearest_gameobject_with_entry(guid, FOULWEALD_GO_KARANG_BANNER, 30.0);
                if let Some(banner) = banner {
                    // `GetContactPoint(banner, CONTACT_DISTANCE)`.
                    let dest = self
                        .contact_point(guid, banner, CONTACT_DISTANCE)
                        .unwrap_or_default();
                    self.creature_move_point(guid, 2, dest, 0, 0.0, 0.0);
                    if let Some(s) = self.enraged_foulweald_state_mut(guid) {
                        s.timer_ms = 10_000;
                    }
                }
            }
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = victim;
    }

    /// `enraged_foulweald_spell_hit` (`ashenvale.cpp:611-622`):
    /// `SPELL_DESTROY_KARANG_S_BANNER_2` ends the nearest mound-GO
    /// event within 3yd (`EventEnded`: delete the banner + reset).
    /// The cross-AI `SetMoundGuid` link is GO-glue write-only; the
    /// lookup below is the same nearest-mound scan.
    pub(super) fn enraged_foulweald_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != FOULWEALD_SPELL_DESTROY_BANNER_2 {
            return;
        }
        let Some(mound) = self.nearest_gameobject_with_entry(guid, FOULWEALD_GO_MOUND, 3.0) else {
            return;
        };
        let Some(mut state) = self.go_ai.remove(&mound) else {
            return;
        };
        if let GoAiState::FoulwealdTotemMound(s) = &mut state {
            self.go_ai_foulweald_totem_mound_event_end(mound, s);
        }
        if self.gameobjects.contains_key(&mound) {
            self.go_ai.insert(mound, state);
        }
    }

    /// `mist_move_in_line_of_sight` (`teldrassil.cpp:55-67`): with no
    /// victim and the follow still open, reaching Arynia (entry 3519)
    /// within 10yd credits the quest and completes the follow. The
    /// drive fires this per nearby player (see `script_combat_drive`;
    /// the original fires per unit), so the arm scans for Arynia
    /// itself instead of trusting `who`.
    pub(super) fn mist_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let _ = who;
        if self.current_victim(guid).is_some() {
            return;
        }
        if self.escort_has_state(guid, crate::escort::STATE_FOLLOW_COMPLETE) {
            return;
        }
        let Some(arynia) = self.nearest_creature_with_entry(guid, MIST_NPC_ARYNIA, 10.0) else {
            return;
        };
        self.do_script_text(MIST_SAY_AT_HOME, guid, Some(arynia), -1);
        self.mist_do_complete(guid);
    }

    /// `mist_do_complete` (`teldrassil.cpp:69-81`): emote, group
    /// credit for quest 938 at the leader, then `SetFollowComplete`
    /// with no end event (the tick despawns the completed follower).
    fn mist_do_complete(&mut self, guid: ObjectGuid) {
        self.do_script_text(MIST_EMOTE_AT_HOME, guid, None, -1);
        if let Some(leader) = self.follower_leader(guid)
            && let Some(pos) = self.unit_position(guid)
        {
            self.group_event_happens(leader, MIST_QUEST, pos);
        }
        self.follower_set_complete(guid, false);
    }

    /// `mist_just_respawned` (`teldrassil.cpp:49-53`): immune-to-NPC
    /// flag plus the `FollowerAI::JustRespawned` base (faction restore
    /// + state clear; the escorts entry is already gone with death).
    pub(super) fn mist_just_respawned(&mut self, guid: ObjectGuid) {
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            MIST_UNIT_FLAG_IMMUNE_TO_NPC,
        );
        self.restore_faction(guid);
    }

    // ---- `npc_kerlonian` (`darkshore.cpp:61-195`) ----
    // `FACTION_ESCORT_A_NEUTRAL_PASSIVE` (`ScriptMgr.h:94`).
    // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
    // `UNIT_STAND_STATE_SLEEP` (`UnitDefines.h:105`); stand
    // (`UNIT_STAND_STATE_STAND` = 0) is the shared
    // `STAND_STATE_STAND`.
    // `EnableMoveInLosEvent` (Reset/ClearSleeping) is a unit-state
    // flip with no motion API; the proximity scan is statically
    // armed (D19), so both call sites are no-ops here.
    // The TODO scripted ambush ("attackers entries unknown",
    // `darkshore.cpp:60`) has no spawn code in the oracle — nothing
    // to convert; melee while in combat rides the combat drive.
    fn kerlonian_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KerlonianAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Kerlonian(s)) => Some(s),
            _ => None,
        })
    }

    /// `kerlonian_reset` (`darkshore.cpp:67-71`).
    pub(super) fn kerlonian_reset(&mut self, guid: ObjectGuid) {
        let timer = self.rng.urand(10_000, 45_000);
        if let Some(s) = self.kerlonian_state_mut(guid) {
            s.fall_asleep_timer_ms = timer;
        }
    }

    /// `kerlonian_just_respawned` (`darkshore.cpp:73-77`).
    pub(super) fn kerlonian_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        self.restore_faction(guid);
    }

    /// `kerlonian_move_in_line_of_sight` (`darkshore.cpp:79-98`):
    /// reaching Liladris (11219) within 25yd (`INTERACTION_DISTANCE`
    /// x 5) credits quest 5321 at the leader and completes the follow.
    pub(super) fn kerlonian_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        const NPC_LILADRIS: u32 = 11_219;
        const QUEST_SLEEPER_AWAKENED: u32 = 5_321;
        const SAY_KER_END: i32 = 6_643;
        if self.current_victim(guid).is_some() {
            return;
        }
        if self.escort_has_state(guid, crate::escort::STATE_FOLLOW_COMPLETE) {
            return;
        }
        let is_liladris = self
            .creature(who)
            .is_some_and(|c| c.info.entry == NPC_LILADRIS);
        if !is_liladris {
            return;
        }
        let in_range = self
            .unit_position(guid)
            .zip(self.unit_position(who))
            .is_some_and(|(a, b)| {
                let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
                (dx * dx + dy * dy + dz * dz).sqrt() <= 25.0
            });
        if !in_range {
            return;
        }
        if let Some(leader) = self.follower_leader(guid) {
            if self
                .players
                .get(&leader)
                .is_some_and(|e| e.player.quest_status(QUEST_SLEEPER_AWAKENED) == 3)
                && let Some(pos) = self.unit_position(guid)
            {
                self.group_event_happens(leader, QUEST_SLEEPER_AWAKENED, pos);
            }
            // No-target broadcast (`DoScriptText(SAY_KER_END,
            // m_creature)`, `darkshore.cpp:92`).
            self.do_script_text(SAY_KER_END, guid, None, -1);
        }
        self.follower_set_complete(guid, false);
    }

    /// `kerlonian_spell_hit` (`darkshore.cpp:100-104`): Awaken
    /// (17536) while following clears the sleep.
    pub(super) fn kerlonian_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        const SPELL_AWAKEN: u32 = 17_536;
        if spell_id != SPELL_AWAKEN {
            return;
        }
        let following = self.escort_has_state(guid, crate::escort::STATE_FOLLOW_INPROGRESS);
        let paused = self.escort_has_state(guid, crate::escort::STATE_FOLLOW_PAUSED);
        if following || paused {
            self.kerlonian_clear_sleeping(guid);
        }
    }

    /// `SetSleeping` (`darkshore.cpp:106-142`).
    fn kerlonian_set_sleeping(&mut self, guid: ObjectGuid) {
        const EMOTES: [i32; 3] = [6_811, 6_542, 6_541];
        const SAYS: [i32; 4] = [6_813, 6_543, 6_544, 6_545];
        const STAND_STATE_SLEEP: u8 = 3;
        const SPELL_SLEEP_VISUAL: u32 = 25_148;
        const FACTION_SLEEPING: u32 = 35;
        self.follower_set_paused(guid, true);
        let emote = EMOTES[self.rng.urand(0, 2) as usize];
        self.do_script_text(emote, guid, None, -1);
        let say = SAYS[self.rng.urand(0, 3) as usize];
        self.do_script_text(say, guid, None, -1);
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_SLEEP);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            FACTION_SLEEPING,
        );
        self.do_cast_spell_if_can(guid, SPELL_SLEEP_VISUAL, CastTarget::SelfCast);
    }

    /// `ClearSleeping` (`darkshore.cpp:144-152`).
    fn kerlonian_clear_sleeping(&mut self, guid: ObjectGuid) {
        const SPELL_SLEEP_VISUAL: u32 = 25_148;
        const FACTION_ESCORT_A_NEUTRAL_PASSIVE: u32 = 10;
        const EMOTE_KER_AWAKEN: i32 = 6_612;
        self.remove_auras_due_to_spell(guid, SPELL_SLEEP_VISUAL);
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            FACTION_ESCORT_A_NEUTRAL_PASSIVE,
        );
        self.do_script_text(EMOTE_KER_AWAKEN, guid, None, -1);
        self.follower_set_paused(guid, false);
    }

    /// `kerlonian UpdateFollowerAI` (`darkshore.cpp:154-176`): the
    /// no-victim sleep timer; combat melee rides the drive.
    pub(super) fn kerlonian_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.current_victim(guid).is_some() {
            return;
        }
        if !self.escort_has_state(guid, crate::escort::STATE_FOLLOW_INPROGRESS) {
            return;
        }
        if self.escort_has_state(guid, crate::escort::STATE_FOLLOW_PAUSED) {
            return;
        }
        let due = {
            let Some(s) = self.kerlonian_state_mut(guid) else {
                return;
            };
            if s.fall_asleep_timer_ms <= diff_ms {
                true
            } else {
                s.fall_asleep_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.kerlonian_set_sleeping(guid);
            let next = self.rng.urand(25_000, 90_000);
            if let Some(s) = self.kerlonian_state_mut(guid) {
                s.fall_asleep_timer_ms = next;
            }
        }
    }

    // ---- `npc_threshwackonator` (`darkshore.cpp:344-400`) ----
    // `Reset` is only `EnableMoveInLosEvent` (statically armed,
    // D19), so there is no reset arm. `GossipHello/Select` live in
    // `script_hooks.rs`; the start-follow lands there.
    /// `threshwackonator_move_in_line_of_sight`
    /// (`darkshore.cpp:350-362`): reaching Gelkak (6667) within
    /// 10yd says the line on Gelkak and ends the follow by turning
    /// hostile (14) and attacking the leader.
    pub(super) fn threshwackonator_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        const NPC_GELKAK: u32 = 6_667;
        const SAY_AT_CLOSE: i32 = 2_704;
        const FACTION_HOSTILE: u32 = 14;
        if self.current_victim(guid).is_some() {
            return;
        }
        if self.escort_has_state(guid, crate::escort::STATE_FOLLOW_COMPLETE) {
            return;
        }
        let is_gelkak = self
            .creature(who)
            .is_some_and(|c| c.info.entry == NPC_GELKAK);
        if !is_gelkak {
            return;
        }
        let in_range = self
            .unit_position(guid)
            .zip(self.unit_position(who))
            .is_some_and(|(a, b)| {
                let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
                (dx * dx + dy * dy + dz * dz).sqrt() <= 10.0
            });
        if !in_range {
            return;
        }
        self.do_script_text(SAY_AT_CLOSE, who, None, -1);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            FACTION_HOSTILE,
        );
        if let Some(leader) = self.follower_leader(guid) {
            self.attack_start(guid, leader);
        }
        self.follower_set_complete(guid, false);
    }

    // ---- `npc_rabid_thistle_bear` (`darkshore.cpp:763-843`) ----
    // The trap-capture dummy (`EffectDummyCreature`, `:823-843`)
    // lands in `dummy_scripts.rs`; the follow timer lives here.
    // `UpdateSpellsList` (`:802-804`) is a no-op: the template
    // carries no spell list in this tree, so there is nothing to
    // refresh; melee while in combat rides the combat drive.
    fn rabid_thistle_bear_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut RabidThistleBearAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::RabidThistleBear(s)) => Some(s),
            _ => None,
        })
    }

    /// `rabid_thistle_bear_reset` (empty `Reset`, `:783`, plus the
    /// ctor/JustRespawned inactive-timer arm, `:778/:814-818`).
    pub(super) fn rabid_thistle_bear_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.rabid_thistle_bear_state_mut(guid) {
            s.captured_timer_ms = None;
        }
    }

    /// `rabid_thistle_bear_just_respawned` (`darkshore.cpp:814-818`).
    pub(super) fn rabid_thistle_bear_just_respawned(&mut self, guid: ObjectGuid) {
        self.restore_faction(guid);
        if let Some(s) = self.rabid_thistle_bear_state_mut(guid) {
            s.captured_timer_ms = None;
        }
    }

    /// Start the captured follow (`darkshore.cpp:808-812`):
    /// 300 s capture timer plus `StartFollow` with no faction or
    /// quest (template faction kept, null quest).
    pub(crate) fn rabid_thistle_bear_start_following(
        &mut self,
        guid: ObjectGuid,
        player: ObjectGuid,
    ) {
        if let Some(s) = self.rabid_thistle_bear_state_mut(guid) {
            s.captured_timer_ms = Some(300_000);
        }
        self.follower_start(guid, player, 0, 0, crate::pets::PET_FOLLOW_DIST);
    }

    /// `rabid_thistle_bear UpdateFollowerAI` (`darkshore.cpp:785-806`):
    /// the capture timer despawns the bear; combat rides the drive.
    /// The framework despawns a completed follow on its next tick,
    /// so expiry marks complete and lets the tick do the removal
    /// (no quest credit or fail, same observable as
    /// `DisappearAndDie` here).
    pub(super) fn rabid_thistle_bear_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let fire = {
            let Some(s) = self.rabid_thistle_bear_state_mut(guid) else {
                return;
            };
            match s.captured_timer_ms {
                None => return,
                Some(left) if left <= diff_ms => {
                    s.captured_timer_ms = None;
                    true
                }
                Some(left) => {
                    s.captured_timer_ms = Some(left - diff_ms);
                    false
                }
            }
        };
        if fire {
            self.follower_set_complete(guid, false);
        }
    }

    // ---- `npc_tooga` (`tanaris.cpp:32-186`) ----
    // `EnableMoveInLosEvent` (`Reset`) is statically armed (D19).
    // Combat melee rides the drive; `MovementInform` for the
    // water point lands via the script-inform dispatcher (the
    // follower base inform runs first and ignores it).
    fn tooga_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ToogaAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Tooga(s)) => Some(s),
            _ => None,
        })
    }

    /// `tooga_reset` (`tanaris.cpp:66-74`).
    pub(super) fn tooga_reset(&mut self, guid: ObjectGuid) {
        let speech = self.rng.urand(30_000, 60_000);
        if let Some(s) = self.tooga_state_mut(guid) {
            s.check_speech_timer_ms = speech;
            s.post_event_timer_ms = 1_000;
            s.post_event_phase = 0;
            s.torta_guid = ObjectGuid::EMPTY;
        }
    }

    /// `tooga_move_in_line_of_sight` (`tanaris.cpp:76-94`): reaching
    /// Torta (6015) within 5yd (`INTERACTION_DISTANCE`) credits quest
    /// 1560 at the leader and starts the end event.
    pub(super) fn tooga_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        const NPC_TORTA: u32 = 6_015;
        const QUEST_TOOGA: u32 = 1_560;
        if self.current_victim(guid).is_some() {
            return;
        }
        let done = self.escort_has_state(guid, crate::escort::STATE_FOLLOW_COMPLETE);
        let post = self.escort_has_state(guid, crate::escort::STATE_FOLLOW_POSTEVENT);
        if done || post {
            return;
        }
        let is_torta = self
            .creature(who)
            .is_some_and(|c| c.info.entry == NPC_TORTA);
        if !is_torta {
            return;
        }
        let in_range = self
            .unit_position(guid)
            .zip(self.unit_position(who))
            .is_some_and(|(a, b)| {
                let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
                (dx * dx + dy * dy + dz * dz).sqrt() <= 5.0
            });
        if !in_range {
            return;
        }
        if let Some(leader) = self.follower_leader(guid) {
            if self
                .players
                .get(&leader)
                .is_some_and(|e| e.player.quest_status(QUEST_TOOGA) == 3)
                && let Some(pos) = self.unit_position(guid)
            {
                self.group_event_happens(leader, QUEST_TOOGA, pos);
            }
            let _ = leader;
        }
        if let Some(s) = self.tooga_state_mut(guid) {
            s.torta_guid = who;
        }
        self.follower_set_complete(guid, true);
    }

    /// `tooga MovementInform` (`tanaris.cpp:96-105`): arriving at
    /// the water point ends the escort with no end event.
    pub(super) fn tooga_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        const POINT_ID_TO_WATER: u32 = 1;
        if point_id == POINT_ID_TO_WATER {
            self.follower_set_complete(guid, false);
        }
    }

    /// `tooga UpdateFollowerAI` (`tanaris.cpp:107-172`): the
    /// no-victim post-event machine and random speech.
    pub(super) fn tooga_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        const SAY_TOOG_POST_1: i32 = 2_137;
        const SAY_TORT_POST_2: i32 = 2_138;
        const SAY_TOOG_POST_3: i32 = 2_139;
        const SAY_TORT_POST_4: i32 = 2_140;
        const SAY_TOOG_POST_5: i32 = 2_141;
        const SAY_TORT_POST_6: i32 = 2_145;
        const POINT_ID_TO_WATER: u32 = 1;
        if self.current_victim(guid).is_some() {
            return;
        }
        if self.escort_has_state(guid, crate::escort::STATE_FOLLOW_POSTEVENT) {
            let fire = {
                let Some(s) = self.tooga_state_mut(guid) else {
                    return;
                };
                if s.post_event_timer_ms <= diff_ms {
                    true
                } else {
                    s.post_event_timer_ms -= diff_ms;
                    false
                }
            };
            if !fire {
                return;
            }
            // 5 s between phases (`tanaris.cpp:114-116`); the phase
            // counter advances every firing, including phase 0.
            if let Some(s) = self.tooga_state_mut(guid) {
                s.post_event_timer_ms = 5_000;
            }
            let torta = self
                .tooga_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.torta_guid);
            if torta == ObjectGuid::EMPTY || !self.unit_is_alive(torta) {
                self.follower_set_complete(guid, false);
                return;
            }
            let phase = self.tooga_state_mut(guid).map_or(0, |s| {
                let p = s.post_event_phase;
                s.post_event_phase += 1;
                p
            });
            match phase {
                1 => self.do_script_text(SAY_TOOG_POST_1, guid, None, -1),
                2 => self.do_script_text(SAY_TORT_POST_2, torta, None, -1),
                3 => self.do_script_text(SAY_TOOG_POST_3, guid, None, -1),
                4 => self.do_script_text(SAY_TORT_POST_4, torta, None, -1),
                5 => self.do_script_text(SAY_TOOG_POST_5, guid, None, -1),
                6 => {
                    self.do_script_text(SAY_TORT_POST_6, torta, None, -1);
                    // Water literal kept-digit-exact (`tanaris.cpp:54`):
                    // -7032.664551 rounds to a different f32 than the
                    // lint-suggested truncation, so the digits stay.
                    #[allow(clippy::excessive_precision)]
                    let water = Position::new(-7_032.664_551, -4_906.199_219, -1.606_446, 0.0);
                    self.creature_move_point(guid, POINT_ID_TO_WATER, water, 0, 0.0, 0.0);
                }
                _ => {}
            }
            return;
        }
        if !self.escort_has_state(guid, crate::escort::STATE_FOLLOW_INPROGRESS) {
            return;
        }
        let fire = {
            let Some(s) = self.tooga_state_mut(guid) else {
                return;
            };
            if s.check_speech_timer_ms <= diff_ms {
                true
            } else {
                s.check_speech_timer_ms -= diff_ms;
                false
            }
        };
        if fire {
            let next = self.rng.urand(30_000, 60_000);
            if let Some(s) = self.tooga_state_mut(guid) {
                s.check_speech_timer_ms = next;
            }
            if let Some(leader) = self.follower_leader(guid) {
                // Random say 2221-2228 (`tanaris.cpp:38-39`,
                // `:157-161`).
                const RANDOMS: [i32; 8] = [2_221, 2_222, 2_223, 2_224, 2_225, 2_226, 2_227, 2_228];
                let text = RANDOMS[self.rng.urand(0, 7) as usize];
                self.do_script_text(text, guid, Some(leader), -1);
            }
        }
    }

    // ---- `npc_ringo` (`ungoro_crater.cpp:119-321`) ----
    // `EnableMoveInLosEvent` (`Reset`) is statically armed (D19).
    // Combat melee rides the drive.
    fn ringo_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RingoAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Ringo(s)) => Some(s),
            _ => None,
        })
    }

    /// `ringo_reset` (`ungoro_crater.cpp:160-167`).
    pub(super) fn ringo_reset(&mut self, guid: ObjectGuid) {
        let faint = self.rng.urand(30_000, 60_000);
        if let Some(s) = self.ringo_state_mut(guid) {
            s.faint_timer_ms = faint;
            s.end_event_progress = 0;
            s.end_event_timer_ms = 1_000;
            s.spraggle_guid = ObjectGuid::EMPTY;
        }
    }

    /// `ringo_just_respawned` (`ungoro_crater.cpp:169-173`).
    pub(super) fn ringo_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        self.restore_faction(guid);
    }

    /// `ringo_move_in_line_of_sight` (`ungoro_crater.cpp:175-193`):
    /// reaching Spraggle (9997) within 5yd (`INTERACTION_DISTANCE`)
    /// credits quest 4491 at the leader and starts the end event.
    pub(super) fn ringo_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        const NPC_SPRAGGLE: u32 = 9_997;
        const QUEST_A_LITTLE_HELP: u32 = 4_491;
        if self.current_victim(guid).is_some() {
            return;
        }
        if self.escort_has_state(guid, crate::escort::STATE_FOLLOW_COMPLETE) {
            return;
        }
        let is_spraggle = self
            .creature(who)
            .is_some_and(|c| c.info.entry == NPC_SPRAGGLE);
        if !is_spraggle {
            return;
        }
        let in_range = self
            .unit_position(guid)
            .zip(self.unit_position(who))
            .is_some_and(|(a, b)| {
                let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
                (dx * dx + dy * dy + dz * dz).sqrt() <= 5.0
            });
        if !in_range {
            return;
        }
        if let Some(leader) = self.follower_leader(guid) {
            if self
                .players
                .get(&leader)
                .is_some_and(|e| e.player.quest_status(QUEST_A_LITTLE_HELP) == 3)
                && let Some(pos) = self.unit_position(guid)
            {
                self.group_event_happens(leader, QUEST_A_LITTLE_HELP, pos);
            }
        }
        if let Some(s) = self.ringo_state_mut(guid) {
            s.spraggle_guid = who;
        }
        self.follower_set_complete(guid, true);
    }

    /// `ringo_spell_hit` (`ungoro_crater.cpp:195-199`): Revive
    /// Ringo (15591) while following wakes him.
    pub(super) fn ringo_spell_hit(&mut self, guid: ObjectGuid, _caster: ObjectGuid, spell_id: u32) {
        const SPELL_REVIVE_RINGO: u32 = 15_591;
        if spell_id != SPELL_REVIVE_RINGO {
            return;
        }
        let following = self.escort_has_state(guid, crate::escort::STATE_FOLLOW_INPROGRESS);
        let paused = self.escort_has_state(guid, crate::escort::STATE_FOLLOW_PAUSED);
        if following || paused {
            self.ringo_clear_faint(guid);
        }
    }

    /// `SetFaint` (`ungoro_crater.cpp:201-212`): outside the end
    /// event the follow pauses first; the sleep pose always applies.
    fn ringo_set_faint(&mut self, guid: ObjectGuid) {
        const FAINTS: [i32; 4] = [5_396, 5_397, 5_394, 5_395];
        const STAND_STATE_SLEEP: u8 = 3;
        if !self.escort_has_state(guid, crate::escort::STATE_FOLLOW_POSTEVENT) {
            self.follower_set_paused(guid, true);
            let text = FAINTS[self.rng.urand(0, 3) as usize];
            self.do_script_text(text, guid, None, -1);
        }
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_SLEEP);
    }

    /// `ClearFaint` (`ungoro_crater.cpp:214-225`): stand up; inside
    /// the end event that is all (no unpause, no wake line).
    fn ringo_clear_faint(&mut self, guid: ObjectGuid) {
        const WAKES: [i32; 4] = [5_400, 5_399, 5_398, 5_401];
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        if self.escort_has_state(guid, crate::escort::STATE_FOLLOW_POSTEVENT) {
            return;
        }
        let text = WAKES[self.rng.urand(0, 3) as usize];
        self.do_script_text(text, guid, None, -1);
        self.follower_set_paused(guid, false);
    }

    /// `ringo UpdateFollowerAI` (`ungoro_crater.cpp:227-305`): the
    /// no-victim end-event machine and faint timer.
    pub(super) fn ringo_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        const SAY_RIN_END_1: i32 = 5_402;
        const SAY_SPR_END_2: i32 = 5_405;
        const SAY_RIN_END_3: i32 = 5_403;
        const EMOTE_RIN_END_4: i32 = 5_393;
        const SAY_RIN_END_6: i32 = 5_404;
        const SAY_SPR_END_7: i32 = 5_406;
        if self.current_victim(guid).is_some() {
            return;
        }
        if self.escort_has_state(guid, crate::escort::STATE_FOLLOW_POSTEVENT) {
            let fire = {
                let Some(s) = self.ringo_state_mut(guid) else {
                    return;
                };
                if s.end_event_timer_ms <= diff_ms {
                    true
                } else {
                    s.end_event_timer_ms -= diff_ms;
                    false
                }
            };
            if !fire {
                return;
            }
            let spraggle = self
                .ringo_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.spraggle_guid);
            if spraggle == ObjectGuid::EMPTY || !self.unit_is_alive(spraggle) {
                self.follower_set_complete(guid, false);
                return;
            }
            let progress = self.ringo_state_mut(guid).map_or(0, |s| {
                let p = s.end_event_progress;
                s.end_event_progress += 1;
                p
            });
            match progress {
                1 => {
                    self.do_script_text(SAY_RIN_END_1, guid, None, -1);
                    self.ringo_set_end_timer(guid, 3_000);
                }
                2 => {
                    self.do_script_text(SAY_SPR_END_2, spraggle, None, -1);
                    self.ringo_set_end_timer(guid, 5_000);
                }
                3 => {
                    self.do_script_text(SAY_RIN_END_3, guid, None, -1);
                    self.ringo_set_end_timer(guid, 1_000);
                }
                4 => {
                    self.do_script_text(EMOTE_RIN_END_4, guid, None, -1);
                    self.ringo_set_faint(guid);
                    self.ringo_set_end_timer(guid, 9_000);
                }
                5 => {
                    self.ringo_clear_faint(guid);
                    self.ringo_set_end_timer(guid, 1_000);
                }
                6 => {
                    self.do_script_text(SAY_RIN_END_6, guid, None, -1);
                    self.ringo_set_end_timer(guid, 3_000);
                }
                7 => {
                    self.do_script_text(SAY_SPR_END_7, spraggle, None, -1);
                    self.ringo_set_end_timer(guid, 10_000);
                }
                8 => {
                    self.ringo_set_end_timer(guid, 5_000);
                }
                9 => {
                    self.follower_set_complete(guid, false);
                }
                _ => {}
            }
            return;
        }
        if !self.escort_has_state(guid, crate::escort::STATE_FOLLOW_INPROGRESS) {
            return;
        }
        if self.escort_has_state(guid, crate::escort::STATE_FOLLOW_PAUSED) {
            return;
        }
        let fire = {
            let Some(s) = self.ringo_state_mut(guid) else {
                return;
            };
            if s.faint_timer_ms <= diff_ms {
                true
            } else {
                s.faint_timer_ms -= diff_ms;
                false
            }
        };
        if fire {
            self.ringo_set_faint(guid);
            let next = self.rng.urand(60_000, 120_000);
            if let Some(s) = self.ringo_state_mut(guid) {
                s.faint_timer_ms = next;
            }
        }
    }

    /// End-event phase timer write (each `case` rearms its own
    /// delay, `ungoro_crater.cpp:241-278`).
    fn ringo_set_end_timer(&mut self, guid: ObjectGuid, next_ms: u32) {
        if let Some(s) = self.ringo_state_mut(guid) {
            s.end_event_timer_ms = next_ms;
        }
    }

    fn maws_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MawsAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Maws(s)) => Some(s),
            _ => None,
        })
    }

    /// `maws_reset`.
    pub(super) fn maws_reset(&mut self, guid: ObjectGuid) {
        let rampage = self.rng.urand(20_000, 120_000);
        let frenzy = 25_000;
        if let Some(s) = self.maws_state_mut(guid) {
            s.phase_two = false;
            s.in_combat = false;
            s.leave_combat_timer_ms = 30_000;
            s.rampage_timer_ms = rampage;
            s.rampage_timer_max_ms = 120_000;
            s.frenzy_timer_ms = frenzy;
            s.frenzy_timer_max_ms = 25_000;
            s.dark_water_timer_ms = 15_000;
        }
        // Reset tail: aura/threat/combat-stop/loot arms stay (their
        // seams), faction-gated walk mode below; the waypoint move below
        // is already implemented.
        let faction = self.object_get_field(guid, offsets::UNIT_FIELD_FACTIONTEMPLATE);
        self.set_walk(guid, faction == MAWS_FACTION_MONSTER);
        let waypoint = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Maws(s)) => Some(s.last_waypoint),
                _ => None,
            })
            .unwrap_or(2);
        let (x, y, z) = MAWS_RONDE
            .get(waypoint as usize)
            .copied()
            .unwrap_or(MAWS_RONDE[2]);
        self.creature_move_point(guid, waypoint, Position::new(x, y, z, 0.0), 0, 0.0, 0.0);
    }

    /// `maws_movement_inform`.
    pub(super) fn maws_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        let in_combat = self
            .ai
            .get(&guid)
            .is_some_and(|ai| matches!(&ai.script, Some(CreatureScriptAi::Maws(s)) if s.in_combat));
        if !in_combat {
            if point_id < 14 {
                let next = point_id + 1;
                if let Some(&(x, y, z)) = MAWS_RONDE.get(next as usize) {
                    self.creature_move_point(guid, next, Position::new(x, y, z, 0.0), 0, 0.0, 0.0);
                }
            } else if point_id == 14 {
                // NEEDS-MAP-HELPER: `GetFactionTemplateId == FACTION_MONSTER`
                // gate + `SetFactionTemporary(FACTION_MONSTER, ...)`.
                if let Some(&(x, y, z)) = MAWS_RONDE.get(1) {
                    self.creature_move_point(guid, 1, Position::new(x, y, z, 0.0), 0, 0.0, 0.0);
                }
            }
        }
        if point_id > 0 && point_id < 15 {
            if let Some(s) = self.maws_state_mut(guid) {
                s.last_waypoint = point_id;
            }
        }
    }

    /// `maws_on_remove_from_world`.
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn maws_on_remove_from_world(&mut self, guid: ObjectGuid) {
        self.maws_despawn_bay_of_storms(guid);
    }

    /// `maws_despawn_bay_of_storms`.
    fn maws_despawn_bay_of_storms(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `FindNearestGameObject(GO_BAY_OF_STORMS,
        // MAX_VISIBILITY_DISTANCE)` + `DeleteLater` ; nearest
        // lookup exists but delayed deletion does not.
        if let Some(go) = self.nearest_gameobject_with_entry(
            guid,
            MAWS_GO_BAY_OF_STORMS,
            self.config.visibility_distance,
        ) {
            let _ = go;
        }
    }

    /// `maws_damage_taken`.
    pub(super) fn maws_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        if let Some(s) = self.maws_state_mut(guid) {
            s.leave_combat_timer_ms = 30_000;
        }
    }

    /// `maws_just_died`.
    pub(super) fn maws_just_died(&mut self, guid: ObjectGuid) {
        self.maws_despawn_bay_of_storms(guid);
        // NEEDS-MAP-HELPER: broadcast-text-to-world
        // (EMOTE_THE_BEAST_RETURNS).
    }

    /// `maws_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn maws_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let in_combat = self
            .ai
            .get(&guid)
            .is_some_and(|ai| matches!(&ai.script, Some(CreatureScriptAi::Maws(s)) if s.in_combat));
        if in_combat {
            // Combat arm : leave-combat expiry resets.
            let expired = {
                let hoist1 = self.get_hostile_target(guid).is_none();
                let Some(s) = self.maws_state_mut(guid) else {
                    return;
                };
                let no_target = hoist1;
                if no_target || s.leave_combat_timer_ms < diff_ms {
                    s.in_combat = false;
                    true
                } else {
                    false
                }
            };
            if expired {
                self.maws_reset(guid);
                return;
            }
            let victim = self.get_hostile_target(guid);
            let Some(victim) = victim else {
                return;
            };
            // Phase-two gate at 20%.
            if !self.ai.get(&guid).is_some_and(
                |ai| matches!(&ai.script, Some(CreatureScriptAi::Maws(s)) if s.phase_two),
            ) && self.creature_health_percent(guid) < 20.0
            {
                let (ramp_max, fren_max) = (12_000, 15_000);
                if let Some(s) = self.maws_state_mut(guid) {
                    s.phase_two = true;
                    s.rampage_timer_max_ms = ramp_max;
                    s.frenzy_timer_max_ms = fren_max;
                    if ramp_max < s.rampage_timer_ms {
                        s.rampage_timer_ms = ramp_max;
                    }
                    if fren_max < s.frenzy_timer_ms {
                        s.frenzy_timer_ms = fren_max;
                    }
                }
            }
            let rampage_due = {
                let Some(s) = self.maws_state_mut(guid) else {
                    return;
                };
                if s.rampage_timer_ms < diff_ms {
                    true
                } else {
                    s.rampage_timer_ms -= diff_ms;
                    false
                }
            };
            if rampage_due {
                // Rearms unconditionally.
                let cast =
                    self.do_cast_spell_if_can(guid, MAWS_SPELL_RAMPAGE, CastTarget::Unit(victim));
                let _ = cast;
                let next = self.rng.urand(20_000, 120_000);
                if let Some(s) = self.maws_state_mut(guid) {
                    let phase_two = s.phase_two;
                    s.rampage_timer_ms = if phase_two {
                        s.rampage_timer_max_ms
                    } else {
                        next
                    };
                    if !phase_two {
                        s.rampage_timer_max_ms = next;
                    }
                }
            }
            let frenzy_due = {
                let Some(s) = self.maws_state_mut(guid) else {
                    return;
                };
                if s.frenzy_timer_ms < diff_ms {
                    true
                } else {
                    s.frenzy_timer_ms -= diff_ms;
                    false
                }
            };
            if frenzy_due {
                // Rearms unconditionally.
                let cast = self.do_cast_spell_if_can(guid, MAWS_SPELL_FRENZY, CastTarget::SelfCast);
                let _ = cast;
                if let Some(s) = self.maws_state_mut(guid) {
                    s.frenzy_timer_ms = s.frenzy_timer_max_ms;
                }
            }
            let phase_two = self.ai.get(&guid).is_some_and(
                |ai| matches!(&ai.script, Some(CreatureScriptAi::Maws(s)) if s.phase_two),
            );
            if phase_two {
                let dark_due = {
                    let Some(s) = self.maws_state_mut(guid) else {
                        return;
                    };
                    if s.dark_water_timer_ms < diff_ms {
                        true
                    } else {
                        s.dark_water_timer_ms -= diff_ms;
                        false
                    }
                };
                if dark_due {
                    // Rearms unconditionally.
                    let cast = self.do_cast_spell_if_can(
                        guid,
                        MAWS_SPELL_DARK_WATER,
                        CastTarget::SelfCast,
                    );
                    let _ = cast;
                    if let Some(s) = self.maws_state_mut(guid) {
                        s.dark_water_timer_ms = 15_000;
                    }
                }
            }
            // NOTE: the `IDLE_MOTION_TYPE` gate for `MoveChase`
            // is subsumed here — the combat drive below
            // keeps the chase synced every tick.
            if let Some(s) = self.maws_state_mut(guid) {
                s.leave_combat_timer_ms = s.leave_combat_timer_ms.saturating_sub(diff_ms);
            }
            let Some(victim) = self.script_combat_drive(guid, true) else {
                return;
            };
            let _ = victim;
        } else if self.get_hostile_target(guid).is_some() {
            if let Some(s) = self.maws_state_mut(guid) {
                s.in_combat = true;
            }
        }
    }

    fn lazy_peon_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut LazyPeonAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::LazyPeon(s)) => Some(s),
            _ => None,
        })
    }

    // `reset` is empty; the ctor literals live in `new`.

    /// `lazy_peon_on_script_event`.
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn lazy_peon_on_script_event(&mut self, guid: ObjectGuid, event: u32) {
        if let Some(s) = self.lazy_peon_state_mut(guid) {
            s.state = event as u8;
        }
    }

    /// `lazy_peon_spell_hit`.
    pub(super) fn lazy_peon_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != LAZY_PEON_SPELL_AWAKEN_PEON {
            return;
        }
        if self.object_entry(guid) != Some(LAZY_PEON_ENTRY) {
            return;
        }
        if !self.bot_has_aura(guid, LAZY_PEON_SPELL_BUFF_SLEEP) {
            return;
        }
        if let Some(s) = self.lazy_peon_state_mut(guid) {
            s.player_guid = caster;
            s.state = LAZY_PEON_STATE_WAKEUP;
            s.timer_before_moving_to_lumberpile_ms = 0;
        }
    }

    /// `lazy_peon_update`: state machine, no
    /// combat head.
    #[allow(clippy::too_many_lines)]
    pub(super) fn lazy_peon_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let state = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::LazyPeon(s)) => Some(s.state),
                _ => None,
            })
            .unwrap_or(LAZY_PEON_STATE_SLEEPING);
        match state {
            LAZY_PEON_STATE_SLEEPING => {
                if !self.bot_has_aura(guid, LAZY_PEON_SPELL_BUFF_SLEEP) {
                    self.do_cast_spell_if_can(
                        guid,
                        LAZY_PEON_SPELL_BUFF_SLEEP,
                        CastTarget::SelfCast,
                    );
                }
            }
            LAZY_PEON_STATE_WORKING => {
                let due = {
                    let Some(s) = self.lazy_peon_state_mut(guid) else {
                        return;
                    };
                    if s.timer_before_sleep_ms < diff_ms {
                        true
                    } else {
                        s.timer_before_sleep_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    // Wake-to-home : emote
                    // state clear; home read stays (no home-query
                    // helper; current position is the interim).
                    let _ = self.unit_set_emote_state(guid, 0);
                    let home = self.unit_position(guid).unwrap_or_default();
                    self.creature_move_point(guid, 1, home, 0, 0.0, 0.0);
                    if let Some(s) = self.lazy_peon_state_mut(guid) {
                        s.state = LAZY_PEON_STATE_MOVING_BACK;
                    }
                }
            }
            LAZY_PEON_STATE_WAKEUP => {
                let due = {
                    let Some(s) = self.lazy_peon_state_mut(guid) else {
                        return;
                    };
                    if s.timer_before_working_ms < diff_ms {
                        true
                    } else {
                        s.timer_before_working_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    self.cancel_aura(guid, LAZY_PEON_SPELL_BUFF_SLEEP);
                    if let Some(s) = self.lazy_peon_state_mut(guid) {
                        // START_MOVING_TO_LUMBERPILE = 1.
                        s.state = 1;
                        s.timer_before_moving_to_lumberpile_ms = 2000;
                        s.timer_before_working_ms = 3000;
                    }
                }
            }
            // START_MOVING_TO_LUMBERPILE = 1 , distinct from the
            // WAKEUP arm above.
            1 => {
                let due = {
                    let Some(s) = self.lazy_peon_state_mut(guid) else {
                        return;
                    };
                    if s.timer_before_moving_to_lumberpile_ms < diff_ms {
                        true
                    } else {
                        s.timer_before_moving_to_lumberpile_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    if let Some(pile) =
                        self.nearest_gameobject_with_entry(guid, LAZY_PEON_GO_LUMBERPILE, 20.0)
                        && let Some(dest) = self.contact_point(guid, pile, CONTACT_DISTANCE + 0.2)
                    {
                        // `GetContactPoint(lumberPile, CONTACT_DISTANCE +
                        // 0.2)` + `MovePoint(1, ..., PATHFINDING)`.
                        self.set_walk(guid, true);
                        self.creature_move_point(
                            guid,
                            1,
                            dest,
                            crate::motion::MOVE_PATHFINDING,
                            0.0,
                            0.0,
                        );
                    }
                    if let Some(s) = self.lazy_peon_state_mut(guid) {
                        s.timer_before_moving_to_lumberpile_ms = 2000;
                    }
                    let player = self
                        .lazy_peon_state_mut(guid)
                        .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
                    if self.players.contains_key(&player) {
                        self.do_script_text(LAZY_PEON_SAY_SPELL_HIT, guid, Some(player), -1);
                    }
                    if let Some(s) = self.lazy_peon_state_mut(guid) {
                        // STATE_MOVING_TO_LUMBERPILE = 2.
                        s.state = 2;
                    }
                }
            }
            _ => {}
        }
    }

    /// `lazy_peon_movement_inform`.
    pub(super) fn lazy_peon_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `POINT_MOTION_TYPE` + id 1.
        if point_id != 1 {
            return;
        }
        let state = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::LazyPeon(s)) => Some(s.state),
                _ => None,
            })
            .unwrap_or(LAZY_PEON_STATE_SLEEPING);
        // STATE_MOVING_TO_LUMBERPILE = 2.
        if state == 2 {
            if let Some(pile) =
                self.nearest_gameobject_with_entry(guid, LAZY_PEON_GO_LUMBERPILE, 20.0)
            {
                // `set_facing_to_object`.
                self.set_facing_to_object(guid, pile);
                // Work pose (; `EMOTE_WORKING` = 234).
                let _ = self.unit_set_emote_state(guid, 234);
            }
            if let Some(s) = self.lazy_peon_state_mut(guid) {
                s.state = LAZY_PEON_STATE_WORKING;
                s.timer_before_sleep_ms = 120_000;
            }
        } else {
            // STATE_MOVING_BACK arm.
            if let Some(s) = self.lazy_peon_state_mut(guid) {
                s.state = LAZY_PEON_STATE_SLEEPING;
            }
            self.do_cast_spell_if_can(guid, LAZY_PEON_SPELL_BUFF_SLEEP, CastTarget::SelfCast);
        }
    }

    fn piznik_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PiznikAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Piznik(s)) => Some(s),
            _ => None,
        })
    }

    // `reset` is empty; the ctor literals live in `new`.

    /// `piznik_just_respawned` (; base-chain shape,
    /// routed via `creature_script_just_respawned`).
    #[allow(clippy::unused_self)]
    pub(super) fn piznik_just_respawned(&mut self, guid: ObjectGuid) {
        // Untouchable respawn.
        let _ = self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            PIZNIK_UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `piznik_just_summoned`.
    pub(super) fn piznik_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        self.creature_move_point(
            summoned,
            2,
            Position::new(959.93, -261.39, -5.75, 0.0),
            PIZNIK_MOVE_PATHFINDING,
            0.0,
            0.0,
        );
        // `SetHomePosition(959.931335, -261.39, -5.74659, 5.32)`.
        // Home literal kept-digit-exact; it is the same f32 as the
        // lint-suggested truncation (verified: both round to
        // 959.9313354492188).
        #[allow(clippy::excessive_precision)]
        let home = Position::new(959.931_335, -261.39, -5.746_59, 5.32);
        self.creature_set_home_position(summoned, home);
        let _ = guid;
    }

    /// `piznik_just_died`.
    pub(super) fn piznik_just_died(&mut self, guid: ObjectGuid) {
        let in_event = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Piznik(s)) if s.in_event),
        );
        if in_event {
            // `GetPlayer(pGuid)` + `FailQuest(QUEST_GERENOS_ORDERS)`:
            // narrowed, owner quest-gossip glue (S10/S11): `m_playerGUID`
            // is write-only here (no guid reaches `Map`), so the S6 typed
            // lookup has no operand.
            if let Some(s) = self.piznik_state_mut(guid) {
                s.in_event = false;
            }
        }
    }

    /// `piznik_start_event`: quest-accept glue.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn piznik_start_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        let in_event = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Piznik(s)) if s.in_event),
        );
        if in_event {
            return;
        }
        // NOTE: stores `player` for `GroupEventHappens` (quest
        // glue); dropped (see unresolved).
        let _ = player;
        if let Some(s) = self.piznik_state_mut(guid) {
            s.in_event = true;
            s.event_phase = PIZNIK_PHASE_INIT;
            s.event_timer_ms = 0;
        }
        // Event start : PvP
        // flag on, untouchable off, sticky escort-friend faction
        // (restore-on-respawn unresolved, same interim as the
        // escort sites).
        let _ = self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            PIZNIK_UNIT_FLAG_PVP,
        );
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            PIZNIK_UNIT_FLAG_IMMUNE_TO_NPC,
        );
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            PIZNIK_FACTION_ESCORT_FRIEND_ACTIVE,
        );
    }

    /// `piznik_attack_start`.
    /// Its presence replaces the drive chase sync while the event runs.
    pub(super) fn piznik_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let in_event = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Piznik(s)) if s.in_event),
        );
        if in_event {
            return;
        }
        self.attack_start(guid, victim);
    }

    /// `piznik_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn piznik_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Head: combat arm is melee-only; the event machine runs OOC
        // . `get_hostile_target` is the read-only check.
        if self.get_hostile_target(guid).is_some() {
            return;
        }
        let (in_event, phase) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Piznik(s)) => Some((s.in_event, s.event_phase)),
                _ => None,
            })
            .unwrap_or((false, PIZNIK_PHASE_INIT));
        if !in_event {
            return;
        }
        // The summon orientations below are oracle-fixed literals
        // (`stonetalon_mountains.cpp:100-115`: 0.5 / 6.5, no orientation
        // helper involved; the NEEDS-MAP-HELPER marker is removed as
        // stale).
        if phase == PIZNIK_PHASE_INIT {
            self.summon_creature(
                PIZNIK_NPC_AMBUSHER_A,
                Position::new(935.693, -262.078_9, -2.155_2, 0.5),
                guid,
                PIZNIK_TEMPSUMMON_TIMED_OR_CORPSE,
                120_000,
            );
            self.summon_creature(
                PIZNIK_NPC_AMBUSHER_B,
                Position::new(931.673_5, -261.396_7, -2.020_3, 6.5),
                guid,
                PIZNIK_TEMPSUMMON_TIMED_OR_CORPSE,
                120_000,
            );
            if let Some(s) = self.piznik_state_mut(guid) {
                s.event_phase = PIZNIK_PHASE_SECOND_WAVE;
            }
        }
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Piznik(s)) => Some(s.event_timer_ms),
                _ => None,
            })
            .unwrap_or(0);
        if timer > 60_000 && phase == PIZNIK_PHASE_SECOND_WAVE {
            self.summon_creature(
                PIZNIK_NPC_AMBUSHER_A,
                Position::new(935.693, -262.078_9, -2.155_2, 0.5),
                guid,
                PIZNIK_TEMPSUMMON_TIMED_OR_CORPSE,
                120_000,
            );
            self.summon_creature(
                PIZNIK_NPC_AMBUSHER_B,
                Position::new(931.673_5, -261.396_7, -2.020_3, 6.5),
                guid,
                PIZNIK_TEMPSUMMON_TIMED_OR_CORPSE,
                120_000,
            );
            self.summon_creature(
                PIZNIK_NPC_AMBUSHER_A,
                Position::new(930.421_6, -266.460_3, -1.668_9, 0.5),
                guid,
                PIZNIK_TEMPSUMMON_TIMED_OR_CORPSE,
                120_000,
            );
            if let Some(s) = self.piznik_state_mut(guid) {
                s.event_phase = PIZNIK_PHASE_THIRD_WAVE;
            }
        }
        if timer > 120_000 && phase == PIZNIK_PHASE_THIRD_WAVE {
            self.summon_creature(
                PIZNIK_NPC_AMBUSHER_A,
                Position::new(935.693, -262.078_9, -2.155_2, 0.5),
                guid,
                PIZNIK_TEMPSUMMON_TIMED_OR_CORPSE,
                120_000,
            );
            self.summon_creature(
                PIZNIK_NPC_AMBUSHER_B,
                Position::new(931.673_5, -261.396_7, -2.020_3, 6.5),
                guid,
                PIZNIK_TEMPSUMMON_TIMED_OR_CORPSE,
                120_000,
            );
            self.summon_creature(
                PIZNIK_NPC_AMBUSHER_C,
                Position::new(930.421_6, -266.460_3, -1.668_9, 0.5),
                guid,
                PIZNIK_TEMPSUMMON_TIMED_OR_CORPSE,
                120_000,
            );
            if let Some(s) = self.piznik_state_mut(guid) {
                s.event_phase = PIZNIK_PHASE_END;
            }
        }
        if timer > 180_000 && phase == PIZNIK_PHASE_END {
            // Event end : PvP
            // flag off plus faction restore (template faction, same
            // interim as the escort sites) below. The quest credit
            // stays: no quest-credit helper on `Map`.
            let _ = self.object_remove_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                PIZNIK_UNIT_FLAG_PVP,
            );
            let faction = self.creatures.get(&guid).map_or(0, |c| c.info.faction);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                faction,
            );
            if let Some(s) = self.piznik_state_mut(guid) {
                s.in_event = false;
            }
        }
        if let Some(s) = self.piznik_state_mut(guid) {
            s.event_timer_ms = s.event_timer_ms.wrapping_add(diff_ms);
        }
    }

    fn murkdeep_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MurkdeepAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Murkdeep(s)) => Some(s),
            _ => None,
        })
    }

    /// `murkdeep_reset`.
    pub(super) fn murkdeep_reset(&mut self, guid: ObjectGuid) {
        let sunder = self.rng.urand(0, 5);
        let net = self.rng.urand(0, 20);
        // Ctor : spawn invisible + immune. `Reset`
        // itself does not touch visibility, so this arm only
        // fires pre-event (no evade mid-event re-hide).
        let fresh = self.ai.get(&guid).and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::Murkdeep(s)) => Some(s.event_phase == 0 && !s.event_state),
            _ => None,
        });
        if let Some(s) = self.murkdeep_state_mut(guid) {
            s.event_phase = 0;
            s.event_state = false;
            s.has_fled = false;
            s.sunder_armor_timer_ms = sunder;
            s.net_timer_ms = net;
        }
        if fresh == Some(true) {
            self.set_visibility(guid, UnitVisibility::Off);
            let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                flags | MURKDEEP_UNIT_FLAG_IMMUNE_TO_NPC | MURKDEEP_UNIT_FLAG_IMMUNE_TO_PLAYER,
            );
        }
    }

    /// `murkdeep_begin_event`: areatrigger
    /// glue (`at_murloc_camp`).
    pub(crate) fn murkdeep_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if let Some(s) = self.murkdeep_state_mut(guid) {
            s.event_phase = 1;
            s.event_timer_ms = 1000;
            s.event_state = true;
            s.player_guid = player;
        }
        let bonfire = self.nearest_gameobject_with_entry(
            guid,
            MURKDEEP_GO_BONFIRE,
            self.config.visibility_distance,
        );
        if let Some(bonfire) = bonfire {
            if let Some(s) = self.murkdeep_state_mut(guid) {
                s.bonfire_guid = bonfire;
            }
        }
    }

    /// `murkdeep_get_player`.
    fn murkdeep_get_player(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let (player, bonfire) = self.ai.get(&guid).and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::Murkdeep(s)) => Some((s.player_guid, s.bonfire_guid)),
            _ => None,
        })?;
        if !self.players.contains_key(&player) {
            return None;
        }
        if !self.gameobjects.contains_key(&bonfire) {
            return None;
        }
        // `player->IsInRange(bonfire, 0.0, 50.0)`.
        let (Some(pp), Some(bp)) = (self.object_position(player), self.object_position(bonfire))
        else {
            return None;
        };
        let dx = pp.x - bp.x;
        let dy = pp.y - bp.y;
        if dx * dx + dy * dy > 50.0 * 50.0 {
            return None;
        }
        if !self.unit_is_alive(player) {
            return None;
        }
        Some(player)
    }

    /// `murkdeep_just_summoned`.
    pub(super) fn murkdeep_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        if let Some(player) = self.murkdeep_get_player(guid) {
            self.enter_combat(summoned, player);
        } else {
            self.despawn_creature_now(summoned, 0);
            // `RemoveCorpse` after `ForcedDespawn` is an oracle no-op:
            // `ForcedDespawn` sets `JUST_DIED` first, and the corpse
            // guard (`Creature.cpp:263`, needs `CORPSE`) never fires
            // (`darkshore.cpp:995`). Narrowed, owner darkshore lane:
            // a live corpse-removal helper has no caller here.
            if let Some(s) = self.murkdeep_state_mut(guid) {
                s.event_state = false;
            }
        }
    }

    /// `murkdeep_do_summon`.
    #[allow(clippy::needless_range_loop)]
    fn murkdeep_do_summon(&mut self, guid: ObjectGuid) {
        let phase = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Murkdeep(s)) => Some(s.event_phase),
                _ => None,
            })
            .unwrap_or(0);
        // Summons at the murkdeep's own orientation.
        let o = self.unit_position(guid).map_or(0.0, |p| p.o);
        let kind = FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD;
        // 10 * MINUTE * IN_MILLISECONDS = 600_000.
        match phase {
            1 => {
                for point in MURKDEEP_SUMMON_POINTS {
                    self.summon_creature(
                        MURKDEEP_NPC_COATRUNNER,
                        Position::new(point.0, point.1, point.2, o),
                        guid,
                        kind,
                        600_000,
                    );
                }
            }
            2 => {
                for i in 0..2 {
                    let point = MURKDEEP_SUMMON_POINTS[i];
                    self.summon_creature(
                        MURKDEEP_NPC_WARRIOR,
                        Position::new(point.0, point.1, point.2, o),
                        guid,
                        kind,
                        600_000,
                    );
                }
            }
            3 => {
                let point = MURKDEEP_SUMMON_POINTS[1];
                self.summon_creature(
                    MURKDEEP_NPC_HUNTER,
                    Position::new(point.0, point.1, point.2, o),
                    guid,
                    kind,
                    600_000,
                );
            }
            _ => {}
        }
    }

    /// `murkdeep_do_attack`.
    fn murkdeep_do_attack(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let sunder_due = {
            let Some(s) = self.murkdeep_state_mut(guid) else {
                return;
            };
            if s.sunder_armor_timer_ms < diff_ms {
                true
            } else {
                s.sunder_armor_timer_ms -= diff_ms;
                false
            }
        };
        if sunder_due {
            let victim = self.unit_victim(guid);
            // NEEDS-MAP-HELPER: `GetSpellAuraHolder(SPELL_SUNDER_ARMOR)`
            // stack < 5 gate ; `bot_has_aura` is bool-only.
            let has = victim.is_some_and(|v| self.bot_has_aura(v, MURKDEEP_SPELL_SUNDER_ARMOR));
            if has {
                if let Some(s) = self.murkdeep_state_mut(guid) {
                    s.sunder_armor_timer_ms = 5000;
                }
            } else if let Some(victim) = victim {
                if self.do_cast_spell_if_can(
                    guid,
                    MURKDEEP_SPELL_SUNDER_ARMOR,
                    CastTarget::Unit(victim),
                ) {
                    let next = self.rng.urand(5000, 9000);
                    if let Some(s) = self.murkdeep_state_mut(guid) {
                        s.sunder_armor_timer_ms = next;
                    }
                }
            }
        }
        let net_due = {
            let Some(s) = self.murkdeep_state_mut(guid) else {
                return;
            };
            if s.net_timer_ms < diff_ms {
                true
            } else {
                s.net_timer_ms -= diff_ms;
                false
            }
        };
        if net_due {
            let victim = self.unit_victim(guid);
            if let Some(victim) = victim {
                if self.do_cast_spell_if_can(guid, MURKDEEP_SPELL_NET, CastTarget::Unit(victim)) {
                    let next = self.rng.urand(9000, 15_000);
                    if let Some(s) = self.murkdeep_state_mut(guid) {
                        s.net_timer_ms = next;
                    }
                }
            }
        }
    }

    /// `murkdeep_update`.
    pub(super) fn murkdeep_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.get_hostile_target(guid).is_none() {
            // `GetVisibility == VISIBILITY_OFF` gate.
            let (phase, event_state) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Murkdeep(s)) => Some((s.event_phase, s.event_state)),
                    _ => None,
                })
                .unwrap_or((0, false));
            if phase == 0 && event_state && self.get_visibility(guid) == UnitVisibility::Off {
                self.despawn_creature_now(guid, 0);
                // No-op `RemoveCorpse` per the just-summoned arm above
                // (`darkshore.cpp:1069`): the live creature never reaches
                // `CORPSE` (`Creature.cpp:263`).
                return;
            }
            if phase != 0 {
                if !event_state {
                    self.despawn_creature_now(guid, 0);
                    // No-op `RemoveCorpse`, same arm (`darkshore.cpp:1077`).
                    return;
                }
                let due = {
                    let Some(s) = self.murkdeep_state_mut(guid) else {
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
                    match phase {
                        1 | 2 => {
                            self.murkdeep_do_summon(guid);
                            if let Some(s) = self.murkdeep_state_mut(guid) {
                                s.event_timer_ms = 30_000;
                                s.event_phase += 1;
                            }
                        }
                        3 => {
                            self.murkdeep_do_summon(guid);
                            // `RemoveFlag(UNIT_FIELD_FLAGS,
                            // UNIT_FLAG_IMMUNE_TO_NPC |
                            // UNIT_FLAG_IMMUNE_TO_PLAYER)` + visibility ON
                            //.
                            self.set_visibility(guid, UnitVisibility::On);
                            let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                            let _ = self.object_set_field(
                                guid,
                                u32::from(offsets::UNIT_FIELD_FLAGS),
                                flags
                                    & !(MURKDEEP_UNIT_FLAG_IMMUNE_TO_NPC
                                        | MURKDEEP_UNIT_FLAG_IMMUNE_TO_PLAYER),
                            );
                            if let Some(player) = self.murkdeep_get_player(guid) {
                                self.attack_start(guid, player);
                            } else {
                                self.despawn_creature_now(guid, 0);
                                // No-op `RemoveCorpse`, same arm
                                // (`darkshore.cpp:1108`).
                            }
                            if let Some(s) = self.murkdeep_state_mut(guid) {
                                s.event_phase = 0;
                            }
                        }
                        _ => {}
                    }
                }
            }
            return;
        }
        if !self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Murkdeep(s)) if s.has_fled),
        ) && self.creature_health_percent(guid) < 15.0
        {
            if let Some(s) = self.murkdeep_state_mut(guid) {
                s.has_fled = true;
            }
            self.do_flee(guid, false);
            return;
        }
        self.murkdeep_do_attack(guid, diff_ms);
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = victim;
    }

    fn magrami_spectre_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MagramiSpectreAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::MagramiSpectre(s)) => Some(s),
            _ => None,
        })
    }

    /// `magrami_spetre_reset`.
    pub(super) fn magrami_spetre_reset(&mut self, guid: ObjectGuid) {
        let curse = self.rng.urand(5000, 9000);
        if let Some(s) = self.magrami_spectre_state_mut(guid) {
            s.timer_ms = 0;
            s.curse_timer_ms = curse;
        }
        let green = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::MagramiSpectre(s)) if s.is_green),
        );
        if green {
            self.apply_aura_by_id(guid, MAGRAMI_SPELL_GREEN_AURA, guid);
        } else {
            self.apply_aura_by_id(guid, MAGRAMI_SPELL_BLUE_AURA, guid);
        }
    }

    /// `magrami_spetre_turn_green`.
    fn magrami_spetre_turn_green(&mut self, guid: ObjectGuid) {
        self.cancel_aura(guid, MAGRAMI_SPELL_BLUE_AURA);
        self.apply_aura_by_id(guid, MAGRAMI_SPELL_GREEN_AURA, guid);
        // `set_faction_template_id(FACTION_ENNEMY)` (; 16,
        // Enum, cf. `FACTION_ENNEMY` 16 at the magrami header).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 16);
        if let Some(s) = self.magrami_spectre_state_mut(guid) {
            s.is_green = true;
        }
    }

    /// `magrami_spetre_set_magnet` : GO
    /// glue (`DefineMagramiMagnet`).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn magrami_spetre_set_magnet(&mut self, guid: ObjectGuid, magnet: ObjectGuid) {
        // `GetContactPoint(magnet GO, 1)` + `SetHomePosition` ;
        // `MovePoint(2, ...)` below is implemented.
        if let Some(dest) = self.contact_point(guid, magnet, 1.0) {
            self.creature_set_home_position(guid, Position::new(dest.x, dest.y, dest.z, 0.0));
            self.creature_move_point(guid, 2, dest, MAGRAMI_MOVE_PATHFINDING, 0.0, 0.0);
        }
        let _ = magnet;
    }

    /// `magrami_spetre_movement_inform`.
    pub(super) fn magrami_spetre_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `POINT_MOTION_TYPE` + id 2.
        let green = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::MagramiSpectre(s)) if s.is_green),
        );
        if green || point_id != 2 {
            return;
        }
        self.magrami_spetre_turn_green(guid);
    }

    /// `magrami_spetre_just_reached_home` (; routed via
    /// `creature_script_just_reached_home`).
    pub(super) fn magrami_spetre_just_reached_home(&mut self, guid: ObjectGuid) {
        let green = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::MagramiSpectre(s)) if s.is_green),
        );
        if !green {
            self.magrami_spetre_turn_green(guid);
        }
    }

    /// `magrami_spetre_update`.
    pub(super) fn magrami_spetre_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.magrami_spectre_state_mut(guid) else {
                return;
            };
            if s.curse_timer_ms < diff_ms {
                true
            } else {
                s.curse_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if self.bot_has_aura(victim, MAGRAMI_SPELL_CURSE_OF_THE_FALLEN) {
                if let Some(s) = self.magrami_spectre_state_mut(guid) {
                    s.curse_timer_ms = 5000;
                }
            } else if self.do_cast_spell_if_can(
                guid,
                MAGRAMI_SPELL_CURSE_OF_THE_FALLEN,
                CastTarget::Unit(victim),
            ) {
                let next = self.rng.urand(15_000, 21_000);
                if let Some(s) = self.magrami_spectre_state_mut(guid) {
                    s.curse_timer_ms = next;
                }
            }
        }
    }

    /// `magrami_spetre_update_corpse`.
    /// NO-DISPATCHER-YET (corpse-tick virtual).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn magrami_spetre_update_corpse(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.magrami_spectre_state_mut(guid) else {
                return;
            };
            if s.corpse_timer_ms < diff_ms {
                true
            } else {
                s.corpse_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `GetGameObject(guidMagnet)` + ghost-magnet spectre-died hook:
            // narrowed, owner GO glue (S12): `m_guidMagnet` is link
            // write-only here (no guid reaches `Map`), so the S6 typed GO
            // lookup has no operand.
            if let Some(s) = self.magrami_spectre_state_mut(guid) {
                s.corpse_timer_ms = 150_000;
            }
        }
    }

    fn tervosh_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ArchmageTervoshAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ArchmageTervosh(s)) => Some(s),
            _ => None,
        })
    }

    /// `tervosh_reset`.
    pub(super) fn tervosh_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tervosh_state_mut(guid) {
            s.event_started = false;
            s.event_phase = TERVOSH_PHASE_ARRIVE;
            s.next_phase_delay_timer_ms = 1000;
            s.despawn_delay_timer_ms = TERVOSH_SPAWN_DURATION_MS;
        }
    }

    /// `tervosh_reset_despawn_delay`: areatrigger
    /// glue (`AreaTrigger_at_sentry_point`).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    pub(crate) fn tervosh_reset_despawn_delay(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tervosh_state_mut(guid) {
            s.despawn_delay_timer_ms = TERVOSH_SPAWN_DURATION_MS;
        }
    }

    /// `tervosh_current_phase`: areatrigger
    /// glue (/238).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    pub(crate) fn tervosh_current_phase(&self, guid: ObjectGuid) -> u32 {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ArchmageTervosh(s)) => Some(s.event_phase),
                _ => None,
            })
            .unwrap_or(TERVOSH_PHASE_ARRIVE)
    }

    /// `tervosh_update`: event machine, else base (no-op here).
    #[allow(clippy::too_many_lines)]
    pub(super) fn tervosh_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (started, phase) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ArchmageTervosh(s)) => {
                    Some((s.event_started, s.event_phase))
                }
                _ => None,
            })
            .unwrap_or((false, TERVOSH_PHASE_ARRIVE));
        if !started {
            return;
        }
        match phase {
            TERVOSH_PHASE_PREPARE_TO_ARRIVE => {
                let due = {
                    let Some(s) = self.tervosh_state_mut(guid) else {
                        return;
                    };
                    if s.next_phase_delay_timer_ms < diff_ms {
                        true
                    } else {
                        s.next_phase_delay_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    // `SetVisibility(VISIBILITY_ON)`.
                    self.set_visibility(guid, UnitVisibility::On);
                    if let Some(s) = self.tervosh_state_mut(guid) {
                        s.next_phase_delay_timer_ms = 1000;
                        s.event_phase = TERVOSH_PHASE_ARRIVE;
                    }
                }
            }
            TERVOSH_PHASE_ARRIVE => {
                let due = {
                    let Some(s) = self.tervosh_state_mut(guid) else {
                        return;
                    };
                    if s.next_phase_delay_timer_ms < diff_ms {
                        true
                    } else {
                        s.next_phase_delay_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    self.do_cast_spell_if_can(
                        guid,
                        TERVOSH_SPELL_TELEPORT_VISUAL_1,
                        CastTarget::SelfCast,
                    );
                    if let Some(s) = self.tervosh_state_mut(guid) {
                        s.next_phase_delay_timer_ms = 2000;
                        s.event_phase = TERVOSH_PHASE_GUARDS_SALUTE;
                    }
                }
            }
            TERVOSH_PHASE_GUARDS_SALUTE => {
                let due = {
                    let Some(s) = self.tervosh_state_mut(guid) else {
                        return;
                    };
                    if s.next_phase_delay_timer_ms < diff_ms {
                        true
                    } else {
                        s.next_phase_delay_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    // Guards within 10 yd face Tervosh and salute.
                    let me = self.unit_position(guid).unwrap_or_default();
                    let guards: Vec<ObjectGuid> = self
                        .creatures
                        .iter()
                        .filter(|(_, c)| c.info.entry == TERVOSH_NPC_SENTRY_POINT_GUARD)
                        .filter_map(|(g, _)| {
                            self.object_position(*g).map(|p| {
                                let dx = p.x - me.x;
                                let dy = p.y - me.y;
                                (*g, dx * dx + dy * dy)
                            })
                        })
                        .filter(|(_, d)| *d <= 10.0 * 10.0)
                        .map(|(g, _)| g)
                        .filter(|g| self.unit_is_alive(*g))
                        .collect();
                    for guard in guards {
                        // `!IsInCombat` gate + `StopMoving` +
                        // `SetFacingToObject(tervosh)`: movement restores automatically.
                        if self.ai_in_combat(guard) {
                            continue;
                        }
                        self.stop_moving(guard);
                        self.set_facing_to_object(guard, guid);
                        self.handle_emote_command(guard, TERVOSH_EMOTE_SALUTE);
                    }
                    if let Some(s) = self.tervosh_state_mut(guid) {
                        s.event_phase = TERVOSH_PHASE_WAITING;
                    }
                }
            }
            TERVOSH_PHASE_WAITING => {
                let due = {
                    let Some(s) = self.tervosh_state_mut(guid) else {
                        return;
                    };
                    if s.despawn_delay_timer_ms < diff_ms {
                        true
                    } else {
                        s.despawn_delay_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    self.do_cast_spell_if_can(
                        guid,
                        TERVOSH_SPELL_TELEPORT_VISUAL_2,
                        CastTarget::SelfCast,
                    );
                    if let Some(s) = self.tervosh_state_mut(guid) {
                        s.next_phase_delay_timer_ms = 2000;
                        s.event_phase = TERVOSH_PHASE_TELEPORT_BACK;
                    }
                }
            }
            TERVOSH_PHASE_TELEPORT_BACK => {
                let due = {
                    let Some(s) = self.tervosh_state_mut(guid) else {
                        return;
                    };
                    if s.next_phase_delay_timer_ms < diff_ms {
                        true
                    } else {
                        s.next_phase_delay_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    // `static_cast<TemporarySummon*>(m_creature)->UnSummon`
                    //.
                    self.despawn_creature_now(guid, 0);
                }
            }
            _ => {}
        }
    }

    fn jaina_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut LadyJainaAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::LadyJaina(s)) => Some(s),
            _ => None,
        })
    }

    /// `jaina_reset`.
    pub(super) fn jaina_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.jaina_state_mut(guid) {
            s.spell_timer_ms = 3000;
            s.special_timer_ms = 15_000;
        }
    }

    /// `jaina_enter_combat` (; EnterCombat-via-aggro shape,
    /// routed via `creature_script_aggro`).
    #[allow(clippy::unused_self)]
    pub(super) fn jaina_enter_combat(&mut self, guid: ObjectGuid, _enemy: ObjectGuid) {
        // NEEDS-MAP-HELPER: `PlayDistanceSound(5882)`.
        let _ = guid;
    }

    /// `jaina_update`.
    pub(super) fn jaina_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Extra `IsNonMeleeSpellCasted` gate.
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let special_due = {
            let Some(s) = self.jaina_state_mut(guid) else {
                return;
            };
            if s.special_timer_ms < diff_ms {
                true
            } else {
                s.special_timer_ms -= diff_ms;
                false
            }
        };
        if special_due {
            // Water-elemental arm gated by guardian count (no helper):
            // teleport arm implemented, elemental arm NEEDS.
            if self.do_cast_spell_if_can(guid, JAINA_SPELL_TELEPORT, CastTarget::Unit(victim)) {
                // NEEDS-MAP-HELPER: `GetDistance2d(-4018.1, -4524.24) > 40`
                // gate + `_removeAttacker` / `modifyThreatPercent(-101)`
                // ; threat re-percent exists as
                // `modify_threat_percent_of`.
                let next = self.rng.urand(10_000, 30_000);
                if let Some(s) = self.jaina_state_mut(guid) {
                    s.special_timer_ms = next;
                }
            }
        }
        let spell_due = {
            let Some(s) = self.jaina_state_mut(guid) else {
                return;
            };
            if s.spell_timer_ms < diff_ms {
                true
            } else {
                s.spell_timer_ms -= diff_ms;
                false
            }
        };
        if spell_due {
            match self.rng.urand(0, 4) {
                0 | 1 => {
                    if self.do_cast_spell_if_can(
                        guid,
                        JAINA_SPELL_FIREBALL,
                        CastTarget::Unit(victim),
                    ) {
                        let next = self.rng.urand(3000, 10_000);
                        if let Some(s) = self.jaina_state_mut(guid) {
                            s.spell_timer_ms = next;
                        }
                    }
                }
                2 | 3 => {
                    if self.do_cast_spell_if_can(
                        guid,
                        JAINA_SPELL_FIREBLAST,
                        CastTarget::Unit(victim),
                    ) {
                        let next = self.rng.urand(3000, 10_000);
                        if let Some(s) = self.jaina_state_mut(guid) {
                            s.spell_timer_ms = next;
                        }
                    }
                }
                _ => {
                    // `SelectRandomUnfriendlyTarget(nullptr, 25.0)`.
                    if let Some(target) = self.select_random_hostile(guid) {
                        if self.do_cast_spell_if_can(
                            guid,
                            JAINA_SPELL_BLIZZARD,
                            CastTarget::Unit(target),
                        ) {
                            let next = self.rng.urand(1000, 3000);
                            if let Some(s) = self.jaina_state_mut(guid) {
                                s.spell_timer_ms = next;
                            }
                        }
                    }
                }
            }
        }
    }

    fn emberstrife_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EmberstrifeAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Emberstrife(s)) => Some(s),
            _ => None,
        })
    }

    /// `emberstrife_reset`.
    pub(super) fn emberstrife_reset(&mut self, guid: ObjectGuid) {
        let cleave = self.rng.urand(6000, 8000);
        let breath = self.rng.urand(8000, 12_000);
        if let Some(s) = self.emberstrife_state_mut(guid) {
            s.cleave_timer_ms = cleave;
            s.frenzy_timer_ms = 0;
            s.flame_breath_timer_ms = breath;
            s.weakened = false;
        }
    }

    /// `emberstrife_update`.
    pub(super) fn emberstrife_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let weakened = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Emberstrife(s)) if s.weakened),
        );
        if !weakened && self.creature_health_percent(guid) < 11.0 {
            if let Some(s) = self.emberstrife_state_mut(guid) {
                s.weakened = true;
            }
            self.do_script_text(EMBERSTRIFE_EMOTE_WEAKENED, guid, None, -1);
        }
        let cleave_due = {
            let Some(s) = self.emberstrife_state_mut(guid) else {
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
            && self.do_cast_spell_if_can(guid, EMBERSTRIFE_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(6000, 8000);
            if let Some(s) = self.emberstrife_state_mut(guid) {
                s.cleave_timer_ms = next;
            }
        }
        let breath_due = {
            let Some(s) = self.emberstrife_state_mut(guid) else {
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
            && self.do_cast_spell_if_can(
                guid,
                EMBERSTRIFE_SPELL_FLAME_BREATH,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(8000, 12_000);
            if let Some(s) = self.emberstrife_state_mut(guid) {
                s.flame_breath_timer_ms = next;
            }
        }
        // Frenzy below 60% ; 2 * MINUTE * IN_MILLISECONDS +
        // 500 = 120_500.
        if self.creature_health_percent(guid) < 60.0 {
            let frenzy_due = {
                let Some(s) = self.emberstrife_state_mut(guid) else {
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
                && self.do_cast_spell_if_can(guid, EMBERSTRIFE_SPELL_FRENZY, CastTarget::SelfCast)
            {
                self.do_script_text(EMBERSTRIFE_EMOTE_FRENZY_KILL, guid, None, -1);
                if let Some(s) = self.emberstrife_state_mut(guid) {
                    s.frenzy_timer_ms = 120_500;
                }
            }
        }
    }

    fn cursed_ooze_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CursedOozeAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::CursedOoze(s)) => Some(s),
            _ => None,
        })
    }

    /// `cursed_ooze_reset`.
    pub(super) fn cursed_ooze_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.cursed_ooze_state_mut(guid) {
            s.spell_timer_ms = 3000;
        }
    }

    /// `cursed_ooze_spell_hit`.
    pub(super) fn cursed_ooze_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == OOZE_SPELL_QUEST_CURSED_JAR {
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `cursed_ooze_update`.
    pub(super) fn cursed_ooze_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.cursed_ooze_state_mut(guid) else {
                return;
            };
            if s.spell_timer_ms < diff_ms {
                true
            } else {
                s.spell_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, OOZE_SPELL_CURSED, CastTarget::SelfCast) {
            if let Some(s) = self.cursed_ooze_state_mut(guid) {
                s.spell_timer_ms = 60_000;
            }
        }
        let _ = victim;
    }

    fn tainted_ooze_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TaintedOozeAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TaintedOoze(s)) => Some(s),
            _ => None,
        })
    }

    /// `tainted_ooze_reset`.
    pub(super) fn tainted_ooze_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tainted_ooze_state_mut(guid) {
            s.spell_timer_ms = 3000;
        }
    }

    /// `tainted_ooze_spell_hit`.
    pub(super) fn tainted_ooze_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == OOZE_SPELL_QUEST_TAINTED_JAR {
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `tainted_ooze_update`.
    pub(super) fn tainted_ooze_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.tainted_ooze_state_mut(guid) else {
                return;
            };
            if s.spell_timer_ms < diff_ms {
                true
            } else {
                s.spell_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, OOZE_SPELL_TAINTED, CastTarget::SelfCast) {
            if let Some(s) = self.tainted_ooze_state_mut(guid) {
                s.spell_timer_ms = 60_000;
            }
        }
        let _ = victim;
    }

    // `boss_omenAI` is stateless (`Reset` is empty): variant
    // `Omen` carries no payload, no state accessor.

    /// `omen_movement_inform`.
    #[allow(clippy::match_same_arms)]
    pub(super) fn omen_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `POINT_MOTION_TYPE`.
        let opts = OMEN_MOVE_PATHFINDING | OMEN_MOVE_RUN_MODE;
        match point_id {
            1 => self.creature_move_point(
                guid,
                2,
                Position::new(7_549.98, -2_855.14, 456.968, 0.0),
                opts,
                0.0,
                0.0,
            ),
            2 => self.creature_move_point(
                guid,
                3,
                Position::new(OMEN_HOME.0, OMEN_HOME.1, OMEN_HOME.2, 0.0),
                opts,
                0.0,
                0.0,
            ),
            3 => {
                // `GetMotionMaster->Clear(false, true)` + `Initialize`: re-init the motion stack.
                self.motion_clear(guid);
            }
            _ => {}
        }
    }

    /// `omen_update`.
    pub(super) fn omen_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = victim;
        let _ = diff_ms;
        // NEEDS-MAP-HELPER: `UpdateSpellsList(uiDiff)` guarding an empty
        // DB spell list; no creature-spell-list helper (precedent: NAXX
        // `UpdateSpellsList` NEEDS).
    }

    /// `omen_spell_hit`.
    pub(super) fn omen_spell_hit(&mut self, guid: ObjectGuid, _caster: ObjectGuid, spell_id: u32) {
        if spell_id != OMEN_SPELL_ELUNES_CANDLE {
            return;
        }
        // `DoCastSpellIfCan(m_creature, SPELL_SELF_DAMAGE, true)`: triggered cast (malgen `malgen_triggered_cast` pattern).
        let _ = self.cast_spell(
            guid,
            OMEN_SPELL_SELF_DAMAGE,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `omen_just_died`.
    pub(super) fn omen_just_died(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, OMEN_SPELL_OMENS_MOONLIGHT, CastTarget::SelfCast);
        // NEEDS-MAP-HELPER: respawn timer (now + 15 min) + alive flag
        // (respawn/game-event state — lane state, not the spawn seam).
        // `DespawnOrUnsummon(5 * MINUTE * IN_MILLISECONDS)` timed arm
        // (; 300_000): the corpse shows 5min; the kill-staged
        // respawn yields to the delayed flow.
        let delay = self.creature_respawn_delay(guid);
        self.respawns_due.remove(&guid);
        self.despawn_creature_after(guid, 300_000, delay);
    }

    /// `omen_on_remove_from_world`.
    /// NO-DISPATCHER-YET.
    #[allow(clippy::unused_self)]
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn omen_on_remove_from_world(&mut self, _guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `sGameEventMgr.IsActiveEvent/
        // StopEvent(GAME_EVENT_MINIONS_OF_OMEN)`.
    }

    fn eranikus_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EranikusAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Eranikus(s)) => Some(s),
            _ => None,
        })
    }

    /// `eranikus_reset`.
    pub(super) fn eranikus_reset(&mut self, guid: ObjectGuid) {
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
        if let Some(s) = self.eranikus_state_mut(guid) {
            s.acid_breath_timer_ms = 10_000;
            s.noxious_breath_timer_ms = 3000;
            s.shadowbolt_volley_timer_ms = 5000;
            s.tyrande_move_timer_ms = 0;
            s.remulos_guid = ObjectGuid::EMPTY;
            s.tyrande_guid = ObjectGuid::EMPTY;
            s.health_check = 85;
            s.event_phase = 0;
            s.event_timer_ms = 0;
        }
    }

    /// `eranikus_enter_evade`: pre-base work ONLY (the dispatcher calls reset after).
    pub(super) fn eranikus_enter_evade(&mut self, guid: ObjectGuid) {
        if self.creature_health_percent(guid) < 20.0 {
            // `RemoveAllAuras` / `DeleteThreatList` / `CombatStop(true)`
            // (; `LoadCreatureAddon(true)` re-application is
            // unmodeled — named remainder; `SetLootRecipient` runs in the
            // dispatcher base evade after this pre-base hook).
            self.remove_all_auras(guid);
            self.delete_threat_list(guid);
            self.combat_stop(guid, true);
            if let Some(remulos) =
                self.nearest_creature_with_entry(guid, ERANIKUS_NPC_REMULOS, 50.0)
            {
                if let Some(s) = self.eranikus_state_mut(guid) {
                    s.remulos_guid = remulos;
                }
                // Cross-AI `EnterEvadeMode` on Remulos + `RemoveAllAuras` /
                // `DeleteThreatList` / `CombatStop(true)`.
                self.enter_evade_mode(remulos);
                self.remove_all_auras(remulos);
                self.delete_threat_list(remulos);
                self.combat_stop(remulos, true);
            }
            self.eranikus_despawn_summoned(guid);
            if let Some(s) = self.eranikus_state_mut(guid) {
                s.event_timer_ms = 5000;
            }
            // `set_faction_template_id(FACTION_FRIENDLY)`
            // literal 35).
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
            // Sub-20% evade flags.
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                ERANIKUS_UNIT_FLAG_SPAWNING | ERANIKUS_UNIT_FLAG_PACIFIED,
            );
        } else {
            self.despawn_creature_now(guid, 0);
            self.eranikus_despawn_summoned(guid);
            let tyrande = self
                .eranikus_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.tyrande_guid);
            if !tyrande.is_empty() {
                self.despawn_creature_now(tyrande, 0);
            }
        }
    }

    /// `eranikus_killed_unit`.
    pub(super) fn eranikus_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if !victim.is_player() {
            return;
        }
        self.do_script_text(ERANIKUS_SAY_ERANIKUS_KILL, guid, None, -1);
    }

    /// `eranikus_do_summon_healers`.
    fn eranikus_do_summon_healers(&mut self, guid: ObjectGuid) {
        // `get_random_point(..., 10.0)` per priestess.
        let base = ERANIKUS_TYRANDE_LOCS[0];
        let base_pos = Position::new(base.0, base.1, base.2, 0.0);
        for _ in 0..ERANIKUS_MAX_PRIESTESS {
            let dest = self.random_point(base_pos, 10.0).unwrap_or(base_pos);
            self.summon_creature(
                ERANIKUS_NPC_ELUNE_PRIESTESS,
                dest,
                guid,
                ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN,
                0,
            );
        }
    }

    /// `eranikus_despawn_summoned`.
    fn eranikus_despawn_summoned(&mut self, guid: ObjectGuid) {
        let guids = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Eranikus(s)) => Some(s.priestess_guids.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for g in guids {
            if self.creatures.contains_key(&g) {
                self.despawn_creature_now(g, 0);
            }
        }
    }

    /// `eranikus_just_summoned`.
    pub(super) fn eranikus_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        let entry = self.object_entry(summoned);
        let opts = ERANIKUS_MOVE_PATHFINDING | ERANIKUS_MOVE_RUN_MODE;
        if entry == Some(ERANIKUS_NPC_TYRANDE_WHISPERWIND) {
            if let Some(s) = self.eranikus_state_mut(guid) {
                s.tyrande_guid = summoned;
            }
            let l = ERANIKUS_TYRANDE_LOCS[1];
            self.creature_move_point(
                summoned,
                1,
                Position::new(l.0, l.1, l.2, 0.0),
                opts,
                0.0,
                0.0,
            );
        } else if entry == Some(ERANIKUS_NPC_ELUNE_PRIESTESS) {
            if let Some(s) = self.eranikus_state_mut(guid) {
                s.priestess_guids.push(summoned);
            }
            // `pSummoned->SetFactionTemplateId(495)` (escort faction,
            // `moonglade.cpp:1063`) via the S6 faction write.
            self.set_faction_template_id(summoned, 495);
            let l = ERANIKUS_TYRANDE_LOCS[1];
            // `get_random_point(tyrandeLoc[1], 10.0)` start.
            let dest = self
                .random_point(Position::new(l.0, l.1, l.2, 0.0), 10.0)
                .unwrap_or(Position::new(l.0, l.1, l.2, 0.0));
            self.creature_move_point(summoned, 1, dest, opts, 0.0, 0.0);
        }
    }

    /// `eranikus_summoned_movement_inform`.
    pub(super) fn eranikus_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        summoned: ObjectGuid,
        point_id: u32,
    ) {
        // Gates on `POINT_MOTION_TYPE`.
        let opts = ERANIKUS_MOVE_PATHFINDING | ERANIKUS_MOVE_RUN_MODE;
        let entry = self.object_entry(summoned);
        let is_tyrande = entry == Some(ERANIKUS_NPC_TYRANDE_WHISPERWIND);
        let is_priestess = entry == Some(ERANIKUS_NPC_ELUNE_PRIESTESS);
        match point_id {
            1 => {
                if is_tyrande || is_priestess {
                    let l = ERANIKUS_TYRANDE_LOCS[3];
                    self.creature_move_point(
                        summoned,
                        3,
                        Position::new(l.0, l.1, l.2, 0.0),
                        opts,
                        0.0,
                        0.0,
                    );
                }
            }
            2 | 3 => {
                if is_tyrande || is_priestess {
                    let next = (point_id + 1) as usize;
                    if let Some(l) = ERANIKUS_TYRANDE_LOCS.get(next) {
                        self.creature_move_point(
                            summoned,
                            point_id + 1,
                            Position::new(l.0, l.1, l.2, 0.0),
                            opts,
                            0.0,
                            0.0,
                        );
                    }
                }
            }
            4 => {
                if is_tyrande {
                    let l = ERANIKUS_TYRANDE_LOCS[5];
                    self.creature_move_point(
                        summoned,
                        ERANIKUS_POINT_TYRANDE_HEAL,
                        Position::new(l.0, l.1, l.2, 0.0),
                        opts,
                        0.0,
                        0.0,
                    );
                } else if is_priestess {
                    // Priestess scatter :
                    // dismount, then a random point near the heal
                    // spot (the second dismount at is the
                    // same idempotent call on arrival).
                    self.unit_unmount(summoned);
                    let l = ERANIKUS_TYRANDE_LOCS[5];
                    let dest = self
                        .random_point(Position::new(l.0, l.1, l.2, 0.0), 5.0)
                        .unwrap_or(Position::new(l.0, l.1, l.2, 0.0));
                    self.creature_move_point(
                        summoned,
                        ERANIKUS_POINT_TYRANDE_HEAL,
                        dest,
                        ERANIKUS_MOVE_PATHFINDING,
                        0.0,
                        0.0,
                    );
                }
            }
            ERANIKUS_POINT_TYRANDE_HEAL => {
                if is_tyrande {
                    self.do_script_text(ERANIKUS_SAY_TYRANDE_HEAL, summoned, None, -1);
                    // Tyrande dismount.
                    self.unit_unmount(summoned);
                    if let Some(s) = self.eranikus_state_mut(guid) {
                        s.tyrande_move_timer_ms = 5000;
                    }
                } else if is_priestess {
                    // Priestess dismount (/1120).
                    self.unit_unmount(summoned);
                    if self.creature_health_percent(guid) > 20.0 {
                        self.attack_start(summoned, guid);
                    }
                }
            }
            ERANIKUS_POINT_TYRANDE_ABSOLUTION if is_tyrande => {
                self.do_cast_spell_if_can(
                    summoned,
                    ERANIKUS_SPELL_ARCANE_CHANNELING,
                    CastTarget::SelfCast,
                );
                self.do_script_text(ERANIKUS_SAY_TYRANDE_FORGIVEN_1, summoned, None, -1);
            }
            _ => {}
        }
    }

    /// `eranikus_movement_inform`.
    pub(super) fn eranikus_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `POINT_MOTION_TYPE` + id
        // `POINT_ID_ERANIKUS_REDEEMED`.
        if point_id != ERANIKUS_POINT_ERANIKUS_REDEEMED {
            return;
        }
        self.do_script_text(ERANIKUS_SAY_REDEEMED_1, guid, None, -1);
        if let Some(s) = self.eranikus_state_mut(guid) {
            s.event_timer_ms = 11_000;
        }
    }

    /// `eranikus_event_update` redemption event arm.
    /// Head is `m_uiEventTimer <= uiDiff` with `++m_uiEventPhase` after
    /// the switch (/1206).
    #[allow(unused_assignments)]
    fn eranikus_event_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let timer = self
            .eranikus_state_mut(guid)
            .map_or(0, |s| s.event_timer_ms);
        if timer == 0 {
            return;
        }
        if timer > diff_ms {
            if let Some(s) = self.eranikus_state_mut(guid) {
                s.event_timer_ms -= diff_ms;
            }
            return;
        }
        let (phase, tyrande, remulos) = self
            .eranikus_state_mut(guid)
            .map_or((0, ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                (s.event_phase, s.tyrande_guid, s.remulos_guid)
            });
        let mut next = 0;
        match phase {
            0 => {
                // Make Tyrande kneel and stop casting.
                if self.creatures.contains_key(&tyrande) {
                    // `InterruptNonMeleeSpells(false)`.
                    self.interrupt_non_melee_spells(tyrande, false, 0);
                    self.unit_set_byte(tyrande, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_KNEEL);
                    self.do_script_text(ERANIKUS_EMOTE_TYRANDE_KNEEL, tyrande, None, -1);
                }
                // NEEDS-MAP-HELPER: broadcast-text-to-world
                // (EMOTE_ERANIKUS_REDEEM).
                self.unit_set_byte(
                    guid,
                    offsets::UNIT_FIELD_BYTES_1,
                    0,
                    ERANIKUS_STAND_STATE_DEAD,
                );
                next = 5000;
            }
            1 => {
                if self.creatures.contains_key(&tyrande) {
                    self.do_script_text(ERANIKUS_SAY_TYRANDE_REDEEMED, tyrande, None, -1);
                }
                next = 6000;
            }
            2 => {
                self.do_cast_spell_if_can(
                    guid,
                    ERANIKUS_SPELL_ERANIKUS_REDEEMED,
                    CastTarget::SelfCast,
                );
                next = 5000;
            }
            3 => {
                self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
                let l = ERANIKUS_ERANIKUS_LOCS[3];
                self.creature_move_point(
                    guid,
                    ERANIKUS_POINT_ERANIKUS_REDEEMED,
                    Position::new(l.0, l.1, l.2, 0.0),
                    0,
                    0.0,
                    0.0,
                );
                next = 0;
            }
            4 => {
                self.do_script_text(ERANIKUS_SAY_REDEEMED_2, guid, None, -1);
                next = 11_000;
            }
            5 => {
                self.do_script_text(ERANIKUS_SAY_REDEEMED_3, guid, None, -1);
                next = 13_000;
            }
            6 => {
                self.do_script_text(ERANIKUS_SAY_REDEEMED_4, guid, None, -1);
                next = 7000;
            }
            _ => {
                // Complete quest and end event.
                if self.creatures.contains_key(&tyrande) {
                    self.unit_set_byte(tyrande, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
                    // `ForcedDespawn(9000)` : bows out, gone 9s
                    // later on the staged delay.
                    let delay = self.creature_respawn_delay(tyrande);
                    self.despawn_creature_after(tyrande, 9_000, delay);
                }
                if self.creatures.contains_key(&remulos) {
                    // NEEDS-MAP-HELPER: remulos outro cross-AI call
                    // (handle-outro).
                }
                self.handle_emote_command(guid, ERANIKUS_EMOTE_ONESHOT_BOW);
                // `ForcedDespawn(2000)` : same delayed shape.
                let delay = self.creature_respawn_delay(guid);
                self.despawn_creature_after(guid, 2_000, delay);
                next = 0;
            }
        }
        if let Some(s) = self.eranikus_state_mut(guid) {
            s.event_timer_ms = next;
            s.event_phase = s.event_phase.wrapping_add(1);
        }
    }

    /// `eranikus_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn eranikus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.eranikus_event_update(guid, diff_ms);
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Threat-list melee preference : attackers that can
        // reach in melee gain +5% threat when the victim cannot be reached.
        if !self.can_reach_melee(guid, victim) {
            for attacker in self.threat_targets_sorted(guid) {
                if self.can_reach_melee(guid, attacker) {
                    self.modify_threat_percent_of(guid, attacker, 5);
                }
            }
        }
        // Tyrande absolution move.
        let tyrande_due = {
            let Some(s) = self.eranikus_state_mut(guid) else {
                return;
            };
            if s.tyrande_move_timer_ms == 0 {
                false
            } else if s.tyrande_move_timer_ms <= diff_ms {
                s.tyrande_move_timer_ms = 0;
                true
            } else {
                s.tyrande_move_timer_ms -= diff_ms;
                false
            }
        };
        if tyrande_due {
            let tyrande = self
                .eranikus_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.tyrande_guid);
            if self.creatures.contains_key(&tyrande) {
                let l = ERANIKUS_TYRANDE_LOCS[6];
                self.creature_move_point(
                    tyrande,
                    ERANIKUS_POINT_TYRANDE_ABSOLUTION,
                    Position::new(l.0, l.1, l.2, 0.0),
                    0,
                    0.0,
                    0.0,
                );
            }
        }
        // Health-check stages.
        let health = self.creature_health_percent(guid);
        let check = self.eranikus_state_mut(guid).map_or(0, |s| s.health_check);
        if health < f32::from(check) {
            let tyrande = self
                .eranikus_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.tyrande_guid);
            match check {
                85 => {
                    self.do_script_text(ERANIKUS_SAY_ERANIKUS_ATTACK_3, guid, None, -1);
                    let l = ERANIKUS_TYRANDE_LOCS[0];
                    self.summon_creature(
                        ERANIKUS_NPC_TYRANDE_WHISPERWIND,
                        Position::new(l.0, l.1, l.2, 0.0),
                        guid,
                        ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN,
                        0,
                    );
                    if self.creatures.contains_key(&tyrande) {
                        self.do_script_text(ERANIKUS_SAY_TYRANDE_APPEAR, tyrande, None, -1);
                    }
                    // Priestesses arrive after Tyrande.
                    if let Some(s) = self.eranikus_state_mut(guid) {
                        s.health_check = 83;
                    }
                }
                83 => {
                    self.eranikus_do_summon_healers(guid);
                    if let Some(s) = self.eranikus_state_mut(guid) {
                        s.health_check = 75;
                    }
                }
                75 => {
                    self.do_script_text(ERANIKUS_SAY_ERANIKUS_ATTACK_3, guid, None, -1);
                    if let Some(s) = self.eranikus_state_mut(guid) {
                        s.health_check = 35;
                    }
                }
                35 => {
                    self.do_script_text(ERANIKUS_SAY_ERANIKUS_DEFEAT_1, guid, None, -1);
                    if let Some(s) = self.eranikus_state_mut(guid) {
                        s.health_check = 31;
                    }
                }
                31 => {
                    if self.creatures.contains_key(&tyrande) {
                        self.do_script_text(ERANIKUS_SAY_TYRANDE_FORGIVEN_2, tyrande, None, -1);
                    }
                    if let Some(s) = self.eranikus_state_mut(guid) {
                        s.health_check = 27;
                    }
                }
                27 => {
                    if self.creatures.contains_key(&tyrande) {
                        self.do_script_text(ERANIKUS_SAY_TYRANDE_FORGIVEN_3, tyrande, None, -1);
                    }
                    if let Some(s) = self.eranikus_state_mut(guid) {
                        s.health_check = 25;
                    }
                }
                25 => {
                    self.do_script_text(ERANIKUS_SAY_ERANIKUS_DEFEAT_2, guid, None, -1);
                    if let Some(s) = self.eranikus_state_mut(guid) {
                        s.health_check = 20;
                    }
                }
                20 => {
                    self.do_script_text(ERANIKUS_SAY_ERANIKUS_DEFEAT_3, guid, None, -1);
                    self.enter_evade_mode(guid);
                    if let Some(s) = self.eranikus_state_mut(guid) {
                        s.health_check = 0;
                    }
                }
                _ => {}
            }
        }
        let acid_due = {
            let Some(s) = self.eranikus_state_mut(guid) else {
                return;
            };
            if s.acid_breath_timer_ms < diff_ms {
                true
            } else {
                s.acid_breath_timer_ms -= diff_ms;
                false
            }
        };
        if acid_due
            && self.do_cast_spell_if_can(guid, ERANIKUS_SPELL_ACID_BREATH, CastTarget::SelfCast)
        {
            if let Some(s) = self.eranikus_state_mut(guid) {
                s.acid_breath_timer_ms = 15_000;
            }
        }
        let noxious_due = {
            let Some(s) = self.eranikus_state_mut(guid) else {
                return;
            };
            if s.noxious_breath_timer_ms < diff_ms {
                true
            } else {
                s.noxious_breath_timer_ms -= diff_ms;
                false
            }
        };
        if noxious_due
            && self.do_cast_spell_if_can(guid, ERANIKUS_SPELL_NOXIOUS_BREATH, CastTarget::SelfCast)
        {
            if let Some(s) = self.eranikus_state_mut(guid) {
                s.noxious_breath_timer_ms = 30_000;
            }
        }
        let volley_due = {
            let Some(s) = self.eranikus_state_mut(guid) else {
                return;
            };
            if s.shadowbolt_volley_timer_ms < diff_ms {
                true
            } else {
                s.shadowbolt_volley_timer_ms -= diff_ms;
                false
            }
        };
        if volley_due
            && self.do_cast_spell_if_can(
                guid,
                ERANIKUS_SPELL_SHADOWBOLT_VOLLEY,
                CastTarget::SelfCast,
            )
        {
            if let Some(s) = self.eranikus_state_mut(guid) {
                s.shadowbolt_volley_timer_ms = 25_000;
            }
        }
    }

    fn solenor_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SolenorAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Solenor(s)) => Some(s),
            _ => None,
        })
    }

    /// `solenor_reset`.
    pub(super) fn solenor_reset(&mut self, guid: ObjectGuid) {
        let entry = self.object_entry(guid);
        if entry == Some(SOLENOR_NPC_NELSON_THE_NICE) {
            // Respawn delay/time (35 min) + home snap + teleport +
            // gossip flag; the waypoint-motion setup rides the motion seam.
            self.set_creature_respawn_delay(guid, 35 * 60);
            self.set_creature_respawn_time(guid, 35 * 60);
            if let Some(c) = self.creatures.get_mut(&guid) {
                c.home_position = Position::new(-7_724.21, 1_676.43, 7.057_1, 4.800_44);
            }
            self.teleport_home(guid);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                SOLENOR_UNIT_NPC_FLAG_GOSSIP,
            );
            if let Some(s) = self.solenor_state_mut(guid) {
                s.transform_timer_ms = 10_000;
                s.transform_emote_timer_ms = 5000;
                s.transform = false;
                s.despawn_timer_ms = 0;
                s.cast_soul_flame_timer_ms = 0;
            }
        } else if entry == Some(SOLENOR_NPC_SOLENOR_THE_SLAYER) {
            let despawn = self
                .solenor_state_mut(guid)
                .map_or(0, |s| s.despawn_timer_ms);
            if despawn == 0 {
                if let Some(s) = self.solenor_state_mut(guid) {
                    // 20 * MINUTE * IN_MILLISECONDS = 1_200_000.
                    s.despawn_timer_ms = 1_200_000;
                    s.cast_soul_flame_timer_ms = 150;
                }
                self.apply_aura_by_id(guid, SOLENOR_SPELL_SOUL_FLAME, guid);
            }
            let dreadful = self.rng.urand(10_000, 15_000);
            let doom = self.rng.urand(3000, 6000);
            if let Some(s) = self.solenor_state_mut(guid) {
                s.hunter_guid = ObjectGuid::EMPTY;
                s.dreadful_fright_timer_ms = dreadful;
                s.creeping_doom_timer_ms = doom;
            }
        }
    }

    /// `solenor_transform` + `BeginEvent`
    /// (script-event glue).
    fn solenor_transform(&mut self, guid: ObjectGuid) {
        // `transform`: entry morph, home
        // to current, idle default movement, motion re-init, `Reset`.
        self.creature_update_entry(guid, SOLENOR_NPC_THE_SLAYER);
        if let Some(pos) = self.object_position(guid) {
            if let Some(c) = self.creatures.get_mut(&guid) {
                c.home_position = pos;
                c.default_movement_type = crate::motion::IDLE_MOTION_TYPE;
            }
        }
        self.motion_initialize(guid);
        self.solenor_reset(guid);
    }

    /// `solenor_begin_event`.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn solenor_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if let Some(s) = self.solenor_state_mut(guid) {
            s.hunter_guid = player;
        }
        // Event start: motion stop + idle plus npc-flags clear
        // (implemented below); the motion stop stays (motion seam).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), 0);
        if let Some(s) = self.solenor_state_mut(guid) {
            s.transform = true;
        }
    }

    /// `solenor_on_script_event`.
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn solenor_on_script_event(
        &mut self,
        guid: ObjectGuid,
        _event: u32,
        _data: u32,
        invoker: ObjectGuid,
    ) {
        // Gates on `pInvoker->IsPlayer`.
        if invoker.is_player() {
            self.solenor_begin_event(guid, invoker);
        }
    }

    /// `solenor_aggro`.
    pub(super) fn solenor_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Gates on hunter class + guid match (; quest-status arm
        // commented out).
        if !who.is_player() {
            self.solenor_demon_despawn(guid, true);
            return;
        }
        // NEEDS-MAP-HELPER: hunter-class check.
        let hunter = self
            .solenor_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.hunter_guid);
        if hunter.is_empty() || hunter == who {
            if let Some(s) = self.solenor_state_mut(guid) {
                s.hunter_guid = who;
            }
        } else {
            self.solenor_demon_despawn(guid, true);
        }
    }

    /// `solenor_enter_evade`: pre-base
    /// work ONLY (the dispatcher calls reset after).
    #[allow(clippy::unused_self)]
    pub(super) fn solenor_enter_evade(&mut self, _guid: ObjectGuid) {
        // NOTE: `RemoveGuardians` removes guardian-type pets
        // only; temp-summon guardian typing is an explicit Tier-1 non-goal
        // (`pets.rs`), so the call is a no-op here. The base evade runs in
        // the dispatcher after this hook.
    }

    /// `solenor_just_summoned`.
    pub(super) fn solenor_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        if let Some(victim) = self.unit_victim(guid) {
            self.attack_start(summoned, victim);
        }
    }

    /// `solenor_just_died`.
    pub(super) fn solenor_just_died(&mut self, guid: ObjectGuid) {
        // `SetHomePosition` + DRSS-scaled `SetRespawnDelay/Time` +
        // `SaveRespawnTime`: the saved-row write rides the
        // helper's store event.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.home_position = Position::new(-7_724.21, 1_676.43, 7.057_1, 4.800_44);
        }
        let delay = self.drss_respawn_delay(3 * 3_600);
        self.set_creature_respawn_delay(guid, delay);
        self.set_creature_respawn_time(guid, delay);
    }

    /// `solenor_demon_despawn`.
    fn solenor_demon_despawn(&mut self, guid: ObjectGuid, triggered: bool) {
        // NOTE: `RemoveGuardians` is the guardian-pet no-op
        // (see `solenor_enter_evade`).
        // `SetHomePosition` + `SetRespawnDelay/Time(15 * MINUTE)` +
        // `SaveRespawnTime`: staged below, saved-row
        // write rides the helper's store event.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.home_position = Position::new(-7_724.21, 1_676.43, 7.057_1, 4.800_44);
        }
        self.set_creature_respawn_delay(guid, 15 * 60);
        self.set_creature_respawn_time(guid, 15 * 60);
        if triggered {
            if let Some(cleaner) = self.summon_creature(
                SOLENOR_NPC_THE_CLEANER,
                self.unit_position(guid).unwrap_or_default(),
                guid,
                FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD,
                1_200_000,
            ) {
                // Threat-list transfer : alive victims enter
                // combat with the cleaner.
                for victim in self.threat_targets_sorted(guid) {
                    if self.unit_is_alive(victim) {
                        self.enter_combat(cleaner, victim);
                        self.attack_start(cleaner, victim);
                    }
                }
            }
        }
        // `ForcedDespawn`: out now, back on the staged 15min.
        self.despawn_creature_now(guid, 15 * 60);
    }

    /// `solenor_spell_hit`.
    pub(super) fn solenor_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != SOLENOR_SPELL_WING_CLIP_R3 {
            return;
        }
        // `DoCastSpellIfCan(me, SPELL_CRIPPLING_CLIP, CF_TRIGGERED)`.
        let _ = self.cast_spell(
            guid,
            SOLENOR_SPELL_CRIPPLING_CLIP,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        self.do_script_text(SOLENOR_EMOTE_IMMOBILIZED, guid, None, -1);
    }

    /// `solenor_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn solenor_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Nelson transform arm.
        let transform = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Solenor(s)) if s.transform),
        );
        if transform {
            let emote_due = {
                let Some(s) = self.solenor_state_mut(guid) else {
                    return;
                };
                if s.transform_emote_timer_ms == 0 {
                    false
                } else if s.transform_emote_timer_ms <= diff_ms {
                    s.transform_emote_timer_ms = 0;
                    true
                } else {
                    s.transform_emote_timer_ms -= diff_ms;
                    false
                }
            };
            if emote_due {
                self.handle_emote_command(guid, SOLENOR_EMOTE_LAUGH);
            }
            let due = {
                let Some(s) = self.solenor_state_mut(guid) else {
                    return;
                };
                if s.transform_timer_ms < diff_ms {
                    true
                } else {
                    s.transform_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if let Some(s) = self.solenor_state_mut(guid) {
                    s.transform = false;
                }
                self.solenor_transform(guid);
            }
        }
        // Slayer despawn / soul-flame arms (`<=` heads).
        let despawn = self
            .solenor_state_mut(guid)
            .map_or(0, |s| s.despawn_timer_ms);
        if despawn != 0 {
            if despawn <= diff_ms {
                if self.unit_is_alive(guid) && self.get_hostile_target(guid).is_none() {
                    self.solenor_demon_despawn(guid, false);
                }
            } else if let Some(s) = self.solenor_state_mut(guid) {
                s.despawn_timer_ms -= diff_ms;
            }
        }
        let flame = self
            .solenor_state_mut(guid)
            .map_or(0, |s| s.cast_soul_flame_timer_ms);
        if flame != 0 {
            if flame <= diff_ms {
                // Delayed cast so the animation is visible.
                self.do_cast_spell_if_can(guid, SOLENOR_SPELL_SOUL_FLAME, CastTarget::SelfCast);
                if let Some(s) = self.solenor_state_mut(guid) {
                    s.cast_soul_flame_timer_ms = 0;
                }
            } else if let Some(s) = self.solenor_state_mut(guid) {
                s.cast_soul_flame_timer_ms -= diff_ms;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.bot_has_aura(guid, SOLENOR_SPELL_SOUL_FLAME)
            && self.bot_has_aura(guid, SOLENOR_SPELL_FROST_TRAP)
        {
            self.cancel_aura(guid, SOLENOR_SPELL_SOUL_FLAME);
        }
        // Multi-threat despawn.
        if self.threat_targets_sorted(guid).len() > 1 {
            self.solenor_demon_despawn(guid, true);
            return;
        }
        let doom_due = {
            let Some(s) = self.solenor_state_mut(guid) else {
                return;
            };
            if s.creeping_doom_timer_ms < diff_ms {
                true
            } else {
                s.creeping_doom_timer_ms -= diff_ms;
                false
            }
        };
        if doom_due {
            self.do_cast_spell_if_can(guid, SOLENOR_SPELL_CREEPING_DOOM, CastTarget::SelfCast);
            if let Some(s) = self.solenor_state_mut(guid) {
                s.creeping_doom_timer_ms = 15_000;
            }
        }
        let fright_due = {
            let Some(s) = self.solenor_state_mut(guid) else {
                return;
            };
            if s.dreadful_fright_timer_ms < diff_ms {
                true
            } else {
                s.dreadful_fright_timer_ms -= diff_ms;
                false
            }
        };
        if fright_due {
            // `GetDistance2d(pUnit) > 5.0` gate.
            let far = match (self.unit_position(guid), self.unit_position(victim)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    dx * dx + dy * dy > 5.0 * 5.0
                }
                _ => false,
            };
            if far
                && self.do_cast_spell_if_can(
                    guid,
                    SOLENOR_SPELL_DREADFUL_FRIGHT,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(15_000, 20_000);
                if let Some(s) = self.solenor_state_mut(guid) {
                    s.dreadful_fright_timer_ms = next;
                }
            }
        }
    }

    // `npc_creeping_doomAI` is stateless : variant
    // `CreepingDoom` carries no payload, no state accessor.

    /// `creeping_doom_damage_taken`.
    #[allow(clippy::unused_self)]
    pub(super) fn creeping_doom_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        // NEEDS-MAP-HELPER: `GetCharmerOrOwner`.
        let _ = (guid, attacker);
    }

    /// `colossus_reset`.
    pub(super) fn colossus_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.colossus_state_mut(guid) {
            s.first_smash = true;
            s.colossal_smash_timer_ms = 60_000;
            s.colossal_smash_emote_timer_ms = 0;
        }
        // Ctor yell-by-entry : said once.
        let said = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Colossus(s)) if s.intro_said),
        );
        if !said {
            let entry = self.object_entry(guid);
            let text = if entry == Some(COLOSSUS_NPC_ASHI) {
                Some(COLOSSUS_TEXT_ASHI)
            } else if entry == Some(COLOSSUS_NPC_REGAL) {
                Some(COLOSSUS_TEXT_REGAL)
            } else if entry == Some(COLOSSUS_NPC_ZORA) {
                Some(COLOSSUS_TEXT_ZORA)
            } else {
                None
            };
            if let Some(text) = text {
                self.do_script_text(text, guid, None, -1);
            }
            if let Some(s) = self.colossus_state_mut(guid) {
                s.intro_said = true;
            }
        }
    }

    fn colossus_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ColossusAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Colossus(s)) => Some(s),
            _ => None,
        })
    }

    /// `colossus_enter_evade`: pre-base
    /// work ONLY (the dispatcher calls reset after).
    pub(super) fn colossus_enter_evade(&mut self, guid: ObjectGuid) {
        self.remove_all_auras(guid);
        // `DeleteThreatList` + `MoveIdle`.
        self.delete_threat_list(guid);
        self.creature_move_idle(guid);
    }

    /// `colossus_update`.
    pub(super) fn colossus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let smash_due = {
            let Some(s) = self.colossus_state_mut(guid) else {
                return;
            };
            if s.colossal_smash_timer_ms < diff_ms {
                true
            } else {
                s.colossal_smash_timer_ms -= diff_ms;
                false
            }
        };
        if smash_due
            && self.do_cast_spell_if_can(guid, COLOSSUS_SPELL_COLOSSAL_SMASH, CastTarget::SelfCast)
        {
            // Smash call.
            self.monster_say_text(
                guid,
                MonsterSayKind::TextEmote,
                "Colossus begins to cast Colossus Smash",
                None,
            );
            if let Some(s) = self.colossus_state_mut(guid) {
                s.colossal_smash_timer_ms = if s.first_smash { 10_000 } else { 60_000 };
                s.colossal_smash_emote_timer_ms = 5000;
                s.first_smash = !s.first_smash;
            }
        }
        let emote_due = {
            let Some(s) = self.colossus_state_mut(guid) else {
                return;
            };
            if s.colossal_smash_emote_timer_ms != 0 && s.colossal_smash_emote_timer_ms < diff_ms {
                s.colossal_smash_emote_timer_ms = 0;
                true
            } else {
                if let Some(s) = self.colossus_state_mut(guid) {
                    s.colossal_smash_emote_timer_ms =
                        s.colossal_smash_emote_timer_ms.saturating_sub(diff_ms);
                }
                false
            }
        };
        if emote_due {
            // Smash follow-through.
            self.monster_say_text(
                guid,
                MonsterSayKind::TextEmote,
                "Colossus lets loose a massive attack",
                None,
            );
        }
        let _ = victim;
    }

    fn larksbane_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GeologistLarksbaneAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::GeologistLarksbane(s)) => Some(s),
            _ => None,
        })
    }

    /// `larksbane_reset`.
    pub(super) fn larksbane_reset(&mut self, guid: ObjectGuid) {
        // `SetFlag(UNIT_NPC_FLAGS, QUESTGIVER | GOSSIP)`: read-modify-write through `UNIT_NPC_FLAGS` (NAGMARA precedent).
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags | LARKSBANE_UNIT_NPC_FLAG_QUESTGIVER | LARKSBANE_UNIT_NPC_FLAG_GOSSIP,
        );
        if let Some(s) = self.larksbane_state_mut(guid) {
            s.curr_action = 0;
            s.next_action_timer_ms = 0;
        }
    }

    /// `larksbane_quest_completed`: quest-reward glue (`QuestComplete_npc_Geologist_Larksbane`).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn larksbane_quest_completed(&mut self, guid: ObjectGuid) {
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags & !(LARKSBANE_UNIT_NPC_FLAG_QUESTGIVER | LARKSBANE_UNIT_NPC_FLAG_GOSSIP),
        );
        // `SummonGameObject(GO_GLYPHED_CRYSTAL, ...)` x3 ;
        // crystal `Use` / `Delete` in actions 2/27 (/866-871)
        // stay remainders (no creature-Use GO helper).
        for (i, pose) in LARKSBANE_CRYSTAL_POSES.iter().enumerate() {
            if let Some(crystal) = self.summon_gameobject(
                guid,
                LARKSBANE_GO_GLYPHED_CRYSTAL,
                Position::new(pose.0, pose.1, pose.2, pose.3),
                [0.0, 0.0, pose.4, pose.5],
                0,
                false,
            ) {
                if let Some(s) = self.larksbane_state_mut(guid)
                    && let Some(slot) = s.crystal_guids.get_mut(i)
                {
                    *slot = crystal;
                }
            }
        }
        if let Some(s) = self.larksbane_state_mut(guid) {
            s.curr_action = 1;
            s.next_action_timer_ms = 4000;
        }
    }

    /// `larksbane_do_action`
    ///.
    #[allow(clippy::too_many_lines)] // Scene transcription
    #[allow(unused_assignments)]
    fn larksbane_do_action(&mut self, guid: ObjectGuid) {
        let action = self.larksbane_state_mut(guid).map_or(0, |s| s.curr_action);
        let mut next = 4000;
        match action {
            1 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_762, guid, None, -1);
                next = 4000;
            }
            2 => {
                // NEEDS-MAP-HELPER: crystal `Use`.
                next = 5000;
            }
            3 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_829, guid, None, -1);
                next = 7000;
            }
            4 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_830, guid, None, -1);
                next = 11_000;
            }
            5 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_831, guid, None, -1);
                next = 9000;
            }
            6 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_832, guid, None, -1);
                next = 11_000;
            }
            7 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_833, guid, None, -1);
                next = 11_000;
            }
            8 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_EXCLAMATION);
                self.do_script_text(10_836, guid, None, -1);
                next = 9000;
            }
            9 => {
                self.do_script_text(10_837, guid, None, -1);
                next = 3000;
            }
            10 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_838, guid, None, -1);
                next = 4000;
            }
            11 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_839, guid, None, -1);
                next = 12_000;
            }
            12 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_EXCLAMATION);
                self.do_script_text(10_840, guid, None, -1);
                next = 9000;
            }
            13 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_841, guid, None, -1);
                next = 9000;
            }
            14 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_842, guid, None, -1);
                next = 12_000;
            }
            15 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_843, guid, None, -1);
                next = 12_000;
            }
            16 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_844, guid, None, -1);
                next = 12_000;
            }
            17 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_845, guid, None, -1);
                next = 12_000;
            }
            18 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_846, guid, None, -1);
                next = 12_000;
            }
            19 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_847, guid, None, -1);
                next = 9000;
            }
            20 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_848, guid, None, -1);
                next = 9000;
            }
            21 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_849, guid, None, -1);
                next = 3000;
            }
            22 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_850, guid, None, -1);
                next = 12_000;
            }
            23 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_851, guid, None, -1);
                next = 9000;
            }
            24 => {
                self.handle_emote_command(guid, LARKSBANE_EMOTE_TALK);
                self.do_script_text(10_852, guid, None, -1);
                next = 3000;
            }
            25 => {
                if let Some(baristolth) =
                    self.nearest_creature_with_entry(guid, LARKSBANE_NPC_BARISTOLTH, 50.0)
                {
                    self.do_script_text(10_853, baristolth, None, -1);
                }
                next = 4000;
            }
            26 => {
                if let Some(baristolth) =
                    self.nearest_creature_with_entry(guid, LARKSBANE_NPC_BARISTOLTH, 50.0)
                {
                    self.do_script_text(10_854, baristolth, None, -1);
                }
                next = 5000;
            }
            27 => {
                // NEEDS-MAP-HELPER: crystal `Delete`.
                next = 5000;
            }
            28 => {
                let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    flags | LARKSBANE_UNIT_NPC_FLAG_QUESTGIVER | LARKSBANE_UNIT_NPC_FLAG_GOSSIP,
                );
                if let Some(s) = self.larksbane_state_mut(guid) {
                    s.curr_action = 0;
                    s.next_action_timer_ms = 0;
                }
                return;
            }
            _ => {
                next = 4000;
            }
        }
        if let Some(s) = self.larksbane_state_mut(guid) {
            s.next_action_timer_ms = next;
            s.curr_action = s.curr_action.wrapping_add(1);
        }
    }

    /// `larksbane_update`.
    pub(super) fn larksbane_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let action = self.larksbane_state_mut(guid).map_or(0, |s| s.curr_action);
        if action == 0 {
            return;
        }
        let due = {
            let Some(s) = self.larksbane_state_mut(guid) else {
                return;
            };
            if s.next_action_timer_ms < diff_ms {
                true
            } else {
                s.next_action_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.larksbane_do_action(guid);
        }
    }

    fn romankhan_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EmissaryRomankhanAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::EmissaryRomankhan(s)) => Some(s),
            _ => None,
        })
    }

    /// `romankhan_reset`.
    pub(super) fn romankhan_reset(&mut self, guid: ObjectGuid) {
        let wilt = self.rng.urand(3000, 5000);
        let shock = self.rng.urand(8000, 12_000);
        // `SetPower(POWER_MANA, 0)` (`silithus.cpp:953`) via the S6
        // power write; `ClearCreatureState(CSTATE_REGEN_MANA)` has no
        // Rust creature-state counterpart (narrowed, stays open).
        self.unit_set_power(guid, mangos_spells::defines::power::MANA, 0);
        if let Some(s) = self.romankhan_state_mut(guid) {
            s.wilt_timer_ms = wilt;
            s.shock_timer_ms = shock;
            s.sanity_timer_ms = 1;
            s.check_player_timer_ms = 1000;
            s.need_check = false;
            s.player_guids.fill(ObjectGuid::EMPTY);
        }
    }

    /// `romankhan_aggro`.
    #[allow(clippy::unused_self)]
    pub(super) fn romankhan_aggro(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {
        // NEEDS-MAP-HELPER: `AddCreatureState(CSTATE_REGEN_MANA)`.
    }

    /// `romankhan_spell_hit_target`.
    pub(super) fn romankhan_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if !target.is_player() {
            return;
        }
        if spell_id != ROMANKHAN_SPELL_WILT
            && spell_id != ROMANKHAN_SPELL_SUFFERING_OF_SANITY
            && spell_id != ROMANKHAN_SPELL_SYSTEM_SHOCK
        {
            return;
        }
        if let Some(s) = self.romankhan_state_mut(guid) {
            if s.player_guids.contains(&target) {
                return;
            }
            if let Some(slot) = s.player_guids.iter_mut().find(|g| g.is_empty()) {
                *slot = target;
            }
            s.need_check = true;
        }
    }

    /// `romankhan_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn romankhan_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = victim;
        let shock_due = {
            let Some(s) = self.romankhan_state_mut(guid) else {
                return;
            };
            if s.shock_timer_ms < diff_ms {
                true
            } else {
                s.shock_timer_ms -= diff_ms;
                false
            }
        };
        if shock_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) =
                self.select_attacking_target(guid, 0, 0, ROMANKHAN_SELECT_FLAG_NO_TOTEM)
            {
                if target.is_player() {
                    if self.do_cast_spell_if_can(
                        guid,
                        ROMANKHAN_SPELL_SYSTEM_SHOCK,
                        CastTarget::Unit(target),
                    ) {
                        let next = self.rng.urand(6000, 10_000);
                        if let Some(s) = self.romankhan_state_mut(guid) {
                            s.shock_timer_ms = next;
                        }
                    }
                } else if let Some(s) = self.romankhan_state_mut(guid) {
                    s.shock_timer_ms = 1000;
                }
            }
        }
        let wilt_due = {
            let Some(s) = self.romankhan_state_mut(guid) else {
                return;
            };
            if s.wilt_timer_ms < diff_ms {
                true
            } else {
                s.wilt_timer_ms -= diff_ms;
                false
            }
        };
        if wilt_due {
            if let Some(s) = self.romankhan_state_mut(guid) {
                s.player_guids.fill(ObjectGuid::EMPTY);
            }
            if self.do_cast_spell_if_can(guid, ROMANKHAN_SPELL_WILT, CastTarget::SelfCast) {
                let next = self.rng.urand(3000, 5000);
                if let Some(s) = self.romankhan_state_mut(guid) {
                    s.wilt_timer_ms = next;
                }
            }
        }
        // Mana-gated sanity cast (`silithus.cpp:1016-1024`): the
        // percent gate rides `unit_mana_percent`, the reset
        // `SetPower` (`:953`).
        let sanity_due = {
            let Some(s) = self.romankhan_state_mut(guid) else {
                return;
            };
            if s.sanity_timer_ms < diff_ms {
                true
            } else {
                s.sanity_timer_ms -= diff_ms;
                false
            }
        };
        if sanity_due {
            // `GetManaPercent == 100.0` gate (`silithus.cpp:1016`)
            // via the S6 mana-percent read. Exact comparison mirrors
            // the oracle (no epsilon); arm order mirrors it too.
            #[allow(clippy::float_cmp)]
            if self.unit_mana_percent(guid) == 100.0 {
                if let Some(s) = self.romankhan_state_mut(guid) {
                    s.player_guids.fill(ObjectGuid::EMPTY);
                }
                if self.do_cast_spell_if_can(
                    guid,
                    ROMANKHAN_SPELL_SUFFERING_OF_SANITY,
                    CastTarget::SelfCast,
                ) {
                    if let Some(s) = self.romankhan_state_mut(guid) {
                        s.sanity_timer_ms = 1000;
                    }
                }
            } else if let Some(s) = self.romankhan_state_mut(guid) {
                s.sanity_timer_ms = 1;
            }
        }
        if !self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::EmissaryRomankhan(s)) if s.need_check),
        ) {
            return;
        }
        let check_due = {
            let Some(s) = self.romankhan_state_mut(guid) else {
                return;
            };
            if s.check_player_timer_ms < diff_ms {
                true
            } else {
                s.check_player_timer_ms -= diff_ms;
                false
            }
        };
        if !check_due {
            return;
        }
        let tracked: Vec<ObjectGuid> = self
            .romankhan_state_mut(guid)
            .map(|s| s.player_guids.to_vec())
            .unwrap_or_default();
        for tracked_guid in tracked {
            if tracked_guid.is_empty() {
                continue;
            }
            // `GetMap()->GetUnit(guid)` (`silithus.cpp:1043`) via
            // the S6 typed lookup; the tracked guids are players,
            // so the player arm is the live one.
            if self.lookup_unit(tracked_guid).is_none() {
                continue;
            }
            self.enter_combat(tracked_guid, guid);
            if !self.unit_is_alive(tracked_guid) {
                // +2% mana per death, capped at max
                // (`silithus.cpp:1050-1052`); f64 keeps the 2%
                // exact where f32 would round.
                let curr = f64::from(self.unit_power(guid, mangos_spells::defines::power::MANA));
                let max = f64::from(self.unit_max_power(guid, mangos_spells::defines::power::MANA));
                self.unit_set_power(
                    guid,
                    mangos_spells::defines::power::MANA,
                    (curr + max * 0.02).min(max) as u32,
                );
                if let Some(s) = self.romankhan_state_mut(guid) {
                    if let Some(slot) = s.player_guids.iter_mut().find(|g| **g == tracked_guid) {
                        *slot = ObjectGuid::EMPTY;
                    }
                }
            }
        }
        if let Some(s) = self.romankhan_state_mut(guid) {
            s.need_check = false;
            s.check_player_timer_ms = 1000;
        }
    }

    fn anachronos_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AnachronosAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Anachronos(s)) => Some(s),
            _ => None,
        })
    }

    /// `anachronos_reset`.
    pub(super) fn anachronos_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.anachronos_state_mut(guid) {
            s.event_timer_ms = 0;
            s.event_stage = 0;
            s.fandral_guid = ObjectGuid::EMPTY;
            s.merithra_guid = ObjectGuid::EMPTY;
            s.caelestrasz_guid = ObjectGuid::EMPTY;
            s.arygos_guid = ObjectGuid::EMPTY;
            s.player_guid = ObjectGuid::EMPTY;
            s.trigger_guid = ObjectGuid::EMPTY;
            s.aq_open = true;
        }
        // `SetRespawnDelay(DAY)` + `SetFlag(UNIT_FIELD_FLAGS,
        // UNIT_FLAG_SPAWNING)`.
        self.set_creature_respawn_delay(guid, 86_400);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | ANACHRONOS_UNIT_FLAG_SPAWNING,
        );
    }

    /// `anachronos_begin_scene`: quest glue (`QuestAcceptGO_crystalline_tear`+).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn anachronos_begin_scene(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.anachronos_state_mut(guid) {
            s.event_timer_ms = 100;
        }
    }

    /// `anachronos_abort_scene`.
    fn anachronos_abort_scene(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.anachronos_state_mut(guid) {
            s.event_stage = 0;
            s.event_timer_ms = 0;
        }
        self.anachronos_unsummon_army(guid);
        let guids = self
            .anachronos_state_mut(guid)
            .map_or([ObjectGuid::EMPTY; 4], |s| {
                [
                    s.fandral_guid,
                    s.merithra_guid,
                    s.caelestrasz_guid,
                    s.arygos_guid,
                ]
            });
        for g in guids {
            if self.creatures.contains_key(&g) {
                self.despawn_creature_now(g, 0);
            }
        }
        let barrier = self.nearest_gameobject_with_entry(guid, ANACHRONOS_GO_AQ_BARRIER, 200.0);
        let runes = self.nearest_gameobject_with_entry(guid, ANACHRONOS_GO_AQ_GATE_RUNES, 200.0);
        let roots = self.nearest_gameobject_with_entry(guid, ANACHRONOS_GO_AQ_GATE_ROOTS, 200.0);
        self.anachronos_animate_gate(guid, barrier, ANACHRONOS_AQ_CLOSE_QUIETLY);
        self.anachronos_animate_gate(guid, runes, ANACHRONOS_AQ_CLOSE_QUIETLY);
        self.anachronos_animate_gate(guid, roots, ANACHRONOS_AQ_CLOSE_QUIETLY);
        // `SetVisibility(VISIBILITY_OFF)` is subsumed by the
        // immediate despawn below (both end client-invisible; the
        // 900s `ForcedDespawn(SCENE_BLOCK_TIME)` delay has no
        // helper — NEEDS-MAP-HELPER timed arm).
        self.despawn_creature_now(guid, 0);
    }

    /// `anachronos_just_died`.
    pub(super) fn anachronos_just_died(&mut self, guid: ObjectGuid) {
        self.anachronos_abort_scene(guid);
    }

    /// `anachronos_setup_gate`.
    fn anachronos_setup_gate(&mut self, guid: ObjectGuid, phase: u32) {
        // `AQ_OPEN_IF_CLOSED` re-resolves the gate GOs ;
        // other phases reuse the last resolution.
        let barrier = self.nearest_gameobject_with_entry(guid, ANACHRONOS_GO_AQ_BARRIER, 200.0);
        let runes = self.nearest_gameobject_with_entry(guid, ANACHRONOS_GO_AQ_GATE_RUNES, 200.0);
        let roots = self.nearest_gameobject_with_entry(guid, ANACHRONOS_GO_AQ_GATE_ROOTS, 200.0);
        self.anachronos_animate_gate(guid, barrier, phase);
        self.anachronos_animate_gate(guid, runes, phase);
        self.anachronos_animate_gate(guid, roots, phase);
        let _ = phase;
    }

    /// `anachronos_animate_gate`.
    #[allow(clippy::match_same_arms)]
    #[allow(dead_code)] // NO-DISPATCHER-YET
    #[allow(clippy::self_only_used_in_recursion)]
    fn anachronos_animate_gate(&mut self, guid: ObjectGuid, go: Option<ObjectGuid>, phase: u32) {
        let Some(go) = go else {
            return;
        };
        match phase {
            ANACHRONOS_AQ_OPEN_IF_CLOSED => {
                // NEEDS-MAP-HELPER: go-state-ready gate;
                // on success set active + invisible
                // and set `aq_open = false`.
                let _ = (guid, go);
            }
            ANACHRONOS_AQ_PREPARE_CLOSE => {
                // NEEDS-MAP-HELPER: `SetVisible(true)`.
            }
            ANACHRONOS_AQ_CLOSE => {
                // NEEDS-MAP-HELPER: `ResetDoorOrButton` +
                // `SetGoState(GO_STATE_READY)`.
            }
            ANACHRONOS_AQ_CLOSE_QUIETLY => {
                // NEEDS-MAP-HELPER: `SetVisible(false)` + CLOSE +
                // `SetVisible(true)`.
                self.anachronos_animate_gate(guid, Some(go), ANACHRONOS_AQ_CLOSE);
            }
            ANACHRONOS_AQ_RESET => {
                // Version gate reset : GO-state
                // restore + visibility flicker gated on the aq-open
                // flag. No GO-state/visibility writer on `Map`
                // (the AQ lane owns this arm); the cited
                // entry-gated flag write matches no line in
                // this range, so nothing is implemented for it.
            }
            _ => {}
        }
    }

    /// `anachronos_do_summon_dragons`
    ///.
    fn anachronos_do_summon_dragons(&mut self, guid: ObjectGuid) {
        for d in ANACHRONOS_DRAGONS {
            self.summon_creature(
                d.0,
                Position::new(d.1, d.2, d.3, d.4),
                guid,
                ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN,
                0,
            );
        }
    }

    /// `anachronos_do_summon_warriors`
    ///.
    fn anachronos_do_summon_warriors(&mut self, guid: ObjectGuid) {
        // `get_random_point(anchor, 20.0)` (/1383).
        let anchor = ANACHRONOS_CONQUERORS[1];
        for _ in 0..ANACHRONOS_MAX_KALDOREI {
            let dest = self
                .random_point(Position::new(anchor.0, anchor.1, anchor.2, 0.0), 20.0)
                .unwrap_or(Position::new(anchor.0, anchor.1, anchor.2, 0.0));
            self.summon_creature(
                ANACHRONOS_NPC_KALDOREI,
                dest,
                guid,
                ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN,
                0,
            );
        }
        for _ in 0..ANACHRONOS_MAX_QIRAJI {
            let dest = self
                .random_point(Position::new(anchor.0, anchor.1, anchor.2, 0.0), 20.0)
                .unwrap_or(Position::new(anchor.0, anchor.1, anchor.2, 0.0));
            self.summon_creature(
                ANACHRONOS_NPC_WASP,
                dest,
                guid,
                ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN,
                0,
            );
            let dest = self
                .random_point(Position::new(anchor.0, anchor.1, anchor.2, 0.0), 20.0)
                .unwrap_or(Position::new(anchor.0, anchor.1, anchor.2, 0.0));
            self.summon_creature(
                ANACHRONOS_NPC_DRONE,
                dest,
                guid,
                ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN,
                0,
            );
            let dest = self
                .random_point(Position::new(anchor.0, anchor.1, anchor.2, 0.0), 20.0)
                .unwrap_or(Position::new(anchor.0, anchor.1, anchor.2, 0.0));
            self.summon_creature(
                ANACHRONOS_NPC_TANK,
                dest,
                guid,
                ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN,
                0,
            );
        }
        for c in ANACHRONOS_CONQUERORS {
            self.summon_creature(
                ANACHRONOS_NPC_CONQUEROR,
                Position::new(c.0, c.1, c.2, 0.0),
                guid,
                ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN,
                0,
            );
        }
    }

    /// `anachronos_unsummon_army`
    ///.
    fn anachronos_unsummon_army(&mut self, guid: ObjectGuid) {
        let guids = self
            .anachronos_state_mut(guid)
            .map(|s| s.qiraji_warrior_guids.clone())
            .unwrap_or_default();
        for g in guids {
            if self.creatures.contains_key(&g) {
                // NEEDS-MAP-HELPER: `DisappearAndDie` corpse removal.
                self.despawn_creature_now(g, 0);
            }
        }
    }

    /// `anachronos_add_kaldorei_threat`
    ///.
    fn anachronos_add_kaldorei_threat(&mut self, guid: ObjectGuid, npc: ObjectGuid) {
        let guids = self
            .anachronos_state_mut(guid)
            .map(|s| s.qiraji_warrior_guids.clone())
            .unwrap_or_default();
        for g in guids {
            if self.object_entry(g) == Some(ANACHRONOS_NPC_KALDOREI) {
                self.add_threat(g, npc, 100.0);
            }
        }
    }

    /// `anachronos_just_summoned`
    ///.
    pub(super) fn anachronos_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        let entry = self.object_entry(summoned);
        match entry {
            Some(ANACHRONOS_NPC_FANDRAL) => {
                if let Some(s) = self.anachronos_state_mut(guid) {
                    s.fandral_guid = summoned;
                }
            }
            Some(ANACHRONOS_NPC_MERITHRA) => {
                if let Some(s) = self.anachronos_state_mut(guid) {
                    s.merithra_guid = summoned;
                }
                // Npc-flags clear.
                let _ = self.object_set_field(summoned, u32::from(offsets::UNIT_NPC_FLAGS), 0);
            }
            Some(ANACHRONOS_NPC_CAELESTRASZ) => {
                if let Some(s) = self.anachronos_state_mut(guid) {
                    s.caelestrasz_guid = summoned;
                }
                // Npc-flags clear.
                let _ = self.object_set_field(summoned, u32::from(offsets::UNIT_NPC_FLAGS), 0);
            }
            Some(ANACHRONOS_NPC_ARYGOS) => {
                if let Some(s) = self.anachronos_state_mut(guid) {
                    s.arygos_guid = summoned;
                }
                // Npc-flags clear.
                let _ = self.object_set_field(summoned, u32::from(offsets::UNIT_NPC_FLAGS), 0);
            }
            Some(
                ANACHRONOS_NPC_CONQUEROR
                | ANACHRONOS_NPC_WASP
                | ANACHRONOS_NPC_DRONE
                | ANACHRONOS_NPC_TANK,
            ) => {
                // `set_faction_template_id(14)`.
                let _ = self.object_set_field(
                    summoned,
                    u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                    14,
                );
                if let Some(s) = self.anachronos_state_mut(guid) {
                    s.qiraji_warrior_guids.push(summoned);
                }
                self.anachronos_add_kaldorei_threat(guid, summoned);
                if let Some(target) =
                    self.nearest_creature_with_entry(summoned, ANACHRONOS_NPC_KALDOREI, 40.0)
                {
                    self.add_threat(summoned, target, 100.0);
                    // `MoveChase(target)` on self.
                    self.creature_move_chase(guid, target, 0.0, 0.0);
                    self.attack_start(summoned, target);
                    self.add_threat(target, summoned, 100.0);
                    // `MoveChase(summoned)` on the kaldorei.
                    self.creature_move_chase(target, summoned, 0.0, 0.0);
                    self.attack_start(target, summoned);
                }
                // Untouchable summon.
                let _ = self.object_add_flag(
                    summoned,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    ANACHRONOS_UNIT_FLAG_IMMUNE_TO_NPC,
                );
            }
            Some(ANACHRONOS_NPC_KALDOREI) => {
                // `set_faction_template_id(1608)`.
                let _ = self.object_set_field(
                    summoned,
                    u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                    1608,
                );
                if let Some(s) = self.anachronos_state_mut(guid) {
                    s.qiraji_warrior_guids.push(summoned);
                }
            }
            _ => {}
        }
        // `SetRespawnDelay(DAY)`.
        self.set_creature_respawn_delay(guid, 86_400);
    }

    /// `anachronos_do_time_stop_army`
    ///.
    fn anachronos_do_time_stop_army(&mut self, guid: ObjectGuid) {
        let guids = self
            .anachronos_state_mut(guid)
            .map(|s| s.qiraji_warrior_guids.clone())
            .unwrap_or_default();
        // `GetMap()->GetCreature(guid)` null-skip (`silithus.cpp:1496`):
        // the kind gate rides the S6 typed lookup.
        let guids: Vec<ObjectGuid> = guids
            .into_iter()
            .filter(|g| self.lookup_creature(*g).is_some())
            .collect();
        for g in guids {
            // `CastSpell(pTemp, 25171)` until time stop.
            let _ = self.cast_spell(
                g,
                ANACHRONOS_SPELL_TIME_STOP_AURA,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        // NEEDS-MAP-HELPER: per-warrior motion stop + master clear
        // before the time-stop cast ; the
        // cast above is implemented (motion seam). No flag
        // write exists in the cited range, so none is
        // implemented.
    }

    /// `anachronos_do_cast_trigger_spell_on_enemies`
    ///.
    fn anachronos_do_cast_trigger_spell_on_enemies(&mut self, guid: ObjectGuid, spell: u32) {
        let guids = self
            .anachronos_state_mut(guid)
            .map(|s| s.qiraji_warrior_guids.clone())
            .unwrap_or_default();
        for g in guids {
            if self.object_entry(g) != Some(ANACHRONOS_NPC_KALDOREI) {
                continue;
            }
            // `DoCastSpellIfCan(pTemp, spell, CF_TRIGGERED)`.
            let _ = self.cast_spell(
                g,
                spell,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            // NEEDS-MAP-HELPER: `RemoveAllAttackers`.
            for g2 in self
                .anachronos_state_mut(guid)
                .map(|s| s.qiraji_warrior_guids.clone())
                .unwrap_or_default()
            {
                if self.object_entry(g2) != Some(ANACHRONOS_NPC_KALDOREI) {
                    self.add_threat(g2, g, 100.0);
                }
            }
        }
    }

    /// `anachronos_movement_inform`.
    pub(super) fn anachronos_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `POINT_MOTION_TYPE`.
        let timer = match point_id {
            ANACHRONOS_POINT_EXIT => 10_000,
            ANACHRONOS_POINT_SCEPTER_2 => 5000,
            ANACHRONOS_POINT_SCEPTER_1 => 3000,
            _ => return,
        };
        if let Some(s) = self.anachronos_state_mut(guid) {
            s.event_timer_ms = timer;
        }
    }

    /// `anachronos_summoned_movement_inform`
    ///.
    pub(super) fn anachronos_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        summoned: ObjectGuid,
        point_id: u32,
    ) {
        // Gates on `POINT_MOTION_TYPE`.
        let opts = ANACHRONOS_MOVE_PATHFINDING | ANACHRONOS_MOVE_RUN_MODE;
        match point_id {
            ANACHRONOS_POINT_DRAGON_ATTACK => {
                // Walk on.
                self.set_walk(summoned, true);
                let dest = self.object_position(summoned).unwrap_or_default();
                self.creature_move_point(summoned, 1, dest, opts, 0.0, 0.0);
            }
            ANACHRONOS_POINT_EXIT => {
                self.do_cast_spell_if_can(summoned, ANACHRONOS_SPELL_HOVER, CastTarget::SelfCast);
                if let Some(s) = self.anachronos_state_mut(guid) {
                    s.event_timer_ms = 12_000;
                }
            }
            _ => {}
        }
    }

    /// `anachronos_update`.
    /// Head is `m_uiEventTimer <= uiDiff` with `++m_uiEventStage` after
    /// the switch (/1997-1999).
    pub(super) fn anachronos_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let timer = self
            .anachronos_state_mut(guid)
            .map_or(0, |s| s.event_timer_ms);
        if timer == 0 {
            return;
        }
        if timer > diff_ms {
            if let Some(s) = self.anachronos_state_mut(guid) {
                s.event_timer_ms -= diff_ms;
            }
            return;
        }
        let mut next = 2000;
        self.anachronos_event_stage(guid, &mut next);
        if let Some(s) = self.anachronos_state_mut(guid) {
            s.event_timer_ms = next;
            s.event_stage = s.event_stage.wrapping_add(1);
        }
    }

    /// Event-machine stages 0-19.
    #[allow(clippy::too_many_lines)] // Scene transcription
    fn anachronos_event_stage(&mut self, guid: ObjectGuid, next: &mut u32) {
        let phase = self.anachronos_state_mut(guid).map_or(0, |s| s.event_stage);
        let fandral = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.fandral_guid);
        let merithra = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.merithra_guid);
        let caelestrasz = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.caelestrasz_guid);
        let arygos = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.arygos_guid);
        let player = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
        let opts = ANACHRONOS_MOVE_PATHFINDING | ANACHRONOS_MOVE_RUN_MODE;
        match phase {
            0 => {
                self.anachronos_do_summon_dragons(guid);
                *next = 2000;
            }
            1 => {
                let m = ANACHRONOS_MOVEMENT[0];
                self.creature_move_point(
                    guid,
                    0,
                    Position::new(m.0, m.1, m.2, 0.0),
                    opts,
                    0.0,
                    0.0,
                );
                if self.creatures.contains_key(&fandral) {
                    self.do_script_text(ANACHRONOS_SAY_INTRO_1, fandral, None, -1);
                }
                *next = 4000;
            }
            2 => {
                if self.creatures.contains_key(&fandral) {
                    self.handle_emote_command(fandral, ANACHRONOS_EMOTE_SHOUT);
                    self.do_script_text(ANACHRONOS_SAY_FANDRAL_INTRO_2, fandral, None, -1);
                }
                *next = 11_000;
            }
            3 => {
                if self.creatures.contains_key(&merithra) {
                    self.do_script_text(ANACHRONOS_SAY_MERITHRA_INTRO_3, merithra, None, -1);
                }
                *next = 13_000;
            }
            4 => {
                self.do_script_text(ANACHRONOS_SAY_INTRO_1, guid, None, -1);
                *next = 11_000;
            }
            5 => {
                if self.creatures.contains_key(&arygos) {
                    self.do_script_text(ANACHRONOS_EMOTE_ARYGOS_NOD, arygos, None, -1);
                }
                if self.creatures.contains_key(&caelestrasz) {
                    self.do_script_text(ANACHRONOS_SAY_CAELESTRASZ_INTRO_4, caelestrasz, None, -1);
                }
                *next = 11_000;
            }
            6 => {
                if self.creatures.contains_key(&merithra) {
                    self.do_script_text(ANACHRONOS_EMOTE_MERITHRA_GLANCE, merithra, None, -1);
                    self.do_script_text(ANACHRONOS_SAY_MERITHRA_INTRO_5, merithra, None, -1);
                }
                *next = 6000;
            }
            7 => {
                // Walk off on the three dragons.
                for d in [fandral, caelestrasz, arygos] {
                    self.set_walk(d, false);
                }
                let m = ANACHRONOS_MOVEMENT[1];
                let dest = Position::new(m.0, m.1, m.2, 0.0);
                self.creature_move_point(guid, 1, dest, opts, 0.0, 0.0);
                for d in [fandral, caelestrasz, arygos] {
                    if self.creatures.contains_key(&d) {
                        let m = ANACHRONOS_MOVEMENT[1];
                        self.creature_move_point(
                            d,
                            1,
                            Position::new(m.0, m.1, m.2, 0.0),
                            opts,
                            0.0,
                            0.0,
                        );
                    }
                }
                if self.creatures.contains_key(&merithra) {
                    self.do_cast_spell_if_can(
                        merithra,
                        ANACHRONOS_SPELL_MERITHRA_WAKE,
                        CastTarget::SelfCast,
                    );
                }
                // NOTE: `GetMotionMaster->Clear`
                // via `SummonedMovementInform`) has no unambiguous target
                // in this stage — the walk-off case issues its
                // `MovePoint`s with no preceding clear, so a clear here
                // would cancel the moves issued above. No port; named
                // remainder for the Anachronos lane owner.
                *next = 2000;
            }
            8 => {
                *next = 2000;
            }
            9 => {
                if self.creatures.contains_key(&merithra) {
                    self.do_cast_spell_if_can(
                        merithra,
                        ANACHRONOS_SPELL_HOVER,
                        CastTarget::SelfCast,
                    );
                }
                *next = 2000;
            }
            10 => {
                if self.creatures.contains_key(&merithra) {
                    self.do_script_text(ANACHRONOS_SAY_MERITHRA_ATTACK_1, merithra, None, -1);
                }
                *next = 2000;
            }
            11 => {
                self.anachronos_do_summon_warriors(guid);
                *next = 13_000;
            }
            12 => {
                if self.creatures.contains_key(&arygos) {
                    self.do_script_text(ANACHRONOS_SAY_ARYGOS_ATTACK_2, arygos, None, -1);
                }
                *next = 9000;
            }
            13 => {
                if self.creatures.contains_key(&arygos) {
                    self.do_script_text(ANACHRONOS_SAY_ARYGOS_ATTACK_3, arygos, None, -1);
                }
                if self.creatures.contains_key(&caelestrasz) {
                    self.do_script_text(ANACHRONOS_SAY_CAELESTRASZ_ATTACK_4, caelestrasz, None, -1);
                }
                *next = 14_000;
            }
            14 => {
                if self.creatures.contains_key(&caelestrasz) {
                    self.do_script_text(ANACHRONOS_SAY_CAELESTRASZ_ATTACK_5, caelestrasz, None, -1);
                }
                *next = 5000;
            }
            15 => {
                self.anachronos_do_time_stop_army(guid);
                self.do_script_text(ANACHRONOS_SAY_SEAL_1, guid, None, -1);
                *next = 4000;
            }
            16 => {
                self.anachronos_do_cast_trigger_spell_on_enemies(guid, ANACHRONOS_SPELL_TIME_STOP);
                *next = 5000;
            }
            17 => {
                if self.creatures.contains_key(&fandral) {
                    self.do_script_text(ANACHRONOS_SAY_FANDRAL_SEAL_2, fandral, None, -1);
                }
                self.do_script_text(ANACHRONOS_SAY_SEAL_1, guid, None, -1);
                *next = 13_000;
            }
            18 => {
                self.anachronos_do_cast_trigger_spell_on_enemies(
                    guid,
                    ANACHRONOS_SPELL_GLYPH_OF_WARDING,
                );
                *next = 4000;
            }
            19 => {
                if let Some(go) =
                    self.nearest_gameobject_with_entry(guid, ANACHRONOS_GO_MERITHRA_WAKE, 30.0)
                {
                    self.use_door(go);
                }
                *next = 1000;
            }
            _ => {
                self.anachronos_event_stage_late(guid, phase, next);
            }
        }
        let _ = player;
    }

    /// Event-machine stages 20-54.
    #[allow(clippy::too_many_lines)] // Scene transcription
    fn anachronos_event_stage_late(&mut self, guid: ObjectGuid, phase: u32, next: &mut u32) {
        let fandral = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.fandral_guid);
        let merithra = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.merithra_guid);
        let caelestrasz = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.caelestrasz_guid);
        let arygos = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.arygos_guid);
        let player = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
        let trigger = self
            .anachronos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.trigger_guid);
        let opts = ANACHRONOS_MOVE_PATHFINDING | ANACHRONOS_MOVE_RUN_MODE;
        match phase {
            20 => {
                if self.creatures.contains_key(&caelestrasz) {
                    self.do_cast_spell_if_can(
                        caelestrasz,
                        ANACHRONOS_SPELL_MOLTEN_RAIN,
                        CastTarget::SelfCast,
                    );
                }
                *next = 12_000;
            }
            21 => {
                self.anachronos_do_cast_trigger_spell_on_enemies(
                    guid,
                    ANACHRONOS_SPELL_PRISMATIC_BARRIER,
                );
                if self.creatures.contains_key(&arygos) {
                    self.do_cast_spell_if_can(
                        arygos,
                        ANACHRONOS_SPELL_ARYGOS_VENGEANCE,
                        CastTarget::SelfCast,
                    );
                }
                *next = 9000;
            }
            22 => {
                self.anachronos_do_cast_trigger_spell_on_enemies(
                    guid,
                    ANACHRONOS_SPELL_GLYPH_OF_WARDING,
                );
                // NEEDS-MAP-HELPER: `DoCastTriggerSpellOnEnemies(
                // SPELL_MOLTEN_RAIN_VISUAL)` was followed by the damage gate:
                // implemented trigger below.
                self.anachronos_do_cast_trigger_spell_on_enemies(
                    guid,
                    ANACHRONOS_SPELL_MOLTEN_RAIN_VISUAL,
                );
                *next = 6000;
            }
            23 => {
                self.anachronos_do_cast_trigger_spell_on_enemies(
                    guid,
                    ANACHRONOS_SPELL_MOLTEN_RAIN_DAMAGE,
                );
                self.do_script_text(ANACHRONOS_SAY_SEAL_3, guid, None, -1);
                *next = 10_000;
            }
            24 => {
                self.anachronos_do_cast_trigger_spell_on_enemies(
                    guid,
                    ANACHRONOS_SPELL_GLYPH_OF_WARDING,
                );
                *next = 10_000;
            }
            25 => {
                if self.creatures.contains_key(&merithra) {
                    self.do_script_text(ANACHRONOS_SAY_SEAL_4, merithra, None, -1);
                }
                *next = 4000;
            }
            26 => {
                self.do_script_text(ANACHRONOS_SAY_SEAL_5, guid, None, -1);
                *next = 8000;
            }
            27 => {
                if self.creatures.contains_key(&fandral) {
                    self.do_script_text(ANACHRONOS_SAY_FANDRAL_SEAL_6, fandral, None, -1);
                }
                self.do_script_text(ANACHRONOS_EMOTE_FANDRAL_EXHAUSTED, fandral, None, -1);
                *next = 9000;
            }
            28 => {
                if self.creatures.contains_key(&fandral) {
                    self.do_cast_spell_if_can(
                        fandral,
                        ANACHRONOS_SPELL_CALL_ANCIENTS,
                        CastTarget::SelfCast,
                    );
                }
                *next = 5000;
            }
            29 => {
                self.do_script_text(ANACHRONOS_SAY_EPILOGUE_1, guid, None, -1);
                *next = 9000;
            }
            30 => {
                self.anachronos_unsummon_army(guid);
                self.do_script_text(ANACHRONOS_SAY_EPILOGUE_2, guid, None, -1);
                *next = 4000;
            }
            31 => {
                self.anachronos_setup_gate(guid, ANACHRONOS_AQ_PREPARE_CLOSE);
                *next = 4000;
            }
            32 => {
                if self.creatures.contains_key(&merithra) {
                    self.do_cast_spell_if_can(
                        merithra,
                        ANACHRONOS_SPELL_HOVER,
                        CastTarget::SelfCast,
                    );
                }
                *next = 2000;
            }
            33 => {
                if self.creatures.contains_key(&merithra) {
                    self.handle_emote_command(merithra, ANACHRONOS_EMOTE_LIFTOFF);
                }
                if self.creatures.contains_key(&arygos) {
                    self.handle_emote_command(arygos, ANACHRONOS_EMOTE_LIFTOFF);
                    self.do_cast_spell_if_can(arygos, ANACHRONOS_SPELL_HOVER, CastTarget::SelfCast);
                }
                if self.creatures.contains_key(&caelestrasz) {
                    self.handle_emote_command(caelestrasz, ANACHRONOS_EMOTE_LIFTOFF);
                    self.do_cast_spell_if_can(
                        caelestrasz,
                        ANACHRONOS_SPELL_HOVER,
                        CastTarget::SelfCast,
                    );
                }
                *next = 5000;
            }
            34 => {
                if self.creatures.contains_key(&merithra) {
                    self.do_cast_spell_if_can(
                        merithra,
                        ANACHRONOS_SPELL_HOVER,
                        CastTarget::SelfCast,
                    );
                }
                if self.creatures.contains_key(&arygos) {
                    self.do_cast_spell_if_can(arygos, ANACHRONOS_SPELL_HOVER, CastTarget::SelfCast);
                }
                *next = 2000;
            }
            35 => {
                self.anachronos_setup_gate(guid, ANACHRONOS_AQ_CLOSE);
                self.do_script_text(ANACHRONOS_SAY_EPILOGUE_3, guid, None, -1);
                *next = 2000;
            }
            36 => {
                if let Some(trigger) = self.summon_creature(
                    ANACHRONOS_NPC_TRIGGER,
                    Position::new(-8_066.484, 1_486.99, 35.732, 0.0),
                    guid,
                    ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN,
                    0,
                ) {
                    // No `GO_AQ_SCEPTER` summon exists at the cited
                    // line: the scepter arrives as a virtual item
                    // , so this half stays dropped.
                    // `SetFlag(UNIT_FIELD_FLAGS, UNIT_FLAG_NOT_SELECTABLE
                    // | UNIT_FLAG_SPAWNING)`.
                    let flags = self.object_get_field(trigger, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        trigger,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags | ANACHRONOS_UNIT_FLAG_NOT_SELECTABLE | ANACHRONOS_UNIT_FLAG_SPAWNING,
                    );
                    if let Some(s) = self.anachronos_state_mut(guid) {
                        s.trigger_guid = trigger;
                    }
                }
                *next = 4000;
            }
            37 => {
                if self.creatures.contains_key(&trigger) {
                    // Trigger morph.
                    self.creature_update_entry(trigger, ANACHRONOS_NPC_FANDRAL);
                }
                *next = 9000;
            }
            38 => {
                self.do_script_text(ANACHRONOS_SAY_FANDRAL_EPILOGUE_4, fandral, None, -1);
                // NEEDS-MAP-HELPER: `SetVirtualItem(BASE_ATTACK,
                // ITEM_SCEPTER)` x2.
                *next = 5000;
            }
            39 => {
                if self.creatures.contains_key(&fandral) {
                    self.handle_emote_command(fandral, ANACHRONOS_EMOTE_YES);
                }
                *next = 3000;
            }
            40 => {
                if self.creatures.contains_key(&fandral) {
                    let m = ANACHRONOS_MOVEMENT[3];
                    self.creature_move_point(
                        fandral,
                        0,
                        Position::new(m.0, m.1, m.2, 0.0),
                        opts,
                        0.0,
                        0.0,
                    );
                }
                *next = 1000;
            }
            41 => {
                // NEEDS-MAP-HELPER: trigger `CastSpell(trigger, scepter)` x2
                // + `MovePoint(POINT_ID_SCEPTER...)`.
                if self.creatures.contains_key(&fandral) {
                    self.do_script_text(ANACHRONOS_SAY_FANDRAL_EPILOGUE_5, fandral, None, -1);
                }
                *next = 7000;
            }
            42 => {
                if self.creatures.contains_key(&fandral) {
                    self.do_script_text(ANACHRONOS_EMOTE_FANDRAL_SHATTER, fandral, None, -1);
                    self.do_cast_spell_if_can(
                        fandral,
                        ANACHRONOS_SPELL_SHATTER_HAMMER,
                        CastTarget::SelfCast,
                    );
                }
                *next = 5000;
            }
            43 => {
                self.anachronos_setup_gate(guid, ANACHRONOS_AQ_OPEN_IF_CLOSED);
                if self.creatures.contains_key(&fandral) {
                    self.do_script_text(ANACHRONOS_SAY_EPILOGUE_6, fandral, None, -1);
                }
                *next = 5000;
            }
            44 => {
                if self.creatures.contains_key(&fandral) {
                    let m = ANACHRONOS_MOVEMENT[4];
                    self.creature_move_point(
                        fandral,
                        6,
                        Position::new(m.0, m.1, m.2, 0.0),
                        opts,
                        0.0,
                        0.0,
                    );
                }
                *next = 2000;
            }
            45 => {
                if self.creatures.contains_key(&fandral) {
                    self.do_script_text(ANACHRONOS_SAY_FANDRAL_EPILOGUE_7, fandral, None, -1);
                    self.do_cast_spell_if_can(
                        fandral,
                        ANACHRONOS_SPELL_HOVER,
                        CastTarget::SelfCast,
                    );
                    // NEEDS-MAP-HELPER: `SUMMON` gameobject despawn.
                }
                *next = 5000;
            }
            46 => {
                if self.creatures.contains_key(&fandral) {
                    self.handle_emote_command(fandral, ANACHRONOS_EMOTE_LIFTOFF);
                }
                if self.creatures.contains_key(&merithra) {
                    let m = ANACHRONOS_MOVEMENT[5];
                    self.creature_move_point(
                        merithra,
                        6,
                        Position::new(m.0, m.1, m.2, 0.0),
                        opts,
                        0.0,
                        0.0,
                    );
                }
                *next = 5000;
            }
            47 => {
                if self.creatures.contains_key(&arygos) {
                    let m = ANACHRONOS_MOVEMENT[7];
                    self.creature_move_point(
                        arygos,
                        6,
                        Position::new(m.0, m.1, m.2, 0.0),
                        opts,
                        0.0,
                        0.0,
                    );
                }
                if self.creatures.contains_key(&caelestrasz) {
                    let m = ANACHRONOS_MOVEMENT[6];
                    self.creature_move_point(
                        caelestrasz,
                        6,
                        Position::new(m.0, m.1, m.2, 0.0),
                        opts,
                        0.0,
                        0.0,
                    );
                }
                *next = 5000;
            }
            48 => {
                if self.creatures.contains_key(&merithra) {
                    self.do_script_text(ANACHRONOS_EMOTE_DISAPPOINTED, merithra, None, -1);
                }
                *next = 5000;
            }
            49 => {
                if self.creatures.contains_key(&merithra) {
                    self.do_script_text(ANACHRONOS_EMOTE_PICKUP, merithra, None, -1);
                }
                *next = 5000;
            }
            50 => {
                let m = ANACHRONOS_MOVEMENT[9];
                self.creature_move_point(
                    guid,
                    2,
                    Position::new(m.0, m.1, m.2, 0.0),
                    opts,
                    0.0,
                    0.0,
                );
                *next = 5000;
            }
            51 => {
                if self.creatures.contains_key(&merithra) {
                    let m = ANACHRONOS_MOVEMENT[8];
                    self.creature_move_point(
                        merithra,
                        1,
                        Position::new(m.0, m.1, m.2, 0.0),
                        opts,
                        0.0,
                        0.0,
                    );
                }
                *next = 3000;
            }
            52 => {
                self.do_script_text(ANACHRONOS_SAY_EPILOGUE_8, guid, None, -1);
                *next = 9000;
            }
            53 => {
                // Liftoff.
                self.handle_emote_command(guid, ANACHRONOS_EMOTE_ONESHOT_LIFTOFF);
                // NEEDS-MAP-HELPER: player quest credit
                // (`GroupEventHappens(QUEST_A_PAWN...)`
                // plus the `HasItemCount(20723 || 20722)` gate, the
                // `CompleteQuest` per race/class arms (`EVENT_SKERAM`
                // states), and `AreaExplored` for present players):
                // no quest-credit helper on `Map` (AQ lane).
                // No entry rewrite exists in the cited range,
                // so none is implemented.
                let _ = player;
                *next = 0;
            }
            _ => {
                // Stage 54: `AbortScene` — runs one step after
                // the stage-53 completion arm.
                self.anachronos_abort_scene(guid);
                *next = 0;
            }
        }
    }

    fn hunter_killer_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut HiveRegalHunterKillerAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::HiveRegalHunterKiller(s)) => Some(s),
            _ => None,
        })
    }

    /// `hunter_killer_reset`.
    pub(super) fn hunter_killer_reset(&mut self, guid: ObjectGuid) {
        // NOTE: the `reset` carries timers only —
        // the camp walk runs from `UpdateAI` (implemented below), so no
        // initial move belongs here.
        if let Some(s) = self.hunter_killer_state_mut(guid) {
            s.thunderclap_timer_ms = 17_000;
            s.fear_timer_ms = 0;
            s.charge_timer_ms = 0;
            s.cleave_timer_ms = 0;
            s.move_timer_ms = 0;
            s.waypoint = 0;
            s.reached_camp = false;
        }
    }

    /// `hunter_killer_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn hunter_killer_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let reached = self
            .hunter_killer_state_mut(guid)
            .is_some_and(|s| s.reached_camp);
        // Camp walk : distance / walk speed per waypoint.
        if !reached {
            let move_due = {
                let Some(s) = self.hunter_killer_state_mut(guid) else {
                    return;
                };
                if s.move_timer_ms <= diff_ms {
                    true
                } else {
                    s.move_timer_ms -= diff_ms;
                    false
                }
            };
            if move_due {
                let waypoint = self.hunter_killer_state_mut(guid).map_or(0, |s| s.waypoint);
                if waypoint > 14 {
                    let krug = self.nearest_creature_with_entry(guid, HUNTERKILLER_NPC_KRUG, 50.0);
                    if let Some(krug) = krug {
                        self.attack_start(guid, krug);
                    }
                    // `SetHomePosition` to the camp (; the
                    // plants home but issues no `MoveHome` — it just
                    // arrived).
                    let here = self.unit_position(guid).unwrap_or_default();
                    self.creature_set_home_position(
                        guid,
                        Position::new(here.x, here.y, here.z, here.o),
                    );
                    if let Some(s) = self.hunter_killer_state_mut(guid) {
                        s.reached_camp = true;
                    }
                } else if waypoint != 0 {
                    // `moveTimer = dist / (walk * 0.003)`
                    // implemented exactly as written).
                    if let Some(next) = HUNTERKILLER_WAYPOINTS.get(waypoint as usize + 1) {
                        let dest = Position::new(next.0, next.1, next.2, 0.0);
                        self.creature_move_point(guid, 0, dest, 0, 0.0, 0.0);
                        let walk = self.move_speed_of(guid, mangos_entities::unit::MOVE_WALK);
                        let leg = match self.unit_position(guid) {
                            Some(p) => ((p.x - dest.x).powi(2) + (p.y - dest.y).powi(2)).sqrt(),
                            None => 0.0,
                        };
                        let timer = if walk > 0.0 {
                            leg / (walk * 0.003)
                        } else {
                            0.0
                        };
                        #[allow(clippy::cast_possible_truncation)]
                        let timer = timer as u32;
                        if let Some(s) = self.hunter_killer_state_mut(guid) {
                            s.move_timer_ms = timer;
                            s.waypoint = s.waypoint.wrapping_add(1);
                        }
                    } else if let Some(s) = self.hunter_killer_state_mut(guid) {
                        s.waypoint = s.waypoint.wrapping_add(1);
                    }
                }
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Victim-in-range gate for the spell arms.
        let in_range = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 6.0 * 6.0
            }
            _ => false,
        };
        if !in_range {
            return;
        }
        let thunder_due = {
            let Some(s) = self.hunter_killer_state_mut(guid) else {
                return;
            };
            if s.thunderclap_timer_ms <= diff_ms {
                true
            } else {
                s.thunderclap_timer_ms -= diff_ms;
                false
            }
        };
        if thunder_due
            && self.do_cast_spell_if_can(guid, HUNTERKILLER_SPELL_THUNDERCLAP, CastTarget::SelfCast)
        {
            let next = self.rng.urand(17_000, 20_000);
            if let Some(s) = self.hunter_killer_state_mut(guid) {
                s.thunderclap_timer_ms = next;
            }
        }
        let charge_due = {
            let Some(s) = self.hunter_killer_state_mut(guid) else {
                return;
            };
            if s.charge_timer_ms <= diff_ms {
                true
            } else {
                s.charge_timer_ms -= diff_ms;
                false
            }
        };
        if charge_due {
            // `GetVictimInRangePlayerOnly(30, true)` : iterate
            // threat list for in-range players.
            let target = self
                .threat_targets_sorted(guid)
                .into_iter()
                .filter(|t| t.is_player() && self.unit_is_alive(*t))
                .find(
                    |t| match (self.unit_position(guid), self.unit_position(*t)) {
                        (Some(a), Some(b)) => {
                            let dx = a.x - b.x;
                            let dy = a.y - b.y;
                            dx * dx + dy * dy <= 25.0 * 25.0
                        }
                        _ => false,
                    },
                );
            if let Some(target) = target {
                if self.do_cast_spell_if_can(
                    guid,
                    HUNTERKILLER_SPELL_CHARGE,
                    CastTarget::Unit(target),
                ) {
                    if let Some(s) = self.hunter_killer_state_mut(guid) {
                        s.charge_timer_ms = 7000;
                    }
                }
            }
        }
        let cleave_due = {
            let Some(s) = self.hunter_killer_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms <= diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if cleave_due
            && self.do_cast_spell_if_can(guid, HUNTERKILLER_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            if let Some(s) = self.hunter_killer_state_mut(guid) {
                s.cleave_timer_ms = 7000;
            }
        }
        let fear_due = {
            let Some(s) = self.hunter_killer_state_mut(guid) else {
                return;
            };
            if s.fear_timer_ms <= diff_ms {
                true
            } else {
                s.fear_timer_ms -= diff_ms;
                false
            }
        };
        if fear_due
            && self.do_cast_spell_if_can(guid, HUNTERKILLER_SPELL_FEAR, CastTarget::SelfCast)
        {
            let next = self.rng.urand(8000, 20_000);
            if let Some(s) = self.hunter_killer_state_mut(guid) {
                s.fear_timer_ms = next;
            }
        }
    }

    fn krug_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KrugSkullSplitAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::KrugSkullSplit(s)) => Some(s),
            _ => None,
        })
    }

    /// `krug_reset`.
    pub(super) fn krug_reset(&mut self, guid: ObjectGuid) {
        // Gossip flag re-arm : read-modify-write through
        // `UNIT_NPC_FLAGS` (NAGMARA precedent).
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags | LARKSBANE_UNIT_NPC_FLAG_GOSSIP,
        );
        if let Some(s) = self.krug_state_mut(guid) {
            s.event_reset_timer_ms = 120_000;
            s.event_status = KRUG_EVENT_NOT_STARTED;
            s.already_moved = true;
            s.doing_speech = false;
            s.grunt_speech = false;
            s.move_timer_ms = 10_000;
            s.speech_timer_ms = 0;
            s.speech_num = 0;
        }
    }

    /// `krug_start_event`: gossip glue (`GossipSelect_npc_Krug_SkullSplit`+).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn krug_start_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        self.krug_init_other_npc_guids(guid);
        self.krug_reset_event(guid);
        let hk = HUNTERKILLER_SPAWN;
        // NOTE: `summon_creature(..., 450000, true)`; the trailing
        // `true` has no Rust parameter and is dropped.
        let hunter_killer = self.summon_creature(
            HUNTERKILLER_NPC_HUNTERKILLER,
            Position::new(hk.0, hk.1, hk.2, hk.3),
            guid,
            TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
            450_000,
        );
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags & !LARKSBANE_UNIT_NPC_FLAG_GOSSIP,
        );
        // `SetRespawnDelay(460)` ; player quest state
        // `QUEST_FIELD_DUTY` -> papers stays a quest
        // remainder.
        self.set_creature_respawn_delay(guid, 460);
        if let Some(s) = self.krug_state_mut(guid) {
            s.event_status = KRUG_EVENT_STARTED;
            s.event_reset_timer_ms = 450_000;
            s.move_timer_ms = 20_000;
            s.hunter_killer_guid = hunter_killer.unwrap_or(ObjectGuid::EMPTY);
        }
        let _ = player;
    }

    /// `krug_event_status`.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn krug_event_status(&self, guid: ObjectGuid) -> u8 {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KrugSkullSplit(s)) => Some(s.event_status),
                _ => None,
            })
            .unwrap_or(KRUG_EVENT_NOT_STARTED)
    }

    /// `krug_init_other_npc_guids`.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn krug_init_other_npc_guids(&mut self, guid: ObjectGuid) {
        let merok = self.nearest_creature_with_entry(guid, HUNTERKILLER_NPC_MEROK, 250.0);
        let shai = self.nearest_creature_with_entry(guid, HUNTERKILLER_NPC_SHAI, 250.0);
        if let Some(s) = self.krug_state_mut(guid) {
            // Entry checks guard the assignment.
            if merok.is_some() {
                s.merok_guid = merok.unwrap_or(ObjectGuid::EMPTY);
            }
            if shai.is_some() {
                s.shai_guid = shai.unwrap_or(ObjectGuid::EMPTY);
            }
        }
    }

    /// `krug_reset_event`.
    fn krug_reset_event(&mut self, guid: ObjectGuid) {
        let hk = self
            .krug_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.hunter_killer_guid);
        if !hk.is_empty() && self.creatures.contains_key(&hk) {
            if self.unit_is_alive(hk) {
                // NEEDS-MAP-HELPER: `AddObjectToRemoveList`.
            } else {
                self.despawn_creature_now(hk, 0);
            }
            if let Some(s) = self.krug_state_mut(guid) {
                s.hunter_killer_guid = ObjectGuid::EMPTY;
            }
        }
        if let Some(s) = self.krug_state_mut(guid) {
            s.event_status = KRUG_EVENT_NOT_STARTED;
            s.event_reset_timer_ms = 120_000;
            s.already_moved = true;
            s.doing_speech = false;
            s.grunt_speech = false;
            s.move_timer_ms = 10_000;
            s.speech_timer_ms = 0;
            s.speech_num = 0;
        }
        // `SetRespawnDelay(460)`.
        self.set_creature_respawn_delay(guid, 460);
    }

    /// `krug_reset_other_npc_positions`
    ///.
    fn krug_reset_other_npc_positions(&mut self, guid: ObjectGuid) {
        let (merok, shai) = self
            .krug_state_mut(guid)
            .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                (s.merok_guid, s.shai_guid)
            });
        if self.creatures.contains_key(&merok) {
            let d = KRUG_MEROK_DEST;
            self.creature_move_point(merok, 0, Position::new(d.0, d.1, d.2, 0.0), 0, 0.0, 0.0);
        }
        if self.creatures.contains_key(&shai) {
            let d = KRUG_SHAI_DEST;
            self.creature_move_point(shai, 0, Position::new(d.0, d.1, d.2, 0.0), 0, 0.0, 0.0);
        }
    }

    /// `krug_complete_event`.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn krug_complete_event(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `GroupEventHappens(QUEST_FIELD_DUTY, ...)` /
        // `QUEST_FIELD_DUTY_PAPERS`.
        self.krug_reset_other_npc_positions(guid);
        if let Some(s) = self.krug_state_mut(guid) {
            s.event_status = KRUG_EVENT_COMPLETE;
            s.event_reset_timer_ms = 600_000;
        }
        // `SetRespawnDelay(460)`.
        self.set_creature_respawn_delay(guid, 460);
    }

    /// `krug_summoned_creature_just_died`
    ///.
    pub(super) fn krug_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        // `KILLCOUNT` arm : hunter-killer kill quest credit.
        // NEEDS-MAP-HELPER: `KilledMonsterCredit(QUEST_KILL_CREDIT)` gated on
        // `victim == m_hunterKillerGUID`.
        // NOTE: rearms `m_uiInitTimer = 60000` here;
        // the timer has no other reader; dropped (see unresolved).
        if let Some(s) = self.krug_state_mut(guid) {
            if victim == s.hunter_killer_guid {
                s.hunter_killer_guid = ObjectGuid::EMPTY;
            }
        }
        // Merok/Shai death resets the event.
        let (merok, shai) = self
            .krug_state_mut(guid)
            .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                (s.merok_guid, s.shai_guid)
            });
        if victim == merok || victim == shai {
            self.krug_reset_event(guid);
        }
    }

    /// `krug_summoned_creature_despawn`
    ///.
    pub(super) fn krug_summoned_creature_despawn(
        &mut self,
        guid: ObjectGuid,
        despawned: ObjectGuid,
    ) {
        let hk = self
            .krug_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.hunter_killer_guid);
        if despawned == hk {
            self.krug_reset_event(guid);
        }
    }

    /// `krug_just_died`.
    pub(super) fn krug_just_died(&mut self, guid: ObjectGuid) {
        self.krug_reset_event(guid);
    }

    /// `krug_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn krug_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (status, already_moved) = self
            .krug_state_mut(guid)
            .map_or((KRUG_EVENT_NOT_STARTED, true), |s| {
                (s.event_status, s.already_moved)
            });
        // Reset-timer arm.
        let reset_due = {
            let Some(s) = self.krug_state_mut(guid) else {
                return;
            };
            if s.event_reset_timer_ms < diff_ms {
                true
            } else {
                s.event_reset_timer_ms -= diff_ms;
                false
            }
        };
        if reset_due {
            if status == KRUG_EVENT_STARTED || status == KRUG_EVENT_COMPLETE {
                self.krug_reset_event(guid);
                return;
            } else if let Some(s) = self.krug_state_mut(guid) {
                s.event_reset_timer_ms = 120_000;
            }
        }
        if status == KRUG_EVENT_NOT_STARTED {
            return;
        }
        if already_moved {
            if let Some(s) = self.krug_state_mut(guid) {
                s.move_timer_ms = 10_000;
                s.already_moved = false;
            }
            if status == KRUG_EVENT_COMPLETE {
                self.krug_reset_other_npc_positions(guid);
            } else {
                // Move Merok/Shai to spawn positions.
                let (merok, shai) = self
                    .krug_state_mut(guid)
                    .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                        (s.merok_guid, s.shai_guid)
                    });
                if self.creatures.contains_key(&merok) {
                    let d = KRUG_MEROK_SPAWN;
                    self.creature_move_point(
                        merok,
                        0,
                        Position::new(d.0, d.1, d.2, 0.0),
                        0,
                        0.0,
                        0.0,
                    );
                }
                if self.creatures.contains_key(&shai) {
                    let d = KRUG_SHAI_SPAWN;
                    self.creature_move_point(
                        shai,
                        0,
                        Position::new(d.0, d.1, d.2, 0.0),
                        0,
                        0.0,
                        0.0,
                    );
                }
            }
        }
        let doing = self.krug_state_mut(guid).is_some_and(|s| s.doing_speech);
        if !doing {
            return;
        }
        let grunt_due = {
            let Some(s) = self.krug_state_mut(guid) else {
                return;
            };
            if s.grunt_speech_timer_ms < diff_ms {
                true
            } else {
                s.grunt_speech_timer_ms -= diff_ms;
                false
            }
        };
        if grunt_due {
            // Grunt scan : alive grunts within 30 yd say line 7.
            let me = self.unit_position(guid).unwrap_or_default();
            let grunts: Vec<ObjectGuid> = self
                .creatures
                .iter()
                .filter(|(_, c)| c.info.entry == HUNTERKILLER_NPC_GRUNT)
                .filter_map(|(g, _)| {
                    self.object_position(*g).map(|p| {
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        (*g, dx * dx + dy * dy)
                    })
                })
                .filter(|(_, d)| *d <= 30.0 * 30.0)
                .map(|(g, _)| g)
                .filter(|g| self.unit_is_alive(*g))
                .collect();
            for grunt in grunts {
                self.do_script_text(HUNTERKILLER_SAY_LINE_7, grunt, None, -1);
            }
            if let Some(s) = self.krug_state_mut(guid) {
                s.grunt_speech = false;
                s.speech_num = s.speech_num.wrapping_add(1);
                s.speech_timer_ms = 4000;
            }
        }
        let speech_due = {
            let Some(s) = self.krug_state_mut(guid) else {
                return;
            };
            if s.speech_timer_ms < diff_ms {
                true
            } else {
                s.speech_timer_ms -= diff_ms;
                false
            }
        };
        if speech_due && self.krug_state_mut(guid).is_some_and(|s| s.grunt_speech) {
            let num = self.krug_state_mut(guid).map_or(0, |s| s.speech_num);
            let text = match num {
                1 => Some(HUNTERKILLER_SAY_LINE_1),
                2 => Some(HUNTERKILLER_SAY_LINE_2),
                3 => Some(HUNTERKILLER_SAY_LINE_3),
                4 => Some(HUNTERKILLER_SAY_LINE_4),
                5 => Some(HUNTERKILLER_SAY_LINE_5),
                6 => Some(HUNTERKILLER_SAY_LINE_6),
                7 => Some(HUNTERKILLER_SAY_LINE_7),
                8 => Some(HUNTERKILLER_SAY_LINE_8),
                9 => Some(HUNTERKILLER_SAY_LINE_9),
                _ => None,
            };
            if let Some(text) = text {
                self.do_script_text(text, guid, None, -1);
                if num == 9 {
                    // NEEDS-MAP-HELPER: hunters `CastSpell(HK, THUNDERCLAP)`
                    // (bowdlerized): the hunter-killer cast
                    // below approximates `DoCastSpellIfCan`.
                    let hk = self
                        .krug_state_mut(guid)
                        .map_or(ObjectGuid::EMPTY, |s| s.hunter_killer_guid);
                    if self.creatures.contains_key(&hk) {
                        self.do_cast_spell_if_can(
                            hk,
                            HUNTERKILLER_SPELL_THUNDERCLAP,
                            CastTarget::SelfCast,
                        );
                    }
                    if let Some(s) = self.krug_state_mut(guid) {
                        s.doing_speech = false;
                    }
                }
            }
            if let Some(s) = self.krug_state_mut(guid) {
                s.grunt_speech = true;
                s.grunt_speech_timer_ms = 15_000;
            }
        }
    }

    fn merok_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MerokAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Merok(s)) => Some(s),
            _ => None,
        })
    }

    /// `merok_reset`.
    pub(super) fn merok_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.merok_state_mut(guid) {
            s.healing_wave_ms = 12_000;
        }
    }

    /// `merok_update`.
    pub(super) fn merok_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.get_hostile_target(guid).is_none() {
            return;
        }
        // `IsNonMeleeSpellCasted` gate.
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        let due = {
            let Some(s) = self.merok_state_mut(guid) else {
                return;
            };
            if s.healing_wave_ms < diff_ms {
                true
            } else {
                s.healing_wave_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, MEROK_SPELL_HEALING_WAVE, CastTarget::SelfCast) {
            // `FindLowestHpFriendlyUnit(60.0, 1)` retargets onto an ally
            // heal the lowest-HP friendly unit in 60 yd.
            if let Some(target) = self.lowest_hp_friendly(guid, 60.0, 1, None) {
                let _ = self.do_cast_spell_if_can(
                    guid,
                    MEROK_SPELL_HEALING_WAVE,
                    CastTarget::Unit(target),
                );
            }
            let next = self.rng.urand(15_000, 25_000);
            if let Some(s) = self.merok_state_mut(guid) {
                s.healing_wave_ms = next;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = victim;
    }

    fn shai_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ShaiAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Shai(s)) => Some(s),
            _ => None,
        })
    }

    /// `shai_reset`.
    pub(super) fn shai_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.shai_state_mut(guid) {
            s.flash_heal_ms = 12_000;
        }
    }

    /// `shai_update`.
    pub(super) fn shai_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.get_hostile_target(guid).is_none() {
            return;
        }
        // `IsNonMeleeSpellCasted` gate.
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        let due = {
            let Some(s) = self.shai_state_mut(guid) else {
                return;
            };
            if s.flash_heal_ms < diff_ms {
                true
            } else {
                s.flash_heal_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, SHAI_SPELL_FLASH_HEAL, CastTarget::SelfCast) {
            // `FindLowestHpFriendlyUnit(45.0, 1)` retargets onto an ally
            //.
            if let Some(target) = self.lowest_hp_friendly(guid, 45.0, 1, None) {
                let _ = self.do_cast_spell_if_can(
                    guid,
                    SHAI_SPELL_FLASH_HEAL,
                    CastTarget::Unit(target),
                );
            }
            let next = self.rng.urand(20_000, 30_000);
            if let Some(s) = self.shai_state_mut(guid) {
                s.flash_heal_ms = next;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = victim;
    }

    fn ooze_primal_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CapturedFelwoodOozeAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::CapturedFelwoodOoze(s)) => Some(s),
            _ => None,
        })
    }

    /// `ooze_primal_update`: OOC merge machine, no combat head.
    pub(super) fn ooze_primal_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (initial, merged) = self
            .ooze_primal_state_mut(guid)
            .map_or((0, true), |s| (s.initial_timer_ms, s.merge_done));
        if initial != 0 && !merged {
            let due = {
                let Some(s) = self.ooze_primal_state_mut(guid) else {
                    return;
                };
                if s.initial_timer_ms < diff_ms {
                    true
                } else {
                    s.initial_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if let Some(primal) =
                    self.nearest_creature_with_entry(guid, OOZE_PRIMAL_NPC_PRIMAL_OOZE, 30.0)
                {
                    // `MoveFollow(primalOoze, 2.0f, 0)` (; the
                    // marker cited PET consts, but the passes the
                    // literals).
                    self.creature_move_follow(guid, primal, 2.0, 0.0);
                } else {
                    // No primal within 30 yd: instant despawn.
                    self.despawn_creature_now(guid, 0);
                }
                if let Some(s) = self.ooze_primal_state_mut(guid) {
                    s.initial_timer_ms = 0;
                }
            }
        }
        let due = {
            let Some(s) = self.ooze_primal_state_mut(guid) else {
                return;
            };
            if s.initial_timer_ms < diff_ms {
                true
            } else {
                s.initial_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(primal) =
                self.nearest_creature_with_entry(guid, OOZE_PRIMAL_NPC_PRIMAL_OOZE, 10.0)
            {
                // `GetDistance2d(pPrimal) <= PET_FOLLOW_DIST` merge.
                let close = match (self.unit_position(guid), self.unit_position(primal)) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        dx * dx + dy * dy <= 2.0 * 2.0
                    }
                    _ => false,
                };
                if close {
                    self.do_cast_spell_if_can(
                        guid,
                        OOZE_PRIMAL_SPELL_MERGING,
                        CastTarget::SelfCast,
                    );
                    // `DespawnOrUnsummon(5000)` : merges, gone 5s
                    // later on the staged delay.
                    let delay = self.creature_respawn_delay(guid);
                    self.despawn_creature_after(guid, 5_000, delay);
                }
            }
        }
    }

    /// `ooze_primal_movement_inform`
    ///.
    pub(super) fn ooze_primal_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `FOLLOW_MOTION_TYPE`; the dispatcher passes only the
        // point id , so the follow branch is unresolved gating-wise.
        let _ = point_id;
        if let Some(s) = self.ooze_primal_state_mut(guid) {
            s.initial_timer_ms = 1;
        }
        let _ = guid;
    }

    fn precious_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PreciousDevourerAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::PreciousDevourer(s)) => Some(s),
            _ => None,
        })
    }

    /// `precious_reset`.
    pub(super) fn precious_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.precious_state_mut(guid) {
            s.split_check_timer_ms = 7500;
        }
        // `SetVisibility(VISIBILITY_ON)`.
        self.set_visibility(guid, UnitVisibility::On);
    }

    /// `precious_aggro`.
    pub(super) fn precious_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let simone = self
            .precious_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.simone_guid);
        if self.creatures.contains_key(&simone) && self.unit_is_alive(simone) {
            // NEEDS-MAP-HELPER: simone cross-AI attack start.
            let _ = who;
        }
    }

    /// `precious_enter_evade`: pre-base work ONLY (the dispatcher
    /// calls reset after).
    pub(super) fn precious_enter_evade(&mut self, guid: ObjectGuid) {
        if !self.unit_is_alive(guid) {
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `precious_damage_taken`
    ///.
    pub(super) fn precious_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        // `UpdateLeashExtensionTime` on Simone (; extends
        // while Precious is at/below 35%). The 12 s
        // `IsOutOfThreatArea` consumer is unmodeled — named remainder,
        // owned by the threat lane.
        if self.creature_health_percent(guid) > 35.0 {
            return;
        }
        let simone = self
            .precious_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.simone_guid);
        if !simone.is_empty() && self.unit_is_alive(simone) {
            self.update_leash_extension_time(simone);
        }
    }

    /// `precious_update`.
    pub(super) fn precious_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.get_hostile_target(guid).is_none() {
            // OOC summon-cleanup.
            let due = {
                let Some(s) = self.precious_state_mut(guid) else {
                    return;
                };
                if s.split_check_timer_ms < diff_ms {
                    true
                } else {
                    s.split_check_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                let simone = self
                    .precious_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.simone_guid);
                if self.creatures.contains_key(&simone) {
                    self.despawn_creature_now(simone, 0);
                }
                if let Some(s) = self.precious_state_mut(guid) {
                    s.split_check_timer_ms = 7500;
                }
            }
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = victim;
    }

    fn seductress_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SimoneSeductressAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SimoneSeductress(s)) => Some(s),
            _ => None,
        })
    }

    /// `seductress_reset`.
    pub(super) fn seductress_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.seductress_state_mut(guid) {
            s.temptress_kiss_timer_ms = 0;
            s.lighting_bolt_timer_ms = 0;
            s.threat_check_timer_ms = 5000;
            s.split_check_timer_ms = 7500;
            s.despawn_timer_ms = 1_200_000;
        }
        // `SetVisibility(VISIBILITY_ON)` (`Reset`).
        self.set_visibility(guid, UnitVisibility::On);
    }

    /// `seductress_just_reached_home` (`ungoro_crater.cpp:528-560`):
    /// Precious re-summon on reaching home, with the cross-script links.
    /// (`SetRespawnDelay/Time` + `SaveRespawnTime` live in `JustDied` /
    /// `DemonDespawn`, already converted there.)
    pub(super) fn seductress_just_reached_home(&mut self, guid: ObjectGuid) {
        // `GetCreature(m_preciousGuid)` miss (empty guid) takes the
        // re-summon arm, like a dead Precious.
        let precious = self
            .seductress_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.precious_guid);
        let need_summon = precious.is_empty() || !self.unit_is_alive(precious);
        if !precious.is_empty() && !self.unit_is_alive(precious) {
            // Dead Precious is force-despawned before the re-summon.
            self.despawn_creature_now(precious, self.creature_respawn_delay(precious));
        }
        if need_summon && let Some(pos) = self.unit_position(guid) {
            // `GetAngle(self)` is atan2(0,0) = 0 (`Object.cpp:1793-1801`).
            // NEEDS-MAP-HELPER (active-object arm; coordinator to file):
            // the oracle passes `asActiveObject = true`
            // (`ungoro_crater.cpp:535,548`, `Object.cpp:2351`); Rust has
            // no per-summon active state (only the global
            // `force_active_objects` config, true by default).
            if let Some(created) = self.summon_creature(
                SIMONE_NPC_DEVOURER,
                Position::new(pos.x, pos.y, pos.z, 0.0),
                guid,
                RFD_TEMPSUMMON_DEAD_DESPAWN,
                0,
            ) {
                // Cross-script links: simone's `m_preciousGuid` + the
                // devourer's `m_simoneGuid`.
                if let Some(s) = self.seductress_state_mut(guid) {
                    s.precious_guid = created;
                }
                if let Some(s) = self.precious_state_mut(created) {
                    s.simone_guid = guid;
                }
            }
        }
        self.seductress_reset(guid);
    }

    /// `seductress_aggro`.
    pub(super) fn seductress_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let precious = self
            .seductress_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.precious_guid);
        if self.creatures.contains_key(&precious) && self.unit_is_alive(precious) {
            // `attack_start(who)`.
            self.attack_start(precious, who);
        }
    }

    /// `seductress_just_died`.
    pub(super) fn seductress_just_died(&mut self, guid: ObjectGuid) {
        // DRSS `SetRespawnDelay/Time` + `SaveRespawnTime` on the linked
        // simone (the old marker cited the wrong lines and the wrong
        // target; the reads `m_simoneGuid`).
        let simone = self
            .seductress_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.simone_guid);
        if !simone.is_empty() {
            let delay = self.drss_respawn_delay(3 * 3_600);
            self.set_creature_respawn_delay(simone, delay);
            self.set_creature_respawn_time(simone, delay);
        }
    }

    /// `seductress_damage_taken`.
    pub(super) fn seductress_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        // `UpdateLeashExtensionTime` on Precious (; extends
        // while Simone is at/below 35%). The 12 s
        // `IsOutOfThreatArea` consumer is unmodeled — named remainder,
        // owned by the threat lane.
        if self.creature_health_percent(guid) > 35.0 {
            return;
        }
        let precious = self
            .seductress_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.precious_guid);
        if !precious.is_empty() && self.unit_is_alive(precious) {
            self.update_leash_extension_time(precious);
        }
    }

    /// `seductress_spell_hit`.
    pub(super) fn seductress_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != SIMONE_SPELL_VIPER_STING_R3 {
            return;
        }
        // `DoCastSpellIfCan(me, SPELL_SILENCE, true)` : triggered.
        let _ = self.cast_spell(
            guid,
            SIMONE_SPELL_SILENCE,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        self.do_script_text(SIMONE_EMOTE_SILENCE, guid, None, -1);
        // `attack_start` targets the hostile target when present.
        if let Some(target) = self.get_hostile_target(guid) {
            self.attack_start(guid, target);
        }
    }

    /// `seductress_demon_despawn`.
    fn seductress_demon_despawn(&mut self, guid: ObjectGuid, triggered: bool) {
        if triggered {
            let hunter = self
                .seductress_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.hunter_guid);
            if self.creatures.contains_key(&hunter) {
                self.enter_combat(hunter, guid);
                self.attack_start(hunter, guid);
                self.add_threat(hunter, guid, 100.0);
            }
        }
        // Linked simone `SetRespawnDelay/Time(15 * MINUTE)` +
        // `SaveRespawnTime` (; saved-row write rides the
        // helper's store event).
        let (simone, precious) = self
            .seductress_state_mut(guid)
            .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                (s.simone_guid, s.precious_guid)
            });
        if !simone.is_empty() {
            self.set_creature_respawn_delay(simone, 15 * 60);
            self.set_creature_respawn_time(simone, 15 * 60);
        }
        // Cleaner summon on the triggered arm : own plus
        // precious threat lists pulse it.
        if triggered {
            if let Some(pos) = self.unit_position(guid) {
                if let Some(cleaner) = self.summon_creature(
                    SIMONE_NPC_THE_CLEANER,
                    pos,
                    guid,
                    FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD,
                    20 * 60 * 1_000,
                ) {
                    let mut hated = self.threat_targets_sorted(guid);
                    if !precious.is_empty() {
                        hated.extend(self.threat_targets_sorted(precious));
                    }
                    for unit in hated {
                        if self.unit_is_alive(unit) {
                            self.set_in_combat_flag(cleaner, true);
                            self.set_in_combat_flag(unit, true);
                            self.add_threat(cleaner, unit, 0.0);
                            self.attack_start(cleaner, unit);
                        }
                    }
                }
            }
        }
        // Precious twin OFF + `ForcedDespawn` + `RemoveFromWorld`
        // , then self : both leave the
        // world with no respawn (the event chain re-summons them).
        if !precious.is_empty() && self.creatures.contains_key(&precious) {
            self.despawn_creature_now(precious, u32::MAX);
        }
        self.despawn_creature_now(guid, u32::MAX);
    }

    /// `seductress_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn seductress_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let hostile = self.get_hostile_target(guid).is_some();
        if hostile {
            let despawn_due = {
                let Some(s) = self.seductress_state_mut(guid) else {
                    return;
                };
                if s.despawn_timer_ms <= diff_ms {
                    true
                } else {
                    s.despawn_timer_ms -= diff_ms;
                    false
                }
            };
            if despawn_due {
                self.seductress_demon_despawn(guid, true);
                return;
            }
        } else {
            // OOC split-check.
            let due = {
                let Some(s) = self.seductress_state_mut(guid) else {
                    return;
                };
                if s.split_check_timer_ms < diff_ms {
                    true
                } else {
                    s.split_check_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                let simone = self
                    .seductress_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.simone_guid);
                if self.creatures.contains_key(&simone) {
                    self.despawn_creature_now(simone, 0);
                }
                if let Some(s) = self.seductress_state_mut(guid) {
                    s.split_check_timer_ms = 7500;
                }
            }
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let threat_due = {
            let Some(s) = self.seductress_state_mut(guid) else {
                return;
            };
            if s.threat_check_timer_ms < diff_ms {
                true
            } else {
                s.threat_check_timer_ms -= diff_ms;
                false
            }
        };
        if threat_due {
            // Multi-threat despawn.
            if self.threat_targets_sorted(guid).len() > 1 {
                self.seductress_demon_despawn(guid, true);
                return;
            }
            if let Some(s) = self.seductress_state_mut(guid) {
                s.threat_check_timer_ms = 1000;
            }
        }
        // Kiss below 35% ; hunter only (cp 642: hunter or pet
        // gate implemented as hunter-class reuse note).
        let kiss_due = {
            let Some(s) = self.seductress_state_mut(guid) else {
                return;
            };
            if s.temptress_kiss_timer_ms < diff_ms {
                true
            } else {
                s.temptress_kiss_timer_ms -= diff_ms;
                false
            }
        };
        if kiss_due {
            // NEEDS-MAP-HELPER: hunter-class check via
            // `NEFARIAN_CLASS_HUNTER` + pet exclusion.
            let hunter = self
                .threat_targets_sorted(guid)
                .into_iter()
                .find(|t| t.is_player());
            if let Some(hunter) = hunter {
                // NEEDS-MAP-HELPER: `m_hunterGuid` re-target.
                if self.do_cast_spell_if_can(
                    guid,
                    SIMONE_SPELL_TEMPTRESS_KISS,
                    CastTarget::Unit(hunter),
                ) {
                    if let Some(s) = self.seductress_state_mut(guid) {
                        s.temptress_kiss_timer_ms = 30_000;
                    }
                }
            }
        }
        let bolt_due = {
            let Some(s) = self.seductress_state_mut(guid) else {
                return;
            };
            if s.lighting_bolt_timer_ms < diff_ms {
                true
            } else {
                s.lighting_bolt_timer_ms -= diff_ms;
                false
            }
        };
        if bolt_due && self.unit_victim(guid).is_some() {
            // NEEDS-MAP-HELPER: `GetDistance(spell) > 30` range gate.
            if self.do_cast_spell_if_can(
                guid,
                SIMONE_SPELL_CHAIN_LIGHTNING,
                CastTarget::Unit(victim),
            ) {
                let next = self.rng.urand(7000, 15_000);
                if let Some(s) = self.seductress_state_mut(guid) {
                    s.lighting_bolt_timer_ms = next;
                }
            }
        }
    }

    fn inconspicuous_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SimoneInconspicuousAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SimoneInconspicuous(s)) => Some(s),
            _ => None,
        })
    }

    /// `inconspicuous_reset`.
    pub(super) fn inconspicuous_reset(&mut self, guid: ObjectGuid) {
        // `SetUInt32Value(UNIT_NPC_FLAGS, UNIT_NPC_FLAG_GOSSIP)`: read-modify-write through `UNIT_NPC_FLAGS`.
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags | LARKSBANE_UNIT_NPC_FLAG_GOSSIP,
        );
        if let Some(s) = self.inconspicuous_state_mut(guid) {
            s.transform_timer_ms = 10_000;
            s.transform_emote_timer_ms = 5000;
            s.transform = false;
        }
        // NEEDS-MAP-HELPER: `GetClosestCreatureWithEntry(NPC_PRECIOUS,
        // TEXTBLOB, SIMONE_MAX_RESPAWN_TIME)` for the `m_pPrecious` link
        // ; re-resolved per use below.
    }

    /// `inconspicuous_transform`
    ///.
    fn inconspicuous_transform(&mut self, guid: ObjectGuid) {
        // `Transform`: demon + devourer summons with
        // cross-script `m_simoneGuid`/`m_preciousGuid` links, the old
        // precious despawned. The despawns self mid-arm; here self
        // goes last so the emote/reset below still find it.
        let own_pos = self.unit_position(guid).unwrap_or_default();
        let demon = self.summon_creature(
            SIMONE_NPC_SEDUCTRESS,
            own_pos,
            guid,
            RFD_TEMPSUMMON_DEAD_DESPAWN,
            0,
        );
        if let Some(precious) = self.nearest_creature_with_entry(
            guid,
            SIMONE_NPC_PRECIOUS,
            self.config.visibility_distance,
        ) {
            if let Some(devourer) = self.unit_position(precious).and_then(|ppos| {
                self.summon_creature(
                    SIMONE_NPC_DEVOURER,
                    Position::new(ppos.x, ppos.y, ppos.z, 0.0),
                    guid,
                    RFD_TEMPSUMMON_DEAD_DESPAWN,
                    0,
                )
            }) {
                // `asActiveObject` (trailing `true`).
                if let Some(c) = self.creatures.get_mut(&devourer) {
                    c.is_active_object = true;
                }
                if let Some(demon) = demon {
                    if let Some(s) = self.seductress_state_mut(demon) {
                        s.simone_guid = guid;
                        s.precious_guid = devourer;
                    }
                    if let Some(s) = self.precious_state_mut(devourer) {
                        s.simone_guid = demon;
                    }
                }
            }
            // Old precious OFF + `ForcedDespawn`.
            self.despawn_creature_now(precious, u32::MAX);
        }
        if let Some(demon) = demon {
            if let Some(s) = self.seductress_state_mut(demon) {
                s.simone_guid = guid;
            }
        }
        self.handle_emote_command(guid, INCONSPICUOUS_EMOTE_SHOUT);
        self.inconspicuous_reset(guid);
        self.despawn_creature_now(guid, u32::MAX);
    }

    /// `inconspicuous_begin_event`: gossip glue
    /// (`GossipSelect_npc_simone_the_inconspicuous`+).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn inconspicuous_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        // NOTE: stores `m_playerGUID` (gossip glue, never read); dropped.
        let _ = player;
        // `SetUInt32Value(UNIT_NPC_FLAGS, UNIT_NPC_FLAG_NONE)`: read-modify-write through `UNIT_NPC_FLAGS`.
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags & !(LARKSBANE_UNIT_NPC_FLAG_GOSSIP | LARKSBANE_UNIT_NPC_FLAG_QUESTGIVER),
        );
        if let Some(s) = self.inconspicuous_state_mut(guid) {
            s.transform = true;
        }
    }

    /// `inconspicuous_update`.
    pub(super) fn inconspicuous_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let transform = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::SimoneInconspicuous(s)) if s.transform)
        });
        if !transform {
            return;
        }
        let emote_due = {
            let Some(s) = self.inconspicuous_state_mut(guid) else {
                return;
            };
            if s.transform_emote_timer_ms == 0 {
                false
            } else if s.transform_emote_timer_ms <= diff_ms {
                s.transform_emote_timer_ms = 0;
                true
            } else {
                s.transform_emote_timer_ms -= diff_ms;
                false
            }
        };
        if emote_due {
            self.handle_emote_command(guid, INCONSPICUOUS_EMOTE_SHOUT);
        }
        let due = {
            let Some(s) = self.inconspicuous_state_mut(guid) else {
                return;
            };
            if s.transform_timer_ms < diff_ms {
                true
            } else {
                s.transform_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(s) = self.inconspicuous_state_mut(guid) {
                s.transform = false;
            }
            self.inconspicuous_transform(guid);
        }
    }

    fn artorius_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ArtoriusAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Artorius(s)) => Some(s),
            _ => None,
        })
    }

    /// `artorius_reset`.
    pub(super) fn artorius_reset(&mut self, guid: ObjectGuid) {
        let entry = self.object_entry(guid);
        if entry == Some(ARTORIUS_NPC_AMIABLE) {
            if let Some(s) = self.artorius_state_mut(guid) {
                s.transform_timer_ms = 10_000;
                s.transform_emote_timer_ms = 5000;
                s.transform = false;
                s.despawn_timer_ms = 0;
            }
        } else if entry == Some(ARTORIUS_NPC_DOOMBRINGER) {
            let frenzy = self.rng.urand(5000, 8000);
            if let Some(s) = self.artorius_state_mut(guid) {
                s.hunter_guid = ObjectGuid::EMPTY;
                s.demonic_doom_timer_ms = 7500;
                s.demonic_frenzy_timer_ms = frenzy;
                // 20 * MINUTE * IN_MILLISECONDS = 1_200_000.
                if s.despawn_timer_ms == 0 {
                    s.despawn_timer_ms = 1_200_000;
                }
            }
        }
        // Amiable gossip flag.
        if entry == Some(ARTORIUS_NPC_AMIABLE) {
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), 1);
        }
    }

    /// `artorius_transform`.
    fn artorius_transform(&mut self, guid: ObjectGuid) {
        self.handle_emote_command(guid, ARTORIUS_EMOTE_ROAR);
        // `transform`: entry morph,
        // home to current, idle default movement, motion re-init,
        // then `Reset`.
        self.creature_update_entry(guid, ARTORIUS_NPC_DOOMBRINGER);
        if let Some(pos) = self.object_position(guid) {
            if let Some(c) = self.creatures.get_mut(&guid) {
                c.home_position = pos;
                c.default_movement_type = crate::motion::IDLE_MOTION_TYPE;
            }
        }
        self.motion_initialize(guid);
        self.artorius_reset(guid);
    }

    /// `artorius_begin_event`.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn artorius_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if let Some(s) = self.artorius_state_mut(guid) {
            s.hunter_guid = player;
        }
        // Event start: motion stop + idle plus npc-flags clear
        // (implemented below); the motion stop stays (motion seam).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), 0);
        if let Some(s) = self.artorius_state_mut(guid) {
            s.transform = true;
        }
    }

    /// `artorius_on_script_event`.
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn artorius_on_script_event(
        &mut self,
        guid: ObjectGuid,
        _event: u32,
        _data: u32,
        invoker: ObjectGuid,
    ) {
        // Gates on `pInvoker && pInvoker->IsPlayer`.
        if invoker.is_player() {
            self.artorius_begin_event(guid, invoker);
        }
    }

    /// `artorius_aggro`.
    pub(super) fn artorius_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // NEEDS-MAP-HELPER: hunter-class check via
        // `NEFARIAN_CLASS_HUNTER`.
        let hunter = self
            .artorius_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.hunter_guid);
        if who.is_player() && (hunter.is_empty() || hunter == who) {
            if let Some(s) = self.artorius_state_mut(guid) {
                s.hunter_guid = who;
            }
        } else {
            self.artorius_demon_despawn(guid, true);
        }
    }

    /// `artorius_just_died`.
    pub(super) fn artorius_just_died(&mut self, guid: ObjectGuid) {
        // Same DRSS shape as solenor : home snap +
        // scaled delay staged and scheduled.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.home_position = Position::new(7_909.71, -4_598.67, 710.008, 0.606_013);
        }
        let delay = self.drss_respawn_delay(3 * 3_600);
        self.set_creature_respawn_delay(guid, delay);
        self.set_creature_respawn_time(guid, delay);
    }

    /// `artorius_demon_despawn`.
    fn artorius_demon_despawn(&mut self, guid: ObjectGuid, triggered: bool) {
        // `SetHomePosition` + `SetRespawnDelay/Time(15 * MINUTE)` +
        // `SaveRespawnTime`: saved-row write rides the helper.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.home_position = Position::new(7_909.71, -4_598.67, 710.008, 0.606_013);
        }
        self.set_creature_respawn_delay(guid, 15 * 60);
        self.set_creature_respawn_time(guid, 15 * 60);
        if triggered {
            if let Some(cleaner) = self.summon_creature(
                SOLENOR_NPC_THE_CLEANER,
                self.unit_position(guid).unwrap_or_default(),
                guid,
                FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD,
                1_200_000,
            ) {
                // Threat-list transfer.
                for victim in self.threat_targets_sorted(guid) {
                    if self.unit_is_alive(victim) {
                        self.enter_combat(cleaner, victim);
                        self.add_threat(cleaner, victim, 100.0);
                        self.attack_start(cleaner, victim);
                    }
                }
            }
        }
        // `ForcedDespawn`: out now, back on the staged 15min.
        self.despawn_creature_now(guid, 15 * 60);
    }

    /// `artorius_spell_hit`.
    pub(super) fn artorius_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != ARTORIUS_SPELL_SERPENT_STING_R8
            && spell_id != ARTORIUS_SPELL_SERPENT_STING_R9
        {
            return;
        }
        // `DoCastSpellIfCan(me, SPELL_STINGING_TRAUMA, CF_TRIGGERED)`.
        let _ = self.cast_spell(
            guid,
            ARTORIUS_SPELL_STINGING_TRAUMA,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        self.do_script_text(ARTORIUS_EMOTE_POISON, guid, None, -1);
    }

    /// `artorius_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn artorius_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let transform = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Artorius(s)) if s.transform),
        );
        if transform {
            let emote_due = {
                let Some(s) = self.artorius_state_mut(guid) else {
                    return;
                };
                if s.transform_emote_timer_ms == 0 {
                    false
                } else if s.transform_emote_timer_ms <= diff_ms {
                    s.transform_emote_timer_ms = 0;
                    true
                } else {
                    s.transform_emote_timer_ms -= diff_ms;
                    false
                }
            };
            if emote_due {
                self.handle_emote_command(guid, ARTORIUS_EMOTE_ROAR);
            }
            let due = {
                let Some(s) = self.artorius_state_mut(guid) else {
                    return;
                };
                if s.transform_timer_ms < diff_ms {
                    true
                } else {
                    s.transform_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if let Some(s) = self.artorius_state_mut(guid) {
                    s.transform = false;
                }
                self.artorius_transform(guid);
            }
        }
        let despawn = self
            .artorius_state_mut(guid)
            .map_or(0, |s| s.despawn_timer_ms);
        if despawn != 0 {
            if despawn <= diff_ms {
                if self.unit_is_alive(guid) && !self.ai_in_combat(guid) {
                    self.artorius_demon_despawn(guid, false);
                }
            } else if let Some(s) = self.artorius_state_mut(guid) {
                s.despawn_timer_ms -= diff_ms;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Multi-threat despawn.
        if self.threat_targets_sorted(guid).len() > 1 {
            self.artorius_demon_despawn(guid, true);
            return;
        }
        let frenzy_due = {
            let Some(s) = self.artorius_state_mut(guid) else {
                return;
            };
            if s.demonic_frenzy_timer_ms < diff_ms {
                true
            } else {
                s.demonic_frenzy_timer_ms -= diff_ms;
                false
            }
        };
        if frenzy_due
            && self.do_cast_spell_if_can(guid, ARTORIUS_SPELL_DEMONIC_FRENZY, CastTarget::SelfCast)
        {
            let next = self.rng.urand(15_000, 20_000);
            if let Some(s) = self.artorius_state_mut(guid) {
                s.demonic_frenzy_timer_ms = next;
            }
        }
        let doom_due = {
            let Some(s) = self.artorius_state_mut(guid) else {
                return;
            };
            if s.demonic_doom_timer_ms < diff_ms {
                true
            } else {
                s.demonic_doom_timer_ms -= diff_ms;
                false
            }
        };
        if doom_due {
            // Rearmed unconditionally ; cast gated on 25 yd.
            if let Some(s) = self.artorius_state_mut(guid) {
                s.demonic_doom_timer_ms = 7500;
            }
            let close = match (self.unit_position(guid), self.unit_position(victim)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    dx * dx + dy * dy <= 25.0 * 25.0
                }
                _ => false,
            };
            if close {
                self.do_cast_spell_if_can(
                    guid,
                    ARTORIUS_SPELL_DEMONIC_DOOM,
                    CastTarget::Unit(victim),
                );
            }
        }
    }

    // `npc_umi_yetiAI` is stateless : variant `UmiYeti`
    // carries no payload, no state accessor. `Reset`/`UpdateAI` are empty.

    /// `yeti_spell_hit`.
    pub(super) fn yeti_spell_hit(&mut self, guid: ObjectGuid, _caster: ObjectGuid, spell_id: u32) {
        if spell_id == YETI_SPELL_UNSUMMON {
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `yeti_move_in_line_of_sight`: empty override suppressing proximity aggro. Implemented as a no-op in
    /// the same naming shape; routed via `creature_script_move_in_line_of_sight`.
    #[allow(clippy::unused_self)]
    pub(super) fn yeti_move_in_line_of_sight(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {}

    /// `yeti_movement_inform`.
    #[allow(clippy::unused_self)]
    pub(super) fn yeti_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `EFFECT_MOTION_TYPE` + id 1 ; the dispatcher
        // passes only the point id.
        if point_id != 1 {
            return;
        }
        // NOTE: no crawl emote exists yeti AI
        // (has Reset/MoveInLineOfSight/
        // SpellHit/UpdateAI only); kept as a no-op.
        let _ = guid;
    }

    fn polly_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PollyAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Polly(s)) => Some(s),
            _ => None,
        })
    }

    /// `polly_reset`.
    pub(super) fn polly_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.polly_state_mut(guid) {
            s.said = false;
        }
    }

    /// `polly_aggro`.
    pub(super) fn polly_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let said = self
            .ai
            .get(&guid)
            .is_some_and(|ai| matches!(&ai.script, Some(CreatureScriptAi::Polly(s)) if s.said));
        if !said {
            if let Some(s) = self.polly_state_mut(guid) {
                s.said = true;
            }
            // One roll picks squawk or cracker.
            if self.rng.urand(0, 1) == 0 {
                self.do_script_text(POLLY_SAY_CRACKER, guid, None, -1);
            } else {
                self.do_script_text(POLLY_SAY_SQUAWK, guid, None, -1);
            }
        }
    }

    fn twiggy_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TwiggyFlatheadAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TwiggyFlathead(s)) => Some(s),
            _ => None,
        })
    }

    /// `twiggy_reset`.
    pub(super) fn twiggy_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.twiggy_state_mut(guid) {
            s.event_in_progress = false;
            s.step = 0;
            s.emote_timer_ms = 1000;
            s.player_guid = ObjectGuid::EMPTY;
        }
    }

    /// `twiggy_can_start_event`: areatrigger glue (`AreaTrigger_at_twiggy_flathead`+).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    pub(crate) fn twiggy_can_start_event(&mut self, guid: ObjectGuid, player: ObjectGuid) -> bool {
        let in_progress = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::TwiggyFlathead(s)) if s.event_in_progress)
        });
        if in_progress || player.is_empty() {
            return false;
        }
        if let Some(s) = self.twiggy_state_mut(guid) {
            s.player_guid = player;
        }
        true
    }

    /// `twiggy_set_challengers`: areatrigger glue (+).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn twiggy_set_challengers(&mut self, guid: ObjectGuid) {
        let loc = TWIGGY_CHALLENGER_LOCS;
        let mut spawned: [ObjectGuid; 6] = [ObjectGuid::EMPTY; 6];
        for (i, l) in loc.iter().enumerate() {
            if let Some(c) = self.summon_creature(
                TWIGGY_NPC_CHALLENGER,
                Position::new(l.0, l.1, l.2, l.3),
                guid,
                FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD,
                0,
            ) {
                // `MovePoint(i + 1, ...)` per challenger.
                self.creature_move_point(
                    c,
                    (i + 1) as u32,
                    Position::new(l.0, l.1, l.2, l.3),
                    0,
                    0.0,
                    0.0,
                );
                spawned[i] = c;
            }
        }
        if let Some(s) = self.twiggy_state_mut(guid) {
            s.challengers = spawned;
        }
    }

    /// `twiggy_set_challenger_ready`
    ///.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn twiggy_set_challenger_ready(&mut self, guid: ObjectGuid, challenger: ObjectGuid) {
        // NOTE: counts `++m_uiChallengerCount`; the count is
        // only consumed by NEEDS arms; dropped.
        let _ = challenger;
        let player = self
            .twiggy_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
        // Challenger-ready : spawning
        // flag off below; attacker cleanup plus the stored-player
        // quest credit stay (no attacker-list / quest-credit
        // helpers on `Map`).
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            TWIGGY_UNIT_FLAG_SPAWNING,
        );
        if !player.is_empty() {
            let _ = guid;
        }
    }

    /// `twiggy_update`.
    pub(super) fn twiggy_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Spectator emote arm.
        let emote_due = {
            let Some(s) = self.twiggy_state_mut(guid) else {
                return;
            };
            if s.emote_timer_ms < diff_ms {
                true
            } else {
                s.emote_timer_ms -= diff_ms;
                false
            }
        };
        if emote_due {
            let me = self.unit_position(guid).unwrap_or_default();
            let spectators: Vec<ObjectGuid> = self
                .creatures
                .iter()
                .filter(|(_, c)| c.info.entry == TWIGGY_NPC_SPECTATOR)
                .filter_map(|(g, _)| {
                    self.object_position(*g).map(|p| {
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        (*g, dx * dx + dy * dy)
                    })
                })
                .filter(|(_, d)| *d <= 30.0 * 30.0)
                .map(|(g, _)| g)
                .collect();
            for spectator in spectators {
                // `urand(1, 3)` emote.
                match self.rng.urand(1, 3) {
                    1 => self.handle_emote_command(spectator, TWIGGY_EMOTE_ROAR),
                    2 => self.handle_emote_command(spectator, TWIGGY_EMOTE_CHEER),
                    _ => self.handle_emote_command(spectator, TWIGGY_EMOTE_RUDE),
                }
            }
            if let Some(s) = self.twiggy_state_mut(guid) {
                s.emote_timer_ms = 1000;
            }
        }
        let (in_progress, step) = self
            .twiggy_state_mut(guid)
            .map_or((false, 0), |s| (s.event_in_progress, s.step));
        if !in_progress {
            return;
        }
        let mut next_step: Option<u32> = None;
        match step {
            0 => {
                self.do_script_text(TWIGGY_SAY_BIG_WILL_READY, guid, None, -1);
                // NOTE: the cited BigWill `AttackStart(challenger[0])`
                // has no counterpart in the current —
                // the affray event now runs Steps 0-4 via
                // `SetChallengers`/`ChallengerDeath_Timer`. Named
                // remainder, owner barrens lane (reconcile against the
                // current bodies).
                next_step = Some(1);
            }
            1 => {
                // NOTE: same drift as step 0 — the cited
                // `ResetHomePosition`/`MoveHome`/`AttackStart`/
                // `RemoveCorpse`/`ChallengerDeath_Timer` arms
                // have no current-counterpart. Named remainder,
                // owner barrens lane.
                let _ = guid;
            }
            2 | 3 => {
                // NOTE: same drift — the cited dead-challenger scan +
                // `AttackStart` chains + `RemoveCorpse` + say gates have no
                // current-counterpart. Named remainder, owner barrens lane.
                let challengers = self
                    .twiggy_state_mut(guid)
                    .map_or([ObjectGuid::EMPTY; 6], |s| s.challengers);
                let _ = &challengers;
                next_step = if step == 2 { Some(3) } else { None };
            }
            _ => {}
        }
        if let Some(next) = next_step {
            if let Some(s) = self.twiggy_state_mut(guid) {
                s.step = next;
            }
        }
    }

    // `mission_possible_but_not_probableAI` is stateless :
    // variant `MissionPossible` carries no payload, no state accessor.

    /// `mission_spell_hit`
    ///.
    pub(super) fn mission_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        // Spell-family match has no helper : matched entries
        // cast their paired spell; anything else is ignored.
        let entry = self.object_entry(guid);
        // NEEDS-MAP-HELPER: `IsFitToFamily(...)` spell-family predicate
        // (/606/611/616).
        let paired = match entry {
            Some(MISSION_NPC_DRONE) if spell_id == MISSION_SPELL_DECIMATE => {
                Some(MISSION_SPELL_VEIN_RUPTURE)
            }
            Some(MISSION_NPC_PATROLLER) if spell_id == MISSION_SPELL_LUNG_PUNCTURE => {
                Some(MISSION_SPELL_SLUSH)
            }
            Some(MISSION_NPC_LOOKOUT) if spell_id == MISSION_SPELL_SLUSH => {
                Some(MISSION_SPELL_DECIMATE)
            }
            Some(MISSION_NPC_GALLYWIX) if spell_id == MISSION_SPELL_VEIN_RUPTURE => {
                Some(MISSION_SPELL_LUNG_PUNCTURE)
            }
            _ => None,
        };
        if let Some(paired) = paired {
            self.do_cast_spell_if_can(guid, paired, CastTarget::SelfCast);
        }
    }

    fn sarilus_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SarilusFoulborneAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SarilusFoulborne(s)) => Some(s),
            _ => None,
        })
    }

    /// `sarilus_reset`.
    pub(super) fn sarilus_reset(&mut self, guid: ObjectGuid) {
        let elementals = self.rng.urand(7000, 12_000);
        let frostbolt = self.rng.urand(5000, 8000);
        if let Some(s) = self.sarilus_state_mut(guid) {
            s.elementals_timer_ms = elementals;
            s.frostbolt_timer_ms = frostbolt;
        }
    }

    /// `sarilus_just_summoned`.
    pub(super) fn sarilus_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        // Triggered self-aura on the elemental + victim redirect.
        let _ = self.cast_spell(
            summoned,
            SARILUS_SPELL_ELEMENTALS_PASSIVE,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        if let Some(victim) = self.unit_victim(guid) {
            self.attack_start(summoned, victim);
        }
    }

    /// `sarilus_update`.
    pub(super) fn sarilus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let frost_due = {
            let Some(s) = self.sarilus_state_mut(guid) else {
                return;
            };
            if s.frostbolt_timer_ms < diff_ms {
                true
            } else {
                s.frostbolt_timer_ms -= diff_ms;
                false
            }
        };
        if frost_due
            && self.do_cast_spell_if_can(guid, SARILUS_SPELL_FROSTBOLT, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(5000, 8000);
            if let Some(s) = self.sarilus_state_mut(guid) {
                s.frostbolt_timer_ms = next;
            }
        }
        let elem_due = {
            let Some(s) = self.sarilus_state_mut(guid) else {
                return;
            };
            if s.elementals_timer_ms < diff_ms {
                true
            } else {
                s.elementals_timer_ms -= diff_ms;
                false
            }
        };
        if elem_due {
            // `DoSpawnCreature(NPC_SARILUS_ELEMENTAL, ..., 4 * MINUTE *
            // IN_MILLISECONDS)` : 240_000 ms.
            let pos = self.unit_position(guid).unwrap_or_default();
            self.summon_creature(
                SARILUS_NPC_ELEMENTAL,
                Position::new(pos.x, pos.y, pos.z, pos.o),
                guid,
                FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD,
                240_000,
            );
            if let Some(s) = self.sarilus_state_mut(guid) {
                s.elementals_timer_ms = 30_000;
            }
        }
    }

    fn plucky_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PluckyJohnsonAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::PluckyJohnson(s)) => Some(s),
            _ => None,
        })
    }

    /// `plucky_reset`.
    pub(super) fn plucky_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.plucky_state_mut(guid) {
            s.reset_timer_ms = 120_000;
        }
        // Reset : norm-faction
        // restore (spawn template faction, guarded by inequality)
        // plus gossip-flag clear (already idempotent below).
        let norm = self.creatures.get(&guid).map_or(0, |c| c.info.faction);
        if self.object_get_field(guid, offsets::UNIT_FIELD_FACTIONTEMPLATE) != norm {
            let _ =
                self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), norm);
        }
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags & !PLUCKY_UNIT_NPC_FLAG_GOSSIP,
        );
        self.do_cast_spell_if_can(guid, PLUCKY_SPELL_CHICKEN, CastTarget::SelfCast);
    }

    /// `plucky_receive_emote`.
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn plucky_receive_emote(&mut self, guid: ObjectGuid, _player: ObjectGuid, emote: u32) {
        // Gossip flag read.
        let has_gossip =
            self.object_get_field(guid, offsets::UNIT_NPC_FLAGS) & PLUCKY_UNIT_NPC_FLAG_GOSSIP != 0;
        // Beckon/chicken arms :
        // friendly faction + gossip flag ride the existing emote
        // gates; the quest-status gate stays approximate (quest
        // seam, not modeled).
        if emote == PLUCKY_TEXTEMOTE_BECKON && !has_gossip {
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                PLUCKY_UNIT_NPC_FLAG_GOSSIP,
            );
            self.do_cast_spell_if_can(guid, PLUCKY_SPELL_HUMAN, CastTarget::SelfCast);
            return;
        }
        if emote == PLUCKY_TEXTEMOTE_CHICKEN && !has_gossip {
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                PLUCKY_UNIT_NPC_FLAG_GOSSIP,
            );
            self.do_cast_spell_if_can(guid, PLUCKY_SPELL_HUMAN, CastTarget::SelfCast);
            self.handle_emote_command(guid, PLUCKY_EMOTE_WAVE);
        }
    }

    /// `plucky_update`.
    pub(super) fn plucky_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Reset arm : `normFaction` / `RemoveFlag` need faction
        // + flag helpers; the timer below is implemented.
        let due = {
            let Some(s) = self.plucky_state_mut(guid) else {
                return;
            };
            if s.reset_timer_ms < diff_ms {
                true
            } else {
                s.reset_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `set_faction_template_id(m_uiNormFaction)`;
            // `m_uiNormFaction` is the spawn template faction
            // (`c.info.faction`; captured at `reset`).
            let faction = self.creatures.get(&guid).map_or(0, |c| c.info.faction);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                faction,
            );
            // Reset tail.
            let _ = self.object_remove_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                PLUCKY_UNIT_FLAG_SPAWNING,
            );
            if let Some(s) = self.plucky_state_mut(guid) {
                s.reset_timer_ms = 120_000;
            }
            self.enter_evade_mode(guid);
        }
    }

    pub(crate) fn grenka_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut GrenkaBloodscreechAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::GrenkaBloodscreech(s)) => Some(s),
            _ => None,
        })
    }

    /// `grenka_reset`.
    /// Ctor resets `m_bHasFled` only ; wave/timer ctor
    /// literals live in `new`. Ctor flag/visibility/loot arms :
    /// NEEDS-MAP-HELPER.
    pub(super) fn grenka_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.grenka_state_mut(guid) {
            s.has_fled = false;
        }
    }

    /// `grenka_do_summon`.
    fn grenka_do_summon(&mut self, guid: ObjectGuid, index: usize) {
        // `DoSpawnCreature(..., MINUTE * IN_MILLISECONDS)` = 60_000.
        if let Some(h) = GRENKA_HARPIES.get(index) {
            self.summon_creature(
                h.0,
                Position::new(h.1, h.2, h.3, h.4),
                guid,
                FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD,
                60_000,
            );
        }
    }

    /// `grenka_just_summoned`: `m_PlayerGuid` is set by the Test
    /// of Endurance event script.
    pub(super) fn grenka_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        let player = self
            .grenka_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
        // `pSummoned->AI->AttackStart(pPlayer)` gated on player alive
        //.
        if !player.is_empty() && self.unit_is_alive(player) {
            self.attack_start(summoned, player);
        }
    }

    /// `grenka_summoned_creature_just_died`
    ///.
    #[allow(clippy::unused_self)]
    pub(super) fn grenka_summoned_creature_just_died(
        &mut self,
        _guid: ObjectGuid,
        _victim: ObjectGuid,
    ) {
        // NEEDS-MAP-HELPER: summoned-loot clear.
    }

    /// `grenka_update`.
    pub(super) fn grenka_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (wave, fled) = self
            .grenka_state_mut(guid)
            .map_or((0, true), |s| (s.wave, s.has_fled));
        if fled {
            return;
        }
        let due = {
            let Some(s) = self.grenka_state_mut(guid) else {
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
            // Waves 0-2 only; case 2 sets no timer (falls through with
            // the expired timer).
            match wave {
                0 => {
                    self.grenka_do_summon(guid, 0);
                    if let Some(s) = self.grenka_state_mut(guid) {
                        s.timer_ms = 15_000;
                        s.wave = 1;
                    }
                }
                1 => {
                    self.grenka_do_summon(guid, 1);
                    self.grenka_do_summon(guid, 2);
                    if let Some(s) = self.grenka_state_mut(guid) {
                        s.timer_ms = 15_000;
                        s.wave = 2;
                    }
                }
                2 => {
                    self.grenka_do_summon(guid, 3);
                    // `RemoveFlag(UNIT_FIELD_FLAGS,
                    // UNIT_FLAG_SPAWNING | UNIT_FLAG_PACIFIED |
                    // UNIT_FLAG_IMMUNE_TO_NPC)` + `SetVisibility(
                    // VISIBILITY_ON)`.
                    self.set_visibility(guid, UnitVisibility::On);
                    let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags
                            & !(GRENKA_UNIT_FLAG_SPAWNING
                                | GRENKA_UNIT_FLAG_PACIFIED
                                | GRENKA_UNIT_FLAG_IMMUNE_TO_NPC),
                    );
                    let player = self
                        .grenka_state_mut(guid)
                        .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
                    if self.players.contains_key(&player) {
                        self.attack_start(guid, player);
                    }
                    if let Some(s) = self.grenka_state_mut(guid) {
                        s.wave = 3;
                    }
                }
                _ => {}
            }
        }
        // Base update combat arm.
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Flee at 15% with a victim.
        if !fled && self.creature_health_percent(guid) < 15.0 {
            if let Some(s) = self.grenka_state_mut(guid) {
                s.has_fled = true;
            }
            self.do_flee(guid, false);
        }
    }

    /// `colossus_just_died`.
    pub(super) fn colossus_just_died(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: saved-variable read/write
        // (hive-reward var) + world event timer;
        // entry match below is implemented.
        let _ = match self.object_entry(guid) {
            Some(COLOSSUS_NPC_ZORA) => Some(COLOSSUS_TEXT_ZORA),
            Some(COLOSSUS_NPC_ASHI) => Some(COLOSSUS_TEXT_ASHI),
            Some(COLOSSUS_NPC_REGAL) => Some(COLOSSUS_TEXT_REGAL),
            _ => None,
        };
    }

    // ===== unresolved (integrator follow-ups) =====
    // NO-DISPATCHER-YET (implemented in the same naming shape, new dispatcher
    // needed; `script_name`):
    // - `lazy_peon_on_script_event`: `OnScriptEventHappened`.
    // - `magrami_spetre_just_reached_home`.
    // - `magrami_spetre_update_corpse`: `UpdateAI_corpse`.
    // - `jaina_enter_combat`: `EnterCombat`.
    // - `omen_on_remove_from_world`: `OnRemoveFromWorld`
    //   (game-event stop).
    // - `solenor_on_script_event`.
    // - `plucky_receive_emote`: `ReceiveEmote`.
    // - `artorius_on_script_event`.
    // - `yeti_move_in_line_of_sight`: empty base
    //   override suppressing proximity aggro; implemented as a no-op hook.
    // - `piznik_just_respawned`: empty base
    //   chain; implemented as a NEEDS-only hook.
    // ESCORT-FRAMEWORK (follow-up escort-content slice owns every
    // script below; S7 proved the pattern with Galen/Willix):
    // - `npc_ruul_snowhoof` , `npc_torek`
    // , `npc_feero_ironhand`.
    // - `npc_plains_vision`.
    // - `npc_remtravel` / `npc_therylune` / `npc_volcor`
    // (`/429/842`).
    // - `npc_melizza_brimvil` / `npc_dalinda_malem` / `npc_cork_gizelton`
    // (`/156/777`).
    // - `npc_stinky_ignatz`.
    // - `npc_arkonarin` / `npc_arei` (`/463`).
    // - `npc_keeper_remulos`.
    // - `npc_yehkinya`.
    // - `npc_gilthares_firebough` / `npc_wizzle` (`/322`).
    // - `npc_lakota_windsong` / `npc_paoka_swiftmountain`
    // (`/113`).
    // - `npc_ame01`.
    // FOLLOWER-FRAMEWORK (FollowerAI-derived; S8 owns the framework,
    // S8b converted every script below except the snufflenose GO-use
    // remainder, which is narrowed to the GO-entity slice S12):
    // - `npc_mist` -> Mist, MistAi, quest-accept/move_in_line_of_sight/
    //   just_respawned (credit + complete + death/abandon cleanup
    //   proven via framework tests).
    // - `npc_kerlonian` -> Kerlonian, KerlonianAi, quest-accept/reset/
    //   move_in_line_of_sight/spell_hit/just_respawned/escort-update
    //   (sleep timer + Liladris credit + Awaken wake; S8b tests).
    // - `npc_threshwackonator` -> no state, gossip-select/move_in_line_of_sight
    //   (Gelkak credit + hostile turn + leader attack; S8b tests).
    // - `npc_rabid_thistle_bear` -> RabidThistleBear, RabidThistleBearAi,
    //   trap dummy + escort-update/just_respawned (morph + captured
    //   follow + 300 s timer; S8b tests).
    // - `npc_tooga` -> Tooga, ToogaAi, quest-accept/reset/
    //   move_in_line_of_sight/movement_inform/escort-update (Torta
    //   credit + post-event machine + water-point complete; S8b tests).
    // - `npc_ringo` -> Ringo, RingoAi, quest-accept/reset/
    //   move_in_line_of_sight/spell_hit/just_respawned/escort-update
    //   (faint/revive + Spraggle credit + end-event machine; S8b tests).
    // NEEDS-MAP-HELPER (call-site comments carry exact positions):
    // faction (`SetFactionTemplateId`/`RestoreFaction`, incl. fae 14/16/33/35/
    // 495/1608/634); visibility; `GetOrientation`; `GetContactPoint`;
    // `SetHomePosition`/`SetRespawnDelay+Time`/`SaveRespawnTime` (incl. DRSS
    // scaling, DAY=86_400, SCENE_BLOCK_TIME=900_000);
    // entry morphs (now `creature_update_entry`);
    // `SetDefaultMovementType`/`MoveIdle`/`MoveHome`/`MoveFollow` (incl.
    // `PET_FOLLOW_DIST`=2.0, `PET_FOLLOW_ANGLE`=pi/2) / walk mode
    // (now `set_walk`);
    // `SetFacingToObject`; emote states/commands (now
    // `unit_set_emote_state`/`handle_emote_command`);
    // fly mode (now `unit_set_fly`);
    // `SetStandState` (implemented where possible via `unit_set_byte`);
    // `LoadCreatureAddon`; `SetVirtualItem`;
    // `SetLootRecipient`/loot.clear; `RemoveAllAttackers`/`DeleteThreatList`/
    // `CombatStop`; `AddCreatureState`/`ClearCreatureState`/`SetPower`/mana
    // percent; `RemoveGuardians`; `UpdateLeashExtensionTime`; threat-list size
    // read (`threat_targets_sorted(guid).len`) and `modify_threat_percent_of`
    // ARE available and implemented; timed `DespawnOrUnsummon`/`RemoveCorpse`/
    // `AddObjectToRemoveList`/`DisappearAndDie`/`SummonGameObject`;
    // `GetDistance(spell)` range gates; `GetRandomPoint`; `GetSpeed` reads;
    // mana/hp percent for Romankhan sanity; quest credit
    // (`GroupEventHappens`/`GetQuestStatus`/`FailQuest`/`KilledMonsterCredit`/
    // `GetPlayerForEscort`); gossip-guild npc-flag words are
    // implemented via `object_get/set_field`; `GetCharmerOrOwner`;
    // `GetGuardianCountWithEntry`; spell-family `IsFitToFamily`;
    // `GetMap->GetUnit` cross lookups (player lookups approximated via
    // `self.players`); player-summoned `SummonCreature`; cross-AI calls
    // (`AttackStart` on siblings, Remulos outro, `m_simoneGuid` link,
    // crystalline-tear quest glue); world/game-event state (war-effort vars,
    // `SendBroadcastTextToWorld`, `PlayDistanceSound`, game-event start/stop,
    // `AreaExplored`); raw-string say/emote arms (now
    // `monster_say_text`, numeric ids via `do_script_text`);
    // pheromone `IsFitToFamily`;
    // `EMOTE_CRAWL` (undefined source); Omen firework/respawn timers;
    // UpdateSpellsList (DB spell list); timed `ForcedDespawn` arms (delays in
    // comments; immediate arm is `despawn_creature_now(guid, 0)`).
    // NOTE-DROPPED (unused = clippy error at integration; kept here for the
    // record): escort-quest ids + `FACTION_ESCORTEE`/say (ashenvale);
    // `QUEST_LAZY_PEONS` + `EMOTE_WORKING` (durotar); `QUEST_GERENOS_ORDERS`
    // (stonetalon, quest glue); `NPC_MURKDEEP`/`AREATRIGGER_WANTED` (darkshore
    // areatrigger); `FACTION_NEUTRAL/ENNEMY` (desolace); quest-handler ids +
    // `SPELL_JAINA_WATER_ELEMENTAL` + combat sound (dustwallow); `SPELL_CLEAVE`/
    // `SPELL_STARFALL`/sounds/`GAME_EVENT_MINIONS_OF_OMEN`/OMEN coords (omen);
    // escort spells + `NPC_ERANIKUS_TYRANT`/`NPC_REMULOS`(kept as enter-evade
    // lookup? no — `ERANIKUS_NPC_REMULOS` kept, escort-only ids dropped) +
    // `EMOTE_ERANIKUS_REDEEM` + outtro says (moonglade);
    // `QUEST_STAVE_OF_ANCIENTS` + `SPELL_FOOLS_PLIGHT` (solenor/artorius, player
    // cast); hive world-state vars (colossus); crystal GO + poses + guid list
    // (larksbane); `QUEST_A_PAWN_ON_THE_ETERNAL_BOARD` + `ITEM_SCEPTER` +
    // `POINT_ID_GATE/SCEPTER` + `EMOTE_SCEPTER` + AQ `UNIT_FLAG_*` bits
    // (anachronos); `QUEST_FIELD_DUTY*` + Hunter-Killer dest consts (silithus);
    // `QUEST_SCOOP` (plucky); `FACTION_*` sets (twiggy/plucky); affray/`QUEST`
    // ids + step-2 says + `NPC_BIG_WILL` (twiggy); `m_uiInitTimer` (krug);
    // `m_uiNormFaction` (plucky); `m_playerGUID` (piznik); `m_guidMagnet`
    // (magrami); `m_moundGUID` (foulweald); `m_uiFoolsPlightTimer`/
    // `m_playerGUID` (inconspicuous); Twiggy `m_uiEventTimer`/
    // `m_uiChallengerCount`/`m_uiChallengerDeath_Timer`/`m_bigWillGUID`;
    // `SAY_*` for escort-only texts; `SPELL_DESTROY_KARANG_S_BANNER_1`;
    // `SPELL_ELEMENTALS`/`SPELL_FEED_PASSIVE` (sarilus gossip).
    // Other kinds in the assigned files (NOT implemented; GO/instance kinds are
    // already done — listed for census only):
    // - GO: `go_foulweald_totem_mound` + `FoulwealdTotemMoundEvent`
    //   (ashenvale); `go_bay_of_storms` (azshara); `go_ghost_magnet` +
    //   `go_hand_of_iruxos` (desolace); `go_seal_of_ascension` (unforged/forged)
    //   (dustwallow); `go_corrupted_plant` + `go_wind_stone` (felwood);
    //   `go_scarab_gong` (silithus); `go_crystalline_tear` (quest GO, silithus);
    //   `go_inconspicuous_landmark` (ungoro); `go_panther_cage` (barrens).
    // - Quest/gossip: QuestAccept/Rewarded/Hello/Select handlers for ruul,
    //   torek, dalinda, cork, rigger, tervosh, archmage? no — tervosh quest
    //   handlers, emberstrife, scepter? no — solanor/solenor, crystalline tear,
    //   larksbane, field duty, twiggy? no areatrigger, ame01, ringo, simone,
    //   krug, yehkinya, polly? no — sarilus, wizzle? no — paoka, lakota, plucky,
    //   artorius? no.
    // - Arealtrigger: `at_murloc_camp`, `at_sentry_point`, `at_twiggy_flathead`,
    //   `at_scent_larkorwi`, `AreaTrigger_at_irontree_wood`.
    // - Event: `king_of_foulweald`, `event_test_of_endurance`,
    //   `event_principle_source`, `ProcessEventId_event_test_of_endurance`.
    // - Aura: `spell_bleakheart_hellfire`.
    // - Spell: `SimoneSeductressChainLightning`, `spell_trigger_omen_*`,
    //   `spell_peon_wake_up` (dummy), `spell_conjure_rift` (dummy),
    //   `spell_terenthis_quest`, `spell_beached_sea_creature_quest`,
    //   `KingOfFoulwealdAuraCheck`.

    fn training_dummy_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TrainingDummyAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TrainingDummy(s)) => Some(s),
            _ => None,
        })
    }

    fn summon_debug_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SummonDebugAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SummonDebug(s)) => Some(s),
            _ => None,
        })
    }

    /// `training_dummy_reset`.
    pub(super) fn training_dummy_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.training_dummy_state_mut(guid) {
            s.combat_timer_ms = 15_000;
            s.attackers.clear();
        }
    }

    /// `training_dummy_attack_start` (empty) + `Aggro`.
    /// The empty `AttackStart` replaces the drive chase sync; `Aggro` drops
    /// chase via the ai `combat_movement` flag.
    #[allow(clippy::unused_self)]
    pub(super) fn training_dummy_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    pub(super) fn training_dummy_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
    }

    /// `training_dummy_add_attacker`: refresh
    /// the last-seen timestamp, inserting unknown attackers.
    fn training_dummy_add_attacker(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        let now = self.now_ms;
        if let Some(s) = self.training_dummy_state_mut(guid) {
            if let Some(slot) = s.attackers.iter_mut().find(|(g, _)| *g == attacker) {
                slot.1 = now;
            } else {
                s.attackers.push((attacker, now));
            }
        }
    }

    /// `training_dummy_damage_taken`.
    pub(super) fn training_dummy_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        self.training_dummy_add_attacker(guid, attacker);
    }

    /// `training_dummy_spell_hit` (1115-1119; `ToUnit` filter folded:
    /// the `caster` of a spell hit is recorded directly).
    pub(super) fn training_dummy_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        _spell_id: u32,
    ) {
        self.training_dummy_add_attacker(guid, caster);
    }

    /// `training_dummy_update`.
    pub(super) fn training_dummy_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.ai_in_combat(guid) {
            return;
        }
        let due = {
            let Some(s) = self.training_dummy_state_mut(guid) else {
                return;
            };
            if s.combat_timer_ms <= diff_ms {
                true
            } else {
                s.combat_timer_ms -= diff_ms;
                false
            }
        };
        if !due {
            return;
        }
        // 10 s attacker prune : drop attackers
        // gone from the world, wipe threat (`-101`) for entries older
        // than 10 s, then evade on an empty threat list.
        let now = self.now_ms;
        let attackers = self
            .training_dummy_state_mut(guid)
            .map(|s| s.attackers.clone())
            .unwrap_or_default();
        let mut kept = Vec::with_capacity(attackers.len());
        for (attacker, seen) in attackers {
            let in_world =
                self.creatures.contains_key(&attacker) || self.players.contains_key(&attacker);
            if !in_world {
                continue;
            }
            if now.saturating_sub(seen) > 10_000 {
                self.modify_threat_percent_of(guid, attacker, -101);
                continue;
            }
            kept.push((attacker, seen));
        }
        if let Some(s) = self.training_dummy_state_mut(guid) {
            s.attackers = kept;
        }
        if self.threat_targets_sorted(guid).is_empty() {
            self.enter_evade_mode(guid);
        }
        if let Some(s) = self.training_dummy_state_mut(guid) {
            s.combat_timer_ms = 15_000;
        }
    }

    /// `summon_debug_reset` + `JustDied`.
    pub(super) fn summon_debug_reset(&mut self, guid: ObjectGuid) {
        let summons = self
            .summon_debug_state_mut(guid)
            .map(|s| std::mem::take(&mut s.summons))
            .unwrap_or_default();
        for summon in summons {
            // `TemporarySummon::UnSummon()` (`TemporarySummon.cpp:245-260`):
            // combat-stop + inform summoner + remove, with no respawn
            // staging; the `u32::MAX` arm is the faithful equivalent.
            self.despawn_creature_now(summon, u32::MAX);
        }
        if let Some(s) = self.summon_debug_state_mut(guid) {
            s.summon_count = 0;
        }
    }

    pub(super) fn summon_debug_just_died(&mut self, guid: ObjectGuid) {
        self.summon_debug_reset(guid);
    }

    /// `summon_debug_update`.
    pub(super) fn summon_debug_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        if self.unit_victim(guid).is_none() {
            return;
        }
        let full = self
            .summon_debug_state_mut(guid)
            .is_some_and(|s| s.summon_count >= 200);
        if full {
            return;
        }
        if let Some(pos) = self.unit_position(guid) {
            let created = self.summon_creature(
                SUMMON_DEBUG_NPC_ENTRY,
                Position::new(pos.x, pos.y, pos.z, 0.0),
                guid,
                SUMMON_DEBUG_TEMPSUMMON_MANUAL,
                0,
            );
            if let Some(s) = self.summon_debug_state_mut(guid) {
                s.summon_count += 1;
                if let Some(created) = created {
                    s.summons.push(created);
                }
            }
        }
    }
}
