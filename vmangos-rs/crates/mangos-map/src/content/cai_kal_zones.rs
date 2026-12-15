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
use crate::motion::MOVE_PATHFINDING;
use crate::state::TEMPFACTION_RESTORE_RESPAWN;

// ===== lane cai_kal_zones (consts + state) =====
// Kalimdor-zone creature AI bodies, one per script.
// Shapes follow `boss_herod` / `mob_scarlet_trainee` in content.rs:
// per-script state struct + `new`, `impl Map` hook methods named
// `<snake>_<hook>`, `script_combat_drive` head, `do_cast_spell_if_can`
// casts, `do_script_text(id, speaker, Option<target>, -1)`.
/// `CLASS_HUNTER` (`SharedDefines.h:84`): the hunter-class gate for the
/// solenor/artorius/seductress quest demons (`unit_class_of` reads the
/// same `UNIT_FIELD_BYTES_0` byte the oracle `GetClass` returns).
const KAL_CLASS_HUNTER: u32 = 3;
// Reused from content.rs (NOT redefined): `DONE`, `IN_PROGRESS`,
// `GO_STATE_ACTIVE`, `GO_STATE_READY`, `STAND_STATE_STAND`,
// `STAND_STATE_KNEEL`,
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
// (N) = implemented, needs new dispatcher (iv, S19e; JEF-290; see unresolved register).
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
/// `SPELL_DESTROY_KARANG_S_BANNER_1` (`ashenvale.cpp:412`): the
/// banner-burn cast, fired position-targeted at the banner GO.
const FOULWEALD_SPELL_DESTROY_BANNER_1: u32 = 20_786;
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
/// `EMOTE_THE_BEAST_RETURNS` (`azshara.cpp` `JustDied`): emitted on
/// the zone-yell path (S19a Saurfang precedent) — see `maws_just_died`.
const MAWS_EMOTE_THE_BEAST_RETURNS: i32 = 11_160;
/// Zone-yell chat-type override for world-broadcast texts (S19a
/// Saurfang precedent: world fan-out rides the zone-yell path since
/// zone ids are not computed).
const KAL_CHAT_ZONE_YELL: i32 = 6;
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
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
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
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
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
/// Enter-combat sound (`dustwallow_marsh.cpp` `EnterCombat`): emitted
/// via `play_direct_sound`.
const JAINA_SOUND_AGGRO: u32 = 5882;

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
/// `GAME_EVENT_MINIONS_OF_OMEN` (`boss_omen.h:22`): stopped when Omen
/// leaves the world via `apply_script_game_event`.
const OMEN_GAME_EVENT_MINIONS: u32 = 43;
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
/// `EMOTE_ERANIKUS_REDEEM` (`moonglade.cpp:1160`): emitted on the
/// zone-yell path (S19a Saurfang precedent).
const ERANIKUS_EMOTE_ERANIKUS_REDEEM: i32 = 11_313;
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
/// `VAR_WE_HIVE_REWARD` (`ObjectMgr.h:541`) + `WAR_EFFORT_*` reward
/// bits (`HardcodedEvents.h:284-286`): the slain-colossus mask,
/// folded into the saved variable on `colossus_just_died` (S19c).
const COLOSSUS_VAR_WE_HIVE_REWARD: u32 = 30_055;
const COLOSSUS_WAR_EFFORT_ASHI_REWARD: u32 = 0x01;
const COLOSSUS_WAR_EFFORT_ZORA_REWARD: u32 = 0x02;
const COLOSSUS_WAR_EFFORT_REGAL_REWARD: u32 = 0x04;
// dropped (see unresolved).

// ---- `npc_Geologist_Larksbane` (enum, cpp ~636-642) ----
// GO_GLYPHED_CRYSTAL (180514) + crystal poses: summoned via
// `summon_gameobject` in `larksbane_quest_completed` (S19c: the
// "no helper" note was stale).
// Baristolth entry (15180): kept — the action-25/26 says resolve it
// via `nearest_creature_with_entry`.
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
/// `ITEM_SCEPTER_OF_THE_SHIFTING_SANDS` (`silithus.cpp:1129`): shown
/// via the virtual-item display slot (`SetVirtualItem` rides
/// `object_set_field`, renataki-slot precedent).
const ANACHRONOS_ITEM_SCEPTER: u32 = 20_738;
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
/// `SCENE_BLOCK_TIME` (`silithus.cpp` `AbortScene`): the aborted
/// scene blocks restarts for 900 s via `despawn_creature_after`.
const ANACHRONOS_SCENE_BLOCK_MS: u32 = 900_000;
/// Same block expressed in seconds for the respawn-time half.
const ANACHRONOS_SCENE_BLOCK_SECS: u32 = 900;

