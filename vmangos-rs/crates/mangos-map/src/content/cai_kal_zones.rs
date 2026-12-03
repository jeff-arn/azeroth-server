//! Kalimdor zone scripts + world custom NPCs (zone/world lane).
//!
//! Lane `cai_kal_zones`: per-script consts + state (31 `*Ai` zone structs
//! plus the `TrainingDummy` / `SummonDebug` custom NPCs, which ride here per
//! the Option-B boundary ruling) and the `Map` bodies. Shared content-script
//! dispatch (`CreatureScriptAi` variants, `for_script` arms,
//! `creature_script_*` arms) stays in the parent `content` module and routes
//! here.
//!
//! Fork: `vmangos/src/scripts/kalimdor/` (zone files per the moved census
//! below) + `custom_creatures.cpp` (training dummy / summon debug).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_kal_zones (consts + state) =====
// Kalimdor-zone CreatureAI transcription (mechanical, VMaNGOS -> vmangos-rs).
// Sources (fork `vmangos/src/scripts/kalimdor/`):
// - `ashenvale/ashenvale.cpp` (whole file)
// - `azshara/azshara.cpp` (whole file)
// - `darkshore/darkshore.cpp` (whole file)
// - `desolace/desolace.cpp` (whole file)
// - `durotar/durotar.cpp` (whole file)
// - `dustwallow_marsh/dustwallow_marsh.cpp` (whole file)
// - `felwood/felwood.cpp` (whole file)
// - `moonglade/boss_omen.cpp` + `moonglade/boss_omen.h`
// - `moonglade/moonglade.cpp` (`boss_eranikus` only)
// - `mulgore/mulgore.cpp` (whole file)
// - `silithus/silithus.cpp` (whole file)
// - `stonetalon_mountains/stonetalon_mountains.cpp` (whole file)
// - `tanaris/tanaris.cpp` (whole file)
// - `teldrassil/teldrassil.cpp` (whole file)
// - `the_barrens/the_barrens.cpp` (whole file)
// - `thousand_needles/thousand_needles.cpp` (whole file)
// - `ungoro_crater/ungoro_crater.cpp` (whole file)
// - `winterspring/winterspring.cpp` (whole file)
// Shapes mirror `boss_herod` / `mob_scarlet_trainee` in content.rs:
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
// (N) = transcribed, needs new dispatcher (see unresolved).
// Dropped consts/fields (unused = clippy error at integration) are listed
// in unresolved NOTE-DROPPED.

// ---- `npc_enraged_foulweald` (`ashenvale.cpp` enum, cpp 36-45) ----
// QUEST_FREEDOM_TO_RUUL (6482), NPC_T_* (3921/3922/3926), SAY_RUUL_END
// (8265), FACTION_ESCORTEE (33): escort-quest glue only; dropped.
const FOULWEALD_SPELL_CORRUPTED_STRENGTH: u32 = 20_514;
// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (`ObjectDefines.h`); same kind value
// as `RFD_TEMPSUMMON_DEAD_DESPAWN`.
const FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;
const FOULWEALD_SAY_ATTACK_BANNER: i32 = 8398;
// SPELL_DESTROY_KARANG_S_BANNER_1 (20786): position-target cast, no
// helper; dropped (see unresolved).
const FOULWEALD_SPELL_DESTROY_BANNER_2: u32 = 20_783;
const FOULWEALD_GO_KARANG_BANNER: u32 = 178_205;
const FOULWEALD_GO_MOUND: u32 = 178_206;
// GO_KARANG_S_LIGHT (178207): GO-AI glue only; dropped.

// ---- `mob_maws` (`azshara.cpp` enum, cpp 33-42) ----
const MAWS_SPELL_DARK_WATER: u32 = 25_743;
const MAWS_SPELL_FRENZY: u32 = 19_812;
const MAWS_SPELL_RAMPAGE: u32 = 25_744;
const MAWS_GO_BAY_OF_STORMS: u32 = 180_670;
// EMOTE_THE_BEAST_RETURNS (11160): world broadcast, no helper; dropped
// (see unresolved).
/// `FACTION_MONSTER` (14) for the reset walk-mode read (S-41F).
const MAWS_FACTION_MONSTER: u32 = 14;
// `ronde` out-of-combat waypoints (`azshara.cpp:49-57`).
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

// ---- `LazyPeons` (`durotar.cpp` enums, cpp 29-49) ----
// QUEST_LAZY_PEONS (5441), GO_LUMBERPILE (175784): quest/GO ids read via
// helpers below; GO id kept.
const LAZY_PEON_SPELL_BUFF_SLEEP: u32 = 17_743;
const LAZY_PEON_SPELL_AWAKEN_PEON: u32 = 19_938;
const LAZY_PEON_SAY_SPELL_HIT: i32 = 5774;
const LAZY_PEON_ENTRY: u32 = 10_556;
const LAZY_PEON_GO_LUMBERPILE: u32 = 175_784;
// EMOTE_WORKING (234 = EMOTE_STATE_WORK_CHOPWOOD, SharedDefines.h:535):
// emote-state write has no helper; dropped (see unresolved).
// States (`durotar.cpp:41-49`).
const LAZY_PEON_STATE_SLEEPING: u8 = 0;
// STATE_START_MOVING_TO_LUMBERPILE (1) / STATE_MOVING_TO_LUMBERPILE (2):
// matched by position below; named consts unused by the port, dropped.
const LAZY_PEON_STATE_WORKING: u8 = 3;
const LAZY_PEON_STATE_MOVING_BACK: u8 = 4;
const LAZY_PEON_STATE_WAKEUP: u8 = 5;

// ---- `npc_piznik` (`stonetalon_mountains.cpp`, cpp 33-47) ----
const PIZNIK_NPC_AMBUSHER_A: u32 = 3998;
const PIZNIK_NPC_AMBUSHER_B: u32 = 4001;
const PIZNIK_NPC_AMBUSHER_C: u32 = 4003;
/// `TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN` (`ObjectDefines.h:62`).
const PIZNIK_TEMPSUMMON_TIMED_OR_CORPSE: u32 = 2;
/// `MOVE_PATHFINDING` (`MotionMaster.h:71`); same bit as
/// `RFD_MOVE_PATHFINDING`, restated per-script.
const PIZNIK_MOVE_PATHFINDING: u32 = 0x001;
/// `UNIT_FLAG_IMMUNE_TO_NPC | UNIT_FLAG_PVP`
/// (`UnitDefines.h:550,553`) for the event flag flips (S-41F).
const PIZNIK_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
const PIZNIK_UNIT_FLAG_PVP: u32 = 0x0000_1000;
/// `FACTION_ESCORT_N_FRIEND_ACTIVE` (`ScriptMgr.h:103`) for the
/// sticky start-event faction (S-41F).
const PIZNIK_FACTION_ESCORT_FRIEND_ACTIVE: u32 = 495;
// Event phases (`stonetalon_mountains.cpp:34-39`).
const PIZNIK_PHASE_INIT: u8 = 0;
const PIZNIK_PHASE_SECOND_WAVE: u8 = 1;
const PIZNIK_PHASE_THIRD_WAVE: u8 = 2;
const PIZNIK_PHASE_END: u8 = 3;

// ---- `npc_murkdeep` (`darkshore.cpp` enum, cpp 919-934) ----
// NPC_MURLOC_COATRUNNER (2202), NPC_MURLOC_WARRIOR (2205),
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
// `UNIT_FLAG_IMMUNE_TO_NPC/PLAYER` (`UnitDefines.h:549-550`).
const MURKDEEP_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
const MURKDEEP_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x0000_0100;
// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` kind 1 reuses
// `FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD`; summon-coords table (cpp 936).
const MURKDEEP_SUMMON_POINTS: [(f32, f32, f32); 3] = [
    (4_984.772, 596.975, -1.172),
    (4_989.618, 599.53, -1.291),
    (4_979.62, 593.845, -0.881),
];

// ---- `npc_magrami_spetre` (`desolace.cpp` enum, cpp 285-297) ----
// NPC_MAGRAMI_SPECTRE (11560), GO_GHOST_MAGNET (177746),
// GO_GHOST_MAGNET_AURA (177749), SPELL_DESTROY_MAGNET (19571),
// SPELL_PLACE_GHOST_MAGNET (19588): GO-AI glue only; dropped.
const MAGRAMI_SPELL_CURSE_OF_THE_FALLEN: u32 = 18_159;
const MAGRAMI_SPELL_BLUE_AURA: u32 = 17_327;
const MAGRAMI_SPELL_GREEN_AURA: u32 = 18_951;
/// `MOVE_PATHFINDING` (`MotionMaster.h:71`); same bit as
/// `RFD_MOVE_PATHFINDING`, restated per-script.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const MAGRAMI_MOVE_PATHFINDING: u32 = 0x001;
// FACTION_NEUTRAL (634), FACTION_ENNEMY (16): faction helper missing;
// dropped (see unresolved).

// ---- `npc_archmage_tervosh` (`dustwallow_marsh.cpp` enum, cpp 37-57) ----
// QUEST_MISSING_DIPLO_PT14 (1265), QUEST_MISSING_DIPLO_PT16 (1324),
// NPC_TERVOSH (4967), NPC_SENTRY_POINT_GUARD is below, TERVOSH_SAY (1751),
// SPELL_PROUDMOORES_DEFENSE (7120): quest-handler glue only; dropped.
const TERVOSH_SPAWN_DURATION_MS: u32 = 60_000;
const TERVOSH_SPELL_TELEPORT_VISUAL_1: u32 = 7141;
const TERVOSH_SPELL_TELEPORT_VISUAL_2: u32 = 7077;
/// `EMOTE_ONESHOT_SALUTE` (66, `SharedDefines.h:519`).
const TERVOSH_EMOTE_SALUTE: u32 = 66;
const TERVOSH_NPC_SENTRY_POINT_GUARD: u32 = 5085;
// Script phases (`dustwallow_marsh.cpp:51-56`).
const TERVOSH_PHASE_PREPARE_TO_ARRIVE: u32 = 0;
const TERVOSH_PHASE_ARRIVE: u32 = 1;
const TERVOSH_PHASE_GUARDS_SALUTE: u32 = 2;
const TERVOSH_PHASE_WAITING: u32 = 4;
const TERVOSH_PHASE_TELEPORT_BACK: u32 = 5;
// MDQP_GUARDS_RESTORE_MOVEMENT (3): unused in fork; dropped.

// ---- `npc_lady_jaina_proudmoore` (`dustwallow_marsh.cpp` enum, cpp 269-280) ----
// QUEST_JAINAS_AUTOGRAPH (558), QUEST_MISSING_DIPLO_PT17 (1267),
// NPC_SUMMONED_WATER_ELEMENTAL (10955): gossip/quest glue or NEEDS (guardian
// count); dropped (see unresolved).
const JAINA_SPELL_FIREBALL: u32 = 20_678;
const JAINA_SPELL_FIREBLAST: u32 = 20_679;
const JAINA_SPELL_BLIZZARD: u32 = 20_680;
const JAINA_SPELL_TELEPORT: u32 = 20_682;
// SPELL_JAINA_WATER_ELEMENTAL (20681): gated by guardian count (no helper);
// dropped (see unresolved).
// Enter-combat sound (5882): no sound helper; dropped (see unresolved).

// ---- `npc_emberstrife` (`dustwallow_marsh.cpp` enum, cpp 591-599) ----
const EMBERSTRIFE_EMOTE_FRENZY_KILL: i32 = 7797;
const EMBERSTRIFE_EMOTE_WEAKENED: i32 = 11_476;
const EMBERSTRIFE_SPELL_FRENZY: u32 = 8269;
const EMBERSTRIFE_SPELL_CLEAVE: u32 = 19_983;
const EMBERSTRIFE_SPELL_FLAME_BREATH: u32 = 9573;

// ---- `npc_cursed_ooze` / `npc_tainted_ooze` (`felwood.cpp` enum, cpp 30-36) ----
const OOZE_SPELL_CURSED: u32 = 13_483;
const OOZE_SPELL_TAINTED: u32 = 3335;
const OOZE_SPELL_QUEST_CURSED_JAR: u32 = 15_698;
const OOZE_SPELL_QUEST_TAINTED_JAR: u32 = 15_699;

// ---- `boss_omen` (`moonglade/boss_omen.h` enum, h 8-23) ----
// NPC_OMEN (15467): entry id, unused by hooks; dropped.
const OMEN_SPELL_ELUNES_CANDLE: u32 = 26_374;
const OMEN_SPELL_OMENS_MOONLIGHT: u32 = 26_392;
const OMEN_SPELL_SELF_DAMAGE: u32 = 26_544;
// SPELL_FIREWORK_EFFECT (25495), SPELL_CLEAVE (20677), SPELL_STARFALL
// (26540): DB spell-list / commented-out only; dropped.
// SOUND_CHARACTER_SPLASH (1097), SOUND_HYDRA_SPECIAL_AGGRO (8460):
// game-event glue only; dropped.
// GAME_EVENT_MINIONS_OF_OMEN (43): game-event system; dropped.
// Omen summon/home coords (`boss_omen.h:37-38`): game-event glue only;
// dropped (see unresolved).
// Movement chain (`boss_omen.cpp:23-37`).
const OMEN_MOVE_PATHFINDING: u32 = 0x001;
const OMEN_MOVE_RUN_MODE: u32 = 0x004;
const OMEN_HOME: (f32, f32, f32) = (7_542.5, -2_870.67, 459.498);

// ---- `boss_eranikus` (`moonglade.cpp` enums, cpp 31-111 + 937-951) ----
const ERANIKUS_SPELL_ACID_BREATH: u32 = 24_839;
const ERANIKUS_SPELL_NOXIOUS_BREATH: u32 = 24_818;
const ERANIKUS_SPELL_SHADOWBOLT_VOLLEY: u32 = 25_586;
const ERANIKUS_SPELL_ARCANE_CHANNELING: u32 = 23_017;
const ERANIKUS_SPELL_ERANIKUS_REDEEMED: u32 = 25_846;
// SPELL_CONJURE_RIFT (25813), SPELL_HEALING_TOUCH (23381), SPELL_REGROWTH
// (20665), SPELL_REJUVENATION (20664), SPELL_STARFIRE (21668),
// SPELL_THROW_NIGHTMARE_OBJECT (25004): escort-spell / quest-dummy glue;
// dropped.
const ERANIKUS_NPC_TYRANDE_WHISPERWIND: u32 = 15_633;
const ERANIKUS_NPC_ELUNE_PRIESTESS: u32 = 15_634;
// NPC_ERANIKUS_TYRANT (15491), NPC_NIGHTMARE_PHANTASM (15629),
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
/// `TEMPSUMMON_CORPSE_DESPAWN` (`ObjectDefines.h:65`); same kind value as
/// `RAZORGORE_TEMPSUMMON_CORPSE_DESPAWN`.
const ERANIKUS_TEMPSUMMON_CORPSE_DESPAWN: u32 = 5;
const ERANIKUS_MAX_PRIESTESS: u8 = 7;
const ERANIKUS_MOVE_PATHFINDING: u32 = 0x001;
const ERANIKUS_MOVE_RUN_MODE: u32 = 0x004;
const ERANIKUS_NPC_REMULOS: u32 = 11_832;
/// `UNIT_FLAG_SPAWNING | UNIT_FLAG_PACIFIED`
/// (`UnitDefines.h:542,558`) for the sub-20% evade arm (S-41F).
const ERANIKUS_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const ERANIKUS_UNIT_FLAG_PACIFIED: u32 = 0x0002_0000;
/// `UNIT_STAND_STATE_DEAD` (`UnitDefines.h:109`); `STAND`/`KNEEL` reuse
/// `STAND_STATE_STAND`/`STAND_STATE_KNEEL`.
const ERANIKUS_STAND_STATE_DEAD: u8 = 7;
/// `EMOTE_ONESHOT_BOW` (`SharedDefines.h:471`).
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

