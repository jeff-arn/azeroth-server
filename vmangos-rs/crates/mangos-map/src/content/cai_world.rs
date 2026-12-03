//! Lane `cai_world`: dragons of nightmare, elemental invaders, Jeevee,
//! `npcs_special` menagerie, scourge invasion, war effort, totem glebe.
//! Extracted from `content.rs` under S-42B (behavior-neutral move + 8
//! singleton ports; dispatchers + factory arms stay in `content.rs`).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_world (consts + state) =====
// cai_world: battleground + world + custom CreatureAI transcriptions (scratch, Tier 3).
// Integrator: add `CreatureScriptAi` variants + `for_script` arms + `ai.rs`
// accessors + `creature_script_*` dispatcher arms (see unresolved NOTE-1).
//
// Per script {script_name, variant, state struct, hooks}:
// - boss_dragon_of_nightmare -> DragonEmeriss/DragonLethon/DragonTaerar/DragonYsondre, EmerissAi/LethonAi/TaerarAi/YsondreAi, reset/aggro/enter_evade/just_summoned(Y)/spell_hit_target(L)/summoned_movement_inform(L,NODISP)/summoned_creature_just_died(T)/update each (boss_dragon_of_nightmare.cpp + boss_emeriss/lethon/taerar/ysondre.cpp).
// - npc_dream_fog -> DreamFog, DreamFogAi, reset/attacked_by(empty)/update-pet (boss_dragon_of_nightmare.cpp 126-182).
// - npc_spirit_shade -> SpiritShade, SpiritShadeAi, reset/spell_hit_target/update (boss_lethon.cpp 99-151).
// - npc_shade_of_taerar -> ShadeOfTaerar, ShadeOfTaerarAi, reset/update-pet (boss_taerar.cpp 140-171).
// - npc_demented_druid -> DementedDruid, DementedDruidAi, reset/update (boss_ysondre.cpp 99-142).
// - npc_watery_invader -> WateryInvader, InvaderAi(new_water), reset/just_died/update (elemental_invasions.cpp 158-285).
// - npc_whirling_invader -> WhirlingInvader, InvaderAi(new_air), reset/just_died/update.
// - npc_blazing_invader -> BlazingInvader, InvaderAi(new_fire), reset/just_died/update.
// - npc_thundering_invader -> ThunderingInvader, InvaderAi(new_earth), reset/just_died/update.
// - npc_j_eevee -> JeeveeDreadsteed/JeeveeScholomance (MAP-gated GetAI; see NOTE-11), JeeveeDreadsteedAi (reset/movement_inform/update + set_player_guid/shout_freedom NODISP), JeeveeScholomanceAi (reset/movement_inform/update) (npc_j_eevee.cpp/h).
// - npc_chicken_cluck -> ChickenCluck, ChickenCluckAi, reset/just_respawned/on_combat_stop(NODISP)/receive_emote(NODISP)/update (npcs_special.cpp 53-120).
// - npc_doctor -> Doctor, DoctorAi, reset/update + begin/end_event/patient_died/saved/spawn_pos helpers (188-219, 354-496).
// - npc_injured_patient -> InjuredPatient, InjuredPatientAi, reset/enter_evade/spell_hit/update (225-346).
// - npc_tonk_mine -> TonkMine, TonkMineAi, reset/aggro(empty)/move_in_line_of_sight/update (518-558).
// - npc_tonk_mortar -> TonkMortar, TonkMortarAi, reset/update (568-595).
// - npc_steam_tonk -> SteamTonk, SteamTonkAi, reset/attack_start(empty)/update (603-626; other empty overrides dropped as no-ops).
// - npc_felhound_minion -> FelhoundMinion, FelhoundMinionAi, reset/update (634-666).
// - npc_gnomish_battle_chicken -> BattleChicken, BattleChickenAi, reset/damage_taken/update-pet (680-745).
// - npc_arcanite_dragonling -> ArcaniteDragonling, ArcaniteDragonlingAi, reset/update-pet (760-798).
// - npc_emerald_dragon_whelp -> EmeraldWhelp, EmeraldWhelpAi, reset/update-pet (811-841).
// - npc_cannonball_runner -> CannonballRunner, CannonballRunnerAi, reset/attack_start(empty)/move_in_line_of_sight(empty)/update (853-880).
// - npc_the_cleaner -> Cleaner, CleanerAi, reset/aggro/enter_evade/update (893-929).
// - npc_pats_firework_guy -> FireworkGuy, FireworkGuyAi, reset(+ResetCreature fold)/update + is_usable helper + FIREWORK_* tables (984-1140).
// - npc_summon_possessed -> SummonPossessed, STATELESS, reset(empty)/just_died (1148-1167).
// - npc_riggle_bassbait -> RiggleBassbait, RiggleBassbaitAi, reset/update + check_tournament_state helper (1186-1253).
// - npc_target_dummy -> TargetDummy, TargetDummyAi, reset/attack_start(empty)/update + bind helper (1295-1361; other empty overrides dropped as no-ops).
// - npc_shahram -> Shahram, ShahramAi, reset/update (pet + 10s-cap fold) + despawn_shahram helper (1379-1481).
// - npc_goblin_land_mine -> GoblinLandMine, GoblinLandMineAi, reset/move_in_line_of_sight/update (1494-1585).
// - npc_sickly_critter -> SicklyCritter, SicklyCritterAi, reset(+ResetCreature fold)/just_respawned/spell_hit/update (1608-1692).
// - npc_goblin_bomb_dispenser -> BombDispenser, BombDispenserAi, reset(+ResetCreature fold)/just_died/update (1708-1755).
// - npc_explosive_sheep -> ExplosiveSheep, ExplosiveSheepAi, reset(+ResetCreature fold)/just_died/update (1769-1816).
// - npc_kwee_peddlefeet -> KweePeddlefeet, STATELESS, reset/on_remove_from_world(NODISP)/receive_emote(NODISP) + set_variables/reset_variables helpers (1860-1986).
// - npc_oozeling_jubjub -> OozelingJubjub, OozelingJubjubAi, reset/spell_hit/movement_inform/update (2050-2096).
// - scourge_invasion_mouth -> MouthOfKelthuzad, MouthAi, reset/on_script_event(NODISP)/update (scourge_invasion.cpp 282-331).
// - scourge_invasion_necropolis -> Necropolis, STATELESS, spell_hit/update(empty, dropped) (338-358).
// - scourge_invasion_necropolis_health -> NecropolisHealth, NecropolisHealthAi, reset(empty)/spell_hit/just_died/spell_hit_target (365-432; empty UpdateAI dropped).
// - scourge_invasion_necropolis_proxy -> NecropolisProxy, STATELESS, spell_hit/spell_hit_target/update(empty, dropped) (439-475).
// - scourge_invasion_necropolis_relay -> NecropolisRelay, STATELESS, spell_hit/spell_hit_target/update(empty, dropped) (482-518).
// - scourge_invasion_necrotic_shard -> NecroticShard, NecroticShardAi, reset(empty)/spell_hit/spell_hit_target/damage_taken/healed_by(NODISP)/just_died/update (525-724).
// - scourge_invasion_minion_spawner -> MinionSpawner, MinionSpawnerAi, reset(empty)/update (731-778).
// - scourge_invasion_cultist_engineer -> CultistEngineer, CultistEngineerAi, reset(empty)/just_died/on_script_event(NODISP)/update (785-855).
// - scourge_invasion_minion -> ScourgeMinion, ScourgeMinionAi, reset/on_script_event(NODISP)/just_died/spell_hit/move_in_line_of_sight/update (863-1001).
// - npc_pallid_horror -> PallidHorror, PallidHorrorAi, reset/move_in_line_of_sight/just_died/summoned_creature_just_died/summoned_creature_despawn/on_remove_from_world(NODISP)/update (1152-1289).
// - npc_AQwar_collector -> AqCollector, AqCollectorAi, update + objective_reached/remove_questgiver/gathering_supplies helpers (world_event_wareffort.cpp 278-557).
// - npc_resonating_Crystal -> ResonatingCrystal, ResonatingCrystalAi, reset/move_in_line_of_sight/update + near/aggr helpers (699-817).
// - npc_ironforge_infantry -> IronforgeInfantry, InfantrymanAi(new_ironforge), reset/aggro(none)/move_in_line_of_sight/just_died/enter_evade/just_reached_home(NODISP)/just_respawned/update (836-1059 + 1062-1069).
// - npc_orgrimmar_infantry -> OrgrimmarInfantry, InfantrymanAi(new_orgrimmar), same hooks (1073-1081).
// - npc_orgrimmar_rifleman -> OrgrimmarRifleman, InfantrymanAi(new_rifleman), same hooks (1085-1093).
// - npc_priestess -> Priestess, InfantrymanAi(new_priestess), reset/aggro/move_in_line_of_sight/just_died/enter_evade/just_reached_home(NODISP)/just_respawned/update (1103-1151).
// - npc_aqwar_saurfang -> Saurfang, SaurfangAi, reset/aggro(EnterCombat-mapped)/killed_unit/enter_evade/move_in_line_of_sight/movement_inform/just_reached_home(NODISP)/just_respawned/update + saurfang_gate_point helper (1200-1418).
// - npc_aqwar_ch_attack -> CenarionAttack, CenarionAttackAi, reset(empty)/update (1439-1502).
// - TotemGlebe -> TotemGlebe, STATELESS, spell_hit (totems.cpp 10-21).
//
// Reused from content.rs (NOT redefined): DONE/IN_PROGRESS not needed here;
// TIMMY_SPELL_ENRAGE (8599, = Warmaster `SPELL_ENRAGE_WM`, reused, see NOTE-12).
//
// Dropped (fork member/macro never read by transcribed methods; see unresolved):
// - WarRider m_uiCurrentWaypoint/isAttacking (write-only), Dardosh instance ptr,
//   Jeevee `m_wait` table column carried in WAIT consts, priestess `alignVector`
//   folded into arithmetic, ScourgeMinion/PallidHorror `m_events` object (timer
//   fields used instead), NecropolisAI/MouthAI `m_events` object, AV_NpcEventAI
//   char sMessage[200], collector GOWarEffort tables (NEEDS).

// ---- boss_dragon_of_nightmare.h enum ----

const DON_SPELL_SEEPING_FOG_RIGHT: u32 = 24_813;
const DON_SPELL_SEEPING_FOG_LEFT: u32 = 24_814;
const DON_SPELL_NOXIOUS_BREATH: u32 = 24_818;
const DON_SPELL_TAIL_SWEEP: u32 = 15_847;
const DON_SPELL_MARK_OF_NATURE: u32 = 25_041;
const DON_SPELL_AURA_OF_NATURE: u32 = 25_044;
const DON_SPELL_SUMMON_PLAYER: u32 = 24_776;
// Dropped: DON_NPC_DREAM_FOG 15224 (DB-spawned, never summoned by AI).
const DON_SPELL_DREAM_FOG_AURA: u32 = 24_777;
const DON_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;

// ---- boss_emeriss.cpp enum ----

const EMERISS_SAY_AGGRO: i32 = 10_885;
const EMERISS_SAY_CORRUPTION: i32 = 10_884;
const EMERISS_SPELL_AURA: u32 = 24_906;
const EMERISS_SPELL_VOLATILE_INFECTION: u32 = 24_928;
const EMERISS_SPELL_CORRUPTION_OF_EARTH: u32 = 24_910;

// ---- boss_lethon.cpp enum ----

const LETHON_SAY_AGGRO: i32 = 10_883;
const LETHON_SAY_SUMMON_SHADE: i32 = 10_882;
const LETHON_SPELL_SHADOW_BOLT_WHIRL: u32 = 24_834;
const LETHON_SPELL_DRAW_SPIRIT: u32 = 24_811;
const LETHON_SPELL_DARK_OFFERING: u32 = 24_804;
const LETHON_NPC_SPIRIT_SHADE: u32 = 15_261;

// ---- boss_taerar.cpp enum ----

const TAERAR_SAY_AGGRO: i32 = 10_886;
const TAERAR_SAY_SUMMON_SHADE: i32 = 10_887;
const TAERAR_SPELL_ARCANE_BLAST: u32 = 24_857;
const TAERAR_SPELL_BELLOWING_ROAR: u32 = 22_686;
const TAERAR_SPELL_SHADE_LEFT: u32 = 24_841;
const TAERAR_SPELL_SHADE_RIGHT: u32 = 24_842;
const TAERAR_SPELL_SHADE_FRONT: u32 = 24_843;
const TAERAR_SPELL_SELF_STUN: u32 = 24_883;
/// `UNIT_FLAG_NOT_SELECTABLE` (`UnitDefines.h:566`) for the
/// banish/unbanish flips (S-41F; boss_taerar.cpp:93-100).
const TAERAR_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const TAERAR_SPELL_ACID_BREATH: u32 = 24_839;
const TAERAR_SPELL_POISON_CLOUD: u32 = 24_840;
// Dropped (entry gate, value kept): TAERAR_NPC_SHADE 15302.

// ---- boss_ysondre.cpp enum ----

const YSONDRE_SAY_AGGRO: i32 = 10_880;
const YSONDRE_SAY_SUMMON_DRUIDS: i32 = 10_881;
const YSONDRE_SPELL_LIGHTNINGWAVE: u32 = 24_819;
const YSONDRE_SPELL_SUMMONDRUIDS: u32 = 24_795;
const YSONDRE_SPELL_CURSE_OF_THORNS: u32 = 16_247;
const YSONDRE_SPELL_MOONFIRE: u32 = 24_957;
const YSONDRE_SPELL_SILENCE: u32 = 6726;
const YSONDRE_NPC_DRUID_SPIRIT: u32 = 15_260;
const YSONDRE_TEMPSUMMON_TIMED_OOC: u32 = 4;

// ---- elemental_invasions.cpp enums (lines 8-21, 139-156) ----

// Dropped (script-selected, values kept): invader NPCs FIRE 14460, WATER 14458,
// EARTH 14462, AIR 14455.
const INVADER_EVENT_FIRE: u32 = 0;
const INVADER_EVENT_AIR: u32 = 1;
const INVADER_EVENT_EARTH: u32 = 2;
const INVADER_EVENT_WATER: u32 = 3;
const INVADER_SPELL_CHILLED: u32 = 20_005;
const INVADER_SPELL_FROST_SHOCK: u32 = 19_133;
const INVADER_SPELL_KNOCKDOWN: u32 = 11_428;
const INVADER_SPELL_EARTH_SHOCK: u32 = 23_114;
const INVADER_SPELL_WHIRLWIND: u32 = 17_207;
const INVADER_SPELL_LIGHTN_SHIELD: u32 = 12_550;
const INVADER_SPELL_BLAST_WAVE: u32 = 23_113;
const INVADER_SPELL_FIRE_SHIELD: u32 = 11_968;

// ---- npc_j_eevee.cpp enum (lines 17-34) ----

const JEEVEE_SPELL_SUMMONS_OBJECT: u32 = 23_140;
const JEEVEE_SPELL_TELEPORT: u32 = 7791;
const JEEVEE_SHOUT_FREEDOM: i32 = 9705;
const JEEVEE_SAY_DREADSTEED_1: i32 = 9702;
const JEEVEE_SAY_DREADSTEED_2: i32 = 9703;
const JEEVEE_SAY_DREADSTEED_3: i32 = 9704;
const JEEVEE_SAY_DREADSTEED_4: i32 = 9706;
const JEEVEE_SAY_SCHOLOMANCE_1: i32 = 9769;
const JEEVEE_SAY_SCHOLOMANCE_2: i32 = 9770;
const JEEVEE_SAY_SCHOLOMANCE_3: i32 = 9771;
const JEEVEE_SAY_SCHOLOMANCE_4: i32 = 9742;

// ---- npcs_special.cpp chicken enum (lines 43-51) ----

// Dropped (emote-table NOTE-7, values kept): CHICKEN hello 4714, text2 5170.
/// `UNIT_NPC_FLAG_QUESTGIVER` (`UnitDefines.h:654`) for the cluck
/// reset flag-off (S-41F; npcs_special.cpp:71-77).
const CHICKEN_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
/// `TEXTEMOTE_CHICKEN`/`TEXTEMOTE_CHEER` (`SharedDefines.h:316/315`)
/// for the cluck emote arms (S-41F; npcs_special.cpp:79-105).
const CHICKEN_TEXTEMOTE_CHICKEN: u32 = 22;
const CHICKEN_TEXTEMOTE_CHEER: u32 = 21;
/// Cluck say ids (lane NOTE-7 table; S-41F).
const CHICKEN_SAY_HELLO: i32 = 4714;
const CHICKEN_SAY_TEXT2: i32 = 5170;
/// `UNIT_FLAG_PVP` (`UnitDefines.h:553`) for triage patient
/// summons (S-41F).
const TRIAGE_UNIT_FLAG_PVP: u32 = 0x0000_1000;

// ---- npcs_special.cpp triage enum (lines 128-141) ----

const TRIAGE_SAY_DOC1: i32 = 8355;
const TRIAGE_SAY_DOC2: i32 = 8359;
const TRIAGE_SAY_DOC3: i32 = 8361;
// Dropped (bind entry NOTE-4, value kept): TRIAGE_DOCTOR_ALLIANCE 12939.
const TRIAGE_SPELL_TRIAGE: u32 = 20_804;
const TRIAGE_TEMPSUMMON_TIMED_OR_CORPSE: u32 = 2;
/// `UNIT_FLAG_NOT_SELECTABLE` / `UNIT_FLAG_IN_COMBAT`
/// (`UnitDefines.h:560/566`); `UNIT_STAND_STATE_DEAD`
/// (`UnitDefines.h:109`).
const TRIAGE_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const TRIAGE_UNIT_FLAG_IN_COMBAT: u32 = 0x0008_0000;
const TRIAGE_STAND_STATE_DEAD: u8 = 7;
/// Triage run-to points (`npcs_special.cpp:154-170`).
const TRIAGE_H_RUNTO: (f32, f32, f32) = (-1016.44, -3508.48, 62.96);
const TRIAGE_A_RUNTO: (f32, f32, f32) = (-3742.96, -4531.52, 11.91);

// ---- npcs_special.cpp tonk enum (lines 515-516, 566) ----

const TONK_SPELL_MINE_DETONATE: u32 = 25_099;
// Dropped (entry gate, value kept): TONK_NPC_STEAM_TONK 15328.
const TONK_SPELL_MORTAR_EXPLOSION: u32 = 27_745;

// ---- npcs_special.cpp pet enums ----

const PET_SPELL_MANABURN: u32 = 15_980;
const PET_SPELL_BATTLE_SQUAWK: u32 = 23_060;
const PET_SPELL_CHICKEN_FURY: u32 = 13_168;
const PET_SPELL_FLAME_BUFFET: u32 = 9658;
const PET_SPELL_FLAME_BREATH: u32 = 8873;
const PET_SPELL_ACID_SPIT: u32 = 9591;
const PET_SPELL_CANNON_FIRE: u32 = 17_501;
const CLEANER_SPELL_IMMUNITY: u32 = 29_230;
const CLEANER_SAY_AGGRO: i32 = 9726;
// Dropped (delayed-event NOTE-6, value kept): FIREWORK_SPELL_LUNAR_FORTUNE 26522.
const FIREWORK_NPC_ELUNE: u32 = 15_918;
const FIREWORK_NPC_CREDIT: u32 = 15_893;
const FIREWORK_NPC_CLUSTER_CREDIT: u32 = 15_894;

// ---- npcs_special.cpp target dummy enums ----

const DUMMY_ENTRY_ADVANCED: u32 = 2674;
const DUMMY_ENTRY_MASTER: u32 = 12_426;
const DUMMY_SPELL_PASSIVE: u32 = 4044;
const DUMMY_SPELL_ADVANCED_PASSIVE: u32 = 4048;
const DUMMY_SPELL_MASTER_PASSIVE: u32 = 19_809;
const DUMMY_SPELL_SPAWN_EFFECT: u32 = 4507;
const DUMMY_SPELL_ADVANCED_SPAWN_EFFECT: u32 = 4092;
// Dropped (bind entries NOTE-4, values kept): DUMMY 2673/2674/12426.

// ---- npcs_special.cpp shahram enum ----

const SHAHRAM_SPELL_BLESSING: u32 = 16_599;
const SHAHRAM_SPELL_CURSE: u32 = 16_597;
const SHAHRAM_SPELL_FIST: u32 = 16_601;
const SHAHRAM_SPELL_FLAMES: u32 = 16_596;
const SHAHRAM_SPELL_MIGHT: u32 = 16_600;
const SHAHRAM_SPELL_WILL: u32 = 16_598;

// ---- npcs_special.cpp goblin land mine / sickly critter / bombs ----

const GLM_SPELL_DETONATION: u32 = 4043;
const SICKLY_SPELL_APPLY_SALVE: u32 = 19_512;
const SICKLY_SPELL_AURA: u32 = 19_502;
// Dropped (entry gate, values kept): SICKLY_NPC_DEER 12298, GAZELLE 12296.
const SICKLY_NPC_CURED_DEER: u32 = 12_299;
const SICKLY_NPC_CURED_GAZELLE: u32 = 12_297;
const SICKLY_MODEL_CURED_DEER: u32 = 347;
const SICKLY_MODEL_CURED_GAZELLE: u32 = 1547;
const BOMBDISP_SPELL_EXPLOSION: u32 = 13_259;
const BOMBDISP_SPELL_PASSIVE: u32 = 13_260;
const SHEEP_SPELL_PASSIVE: u32 = 4051;
const SHEEP_SPELL_EXPLOSION: u32 = 4050;
// Dropped (GO helper NOTE-5, value kept): JUBJUB_OBJECT_MUG 165578.
const JUBJUB_SPELL_MUG: u32 = 14_813;
const JUBJUB_EMOTE_GUZZLE_ALE: i32 = 10_167;
// Dropped (emote path, value kept): KWEE_SPELL_SMITTEN 27572.

// ---- scourge_invasion.h spells (used subset) ----

const SI_SPELL_COMMUNIQUE_TIMER_NECROPOLIS: u32 = 28_395;
const SI_SPELL_COMMUNIQUE_NECROPOLIS_TO_PROXIES: u32 = 28_373;
const SI_SPELL_COMMUNIQUE_PROXY_TO_NECROPOLIS: u32 = 28_367;
const SI_SPELL_COMMUNIQUE_PROXY_TO_RELAY: u32 = 28_366;
const SI_SPELL_COMMUNIQUE_RELAY_TO_PROXY: u32 = 28_365;
const SI_SPELL_COMMUNIQUE_RELAY_TO_CAMP: u32 = 28_326;
const SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY: u32 = 28_281;
const SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH: u32 = 28_351;
const SI_SPELL_CAMP_RECEIVES_COMMUNIQUE: u32 = 28_449;
const SI_SPELL_CHOOSE_CAMP_TYPE: u32 = 28_201;
const SI_SPELL_FIND_CAMP_TYPE: u32 = 28_203;
const SI_SPELL_CAMP_GHOST_SKELETON: u32 = 28_197;
const SI_SPELL_CAMP_GHOST_GHOUL: u32 = 28_198;
const SI_SPELL_CAMP_GHOUL_SKELETON: u32 = 28_199;
const SI_SPELL_ZAP_NECROPOLIS: u32 = 28_386;
const SI_SPELL_ZAP_CRYSTAL_CORPSE: u32 = 28_056;
const SI_SPELL_DESPAWNER_OTHER: u32 = 28_349;
const SI_SPELL_DESPAWNER_SELF: u32 = 28_091;
const SI_SPELL_SOUL_REVIVAL: u32 = 28_681;
const SI_SPELL_DAMAGE_CRYSTAL: u32 = 28_041;
const SI_SPELL_BUTTRESS_CHANNEL: u32 = 28_078;
const SI_SPELL_CREATE_SUMMONER_SHIELD: u32 = 28_132;
const SI_SPELL_MINION_SPAWN_IN: u32 = 28_234;
const SI_SPELL_SPIRIT_SPAWN_OUT: u32 = 17_680;
// Dropped (camp-aura choice, values kept): SUMMON_MINION traps
// GHOST_SKELETON 28186, GHOUL_SKELETON 28187 (GHOST_GHOUL 27883 kept as default).
const SI_SPELL_SUMMON_MINION_GHOST_GHOUL: u32 = 27_883;
const SI_SPELL_SUMMON_MINION_GHOST_SKELETON: u32 = 28_186;
const SI_SPELL_SUMMON_MINION_GHOUL_SKELETON: u32 = 28_187;
const SI_SPELL_SCOURGE_STRIKE: u32 = 28_265;
const SI_SPELL_MINDFLAY: u32 = 16_568;
const SI_SPELL_FEAR: u32 = 12_542;
const SI_SPELL_SPAWN_SMOKE: u32 = 10_389;
const SI_SPELL_QUIET_SUICIDE: u32 = 3617;
// Dropped (SendSpellGo NEEDS, value kept): SI_SPELL_SUMMON_BOSS 31315.
const SI_SPELL_AURA_OF_FEAR: u32 = 28_313;
const SI_SPELL_DAMAGE_VS_GUARDS: u32 = 28_364;
const SI_SPELL_FLAMESHOCKERS_TOUCH: u32 = 28_314;
const SI_SPELL_FLAMESHOCKERS_TOUCH2: u32 = 28_329;
const SI_SPELL_FLAMESHOCKERS_REVENGE: u32 = 28_323;
const SI_SPELL_CRACKED_CRYSTAL: u32 = 28_424;
// Dropped (zone-gated NOTE-4, value kept): SI_SPELL_FAINT_CRYSTAL 28699.
const SI_NPC_NECROPOLIS: u32 = 16_401;
const SI_NPC_NECROPOLIS_HEALTH: u32 = 16_421;
const SI_NPC_NECROPOLIS_RELAY: u32 = 16_386;
// Dropped (entry gate, value kept): SI_NPC_NECROTIC_SHARD 16136.
const SI_NPC_DAMAGED_SHARD: u32 = 16_172;
const SI_NPC_CULTIST_ENGINEER: u32 = 16_230;
const SI_NPC_SHADOW_OF_DOOM: u32 = 16_143;
// Dropped (entry gate, value kept): SI_NPC_FLAMESHOCKER 16383.
// Dropped (finder scan NEEDS, value kept): SI_NPC_FINDER 16356.
// Dropped (entry gate, values kept): spawners 16306/16336/16338.
const SI_NPC_GHOUL_BERSERKER: u32 = 16_141;
const SI_NPC_SPECTRAL_SOLDIER: u32 = 16_298;
const SI_NPC_SKELETAL_SHOCKTROOPER: u32 = 16_299;
const SI_NPC_LUMBERING_HORROR: u32 = 14_697;
const SI_NPC_BONE_WITCH: u32 = 16_380;
const SI_NPC_SPIRIT_OF_DAMNED: u32 = 16_379;
const SI_NPC_BOLVAR: u32 = 1748;
const SI_NPC_SYLVANAS: u32 = 10_181;
const SI_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;
const SI_BCT_BOLVAR_2: i32 = 12_318;
const SI_BCT_SYLVANAS_1: i32 = 12_331;
const SI_EVENT_MOUTH_ZONE_START: u32 = 7;
const SI_EVENT_MOUTH_ZONE_STOP: u32 = 8;
// Dropped (item helper NEEDS, value kept): SI_ITEM_NECROTIC_RUNE 22484.
const SI_BCT_MOUTH_SPAWN_1: i32 = 13_121;
const SI_BCT_MOUTH_SPAWN_2: i32 = 13_125;
const SI_BCT_MOUTH_DESPAWN_1: i32 = 13_165;
const SI_BCT_MOUTH_DESPAWN_2: i32 = 13_164;
const SI_BCT_MOUTH_DESPAWN_3: i32 = 13_163;
const SI_BCT_MOUTH_RANDOM_1: i32 = 13_126;
const SI_BCT_MOUTH_RANDOM_2: i32 = 13_124;
const SI_BCT_MOUTH_RANDOM_3: i32 = 13_122;
const SI_BCT_MOUTH_RANDOM_4: i32 = 13_123;
const SI_BCT_PALLID_YELL1: i32 = 12_329;
const SI_BCT_PALLID_YELL2: i32 = 12_327;
const SI_BCT_PALLID_YELL3: i32 = 12_326;
const SI_BCT_PALLID_YELL4: i32 = 12_342;
const SI_BCT_PALLID_YELL5: i32 = 12_343;
const SI_BCT_PALLID_YELL6: i32 = 12_330;
const SI_BCT_PALLID_YELL7: i32 = 12_328;
const SI_BCT_PALLID_YELL8: i32 = 12_325;
// `CHAT_TYPE_ZONE_YELL` (CreatureDefines.h:500) for zone-yell overrides.
const SI_CHAT_ZONE_YELL: i32 = 6;

// ---- world_event_wareffort.cpp resonating crystal enum ----

const RESON_SPELL_WHISPER_0: u32 = 26_259;
const RESON_SPELL_WHISPER_1: u32 = 26_258;
const RESON_SPELL_WHISPER_2: u32 = 26_195;
const RESON_SPELL_WHISPER_3: u32 = 26_197;
const RESON_SPELL_WHISPER_4: u32 = 26_198;
const WE_ZONE_BARRENS: u32 = 17;
const WE_ZONE_THOUSAND_NEEDLES: u32 = 400;
const WE_ZONE_DESOLACE: u32 = 405;
const WE_ZONE_FERALAS: u32 = 357;
const WE_ZONE_TANARIS: u32 = 440;
const WE_ZONE_UN_GORO: u32 = 490;
const WE_ZONE_SILITHUS: u32 = 1377;

// ---- world_event_wareffort.cpp infantry/saurfang/qiraji enums ----