// ---- Hunter-Killer / Krug event ----
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
const HUNTERKILLER_NPC_HUNTERKILLER: u32 = 15_620;
const HUNTERKILLER_NPC_KRUG: u32 = 15_612;
// NPC_MEROK_LONGSTRIDE (15613), NPC_SHADOW_PRIESTESS_SHAI (15615): raw ids
// read in `InitOtherNPCsGuids`; kept.
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
const HUNTERKILLER_NPC_MEROK: u32 = 15_613;
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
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
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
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
pub(crate) const KRUG_EVENT_NOT_STARTED: u8 = 0;
#[allow(dead_code)] // STARTED only gates the hello else-arm
pub(crate) const KRUG_EVENT_STARTED: u8 = 1;
pub(crate) const KRUG_EVENT_COMPLETE: u8 = 2;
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
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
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
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
const PLUCKY_SPELL_HUMAN: u32 = 9192;
const PLUCKY_SPELL_CHICKEN: u32 = 9220;
/// `TEXTEMOTE_BECKON`.
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
const PLUCKY_TEXTEMOTE_BECKON: u32 = 7;
/// `TEXTEMOTE_CHICKEN`.
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
const PLUCKY_TEXTEMOTE_CHICKEN: u32 = 22;
/// `EMOTE_ONESHOT_WAVE`.
#[allow(dead_code)] // (iv, S19e; JEF-290) kept for undispatched bodies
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
    // F6 (JEF-290 S19e appendix): `pub(super)` for the corpse-update
    // loopback test (timer re-arm read).
    pub(super) corpse_timer_ms: u32,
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
    /// `pub(crate)` for the S19e step-0 spawn-arm loopback test.
    pub(crate) event_in_progress: bool,
    /// `pub(crate)` for the S19e step-0 spawn-arm loopback test.
    pub(crate) step: u32,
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
        // Implemented (S19c, `ashenvale.cpp:573-577`): the banner
        // position rides `CastTarget::Dest`; the cast is best-effort
        // (unknown-spell rows no-op) and the say + timer below run
        // unconditionally, as in the oracle.
        if let Some(pos) = self.object_position(banner) {
            let _ = self.do_cast_spell_if_can(
                guid,
                FOULWEALD_SPELL_DESTROY_BANNER_1,
                CastTarget::Dest(pos),
            );
        }
        self.do_script_text(FOULWEALD_SAY_ATTACK_BANNER, guid, None, -1);
        if let Some(s) = self.enraged_foulweald_state_mut(guid) {
            s.timer_ms = 10_000;
        }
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
                // Implemented (S19c, `azshara.cpp:91-94`): the
                // faction read + `SetFactionTemporary(MONSTER,
                // RESTORE_RESPAWN)` ride the S6 temporary-faction
                // seam (the respawn restore is staged with it).
                if self.unit_faction_template_id(guid) != MAWS_FACTION_MONSTER {
                    self.set_faction_temporary(
                        guid,
                        MAWS_FACTION_MONSTER,
                        TEMPFACTION_RESTORE_RESPAWN,
                    );
                }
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
    /// NO-DISPATCHER-YET (iv, S19e; JEF-290: no remove-from-world hook; unresolved register).
    #[allow(dead_code)] // NO-DISPATCHER-YET (iv, S19e; JEF-290)
    fn maws_on_remove_from_world(&mut self, guid: ObjectGuid) {
        self.maws_despawn_bay_of_storms(guid);
    }

    /// `maws_despawn_bay_of_storms`.
    fn maws_despawn_bay_of_storms(&mut self, guid: ObjectGuid) {
        // Implemented (S19c, `azshara.cpp:77-81`): the nearest-GO
        // lookup + removal ride `despawn_gameobject_now`. Recorded
        // nuance: the oracle `DeleteLater` defers removal to the end
        // of the map tick (iterator safety); the supported behavior
        // removes immediately — no map iteration is live at either
        // call site (`OnRemoveFromWorld`, `JustDied`).
        if let Some(go) = self.nearest_gameobject_with_entry(
            guid,
            MAWS_GO_BAY_OF_STORMS,
            self.config.visibility_distance,
        ) {
            self.despawn_gameobject_now(go);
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
        // Recorded deviation (S19c, `azshara.cpp` `JustDied`): the
        // world fan-out rides the zone-yell path (S19a Saurfang
        // precedent) since zone ids are not computed; the text row
        // resolves from the live broadcast table.
        self.do_script_text(MAWS_EMOTE_THE_BEAST_RETURNS, guid, None, KAL_CHAT_ZONE_YELL);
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
    /// NO-DISPATCHER-YET (iv, S19e; JEF-290: `OnScriptEventHappened`; unresolved register).
    #[allow(dead_code)] // NO-DISPATCHER-YET (iv, S19e; JEF-290)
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

    /// `piznik_start_event`: quest-accept glue (iv, S19e; JEF-290: no quest-accept dispatcher).
    #[allow(dead_code)] // NO-DISPATCHER-YET (iv, S19e; JEF-290)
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
        // Proven equivalent (S19c, `stonetalon_mountains.cpp:100-115`):
        // the summon orientations are oracle-fixed literals (0.5 /
        // 6.5) with no orientation helper involved.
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
            // Recorded deviation (S19c, `darkshore.cpp:1039-1042`): the
            // oracle re-casts while the sunder stack is below 5; the
            // supported behavior gates on aura presence (`bot_has_aura`
            // is bool-only — no stack-count reader exists), so a live
            // sunder suppresses the re-cast until it lapses.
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

    /// F6 (JEF-290 S19e appendix): `pub(super)` for the corpse-update
    /// loopback test (timer re-arm read).
    pub(super) fn magrami_spectre_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut MagramiSpectreAi> {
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

    /// `magrami_spetre_set_magnet`: GO glue (`DefineMagramiMagnet`),
    /// wired by the ghost-magnet spawn path (S19e).
    pub(crate) fn magrami_spetre_set_magnet(&mut self, guid: ObjectGuid, magnet: ObjectGuid) {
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

    /// `magrami_spetre_update_corpse` (`desolace.cpp:436` `UpdateAI_corpse`).
    /// F6 sweep (JEF-290 S19e appendix): wired via
    /// `creature_script_corpse_update`; the magnet hook stays narrowed
    /// (owner-GO glue, S12), so only the delay re-arms.
    pub(super) fn magrami_spetre_update_corpse(&mut self, guid: ObjectGuid, diff_ms: u32) {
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
    pub(crate) fn tervosh_reset_despawn_delay(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tervosh_state_mut(guid) {
            s.despawn_delay_timer_ms = TERVOSH_SPAWN_DURATION_MS;
        }
    }

    /// `tervosh_mark_event_started`: areatrigger
    /// glue (`AreaTrigger_at_sentry_point`, S19e): `m_eventStarted`
    /// set when Tervosh is first summoned.
    pub(crate) fn tervosh_mark_event_started(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tervosh_state_mut(guid) {
            s.event_started = true;
        }
    }

    /// `tervosh_begin_arrival`: areatrigger glue
    /// (`AreaTrigger_at_sentry_point` teleport-back path, S19e):
    /// re-summoned Tervosh starts at `MDQP_PREPARE_TO_ARRIVE`
    /// with the 3000 ms arrive delay and the event started.
    pub(crate) fn tervosh_begin_arrival(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tervosh_state_mut(guid) {
            s.event_started = true;
            s.event_phase = TERVOSH_PHASE_PREPARE_TO_ARRIVE;
            s.next_phase_delay_timer_ms = 3000;
        }
    }

    /// `tervosh_current_phase`: areatrigger
    /// glue (`AreaTrigger_at_sentry_point`, S19e).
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
    pub(super) fn jaina_enter_combat(&mut self, guid: ObjectGuid, _enemy: ObjectGuid) {
        // Implemented (S19c, `dustwallow_marsh.cpp` `EnterCombat`):
        // the distance sound rides `play_direct_sound` (SFK/Sylvanas
        // aggro-sound precedent); positional attenuation is not
        // modeled.
        self.play_direct_sound(guid, JAINA_SOUND_AGGRO, None);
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
                // Implemented (S19c, `dustwallow_marsh.cpp:319-325`):
                // the post-teleport distance gate + threat shed ride
                // `unit_position` (2D) and `modify_threat_percent_of`.
                // `_removeAttacker` is subsumed: -101% zeroes the old
                // victim's threat so the next hostile-target pick
                // drops it without a separate attacker-list write.
                // (Oracle coords -4018.1, -4525.24; the call-site note
                // mis-copied the y as -4524.24.)
                let far = self.unit_position(guid).is_some_and(|p| {
                    let dx = p.x + 4018.1;
                    let dy = p.y + 4525.24;
                    dx * dx + dy * dy > 40.0 * 40.0
                });
                if far {
                    self.modify_threat_percent_of(guid, victim, -101);
                }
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
        // Recorded deviation (S19c, `boss_omen.cpp` `UpdateAI`): the
        // `UpdateSpellsList` refresh guards an empty DB spell list
        // and no creature-spell-list helper exists (NAXX
        // `UpdateSpellsList` precedent); the supported behavior is
        // the melee-only drive above with no spell-list refresh.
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
        // Recorded deviation (S19c, `boss_omen.cpp` `JustDied`): the
        // 15-minute respawn-timer + alive-flag write is lane state
        // with no writer on this seam; the supported behavior keeps
        // the implemented delayed flow below (corpse shows 300 s,
        // then the kill-staged respawn delay fires).
        // `DespawnOrUnsummon(5 * MINUTE)`: 300_000 below.
        let delay = self.creature_respawn_delay(guid);
        self.respawns_due.remove(&guid);
        self.despawn_creature_after(guid, 300_000, delay);
    }

    /// `omen_on_remove_from_world`.
    /// Recorded deviation (S19f: no remove-from-world hook in the
    /// dispatcher — JEF-290 seam; pinned here by direct loopback call).
    #[allow(clippy::unused_self)]
    #[allow(dead_code)] // NO-DISPATCHER-YET in lib builds; pinned by the S19c loopback test.
    pub(crate) fn omen_on_remove_from_world(&mut self, _guid: ObjectGuid) {
        // Implemented (S19c, `boss_omen.cpp:19-20`): the
        // active-event read + stop ride `game_event_active` /
        // `apply_script_game_event` (unknown event rows are a
        // silent no-op, as in the oracle).
        if self.game_event_active(OMEN_GAME_EVENT_MINIONS) {
            self.apply_script_game_event(OMEN_GAME_EVENT_MINIONS, false);
        }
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
                // Recorded deviation (S19c, `moonglade.cpp:1160`):
                // the world fan-out rides the zone-yell path (S19a
                // Saurfang precedent); the text row resolves from
                // the live broadcast table.
                self.do_script_text(
                    ERANIKUS_EMOTE_ERANIKUS_REDEEM,
                    guid,
                    None,
                    KAL_CHAT_ZONE_YELL,
                );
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
                    // S7b: the oracle's `DoHandleOutro(m_creature)`
                    // (`moonglade.cpp:1200-1201`).
                    self.remulos_handle_outro(remulos, guid);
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

    /// `solenor_begin_event` (called from `solenor_on_script_event`; S19e).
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
    /// NO-DISPATCHER-YET (iv, S19e; JEF-290: no script-event dispatcher; unresolved register).
    #[allow(dead_code)] // NO-DISPATCHER-YET (iv, S19e; JEF-290)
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
        // Implemented (S19c, `silithus.cpp:305-311`): player + hunter
        // class (`unit_class_of`, `KAL_CLASS_HUNTER` = 3) + guid
        // match; the quest-status arm stays commented out as in the
        // oracle.
        if !who.is_player() || self.unit_class_of(who) != KAL_CLASS_HUNTER {
            self.solenor_demon_despawn(guid, true);
            return;
        }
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
        // Implemented (S19c, `silithus.cpp:483-494`): the owner
        // resolution rides the `summons` summoner link (staged by
        // every `summon_creature`, including the real 23589 cast
        // path via the spell summon effect) + `add_threat`.
        // Recorded deviation: the `SetInCombatWith(done_by)` half
        // has no in-combat-without-attack seam — the owner gains
        // threat but no combat state.
        if let Some(owner) = self.summons.get(&guid).map(|st| st.summoner) {
            self.add_threat(owner, attacker, 1.0);
        }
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
    pub(crate) fn larksbane_quest_completed(&mut self, guid: ObjectGuid) {
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags & !(LARKSBANE_UNIT_NPC_FLAG_QUESTGIVER | LARKSBANE_UNIT_NPC_FLAG_GOSSIP),
        );
        // `SummonGameObject(GO_GLYPHED_CRYSTAL, ...)` x3 ;
        // crystal `Delete` in action 27 rides
        // `despawn_gameobject_now`; the action-2 `Use` visual stays
        // a recorded deviation (no creature-user GO-Use seam).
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
                // Recorded deviation (S19c, `silithus.cpp:689-693`):
                // `pCrystal->Use(m_creature)` has no creature-user
                // GO-Use seam (`gameobject_use` is player-typed quest/
                // loot dispatch); the supported behavior keeps the
                // scene timing (5000 ms) with no Use visual.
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
                // Implemented (S19c, `silithus.cpp:866-871`): the
                // crystal `Delete` rides `despawn_gameobject_now`
                // over the tracked `crystal_guids` (slots cleared so
                // a repeated action 27 is a no-op).
                let crystals = self
                    .larksbane_state_mut(guid)
                    .map_or([ObjectGuid::EMPTY; 3], |s| {
                        std::mem::replace(&mut s.crystal_guids, [ObjectGuid::EMPTY; 3])
                    });
                for crystal in crystals {
                    if !crystal.is_empty() {
                        self.despawn_gameobject_now(crystal);
                    }
                }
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
        // Rust creature-state counterpart (recorded deviation: mana
        // regen keeps ticking through the reset, unobservable in the
        // power-zeroed window the oracle guards).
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
        // Recorded deviation (S19c, `silithus.cpp:959`): the aggro
        // `AddCreatureState(CSTATE_REGEN_MANA)` has no Rust
        // creature-state counterpart (reset-arm deviation above);
        // the aggro arm is intentionally empty.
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
    pub(crate) fn anachronos_begin_scene(&mut self, player: ObjectGuid, guid: ObjectGuid) {
        if let Some(s) = self.anachronos_state_mut(guid) {
            s.player_guid = player;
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
        // Implemented (S19c, `silithus.cpp` `AbortScene`): the
        // invisibility + 900 s `ForcedDespawn(SCENE_BLOCK_TIME)`
        // ride `set_visibility(Off)` + `despawn_creature_after`
        // (despawn at 900 s, respawn staged 900 s out, blocking
        // scene restarts meanwhile).
        self.set_visibility(guid, UnitVisibility::Off);
        self.despawn_creature_after(guid, ANACHRONOS_SCENE_BLOCK_MS, ANACHRONOS_SCENE_BLOCK_SECS);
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

    /// `anachronos_animate_gate` (called from the gate arms above; S19e).
    #[allow(clippy::match_same_arms)]
    #[allow(clippy::self_only_used_in_recursion)]
    fn anachronos_animate_gate(&mut self, guid: ObjectGuid, go: Option<ObjectGuid>, phase: u32) {
        let Some(go) = go else {
            return;
        };
        // GO-state writes ride `object_set_field(GAMEOBJECT_STATE)`
        // (S12 `go_ai` precedent); GO visibility has no writer, so
        // every `SetVisible` half below is a recorded deviation that
        // keeps the state transition.
        match phase {
            ANACHRONOS_AQ_OPEN_IF_CLOSED => {
                // Implemented (S19c, `silithus.cpp` `AnimateAQGate`):
                // READY-gated flip to ACTIVE + `aq_open = false`
                // (`SetVisible(false)` dropped — no GO visibility
                // writer).
                if self.go_state(go) == GO_STATE_READY {
                    let _ = self.object_set_field(
                        go,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                    if let Some(s) = self.anachronos_state_mut(guid) {
                        s.aq_open = false;
                    }
                }
            }
            ANACHRONOS_AQ_PREPARE_CLOSE => {
                // Recorded deviation (S19c, `silithus.cpp`
                // `AnimateAQGate`): `AQ_PREPARE_CLOSE` is only
                // `SetVisible(true)` — a visibility-only arm with no
                // writer, so the supported behavior is a no-op.
                let _ = (guid, go);
            }
            ANACHRONOS_AQ_CLOSE => {
                // Implemented (S19c, `silithus.cpp` `AnimateAQGate`):
                // one READY write covers `ResetDoorOrButton` +
                // `SetGoState(GO_STATE_READY)` for these gate doors.
                let _ =
                    self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
                let _ = guid;
            }
            ANACHRONOS_AQ_CLOSE_QUIETLY => {
                // Implemented CLOSE half (S19c, `silithus.cpp`
                // `AnimateAQGate`): the visibility flicker around it
                // is dropped (no GO visibility writer).
                self.anachronos_animate_gate(guid, Some(go), ANACHRONOS_AQ_CLOSE);
            }
            ANACHRONOS_AQ_RESET => {
                // Implemented (S19c, `silithus.cpp` `AnimateAQGate`
                // `AQ_RESET`): the aq-open-gated restore to ACTIVE;
                // the flicker pair is dropped (no GO visibility
                // writer).
                let open = self.anachronos_state_mut(guid).is_some_and(|s| s.aq_open);
                if open {
                    let _ = self.object_set_field(
                        go,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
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
                // Implemented (S19c, `silithus.cpp:1403`):
                // `DisappearAndDie` rides the name-matched
                // helper (vanish without loot/XP, respawn on the
                // staged delay).
                self.disappear_and_die(g);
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
        // Implemented (S19c, `silithus.cpp` `DoTimeStopArmy`): the
        // per-warrior freeze runs in oracle order — the
        // RemoveAllAttackers-direction wipe (every other
        // creature's threat on the warrior zeroed), `attack_stop`,
        // the SPAWNING + NOT_SELECTABLE flag writes, `motion_clear`
        // (StopMoving + Clear(true)), then the triggered 25171
        // cast. Recorded deviation: the `EnterEvadeMode` base work
        // (guardian/leash state) has no per-warrior AI state here,
        // so the supported behavior keeps the freeze + flags
        // without the evade dispatch.
        let others: Vec<ObjectGuid> = self.creatures.keys().copied().collect();
        for g in guids {
            for o in &others {
                if *o != g {
                    self.modify_threat_percent_of(*o, g, -100);
                }
            }
            self.attack_stop(g);
            let flags = self.object_get_field(g, offsets::UNIT_FIELD_FLAGS);
            let _ = self.object_set_field(
                g,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                flags | ANACHRONOS_UNIT_FLAG_SPAWNING | ANACHRONOS_UNIT_FLAG_NOT_SELECTABLE,
            );
            self.motion_clear(g);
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
            // Implemented (S19c; construct home `silithus.cpp:1500`
            // `DoTimeStopArmy`): the kaldorei receiver first sheds
            // its old attackers (RemoveAllAttackers direction — every
            // other warrior's threat on it zeroed), then the army
            // refocuses onto it via the redistribution below.
            let army = self
                .anachronos_state_mut(guid)
                .map(|s| s.qiraji_warrior_guids.clone())
                .unwrap_or_default();
            for g2 in &army {
                if *g2 != g {
                    self.modify_threat_percent_of(*g2, g, -100);
                }
            }
            for g2 in army {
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
                // Proven equivalent (S19c, `silithus.cpp`
                // `DoCastTriggerSpellOnEnemies`): the molten-rain
                // visual trigger below is the same call (the damage
                // gate follows in the next stage, as in the oracle).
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
                // Implemented (S19c, `silithus.cpp` case 42): fandral
                // `SetVirtualItem(BASE_ATTACK, ITEM_SCEPTER)` rides
                // the virtual-item display slot write; the info
                // words have no proto reader, so the supported
                // behavior shows the item model without them.
                if self.creatures.contains_key(&fandral) {
                    let _ = self.object_set_field(
                        fandral,
                        u32::from(offsets::UNIT_VIRTUAL_ITEM_SLOT_DISPLAY),
                        ANACHRONOS_ITEM_SCEPTER,
                    );
                    self.do_script_text(ANACHRONOS_SAY_FANDRAL_EPILOGUE_4, fandral, None, -1);
                }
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
                // Recorded deviation (S19c; oracle case 43): the
                // trigger `CastSpell` x2 half has no counterpart in
                // the cited range (the scene trigger only provides
                // positions — `silithus.cpp:1659-1774`); the
                // `MovePoint(POINT_ID_SCEPTER)` half rides stage 40
                // (oracle case 45), so this stage keeps the
                // oracle say only.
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
                    // Recorded deviation (S19c, `silithus.cpp:1483`):
                    // the `SUMMON` gameobject half (`GO_MERITHRA_WAKE`
                    // per-warrior fog) is not converted by this lane
                    // — no summon arm exists to track — so this stage
                    // has nothing to despawn; the supported behavior
                    // keeps the say + hover with no GO sweep.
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
                // Recorded deviation (S19c, `silithus.cpp` case 50):
                // the player quest credit (`GroupEventHappens` +
                // `HasItemCount` gate + per race/class
                // `CompleteQuest` + `AreaExplored`) has no
                // quest-credit helper on `Map`; the supported
                // behavior keeps the liftoff emote with no credit
                // write. Fixed (S19c): the oracle re-arms 1000 ms
                // here so stage 54 runs (a 0 would stall the
                // machine with the ending unplayed).
                let _ = player;
                *next = 1000;
            }
            _ => {
                // Implemented (S19c, `silithus.cpp` case 54): the
                // normal ending is a fly-off, not an abort —
                // `SetFly(true)` + the eternal-board move ride
                // `unit_set_fly` + `creature_move_point`, and
                // `ForcedDespawn(5000)` rides
                // `despawn_creature_after` with the existing
                // respawn delay (unlike the abort block).
                let m = ANACHRONOS_MOVEMENT[9];
                self.unit_set_fly(guid, true);
                self.creature_move_point(
                    guid,
                    0,
                    Position::new(m.0, m.1, m.2, 0.0),
                    opts,
                    0.0,
                    0.0,
                );
                let delay = self.creature_respawn_delay(guid);
                self.despawn_creature_after(guid, 5_000, delay);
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
    pub(crate) fn krug_start_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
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
    pub(crate) fn krug_event_status(&self, guid: ObjectGuid) -> u8 {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::KrugSkullSplit(s)) => Some(s.event_status),
                _ => None,
            })
            .unwrap_or(KRUG_EVENT_NOT_STARTED)
    }

    /// `krug_init_other_npc_guids` (called from `krug_start_event`; S19e).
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
            // Implemented (S19c, `silithus.cpp:2471-2472`): both arms
            // despawn — `ForcedDespawn` + `AddObjectToRemoveList`
            // ride one immediate `despawn_creature_now`, live or
            // dead alike.
            self.despawn_creature_now(hk, 0);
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

    /// `krug_complete_event` (`silithus.cpp:2515-2525`, S16):
    /// event completion rides the gossip/quest system
    /// (`QUEST_FIELD_DUTY` turn-in at `EVENT_COMPLETE` via
    /// gossip; `GroupEventHappens` needs the quest-event
    /// runtime — narrowed with the exact seam at the call
    /// site note in `krug_summoned_creature_just_died`).
    fn krug_complete_event(&mut self, guid: ObjectGuid) {
        // The oracle does not move Merok/Shai back here
        // (that is `ResetEvent`'s job via
        // `ResetOtherNPCsPosition`); it sets the 30-minute
        // reset timer and the questgiver flag (flag write is
        // gossip-lane state, unmodeled — recorded).
        if let Some(s) = self.krug_state_mut(guid) {
            s.event_status = KRUG_EVENT_COMPLETE;
            s.event_reset_timer_ms = 1_800_000;
        }
        // `SetRespawnDelay(460)`.
        self.set_creature_respawn_delay(guid, 460);
    }

    /// `krug_summoned_creature_just_died`
    /// (`silithus.cpp:2546-2551`, S16).
    pub(super) fn krug_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        // The oracle has no kill-credit arm here: hunter-killer
        // death completes the event (`CompleteEvent`), and the
        // quest advance rides the gossip/quest system
        // (`QUEST_FIELD_DUTY` turn-in at `EVENT_COMPLETE`).
        // NOTE: rearms `m_uiInitTimer = 60000` here;
        // the timer has no other reader; dropped (see unresolved).
        let hunter_killed = self
            .krug_state_mut(guid)
            .is_some_and(|s| victim == s.hunter_killer_guid);
        if hunter_killed {
            self.krug_complete_event(guid);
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
                    // Proven equivalent (S19c, `silithus.cpp:2380-2383`):
                    // `SPELL_THUNDERCLAP` is a caster-centered AoE, so
                    // the hunter-killer casting it on itself radiates
                    // from the HK exactly as the oracle HK-victim
                    // cast does; the `do_cast_spell_if_can` below is
                    // the same gate.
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
            // Implemented (S19c, `ungoro_crater.cpp:435-442`): the
            // live-simone cross-AI `AttackStart` rides
            // `attack_start`.
            self.attack_start(simone, who);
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
            // Implemented (S19c, `ungoro_crater.cpp:535,548`): the
            // `asActiveObject = true` half rides the per-creature
            // `is_active_object` flag (inconspicuous-transform
            // precedent in this lane).
            if let Some(created) = self.summon_creature(
                SIMONE_NPC_DEVOURER,
                Position::new(pos.x, pos.y, pos.z, 0.0),
                guid,
                RFD_TEMPSUMMON_DEAD_DESPAWN,
                0,
            ) {
                if let Some(c) = self.creatures.get_mut(&created) {
                    c.is_active_object = true;
                }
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
        // Implemented (S19c, `ungoro_crater.cpp:562-577`): the
        // hunter-only gate (`unit_class_of`, quest-status arm
        // commented out as in the oracle). Non-hunters despawn the
        // demon; this is what keeps the victim-cast kiss below
        // hunter-only, as in the oracle.
        let hunter = self
            .seductress_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.hunter_guid);
        if who.is_player()
            && self.unit_class_of(who) == KAL_CLASS_HUNTER
            && (hunter.is_empty() || hunter == who)
        {
            if let Some(s) = self.seductress_state_mut(guid) {
                s.hunter_guid = who;
            }
        } else {
            self.seductress_demon_despawn(guid, true);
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
            // Implemented (S19c, `ungoro_crater.cpp:719-722`): the
            // kiss lands on the current victim with no hunter
            // search — the oracle casts `GetVictim()` and enforces
            // hunter-only at aggro time (`seductress_aggro`
            // hunter-gates below), so no `m_hunterGuid` re-target
            // state is needed. Timer 45000 is the oracle value.
            if self.do_cast_spell_if_can(
                guid,
                SIMONE_SPELL_TEMPTRESS_KISS,
                CastTarget::Unit(victim),
            ) {
                if let Some(s) = self.seductress_state_mut(guid) {
                    s.temptress_kiss_timer_ms = 45_000;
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
            // Implemented (S19c, `ungoro_crater.cpp:726-729`): the
            // bolt lands on the current victim with no range gate —
            // the oracle has none at this site. Timer urand(8000,
            // 12000) is the oracle value.
            if self.do_cast_spell_if_can(
                guid,
                SIMONE_SPELL_CHAIN_LIGHTNING,
                CastTarget::Unit(victim),
            ) {
                let next = self.rng.urand(8000, 12_000);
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
        // Proven equivalent (S19c, `ungoro_crater.cpp:787`): the
        // `m_pPrecious` link needs no stored guid —
        // `inconspicuous_transform` re-resolves it per use via
        // `nearest_creature_with_entry`.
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
    pub(crate) fn inconspicuous_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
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

    /// `artorius_begin_event` (called from `artorius_on_script_event`; S19e).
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
    /// NO-DISPATCHER-YET (iv, S19e; JEF-290: no script-event dispatcher; unresolved register).
    #[allow(dead_code)] // NO-DISPATCHER-YET (iv, S19e; JEF-290)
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
        // Implemented (S19c, `winterspring.cpp` `Aggro`): player +
        // hunter class (`unit_class_of`) + guid match, mirroring the
        // solenor arm; the quest-status arm stays commented out as in
        // the oracle.
        let hunter = self
            .artorius_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.hunter_guid);
        if who.is_player()
            && self.unit_class_of(who) == KAL_CLASS_HUNTER
            && (hunter.is_empty() || hunter == who)
        {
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

    /// `pub(crate)` for the S19e step-0 spawn-arm loopback test.
    pub(crate) fn twiggy_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TwiggyFlatheadAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TwiggyFlathead(s)) => Some(s),
            _ => None,
        })
    }

    /// Challenger guids recorded by `twiggy_set_challengers`
    /// (`pub(crate)` for the S19e step-0 spawn-arm loopback test).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn twiggy_challengers(&self, guid: ObjectGuid) -> [ObjectGuid; 6] {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::TwiggyFlathead(s)) => Some(s.challengers),
                _ => None,
            })
            .unwrap_or([ObjectGuid::EMPTY; 6])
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

    /// `twiggy_can_start_event`: areatrigger glue (`AreaTrigger_at_twiggy_flathead`+, wired S19e).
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

    /// `twiggy_set_challengers`: step-0 spawn arm, wired from
    /// `twiggy_update` (S19e; `the_barrens.cpp:308`).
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

    /// `twiggy_set_challenger_ready` (iv, S19e; JEF-290: the SAY-gated
    /// challenger-release arm + `ChallengerDeath_Timer` scan need the
    /// barrens-lane reconcile; no seam here consumes it).
    #[allow(dead_code)] // NO-DISPATCHER-YET (iv, S19e; JEF-290)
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
                // S19f (adopts S19e wiring; `the_barrens.cpp:308`):
                // `SetChallengers()` spawns the six challengers and records
                // their guids (pinned by
                // `twiggy_step_zero_spawns_six_challengers`). Remainder,
                // owner barrens lane (JEF-290): the `ChallengerDeath_Timer`
                // arming stays dropped (timer fields unresolved); per-summon
                // `FACTION_FRIENDLY` + `UNIT_FLAG_SPAWNING` + roar emote +
                // 600 s despawn (called with delay 0 = no timer) are not
                // applied; the `MovePoint` after each summon has no oracle
                // counterpart.
                self.twiggy_set_challengers(guid);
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
        // Recorded deviation (S19c, `the_barrens.cpp:594-618`): the
        // oracle matches rogue-family flags (garrote/ambush/rupture/
        // eviscerate, any rank) and no family predicate exists; the
        // supported behavior keeps the closed four-spell encounter
        // chain below (decimate→vein→lung→slush→decimate) and ignores
        // everything else.
        let entry = self.object_entry(guid);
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

    /// `plucky_receive_emote` (`ReceiveEmote`; iv, S19e).
    /// F6 sweep (JEF-290 S19e appendix): routed via
    /// `creature_script_receive_emote` (same seam as the Stratholme
    /// arms); the quest-status gate stays approximate (quest seam, not
    /// modeled).
    pub(super) fn plucky_receive_emote(
        &mut self,
        guid: ObjectGuid,
        _player: ObjectGuid,
        emote: u32,
    ) {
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
    /// literals live in `new`. The loot arm rides
    /// `grenka_summoned_creature_just_died` (S19c).
    /// Recorded deviation (S19c, `thousand_needles.cpp:356-360`):
    /// the ctor flag cloak (`SPAWNING` + `PACIFIED` + `IMMUNE_TO_NPC`)
    /// and `VISIBILITY_OFF` fire at GO-summon time, which lives in
    /// the out-of-slice GO glue — not in any hook of this lane;
    /// the supported behavior spawns Grenka visible, with the
    /// wave-2 reveal (`grenka_update` case 2) still lifting the
    /// flags on schedule.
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
        victim: ObjectGuid,
    ) {
        // Implemented (S19c, `thousand_needles.cpp:417`): the
        // summoned harpy drops no loot — `clear_loot_for_creature`
        // removes its loot rows, the `loot.clear()` equivalent.
        self.clear_loot_for_creature(victim);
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
        // Implemented (S19c, `silithus.cpp:594-619`): the entry bit
        // folds into the hive-reward saved variable (S14
        // `get/set_saved_variable`; a zero mask stores nothing, as
        // in the oracle). Recorded deviation: the oracle skips the
        // DB save ("don't save to DB") and nudges the world-update
        // timer instead — this lane always persists immediately (no
        // world timer exists actor-side), so a crash resumes the
        // event where the oracle would restart it.
        let bit = match self.object_entry(guid) {
            Some(COLOSSUS_NPC_ZORA) => Some(COLOSSUS_WAR_EFFORT_ZORA_REWARD),
            Some(COLOSSUS_NPC_ASHI) => Some(COLOSSUS_WAR_EFFORT_ASHI_REWARD),
            Some(COLOSSUS_NPC_REGAL) => Some(COLOSSUS_WAR_EFFORT_REGAL_REWARD),
            _ => None,
        };
        if let Some(bit) = bit {
            let mask = self.get_saved_variable(COLOSSUS_VAR_WE_HIVE_REWARD, 0) | bit;
            if mask != 0 {
                self.set_saved_variable(COLOSSUS_VAR_WE_HIVE_REWARD, mask);
            }
        }
    }

    // ===== unresolved (integrator follow-ups; iv, S19e; JEF-290) =====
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
    // S19c disposition index (all 45 lane markers converted; call-site
    // comments carry the exact oracle positions and per-item verdicts):
    // faction: `set_faction_temporary` implemented (maws); `RestoreFaction`
    // remaining sites narrowed at their call sites (in-escort restores);
    // visibility (`set_visibility`, incl. per-summon `is_active_object`);
    // `GetOrientation`; `GetContactPoint`;
    // `SetHomePosition`/`SetRespawnDelay+Time`/`SaveRespawnTime` implemented
    // (incl. DRSS scaling, DAY=86_400, `despawn_creature_after` for
    // SCENE_BLOCK_TIME=900_000);
    // entry morphs (now `creature_update_entry`);
    // `SetDefaultMovementType`/`MoveIdle`/`MoveHome`/`MoveFollow` (incl.
    // `PET_FOLLOW_DIST`=2.0, `PET_FOLLOW_ANGLE`=pi/2) / walk mode
    // (now `set_walk`);
    // `SetFacingToObject`; emote states/commands (now
    // `unit_set_emote_state`/`handle_emote_command`);
    // fly mode (now `unit_set_fly`);
    // `SetStandState` (implemented where possible via `unit_set_byte`);
    // `LoadCreatureAddon`; `SetVirtualItem` display-slot implemented
    // (info words have no proto reader — recorded deviation);
    // `SetLootRecipient` unmodeled; loot.clear implemented
    // (`clear_loot_for_creature`); `RemoveAllAttackers` wipe-direction
    // implemented in the anachronos arms; `DeleteThreatList`/
    // `CombatStop` base work rides `enter_evade_mode` where routed;
    // `AddCreatureState`/`ClearCreatureState` recorded deviations;
    // `SetPower`/mana percent implemented; `RemoveGuardians`;
    // `UpdateLeashExtensionTime`; threat-list size
    // read (`threat_targets_sorted(guid).len`) and `modify_threat_percent_of`
    // ARE available and implemented; timed `DespawnOrUnsummon`/
    // `AddObjectToRemoveList`/`DisappearAndDie` implemented
    // (`despawn_creature_after`/`despawn_creature_now`/
    // `disappear_and_die`); `SummonGameObject` implemented (larksbane
    // crystals);
    // `GetDistance(spell)` range gates implemented where the oracle has
    // them (jaina teleport), dropped where it does not (simone bolt);
    // `GetRandomPoint`; `GetSpeed` reads;
    // mana/hp percent for Romankhan sanity; quest credit recorded
    // deviations (`GroupEventHappens`/`GetQuestStatus`/`FailQuest`/
    // `KilledMonsterCredit`/`GetPlayerForEscort` — no helper on `Map`);
    // gossip-guild npc-flag words are
    // implemented via `object_get/set_field`; `GetCharmerOrOwner`
    // rides the `summons` summoner link (threat handoff implemented;
    // `SetInCombatWith` has no in-combat-without-attack seam);
    // `GetGuardianCountWithEntry` unmodeled (jaina elemental arm stays
    // dropped); spell-family `IsFitToFamily` recorded deviation (closed
    // encounter chains kept); hunter-class checks implemented via
    // `unit_class_of` (solenor/artorius/seductress);
    // `GetMap->GetUnit` cross lookups (player lookups approximated via
    // `self.players`); player-summoned `SummonCreature`; cross-AI calls
    // (`AttackStart` on siblings, Remulos outro, `m_simoneGuid` link,
    // crystalline-tear quest glue); world/game-event state: war-effort
    // saved vars implemented, `SendBroadcastTextToWorld` rides the
    // zone-yell path (recorded deviation), `PlayDistanceSound`
    // implemented via `play_direct_sound` (no attenuation),
    // game-event stop implemented (`apply_script_game_event`),
    // `AreaExplored` unmodeled; raw-string say/emote arms (now
    // `monster_say_text`, numeric ids via `do_script_text`);
    // `EMOTE_CRAWL` (undefined source); Omen firework/respawn timers
    // recorded deviations (delayed flow implemented);
    // UpdateSpellsList recorded deviation (DB spell list, NAXX precedent);
    // timed `ForcedDespawn` arms implemented (`despawn_creature_after`).
    // NOTE-DROPPED (unused = clippy error at integration; kept here for the
    // record): escort-quest ids + `FACTION_ESCORTEE`/say (ashenvale);
    // `QUEST_LAZY_PEONS` + `EMOTE_WORKING` (durotar); `QUEST_GERENOS_ORDERS`
    // (stonetalon, quest glue); `NPC_MURKDEEP`/`AREATRIGGER_WANTED` (darkshore
    // areatrigger); `FACTION_NEUTRAL/ENNEMY` (desolace); quest-handler ids +
    // `SPELL_JAINA_WATER_ELEMENTAL` (dustwallow; combat sound now
    // implemented); `SPELL_CLEAVE`/`SPELL_STARFALL`/sounds/OMEN coords
    // (omen; minions event now stopped via helper); escort spells +
    // `NPC_ERANIKUS_TYRANT`/`NPC_REMULOS`(kept as enter-evade lookup? no —
    // `ERANIKUS_NPC_REMULOS` kept, escort-only ids dropped) + outtro says
    // (moonglade; redeem emote now zone-yelled);
    // `QUEST_STAVE_OF_ANCIENTS` + `SPELL_FOOLS_PLIGHT` (solenor/artorius, player
    // cast); hive world-state vars (colossus; now folded via saved vars);
    // crystal GO + poses + guid list (larksbane);
    // `QUEST_A_PAWN_ON_THE_ETERNAL_BOARD` (anachronos; scepter item now
    // shown via virtual-item slot) + `POINT_ID_GATE/SCEPTER` +
    // `EMOTE_SCEPTER` + AQ `UNIT_FLAG_*` bits; `QUEST_FIELD_DUTY*` +
    // Hunter-Killer dest consts (silithus);
    // `QUEST_SCOOP` (plucky); `FACTION_*` sets (twiggy/plucky); affray/`QUEST`
    // ids + step-2 says + `NPC_BIG_WILL` (twiggy); `m_uiInitTimer` (krug);
    // `m_uiNormFaction` (plucky); `m_playerGUID` (piznik); `m_guidMagnet`
    // (magrami); `m_moundGUID` (foulweald); `m_uiFoolsPlightTimer`/
    // `m_playerGUID` (inconspicuous); Twiggy `m_uiEventTimer`/
    // `m_uiChallengerCount`/`m_uiChallengerDeath_Timer`/`m_bigWillGUID`;
    // `SAY_*` for escort-only texts; banner-burn cast now
    // position-targeted (foulweald);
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

// ---- S7b kal escort batch (`ashenvale.cpp`, `darkshore.cpp`) ----
// Per-script consts + state + `Map` bodies. Accept arms live in
// `gossip/script_hooks.rs`; dispatch arms land in `content.rs`.

impl Map {
    /// Player quest status for the batch (`QUEST_STATUS_INCOMPLETE`
    /// is 3; unknown players read as -1, never equal).
    fn kal_player_quest_status(&self, player: ObjectGuid, quest_id: u32) -> i32 {
        self.player(player).map_or(-1, |p| p.quest_status(quest_id))
    }

    /// `GetCreatureListWithEntryInGrid` (3D) for the batch: all
    /// creatures of `entry` within `radius` of `guid`.
    fn kal_escort_creatures_near(
        &self,
        guid: ObjectGuid,
        entry: u32,
        radius: f32,
    ) -> Vec<ObjectGuid> {
        let Some(me) = self.unit_position(guid) else {
            return Vec::new();
        };
        self.creatures
            .iter()
            .filter(|(_, c)| c.info.entry == entry)
            .filter_map(|(g, _)| self.unit_position(*g).map(|p| (*g, p)))
            .filter(|(_, p)| {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                let dz = p.z - me.z;
                (dx * dx + dy * dy + dz * dz).sqrt() <= radius
            })
            .map(|(g, _)| g)
            .collect()
    }
}

/// `npc_ruul_snowhoof` (`ashenvale.cpp:36-45`).
pub(crate) const RUUL_QUEST_FREEDOM: u32 = 6482;
pub(crate) const RUUL_NPC_TOTEMIC: u32 = 3922;
pub(crate) const RUUL_NPC_URSA: u32 = 3921;
pub(crate) const RUUL_NPC_PATHFINDER: u32 = 3926;
pub(crate) const RUUL_SAY_END: i32 = 8265;
pub(crate) const RUUL_BEAR_AURA: u32 = 20514;
// `FACTION_ESCORTEE` (33) lives in the `script_hooks` accept arm.
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (`ObjectDefines.h:61`).
pub(crate) const RUUL_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;
pub(crate) const RUUL_AMBUSH_SPOTS: [[f32; 4]; 2] = [
    [3_449.218, -587.825_1, 174.978_87, 4.714_445],
    [3_508.344_5, -492.024_26, 186.929_03, 4.145_029],
];
pub(crate) const RUUL_AMBUSH_SPOTS_B: [[f32; 4]; 2] = [
    [3_446.384_5, -587.830_9, 175.186_28, 4.714_445],
    [3_506.265_6, -490.531, 186.740_13, 4.239_277],
];
pub(crate) const RUUL_AMBUSH_SPOTS_C: [[f32; 4]; 2] = [
    [3_444.219, -587.835_3, 175.380_6, 4.714_445],
    [3_503.682_4, -489.393_8, 186.629_68, 4.349_232],
];

/// `npc_ruul_snowhoofAI`: stateless (aura on reset only).
pub(crate) struct RuulAi;
impl RuulAi {
    pub(super) fn new() -> Self {
        Self
    }
}

impl Map {
    /// `Reset` (`:51`): re-apply the bear aura.
    pub(crate) fn ruul_reset(&mut self, guid: ObjectGuid) {
        let _ = self.cast_spell(
            guid,
            RUUL_BEAR_AURA,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `WaypointReached` (`:53-76`): two 3-add ambushes, then aura
    /// off + say + `GroupEventHappens`.
    pub(crate) fn ruul_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            13 | 19 => {
                let row = usize::from(point == 19);
                for (entry, spots) in [
                    (RUUL_NPC_TOTEMIC, RUUL_AMBUSH_SPOTS),
                    (RUUL_NPC_URSA, RUUL_AMBUSH_SPOTS_B),
                    (RUUL_NPC_PATHFINDER, RUUL_AMBUSH_SPOTS_C),
                ] {
                    let p = spots[row];
                    self.summon_creature(
                        entry,
                        Position::new(p[0], p[1], p[2], p[3]),
                        guid,
                        RUUL_TEMPSUMMON_TIMED_OR_DEAD,
                        25_000,
                    );
                }
            }
            25 => {
                // `RemoveAurasDueToSpell` (self-cast only).
                self.remove_auras_by_caster_spell(guid, RUUL_BEAR_AURA, guid);
                self.do_script_text(RUUL_SAY_END, guid, None, -1);
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, RUUL_QUEST_FREEDOM, pos);
                }
            }
            _ => {}
        }
    }

    /// `JustSummoned` (`:78`): adds attack Ruul.
    pub(crate) fn ruul_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        self.attack_start(created, summoner);
    }
}

/// `npc_torek` (`ashenvale.cpp:100-119`).
pub(crate) const TOREK_SAY_MOVE: i32 = 8278;
pub(crate) const TOREK_SAY_PREPARE: i32 = 8282;
pub(crate) const TOREK_SAY_WIN: i32 = 8280;
pub(crate) const TOREK_SAY_END: i32 = 8281;
pub(crate) const TOREK_SPELL_REND: u32 = 11977;
pub(crate) const TOREK_SPELL_THUNDERCLAP: u32 = 8078;
pub(crate) const TOREK_QUEST_ASSAULT: u32 = 6544;
pub(crate) const TOREK_NPC_DURIEL: u32 = 12860;
pub(crate) const TOREK_NPC_SENTINEL: u32 = 12896;
pub(crate) const TOREK_NPC_WARRIOR: u32 = 12897;
pub(crate) const TOREK_NPC_RAIDER: u32 = 12859;
pub(crate) const TOREK_RAIDER_DESPAWN_RADIUS: f32 = 40.0;
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (`ObjectDefines.h:61`).
pub(crate) const TOREK_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;
pub(crate) const TOREK_AMBUSH: [[f32; 4]; 3] = [
    [1776.73, -2049.06, 109.83, 1.54],
    [1774.64, -2049.41, 109.83, 1.40],
    [1778.73, -2049.50, 109.83, 1.67],
];

/// `npc_torekAI` state (`:125-126`): rend/thunderclap timers.
pub(crate) struct TorekAi {
    pub(super) rend_ms: u32,
    pub(super) thunderclap_ms: u32,
}
impl TorekAi {
    pub(super) fn new() -> Self {
        Self {
            rend_ms: 5000,
            thunderclap_ms: 8000,
        }
    }
}

impl Map {
    fn torek_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TorekAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Torek(s)) => Some(s),
            _ => None,
        }
    }

    /// `Reset` (`:128-132`).
    pub(crate) fn torek_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.torek_state_mut(guid) {
            s.rend_ms = 5000;
            s.thunderclap_ms = 8000;
        }
    }

    /// `JustDied` (`:135-141`): raiders in 40 die + base (framework
    /// fails the escort quest).
    pub(crate) fn torek_just_died(&mut self, guid: ObjectGuid) {
        let raiders =
            self.kal_escort_creatures_near(guid, TOREK_NPC_RAIDER, TOREK_RAIDER_DESPAWN_RADIUS);
        for raider in raiders {
            self.disappear_and_die(raider);
        }
    }

    /// `WaypointReached` (`:143-178`).
    pub(crate) fn torek_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            1 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(TOREK_SAY_MOVE, guid, Some(player), -1);
                }
            }
            8 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(TOREK_SAY_PREPARE, guid, Some(player), -1);
                }
            }
            19 => {
                // `TODO: verify location and creatures amount` (`:159`).
                for (entry, p) in [
                    (TOREK_NPC_DURIEL, TOREK_AMBUSH[0]),
                    (TOREK_NPC_SENTINEL, TOREK_AMBUSH[1]),
                    (TOREK_NPC_WARRIOR, TOREK_AMBUSH[2]),
                ] {
                    self.summon_creature(
                        entry,
                        Position::new(p[0], p[1], p[2], p[3]),
                        guid,
                        TOREK_TEMPSUMMON_TIMED_OR_DEAD,
                        25_000,
                    );
                }
            }
            20 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(TOREK_SAY_WIN, guid, Some(player), -1);
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, TOREK_QUEST_ASSAULT, pos);
                }
            }
            21 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(TOREK_SAY_END, guid, Some(player), -1);
                }
            }
            22 => {
                let raiders = self.kal_escort_creatures_near(
                    guid,
                    TOREK_NPC_RAIDER,
                    TOREK_RAIDER_DESPAWN_RADIUS,
                );
                for raider in raiders {
                    self.disappear_and_die(raider);
                }
            }
            _ => {}
        }
    }

    /// `JustSummoned` (`:180`): adds attack Torek.
    pub(crate) fn torek_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        self.attack_start(created, summoner);
    }

    /// `UpdateEscortAI` (`:182-204`): rend (victim, 20s) +
    /// thunderclap (self, 30s); melee rides the generic AI.
    pub(crate) fn torek_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.current_victim(guid) else {
            return;
        };
        let rend_due = match self.torek_state_mut(guid) {
            Some(s) => {
                if s.rend_ms < diff_ms {
                    true
                } else {
                    s.rend_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if rend_due {
            let _ = self.do_cast_spell_if_can(guid, TOREK_SPELL_REND, CastTarget::Unit(victim));
            if let Some(s) = self.torek_state_mut(guid) {
                s.rend_ms = 20_000;
            }
        }
        let clap_due = match self.torek_state_mut(guid) {
            Some(s) => {
                if s.thunderclap_ms < diff_ms {
                    true
                } else {
                    s.thunderclap_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if clap_due {
            let _ = self.do_cast_spell_if_can(guid, TOREK_SPELL_THUNDERCLAP, CastTarget::SelfCast);
            if let Some(s) = self.torek_state_mut(guid) {
                s.thunderclap_ms = 30_000;
            }
        }
    }
}

/// `npc_feero_ironhand` (`ashenvale.cpp:234-254`).
pub(crate) const FEERO_QUEST_SUPPLIES: u32 = 976;
// `SAY_START` (1292) lives in the `script_hooks` accept arm.
pub(crate) const FEERO_SAY_AMBUSH_1: i32 = 1372;
pub(crate) const FEERO_SAY_AMBUSH_1_END: i32 = 1294;
pub(crate) const FEERO_SAY_AMBUSH_2: i32 = 1373;
pub(crate) const FEERO_SAY_SCOUT: i32 = 1309;
pub(crate) const FEERO_SAY_AMBUSH_2_END: i32 = 1310;
pub(crate) const FEERO_SAY_FINAL: i32 = 1374;
pub(crate) const FEERO_SAY_BALIZAR: i32 = 1313;
pub(crate) const FEERO_SAY_FINAL_ATTACK: i32 = 1499;
pub(crate) const FEERO_SAY_END: i32 = 1315;
pub(crate) const FEERO_NPC_ASSASSIN: u32 = 3879;
pub(crate) const FEERO_NPC_SCOUT: u32 = 3893;
pub(crate) const FEERO_NPC_ALIGAR: u32 = 3898;
pub(crate) const FEERO_NPC_BALIZAR: u32 = 3899;
pub(crate) const FEERO_NPC_CAEDAKAR: u32 = 3900;
// `FACTION_ESCORT_A_NEUTRAL_PASSIVE` (10) lives in the accept arm.
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (`ObjectDefines.h:61`).
pub(crate) const FEERO_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;
pub(crate) const FEERO_AMBUSH_1_DIST: f32 = 30.0;
pub(crate) const FEERO_AMBUSH_1_ANGLE: f32 = 1.25;
pub(crate) const FEERO_AMBUSH_2_DIST: f32 = 15.0;
pub(crate) const FEERO_AMBUSH_2_ANGLE: f32 = 0.95;
pub(crate) const FEERO_ELITE_SPOTS: [[f32; 4]; 3] = [
    [4243.12, 108.22, 38.12, 3.62],
    [4240.95, 114.04, 38.35, 3.56],
    [4235.78, 118.09, 38.08, 4.12],
];

/// `npc_feero_ironhandAI` state (`:273-274`): live-add count +
/// first-attack latch. `Reset` only clears while not escorting.
pub(crate) struct FeeroAi {
    pub(super) creatures: u8,
    pub(super) attacked: bool,
}
impl FeeroAi {
    pub(super) fn new() -> Self {
        Self {
            creatures: 0,
            attacked: false,
        }
    }
}

impl Map {
    fn feero_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FeeroAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::FeeroIronhand(s)) => Some(s),
            _ => None,
        }
    }

    /// `Reset` (`:276-283`).
    pub(crate) fn feero_reset(&mut self, guid: ObjectGuid) {
        if self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        if let Some(s) = self.feero_state_mut(guid) {
            s.creatures = 0;
            s.attacked = false;
        }
    }

    /// `JustRespawned` (`:285-289`): NPC-immune (base rides the framework).
    pub(crate) fn feero_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// Near-point spawn (`DoSpawnMob`, `:336-342`): `GetNearPoint`
    /// at facing + angle, facing 0.
    fn feero_spawn_near(&mut self, guid: ObjectGuid, entry: u32, dist: f32, angle: f32) {
        let Some(me) = self.unit_position(guid) else {
            return;
        };
        let a = me.o + angle;
        self.summon_creature(
            entry,
            Position::new(me.x + dist * a.cos(), me.y + dist * a.sin(), me.z, 0.0),
            guid,
            FEERO_TEMPSUMMON_TIMED_OR_DEAD,
            20_000,
        );
    }

    /// `WaypointReached` (`:291-320`): three ambushes, then quest credit.
    // Ambush loop counters (0-3) convert losslessly to `f32`.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn feero_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            14 => {
                self.do_script_text(FEERO_SAY_AMBUSH_1, guid, None, -1);
                for i in 0..4u32 {
                    // `M_PI_F / 4 * i` (`:299`).
                    self.feero_spawn_near(
                        guid,
                        FEERO_NPC_ASSASSIN,
                        FEERO_AMBUSH_1_DIST,
                        FEERO_AMBUSH_1_ANGLE - core::f32::consts::PI / 4.0 * (i as f32),
                    );
                }
            }
            20 => {
                self.do_script_text(FEERO_SAY_AMBUSH_2, guid, None, -1);
                for i in 0..3u32 {
                    // `M_PI_F / 3 * i` (`:305`).
                    self.feero_spawn_near(
                        guid,
                        FEERO_NPC_SCOUT,
                        FEERO_AMBUSH_2_DIST,
                        FEERO_AMBUSH_2_ANGLE - core::f32::consts::PI / 3.0 * (i as f32),
                    );
                }
            }
            29 => {
                self.do_script_text(FEERO_SAY_FINAL, guid, None, -1);
                for (entry, p) in [
                    (FEERO_NPC_BALIZAR, FEERO_ELITE_SPOTS[0]),
                    (FEERO_NPC_ALIGAR, FEERO_ELITE_SPOTS[1]),
                    (FEERO_NPC_CAEDAKAR, FEERO_ELITE_SPOTS[2]),
                ] {
                    self.summon_creature(
                        entry,
                        Position::new(p[0], p[1], p[2], p[3]),
                        guid,
                        FEERO_TEMPSUMMON_TIMED_OR_DEAD,
                        20_000,
                    );
                }
            }
            30 => {
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, FEERO_QUEST_SUPPLIES, pos);
                }
            }
            _ => {}
        }
    }

    /// `AttackedBy` (`:322-333`): first Balizar hit only.
    pub(crate) fn feero_attacked_by(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let is_balizar = self
            .creature(who)
            .is_some_and(|c| c.info.entry == FEERO_NPC_BALIZAR);
        if !is_balizar || self.feero_state_mut(guid).is_none_or(|s| s.attacked) {
            return;
        }
        self.do_script_text(FEERO_SAY_FINAL_ATTACK, guid, None, -1);
        if let Some(s) = self.feero_state_mut(guid) {
            s.attacked = true;
        }
    }

    /// `SummonedCreatureJustDied` (`:344-365`): count down, say per
    /// pack when the last of a pack dies.
    pub(crate) fn feero_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        let entry = self.creature(victim).map_or(0, |c| c.info.entry);
        let last = match self.feero_state_mut(guid) {
            Some(s) => {
                s.creatures = s.creatures.saturating_sub(1);
                s.creatures == 0
            }
            None => return,
        };
        if !last {
            return;
        }
        match entry {
            FEERO_NPC_ASSASSIN => self.do_script_text(FEERO_SAY_AMBUSH_1_END, guid, None, -1),
            FEERO_NPC_SCOUT => self.do_script_text(FEERO_SAY_AMBUSH_2_END, guid, None, -1),
            FEERO_NPC_ALIGAR | FEERO_NPC_BALIZAR | FEERO_NPC_CAEDAKAR => {
                self.do_script_text(FEERO_SAY_END, guid, None, -1);
            }
            _ => {}
        }
    }

    /// `JustSummoned` (`:367-381`): second scout yells, Balizar
    /// yells, count up, adds attack the player.
    pub(crate) fn feero_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        let entry = self.creature(created).map_or(0, |c| c.info.entry);
        let count = self.feero_state_mut(summoner).map_or(0, |s| s.creatures);
        if entry == FEERO_NPC_SCOUT && count == 1 {
            self.do_script_text(FEERO_SAY_SCOUT, created, Some(summoner), -1);
        } else if entry == FEERO_NPC_BALIZAR {
            self.do_script_text(FEERO_SAY_BALIZAR, created, None, -1);
        }
        if let Some(s) = self.feero_state_mut(summoner) {
            s.creatures = s.creatures.saturating_add(1);
        }
        if let Some(player) = self.escort_player(summoner) {
            self.attack_start(created, player);
        }
    }
}