// ---- `npc_solenor` (`silithus.cpp` enum, cpp 201-220) ----
// SPELL_FOOLS_PLIGHT (23504): quest spell cast by players, no hook
// reads it; dropped.
const SOLENOR_SPELL_SOUL_FLAME: u32 = 23_272;
const SOLENOR_SPELL_DREADFUL_FRIGHT: u32 = 23_275;
const SOLENOR_SPELL_CREEPING_DOOM: u32 = 23_589;
const SOLENOR_SPELL_CRIPPLING_CLIP: u32 = 23_279;
const SOLENOR_EMOTE_IMMOBILIZED: i32 = 9785;
/// `UNIT_NPC_FLAG_GOSSIP` (`silithus.cpp:260`, Nelson reset).
const SOLENOR_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
const SOLENOR_SPELL_FROST_TRAP: u32 = 13_810;
const SOLENOR_NPC_NELSON_THE_NICE: u32 = 14_536;
/// `NPC_SOLENOR_THE_SLAYER` (`silithus.cpp:215`) for the transform
/// morph (S-41F).
const SOLENOR_NPC_THE_SLAYER: u32 = 14_530;
const SOLENOR_NPC_SOLENOR_THE_SLAYER: u32 = 14_530;
const SOLENOR_NPC_THE_CLEANER: u32 = 14_503;
// QUEST_STAVE_OF_THE_ANCIENTS (7636): quest-gossip glue; dropped.
// Wing Clip rank 3 (14268): spell-hit gate id; read.
const SOLENOR_SPELL_WING_CLIP_R3: u32 = 14_268;
/// `EMOTE_ONESHOT_LAUGH` (`SharedDefines.h`).
const SOLENOR_EMOTE_LAUGH: u32 = 11;

// ---- `npc_colossus` (`silithus.cpp` enum, cpp 503-513) ----
const COLOSSUS_SPELL_COLOSSAL_SMASH: u32 = 26_167;
const COLOSSUS_NPC_ZORA: u32 = 15_740;
const COLOSSUS_NPC_REGAL: u32 = 15_741;
const COLOSSUS_NPC_ASHI: u32 = 15_742;
const COLOSSUS_TEXT_REGAL: i32 = 11_424;
const COLOSSUS_TEXT_ZORA: i32 = 11_425;
const COLOSSUS_TEXT_ASHI: i32 = 11_426;
// VAR_WE_HIVE_REWARD / WAR_EFFORT_* / WUPDATE_EVENTS: world-state glue;
// dropped (see unresolved).

// ---- `npc_Geologist_Larksbane` (`silithus.cpp` enum, cpp ~636-642) ----
// GO_GLYPHED_CRYSTAL (180514) + crystal poses: `SummonGameObject` has no
// helper (see unresolved); dropped.
// Baristolth entry (15180): used by NEEDS-MAP-HELPER-adjacent say; kept
// because `nearest_creature_with_entry` is available.
const LARKSBANE_NPC_BARISTOLTH: u32 = 15_180;
/// `GO_GLYPHED_CRYSTAL` (`silithus.cpp:641`).
const LARKSBANE_GO_GLYPHED_CRYSTAL: u32 = 180_514;
/// Crystal poses (`silithus.cpp:665-669`): x, y, z, o, rot2, rot3.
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
/// `EMOTE_ONESHOT_TALK` (1) / `EMOTE_ONESHOT_EXCLAMATION` (5)
/// (`SharedDefines.h`).
const LARKSBANE_EMOTE_TALK: u32 = 1;
const LARKSBANE_EMOTE_EXCLAMATION: u32 = 5;

// ---- `npc_Emissary_Romankhan` (`silithus.cpp` enum, cpp 926-931) ----
const ROMANKHAN_SPELL_WILT: u32 = 23_772;
const ROMANKHAN_SPELL_SUFFERING_OF_SANITY: u32 = 23_773;
const ROMANKHAN_SPELL_SYSTEM_SHOCK: u32 = 23_774;
/// `SELECT_FLAG_NO_TOTEM` (`CreatureDefines.h:525`); fork
/// `SelectAttackingTarget` default.
const ROMANKHAN_SELECT_FLAG_NO_TOTEM: u32 = 0x100;

// ---- `npc_anachronos_the_ancient` (`silithus.cpp` enum, cpp 1072-1179) ----
const ANACHRONOS_NPC_MERITHRA: u32 = 15_378;
/// `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`) for the
/// qiraji-warrior summon arm (S-41F; (`silithus.cpp:1457`)).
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
/// `UNIT_FLAG_SPAWNING` (`silithus.cpp:1257`, anachronos reset).
const ANACHRONOS_UNIT_FLAG_SPAWNING: u32 = 0x02;
/// `UNIT_FLAG_NOT_SELECTABLE` (trigger flag arm, cpp 1890).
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
// EMOTE_SCEPTER (10926): unused in the fork body; dropped.
const ANACHRONOS_SAY_FANDRAL_EPILOGUE_4: i32 = 10_927;
const ANACHRONOS_SAY_FANDRAL_EPILOGUE_5: i32 = 10_928;
const ANACHRONOS_EMOTE_FANDRAL_SHATTER: i32 = 10_929;
const ANACHRONOS_SAY_EPILOGUE_6: i32 = 10_931;
const ANACHRONOS_SAY_FANDRAL_EPILOGUE_7: i32 = 10_932;
const ANACHRONOS_EMOTE_DISAPPOINTED: i32 = 10_933;
const ANACHRONOS_EMOTE_PICKUP: i32 = 10_934;
const ANACHRONOS_SAY_EPILOGUE_8: i32 = 10_935;
/// `EMOTE_ONESHOT_LIFTOFF` animation id (`SharedDefines.h:537`)
/// for the epilogue liftoff (S-41F; (`silithus.cpp:1986`)).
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
// Unnamed `CastSpell(pTemp, 25171)` in `DoTimeStopArmy` (cpp 1507).
const ANACHRONOS_SPELL_TIME_STOP_AURA: u32 = 25_171;
// Hover aura (17131, cpp 1689/1741/1795).
const ANACHRONOS_SPELL_HOVER: u32 = 17_131;
const ANACHRONOS_POINT_DRAGON_ATTACK: u32 = 0;
const ANACHRONOS_POINT_EXIT: u32 = 1;
// POINT_ID_GATE (2): unused in transcribed paths; dropped.
// POINT_ID_SCEPTER (3): `SummonGameObject` arm only; dropped.
const ANACHRONOS_POINT_SCEPTER_1: u32 = 4;
const ANACHRONOS_POINT_SCEPTER_2: u32 = 5;
const ANACHRONOS_MAX_KALDOREI: u8 = 20;
const ANACHRONOS_MAX_QIRAJI: u8 = 6;
const ANACHRONOS_GO_AQ_BARRIER: u32 = 176_146;
const ANACHRONOS_GO_AQ_GATE_ROOTS: u32 = 176_147;
const ANACHRONOS_GO_AQ_GATE_RUNES: u32 = 176_148;
// Gate phases (`silithus.cpp:1172-1176`).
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
/// (`SharedDefines.h`).
const ANACHRONOS_EMOTE_SHOUT: u32 = 22;
const ANACHRONOS_EMOTE_YES: u32 = 273;
const ANACHRONOS_EMOTE_LIFTOFF: u32 = 254;
// UNIT_FLAG bits (SPAWNING/IMMUNE_TO_NPC/NOT_SELECTABLE): flag writes
// have no helper; dropped (see unresolved).
// Dragon spawn table (`silithus.cpp:1187-1192`).
const ANACHRONOS_DRAGONS: [(u32, f32, f32, f32, f32); 4] = [
    (15_382, -8_029.301, 1_534.612, 2.609, 3.121),
    (15_380, -8_034.227, 1_536.58, 2.609, 6.161),
    (15_379, -8_031.935, 1_532.658, 2.609, 1.012),
    (15_378, -8_034.106, 1_534.224, 2.609, 0.29),
];
// Conqueror anchors (`silithus.cpp:1194-1199`).
const ANACHRONOS_CONQUERORS: [(f32, f32, f32); 3] = [
    (-8_092.12, 1_508.32, 2.94),
    (-8_096.54, 1_525.84, 2.83),
    (-8_097.81, 1_541.74, 2.88),
];
// Movement table (`silithus.cpp:1200-1211`).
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

// ---- Hunter-Killer / Krug event (`silithus.cpp`, cpp 2224-2296) ----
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
// HUNTERKILLER_DEST_POS_* (cpp 2228-2230): unused in the fork body; dropped.
const KRUG_MEROK_SPAWN: (f32, f32, f32) = (-7_537.15, 731.184, -16.418_1);
const KRUG_MEROK_DEST: (f32, f32, f32) = (-7_542.45, 720.155, -15.680_1);
const KRUG_SHAI_SPAWN: (f32, f32, f32) = (-7_556.6, 749.007, -17.578_8);
const KRUG_SHAI_DEST: (f32, f32, f32) = (-7_553.46, 720.924, -16.715);
// QUEST_FIELD_DUTY (8731), QUEST_FIELD_DUTY_PAPERS (8732): gossip glue;
// dropped. Field-duty event states (`silithus.cpp:2428-2434`).
const KRUG_EVENT_NOT_STARTED: u8 = 0;
const KRUG_EVENT_STARTED: u8 = 1;
const KRUG_EVENT_COMPLETE: u8 = 2;
// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT` kind 4 reuses the shared const.

// ---- `npc_Merok` / `npc_Shai` (`silithus.cpp`, cpp 2291-2295) ----
const MEROK_SPELL_HEALING_WAVE: u32 = 15_982;
const SHAI_SPELL_FLASH_HEAL: u32 = 17_138;

// ---- `mob_captured_felwood_ooze` (`ungoro_crater.cpp` enum, cpp 351-355) ----
const OOZE_PRIMAL_SPELL_MERGING: u32 = 16_032;
const OOZE_PRIMAL_NPC_PRIMAL_OOZE: u32 = 6557;

// ---- Simone quests (`ungoro_crater.cpp` enum, cpp 398-414) ----
// SPELL_FOOLS_PLIGHT (23504): quest spell cast by players, no hook reads
// it; dropped (see unresolved).
const SIMONE_SPELL_CHAIN_LIGHTNING: u32 = 23_206;
const SIMONE_SPELL_TEMPTRESS_KISS: u32 = 23_205;
const SIMONE_SPELL_SILENCE: u32 = 23_207;
const SIMONE_EMOTE_SILENCE: i32 = 9762;
// NPC_SIMONE_THE_INCONSPICUOUS (14527), NPC_SIMONE_THE_SEDUCTRESS (14533):
// own-script entries, unused by hooks; dropped.
const SIMONE_NPC_PRECIOUS: u32 = 14_528;
/// `NPC_SIMONE_THE_SEDUCTRESS` (14533): transform summon (`ungoro_crater.cpp:781`).
const SIMONE_NPC_SEDUCTRESS: u32 = 14_533;
/// `NPC_PRECIOUS_THE_DEVOURER` (14538): transform summon (`ungoro_crater.cpp:798`).
const SIMONE_NPC_DEVOURER: u32 = 14_538;
/// `NPC_THE_CLEANER` (14503): demon-despawn summon (`ungoro_crater.cpp:606`).
const SIMONE_NPC_THE_CLEANER: u32 = 14_503;
// QUEST_STAVE_OF_THE_ANCIENTS (7636): quest-gossip glue; dropped.
// Viper Sting rank 3 gate (14280): read.
const SIMONE_SPELL_VIPER_STING_R3: u32 = 14_280;
// `TEMPSUMMON_DEAD_DESPAWN` kind 7 reuses `RFD_TEMPSUMMON_DEAD_DESPAWN`.
// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` kind 1 reuses
// `FOULWEALD_TEMPSUMMON_TIMED_OR_DEAD`.

// ---- `npc_artorius` (`winterspring.cpp` enum, cpp 39-54) ----
const ARTORIUS_SPELL_DEMONIC_FRENZY: u32 = 23_257;
const ARTORIUS_SPELL_DEMONIC_DOOM: u32 = 23_298;
const ARTORIUS_SPELL_STINGING_TRAUMA: u32 = 23_299;
const ARTORIUS_EMOTE_POISON: i32 = 9786;
const ARTORIUS_NPC_AMIABLE: u32 = 14_531;
const ARTORIUS_NPC_DOOMBRINGER: u32 = 14_535;
// NPC_THE_CLEANER (14503): reuses SOLENOR_NPC_THE_CLEANER.
// QUEST_STAVE_OF_THE_ANCIENTS (7636): dropped (above).
// Serpent Sting gates (Rank 8/9, cpp 185): read.
const ARTORIUS_SPELL_SERPENT_STING_R8: u32 = 13_555;
const ARTORIUS_SPELL_SERPENT_STING_R9: u32 = 25_295;
/// `EMOTE_ONESHOT_ROAR` (`SharedDefines.h`).
const ARTORIUS_EMOTE_ROAR: u32 = 15;
/// `EMOTE_ONESHOT_SHOUT` (`SharedDefines.h`).
const INCONSPICUOUS_EMOTE_SHOUT: u32 = 22;

// ---- `npc_umi_yeti` (`winterspring.cpp` enum, cpp 270-273) ----
const YETI_SPELL_UNSUMMON: u32 = 17_163;

// ---- `npc_polly` (`the_barrens.cpp` enum, cpp 33-40) ----
const POLLY_SAY_CRACKER: i32 = 3167;
const POLLY_SAY_SQUAWK: i32 = 3165;

// ---- `npc_twiggy_flathead` (`the_barrens.cpp` enum, cpp 180-196) ----
const TWIGGY_SAY_BIG_WILL_READY: i32 = 2421;
// SAY_BEGIN (2301) / SAY_FRAY (2318) / SAY_DOWN (2355) / SAY_OVER (2320):
// step-2 NEEDS arms only; dropped (see unresolved).
// NPC_TWIGGY (6248), NPC_BIG_WILL (6238): areatrigger glue only; dropped.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const TWIGGY_NPC_CHALLENGER: u32 = 6240;
/// `UNIT_FLAG_SPAWNING` (`UnitDefines.h:542`) for the
/// challenger-ready unflag (S-41F; (`the_barrens.cpp:280`)).
const TWIGGY_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const TWIGGY_NPC_SPECTATOR: u32 = 6249;
/// `EMOTE_ONESHOT_ROAR` / `EMOTE_ONESHOT_CHEER` / `EMOTE_ONESHOT_RUDE`
/// (`SharedDefines.h`).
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

// ---- `npc_mission_possible_but_not_probable` (`the_barrens.cpp`, cpp 572-583) ----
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

// ---- `npc_sarilus_foulborne` (`the_barrens.cpp` enum, cpp 628-634) ----
const SARILUS_NPC_ELEMENTAL: u32 = 4479;
// SPELL_ELEMENTALS (6490), SPELL_FEED_PASSIVE (6498): gossip/quest glue;
// dropped.
const SARILUS_SPELL_ELEMENTALS_PASSIVE: u32 = 6488;
const SARILUS_SPELL_FROSTBOLT: u32 = 20_806;

// ---- `npc_plucky_johnson` (`thousand_needles.cpp` enum, cpp 192-198) ----
// FACTION_FRIENDLY (35): dropped (above).
/// `UNIT_FLAG_SPAWNING` (`UnitDefines.h:542`) for the reset
/// unflag (S-41F; (`thousand_needles.cpp:259`)).
const PLUCKY_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
// QUEST_SCOOP (1950): gossip glue; dropped.
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const PLUCKY_SPELL_HUMAN: u32 = 9192;
const PLUCKY_SPELL_CHICKEN: u32 = 9220;
/// `TEXTEMOTE_BECKON` (`SharedDefines.h:301`).
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const PLUCKY_TEXTEMOTE_BECKON: u32 = 7;
/// `TEXTEMOTE_CHICKEN` (`SharedDefines.h:316`).
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const PLUCKY_TEXTEMOTE_CHICKEN: u32 = 22;
/// `EMOTE_ONESHOT_WAVE` (`SharedDefines.h:473`).
#[allow(dead_code)] // used by NO-DISPATCHER-YET bodies
const PLUCKY_EMOTE_WAVE: u32 = 3;
// `UNIT_NPC_FLAG_GOSSIP` bit reuses the NAGMARA precedent, restated.
const PLUCKY_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;

// ---- `npc_grenka_bloodscreech` (`thousand_needles.cpp`, cpp 332-336) ----
const GRENKA_NPC_GRENKA: u32 = 4490;
const GRENKA_NPC_HARPY: u32 = 4100;
// `UNIT_FLAG_SPAWNING | UNIT_FLAG_PACIFIED | UNIT_FLAG_IMMUNE_TO_NPC`
// (`UnitDefines.h:542/558/550`).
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