const WE_BCT_SAURFANG_FRIENDLY_DIED_EMOTE: i32 = 11_525;
const WE_BCT_SAURFANG_FRIENDLY_DIED_SAY1: i32 = 11_526;
const WE_BCT_SAURFANG_FRIENDLY_DIED_SAY2: i32 = 11_529;
const WE_EVENT_CH_ATTACK: u32 = 59;
const WE_EVENT_FINALBATTLE: u32 = 61;
const WE_SPELL_SF_VENGEANCE: u32 = 26_331;
const WE_NPC_SAURFANG: u32 = 14_720;
/// Saurfang wave-incoming home
/// (`world_event_wareffort.cpp:824`).
const WE_SAURFANG_WAVE_HOME: (f32, f32, f32) = (-6985.67, 956.06, 10.21);
const WE_BCT_SAURFANG_SPEECH1: i32 = 11_620;
const WE_BCT_SAURFANG_SPEECH2: i32 = 11_621;
const WE_BCT_SAURFANG_SPEECH3: i32 = 11_622;
const WE_BCT_SAURFANG_SPEECH4: i32 = 11_623;
const WE_BCT_SAURFANG_SPEECH5: i32 = 11_624;
const WE_BCT_SAURFANG_SPEECH6: i32 = 11_625;
const WE_BCT_SAURFANG_SPEECH7: i32 = 11_626;
const WE_BCT_SAURFANG_SPEECH8: i32 = 11_627;
const WE_BCT_SAURFANG_SPEECH9: i32 = 11_628;
const WE_BCT_SAURFANG_SPEECH10: i32 = 11_629;
const WE_BCT_SAURFANG_SPEECH11: i32 = 11_630;
const WE_BCT_SAURFANG_SPEECH12: i32 = 11_631;
const WE_BCT_SAURFANG_SPEECH13: i32 = 11_646;
const WE_BCT_SAURFANG_SPEECH14: i32 = 11_647;
// Dropped (event arm NOTE-6, value kept): WE_BCT_SAURFANG_FINAL_BATTLE 11619.
const WE_BCT_SAURFANG_AGGRO1: i32 = 11_527;
const WE_BCT_SAURFANG_AGGRO2: i32 = 11_528;
const WE_BCT_SAURFANG_AGGRO3: i32 = 11_538;
const WE_BCT_SAURFANG_AGGRO4: i32 = 11_540;
const WE_BCT_SAURFANG_AGGRO5: i32 = 11_541;
const WE_BCT_SAURFANG_AGGRO6: i32 = 11_614;
const WE_BCT_SAURFANG_AGGRO7: i32 = 11_615;
const WE_BCT_SAURFANG_AGGRO8: i32 = 11_616;
const WE_BCT_SAURFANG_AGGRO9: i32 = 11_648;
const WE_BCT_SAURFANG_KILLED_UNIT: i32 = 7237;
const WE_BCT_SAURFANG_RAGE: i32 = 11_563;
const WE_BCT_SAURFANG_BATTLE_WON: i32 = 11_651;
const WE_SPELL_SF_TERRIFYING_ROAR: u32 = 14_100;
const WE_SPELL_SF_CLEAVE: u32 = 16_044;
const WE_SPELL_SF_CHARGE: u32 = 15_749;
const WE_SPELL_SF_MORTAL_STRIKE: u32 = 24_573;
const WE_SPELL_SF_RAGE: u32 = 26_341;
// Dropped (faction helper NOTE-5, value kept): WE_FACTION_MIGHT_OF_KALIMDOR 777.
const WE_NPC_COLOSSAL_ANUBISATH: u32 = 15_743;
const WE_NPC_QIRAJI_DESTROYER: u32 = 15_744;
const WE_BCT_QIRAJI_SUMMONED_1: i32 = 11_536;
const WE_BCT_QIRAJI_SUMMONED_2: i32 = 11_611;
const WE_BCT_QIRAJI_SUMMONED_3: i32 = 11_612;
const WE_BCT_QIRAJI_SUMMONED_4: i32 = 11_613;
const WE_PRIESTESS_OX: f32 = -6_952.21;
const WE_PRIESTESS_OY: f32 = 955.01;
const WE_PRIESTESS_OZ: f32 = 15.83;
const WE_PRIESTESS_EX: f32 = -6_968.14;
const WE_PRIESTESS_EY: f32 = 926.90;
const WE_PRIESTESS_EZ: f32 = 11.83;
const WE_TEMPSUMMON_CORPSE_TIMED: u32 = 6;
const WE_BCT_QIRAJI_SUMMONED: [i32; 4] = [
    WE_BCT_QIRAJI_SUMMONED_1,
    WE_BCT_QIRAJI_SUMMONED_2,
    WE_BCT_QIRAJI_SUMMONED_3,
    WE_BCT_QIRAJI_SUMMONED_4,
];

// ---- totems.cpp defines ----

const GLEBE_SPELL_BUFF: u32 = 8178;
const GLEBE_SPELL_BUFF_PASSIVE: u32 = 8179;

// ===== state structs: custom + dragons + invaders + jeevee =====

/// Shared `boss_dragon_of_nightmareAI` base fields (`boss_dragon_of_nightmare.h` 26-43).
/// Each drake struct inlines these plus its own timers.
pub(crate) struct DragonBaseFields {
    aura_nature_timer_ms: u32,
    seeping_fog_timer_ms: u32,
    noxious_breath_timer_ms: u32,
    tail_sweep_timer_ms: u32,
    summon_player_timer_ms: u32,
    event_counter: u32,
}

/// `boss_emerissAI` state (`boss_emeriss.cpp` 23-31).
pub(crate) struct EmerissAi {
    base: DragonBaseFields,
    emeriss_aura_timer_ms: u32,
    volatile_infection_timer_ms: u32,
}

impl EmerissAi {
    pub(super) fn new() -> Self {
        Self {
            base: DragonBaseFields {
                aura_nature_timer_ms: 0,
                seeping_fog_timer_ms: 20_000,
                noxious_breath_timer_ms: 0,
                tail_sweep_timer_ms: 10_000,
                summon_player_timer_ms: 0,
                event_counter: 1,
            },
            emeriss_aura_timer_ms: 0,
            volatile_infection_timer_ms: 0,
        }
    }
}

/// `boss_lethonAI` state (`boss_lethon.cpp` 22-29; no own timers).
pub(crate) struct LethonAi {
    base: DragonBaseFields,
}

impl LethonAi {
    pub(super) fn new() -> Self {
        Self {
            base: DragonBaseFields {
                aura_nature_timer_ms: 0,
                seeping_fog_timer_ms: 20_000,
                noxious_breath_timer_ms: 0,
                tail_sweep_timer_ms: 10_000,
                summon_player_timer_ms: 0,
                event_counter: 1,
            },
        }
    }
}

/// `boss_taerarAI` state (`boss_taerar.cpp` 32-43).
pub(crate) struct TaerarAi {
    base: DragonBaseFields,
    arcane_blast_timer_ms: u32,
    bellowing_roar_timer_ms: u32,
    shades_timeout_ms: u32,
    shades_dead: u8,
}

impl TaerarAi {
    pub(super) fn new() -> Self {
        Self {
            base: DragonBaseFields {
                aura_nature_timer_ms: 0,
                seeping_fog_timer_ms: 20_000,
                noxious_breath_timer_ms: 0,
                tail_sweep_timer_ms: 10_000,
                summon_player_timer_ms: 0,
                event_counter: 1,
            },
            arcane_blast_timer_ms: 0,
            bellowing_roar_timer_ms: 0,
            shades_timeout_ms: 0,
            shades_dead: 0,
        }
    }
}

/// `boss_ysondreAI` state (`boss_ysondre.cpp` 29-36).
pub(crate) struct YsondreAi {
    base: DragonBaseFields,
    lightning_wave_timer_ms: u32,
}

impl YsondreAi {
    pub(super) fn new() -> Self {
        Self {
            base: DragonBaseFields {
                aura_nature_timer_ms: 0,
                seeping_fog_timer_ms: 20_000,
                noxious_breath_timer_ms: 0,
                tail_sweep_timer_ms: 10_000,
                summon_player_timer_ms: 0,
                event_counter: 1,
            },
            lightning_wave_timer_ms: 0,
        }
    }
}

/// `npc_dream_fogAI` state (`boss_dragon_of_nightmare.cpp` 126-137).
pub(crate) struct DreamFogAi {
    change_target_timer_ms: u32,
}

impl DreamFogAi {
    pub(super) fn new() -> Self {
        Self {
            change_target_timer_ms: 0,
        }
    }
}

/// `npc_spirit_shadeAI` state (`boss_lethon.cpp`, header lines 91-104).
/// `m_lethonGuid` is written by Lethon at summon time (`lethon_spell_hit_target`).
pub(crate) struct SpiritShadeAi {
    delay_ms: u32,
    lethon_guid: Option<ObjectGuid>,
}

impl SpiritShadeAi {
    pub(super) fn new() -> Self {
        Self {
            delay_ms: 2500,
            lethon_guid: None,
        }
    }
}

/// `npc_shade_of_taerarAI` state (`boss_taerar.cpp` 140-150).
pub(crate) struct ShadeOfTaerarAi {
    acid_breath_timer_ms: u32,
    poison_cloud_timer_ms: u32,
}

impl ShadeOfTaerarAi {
    pub(super) fn new() -> Self {
        Self {
            acid_breath_timer_ms: 0,
            poison_cloud_timer_ms: 0,
        }
    }
}

/// `npc_demented_druidAI` state (`boss_ysondre.cpp` 99-106).
#[allow(clippy::struct_field_names)]
pub(crate) struct DementedDruidAi {
    curse_timer_ms: u32,
    moonfire_timer_ms: u32,
    silence_timer_ms: u32,
}

impl DementedDruidAi {
    pub(super) fn new() -> Self {
        Self {
            curse_timer_ms: 0,
            moonfire_timer_ms: 0,
            silence_timer_ms: 0,
        }
    }
}

/// `npc_invaderAI` state (`elemental_invasions.cpp` 158-178), shared by the four
/// invader scripts; the `m_uiEventIndex` ctor arg becomes one ctor per script.
pub(crate) struct InvaderAi {
    event_index: u32,
    chilled_timer_ms: u32,
    shock_timer_ms: u32,
    knockdown_timer_ms: u32,
    whirlwind_timer_ms: u32,
    blast_wave_timer_ms: u32,
    shield_timer_ms: u32,
}

impl InvaderAi {
    pub(super) fn new_water() -> Self {
        Self::with_index(INVADER_EVENT_WATER)
    }
    pub(super) fn new_air() -> Self {
        Self::with_index(INVADER_EVENT_AIR)
    }
    pub(super) fn new_fire() -> Self {
        Self::with_index(INVADER_EVENT_FIRE)
    }
    pub(super) fn new_earth() -> Self {
        Self::with_index(INVADER_EVENT_EARTH)
    }
    fn with_index(index: u32) -> Self {
        Self {
            event_index: index,
            chilled_timer_ms: 0,
            shock_timer_ms: 0,
            knockdown_timer_ms: 0,
            whirlwind_timer_ms: 0,
            blast_wave_timer_ms: 0,
            shield_timer_ms: 0,
        }
    }
}

/// `npc_j_eevee_dreadsteedAI` state (`npc_j_eevee.h` 34-46).
/// `guidPlayer` is written by the external `SetPlayerGuid` (NODISP, NOTE-1).
pub(crate) struct JeeveeDreadsteedAi {
    player_guid: Option<ObjectGuid>,
    wait_timer_ms: u32,
    current_point: u8,
    waypoint_reached: bool,
}

impl JeeveeDreadsteedAi {
    pub(super) fn new() -> Self {
        Self {
            player_guid: None,
            wait_timer_ms: 3500,
            current_point: 0,
            waypoint_reached: true,
        }
    }
}

/// `npc_j_eevee_scholomanceAI` state (`npc_j_eevee.h` 48-60).
pub(crate) struct JeeveeScholomanceAi {
    player_guid: Option<ObjectGuid>,
    wait_timer_ms: u32,
    attack_repeat_timer_ms: u32,
    current_point: u8,
    waypoint_reached: bool,
    finished: bool,
}

impl JeeveeScholomanceAi {
    pub(super) fn new() -> Self {
        Self {
            player_guid: None,
            wait_timer_ms: 4000,
            attack_repeat_timer_ms: 1000,
            current_point: 0,
            waypoint_reached: true,
            finished: false,
        }
    }
}

// ===== state structs: npcs_special =====

/// `npc_chicken_cluckAI` state (`npcs_special.cpp` 53-57).
pub(crate) struct ChickenCluckAi {
    reset_flag_timer_ms: u32,
}

impl ChickenCluckAi {
    pub(super) fn new() -> Self {
        Self {
            reset_flag_timer_ms: 20_000,
        }
    }
}

/// `npc_doctorAI` state (`npcs_special.cpp` 188-219).
/// `m_vPatientSummonCoordinates` binds by entry at ctor (NOTE-4: `is_alliance`
/// must be set from entry 12939 at bind); `m_uiSummonPatientCount` is
/// reset-only in the fork (`BeginEvent` zeroes it) so it inits 0 here.
pub(crate) struct DoctorAi {
    player_guid: Option<ObjectGuid>,
    summon_timer_ms: u32,
    summon_count: u32,
    died_count: u32,
    saved_count: u32,
    patient_guids: Vec<ObjectGuid>,
    is_alliance: bool,
}

impl DoctorAi {
    pub(super) fn new() -> Self {
        Self {
            player_guid: None,
            summon_timer_ms: 10_000,
            summon_count: 0,
            died_count: 0,
            saved_count: 0,
            patient_guids: Vec::new(),
            is_alliance: false,
        }
    }
}

/// `npc_injured_patientAI` state (`npcs_special.cpp` 225-231).
pub(crate) struct InjuredPatientAi {
    doctor_guid: Option<ObjectGuid>,
    is_saved: bool,
}

impl InjuredPatientAi {
    pub(super) fn new() -> Self {
        Self {
            doctor_guid: None,
            is_saved: false,
        }
    }
}

/// `npc_tonk_mineAI` state (`npcs_special.cpp` 518-523).
pub(crate) struct TonkMineAi {
    arm_timer_ms: u32,
    armed: bool,
}

impl TonkMineAi {
    pub(super) fn new() -> Self {
        Self {
            arm_timer_ms: 3000,
            armed: false,
        }
    }
}

/// `npc_tonk_mortarAI` state (`npcs_special.cpp` 568-573).
pub(crate) struct TonkMortarAi {
    explosion_timer_ms: u32,
    exploded: bool,
}

impl TonkMortarAi {
    pub(super) fn new() -> Self {
        Self {
            explosion_timer_ms: 1500,
            exploded: false,
        }
    }
}

/// `npc_steam_tonkAI` state (`npcs_special.cpp` 603-607).
pub(crate) struct SteamTonkAi {
    possessed_check_ms: u32,
}

impl SteamTonkAi {
    pub(super) fn new() -> Self {
        Self {
            possessed_check_ms: 3000,
        }
    }
}

/// `npc_felhound_minionAI` state (`npcs_special.cpp` 634-648).
pub(crate) struct FelhoundMinionAi {
    mana_burn_timer_ms: u32,
}

impl FelhoundMinionAi {
    pub(super) fn new() -> Self {
        Self {
            mana_burn_timer_ms: 0,
        }
    }
}

/// `npc_gnomish_battle_chickenAI` state (`npcs_special.cpp` 680-702).
pub(crate) struct BattleChickenAi {
    squawk_timer_ms: u32,
    fury_timer_ms: u32,
    squawk_done: bool,
    fury_ready: bool,
}

impl BattleChickenAi {
    pub(super) fn new() -> Self {
        Self {
            squawk_timer_ms: 0,
            fury_timer_ms: 0,
            squawk_done: false,
            fury_ready: true,
        }
    }
}

/// `npc_arcanite_dragonlingAI` state (`npcs_special.cpp` 760-770).
pub(crate) struct ArcaniteDragonlingAi {
    buffet_timer_ms: u32,
    breath_timer_ms: u32,
}

impl ArcaniteDragonlingAi {
    pub(super) fn new() -> Self {
        Self {
            buffet_timer_ms: 5000,
            breath_timer_ms: 0,
        }
    }
}

/// `npc_emerald_dragon_whelpAI` state (`npcs_special.cpp` 811-825).
pub(crate) struct EmeraldWhelpAi {
    acid_spit_timer_ms: u32,
}

impl EmeraldWhelpAi {
    pub(super) fn new() -> Self {
        Self {
            acid_spit_timer_ms: 1000,
        }
    }
}

/// `npc_cannonball_runnerAI`: no member state (`npcs_special.cpp` 853-872).
/// STATELESS (only ctor setup + overrides).
/// `npc_the_cleanerAI` state (`npcs_special.cpp` 893-898).
pub(crate) struct CleanerAi {
    despawn_timer_ms: u32,
}

impl CleanerAi {
    pub(super) fn new() -> Self {
        Self {
            despawn_timer_ms: 3000,
        }
    }
}

/// `npc_pats_firework_guyAI` state (`npcs_special.cpp` 984-1007).
pub(crate) struct FireworkGuyAi {
    exists: bool,
    is_lucky: bool,
    done: bool,
    index: u8,
}

impl FireworkGuyAi {
    pub(super) fn new() -> Self {
        Self {
            exists: false,
            is_lucky: false,
            done: false,
            index: 0,
        }
    }
}

/// `npc_summon_possessedAI`: no member state (`npcs_special.cpp` 1148-1152).
/// STATELESS (empty `Reset` + `JustDied` only).
/// `npc_riggle_bassbaitAI` state (`npcs_special.cpp` 1186-1202).
pub(crate) struct RiggleBassbaitAi {
    timer_ms: u32,
}

impl RiggleBassbaitAi {
    pub(super) fn new() -> Self {
        Self { timer_ms: 0 }
    }
}

/// `npc_target_dummyAI` state (`npcs_special.cpp` 1295-1301).
/// `m_spawnEffect`/`m_passiveSpell` are entry-gated at bind (NOTE-4).
pub(crate) struct TargetDummyAi {
    stay_time_ms: u32,
    active: bool,
    spawn_effect: u32,
    passive_spell: u32,
}

impl TargetDummyAi {
    pub(super) fn new() -> Self {
        Self {
            stay_time_ms: 15_000,
            active: true,
            spawn_effect: DUMMY_SPELL_SPAWN_EFFECT,
            passive_spell: DUMMY_SPELL_PASSIVE,
        }
    }
}

/// `npc_shahramAI` state (`npcs_special.cpp` 1379-1404).
pub(crate) struct ShahramAi {
    despawn_timer_ms: u32,
    combat_despawn_timer_ms: u32,
    cast_buff: bool,
    cast_debuff: bool,
}

impl ShahramAi {
    pub(super) fn new() -> Self {
        Self {
            despawn_timer_ms: 10_000,
            combat_despawn_timer_ms: 5000,
            cast_buff: false,
            cast_debuff: false,
        }
    }
}

/// `npc_goblin_land_mineAI` state (`npcs_special.cpp` 1494-1513).
pub(crate) struct GoblinLandMineAi {
    detonation: bool,
    armed: bool,
    despawn: bool,
    detonation_timer_ms: u32,
    arm_timer_ms: u32,
    despawn_timer_ms: u32,
}

impl GoblinLandMineAi {
    pub(super) fn new() -> Self {
        Self {
            detonation: false,
            armed: false,
            despawn: false,
            detonation_timer_ms: 500,
            arm_timer_ms: 10_000,
            despawn_timer_ms: 70_000,
        }
    }
}

/// `npc_sickly_critterAI` state (`npcs_special.cpp` 1608-1616).
/// `team` mirrors fork `Team` (0 alliance, 1 horde).
pub(crate) struct SicklyCritterAi {
    is_hit: bool,
    modify: bool,
    timer_ms: u32,
    team: u32,
    player_guid: Option<ObjectGuid>,
}

impl SicklyCritterAi {
    pub(super) fn new() -> Self {
        Self {
            is_hit: false,
            modify: false,
            timer_ms: 1500,
            team: 0,
            player_guid: None,
        }
    }
}

/// `npc_goblin_bomb_dispenserAI` state (`npcs_special.cpp` 1708-1722).
pub(crate) struct BombDispenserAi {
    exploded: bool,
    alive_timer_ms: u32,
}

impl BombDispenserAi {
    pub(super) fn new() -> Self {
        Self {
            exploded: false,
            alive_timer_ms: 60_000,
        }
    }
}

/// `npc_explosive_sheepAI` state (`npcs_special.cpp` 1769-1783).
pub(crate) struct ExplosiveSheepAi {
    exploded: bool,
    alive_timer_ms: u32,
}

impl ExplosiveSheepAi {
    pub(super) fn new() -> Self {
        Self {
            exploded: false,
            alive_timer_ms: 180_000,
        }
    }
}

/// `npc_kwee_peddlefeetAI` (`npcs_special.cpp` 1860-1874): STATELESS.
/// `m_winningFaction`/`m_winningZone` feed saved-var/event helpers only
/// (dropped; see `kwee_set_variables`); hooks below carry no state.
/// `npc_oozeling_jubjubAI` state (`npcs_special.cpp` 2050-2055).
pub(crate) struct OozelingJubjubAi {
    return_timer_ms: u32,
}

impl OozelingJubjubAi {
    pub(super) fn new() -> Self {
        Self { return_timer_ms: 0 }
    }
}

// ===== state structs: scourge invasion + war effort =====

/// `MouthAI` state (`scourge_invasion.cpp` 282-291).
/// `EventMap` event `EVENT_MOUTH_OF_KELTHUZAD_YELL` (7) -> one u32 timer.
pub(crate) struct MouthAi {
    yell_timer_ms: u32,
}

impl MouthAi {
    pub(super) fn new() -> Self {
        Self { yell_timer_ms: 0 }
    }
}

/// `NecropolisAI`: no member state (`scourge_invasion.cpp` 338-344). STATELESS.
/// `NecropolisProxyAI`: no member state (439-446). STATELESS.
/// `NecropolisRelayAI`: no member state (482-489). STATELESS.
/// `NecropolisHealthAI` state (`scourge_invasion.cpp` 365-371).
pub(crate) struct NecropolisHealthAi {
    zapped: i32,
}

impl NecropolisHealthAi {
    pub(super) fn new() -> Self {
        Self { zapped: 0 }
    }
}

/// `NecroticShard` state (`scourge_invasion.cpp` 525-550).
/// `EventMap` events `EVENT_SHARD_MINION_SPAWNER_SMALL` (1) and
/// `EVENT_SHARD_MINION_SPAWNER_BUTTRESS` (2) -> two u32 timers + arms.
/// `m_uiFinders` feeds the bind-only `GetFindersAmount()` (dropped).
pub(crate) struct NecroticShardAi {
    camp_type: u32,
    spawner_small_timer_ms: u32,
    spawner_buttress_timer_ms: u32,
    spawner_small_on: bool,
    spawner_buttress_on: bool,
}

impl NecroticShardAi {
    pub(super) fn new() -> Self {
        Self {
            camp_type: 0,
            spawner_small_timer_ms: 0,
            spawner_buttress_timer_ms: 0,
            spawner_small_on: false,
            spawner_buttress_on: false,
        }
    }
}

/// `MinionspawnerAI`: `EventMap` event `EVENT_SPAWNER_SUMMON_MINION` (3).
pub(crate) struct MinionSpawnerAi {
    summon_timer_ms: u32,
    summon_on: bool,
}

impl MinionSpawnerAi {
    pub(super) fn new() -> Self {
        Self {
            summon_timer_ms: 2000,
            summon_on: true,
        }
    }
}

/// `npc_cultist_engineer` state (`scourge_invasion.cpp` 785-791).
/// `EventMap` event `EVENT_CULTIST_CHANNELING` (5) -> one u32 timer.
pub(crate) struct CultistEngineerAi {
    channeling_timer_ms: u32,
    channeling_on: bool,
}

impl CultistEngineerAi {
    pub(super) fn new() -> Self {
        Self {
            channeling_timer_ms: 0,
            channeling_on: false,
        }
    }
}

/// `ScourgeMinion` state (`scourge_invasion.cpp` 863-885).
/// `EventMap` events: `EVENT_DOOM_MINDFLAY` (20), `EVENT_DOOM_FEAR` (21),
/// `EVENT_DOOM_START_ATTACK` (22), `EVENT_MINION_FLAMESHOCKERS_TOUCH` (50),
/// `EVENT_MINION_FLAMESHOCKERS_DESPAWN` (51) -> entry-gated u32 timers.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct ScourgeMinionAi {
    mindflay_timer_ms: u32,
    fear_timer_ms: u32,
    start_attack_timer_ms: u32,
    touch_timer_ms: u32,
    flameshocker_despawn_timer_ms: u32,
    mindflay_on: bool,
    fear_on: bool,
    start_attack_on: bool,
    touch_on: bool,
    flameshocker_despawn_on: bool,
}

impl ScourgeMinionAi {
    pub(super) fn new() -> Self {
        Self {
            mindflay_timer_ms: 0,
            fear_timer_ms: 0,
            start_attack_timer_ms: 0,
            touch_timer_ms: 0,
            flameshocker_despawn_timer_ms: 0,
            mindflay_on: false,
            fear_on: false,
            start_attack_on: false,
            touch_on: false,
            flameshocker_despawn_on: false,
        }
    }
}

/// `PallidHorrorAI` state (`scourge_invasion.cpp` 1152-1180).
/// `EventMap` events: `EVENT_PALLID_RANDOM_YELL` (52),
/// `EVENT_PALLID_SPELL_DAMAGE_VS_GUARDS` (53),
/// `EVENT_PALLID_SUMMON_FLAMESHOCKER` (56) -> three u32 timers.
pub(crate) struct PallidHorrorAi {
    yell_timer_ms: u32,
    damage_timer_ms: u32,
    summon_timer_ms: u32,
    flameshockers: Vec<ObjectGuid>,
}

impl PallidHorrorAi {
    pub(super) fn new() -> Self {
        Self {
            yell_timer_ms: 5000,
            damage_timer_ms: 5000,
            summon_timer_ms: 5000,
            flameshockers: Vec::new(),
        }
    }
}

/// `npc_AQwar_collectorAI` state (`world_event_wareffort.cpp` 278-307).
/// `resourceType` mirrors `WarEffortItemType` (0 BAR, 1 HERBS, 2 SKINS,
/// 3 COOKING, 4 BANDAGES); `team` mirrors `TeamId` (0 alliance, 1 horde).
pub(crate) struct AqCollectorAi {
    resource_item: u32,
    resource_type: u32,
    team: u32,
    update_timer_ms: u32,
}

impl AqCollectorAi {
    pub(super) fn new() -> Self {
        Self {
            resource_item: 0,
            resource_type: 0,
            team: 1,
            update_timer_ms: 0,
        }
    }
}

/// `npc_resonating_CrystalAI` state (`world_event_wareffort.cpp` 699-711).
/// `SPELL_WHISPERINGS` is zone-gated at bind (NOTE-4; defaults to Silithus).
pub(crate) struct ResonatingCrystalAi {
    player_detected: bool,
    check_timer_ms: u32,
    whisperings_timer_ms: u32,
    whisper_spell: u32,
}

impl ResonatingCrystalAi {
    pub(super) fn new() -> Self {
        Self {
            player_detected: false,
            check_timer_ms: 2000,
            whisperings_timer_ms: 1000,
            whisper_spell: RESON_SPELL_WHISPER_4,
        }
    }
}

/// `npc_infantrymanAI` + subclass state (`world_event_wareffort.cpp` 836-858,
/// 1062-1151), shared by the four infantry scripts; `kind` selects the origin
/// and emote (0 ironforge, 1 orgrimmar, 2 rifleman, 3 priestess).
/// `m_ReadyEmoteState` values need the emote-state table (NOTE-7). The priestess
/// shadow `m_movedIntoPosition` is write-only in the fork (dropped).
pub(crate) struct InfantrymanAi {
    kind: u32,
    moved_into_position: bool,
    clockwise: bool,
    ready_emote: u32,
    saurfang_dist: f32,
    saurfang_angle: f32,
    following_saurfang: bool,
    saurfang_guid: Option<ObjectGuid>,
    priest_index: u8,
}

impl InfantrymanAi {
    pub(super) fn new_ironforge() -> Self {
        Self::with_kind(0, true)
    }
    pub(super) fn new_orgrimmar() -> Self {
        Self::with_kind(1, false)
    }
    pub(super) fn new_rifleman() -> Self {
        Self::with_kind(2, false)
    }
    pub(super) fn new_priestess() -> Self {
        Self::with_kind(3, true)
    }
    fn with_kind(kind: u32, clockwise: bool) -> Self {
        // Fork per-kind `m_ReadyEmoteState` (world_event_wareffort.cpp:
        // 1067/1079/1091/1112): ironforge 333, orgrimmar 375, rifleman
        // 214, priestess 313 (`SharedDefines.h`: 333/375/214/313).
        let ready_emote = match kind {
            0 => 333,
            1 => 375,
            2 => 214,
            _ => 313,
        };
        Self {
            kind,
            moved_into_position: false,
            clockwise,
            ready_emote,
            saurfang_dist: 0.0,
            saurfang_angle: 0.0,
            following_saurfang: false,
            saurfang_guid: None,
            priest_index: 0,
        }
    }
    /// Home-march origin per kind (`world_event_wareffort.cpp` 1065/1076/1088):
    /// ironforge (-6969.21, 962.33, 11.88), orgrimmar/rifleman
    /// (-6975.30, 940.14, 13.14); priestess has none (follows its own index).
    fn origin(kind: u32) -> (f32, f32, f32) {
        match kind {
            0 => (-6_969.21, 962.33, 11.88),
            1 | 2 => (-6_975.30, 940.14, 13.14),
            _ => (0.0, 0.0, 0.0),
        }
    }
}

/// `npc_aqwar_saurfangAI` state (`world_event_wareffort.cpp` 1200-1233).
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct SaurfangAi {
    cenarion_warn: bool,
    final_battle: bool,
    speech_delay_ms: u32,
    speech_step: u32,
    in_speech: bool,
    moving_to_gate: bool,
    move_point: u32,
    move_point_reached: bool,
    movement_paused: bool,
    last_wave: bool,
    mortal_strike_timer_ms: u32,
    roar_timer_ms: u32,
    charge_timer_ms: u32,
    cleave_timer_ms: u32,
}

impl SaurfangAi {
    pub(super) fn new() -> Self {
        Self {
            cenarion_warn: false,
            final_battle: false,
            speech_delay_ms: 120_000,
            speech_step: 0,
            in_speech: false,
            moving_to_gate: false,
            move_point: 0,
            move_point_reached: true,
            movement_paused: false,
            last_wave: false,
            mortal_strike_timer_ms: 0,
            roar_timer_ms: 0,
            charge_timer_ms: 0,
            cleave_timer_ms: 0,
        }
    }
}

/// `npc_aqwar_cenarionhold_attackAI` state (`world_event_wareffort.cpp` 1439-1456).
pub(crate) struct CenarionAttackAi {
    time_until_wave_ms: u32,
    wave_count: u32,
    max_wave_count: u32,
}

impl CenarionAttackAi {
    pub(super) fn new() -> Self {
        Self {
            time_until_wave_ms: 60_000,
            wave_count: 1,
            max_wave_count: 12,
        }
    }
}

// ---- firework table (npcs_special.cpp 948-982) ----

const FIREWORK_ENTRIES: [u32; 25] = [
    15_872, 15_873, 15_874, 15_875, 15_876, 15_877, 15_879, 15_880, 15_881, 15_882, 15_883, 15_884,
    15_885, 15_886, 15_887, 15_888, 15_889, 15_890, 15_911, 15_912, 15_913, 15_914, 15_915, 15_916,
    15_918,
];
const FIREWORK_SPELLS: [[u32; 5]; 25] = [
    [26_357, 26_303, 26_302, 26_300, 26_301],
    [26_360, 26_308, 26_307, 26_306, 26_305],
    [26_358, 26_312, 26_311, 26_310, 26_309],
    [26_359, 26_316, 26_315, 26_314, 26_313],
    [26_361, 26_320, 26_319, 26_318, 26_317],
    [26_362, 26_324, 26_323, 26_322, 26_321],
    [26_344, 0, 0, 0, 0],
    [26_345, 0, 0, 0, 0],
    [26_346, 0, 0, 0, 0],
    [26_347, 0, 0, 0, 0],
    [26_349, 0, 0, 0, 0],
    [26_348, 0, 0, 0, 0],
    [26_351, 0, 0, 0, 0],
    [26_352, 0, 0, 0, 0],
    [26_353, 0, 0, 0, 0],
    [26_354, 0, 0, 0, 0],
    [26_355, 0, 0, 0, 0],
    [26_356, 0, 0, 0, 0],
    [26_487, 26_486, 26_485, 26_484, 26_483],
    [26_495, 26_494, 26_493, 26_492, 26_491],
    [26_500, 26_499, 26_498, 26_497, 26_496],
    [26_505, 26_504, 26_503, 26_502, 26_501],
    [26_510, 26_509, 26_508, 26_507, 26_506],
    [26_515, 26_514, 26_513, 26_512, 26_511],
    [26_487, 26_509, 26_508, 26_484, 26_483],
];
const FIREWORK_CLUSTER: [bool; 25] = [
    true, true, true, true, true, true, false, false, false, false, false, false, false, false,
    false, false, false, false, true, true, true, true, true, true, true,
];
const FIREWORK_LARGE: [bool; 25] = [
    false, false, false, false, false, false, false, false, false, false, false, false, true, true,
    true, true, true, true, true, true, true, true, true, true, true,
];