/// `npc_prospector_remtravel` (`darkshore.cpp:201-222`).
pub(crate) const REM_QUEST_ABSENT: u32 = 731;
// `SAY_START` (925) lives in the `script_hooks` accept arm.
pub(crate) const REM_SAY_AGGRO: i32 = 941;
pub(crate) const REM_SAY_RAMP1_1: i32 = 926;
pub(crate) const REM_SAY_RAMP1_2: i32 = 927;
pub(crate) const REM_SAY_BOOK: i32 = 928;
pub(crate) const REM_SAY_TENT1_1: i32 = 929;
pub(crate) const REM_SAY_TENT1_2: i32 = 930;
pub(crate) const REM_SAY_MOSS: i32 = 931;
pub(crate) const REM_EMOTE_MOSS: i32 = 932;
pub(crate) const REM_SAY_MOSS_PROGRESS: i32 = 933;
pub(crate) const REM_SAY_PROGRESS: i32 = 935;
pub(crate) const REM_SAY_REMEMBER: i32 = 936;
pub(crate) const REM_EMOTE_END: i32 = 937;
pub(crate) const REM_NPC_SCOUT: u32 = 2158;
pub(crate) const REM_NPC_BONE: u32 = 2159;
pub(crate) const REM_NPC_GEO: u32 = 2160;
/// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT` (`ObjectDefines.h`).
pub(crate) const REM_TEMPSUMMON_OUT_OF_COMBAT: u32 = 4;
pub(crate) const REM_SCOUT_SPOT: [f32; 4] = [4639.86, 631.96, 7.48, 4.7];
pub(crate) const REM_BONE_SPOT: [f32; 4] = [4564.11, 553.67, 5.21, 2.26];
pub(crate) const REM_GEO_SPOT: [f32; 4] = [4569.33, 549.43, 5.61, 2.4];
/// `EMOTE_ONESHOT_*` (`SharedDefines.h:471-477`).
pub(crate) const REM_EMOTE_QUESTION: u32 = 6;
pub(crate) const REM_EMOTE_TALK: u32 = 1;

/// `npc_prospector_remtravelAI`: stateless.
pub(crate) struct RemtravelAi;
impl RemtravelAi {
    pub(super) fn new() -> Self {
        Self
    }
}

impl Map {
    /// `JustRespawned` (`:228-232`): NPC-immune (base rides the framework).
    pub(crate) fn remtravel_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// Relative summon (`DoSpawnCreature(id, dx, dy, dz, o)` at
    /// `ScriptedAI.cpp:94`): spawn at the escort's position + offsets.
    fn remtravel_spawn_offset(
        &mut self,
        guid: ObjectGuid,
        entry: u32,
        dx: f32,
        dy: f32,
        dz: f32,
        o: f32,
    ) {
        let Some(me) = self.unit_position(guid) else {
            return;
        };
        self.summon_creature(
            entry,
            Position::new(me.x + dx, me.y + dy, me.z + dz, o),
            guid,
            REM_TEMPSUMMON_OUT_OF_COMBAT,
            30_000,
        );
    }

    /// `WaypointReached` (`:234-292`).
    pub(crate) fn remtravel_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        let player = self.escort_player(guid);
        let Some(player) = player else { return };
        match point {
            5 => self.do_script_text(REM_SAY_RAMP1_1, guid, Some(player), -1),
            9 => {
                self.do_script_text(REM_SAY_RAMP1_2, guid, Some(player), -1);
                self.handle_emote_command(guid, REM_EMOTE_QUESTION);
            }
            10 => {
                let p = REM_SCOUT_SPOT;
                self.summon_creature(
                    REM_NPC_SCOUT,
                    Position::new(p[0], p[1], p[2], p[3]),
                    guid,
                    REM_TEMPSUMMON_OUT_OF_COMBAT,
                    30_000,
                );
            }
            13 => {
                self.do_script_text(REM_SAY_BOOK, guid, Some(player), -1);
                self.handle_emote_command(guid, REM_EMOTE_QUESTION);
            }
            18 => self.do_script_text(REM_SAY_TENT1_1, guid, Some(player), -1),
            19 => {
                self.do_script_text(REM_SAY_TENT1_2, guid, Some(player), -1);
                self.handle_emote_command(guid, REM_EMOTE_QUESTION);
            }
            20 => {
                self.remtravel_spawn_offset(guid, REM_NPC_SCOUT, -10.0, 5.0, 0.0, 0.0);
                self.remtravel_spawn_offset(guid, REM_NPC_SCOUT, -10.0, 7.0, 0.0, 0.0);
            }
            30 => {
                self.do_script_text(REM_SAY_MOSS, guid, Some(player), -1);
                self.do_script_text(REM_EMOTE_MOSS, guid, Some(player), -1);
            }
            31 => self.do_script_text(REM_SAY_MOSS_PROGRESS, guid, Some(player), -1),
            36 => {
                self.do_script_text(REM_SAY_PROGRESS, guid, Some(player), -1);
                self.handle_emote_command(guid, REM_EMOTE_QUESTION);
            }
            37 => {
                for (entry, p) in [(REM_NPC_BONE, REM_BONE_SPOT), (REM_NPC_GEO, REM_GEO_SPOT)] {
                    self.summon_creature(
                        entry,
                        Position::new(p[0], p[1], p[2], p[3]),
                        guid,
                        REM_TEMPSUMMON_OUT_OF_COMBAT,
                        30_000,
                    );
                }
            }
            47 => {
                self.do_script_text(REM_SAY_REMEMBER, guid, Some(player), -1);
                self.handle_emote_command(guid, REM_EMOTE_TALK);
            }
            48 => {
                self.do_script_text(REM_EMOTE_END, guid, Some(player), -1);
                let pos = self.unit_position(guid).unwrap_or_default();
                self.group_event_happens(player, REM_QUEST_ABSENT, pos);
            }
            _ => {}
        }
    }

    /// `Aggro` (`:296-300`): 1-in-2 yell at the attacker.
    pub(crate) fn remtravel_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.rng.urand(0, 1) == 0 {
            return;
        }
        self.do_script_text(REM_SAY_AGGRO, guid, Some(who), -1);
    }

    /// `JustSummoned` (`:302-306`): adds attack the player.
    pub(crate) fn remtravel_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        if let Some(player) = self.escort_player(summoner) {
            self.attack_start(created, player);
        }
    }
}

/// `npc_therylune` (`darkshore.cpp:406-414`).
pub(crate) const THERYLUNE_QUEST_ESCAPE: u32 = 945;
// `SAY_START` (1189) lives in the `script_hooks` accept arm.
pub(crate) const THERYLUNE_SAY_FINISH: i32 = 1188;
/// `npc_theryluneAI`: stateless.
pub(crate) struct TheryluneAi;
impl TheryluneAi {
    pub(super) fn new() -> Self {
        Self
    }
}