// ===== state structs (fork member order) =====

/// `npc_enraged_foulwealdAI` state (`ashenvale.cpp:534-546`).
/// `m_moundGUID` is GO-glue write-only (`SetMoundGuid`, cpp 624);
/// dropped (see unresolved).
pub(crate) struct EnragedFoulwealdAi {
    timer_ms: u32,
}

impl EnragedFoulwealdAi {
    pub(super) fn new() -> Self {
        Self { timer_ms: 0 }
    }
}

/// `mob_mawsAI` state (`azshara.cpp:59-77`).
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

/// `LazyPeonAI` state (`durotar.cpp:51-68`).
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

/// `npc_piznikAI` state (`stonetalon_mountains.cpp:130-134`).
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

/// `npc_murkdeepAI` state (`darkshore.cpp:949-957`).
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

/// `npc_magrami_spetreAI` state (`desolace.cpp:381-395`).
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

/// `npc_archmage_tervoshAI` state (`dustwallow_marsh.cpp:60-69`).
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

/// `npc_lady_jaina_proudmooreAI` state (`dustwallow_marsh.cpp:288-290`).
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

/// `npc_emberstrifeAI` state (`dustwallow_marsh.cpp:605-608`).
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

/// `npc_cursed_oozeAI` state (`felwood.cpp:45`).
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

/// `npc_tainted_oozeAI` state (`felwood.cpp:75`).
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

/// `boss_eranikusAI` state (`moonglade.cpp:957-969`).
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

/// `npc_solenorAI` state (`silithus.cpp:235-243`).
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

/// `npc_colossusAI` state (`silithus.cpp:539-541`, plus ctor-text guard).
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

/// `npc_Geologist_LarksbaneAI` state (`silithus.cpp:647-649`;
/// `lCrystalGUIDs` restored with the S-41E summon port).
pub(crate) struct GeologistLarksbaneAi {
    next_action_timer_ms: u32,
    curr_action: u32,
    /// `lCrystalGUIDs` (cpp 649): the three summoned crystals.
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

/// `npc_Emissary_RomankhanAI` state (`silithus.cpp:937-944`).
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

/// `npc_anachronos_the_ancientAI` state (`silithus.cpp:1217-1235`; GO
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

/// `mob_HiveRegal_HunterKillerAI` state (`silithus.cpp:2309-2316`).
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

/// `npc_Krug_SkullSplitAI` state (`silithus.cpp:2448-2460`).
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

/// `npc_MerokAI` state (`silithus.cpp:2737`).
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

/// `npc_ShaiAI` state (`silithus.cpp:2774`).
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

/// `mob_captured_felwood_oozeAI` state (`ungoro_crater.cpp:360-361`).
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

/// `npc_precious_the_devourerAI` state (`ungoro_crater.cpp:426-427`).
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

/// `npc_simone_seductressAI` state (`ungoro_crater.cpp:505-514`).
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

/// `npc_simone_the_inconspicuousAI` state (`ungoro_crater.cpp:748-754`;
/// `pPrecious` raw pointer re-resolved per use, no field).
/// `m_uiFoolsPlightTimer` / `m_playerGUID` are write-only in the fork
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

/// `npc_artoriusAI` state (`winterspring.cpp:65-72`).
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

/// `npc_pollyAI` state (`the_barrens.cpp:46`).
pub(crate) struct PollyAi {
    said: bool,
}

impl PollyAi {
    pub(super) fn new() -> Self {
        Self { said: false }
    }
}

/// `npc_twiggy_flatheadAI` state (`the_barrens.cpp:204-214`).
/// `m_uiEventTimer` / `m_uiChallengerCount` / `m_uiChallengerDeath_Timer`
/// are write-only outside NEEDS arms; `m_bigWillGUID` is areatrigger glue
/// (cpp 539+); all dropped (see unresolved).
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

/// `npc_sarilus_foulborneAI` state (`the_barrens.cpp:636-637`).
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

/// `npc_plucky_johnsonAI` state (`thousand_needles.cpp:210-211`;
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

/// `npc_grenka_bloodscreechAI` state (`thousand_needles.cpp:365-368`).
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
/// `npc_training_dummyAI` state (`custom_creatures.cpp` 1079-1090).
/// `attackers` carries last-seen map-ms timestamps for the fork's
/// 10 s prune (S-41G port; the map clock replaces wall time).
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

/// `npc_summon_debugAI` state (`custom_creatures.cpp` 1159-1172).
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
// - custom_npc_training_dummy -> TrainingDummy, TrainingDummyAi, reset/aggro/attack_start(empty)/damage_taken/spell_hit/update (custom_creatures.cpp 1079-1155).
// - custom_npc_summon_debugAI -> SummonDebug, SummonDebugAi, reset/just_died/update (1159-1199).

// ---- `impl Map` creature-script bodies ----

impl Map {
    fn enraged_foulweald_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EnragedFoulwealdAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::EnragedFoulweald(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_enraged_foulwealdAI::Reset` (`ashenvale.cpp:538-542`).
    pub(super) fn enraged_foulweald_reset(&mut self, guid: ObjectGuid) {
        // `AddAura(SPELL_CORRUPTED_STRENGTH)` (cpp 540): self-aura upkeep.
        self.apply_aura_by_id(guid, FOULWEALD_SPELL_CORRUPTED_STRENGTH, guid);
        if let Some(s) = self.enraged_foulweald_state_mut(guid) {
            s.timer_ms = 0;
        }
    }

    /// `npc_enraged_foulwealdAI::JustDied` (`ashenvale.cpp:548-555`).
    pub(super) fn enraged_foulweald_just_died(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `GetGameObject(moundGuid)` cross-AI link
        // (`go_foulweald_totem_moundAI::EnragedFoulwealdJustDied`, cpp 551)
        // plus `DespawnOrUnsummon(60000)` timed arm (cpp 554).
        self.despawn_creature_now(guid, 0);
    }

    /// `npc_enraged_foulwealdAI::MovementInform` (`ashenvale.cpp:557-562`).
    pub(super) fn enraged_foulweald_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork gates on `POINT_MOTION_TYPE`; the dispatcher passes only the
        // point id (cpp 558).
        if point_id != 2 {
            return;
        }
        self.enraged_foulweald_hit_banner(guid);
    }

    /// `npc_enraged_foulwealdAI::HitBanner` (`ashenvale.cpp:571-583`).
    fn enraged_foulweald_hit_banner(&mut self, guid: ObjectGuid) -> bool {
        let banner = self.nearest_gameobject_with_entry(guid, FOULWEALD_GO_KARANG_BANNER, 1.5);
        let Some(banner) = banner else {
            return false;
        };
        // NEEDS-MAP-HELPER: position-target `CastSpell(x, y, z,
        // SPELL_DESTROY_KARANG_S_BANNER_1, false)` (cpp 577).
        self.do_script_text(FOULWEALD_SAY_ATTACK_BANNER, guid, None, -1);
        if let Some(s) = self.enraged_foulweald_state_mut(guid) {
            s.timer_ms = 10_000;
        }
        let _ = banner;
        true
    }

    /// `npc_enraged_foulwealdAI::AttackStart` (`ashenvale.cpp:564-569`).
    /// Its presence replaces the drive chase sync: channeled casts block
    /// the fork `ScriptedAI::AttackStart`.
    pub(super) fn enraged_foulweald_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        // Fork gates on `GetCurrentSpell(CURRENT_CHANNELED_SPELL)`; the port
        // uses the active-cast check (cpp 566).
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        self.attack_start(guid, victim);
    }

    /// `npc_enraged_foulwealdAI::UpdateAI` (`ashenvale.cpp:585-610`).
    pub(super) fn enraged_foulweald_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // OOC banner work runs before the drive (fork 590-608).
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
                    // `GetContactPoint(banner, CONTACT_DISTANCE)` (cpp 599).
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

    /// `npc_enraged_foulwealdAI::SpellHit` (`ashenvale.cpp:612-622`).
    /// `SetMoundGuid` is GO-glue (cpp 624); the field stays EMPTY here.
    pub(super) fn enraged_foulweald_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != FOULWEALD_SPELL_DESTROY_BANNER_2 {
            return;
        }
        if self
            .nearest_gameobject_with_entry(guid, FOULWEALD_GO_MOUND, 3.0)
            .is_some()
        {
            // NEEDS-MAP-HELPER: `go_foulweald_totem_moundAI::EventEnded`
            // on the mound GO (cpp 619).
        }
    }