// ---- `impl Map` creature-script bodies ----

impl Map {
    // ===== lane cai_world (bodies) =====
    // ---- dragons of nightmare ----

    fn emeriss_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EmerissAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DragonEmeriss(s)) => Some(s),
            _ => None,
        })
    }

    fn lethon_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut LethonAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DragonLethon(s)) => Some(s),
            _ => None,
        })
    }

    fn taerar_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TaerarAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DragonTaerar(s)) => Some(s),
            _ => None,
        })
    }

    fn ysondre_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut YsondreAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DragonYsondre(s)) => Some(s),
            _ => None,
        })
    }

    fn dream_fog_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DreamFogAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DreamFog(s)) => Some(s),
            _ => None,
        })
    }

    fn spirit_shade_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SpiritShadeAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SpiritShade(s)) => Some(s),
            _ => None,
        })
    }

    fn shade_of_taerar_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ShadeOfTaerarAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ShadeOfTaerar(s)) => Some(s),
            _ => None,
        })
    }

    fn demented_druid_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DementedDruidAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DementedDruid(s)) => Some(s),
            _ => None,
        })
    }

    /// `boss_emerissAI::Reset` (`boss_emeriss.cpp` 25-31).
    pub(super) fn emeriss_reset(&mut self, guid: ObjectGuid) {
        let noxious = self.rng.urand(7000, 10_000);
        let volatile = self.rng.urand(11_000, 13_000);
        if let Some(s) = self.emeriss_state_mut(guid) {
            s.base.aura_nature_timer_ms = 0;
            s.base.seeping_fog_timer_ms = 20_000;
            s.base.noxious_breath_timer_ms = noxious;
            s.base.tail_sweep_timer_ms = 10_000;
            s.base.summon_player_timer_ms = 0;
            s.base.event_counter = 1;
            s.emeriss_aura_timer_ms = 0;
            s.volatile_infection_timer_ms = volatile;
        }
    }

    /// `boss_emerissAI::Aggro` (33-38): base mark + text.
    pub(super) fn emeriss_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Base `Aggro`: `MARK_OF_NATURE` with `CF_TRIGGERED | CF_AURA_NOT_PRESENT`;
        // triggered-ness/aura-presence are not modeled (NOTE-8).
        self.do_cast_spell_if_can(guid, DON_SPELL_MARK_OF_NATURE, CastTarget::SelfCast);
        self.do_script_text(EMERISS_SAY_AGGRO, guid, None, -1);
    }

    /// `boss_emerissAI::DoSpecialAbility` (40-50).
    fn emeriss_special(&mut self, guid: ObjectGuid) -> bool {
        if self.do_cast_spell_if_can(
            guid,
            EMERISS_SPELL_CORRUPTION_OF_EARTH,
            CastTarget::SelfCast,
        ) {
            self.do_script_text(EMERISS_SAY_CORRUPTION, guid, None, -1);
            return true;
        }
        false
    }

    /// `boss_emerissAI::UpdateDragonAI` (52-71; `<=` semantics).
    fn emeriss_dragon_update(&mut self, guid: ObjectGuid, diff_ms: u32) -> bool {
        let aura_due = {
            let Some(s) = self.emeriss_state_mut(guid) else {
                return true;
            };
            if s.emeriss_aura_timer_ms <= diff_ms {
                true
            } else {
                s.emeriss_aura_timer_ms -= diff_ms;
                false
            }
        };
        if aura_due && self.do_cast_spell_if_can(guid, EMERISS_SPELL_AURA, CastTarget::SelfCast) {
            if let Some(s) = self.emeriss_state_mut(guid) {
                s.emeriss_aura_timer_ms = 10_000;
            }
        }
        let vol_due = {
            let Some(s) = self.emeriss_state_mut(guid) else {
                return true;
            };
            if s.volatile_infection_timer_ms <= diff_ms {
                true
            } else {
                s.volatile_infection_timer_ms -= diff_ms;
                false
            }
        };
        if vol_due {
            // `SELECT_FLAG_PLAYER_NOT_GM` = 0x200.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x200) {
                if self.do_cast_spell_if_can(
                    guid,
                    EMERISS_SPELL_VOLATILE_INFECTION,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(10_000, 16_000);
                    if let Some(s) = self.emeriss_state_mut(guid) {
                        s.volatile_infection_timer_ms = next;
                    }
                }
            }
        }
        true
    }

    /// Base `UpdateAI` (`boss_dragon_of_nightmare.cpp` 57-120) for Emeriss.
    #[allow(clippy::cast_precision_loss)] // `counter as f32` threshold math
    pub(super) fn emeriss_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Aura of nature (`<=`).
        let aura_due = {
            let Some(s) = self.emeriss_state_mut(guid) else {
                return;
            };
            if s.base.aura_nature_timer_ms <= diff_ms {
                true
            } else {
                s.base.aura_nature_timer_ms -= diff_ms;
                false
            }
        };
        if aura_due
            && self.do_cast_spell_if_can(guid, DON_SPELL_AURA_OF_NATURE, CastTarget::SelfCast)
        {
            let next = self.rng.urand(3000, 5000);
            if let Some(s) = self.emeriss_state_mut(guid) {
                s.base.aura_nature_timer_ms = next;
            }
        }
        // `EnterEvadeIfOutOfHomeArea` (S-41G home-range model:
        // spawn-flag + home-area compare).
        self.enter_evade_if_out_of_home_area(guid);
        // 25% event steps via `DoSpecialAbility`.
        let counter = self
            .emeriss_state_mut(guid)
            .map_or(4, |s| s.base.event_counter);
        if counter <= 3
            && self.creature_health_percent(guid) < 100.0 - counter as f32 * 25.0
            && self.emeriss_special(guid)
        {
            if let Some(s) = self.emeriss_state_mut(guid) {
                s.base.event_counter += 1;
            }
        }
        if !self.emeriss_dragon_update(guid, diff_ms) {
            return;
        }
        self.dragon_melee_tail(guid, victim, diff_ms, 0);
    }

    /// Shared tail of the base `UpdateAI`: summon-player leash punish, seeping
    /// fog, noxious breath, tail sweep. `kind` selects the owning drake struct
    /// (0 emeriss, 1 lethon, 2 taerar, 3 ysondre) for timer state.
    fn dragon_melee_tail(&mut self, guid: ObjectGuid, victim: ObjectGuid, diff_ms: u32, kind: u32) {
        // fork: melee needs reach AND line of sight.
        let reachable =
            self.can_reach_melee(guid, victim) && self.units_in_line_of_sight(guid, victim);
        if reachable {
            self.dragon_set_summon_ms(guid, kind, 0);
        } else {
            let summon_ms = match kind {
                0 => self
                    .emeriss_state_mut(guid)
                    .map(|s| s.base.summon_player_timer_ms),
                1 => self
                    .lethon_state_mut(guid)
                    .map(|s| s.base.summon_player_timer_ms),
                2 => self
                    .taerar_state_mut(guid)
                    .map(|s| s.base.summon_player_timer_ms),
                _ => self
                    .ysondre_state_mut(guid)
                    .map(|s| s.base.summon_player_timer_ms),
            }
            .unwrap_or(0);
            let accum = summon_ms.saturating_add(diff_ms);
            if accum > 6000 {
                if self.do_cast_spell_if_can(
                    guid,
                    DON_SPELL_SUMMON_PLAYER,
                    CastTarget::Unit(victim),
                ) {
                    self.dragon_set_summon_ms(guid, kind, 0);
                } else {
                    self.dragon_set_summon_ms(guid, kind, accum);
                }
            } else {
                self.dragon_set_summon_ms(guid, kind, accum);
            }
        }
        // Seeping fog (`<=`; 2*MINUTE*IN_MILLISECONDS + 300 = 120_300).
        let fog_due = self.dragon_timer_due(guid, kind, 1, diff_ms);
        if fog_due {
            // Fork casts are `CF_TRIGGERED`; not modeled (NOTE-8).
            self.do_cast_spell_if_can(guid, DON_SPELL_SEEPING_FOG_RIGHT, CastTarget::SelfCast);
            self.do_cast_spell_if_can(guid, DON_SPELL_SEEPING_FOG_LEFT, CastTarget::SelfCast);
            self.dragon_set_timer(guid, kind, 1, 120_300);
        }
        // Noxious breath (`<=`).
        let nox_due = self.dragon_timer_due(guid, kind, 2, diff_ms);
        if nox_due
            && self.do_cast_spell_if_can(guid, DON_SPELL_NOXIOUS_BREATH, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(9000, 11_000);
            self.dragon_set_timer(guid, kind, 2, next);
        }
        // Tail sweep (`<=`).
        let tail_due = self.dragon_timer_due(guid, kind, 3, diff_ms);
        if tail_due && self.do_cast_spell_if_can(guid, DON_SPELL_TAIL_SWEEP, CastTarget::SelfCast) {
            let next = self.rng.urand(6000, 8000);
            self.dragon_set_timer(guid, kind, 3, next);
        }
    }

    fn dragon_set_summon_ms(&mut self, guid: ObjectGuid, kind: u32, value: u32) {
        match kind {
            0 => {
                if let Some(s) = self.emeriss_state_mut(guid) {
                    s.base.summon_player_timer_ms = value;
                }
            }
            1 => {
                if let Some(s) = self.lethon_state_mut(guid) {
                    s.base.summon_player_timer_ms = value;
                }
            }
            2 => {
                if let Some(s) = self.taerar_state_mut(guid) {
                    s.base.summon_player_timer_ms = value;
                }
            }
            _ => {
                if let Some(s) = self.ysondre_state_mut(guid) {
                    s.base.summon_player_timer_ms = value;
                }
            }
        }
    }

    /// Base-timer access by slot (0 aura-of-nature, 1 seeping fog, 2 noxious, 3 tail).
    fn dragon_timer_due(&mut self, guid: ObjectGuid, kind: u32, slot: u32, diff_ms: u32) -> bool {
        let current = match kind {
            0 => self.emeriss_state_mut(guid).map(|s| match slot {
                0 => s.base.aura_nature_timer_ms,
                1 => s.base.seeping_fog_timer_ms,
                2 => s.base.noxious_breath_timer_ms,
                _ => s.base.tail_sweep_timer_ms,
            }),
            1 => self.lethon_state_mut(guid).map(|s| match slot {
                0 => s.base.aura_nature_timer_ms,
                1 => s.base.seeping_fog_timer_ms,
                2 => s.base.noxious_breath_timer_ms,
                _ => s.base.tail_sweep_timer_ms,
            }),
            2 => self.taerar_state_mut(guid).map(|s| match slot {
                0 => s.base.aura_nature_timer_ms,
                1 => s.base.seeping_fog_timer_ms,
                2 => s.base.noxious_breath_timer_ms,
                _ => s.base.tail_sweep_timer_ms,
            }),
            _ => self.ysondre_state_mut(guid).map(|s| match slot {
                0 => s.base.aura_nature_timer_ms,
                1 => s.base.seeping_fog_timer_ms,
                2 => s.base.noxious_breath_timer_ms,
                _ => s.base.tail_sweep_timer_ms,
            }),
        }
        .unwrap_or(0);
        if current <= diff_ms {
            return true;
        }
        self.dragon_set_timer(guid, kind, slot, current - diff_ms);
        false
    }

    fn dragon_set_timer(&mut self, guid: ObjectGuid, kind: u32, slot: u32, value: u32) {
        match kind {
            0 => {
                if let Some(s) = self.emeriss_state_mut(guid) {
                    match slot {
                        0 => s.base.aura_nature_timer_ms = value,
                        1 => s.base.seeping_fog_timer_ms = value,
                        2 => s.base.noxious_breath_timer_ms = value,
                        _ => s.base.tail_sweep_timer_ms = value,
                    }
                }
            }
            1 => {
                if let Some(s) = self.lethon_state_mut(guid) {
                    match slot {
                        0 => s.base.aura_nature_timer_ms = value,
                        1 => s.base.seeping_fog_timer_ms = value,
                        2 => s.base.noxious_breath_timer_ms = value,
                        _ => s.base.tail_sweep_timer_ms = value,
                    }
                }
            }
            2 => {
                if let Some(s) = self.taerar_state_mut(guid) {
                    match slot {
                        0 => s.base.aura_nature_timer_ms = value,
                        1 => s.base.seeping_fog_timer_ms = value,
                        2 => s.base.noxious_breath_timer_ms = value,
                        _ => s.base.tail_sweep_timer_ms = value,
                    }
                }
            }
            _ => {
                if let Some(s) = self.ysondre_state_mut(guid) {
                    match slot {
                        0 => s.base.aura_nature_timer_ms = value,
                        1 => s.base.seeping_fog_timer_ms = value,
                        2 => s.base.noxious_breath_timer_ms = value,
                        _ => s.base.tail_sweep_timer_ms = value,
                    }
                }
            }
        }
    }

    /// `boss_lethonAI::Reset` (`boss_lethon.cpp` 24-29): base + aura strip.
    pub(super) fn lethon_reset(&mut self, guid: ObjectGuid) {
        let noxious = self.rng.urand(7000, 10_000);
        if let Some(s) = self.lethon_state_mut(guid) {
            s.base.aura_nature_timer_ms = 0;
            s.base.seeping_fog_timer_ms = 20_000;
            s.base.noxious_breath_timer_ms = noxious;
            s.base.tail_sweep_timer_ms = 10_000;
            s.base.summon_player_timer_ms = 0;
            s.base.event_counter = 1;
        }
        self.cancel_aura(guid, LETHON_SPELL_SHADOW_BOLT_WHIRL);
    }

    /// `boss_lethonAI::Aggro` (31-37).
    pub(super) fn lethon_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_cast_spell_if_can(guid, DON_SPELL_MARK_OF_NATURE, CastTarget::SelfCast);
        // `CF_TRIGGERED | CF_AURA_NOT_PRESENT`; not modeled (NOTE-8).
        self.do_cast_spell_if_can(guid, LETHON_SPELL_SHADOW_BOLT_WHIRL, CastTarget::SelfCast);
        self.do_script_text(LETHON_SAY_AGGRO, guid, None, -1);
    }

    /// `boss_lethonAI::DoSpecialAbility` (`boss_lethon.cpp` 80-90).
    fn lethon_special(&mut self, guid: ObjectGuid) -> bool {
        if self.do_cast_spell_if_can(guid, LETHON_SPELL_DRAW_SPIRIT, CastTarget::SelfCast) {
            self.do_script_text(LETHON_SAY_SUMMON_SHADE, guid, None, -1);
            return true;
        }
        false
    }

    /// `boss_lethonAI::SpellHitTarget` (39-62): shade mirror of the player.
    pub(super) fn lethon_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != LETHON_SPELL_DRAW_SPIRIT {
            return;
        }
        // Fork shade mirror (boss_lethon.cpp:39-59): player-only
        // gate, then bytes copy, race/gender model + scale/native
        // (`InitPlayerDisplayIds`), then the player's display.
        if !target.is_player() {
            return;
        }
        if let Some(pos) = self.unit_position(target) {
            let created = self.summon_creature(
                LETHON_NPC_SPIRIT_SHADE,
                Position::new(pos.x, pos.y, pos.z, pos.o),
                guid,
                DON_TEMPSUMMON_TIMED_OR_DEAD,
                60_000,
            );
            let bytes = self.object_get_field(target, offsets::UNIT_FIELD_BYTES_0);
            let player_display = self.object_get_field(target, offsets::UNIT_FIELD_DISPLAYID);
            let (race, class, gender) = (bytes & 0xFF, (bytes >> 8) & 0xFF, (bytes >> 16) & 0xFF);
            let (model, scale) =
                self.stores
                    .player_infos
                    .create_info(race, class)
                    .map_or((0, 1.0), |info| {
                        let display = if gender == 1 {
                            info.display_id_f
                        } else {
                            info.display_id_m
                        };
                        (display, self.stores.scale_for_display(display))
                    });
            if let Some(shade) = created {
                let _ = self.object_set_field(shade, u32::from(offsets::UNIT_FIELD_BYTES_0), bytes);
                if model != 0 {
                    let _ = self.object_set_float_value(
                        shade,
                        u32::from(offsets::OBJECT_FIELD_SCALE_X),
                        scale,
                    );
                    let _ = self.object_set_field(
                        shade,
                        u32::from(offsets::UNIT_FIELD_NATIVEDISPLAYID),
                        model,
                    );
                }
                let _ = self.unit_set_display_id(shade, player_display);
                if let Some(s) = self.spirit_shade_state_mut(shade) {
                    s.lethon_guid = Some(guid);
                }
            }
        }
    }

    /// `boss_lethonAI::SummonedMovementInform` (64-69; `uiMotionType` dropped,
    /// `uiPointId` unused in the fork).
    pub(super) fn lethon_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        created: ObjectGuid,
        point_id: u32,
    ) {
        let _ = point_id;
        // NEEDS-MAP-HELPER: fork gates on entry (SPIRIT_SHADE) + `uiMotionType ==
        // FOLLOW_MOTION_TYPE`; no entry/motion-type helpers found.
        self.do_cast_spell_if_can(created, LETHON_SPELL_DARK_OFFERING, CastTarget::Unit(guid));
    }

    /// Base `UpdateAI` for Lethon (no `UpdateDragonAI` override; base returns true).
    #[allow(clippy::cast_precision_loss)] // `counter as f32` threshold math
    pub(super) fn lethon_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.dragon_timer_due(guid, 1, 0, diff_ms)
            && self.do_cast_spell_if_can(guid, DON_SPELL_AURA_OF_NATURE, CastTarget::SelfCast)
        {
            let next = self.rng.urand(3000, 5000);
            self.dragon_set_timer(guid, 1, 0, next);
        }
        // `EnterEvadeIfOutOfHomeArea` (S-41G home-range model:
        // spawn-flag + home-area compare).
        self.enter_evade_if_out_of_home_area(guid);
        let counter = self
            .lethon_state_mut(guid)
            .map_or(4, |s| s.base.event_counter);
        if counter <= 3
            && self.creature_health_percent(guid) < 100.0 - counter as f32 * 25.0
            && self.lethon_special(guid)
        {
            if let Some(s) = self.lethon_state_mut(guid) {
                s.base.event_counter += 1;
            }
        }
        self.dragon_melee_tail(guid, victim, diff_ms, 1);
    }

    /// `boss_taerarAI::Reset` (`boss_taerar.cpp` 34-43).
    pub(super) fn taerar_reset(&mut self, guid: ObjectGuid) {
        let noxious = self.rng.urand(7000, 10_000);
        let arcane = self.rng.urand(11_000, 13_000);
        let roar = self.rng.urand(27_000, 30_000);
        if let Some(s) = self.taerar_state_mut(guid) {
            s.base.aura_nature_timer_ms = 0;
            s.base.seeping_fog_timer_ms = 20_000;
            s.base.noxious_breath_timer_ms = noxious;
            s.base.tail_sweep_timer_ms = 10_000;
            s.base.summon_player_timer_ms = 0;
            s.base.event_counter = 1;
            s.arcane_blast_timer_ms = arcane;
            s.bellowing_roar_timer_ms = roar;
            s.shades_timeout_ms = 0;
            s.shades_dead = 0;
        }
    }

    /// `boss_taerarAI::Aggro` (45-50).
    pub(super) fn taerar_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_cast_spell_if_can(guid, DON_SPELL_MARK_OF_NATURE, CastTarget::SelfCast);
        self.do_script_text(TAERAR_SAY_AGGRO, guid, None, -1);
    }

    /// `boss_taerarAI::DoUnbanish` (93-100).
    fn taerar_do_unbanish(&mut self, guid: ObjectGuid) {
        self.cancel_aura(guid, TAERAR_SPELL_SELF_STUN);
        // Fork unbanish (boss_taerar.cpp:93-100).
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            TAERAR_UNIT_FLAG_NOT_SELECTABLE,
        );
        if let Some(s) = self.taerar_state_mut(guid) {
            s.shades_timeout_ms = 0;
            s.shades_dead = 0;
        }
    }

    /// `boss_taerarAI::EnterEvadeMode` pre-base (52-57).
    pub(super) fn taerar_enter_evade(&mut self, guid: ObjectGuid) {
        self.taerar_do_unbanish(guid);
        // Base `RemoveGuardians()` + `RemoveAurasDueToSpell
        // (MARK_OF_NATURE)` (dragon base evade, 52-57). The guardian call
        // removes guardian-type pets only, and temp-summon guardian typing
        // is an explicit Tier-1 non-goal (`pets.rs`) — a no-op here, named
        // remainder. The mark strip below is ported.
        self.cancel_aura(guid, DON_SPELL_MARK_OF_NATURE);
    }

    /// `boss_taerarAI::DoSpecialAbility` (59-77).
    fn taerar_special(&mut self, guid: ObjectGuid) -> bool {
        if self.do_cast_spell_if_can(guid, TAERAR_SPELL_SELF_STUN, CastTarget::SelfCast) {
            // Fork casts are `CF_TRIGGERED`; not modeled (NOTE-8).
            self.do_cast_spell_if_can(guid, TAERAR_SPELL_SHADE_LEFT, CastTarget::SelfCast);
            self.do_cast_spell_if_can(guid, TAERAR_SPELL_SHADE_RIGHT, CastTarget::SelfCast);
            self.do_cast_spell_if_can(guid, TAERAR_SPELL_SHADE_FRONT, CastTarget::SelfCast);
            // Fork banish (boss_taerar.cpp:59-77).
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                TAERAR_UNIT_FLAG_NOT_SELECTABLE,
            );
            self.do_script_text(TAERAR_SAY_SUMMON_SHADE, guid, None, -1);
            if let Some(s) = self.taerar_state_mut(guid) {
                s.shades_timeout_ms = 120_000;
            }
            return true;
        }
        false
    }

    /// `boss_taerarAI::SummonedCreatureJustDied` (79-91).
    pub(super) fn taerar_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        // NEEDS-MAP-HELPER: fork gates on entry (SHADE_OF_TAERAR); no entry
        // helper found, every summoned death counts.
        let dead = {
            let Some(s) = self.taerar_state_mut(guid) else {
                return;
            };
            s.shades_dead = s.shades_dead.saturating_add(1);
            s.shades_dead
        };
        let _ = victim;
        if dead == 3 {
            self.taerar_do_unbanish(guid);
            // NOTE: `RemoveGuardians()` (cpp 88) is the guardian-pet
            // no-op (see `taerar_enter_evade`).
        }
    }

    /// `boss_taerarAI::UpdateDragonAI` (102-138; `<=` rot timers).
    fn taerar_dragon_update(&mut self, guid: ObjectGuid, diff_ms: u32) -> bool {
        let banished = self
            .taerar_state_mut(guid)
            .map_or(0, |s| s.shades_timeout_ms)
            != 0;
        if banished {
            // `UpdateLeashExtensionTime` while the shades are out
            // (`boss_taerarAI`, banish arm). The fork's 12 s
            // `IsOutOfThreatArea` consumer is unmodeled — named
            // remainder, owner S-42B (threat lane).
            self.update_leash_extension_time(guid);
            let expired = {
                let Some(s) = self.taerar_state_mut(guid) else {
                    return false;
                };
                if s.shades_timeout_ms <= diff_ms {
                    true
                } else {
                    s.shades_timeout_ms -= diff_ms;
                    false
                }
            };
            if expired {
                self.taerar_do_unbanish(guid);
            }
            return false;
        }
        let arcane_due = {
            let Some(s) = self.taerar_state_mut(guid) else {
                return true;
            };
            if s.arcane_blast_timer_ms <= diff_ms {
                true
            } else {
                s.arcane_blast_timer_ms -= diff_ms;
                false
            }
        };
        if arcane_due {
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x200) {
                if self.do_cast_spell_if_can(
                    guid,
                    TAERAR_SPELL_ARCANE_BLAST,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(10_000, 16_000);
                    if let Some(s) = self.taerar_state_mut(guid) {
                        s.arcane_blast_timer_ms = next;
                    }
                }
            }
        }
        let roar_due = {
            let Some(s) = self.taerar_state_mut(guid) else {
                return true;
            };
            if s.bellowing_roar_timer_ms <= diff_ms {
                true
            } else {
                s.bellowing_roar_timer_ms -= diff_ms;
                false
            }
        };
        if roar_due
            && self.do_cast_spell_if_can(guid, TAERAR_SPELL_BELLOWING_ROAR, CastTarget::SelfCast)
        {
            let next = self.rng.urand(25_000, 28_000);
            if let Some(s) = self.taerar_state_mut(guid) {
                s.bellowing_roar_timer_ms = next;
            }
        }
        true
    }

    /// Base `UpdateAI` for Taerar.
    #[allow(clippy::cast_precision_loss)] // `counter as f32` threshold math
    pub(super) fn taerar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.dragon_timer_due(guid, 2, 0, diff_ms)
            && self.do_cast_spell_if_can(guid, DON_SPELL_AURA_OF_NATURE, CastTarget::SelfCast)
        {
            let next = self.rng.urand(3000, 5000);
            self.dragon_set_timer(guid, 2, 0, next);
        }
        // `EnterEvadeIfOutOfHomeArea` (S-41G home-range model:
        // spawn-flag + home-area compare).
        self.enter_evade_if_out_of_home_area(guid);
        let counter = self
            .taerar_state_mut(guid)
            .map_or(4, |s| s.base.event_counter);
        if counter <= 3
            && self.creature_health_percent(guid) < 100.0 - counter as f32 * 25.0
            && self.taerar_special(guid)
        {
            if let Some(s) = self.taerar_state_mut(guid) {
                s.base.event_counter += 1;
            }
        }
        if !self.taerar_dragon_update(guid, diff_ms) {
            return;
        }
        self.dragon_melee_tail(guid, victim, diff_ms, 2);
    }

    /// `boss_ysondreAI::Reset` (`boss_ysondre.cpp` 31-36).
    pub(super) fn ysondre_reset(&mut self, guid: ObjectGuid) {
        let noxious = self.rng.urand(7000, 10_000);
        let wave = self.rng.urand(10_000, 13_000);
        if let Some(s) = self.ysondre_state_mut(guid) {
            s.base.aura_nature_timer_ms = 0;
            s.base.seeping_fog_timer_ms = 20_000;
            s.base.noxious_breath_timer_ms = noxious;
            s.base.tail_sweep_timer_ms = 10_000;
            s.base.summon_player_timer_ms = 0;
            s.base.event_counter = 1;
            s.lightning_wave_timer_ms = wave;
        }
    }

    /// `boss_ysondreAI::Aggro` (38-43).
    pub(super) fn ysondre_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_cast_spell_if_can(guid, DON_SPELL_MARK_OF_NATURE, CastTarget::SelfCast);
        self.do_script_text(YSONDRE_SAY_AGGRO, guid, None, -1);
    }

    /// `boss_ysondreAI::JustSummoned` (45-52): druids join the fight.
    pub(super) fn ysondre_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork gates on entry (DRUID_SPIRIT); no entry helper
        // found, every summon engages.
        if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x200) {
            self.enter_combat(summoned, target);
        }
    }

    /// `boss_ysondreAI::DoSpecialAbility` (54-77).
    fn ysondre_special(&mut self, guid: ObjectGuid) -> bool {
        self.do_cast_spell_if_can(guid, YSONDRE_SPELL_SUMMONDRUIDS, CastTarget::SelfCast);
        // NEEDS-MAP-HELPER: fork counts alive non-GM players on the threat list;
        // no threat-list-scan helper found, fixed warband of 3 kept.
        let attackers: u8 = 3;
        let mut amount = if attackers < 20 {
            ((attackers as f32) * 0.75) as u8
        } else {
            15
        };
        if amount < 3 {
            amount = 3;
        }
        if let Some(pos) = self.unit_position(guid) {
            for _ in 0..amount {
                self.summon_creature(
                    YSONDRE_NPC_DRUID_SPIRIT,
                    Position::new(pos.x, pos.y, pos.z, 0.0),
                    guid,
                    YSONDRE_TEMPSUMMON_TIMED_OOC,
                    30,
                );
            }
        }
        self.do_script_text(YSONDRE_SAY_SUMMON_DRUIDS, guid, None, -1);
        true
    }

    /// `boss_ysondreAI::UpdateDragonAI` (79-97; note `<` semantics here).
    fn ysondre_dragon_update(&mut self, guid: ObjectGuid, diff_ms: u32) -> bool {
        let due = {
            let Some(s) = self.ysondre_state_mut(guid) else {
                return true;
            };
            if s.lightning_wave_timer_ms < diff_ms {
                true
            } else {
                s.lightning_wave_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x200) {
                if self.do_cast_spell_if_can(
                    guid,
                    YSONDRE_SPELL_LIGHTNINGWAVE,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(8000, 12_000);
                    if let Some(s) = self.ysondre_state_mut(guid) {
                        s.lightning_wave_timer_ms = next;
                    }
                }
            }
        }
        true
    }

    /// Base `UpdateAI` for Ysondre.
    #[allow(clippy::cast_precision_loss)] // `counter as f32` threshold math
    pub(super) fn ysondre_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.dragon_timer_due(guid, 3, 0, diff_ms)
            && self.do_cast_spell_if_can(guid, DON_SPELL_AURA_OF_NATURE, CastTarget::SelfCast)
        {
            let next = self.rng.urand(3000, 5000);
            self.dragon_set_timer(guid, 3, 0, next);
        }
        // `EnterEvadeIfOutOfHomeArea` (S-41G home-range model:
        // spawn-flag + home-area compare).
        self.enter_evade_if_out_of_home_area(guid);
        let counter = self
            .ysondre_state_mut(guid)
            .map_or(4, |s| s.base.event_counter);
        if counter <= 3
            && self.creature_health_percent(guid) < 100.0 - counter as f32 * 25.0
            && self.ysondre_special(guid)
        {
            if let Some(s) = self.ysondre_state_mut(guid) {
                s.base.event_counter += 1;
            }
        }
        if !self.ysondre_dragon_update(guid, diff_ms) {
            return;
        }
        self.dragon_melee_tail(guid, victim, diff_ms, 3);
    }

    /// `npc_dream_fogAI::Reset` (137) + `ResetCreature` fold (139; the aura cast
    /// has no dispatcher so it runs here; ctor `SetReactState(AGGRESSIVE)` NOTE-5).
    pub(super) fn dream_fog_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.dream_fog_state_mut(guid) {
            s.change_target_timer_ms = 0;
        }
        // `CF_TRIGGERED | CF_AURA_NOT_PRESENT`; not modeled (NOTE-8).
        self.do_cast_spell_if_can(guid, DON_SPELL_DREAM_FOG_AURA, CastTarget::SelfCast);
    }

    /// `npc_dream_fogAI::AttackedBy` (empty).
    #[allow(clippy::unused_self)]
    pub(super) fn dream_fog_attacked_by(&mut self, guid: ObjectGuid, _attacker: ObjectGuid) {
        let _ = guid;
    }

    /// `npc_dream_fogAI::GetNextTarget` + `ChangeTarget` (143-170).
    fn dream_fog_change_target(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork reads the OWNER (`GetOwner`) and selects a
        // random player from the owner's threat list; no owner helper found.
        // Falls back to the fog's own threat list (`ATTACKING_TARGET_RANDOM` = 0,
        // `SELECT_FLAG_PLAYER_NOT_GM` = 0x200).
        let current = self.unit_victim(guid);
        if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x200) {
            if Some(target) != current {
                // fork: the old victim drops to zero threat before the switch.
                if let Some(victim) = current {
                    self.modify_threat_percent_of(guid, victim, -100);
                }
                self.attack_start(guid, target);
                let next = self.rng.urand(6000, 10_000);
                if let Some(s) = self.dream_fog_state_mut(guid) {
                    s.change_target_timer_ms = next;
                }
            }
        }
    }

    /// `npc_dream_fogAI::UpdatePetAI` (172-181). Pet base (`ScriptedPetAI`)
    /// movement is not modeled here (NOTE-9); the timer logic is transcribed.
    pub(super) fn dream_fog_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.dream_fog_state_mut(guid) else {
                return;
            };
            if s.change_target_timer_ms <= diff_ms {
                true
            } else {
                s.change_target_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.dream_fog_change_target(guid);
        }
        // Fork `IsWithinDistInMap(victim, CONTACT_DISTANCE)` (0.5); contact
        // re-arms the timer without decrementing (exact, no tick-down).
        let victim = self.unit_victim(guid);
        let contact = match (
            self.unit_position(guid),
            victim.and_then(|v| self.unit_position(v)),
        ) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 0.5 * 0.5
            }
            _ => false,
        };
        if contact {
            let next = self.rng.urand(4000, 8000);
            if let Some(s) = self.dream_fog_state_mut(guid) {
                s.change_target_timer_ms = next;
            }
        }
    }

    /// `npc_spirit_shadeAI::Reset` (`boss_lethon.cpp`; visibility NEEDS, NOTE-5).
    pub(super) fn spirit_shade_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.spirit_shade_state_mut(guid) {
            s.delay_ms = 2500;
        }
        // `SetVisibility(VISIBILITY_OFF)` (fork `Reset`).
        self.set_visibility(guid, UnitVisibility::Off);
    }

    /// `npc_spirit_shadeAI::SpellHitTarget`: dark offering lands -> despawn.
    pub(super) fn spirit_shade_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        _target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == LETHON_SPELL_DARK_OFFERING {
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `npc_spirit_shadeAI::UpdateAI` (`boss_lethon.cpp`). `EnterCombat`/
    /// `AttackedBy`/`AttackStart`/`EnterEvadeMode` are empty in the fork
    /// (dropped except the `attack_start` chase-sync note: the shade never
    /// attacks, so no override is emitted).
    pub(super) fn spirit_shade_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let pending = self.spirit_shade_state_mut(guid).map_or(0, |s| s.delay_ms);
        if pending == 0 {
            return;
        }
        if pending > diff_ms {
            if let Some(s) = self.spirit_shade_state_mut(guid) {
                s.delay_ms -= diff_ms;
            }
            return;
        }
        if let Some(s) = self.spirit_shade_state_mut(guid) {
            s.delay_ms = 0;
        }
        // `SetVisibility(VISIBILITY_ON)` on delay expiry (fork `UpdateAI`).
        self.set_visibility(guid, UnitVisibility::On);
        let lethon = self
            .spirit_shade_state_mut(guid)
            .and_then(|s| s.lethon_guid)
            .filter(|l| self.creatures.contains_key(l));
        match lethon {
            Some(lethon) => {
                let near = match (self.unit_position(guid), self.unit_position(lethon)) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        dx * dx + dy * dy <= 5.0 * 5.0
                    }
                    _ => false,
                };
                if near {
                    self.do_cast_spell_if_can(
                        guid,
                        LETHON_SPELL_DARK_OFFERING,
                        CastTarget::Unit(lethon),
                    );
                } else {
                    // `MoveFollow(lethon, 0, 0)` (cpp 114).
                    self.creature_move_follow(guid, lethon, 0.0, 0.0);
                }
            }
            None => self.despawn_creature_now(guid, 0),
        }
    }

    /// `npc_shade_of_taerarAI::Reset` (`boss_taerar.cpp` 146-150; rolls in reset).
    pub(super) fn shade_of_taerar_reset(&mut self, guid: ObjectGuid) {
        let acid = self.rng.urand(10_000, 12_000);
        let cloud = self.rng.urand(8000, 15_000);
        if let Some(s) = self.shade_of_taerar_state_mut(guid) {
            s.acid_breath_timer_ms = acid;
            s.poison_cloud_timer_ms = cloud;
        }
    }

    /// `npc_shade_of_taerarAI::UpdatePetAI` (152-171; `<=`, pet base NOTE-9).
    pub(super) fn shade_of_taerar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let acid_due = {
            let Some(s) = self.shade_of_taerar_state_mut(guid) else {
                return;
            };
            if s.acid_breath_timer_ms <= diff_ms {
                true
            } else {
                s.acid_breath_timer_ms -= diff_ms;
                false
            }
        };
        if acid_due {
            if let Some(victim) = self.unit_victim(guid) {
                if self.do_cast_spell_if_can(
                    guid,
                    TAERAR_SPELL_ACID_BREATH,
                    CastTarget::Unit(victim),
                ) {
                    let next = self.rng.urand(10_000, 15_000);
                    if let Some(s) = self.shade_of_taerar_state_mut(guid) {
                        s.acid_breath_timer_ms = next;
                    }
                }
            }
        }
        let cloud_due = {
            let Some(s) = self.shade_of_taerar_state_mut(guid) else {
                return;
            };
            if s.poison_cloud_timer_ms <= diff_ms {
                true
            } else {
                s.poison_cloud_timer_ms -= diff_ms;
                false
            }
        };
        if cloud_due
            && self.do_cast_spell_if_can(guid, TAERAR_SPELL_POISON_CLOUD, CastTarget::SelfCast)
        {
            let next = self.rng.urand(15_000, 20_000);
            if let Some(s) = self.shade_of_taerar_state_mut(guid) {
                s.poison_cloud_timer_ms = next;
            }
        }
    }

    /// `npc_demented_druidAI::Reset` (`boss_ysondre.cpp` 101-106; rolls in reset).
    pub(super) fn demented_druid_reset(&mut self, guid: ObjectGuid) {
        let curse = self.rng.urand(4000, 10_000);
        let moon = self.rng.urand(1000, 5000);
        let silence = self.rng.urand(5000, 12_000);
        if let Some(s) = self.demented_druid_state_mut(guid) {
            s.curse_timer_ms = curse;
            s.moonfire_timer_ms = moon;
            s.silence_timer_ms = silence;
        }
    }

    /// `npc_demented_druidAI::UpdateAI` (108-142; note `<` semantics).
    pub(super) fn demented_druid_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let curse_due = {
            let Some(s) = self.demented_druid_state_mut(guid) else {
                return;
            };
            if s.curse_timer_ms < diff_ms {
                true
            } else {
                s.curse_timer_ms -= diff_ms;
                false
            }
        };
        if curse_due {
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x200) {
                // fork: skips recast while the curse aura is present.
                if !self.bot_has_aura(target, YSONDRE_SPELL_CURSE_OF_THORNS)
                    && self.do_cast_spell_if_can(
                        guid,
                        YSONDRE_SPELL_CURSE_OF_THORNS,
                        CastTarget::Unit(target),
                    )
                {
                    let next = self.rng.urand(13_000, 16_000);
                    if let Some(s) = self.demented_druid_state_mut(guid) {
                        s.curse_timer_ms = next;
                    }
                }
            }
        }
        let moon_due = {
            let Some(s) = self.demented_druid_state_mut(guid) else {
                return;
            };
            if s.moonfire_timer_ms < diff_ms {
                true
            } else {
                s.moonfire_timer_ms -= diff_ms;
                false
            }
        };
        if moon_due
            && self.do_cast_spell_if_can(guid, YSONDRE_SPELL_MOONFIRE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(3000, 6000);
            if let Some(s) = self.demented_druid_state_mut(guid) {
                s.moonfire_timer_ms = next;
            }
        }
        let silence_due = {
            let Some(s) = self.demented_druid_state_mut(guid) else {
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
            // `SELECT_FLAG_POWER_MANA` (0x004) folded into 0x204.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x204) {
                if self.do_cast_spell_if_can(guid, YSONDRE_SPELL_SILENCE, CastTarget::Unit(target))
                {
                    let next = self.rng.urand(10_000, 14_000);
                    if let Some(s) = self.demented_druid_state_mut(guid) {
                        s.silence_timer_ms = next;
                    }
                }
            }
        }
    }

    // ---- elemental invaders ----

    fn invader_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut InvaderAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(
                CreatureScriptAi::WateryInvader(s)
                | CreatureScriptAi::WhirlingInvader(s)
                | CreatureScriptAi::BlazingInvader(s)
                | CreatureScriptAi::ThunderingInvader(s),
            ) => Some(s),
            _ => None,
        })
    }

    /// `npc_invaderAI::Reset` (170-178; all rolls run in reset).
    pub(super) fn invader_reset(&mut self, guid: ObjectGuid) {
        let chilled = self.rng.urand(2000, 5000);
        let shock = self.rng.urand(3000, 5000);
        let knock = self.rng.urand(100, 500);
        let whirl = self.rng.urand(100, 500);
        let blast = self.rng.urand(1000, 5000);
        let shield = self.rng.urand(100, 200);
        if let Some(s) = self.invader_state_mut(guid) {
            s.chilled_timer_ms = chilled;
            s.shock_timer_ms = shock;
            s.knockdown_timer_ms = knock;
            s.whirlwind_timer_ms = whirl;
            s.blast_wave_timer_ms = blast;
            s.shield_timer_ms = shield;
        }
    }

    /// `npc_invaderAI::JustDied` (180-188): feed the kill counter.
    #[allow(clippy::unused_self)]
    pub(super) fn invader_just_died(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork gates on the invasion game event and bumps the
        // per-element `VAR_*_KILLS` saved variable; no event/saved-var helpers found.
        let _ = guid;
    }

    /// Distance helper for the fork `IsInRange(victim, 0.0, range)` gates.
    fn invader_victim_within(&mut self, guid: ObjectGuid, victim: ObjectGuid, range: f32) -> bool {
        match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= range * range
            }
            _ => false,
        }
    }

    /// `npc_invaderAI::UpdateAI` (190-284; note `<` semantics throughout).
    #[allow(clippy::too_many_lines)]
    pub(super) fn invader_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let index = self.invader_state_mut(guid).map_or(99, |s| s.event_index);
        match index {
            INVADER_EVENT_FIRE => {
                let due = {
                    let Some(s) = self.invader_state_mut(guid) else {
                        return;
                    };
                    if s.shield_timer_ms < diff_ms {
                        true
                    } else {
                        s.shield_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    // `CF_AURA_NOT_PRESENT`; not modeled (NOTE-8).
                    self.do_cast_spell_if_can(
                        guid,
                        INVADER_SPELL_FIRE_SHIELD,
                        CastTarget::SelfCast,
                    );
                    let next = self.rng.urand(6000, 8000);
                    if let Some(s) = self.invader_state_mut(guid) {
                        s.shield_timer_ms = next;
                    }
                }
                let due = {
                    let Some(s) = self.invader_state_mut(guid) else {
                        return;
                    };
                    if s.blast_wave_timer_ms < diff_ms {
                        true
                    } else {
                        s.blast_wave_timer_ms -= diff_ms;
                        false
                    }
                };
                if due
                    && self.invader_victim_within(guid, victim, 10.0)
                    && self.do_cast_spell_if_can(
                        guid,
                        INVADER_SPELL_BLAST_WAVE,
                        CastTarget::SelfCast,
                    )
                {
                    let next = self.rng.urand(13_000, 18_000);
                    if let Some(s) = self.invader_state_mut(guid) {
                        s.blast_wave_timer_ms = next;
                    }
                }
            }
            INVADER_EVENT_AIR => {
                let due = {
                    let Some(s) = self.invader_state_mut(guid) else {
                        return;
                    };
                    if s.shield_timer_ms < diff_ms {
                        true
                    } else {
                        s.shield_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    self.do_cast_spell_if_can(
                        guid,
                        INVADER_SPELL_LIGHTN_SHIELD,
                        CastTarget::SelfCast,
                    );
                    let next = self.rng.urand(10_000, 12_000);
                    if let Some(s) = self.invader_state_mut(guid) {
                        s.shield_timer_ms = next;
                    }
                }
                let due = {
                    let Some(s) = self.invader_state_mut(guid) else {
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
                    && self.invader_victim_within(guid, victim, 8.0)
                    && self.do_cast_spell_if_can(
                        guid,
                        INVADER_SPELL_WHIRLWIND,
                        CastTarget::SelfCast,
                    )
                {
                    let next = self.rng.urand(9000, 12_000);
                    if let Some(s) = self.invader_state_mut(guid) {
                        s.whirlwind_timer_ms = next;
                    }
                }
            }
            INVADER_EVENT_EARTH => {
                let due = {
                    let Some(s) = self.invader_state_mut(guid) else {
                        return;
                    };
                    if s.knockdown_timer_ms < diff_ms {
                        true
                    } else {
                        s.knockdown_timer_ms -= diff_ms;
                        false
                    }
                };
                if due
                    && self.invader_victim_within(guid, victim, 5.0)
                    && self.do_cast_spell_if_can(
                        guid,
                        INVADER_SPELL_KNOCKDOWN,
                        CastTarget::Unit(victim),
                    )
                {
                    let next = self.rng.urand(11_000, 15_000);
                    if let Some(s) = self.invader_state_mut(guid) {
                        s.knockdown_timer_ms = next;
                    }
                }
                let due = {
                    let Some(s) = self.invader_state_mut(guid) else {
                        return;
                    };
                    if s.shock_timer_ms < diff_ms {
                        true
                    } else {
                        s.shock_timer_ms -= diff_ms;
                        false
                    }
                };
                if due
                    && self.do_cast_spell_if_can(
                        guid,
                        INVADER_SPELL_EARTH_SHOCK,
                        CastTarget::Unit(victim),
                    )
                {
                    let next = self.rng.urand(9000, 13_000);
                    if let Some(s) = self.invader_state_mut(guid) {
                        s.shock_timer_ms = next;
                    }
                }
            }
            _ => {
                let due = {
                    let Some(s) = self.invader_state_mut(guid) else {
                        return;
                    };
                    if s.chilled_timer_ms < diff_ms {
                        true
                    } else {
                        s.chilled_timer_ms -= diff_ms;
                        false
                    }
                };
                if due
                    && self.invader_victim_within(guid, victim, 5.0)
                    && self.do_cast_spell_if_can(
                        guid,
                        INVADER_SPELL_CHILLED,
                        CastTarget::Unit(victim),
                    )
                {
                    let next = self.rng.urand(5000, 8000);
                    if let Some(s) = self.invader_state_mut(guid) {
                        s.chilled_timer_ms = next;
                    }
                }
                let due = {
                    let Some(s) = self.invader_state_mut(guid) else {
                        return;
                    };
                    if s.shock_timer_ms < diff_ms {
                        true
                    } else {
                        s.shock_timer_ms -= diff_ms;
                        false
                    }
                };
                if due
                    && self.do_cast_spell_if_can(
                        guid,
                        INVADER_SPELL_FROST_SHOCK,
                        CastTarget::Unit(victim),
                    )
                {
                    let next = self.rng.urand(8000, 15_000);
                    if let Some(s) = self.invader_state_mut(guid) {
                        s.shock_timer_ms = next;
                    }
                }
            }
        }
    }

    // ---- npc_j_eevee ----

    fn jeevee_dreadsteed_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut JeeveeDreadsteedAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::JeeveeDreadsteed(s)) => Some(s),
            _ => None,
        })
    }

    fn jeevee_scholomance_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut JeeveeScholomanceAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::JeeveeScholomance(s)) => Some(s),
            _ => None,
        })
    }

    /// Dreadsteed waypoint 1..4 (`npc_j_eevee.cpp` 10-16; f32-truncated).
    fn jeevee_dreadsteed_point(point: u8) -> Option<(f32, f32, f32, f32, u32)> {
        match point {
            1 => Some((-27.7684, 812.4577, -29.5358, 6.2585, 4000)),
            2 => Some((-45.2935, 822.0467, -29.5357, 2.2116, 3000)),
            3 => Some((-44.0748, 802.9211, -29.5357, 4.3577, 3000)),
            4 => Some((-38.94, 812.85, -29.53, 4.8903, 4000)),
            _ => None,
        }
    }

    /// `npc_j_eevee_dreadsteedAI::Reset` (43-48; ctor `SetWalk(true)` NOTE-5).
    pub(super) fn jeevee_dreadsteed_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.jeevee_dreadsteed_state_mut(guid) {
            s.wait_timer_ms = 3500;
            s.current_point = 0;
            s.waypoint_reached = true;
        }
    }

    /// `npc_j_eevee_dreadsteedAI::MovementInform` (50-72).
    pub(super) fn jeevee_dreadsteed_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork `SetFacingTo(aJeeveeDreadsteedLocations[currentPoint].m_fO)`
        // per arm (npc_j_eevee.cpp:59-64); the Rust table carries the
        // same `o` column.
        if let Some(point) = self
            .jeevee_dreadsteed_state_mut(guid)
            .map(|s| s.current_point)
        {
            if let Some((_, _, _, o, _)) = Self::jeevee_dreadsteed_point(point) {
                self.set_orientation(guid, o);
            }
        }
        match point_id {
            1..=3 => {
                if let Some(s) = self.jeevee_dreadsteed_state_mut(guid) {
                    s.waypoint_reached = true;
                }
                self.do_cast_spell_if_can(guid, JEEVEE_SPELL_SUMMONS_OBJECT, CastTarget::SelfCast);
            }
            4 => {
                if let Some(s) = self.jeevee_dreadsteed_state_mut(guid) {
                    s.waypoint_reached = true;
                }
                let player = self
                    .jeevee_dreadsteed_state_mut(guid)
                    .and_then(|s| s.player_guid);
                self.do_script_text(JEEVEE_SAY_DREADSTEED_4, guid, player, -1);
                // `CF_TRIGGERED`; not modeled (NOTE-8).
                self.do_cast_spell_if_can(guid, JEEVEE_SPELL_TELEPORT, CastTarget::SelfCast);
            }
            _ => {}
        }
    }

    /// `npc_j_eevee_dreadsteedAI::UpdateAI` (73-109): waypoint machine runs
    /// targetless (trainee pattern, OOC work first), combat is melee-only.
    pub(super) fn jeevee_dreadsteed_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            let reached = self.ai.get(&guid).is_some_and(|ai| {
                matches!(&ai.script, Some(CreatureScriptAi::JeeveeDreadsteed(s)) if s.waypoint_reached)
            });
            if reached {
                let due = {
                    let Some(s) = self.jeevee_dreadsteed_state_mut(guid) else {
                        return;
                    };
                    if s.wait_timer_ms < diff_ms {
                        true
                    } else {
                        s.wait_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    let point = self
                        .jeevee_dreadsteed_state_mut(guid)
                        .map_or(4, |s| s.current_point);
                    if point < 4 {
                        match point {
                            0 => self.do_script_text(JEEVEE_SAY_DREADSTEED_1, guid, None, -1),
                            1 => self.do_script_text(JEEVEE_SAY_DREADSTEED_2, guid, None, -1),
                            _ => self.do_script_text(JEEVEE_SAY_DREADSTEED_3, guid, None, -1),
                        }
                        let next = point + 1;
                        if let Some((x, y, z, _o, wait)) = Self::jeevee_dreadsteed_point(next) {
                            // NOTE: the fork's `MovePoint` passes
                            // `generatePath = true` (`npc_j_eevee.cpp`); the
                            // path-generation flag is unmodeled — the move
                            // itself is transcribed above.
                            self.creature_move_point(
                                guid,
                                u32::from(next),
                                Position::new(x, y, z, 0.0),
                                0,
                                0.0,
                                0.0,
                            );
                            if let Some(s) = self.jeevee_dreadsteed_state_mut(guid) {
                                s.current_point = next;
                                s.wait_timer_ms = wait;
                            }
                        }
                    } else {
                        self.despawn_creature_now(guid, 0);
                    }
                    if let Some(s) = self.jeevee_dreadsteed_state_mut(guid) {
                        s.waypoint_reached = false;
                    }
                }
            }
            return;
        };
    }

    /// `npc_j_eevee_dreadsteedAI::SetPlayerGuid` / `ShoutFreedom` (110-111).
    /// NO-DISPATCHER-YET (plain methods, no virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the dreadsteed summon path (no dispatcher yet)
    fn jeevee_dreadsteed_set_player(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if let Some(s) = self.jeevee_dreadsteed_state_mut(guid) {
            s.player_guid = Some(player);
        }
    }

    #[allow(dead_code)] // wired by the dreadsteed summon path (no dispatcher yet)
    fn jeevee_dreadsteed_shout_freedom(&mut self, guid: ObjectGuid) {
        self.do_script_text(JEEVEE_SHOUT_FREEDOM, guid, None, -1);
    }

    /// Scholomance waypoint 1..13 (`npc_j_eevee.cpp` 113-128; f32-truncated).
    fn jeevee_scholomance_point(point: u8) -> Option<(f32, f32, f32, f32, u32)> {
        match point {
            1 => Some((38.7061, 156.9893, 83.5456, 1.5855, 2000)),
            2 => Some((38.1233, 159.746, 83.5456, 1.5875, 300)),
            3 => Some((36.4783, 160.531, 83.5456, 3.1799, 4000)),
            4 => Some((38.1233, 159.746, 83.5456, 5.2509, 100)),
            5 => Some((41.2138, 155.2028, 83.5456, 0.0987, 50)),
            6 => Some((45.8908, 155.1156, 83.5456, 0.0181, 50)),
            7 => Some((46.6399, 160.362, 83.5456, 2.5491, 50)),
            8 => Some((44.2274, 160.6311, 83.5456, 2.5491, 4000)),
            9 => Some((46.6399, 160.362, 83.5456, 5.2509, 300)),
            10 => Some((46.4258, 154.5476, 83.6456, 3.109, 50)),
            11 => Some((34.4158, 154.5619, 83.6456, 3.1404, 50)),
            12 => Some((28.838, 160.4115, 83.6456, 2.3786, 100)),
            13 => Some((33.2019, 160.2348, 83.6456, 6.2427, 4000)),
            _ => None,
        }
    }

    /// `npc_j_eevee_scholomanceAI::Reset` (152-155): keeps course.
    #[allow(clippy::unused_self)]
    pub(super) fn jeevee_scholomance_reset(&mut self, _guid: ObjectGuid) {}

    /// `npc_j_eevee_scholomanceAI::MovementInform` (157-183).
    pub(super) fn jeevee_scholomance_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork `SetFacingTo(aJeeveeScholomanceLocations[currentPoint].m_fO)`
        // (npc_j_eevee.cpp:162): the Rust table is the fork table minus
        // the spawn row, so fork row `currentPoint` is Rust row
        // `currentPoint + 1` (row 14 has no Rust row; it repeats row
        // 13's O, which the fallback covers).
        if let Some(cp) = self
            .jeevee_scholomance_state_mut(guid)
            .map(|s| s.current_point)
        {
            let o = Self::jeevee_scholomance_point(cp.saturating_add(1))
                .or_else(|| Self::jeevee_scholomance_point(cp))
                .map(|(_, _, _, o, _)| o);
            if let Some(o) = o {
                self.set_orientation(guid, o);
            }
        }
        if let Some(s) = self.jeevee_scholomance_state_mut(guid) {
            s.waypoint_reached = true;
        }
        match point_id {
            2 | 7 | 12 => {
                // Fork point emote (`EMOTE_ONESHOT_ATTACKUNARMED` = 35,
                // one-shot arm).
                self.handle_emote_command(guid, 35);
                if let Some(s) = self.jeevee_scholomance_state_mut(guid) {
                    s.attack_repeat_timer_ms = 1000;
                }
            }
            13 => {
                self.do_cast_spell_if_can(guid, JEEVEE_SPELL_TELEPORT, CastTarget::SelfCast);
                if let Some(s) = self.jeevee_scholomance_state_mut(guid) {
                    s.finished = true;
                }
            }
            _ => {}
        }
    }

    /// `npc_j_eevee_scholomanceAI::UpdateAI` (185-251).
    #[allow(clippy::match_same_arms)]
    pub(super) fn jeevee_scholomance_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            let active = self.ai.get(&guid).is_some_and(|ai| {
                matches!(&ai.script, Some(CreatureScriptAi::JeeveeScholomance(s)) if s.waypoint_reached || s.finished)
            });
            if active {
                let due = {
                    let Some(s) = self.jeevee_scholomance_state_mut(guid) else {
                        return;
                    };
                    if s.wait_timer_ms < diff_ms {
                        true
                    } else {
                        s.wait_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    let point = self
                        .jeevee_scholomance_state_mut(guid)
                        .map_or(13, |s| s.current_point);
                    if point < 13 {
                        match point {
                            0 => self.do_script_text(JEEVEE_SAY_SCHOLOMANCE_1, guid, None, -1),
                            3 => self.do_script_text(JEEVEE_SAY_SCHOLOMANCE_2, guid, None, -1),
                            8 => {
                                self.do_script_text(JEEVEE_SAY_SCHOLOMANCE_3, guid, None, -1);
                                // Fork run leg (scholomance waypoint 8).
                                self.set_walk(guid, false);
                            }
                            11 => {
                                // Fork walk leg (scholomance waypoint 11).
                                self.set_walk(guid, true);
                            }
                            12 => {
                                self.do_script_text(JEEVEE_SAY_SCHOLOMANCE_4, guid, None, -1);
                                // NEEDS-MAP-HELPER: fork `KilledMonsterCredit(14500)`
                                // for the summoner (`player_guid` below); none found.
                                let _summoner = self
                                    .jeevee_scholomance_state_mut(guid)
                                    .and_then(|s| s.player_guid);
                            }
                            _ => {}
                        }
                        let next = point + 1;
                        if let Some((x, y, z, _o, wait)) = Self::jeevee_scholomance_point(next) {
                            self.creature_move_point(
                                guid,
                                u32::from(next),
                                Position::new(x, y, z, 0.0),
                                0,
                                0.0,
                                0.0,
                            );
                            if let Some(s) = self.jeevee_scholomance_state_mut(guid) {
                                s.current_point = next;
                                s.wait_timer_ms = wait;
                            }
                        }
                    } else {
                        self.despawn_creature_now(guid, 0);
                    }
                    if let Some(s) = self.jeevee_scholomance_state_mut(guid) {
                        s.waypoint_reached = false;
                    }
                } else {
                    // Attack-emote repeats while waiting at points 2/7/12 (235-245).
                    let point = self
                        .jeevee_scholomance_state_mut(guid)
                        .map_or(0, |s| s.current_point);
                    if point == 2 || point == 7 || point == 12 {
                        // Fork attack-emote repeat
                        // (`EMOTE_ONESHOT_ATTACKUNARMED` = 35, one-shot arm).
                        let due = self.jeevee_scholomance_state_mut(guid).is_some_and(|s| {
                            if s.attack_repeat_timer_ms < diff_ms {
                                true
                            } else {
                                s.attack_repeat_timer_ms -= diff_ms;
                                false
                            }
                        });
                        if due {
                            self.handle_emote_command(guid, 35);
                            if let Some(s) = self.jeevee_scholomance_state_mut(guid) {
                                s.attack_repeat_timer_ms = 1000;
                            }
                        }
                    }
                }
            }
            return;
        };
    }

    // ---- npcs_special ----

    fn chicken_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ChickenCluckAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ChickenCluck(s)) => Some(s),
            _ => None,
        })
    }

    fn doctor_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DoctorAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Doctor(s)) => Some(s),
            _ => None,
        })
    }

    fn patient_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut InjuredPatientAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::InjuredPatient(s)) => Some(s),
            _ => None,
        })
    }

    fn tonk_mine_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TonkMineAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TonkMine(s)) => Some(s),
            _ => None,
        })
    }

    fn tonk_mortar_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TonkMortarAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TonkMortar(s)) => Some(s),
            _ => None,
        })
    }

    fn steam_tonk_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SteamTonkAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SteamTonk(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_chicken_cluckAI::Reset` (71-77; faction/flag writes NOTE-5).
    pub(super) fn chicken_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.chicken_state_mut(guid) {
            s.reset_flag_timer_ms = 20_000;
        }
        // Fork `SetFactionTemplateId(31)` (chicken faction, cpp 71-77).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 31);
        // Fork questgiver flag off (npcs_special.cpp:71-77, NOTE-5).
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            CHICKEN_UNIT_NPC_FLAG_QUESTGIVER,
        );
    }

    /// `npc_chicken_cluckAI::JustRespawned` (59-64) + `OnCombatStop` (65-69).
    /// `just_respawned` HAS a live dispatcher; `OnCombatStop` does not (NOTE-1).
    pub(super) fn chicken_just_respawned(&mut self, guid: ObjectGuid) {
        self.chicken_reset(guid);
        // NEEDS-MAP-HELPER: base `CritterAI::JustRespawned()`; critter base
        // not modeled (NOTE-9).
    }

    /// `npc_chicken_cluckAI::OnCombatStop`.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the combat-stop path (no dispatcher yet)
    fn chicken_on_combat_stop(&mut self, guid: ObjectGuid) {
        self.chicken_reset(guid);
    }

    /// `npc_chicken_cluckAI::ReceiveEmote` (79-105).
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    /// `emote` mirrors fork emote ids (`TEXTEMOTE_CHICKEN`/`TEXTEMOTE_CHEER`
    /// values live in the shared text-emote table, NOTE-7).
    /// `npc_chicken_cluckAI::ReceiveEmote` (npcs_special.cpp:79-105).
    #[allow(dead_code)] // wired by the emote path (no dispatcher yet)
    fn chicken_receive_emote(&mut self, guid: ObjectGuid, player: ObjectGuid, emote: u32) {
        // Fork emote arms (1-in-30 cluck, plain cheer): flag +
        // faction + say ride the emote gates below; the
        // quest-status gates stay approximate (quest seam,
        // unported). Say ids from the lane NOTE-7 table.
        let _ = player;
        if emote == CHICKEN_TEXTEMOTE_CHICKEN && self.rng.urand(0, 29) == 0 {
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                CHICKEN_UNIT_NPC_FLAG_QUESTGIVER,
            );
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
            self.do_script_text(CHICKEN_SAY_HELLO, guid, None, -1);
        } else if emote == CHICKEN_TEXTEMOTE_CHEER {
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                CHICKEN_UNIT_NPC_FLAG_QUESTGIVER,
            );
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
            self.do_script_text(CHICKEN_SAY_TEXT2, guid, None, -1);
        }
    }

    /// `npc_chicken_cluckAI::UpdateAI` (107-119; critter base NOTE-9).
    pub(super) fn chicken_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Fork flag-gated reset (npcs_special.cpp:55-64).
        let flagged = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS)
            & CHICKEN_UNIT_NPC_FLAG_QUESTGIVER
            != 0;
        if !flagged {
            return;
        }
        let due = {
            let Some(s) = self.chicken_state_mut(guid) else {
                return;
            };
            if s.reset_flag_timer_ms < diff_ms {
                true
            } else {
                s.reset_flag_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.chicken_reset(guid);
        }
    }

    /// `npc_doctorAI::Reset` (202-211).
    pub(super) fn doctor_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.doctor_state_mut(guid) {
            s.player_guid = None;
            s.summon_timer_ms = 10_000;
            s.died_count = 0;
            s.saved_count = 0;
            s.patient_guids.clear();
        }
    }

    /// `npc_doctorAI::BeginEvent` (354-362; quest-accept entry, NOTE-10).
    #[allow(dead_code)] // wired by the triage quest-accept handler (NOTE-10)
    fn doctor_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if let Some(s) = self.doctor_state_mut(guid) {
            s.player_guid = Some(player);
            s.summon_timer_ms = 10_000;
            s.summon_count = 0;
            s.died_count = 0;
            s.saved_count = 0;
        }
    }

    /// `npc_doctorAI::EndEvent` (364-391).
    fn doctor_end_event(&mut self, guid: ObjectGuid, success: bool) {
        // NEEDS-MAP-HELPER: fork `GroupEventHappens`/`FailQuest` for quests
        // 6622/6624 on the event player; no quest helpers found.
        let _ = success;
        let patients = self
            .doctor_state_mut(guid)
            .map(|s| std::mem::take(&mut s.patient_guids))
            .unwrap_or_default();
        for patient in patients {
            self.despawn_creature_now(patient, 0);
        }
        self.doctor_reset(guid);
    }

    /// `npc_doctorAI::PatientDied` (393-403).
    fn doctor_patient_died(&mut self, guid: ObjectGuid, soldier: ObjectGuid) {
        let over = {
            let Some(s) = self.doctor_state_mut(guid) else {
                return;
            };
            s.patient_guids.retain(|g| *g != soldier);
            s.died_count += 1;
            s.died_count > 5
        };
        if over {
            self.doctor_end_event(guid, false);
        }
    }

    /// `npc_doctorAI::PatientSaved` (405-414).
    fn doctor_patient_saved(&mut self, guid: ObjectGuid, soldier: ObjectGuid, player: ObjectGuid) {
        let done = {
            let Some(s) = self.doctor_state_mut(guid) else {
                return;
            };
            s.patient_guids.retain(|g| *g != soldier);
            if Some(player) != s.player_guid {
                return;
            }
            s.saved_count += 1;
            s.saved_count >= 15
        };
        if done {
            self.doctor_end_event(guid, true);
        }
    }

    /// `npc_doctorAI::GetPatientSpawnPosition` (416-440): free bunk picker.
    /// Returns an index into the faction bunk table (0..7 alliance, 0..6 horde).
    #[allow(clippy::unused_self)]
    #[allow(clippy::unnecessary_wraps)]
    fn doctor_free_bunk(&mut self, guid: ObjectGuid) -> Option<u32> {
        // NEEDS-MAP-HELPER: fork tests live patients within 1.0 of each bunk and
        // picks randomly; no creature-proximity-scan helper found. Always
        // returns bunk 0 so the spawn arm stays live.
        let _ = guid;
        Some(0)
    }

    /// Alliance (7) / horde (6) patient bunks (`npcs_special.cpp` 143-165).
    #[allow(clippy::unnecessary_wraps)]
    fn doctor_bunk(alliance: bool, index: u32) -> Option<(f32, f32, f32, f32)> {
        if alliance {
            match index {
                0 => Some((-3_757.38, -4_533.05, 14.16, 3.62)),
                1 => Some((-3_754.36, -4_539.13, 14.16, 5.13)),
                2 => Some((-3_749.54, -4_540.25, 14.28, 3.34)),
                3 => Some((-3_742.10, -4_536.85, 14.28, 3.64)),
                4 => Some((-3_755.89, -4_529.07, 14.05, 0.57)),
                5 => Some((-3_749.51, -4_527.08, 14.07, 5.26)),
                _ => Some((-3_746.37, -4_525.35, 14.16, 5.22)),
            }
        } else {
            match index {
                0 => Some((-1_013.75, -3_492.59, 62.62, 4.34)),
                1 => Some((-1_017.72, -3_490.92, 62.62, 4.34)),
                2 => Some((-1_015.77, -3_497.15, 62.82, 4.34)),
                3 => Some((-1_019.51, -3_495.49, 62.82, 4.34)),
                4 => Some((-1_017.25, -3_500.85, 62.98, 4.34)),
                _ => Some((-1_020.95, -3_499.21, 62.98, 4.34)),
            }
        }
    }

    /// `npc_doctorAI::UpdateAI` (442-496; the tail `ScriptedAI::UpdateAI` is the
    /// no-target default, so no drive is emitted).
    pub(super) fn doctor_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let player = self.doctor_state_mut(guid).and_then(|s| s.player_guid);
        let Some(player) = player else { return };
        let count = self.doctor_state_mut(guid).map_or(0, |s| s.summon_count);
        if count >= 21 {
            self.doctor_end_event(guid, true);
            return;
        }
        // NEEDS-MAP-HELPER: fork requires the player within
        // `DEFAULT_VISIBILITY_DISTANCE`; no visibility helper found, assumed near.
        let due = {
            let Some(s) = self.doctor_state_mut(guid) else {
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
        let alliance = self.doctor_state_mut(guid).is_some_and(|s| s.is_alliance);
        if let Some(bunk) = self.doctor_free_bunk(guid) {
            // NEEDS-MAP-HELPER: fork picks `AllianceSoldierId/HordeSoldierId
            // [urand(0, 2)]` (12938/12936/12937 or 12923/12924/12925); entry
            // table kept inline.
            let roll = self.rng.urand(0, 2);
            let entry = if alliance {
                match roll {
                    0 => 12_938,
                    1 => 12_936,
                    _ => 12_937,
                }
            } else {
                match roll {
                    0 => 12_923,
                    1 => 12_924,
                    _ => 12_925,
                }
            };
            if let Some((x, y, z, o)) = Self::doctor_bunk(alliance, bunk) {
                let created = self.summon_creature(
                    entry,
                    Position::new(x, y, z, o),
                    guid,
                    TRIAGE_TEMPSUMMON_TIMED_OR_CORPSE,
                    5000,
                );
                if let Some(patient) = created {
                    // Fork PvP-flagged patient (npcs_special.cpp triage).
                    let _ = self.object_add_flag(
                        patient,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        TRIAGE_UNIT_FLAG_PVP,
                    );
                    if let Some(s) = self.patient_state_mut(patient) {
                        s.doctor_guid = Some(guid);
                    }
                    if let Some(s) = self.doctor_state_mut(guid) {
                        s.patient_guids.push(patient);
                        s.summon_count += 1;
                    }
                }
            }
        }
        if let Some(s) = self.doctor_state_mut(guid) {
            s.summon_timer_ms = 10_000;
        }
        let _ = player;
    }

    /// `npc_injured_patientAI::EnterEvadeMode` (232-236): evade only if saved.
    pub(super) fn patient_enter_evade(&mut self, guid: ObjectGuid) {
        let saved = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::InjuredPatient(s)) if s.is_saved),
        );
        if saved {
            self.enter_evade_mode(guid);
        }
    }

    /// `npc_injured_patientAI::Reset` (238-265).
    pub(super) fn patient_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.patient_state_mut(guid) {
            s.doctor_guid = None;
        }
        // Fork flag/stand/health setup (cpp 243-264): `NOT_SELECTABLE`
        // clear, `IN_COMBAT` set, `UNIT_STAND_STATE_DEAD`, 75/50/25% max
        // health by entry.
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            TRIAGE_UNIT_FLAG_NOT_SELECTABLE,
        );
        let _ = self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            TRIAGE_UNIT_FLAG_IN_COMBAT,
        );
        self.unit_set_byte(
            guid,
            offsets::UNIT_FIELD_BYTES_1,
            0,
            TRIAGE_STAND_STATE_DEAD,
        );
        let entry = self.creatures.get(&guid).map_or(0, |c| c.info.entry);
        let frac = match entry {
            12923 | 12938 => 0.75,
            12924 | 12936 => 0.50,
            12925 | 12937 => 0.25,
            _ => return,
        };
        let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let hp = (max as f32 * frac) as u32;
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), hp);
    }

    /// `npc_injured_patientAI::SpellHit` (267-317; triage spell 20804).
    pub(super) fn patient_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != TRIAGE_SPELL_TRIAGE || !self.unit_is_alive(guid) {
            return;
        }
        // NOTE: fork gates on caster `TYPEID_PLAYER` + triage quest
        // (6622/6624) `QUEST_STATUS_INCOMPLETE` — no player/quest-status
        // helper on `Map` (named remainder); the doctor link below is kept.
        if let Some(doctor) = self.patient_state_mut(guid).and_then(|s| s.doctor_guid) {
            self.doctor_patient_saved(doctor, guid, caster);
        }
        // Fork flag/stand/walk writes + `MovePoint(0, run-to)` (cpp 283-305)
        // + `DoScriptText(SAY_DOC1/2/3 by urand(0, 2))`.
        let _ = self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            TRIAGE_UNIT_FLAG_NOT_SELECTABLE,
        );
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            TRIAGE_UNIT_FLAG_IN_COMBAT,
        );
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        match self.rng.urand(0, 2) {
            0 => self.do_script_text(TRIAGE_SAY_DOC1, guid, None, -1),
            1 => self.do_script_text(TRIAGE_SAY_DOC2, guid, None, -1),
            _ => self.do_script_text(TRIAGE_SAY_DOC3, guid, None, -1),
        }
        self.set_walk(guid, false);
        if let Some(s) = self.patient_state_mut(guid) {
            s.is_saved = true;
        }
        // Fork run-to by entry: 12923-12925 H, 12936-12938 A (cpp 296-305).
        let entry = self.creatures.get(&guid).map_or(0, |c| c.info.entry);
        let run_to = match entry {
            12923..=12925 => Some(TRIAGE_H_RUNTO),
            12936..=12938 => Some(TRIAGE_A_RUNTO),
            _ => None,
        };
        if let Some((x, y, z)) = run_to {
            self.creature_move_point(guid, 0, Position::new(x, y, z, 0.0), 0, 0.0, 0.0);
        }
    }

    /// `npc_injured_patientAI::UpdateAI` (319-345): bleed-out clock.
    #[allow(clippy::cast_precision_loss)] // `counter as f32` threshold math
    pub(super) fn patient_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let saved = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::InjuredPatient(s)) if s.is_saved),
        );
        if saved {
            return;
        }
        // 5% of max per second (`0.05 * diff`); health field read/write pattern.
        let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        let cur = self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
        let lose = ((max as f32) * 0.05 * (diff_ms as f32) / 1000.0) as u32;
        if self.unit_is_alive(guid) && cur > 1 + lose {
            self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), cur - lose);
        }
        if self.unit_is_alive(guid) && cur <= 1 + lose {
            // NEEDS-MAP-HELPER: fork flag writes + `SetDeathState(JUST_DIED)` +
            // `UNIT_DYNFLAG_DEAD`; no death-state/dynflag helpers found.
            if let Some(doctor) = self.patient_state_mut(guid).and_then(|s| s.doctor_guid) {
                self.doctor_patient_died(doctor, guid);
            }
        }
    }

    /// `npc_tonk_mineAI::Reset` (525-530; MLOS arming NOTE-5).
    pub(super) fn tonk_mine_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tonk_mine_state_mut(guid) {
            s.arm_timer_ms = 3000;
            s.armed = false;
        }
    }

    /// `npc_tonk_mineAI::Aggro` (empty).
    #[allow(clippy::unused_self)]
    pub(super) fn tonk_mine_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
    }

    /// `npc_tonk_mineAI::MoveInLineOfSight` (534-544): steam-tonk proximity fuse.
    pub(super) fn tonk_mine_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let armed = self
            .ai
            .get(&guid)
            .is_some_and(|ai| matches!(&ai.script, Some(CreatureScriptAi::TonkMine(s)) if s.armed));
        if !armed {
            return;
        }
        // NEEDS-MAP-HELPER: fork gates on `pWho->GetEntry() == 15328`; no entry
        // helper found, range-only here.
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 2.0 * 2.0
            }
            _ => false,
        };
        if near {
            self.do_cast_spell_if_can(guid, TONK_SPELL_MINE_DETONATE, CastTarget::Unit(who));
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `npc_tonk_mineAI::UpdateAI` (546-557): arming timer only, no drive.
    pub(super) fn tonk_mine_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let armed = self
            .ai
            .get(&guid)
            .is_some_and(|ai| matches!(&ai.script, Some(CreatureScriptAi::TonkMine(s)) if s.armed));
        if !armed {
            let due = {
                let Some(s) = self.tonk_mine_state_mut(guid) else {
                    return;
                };
                if s.arm_timer_ms < diff_ms {
                    true
                } else {
                    s.arm_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if let Some(s) = self.tonk_mine_state_mut(guid) {
                    s.armed = true;
                }
            }
        }
    }

    /// `npc_tonk_mortarAI::Reset` (575-579) + `UpdateAI` (581-594).
    pub(super) fn tonk_mortar_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tonk_mortar_state_mut(guid) {
            s.explosion_timer_ms = 1500;
            s.exploded = false;
        }
    }

    pub(super) fn tonk_mortar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.tonk_mortar_state_mut(guid) else {
                return;
            };
            if s.explosion_timer_ms < diff_ms {
                true
            } else {
                s.explosion_timer_ms -= diff_ms;
                false
            }
        };
        if !due {
            return;
        }
        let exploded = self.tonk_mortar_state_mut(guid).is_some_and(|s| s.exploded);
        if exploded {
            self.despawn_creature_now(guid, 0);
        }
        // Fork is a raw `CastSpell` (no CAST_OK gate).
        self.do_cast_spell_if_can(guid, TONK_SPELL_MORTAR_EXPLOSION, CastTarget::SelfCast);
        if let Some(s) = self.tonk_mortar_state_mut(guid) {
            s.explosion_timer_ms = 5000;
            s.exploded = true;
        }
    }

    /// `npc_steam_tonkAI::Reset` (609) + `UpdateAI` (616-625).
    /// `Aggro`/`MoveInLineOfSight`/`AttackStart`/`EnterCombat` are empty in the
    /// fork (only `attack_start` is emitted for the chase-sync replacement).
    pub(super) fn steam_tonk_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.steam_tonk_state_mut(guid) {
            s.possessed_check_ms = 3000;
        }
    }

    #[allow(clippy::unused_self)]
    pub(super) fn steam_tonk_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    pub(super) fn steam_tonk_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.steam_tonk_state_mut(guid) else {
                return;
            };
            if s.possessed_check_ms < diff_ms {
                true
            } else {
                s.possessed_check_ms -= diff_ms;
                false
            }
        };
        if due {
            // NEEDS-MAP-HELPER: fork `GetCharmer()` + `DealDamage(self, maxhealth)`;
            // no charmer/damage helpers found.
        }
    }

    fn felhounds_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FelhoundMinionAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::FelhoundMinion(s)) => Some(s),
            _ => None,
        })
    }

    fn battle_chicken_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BattleChickenAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::BattleChicken(s)) => Some(s),
            _ => None,
        })
    }

    fn dragonling_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ArcaniteDragonlingAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ArcaniteDragonling(s)) => Some(s),
            _ => None,
        })
    }

    fn emerald_whelp_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EmeraldWhelpAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::EmeraldWhelp(s)) => Some(s),
            _ => None,
        })
    }

    fn cleaner_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CleanerAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Cleaner(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_felhound_minionAI::Reset` (648; roll in reset) + `UpdateAI` (650-665).
    /// `ScriptedPetAI` ctor/base not modeled (NOTE-9).
    pub(super) fn felhounds_reset(&mut self, guid: ObjectGuid) {
        let timer = self.rng.urand(1000, 2500);
        if let Some(s) = self.felhounds_state_mut(guid) {
            s.mana_burn_timer_ms = timer;
        }
    }

    pub(super) fn felhounds_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.unit_victim(guid).is_none() {
            return;
        }
        let due = {
            let Some(s) = self.felhounds_state_mut(guid) else {
                return;
            };
            if s.mana_burn_timer_ms < diff_ms {
                true
            } else {
                s.mana_burn_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // NEEDS-MAP-HELPER: fork gates on victim `GetPowerType() == POWER_MANA`;
            // no power-type helper found, cast kept unconditional.
            if let Some(victim) = self.unit_victim(guid) {
                self.do_cast_spell_if_can(guid, PET_SPELL_MANABURN, CastTarget::Unit(victim));
            }
            let next = self.rng.urand(9800, 15_200);
            if let Some(s) = self.felhounds_state_mut(guid) {
                s.mana_burn_timer_ms = next;
            }
        }
    }

    /// `npc_gnomish_battle_chickenAI` (682-744; rolls in ctor -> reset, NOTE-4).
    pub(super) fn battle_chicken_reset(&mut self, guid: ObjectGuid) {
        let squawk = self.rng.urand(30_000, 80_000);
        if let Some(s) = self.battle_chicken_state_mut(guid) {
            s.squawk_done = false;
            s.fury_ready = true;
            s.squawk_timer_ms = squawk;
            s.fury_timer_ms = 0;
        }
    }

    /// `DamageTaken` (706-718): fury riposte (`CF_TRIGGERED` NOTE-8).
    pub(super) fn battle_chicken_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        let ready = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::BattleChicken(s)) if s.fury_ready),
        );
        if ready && self.do_cast_spell_if_can(guid, PET_SPELL_CHICKEN_FURY, CastTarget::SelfCast) {
            if let Some(s) = self.battle_chicken_state_mut(guid) {
                s.fury_timer_ms = 25_000;
                s.fury_ready = false;
            }
        }
    }

    /// `UpdatePetAI` (720-744; pet base NOTE-9).
    pub(super) fn battle_chicken_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let squawk_pending = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::BattleChicken(s)) if !s.squawk_done),
        );
        if squawk_pending {
            let due = {
                let Some(s) = self.battle_chicken_state_mut(guid) else {
                    return;
                };
                if s.squawk_timer_ms < diff_ms {
                    true
                } else {
                    s.squawk_timer_ms -= diff_ms;
                    false
                }
            };
            if due && self.do_cast_spell_if_can(guid, PET_SPELL_BATTLE_SQUAWK, CastTarget::SelfCast)
            {
                if let Some(s) = self.battle_chicken_state_mut(guid) {
                    s.squawk_done = true;
                }
            }
        }
        let fury_pending = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::BattleChicken(s)) if !s.fury_ready),
        );
        if fury_pending {
            let due = {
                let Some(s) = self.battle_chicken_state_mut(guid) else {
                    return;
                };
                if s.fury_timer_ms < diff_ms {
                    true
                } else {
                    s.fury_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if let Some(s) = self.battle_chicken_state_mut(guid) {
                    s.fury_ready = true;
                }
            }
        }
    }

    /// `npc_arcanite_dragonlingAI::Reset` (772-776; breath roll in reset).
    pub(super) fn dragonling_reset(&mut self, guid: ObjectGuid) {
        let breath = self.rng.urand(10_000, 60_000);
        if let Some(s) = self.dragonling_state_mut(guid) {
            s.buffet_timer_ms = 5000;
            s.breath_timer_ms = breath;
        }
    }

    /// `UpdatePetAI` (778-797; pet base NOTE-9).
    pub(super) fn dragonling_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let buffet_due = {
            let Some(s) = self.dragonling_state_mut(guid) else {
                return;
            };
            if s.buffet_timer_ms < diff_ms {
                true
            } else {
                s.buffet_timer_ms -= diff_ms;
                false
            }
        };
        if buffet_due {
            if let Some(victim) = self.unit_victim(guid) {
                if self.do_cast_spell_if_can(guid, PET_SPELL_FLAME_BUFFET, CastTarget::Unit(victim))
                {
                    if let Some(s) = self.dragonling_state_mut(guid) {
                        s.buffet_timer_ms = 22_500;
                    }
                }
            }
        }
        let breath_due = {
            let Some(s) = self.dragonling_state_mut(guid) else {
                return;
            };
            if s.breath_timer_ms < diff_ms {
                true
            } else {
                s.breath_timer_ms -= diff_ms;
                false
            }
        };
        if breath_due {
            if let Some(victim) = self.unit_victim(guid) {
                if self.do_cast_spell_if_can(guid, PET_SPELL_FLAME_BREATH, CastTarget::Unit(victim))
                {
                    let next = self.rng.urand(10_000, 60_000);
                    if let Some(s) = self.dragonling_state_mut(guid) {
                        s.breath_timer_ms = next;
                    }
                }
            }
        }
    }

    /// `npc_emerald_dragon_whelpAI::Reset` (827) + `UpdatePetAI` (829-840).
    pub(super) fn emerald_whelp_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.emerald_whelp_state_mut(guid) {
            s.acid_spit_timer_ms = 1000;
        }
    }

    pub(super) fn emerald_whelp_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.emerald_whelp_state_mut(guid) else {
                return;
            };
            if s.acid_spit_timer_ms < diff_ms {
                true
            } else {
                s.acid_spit_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(victim) = self.unit_victim(guid) {
                if self.do_cast_spell_if_can(guid, PET_SPELL_ACID_SPIT, CastTarget::Unit(victim)) {
                    if let Some(s) = self.emerald_whelp_state_mut(guid) {
                        s.acid_spit_timer_ms = 2000;
                    }
                }
            }
        }
    }

    /// `npc_cannonball_runnerAI` (853-880). STATELESS: empty `AttackStart`/
    /// `MoveInLineOfSight`/`Reset` + the 40.0 random-target cannon.
    #[allow(clippy::unused_self)]
    pub(super) fn cannonball_runner_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    #[allow(clippy::unused_self)]
    pub(super) fn cannonball_runner_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        _who: ObjectGuid,
    ) {
        let _ = guid;
    }

    #[allow(clippy::unused_self)]
    pub(super) fn cannonball_runner_reset(&mut self, _guid: ObjectGuid) {}

    pub(super) fn cannonball_runner_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        // NEEDS-MAP-HELPER: fork `SelectRandomUnfriendlyTarget(nullptr, 40.0,
        // true)`; `select_attacking_target` needs a threat list, so the random
        // acquisition is not modeled — reviewer to wire `select_random_hostile`
        // or a new radius helper.
        if self.bot_casting_spell(guid).is_none() {
            if let Some(target) = self.select_random_hostile(guid) {
                self.do_cast_spell_if_can(guid, PET_SPELL_CANNON_FIRE, CastTarget::Unit(target));
            }
        }
    }

    /// `npc_the_cleanerAI::Reset` (899-903; triggered immunity NOTE-8).
    pub(super) fn cleaner_reset(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, CLEANER_SPELL_IMMUNITY, CastTarget::SelfCast);
        if let Some(s) = self.cleaner_state_mut(guid) {
            s.despawn_timer_ms = 3000;
        }
    }

    /// `npc_the_cleanerAI::Aggro` (905).
    pub(super) fn cleaner_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(CLEANER_SAY_AGGRO, guid, None, -1);
    }

    /// `npc_the_cleanerAI::EnterEvadeMode` pre-base (907-912): evade + despawn.
    pub(super) fn cleaner_enter_evade(&mut self, guid: ObjectGuid) {
        self.despawn_creature_now(guid, 0);
    }

    /// `npc_the_cleanerAI::UpdateAI` (914-928).
    pub(super) fn cleaner_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.cleaner_state_mut(guid) else {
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
            // fork: despawns when the threat list is empty.
            if self.threat_targets_sorted(guid).is_empty() {
                self.despawn_creature_now(guid, 0);
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    fn firework_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FireworkGuyAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::FireworkGuy(s)) => Some(s),
            _ => None,
        })
    }

    fn riggle_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RiggleBassbaitAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::RiggleBassbait(s)) => Some(s),
            _ => None,
        })
    }

    fn target_dummy_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TargetDummyAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TargetDummy(s)) => Some(s),
            _ => None,
        })
    }

    fn shahram_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ShahramAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Shahram(s)) => Some(s),
            _ => None,
        })
    }

    fn land_mine_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GoblinLandMineAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::GoblinLandMine(s)) => Some(s),
            _ => None,
        })
    }

    fn sickly_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SicklyCritterAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SicklyCritter(s)) => Some(s),
            _ => None,
        })
    }

    fn bomb_dispenser_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BombDispenserAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::BombDispenser(s)) => Some(s),
            _ => None,
        })
    }

    fn explosive_sheep_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ExplosiveSheepAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ExplosiveSheep(s)) => Some(s),
            _ => None,
        })
    }

    fn jubjub_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut OozelingJubjubAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::OozelingJubjub(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_pats_firework_guyAI::Reset` (empty) + `ResetCreature` fold (1001-1007)
    /// + `IsUsable` (1009-1021; entry -> table index).
    pub(super) fn firework_reset(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork reads `GetEntry()`; no entry helper found, so
        // `IsUsable` runs here against entry 0 (no match) and the bind step must
        // re-run it once the entry is known (same as NOTE-4).
        if let Some(s) = self.firework_state_mut(guid) {
            s.exists = false;
            s.is_lucky = false;
            s.done = false;
            s.index = 0;
        }
    }

    /// `npc_pats_firework_guyAI::IsUsable` for a known entry.
    #[allow(dead_code)] // wired by the bind step once the entry is known (NOTE-4)
    fn firework_is_usable(&mut self, guid: ObjectGuid, entry: u32) {
        for (i, known) in FIREWORK_ENTRIES.iter().enumerate() {
            if *known == entry {
                if let Some(s) = self.firework_state_mut(guid) {
                    s.exists = true;
                    s.is_lucky = entry == FIREWORK_NPC_ELUNE;
                    s.index = i as u8;
                }
                break;
            }
        }
    }

    /// `npc_pats_firework_guyAI::UpdateAI` (1023-1139; `diff` unused).
    pub(super) fn firework_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        let (exists, done, index, lucky) =
            self.ai
                .get(&guid)
                .map_or((false, true, 0, false), |ai| match &ai.script {
                    Some(CreatureScriptAi::FireworkGuy(s)) => {
                        (s.exists, s.done, s.index, s.is_lucky)
                    }
                    _ => (false, true, 0, false),
                });
        if !exists || done {
            return;
        }
        let index = (index as usize).min(24);
        let Some(pos) = self.unit_position(guid) else {
            return;
        };
        // NEEDS-MAP-HELPER: fork `NearTeleportTo` hops (large vs small cluster
        // tables) + triggered `CastSpell`s; teleports have no helper, casts are
        // kept in fork order.
        if FIREWORK_LARGE[index] {
            // Large-cluster hop table (teleports dropped).
        } else {
            // Small/single hop table (teleports dropped).
        }
        if FIREWORK_CLUSTER[index] {
            for spell in FIREWORK_SPELLS[index] {
                self.do_cast_spell_if_can(guid, spell, CastTarget::SelfCast);
            }
        } else {
            self.do_cast_spell_if_can(guid, FIREWORK_SPELLS[index][0], CastTarget::SelfCast);
        }
        // NEEDS-MAP-HELPER: fork lunar-fortune 3s delayed event
        // (`m_Events.AddLambdaEventAtOffset`), summoner `KilledMonsterCredit`
        // (cluster? 15894 : 15893), and `boss_omenAI::OnFireworkLaunch` on the
        // omen launcher; none found.
        let _ = (pos, lucky, FIREWORK_NPC_CREDIT, FIREWORK_NPC_CLUSTER_CREDIT);
        if let Some(s) = self.firework_state_mut(guid) {
            s.done = true;
        }
    }

    /// `npc_summon_possessedAI::Reset` (empty) + `JustDied` (1154-1166).
    /// STATELESS (no state struct; no accessor).
    #[allow(clippy::unused_self)]
    pub(super) fn summon_possessed_reset(&mut self, _guid: ObjectGuid) {}

    #[allow(clippy::unused_self)]
    pub(super) fn summon_possessed_just_died(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork `GetCharmer()->ToPlayer()` +
        // `RemoveAurasDueToSpell(UNIT_CREATED_BY_SPELL)`; no charmer/aura-value
        // helpers found.
        let _ = guid;
    }

    /// `npc_riggle_bassbaitAI::Reset` (empty; ctor day-reset NOTE-6) + `UpdateAI`.
    #[allow(clippy::unused_self)]
    pub(super) fn riggle_reset(&mut self, _guid: ObjectGuid) {}

    /// `npc_riggle_bassbaitAI::CheckTournamentState` (1206-1239).
    #[allow(clippy::unused_self)]
    fn riggle_check_tournament(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork game-event reads (`EVENT_TOURNAMENT` 15),
        // saved variables (`VAR_STV_FISHING_*`), questgiver flag writes and
        // `MonsterYellToZone` (10608/10610/10609); none found.
        let _ = guid;
    }

    pub(super) fn riggle_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.riggle_state_mut(guid) else {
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
            self.riggle_check_tournament(guid);
            if let Some(s) = self.riggle_state_mut(guid) {
                s.timer_ms = 1000;
            }
        }
    }

    /// Entry-gated aura mapping (1315-1335): dummy 2673 / advanced 2674 / master
    /// 12426 pick the spawn + passive pair.
    fn target_dummy_bind(&mut self, guid: ObjectGuid, entry: u32) {
        let (spawn, passive) = match entry {
            DUMMY_ENTRY_ADVANCED => (
                DUMMY_SPELL_ADVANCED_SPAWN_EFFECT,
                DUMMY_SPELL_ADVANCED_PASSIVE,
            ),
            DUMMY_ENTRY_MASTER => (DUMMY_SPELL_SPAWN_EFFECT, DUMMY_SPELL_MASTER_PASSIVE),
            _ => (DUMMY_SPELL_SPAWN_EFFECT, DUMMY_SPELL_PASSIVE),
        };
        if let Some(s) = self.target_dummy_state_mut(guid) {
            s.spawn_effect = spawn;
            s.passive_spell = passive;
        }
    }

    /// `npc_target_dummyAI::Reset` (1337; combat-movement flag) + ctor NOTE-4/5.
    /// NOTE: the ctor aura casts run here on every reset (not just bind); the
    /// re-cast is idempotent and keeps the bind-time setup in one place.
    pub(super) fn target_dummy_reset(&mut self, guid: ObjectGuid) {
        if let Some(entry) = self.object_entry(guid) {
            self.target_dummy_bind(guid, entry);
        }
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
        // Ctor aura setup folded here (entry-gated values read from state).
        let (spawn, passive) = self
            .target_dummy_state_mut(guid)
            .map_or((0, 0), |s| (s.spawn_effect, s.passive_spell));
        if spawn != 0 {
            self.do_cast_spell_if_can(guid, spawn, CastTarget::SelfCast);
        }
        if passive != 0 {
            self.apply_aura_by_id(guid, passive, guid);
        }
    }

    /// Empty `Aggro`/`AttackStart`/`EnterEvadeMode` (1339-1343).
    #[allow(clippy::unused_self)]
    pub(super) fn target_dummy_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    /// `npc_target_dummyAI::UpdateAI` (1345-1360): corpse on expiry.
    pub(super) fn target_dummy_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let active = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::TargetDummy(s)) if s.active),
        );
        if !active {
            return;
        }
        let due = {
            let Some(s) = self.target_dummy_state_mut(guid) else {
                return;
            };
            if s.stay_time_ms < diff_ms {
                true
            } else {
                s.stay_time_ms -= diff_ms;
                false
            }
        };
        if due {
            // Fork `CombatStop()` + `DoKillUnit(self)` (cpp 1352-1356,
            // leaves a corpse). `CombatStop` is ported; the self-kill
            // needs a damage/death helper — named remainder, owner
            // S-57B (combat/damage seam).
            self.combat_stop(guid, false);
            if let Some(s) = self.target_dummy_state_mut(guid) {
                s.active = false;
            }
        }
    }

    /// `npc_shahramAI::Reset` (empty) + `DespawnShahram` (1480; pet unsummon NEEDS).
    #[allow(clippy::unused_self)]
    pub(super) fn shahram_reset(&mut self, _guid: ObjectGuid) {}

    fn shahram_despawn(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork `ToPet()->Unsummon(PET_SAVE_AS_DELETED)`; no pet
        // helper found, immediate despawn approximated.
        self.despawn_creature_now(guid, 0);
    }

    /// `npc_shahramAI::UpdatePetAI` (1408-1467; pet base first, NOTE-9) folded
    /// with `UpdateAI` (1470-1478; the 10s hard cap runs first).
    pub(super) fn shahram_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let expired = {
            let Some(s) = self.shahram_state_mut(guid) else {
                return;
            };
            if s.despawn_timer_ms > diff_ms {
                s.despawn_timer_ms -= diff_ms;
                false
            } else {
                true
            }
        };
        if expired {
            self.shahram_despawn(guid);
            return;
        }
        let active = {
            let Some(s) = self.shahram_state_mut(guid) else {
                return;
            };
            s.combat_despawn_timer_ms > diff_ms
        };
        if active {
            let debuffed = self.ai.get(&guid).is_some_and(
                |ai| matches!(&ai.script, Some(CreatureScriptAi::Shahram(s)) if s.cast_debuff),
            );
            let buffed = self.ai.get(&guid).is_some_and(
                |ai| matches!(&ai.script, Some(CreatureScriptAi::Shahram(s)) if s.cast_buff),
            );
            let mut spell = 0;
            if !debuffed {
                spell = match self.rng.urand(0, 2) {
                    0 => SHAHRAM_SPELL_CURSE,
                    1 => SHAHRAM_SPELL_FLAMES,
                    _ => SHAHRAM_SPELL_MIGHT,
                };
                // Fork nulls the pick when no victim is in 10.0.
                let in_range = match (
                    self.unit_position(guid),
                    self.unit_victim(guid).and_then(|v| self.unit_position(v)),
                ) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        dx * dx + dy * dy <= 10.0 * 10.0
                    }
                    _ => false,
                };
                if !in_range {
                    spell = 0;
                }
            } else if !buffed {
                spell = match self.rng.urand(0, 3) {
                    0 => SHAHRAM_SPELL_BLESSING,
                    1 => SHAHRAM_SPELL_FIST,
                    _ => SHAHRAM_SPELL_WILL,
                };
            }
            if spell != 0 && self.do_cast_spell_if_can(guid, spell, CastTarget::SelfCast) {
                if let Some(s) = self.shahram_state_mut(guid) {
                    if s.cast_debuff {
                        s.cast_buff = true;
                    } else {
                        s.cast_debuff = true;
                    }
                }
            }
            if let Some(s) = self.shahram_state_mut(guid) {
                s.combat_despawn_timer_ms -= diff_ms;
            }
        } else {
            self.shahram_despawn(guid);
        }
    }

    /// `npc_goblin_land_mineAI::Reset` (1515-1519; MLOS arming NOTE-5).
    pub(super) fn land_mine_reset(&mut self, guid: ObjectGuid) {
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
    }

    /// `MoveInLineOfSight` (1521-1528): hostile within 5.0 trips the fuse.
    pub(super) fn land_mine_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let (armed, detonation, despawn) =
            self.ai
                .get(&guid)
                .map_or((false, true, true), |ai| match &ai.script {
                    Some(CreatureScriptAi::GoblinLandMine(s)) => (s.armed, s.detonation, s.despawn),
                    _ => (false, true, true),
                });
        if !armed || detonation || despawn {
            return;
        }
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 5.0 * 5.0
            }
            _ => false,
        };
        // fork: only hostiles trip the mine.
        if near && Self::is_hostile_pair(who, guid) {
            if let Some(s) = self.land_mine_state_mut(guid) {
                s.detonation = true;
            }
        }
    }

    /// `npc_goblin_land_mineAI::UpdateAI` (1530-1584).
    pub(super) fn land_mine_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Self-despawn clock (1533-1541).
        let despawn = self.land_mine_state_mut(guid).is_none_or(|s| s.despawn);
        if !despawn {
            let due = {
                let Some(s) = self.land_mine_state_mut(guid) else {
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
                if let Some(s) = self.land_mine_state_mut(guid) {
                    s.despawn = true;
                }
            }
        }
        // Arming clock (1543-1554); returns early while unarmed.
        let armed = self.land_mine_state_mut(guid).is_some_and(|s| s.armed);
        if !armed {
            let due = {
                let Some(s) = self.land_mine_state_mut(guid) else {
                    return;
                };
                if s.arm_timer_ms < diff_ms {
                    true
                } else {
                    s.arm_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if let Some(s) = self.land_mine_state_mut(guid) {
                    s.armed = true;
                }
            }
            return;
        }
        // Detonation arm (1556-1569).
        let (detonation, despawn) =
            self.ai
                .get(&guid)
                .map_or((false, true), |ai| match &ai.script {
                    Some(CreatureScriptAi::GoblinLandMine(s)) => (s.detonation, s.despawn),
                    _ => (false, true),
                });
        if detonation && !despawn {
            // NEEDS-MAP-HELPER: fork `DoStartNoMovement(victim)`; none found.
            let due = {
                let Some(s) = self.land_mine_state_mut(guid) else {
                    return;
                };
                if s.detonation_timer_ms < diff_ms {
                    true
                } else {
                    s.detonation_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // Fork is a raw `CastSpell` (no CAST_OK gate).
                self.do_cast_spell_if_can(guid, GLM_SPELL_DETONATION, CastTarget::SelfCast);
                if let Some(s) = self.land_mine_state_mut(guid) {
                    s.despawn = true;
                    s.despawn_timer_ms = 500;
                    s.detonation = false;
                }
            }
        }
        // Despawn arm (1571-1583).
        let despawn = self.land_mine_state_mut(guid).is_some_and(|s| s.despawn);
        if despawn {
            let due = {
                let Some(s) = self.land_mine_state_mut(guid) else {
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
                // NEEDS-MAP-HELPER: fork `GetOwner()->RemoveGuardian` +
                // `RemoveFromWorld()` (no corpse); owner/guardian helpers missing.
                self.despawn_creature_now(guid, 0);
            }
        }
    }

    /// `npc_sickly_critterAI::ResetCreature` fold (1624-1629; `Reset` is empty,
    /// `JustRespawned` re-runs it + critter base NOTE-9).
    pub(super) fn sickly_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.sickly_state_mut(guid) {
            s.is_hit = false;
            s.modify = false;
            s.timer_ms = 1500;
        }
    }

    pub(super) fn sickly_just_respawned(&mut self, guid: ObjectGuid) {
        self.sickly_reset(guid);
    }

    /// `SpellHit` (1631-1660): salve turns the critter.
    pub(super) fn sickly_spell_hit(&mut self, guid: ObjectGuid, caster: ObjectGuid, spell_id: u32) {
        if spell_id != SICKLY_SPELL_APPLY_SALVE {
            // NEEDS-MAP-HELPER: base `CritterAI::SpellHit`; critter base NOTE-9.
            return;
        }
        let hit = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::SicklyCritter(s)) if s.is_hit),
        );
        if hit {
            return;
        }
        // NEEDS-MAP-HELPER: fork `ToPlayer()` + entry gate (12298/12296) +
        // `GetTeam()`; no player/entry helpers found. Records the cure.
        if let Some(s) = self.sickly_state_mut(guid) {
            s.player_guid = Some(caster);
            s.team = 0;
            s.modify = true;
            s.is_hit = true;
        }
        // NEEDS-MAP-HELPER: fork `MoveFleeing(player)` + `ForcedDespawn(10_000)`;
        // none found (despawn approximated, flee dropped).
        self.despawn_creature_now(guid, 10);
    }

    /// `npc_sickly_critterAI::UpdateAI` (1662-1691; critter base NOTE-9).
    pub(super) fn sickly_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let modify = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::SicklyCritter(s)) if s.modify),
        );
        if modify {
            let due = {
                let Some(s) = self.sickly_state_mut(guid) else {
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
                // Fork cure (npcs_special.cpp:1668-1684): entry + model
                // by team (`SetEntry` is the field write only; the
                // aura clear below is already transcribed). The
                // player/group salve reward stays: no quest-reward
                // helper on `Map`.
                let (team, player) = self
                    .sickly_state_mut(guid)
                    .map_or((0, None), |s| (s.team, s.player_guid));
                let cured_entry = if team == 0 {
                    SICKLY_NPC_CURED_DEER
                } else {
                    SICKLY_NPC_CURED_GAZELLE
                };
                let cured_model = if team == 0 {
                    SICKLY_MODEL_CURED_DEER
                } else {
                    SICKLY_MODEL_CURED_GAZELLE
                };
                if let Some(u) = self.unit_base_mut(guid) {
                    u.values().set_u32(offsets::OBJECT_FIELD_ENTRY, cured_entry);
                }
                let _ = self.unit_set_display_id(guid, cured_model);
                let _ = player;
                self.cancel_aura(guid, SICKLY_SPELL_AURA);
                if let Some(s) = self.sickly_state_mut(guid) {
                    s.modify = false;
                }
            }
        }
    }

    /// `npc_goblin_bomb_dispenserAI::Reset` (empty) + `ResetCreature` fold
    /// (1726-1732; passive aura) + `JustDied` (1734-1738) + `UpdateAI` (1740-1754).
    pub(super) fn bomb_dispenser_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.bomb_dispenser_state_mut(guid) {
            s.exploded = false;
            s.alive_timer_ms = 60_000;
        }
        self.do_cast_spell_if_can(guid, BOMBDISP_SPELL_PASSIVE, CastTarget::SelfCast);
    }

    #[allow(clippy::unused_self)]
    pub(super) fn bomb_dispenser_just_died(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork `ToPet()->DelayedUnsummon(5000, DELETED)`; none found.
        let _ = guid;
    }

    pub(super) fn bomb_dispenser_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let exploded = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::BombDispenser(s)) if s.exploded),
        );
        if exploded {
            return;
        }
        let due = {
            let Some(s) = self.bomb_dispenser_state_mut(guid) else {
                return;
            };
            if s.alive_timer_ms <= diff_ms {
                true
            } else {
                s.alive_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Fork is a raw `CastSpell` (no CAST_OK gate).
            self.do_cast_spell_if_can(guid, BOMBDISP_SPELL_EXPLOSION, CastTarget::SelfCast);
            if let Some(s) = self.bomb_dispenser_state_mut(guid) {
                s.exploded = true;
            }
        }
    }

    /// `npc_explosive_sheepAI` (1785-1815; same shape, 3-minute fuse).
    pub(super) fn explosive_sheep_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.explosive_sheep_state_mut(guid) {
            s.exploded = false;
            s.alive_timer_ms = 180_000;
        }
        self.do_cast_spell_if_can(guid, SHEEP_SPELL_PASSIVE, CastTarget::SelfCast);
    }

    #[allow(clippy::unused_self)]
    pub(super) fn explosive_sheep_just_died(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork `ToPet()->DelayedUnsummon(5000, DELETED)`; none found.
        let _ = guid;
    }

    pub(super) fn explosive_sheep_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let exploded = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::ExplosiveSheep(s)) if s.exploded),
        );
        if exploded {
            return;
        }
        let due = {
            let Some(s) = self.explosive_sheep_state_mut(guid) else {
                return;
            };
            if s.alive_timer_ms <= diff_ms {
                true
            } else {
                s.alive_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.do_cast_spell_if_can(guid, SHEEP_SPELL_EXPLOSION, CastTarget::SelfCast);
            if let Some(s) = self.explosive_sheep_state_mut(guid) {
                s.exploded = true;
            }
        }
    }

    /// `npc_kwee_peddlefeetAI::Reset` (empty; ctor event/flag work NOTE-4/5).
    #[allow(clippy::unused_self)]
    pub(super) fn kwee_reset(&mut self, _guid: ObjectGuid) {}

    /// `npc_kwee_peddlefeetAI::SetVariables` (1878-1909; saved vars NOTE-6).
    #[allow(dead_code)] // wired by the bind step (saved vars, NOTE-6)
    #[allow(clippy::unused_self)]
    fn kwee_set_variables(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork `sObjectMgr.GetSavedVariable` reads for
        // `VAR_KWEE_*` (2200-2207); no saved-var helper found.
        let _ = guid;
    }

    /// `npc_kwee_peddlefeetAI::ResetVariablesAndDisableWinnerEvents` (1910-1924).
    #[allow(dead_code)] // wired by the remove path (no dispatcher yet)
    #[allow(clippy::unused_self)]
    fn kwee_reset_variables(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork saved-var resets + `EnableEvent(i, false)` for
        // winner events 110-115; none found.
        let _ = guid;
    }

    /// `npc_kwee_peddlefeetAI::OnRemoveFromWorld` (1926-1976).
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the remove path (no dispatcher yet)
    #[allow(clippy::unused_self)]
    fn kwee_on_remove_from_world(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork questgiver-flag read, zone-id read, winner event
        // enabling (110-115) by zone (1637/1638/1497/1519/1537/1657); none found.
        let _ = guid;
    }

    /// `npc_kwee_peddlefeetAI::ReceiveEmote` (1978-1985; kiss -> smitten).
    /// NO-DISPATCHER-YET (unlisted virtual; `TEXTEMOTE_KISS` value NOTE-7).
    #[allow(dead_code)] // wired by the emote path (no dispatcher yet)
    #[allow(clippy::unused_self)]
    fn kwee_receive_emote(&mut self, guid: ObjectGuid, player: ObjectGuid, emote: u32) {
        // NEEDS-MAP-HELPER: fork `TEXTEMOTE_KISS` gate + `CastSpell(player,
        // SMITTEN)`; emote-table/player-cast helpers missing.
        let _ = (guid, player, emote);
    }

    /// `npc_oozeling_jubjubAI::Reset` (2055) + `SpellHit` (2057-2061).
    pub(super) fn jubjub_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.jubjub_state_mut(guid) {
            s.return_timer_ms = 0;
        }
    }

    pub(super) fn jubjub_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == JUBJUB_SPELL_MUG {
            if let Some(s) = self.jubjub_state_mut(guid) {
                s.return_timer_ms = 10_000;
            }
        }
    }

    /// `npc_oozeling_jubjubAI::MovementInform` (2063-2071; point 1, mug guzzle).
    pub(super) fn jubjub_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        if point_id != 1 {
            return;
        }
        // `MonsterTextEmote` carries the guzzle text id.
        self.do_script_text(JUBJUB_EMOTE_GUZZLE_ALE, guid, None, -1);
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        self.stop_moving(guid);
        if let Some(s) = self.jubjub_state_mut(guid) {
            s.return_timer_ms = 3000;
        }
    }

    /// `npc_oozeling_jubjubAI::UpdateAI` (2073-2095; pet base NOTE-9).
    pub(super) fn jubjub_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let active = self.jubjub_state_mut(guid).map_or(0, |s| s.return_timer_ms) != 0;
        if active {
            let due = {
                let Some(s) = self.jubjub_state_mut(guid) else {
                    return;
                };
                if s.return_timer_ms <= diff_ms {
                    true
                } else {
                    s.return_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if let Some(s) = self.jubjub_state_mut(guid) {
                    s.return_timer_ms = 0;
                }
                if let Some(u) = self.unit_base_mut(guid) {
                    u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
                }
                // NEEDS-MAP-HELPER: fork deactivates the nearest mug GO (165578)
                // within 1.0 (`SetLootState` + `AddObjectToRemoveList`); no GO
                // helpers found.
            }
        }
    }

    // ---- scourge invasion ----

    fn mouth_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MouthAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::MouthOfKelthuzad(s)) => Some(s),
            _ => None,
        })
    }

    fn necropolis_health_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut NecropolisHealthAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::NecropolisHealth(s)) => Some(s),
            _ => None,
        })
    }

    fn necrotic_shard_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut NecroticShardAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::NecroticShard(s)) => Some(s),
            _ => None,
        })
    }

    fn minion_spawner_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MinionSpawnerAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::MinionSpawner(s)) => Some(s),
            _ => None,
        })
    }

    fn cultist_engineer_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CultistEngineerAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::CultistEngineer(s)) => Some(s),
            _ => None,
        })
    }

    fn scourge_minion_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ScourgeMinionAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ScourgeMinion(s)) => Some(s),
            _ => None,
        })
    }

    fn pallid_horror_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PallidHorrorAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::PallidHorror(s)) => Some(s),
            _ => None,
        })
    }

    /// Zone-yell text picker for the Mouth (`PickRandomValue` of 4).
    fn mouth_random_yell(&mut self) -> i32 {
        match self.rng.urand(0, 3) {
            0 => SI_BCT_MOUTH_RANDOM_1,
            1 => SI_BCT_MOUTH_RANDOM_2,
            2 => SI_BCT_MOUTH_RANDOM_3,
            _ => SI_BCT_MOUTH_RANDOM_4,
        }
    }

    /// `MouthAI::Reset` (empty; ctor schedules the yell -> reset, NOTE-4).
    pub(super) fn mouth_reset(&mut self, guid: ObjectGuid) {
        let next = self.rng.urand(150_000, 3_600_000);
        if let Some(s) = self.mouth_state_mut(guid) {
            s.yell_timer_ms = next;
        }
    }

    /// `MouthAI::OnScriptEventHappened` (295-312): zone-start/stop fanfare.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the world-script event bus (no dispatcher yet)
    fn mouth_on_script_event(&mut self, guid: ObjectGuid, event: u32) {
        // NEEDS-MAP-HELPER: fork `ChangeZoneEventStatus` + `SetWeather` (storm on
        // start, rain off on stop); none found.
        match event {
            SI_EVENT_MOUTH_ZONE_START => {
                let text = if self.rng.urand(0, 1) == 0 {
                    SI_BCT_MOUTH_SPAWN_1
                } else {
                    SI_BCT_MOUTH_SPAWN_2
                };
                self.do_script_text(text, guid, None, SI_CHAT_ZONE_YELL);
            }
            SI_EVENT_MOUTH_ZONE_STOP => {
                let text = match self.rng.urand(0, 2) {
                    0 => SI_BCT_MOUTH_DESPAWN_1,
                    1 => SI_BCT_MOUTH_DESPAWN_2,
                    _ => SI_BCT_MOUTH_DESPAWN_3,
                };
                self.do_script_text(text, guid, None, SI_CHAT_ZONE_YELL);
                self.despawn_creature_now(guid, 0);
            }
            _ => {}
        }
    }

    /// `MouthAI::UpdateAI` (314-330): the single `EVENT_MOUTH_OF_KELTHUZAD_YELL`
    /// (id 6) timer.
    pub(super) fn mouth_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.mouth_state_mut(guid) else {
                return;
            };
            if s.yell_timer_ms < diff_ms {
                true
            } else {
                s.yell_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let text = self.mouth_random_yell();
            self.do_script_text(text, guid, None, SI_CHAT_ZONE_YELL);
            let next = self.rng.urand(150_000, 3_600_000);
            if let Some(s) = self.mouth_state_mut(guid) {
                s.yell_timer_ms = next;
            }
        }
    }

    /// `NecropolisAI::SpellHit` (346-356). STATELESS (no state struct).
    /// Active/visibility setup at spawn is NOTE-5.
    pub(super) fn necropolis_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != SI_SPELL_COMMUNIQUE_TIMER_NECROPOLIS {
            return;
        }
        // NEEDS-MAP-HELPER: fork `HasAura(COMMUNIQUE_NECROPOLIS_TO_PROXIES)`; no
        // has-aura helper found, re-cast kept unconditional.
        self.do_cast_spell_if_can(
            guid,
            SI_SPELL_COMMUNIQUE_NECROPOLIS_TO_PROXIES,
            CastTarget::SelfCast,
        );
    }

    /// `NecropolisHealthAI::Reset` (empty).
    #[allow(clippy::unused_self)]
    pub(super) fn necropolis_health_reset(&mut self, _guid: ObjectGuid) {}

    /// `NecropolisHealthAI::SpellHit` (373-390).
    pub(super) fn necropolis_health_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        match spell_id {
            SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH => {
                self.do_cast_spell_if_can(guid, SI_SPELL_ZAP_NECROPOLIS, CastTarget::SelfCast);
            }
            SI_SPELL_ZAP_NECROPOLIS => {
                // NEEDS-MAP-HELPER: fork `DealDamage(self, 666)`; approximated with
                // the zap counter only (7th zap kills via `ZAP_CRYSTAL_CORPSE`).
                if let Some(s) = self.necropolis_health_state_mut(guid) {
                    s.zapped += 1;
                }
                let zapped = self
                    .necropolis_health_state_mut(guid)
                    .map_or(0, |s| s.zapped);
                if zapped >= 7 {
                    self.do_cast_spell_if_can(
                        guid,
                        SI_SPELL_ZAP_CRYSTAL_CORPSE,
                        CastTarget::SelfCast,
                    );
                }
            }
            _ => {}
        }
    }

    /// `NecropolisHealthAI::JustDied` (392-417).
    pub(super) fn necropolis_health_just_died(&mut self, guid: ObjectGuid) {
        // Nearest necropolis gets the despawner communique (`GetClosestCreature
        // WithEntry`; `find_creature_by_entry` is not nearest, so scan inline).
        let me = self.unit_position(guid).unwrap_or_default();
        let necropolis = self
            .creatures
            .values()
            .filter(|c| c.info.entry == SI_NPC_NECROPOLIS && c.unit.is_alive())
            .map(|c| {
                let p = c.unit.world.position();
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                (c.unit.guid(), dx * dx + dy * dy)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, _)| g);
        if let Some(necropolis) = necropolis {
            self.do_cast_spell_if_can(guid, SI_SPELL_DESPAWNER_OTHER, CastTarget::Unit(necropolis));
        }
        // NEEDS-MAP-HELPER: fork decrements the zone `VAR_Z_*` saved variable by
        // zone id (1421/1377/3428/139/3429/28 -> VAR_Z_EPL/WPL/DUSKWOOD/etc.);
        // no zone/saved-var helpers found.
    }

    /// `NecropolisHealthAI::SpellHitTarget` (419-431): necropolis answers death.
    #[allow(clippy::unused_self)]
    pub(super) fn necropolis_health_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != SI_SPELL_DESPAWNER_OTHER {
            return;
        }
        // NEEDS-MAP-HELPER: fork gates on target entry (NECROPOLIS) and despawns
        // the necropolis GOs (179186-179191) in its zone + `RemoveFromWorld`
        // both; no entry/GO-despawn helpers found.
        let _ = (guid, target);
    }

    /// `NecropolisProxyAI::SpellHit` (448-465). STATELESS.
    pub(super) fn necropolis_proxy_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        match spell_id {
            SI_SPELL_COMMUNIQUE_NECROPOLIS_TO_PROXIES => {
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_PROXY_TO_NECROPOLIS,
                    CastTarget::SelfCast,
                );
            }
            SI_SPELL_COMMUNIQUE_RELAY_TO_PROXY => {
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_PROXY_TO_RELAY,
                    CastTarget::SelfCast,
                );
            }
            SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH => {
                // Nearest necropolis-health relays the death communique.
                let me = self.unit_position(guid).unwrap_or_default();
                let health = self
                    .creatures
                    .values()
                    .filter(|c| c.info.entry == SI_NPC_NECROPOLIS_HEALTH && c.unit.is_alive())
                    .map(|c| {
                        let p = c.unit.world.position();
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        (c.unit.guid(), dx * dx + dy * dy)
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(g, _)| g);
                if let Some(health) = health {
                    self.do_cast_spell_if_can(
                        guid,
                        SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH,
                        CastTarget::Unit(health),
                    );
                }
            }
            _ => {}
        }
    }

    /// `NecropolisProxyAI::SpellHitTarget` (467-474).
    pub(super) fn necropolis_proxy_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        _target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH {
            // NEEDS-MAP-HELPER: fork `RemoveFromWorld()`; approximated with an
            // immediate despawn.
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `NecropolisRelayAI::SpellHit` (492-508). STATELESS.
    pub(super) fn necropolis_relay_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        match spell_id {
            SI_SPELL_COMMUNIQUE_PROXY_TO_RELAY => {
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_RELAY_TO_PROXY,
                    CastTarget::SelfCast,
                );
            }
            SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY | SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH => {
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_RELAY_TO_CAMP,
                    CastTarget::SelfCast,
                );
            }
            _ => {}
        }
    }

    /// `NecropolisRelayAI::SpellHitTarget` (510-517).
    pub(super) fn necropolis_relay_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        _target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH {
            // NEEDS-MAP-HELPER: fork `RemoveFromWorld()`; approximated with an
            // immediate despawn.
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `NecroticShard::Reset` (empty).
    /// NOTE-4: the ctor is entry-gated (damaged 16172 schedules both spawner
    /// events with `GetFindersAmount()`; normal removes nearby shards) and must
    /// set `finders`/`spawner_*` at bind; no entry helper found.
    /// NEEDS-MAP-HELPER: fork `GetFindersAmount()` (FINDER within 60.0).
    #[allow(clippy::unused_self)]
    pub(super) fn necrotic_shard_reset(&mut self, _guid: ObjectGuid) {}

    /// `NecroticShard::SpellHit` (575-638).
    #[allow(clippy::match_same_arms)]
    pub(super) fn necrotic_shard_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        match spell_id {
            SI_SPELL_ZAP_CRYSTAL_CORPSE => {
                // NEEDS-MAP-HELPER: fork `DealDamage(self, maxhealth / 4)`;
                // damage dropped.
            }
            SI_SPELL_COMMUNIQUE_RELAY_TO_CAMP => {
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_CAMP_RECEIVES_COMMUNIQUE,
                    CastTarget::SelfCast,
                );
            }
            SI_SPELL_CHOOSE_CAMP_TYPE => {
                let pick = match self.rng.urand(0, 2) {
                    0 => SI_SPELL_CAMP_GHOUL_SKELETON,
                    1 => SI_SPELL_CAMP_GHOST_GHOUL,
                    _ => SI_SPELL_CAMP_GHOST_SKELETON,
                };
                if let Some(s) = self.necrotic_shard_state_mut(guid) {
                    s.camp_type = pick;
                }
                self.do_cast_spell_if_can(guid, pick, CastTarget::SelfCast);
            }
            SI_SPELL_CAMP_RECEIVES_COMMUNIQUE => {
                // NEEDS-MAP-HELPER: fork gates on `!GetCampType` + own entry
                // (NECROTIC_SHARD); no aura/entry helpers found, arm kept.
                // NEEDS-MAP-HELPER: fork `GetFindersAmount()`; count stays 0.
                self.do_cast_spell_if_can(guid, SI_SPELL_CHOOSE_CAMP_TYPE, CastTarget::SelfCast);
                if let Some(s) = self.necrotic_shard_state_mut(guid) {
                    s.spawner_small_timer_ms = 0;
                    s.spawner_small_on = true;
                }
            }
            SI_SPELL_FIND_CAMP_TYPE => {
                // NEEDS-MAP-HELPER: fork returns when `m_finders < HasMinion(self,
                // 60)`; no minion-scan helper found, trap arm kept unconditional.
                // The finder (caster) lays the camp trap by the shard's aura.
                let camp = self
                    .necrotic_shard_state_mut(guid)
                    .map_or(0, |s| s.camp_type);
                let trap = match camp {
                    SI_SPELL_CAMP_GHOST_SKELETON => SI_SPELL_SUMMON_MINION_GHOST_SKELETON,
                    SI_SPELL_CAMP_GHOST_GHOUL => SI_SPELL_SUMMON_MINION_GHOST_GHOUL,
                    SI_SPELL_CAMP_GHOUL_SKELETON => SI_SPELL_SUMMON_MINION_GHOUL_SKELETON,
                    _ => 0,
                };
                if trap != 0 {
                    self.do_cast_spell_if_can(caster, trap, CastTarget::Unit(caster));
                }
            }
            SI_SPELL_ZAP_NECROPOLIS => {
                // NEEDS-MAP-HELPER: fork `DealDamage(self, 1332)`; damage dropped.
                self.do_cast_spell_if_can(guid, SI_SPELL_ZAP_CRYSTAL_CORPSE, CastTarget::SelfCast);
            }
            SI_SPELL_CREATE_SUMMONER_SHIELD => {
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY,
                    CastTarget::SelfCast,
                );
            }
            _ => {}
        }
    }

    /// `NecroticShard::SpellHitTarget` (640-649): shard answers death.
    pub(super) fn necrotic_shard_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        _target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH {
            // NEEDS-MAP-HELPER: fork gates on own entry (NECROTIC_SHARD) and
            // `RemoveFromWorld()`s self; no entry helper found.
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `NecroticShard::DamageTaken` (651-667): crossed-faction chip damage only.
    #[allow(clippy::unused_self)]
    pub(super) fn necrotic_shard_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        // NEEDS-MAP-HELPER: fork compares faction templates (`GetFactionTemplateEntry`
        // both sides); no faction helper found, damage zeroed unconditionally.
        let _ = (guid, attacker);
        *damage = 0;
    }

    /// `NecroticShard::HealedBy` (615-616): no healing possible (`uiHealedAmount
    /// = 0`), shaped like `damage_taken`.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the heal path (no dispatcher yet)
    #[allow(clippy::unused_self)]
    fn necrotic_shard_healed_by(
        &mut self,
        guid: ObjectGuid,
        _healer: ObjectGuid,
        healed: &mut u32,
    ) {
        let _ = guid;
        *healed = 0;
    }

    /// `NecroticShard::JustDied` (621-649), entry-switched.
    /// NEEDS-MAP-HELPER: fork switches on own entry (16136 normal vs 16172
    /// damaged); no entry helper found. The normal arm runs below; set
    /// `damaged = true` at bind for the damaged arm once the helper lands.
    pub(super) fn necrotic_shard_just_died(&mut self, guid: ObjectGuid) {
        let damaged = false;
        if damaged {
            // Damaged arm: buff players, death-bolt the nearest relay (200),
            // then cultist/doodad cleanup.
            self.do_cast_spell_if_can(guid, SI_SPELL_SOUL_REVIVAL, CastTarget::SelfCast);
            let me = self.unit_position(guid).unwrap_or_default();
            let relay = self
                .creatures
                .values()
                .filter(|c| c.info.entry == SI_NPC_NECROPOLIS_RELAY && c.unit.is_alive())
                .map(|c| {
                    let p = c.unit.world.position();
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (c.unit.guid(), dx * dx + dy * dy)
                })
                .filter(|(_, d)| *d <= 200.0 * 200.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g);
            if let Some(relay) = relay {
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH,
                    CastTarget::Unit(relay),
                );
            }
            // NEEDS-MAP-HELPER: fork `DespawnCultists()` + `DespawnEventDoodads()`;
            // none found.
        } else {
            // Normal arm: summon the damaged shard at self, hand it the camp
            // type (or `CHOOSE_CAMP_TYPE` when none), then self `RemoveFromWorld`.
            if let Some(pos) = self.unit_position(guid) {
                let created = self.summon_creature(
                    SI_NPC_DAMAGED_SHARD,
                    Position::new(pos.x, pos.y, pos.z, pos.o),
                    guid,
                    SI_TEMPSUMMON_TIMED_OR_DEAD,
                    0,
                );
                if let Some(shard) = created {
                    let camp = self
                        .necrotic_shard_state_mut(guid)
                        .map_or(0, |s| s.camp_type);
                    if camp != 0 {
                        self.do_cast_spell_if_can(shard, camp, CastTarget::Unit(shard));
                    } else {
                        self.do_cast_spell_if_can(
                            shard,
                            SI_SPELL_CHOOSE_CAMP_TYPE,
                            CastTarget::Unit(shard),
                        );
                    }
                    self.despawn_creature_now(guid, 0);
                }
            }
        }
        // Cracked-crystal death rattle (both arms in the fork header flow).
        self.do_cast_spell_if_can(guid, SI_SPELL_CRACKED_CRYSTAL, CastTarget::SelfCast);
    }

    /// `NecroticShard::UpdateAI` (706-723): the two spawner events.
    pub(super) fn necrotic_shard_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let small_on = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::NecroticShard(s)) if s.spawner_small_on)
        });
        if small_on {
            let due = {
                let Some(s) = self.necrotic_shard_state_mut(guid) else {
                    return;
                };
                if s.spawner_small_timer_ms < diff_ms {
                    true
                } else {
                    s.spawner_small_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // NEEDS-MAP-HELPER: fork `FindNearestFinders()` (FINDER sorted by
                // distance), each finder casts `FIND_CAMP_TYPE` + `SetRespawnDelay
                // (FINDER_RESPAWN_TIME)` + `DisappearAndDie()`; finder iteration
                // and respawn-delay writes missing.
                if let Some(s) = self.necrotic_shard_state_mut(guid) {
                    s.spawner_small_timer_ms = 1500;
                }
            }
        }
        let buttress_on = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::NecroticShard(s)) if s.spawner_buttress_on)
        });
        if buttress_on {
            let due = {
                let Some(s) = self.necrotic_shard_state_mut(guid) else {
                    return;
                };
                if s.spawner_buttress_timer_ms < diff_ms {
                    true
                } else {
                    s.spawner_buttress_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // NEEDS-MAP-HELPER: fork `SetFullHealth()` + `DespawnShadows()`
                // + `SummonCultists()` (4 engineers on a 3.5 circle +
                // `OnScriptEventHappened(7166)`); none found.
                if let Some(s) = self.necrotic_shard_state_mut(guid) {
                    s.spawner_buttress_timer_ms = 3000;
                }
            }
        }
    }

    /// `MinionspawnerAI::Reset` (empty; ctor schedules 2000 -> `new()`).
    #[allow(clippy::unused_self)]
    pub(super) fn minion_spawner_reset(&mut self, _guid: ObjectGuid) {}

    /// `MinionspawnerAI::SelectRandomUncommonMinionEntry` (739-757) +
    /// `UpdateAI` (759-777).
    pub(super) fn minion_spawner_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let on = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::MinionSpawner(s)) if s.summon_on),
        );
        if !on {
            return;
        }
        let due = {
            let Some(s) = self.minion_spawner_state_mut(guid) else {
                return;
            };
            if s.summon_timer_ms <= diff_ms {
                true
            } else {
                s.summon_timer_ms -= diff_ms;
                false
            }
        };
        if !due {
            return;
        }
        // NEEDS-MAP-HELPER: fork gates on spawner entry (16306/16336/16338) and
        // `UncommonMinionspawner()` (1/217 roll + no rares within 150); no entry
        // helper found. Rare/common pick kept as a 1/217 roll.
        let rare = self.rng.urand(0, 216) == 0;
        let entry = if rare {
            match self.rng.urand(0, 4) {
                0 => SI_NPC_GHOUL_BERSERKER,
                1 => SI_NPC_SPECTRAL_SOLDIER,
                2 => SI_NPC_SKELETAL_SHOCKTROOPER,
                3 => SI_NPC_LUMBERING_HORROR,
                _ => SI_NPC_BONE_WITCH,
            }
        } else {
            SI_NPC_SPIRIT_OF_DAMNED
        };
        if let Some(pos) = self.unit_position(guid) {
            let created = self.summon_creature(
                entry,
                Position::new(pos.x, pos.y, pos.z, pos.o),
                guid,
                SI_TEMPSUMMON_TIMED_OR_DEAD,
                3_600_000,
            );
            if let Some(minion) = created {
                // `SetWanderDistance(10)` (minion spawner); `SendSpellGo`
                // is unmodeled — named remainder.
                if let Some(c) = self.creatures.get_mut(&minion) {
                    c.wander_distance = 10.0;
                }
                self.do_cast_spell_if_can(minion, SI_SPELL_MINION_SPAWN_IN, CastTarget::SelfCast);
            }
        }
        if let Some(s) = self.minion_spawner_state_mut(guid) {
            s.summon_timer_ms = 60_000;
        }
    }

    /// `npc_cultist_engineer::Reset` (empty; ctor CHANNELING -> `new()` off).
    #[allow(clippy::unused_self)]
    pub(super) fn cultist_engineer_reset(&mut self, _guid: ObjectGuid) {}

    /// `npc_cultist_engineer::JustDied` (797-812).
    pub(super) fn cultist_engineer_just_died(&mut self, guid: ObjectGuid) {
        // Nearest damaged shard hears the death communique.
        let me = self.unit_position(guid).unwrap_or_default();
        let shard = self
            .creatures
            .values()
            .filter(|c| c.info.entry == SI_NPC_DAMAGED_SHARD && c.unit.is_alive())
            .map(|c| {
                let p = c.unit.world.position();
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                (c.unit.guid(), dx * dx + dy * dy)
            })
            .filter(|(_, d)| *d <= 15.0 * 15.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, _)| g);
        if let Some(shard) = shard {
            self.do_cast_spell_if_can(guid, SI_SPELL_DAMAGE_CRYSTAL, CastTarget::Unit(shard));
            self.cancel_aura(shard, SI_SPELL_BUTTRESS_CHANNEL);
            // NEEDS-MAP-HELPER: fork resets the shard channeling spell id
            // (`SetChannelingSpellId(0)`); none found.
        }
        // NEEDS-MAP-HELPER: fork deletes the nearest `SUMMONER_SHIELD` GO within
        // `CONTACT_DISTANCE`; no GO-delete helper found.
    }

    /// `npc_cultist_engineer::OnScriptEventHappened` (824-855): the fork takes
    /// `(uiEvent, uiData, pInvoker)`; `uiData`/`pInvoker` have no hook params
    /// (dispatcher gap, NOTE-1). Shadow arm requires `uiEvent == 7166 &&
    /// uiData == 0` with a player invoker.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the shard summon path (no dispatcher yet)
    fn cultist_engineer_on_script_event(&mut self, guid: ObjectGuid, event: u32) {
        match event {
            7166 => {
                // NEEDS-MAP-HELPER: fork `pPlayer->SummonCreature(SHADOW_OF_DOOM)`
                // at the engineer (TIMED_OR_DEAD 3_600_000) + `IMMUNE_TO_PLAYER`
                // flag + facing + shadow `OnScriptEventHappened(NPC_SHADOW_OF_DOOM,
                // 0, player)` + `DestroyItemCount(NECROTIC_RUNE 22484, 8)` +
                // player `SendSpellGo(SUMMON_BOSS)`; summoner-owned summon kept.
                if let Some(pos) = self.unit_position(guid) {
                    self.summon_creature(
                        SI_NPC_SHADOW_OF_DOOM,
                        Position::new(pos.x, pos.y, pos.z, pos.o),
                        guid,
                        SI_TEMPSUMMON_TIMED_OR_DEAD,
                        3_600_000,
                    );
                }
                // NEEDS-MAP-HELPER: fork `DestroyItemCount(NECROTIC_RUNE 22484, 8)`
                // on the invoker + player `SendSpellGo(SUMMON_BOSS)`; none found.
                self.do_cast_spell_if_can(guid, SI_SPELL_QUIET_SUICIDE, CastTarget::SelfCast);
            }
            SI_NPC_CULTIST_ENGINEER => {
                // NEEDS-MAP-HELPER: fork `SetCorpseDelay(10)` + nearest-GO shield
                // pick; none found. Records the channeling arm.
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_CREATE_SUMMONER_SHIELD,
                    CastTarget::SelfCast,
                );
                self.do_cast_spell_if_can(guid, SI_SPELL_MINION_SPAWN_IN, CastTarget::SelfCast);
                if let Some(s) = self.cultist_engineer_state_mut(guid) {
                    s.channeling_timer_ms = 1000;
                    s.channeling_on = true;
                }
            }
            _ => {}
        }
    }

    /// `npc_cultist_engineer::UpdateAI` (790-822): the CHANNELING event (5).
    pub(super) fn cultist_engineer_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let on = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::CultistEngineer(s)) if s.channeling_on)
        });
        if !on {
            return;
        }
        let due = {
            let Some(s) = self.cultist_engineer_state_mut(guid) else {
                return;
            };
            if s.channeling_timer_ms <= diff_ms {
                true
            } else {
                s.channeling_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Channel the nearest damaged shard within 15 (790-801).
            let me = self.unit_position(guid).unwrap_or_default();
            let shard = self
                .creatures
                .values()
                .filter(|c| c.info.entry == SI_NPC_DAMAGED_SHARD && c.unit.is_alive())
                .map(|c| {
                    let p = c.unit.world.position();
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (c.unit.guid(), dx * dx + dy * dy)
                })
                .filter(|(_, d)| *d <= 15.0 * 15.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g);
            if let Some(shard) = shard {
                // NEEDS-MAP-HELPER: fork `UNIT_CHANNEL_SPELL` /
                // `UNIT_CHANNEL_OBJECT` field writes (both sides); none found.
                self.apply_aura_by_id(shard, SI_SPELL_BUTTRESS_CHANNEL, shard);
            }
            if let Some(s) = self.cultist_engineer_state_mut(guid) {
                s.channeling_timer_ms = 1000;
            }
        }
    }

    /// `ScourgeMinion::Reset` (887-896; entry-gated arms, NOTE-4).
    #[allow(clippy::unused_self)]
    pub(super) fn scourge_minion_reset(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork gates on entry (SHADOW_OF_DOOM schedules
        // mindflay/fear 2000, FLAMESHOCKER schedules touch 2000); no entry
        // helper found, bind must arm the matching pair.
        let _ = guid;
    }

    /// `ScourgeMinion::OnScriptEventHappened` (898-912).
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the shard/engineer summon path (no dispatcher yet)
    fn scourge_minion_on_script_event(&mut self, guid: ObjectGuid, event: u32) {
        match event {
            30 => {
                // Fork spawn say (broadcast-text 11698; no row in the
                // test DB snapshot, so this stays silent there —
                // same as before, fork-exact call).
                self.do_script_text(11698, guid, None, -1);
                self.do_cast_spell_if_can(guid, SI_SPELL_SPAWN_SMOKE, CastTarget::SelfCast);
                if let Some(s) = self.scourge_minion_state_mut(guid) {
                    s.start_attack_timer_ms = 5000;
                    s.start_attack_on = true;
                }
            }
            40 => {
                if let Some(s) = self.scourge_minion_state_mut(guid) {
                    s.touch_timer_ms = 0;
                    s.touch_on = true;
                    s.flameshocker_despawn_timer_ms = 60_000;
                    s.flameshocker_despawn_on = true;
                }
            }
            _ => {}
        }
    }

    /// `ScourgeMinion::JustDied` (914-925), entry-switched.
    /// NEEDS-MAP-HELPER: fork gates on entry (`SHADOW_OF_DOOM` vs FLAMESHOCKER);
    /// no entry helper found. The doom arm runs below; set `flameshocker = true`
    /// at bind for the revenge arm once the helper lands.
    pub(super) fn scourge_minion_just_died(&mut self, guid: ObjectGuid) {
        let flameshocker = false;
        if flameshocker {
            self.do_cast_spell_if_can(guid, SI_SPELL_FLAMESHOCKERS_REVENGE, CastTarget::SelfCast);
        } else {
            // Doom arm: camp-aura trap summon.
            // NEEDS-MAP-HELPER: fork picks the trap by `HasAura(CAMP_TYPE_*)`;
            // none found, ghost-ghoul trap kept as the default.
            self.do_cast_spell_if_can(
                guid,
                SI_SPELL_SUMMON_MINION_GHOST_GHOUL,
                CastTarget::SelfCast,
            );
        }
    }

    /// `ScourgeMinion::SpellHit` (927-935).
    pub(super) fn scourge_minion_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == SI_SPELL_SPIRIT_SPAWN_OUT {
            self.despawn_creature_now(guid, 3);
        }
    }

    /// `ScourgeMinion::MoveInLineOfSight` (937-956): flameshocker bait + base.
    pub(super) fn scourge_minion_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        // NEEDS-MAP-HELPER: fork gates the bait arm on own entry (FLAMESHOCKER);
        // no entry helper found. Guard/boss check kept via `si_is_guard_or_boss`.
        if self.si_is_guard_or_boss_entry_of(who) {
            self.attack_start(who, guid);
        }
        // Base `ScriptedAI::MoveInLineOfSight` proximity pull is drive-owned.
    }

    /// `ScourgeMinion::IsGuardOrBoss` (988-1000) for a known entry.
    fn si_is_guard_or_boss(entry: u32) -> bool {
        matches!(
            entry,
            1428 | 1434
                | 1433
                | 1429
                | 1431
                | 1432
                | 1430
                | 1427
                | 1426
                | 1756
                | 5624
                | 10181
                | 1748
                | 1491
                | 14720
                | 16197
                | 16184
                | 16183
                | 16182
                | 16181
                | 16180
                | 16179
                | 16178
                | 16177
                | 16176
                | 16175
                | 16174
        )
    }

    fn si_is_guard_or_boss_entry_of(&self, who: ObjectGuid) -> bool {
        self.creatures
            .get(&who)
            .is_some_and(|c| Self::si_is_guard_or_boss(c.info.entry))
    }

    /// `ScourgeMinion::UpdateAI` (958-986).
    #[allow(clippy::too_many_lines)]
    pub(super) fn scourge_minion_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // DOOM_START_ATTACK (5000): drop immunity, summoner joins in.
        let start_on = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::ScourgeMinion(s)) if s.start_attack_on)
        });
        if start_on {
            let due = {
                let Some(s) = self.scourge_minion_state_mut(guid) else {
                    return;
                };
                if s.start_attack_timer_ms <= diff_ms {
                    true
                } else {
                    s.start_attack_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // NEEDS-MAP-HELPER: fork clears `IMMUNE_TO_PLAYER` + the summoner
                // `SetInCombatWithZone()`; no unit-flag helper found.
                self.set_in_combat_with_zone(guid);
                if let Some(s) = self.scourge_minion_state_mut(guid) {
                    s.start_attack_on = false;
                }
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Scourge strike: charmer/owner-player (or player) victims die outright.
        // NEEDS-MAP-HELPER: fork `IsCharmerOrOwnerPlayerOrPlayerItself` +
        // `IsValidAttackTarget`; none found, cast kept on the victim.
        let _ = self.do_cast_spell_if_can(guid, SI_SPELL_SCOURGE_STRIKE, CastTarget::Unit(victim));
        // Mindflay / fear rot (<=).
        let mind_on = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::ScourgeMinion(s)) if s.mindflay_on),
        );
        if mind_on {
            let due = {
                let Some(s) = self.scourge_minion_state_mut(guid) else {
                    return;
                };
                if s.mindflay_timer_ms <= diff_ms {
                    true
                } else {
                    s.mindflay_timer_ms -= diff_ms;
                    false
                }
            };
            if due && self.do_cast_spell_if_can(guid, SI_SPELL_MINDFLAY, CastTarget::Unit(victim)) {
                if let Some(s) = self.scourge_minion_state_mut(guid) {
                    s.mindflay_timer_ms = 10_000;
                }
            }
        }
        let fear_on = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::ScourgeMinion(s)) if s.fear_on),
        );
        if fear_on {
            let due = {
                let Some(s) = self.scourge_minion_state_mut(guid) else {
                    return;
                };
                if s.fear_timer_ms <= diff_ms {
                    true
                } else {
                    s.fear_timer_ms -= diff_ms;
                    false
                }
            };
            if due && self.do_cast_spell_if_can(guid, SI_SPELL_FEAR, CastTarget::Unit(victim)) {
                if let Some(s) = self.scourge_minion_state_mut(guid) {
                    s.fear_timer_ms = 15_000;
                }
            }
        }
        // Flameshocker touch + idle despawn (<=).
        let touch_on = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::ScourgeMinion(s)) if s.touch_on),
        );
        if touch_on {
            let due = {
                let Some(s) = self.scourge_minion_state_mut(guid) else {
                    return;
                };
                if s.touch_timer_ms <= diff_ms {
                    true
                } else {
                    s.touch_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x200) {
                    // Fork is triggered + `PickRandomValue(TOUCH, TOUCH2)` (NOTE-8).
                    let touch = if self.rng.urand(0, 1) == 0 {
                        SI_SPELL_FLAMESHOCKERS_TOUCH
                    } else {
                        SI_SPELL_FLAMESHOCKERS_TOUCH2
                    };
                    self.do_cast_spell_if_can(guid, touch, CastTarget::Unit(target));
                }
                if let Some(s) = self.scourge_minion_state_mut(guid) {
                    s.touch_timer_ms = 1000;
                }
            }
            let despawn_on = self.ai.get(&guid).is_some_and(|ai| {
                matches!(&ai.script, Some(CreatureScriptAi::ScourgeMinion(s)) if s.flameshocker_despawn_on)
            });
            if despawn_on {
                let due = {
                    let Some(s) = self.scourge_minion_state_mut(guid) else {
                        return;
                    };
                    if s.flameshocker_despawn_timer_ms <= diff_ms {
                        true
                    } else {
                        s.flameshocker_despawn_timer_ms -= diff_ms;
                        false
                    }
                };
                if due && !self.ai_in_combat(guid) {
                    self.do_cast_spell_if_can(guid, SI_SPELL_DESPAWNER_SELF, CastTarget::SelfCast);
                    if let Some(s) = self.scourge_minion_state_mut(guid) {
                        s.flameshocker_despawn_on = false;
                    }
                }
            }
        }
    }

    /// Pallid-horror random yell picker (`PickRandomValue` of 8).
    fn pallid_random_yell(&mut self) -> i32 {
        match self.rng.urand(0, 7) {
            0 => SI_BCT_PALLID_YELL1,
            1 => SI_BCT_PALLID_YELL2,
            2 => SI_BCT_PALLID_YELL3,
            3 => SI_BCT_PALLID_YELL4,
            4 => SI_BCT_PALLID_YELL5,
            5 => SI_BCT_PALLID_YELL6,
            6 => SI_BCT_PALLID_YELL7,
            _ => SI_BCT_PALLID_YELL8,
        }
    }

    /// `PallidHorrorAI::Reset` (1182-1188; fear aura + event schedule).
    pub(super) fn pallid_horror_reset(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, SI_SPELL_AURA_OF_FEAR, CastTarget::SelfCast);
        if let Some(s) = self.pallid_horror_state_mut(guid) {
            s.yell_timer_ms = 5000;
            s.damage_timer_ms = 5000;
            s.summon_timer_ms = 5000;
        }
    }

    /// `PallidHorrorAI::MoveInLineOfSight` (1190-1206): guard bait + base.
    pub(super) fn pallid_horror_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        if self.si_is_guard_or_boss_entry_of(who) {
            self.attack_start(who, guid);
        }
    }

    /// `PallidHorrorAI::JustDied` (1208-1251).
    pub(super) fn pallid_horror_just_died(&mut self, guid: ObjectGuid) {
        // Zone warlord answers the death (nearest of Bolvar/Sylvanas, no range cap).
        let me = self.unit_position(guid).unwrap_or_default();
        let warlord = self
            .creatures
            .values()
            .filter(|c| {
                (c.info.entry == SI_NPC_BOLVAR || c.info.entry == SI_NPC_SYLVANAS)
                    && c.unit.is_alive()
            })
            .map(|c| {
                let p = c.unit.world.position();
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                (c.unit.guid(), c.info.entry, dx * dx + dy * dy)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((warlord, entry, _)) = warlord {
            let text = if entry == SI_NPC_BOLVAR {
                SI_BCT_BOLVAR_2
            } else {
                SI_BCT_SYLVANAS_1
            };
            self.do_script_text(text, warlord, None, SI_CHAT_ZONE_YELL);
        }
        // NEEDS-MAP-HELPER: fork `DoKillUnit` on every flameshocker in
        // `m_lFlameshockers`; no damage helper found, despawn approximated.
        let flames = self
            .pallid_horror_state_mut(guid)
            .map(|s| std::mem::take(&mut s.flameshockers))
            .unwrap_or_default();
        for flame in flames {
            self.despawn_creature_now(flame, 0);
        }
        // NEEDS-MAP-HELPER: fork picks the FAINT (28699, Undercity) vs CRACKED
        // summon spell by `GetZoneId() == ZONEID_UNDERCITY` + sets the zone-time
        // saved var; no zone/saved-var helpers found.
        let undercity = false;
        let crystal = if undercity {
            28_699
        } else {
            SI_SPELL_CRACKED_CRYSTAL
        };
        self.do_cast_spell_if_can(guid, crystal, CastTarget::SelfCast);
        self.cancel_aura(guid, SI_SPELL_AURA_OF_FEAR);
    }

    /// `PallidHorrorAI::SummonedCreatureJustDied` (1253-1260).
    pub(super) fn pallid_horror_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        if let Some(s) = self.pallid_horror_state_mut(guid) {
            s.flameshockers.retain(|g| *g != victim);
        }
    }

    /// `PallidHorrorAI::SummonedCreatureDespawn` (1262-1269).
    pub(super) fn pallid_horror_summoned_creature_despawn(
        &mut self,
        guid: ObjectGuid,
        despawned: ObjectGuid,
    ) {
        if let Some(s) = self.pallid_horror_state_mut(guid) {
            s.flameshockers.retain(|g| *g != despawned);
        }
    }

    /// `PallidHorrorAI::OnRemoveFromWorld` (1271-1283).
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the remove path (no dispatcher yet)
    #[allow(clippy::unused_self)]
    fn pallid_horror_on_remove_from_world(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork `DoKillUnit` on live flameshockers outside combat;
        // no damage helper found, despawn approximated in `just_died`.
        let _ = guid;
    }

    /// `PallidHorrorAI::UpdateAI` (1285-1288 + events 1291-1357).
    pub(super) fn pallid_horror_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let yell_due = {
            let Some(s) = self.pallid_horror_state_mut(guid) else {
                return;
            };
            if s.yell_timer_ms <= diff_ms {
                true
            } else {
                s.yell_timer_ms -= diff_ms;
                false
            }
        };
        if yell_due {
            let text = self.pallid_random_yell();
            self.do_script_text(text, guid, None, SI_CHAT_ZONE_YELL);
            if let Some(s) = self.pallid_horror_state_mut(guid) {
                s.yell_timer_ms = 30_000;
            }
        }
        let damage_due = {
            let Some(s) = self.pallid_horror_state_mut(guid) else {
                return;
            };
            if s.damage_timer_ms <= diff_ms {
                true
            } else {
                s.damage_timer_ms -= diff_ms;
                false
            }
        };
        if damage_due {
            if let Some(victim) = self.unit_victim(guid) {
                // Fork is triggered vs guards; not modeled (NOTE-8).
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_DAMAGE_VS_GUARDS,
                    CastTarget::Unit(victim),
                );
            }
            if let Some(s) = self.pallid_horror_state_mut(guid) {
                s.damage_timer_ms = 1000;
            }
        }
        let summon_due = {
            let Some(s) = self.pallid_horror_state_mut(guid) else {
                return;
            };
            if s.summon_timer_ms <= diff_ms {
                true
            } else {
                s.summon_timer_ms -= diff_ms;
                false
            }
        };
        if summon_due {
            // NEEDS-MAP-HELPER: fork `SelectRandomFlameshockerSpawnTarget`
            // (guard/boss or victim position) + `GetNearPoint` + summon +
            // `OnScriptEventHappened(40)` on the spawn; none found. Records the
            // re-arm only.
            if let Some(s) = self.pallid_horror_state_mut(guid) {
                s.summon_timer_ms = 30_000;
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    // ---- war effort ----

    fn aq_collector_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AqCollectorAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::AqCollector(s)) => Some(s),
            _ => None,
        })
    }

    fn resonating_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ResonatingCrystalAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ResonatingCrystal(s)) => Some(s),
            _ => None,
        })
    }

    fn infantryman_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut InfantrymanAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(
                CreatureScriptAi::IronforgeInfantry(s)
                | CreatureScriptAi::OrgrimmarInfantry(s)
                | CreatureScriptAi::OrgrimmarRifleman(s)
                | CreatureScriptAi::Priestess(s),
            ) => Some(s),
            _ => None,
        })
    }

    fn saurfang_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SaurfangAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Saurfang(s)) => Some(s),
            _ => None,
        })
    }

    fn cenarion_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CenarionAttackAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::CenarionAttack(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_AQwar_collectorAI::ObjectiveReached(pQuest)` (311-316).
    /// NEEDS-MAP-HELPER: fork quest-objective read; none found.
    #[allow(dead_code)] // wired by the quest-objective path (no helper yet)
    #[allow(clippy::unused_self)]
    fn aq_collector_objective_quest_done(&mut self, guid: ObjectGuid, quest_id: u32) -> bool {
        let _ = (guid, quest_id);
        false
    }

    /// `npc_AQwar_collectorAI::ObjectiveReached()` (318-344).
    fn aq_collector_objective_done(&mut self, guid: ObjectGuid) -> bool {
        // NEEDS-MAP-HELPER: fork reads the per-item/per-team quest relations
        // (`WarEffortQuest`-objective table) + `ObjectiveReached(pQuest)`; none
        // found. Fields read so the wiring stays live.
        let (_item, _rtype, _team) = self
            .aq_collector_state_mut(guid)
            .map_or((0, 0, 0), |s| (s.resource_item, s.resource_type, s.team));
        false
    }

    /// `npc_AQwar_collectorAI::RemoveQuestGiverFlag` (346-353).
    #[allow(clippy::unused_self)]
    fn aq_collector_remove_questgiver(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork clears `UNIT_NPC_FLAG_QUESTGIVER`; none found.
        let _ = guid;
    }

    /// `npc_AQwar_collectorAI::SendWorldStateUpdate` (355-429) + `StoreData`
    /// (431-488) + `HandleWarEffortGameObject` (518-547).
    fn aq_collector_send_world_state(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork world-state pushes + saved-var stores +
        // `HandleWarEffortGameObject` (GO spawn/despawn by progress); none found.
        // Fields read so the wiring stays live.
        let (_item, _rtype, _team) = self
            .aq_collector_state_mut(guid)
            .map_or((0, 0, 0), |s| (s.resource_item, s.resource_type, s.team));
    }

    /// `npc_AQwar_collectorAI::GatheringSupplies` (490-516).
    fn aq_collector_gathering(&mut self, guid: ObjectGuid) {
        self.aq_collector_send_world_state(guid);
    }

    /// `npc_AQwar_collectorAI::UpdateAI` (549-556): 60s progress tick.
    pub(super) fn aq_collector_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.aq_collector_state_mut(guid) else {
                return;
            };
            if s.update_timer_ms < diff_ms {
                true
            } else {
                s.update_timer_ms -= diff_ms;
                false
            }
        };
        if !due {
            return;
        }
        self.aq_collector_gathering(guid);
        if self.aq_collector_objective_done(guid) {
            self.aq_collector_remove_questgiver(guid);
        }
        if let Some(s) = self.aq_collector_state_mut(guid) {
            s.update_timer_ms = 60_000;
        }
    }

    /// Zone-gated whisper strength (`world_event_wareffort.cpp` 684-697).
    #[allow(dead_code)] // wired by the bind step once the zone is known (NOTE-4)
    #[allow(clippy::match_same_arms)]
    fn resonating_whisper_for_zone(zone: u32) -> u32 {
        match zone {
            WE_ZONE_BARRENS => RESON_SPELL_WHISPER_0,
            WE_ZONE_THOUSAND_NEEDLES => RESON_SPELL_WHISPER_1,
            WE_ZONE_DESOLACE => RESON_SPELL_WHISPER_2,
            WE_ZONE_FERALAS | WE_ZONE_TANARIS | WE_ZONE_UN_GORO => RESON_SPELL_WHISPER_3,
            WE_ZONE_SILITHUS => RESON_SPELL_WHISPER_4,
            _ => RESON_SPELL_WHISPER_4,
        }
    }

    /// `npc_resonating_CrystalAI::Reset` (713-720; combat-movement flag).
    pub(super) fn resonating_reset(&mut self, guid: ObjectGuid) {
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
        if let Some(s) = self.resonating_state_mut(guid) {
            s.player_detected = false;
            s.check_timer_ms = 2000;
            s.whisperings_timer_ms = 1000;
        }
    }

    /// `npc_resonating_CrystalAI::MoveInLineOfSight` (722-733): 55.0 tripwire.
    pub(super) fn resonating_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // fork: tripwire is players-only, game masters excluded.
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 55.0 * 55.0
            }
            _ => false,
        };
        if self.players.contains_key(&who)
            && self.unit_is_alive(who)
            && !self.player_is_game_master(who)
        {
            if let Some(s) = self.resonating_state_mut(guid) {
                s.player_detected = near;
            }
        }
    }

    /// `npc_resonating_CrystalAI::MoreThanOnePlayerNear` (735-751).
    fn resonating_many_players(&mut self, guid: ObjectGuid) -> bool {
        let Some(me) = self.unit_position(guid) else {
            return false;
        };
        // fork: game masters do not count toward the pair.
        let mut count = 0;
        for player in self.players.keys().copied().collect::<Vec<_>>() {
            if !self.unit_is_alive(player) {
                continue;
            }
            if self.player_is_game_master(player) {
                continue;
            }
            if let Some(pp) = self.object_position(player) {
                let dx = pp.x - me.x;
                let dy = pp.y - me.y;
                if dx * dx + dy * dy <= 55.0 * 55.0 {
                    count += 1;
                    if count > 1 {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// `npc_resonating_CrystalAI::AggroAllPlayerNear` (753-767).
    fn resonating_aggro_all_near(&mut self, guid: ObjectGuid) {
        let Some(me) = self.unit_position(guid) else {
            return;
        };
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            if !self.unit_is_alive(player) {
                continue;
            }
            if let Some(pp) = self.object_position(player) {
                let dx = pp.x - me.x;
                let dy = pp.y - me.y;
                if dx * dx + dy * dy <= 55.0 * 55.0 {
                    self.enter_combat(guid, player);
                }
            }
        }
    }

    /// `npc_resonating_CrystalAI::UpdateAI` (769-816).
    pub(super) fn resonating_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let detected = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::ResonatingCrystal(s)) if s.player_detected)
        });
        if detected {
            let due = {
                let Some(s) = self.resonating_state_mut(guid) else {
                    return;
                };
                if s.check_timer_ms < diff_ms {
                    true
                } else {
                    s.check_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if self.resonating_many_players(guid) {
                    self.resonating_aggro_all_near(guid);
                } else {
                    // Fork `EnterEvadeMode()` (already ported; the base
                    // evade resets via the dispatcher).
                    self.enter_evade_mode(guid);
                }
                if let Some(s) = self.resonating_state_mut(guid) {
                    s.check_timer_ms = 2000;
                }
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.resonating_state_mut(guid) else {
                return;
            };
            if s.whisperings_timer_ms < diff_ms {
                true
            } else {
                s.whisperings_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // NEEDS-MAP-HELPER: fork skips targets charmed by the crystal
            // (`GetCharmGuid`) via `SELECT_FLAG_POLYMORPHED`; none found.
            if let Some(target) = self.select_random_hostile(guid) {
                let whisper = self
                    .resonating_state_mut(guid)
                    .map_or(RESON_SPELL_WHISPER_4, |s| s.whisper_spell);
                self.do_cast_spell_if_can(guid, whisper, CastTarget::Unit(target));
            }
            if let Some(s) = self.resonating_state_mut(guid) {
                s.whisperings_timer_ms = 20_000;
            }
        }
    }

    /// `npc_infantrymanAI::Reset` (empty) + `npc_priestessAI::Reset` (1123-1134).
    pub(super) fn infantryman_reset(&mut self, guid: ObjectGuid) {
        let kind = self.infantryman_state_mut(guid).map_or(0, |s| s.kind);
        if kind == 3 {
            let following = self.ai.get(&guid).is_some_and(|ai| {
                matches!(&ai.script, Some(CreatureScriptAi::Priestess(s)) if s.following_saurfang)
            });
            if following {
                // Fork follower mount (world_event_wareffort.cpp:1126).
                self.unit_mount(guid, 9695);
            }
        }
    }

    /// `npc_priestessAI::Aggro` (1136-1140): dismount.
    pub(super) fn priestess_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Fork `Unmount()` (world_event_wareffort.cpp:1119).
        self.unit_unmount(guid);
    }

    /// `npc_infantrymanAI::MoveInLineOfSight` (899-916): hostile-pull radius.
    pub(super) fn infantryman_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // NEEDS-MAP-HELPER: fork `CanInitiateAttack` (hostile + targetable +
        // LOS); no faction/LOS helpers found, victim-absence only.
        let _ = who;
        // Proximity pull is drive-owned; no explicit `AttackStart` in the fork.
    }

    /// `npc_infantrymanAI::JustDied` (874-893): respawn seat (followers) +
    /// unconditional Saurfang vengeance.
    pub(super) fn infantryman_just_died(&mut self, guid: ObjectGuid) {
        let following = self.ai.get(&guid).is_some_and(|ai| {
            matches!(
                &ai.script,
                Some(
                    CreatureScriptAi::IronforgeInfantry(s)
                    | CreatureScriptAi::OrgrimmarInfantry(s)
                    | CreatureScriptAi::OrgrimmarRifleman(s)
                    | CreatureScriptAi::Priestess(s),
                ) if s.following_saurfang
            )
        });
        if following {
            // Fork `SetRespawnNearSaurfang()`
            // (`world_event_wareffort.cpp:1012-1051`): re-seat home near
            // Saurfang from the follow dist/angle (or a random near
            // point when unset).
            self.infantryman_set_respawn_near_saurfang(guid);
        }
        // Vengeance: nearest SAURFANG (14720) within 30, in combat, without the
        // spell takes emote + one random say + the buff (texts target the dead).
        let me = self.unit_position(guid).unwrap_or_default();
        let saurfang = self
            .creatures
            .values()
            .filter(|c| c.info.entry == WE_NPC_SAURFANG && c.unit.is_alive())
            .map(|c| {
                let p = c.unit.world.position();
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                (c.unit.guid(), dx * dx + dy * dy)
            })
            .filter(|(_, d)| *d <= 30.0 * 30.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, _)| g);
        if let Some(saurfang) = saurfang {
            if self.unit_victim(saurfang).is_some()
                && !self.bot_has_aura(saurfang, WE_SPELL_SF_VENGEANCE)
            {
                self.do_script_text(
                    WE_BCT_SAURFANG_FRIENDLY_DIED_EMOTE,
                    saurfang,
                    Some(guid),
                    -1,
                );
                let say = if self.rng.urand(0, 1) == 0 {
                    WE_BCT_SAURFANG_FRIENDLY_DIED_SAY1
                } else {
                    WE_BCT_SAURFANG_FRIENDLY_DIED_SAY2
                };
                self.do_script_text(say, saurfang, Some(guid), -1);
                self.do_cast_spell_if_can(saurfang, WE_SPELL_SF_VENGEANCE, CastTarget::SelfCast);
            }
        }
    }

    /// `npc_infantrymanAI::EnterEvadeMode` (871-897): custom, NOT base (skips
    /// `MoveTargetedHome`), then `Reset`.
    pub(super) fn infantryman_enter_evade(&mut self, guid: ObjectGuid) {
        // Custom evade, NOT base (cpp 871-897): reset chain without
        // `MoveTargetedHome` (`RemoveAurasAtReset` /
        // `DeleteThreatList` / `CombatStop(true)`; `LoadAddon` re-seat
        // unmodeled — named remainder; `SetLootRecipient` runs in the
        // dispatcher base evade after this pre-base hook).
        self.remove_all_auras(guid);
        self.delete_threat_list(guid);
        self.combat_stop(guid, true);
        let following = self.ai.get(&guid).is_some_and(|ai| {
            matches!(
                &ai.script,
                Some(
                    CreatureScriptAi::IronforgeInfantry(s)
                    | CreatureScriptAi::OrgrimmarInfantry(s)
                    | CreatureScriptAi::OrgrimmarRifleman(s)
                    | CreatureScriptAi::Priestess(s),
                ) if s.following_saurfang
            )
        });
        if following {
            // Follower re-seat (cpp 884-886).
            self.infantryman_follow_saurfang(guid);
        } else {
            // Wave-position re-seat (cpp 888-890).
            self.infantryman_move_to_wave(guid);
        }
        self.infantryman_reset(guid);
    }

    /// `npc_infantrymanAI::JustReachedHome` (1053-1059): emote stance.
    /// `just_reached_home` HAS a live dispatcher.
    pub(super) fn infantryman_just_reached_home(&mut self, guid: ObjectGuid) {
        // Fork ready stance (world_event_wareffort.cpp:1053-1059;
        // per-kind emote bound in `with_kind`).
        let emote = self
            .infantryman_state_mut(guid)
            .map_or(0, |s| s.ready_emote);
        let _ = self.unit_set_emote_state(guid, emote);
    }

    /// `npc_infantrymanAI::JustRespawned` (1060).
    pub(super) fn infantryman_just_respawned(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.infantryman_state_mut(guid) {
            s.following_saurfang = false;
        }
    }

    /// Resolve the followed Saurfang: stored guid first, else the
    /// closest live 14720 within 400 yd (fork `FollowSaurfang` /
    /// `SetRespawnNearSaurfang` head, `world_event_wareffort.cpp`).
    fn infantryman_resolve_saurfang(&mut self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let stored = self
            .infantryman_state_mut(guid)
            .and_then(|s| s.saurfang_guid)
            .filter(|g| self.creatures.contains_key(g));
        if stored.is_some() {
            return stored;
        }
        let me = self.unit_position(guid).unwrap_or_default();
        let found = self
            .creatures
            .values()
            .filter(|c| c.info.entry == WE_NPC_SAURFANG && c.unit.is_alive())
            .map(|c| {
                let p = c.unit.world.position();
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                (c.unit.guid(), dx * dx + dy * dy)
            })
            .filter(|(_, d)| *d <= 400.0 * 400.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, _)| g);
        if let Some(saurfang) = found
            && let Some(s) = self.infantryman_state_mut(guid)
        {
            s.saurfang_guid = Some(saurfang);
        }
        found
    }

    /// `npc_infantrymanAI::MoveToWaveBattlePosition` (960-1010) +
    /// `npc_priestessAI` override (1131-1144): rotation-march home
    /// math + `SetHomePosition` + `MoveTargetedHome` when alive.
    fn infantryman_move_to_wave(&mut self, guid: ObjectGuid) {
        let kind = self.infantryman_state_mut(guid).map_or(0, |s| s.kind);
        if kind == 3 {
            // Priestess line-up: origin + align/10 * index (1136-1143).
            let index = self
                .infantryman_state_mut(guid)
                .map_or(0, |s| s.priest_index);
            let px =
                WE_PRIESTESS_OX + (WE_PRIESTESS_EX - WE_PRIESTESS_OX) / 10.0 * f32::from(index);
            let py =
                WE_PRIESTESS_OY + (WE_PRIESTESS_EY - WE_PRIESTESS_OY) / 10.0 * f32::from(index);
            let pz0 =
                WE_PRIESTESS_OZ + (WE_PRIESTESS_EZ - WE_PRIESTESS_OZ) / 10.0 * f32::from(index);
            let pz = self.ground_z(px, py, pz0);
            self.creature_set_home_position(guid, Position::new(px, py, pz, 2.62));
            if self.unit_is_alive(guid) {
                self.creature_move_home(guid);
            }
        } else {
            // Rotation about the wave origin, then ground height,
            // then home with the -90 deg orientation step.
            let (home, clockwise) = match self.creatures.get(&guid) {
                Some(c) => (
                    c.home_position,
                    self.infantryman_state_mut(guid)
                        .is_some_and(|s| s.clockwise),
                ),
                None => return,
            };
            let origin = InfantrymanAi::origin(kind);
            let rx = home.x - origin.0;
            let ry = home.y - origin.1;
            let (rot_x, rot_y) = if clockwise { (ry, -rx) } else { (-ry, rx) };
            let nx = origin.0 + rot_x;
            let ny = origin.1 + rot_y;
            let nz = self.ground_z(nx, ny, home.z);
            let orientation = home.o
                + if clockwise {
                    -std::f32::consts::FRAC_PI_2
                } else {
                    std::f32::consts::FRAC_PI_2
                };
            self.creature_set_home_position(guid, Position::new(nx, ny, nz, orientation));
            if self.unit_is_alive(guid) {
                self.creature_move_home(guid);
            }
        }
        if let Some(s) = self.infantryman_state_mut(guid) {
            s.moved_into_position = true;
        }
    }

    /// `npc_infantrymanAI::SetRespawnNearSaurfang`
    /// (`world_event_wareffort.cpp:1012-1039`): re-seat home from the
    /// follow dist/angle, or a near point when unset. Transcribed
    /// exactly as written — including the fork's missing
    /// saurfang-home offset in the dist/angle arm (absolute
    /// `dist*sin/dist*cos`, fork quirk preserved).
    fn infantryman_set_respawn_near_saurfang(&mut self, guid: ObjectGuid) {
        let Some(saurfang) = self.infantryman_resolve_saurfang(guid) else {
            return;
        };
        let (dist, angle) = self
            .infantryman_state_mut(guid)
            .map_or((0.0, 0.0), |s| (s.saurfang_dist, s.saurfang_angle));
        let (shome, sorient) = match self.creatures.get(&saurfang) {
            Some(c) => (c.home_position, c.home_position.o),
            None => return,
        };
        let (hx, hy) = if angle != 0.0 && dist != 0.0 {
            (dist * angle.sin(), dist * angle.cos())
        } else {
            // `saurfang->GetNearPoint2D(x, y, 30, 2pi)`: deterministic
            // point at bounding + 30 along angle 0.
            let reach = self.bounding_radius_of(saurfang) + 30.0;
            (
                shome.x + reach * (2.0 * std::f32::consts::PI).cos(),
                shome.y + reach * (2.0 * std::f32::consts::PI).sin(),
            )
        };
        let hz = self.ground_z(hx, hy, shome.z);
        self.creature_set_home_position(guid, Position::new(hx, hy, hz, sorient));
    }

    /// `npc_infantrymanAI::FollowSaurfang`
    /// (`world_event_wareffort.cpp:979-1010`).
    fn infantryman_follow_saurfang(&mut self, guid: ObjectGuid) {
        let Some(saurfang) = self.infantryman_resolve_saurfang(guid) else {
            return;
        };
        // Follow dist/angle derive from the home positions on first
        // follow: offset from the wave-incoming const
        // (`asin(dx/dist) + pi`: behind Saurfang).
        let (dist, angle) = match self.infantryman_state_mut(guid) {
            Some(s) if s.saurfang_dist != 0.0 && s.saurfang_angle != 0.0 => {
                (s.saurfang_dist, s.saurfang_angle)
            }
            _ => {
                let home = match self.creatures.get(&guid) {
                    Some(c) => c.home_position,
                    None => return,
                };
                let dx = home.x - WE_SAURFANG_WAVE_HOME.0;
                let dy = home.y - WE_SAURFANG_WAVE_HOME.1;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist == 0.0 {
                    return;
                }
                let angle = (dx / dist).asin() + std::f32::consts::PI;
                if let Some(s) = self.infantryman_state_mut(guid) {
                    s.saurfang_dist = dist;
                    s.saurfang_angle = angle;
                }
                (dist, angle)
            }
        };
        self.creature_move_follow(guid, saurfang, dist, angle);
    }

    /// `npc_infantrymanAI::UpdateAI` (905-940): event-gated march + base combat.
    pub(super) fn infantryman_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        // NEEDS-MAP-HELPER: fork gates on `EVENT_WAR_EFFORT_CH_ATTACK` (59) /
        // `FINALBATTLE` (61); no game-event helper found, arms run unconditionally.
        let _ = (WE_EVENT_CH_ATTACK, WE_EVENT_FINALBATTLE);
        let moved = self.ai.get(&guid).is_some_and(|ai| {
            matches!(
                &ai.script,
                Some(
                    CreatureScriptAi::IronforgeInfantry(s)
                    | CreatureScriptAi::OrgrimmarInfantry(s)
                    | CreatureScriptAi::OrgrimmarRifleman(s)
                    | CreatureScriptAi::Priestess(s),
                ) if s.moved_into_position
            )
        });
        if !moved {
            self.infantryman_move_to_wave(guid);
        }
        // Final-battle arm latches `following` then follows every tick.
        if let Some(s) = self.infantryman_state_mut(guid) {
            s.following_saurfang = true;
        }
        self.infantryman_follow_saurfang(guid);
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    /// Saurfang gate waypoints 0..11 (`world_event_wareffort.cpp` 1241-1254).
    /// Fork `ASSERT`s the index; `None` guards it here.
    fn saurfang_gate_point(point: u32) -> Option<(f32, f32, f32)> {
        match point {
            0 => Some((-6_968.83, 952.28, 13.99)),
            1 => Some((-6_921.29, 969.55, 12.38)),
            2 => Some((-6_854.53, 1_002.42, 11.95)),
            3 => Some((-6_787.90, 1_028.61, 12.15)),
            4 => Some((-6_700.39, 1_059.62, 12.07)),
            5 => Some((-6_586.46, 1_105.02, 11.70)),
            6 => Some((-6_477.95, 1_151.01, 8.36)),
            7 => Some((-6_377.99, 1_184.10, 7.14)),
            8 => Some((-6_283.41, 1_205.39, 6.36)),
            9 => Some((-6_208.63, 1_219.35, 5.48)),
            10 => Some((-6_176.57, 1_229.20, 5.46)),
            11 => Some((-6_169.47, 1_236.62, 5.67)),
            _ => None,
        }
    }

    /// Saurfang aggro text (`urand(0, 8)` over 9 texts, 1340-1373).
    fn saurfang_aggro_text(&mut self) -> i32 {
        match self.rng.urand(0, 8) {
            0 => WE_BCT_SAURFANG_AGGRO1,
            1 => WE_BCT_SAURFANG_AGGRO2,
            2 => WE_BCT_SAURFANG_AGGRO3,
            3 => WE_BCT_SAURFANG_AGGRO4,
            4 => WE_BCT_SAURFANG_AGGRO5,
            5 => WE_BCT_SAURFANG_AGGRO6,
            6 => WE_BCT_SAURFANG_AGGRO7,
            7 => WE_BCT_SAURFANG_AGGRO8,
            _ => WE_BCT_SAURFANG_AGGRO9,
        }
    }

    /// Saurfang speech text by step (1303-1337).
    fn saurfang_speech_text(step: u32) -> i32 {
        match step {
            0 => WE_BCT_SAURFANG_SPEECH1,
            1 => WE_BCT_SAURFANG_SPEECH2,
            2 => WE_BCT_SAURFANG_SPEECH3,
            3 => WE_BCT_SAURFANG_SPEECH4,
            4 => WE_BCT_SAURFANG_SPEECH5,
            5 => WE_BCT_SAURFANG_SPEECH6,
            6 => WE_BCT_SAURFANG_SPEECH7,
            7 => WE_BCT_SAURFANG_SPEECH8,
            8 => WE_BCT_SAURFANG_SPEECH9,
            9 => WE_BCT_SAURFANG_SPEECH10,
            10 => WE_BCT_SAURFANG_SPEECH11,
            11 => WE_BCT_SAURFANG_SPEECH12,
            12 => WE_BCT_SAURFANG_SPEECH13,
            _ => WE_BCT_SAURFANG_SPEECH14,
        }
    }

    /// `npc_aqwar_saurfangAI::Reset` (1235-1240; combat rolls in reset).
    ///
    /// NOTE (S-41F): the reset marker cited display 10719; the fork
    /// in-tree mounts 10278 here (`world_event_wareffort.cpp:1238`),
    /// so the fork value is used.
    pub(super) fn saurfang_reset(&mut self, guid: ObjectGuid) {
        let roar = self.rng.urand(1000, 15_000);
        let charge = self.rng.urand(1000, 4000);
        let strike = self.rng.urand(1000, 3000);
        let cleave = self.rng.urand(1000, 3000);
        if let Some(s) = self.saurfang_state_mut(guid) {
            s.mortal_strike_timer_ms = strike;
            s.roar_timer_ms = roar;
            s.charge_timer_ms = charge;
            s.cleave_timer_ms = cleave;
        }
        // Fork gate mount (world_event_wareffort.cpp:1237-1238; see
        // the id note on this fn): 10278 while moving to the gate.
        if self
            .saurfang_state_mut(guid)
            .is_some_and(|s| s.moving_to_gate)
        {
            self.unit_mount(guid, 10278);
        }
    }

    /// `npc_aqwar_saurfangAI::EnterCombat` (1256-1276) mapped onto the `aggro`
    /// dispatcher (NOTE-14: the fork overrides `EnterCombat`, not `Aggro`).
    pub(super) fn saurfang_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Fork `Unmount()` (world_event_wareffort.cpp:1248).
        self.unit_unmount(guid);
        let text = self.saurfang_aggro_text();
        self.do_script_text(text, guid, None, -1);
        self.do_cast_spell_if_can(guid, WE_SPELL_SF_RAGE, CastTarget::SelfCast);
        self.do_script_text(WE_BCT_SAURFANG_RAGE, guid, None, -1);
    }

    /// `npc_aqwar_saurfangAI::KilledUnit` (1278-1286): 10% taunt.
    pub(super) fn saurfang_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        if self.rng.urand(0, 99) < 10 {
            self.do_script_text(WE_BCT_SAURFANG_KILLED_UNIT, guid, None, -1);
        }
    }

    /// `npc_aqwar_saurfangAI::EnterEvadeMode` pre-base (1288-1297).
    pub(super) fn saurfang_enter_evade(&mut self, guid: ObjectGuid) {
        let last_wave = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Saurfang(s)) if s.last_wave),
        );
        if last_wave {
            self.do_script_text(WE_BCT_SAURFANG_BATTLE_WON, guid, None, -1);
            // Fork stance clear (`EMOTE_STATE_NONE` = 30).
            let _ = self.unit_set_emote_state(guid, 30);
        }
    }

    /// `npc_aqwar_saurfangAI::MoveInLineOfSight` (1299-1301).
    /// NEEDS-MAP-HELPER: fork bypasses `AttackStart` into `EnterCombatWithTarget`;
    /// approximated with the drive path.
    pub(super) fn saurfang_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_none() {
            self.attack_start(guid, who);
        }
    }

    /// `npc_aqwar_saurfangAI::MovementInform` (1352-1388): gate-path advance.
    pub(super) fn saurfang_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork `SetFacingTo(4.101)`.
        self.set_orientation(guid, 4.101);
        let _ = point_id;
        if let Some(s) = self.saurfang_state_mut(guid) {
            s.move_point_reached = true;
        }
    }

    /// `npc_aqwar_saurfangAI::JustReachedHome` (1390).
    /// `just_reached_home` HAS a live dispatcher.
    pub(super) fn saurfang_just_reached_home(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.saurfang_state_mut(guid) {
            s.movement_paused = false;
        }
    }

    /// `npc_aqwar_saurfangAI::JustRespawned` (1392-1397): gate state reset.
    pub(super) fn saurfang_just_respawned(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.saurfang_state_mut(guid) {
            s.moving_to_gate = false;
            s.move_point = 0;
            s.move_point_reached = true;
            s.movement_paused = false;
        }
    }

    /// `npc_aqwar_saurfangAI::UpdateAI` (1303-1337 speech/event machine,
    /// 1339-1417 movement + combat).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn saurfang_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Speech machine (1303-1337).
        let in_speech = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Saurfang(s)) if s.in_speech),
        );
        if in_speech {
            let due = {
                let Some(s) = self.saurfang_state_mut(guid) else {
                    return;
                };
                if s.speech_delay_ms < diff_ms {
                    true
                } else {
                    s.speech_delay_ms -= diff_ms;
                    false
                }
            };
            if due {
                let step = self.saurfang_state_mut(guid).map_or(99, |s| s.speech_step);
                // NEEDS-MAP-HELPER: fork `BroadcastTextToZone`; kept as
                // `do_script_text` zone yell (reviewer to confirm routing).
                self.do_script_text(
                    Self::saurfang_speech_text(step),
                    guid,
                    None,
                    SI_CHAT_ZONE_YELL,
                );
                let done = step >= 13;
                if let Some(s) = self.saurfang_state_mut(guid) {
                    s.speech_step += 1;
                    s.speech_delay_ms = 8000;
                    if done {
                        s.in_speech = false;
                    }
                }
            }
        }
        // NEEDS-MAP-HELPER: fork `EVENT_GATES` / final-battle / cenarion-warn
        // game-event gates (`DoScriptText(FINAL_BATTLE)`, `SetImmuneToPlayer`,
        // `MoveToWaveBattlePosition`); none found. Fields read to stay live.
        let (_warn, _final) = self
            .saurfang_state_mut(guid)
            .map_or((false, false), |s| (s.cenarion_warn, s.final_battle));
        // Gate march (1235-1254 region): chain `MovePoint`s while unpaused.
        let marching = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Saurfang(s)) if s.moving_to_gate && s.move_point_reached && !s.movement_paused)
        });
        if marching {
            let point = self.saurfang_state_mut(guid).map_or(99, |s| s.move_point);
            if let Some((x, y, z)) = Self::saurfang_gate_point(point) {
                // Fork gate march (walk on; the arrival home/write
                // below stays a motion-seam remainder).
                self.set_walk(guid, true);
                self.creature_move_point(guid, point, Position::new(x, y, z, 0.0), 0, 0.0, 0.0);
                let arrived = self.saurfang_state_mut(guid).is_some_and(|s| {
                    s.move_point_reached = false;
                    if point < 11 {
                        s.move_point = point + 1;
                        false
                    } else {
                        // Fork gate arrival: walk off (home re-seat +
                        // targeted-home move stay: no home-query /
                        // targeted-home helpers on `Map`).
                        s.moving_to_gate = false;
                        true
                    }
                });
                if arrived {
                    self.set_walk(guid, false);
                }
            }
        }
        // Combat rot (1339+; drive + melee; fork `ScriptedAI::UpdateAI` tail).
        let last_wave = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Saurfang(s)) if s.last_wave),
        );
        if !last_wave {
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let strike_due = {
            let Some(s) = self.saurfang_state_mut(guid) else {
                return;
            };
            if s.mortal_strike_timer_ms < diff_ms {
                true
            } else {
                s.mortal_strike_timer_ms -= diff_ms;
                false
            }
        };
        if strike_due
            && self.do_cast_spell_if_can(guid, WE_SPELL_SF_MORTAL_STRIKE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(2000, 4000);
            if let Some(s) = self.saurfang_state_mut(guid) {
                s.mortal_strike_timer_ms = next;
            }
        }
        let roar_due = {
            let Some(s) = self.saurfang_state_mut(guid) else {
                return;
            };
            if s.roar_timer_ms < diff_ms {
                true
            } else {
                s.roar_timer_ms -= diff_ms;
                false
            }
        };
        if roar_due
            && self.do_cast_spell_if_can(guid, WE_SPELL_SF_TERRIFYING_ROAR, CastTarget::SelfCast)
        {
            let next = self.rng.urand(7000, 16_000);
            if let Some(s) = self.saurfang_state_mut(guid) {
                s.roar_timer_ms = next;
            }
        }
        let charge_due = {
            let Some(s) = self.saurfang_state_mut(guid) else {
                return;
            };
            if s.charge_timer_ms < diff_ms {
                true
            } else {
                s.charge_timer_ms -= diff_ms;
                false
            }
        };
        if charge_due {
            // NEEDS-MAP-HELPER: fork `GetVictimInRange(8, 25)` + `IsValidAttackTarget`;
            // victim used directly.
            if self.do_cast_spell_if_can(guid, WE_SPELL_SF_CHARGE, CastTarget::Unit(victim)) {
                let next = self.rng.urand(6000, 10_000);
                if let Some(s) = self.saurfang_state_mut(guid) {
                    s.charge_timer_ms = next;
                }
            }
        }
        let cleave_due = {
            let Some(s) = self.saurfang_state_mut(guid) else {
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
            && self.do_cast_spell_if_can(guid, WE_SPELL_SF_CLEAVE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(4000, 8000);
            if let Some(s) = self.saurfang_state_mut(guid) {
                s.cleave_timer_ms = next;
            }
        }
    }

    /// `npc_aqwar_cenarionhold_attackAI::Reset` (empty) + `UpdateAI` (1458-1502).
    #[allow(clippy::unused_self)]
    pub(super) fn cenarion_reset(&mut self, _guid: ObjectGuid) {}

    #[allow(clippy::cast_precision_loss)]
    pub(super) fn cenarion_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.cenarion_state_mut(guid) else {
                return;
            };
            if s.time_until_wave_ms < diff_ms {
                true
            } else {
                s.time_until_wave_ms -= diff_ms;
                false
            }
        };
        if !due {
            return;
        }
        let (wave, max) = self
            .cenarion_state_mut(guid)
            .map_or((99, 0), |s| (s.wave_count, s.max_wave_count));
        if wave > max {
            return;
        }
        // NEEDS-MAP-HELPER: fork checks `BATTLE_HAS_BEGUN` + target-zone player
        // presence; none found, waves run unconditionally.
        let Some(me) = self.unit_position(guid) else {
            return;
        };
        for _ in 0..10 {
            // Fork entry: `urand(0, 5) ? ANUBISATH : DESTROYER`.
            let entry = if self.rng.urand(0, 5) != 0 {
                WE_NPC_COLOSSAL_ANUBISATH
            } else {
                WE_NPC_QIRAJI_DESTROYER
            };
            // Jitter via `spell_rng` (kept); summon height + home +
            // `MovePoint(1, targetPos)` (fork 1473-1482).
            let jx = self.spell_rng().irand(-70, 70) as f32 / 10.0;
            let jy = self.spell_rng().irand(-70, 70) as f32 / 10.0;
            let hz = self.ground_z(me.x + jx, me.y + jy, me.z);
            let created = self.summon_creature(
                entry,
                Position::new(me.x + jx, me.y + jy, hz, 0.0),
                guid,
                WE_TEMPSUMMON_CORPSE_TIMED,
                240_000,
            );
            if let Some(summon) = created {
                // Fork wave target
                // (`world_event_wareffort.cpp:1444`).
                self.creature_set_home_position(
                    summon,
                    Position::new(-6959.35, 940.41, 14.55, 3.0),
                );
                self.creature_move_point(
                    summon,
                    1,
                    Position::new(-6959.35, 940.41, 14.55, 0.0),
                    0,
                    0.0,
                    0.0,
                );
            }
        }
        let text = WE_BCT_QIRAJI_SUMMONED[(self.rng.urand(0, 3)) as usize];
        self.do_script_text(text, guid, None, -1);
        if let Some(s) = self.cenarion_state_mut(guid) {
            s.wave_count += 1;
            s.time_until_wave_ms = 60_000;
            if s.wave_count > s.max_wave_count {
                // NEEDS-MAP-HELPER: fork writes `m_lastWave` on the saurfang AI;
                // cross-AI write needs the Saurfang accessor (integrator, NOTE-1).
            }
        }
    }

    // ---- totems ----

    /// `TotemGlebeAI::SpellHit` (totems.cpp 13-20). STATELESS (`TotemAI` base,
    /// NOTE-9): foreign auras are stripped.
    pub(super) fn totem_glebe_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != GLEBE_SPELL_BUFF_PASSIVE && spell_id != GLEBE_SPELL_BUFF {
            self.cancel_aura(guid, spell_id);
            self.cancel_aura(guid, GLEBE_SPELL_BUFF);
        }
    }
}