impl Map {
    /// `JustRespawned` (`:422-426`): NPC-immune (base rides the framework).
    pub(crate) fn therylune_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `WaypointReached` (`:428-442`): credit at 17, finish say + run at 19.
    pub(crate) fn therylune_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            17 => {
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, THERYLUNE_QUEST_ESCAPE, pos);
                }
            }
            19 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(THERYLUNE_SAY_FINISH, guid, Some(player), -1);
                }
                // `SetRun()` (`:439`).
                self.set_walk(guid, false);
            }
            _ => {}
        }
    }
}

/// `npc_volcor` (`darkshore.cpp:467-503`).
pub(crate) const VOLCOR_QUEST_FORCE: u32 = 994;
pub(crate) const VOLCOR_QUEST_STEALTH: u32 = 995;
pub(crate) const VOLCOR_QUEST_INCOMPLETE: i32 = 3;
pub(crate) const VOLCOR_SAY_START: i32 = 1237;
pub(crate) const VOLCOR_SAY_END: i32 = 1243;
pub(crate) const VOLCOR_SAY_FIRST_AMBUSH: i32 = 1250;
pub(crate) const VOLCOR_SAY_AGGRO_1: i32 = 1251;
pub(crate) const VOLCOR_SAY_AGGRO_2: i32 = 1252;
pub(crate) const VOLCOR_SAY_AGGRO_3: i32 = 1253;
pub(crate) const VOLCOR_SAY_END_2: i32 = 1241;
pub(crate) const VOLCOR_SAY_END_3: i32 = 1244;
pub(crate) const VOLCOR_SAY_ESCAPE: i32 = 1236;
pub(crate) const VOLCOR_NPC_SHAMAN: u32 = 2171;
pub(crate) const VOLCOR_NPC_URSA: u32 = 2170;
pub(crate) const VOLCOR_NPC_GRIMCLAW: u32 = 3695;
pub(crate) const VOLCOR_SPELL_MOONSTALKER: u32 = 10849;
// `FACTION_FRIENDLY` (35) lives in the `script_hooks` accept arm.
/// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT` (`ObjectDefines.h`).
pub(crate) const VOLCOR_TEMPSUMMON_OUT_OF_COMBAT: u32 = 4;
pub(crate) const VOLCOR_SPAWNS: [[f32; 4]; 6] = [
    [4630.2, 22.6, 70.1, 2.4],
    [4603.8, 53.5, 70.4, 5.4],
    [4627.5, 100.4, 62.7, 5.8],
    [4692.8, 75.8, 56.7, 3.1],
    [4747.8, 152.8, 54.6, 2.4],
    [4711.7, 109.1, 53.5, 2.4],
];
pub(crate) const VOLCOR_STEALTH_PATH: [[f32; 3]; 6] = [
    [4604.54, -5.17, 69.51],
    [4604.26, -2.02, 69.42],
    [4607.75, 3.79, 70.13],
    [4607.75, 3.79, 70.13],
    [4619.77, 27.47, 70.40],
    [4640.33, 33.74, 68.22],
];
/// `EMOTE_ONESHOT_BOW` (`SharedDefines.h:473`).
pub(crate) const VOLCOR_EMOTE_BOW: u32 = 2;
pub(crate) const VOLCOR_GRIMCLAW_RANGE: f32 = 40.0;

/// `npc_volcorAI` state (`:509-526`): the active quest id rides the
/// escort entry (`escort_quest_id`; the oracle keeps `m_uiQuestId`).
pub(crate) struct VolcorAi {
    pub(super) escort_finished: bool,
    pub(super) stealth_step: u16,
    pub(super) stealth_timer_ms: u32,
    pub(super) force_step: u16,
    pub(super) force_timer_ms: u32,
}
impl VolcorAi {
    pub(super) fn new() -> Self {
        Self {
            escort_finished: false,
            stealth_step: 0,
            stealth_timer_ms: 0,
            force_step: 0,
            force_timer_ms: 0,
        }
    }
}

impl Map {
    fn volcor_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VolcorAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Volcor(s)) => Some(s),
            _ => None,
        }
    }

    /// `Reset` (`:512-521`): clear dialogue state while not escorting
    /// (`EnableMoveInLosEvent` is a recorded S5/D19 deviation: the
    /// drive arms MLOS statically per script type).
    pub(crate) fn volcor_reset(&mut self, guid: ObjectGuid) {
        if self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        if let Some(s) = self.volcor_state_mut(guid) {
            s.escort_finished = false;
            s.stealth_step = 0;
            s.stealth_timer_ms = 0;
        }
    }

    /// `JustRespawned` (`:545-552`): NPC-immune + questgiver/gossip
    /// flags + home reset (base rides the framework).
    pub(crate) fn volcor_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        const UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x0000_0002;
        const UNIT_NPC_FLAG_GOSSIP: u32 = 0x0000_0001;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            UNIT_NPC_FLAG_QUESTGIVER | UNIT_NPC_FLAG_GOSSIP,
        );
        if let Some(pos) = self.unit_position(guid) {
            self.creature_set_home_position(guid, Position::new(pos.x, pos.y, pos.z, 0.0));
        }
    }

    /// `Aggro` (`:528-543`): 3-in-5 yell.
    pub(crate) fn volcor_aggro(&mut self, guid: ObjectGuid) {
        match self.rng.urand(0, 4) {
            0 => self.do_script_text(VOLCOR_SAY_AGGRO_1, guid, None, -1),
            1 => self.do_script_text(VOLCOR_SAY_AGGRO_2, guid, None, -1),
            2 => self.do_script_text(VOLCOR_SAY_AGGRO_3, guid, None, -1),
            _ => {}
        }
    }

    /// `JustSummoned` (`:563`): adds attack Volcor.
    pub(crate) fn volcor_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        self.attack_start(created, summoner);
    }

    /// `MoveInLineOfSight` (`:552-562`): the stealth quest suppresses
    /// all combat (`if (m_uiQuestId == QUEST_ID_STEALTH) return`); the
    /// force quest delegates to `npc_escortAI::MoveInLineOfSight`
    /// (player assist + basic), whose proximity assist has no lane
    /// equivalent — engagement still flows through victims, so the
    /// arm is a no-op in both branches.
    // No-op by design; `self` stays so the dispatch shape matches siblings.
    #[allow(clippy::unused_self)]
    pub(crate) fn volcor_move_in_line_of_sight(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {}

    /// `MovementInform` (`:564-584`, stealth chain): chain the next
    /// `MovePoint` while the stealth quest is incomplete, else credit
    /// + `DisappearAndDie` at the last point.
    pub(crate) fn volcor_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        if self.escort_quest_id(guid) != VOLCOR_QUEST_STEALTH {
            return;
        }
        let player = self.escort_player(guid);
        let Some(player) = player else { return };
        if self.kal_player_quest_status(player, VOLCOR_QUEST_STEALTH) != VOLCOR_QUEST_INCOMPLETE {
            return;
        }
        if point_id < 5 {
            let next = (point_id + 1) as usize;
            if let Some(p) = VOLCOR_STEALTH_PATH.get(next) {
                self.creature_move_point(
                    guid,
                    point_id + 1,
                    Position::new(p[0], p[1], p[2], 0.0),
                    MOVE_PATHFINDING,
                    0.0,
                    0.0,
                );
            }
        } else if point_id == 5 {
            let pos = self.unit_position(guid).unwrap_or_default();
            self.group_event_happens(player, VOLCOR_QUEST_STEALTH, pos);
            self.disappear_and_die(guid);
        }
    }

    /// `WaypointReached` (`:611-645`; stealth quest returns early).
    pub(crate) fn volcor_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        if self.escort_quest_id(guid) == VOLCOR_QUEST_STEALTH {
            return;
        }
        match point {
            2 => self.do_script_text(VOLCOR_SAY_START, guid, None, -1),
            5 => {
                for (entry, p) in [
                    (VOLCOR_NPC_SHAMAN, VOLCOR_SPAWNS[0]),
                    (VOLCOR_NPC_URSA, VOLCOR_SPAWNS[1]),
                ] {
                    self.summon_creature(
                        entry,
                        Position::new(p[0], p[1], p[2], p[3]),
                        guid,
                        VOLCOR_TEMPSUMMON_OUT_OF_COMBAT,
                        20_000,
                    );
                }
            }
            6 => self.do_script_text(VOLCOR_SAY_FIRST_AMBUSH, guid, None, -1),
            11 => {
                for (entry, p) in [
                    (VOLCOR_NPC_SHAMAN, VOLCOR_SPAWNS[2]),
                    (VOLCOR_NPC_URSA, VOLCOR_SPAWNS[3]),
                ] {
                    self.summon_creature(
                        entry,
                        Position::new(p[0], p[1], p[2], p[3]),
                        guid,
                        VOLCOR_TEMPSUMMON_OUT_OF_COMBAT,
                        20_000,
                    );
                }
                // `case 11` falls through to 13 (`:631-632`).
                for p in [VOLCOR_SPAWNS[4], VOLCOR_SPAWNS[5]] {
                    self.summon_creature(
                        VOLCOR_NPC_URSA,
                        Position::new(p[0], p[1], p[2], p[3]),
                        guid,
                        VOLCOR_TEMPSUMMON_OUT_OF_COMBAT,
                        20_000,
                    );
                }
            }
            13 => {
                for p in [VOLCOR_SPAWNS[4], VOLCOR_SPAWNS[5]] {
                    self.summon_creature(
                        VOLCOR_NPC_URSA,
                        Position::new(p[0], p[1], p[2], p[3]),
                        guid,
                        VOLCOR_TEMPSUMMON_OUT_OF_COMBAT,
                        20_000,
                    );
                }
            }
            15 => {
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, VOLCOR_QUEST_FORCE, pos);
                }
                self.escort_set_paused(guid, true);
                if let Some(s) = self.volcor_state_mut(guid) {
                    s.force_step = 0;
                    s.force_timer_ms = 3000;
                    s.escort_finished = true;
                }
            }
            _ => {}
        }
    }

    /// `UpdateAI` stealth + force dialogue machines (`:647-746`); the
    /// tail `npc_escortAI::UpdateAI` rides the escort tick.
    pub(crate) fn volcor_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let player = self.escort_player(guid);
        let Some(player) = player else { return };
        let quest = self.escort_quest_id(guid);
        let incomplete =
            self.kal_player_quest_status(player, VOLCOR_QUEST_STEALTH) == VOLCOR_QUEST_INCOMPLETE;
        let (step, timer, finished) = self.volcor_state_mut(guid).map_or((0, 0, false), |s| {
            (s.stealth_step, s.stealth_timer_ms, s.escort_finished)
        });
        if step < 4 && quest == VOLCOR_QUEST_STEALTH && incomplete {
            if timer < diff_ms {
                match step {
                    0 => {
                        self.handle_emote_command(guid, VOLCOR_EMOTE_BOW);
                        self.volcor_arm_stealth(guid, 1, 1000);
                    }
                    1 => {
                        self.do_script_text(VOLCOR_SAY_ESCAPE, guid, Some(player), -1);
                        self.volcor_arm_stealth(guid, 2, 4000);
                    }
                    2 => {
                        let _ = self.do_cast_spell_if_can(
                            guid,
                            VOLCOR_SPELL_MOONSTALKER,
                            CastTarget::SelfCast,
                        );
                        self.volcor_arm_stealth(guid, 3, 4000);
                    }
                    _ => {
                        if let Some(p) = VOLCOR_STEALTH_PATH.first() {
                            // Chain moves walk (`MovePoint(..., true)`);
                            // the walk bit rides the motion state.
                            self.set_walk(guid, true);
                            self.creature_move_point(
                                guid,
                                0,
                                Position::new(p[0], p[1], p[2], 0.0),
                                MOVE_PATHFINDING,
                                0.0,
                                0.0,
                            );
                        }
                        self.volcor_arm_stealth(guid, 4, 30_000);
                    }
                }
            } else if let Some(s) = self.volcor_state_mut(guid) {
                s.stealth_timer_ms -= diff_ms;
            }
        } else if finished && quest == VOLCOR_QUEST_FORCE {
            self.volcor_force_update(guid, diff_ms);
        }
    }

    fn volcor_arm_stealth(&mut self, guid: ObjectGuid, step: u16, timer: u32) {
        if let Some(s) = self.volcor_state_mut(guid) {
            s.stealth_step = step;
            s.stealth_timer_ms = timer;
        }
    }

    /// Missing-Grimclaw abort (`:702-706`, `:717-722`): finale off,
    /// `ForcedDespawn`, questgiver/gossip flags back on.
    fn volcor_force_abort(&mut self, guid: ObjectGuid) {
        const UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x0000_0002;
        const UNIT_NPC_FLAG_GOSSIP: u32 = 0x0000_0001;
        if let Some(s) = self.volcor_state_mut(guid) {
            s.escort_finished = false;
        }
        self.disappear_and_die(guid);
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            UNIT_NPC_FLAG_QUESTGIVER | UNIT_NPC_FLAG_GOSSIP,
        );
    }

    /// Force-quest finale dialogue (`:683-741`).
    fn volcor_force_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (step, timer) = self
            .volcor_state_mut(guid)
            .map_or((0, 0), |s| (s.force_step, s.force_timer_ms));
        if timer >= diff_ms {
            if let Some(s) = self.volcor_state_mut(guid) {
                s.force_timer_ms -= diff_ms;
            }
            return;
        }
        let grimclaw =
            self.nearest_creature_with_entry(guid, VOLCOR_NPC_GRIMCLAW, VOLCOR_GRIMCLAW_RANGE);
        match step {
            0 => {
                self.do_script_text(VOLCOR_SAY_END, guid, None, -1);
                if let Some(s) = self.volcor_state_mut(guid) {
                    s.force_step = 1;
                    s.force_timer_ms = 1000;
                }
            }
            1 => {
                if let Some(grimclaw) = grimclaw {
                    self.set_facing_to_object(grimclaw, guid);
                    if let Some(s) = self.volcor_state_mut(guid) {
                        s.force_step = 2;
                        s.force_timer_ms = 3000;
                    }
                } else {
                    self.volcor_force_abort(guid);
                }
            }
            2 => {
                if let Some(grimclaw) = grimclaw {
                    self.set_walk(grimclaw, false);
                    if let Some(me) = self.unit_position(guid) {
                        self.creature_move_point(
                            grimclaw,
                            0,
                            Position::new(me.x + 3.0, me.y + 2.0, me.z, 0.0),
                            MOVE_PATHFINDING,
                            0.0,
                            0.0,
                        );
                    }
                    self.do_script_text(VOLCOR_SAY_END_2, grimclaw, None, -1);
                    if let Some(s) = self.volcor_state_mut(guid) {
                        s.force_step = 3;
                        s.force_timer_ms = 4000;
                    }
                } else {
                    self.volcor_force_abort(guid);
                }
            }
            3 => {
                self.do_script_text(VOLCOR_SAY_END_3, guid, None, -1);
                if let Some(s) = self.volcor_state_mut(guid) {
                    s.force_step = 4;
                    s.force_timer_ms = 5000;
                }
            }
            _ => {
                if let Some(grimclaw) = grimclaw {
                    self.disappear_and_die(grimclaw);
                }
                self.volcor_force_abort(guid);
            }
        }
    }
}

/// `npc_melizza_brimbuzzle` (`desolace.cpp:53-80`).
pub(crate) const MEL_QUEST_GET_ME_OUT: u32 = 6132;
pub(crate) const MEL_GO_CAGE: u32 = 177_706;
pub(crate) const MEL_SAY_START: i32 = 7540;
pub(crate) const MEL_SAY_FINISH: i32 = 7544;
pub(crate) const MEL_SAY_1: i32 = 7550;
pub(crate) const MEL_SAY_2: i32 = 7551;
pub(crate) const MEL_SAY_3: i32 = 7552;
pub(crate) const MEL_NPC_MARAUDER: u32 = 4659;
pub(crate) const MEL_NPC_BONEPAW: u32 = 4660;
pub(crate) const MEL_NPC_WRANGLER: u32 = 4655;
pub(crate) const MEL_NPC_HORNIZ: u32 = 6019;
pub(crate) const MEL_FACTION_NEUTRAL: u32 = 250;
pub(crate) const MEL_MAX_MARAUDERS: u32 = 2;
pub(crate) const MEL_MAX_WRANGLERS: u32 = 3;
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (`ObjectDefines.h:61`).
pub(crate) const MEL_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;
pub(crate) const MEL_MARAUDER_SPOTS: [[f32; 3]; 2] = [
    [-1291.492, 2_644.65, 111.556],
    [-1_306.73, 2675.163, 111.561],
];
pub(crate) const MEL_WRANGLER_SPOT: [f32; 3] = [-1393.194, 2429.465, 88.689];
pub(crate) const MEL_CAGE_RADIUS: f32 = 5.0;
pub(crate) const MEL_HORNIZ_RANGE: f32 = 30.0;
pub(crate) const MEL_MAX_PLAYER_DISTANCE: f32 = 100.0;

/// `npc_melizza_brimbuzzleAI` state (`:107-114`): dialogue machine.
/// `Reset` arms step 20 (idle, `> 6`) while not escorting; 6/19 arm
/// from waypoints.
pub(crate) struct MelizzaAi {
    pub(super) dialogue_step: u16,
    pub(super) dialogue_ms: u32,
}
impl MelizzaAi {
    pub(super) fn new() -> Self {
        Self {
            dialogue_step: 20,
            dialogue_ms: 0,
        }
    }
}

impl Map {
    fn melizza_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MelizzaAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Melizza(s)) => Some(s),
            _ => None,
        }
    }

    /// `Reset` (`:98-105`).
    pub(crate) fn melizza_reset(&mut self, guid: ObjectGuid) {
        if self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        if let Some(s) = self.melizza_state_mut(guid) {
            s.dialogue_step = 20;
            s.dialogue_ms = 0;
        }
    }

    /// `JustStartedEscort` (`:107-112`): open the cage.
    pub(crate) fn melizza_just_started_escort(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.melizza_state_mut(guid) {
            s.dialogue_step = 20;
        }
        if let Some(cage) = self.nearest_gameobject_with_entry(guid, MEL_GO_CAGE, MEL_CAGE_RADIUS) {
            self.go_use_direct(guid, cage);
        }
    }

    fn melizza_spawn_scatter(
        &mut self,
        guid: ObjectGuid,
        entry: u32,
        cx: f32,
        cy: f32,
        cz: f32,
        radius: f32,
    ) {
        if let Some(p) = self.random_point(Position::new(cx, cy, cz, 0.0), radius) {
            self.summon_creature(
                entry,
                Position::new(p.x, p.y, p.z, 0.0),
                guid,
                MEL_TEMPSUMMON_TIMED_OR_DEAD,
                25_000,
            );
        }
    }

    /// `WaypointReached` (`:116-162`).
    pub(crate) fn melizza_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            1 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(MEL_SAY_START, guid, Some(player), -1);
                }
                self.set_faction_temporary(guid, MEL_FACTION_NEUTRAL, TEMPFACTION_RESTORE_RESPAWN);
            }
            4 => {
                for spot in MEL_MARAUDER_SPOTS {
                    for _ in 0..MEL_MAX_MARAUDERS {
                        // Two Marauders per point (`:129-131`).
                        self.melizza_spawn_scatter(
                            guid,
                            MEL_NPC_MARAUDER,
                            spot[0],
                            spot[1],
                            spot[2],
                            7.0,
                        );
                    }
                }
            }
            9 => {
                for _ in 0..MEL_MAX_WRANGLERS {
                    let w = MEL_WRANGLER_SPOT;
                    self.melizza_spawn_scatter(guid, MEL_NPC_BONEPAW, w[0], w[1], w[2], 10.0);
                    self.melizza_spawn_scatter(guid, MEL_NPC_WRANGLER, w[0], w[1], w[2], 10.0);
                }
            }
            12 => {
                if let Some(s) = self.melizza_state_mut(guid) {
                    s.dialogue_step = 6;
                    s.dialogue_ms = 200;
                }
                self.escort_set_paused(guid, true);
                self.escort_set_max_distance(guid, MEL_MAX_PLAYER_DISTANCE);
                if let Some(player) = self.escort_player(guid) {
                    self.set_facing_to_object(guid, player);
                }
            }
            19 => {
                if let Some(s) = self.melizza_state_mut(guid) {
                    s.dialogue_step = 0;
                }
                self.escort_set_paused(guid, true);
            }
            _ => {}
        }
    }

    /// `Dialogue` (`:163-210`).
    fn melizza_dialogue(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (step, timer) = self
            .melizza_state_mut(guid)
            .map_or((99, 0), |s| (s.dialogue_step, s.dialogue_ms));
        if step > 6 {
            return;
        }
        if timer >= diff_ms {
            if let Some(s) = self.melizza_state_mut(guid) {
                s.dialogue_ms -= diff_ms;
            }
            return;
        }
        match step {
            0 => {
                if let Some(horniz) =
                    self.nearest_creature_with_entry(guid, MEL_NPC_HORNIZ, MEL_HORNIZ_RANGE)
                {
                    self.set_facing_to_object(guid, horniz);
                }
                self.do_script_text(MEL_SAY_1, guid, None, -1);
                if let Some(s) = self.melizza_state_mut(guid) {
                    s.dialogue_ms = 4000;
                    s.dialogue_step = 1;
                }
            }
            1 => {
                self.do_script_text(MEL_SAY_2, guid, None, -1);
                if let Some(s) = self.melizza_state_mut(guid) {
                    s.dialogue_ms = 5000;
                    s.dialogue_step = 2;
                }
            }
            2 => {
                self.do_script_text(MEL_SAY_3, guid, None, -1);
                if let Some(s) = self.melizza_state_mut(guid) {
                    s.dialogue_ms = 4000;
                    s.dialogue_step = 3;
                }
            }
            3 => {
                self.escort_set_paused(guid, false);
                if let Some(s) = self.melizza_state_mut(guid) {
                    s.dialogue_ms = 0;
                    s.dialogue_step = 4;
                }
            }
            6 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(MEL_SAY_FINISH, guid, Some(player), -1);
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, MEL_QUEST_GET_ME_OUT, pos);
                }
                if let Some(s) = self.melizza_state_mut(guid) {
                    s.dialogue_ms = 2000;
                    s.dialogue_step = 7;
                }
                self.clear_temporary_faction(guid);
                self.escort_set_run(guid, true);
                self.escort_set_paused(guid, false);
            }
            _ => {}
        }
    }

    /// `UpdateAI` (`:212-220`): dialogue, escort tick, melee.
    pub(crate) fn melizza_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.melizza_dialogue(guid, diff_ms);
    }
}

/// `npc_dalinda_malem` (`desolace.cpp:245-267`): quest 1440 credits at
/// waypoint 18. `JustStartedEscort` stands her; faction/immune handled
/// by the accept stub.
pub(crate) const DALINDA_QUEST_RETURN: u32 = 1440;

/// `npc_dalinda_malemAI`: stateless.
pub(crate) struct DalindaAi;
impl DalindaAi {
    pub(super) fn new() -> Self {
        Self
    }
}