    fn maws_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MawsAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Maws(s)) => Some(s),
            _ => None,
        })
    }

    /// `mob_mawsAI::Reset` (`azshara.cpp:173-190`).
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
        // Fork reset tail (azshara.cpp:177-189): aura/threat/
        // combat-stop/loot arms stay (their seams), faction-gated
        // walk mode ported below; the waypoint move below is
        // already transcribed.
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

    /// `mob_mawsAI::MovementInform` (`azshara.cpp:85-101`).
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
                // NEEDS-MAP-HELPER: `GetFactionTemplateId() == FACTION_MONSTER`
                // gate + `SetFactionTemporary(FACTION_MONSTER, ...)` (cpp 93).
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

    /// `mob_mawsAI::OnRemoveFromWorld` (`azshara.cpp:82`).
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn maws_on_remove_from_world(&mut self, guid: ObjectGuid) {
        self.maws_despawn_bay_of_storms(guid);
    }

    /// `mob_mawsAI::DespawnBayOfStorms` (`azshara.cpp:78-81`).
    fn maws_despawn_bay_of_storms(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `FindNearestGameObject(GO_BAY_OF_STORMS,
        // MAX_VISIBILITY_DISTANCE)` + `DeleteLater` (cpp 79-80); nearest
        // lookup exists but delayed deletion does not.
        if let Some(go) = self.nearest_gameobject_with_entry(
            guid,
            MAWS_GO_BAY_OF_STORMS,
            self.config.visibility_distance,
        ) {
            let _ = go;
        }
    }

    /// `mob_mawsAI::DamageTaken` (`azshara.cpp:162-165`).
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

    /// `mob_mawsAI::JustDied` (`azshara.cpp:167-171`).
    pub(super) fn maws_just_died(&mut self, guid: ObjectGuid) {
        self.maws_despawn_bay_of_storms(guid);
        // NEEDS-MAP-HELPER: `sWorld.SendBroadcastTextToWorld(
        // EMOTE_THE_BEAST_RETURNS)` (cpp 170).
    }

    /// `mob_mawsAI::UpdateAI` (`azshara.cpp:103-160`).
    #[allow(clippy::too_many_lines)]
    pub(super) fn maws_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let in_combat = self
            .ai
            .get(&guid)
            .is_some_and(|ai| matches!(&ai.script, Some(CreatureScriptAi::Maws(s)) if s.in_combat));
        if in_combat {
            // Fork combat arm (cpp 107-156): leave-combat expiry resets.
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
            // Phase-two gate at 20% (cpp 115-123).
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
                // Fork rearms unconditionally (cpp 125-132).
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
                // Fork rearms unconditionally (cpp 133-139).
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
                    // Fork rearms unconditionally (cpp 143-149).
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
            // NOTE: the fork's `IDLE_MOTION_TYPE` gate for `MoveChase`
            // (cpp 152-153) is subsumed here — the combat drive below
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

    // Fork `Reset()` is empty (cpp 71); the ctor literals live in `new`.

    /// `LazyPeonAI::OnScriptEventHappened` (`durotar.cpp:69`).
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn lazy_peon_on_script_event(&mut self, guid: ObjectGuid, event: u32) {
        if let Some(s) = self.lazy_peon_state_mut(guid) {
            s.state = event as u8;
        }
    }

    /// `LazyPeonAI::SpellHit` (`durotar.cpp:73-83`).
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

    /// `LazyPeonAI::UpdateAI` (`durotar.cpp:85-148`): state machine, no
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
                    // Fork wake-to-home (durotar.cpp:97-99): emote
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
                        // START_MOVING_TO_LUMBERPILE = 1 (cpp 44).
                        s.state = 1;
                        s.timer_before_moving_to_lumberpile_ms = 2000;
                        s.timer_before_working_ms = 3000;
                    }
                }
            }
            // START_MOVING_TO_LUMBERPILE = 1 (cpp 44), distinct from the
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
                        // 0.2)` + `MovePoint(1, ..., PATHFINDING)` (cpp 130).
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
                        // STATE_MOVING_TO_LUMBERPILE = 2 (cpp 45).
                        s.state = 2;
                    }
                }
            }
            _ => {}
        }
    }

    /// `LazyPeonAI::MovementInform` (`durotar.cpp:150-169`).
    pub(super) fn lazy_peon_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork gates on `POINT_MOTION_TYPE` + id 1 (cpp 152).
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
        // STATE_MOVING_TO_LUMBERPILE = 2 (cpp 45).
        if state == 2 {
            if let Some(pile) =
                self.nearest_gameobject_with_entry(guid, LAZY_PEON_GO_LUMBERPILE, 20.0)
            {
                // Fork `SetFacingToObject` (cpp 159).
                self.set_facing_to_object(guid, pile);
                // Fork work pose (cpp 160; `EMOTE_WORKING` = 234).
                let _ = self.unit_set_emote_state(guid, 234);
            }
            if let Some(s) = self.lazy_peon_state_mut(guid) {
                s.state = LAZY_PEON_STATE_WORKING;
                s.timer_before_sleep_ms = 120_000;
            }
        } else {
            // STATE_MOVING_BACK arm (cpp 163-167).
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

    // Fork `Reset()` is empty (cpp 49); the ctor literals live in `new`.

    /// `npc_piznikAI::JustRespawned` (`stonetalon_mountains.cpp:51-55`; base-chain shape,
    /// routed via `creature_script_just_respawned`).
    #[allow(clippy::unused_self)]
    pub(super) fn piznik_just_respawned(&mut self, guid: ObjectGuid) {
        // Fork untouchable respawn (stonetalon_mountains.cpp:53).
        let _ = self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            PIZNIK_UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `npc_piznikAI::JustSummoned` (`stonetalon_mountains.cpp:57-62`).
    pub(super) fn piznik_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        self.creature_move_point(
            summoned,
            2,
            Position::new(959.93, -261.39, -5.75, 0.0),
            PIZNIK_MOVE_PATHFINDING,
            0.0,
            0.0,
        );
        // `SetHomePosition(959.931335, -261.39, -5.74659, 5.32)` (cpp 60).
        // Home literal kept fork-digit-exact; it is the same f32 as the
        // lint-suggested truncation (verified: both round to
        // 959.9313354492188).
        #[allow(clippy::excessive_precision)]
        let home = Position::new(959.931_335, -261.39, -5.746_59, 5.32);
        self.creature_set_home_position(summoned, home);
        let _ = guid;
    }

    /// `npc_piznikAI::JustDied` (`stonetalon_mountains.cpp:64-69`).
    pub(super) fn piznik_just_died(&mut self, guid: ObjectGuid) {
        let in_event = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Piznik(s)) if s.in_event),
        );
        if in_event {
            // NEEDS-MAP-HELPER: `GetPlayer(pGuid)` + `FailQuest(
            // QUEST_GERENOS_ORDERS)` (cpp 67).
            if let Some(s) = self.piznik_state_mut(guid) {
                s.in_event = false;
            }
        }
    }

    /// `npc_piznikAI::StartEvent` (`stonetalon_mountains.cpp:72-82`):
    /// quest-accept glue (cpp 138-146).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn piznik_start_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        let in_event = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Piznik(s)) if s.in_event),
        );
        if in_event {
            return;
        }
        // NOTE: fork stores `player` for `GroupEventHappens` (quest
        // glue, cpp 120-121); dropped (see unresolved).
        let _ = player;
        if let Some(s) = self.piznik_state_mut(guid) {
            s.in_event = true;
            s.event_phase = PIZNIK_PHASE_INIT;
            s.event_timer_ms = 0;
        }
        // Fork event start (stonetalon_mountains.cpp:79-81): PvP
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

    /// `npc_piznikAI::AttackStart` (`stonetalon_mountains.cpp:84-90`).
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

    /// `npc_piznikAI::UpdateAI` (`stonetalon_mountains.cpp:92-127`).
    #[allow(clippy::too_many_lines)]
    pub(super) fn piznik_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Fork head: combat arm is melee-only; the event machine runs OOC
        // (cpp 94-96). `get_hostile_target` is the read-only check.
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
        // NEEDS-MAP-HELPER: `GetOrientation()` for the summon `o` below
        // (cpp uses fixed orientations; transcribed literally).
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
            // Fork event end (stonetalon_mountains.cpp:120-124): PvP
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

    /// `npc_murkdeepAI::Reset` (`darkshore.cpp:958-966`).
    pub(super) fn murkdeep_reset(&mut self, guid: ObjectGuid) {
        let sunder = self.rng.urand(0, 5);
        let net = self.rng.urand(0, 20);
        // Fork ctor (cpp 944): spawn invisible + immune. `Reset`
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

    /// `npc_murkdeepAI::BeginEvent` (`darkshore.cpp:968-982`): areatrigger
    /// glue (`at_murloc_camp`, cpp 1134-1158).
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

    /// `npc_murkdeepAI::GetPlayer` (`darkshore.cpp:1000-1014`).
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
        // `player->IsInRange(bonfire, 0.0, 50.0)` (cpp 1010).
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

    /// `npc_murkdeepAI::JustSummoned` (`darkshore.cpp:984-998`).
    pub(super) fn murkdeep_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        if let Some(player) = self.murkdeep_get_player(guid) {
            self.enter_combat(summoned, player);
        } else {
            self.despawn_creature_now(summoned, 0);
            // NEEDS-MAP-HELPER: `RemoveCorpse` (cpp 995).
            if let Some(s) = self.murkdeep_state_mut(guid) {
                s.event_state = false;
            }
        }
    }

    /// `npc_murkdeepAI::DoSummon` (`darkshore.cpp:1016-1032`).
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
        // Fork summons at the murkdeep's own orientation (cpp 1022-1029).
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

    /// `npc_murkdeepAI::DoAttack` (`darkshore.cpp:1034-1060`).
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
            // stack < 5 gate (cpp 1039); `bot_has_aura` is bool-only.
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

    /// `npc_murkdeepAI::UpdateAI` (`darkshore.cpp:1062-1129`).
    pub(super) fn murkdeep_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.get_hostile_target(guid).is_none() {
            // `GetVisibility() == VISIBILITY_OFF` gate (cpp 1066).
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
                // NEEDS-MAP-HELPER: `RemoveCorpse` (cpp 1068).
                return;
            }
            if phase != 0 {
                if !event_state {
                    self.despawn_creature_now(guid, 0);
                    // NEEDS-MAP-HELPER: `RemoveCorpse` (cpp 1077).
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
                            // (cpp 1096-1098).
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
                                // NEEDS-MAP-HELPER: `RemoveCorpse` (cpp 1108).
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

    /// `npc_magrami_spetreAI::Reset` (`desolace.cpp:381-389`).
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

    /// `npc_magrami_spetreAI::turnGreen` (`desolace.cpp:409-415`).
    fn magrami_spetre_turn_green(&mut self, guid: ObjectGuid) {
        self.cancel_aura(guid, MAGRAMI_SPELL_BLUE_AURA);
        self.apply_aura_by_id(guid, MAGRAMI_SPELL_GREEN_AURA, guid);
        // Fork `SetFactionTemplateId(FACTION_ENNEMY)` (cpp 413; 16,
        // fork enum, cf. `FACTION_ENNEMY` 16 at the magrami header).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 16);
        if let Some(s) = self.magrami_spectre_state_mut(guid) {
            s.is_green = true;
        }
    }

    /// `npc_magrami_spetreAI::SetMagnetGuid` (`desolace.cpp:452-463`): GO
    /// glue (`DefineMagramiMagnet`, cpp 467-473).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn magrami_spetre_set_magnet(&mut self, guid: ObjectGuid, magnet: ObjectGuid) {
        // `GetContactPoint(magnet GO, 1)` + `SetHomePosition` (cpp 459);
        // `MovePoint(2, ...)` below is transcribed.
        if let Some(dest) = self.contact_point(guid, magnet, 1.0) {
            self.creature_set_home_position(guid, Position::new(dest.x, dest.y, dest.z, 0.0));
            self.creature_move_point(guid, 2, dest, MAGRAMI_MOVE_PATHFINDING, 0.0, 0.0);
        }
        let _ = magnet;
    }

    /// `npc_magrami_spetreAI::MovementInform` (`desolace.cpp:396-403`).
    pub(super) fn magrami_spetre_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork gates on `POINT_MOTION_TYPE` + id 2 (cpp 400).
        let green = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::MagramiSpectre(s)) if s.is_green),
        );
        if green || point_id != 2 {
            return;
        }
        self.magrami_spetre_turn_green(guid);
    }

    /// `npc_magrami_spetreAI::JustReachedHome` (`desolace.cpp:404-408`; routed via
    /// `creature_script_just_reached_home`).
    pub(super) fn magrami_spetre_just_reached_home(&mut self, guid: ObjectGuid) {
        let green = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::MagramiSpectre(s)) if s.is_green),
        );
        if !green {
            self.magrami_spetre_turn_green(guid);
        }
    }

    /// `npc_magrami_spetreAI::UpdateAI` (`desolace.cpp:417-435`).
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

    /// `npc_magrami_spetreAI::UpdateAI_corpse` (`desolace.cpp:436-451`).
    /// NO-DISPATCHER-YET (corpse-tick virtual).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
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
            // NEEDS-MAP-HELPER: `GetGameObject(guidMagnet)` +
            // `go_ghost_magnetAI::MagramiSpectreDied` (cpp 440-445).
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

    /// `npc_archmage_tervoshAI::Reset` (`dustwallow_marsh.cpp:77-83`).
    pub(super) fn tervosh_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tervosh_state_mut(guid) {
            s.event_started = false;
            s.event_phase = TERVOSH_PHASE_ARRIVE;
            s.next_phase_delay_timer_ms = 1000;
            s.despawn_delay_timer_ms = TERVOSH_SPAWN_DURATION_MS;
        }
    }

    /// `npc_archmage_tervoshAI::resetDespawnDelay` (cpp 73): areatrigger
    /// glue (`AreaTrigger_at_sentry_point`, cpp 234).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    pub(crate) fn tervosh_reset_despawn_delay(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tervosh_state_mut(guid) {
            s.despawn_delay_timer_ms = TERVOSH_SPAWN_DURATION_MS;
        }
    }

    /// `npc_archmage_tervoshAI::getCurrentPhase` (cpp 75): areatrigger
    /// glue (cpp 236/238).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    pub(crate) fn tervosh_current_phase(&self, guid: ObjectGuid) -> u32 {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ArchmageTervosh(s)) => Some(s.event_phase),
                _ => None,
            })
            .unwrap_or(TERVOSH_PHASE_ARRIVE)
    }

    /// `npc_archmage_tervoshAI::UpdateAI` (`dustwallow_marsh.cpp:85-179`):
    /// event machine, else base (no-op here).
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
                    // `SetVisibility(VISIBILITY_ON)` (cpp 95).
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
                    // Guards within 10 yd face Tervosh and salute (cpp 125-139).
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
                        // `SetFacingToObject(tervosh)` (cpp 131-135):
                        // movement restores automatically.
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
                    // `static_cast<TemporarySummon*>(m_creature)->UnSummon()`
                    // (cpp 170).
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

    /// `npc_lady_jaina_proudmooreAI::Reset` (`dustwallow_marsh.cpp:291-295`).
    pub(super) fn jaina_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.jaina_state_mut(guid) {
            s.spell_timer_ms = 3000;
            s.special_timer_ms = 15_000;
        }
    }

    /// `npc_lady_jaina_proudmooreAI::EnterCombat` (`dustwallow_marsh.cpp:297`; EnterCombat-via-aggro shape,
    /// routed via `creature_script_aggro`).
    #[allow(clippy::unused_self)]
    pub(super) fn jaina_enter_combat(&mut self, guid: ObjectGuid, _enemy: ObjectGuid) {
        // NEEDS-MAP-HELPER: `PlayDistanceSound(5882)` (cpp 297).
        let _ = guid;
    }

    /// `npc_lady_jaina_proudmooreAI::UpdateAI` (`dustwallow_marsh.cpp:299-364`).
    pub(super) fn jaina_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Extra `IsNonMeleeSpellCasted` gate (cpp 301).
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
            // teleport arm transcribed, elemental arm NEEDS (cpp 306-309).
            if self.do_cast_spell_if_can(guid, JAINA_SPELL_TELEPORT, CastTarget::Unit(victim)) {
                // NEEDS-MAP-HELPER: `GetDistance2d(-4018.1, -4524.24) > 40`
                // gate + `_removeAttacker` / `modifyThreatPercent(-101)`
                // (cpp 317-323); threat re-percent exists as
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
                    // `SelectRandomUnfriendlyTarget(nullptr, 25.0)` (cpp 351).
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

    /// `npc_emberstrifeAI::Reset` (`dustwallow_marsh.cpp:610-616`).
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

    /// `npc_emberstrifeAI::UpdateAI` (`dustwallow_marsh.cpp:618-664`).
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
        // Frenzy below 60% (cpp 649-661); 2 * MINUTE * IN_MILLISECONDS +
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

    /// `npc_cursed_oozeAI::Reset` (`felwood.cpp:64`).
    pub(super) fn cursed_ooze_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.cursed_ooze_state_mut(guid) {
            s.spell_timer_ms = 3000;
        }
    }

    /// `npc_cursed_oozeAI::SpellHit` (`felwood.cpp:46-50`).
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

    /// `npc_cursed_oozeAI::UpdateAI` (`felwood.cpp:52-63`).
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

    /// `npc_tainted_oozeAI::Reset` (`felwood.cpp:95`).
    pub(super) fn tainted_ooze_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tainted_ooze_state_mut(guid) {
            s.spell_timer_ms = 3000;
        }
    }

    /// `npc_tainted_oozeAI::SpellHit` (`felwood.cpp:76-81`).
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

    /// `npc_tainted_oozeAI::UpdateAI` (`felwood.cpp:83-94`).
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

    // `boss_omenAI` is stateless (fork `Reset` is empty, cpp 15): variant
    // `Omen` carries no payload, no state accessor.

    /// `boss_omenAI::MovementInform` (`boss_omen.cpp:23-37`).
    #[allow(clippy::match_same_arms)]
    pub(super) fn omen_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork gates on `POINT_MOTION_TYPE` (cpp 25).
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
                // `GetMotionMaster()->Clear(false, true)` + `Initialize()`
                // (cpp 34-35): re-init the motion stack.
                self.motion_clear(guid);
            }
            _ => {}
        }
    }

    /// `boss_omenAI::UpdateAI` (`boss_omen.cpp:39-48`).
    pub(super) fn omen_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let _ = victim;
        let _ = diff_ms;
        // NEEDS-MAP-HELPER: `UpdateSpellsList(uiDiff)` guarding
        // `!m_CreatureSpells.empty()` (cpp 44-45); the DB spell list has no
        // port helper (precedent: NAXX `UpdateSpellsList` NEEDS).
    }

    /// `boss_omenAI::SpellHit` (`boss_omen.cpp:50-59`).
    pub(super) fn omen_spell_hit(&mut self, guid: ObjectGuid, _caster: ObjectGuid, spell_id: u32) {
        if spell_id != OMEN_SPELL_ELUNES_CANDLE {
            return;
        }
        // `DoCastSpellIfCan(m_creature, SPELL_SELF_DAMAGE, true)` (cpp 57):
        // triggered cast (malgen `malgen_triggered_cast` pattern).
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

    /// `boss_omenAI::JustDied` (`boss_omen.cpp:62-68`).
    pub(super) fn omen_just_died(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, OMEN_SPELL_OMENS_MOONLIGHT, CastTarget::SelfCast);
        // NEEDS-MAP-HELPER: `OmenData.m_uiNextRespawn = time(nullptr) + 15 *
        // MINUTE` + `m_bOmenAlive = false` (cpp 64-65, respawn/game-event
        // state — S-42B lane state, not the spawn seam).
        // `DespawnOrUnsummon(5 * MINUTE * IN_MILLISECONDS)` timed arm
        // (cpp 67; 300_000): the corpse shows 5min; the kill-staged
        // respawn yields to the delayed flow.
        let delay = self.creature_respawn_delay(guid);
        self.respawns_due.remove(&guid);
        self.despawn_creature_after(guid, 300_000, delay);
    }

    /// `boss_omenAI::OnRemoveFromWorld` (`boss_omen.cpp:17-21`).
    /// NO-DISPATCHER-YET.
    #[allow(clippy::unused_self)]
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn omen_on_remove_from_world(&mut self, _guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `sGameEventMgr.IsActiveEvent/
        // StopEvent(GAME_EVENT_MINIONS_OF_OMEN)` (cpp 19-20).
    }

    fn eranikus_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EranikusAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Eranikus(s)) => Some(s),
            _ => None,
        })
    }

    /// `boss_eranikusAI::Reset` (`moonglade.cpp:971-987`).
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

    /// `boss_eranikusAI::EnterEvadeMode` (`moonglade.cpp:989-1028`):
    /// pre-base work ONLY (the dispatcher calls reset after).
    pub(super) fn eranikus_enter_evade(&mut self, guid: ObjectGuid) {
        if self.creature_health_percent(guid) < 20.0 {
            // `RemoveAllAuras` / `DeleteThreatList` / `CombatStop(true)`
            // (cpp 993-996; `LoadCreatureAddon(true)` re-application is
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
                // `DeleteThreatList` / `CombatStop(true)` (cpp 1004-1007).
                self.enter_evade_mode(remulos);
                self.remove_all_auras(remulos);
                self.delete_threat_list(remulos);
                self.combat_stop(remulos, true);
            }
            self.eranikus_despawn_summoned(guid);
            if let Some(s) = self.eranikus_state_mut(guid) {
                s.event_timer_ms = 5000;
            }
            // Fork `SetFactionTemplateId(FACTION_FRIENDLY)` (cpp 1015,
            // literal 35).
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
            // Fork sub-20% evade flags (cpp 1016).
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

    /// `boss_eranikusAI::KilledUnit` (`moonglade.cpp:1030-1036`).
    pub(super) fn eranikus_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if !victim.is_player() {
            return;
        }
        self.do_script_text(ERANIKUS_SAY_ERANIKUS_KILL, guid, None, -1);
    }

    /// `boss_eranikusAI::DoSummonHealers` (`moonglade.cpp:1038-1046`).
    fn eranikus_do_summon_healers(&mut self, guid: ObjectGuid) {
        // Fork `GetRandomPoint(..., 10.0)` per priestess (cpp 1043).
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

    /// `boss_eranikusAI::DoDespawnSummoned` (`moonglade.cpp:1068-1077`).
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

    /// `boss_eranikusAI::JustSummoned` (`moonglade.cpp:1048-1066`).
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
            // NEEDS-MAP-HELPER: `SetFactionTemplateId(495)` (cpp 1063).
            let l = ERANIKUS_TYRANDE_LOCS[1];
            // Fork `GetRandomPoint(tyrandeLoc[1], 10.0)` start (cpp 1060).
            let dest = self
                .random_point(Position::new(l.0, l.1, l.2, 0.0), 10.0)
                .unwrap_or(Position::new(l.0, l.1, l.2, 0.0));
            self.creature_move_point(summoned, 1, dest, opts, 0.0, 0.0);
        }
    }

    /// `boss_eranikusAI::SummonedMovementInform` (`moonglade.cpp:1079-1131`).
    pub(super) fn eranikus_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        summoned: ObjectGuid,
        point_id: u32,
    ) {
        // Fork gates on `POINT_MOTION_TYPE` (cpp 1081).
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
                    // Fork priestess scatter (moonglade.cpp:1100-1103):
                    // dismount, then a random point near the heal
                    // spot (the second dismount at cpp 1120 is the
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
                    // Fork Tyrande dismount (moonglade.cpp:1111).
                    self.unit_unmount(summoned);
                    if let Some(s) = self.eranikus_state_mut(guid) {
                        s.tyrande_move_timer_ms = 5000;
                    }
                } else if is_priestess {
                    // Fork priestess dismount (moonglade.cpp:1117/1120).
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

    /// `boss_eranikusAI::MovementInform` (`moonglade.cpp:1133-1141`).
    pub(super) fn eranikus_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork gates on `POINT_MOTION_TYPE` + id
        // `POINT_ID_ERANIKUS_REDEEMED` (cpp 1135).
        if point_id != ERANIKUS_POINT_ERANIKUS_REDEEMED {
            return;
        }
        self.do_script_text(ERANIKUS_SAY_REDEEMED_1, guid, None, -1);
        if let Some(s) = self.eranikus_state_mut(guid) {
            s.event_timer_ms = 11_000;
        }
    }

    /// `boss_eranikusAI::UpdateAI` redemption event arm (`moonglade.cpp:1144-1210`).
    /// Fork head is `m_uiEventTimer <= uiDiff` with `++m_uiEventPhase` after
    /// the switch (cpp 1146/1206).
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
                // Make Tyrande kneel and stop casting (cpp 1151-1163).
                if self.creatures.contains_key(&tyrande) {
                    // `InterruptNonMeleeSpells(false)` (cpp 1154).
                    self.interrupt_non_melee_spells(tyrande, false, 0);
                    self.unit_set_byte(tyrande, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_KNEEL);
                    self.do_script_text(ERANIKUS_EMOTE_TYRANDE_KNEEL, tyrande, None, -1);
                }
                // NEEDS-MAP-HELPER: `sWorld.SendBroadcastTextToWorld(
                // EMOTE_ERANIKUS_REDEEM)` (cpp 1160).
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
                // Complete quest and end event (cpp 1194-1204).
                if self.creatures.contains_key(&tyrande) {
                    self.unit_set_byte(tyrande, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
                    // `ForcedDespawn(9000)` (cpp 1198): bows out, gone 9s
                    // later on the staged delay.
                    let delay = self.creature_respawn_delay(tyrande);
                    self.despawn_creature_after(tyrande, 9_000, delay);
                }
                if self.creatures.contains_key(&remulos) {
                    // NEEDS-MAP-HELPER: `((npc_keeper_remulosAI*)pRemulos->
                    // AI())->DoHandleOutro(m_creature)` cross-AI call (cpp
                    // 1201).
                }
                self.handle_emote_command(guid, ERANIKUS_EMOTE_ONESHOT_BOW);
                // `ForcedDespawn(2000)` (cpp 1203): same delayed shape.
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

    /// `boss_eranikusAI::UpdateAI` (`moonglade.cpp:1212-1315`).
    #[allow(clippy::too_many_lines)]
    pub(super) fn eranikus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.eranikus_event_update(guid, diff_ms);
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Threat-list melee preference (cpp 1218-1227): attackers that can
        // reach in melee gain +5% threat when the victim cannot be reached.
        if !self.can_reach_melee(guid, victim) {
            for attacker in self.threat_targets_sorted(guid) {
                if self.can_reach_melee(guid, attacker) {
                    self.modify_threat_percent_of(guid, attacker, 5);
                }
            }
        }
        // Tyrande absolution move (cpp 1229-1239).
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
        // Health-check stages (cpp 1242-1288).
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
                    // Priestesses arrive after Tyrande (cpp 1251).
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

    /// `npc_solenorAI::Reset` (`silithus.cpp:245-281`).
    pub(super) fn solenor_reset(&mut self, guid: ObjectGuid) {
        let entry = self.object_entry(guid);
        if entry == Some(SOLENOR_NPC_NELSON_THE_NICE) {
            // `SetRespawnDelay/Time(35 * MINUTE)` (cpp 252) + home snap +
            // teleport (cpp 253-254) + gossip flag (cpp 260); the
            // waypoint-motion setup (cpp 255-258) rides S-41G.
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

    /// `npc_solenorAI::Transform` (`silithus.cpp:284-291`) + `BeginEvent`
    /// (`silithus.cpp:293-300`, script-event glue, cpp 464-468).
    fn solenor_transform(&mut self, guid: ObjectGuid) {
        // Fork `Transform` (silithus.cpp:284-290): entry morph, home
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

    /// `npc_solenorAI::BeginEvent` (`silithus.cpp:293-300`).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn solenor_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if let Some(s) = self.solenor_state_mut(guid) {
            s.hunter_guid = player;
        }
        // Fork event start (silithus.cpp:296-298): motion stop +
        // idle plus npc-flags clear (ported below); the motion stop
        // stays (S-41G motion seam).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), 0);
        if let Some(s) = self.solenor_state_mut(guid) {
            s.transform = true;
        }
    }

    /// `npc_solenorAI::OnScriptEventHappened` (`silithus.cpp:464-468`).
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn solenor_on_script_event(
        &mut self,
        guid: ObjectGuid,
        _event: u32,
        _data: u32,
        invoker: ObjectGuid,
    ) {
        // Fork gates on `pInvoker->IsPlayer()` (cpp 466).
        if invoker.is_player() {
            self.solenor_begin_event(guid, invoker);
        }
    }

    /// `npc_solenorAI::Aggro` (`silithus.cpp:303-311`).
    pub(super) fn solenor_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Fork gates on hunter class + guid match (cpp 305; quest-status arm
        // commented out).
        if !who.is_player() {
            self.solenor_demon_despawn(guid, true);
            return;
        }
        // NEEDS-MAP-HELPER: `pWho->GetClass() == CLASS_HUNTER` (cpp 305).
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

    /// `npc_solenorAI::EnterEvadeMode` (`silithus.cpp:313-318`): pre-base
    /// work ONLY (the dispatcher calls reset after).
    #[allow(clippy::unused_self)]
    pub(super) fn solenor_enter_evade(&mut self, _guid: ObjectGuid) {
        // NOTE: `RemoveGuardians` (cpp 315) removes guardian-type pets
        // only; temp-summon guardian typing is an explicit Tier-1 non-goal
        // (`pets.rs`), so the call is a no-op here. The base evade runs in
        // the dispatcher after this hook.
    }

    /// `npc_solenorAI::JustSummoned` (`silithus.cpp:320-324`).
    pub(super) fn solenor_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        if let Some(victim) = self.unit_victim(guid) {
            self.attack_start(summoned, victim);
        }
    }

    /// `npc_solenorAI::JustDied` (`silithus.cpp:326-337`).
    pub(super) fn solenor_just_died(&mut self, guid: ObjectGuid) {
        // `SetHomePosition` + DRSS-scaled `SetRespawnDelay/Time` +
        // `SaveRespawnTime` (cpp 328-336): the saved-row write rides the
        // helper's store event.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.home_position = Position::new(-7_724.21, 1_676.43, 7.057_1, 4.800_44);
        }
        let delay = self.drss_respawn_delay(3 * 3_600);
        self.set_creature_respawn_delay(guid, delay);
        self.set_creature_respawn_time(guid, delay);
    }

    /// `npc_solenorAI::DemonDespawn` (`silithus.cpp:340-370`).
    fn solenor_demon_despawn(&mut self, guid: ObjectGuid, triggered: bool) {
        // NOTE: `RemoveGuardians` (cpp 341) is the guardian-pet no-op
        // (see `solenor_enter_evade`).
        // `SetHomePosition` + `SetRespawnDelay/Time(15 * MINUTE)` +
        // `SaveRespawnTime` (cpp 342-345): staged below, saved-row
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
                // Threat-list transfer (cpp 352-366): alive victims enter
                // combat with the cleaner.
                for victim in self.threat_targets_sorted(guid) {
                    if self.unit_is_alive(victim) {
                        self.enter_combat(cleaner, victim);
                        self.attack_start(cleaner, victim);
                    }
                }
            }
        }
        // `ForcedDespawn()` (cpp 368): out now, back on the staged 15min.
        self.despawn_creature_now(guid, 15 * 60);
    }

    /// `npc_solenorAI::SpellHit` (`silithus.cpp:372-379`).
    pub(super) fn solenor_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != SOLENOR_SPELL_WING_CLIP_R3 {
            return;
        }
        // `DoCastSpellIfCan(me, SPELL_CRIPPLING_CLIP, CF_TRIGGERED)` (cpp 376).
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

    /// `npc_solenorAI::UpdateAI` (`silithus.cpp:381-462`).
    #[allow(clippy::too_many_lines)]
    pub(super) fn solenor_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Nelson transform arm (cpp 384-404).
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
        // Slayer despawn / soul-flame arms (cpp 407-428, `<=` heads).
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
                // Delayed cast so the animation is visible (cpp 423).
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
        // Multi-threat despawn (cpp 436-437).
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
            // `GetDistance2d(pUnit) > 5.0` gate (cpp 451).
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

    // `npc_creeping_doomAI` is stateless (cpp 477-495): variant
    // `CreepingDoom` carries no payload, no state accessor.

    /// `npc_creeping_doomAI::DamageTaken` (`silithus.cpp:483-494`).
    #[allow(clippy::unused_self)]
    pub(super) fn creeping_doom_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        // NEEDS-MAP-HELPER: `GetCharmerOrOwner` (cpp 487).
        let _ = (guid, attacker);
    }

    /// `npc_colossusAI::Reset` (`silithus.cpp:543-548`).
    pub(super) fn colossus_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.colossus_state_mut(guid) {
            s.first_smash = true;
            s.colossal_smash_timer_ms = 60_000;
            s.colossal_smash_emote_timer_ms = 0;
        }
        // Ctor yell-by-entry (cpp 519-537): said once.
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

    /// `npc_colossusAI::EnterEvadeMode` (`silithus.cpp:554-561`): pre-base
    /// work ONLY (the dispatcher calls reset after).
    pub(super) fn colossus_enter_evade(&mut self, guid: ObjectGuid) {
        self.remove_all_auras(guid);
        // `DeleteThreatList` (cpp 557) + `MoveIdle()` (cpp 560).
        self.delete_threat_list(guid);
        self.creature_move_idle(guid);
    }

    /// `npc_colossusAI::UpdateAI` (`silithus.cpp:563-591`).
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
            // Fork smash call (silithus.cpp:572).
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
            // Fork smash follow-through (silithus.cpp:584).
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

    /// `npc_Geologist_LarksbaneAI::Reset` (`silithus.cpp:651-658`).
    pub(super) fn larksbane_reset(&mut self, guid: ObjectGuid) {
        // `SetFlag(UNIT_NPC_FLAGS, QUESTGIVER | GOSSIP)` (cpp 653-654):
        // read-modify-write through `UNIT_NPC_FLAGS` (NAGMARA precedent).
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

    /// `npc_Geologist_LarksbaneAI::QuestCompleted` (`silithus.cpp:660-674`):
    /// quest-reward glue (`QuestComplete_npc_Geologist_Larksbane`, cpp 906).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn larksbane_quest_completed(&mut self, guid: ObjectGuid) {
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags & !(LARKSBANE_UNIT_NPC_FLAG_QUESTGIVER | LARKSBANE_UNIT_NPC_FLAG_GOSSIP),
        );
        // `SummonGameObject(GO_GLYPHED_CRYSTAL, ...)` x3 (cpp 665-669);
        // crystal `Use` / `Delete` in actions 2/27 (cpp 690-693/866-871)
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

    /// `npc_Geologist_LarksbaneAI::Larksbane_DoAction`
    /// (`silithus.cpp:676-890`).
    #[allow(clippy::too_many_lines)] // fork scene transcription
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
                // NEEDS-MAP-HELPER: crystal `Use` (cpp 690-693).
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
                // NEEDS-MAP-HELPER: crystal `Delete` (cpp 866-871).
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

    /// `npc_Geologist_LarksbaneAI::UpdateAI` (`silithus.cpp:892-901`).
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

    /// `npc_Emissary_RomankhanAI::Reset` (`silithus.cpp:945-958`).
    pub(super) fn romankhan_reset(&mut self, guid: ObjectGuid) {
        let wilt = self.rng.urand(3000, 5000);
        let shock = self.rng.urand(8000, 12_000);
        // NEEDS-MAP-HELPER: `ClearCreatureState(CSTATE_REGEN_MANA)` +
        // `SetPower(POWER_MANA, 0)` (cpp 952-953).
        if let Some(s) = self.romankhan_state_mut(guid) {
            s.wilt_timer_ms = wilt;
            s.shock_timer_ms = shock;
            s.sanity_timer_ms = 1;
            s.check_player_timer_ms = 1000;
            s.need_check = false;
            s.player_guids.fill(ObjectGuid::EMPTY);
        }
    }

    /// `npc_Emissary_RomankhanAI::Aggro` (`silithus.cpp:959`).
    #[allow(clippy::unused_self)]
    pub(super) fn romankhan_aggro(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {
        // NEEDS-MAP-HELPER: `AddCreatureState(CSTATE_REGEN_MANA)` (cpp 959).
    }

    /// `npc_Emissary_RomankhanAI::SpellHitTarget` (`silithus.cpp:963-984`).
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

    /// `npc_Emissary_RomankhanAI::UpdateAI` (`silithus.cpp:986-1063`).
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
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)` (cpp 993).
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
        // Mana-gated sanity cast (cpp 1017-1030): mana percent and
        // `SetPower` have no helper (see unresolved).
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
            // NEEDS-MAP-HELPER: `GetManaPercent() == 100.0` gate (cpp 1017).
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
            // Fork `GetMap()->GetUnit(guid)` (cpp 1044): same-map
            // typed lookup (`Map::player`, pre-existing); the tracked
            // guids are players, so the player arm is the live one.
            if self.player(tracked_guid).is_none() {
                continue;
            }
            self.enter_combat(tracked_guid, guid);
            if !self.unit_is_alive(tracked_guid) {
                // NEEDS-MAP-HELPER: +2% mana per death (cpp 1052).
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

    /// `npc_anachronos_the_ancientAI::Reset` (`silithus.cpp:1237-1258`).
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
        // `SetRespawnDelay(DAY)` (cpp 1256) + `SetFlag(UNIT_FIELD_FLAGS,
        // UNIT_FLAG_SPAWNING)` (cpp 1257).
        self.set_creature_respawn_delay(guid, 86_400);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | ANACHRONOS_UNIT_FLAG_SPAWNING,
        );
    }

    /// `npc_anachronos_the_ancientAI::BeginScene` (`silithus.cpp:1260`):
    /// quest glue (`QuestAcceptGO_crystalline_tear`, cpp 2006+).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn anachronos_begin_scene(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.anachronos_state_mut(guid) {
            s.event_timer_ms = 100;
        }
    }

    /// `npc_anachronos_the_ancientAI::AbortScene` (`silithus.cpp:1262-1289`).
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
        // `SetVisibility(VISIBILITY_OFF)` (cpp 1287) is subsumed by the
        // immediate despawn below (both end client-invisible; the
        // fork's 900s `ForcedDespawn(SCENE_BLOCK_TIME)` delay has no
        // helper — NEEDS-MAP-HELPER timed arm, cpp 1288).
        self.despawn_creature_now(guid, 0);
    }

    /// `npc_anachronos_the_ancientAI::JustDied` (`silithus.cpp:1291`).
    pub(super) fn anachronos_just_died(&mut self, guid: ObjectGuid) {
        self.anachronos_abort_scene(guid);
    }

    /// `npc_anachronos_the_ancientAI::SetupAQGate` (`silithus.cpp:1293-1305`).
    fn anachronos_setup_gate(&mut self, guid: ObjectGuid, phase: u32) {
        // `AQ_OPEN_IF_CLOSED` re-resolves the gate GOs (cpp 1295-1300);
        // other phases reuse the last resolution.
        let barrier = self.nearest_gameobject_with_entry(guid, ANACHRONOS_GO_AQ_BARRIER, 200.0);
        let runes = self.nearest_gameobject_with_entry(guid, ANACHRONOS_GO_AQ_GATE_RUNES, 200.0);
        let roots = self.nearest_gameobject_with_entry(guid, ANACHRONOS_GO_AQ_GATE_ROOTS, 200.0);
        self.anachronos_animate_gate(guid, barrier, phase);
        self.anachronos_animate_gate(guid, runes, phase);
        self.anachronos_animate_gate(guid, roots, phase);
        let _ = phase;
    }

    /// `npc_anachronos_the_ancientAI::AnimateAQGate` (`silithus.cpp:1307-1362`).
    #[allow(clippy::match_same_arms)]
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    #[allow(clippy::self_only_used_in_recursion)]
    fn anachronos_animate_gate(&mut self, guid: ObjectGuid, go: Option<ObjectGuid>, phase: u32) {
        let Some(go) = go else {
            return;
        };
        match phase {
            ANACHRONOS_AQ_OPEN_IF_CLOSED => {
                // NEEDS-MAP-HELPER: `GetGoState() == GO_STATE_READY` gate
                // (cpp 1320); on success `SetGoState(GO_STATE_ACTIVE)` +
                // `SetVisible(false)` and set `aq_open = false` (cpp
                // 1321-1326).
                let _ = (guid, go);
            }
            ANACHRONOS_AQ_PREPARE_CLOSE => {
                // NEEDS-MAP-HELPER: `SetVisible(true)` (cpp 1334).
            }
            ANACHRONOS_AQ_CLOSE => {
                // NEEDS-MAP-HELPER: `ResetDoorOrButton` +
                // `SetGoState(GO_STATE_READY)` (cpp 1340-1341).
            }
            ANACHRONOS_AQ_CLOSE_QUIETLY => {
                // NEEDS-MAP-HELPER: `SetVisible(false)` + CLOSE +
                // `SetVisible(true)` (cpp 1344-1348).
                self.anachronos_animate_gate(guid, Some(go), ANACHRONOS_AQ_CLOSE);
            }
            ANACHRONOS_AQ_RESET => {
                // Fork gate reset (silithus.cpp:1351-1360): GO-state
                // restore + visibility flicker gated on the aq-open
                // flag. No GO-state/visibility writer on `Map`
                // (S-42B AQ lane owns this arm); the cited
                // entry-gated flag write matches no fork line in
                // this range, so nothing is transcribed for it.
            }
            _ => {}
        }
    }

    /// `npc_anachronos_the_ancientAI::DoSummonDragons`
    /// (`silithus.cpp:1364-1368`).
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

    /// `npc_anachronos_the_ancientAI::DoSummonWarriors`
    /// (`silithus.cpp:1370-1396`).
    fn anachronos_do_summon_warriors(&mut self, guid: ObjectGuid) {
        // Fork `GetRandomPoint(anchor, 20.0)` (cpp 1376/1383).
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

    /// `npc_anachronos_the_ancientAI::DoUnsummonArmy`
    /// (`silithus.cpp:1398-1405`).
    fn anachronos_unsummon_army(&mut self, guid: ObjectGuid) {
        let guids = self
            .anachronos_state_mut(guid)
            .map(|s| s.qiraji_warrior_guids.clone())
            .unwrap_or_default();
        for g in guids {
            if self.creatures.contains_key(&g) {
                // NEEDS-MAP-HELPER: `DisappearAndDie` corpse removal (cpp
                // 1404).
                self.despawn_creature_now(g, 0);
            }
        }
    }

    /// `npc_anachronos_the_ancientAI::AddKaldoreiThreat`
    /// (`silithus.cpp:1407-1413`).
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

    /// `npc_anachronos_the_ancientAI::JustSummoned`
    /// (`silithus.cpp:1415-1467`).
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
                // Fork npc-flags clear (silithus.cpp:1425).
                let _ = self.object_set_field(summoned, u32::from(offsets::UNIT_NPC_FLAGS), 0);
            }
            Some(ANACHRONOS_NPC_CAELESTRASZ) => {
                if let Some(s) = self.anachronos_state_mut(guid) {
                    s.caelestrasz_guid = summoned;
                }
                // Fork npc-flags clear (silithus.cpp:1429).
                let _ = self.object_set_field(summoned, u32::from(offsets::UNIT_NPC_FLAGS), 0);
            }
            Some(ANACHRONOS_NPC_ARYGOS) => {
                if let Some(s) = self.anachronos_state_mut(guid) {
                    s.arygos_guid = summoned;
                }
                // Fork npc-flags clear (silithus.cpp:1433).
                let _ = self.object_set_field(summoned, u32::from(offsets::UNIT_NPC_FLAGS), 0);
            }
            Some(
                ANACHRONOS_NPC_CONQUEROR
                | ANACHRONOS_NPC_WASP
                | ANACHRONOS_NPC_DRONE
                | ANACHRONOS_NPC_TANK,
            ) => {
                // Fork `SetFactionTemplateId(14)` (cpp 1439).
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
                    // `MoveChase(target)` on self (cpp 1449).
                    self.creature_move_chase(guid, target, 0.0, 0.0);
                    self.attack_start(summoned, target);
                    self.add_threat(target, summoned, 100.0);
                    // `MoveChase(summoned)` on the kaldorei (cpp 1453).
                    self.creature_move_chase(target, summoned, 0.0, 0.0);
                    self.attack_start(target, summoned);
                }
                // Fork untouchable summon (silithus.cpp:1457).
                let _ = self.object_add_flag(
                    summoned,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    ANACHRONOS_UNIT_FLAG_IMMUNE_TO_NPC,
                );
            }
            Some(ANACHRONOS_NPC_KALDOREI) => {
                // Fork `SetFactionTemplateId(1608)` (cpp 1461).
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
        // `SetRespawnDelay(DAY)` (cpp 1466).
        self.set_creature_respawn_delay(guid, 86_400);
    }

    /// `npc_anachronos_the_ancientAI::DoTimeStopArmy`
    /// (`silithus.cpp:1498-1521`).
    fn anachronos_do_time_stop_army(&mut self, guid: ObjectGuid) {
        let guids = self
            .anachronos_state_mut(guid)
            .map(|s| s.qiraji_warrior_guids.clone())
            .unwrap_or_default();
        // NEEDS-MAP-HELPER: `GetMap()->GetUnit(guid)` for the explicit
        // iterator type (cpp 1502-1504); the tracked list below is the
        // transcribed source.
        for g in guids {
            // `CastSpell(pTemp, 25171)` until time stop (cpp 1506-1507).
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
        // before the time-stop cast (silithus.cpp:1504-1507); the
        // cast above is transcribed (S-41G motion seam). No flag
        // write exists in the cited fork range, so none is
        // transcribed.
    }

    /// `npc_anachronos_the_ancientAI::DoCastTriggerSpellOnEnemies`
    /// (`silithus.cpp:1523-1545`).
    fn anachronos_do_cast_trigger_spell_on_enemies(&mut self, guid: ObjectGuid, spell: u32) {
        let guids = self
            .anachronos_state_mut(guid)
            .map(|s| s.qiraji_warrior_guids.clone())
            .unwrap_or_default();
        for g in guids {
            if self.object_entry(g) != Some(ANACHRONOS_NPC_KALDOREI) {
                continue;
            }
            // `DoCastSpellIfCan(pTemp, spell, CF_TRIGGERED)` (cpp 1531-1535).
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
            // NEEDS-MAP-HELPER: `RemoveAllAttackers` (cpp 1539).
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

    /// `npc_anachronos_the_ancientAI::MovementInform` (`silithus.cpp:1547-1568`).
    pub(super) fn anachronos_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork gates on `POINT_MOTION_TYPE` (cpp 1549).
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

    /// `npc_anachronos_the_ancientAI::SummonedMovementInform`
    /// (`silithus.cpp:1570-1596`).
    pub(super) fn anachronos_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        summoned: ObjectGuid,
        point_id: u32,
    ) {
        // Fork gates on `POINT_MOTION_TYPE` (cpp 1572).
        let opts = ANACHRONOS_MOVE_PATHFINDING | ANACHRONOS_MOVE_RUN_MODE;
        match point_id {
            ANACHRONOS_POINT_DRAGON_ATTACK => {
                // Fork walk on (silithus.cpp:1576).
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

    /// `npc_anachronos_the_ancientAI::UpdateAI` (`silithus.cpp:1598-2002`).
    /// Fork head is `m_uiEventTimer <= uiDiff` with `++m_uiEventStage` after
    /// the switch (cpp 1600/1997-1999).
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

    /// Event-machine stages 0-19 (`silithus.cpp:1604-1759`).
    #[allow(clippy::too_many_lines)] // fork scene transcription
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
                // Fork walk off on the three dragons (silithus.cpp:1660-1662).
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
                // NOTE: `GetMotionMaster()->Clear()` (cpp 1672-1677,
                // via `SummonedMovementInform`) has no unambiguous target
                // in this stage — the fork walk-off case issues its
                // `MovePoint`s with no preceding clear, so a clear here
                // would cancel the moves issued above. No port; named
                // remainder for the Anachronos lane owner (S-42B).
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

    /// Event-machine stages 20-54 (`silithus.cpp:1760-2002`).
    #[allow(clippy::too_many_lines)] // fork scene transcription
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
                // transcribed trigger below (cpp 1793).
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
                    // No `GO_AQ_SCEPTER` summon exists at the cited fork
                    // line: the scepter arrives as a virtual item
                    // (`silithus.cpp:1896`), so this half stays dropped.
                    // `SetFlag(UNIT_FIELD_FLAGS, UNIT_FLAG_NOT_SELECTABLE
                    // | UNIT_FLAG_SPAWNING)` (cpp 1890).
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
                    // Fork trigger morph (silithus.cpp:1896).
                    self.creature_update_entry(trigger, ANACHRONOS_NPC_FANDRAL);
                }
                *next = 9000;
            }
            38 => {
                self.do_script_text(ANACHRONOS_SAY_FANDRAL_EPILOGUE_4, fandral, None, -1);
                // NEEDS-MAP-HELPER: `SetVirtualItem(BASE_ATTACK,
                // ITEM_SCEPTER)` x2 (cpp 1901-1902).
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
                // + `MovePoint(POINT_ID_SCEPTER...)` (cpp 1915-1917).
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
                    // NEEDS-MAP-HELPER: `SUMMON` gameobject despawn (cpp 1958).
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
                // Fork liftoff (silithus.cpp:1986-1988).
                self.handle_emote_command(guid, ANACHRONOS_EMOTE_ONESHOT_LIFTOFF);
                // NEEDS-MAP-HELPER: player quest credit
                // (`GroupEventHappens(QUEST_A_PAWN...)` silithus.cpp:1962
                // plus the `HasItemCount(20723 || 20722)` gate, the
                // `CompleteQuest` per race/class arms (`EVENT_SKERAM`
                // states), and `AreaExplored` for present players):
                // no quest-credit helper on `Map` (S-42B AQ lane).
                // No entry rewrite exists in the cited fork range,
                // so none is transcribed.
                let _ = player;
                *next = 0;
            }
            _ => {
                // Stage 54: `AbortScene()` (cpp 1981) — runs one step after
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

    /// `mob_HiveRegal_HunterKillerAI::Reset` (`silithus.cpp:2329-2340`).
    pub(super) fn hunter_killer_reset(&mut self, guid: ObjectGuid) {
        // NOTE: the fork `Reset` (cpp 2331-2337) carries timers only —
        // the camp walk runs from `UpdateAI` (transcribed below), so no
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

    /// `mob_HiveRegal_HunterKillerAI::UpdateAI` (`silithus.cpp:2342-2411`).
    #[allow(clippy::too_many_lines)]
    pub(super) fn hunter_killer_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let reached = self
            .hunter_killer_state_mut(guid)
            .is_some_and(|s| s.reached_camp);
        // Camp walk (cpp 2344-2361): distance / walk speed per waypoint.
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
                    // `SetHomePosition` to the camp (cpp 2350; the fork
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
                    // `moveTimer = dist / (walk * 0.003)` (cpp 2355-2358,
                    // transcribed exactly as written).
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
        // Victim-in-range gate for the spell arms (cpp 2363-2366).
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
            // `GetVictimInRangePlayerOnly(30, true)` (cpp 2384): iterate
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

    /// `npc_Krug_SkullSplitAI::Reset` (`silithus.cpp:2462-2470`).
    pub(super) fn krug_reset(&mut self, guid: ObjectGuid) {
        // Gossip flag re-arm (cpp 2464-2465): read-modify-write through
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

    /// `npc_Krug_SkullSplitAI::StartEvent` (`silithus.cpp:2472-2503`):
    /// gossip glue (`GossipSelect_npc_Krug_SkullSplit`, cpp 2689+).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn krug_start_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        self.krug_init_other_npc_guids(guid);
        self.krug_reset_event(guid);
        let hk = HUNTERKILLER_SPAWN;
        // NOTE: fork `SummonCreature(..., 450000, true)` (cpp 2482); the
        // trailing `true` has no port parameter and is dropped.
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
        // `SetRespawnDelay(460)` (cpp 2485); player quest state
        // `QUEST_FIELD_DUTY` -> papers (cpp 2486-2502) stays a quest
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

    /// `npc_Krug_SkullSplitAI::GetEventStatus` (`silithus.cpp:2505`).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn krug_event_status(&self, guid: ObjectGuid) -> u8 {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KrugSkullSplit(s)) => Some(s.event_status),
                _ => None,
            })
            .unwrap_or(KRUG_EVENT_NOT_STARTED)
    }

    /// `npc_Krug_SkullSplitAI::InitOtherNPCsGuids` (`silithus.cpp:2507-2517`).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn krug_init_other_npc_guids(&mut self, guid: ObjectGuid) {
        let merok = self.nearest_creature_with_entry(guid, HUNTERKILLER_NPC_MEROK, 250.0);
        let shai = self.nearest_creature_with_entry(guid, HUNTERKILLER_NPC_SHAI, 250.0);
        if let Some(s) = self.krug_state_mut(guid) {
            // Fork entry checks guard the assignment (cpp 2512-2515).
            if merok.is_some() {
                s.merok_guid = merok.unwrap_or(ObjectGuid::EMPTY);
            }
            if shai.is_some() {
                s.shai_guid = shai.unwrap_or(ObjectGuid::EMPTY);
            }
        }
    }

    /// `npc_Krug_SkullSplitAI::ResetEvent` (`silithus.cpp:2519-2537`).
    fn krug_reset_event(&mut self, guid: ObjectGuid) {
        let hk = self
            .krug_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.hunter_killer_guid);
        if !hk.is_empty() && self.creatures.contains_key(&hk) {
            if self.unit_is_alive(hk) {
                // NEEDS-MAP-HELPER: `AddObjectToRemoveList` (cpp 2525).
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
        // `SetRespawnDelay(460)` (cpp 2536).
        self.set_creature_respawn_delay(guid, 460);
    }

    /// `npc_Krug_SkullSplitAI::ResetOtherNPCsPosition`
    /// (`silithus.cpp:2539-2561`).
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

    /// `npc_Krug_SkullSplitAI::CompleteEvent` (`silithus.cpp:2563-2589`).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn krug_complete_event(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `GroupEventHappens(QUEST_FIELD_DUTY, ...)` /
        // `QUEST_FIELD_DUTY_PAPERS` (cpp 2566-2569).
        self.krug_reset_other_npc_positions(guid);
        if let Some(s) = self.krug_state_mut(guid) {
            s.event_status = KRUG_EVENT_COMPLETE;
            s.event_reset_timer_ms = 600_000;
        }
        // `SetRespawnDelay(460)` (cpp 2588).
        self.set_creature_respawn_delay(guid, 460);
    }

    /// `npc_Krug_SkullSplitAI::SummonedCreatureJustDied`
    /// (`silithus.cpp:2592-2607`).
    pub(super) fn krug_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        // `KILLCOUNT` arm (cpp 2595-2599): hunter-killer kill quest credit.
        // NEEDS-MAP-HELPER: `KilledMonsterCredit(QUEST_KILL_CREDIT)` gated on
        // `victim == m_hunterKillerGUID` (cpp 2596-2598).
        // NOTE: fork rearms `m_uiInitTimer = 60000` here (cpp 2598);
        // the timer has no other reader; dropped (see unresolved).
        if let Some(s) = self.krug_state_mut(guid) {
            if victim == s.hunter_killer_guid {
                s.hunter_killer_guid = ObjectGuid::EMPTY;
            }
        }
        // Merok/Shai death resets the event (cpp 2600-2606).
        let (merok, shai) = self
            .krug_state_mut(guid)
            .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                (s.merok_guid, s.shai_guid)
            });
        if victim == merok || victim == shai {
            self.krug_reset_event(guid);
        }
    }

    /// `npc_Krug_SkullSplitAI::SummonedCreatureDespawn`
    /// (`silithus.cpp:2608-2614`).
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

    /// `npc_Krug_SkullSplitAI::JustDied` (`silithus.cpp:2616-2617`).
    pub(super) fn krug_just_died(&mut self, guid: ObjectGuid) {
        self.krug_reset_event(guid);
    }

    /// `npc_Krug_SkullSplitAI::UpdateAI` (`silithus.cpp:2619-2678`).
    #[allow(clippy::too_many_lines)]
    pub(super) fn krug_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (status, already_moved) = self
            .krug_state_mut(guid)
            .map_or((KRUG_EVENT_NOT_STARTED, true), |s| {
                (s.event_status, s.already_moved)
            });
        // Reset-timer arm (cpp 2622-2633).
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
                // Move Merok/Shai to spawn positions (cpp 2645-2657).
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
            // Grunt scan (cpp 2664-2672): alive grunts within 30 yd say line 7.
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
                    // (cpp 2604-2605 bowdlerized): the hunter-killer cast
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

    /// `npc_MerokAI::Reset` (`silithus.cpp:2739`).
    pub(super) fn merok_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.merok_state_mut(guid) {
            s.healing_wave_ms = 12_000;
        }
    }

    /// `npc_MerokAI::UpdateAI` (`silithus.cpp:2741-2764`).
    pub(super) fn merok_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.get_hostile_target(guid).is_none() {
            return;
        }
        // `IsNonMeleeSpellCasted` gate (cpp 2744).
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
            // (cpp 2749): heal the lowest-HP friendly unit in 60 yd.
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

    /// `npc_ShaiAI::Reset` (`silithus.cpp:2776`).
    pub(super) fn shai_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.shai_state_mut(guid) {
            s.flash_heal_ms = 12_000;
        }
    }

    /// `npc_ShaiAI::UpdateAI` (`silithus.cpp:2778-2801`).
    pub(super) fn shai_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.get_hostile_target(guid).is_none() {
            return;
        }
        // `IsNonMeleeSpellCasted` gate (cpp 2781).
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
            // (cpp 2786).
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

    /// `mob_captured_felwood_oozeAI::UpdateAI` (`ungoro_crater.cpp:365-393`):
    /// OOC merge machine, no combat head.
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
                    // `MoveFollow(primalOoze, 2.0f, 0)` (cpp 375; the
                    // marker cited PET consts, but the fork passes the
                    // literals).
                    self.creature_move_follow(guid, primal, 2.0, 0.0);
                } else {
                    // No primal within 30 yd: instant despawn (cpp 377).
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
                // `GetDistance2d(pPrimal) <= PET_FOLLOW_DIST` merge (cpp 385).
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
                    // `DespawnOrUnsummon(5000)` (cpp 389): merges, gone 5s
                    // later on the staged delay.
                    let delay = self.creature_respawn_delay(guid);
                    self.despawn_creature_after(guid, 5_000, delay);
                }
            }
        }
    }

    /// `mob_captured_felwood_oozeAI::MovementInform`
    /// (`ungoro_crater.cpp:362-363`).
    pub(super) fn ooze_primal_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork gates on `FOLLOW_MOTION_TYPE`; the dispatcher passes only the
        // point id (cpp 362), so the follow branch is unresolved gating-wise.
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

    /// `npc_precious_the_devourerAI::Reset` (`ungoro_crater.cpp:429-435`).
    pub(super) fn precious_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.precious_state_mut(guid) {
            s.split_check_timer_ms = 7500;
        }
        // `SetVisibility(VISIBILITY_ON)` (cpp 434).
        self.set_visibility(guid, UnitVisibility::On);
    }

    /// `npc_precious_the_devourerAI::Aggro` (`ungoro_crater.cpp:437-441`).
    pub(super) fn precious_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let simone = self
            .precious_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.simone_guid);
        if self.creatures.contains_key(&simone) && self.unit_is_alive(simone) {
            // NEEDS-MAP-HELPER: `simone->AI()->AttackStart(who)` cross-AI
            // attack start (cpp 439).
            let _ = who;
        }
    }

    /// `npc_precious_the_devourerAI::EnterEvadeMode`
    /// (`ungoro_crater.cpp:443-449`): pre-base work ONLY (the dispatcher
    /// calls reset after).
    pub(super) fn precious_enter_evade(&mut self, guid: ObjectGuid) {
        if !self.unit_is_alive(guid) {
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `npc_precious_the_devourerAI::DamageTaken`
    /// (`ungoro_crater.cpp:451-460`).
    pub(super) fn precious_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        // `UpdateLeashExtensionTime` on Simone (cpp 453; fork extends
        // while Precious is at/below 35%). The fork's 12 s
        // `IsOutOfThreatArea` consumer is unmodeled — named remainder,
        // owner S-42B (threat lane).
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

    /// `npc_precious_the_devourerAI::UpdateAI` (`ungoro_crater.cpp:462-479`).
    pub(super) fn precious_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.get_hostile_target(guid).is_none() {
            // OOC summon-cleanup (cpp 465-470).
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

    /// `npc_simone_seductressAI::Reset` (`ungoro_crater.cpp:515-524`).
    pub(super) fn seductress_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.seductress_state_mut(guid) {
            s.temptress_kiss_timer_ms = 0;
            s.lighting_bolt_timer_ms = 0;
            s.threat_check_timer_ms = 5000;
            s.split_check_timer_ms = 7500;
            s.despawn_timer_ms = 1_200_000;
        }
        // `SetVisibility(VISIBILITY_ON)` (fork `Reset`).
        self.set_visibility(guid, UnitVisibility::On);
    }

    /// `npc_simone_seductressAI::JustReachedHome` (`ungoro_crater.cpp:526-545`).
    #[allow(clippy::unused_self)]
    pub(super) fn seductress_just_reached_home(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `SummonCreature(NPC_PRECIOUS_THE_DEVOURER, ...)`
        // with cross-script `m_simoneGuid` link + `SetRespawnDelay/Time(0)` /
        // `SaveRespawnTime` (cpp 531-541).
        let _ = guid;
    }

    /// `npc_simone_seductressAI::Aggro` (`ungoro_crater.cpp:547-552`).
    pub(super) fn seductress_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let precious = self
            .seductress_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.precious_guid);
        if self.creatures.contains_key(&precious) && self.unit_is_alive(precious) {
            // Fork `precious->AI()->AttackStart(who)` (cpp 550).
            self.attack_start(precious, who);
        }
    }

    /// `npc_simone_seductressAI::JustDied` (`ungoro_crater.cpp:581-592`).
    pub(super) fn seductress_just_died(&mut self, guid: ObjectGuid) {
        // DRSS `SetRespawnDelay/Time` + `SaveRespawnTime` on the linked
        // simone (the old marker cited the wrong fork lines and the wrong
        // target; the fork reads `m_simoneGuid`).
        let simone = self
            .seductress_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.simone_guid);
        if !simone.is_empty() {
            let delay = self.drss_respawn_delay(3 * 3_600);
            self.set_creature_respawn_delay(simone, delay);
            self.set_creature_respawn_time(simone, delay);
        }
    }

    /// `npc_simone_seductressAI::DamageTaken` (`ungoro_crater.cpp:564-575`).
    pub(super) fn seductress_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        // `UpdateLeashExtensionTime` on Precious (cpp 566; fork extends
        // while Simone is at/below 35%). The fork's 12 s
        // `IsOutOfThreatArea` consumer is unmodeled — named remainder,
        // owner S-42B (threat lane).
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

    /// `npc_simone_seductressAI::SpellHit` (`ungoro_crater.cpp:577-590`).
    pub(super) fn seductress_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != SIMONE_SPELL_VIPER_STING_R3 {
            return;
        }
        // `DoCastSpellIfCan(me, SPELL_SILENCE, true)` (cpp 585): triggered.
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
        // Fork `AttackStart` targets the hostile target when present (cpp 588).
        if let Some(target) = self.get_hostile_target(guid) {
            self.attack_start(guid, target);
        }
    }

    /// `npc_simone_seductressAI::DemonDespawn` (`ungoro_crater.cpp:592-605`).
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
        // `SaveRespawnTime` (cpp 598-602; saved-row write rides the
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
        // Cleaner summon on the triggered arm (cpp 606-643): own plus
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
        // (cpp 645-650), then self (cpp 652-654): both leave the
        // world with no respawn (the event chain re-summons them).
        if !precious.is_empty() && self.creatures.contains_key(&precious) {
            self.despawn_creature_now(precious, u32::MAX);
        }
        self.despawn_creature_now(guid, u32::MAX);
    }

    /// `npc_simone_seductressAI::UpdateAI` (`ungoro_crater.cpp:607-671`).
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
            // OOC split-check (cpp 616-621).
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
            // Multi-threat despawn (cpp 631-636).
            if self.threat_targets_sorted(guid).len() > 1 {
                self.seductress_demon_despawn(guid, true);
                return;
            }
            if let Some(s) = self.seductress_state_mut(guid) {
                s.threat_check_timer_ms = 1000;
            }
        }
        // Kiss below 35% (cpp 639-650); hunter only (cp 642: hunter or pet
        // gate transcribed as hunter-class reuse note).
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
            // NEEDS-MAP-HELPER: `pUnit->GetClass() == CLASS_HUNTER` via
            // `NEFARIAN_CLASS_HUNTER` + pet exclusion (cpp 642).
            let hunter = self
                .threat_targets_sorted(guid)
                .into_iter()
                .find(|t| t.is_player());
            if let Some(hunter) = hunter {
                // NEEDS-MAP-HELPER: `m_hunterGuid` re-target (cpp 645).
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
            // NEEDS-MAP-HELPER: `GetDistance(spell) > 30` range gate (cpp 656).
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

    /// `npc_simone_the_inconspicuousAI::Reset` (`ungoro_crater.cpp:756-770`).
    pub(super) fn inconspicuous_reset(&mut self, guid: ObjectGuid) {
        // `SetUInt32Value(UNIT_NPC_FLAGS, UNIT_NPC_FLAG_GOSSIP)` (cpp 759):
        // read-modify-write through `UNIT_NPC_FLAGS`.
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
        // (cpp 764-769); re-resolved per use below.
    }

    /// `npc_simone_the_inconspicuousAI::Transform`
    /// (`ungoro_crater.cpp:772-792`).
    fn inconspicuous_transform(&mut self, guid: ObjectGuid) {
        // `Transform` (cpp 777-812): demon + devourer summons with
        // cross-script `m_simoneGuid`/`m_preciousGuid` links, the old
        // precious despawned. The fork despawns self mid-arm; here self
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
                // `asActiveObject` (cpp 798, trailing `true`).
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
            // Old precious OFF + `ForcedDespawn` (cpp 810-811).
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

    /// `npc_simone_the_inconspicuousAI::BeginEvent`
    /// (`ungoro_crater.cpp:794-802`): gossip glue
    /// (`GossipSelect_npc_simone_the_inconspicuous`, cpp 820+).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn inconspicuous_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        // NOTE: fork stores `m_playerGUID` (gossip glue, never read); dropped.
        let _ = player;
        // `SetUInt32Value(UNIT_NPC_FLAGS, UNIT_NPC_FLAG_NONE)` (cpp 797):
        // read-modify-write through `UNIT_NPC_FLAGS`.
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

    /// `npc_simone_the_inconspicuousAI::UpdateAI` (`ungoro_crater.cpp:804-815`).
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

    /// `npc_artoriusAI::Reset` (`winterspring.cpp:75-105`).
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
        // Fork amiable gossip flag (winterspring.cpp:89).
        if entry == Some(ARTORIUS_NPC_AMIABLE) {
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), 1);
        }
    }

    /// `npc_artoriusAI::Transform` (`winterspring.cpp:107-115`).
    fn artorius_transform(&mut self, guid: ObjectGuid) {
        self.handle_emote_command(guid, ARTORIUS_EMOTE_ROAR);
        // Fork `Transform` (winterspring.cpp:107-115): entry morph,
        // home to current, idle default movement, motion re-init,
        // then `Reset()`.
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

    /// `npc_artoriusAI::BeginEvent` (`winterspring.cpp:117-124`).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn artorius_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if let Some(s) = self.artorius_state_mut(guid) {
            s.hunter_guid = player;
        }
        // Fork event start (winterspring.cpp:120-122): motion stop +
        // idle plus npc-flags clear (ported below); the motion stop
        // stays (S-41G motion seam).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), 0);
        if let Some(s) = self.artorius_state_mut(guid) {
            s.transform = true;
        }
    }

    /// `npc_artoriusAI::OnScriptEventHappened` (`winterspring.cpp:257-261`).
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn artorius_on_script_event(
        &mut self,
        guid: ObjectGuid,
        _event: u32,
        _data: u32,
        invoker: ObjectGuid,
    ) {
        // Fork gates on `pInvoker && pInvoker->IsPlayer()` (cpp 259).
        if invoker.is_player() {
            self.artorius_begin_event(guid, invoker);
        }
    }

    /// `npc_artoriusAI::Aggro` (`winterspring.cpp:127-135`).
    pub(super) fn artorius_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // NEEDS-MAP-HELPER: `pWho->GetClass() == CLASS_HUNTER` via
        // `NEFARIAN_CLASS_HUNTER` (cpp 129).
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

    /// `npc_artoriusAI::JustDied` (`winterspring.cpp:137-149`).
    pub(super) fn artorius_just_died(&mut self, guid: ObjectGuid) {
        // Same DRSS shape as solenor (cpp 139-148): home snap +
        // scaled delay staged and scheduled.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.home_position = Position::new(7_909.71, -4_598.67, 710.008, 0.606_013);
        }
        let delay = self.drss_respawn_delay(3 * 3_600);
        self.set_creature_respawn_delay(guid, delay);
        self.set_creature_respawn_time(guid, delay);
    }

    /// `npc_artoriusAI::DemonDespawn` (`winterspring.cpp:151-181`).
    fn artorius_demon_despawn(&mut self, guid: ObjectGuid, triggered: bool) {
        // `SetHomePosition` + `SetRespawnDelay/Time(15 * MINUTE)` +
        // `SaveRespawnTime` (cpp 153-156): saved-row write rides the helper.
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
                // Threat-list transfer (cpp 163-177).
                for victim in self.threat_targets_sorted(guid) {
                    if self.unit_is_alive(victim) {
                        self.enter_combat(cleaner, victim);
                        self.add_threat(cleaner, victim, 100.0);
                        self.attack_start(cleaner, victim);
                    }
                }
            }
        }
        // `ForcedDespawn()` (cpp 179): out now, back on the staged 15min.
        self.despawn_creature_now(guid, 15 * 60);
    }

    /// `npc_artoriusAI::SpellHit` (`winterspring.cpp:183-190`).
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
        // `DoCastSpellIfCan(me, SPELL_STINGING_TRAUMA, CF_TRIGGERED)` (cpp 187).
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

    /// `npc_artoriusAI::UpdateAI` (`winterspring.cpp:192-255`).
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
        // Multi-threat despawn (cpp 232-233).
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
            // Rearmed unconditionally (cpp 245); cast gated on 25 yd (cpp 248).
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

    // `npc_umi_yetiAI` is stateless (cpp 285-286): variant `UmiYeti`
    // carries no payload, no state accessor. `Reset`/`UpdateAI` are empty.

    /// `npc_umi_yetiAI::SpellHit` (`winterspring.cpp:287-293`).
    pub(super) fn yeti_spell_hit(&mut self, guid: ObjectGuid, _caster: ObjectGuid, spell_id: u32) {
        if spell_id == YETI_SPELL_UNSUMMON {
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `npc_umi_yetiAI::MoveInLineOfSight` (`winterspring.cpp:295-296`):
    /// empty override suppressing proximity aggro. Transcribed as a no-op in
    /// the same naming shape; routed via `creature_script_move_in_line_of_sight`.
    #[allow(clippy::unused_self)]
    pub(super) fn yeti_move_in_line_of_sight(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {}

    /// `npc_umi_yetiAI::MovementInform` (`winterspring.cpp:298-302`).
    #[allow(clippy::unused_self)]
    pub(super) fn yeti_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork gates on `EFFECT_MOTION_TYPE` + id 1 (cpp 300); the dispatcher
        // passes only the point id.
        if point_id != 1 {
            return;
        }
        // NOTE: no crawl emote exists in the fork yeti AI
        // (winterspring.cpp:267-295 has Reset/MoveInLineOfSight/
        // SpellHit/UpdateAI only); kept as a no-op (S-42B lane).
        let _ = guid;
    }

    fn polly_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PollyAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Polly(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_pollyAI::Reset` (`the_barrens.cpp:49`).
    pub(super) fn polly_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.polly_state_mut(guid) {
            s.said = false;
        }
    }

    /// `npc_pollyAI::Aggro` (`the_barrens.cpp:51-58`).
    pub(super) fn polly_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let said = self
            .ai
            .get(&guid)
            .is_some_and(|ai| matches!(&ai.script, Some(CreatureScriptAi::Polly(s)) if s.said));
        if !said {
            if let Some(s) = self.polly_state_mut(guid) {
                s.said = true;
            }
            // One roll picks squawk or cracker (cpp 54-57).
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

    /// `npc_twiggy_flatheadAI::Reset` (`the_barrens.cpp:216-223`).
    pub(super) fn twiggy_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.twiggy_state_mut(guid) {
            s.event_in_progress = false;
            s.step = 0;
            s.emote_timer_ms = 1000;
            s.player_guid = ObjectGuid::EMPTY;
        }
    }

    /// `npc_twiggy_flatheadAI::CanStartEvent` (`the_barrens.cpp:225-232`):
    /// areatrigger glue (`AreaTrigger_at_twiggy_flathead`, cpp 539+).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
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

    /// `npc_twiggy_flatheadAI::SetChallengers` (`the_barrens.cpp:234-275`):
    /// areatrigger glue (cpp 539+).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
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
                // `MovePoint(i + 1, ...)` per challenger (cpp 250-258).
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

    /// `npc_twiggy_flatheadAI::SetChallengerReady`
    /// (`the_barrens.cpp:277-291`).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn twiggy_set_challenger_ready(&mut self, guid: ObjectGuid, challenger: ObjectGuid) {
        // NOTE: fork counts `++m_uiChallengerCount` (cpp 278); the count is
        // only consumed by NEEDS arms; dropped.
        let _ = challenger;
        let player = self
            .twiggy_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
        // Fork challenger-ready (the_barrens.cpp:280-290): spawning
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

    /// `npc_twiggy_flatheadAI::UpdateAI` (`the_barrens.cpp:293-479`).
    pub(super) fn twiggy_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Spectator emote arm (cpp 296-320).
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
                // `urand(1, 3)` emote (cpp 303-317).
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
                // (cpp 333-335) has no counterpart in the current fork —
                // the affray event now runs Steps 0-4 via
                // `SetChallengers`/`ChallengerDeath_Timer`. Named
                // remainder, owner S-42B barrens lane (reconcile the
                // transcription against the current fork).
                next_step = Some(1);
            }
            1 => {
                // NOTE: same drift as step 0 — the cited
                // `ResetHomePosition`/`MoveHome`/`AttackStart`/
                // `RemoveCorpse`/`ChallengerDeath_Timer` arms (cpp 340-394)
                // have no current-fork counterpart. Named remainder,
                // owner S-42B barrens lane.
                let _ = guid;
            }
            2 | 3 => {
                // NOTE: same drift — the cited dead-challenger scan +
                // `AttackStart` chains + `RemoveCorpse` + say gates (cpp
                // 397-437) have no current-fork counterpart. Named
                // remainder, owner S-42B barrens lane.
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

    // `mission_possible_but_not_probableAI` is stateless (cpp 592-594):
    // variant `MissionPossible` carries no payload, no state accessor.

    /// `npc_mission_possible_but_not_probableAI::SpellHit`
    /// (`the_barrens.cpp:594-623`).
    pub(super) fn mission_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        // Spell-family match has no helper (cpp 601-618): matched entries
        // cast their paired spell; anything else is ignored (cpp 619-622).
        let entry = self.object_entry(guid);
        // NEEDS-MAP-HELPER: `IsFitToFamily(...)` spell-family predicate
        // (cpp 601/606/611/616).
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

    /// `npc_sarilus_foulborneAI::Reset` (`the_barrens.cpp:639-643`).
    pub(super) fn sarilus_reset(&mut self, guid: ObjectGuid) {
        let elementals = self.rng.urand(7000, 12_000);
        let frostbolt = self.rng.urand(5000, 8000);
        if let Some(s) = self.sarilus_state_mut(guid) {
            s.elementals_timer_ms = elementals;
            s.frostbolt_timer_ms = frostbolt;
        }
    }

    /// `npc_sarilus_foulborneAI::JustSummoned` (`the_barrens.cpp:645-653`).
    pub(super) fn sarilus_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        // `DoCastSpellIfCan(pSummoned, SPELL_ELEMENTALS_PASSIVE, true)` (cpp
        // 647): triggered self-aura on the elemental + victim redirect.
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

    /// `npc_sarilus_foulborneAI::UpdateAI` (`the_barrens.cpp:655-679`).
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
            // IN_MILLISECONDS)` (cpp 672): 240_000 ms.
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

    /// `npc_plucky_johnsonAI::Reset` (`thousand_needles.cpp:213-224`).
    pub(super) fn plucky_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.plucky_state_mut(guid) {
            s.reset_timer_ms = 120_000;
        }
        // Fork reset (thousand_needles.cpp:217-221): norm-faction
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

    /// `npc_plucky_johnsonAI::ReceiveEmote` (`thousand_needles.cpp:226-250`).
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn plucky_receive_emote(&mut self, guid: ObjectGuid, _player: ObjectGuid, emote: u32) {
        // Gossip flag read (cpp 240).
        let has_gossip =
            self.object_get_field(guid, offsets::UNIT_NPC_FLAGS) & PLUCKY_UNIT_NPC_FLAG_GOSSIP != 0;
        // Fork beckon/chicken arms (thousand_needles.cpp:228-249):
        // friendly faction + gossip flag ride the existing emote
        // gates; the quest-status gate stays approximate (quest
        // seam, unported).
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

    /// `npc_plucky_johnsonAI::UpdateAI` (`thousand_needles.cpp:252-266`).
    pub(super) fn plucky_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Reset arm (cpp 254-262): `normFaction` / `RemoveFlag` need faction
        // + flag helpers; the timer below is transcribed.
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
            // Fork `SetFactionTemplateId(m_uiNormFaction)` (cpp 258);
            // `m_uiNormFaction` is the spawn template faction
            // (`c.info.faction`; captured at fork `Reset`, cpp 217).
            let faction = self.creatures.get(&guid).map_or(0, |c| c.info.faction);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                faction,
            );
            // Fork reset tail (thousand_needles.cpp:259).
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

    /// `npc_grenka_bloodscreechAI::Reset` (`thousand_needles.cpp:370`).
    /// Fork ctor resets `m_bHasFled` only (cpp 370); wave/timer ctor
    /// literals live in `new`. Ctor flag/visibility/loot arms (cpp 356-357):
    /// NEEDS-MAP-HELPER.
    pub(super) fn grenka_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.grenka_state_mut(guid) {
            s.has_fled = false;
        }
    }

    /// `npc_grenka_bloodscreechAI::DoSummon` (`thousand_needles.cpp:372`).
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

    /// `npc_grenka_bloodscreechAI::JustSummoned`
    /// (`thousand_needles.cpp:374-381`): `m_PlayerGuid` is set by the Test
    /// of Endurance event script (cpp 451-455).
    pub(super) fn grenka_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        let player = self
            .grenka_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
        // `pSummoned->AI()->AttackStart(pPlayer)` gated on player alive
        // (cpp 376-380).
        if !player.is_empty() && self.unit_is_alive(player) {
            self.attack_start(summoned, player);
        }
    }

    /// `npc_grenka_bloodscreechAI::SummonedCreatureJustDied`
    /// (`thousand_needles.cpp:383`).
    #[allow(clippy::unused_self)]
    pub(super) fn grenka_summoned_creature_just_died(
        &mut self,
        _guid: ObjectGuid,
        _victim: ObjectGuid,
    ) {
        // NEEDS-MAP-HELPER: `pSummoned->loot.clear()` (cpp 383).
    }

    /// `npc_grenka_bloodscreechAI::UpdateAI` (`thousand_needles.cpp:385-428`).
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
            // Waves 0-2 only; case 2 sets no timer (fork falls through with
            // the expired timer, cpp 402-414).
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
                    // VISIBILITY_ON)` (cpp 405-406).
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
        // `ScriptedAI::UpdateAI(uiDiff)` combat arm (cpp 420).
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Flee at 15% with a victim (cpp 422-427).
        if !fled && self.creature_health_percent(guid) < 15.0 {
            if let Some(s) = self.grenka_state_mut(guid) {
                s.has_fled = true;
            }
            self.do_flee(guid, false);
        }
    }

    /// `npc_colossusAI::JustDied` (`silithus.cpp:593-623`).
    pub(super) fn colossus_just_died(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `sObjectMgr.GetSavedVariable/
        // SetSavedVariable(VAR_WE_HIVE_REWARD, ...)` + `sWorld` event timer
        // (cpp 599-620); entry match below is transcribed.
        let _ = match self.object_entry(guid) {
            Some(COLOSSUS_NPC_ZORA) => Some(COLOSSUS_TEXT_ZORA),
            Some(COLOSSUS_NPC_ASHI) => Some(COLOSSUS_TEXT_ASHI),
            Some(COLOSSUS_NPC_REGAL) => Some(COLOSSUS_TEXT_REGAL),
            _ => None,
        };
    }

    // ===== unresolved (integrator follow-ups) =====
    // NO-DISPATCHER-YET (transcribed in the same naming shape, new dispatcher
    // needed; `script_name`, C++ line refs):
    // - `lazy_peon_on_script_event` (`durotar.cpp:69`): `OnScriptEventHappened`.
    // - `magrami_spetre_just_reached_home` (`desolace.cpp:404`).
    // - `magrami_spetre_update_corpse` (`desolace.cpp:436`): `UpdateAI_corpse`.
    // - `jaina_enter_combat` (`dustwallow_marsh.cpp:297`): `EnterCombat`.
    // - `omen_on_remove_from_world` (`boss_omen.cpp:17`): `OnRemoveFromWorld`
    //   (game-event stop).
    // - `solenor_on_script_event` (`silithus.cpp:464`).
    // - `plucky_receive_emote` (`thousand_needles.cpp:226`): `ReceiveEmote`.
    // - `artorius_on_script_event` (`winterspring.cpp:257`).
    // - `yeti_move_in_line_of_sight` (`winterspring.cpp:295`): empty base
    //   override suppressing proximity aggro; transcribed as a no-op hook.
    // - `piznik_just_respawned` (`stonetalon_mountains.cpp:51`): empty fork base
    //   chain; transcribed as a NEEDS-only hook.
    // ESCORT-FRAMEWORK (npc_escortAI-derived; NOT transcribed):
    // - `npc_ruul_snowhoof` (`ashenvale.cpp:52`), `npc_torek`
    //   (`ashenvale.cpp:153`), `npc_feero_ironhand` (`ashenvale.cpp:358`).
    // - `npc_plains_vision` (`mulgore.cpp:34`).
    // - `npc_remtravel` / `npc_therylune` / `npc_volcor`
    //   (`darkshore.cpp:45/429/842`).
    // - `npc_melizza_brimvil` / `npc_dalinda_malem` / `npc_cork_gizelton`
    //   (`desolace.cpp:38/156/777`).
    // - `npc_stinky_ignatz` (`dustwallow_marsh.cpp:438`).
    // - `npc_arkonarin` / `npc_arei` (`felwood.cpp:361/463`).
    // - `npc_keeper_remulos` (`moonglade.cpp:159`).
    // - `npc_yehkinya` (`tanaris.cpp:193`).
    // - `npc_gilthares_firebough` / `npc_wizzle` (`the_barrens.cpp:66/322`).
    // - `npc_lakota_windsong` / `npc_paoka_swiftmountain`
    //   (`thousand_needles.cpp:34/113`).
    // - `npc_ame01` (`ungoro_crater.cpp:32`).
    // FOLLOWER-FRAMEWORK (FollowerAI-derived; same treatment, NOT transcribed):
    // - `npc_mist` (`teldrassil.cpp:34`).
    // - `npc_kerlonian` / `npc_threshwackonator` / `npc_rabid_thistle_bear`
    //   (`darkshore.cpp:130/521/687`).
    // - `npc_tooga` (`tanaris.cpp:34`).
    // - `npc_ringo` (`ungoro_crater.cpp:153`).
    // NEEDS-MAP-HELPER (call-site comments carry exact fork positions):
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
    // `SetStandState` (transcribed where possible via `unit_set_byte`);
    // `LoadCreatureAddon`; `SetVirtualItem`;
    // `SetLootRecipient`/loot.clear; `RemoveAllAttackers`/`DeleteThreatList`/
    // `CombatStop`; `AddCreatureState`/`ClearCreatureState`/`SetPower`/mana
    // percent; `RemoveGuardians`; `UpdateLeashExtensionTime`; threat-list size
    // read (`threat_targets_sorted(guid).len()`) and `modify_threat_percent_of`
    // ARE available and transcribed; timed `DespawnOrUnsummon`/`RemoveCorpse`/
    // `AddObjectToRemoveList`/`DisappearAndDie`/`SummonGameObject`;
    // `GetDistance(spell)` range gates; `GetRandomPoint`; `GetSpeed` reads;
    // mana/hp percent for Romankhan sanity; quest credit
    // (`GroupEventHappens`/`GetQuestStatus`/`FailQuest`/`KilledMonsterCredit`/
    // `GetPlayerForEscort`); gossip-guild npc-flag words are
    // transcribed via `object_get/set_field`; `GetCharmerOrOwner`;
    // `GetGuardianCountWithEntry`; spell-family `IsFitToFamily`;
    // `GetMap()->GetUnit` cross lookups (player lookups approximated via
    // `self.players`); player-summoned `SummonCreature`; cross-AI calls
    // (`AttackStart` on siblings, Remulos outro, `m_simoneGuid` link,
    // crystalline-tear quest glue); world/game-event state (war-effort vars,
    // `SendBroadcastTextToWorld`, `PlayDistanceSound`, game-event start/stop,
    // `AreaExplored`); raw-string say/emote arms (now
    // `monster_say_text`, numeric ids via `do_script_text`);
    // pheromone `IsFitToFamily`;
    // `EMOTE_CRAWL` (undefined in fork source); Omen firework/respawn timers;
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
    // Other kinds in the assigned files (NOT transcribed; GO/instance kinds are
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

    /// `npc_training_dummyAI::Reset` (1086-1090).
    pub(super) fn training_dummy_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.training_dummy_state_mut(guid) {
            s.combat_timer_ms = 15_000;
            s.attackers.clear();
        }
    }

    /// `npc_training_dummyAI::AttackStart` (empty) + `Aggro` (1092-1094).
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

    /// `npc_training_dummyAI::AddAttackerToList` (1096-1107): refresh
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

    /// `npc_training_dummyAI::DamageTaken` (1109-1113).
    pub(super) fn training_dummy_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        self.training_dummy_add_attacker(guid, attacker);
    }

    /// `npc_training_dummyAI::SpellHit` (1115-1119; `ToUnit` filter folded:
    /// the `caster` of a spell hit is recorded directly).
    pub(super) fn training_dummy_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        _spell_id: u32,
    ) {
        self.training_dummy_add_attacker(guid, caster);
    }

    /// `npc_training_dummyAI::UpdateAI` (1121-1154).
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
        // Fork 10 s attacker prune (cpp 1129-1147): drop attackers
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

    /// `npc_summon_debugAI::Reset` (1174-1184) + `JustDied` (1187).
    pub(super) fn summon_debug_reset(&mut self, guid: ObjectGuid) {
        let summons = self
            .summon_debug_state_mut(guid)
            .map(|s| std::mem::take(&mut s.summons))
            .unwrap_or_default();
        for summon in summons {
            // NEEDS-MAP-HELPER: fork `TemporarySummon::UnSummon()`; approximated
            // with an immediate despawn.
            self.despawn_creature_now(summon, 0);
        }
        if let Some(s) = self.summon_debug_state_mut(guid) {
            s.summon_count = 0;
        }
    }

    pub(super) fn summon_debug_just_died(&mut self, guid: ObjectGuid) {
        self.summon_debug_reset(guid);
    }

    /// `npc_summon_debugAI::UpdateAI` (1189-1198).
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