impl Map {
    /// `JustStartedEscort` (`:257`): stand.
    pub(crate) fn dalinda_just_started_escort(&mut self, guid: ObjectGuid) {
        self.set_stand_state(guid, STAND_STATE_STAND);
    }

    /// `WaypointReached` (`:259-266`).
    pub(crate) fn dalinda_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        if point == 18 {
            if let Some(player) = self.escort_player(guid) {
                let pos = self.unit_position(guid).unwrap_or_default();
                self.group_event_happens(player, DALINDA_QUEST_RETURN, pos);
            }
        }
    }
}

/// `npc_stinky_ignatz` (`dustwallow_marsh.cpp:434-448`).
pub(crate) const STINKY_QUEST_A: u32 = 1222;
pub(crate) const STINKY_QUEST_H: u32 = 1270;
pub(crate) const STINKY_QUEST_INCOMPLETE: i32 = 3;
pub(crate) const STINKY_SAY_START: i32 = 1610;
pub(crate) const STINKY_SAY_0: i32 = 1611;
pub(crate) const STINKY_SAY_1: i32 = 1612;
pub(crate) const STINKY_SAY_2: i32 = 1614;
pub(crate) const STINKY_SAY_3: i32 = 1615;
pub(crate) const STINKY_SAY_4: i32 = 1617;
pub(crate) const STINKY_SAY_END: i32 = 1618;
pub(crate) const STINKY_SAY_AGGRO_1: i32 = 1630;
pub(crate) const STINKY_SAY_AGGRO_2: i32 = 1631;
pub(crate) const STINKY_GO_BOGBEAN: u32 = 20939;
pub(crate) const STINKY_PLANT_SEARCH: f32 = 40.0;
pub(crate) const STINKY_PLANT_GRAB: f32 = 10.0;

/// `npc_stinky_ignatzAI` state (`:468-469`): mirrored waypoint + timer.
/// Ctor/respawn arm 21000 (`:454-456`, `:461-466`).
pub(crate) struct StinkyAi {
    pub(super) waypoint: u32,
    pub(super) timer_ms: u32,
}
impl StinkyAi {
    pub(super) fn new() -> Self {
        Self {
            waypoint: 0,
            timer_ms: 21_000,
        }
    }
}

impl Map {
    fn stinky_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut StinkyAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Stinky(s)) => Some(s),
            _ => None,
        }
    }

    /// `JustRespawned` (`:461-466`): mirror + 21000 (base rides the
    /// framework).
    pub(crate) fn stinky_just_respawned(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.stinky_state_mut(guid) {
            s.waypoint = 0;
            s.timer_ms = 21_000;
        }
    }

    /// `WaypointReached` (`:471-508`).
    pub(crate) fn stinky_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        if let Some(s) = self.stinky_state_mut(guid) {
            s.waypoint = point;
        }
        match point {
            0 => self.do_script_text(STINKY_SAY_START, guid, None, -1),
            4 => self.do_script_text(STINKY_SAY_0, guid, None, -1),
            8 => self.do_script_text(STINKY_SAY_1, guid, None, -1),
            16 => {
                if let Some(s) = self.stinky_state_mut(guid) {
                    s.timer_ms = 4000;
                }
                if let Some(plant) =
                    self.nearest_gameobject_with_entry(guid, STINKY_GO_BOGBEAN, STINKY_PLANT_SEARCH)
                {
                    // `!pGo->isSpawned()` → `Respawn()`; the helper
                    // no-ops on spawned GOs, matching the guard.
                    self.do_respawn_gameobject(plant, 0);
                }
            }
            18 => {
                // `UNIT_STAND_STATE_KNEEL` (`UnitDefines.h:110`).
                const STAND_STATE_KNEEL: u8 = 8;
                if let Some(s) = self.stinky_state_mut(guid) {
                    s.timer_ms = 2000;
                }
                self.set_stand_state(guid, STAND_STATE_KNEEL);
            }
            24 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(STINKY_SAY_END, guid, Some(player), -1);
                    let pos = self.unit_position(guid).unwrap_or_default();
                    if self.kal_player_quest_status(player, STINKY_QUEST_A)
                        == STINKY_QUEST_INCOMPLETE
                    {
                        self.group_event_happens(player, STINKY_QUEST_A, pos);
                    } else if self.kal_player_quest_status(player, STINKY_QUEST_H)
                        == STINKY_QUEST_INCOMPLETE
                    {
                        self.group_event_happens(player, STINKY_QUEST_H, pos);
                    }
                }
            }
            _ => {}
        }
    }

    /// `Aggro` (`:510-524`): 1-in-3 yell, side depends on waypoint.
    pub(crate) fn stinky_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.rng.urand(0, 2) != 0 {
            return;
        }
        let waypoint = self.stinky_state_mut(guid).map_or(0, |s| s.waypoint);
        if waypoint < 15 {
            self.do_script_text(STINKY_SAY_AGGRO_1, guid, Some(who), -1);
        } else {
            self.do_script_text(STINKY_SAY_AGGRO_2, guid, Some(who), -1);
        }
    }

    /// `UpdateAI` plant/kneel machine (`:526-570`): runs while the
    /// escort has no victim and the timer is armed (`< 20000`).
    pub(crate) fn stinky_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.current_victim(guid).is_some() {
            return;
        }
        let (waypoint, timer) = self
            .stinky_state_mut(guid)
            .map_or((0, 21_000), |s| (s.waypoint, s.timer_ms));
        if timer >= 20_000 {
            return;
        }
        match waypoint {
            16 => {
                if timer < diff_ms {
                    if let Some(player) = self.escort_player(guid) {
                        self.do_script_text(STINKY_SAY_3, guid, Some(player), -1);
                    }
                    if let Some(s) = self.stinky_state_mut(guid) {
                        s.timer_ms = 21_000;
                    }
                } else {
                    // Crossing 1000 on the way down plays `SAY_IGNATZ_2`.
                    if timer >= 1000 && timer < 1000 + diff_ms {
                        self.do_script_text(STINKY_SAY_2, guid, None, -1);
                    }
                    if let Some(s) = self.stinky_state_mut(guid) {
                        s.timer_ms -= diff_ms;
                    }
                }
            }
            18 => {
                if timer < diff_ms {
                    self.do_script_text(STINKY_SAY_4, guid, None, -1);
                    if let Some(s) = self.stinky_state_mut(guid) {
                        s.timer_ms = 21_000;
                    }
                } else {
                    // Crossing 1000 on the way down despawns the plant
                    // and stands Stinky back up.
                    if timer >= 1000 && timer < 1000 + diff_ms {
                        if let Some(plant) = self.nearest_gameobject_with_entry(
                            guid,
                            STINKY_GO_BOGBEAN,
                            STINKY_PLANT_GRAB,
                        ) {
                            self.despawn_gameobject_now(plant);
                        }
                        self.set_stand_state(guid, STAND_STATE_STAND);
                    }
                    if let Some(s) = self.stinky_state_mut(guid) {
                        s.timer_ms -= diff_ms;
                    }
                }
            }
            _ => {}
        }
    }
}

/// `npc_arei` (`felwood.cpp:297-317`).
pub(crate) const AREI_QUEST_ANCIENT_SPIRIT: u32 = 4261;
// `SAY_START` (5004) lives in the `script_hooks` accept arm.
pub(crate) const AREI_SAY_ATTACK_IRON: i32 = 5474;
pub(crate) const AREI_SAY_ATTACK_HORROR: i32 = 5005;
pub(crate) const AREI_SAY_EXIT_WOODS: i32 = 5473;
pub(crate) const AREI_SAY_CLEAR_PATH: i32 = 5008;
pub(crate) const AREI_SAY_ASHENVALE: i32 = 5023;
pub(crate) const AREI_SAY_TRANSFORM: i32 = 5026;
pub(crate) const AREI_SAY_LIFT_CURSE: i32 = 5029;
pub(crate) const AREI_SAY_COMPLETE: i32 = 5036;
pub(crate) const AREI_SPELL_WITHER_STRIKE: u32 = 5337;
pub(crate) const AREI_SPELL_TRANSFORM: u32 = 14888;
pub(crate) const AREI_NPC_STOMPER: u32 = 7139;
pub(crate) const AREI_NPC_WANDERER: u32 = 7138;
pub(crate) const AREI_NPC_HORROR: u32 = 7132;
// `FACTION_ESCORT_A_NEUTRAL_PASSIVE` (10) lives in the accept arm.
/// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT` (`ObjectDefines.h`).
pub(crate) const AREI_TEMPSUMMON_OUT_OF_COMBAT: u32 = 4;
pub(crate) const AREI_AMBUSH: [[f32; 4]; 3] = [
    [6573.321, -1195.213, 442.489, 0.0],
    [6_573.24, -1213.475, 443.643, 0.0],
    [6583.354, -1209.811, 444.769, 0.0],
];

/// `npc_areiAI` state (`:328-337`): wither timer, one-shot aggro
/// latches, dialogue machine, live-add list. `Reset` re-arms the
/// timer and, while not escorting, parks the dialogue at 6 (`:347`).
pub(crate) struct AreiAi {
    pub(super) wither_ms: u32,
    pub(super) aggro_iron: bool,
    pub(super) aggro_horror: bool,
    pub(super) dialogue_step: u16,
    pub(super) dialogue_ms: u32,
    pub(super) summons: Vec<ObjectGuid>,
}
impl AreiAi {
    pub(super) fn new() -> Self {
        Self {
            wither_ms: 1000,
            aggro_iron: false,
            aggro_horror: false,
            dialogue_step: 6,
            dialogue_ms: 4000,
            summons: Vec::new(),
        }
    }
}

impl Map {
    fn arei_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AreiAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Arei(s)) => Some(s),
            _ => None,
        }
    }

    /// `Reset` (`:339-347`).
    pub(crate) fn arei_reset(&mut self, guid: ObjectGuid) {
        let escorting = self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING);
        let wither = self.rng.urand(1000, 4000);
        if let Some(s) = self.arei_state_mut(guid) {
            s.wither_ms = wither;
            if !escorting {
                s.dialogue_step = 6;
                s.dialogue_ms = 4000;
            }
        }
    }

    /// `Aggro` (`:349-362`): one-shot per attacker family.
    pub(crate) fn arei_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let entry = self.creature(who).map_or(0, |c| c.info.entry);
        if (entry == AREI_NPC_WANDERER || entry == AREI_NPC_STOMPER)
            && self.arei_state_mut(guid).is_none_or(|s| !s.aggro_iron)
        {
            self.do_script_text(AREI_SAY_ATTACK_IRON, guid, None, -1);
            if let Some(s) = self.arei_state_mut(guid) {
                s.aggro_iron = true;
            }
        } else if entry == AREI_NPC_HORROR
            && self.arei_state_mut(guid).is_none_or(|s| !s.aggro_horror)
        {
            if let Some(player) = self.escort_player(guid) {
                self.do_script_text(AREI_SAY_ATTACK_HORROR, guid, Some(player), -1);
            }
            if let Some(s) = self.arei_state_mut(guid) {
                s.aggro_horror = true;
            }
        }
    }

    /// `Dialogue` (`:363-404`); `GetSpeakerByEntry` (`:442-448`) only
    /// ever resolves Arei himself, so the speaker is direct.
    fn arei_dialogue(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (step, timer) = self
            .arei_state_mut(guid)
            .map_or((99, 0), |s| (s.dialogue_step, s.dialogue_ms));
        if step > 5 {
            return;
        }
        if timer >= diff_ms {
            if let Some(s) = self.arei_state_mut(guid) {
                s.dialogue_ms -= diff_ms;
            }
            return;
        }
        match step {
            1 => {
                let mut cast_ok = false;
                if let Some(victim) = self.current_victim(guid) {
                    cast_ok = self.do_cast_spell_if_can(
                        guid,
                        AREI_SPELL_WITHER_STRIKE,
                        CastTarget::Unit(victim),
                    );
                }
                if cast_ok {
                    if let Some(player) = self.escort_player(guid) {
                        self.do_script_text(AREI_SAY_ASHENVALE, guid, Some(player), -1);
                    }
                    if let Some(s) = self.arei_state_mut(guid) {
                        s.dialogue_ms = 3000;
                    }
                }
            }
            2 => {
                self.do_script_text(AREI_SAY_TRANSFORM, guid, None, -1);
                if let Some(s) = self.arei_state_mut(guid) {
                    s.dialogue_ms = 7000;
                }
            }
            3 => {
                if self.do_cast_spell_if_can(guid, AREI_SPELL_TRANSFORM, CastTarget::SelfCast) {
                    if let Some(player) = self.escort_player(guid) {
                        self.do_script_text(AREI_SAY_LIFT_CURSE, guid, Some(player), -1);
                    }
                }
                if let Some(s) = self.arei_state_mut(guid) {
                    s.dialogue_ms = 5000;
                }
            }
            4 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(AREI_SAY_COMPLETE, guid, Some(player), -1);
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, AREI_QUEST_ANCIENT_SPIRIT, pos);
                    self.escort_set_paused(guid, false);
                }
            }
            _ => {}
        }
        if let Some(s) = self.arei_state_mut(guid) {
            s.dialogue_step += 1;
        }
    }

    /// `JustSummoned` (`:405-417`): stomper's yell falls through to
    /// the wanderer arm (attack Arei + track).
    pub(crate) fn arei_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        let entry = self.creature(created).map_or(0, |c| c.info.entry);
        if entry == AREI_NPC_STOMPER {
            self.do_script_text(AREI_SAY_EXIT_WOODS, summoner, Some(created), -1);
        }
        if entry == AREI_NPC_STOMPER || entry == AREI_NPC_WANDERER {
            self.attack_start(created, summoner);
            if let Some(s) = self.arei_state_mut(summoner) {
                s.summons.push(created);
            }
        }
    }

    /// `SummonedCreatureJustDied` (`:419-427`): last add down opens
    /// the dialogue at step 1.
    pub(crate) fn arei_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        let entry = self.creature(victim).map_or(0, |c| c.info.entry);
        if entry != AREI_NPC_STOMPER && entry != AREI_NPC_WANDERER {
            return;
        }
        let empty = match self.arei_state_mut(guid) {
            Some(s) => {
                s.summons.retain(|g| *g != victim);
                s.summons.is_empty()
            }
            None => return,
        };
        if empty {
            if let Some(s) = self.arei_state_mut(guid) {
                s.dialogue_step = 1;
            }
        }
    }

    /// `WaypointReached` (`:429-440`): WP36 ambush + pause.
    pub(crate) fn arei_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        if point == 36 {
            self.escort_set_paused(guid, true);
            for (i, p) in AREI_AMBUSH.iter().enumerate() {
                let entry = if i == 0 {
                    AREI_NPC_STOMPER
                } else {
                    AREI_NPC_WANDERER
                };
                self.summon_creature(
                    entry,
                    Position::new(p[0], p[1], p[2], p[3]),
                    guid,
                    AREI_TEMPSUMMON_OUT_OF_COMBAT,
                    60_000,
                );
            }
            self.do_script_text(AREI_SAY_CLEAR_PATH, guid, None, -1);
        }
    }

    /// `UpdateAI` (`:450-466`): dialogue + wither-strike recast; melee
    /// rides the generic AI.
    pub(crate) fn arei_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.arei_dialogue(guid, diff_ms);
        let Some(victim) = self.current_victim(guid) else {
            return;
        };
        let due = match self.arei_state_mut(guid) {
            Some(s) => {
                if s.wither_ms < diff_ms {
                    true
                } else {
                    s.wither_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if due
            && self.do_cast_spell_if_can(guid, AREI_SPELL_WITHER_STRIKE, CastTarget::Unit(victim))
        {
            let wither = self.rng.urand(3000, 6000);
            if let Some(s) = self.arei_state_mut(guid) {
                s.wither_ms = wither;
            }
        }
    }
}

/// `npc_captured_arkonarin` (`felwood.cpp:106-131`).
pub(crate) const ARK_QUEST_RESCUE: u32 = 5203;
pub(crate) const ARK_SAY_ESCORT_START: i32 = 6433;
pub(crate) const ARK_SAY_FIRST_STOP: i32 = 6456;
pub(crate) const ARK_SAY_SECOND_STOP: i32 = 6457;
pub(crate) const ARK_SAY_AGGRO: i32 = 6801;
pub(crate) const ARK_SAY_FOUND_EQUIPMENT: i32 = 6458;
pub(crate) const ARK_SAY_ESCAPE_DEMONS: i32 = 6460;
pub(crate) const ARK_SAY_FRESH_AIR: i32 = 6461;
pub(crate) const ARK_SAY_TREY_BETRAYER: i32 = 6466;
pub(crate) const ARK_SAY_TREY: i32 = 6463;
pub(crate) const ARK_SAY_TREY_ATTACK: i32 = 6802;
pub(crate) const ARK_SAY_COMPLETE: i32 = 6468;
pub(crate) const ARK_SPELL_STRENGTH: u32 = 18163;
pub(crate) const ARK_SPELL_MORTAL_STRIKE: u32 = 16856;
pub(crate) const ARK_SPELL_CLEAVE: u32 = 15496;
pub(crate) const ARK_NPC_LEGIONNAIRE: u32 = 9862;
pub(crate) const ARK_NPC_TREY: u32 = 11141;
pub(crate) const ARK_NPC_ARO_NARIN: u32 = 11018;
pub(crate) const ARK_GO_CHEST: u32 = 176_225;
pub(crate) const ARK_FACTION_ACTIVE: u32 = 495;
pub(crate) const ARK_CHEST_RADIUS: f32 = 5.0;
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (`ObjectDefines.h:61`);
/// 2 minutes (`2 * MINUTE * IN_MILLISECONDS`).
pub(crate) const ARK_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;
pub(crate) const ARK_LEGIONNAIRE_SPOTS: [[f32; 4]; 3] = [
    [5082.068, -490.084, 296.856, 5.15],
    [5084.135, -489.187, 296.832, 5.15],
    [5085.676, -488.518, 296.824, 5.15],
];
pub(crate) const ARK_TREY_SPOT: [f32; 4] = [4844.839, -395.763, 350.603, 6.25];
/// `EMOTE_ONESHOT_KNEEL` (`SharedDefines.h:485`).
pub(crate) const ARK_EMOTE_KNEEL: u32 = 16;

/// `npc_captured_arkonarinAI` state (`:137-142`).
pub(crate) struct ArkonarinAi {
    pub(super) trey: ObjectGuid,
    pub(super) can_attack: bool,
    pub(super) mortal_ms: u32,
    pub(super) cleave_ms: u32,
}
impl ArkonarinAi {
    pub(super) fn new() -> Self {
        Self {
            trey: ObjectGuid::EMPTY,
            can_attack: false,
            mortal_ms: 0,
            cleave_ms: 0,
        }
    }
}

impl Map {
    fn arkonarin_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ArkonarinAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Arkonarin(s)) => Some(s),
            _ => None,
        }
    }

    /// `Reset` (`:144-151`): timers re-roll every reset; the attack
    /// latch only clears while not escorting.
    pub(crate) fn arkonarin_reset(&mut self, guid: ObjectGuid) {
        let mortal = self.rng.urand(5000, 7000);
        let cleave = self.rng.urand(1000, 4000);
        let escorting = self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING);
        if let Some(s) = self.arkonarin_state_mut(guid) {
            if !escorting {
                s.can_attack = false;
            }
            s.mortal_ms = mortal;
            s.cleave_ms = cleave;
        }
    }

    /// `JustRespawned` (`:153-157`): NPC-immune (base rides the framework).
    pub(crate) fn arkonarin_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `Aggro` (`:159-165`): Trey always yells; others 1-in-4.
    pub(crate) fn arkonarin_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self
            .creature(who)
            .is_some_and(|c| c.info.entry == ARK_NPC_TREY)
        {
            self.do_script_text(ARK_SAY_TREY_ATTACK, guid, None, -1);
        } else if self.rng.urand(0, 99) < 25 {
            self.do_script_text(ARK_SAY_AGGRO, guid, Some(who), -1);
        }
    }

    /// `JustSummoned` (`:167-176`): legionnaires attack Arkonarin,
    /// Trey's betrayal yell + guid capture.
    pub(crate) fn arkonarin_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        match self.creature(created).map_or(0, |c| c.info.entry) {
            ARK_NPC_LEGIONNAIRE => self.attack_start(created, summoner),
            ARK_NPC_TREY => {
                self.do_script_text(ARK_SAY_TREY_BETRAYER, created, None, -1);
                if let Some(s) = self.arkonarin_state_mut(summoner) {
                    s.trey = created;
                }
            }
            _ => {}
        }
    }

    /// `WaypointReached` (`:178-242`).
    #[allow(clippy::too_many_lines)] // waypoint transcription
    pub(crate) fn arkonarin_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            0 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(ARK_SAY_ESCORT_START, guid, Some(player), -1);
                }
            }
            14 => self.do_script_text(ARK_SAY_FIRST_STOP, guid, None, -1),
            34 => {
                self.do_script_text(ARK_SAY_SECOND_STOP, guid, None, -1);
                // `SetRun()` (`:191`).
                self.set_walk(guid, false);
            }
            38 => {
                if let Some(chest) =
                    self.nearest_gameobject_with_entry(guid, ARK_GO_CHEST, ARK_CHEST_RADIUS)
                {
                    // `pChest->Use(m_creature)` (`:195`).
                    self.go_use_direct(guid, chest);
                }
                self.handle_emote_command(guid, ARK_EMOTE_KNEEL);
            }
            39 => {
                let _ = self.do_cast_spell_if_can(guid, ARK_SPELL_STRENGTH, CastTarget::SelfCast);
            }
            40 => {
                const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
                if let Some(player) = self.escort_player(guid) {
                    self.set_facing_to_object(guid, player);
                }
                if let Some(s) = self.arkonarin_state_mut(guid) {
                    s.can_attack = true;
                }
                self.do_script_text(ARK_SAY_FOUND_EQUIPMENT, guid, None, -1);
                // `UpdateEntry(NPC_ARKO_NARIN)` (`:206`): `InitEntry`
                // never recreates the AI (`Creature.cpp`, verified by
                // brace-matched read — no `AIM_Initialize`/`m_AI`), so
                // the oracle keeps trey/latch/timers. The lane morph
                // drops the AI record (rabid thistle bear precedent,
                // `dummy_scripts.rs:317`), so snapshot and restore it.
                let preserved = self
                    .arkonarin_state_mut(guid)
                    .map(|s| (s.trey, s.mortal_ms, s.cleave_ms));
                self.creature_update_entry(guid, ARK_NPC_ARO_NARIN);
                self.ensure_ai(guid);
                if let Some((trey, mortal, cleave)) = preserved {
                    if let Some(ai) = self.ai.get_mut(&guid) {
                        ai.script = Some(CreatureScriptAi::Arkonarin(ArkonarinAi {
                            trey,
                            can_attack: true,
                            mortal_ms: mortal,
                            cleave_ms: cleave,
                        }));
                    }
                }
                self.set_faction_temporary(guid, ARK_FACTION_ACTIVE, TEMPFACTION_RESTORE_RESPAWN);
                self.object_remove_flag(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    UNIT_FLAG_IMMUNE_TO_NPC,
                );
            }
            41 => {
                self.do_script_text(ARK_SAY_ESCAPE_DEMONS, guid, None, -1);
                for p in ARK_LEGIONNAIRE_SPOTS {
                    self.summon_creature(
                        ARK_NPC_LEGIONNAIRE,
                        Position::new(p[0], p[1], p[2], p[3]),
                        guid,
                        ARK_TEMPSUMMON_TIMED_OR_DEAD,
                        120_000,
                    );
                }
            }
            43 => {
                // `SetRun(false)` (`:217`): walk.
                self.set_walk(guid, true);
            }
            104 => self.do_script_text(ARK_SAY_FRESH_AIR, guid, None, -1),
            105 => {
                let p = ARK_TREY_SPOT;
                self.summon_creature(
                    ARK_NPC_TREY,
                    Position::new(p[0], p[1], p[2], p[3]),
                    guid,
                    ARK_TEMPSUMMON_TIMED_OR_DEAD,
                    120_000,
                );
            }
            106 => self.do_script_text(ARK_SAY_TREY, guid, None, -1),
            107 => {
                let trey = self
                    .arkonarin_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.trey);
                if !trey.is_empty() {
                    // `AttackStart(pTrey)` (`:230`).
                    self.attack_start(guid, trey);
                }
            }
            108 => {
                if let Some(player) = self.escort_player(guid) {
                    self.set_facing_to_object(guid, player);
                }
                self.do_script_text(ARK_SAY_COMPLETE, guid, None, -1);
            }
            109 => {
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, ARK_QUEST_RESCUE, pos);
                }
                // `SetRun()` (`:240`).
                self.set_walk(guid, false);
            }
            _ => {}
        }
    }

    /// `UpdateEscortAI` (`:245-270`): mortal/cleave while the attack
    /// latch holds and a victim exists; melee rides the generic AI.
    pub(crate) fn arkonarin_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.current_victim(guid) else {
            return;
        };
        let can_attack = self.arkonarin_state_mut(guid).is_some_and(|s| s.can_attack);
        if !can_attack {
            return;
        }
        let mortal_due = match self.arkonarin_state_mut(guid) {
            Some(s) => {
                if s.mortal_ms < diff_ms {
                    true
                } else {
                    s.mortal_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if mortal_due
            && self.do_cast_spell_if_can(guid, ARK_SPELL_MORTAL_STRIKE, CastTarget::Unit(victim))
        {
            let mortal = self.rng.urand(7000, 10_000);
            if let Some(s) = self.arkonarin_state_mut(guid) {
                s.mortal_ms = mortal;
            }
        }
        let cleave_due = match self.arkonarin_state_mut(guid) {
            Some(s) => {
                if s.cleave_ms < diff_ms {
                    true
                } else {
                    s.cleave_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if cleave_due && self.do_cast_spell_if_can(guid, ARK_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            let cleave = self.rng.urand(3000, 6000);
            if let Some(s) = self.arkonarin_state_mut(guid) {
                s.cleave_ms = cleave;
            }
        }
    }
}

/// `npc_keeper_remulos` (`moonglade.cpp:30-111` consts).
pub(crate) const REMU_QUEST_NIGHTMARE: u32 = 8736;
pub(crate) const REMU_QUEST_WAKING: u32 = 8447;
pub(crate) const REMU_QUEST_INCOMPLETE: i32 = 3;
pub(crate) const REMU_SPELL_CONJURE_RIFT: u32 = 25813;
pub(crate) const REMU_SPELL_HEALING_TOUCH: u32 = 23381;
pub(crate) const REMU_SPELL_REGROWTH: u32 = 20665;
pub(crate) const REMU_SPELL_REJUVENATION: u32 = 20664;
pub(crate) const REMU_SPELL_STARFIRE: u32 = 21668;
pub(crate) const REMU_SPELL_THROW_OBJECT: u32 = 25004;
pub(crate) const REMU_NPC_ERANIKUS: u32 = 15491;
pub(crate) const REMU_NPC_PHANTASM: u32 = 15629;
pub(crate) const REMU_NPC_MALFURION: u32 = 15362;
pub(crate) const REMU_AURA_HOVER: u32 = 17131;
pub(crate) const REMU_AURA_MALFURION_1: u32 = 10665;
pub(crate) const REMU_AURA_MALFURION_2: u32 = 24999;
pub(crate) const REMU_FACTION_CENARION: u32 = 1254;
pub(crate) const REMU_MAX_SHADOWS: u32 = 4;
pub(crate) const REMU_MAX_SUMMON_TURNS: u32 = 10;
pub(crate) const REMU_POINT_FLIGHT: u32 = 0;
pub(crate) const REMU_POINT_COMBAT: u32 = 1;
pub(crate) const REMU_HEAL_RADIUS: f32 = 100.0;
pub(crate) const REMU_FOLLOW_RANGE: f32 = 200.0;
pub(crate) const REMU_WALK_SPEED: f32 = 2.2;
pub(crate) const REMU_UNIT_FLAG_PVP: u32 = 0x0000_1000;
// Says: intro/taunt/defend/shadows/attack/outro + WL dialogue.
pub(crate) const REMU_SAY_INTRO_1: i32 = 11282;
pub(crate) const REMU_SAY_INTRO_2: i32 = 11283;
pub(crate) const REMU_SAY_INTRO_3: i32 = 11290;
pub(crate) const REMU_SAY_INTRO_4: i32 = 11291;
pub(crate) const REMU_SAY_INTRO_5: i32 = 11292;
pub(crate) const REMU_SAY_ERANIKUS_SPAWN: i32 = 11030;
pub(crate) const REMU_SAY_TAUNT_1: i32 = 11293;
pub(crate) const REMU_SAY_ERANIKUS_TAUNT_2: i32 = 11294;
pub(crate) const REMU_SAY_TAUNT_3: i32 = 11295;
pub(crate) const REMU_SAY_ERANIKUS_TAUNT_4: i32 = 11297;
pub(crate) const REMU_EMOTE_LAUGH: i32 = 11296;
pub(crate) const REMU_EMOTE_ATTACK: i32 = 11298;
/// `EMOTE_ONESHOT_LAND` (`SharedDefines.h:541`).
pub(crate) const REMU_EMOTE_LAND: u32 = 293;
pub(crate) const REMU_SAY_DEFEND_1: i32 = 11300;
pub(crate) const REMU_SAY_DEFEND_2: i32 = 11301;
pub(crate) const REMU_SAY_DEFEND_3: i32 = 11302;
pub(crate) const REMU_SAY_ERANIKUS_SHADOWS: i32 = 11299;
pub(crate) const REMU_SAY_ERANIKUS_ATTACK_1: i32 = 11304;
pub(crate) const REMU_SAY_ERANIKUS_ATTACK_2: i32 = 11305;
pub(crate) const REMU_SAY_OUTRO_1: i32 = 11303;
pub(crate) const REMU_SAY_OUTRO_2: i32 = 11329;
pub(crate) const REMU_SAY_1: i32 = 10866;
pub(crate) const REMU_SAY_2: i32 = 10867;
pub(crate) const REMU_SAY_3: i32 = 10868;
pub(crate) const REMU_SAY_4: i32 = 10870;
pub(crate) const REMU_SAY_5: i32 = 10872;
pub(crate) const REMU_SAY_6: i32 = 10874;
pub(crate) const REMU_SAY_7: i32 = 10877;
pub(crate) const REMU_SAY_8: i32 = 10879;
pub(crate) const REMU_SAY_MALF_1: i32 = 10869;
pub(crate) const REMU_SAY_MALF_2: i32 = 10871;
pub(crate) const REMU_SAY_MALF_3: i32 = 10873;
pub(crate) const REMU_SAY_MALF_4: i32 = 10876;
pub(crate) const REMU_SAY_MALF_5: i32 = 10878;
/// `TEMPSUMMON_*` (`ObjectDefines.h:61-67`).
pub(crate) const REMU_SUMMON_DEAD_DESPAWN: u32 = 7;
pub(crate) const REMU_SUMMON_TIMED_OUT_OF_COMBAT: u32 = 4;
pub(crate) const REMU_SUMMON_TIMED_DESPAWN: u32 = 3;
pub(crate) const REMU_WL_PATH: [[f32; 3]; 6] = [
    [7_828.177_2, -2_246.51, 463.565_98],
    [7_817.906, -2_303.467_5, 456.028_32],
    [7_772.034_7, -2_325.162_4, 454.414_55],
    [7_753.641, -2_305.022, 456.996_15],
    [7_749.482, -2_304.861_3, 455.891_17],
    [7_848.3, -2_216.35, 470.888],
];
pub(crate) const REMU_ERANIKUS_LOCS: [[f32; 4]; 3] = [
    [7881.72, -2651.23, 493.29, 0.40],
    [7929.86, -2574.88, 505.35, 0.0],
    [7912.98, -2568.99, 488.71, 0.0],
];
pub(crate) const REMU_SHADOW_LOCS: [[f32; 3]; 6] = [
    [7832.78, -2604.57, 489.29],
    [7826.68, -2538.46, 489.30],
    [7811.48, -2573.20, 488.49],
    [7888.32, -2566.25, 487.02],
    [7946.12, -2577.10, 489.97],
    [7963.00, -2492.03, 487.84],
];
pub(crate) const REMU_MALFURION_SPOT: [f32; 4] = [7_734.575_7, -2_312.118_7, 452.679_5, 0.068_726];

/// `npc_keeper_remulosAI` state (`:161-185`). The oracle's file-global
/// `m_idQuestActive` (`:156`) is per-escort state here, read from the
/// escort entry (`escort_quest_id`).
pub(crate) struct RemulosAi {
    pub(super) outro_ms: u32,
    pub(super) outro_phase: u8,
    pub(super) summon_count: u32,
    pub(super) eranikus: ObjectGuid,
    pub(super) shade_ms: u32,
    pub(super) heal_ms: u32,
    pub(super) starfire_ms: u32,
    pub(super) first_wave: bool,
    pub(super) transition_ms: u32,
    pub(super) wl_started: bool,
    pub(super) saying_ms: u32,
    pub(super) move_ms: [u32; 5],
    pub(super) cast_ms: u32,
    pub(super) malfurion_ms: u32,
    pub(super) dialogs_ms: [u32; 10],
    pub(super) return_initial: bool,
    pub(super) initial_ms: u32,
    pub(super) quest_complete_ms: u32,
    pub(super) malfurion: ObjectGuid,
}
// NOTE-DROPPED: `m_uiDispawnTimer` / `m_bEventWLFinished` are
// write-only in the oracle (Reset only, `:212-213`) — never read, so
// no lane fields.
impl RemulosAi {
    pub(super) fn new() -> Self {
        Self {
            outro_ms: 0,
            outro_phase: 0,
            summon_count: 0,
            eranikus: ObjectGuid::EMPTY,
            shade_ms: 0,
            heal_ms: 10_000,
            starfire_ms: 25_000,
            first_wave: true,
            transition_ms: 0,
            wl_started: false,
            saying_ms: 0,
            move_ms: [0; 5],
            cast_ms: 0,
            malfurion_ms: 0,
            dialogs_ms: [0; 10],
            return_initial: false,
            initial_ms: 0,
            quest_complete_ms: 0,
            malfurion: ObjectGuid::EMPTY,
        }
    }
}

impl Map {
    fn remulos_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RemulosAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Remulos(s)) => Some(s),
            _ => None,
        }
    }

    /// `Reset` (`:187-222`): full clear while not escorting.
    pub(crate) fn remulos_reset(&mut self, guid: ObjectGuid) {
        if self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        if let Some(s) = self.remulos_state_mut(guid) {
            *s = RemulosAi::new();
        }
    }

    /// Apply a DB aura spell if present (`AddAura`); missing spell
    /// rows are a silent no-op.
    fn remulos_add_aura(&mut self, target: ObjectGuid, spell_id: u32) {
        let entry = self.stores.spells.get(spell_id).cloned();
        if let Some(entry) = entry {
            self.apply_spell_aura(target, &entry, target, None, [None; 3], false, false);
        }
    }

    /// `EnterEvadeMode` (`:225-236`): re-follow the player while the
    /// Nightmare escort runs past the first wave (base evade rides the
    /// dispatcher).
    pub(crate) fn remulos_enter_evade(&mut self, guid: ObjectGuid) {
        if self.escort_quest_id(guid) == REMU_QUEST_NIGHTMARE
            && let Some(s) = self.remulos_state_mut(guid)
            && !s.first_wave
            && let Some(player) = self.escort_player(guid)
            && let Some(ppos) = self.unit_position(player)
            && let Some(me) = self.unit_position(guid)
        {
            let dx = ppos.x - me.x;
            let dy = ppos.y - me.y;
            let dz = ppos.z - me.z;
            if (dx * dx + dy * dy + dz * dz).sqrt() <= REMU_FOLLOW_RANGE {
                self.creature_move_follow(
                    guid,
                    player,
                    crate::pets::PET_FOLLOW_DIST,
                    crate::pets::PET_FOLLOW_ANGLE,
                );
            }
        }
    }

    /// `JustSummoned` (`:238-261`).
    pub(crate) fn remulos_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        match self.creature(created).map_or(0, |c| c.info.entry) {
            REMU_NPC_ERANIKUS => {
                // `UNIT_FLAG_SPAWNING` (`UnitDefines.h:542`).
                const UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
                if let Some(s) = self.remulos_state_mut(summoner) {
                    s.eranikus = created;
                }
                // Hover + fly + opening glide (`:245-247`); `SetFly`
                // is a movement flag with no lane bit, so the glide
                // `MovePoint` below is the observable arm.
                self.remulos_add_aura(created, REMU_AURA_HOVER);
                if let Some(p) = REMU_ERANIKUS_LOCS.first() {
                    self.teleport_creature_in_map(created, Position::new(p[0], p[1], p[2], p[3]));
                }
                self.object_add_flag(
                    created,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    UNIT_FLAG_SPAWNING,
                );
                // `SetRespawnDelay(DAY)` has no lane setter (S12 GO
                // entity owns respawn timing); the 600s summon expiry
                // from `dm_conjure_rift` governs instead.
            }
            REMU_NPC_PHANTASM => {
                self.attack_start(created, summoner);
            }
            REMU_NPC_MALFURION => {
                if let Some(s) = self.remulos_state_mut(summoner) {
                    s.malfurion = created;
                }
                self.remulos_add_aura(created, REMU_AURA_MALFURION_1);
                self.remulos_add_aura(created, REMU_AURA_MALFURION_2);
            }
            _ => {}
        }
    }

    /// `SummonedMovementInform` (`:263-285`): Eranikus flight/combat
    /// arrivals face him down and start the transition timer.
    pub(crate) fn remulos_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        summoned: ObjectGuid,
        point_id: u32,
    ) {
        if self.escort_quest_id(guid) != REMU_QUEST_NIGHTMARE {
            return;
        }
        if self.creature(summoned).map_or(0, |c| c.info.entry) != REMU_NPC_ERANIKUS {
            return;
        }
        match point_id {
            REMU_POINT_FLIGHT => self.set_facing_to_object(summoned, guid),
            REMU_POINT_COMBAT => {
                self.set_walk(summoned, false);
                self.handle_emote_command(summoned, REMU_EMOTE_LAND);
                self.do_script_text(REMU_SAY_ERANIKUS_ATTACK_2, summoned, None, -1);
                if let Some(s) = self.remulos_state_mut(guid) {
                    s.transition_ms = 1000;
                }
            }
            _ => {}
        }
    }

    /// `JustDied` (`:287-310`): fail the active quest, settle Eranikus
    /// (evade), clear the `PvP` flag.
    pub(crate) fn remulos_just_died(&mut self, guid: ObjectGuid) {
        let quest = self.escort_quest_id(guid);
        if quest == REMU_QUEST_NIGHTMARE || quest == REMU_QUEST_WAKING {
            if let Some(player) = self.escort_player(guid) {
                self.fail_quest(player, quest);
            }
            if quest == REMU_QUEST_NIGHTMARE {
                let eranikus = self
                    .remulos_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.eranikus);
                if !eranikus.is_empty() {
                    self.enter_evade_mode(eranikus);
                }
            }
        }
        self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            REMU_UNIT_FLAG_PVP,
        );
    }

    /// Nightmare `WaypointReached` chain (`:314-403`).
    #[allow(clippy::too_many_lines)] // waypoint transcription
    pub(crate) fn remulos_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        if self.escort_quest_id(guid) != REMU_QUEST_NIGHTMARE {
            return;
        }
        let eranikus = self
            .remulos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.eranikus);
        match point {
            0 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(REMU_SAY_INTRO_1, guid, Some(player), -1);
                }
                self.object_add_flag(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    REMU_UNIT_FLAG_PVP,
                );
                self.set_speed_rate(guid, mangos_entities::unit::MOVE_WALK, REMU_WALK_SPEED);
                self.set_walk(guid, true);
            }
            1 => {
                self.set_faction_template_id(guid, REMU_FACTION_CENARION);
                self.do_script_text(REMU_SAY_INTRO_2, guid, None, -1);
            }
            13 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(REMU_SAY_INTRO_3, guid, Some(player), -1);
                }
            }
            14 => self.do_script_text(REMU_SAY_INTRO_4, guid, None, -1),
            15 => self.do_script_text(REMU_SAY_INTRO_5, guid, None, -1),
            16 => {
                let _ =
                    self.do_cast_spell_if_can(guid, REMU_SPELL_CONJURE_RIFT, CastTarget::SelfCast);
            }
            17 => {
                if !eranikus.is_empty() {
                    self.do_script_text(REMU_SAY_ERANIKUS_SPAWN, eranikus, None, -1);
                }
            }
            18 => self.do_script_text(REMU_SAY_TAUNT_1, guid, None, -1),
            19 => {
                if !eranikus.is_empty() {
                    self.do_script_text(REMU_EMOTE_LAUGH, eranikus, None, -1);
                }
            }
            20 => {
                if !eranikus.is_empty() {
                    self.do_script_text(REMU_SAY_ERANIKUS_TAUNT_2, eranikus, None, -1);
                }
            }
            21 => self.do_script_text(REMU_SAY_TAUNT_3, guid, None, -1),
            22 => {
                if !eranikus.is_empty() {
                    self.do_script_text(REMU_SAY_ERANIKUS_TAUNT_4, eranikus, None, -1);
                }
            }
            23 => {
                if !eranikus.is_empty() {
                    self.do_script_text(REMU_EMOTE_ATTACK, eranikus, None, -1);
                }
            }
            24 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(REMU_SAY_DEFEND_1, guid, Some(player), -1);
                }
                if !eranikus.is_empty() {
                    if let Some(p) = REMU_ERANIKUS_LOCS.get(1) {
                        self.creature_move_point(
                            eranikus,
                            REMU_POINT_FLIGHT,
                            Position::new(p[0], p[1], p[2], p[3]),
                            MOVE_PATHFINDING,
                            0.0,
                            0.0,
                        );
                    }
                }
            }
            28 => {
                self.do_script_text(REMU_SAY_DEFEND_2, guid, None, -1);
                if !eranikus.is_empty() {
                    self.set_facing_to_object(guid, eranikus);
                    self.set_facing_to_object(eranikus, guid);
                }
            }
            29 => {
                if !eranikus.is_empty() {
                    self.do_script_text(REMU_SAY_ERANIKUS_SHADOWS, eranikus, None, -1);
                }
            }
            30 => {
                self.do_script_text(REMU_SAY_DEFEND_3, guid, None, -1);
                self.escort_set_paused(guid, true);
                if let Some(s) = self.remulos_state_mut(guid) {
                    s.shade_ms = 5000;
                }
                if !eranikus.is_empty() {
                    self.set_facing_to_object(guid, eranikus);
                }
            }
            31 => self.escort_set_paused(guid, true),
            _ => {}
        }
    }

    /// `DoHandleOutro` (`:407-416`): quest credit + outro timer.
    pub(crate) fn remulos_handle_outro(&mut self, guid: ObjectGuid, target: ObjectGuid) {
        if let Some(player) = self.escort_player(guid) {
            let pos = self.unit_position(target).unwrap_or_default();
            self.group_event_happens(player, REMU_QUEST_NIGHTMARE, pos);
        }
        self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            REMU_UNIT_FLAG_PVP,
        );
        if let Some(s) = self.remulos_state_mut(guid) {
            s.outro_ms = 3000;
        }
    }

    /// Nightmare `UpdateEscortAI` (`:418-584`): outro, shade waves,
    /// transition, heal/starfire; melee rides the generic AI.
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(crate) fn remulos_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.escort_quest_id(guid) != REMU_QUEST_NIGHTMARE {
            return;
        }
        // Outro (`:422-448`).
        let outro_due = match self.remulos_state_mut(guid) {
            Some(s) => {
                if s.outro_ms == 0 {
                    false
                } else if s.outro_ms < diff_ms {
                    true
                } else {
                    s.outro_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if outro_due {
            let phase = self.remulos_state_mut(guid).map_or(0, |s| s.outro_phase);
            if phase == 0 {
                self.do_script_text(REMU_SAY_OUTRO_1, guid, None, -1);
                if let Some(s) = self.remulos_state_mut(guid) {
                    s.outro_ms = 3000;
                }
            } else {
                self.do_script_text(REMU_SAY_OUTRO_2, guid, None, -1);
                // Commented `ForcedDespawn(3000)` stays dropped;
                // `NearTeleportTo(home)` + `ForcedDespawn()` land
                // (`:439-440`).
                if let Some(home) = self.creature(guid).map(|c| c.home_position) {
                    self.teleport_creature_in_map(guid, home);
                }
                self.disappear_and_die(guid);
                if let Some(s) = self.remulos_state_mut(guid) {
                    s.outro_ms = 0;
                }
            }
            if let Some(s) = self.remulos_state_mut(guid) {
                s.outro_phase += 1;
            }
        }
        // Shade waves (`:450-526`).
        let shade_due = match self.remulos_state_mut(guid) {
            Some(s) => {
                if s.shade_ms == 0 {
                    false
                } else if s.shade_ms < diff_ms {
                    true
                } else {
                    s.shade_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if shade_due {
            self.remulos_shade_wave(guid);
        }
        // Transition (`:528-543`).
        let transition_due = match self.remulos_state_mut(guid) {
            Some(s) => {
                if s.transition_ms == 0 {
                    false
                } else if s.transition_ms < diff_ms {
                    true
                } else {
                    s.transition_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if transition_due {
            const UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
            let eranikus = self
                .remulos_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.eranikus);
            if !eranikus.is_empty() {
                if let Some(s) = self.remulos_state_mut(guid) {
                    s.transition_ms = 0;
                }
                self.set_walk(eranikus, true);
                self.object_remove_flag(
                    eranikus,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    UNIT_FLAG_SPAWNING,
                );
                self.attack_start(eranikus, guid);
            }
        }
        // Combat gate (`:546-547`).
        if self.current_victim(guid).is_none() {
            return;
        }
        // Heal rotation (`:549-570`): lowest-hp friendly in 100,
        // always re-arms 10000.
        let heal_due = match self.remulos_state_mut(guid) {
            Some(s) => {
                if s.heal_ms < diff_ms {
                    true
                } else {
                    s.heal_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if heal_due {
            if let Some(target) = self.lowest_hp_friendly(guid, REMU_HEAL_RADIUS, 0, None) {
                match self.rng.urand(0, 2) {
                    0 => {
                        let _ = self.do_cast_spell_if_can(
                            guid,
                            REMU_SPELL_HEALING_TOUCH,
                            CastTarget::Unit(target),
                        );
                    }
                    1 => {
                        let _ = self.do_cast_spell_if_can(
                            guid,
                            REMU_SPELL_REJUVENATION,
                            CastTarget::Unit(target),
                        );
                    }
                    _ => {
                        let _ = self.do_cast_spell_if_can(
                            guid,
                            REMU_SPELL_REGROWTH,
                            CastTarget::Unit(target),
                        );
                    }
                }
            }
            if let Some(s) = self.remulos_state_mut(guid) {
                s.heal_ms = 10_000;
            }
        }
        // Starfire (`:571-580`): random target, CAST_OK re-arms 20000.
        let star_due = match self.remulos_state_mut(guid) {
            Some(s) => {
                if s.starfire_ms < diff_ms {
                    true
                } else {
                    s.starfire_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if star_due {
            const ATTACKING_TARGET_RANDOM: u32 = 0;
            if let Some(target) = self.select_attacking_target(guid, ATTACKING_TARGET_RANDOM, 0, 0)
                && self.do_cast_spell_if_can(guid, REMU_SPELL_STARFIRE, CastTarget::Unit(target))
                && let Some(s) = self.remulos_state_mut(guid)
            {
                s.starfire_ms = 20_000;
            }
        }
    }

    /// Shade wave tick (`:453-525`).
    fn remulos_shade_wave(&mut self, guid: ObjectGuid) {
        let first_wave = self.remulos_state_mut(guid).is_some_and(|s| s.first_wave);
        let eranikus = self
            .remulos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.eranikus);
        if first_wave {
            // First wave: 4 inside-the-house shades, dead-despawn.
            for p in REMU_SHADOW_LOCS.iter().take(REMU_MAX_SHADOWS as usize) {
                self.summon_creature(
                    REMU_NPC_PHANTASM,
                    Position::new(p[0], p[1], p[2], 0.0),
                    guid,
                    REMU_SUMMON_DEAD_DESPAWN,
                    0,
                );
            }
            if !eranikus.is_empty() {
                self.do_script_text(REMU_SAY_ERANIKUS_ATTACK_1, eranikus, None, -1);
            }
            if let Some(s) = self.remulos_state_mut(guid) {
                s.summon_count += 1;
                s.first_wave = false;
            }
            self.escort_set_paused(guid, false);
        }
        let summon_count = self.remulos_state_mut(guid).map_or(0, |s| s.summon_count);
        if summon_count < REMU_MAX_SUMMON_TURNS {
            let n = self.rng.urand(3, REMU_MAX_SHADOWS);
            if summon_count % 2 == 0 {
                if let Some(player) = self.escort_player(guid) {
                    if let Some(ppos) = self.unit_position(player) {
                        for _ in 0..n {
                            // `+ 2` Z (`:493`).
                            if let Some(p) = self.random_point(
                                Position::new(ppos.x, ppos.y, ppos.z + 2.0, 0.0),
                                20.0,
                            ) {
                                self.summon_creature(
                                    REMU_NPC_PHANTASM,
                                    Position::new(p.x, p.y, p.z, 0.0),
                                    guid,
                                    REMU_SUMMON_TIMED_OUT_OF_COMBAT,
                                    30_000,
                                );
                            }
                        }
                    }
                }
            } else {
                let spot = self.rng.urand(3, 5) as usize;
                if let Some(base) = REMU_SHADOW_LOCS.get(spot) {
                    for _ in 0..n {
                        if let Some(p) =
                            self.random_point(Position::new(base[0], base[1], base[2], 0.0), 10.0)
                        {
                            self.summon_creature(
                                REMU_NPC_PHANTASM,
                                Position::new(p.x, p.y, p.z, 0.0),
                                guid,
                                REMU_SUMMON_TIMED_OUT_OF_COMBAT,
                                50_000,
                            );
                        }
                    }
                }
            }
            if let Some(s) = self.remulos_state_mut(guid) {
                s.summon_count += 1;
            }
        }
        let summon_count = self.remulos_state_mut(guid).map_or(0, |s| s.summon_count);
        if summon_count == REMU_MAX_SUMMON_TURNS {
            if let Some(s) = self.remulos_state_mut(guid) {
                s.shade_ms = 0;
            }
            if !eranikus.is_empty() {
                if let Some(p) = REMU_ERANIKUS_LOCS.get(2) {
                    self.creature_move_point(
                        eranikus,
                        REMU_POINT_COMBAT,
                        Position::new(p[0], p[1], p[2], p[3]),
                        MOVE_PATHFINDING,
                        0.0,
                        0.0,
                    );
                }
                self.remove_auras_by_caster_spell(eranikus, REMU_AURA_HOVER, eranikus);
            }
        } else {
            let shade = self.rng.urand(20_000, 30_000);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.shade_ms = shade;
            }
        }
    }

    /// Waking Legends `UpdateAI` (`:586-890`): the move/say/cast
    /// dialogue machine. Steps 0-4 walk the lake path; step 5 is the
    /// Malfurion dialogue chain; the tail teleports home, credits the
    /// quest, and respawns.
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(crate) fn remulos_wl_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.escort_quest_id(guid) != REMU_QUEST_WAKING {
            return;
        }
        let Some(player) = self.escort_player(guid) else {
            return;
        };
        if self.kal_player_quest_status(player, REMU_QUEST_WAKING) != REMU_QUEST_INCOMPLETE {
            return;
        }
        let started = self.remulos_state_mut(guid).is_some_and(|s| s.wl_started);
        if !started {
            self.escort_set_paused(guid, true);
            self.do_script_text(REMU_SAY_1, guid, Some(player), -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.saying_ms = 3000;
                s.wl_started = true;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.saying_ms) {
            if let Some(p) = REMU_WL_PATH.first() {
                self.creature_move_point(
                    guid,
                    0,
                    Position::new(p[0], p[1], p[2], 0.0),
                    MOVE_PATHFINDING,
                    0.0,
                    0.0,
                );
            }
            let back = self
                .remulos_state_mut(guid)
                .is_some_and(|s| s.return_initial);
            if !back {
                if let Some(s) = self.remulos_state_mut(guid) {
                    s.move_ms[0] = 7000;
                }
            } else if let Some(s) = self.remulos_state_mut(guid) {
                s.initial_ms = 6000;
            }
            if let Some(s) = self.remulos_state_mut(guid) {
                s.saying_ms = 0;
            }
        }
        for i in 0..4 {
            let fired = self.remulos_tick_once(guid, diff_ms, |s| &mut s.move_ms[i]);
            if !fired {
                continue;
            }
            let back = self
                .remulos_state_mut(guid)
                .is_some_and(|s| s.return_initial);
            let dest_id = (i + 1) as u32;
            if let Some(p) = REMU_WL_PATH.get(i + 1) {
                self.creature_move_point(
                    guid,
                    dest_id,
                    Position::new(p[0], p[1], p[2], 0.0),
                    MOVE_PATHFINDING,
                    0.0,
                    0.0,
                );
            }
            if back {
                let arm: Option<(usize, u32)> = match i {
                    1 => Some((0, 8000)),
                    2 => Some((1, 1000)),
                    // `0` and the default both idle.
                    _ => None,
                };
                if i == 0 {
                    if let Some(s) = self.remulos_state_mut(guid) {
                        s.saying_ms = 7000;
                    }
                } else if let Some((slot, timer)) = arm {
                    if let Some(s) = self.remulos_state_mut(guid) {
                        s.move_ms[slot] = timer;
                    }
                }
            } else {
                let arm = [(1, 9000), (2, 8000), (3, 5000), (4, 4000)][i];
                if let Some(s) = self.remulos_state_mut(guid) {
                    s.move_ms[arm.0] = arm.1;
                }
            }
            if let Some(s) = self.remulos_state_mut(guid) {
                s.move_ms[i] = 0;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.move_ms[4]) {
            self.do_script_text(REMU_SAY_2, guid, Some(player), -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.cast_ms = 7000;
                s.move_ms[4] = 0;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.cast_ms) {
            // `DoCast` (`:692`): unconditional; the if-can gate is the
            // lane's nearest equivalent.
            let _ = self.do_cast_spell_if_can(guid, REMU_SPELL_THROW_OBJECT, CastTarget::SelfCast);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.malfurion_ms = 8000;
                s.cast_ms = 0;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.malfurion_ms) {
            let p = REMU_MALFURION_SPOT;
            self.summon_creature(
                REMU_NPC_MALFURION,
                Position::new(p[0], p[1], p[2], p[3]),
                guid,
                REMU_SUMMON_TIMED_DESPAWN,
                96_000,
            );
            if let Some(s) = self.remulos_state_mut(guid) {
                s.malfurion_ms = 0;
                s.dialogs_ms[0] = 3000;
            }
        }
        // Dialogue chain (`:712-858`), including the oracle's doubled
        // `TabDialogsTimer[5]` check: the first block re-arms `[6]`
        // while the second decrements the same slot each tick and can
        // never fire its `REMU_SAY_6` (`:793-803`).
        self.remulos_wl_dialogs(guid, diff_ms);
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.initial_ms) {
            if let Some(p) = REMU_WL_PATH.get(5) {
                self.creature_move_point(
                    guid,
                    5,
                    Position::new(p[0], p[1], p[2], 0.0),
                    MOVE_PATHFINDING,
                    0.0,
                    0.0,
                );
            }
            if let Some(s) = self.remulos_state_mut(guid) {
                s.initial_ms = 0;
                s.quest_complete_ms = 11_000;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.quest_complete_ms) {
            const UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x0000_0002;
            if let Some(home) = self.creature(guid).map(|c| c.home_position) {
                self.teleport_creature_in_map(guid, home);
            }
            let pos = self.unit_position(guid).unwrap_or_default();
            if self.kal_player_quest_status(player, REMU_QUEST_WAKING) == REMU_QUEST_INCOMPLETE {
                self.group_event_happens(player, REMU_QUEST_WAKING, pos);
            }
            self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                UNIT_NPC_FLAG_QUESTGIVER,
            );
            self.disappear_and_die(guid);
            self.respawn_creature(guid);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.quest_complete_ms = 0;
            }
        }
    }

    /// Single countdown cell: true when it elapses this tick.
    /// A zero cell never fires (every WL cell is armed before use).
    fn remulos_tick_once(
        &mut self,
        guid: ObjectGuid,
        diff_ms: u32,
        cell: impl FnOnce(&mut RemulosAi) -> &mut u32,
    ) -> bool {
        let Some(s) = self.remulos_state_mut(guid) else {
            return false;
        };
        let slot = cell(s);
        if *slot == 0 {
            return false;
        }
        if *slot < diff_ms {
            *slot = 0;
            return true;
        }
        *slot -= diff_ms;
        false
    }

    /// WL dialogue chain (`:712-858`). The oracle checks
    /// `TabDialogsTimer[5]` twice in a row: the first block says
    /// `MALF_3` and clears the slot, so the second block (which would
    /// say `SAY_6`) only double-decrements it and never fires. Both
    /// blocks land verbatim.
    fn remulos_wl_dialogs(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let malfurion = self
            .remulos_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.malfurion);
        let malfurion_live = !malfurion.is_empty() && self.creatures.contains_key(&malfurion);
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[0]) {
            self.do_script_text(REMU_SAY_3, guid, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.dialogs_ms[1] = 3000;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[1]) && malfurion_live {
            self.do_script_text(REMU_SAY_MALF_1, malfurion, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.dialogs_ms[2] = 8000;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[2]) {
            self.do_script_text(REMU_SAY_4, guid, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.dialogs_ms[3] = 13_000;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[3]) && malfurion_live {
            self.do_script_text(REMU_SAY_MALF_2, malfurion, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.dialogs_ms[4] = 16_000;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[4]) {
            self.do_script_text(REMU_SAY_5, guid, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.dialogs_ms[5] = 10_000;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[5]) && malfurion_live {
            self.do_script_text(REMU_SAY_MALF_3, malfurion, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.dialogs_ms[6] = 11_000;
            }
        }
        // Second `[5]` check (`:793-803`): dead while the first fires,
        // double-decrement otherwise.
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[5]) {
            self.do_script_text(REMU_SAY_6, guid, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.dialogs_ms[6] = 15_000;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[6]) && malfurion_live {
            self.do_script_text(REMU_SAY_MALF_4, malfurion, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.dialogs_ms[7] = 21_000;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[7]) && malfurion_live {
            self.do_script_text(REMU_SAY_MALF_5, malfurion, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.dialogs_ms[8] = 12_000;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[8]) {
            self.do_script_text(REMU_SAY_7, guid, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.dialogs_ms[9] = 9000;
            }
        }
        if self.remulos_tick_once(guid, diff_ms, |s| &mut s.dialogs_ms[9]) {
            self.do_script_text(REMU_SAY_8, guid, None, -1);
            if let Some(s) = self.remulos_state_mut(guid) {
                s.return_initial = true;
                s.move_ms[2] = 7000;
            }
        }
    }
}

/// `npc_plains_vision` (`mulgore.cpp:31-56`): playerless self-starting
/// escort with no waypoints; melee rides the generic AI. Quest id 0
/// means no fail arm (framework skips fail on quest 0).
pub(crate) struct PlainsVisionAi {
    pub(super) engaged: bool,
}
impl PlainsVisionAi {
    pub(super) fn new() -> Self {
        Self { engaged: false }
    }
}

impl Map {
    fn plains_vision_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PlainsVisionAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::PlainsVision(s)) => Some(s),
            _ => None,
        }
    }

    /// `UpdateEscortAI` (`:44-54`): first tick starts the escort, then
    /// melee (which rides the generic AI loop).
    pub(crate) fn plains_vision_escort_update(&mut self, guid: ObjectGuid) {
        let engaged = self
            .plains_vision_state_mut(guid)
            .is_some_and(|s| s.engaged);
        if !engaged {
            if let Some(s) = self.plains_vision_state_mut(guid) {
                s.engaged = true;
            }
            // `Start(false, 0, nullptr, false)` (`:47`).
            self.escort_start(guid, false, None, 0, false, false);
        }
    }
}

/// `npc_yehkinya` (`tanaris.cpp:293-301`).
pub(crate) const YEH_SAY_EVENT_2: i32 = 10457;
pub(crate) const YEH_SPELL_TRANSFORM_VISUAL: u32 = 24085;
// `QUEST_HAKKAR` (8181) + `SAY_EVENT_1` (10456) live in the rewarded arm.
pub(crate) const YEH_DISPLAY_TROLL: u32 = 7902;
pub(crate) const YEH_DISPLAY_BAT: u32 = 1336;
pub(crate) const YEH_EQUIPMENT_GOSSIP: u32 = 1315;
pub(crate) const YEH_VIRTUAL_SLOT_0: u16 = 0;
/// `npc_yehkinyaAI` state (`:307-309`).
pub(crate) struct YehkinyaAi {
    pub(super) event_ms: u32,
    pub(super) event_started: bool,
}
impl YehkinyaAi {
    pub(super) fn new() -> Self {
        Self {
            event_ms: 0,
            event_started: false,
        }
    }
}

impl Map {
    fn yehkinya_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut YehkinyaAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Yehkinya(s)) => Some(s),
            _ => None,
        }
    }

    /// Display swap helper (`SetDisplayId`): writes display + native
    /// display, mirroring `creature_update_entry` (`customs.rs:170`).
    fn kal_set_display_id(&mut self, guid: ObjectGuid, display_id: u32) {
        if let Some(u) = self.unit_base_mut(guid) {
            u.values()
                .set_u32(offsets::UNIT_FIELD_DISPLAYID, display_id);
            u.values()
                .set_u32(offsets::UNIT_FIELD_NATIVEDISPLAYID, display_id);
        }
    }

    /// `Reset` (`:311-319`): gossip equipment + troll display, walk,
    /// grounded (`SetFly(false)` is a movement flag with no lane bit).
    pub(crate) fn yehkinya_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.yehkinya_state_mut(guid) {
            s.event_started = false;
            s.event_ms = 0;
        }
        self.set_virtual_item_by_id(guid, YEH_VIRTUAL_SLOT_0, YEH_EQUIPMENT_GOSSIP);
        self.kal_set_display_id(guid, YEH_DISPLAY_TROLL);
        self.set_walk(guid, false);
    }

    /// `WaypointReached` (`:321-338`): point 1 opens the transform event.
    pub(crate) fn yehkinya_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        if point == 1 {
            self.set_walk(guid, false);
            if let Some(s) = self.yehkinya_state_mut(guid) {
                s.event_started = true;
                s.event_ms = 3000;
            }
            self.set_virtual_item_by_id(guid, YEH_VIRTUAL_SLOT_0, 0);
            let _ =
                self.do_cast_spell_if_can(guid, YEH_SPELL_TRANSFORM_VISUAL, CastTarget::SelfCast);
            self.kal_set_display_id(guid, YEH_DISPLAY_BAT);
            self.escort_set_paused(guid, true);
        }
    }

    /// `UpdateEscortAI` (`:340-356`): unpause + say every 15s while
    /// the event runs (the re-arm means the say repeats).
    pub(crate) fn yehkinya_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (started, timer) = self
            .yehkinya_state_mut(guid)
            .map_or((false, 0), |s| (s.event_started, s.event_ms));
        if !started {
            return;
        }
        if timer >= diff_ms {
            if let Some(s) = self.yehkinya_state_mut(guid) {
                s.event_ms -= diff_ms;
            }
            return;
        }
        self.escort_set_paused(guid, false);
        self.do_script_text(YEH_SAY_EVENT_2, guid, None, -1);
        self.set_walk(guid, false);
        if let Some(s) = self.yehkinya_state_mut(guid) {
            s.event_ms = 15_000;
        }
    }
}

/// `npc_gilthares` (`the_barrens.cpp:68-84`).
pub(crate) const GIL_QUEST_FREE: u32 = 898;
pub(crate) const GIL_AREA_MERCHANT_COAST: u32 = 391;
pub(crate) const GIL_SAY_AT_LAST: i32 = 1066;
pub(crate) const GIL_SAY_PROCEED: i32 = 1067;
pub(crate) const GIL_SAY_FREEBOOTERS: i32 = 1068;
pub(crate) const GIL_SAY_AGGRO_1: i32 = 1074;
pub(crate) const GIL_SAY_AGGRO_2: i32 = 1075;
pub(crate) const GIL_SAY_AGGRO_3: i32 = 1072;
pub(crate) const GIL_SAY_AGGRO_4: i32 = 1073;
pub(crate) const GIL_SAY_ALMOST: i32 = 1069;
pub(crate) const GIL_SAY_SWEET: i32 = 1070;
pub(crate) const GIL_SAY_FREED: i32 = 1071;
/// `FACTION_ESCORT_H_NEUTRAL_ACTIVE` (`ScriptMgr.h:99`).
// `FACTION_ESCORT_H_NEUTRAL_ACTIVE` (232) lives in the accept arm.
/// `npc_giltharesAI`: stateless (`SAY_GIL_START` 1065 lives in the
/// `script_hooks` accept arm).
pub(crate) struct GiltharesAi;
impl GiltharesAi {
    pub(super) fn new() -> Self {
        Self
    }
}

impl Map {
    /// `JustRespawned` (`:92-96`): NPC-immune (base rides the framework).
    pub(crate) fn gilthares_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `WaypointReached` (`:98-127`).
    pub(crate) fn gilthares_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        let Some(player) = self.escort_player(guid) else {
            return;
        };
        match point {
            16 => self.do_script_text(GIL_SAY_AT_LAST, guid, Some(player), -1),
            17 => self.do_script_text(GIL_SAY_PROCEED, guid, Some(player), -1),
            18 => self.do_script_text(GIL_SAY_FREEBOOTERS, guid, Some(player), -1),
            37 => self.do_script_text(GIL_SAY_ALMOST, guid, Some(player), -1),
            47 => self.do_script_text(GIL_SAY_SWEET, guid, Some(player), -1),
            53 => {
                self.do_script_text(GIL_SAY_FREED, guid, Some(player), -1);
                let pos = self.unit_position(guid).unwrap_or_default();
                self.group_event_happens(player, GIL_QUEST_FREE, pos);
            }
            _ => {}
        }
    }

    /// `Aggro` (`:129-155`): 1-in-4, non-player attackers in area 391 only.
    pub(crate) fn gilthares_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.rng.urand(0, 3) != 0 {
            return;
        }
        if self.player(who).is_some() {
            return;
        }
        let area = self
            .unit_position(guid)
            .map_or(0, |p| self.zone_and_area_id(p).1);
        if area != GIL_AREA_MERCHANT_COAST {
            return;
        }
        match self.rng.urand(0, 3) {
            0 => self.do_script_text(GIL_SAY_AGGRO_1, guid, Some(who), -1),
            1 => self.do_script_text(GIL_SAY_AGGRO_2, guid, Some(who), -1),
            2 => self.do_script_text(GIL_SAY_AGGRO_3, guid, Some(who), -1),
            _ => self.do_script_text(GIL_SAY_AGGRO_4, guid, Some(who), -1),
        }
    }
}

/// `npc_wizzlecranks_shredder` (`the_barrens.cpp:412-427`).
pub(crate) const WIZ_QUEST_ESCAPE: u32 = 863;
pub(crate) const WIZ_SAY_STARTUP_1: i32 = 1039;
pub(crate) const WIZ_SAY_STARTUP_2: i32 = 1032;
pub(crate) const WIZ_SAY_MERCENARY: i32 = 1040;
pub(crate) const WIZ_SAY_PROGRESS_1: i32 = 1033;
pub(crate) const WIZ_SAY_PROGRESS_2: i32 = 1043;
pub(crate) const WIZ_SAY_PROGRESS_3: i32 = 1041;
pub(crate) const WIZ_SAY_END: i32 = 1044;
// `FACTION_RATCHET` (637) lives in the `script_hooks` accept arm.
pub(crate) const WIZ_NPC_PILOT: u32 = 3451;
pub(crate) const WIZ_NPC_MERCENARY: u32 = 3282;
// `SAY_START` (1031) lives in the `script_hooks` accept arm.
pub(crate) const WIZ_MERC_SPOTS: [[f32; 4]; 2] = [
    [1128.489, -3037.611, 92.701, 1.472],
    [1160.172, -2980.168, 97.313, 3.690],
];
/// `TEMPSUMMON_*` (`ObjectDefines.h:61-67`).
pub(crate) const WIZ_SUMMON_OUT_OF_COMBAT: u32 = 4;
pub(crate) const WIZ_SUMMON_TIMED_DESPAWN: u32 = 3;

/// `npc_wizzlecranks_shredderAI` state (`:429-441`): post-event machine.
/// Fresh state arms timer 1000; `Reset` re-arms while not escorting
/// (and stands a dead shredder back up, `:446-448`).
pub(crate) struct WizzleAi {
    pub(super) armed: bool,
    pub(super) timer_ms: u32,
    pub(super) step: u32,
}
impl WizzleAi {
    pub(super) fn new() -> Self {
        Self {
            armed: false,
            timer_ms: 1000,
            step: 0,
        }
    }
}

impl Map {
    fn wizzle_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut WizzleAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Wizzle(s)) => Some(s),
            _ => None,
        }
    }

    /// `Reset` (`:443-454`).
    pub(crate) fn wizzle_reset(&mut self, guid: ObjectGuid) {
        if self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        // `isDead()` (`:446`): a dead shredder stands back up.
        if self.creature(guid).is_some_and(|c| !c.unit.is_alive()) {
            self.set_stand_state(guid, STAND_STATE_STAND);
        }
        if let Some(s) = self.wizzle_state_mut(guid) {
            s.armed = false;
            s.timer_ms = 1000;
            s.step = 0;
        }
    }

    /// `WaypointReached` (`:456-479`).
    pub(crate) fn wizzle_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            0 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(WIZ_SAY_STARTUP_1, guid, Some(player), -1);
                }
            }
            9 => {
                // `SetRun(false)` (`:465`): walk.
                self.set_walk(guid, true);
            }
            17 => {
                if let Some(merc) = self.summon_creature(
                    WIZ_NPC_MERCENARY,
                    Position::new(
                        WIZ_MERC_SPOTS[0][0],
                        WIZ_MERC_SPOTS[0][1],
                        WIZ_MERC_SPOTS[0][2],
                        WIZ_MERC_SPOTS[0][3],
                    ),
                    guid,
                    WIZ_SUMMON_OUT_OF_COMBAT,
                    120_000,
                ) {
                    self.do_script_text(WIZ_SAY_MERCENARY, merc, None, -1);
                    let p = WIZ_MERC_SPOTS[1];
                    self.summon_creature(
                        WIZ_NPC_MERCENARY,
                        Position::new(p[0], p[1], p[2], p[3]),
                        guid,
                        WIZ_SUMMON_OUT_OF_COMBAT,
                        120_000,
                    );
                }
            }
            24 => {
                if let Some(s) = self.wizzle_state_mut(guid) {
                    s.armed = true;
                }
            }
            _ => {}
        }
    }

    /// `WaypointStart` (`:480-494`).
    pub(crate) fn wizzle_waypoint_start(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            9 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(WIZ_SAY_STARTUP_2, guid, Some(player), -1);
                }
            }
            18 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(WIZ_SAY_PROGRESS_1, guid, Some(player), -1);
                }
                // `SetRun()` (`:491`).
                self.set_walk(guid, false);
            }
            _ => {}
        }
    }

    /// `JustSummoned` (`:496-506`): Pilot Wizz lays the shredder out
    /// (dead + faction restore); mercenaries attack the shredder.
    pub(crate) fn wizzle_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        match self.creature(created).map_or(0, |c| c.info.entry) {
            WIZ_NPC_PILOT => {
                const STAND_STATE_DEAD: u8 = 7;
                self.set_stand_state(summoner, STAND_STATE_DEAD);
                // `RestoreFaction` (`:501`): back to the template
                // faction (the accept set 637 directly, no temp record).
                self.clear_temporary_faction(summoner);
            }
            WIZ_NPC_MERCENARY => self.attack_start(created, summoner),
            _ => {}
        }
    }

    /// `UpdateEscortAI` post-event (`:508-544`): out-of-combat says,
    /// quest credit, Pilot Wizz summon at 0,0,0, home reset.
    pub(crate) fn wizzle_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.current_victim(guid).is_some() {
            return;
        }
        let post = self.wizzle_state_mut(guid).is_some_and(|s| s.armed);
        if !post {
            return;
        }
        let (timer, count) = self
            .wizzle_state_mut(guid)
            .map_or((0, 0), |s| (s.timer_ms, s.step));
        if timer >= diff_ms {
            if let Some(s) = self.wizzle_state_mut(guid) {
                s.timer_ms -= diff_ms;
            }
            return;
        }
        match count {
            0 => self.do_script_text(WIZ_SAY_PROGRESS_2, guid, None, -1),
            1 => self.do_script_text(WIZ_SAY_PROGRESS_3, guid, None, -1),
            2 => self.do_script_text(WIZ_SAY_END, guid, None, -1),
            _ => {
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, WIZ_QUEST_ESCAPE, pos);
                }
                // Literal 0,0,0,0 summon (`:530`).
                self.summon_creature(
                    WIZ_NPC_PILOT,
                    Position::new(0.0, 0.0, 0.0, 0.0),
                    guid,
                    WIZ_SUMMON_TIMED_DESPAWN,
                    180_000,
                );
                // `ResetHomePosition()` (`:535`) restores the DB/summon
                // home (`Creature.cpp:3438-3444`); nothing in the
                // escort alters home, so this is a no-op.
            }
        }
        if let Some(s) = self.wizzle_state_mut(guid) {
            s.step += 1;
            s.timer_ms = 5000;
        }
    }
}

/// `npc_lakota_windsong` (`thousand_needles.cpp:37-55`).
// `SAY_LAKO_START` (5926) lives in the `script_hooks` accept arm.
pub(crate) const LAKOTA_SAY_LOOK_OUT: i32 = 5927;
pub(crate) const LAKOTA_SAY_HERE_COME: i32 = 5928;
pub(crate) const LAKOTA_SAY_MORE: i32 = 5929;
pub(crate) const LAKOTA_SAY_END: i32 = 5930;
pub(crate) const LAKOTA_QUEST_FREE_AT_LAST: u32 = 4904;
pub(crate) const LAKOTA_NPC_GRIM_BANDIT: u32 = 10758;
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (`ObjectDefines.h:61`).
pub(crate) const LAKOTA_SUMMON_TIMED_OR_DEAD: u32 = 1;
pub(crate) const LAKOTA_BANDIT_LOCS: [[f32; 3]; 6] = [
    [-4_905.479_5, -2_062.732_7, 84.352],
    [-4_915.201, -2_073.528_3, 84.733],
    [-4_878.883_3, -1_986.947_9, 91.966],
    [-4_877.504, -1_966.113_4, 91.859],
    [-4_767.985_4, -1_873.169_2, 90.192],
    [-4_788.861_3, -1_888.007_8, 89.888],
];
/// `npc_lakota_windsongAI`: stateless (Reset is empty `:60`;
/// `SAY_LAKO_START` lives in the `script_hooks` accept arm).
pub(crate) struct LakotaAi;
impl LakotaAi {
    pub(super) fn new() -> Self {
        Self
    }
}

impl Map {
    /// `JustRespawned` (`:88-91`): NPC-immune (base rides the framework).
    pub(crate) fn lakota_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `DoSpawnBandits` (`:94-98`): two bandits per ambush id.
    fn lakota_spawn_bandits(&mut self, guid: ObjectGuid, ambush_id: usize) {
        for p in LAKOTA_BANDIT_LOCS.iter().skip(ambush_id).take(2) {
            self.summon_creature(
                LAKOTA_NPC_GRIM_BANDIT,
                Position::new(p[0], p[1], p[2], 0.0),
                guid,
                LAKOTA_SUMMON_TIMED_OR_DEAD,
                20_000,
            );
        }
    }

    /// `WaypointReached` (`:62-86`).
    pub(crate) fn lakota_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            8 => {
                self.do_script_text(LAKOTA_SAY_LOOK_OUT, guid, None, -1);
                self.lakota_spawn_bandits(guid, 0);
            }
            14 => {
                self.do_script_text(LAKOTA_SAY_HERE_COME, guid, None, -1);
                self.lakota_spawn_bandits(guid, 2);
            }
            21 => {
                self.do_script_text(LAKOTA_SAY_MORE, guid, None, -1);
                self.lakota_spawn_bandits(guid, 4);
            }
            45 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(LAKOTA_SAY_END, guid, None, -1);
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, LAKOTA_QUEST_FREE_AT_LAST, pos);
                }
            }
            _ => {}
        }
    }
}

/// `npc_paoka_swiftmountain` (`thousand_needles.cpp:122-132`).
// `SAY_START` (5648) lives in the `script_hooks` accept arm.
pub(crate) const PAOKA_SAY_WYVERN: i32 = 5654;
pub(crate) const PAOKA_SAY_COMPLETE: i32 = 5683;
pub(crate) const PAOKA_QUEST_HOMEWARD: u32 = 4770;
pub(crate) const PAOKA_NPC_WYVERN: u32 = 4107;
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (`ObjectDefines.h:61`).
pub(crate) const PAOKA_SUMMON_TIMED_OR_DEAD: u32 = 1;
pub(crate) const PAOKA_WYVERN_LOCS: [[f32; 3]; 3] = [
    [-4990.606, -906.057, -5.343],
    [-4970.241, -927.378, -4.951],
    [-4985.364, -952.528, -5.199],
];
/// `npc_paoka_swiftmountainAI`: stateless (Reset is empty `:138`;
/// `SAY_START` lives in the `script_hooks` accept arm).
pub(crate) struct PaokaAi;
impl PaokaAi {
    pub(super) fn new() -> Self {
        Self
    }
}

impl Map {
    /// `JustRespawned` (`:158-162`): NPC-immune (base rides the framework).
    pub(crate) fn paoka_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `DoSpawnWyvern` (`:164-168`).
    fn paoka_spawn_wyverns(&mut self, guid: ObjectGuid) {
        for p in PAOKA_WYVERN_LOCS {
            self.summon_creature(
                PAOKA_NPC_WYVERN,
                Position::new(p[0], p[1], p[2], 0.0),
                guid,
                PAOKA_SUMMON_TIMED_OR_DEAD,
                20_000,
            );
        }
    }

    /// `WaypointReached` (`:140-156`).
    pub(crate) fn paoka_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            15 => {
                self.do_script_text(PAOKA_SAY_WYVERN, guid, None, -1);
                self.paoka_spawn_wyverns(guid);
            }
            26 => self.do_script_text(PAOKA_SAY_COMPLETE, guid, None, -1),
            27 => {
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, PAOKA_QUEST_HOMEWARD, pos);
                }
            }
            _ => {}
        }
    }
}

/// `npc_a_me_01` (`ungoro_crater.cpp:27-36`).
pub(crate) const AME_QUEST_CHIP: u32 = 4245;
pub(crate) const AME_NPC_ROBOT: u32 = 9624;
pub(crate) const AME_SAY_START: i32 = 1309;
pub(crate) const AME_SAY_AGGRO_1: i32 = 1308;
pub(crate) const AME_SAY_AGGRO_2: i32 = 1371;
pub(crate) const AME_SAY_AGGRO_3: i32 = 1370;
pub(crate) const AME_SAY_COMPLETE: i32 = 1315;
/// `npc_a_me_01AI`: stateless.
pub(crate) struct AmeAi;
impl AmeAi {
    pub(super) fn new() -> Self {
        Self
    }
}

impl Map {
    /// `JustRespawned` (`:52-57`): walk speed + NPC-immune (base rides
    /// the framework).
    pub(crate) fn ame_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        self.set_walk(guid, true);
    }

    /// `WaypointReached` (`:59-99`).
    pub(crate) fn ame_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            0 => {
                self.set_walk(guid, true);
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(AME_SAY_START, guid, Some(player), -1);
                }
            }
            38 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(AME_SAY_COMPLETE, guid, Some(player), -1);
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, AME_QUEST_CHIP, pos);
                }
            }
            _ => {}
        }
    }

    /// `Aggro` (`:101-119`): non-robot, non-player attackers get a
    /// 1-in-3 yell; `Player*` and robot (`9624`) attackers are silent.
    pub(crate) fn ame_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.player(who).is_some() {
            return;
        }
        let is_robot = self
            .creature(who)
            .is_some_and(|c| c.info.entry == AME_NPC_ROBOT);
        if is_robot {
            return;
        }
        if self.rng.urand(0, 2) != 0 {
            return;
        }
        match self.rng.urand(0, 2) {
            0 => self.do_script_text(AME_SAY_AGGRO_1, guid, Some(who), -1),
            1 => self.do_script_text(AME_SAY_AGGRO_2, guid, Some(who), -1),
            _ => self.do_script_text(AME_SAY_AGGRO_3, guid, Some(who), -1),
        }
    }

    /// `JustDied` (`:121-126`): nothing beyond the framework escort fail.
    // No-op by design; `self` stays so the dispatch shape matches siblings.
    #[allow(clippy::unused_self)]
    pub(crate) fn ame_just_died(&mut self, _guid: ObjectGuid) {}
}

/// `npc_shay_leafrunner` (`feralas.cpp:42-59`).
pub(crate) const SHAY_QUEST_WANDERING: u32 = 2845;
pub(crate) const SHAY_QUEST_INCOMPLETE: i32 = 3;
// `SAY_ESCORT_START` (3921) lives in the `script_hooks` accept arm.
pub(crate) const SHAY_SAY_WANDER_1: i32 = 3912;
pub(crate) const SHAY_SAY_WANDER_2: i32 = 3907;
pub(crate) const SHAY_SAY_WANDER_3: i32 = 3909;
pub(crate) const SHAY_SAY_WANDER_4: i32 = 3911;
pub(crate) const SHAY_SAY_WANDER_DONE_1: i32 = 3914;
pub(crate) const SHAY_SAY_WANDER_DONE_2: i32 = 3913;
pub(crate) const SHAY_SAY_WANDER_DONE_3: i32 = 3916;
pub(crate) const SHAY_EMOTE_WANDER: i32 = 3918;
pub(crate) const SHAY_SAY_EVENT_COMPLETE_1: i32 = 3917;
pub(crate) const SHAY_SAY_EVENT_COMPLETE_2: i32 = 3922;
// `SPELL_SHAYS_BELL` (11402) is matched in `dummy_scripts.rs`.
pub(crate) const SHAY_NPC_ROCKBITER: u32 = 7765;
// Follow faction (10) + distance (5.0) live in the accept arm.
pub(crate) const SHAY_ROCKBITER_RANGE: f32 = 20.0;
/// `INTERACTION_DISTANCE` (`ObjectDefines.h:24`).
pub(crate) const SHAY_INTERACTION_DISTANCE: f32 = 5.0;
/// `npc_shay_leafrunnerAI` state (`:67-81`): recalled + complete
/// latches, wander + despawn timers.
pub(crate) struct ShayAi {
    pub(super) recalled: bool,
    pub(super) complete: bool,
    pub(super) wander_ms: u32,
    pub(super) despawn_ms: u32,
}
impl ShayAi {
    pub(super) fn new() -> Self {
        Self {
            recalled: false,
            complete: false,
            wander_ms: 0,
            despawn_ms: 0,
        }
    }
}

impl Map {
    fn shay_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ShayAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Shay(s)) => Some(s),
            _ => None,
        }
    }

    /// `BeforeStartFollow` (`:141-146`): follow at distance 5 (in the
    /// accept stub), 30s wander check, 910s bell decay.
    pub(crate) fn shay_on_quest_accept(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.shay_state_mut(guid) {
            s.wander_ms = 30_000;
            s.despawn_ms = 910_000;
        }
    }

    /// `ResumeFollowing` (`:148-153`, via Shay's Bell): recalled, run
    /// (`SetWalk(false)`), unpause.
    pub(crate) fn shay_resume(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.shay_state_mut(guid) {
            s.recalled = true;
        }
        self.set_walk(guid, false);
        self.follower_set_paused(guid, false);
    }

    /// `JustDied` (`:134-139`): zero both timers (base fail rides the
    /// dispatcher).
    pub(crate) fn shay_just_died(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.shay_state_mut(guid) {
            s.wander_ms = 0;
            s.despawn_ms = 0;
        }
    }

    fn shay_leader_incomplete(&mut self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let leader = self.follower_leader(guid)?;
        (self.kal_player_quest_status(leader, SHAY_QUEST_WANDERING) == SHAY_QUEST_INCOMPLETE)
            .then_some(leader)
    }

    /// `UpdateFollowerAI` (`:155-208`): bell decay (always armed),
    /// wander when unengaged and the timer is armed.
    pub(crate) fn shay_follower_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let decay_due = match self.shay_state_mut(guid) {
            Some(s) => {
                if s.despawn_ms == 0 {
                    false
                } else if s.despawn_ms < diff_ms {
                    true
                } else {
                    s.despawn_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if decay_due {
            self.disappear_and_die(guid);
            if let Some(s) = self.shay_state_mut(guid) {
                s.wander_ms = 0;
                s.despawn_ms = 0;
            }
            return;
        }
        if self.shay_leader_incomplete(guid).is_none() || self.current_victim(guid).is_some() {
            return;
        }
        let wander_due = match self.shay_state_mut(guid) {
            Some(s) => {
                if s.wander_ms == 0 {
                    false
                } else if s.wander_ms < diff_ms {
                    true
                } else {
                    s.wander_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if wander_due {
            self.shay_wander(guid);
        }
    }

    /// Wander off (`:174-203`): recalled followers resume instead;
    /// otherwise pause, emote, random say, and walk to a near point.
    /// Arrival fires no handler (no `MovementInform` in the oracle).
    fn shay_wander(&mut self, guid: ObjectGuid) {
        let recalled = self.shay_state_mut(guid).is_some_and(|s| s.recalled);
        if recalled {
            // `ResumeFollowing()` (`:176`): unpause (the lane's
            // `shay_resume_following`).
            self.shay_resume_following(guid);
            return;
        }
        // `SetFollowPaused(true)` + `EMOTE_WANDER` (`:176-178`).
        self.follower_set_paused(guid, true);
        self.do_script_text(SHAY_EMOTE_WANDER, guid, None, -1);
        if let Some(s) = self.shay_state_mut(guid) {
            s.wander_ms = 0;
        }
        match self.rng.urand(0, 3) {
            0 => self.do_script_text(SHAY_SAY_WANDER_1, guid, None, -1),
            1 => self.do_script_text(SHAY_SAY_WANDER_2, guid, None, -1),
            2 => self.do_script_text(SHAY_SAY_WANDER_3, guid, None, -1),
            _ => self.do_script_text(SHAY_SAY_WANDER_4, guid, None, -1),
        }
        // `GetNearPoint(self, 0, frand(25, 40), frand(0, 2pi))`
        // (`:198`), `MovePoint(1, PATHFINDING)` (`:199`).
        let Some(me) = self.unit_position(guid) else {
            return;
        };
        let dist = self.rng.frand(25.0, 40.0);
        let angle = self.rng.frand(0.0, 2.0 * core::f32::consts::PI);
        let target = Position::new(
            me.x + dist * angle.cos(),
            me.y + dist * angle.sin(),
            me.z,
            0.0,
        );
        self.set_walk(guid, true);
        self.creature_move_point(guid, 1, target, MOVE_PATHFINDING, 0.0, 0.0);
    }

    /// `ResumeFollowing` (`:148-153`): pause off.
    fn shay_resume_following(&mut self, guid: ObjectGuid) {
        self.follower_set_paused(guid, false);
    }

    /// `MoveInLineOfSight` (`:86-133`): Rockbiter completion when the
    /// quest is done and Rockbiter is near (`IsWithinDistInMap` 20);
    /// recalled-player approach within `INTERACTION_DISTANCE`
    /// re-arms the wander timer with a random farewell say.
    pub(crate) fn shay_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let complete = self.shay_state_mut(guid).is_some_and(|s| s.complete);
        if !complete
            && self
                .creature(who)
                .is_some_and(|c| c.info.entry == SHAY_NPC_ROCKBITER)
        {
            let near = self.shay_within(guid, who, SHAY_ROCKBITER_RANGE);
            if near {
                self.shay_rockbiter_complete(guid, who);
                return;
            }
        }
        let recalled = self.shay_state_mut(guid).is_some_and(|s| s.recalled);
        if !recalled || self.player(who).is_none() {
            return;
        }
        if !self.shay_within(guid, who, SHAY_INTERACTION_DISTANCE) {
            return;
        }
        if self.shay_leader_incomplete(guid).is_some() {
            if let Some(s) = self.shay_state_mut(guid) {
                s.wander_ms = 60_000;
            }
        }
        if let Some(s) = self.shay_state_mut(guid) {
            s.recalled = false;
        }
        match self.rng.urand(0, 2) {
            0 => self.do_script_text(SHAY_SAY_WANDER_DONE_1, guid, None, -1),
            1 => self.do_script_text(SHAY_SAY_WANDER_DONE_2, guid, None, -1),
            _ => self.do_script_text(SHAY_SAY_WANDER_DONE_3, guid, None, -1),
        }
    }

    fn shay_within(&self, guid: ObjectGuid, who: ObjectGuid, range: f32) -> bool {
        self.unit_position(guid)
            .zip(self.unit_position(who))
            .is_some_and(|(a, b)| {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                let dz = a.z - b.z;
                (dx * dx + dy * dy + dz * dz).sqrt() <= range
            })
    }

    /// Rockbiter completion (`:100-111`): quest credit, complete latch,
    /// timers off, farewell says, walk to Rockbiter's contact point.
    /// `ForcedDespawn(30000)` has no lane helper; the complete latch
    /// gates `MoveInLineOfSight` re-entry and the `follower_set_complete`
    /// farewell keeps the visible behavior.
    fn shay_rockbiter_complete(&mut self, guid: ObjectGuid, rockbiter: ObjectGuid) {
        if let Some(leader) = self.follower_leader(guid) {
            let pos = self.unit_position(guid).unwrap_or_default();
            self.group_event_happens(leader, SHAY_QUEST_WANDERING, pos);
        }
        if let Some(s) = self.shay_state_mut(guid) {
            s.complete = true;
            s.wander_ms = 0;
            // `ForcedDespawn(30000)` (`:103`): the decay arm below
            // despawns him when this elapses.
            s.despawn_ms = 30_000;
        }
        self.follower_set_complete(guid, true);
        self.do_script_text(SHAY_SAY_EVENT_COMPLETE_1, guid, None, -1);
        // `DoScriptText(SAY_EVENT_COMPLETE_2, pWho)` (`:98`): Rockbiter
        // speaks the second line.
        self.do_script_text(SHAY_SAY_EVENT_COMPLETE_2, rockbiter, None, -1);
        if let Some(dest) = self.contact_point(rockbiter, guid, SHAY_INTERACTION_DISTANCE) {
            self.creature_move_point(guid, 0, dest, MOVE_PATHFINDING, 0.0, 0.0);
        }
    }
}
