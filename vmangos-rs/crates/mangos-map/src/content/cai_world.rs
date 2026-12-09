//! Lane `cai_world`: dragons of nightmare, elemental invaders, Jeevee,
//! `npcs_special` menagerie, scourge invasion, war effort, totem glebe.
//! (Dispatchers + factory arms stay in `content.rs`.)

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_world (consts + state) =====
// cai_world: battleground + world + custom creature AI.
// Integrator: add `CreatureScriptAi` variants + `for_script` arms + `ai.rs`
// accessors + `creature_script_*` dispatcher arms (see unresolved NOTE-1).
//
// Per script {script_name, variant, state struct, hooks}:
// - boss_dragon_of_nightmare -> DragonEmeriss/DragonLethon/DragonTaerar/DragonYsondre, EmerissAi/LethonAi/TaerarAi/YsondreAi, reset/aggro/enter_evade/just_summoned(Y)/spell_hit_target(L)/summoned_movement_inform(L,NODISP)/summoned_creature_just_died(T)/update each.
// - npc_dream_fog -> DreamFog, DreamFogAi, reset/attacked_by(empty)/update-pet.
// - npc_spirit_shade -> SpiritShade, SpiritShadeAi, reset/spell_hit_target/update.
// - npc_shade_of_taerar -> ShadeOfTaerar, ShadeOfTaerarAi, reset/update-pet.
// - npc_demented_druid -> DementedDruid, DementedDruidAi, reset/update.
// - npc_watery_invader -> WateryInvader, InvaderAi(new_water), reset/just_died/update.
// - npc_whirling_invader -> WhirlingInvader, InvaderAi(new_air), reset/just_died/update.
// - npc_blazing_invader -> BlazingInvader, InvaderAi(new_fire), reset/just_died/update.
// - npc_thundering_invader -> ThunderingInvader, InvaderAi(new_earth), reset/just_died/update.
// - npc_j_eevee -> JeeveeDreadsteed/JeeveeScholomance (MAP-gated dispatch; see NOTE-11), JeeveeDreadsteedAi (reset/movement_inform/update + set_player_guid/shout_freedom NODISP), JeeveeScholomanceAi (reset/movement_inform/update).
// - npc_chicken_cluck -> ChickenCluck, ChickenCluckAi, reset/just_respawned/on_combat_stop(NODISP)/receive_emote(NODISP)/update.
// - npc_doctor -> Doctor, DoctorAi, reset/update + begin/end_event/patient_died/saved/spawn_pos helpers.
// - npc_injured_patient -> InjuredPatient, InjuredPatientAi, reset/enter_evade/spell_hit/update.
// - npc_tonk_mine -> TonkMine, TonkMineAi, reset/aggro(empty)/move_in_line_of_sight/update.
// - npc_tonk_mortar -> TonkMortar, TonkMortarAi, reset/update.
// - npc_steam_tonk -> SteamTonk, SteamTonkAi, reset/attack_start(empty)/update (603-626; other empty overrides dropped as no-ops).
// - npc_felhound_minion -> FelhoundMinion, FelhoundMinionAi, reset/update.
// - npc_gnomish_battle_chicken -> BattleChicken, BattleChickenAi, reset/damage_taken/update-pet.
// - npc_arcanite_dragonling -> ArcaniteDragonling, ArcaniteDragonlingAi, reset/update-pet.
// - npc_emerald_dragon_whelp -> EmeraldWhelp, EmeraldWhelpAi, reset/update-pet.
// - npc_cannonball_runner -> CannonballRunner, CannonballRunnerAi, reset/attack_start(empty)/move_in_line_of_sight(empty)/update.
// - npc_the_cleaner -> Cleaner, CleanerAi, reset/aggro/enter_evade/update.
// - npc_pats_firework_guy -> FireworkGuy, FireworkGuyAi, reset(+ResetCreature fold)/update + is_usable helper + FIREWORK_* tables.
// - npc_summon_possessed -> SummonPossessed, STATELESS, reset(empty)/just_died.
// - npc_riggle_bassbait -> RiggleBassbait, RiggleBassbaitAi, reset/update + check_tournament_state helper.
// - npc_target_dummy -> TargetDummy, TargetDummyAi, reset/attack_start(empty)/update + bind helper (1295-1361; other empty overrides dropped as no-ops).
// - npc_shahram -> Shahram, ShahramAi, reset/update (pet + 10s-cap fold) + despawn_shahram helper.
// - npc_goblin_land_mine -> GoblinLandMine, GoblinLandMineAi, reset/move_in_line_of_sight/update.
// - npc_sickly_critter -> SicklyCritter, SicklyCritterAi, reset(+ResetCreature fold)/just_respawned/spell_hit/update.
// - npc_goblin_bomb_dispenser -> BombDispenser, BombDispenserAi, reset(+ResetCreature fold)/just_died/update.
// - npc_explosive_sheep -> ExplosiveSheep, ExplosiveSheepAi, reset(+ResetCreature fold)/just_died/update.
// - npc_kwee_peddlefeet -> KweePeddlefeet, STATELESS, reset/on_remove_from_world(NODISP)/receive_emote(NODISP) + set_variables/reset_variables helpers.
// - npc_oozeling_jubjub -> OozelingJubjub, OozelingJubjubAi, reset/spell_hit/movement_inform/update.
// - scourge_invasion_mouth -> MouthOfKelthuzad, MouthAi, reset/on_script_event(NODISP)/update.
// - scourge_invasion_necropolis -> Necropolis, STATELESS, spell_hit/update(empty, dropped).
// - scourge_invasion_necropolis_health -> NecropolisHealth, NecropolisHealthAi, reset(empty)/spell_hit/just_died/spell_hit_target (365-432; empty UpdateAI dropped).
// - scourge_invasion_necropolis_proxy -> NecropolisProxy, STATELESS, spell_hit/spell_hit_target/update(empty, dropped).
// - scourge_invasion_necropolis_relay -> NecropolisRelay, STATELESS, spell_hit/spell_hit_target/update(empty, dropped).
// - scourge_invasion_necrotic_shard -> NecroticShard, NecroticShardAi, reset(empty)/spell_hit/spell_hit_target/damage_taken/healed_by(NODISP)/just_died/update.
// - scourge_invasion_minion_spawner -> MinionSpawner, MinionSpawnerAi, reset(empty)/update.
// - scourge_invasion_cultist_engineer -> CultistEngineer, CultistEngineerAi, reset(empty)/just_died/on_script_event(NODISP)/update.
// - scourge_invasion_minion -> ScourgeMinion, ScourgeMinionAi, reset/on_script_event(NODISP)/just_died/spell_hit/move_in_line_of_sight/update.
// - npc_pallid_horror -> PallidHorror, PallidHorrorAi, reset/move_in_line_of_sight/just_died/summoned_creature_just_died/summoned_creature_despawn/on_remove_from_world(NODISP)/update.
// - npc_AQwar_collector -> AqCollector, AqCollectorAi, update + objective_reached/remove_questgiver/gathering_supplies helpers.
// - npc_resonating_Crystal -> ResonatingCrystal, ResonatingCrystalAi, reset/move_in_line_of_sight/update + near/aggr helpers.
// - npc_ironforge_infantry -> IronforgeInfantry, InfantrymanAi(new_ironforge), reset/aggro(none)/move_in_line_of_sight/just_died/enter_evade/just_reached_home(NODISP)/just_respawned/update (836-1059 + 1062-1069).
// - npc_orgrimmar_infantry -> OrgrimmarInfantry, InfantrymanAi(new_orgrimmar), same hooks.
// - npc_orgrimmar_rifleman -> OrgrimmarRifleman, InfantrymanAi(new_rifleman), same hooks.
// - npc_priestess -> Priestess, InfantrymanAi(new_priestess), reset/aggro/move_in_line_of_sight/just_died/enter_evade/just_reached_home(NODISP)/just_respawned/update.
// - npc_aqwar_saurfang -> Saurfang, SaurfangAi, reset/aggro(EnterCombat-mapped)/killed_unit/enter_evade/move_in_line_of_sight/movement_inform/just_reached_home(NODISP)/just_respawned/update + saurfang_gate_point helper.
// - npc_aqwar_ch_attack -> CenarionAttack, CenarionAttackAi, reset(empty)/update.
// - TotemGlebe -> TotemGlebe, STATELESS, spell_hit.
//
// Reused from content.rs (NOT redefined): DONE/IN_PROGRESS not needed here;
// TIMMY_SPELL_ENRAGE (8599, = Warmaster `SPELL_ENRAGE_WM`, reused, see NOTE-12).
//
// Dropped (member/macro never read by implemented methods; see unresolved):
// - WarRider m_uiCurrentWaypoint/isAttacking (write-only), Dardosh instance ptr,
//   Jeevee `m_wait` table column carried in WAIT consts, priestess `alignVector`
//   folded into arithmetic, ScourgeMinion/PallidHorror `m_events` object (timer
//   fields used instead), NecropolisAI/MouthAI `m_events` object, AV_NpcEventAI
//   char sMessage[200], collector GOWarEffort tables (NEEDS).

// ---- enum ----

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

// ---- enum ----

const EMERISS_SAY_AGGRO: i32 = 10_885;
const EMERISS_SAY_CORRUPTION: i32 = 10_884;
const EMERISS_SPELL_AURA: u32 = 24_906;
const EMERISS_SPELL_VOLATILE_INFECTION: u32 = 24_928;
const EMERISS_SPELL_CORRUPTION_OF_EARTH: u32 = 24_910;

// ---- enum ----

const LETHON_SAY_AGGRO: i32 = 10_883;
const LETHON_SAY_SUMMON_SHADE: i32 = 10_882;
const LETHON_SPELL_SHADOW_BOLT_WHIRL: u32 = 24_834;
const LETHON_SPELL_DRAW_SPIRIT: u32 = 24_811;
const LETHON_SPELL_DARK_OFFERING: u32 = 24_804;
const LETHON_NPC_SPIRIT_SHADE: u32 = 15_261;

// ---- enum ----

const TAERAR_SAY_AGGRO: i32 = 10_886;
const TAERAR_SAY_SUMMON_SHADE: i32 = 10_887;
const TAERAR_SPELL_ARCANE_BLAST: u32 = 24_857;
const TAERAR_SPELL_BELLOWING_ROAR: u32 = 22_686;
const TAERAR_SPELL_SHADE_LEFT: u32 = 24_841;
const TAERAR_SPELL_SHADE_RIGHT: u32 = 24_842;
const TAERAR_SPELL_SHADE_FRONT: u32 = 24_843;
const TAERAR_SPELL_SELF_STUN: u32 = 24_883;
/// `UNIT_FLAG_NOT_SELECTABLE` for the
/// banish/unbanish flips.
const TAERAR_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const TAERAR_SPELL_ACID_BREATH: u32 = 24_839;
const TAERAR_SPELL_POISON_CLOUD: u32 = 24_840;
/// `NPC_SHADE_OF_TAERAR` (`boss_taerar.cpp:25`): the only summon
/// whose death counts toward the unbanish.
const TAERAR_NPC_SHADE_OF_TAERAR: u32 = 15_302;

// ---- enum ----

const YSONDRE_SAY_AGGRO: i32 = 10_880;
const YSONDRE_SAY_SUMMON_DRUIDS: i32 = 10_881;
const YSONDRE_SPELL_LIGHTNINGWAVE: u32 = 24_819;
const YSONDRE_SPELL_SUMMONDRUIDS: u32 = 24_795;
const YSONDRE_SPELL_CURSE_OF_THORNS: u32 = 16_247;
const YSONDRE_SPELL_MOONFIRE: u32 = 24_957;
const YSONDRE_SPELL_SILENCE: u32 = 6726;
const YSONDRE_NPC_DRUID_SPIRIT: u32 = 15_260;
const YSONDRE_TEMPSUMMON_TIMED_OOC: u32 = 4;

// ---- enums (lines 8-21, 139-156) ----

// Dropped (script-selected, values kept): invader NPCs FIRE 14460, WATER 14458,
// EARTH 14462, AIR 14455.
const INVADER_EVENT_FIRE: u32 = 0;
const INVADER_EVENT_AIR: u32 = 1;
const INVADER_EVENT_EARTH: u32 = 2;
const INVADER_EVENT_WATER: u32 = 3;
/// Game events per element (`elemental_invasions.cpp:33`).
const INVADER_GAME_EVENT_FIRE: u32 = 68;
const INVADER_GAME_EVENT_AIR: u32 = 69;
const INVADER_GAME_EVENT_EARTH: u32 = 70;
const INVADER_GAME_EVENT_WATER: u32 = 71;
/// Kill-counter saved variables per element (`ObjectMgr.h:499-503`).
const INVADER_VAR_KILLS_FIRE: u32 = 30_012;
const INVADER_VAR_KILLS_WATER: u32 = 30_013;
const INVADER_VAR_KILLS_EARTH: u32 = 30_014;
const INVADER_VAR_KILLS_AIR: u32 = 30_015;
const INVADER_SPELL_CHILLED: u32 = 20_005;
const INVADER_SPELL_FROST_SHOCK: u32 = 19_133;
const INVADER_SPELL_KNOCKDOWN: u32 = 11_428;
const INVADER_SPELL_EARTH_SHOCK: u32 = 23_114;
const INVADER_SPELL_WHIRLWIND: u32 = 17_207;
const INVADER_SPELL_LIGHTN_SHIELD: u32 = 12_550;
const INVADER_SPELL_BLAST_WAVE: u32 = 23_113;
const INVADER_SPELL_FIRE_SHIELD: u32 = 11_968;

// ---- enum (lines 17-34) ----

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
/// Waypoint-12 kill-credit entry (`npc_j_eevee.cpp:215`).
const JEEVEE_QUEST_CREDIT_ENTRY: u32 = 14_500;

// ---- chicken enum (lines 43-51) ----

// Dropped (emote-table NOTE-7, values kept): CHICKEN hello 4714, text2 5170.
/// `UNIT_NPC_FLAG_QUESTGIVER` for the cluck
/// reset flag-off.
const CHICKEN_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
/// `TEXTEMOTE_CHICKEN`/`TEXTEMOTE_CHEER` (`/315`)
/// for the cluck emote arms.
const CHICKEN_TEXTEMOTE_CHICKEN: u32 = 22;
const CHICKEN_TEXTEMOTE_CHEER: u32 = 21;
/// Cluck say ids (lane NOTE-7 table).
const CHICKEN_SAY_HELLO: i32 = 4714;
const CHICKEN_SAY_TEXT2: i32 = 5170;
/// `UNIT_FLAG_PVP` for triage patient
/// summons.
const TRIAGE_UNIT_FLAG_PVP: u32 = 0x0000_1000;

// ---- triage enum (lines 128-141) ----

/// Triage quests (`npcs_special.cpp:134-135`): Alliance first, Horde second.
const TRIAGE_QUEST_A: u32 = 6624;
const TRIAGE_QUEST_H: u32 = 6622;
const TRIAGE_SAY_DOC1: i32 = 8355;
const TRIAGE_SAY_DOC2: i32 = 8359;
const TRIAGE_SAY_DOC3: i32 = 8361;
// Dropped (bind entry NOTE-4, value kept): TRIAGE_DOCTOR_ALLIANCE 12939.
const TRIAGE_SPELL_TRIAGE: u32 = 20_804;
const TRIAGE_TEMPSUMMON_TIMED_OR_CORPSE: u32 = 2;
/// `UNIT_FLAG_NOT_SELECTABLE` / `UNIT_FLAG_IN_COMBAT`
/// (`/566`); `UNIT_DYNFLAG_DEAD` (`0x20`, same bit the dummy-script
/// lane sets); `UNIT_STAND_STATE_DEAD`
///.
const TRIAGE_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const TRIAGE_UNIT_FLAG_IN_COMBAT: u32 = 0x0008_0000;
const TRIAGE_UNIT_DYNFLAG_DEAD: u32 = 0x20;
const TRIAGE_STAND_STATE_DEAD: u8 = 7;
/// Triage run-to points.
const TRIAGE_H_RUNTO: (f32, f32, f32) = (-1016.44, -3508.48, 62.96);
const TRIAGE_A_RUNTO: (f32, f32, f32) = (-3742.96, -4531.52, 11.91);

// ---- tonk enum (lines 515-516, 566) ----

const TONK_SPELL_MINE_DETONATE: u32 = 25_099;
/// `NPC_DARKMOON_STEAM_TONK` (`npcs_special.cpp:516`): the mine's only fuse.
const TONK_NPC_STEAM_TONK: u32 = 15_328;
const TONK_SPELL_MORTAR_EXPLOSION: u32 = 27_745;

// ---- pet enums ----

const PET_SPELL_MANABURN: u32 = 15_980;
const PET_SPELL_BATTLE_SQUAWK: u32 = 23_060;
const PET_SPELL_CHICKEN_FURY: u32 = 13_168;
const PET_SPELL_FLAME_BUFFET: u32 = 9658;
const PET_SPELL_FLAME_BREATH: u32 = 8873;
const PET_SPELL_ACID_SPIT: u32 = 9591;
const PET_SPELL_CANNON_FIRE: u32 = 17_501;
const CLEANER_SPELL_IMMUNITY: u32 = 29_230;
const CLEANER_SAY_AGGRO: i32 = 9726;
/// `SPELL_LUNAR_FORTUNE` (`npcs_special.cpp:945`): the lucky-rocket
/// follow-up, cast 3 s after the show via the fortune timer below.
const FIREWORK_SPELL_LUNAR_FORTUNE: u32 = 26_522;
const FIREWORK_NPC_ELUNE: u32 = 15_918;
const FIREWORK_NPC_CREDIT: u32 = 15_893;
const FIREWORK_NPC_CLUSTER_CREDIT: u32 = 15_894;
/// `GO_OMEN_CLUSTER_LAUNCHER` (`npcs_special.cpp:943`): fireworks within
/// `INTERACTION_DISTANCE` of this GO feed the Omen summon counter.
const FIREWORK_GO_OMEN_CLUSTER_LAUNCHER: u32 = 180_874;
/// `INTERACTION_DISTANCE` (`ObjectDefines.h:24`): the Omen-launcher proximity.
const FIREWORK_OMEN_PROXIMITY: f32 = 5.0;

// ---- riggle enum (`npcs_special.cpp:1175-1184`) ----

/// `EVENT_TOURNAMENT` (15): the Stranglethorn fishing extravaganza.
const RIGGLE_EVENT_TOURNAMENT: u32 = 15;
/// Tournament saved variables (`ObjectMgr.h:519-520`, gossip lane pins
/// 30021/30056 for the win-time/winner pair).
const RIGGLE_VAR_PREV_WIN_TIME: u32 = 30_021;
const RIGGLE_VAR_HAS_WINNER: u32 = 30_056;
const RIGGLE_VAR_ANNOUNCE_BEGIN: u32 = 30_022;
const RIGGLE_VAR_ANNOUNCE_DESPAN: u32 = 30_023;
const RIGGLE_YELL_BEGIN: i32 = 10_608;
// Winner yell 10610 belongs to `QuestRewarded` (NOTE-10 quest lane).
const RIGGLE_YELL_OVER: i32 = 10_609;
/// `UNIT_NPC_FLAG_QUESTGIVER` for the tournament flag flips.
const RIGGLE_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
/// One day in seconds for the ctor win-staleness check.
const RIGGLE_WIN_STALE_SECS: u64 = 86_400;

// ---- kwee enum (`npcs_special.cpp:1820-1840`) ----

/// `EVENT_LOVE_IS_IN_THE_AIR` (8): Kwee's quest-giver flag lives here.
const KWEE_EVENT_LOVE: u32 = 8;
/// Love-contest winner events, Darnassus..Undercity 110..115.
const KWEE_EVENT_WINNER_FIRST: u32 = 110;
const KWEE_EVENT_WINNER_LAST: u32 = 115;
/// `VAR_KWEE_*` vote counters, Thrall..Horde 2200..2207.
const KWEE_VAR_THRALL: u32 = 2200;
const KWEE_VAR_BOLVAR: u32 = 2203;
const KWEE_VAR_ALLIANCE: u32 = 2206;
const KWEE_VAR_HORDE: u32 = 2207;
/// Vote cities in boss-var order (`CityZones`).
const KWEE_CITY_ZONES: [u32; 6] = [1637, 1638, 1497, 1519, 1537, 1657];
/// Zone -> winner event for the remove-from-world arm.
fn kwee_winner_event(zone: u32) -> Option<u32> {
    match zone {
        1637 => Some(113),
        1638 => Some(114),
        1497 => Some(115),
        1519 => Some(112),
        1537 => Some(111),
        1657 => Some(110),
        _ => None,
    }
}
/// `UNIT_NPC_FLAG_QUESTGIVER` for the winner-summoned flag strip.
const KWEE_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
/// `TEXTEMOTE_KISS` (58, `SharedDefines.h:352`) + `SPELL_SMITTEN` (27572).
const KWEE_TEXTEMOTE_KISS: u32 = 58;
const KWEE_SPELL_SMITTEN: u32 = 27_572;

// ---- target dummy enums ----

const DUMMY_ENTRY_ADVANCED: u32 = 2674;
const DUMMY_ENTRY_MASTER: u32 = 12_426;
const DUMMY_SPELL_PASSIVE: u32 = 4044;
const DUMMY_SPELL_ADVANCED_PASSIVE: u32 = 4048;
const DUMMY_SPELL_MASTER_PASSIVE: u32 = 19_809;
const DUMMY_SPELL_SPAWN_EFFECT: u32 = 4507;
const DUMMY_SPELL_ADVANCED_SPAWN_EFFECT: u32 = 4092;
// Dropped (bind entries NOTE-4, values kept): DUMMY 2673/2674/12426.

// ---- shahram enum ----

const SHAHRAM_SPELL_BLESSING: u32 = 16_599;
const SHAHRAM_SPELL_CURSE: u32 = 16_597;
const SHAHRAM_SPELL_FIST: u32 = 16_601;
const SHAHRAM_SPELL_FLAMES: u32 = 16_596;
const SHAHRAM_SPELL_MIGHT: u32 = 16_600;
const SHAHRAM_SPELL_WILL: u32 = 16_598;

// ---- goblin land mine / sickly critter / bombs ----

const GLM_SPELL_DETONATION: u32 = 4043;
const SICKLY_SPELL_APPLY_SALVE: u32 = 19_512;
const SICKLY_SPELL_AURA: u32 = 19_502;
/// Sick-critter entries (`npcs_special.cpp:1608`): deer 12298, gazelle 12296.
const SICKLY_NPC_DEER: u32 = 12_298;
const SICKLY_NPC_GAZELLE: u32 = 12_296;
const SICKLY_NPC_CURED_DEER: u32 = 12_299;
const SICKLY_NPC_CURED_GAZELLE: u32 = 12_297;
const SICKLY_MODEL_CURED_DEER: u32 = 347;
const SICKLY_MODEL_CURED_GAZELLE: u32 = 1547;
const BOMBDISP_SPELL_EXPLOSION: u32 = 13_259;
const BOMBDISP_SPELL_PASSIVE: u32 = 13_260;
const SHEEP_SPELL_PASSIVE: u32 = 4051;
const SHEEP_SPELL_EXPLOSION: u32 = 4050;
/// `OBJECT_DARK_IRON_MUG` (`npcs_special.cpp:2046`): the guzzled mug.
const JUBJUB_OBJECT_MUG: u32 = 165_578;
const JUBJUB_SPELL_MUG: u32 = 14_813;
const JUBJUB_EMOTE_GUZZLE_ALE: i32 = 10_167;
// Dropped (emote path, value kept): KWEE_SPELL_SMITTEN 27572.

// ---- spells (used subset) ----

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
/// `NPC_NECROPOLIS_PROXY` (`scourge_invasion.h:193`).
const SI_NPC_NECROPOLIS_PROXY: u32 = 16_398;
/// `NPC_NECROTIC_SHARD` (`scourge_invasion.h`): the undamaged shard entry.
const SI_NPC_NECROTIC_SHARD: u32 = 16_136;
const SI_NPC_DAMAGED_SHARD: u32 = 16_172;
const SI_NPC_CULTIST_ENGINEER: u32 = 16_230;
const SI_NPC_SHADOW_OF_DOOM: u32 = 16_143;
const SI_NPC_FLAMESHOCKER: u32 = 16_383;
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
/// `GOBJ_SUMMONER_SHIELD` (`scourge_invasion.h:263`).
const SI_GOBJ_SUMMONER_SHIELD: u32 = 181_142;
/// `GOBJ_SUMMON_CIRCLE` (`scourge_invasion.h:262`): anchors the cultist ring.
const SI_GOBJ_SUMMON_CIRCLE: u32 = 181_136;
/// Event doodads (`scourge_invasion.cpp:131`): cleared around a dead shard.
const SI_GOBJ_EVENT_DOODADS: [u32; 8] = [
    181_136, 181_173, 181_174, 181_191, 181_192, 181_193, 181_194, 181_142,
];
/// `NPC_SCOURGE_INVASION_MINION_FINDER` (`scourge_invasion.h:185`).
const SI_NPC_FINDER: u32 = 16_356;
/// Minion-spawner entries (`scourge_invasion.h:186-188`).
const SI_NPC_SPAWNER_GHOST_GHOUL: u32 = 16_306;
const SI_NPC_SPAWNER_GHOST_SKELETON: u32 = 16_336;
const SI_NPC_SPAWNER_GHOUL_SKELETON: u32 = 16_338;
/// Camp-minion entries for the `HasMinion` scan (`scourge_invasion.cpp:207`).
const SI_MINION_ENTRIES: [u32; 6] = [
    SI_NPC_SKELETAL_SHOCKTROOPER,
    SI_NPC_GHOUL_BERSERKER,
    SI_NPC_SPECTRAL_SOLDIER,
    SI_NPC_LUMBERING_HORROR,
    SI_NPC_BONE_WITCH,
    SI_NPC_SPIRIT_OF_DAMNED,
];
/// Rare-minion entries for the uncommon-spawner gate (`:232-235`).
const SI_RARE_MINION_ENTRIES: [u32; 3] = [
    SI_NPC_LUMBERING_HORROR,
    SI_NPC_BONE_WITCH,
    SI_NPC_SPIRIT_OF_DAMNED,
];
/// Scan radii: finder/minion 60.0, uncommon 100.0, relay/shadow 200.0,
/// cultist ring `INSPECT_DISTANCE` 10.0 (`ObjectDefines.h:26` + `scourge_invasion`).
const SI_FINDER_SCAN_RADIUS: f32 = 60.0;
const SI_UNCOMMON_SCAN_RADIUS: f32 = 100.0;
const SI_RELAY_SCAN_RADIUS: f32 = 200.0;
const SI_SHADOW_SCAN_RADIUS: f32 = 200.0;
const SI_CULTIST_RING_RADIUS: f32 = 10.0;
/// Necropolis GO ring (`scourge_invasion.h:272-276`): despawned around the
/// answered necropolis on the death handshake.
const SI_GOBJ_NECROPOLIS_ALL: [u32; 5] = [181_154, 181_373, 181_374, 181_215, 181_223];
/// `ATTACK_DISTANCE` (5.0, same radius the spell lanes use): the GO-ring
/// scan radius for the necropolis death handshake.
const SI_GO_DESPAWN_RADIUS: f32 = 5.0;
/// City-attack timers (`scourge_invasion.h:362-363`): `17 * 10_000 + zone`.
const SI_VAR_UNDERCITY_TIME: u32 = 171_497;
const SI_VAR_STORMWIND_TIME: u32 = 171_519;
/// Next city-attack window, 45-60 min (`scourge_invasion.h:282-283`).
const SI_CITY_ATTACK_MIN_SECS: u32 = 2700;
const SI_CITY_ATTACK_MAX_SECS: u32 = 3600;
/// `SPELL_SUMMON_FAINT_NECROTIC_CRYSTAL` (`scourge_invasion.h:147`, Horde).
const SI_SPELL_SUMMON_FAINT_NECROTIC_CRYSTAL: u32 = 28_699;
/// Attack-zone saved variables (`scourge_invasion.h:365-370`):
/// `17_000 + zone event id`.
const SI_VAR_WINTERSPRING_REMAINING: u32 = 17_090;
const SI_VAR_TANARIS_REMAINING: u32 = 17_091;
const SI_VAR_AZSHARA_REMAINING: u32 = 17_092;
const SI_VAR_BLASTED_LANDS_REMAINING: u32 = 17_093;
const SI_VAR_EPL_REMAINING: u32 = 17_094;
const SI_VAR_BURNING_STEPPES_REMAINING: u32 = 17_095;
/// Attack zones (`scourge_invasion.h:285-290`): Undercity 1497 (anything
/// else counts as Stormwind 1519, the oracle ternary).
const SI_ZONE_UNDERCITY: u32 = 1497;
const SI_ZONE_TANARIS: u32 = 440;
const SI_ZONE_BLASTED_LANDS: u32 = 4;
const SI_ZONE_EPL: u32 = 139;
const SI_ZONE_BURNING_STEPPES: u32 = 46;
const SI_ZONE_WINTERSPRING: u32 = 618;
const SI_ZONE_AZSHARA: u32 = 16;
const SI_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;
const SI_BCT_BOLVAR_2: i32 = 12_318;
const SI_BCT_SYLVANAS_1: i32 = 12_331;
const SI_EVENT_MOUTH_ZONE_START: u32 = 7;
const SI_EVENT_MOUTH_ZONE_STOP: u32 = 8;
/// `ITEM_NECROTIC_RUNE` (`scourge_invasion.h`): destroyed 8x by the
/// 7166 engineer arm (D26, via `destroy_player_item_count`).
const SI_ITEM_NECROTIC_RUNE: u32 = 22_484;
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
// `CHAT_TYPE_ZONE_YELL` for zone-yell overrides.
const SI_CHAT_ZONE_YELL: i32 = 6;

// ---- war-effort collector enum (`world_event_wareffort.h`) ----

/// Collector teams (`GOWarEffort.faction`): Alliance 0, Horde 1.
const WE_TEAM_ALLIANCE: u32 = 0;
const WE_TEAM_HORDE: u32 = 1;
/// Alliance faction templates (`world_event_wareffort.cpp:284-293`).
const WE_ALLIANCE_FACTIONS: [u32; 4] = [12, 55, 80, 875];
/// Resource types (`WarEffortItemType`).
const WE_TYPE_BAR: u32 = 0;
const WE_TYPE_HERBS: u32 = 1;
const WE_TYPE_SKINS: u32 = 2;
const WE_TYPE_COOKING: u32 = 3;
const WE_TYPE_BANDAGES: u32 = 4;
/// Transport events, DAY1..DAY5 (`world_event_wareffort.h:42-46`); the
/// gathering phase is everything else (`TERMINATOR`).
const WE_TRANSPORT_EVENTS: [u32; 5] = [54, 55, 56, 57, 58];
/// Shared objectives: (item, required, horde var, alliance var, type).
const WE_SHARED_OBJECTIVES: [(u32, u32, u32, u32, u32); 5] = [
    (2840, 90_000, 30_025, 30_024, WE_TYPE_BAR),
    (8831, 26_000, 30_027, 30_026, WE_TYPE_HERBS),
    (4304, 80_000, 30_029, 30_028, WE_TYPE_SKINS),
    (6887, 17_000, 30_031, 30_030, WE_TYPE_COOKING),
    (14529, 400_000, 30_033, 30_032, WE_TYPE_BANDAGES),
];
/// Faction objectives: (item, required, type); the stock var is the item id.
const WE_ALLIANCE_OBJECTIVES: [(u32, u32, u32); 10] = [
    (3575, 28_000, WE_TYPE_BAR),
    (12359, 24_000, WE_TYPE_BAR),
    (8836, 20_000, WE_TYPE_HERBS),
    (3820, 33_000, WE_TYPE_HERBS),
    (2318, 180_000, WE_TYPE_SKINS),
    (2319, 110_000, WE_TYPE_SKINS),
    (12210, 20_000, WE_TYPE_COOKING),
    (5095, 14_000, WE_TYPE_COOKING),
    (1251, 800_000, WE_TYPE_BANDAGES),
    (6450, 600_000, WE_TYPE_BANDAGES),
];
const WE_HORDE_OBJECTIVES: [(u32, u32, u32); 10] = [
    (3576, 22_000, WE_TYPE_BAR),
    (3860, 18_000, WE_TYPE_BAR),
    (2447, 96_000, WE_TYPE_HERBS),
    (4625, 19_000, WE_TYPE_HERBS),
    (4234, 60_000, WE_TYPE_SKINS),
    (8170, 60_000, WE_TYPE_SKINS),
    (12209, 10_000, WE_TYPE_COOKING),
    (13935, 10_000, WE_TYPE_COOKING),
    (3530, 250_000, WE_TYPE_BANDAGES),
    (8544, 250_000, WE_TYPE_BANDAGES),
];
/// Supply tiers: (tier, GO entry, faction), Alliance first.
const WE_GO_BARS: [(u32, u32, u32); 10] = [
    (1, 180_780, 0),
    (2, 180_781, 0),
    (3, 180_782, 0),
    (4, 180_783, 0),
    (5, 180_784, 0),
    (1, 180_839, 1),
    (2, 180_840, 1),
    (3, 180_841, 1),
    (4, 180_842, 1),
    (5, 180_843, 1),
];
const WE_GO_HERBS: [(u32, u32, u32); 10] = [
    (1, 180_801, 0),
    (2, 180_802, 0),
    (3, 180_803, 0),
    (4, 180_804, 0),
    (5, 180_805, 0),
    (1, 180_819, 1),
    (2, 180_820, 1),
    (3, 180_821, 1),
    (4, 180_822, 1),
    (5, 180_823, 1),
];
const WE_GO_SKINS: [(u32, u32, u32); 10] = [
    (1, 180_692, 0),
    (2, 180_693, 0),
    (3, 180_694, 0),
    (4, 180_695, 0),
    (5, 180_696, 0),
    (1, 180_813, 1),
    (2, 180_814, 1),
    (3, 180_815, 1),
    (4, 180_816, 1),
    (5, 180_817, 1),
];
const WE_GO_COOKING: [(u32, u32, u32); 10] = [
    (1, 180_800, 0),
    (2, 180_806, 0),
    (3, 180_807, 0),
    (4, 180_808, 0),
    (5, 180_809, 0),
    (1, 180_833, 1),
    (2, 180_834, 1),
    (3, 180_835, 1),
    (4, 180_836, 1),
    (5, 180_837, 1),
];
const WE_GO_BANDAGES: [(u32, u32, u32); 10] = [
    (1, 180_674, 0),
    (2, 180_675, 0),
    (3, 180_676, 0),
    (4, 180_677, 0),
    (5, 180_678, 0),
    (1, 180_827, 1),
    (2, 180_828, 1),
    (3, 180_829, 1),
    (4, 180_830, 1),
    (5, 180_831, 1),
];
/// `UNIT_NPC_FLAG_QUESTGIVER` for the objective-done strip.
const WE_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
/// `UNIT_FLAG_IMMUNE_TO_NPC` (0x200, `UnitDefines.h:550`): the final battle
/// pairs it with the player immunity.
const WE_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0200;
/// Supply scan radius (`HandleSupplyObjectSpawn`, 50.0) + show-respawn
/// window (14 days, `SetRespawnTime(1209600)`).
const WE_SUPPLY_SCAN_RADIUS: f32 = 50.0;
const WE_SUPPLY_RESPAWN_SECS: u32 = 1_209_600;

// ---- resonating crystal enum ----

/// Mage spell family (3, same classify the regen lane pins).
const RESON_SPELLFAMILY_MAGE: u32 = 3;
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

// ---- infantry/saurfang/qiraji enums ----

const WE_BCT_SAURFANG_FRIENDLY_DIED_EMOTE: i32 = 11_525;
const WE_BCT_SAURFANG_FRIENDLY_DIED_SAY1: i32 = 11_526;
const WE_BCT_SAURFANG_FRIENDLY_DIED_SAY2: i32 = 11_529;
const WE_EVENT_CH_ATTACK: u32 = 59;
const WE_EVENT_FINALBATTLE: u32 = 61;
const WE_SPELL_SF_VENGEANCE: u32 = 26_331;
const WE_NPC_SAURFANG: u32 = 14_720;
/// Saurfang wave-incoming home
///.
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

// ---- defines ----

const GLEBE_SPELL_BUFF: u32 = 8178;
const GLEBE_SPELL_BUFF_PASSIVE: u32 = 8179;

// ===== state structs: custom + dragons + invaders + jeevee =====

/// Shared `boss_dragon_of_nightmareAI` base fields.
/// Each drake struct inlines these plus its own timers.
pub(crate) struct DragonBaseFields {
    aura_nature_timer_ms: u32,
    seeping_fog_timer_ms: u32,
    noxious_breath_timer_ms: u32,
    tail_sweep_timer_ms: u32,
    summon_player_timer_ms: u32,
    event_counter: u32,
}

/// `EmerissAi` state.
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

/// `LethonAi` state (22-29; no own timers).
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

/// `TaerarAi` state.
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

/// `YsondreAi` state.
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

/// `DreamFogAi` state.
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

/// `SpiritShadeAi` state (header lines 91-104).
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

/// `ShadeOfTaerarAi` state.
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

/// `DementedDruidAi` state.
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

/// `InvaderAi` state (158-178), shared by the four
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

/// `JeeveeDreadsteedAi` state.
/// `guidPlayer` is written by the external `SetPlayerGuid`
/// (pedestal summon path, S19e).
pub(crate) struct JeeveeDreadsteedAi {
    pub(crate) player_guid: Option<ObjectGuid>,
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

/// `JeeveeScholomanceAi` state.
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

/// `ChickenCluckAi` state.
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

/// `DoctorAi` state.
/// `m_vPatientSummonCoordinates` binds by entry at ctor (NOTE-4: `is_alliance`
/// must be set from entry 12939 at bind); `m_uiSummonPatientCount` is
/// reset-only (`BeginEvent` zeroes it) so it inits 0 here.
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

/// `InjuredPatientAi` state.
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

/// `TonkMineAi` state.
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

/// `TonkMortarAi` state.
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

/// `SteamTonkAi` state.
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

/// `FelhoundMinionAi` state.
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

/// `BattleChickenAi` state.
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

/// `ArcaniteDragonlingAi` state.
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

/// `EmeraldWhelpAi` state.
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

/// `npc_cannonball_runnerAI`: no member state.
/// STATELESS (only ctor setup + overrides).
/// `CleanerAi` state.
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

/// `FireworkGuyAi` state.
pub(crate) struct FireworkGuyAi {
    exists: bool,
    is_lucky: bool,
    done: bool,
    index: u8,
    fortune_timer_ms: Option<u32>,
}

impl FireworkGuyAi {
    pub(super) fn new() -> Self {
        Self {
            exists: false,
            is_lucky: false,
            done: false,
            index: 0,
            fortune_timer_ms: None,
        }
    }
}

/// `npc_summon_possessedAI`: no member state.
/// STATELESS (empty `Reset` + `JustDied` only).
/// `RiggleBassbaitAi` state.
pub(crate) struct RiggleBassbaitAi {
    timer_ms: u32,
}

impl RiggleBassbaitAi {
    pub(super) fn new() -> Self {
        Self { timer_ms: 0 }
    }
}

/// `TargetDummyAi` state.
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

/// `ShahramAi` state.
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

/// `GoblinLandMineAi` state.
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

/// `SicklyCritterAi` state.
/// `team` mirrors `team` (0 alliance, 1 horde).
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

/// `BombDispenserAi` state.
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

/// `ExplosiveSheepAi` state.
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

/// `npc_kwee_peddlefeetAI`:: STATELESS.
/// `m_winningFaction`/`m_winningZone` recompute on demand through
/// `kwee_winning`; hooks below carry no state.
/// `OozelingJubjubAi` state.
pub(crate) struct OozelingJubjubAi {
    return_timer_ms: u32,
}

impl OozelingJubjubAi {
    pub(super) fn new() -> Self {
        Self { return_timer_ms: 0 }
    }
}

// ===== state structs: scourge invasion + war effort =====

/// `MouthAi` state.
/// `EventMap` event `EVENT_MOUTH_OF_KELTHUZAD_YELL`: -> one u32 timer.
pub(crate) struct MouthAi {
    yell_timer_ms: u32,
}

impl MouthAi {
    pub(super) fn new() -> Self {
        Self { yell_timer_ms: 0 }
    }
}

/// `NecropolisAI`: no member state (338-344). STATELESS.
/// `NecropolisProxyAI`: no member state (439-446). STATELESS.
/// `NecropolisRelayAI`: no member state (482-489). STATELESS.
/// `NecropolisHealthAi` state.
pub(crate) struct NecropolisHealthAi {
    zapped: i32,
}

impl NecropolisHealthAi {
    pub(super) fn new() -> Self {
        Self { zapped: 0 }
    }
}

/// `NecroticShard` state.
/// `EventMap` events `EVENT_SHARD_MINION_SPAWNER_SMALL`: and
/// `EVENT_SHARD_MINION_SPAWNER_BUTTRESS`: -> two u32 timers + arms.
/// `m_uiFinders` feeds the bind-only `GetFindersAmount` (dropped).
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

/// `MinionspawnerAI`: `EventMap` event `EVENT_SPAWNER_SUMMON_MINION`:.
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

/// `npc_cultist_engineer` state.
/// `EventMap` event `EVENT_CULTIST_CHANNELING`: -> one u32 timer.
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

/// `ScourgeMinion` state.
/// `EventMap` events: `EVENT_DOOM_MINDFLAY`:, `EVENT_DOOM_FEAR`:,
/// `EVENT_DOOM_START_ATTACK`:, `EVENT_MINION_FLAMESHOCKERS_TOUCH`:,
/// `EVENT_MINION_FLAMESHOCKERS_DESPAWN`: -> entry-gated u32 timers.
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

/// `PallidHorrorAi` state.
/// `EventMap` events: `EVENT_PALLID_RANDOM_YELL`:,
/// `EVENT_PALLID_SPELL_DAMAGE_VS_GUARDS`:,
/// `EVENT_PALLID_SUMMON_FLAMESHOCKER`: -> three u32 timers.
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

/// `AqCollectorAi` state.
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

/// `ResonatingCrystalAi` state.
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

/// `npc_infantrymanAI` + subclass state (836-858,
/// 1062-1151), shared by the four infantry scripts; `kind` selects the origin
/// and emote (0 ironforge, 1 orgrimmar, 2 rifleman, 3 priestess).
/// `m_ReadyEmoteState` values need the emote-state table (NOTE-7). The priestess
/// shadow `m_movedIntoPosition` is write-only (dropped).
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
        // Per-kind ready-emote state: ironforge 333, orgrimmar 375,
        // rifleman 214, priestess 313.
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
    /// Home-march origin per kind (1065/1076/1088):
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

/// `SaurfangAi` state.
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

/// `CenarionAttackAi` state.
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

// ---- firework table ----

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
/// Large-cluster `NearTeleportTo` hop offsets
/// (`npcs_special.cpp:1051-1076`), relative to the pre-hop position.
const FIREWORK_HOPS_LARGE: [(f32, f32, f32); 5] = [
    (0.0, 0.0, 3.0),
    (0.0, 3.0, 7.5),
    (5.25, -1.5, 7.5),
    (-5.25, -1.5, 7.5),
    (0.0, 0.0, 12.0),
];
/// Small-cluster hop offsets (`npcs_special.cpp:1078-1125`).
const FIREWORK_HOPS_SMALL: [(f32, f32, f32); 5] = [
    (0.0, 0.0, 8.0),
    (3.5, -1.0, 5.0),
    (0.0, 2.0, 5.0),
    (0.0, 0.0, 2.0),
    (-3.5, -1.0, 5.0),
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

    /// `emeriss_reset`.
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

    /// `emeriss_aggro`: base mark + text.
    pub(super) fn emeriss_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Base `Aggro`: `MARK_OF_NATURE` with `CF_TRIGGERED | CF_AURA_NOT_PRESENT`;
        // triggered-ness/aura-presence are not modeled (NOTE-8).
        self.do_cast_spell_if_can(guid, DON_SPELL_MARK_OF_NATURE, CastTarget::SelfCast);
        self.do_script_text(EMERISS_SAY_AGGRO, guid, None, -1);
    }

    /// `emeriss_special`.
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

    /// `emeriss_dragon_update` ( `<=` semantics).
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

    /// Base `UpdateAI`: for Emeriss.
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
        // Home-range evade model (spawn-flag + home-area compare).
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
        // Melee needs reach AND line of sight.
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
            // Casts are `CF_TRIGGERED`; not modeled (NOTE-8).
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

    /// `lethon_reset`: base + aura strip.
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

    /// `lethon_aggro`.
    pub(super) fn lethon_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_cast_spell_if_can(guid, DON_SPELL_MARK_OF_NATURE, CastTarget::SelfCast);
        // `CF_TRIGGERED | CF_AURA_NOT_PRESENT`; not modeled (NOTE-8).
        self.do_cast_spell_if_can(guid, LETHON_SPELL_SHADOW_BOLT_WHIRL, CastTarget::SelfCast);
        self.do_script_text(LETHON_SAY_AGGRO, guid, None, -1);
    }

    /// `lethon_special`.
    fn lethon_special(&mut self, guid: ObjectGuid) -> bool {
        if self.do_cast_spell_if_can(guid, LETHON_SPELL_DRAW_SPIRIT, CastTarget::SelfCast) {
            self.do_script_text(LETHON_SAY_SUMMON_SHADE, guid, None, -1);
            return true;
        }
        false
    }

    /// `lethon_spell_hit_target`: shade mirror of the player.
    pub(super) fn lethon_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != LETHON_SPELL_DRAW_SPIRIT {
            return;
        }
        // Shade mirror : player-only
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

    /// `lethon_summoned_movement_inform` (64-69; `uiMotionType` dropped,
    /// `uiPointId` unused).
    pub(super) fn lethon_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        created: ObjectGuid,
        point_id: u32,
    ) {
        let _ = point_id;
        // Entry gate (`boss_lethon.cpp:64-68`): only the spirit shade
        // delivers the dark offering. Recorded deviation: the oracle
        // also gates on `uiMotionType == FOLLOW_MOTION_TYPE`, but the
        // `creature_script_summoned_movement_inform` dispatcher carries
        // point arrivals only, so the FOLLOW half has no carrier here.
        if self.object_entry(created).unwrap_or(0) != LETHON_NPC_SPIRIT_SHADE {
            return;
        }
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
        // Home-range evade model (spawn-flag + home-area compare).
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

    /// `taerar_reset`.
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

    /// `taerar_aggro`.
    pub(super) fn taerar_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_cast_spell_if_can(guid, DON_SPELL_MARK_OF_NATURE, CastTarget::SelfCast);
        self.do_script_text(TAERAR_SAY_AGGRO, guid, None, -1);
    }

    /// `taerar_do_unbanish`.
    fn taerar_do_unbanish(&mut self, guid: ObjectGuid) {
        self.cancel_aura(guid, TAERAR_SPELL_SELF_STUN);
        // Unbanish.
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

    /// `taerar_enter_evade` pre-base.
    pub(super) fn taerar_enter_evade(&mut self, guid: ObjectGuid) {
        self.taerar_do_unbanish(guid);
        // Base `RemoveGuardians` + `RemoveAurasDueToSpell
        // (MARK_OF_NATURE)` (dragon base evade, 52-57). The guardian call
        // removes guardian-type pets only, and temp-summon guardian typing
        // is an explicit pet-system non-goal (`pets.rs`) — a no-op here,
        // named remainder. The mark strip below is implemented.
        self.cancel_aura(guid, DON_SPELL_MARK_OF_NATURE);
    }

    /// `taerar_special`.
    fn taerar_special(&mut self, guid: ObjectGuid) -> bool {
        if self.do_cast_spell_if_can(guid, TAERAR_SPELL_SELF_STUN, CastTarget::SelfCast) {
            // Casts are `CF_TRIGGERED`; not modeled (NOTE-8).
            self.do_cast_spell_if_can(guid, TAERAR_SPELL_SHADE_LEFT, CastTarget::SelfCast);
            self.do_cast_spell_if_can(guid, TAERAR_SPELL_SHADE_RIGHT, CastTarget::SelfCast);
            self.do_cast_spell_if_can(guid, TAERAR_SPELL_SHADE_FRONT, CastTarget::SelfCast);
            // Banish.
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

    /// `taerar_summoned_creature_just_died`.
    pub(super) fn taerar_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        // Entry gate (`boss_taerar.cpp:79-91`): only shade deaths count.
        if self.object_entry(victim).unwrap_or(0) != TAERAR_NPC_SHADE_OF_TAERAR {
            return;
        }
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
            // NOTE: `RemoveGuardians` is the guardian-pet
            // no-op (see `taerar_enter_evade`).
        }
    }

    /// `taerar_dragon_update` ( `<=` rot timers).
    fn taerar_dragon_update(&mut self, guid: ObjectGuid, diff_ms: u32) -> bool {
        let banished = self
            .taerar_state_mut(guid)
            .map_or(0, |s| s.shades_timeout_ms)
            != 0;
        if banished {
            // `UpdateLeashExtensionTime` while the shades are out
            // (`boss_taerarAI`, banish arm). The 12 s
            // `IsOutOfThreatArea` consumer is unmodeled — named
            // remainder, owned by the threat lane.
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
        // Home-range evade model (spawn-flag + home-area compare).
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

    /// `ysondre_reset`.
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

    /// `ysondre_aggro`.
    pub(super) fn ysondre_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_cast_spell_if_can(guid, DON_SPELL_MARK_OF_NATURE, CastTarget::SelfCast);
        self.do_script_text(YSONDRE_SAY_AGGRO, guid, None, -1);
    }

    /// `ysondre_just_summoned`: druids join the fight.
    pub(super) fn ysondre_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        // Entry gate (`boss_ysondre.cpp:45-52`): only druid spirits engage.
        if self.object_entry(summoned).unwrap_or(0) != YSONDRE_NPC_DRUID_SPIRIT {
            return;
        }
        if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x200) {
            self.enter_combat(summoned, target);
        }
    }

    /// `ysondre_special`.
    fn ysondre_special(&mut self, guid: ObjectGuid) -> bool {
        self.do_cast_spell_if_can(guid, YSONDRE_SPELL_SUMMONDRUIDS, CastTarget::SelfCast);
        // Warband size (`boss_ysondre.cpp:55`): alive
        // non-GM players on the threat list.
        let attackers: u8 = self
            .threat_targets_sorted(guid)
            .into_iter()
            .filter(|t| {
                self.players.contains_key(t)
                    && self.unit_is_alive(*t)
                    && !self.player_is_game_master(*t)
            })
            .count()
            .min(u8::MAX as usize) as u8;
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

    /// `ysondre_dragon_update` ( note `<` semantics here).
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
        // Home-range evade model (spawn-flag + home-area compare).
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

    /// `dream_fog_reset` + `ResetCreature` fold (139; the aura cast
    /// has no dispatcher so it runs here; ctor `SetReactState(AGGRESSIVE)` NOTE-5).
    pub(super) fn dream_fog_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.dream_fog_state_mut(guid) {
            s.change_target_timer_ms = 0;
        }
        // `CF_TRIGGERED | CF_AURA_NOT_PRESENT`; not modeled (NOTE-8).
        self.do_cast_spell_if_can(guid, DON_SPELL_DREAM_FOG_AURA, CastTarget::SelfCast);
    }

    /// `dream_fog_attacked_by` (empty).
    #[allow(clippy::unused_self)]
    pub(super) fn dream_fog_attacked_by(&mut self, guid: ObjectGuid, _attacker: ObjectGuid) {
        let _ = guid;
    }

    /// `dream_fog_change_target`:.
    fn dream_fog_change_target(&mut self, guid: ObjectGuid) {
        // Owner threat list (`boss_dragon_of_nightmare.cpp:143-158`):
        // the fog picks from its owner's list, never its own; without a
        // creature owner there is no pick (`GetNextTarget` returns null).
        let owner = self
            .summons
            .get(&guid)
            .map(|st| st.summoner)
            .filter(|o| self.creatures.contains_key(o));
        let Some(owner) = owner else {
            return;
        };
        let current = self.unit_victim(guid);
        if let Some(target) = self.select_attacking_target(owner, 0, 0, 0x200) {
            if Some(target) != current {
                // The old victim drops to zero threat before the switch.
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

    /// `dream_fog_update` (172-181). Pet-base movement is not modeled here
    /// (NOTE-9); the timer logic is implemented.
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
        // `is_within_dist_in_map(victim, CONTACT_DISTANCE)` (0.5); contact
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

    /// `spirit_shade_reset` (; visibility NEEDS, NOTE-5).
    pub(super) fn spirit_shade_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.spirit_shade_state_mut(guid) {
            s.delay_ms = 2500;
        }
        // `SetVisibility(VISIBILITY_OFF)` (`Reset`).
        self.set_visibility(guid, UnitVisibility::Off);
    }

    /// `spirit_shade_spell_hit_target`: dark offering lands -> despawn.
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

    /// `spirit_shade_update` . `EnterCombat`/
    /// `AttackedBy`/`AttackStart`/`EnterEvadeMode` are empty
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
        // `SetVisibility(VISIBILITY_ON)` on delay expiry (`UpdateAI`).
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
                    // `MoveFollow(lethon, 0, 0)`.
                    self.creature_move_follow(guid, lethon, 0.0, 0.0);
                }
            }
            None => self.despawn_creature_now(guid, 0),
        }
    }

    /// `shade_of_taerar_reset` (146-150; rolls in reset).
    pub(super) fn shade_of_taerar_reset(&mut self, guid: ObjectGuid) {
        let acid = self.rng.urand(10_000, 12_000);
        let cloud = self.rng.urand(8000, 15_000);
        if let Some(s) = self.shade_of_taerar_state_mut(guid) {
            s.acid_breath_timer_ms = acid;
            s.poison_cloud_timer_ms = cloud;
        }
    }

    /// `shade_of_taerar_update` (152-171; `<=`, pet base NOTE-9).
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

    /// `demented_druid_reset` (101-106; rolls in reset).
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

    /// `demented_druid_update` ( note `<` semantics).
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
                // Skips recast while the curse aura is present.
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

    /// `invader_reset` (170-178; all rolls run in reset).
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

    /// `invader_just_died`: feed the kill counter.
    pub(super) fn invader_just_died(&mut self, guid: ObjectGuid) {
        // Kill counter (`elemental_invasions.cpp:180-188`): only while the
        // element's invasion event runs; bumps its `VAR_*_KILLS` variable.
        let index = self.invader_state_mut(guid).map_or(99, |s| s.event_index);
        let (event, var) = match index {
            INVADER_EVENT_FIRE => (INVADER_GAME_EVENT_FIRE, INVADER_VAR_KILLS_FIRE),
            INVADER_EVENT_AIR => (INVADER_GAME_EVENT_AIR, INVADER_VAR_KILLS_AIR),
            INVADER_EVENT_EARTH => (INVADER_GAME_EVENT_EARTH, INVADER_VAR_KILLS_EARTH),
            INVADER_EVENT_WATER => (INVADER_GAME_EVENT_WATER, INVADER_VAR_KILLS_WATER),
            _ => return,
        };
        if !self.game_event_active(event) {
            return;
        }
        let kills = self.get_saved_variable(var, 0);
        self.set_saved_variable(var, kills + 1);
    }

    /// Distance helper for the `is_in_range(victim, 0.0, range)` gates.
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

    /// `invader_update` ( note `<` semantics throughout).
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

    /// Dreadsteed waypoint 1..4 (10-16; f32-truncated).
    fn jeevee_dreadsteed_point(point: u8) -> Option<(f32, f32, f32, f32, u32)> {
        match point {
            1 => Some((-27.7684, 812.4577, -29.5358, 6.2585, 4000)),
            2 => Some((-45.2935, 822.0467, -29.5357, 2.2116, 3000)),
            3 => Some((-44.0748, 802.9211, -29.5357, 4.3577, 3000)),
            4 => Some((-38.94, 812.85, -29.53, 4.8903, 4000)),
            _ => None,
        }
    }

    /// `jeevee_dreadsteed_reset` (43-48; ctor `SetWalk(true)` NOTE-5).
    pub(super) fn jeevee_dreadsteed_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.jeevee_dreadsteed_state_mut(guid) {
            s.wait_timer_ms = 3500;
            s.current_point = 0;
            s.waypoint_reached = true;
        }
    }

    /// `jeevee_dreadsteed_movement_inform`.
    pub(super) fn jeevee_dreadsteed_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // `set_facing_to(aJeeveeDreadsteedLocations[currentPoint].m_fO)`
        // per arm ; the Rust table carries the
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

    /// `jeevee_dreadsteed_update`: waypoint machine runs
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
                            // NOTE: the `MovePoint` passes
                            // `generatePath = true` ; the
                            // path-generation flag is unmodeled — the move
                            // itself is implemented above.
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

    /// `jeevee_dreadsteed_set_player` / `ShoutFreedom`:.
    /// Wired by the dreadsteed pedestal summon path (S19e,
    /// `dreadsteed_ritual.cpp:136-137`); the plain-method
    /// NO-DISPATCHER-YET note (NOTE-1) stays for the
    /// dispatcher-owned virtuals only.
    pub(crate) fn jeevee_dreadsteed_set_player(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if let Some(s) = self.jeevee_dreadsteed_state_mut(guid) {
            s.player_guid = Some(player);
        }
    }

    pub(crate) fn jeevee_dreadsteed_shout_freedom(&mut self, guid: ObjectGuid) {
        self.do_script_text(JEEVEE_SHOUT_FREEDOM, guid, None, -1);
    }

    /// Scholomance waypoint 1..13 (113-128; f32-truncated).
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

    /// `jeevee_scholomance_reset`: keeps course.
    #[allow(clippy::unused_self)]
    pub(super) fn jeevee_scholomance_reset(&mut self, _guid: ObjectGuid) {}

    /// `jeevee_scholomance_movement_inform`.
    pub(super) fn jeevee_scholomance_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // `set_facing_to(aJeeveeScholomanceLocations[currentPoint].m_fO)`: the Rust table is the table minus
        // the spawn row, so row `currentPoint` is Rust row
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
                // Point emote (`EMOTE_ONESHOT_ATTACKUNARMED` = 35,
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

    /// `jeevee_scholomance_update`.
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
                                // Run leg (scholomance waypoint 8).
                                self.set_walk(guid, false);
                            }
                            11 => {
                                // Walk leg (scholomance waypoint 11).
                                self.set_walk(guid, true);
                            }
                            12 => {
                                self.do_script_text(JEEVEE_SAY_SCHOLOMANCE_4, guid, None, -1);
                                // Waypoint credit (`npc_j_eevee.cpp:210-216`):
                                // the ritual player gets the 14500 kill credit.
                                if let Some(summoner) = self
                                    .jeevee_scholomance_state_mut(guid)
                                    .and_then(|s| s.player_guid)
                                {
                                    self.quest_kill_credit_one(
                                        summoner,
                                        guid,
                                        JEEVEE_QUEST_CREDIT_ENTRY,
                                    );
                                }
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
                    // Attack-emote repeats while waiting at points 2/7/12.
                    let point = self
                        .jeevee_scholomance_state_mut(guid)
                        .map_or(0, |s| s.current_point);
                    if point == 2 || point == 7 || point == 12 {
                        // Attack-emote repeat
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

    /// `chicken_reset` (71-77; faction/flag writes NOTE-5).
    pub(super) fn chicken_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.chicken_state_mut(guid) {
            s.reset_flag_timer_ms = 20_000;
        }
        // `set_faction_template_id(31)` (chicken faction).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 31);
        // Questgiver flag off (NOTE-5).
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            CHICKEN_UNIT_NPC_FLAG_QUESTGIVER,
        );
    }

    /// `chicken_just_respawned` + combat-stop.
    /// `just_respawned` HAS a live dispatcher; combat-stop does not (NOTE-1).
    pub(super) fn chicken_just_respawned(&mut self, guid: ObjectGuid) {
        self.chicken_reset(guid);
        // Recorded deviation: the `CritterAI::JustRespawned` base half has
        // no carrier (critter base classes are not modeled, NOTE-9); the
        // supported behavior is the reset above, which restores faction,
        // flags, and stand state.
    }

    /// `chicken_on_combat_stop`.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the combat-stop path (no dispatcher yet)
    fn chicken_on_combat_stop(&mut self, guid: ObjectGuid) {
        self.chicken_reset(guid);
    }

    /// `chicken_receive_emote`.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    /// `emote` mirrors emote ids (`TEXTEMOTE_CHICKEN`/`TEXTEMOTE_CHEER`
    /// values live in the shared text-emote table, NOTE-7).
    /// `chicken_receive_emote`.
    #[allow(dead_code)] // wired by the emote path (no dispatcher yet)
    fn chicken_receive_emote(&mut self, guid: ObjectGuid, player: ObjectGuid, emote: u32) {
        // Emote arms (1-in-30 cluck, plain cheer): flag +
        // faction + say ride the emote gates below; the
        // quest-status gates stay approximate (quest seam,
        // not modeled). Say ids from the lane NOTE-7 table.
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

    /// `chicken_update` ( critter base NOTE-9).
    pub(super) fn chicken_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Flag-gated reset.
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

    /// `doctor_reset`.
    pub(super) fn doctor_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.doctor_state_mut(guid) {
            s.player_guid = None;
            s.summon_timer_ms = 10_000;
            s.died_count = 0;
            s.saved_count = 0;
            s.patient_guids.clear();
        }
    }

    /// `doctor_begin_event` (354-362; quest-accept entry).
    pub(crate) fn doctor_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if let Some(s) = self.doctor_state_mut(guid) {
            s.player_guid = Some(player);
            s.summon_timer_ms = 10_000;
            s.summon_count = 0;
            s.died_count = 0;
            s.saved_count = 0;
        }
    }

    /// `doctor_end_event`.
    fn doctor_end_event(&mut self, guid: ObjectGuid, success: bool) {
        // Triage credit (`npcs_special.cpp:364-382`): the event player
        // completes whichever triage quest is incomplete (Alliance first),
        // or fails it when the event fails.
        if let Some(player) = self
            .doctor_state_mut(guid)
            .and_then(|s| s.player_guid)
            .filter(|p| self.players.contains_key(p))
        {
            let pos = self.unit_position(guid).unwrap_or_default();
            for quest in [TRIAGE_QUEST_A, TRIAGE_QUEST_H] {
                if self.player_quest_incomplete(player, quest) {
                    if success {
                        self.group_event_happens(player, quest, pos);
                    } else {
                        self.fail_quest(player, quest);
                    }
                    break;
                }
            }
        }
        let patients = self
            .doctor_state_mut(guid)
            .map(|s| std::mem::take(&mut s.patient_guids))
            .unwrap_or_default();
        for patient in patients {
            self.despawn_creature_now(patient, 0);
        }
        self.doctor_reset(guid);
    }

    /// `doctor_patient_died`.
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

    /// `doctor_patient_saved`.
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

    /// `doctor_free_bunk` (416-440): free bunk picker.
    /// Returns an index into the faction bunk table (0..7 alliance, 0..6 horde).
    #[allow(clippy::unnecessary_wraps)]
    fn doctor_free_bunk(&mut self, guid: ObjectGuid) -> Option<u32> {
        // Free-bunk picker (`npcs_special.cpp:416`): bunks
        // within 3D 1.0 of a tracked patient drop out; random
        // pick among the rest, `None` when full.
        let (alliance, patients) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Doctor(s)) => Some((s.is_alliance, s.patient_guids.clone())),
                _ => None,
            })
            .unwrap_or((true, Vec::new()));
        let top: u32 = if alliance { 7 } else { 6 };
        let mut free: Vec<u32> = (0..top).collect();
        for p in patients {
            let Some(pp) = self.unit_position(p) else {
                continue;
            };
            free.retain(|b| {
                Self::doctor_bunk(alliance, *b).is_none_or(|(x, y, z, _)| {
                    let dx = pp.x - x;
                    let dy = pp.y - y;
                    let dz = pp.z - z;
                    (dx * dx + dy * dy + dz * dz).sqrt() >= 1.0
                })
            });
            if free.is_empty() {
                return None;
            }
        }
        if free.is_empty() {
            return None;
        }
        let n = u32::try_from(free.len()).unwrap_or(1).saturating_sub(1);
        let idx = usize::try_from(self.rng.urand(0, n)).unwrap_or(0);
        free.get(idx).copied()
    }

    /// Alliance (7) / horde (6) patient bunks.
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

    /// `doctor_update` ( the tail `doctor_update` is the
    /// no-target default, so no drive is emitted).
    pub(super) fn doctor_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let player = self.doctor_state_mut(guid).and_then(|s| s.player_guid);
        let Some(player) = player else { return };
        let count = self.doctor_state_mut(guid).map_or(0, |s| s.summon_count);
        if count >= 21 {
            self.doctor_end_event(guid, true);
            return;
        }
        // Event player must stay within
        // `DEFAULT_VISIBILITY_DISTANCE` (100yd, 3D;
        // `npcs_special.cpp:443`).
        let near = match (self.unit_position(guid), self.unit_position(player)) {
            (Some(a), Some(b)) => crate::visibility::dist3d(a, b) <= 100.0,
            _ => false,
        };
        if !near {
            return;
        }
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
            // Soldier entry table
            // (12938/12936/12937 or 12923/12924/12925).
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
                    // PvP-flagged patient (triage).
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

    /// `patient_enter_evade`: evade only if saved.
    pub(super) fn patient_enter_evade(&mut self, guid: ObjectGuid) {
        let saved = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::InjuredPatient(s)) if s.is_saved),
        );
        if saved {
            self.enter_evade_mode(guid);
        }
    }

    /// `patient_reset`.
    pub(super) fn patient_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.patient_state_mut(guid) {
            s.doctor_guid = None;
        }
        // Flag/stand/health setup : `NOT_SELECTABLE`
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

    /// `patient_spell_hit` (267-317; triage spell 20804).
    pub(super) fn patient_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != TRIAGE_SPELL_TRIAGE || !self.unit_is_alive(guid) {
            return;
        }
        // Salve gate (`npcs_special.cpp:269-275`): player caster; only a
        // caster with an incomplete triage quest counts as a save.
        if !caster.is_player() {
            return;
        }
        if (self.player_quest_incomplete(caster, TRIAGE_QUEST_A)
            || self.player_quest_incomplete(caster, TRIAGE_QUEST_H))
            && let Some(doctor) = self.patient_state_mut(guid).and_then(|s| s.doctor_guid)
        {
            self.doctor_patient_saved(doctor, guid, caster);
        }
        // Flag/stand/walk writes + `MovePoint(0, run-to)`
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
        // Run-to by entry: 12923-12925 H, 12936-12938 A.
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

    /// `patient_update`: bleed-out clock.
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
            // Scripted collapse (`npcs_special.cpp:332-341`): clear combat,
            // mark unselectable + dead, then notify the doctor. This is the
            // scripted fake-death, not the kill flow (no corpse, loot, or
            // quest fan-out — the doctor despawns the body at event end).
            let _ = self.object_remove_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                TRIAGE_UNIT_FLAG_IN_COMBAT,
            );
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                TRIAGE_UNIT_FLAG_NOT_SELECTABLE,
            );
            if let Some(u) = self.unit_base_mut(guid) {
                u.death_state = mangos_entities::unit::DeathState::JustDied;
            }
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_DYNAMIC_FLAGS),
                TRIAGE_UNIT_DYNFLAG_DEAD,
            );
            if let Some(doctor) = self.patient_state_mut(guid).and_then(|s| s.doctor_guid) {
                self.doctor_patient_died(doctor, guid);
            }
        }
    }

    /// `tonk_mine_reset` (525-530; MLOS arming NOTE-5).
    pub(super) fn tonk_mine_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tonk_mine_state_mut(guid) {
            s.arm_timer_ms = 3000;
            s.armed = false;
        }
    }

    /// `tonk_mine_aggro` (empty).
    #[allow(clippy::unused_self)]
    pub(super) fn tonk_mine_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
    }

    /// `tonk_mine_move_in_line_of_sight`: steam-tonk proximity fuse.
    pub(super) fn tonk_mine_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let armed = self
            .ai
            .get(&guid)
            .is_some_and(|ai| matches!(&ai.script, Some(CreatureScriptAi::TonkMine(s)) if s.armed));
        if !armed {
            return;
        }
        // Entry gate (`npcs_special.cpp:539`): only the steam tonk trips
        // the mine.
        if self.object_entry(who).unwrap_or(0) != TONK_NPC_STEAM_TONK {
            return;
        }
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

    /// `tonk_mine_update`: arming timer only, no drive.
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

    /// `tonk_mortar_reset` + `UpdateAI`.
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
        // Is a raw `CastSpell` (no CAST_OK gate).
        self.do_cast_spell_if_can(guid, TONK_SPELL_MORTAR_EXPLOSION, CastTarget::SelfCast);
        if let Some(s) = self.tonk_mortar_state_mut(guid) {
            s.explosion_timer_ms = 5000;
            s.exploded = true;
        }
    }

    /// `steam_tonk_reset` + `UpdateAI`.
    /// `Aggro`/`MoveInLineOfSight`/`AttackStart`/`EnterCombat` are empty in the
    /// (only `attack_start` is emitted for the chase-sync replacement).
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
            // Unpossessed check (`npcs_special.cpp:618-622`): an
            // uncharmed tonk destroys itself with a lethal self-hit.
            if self.unit_charmer_guid(guid).is_empty() {
                let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
                self.deal_damage(guid, guid, max, false);
            }
        }
    }

    /// `GetCharmerGuid` read through the stored `UNIT_FIELD_CHARMEDBY`
    /// value (same backing read the visibility viewer resolve uses).
    fn unit_charmer_guid(&self, guid: ObjectGuid) -> ObjectGuid {
        self.unit_base(guid).map_or(ObjectGuid::EMPTY, |u| {
            u.world
                .object
                .values()
                .get_guid(offsets::UNIT_FIELD_CHARMEDBY)
        })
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

    /// `felhounds_reset` (648; roll in reset) + `UpdateAI`.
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
            // Mana-burn gate: victim must be a mana user
            // (`POWER_MANA` is 0).
            if let Some(victim) = self.unit_victim(guid)
                && self.unit_power_type(victim) == 0
            {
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

    /// `DamageTaken`:: fury riposte (`CF_TRIGGERED` NOTE-8).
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

    /// `dragonling_reset` (772-776; breath roll in reset).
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

    /// `emerald_whelp_reset` + `UpdatePetAI`.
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

    /// `npc_cannonball_runnerAI`:. STATELESS: empty `AttackStart`/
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
        // Map-scan acquisition (`npcs_special.cpp:877`):
        // random unfriendly in 40yd, front arc, no
        // valid-target screen.
        if self.bot_casting_spell(guid).is_none() {
            if let Some(target) =
                self.select_random_unfriendly_screened(guid, None, 40.0, false, true)
            {
                self.do_cast_spell_if_can(guid, PET_SPELL_CANNON_FIRE, CastTarget::Unit(target));
            }
        }
    }

    /// `cleaner_reset` (899-903; triggered immunity NOTE-8).
    pub(super) fn cleaner_reset(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, CLEANER_SPELL_IMMUNITY, CastTarget::SelfCast);
        if let Some(s) = self.cleaner_state_mut(guid) {
            s.despawn_timer_ms = 3000;
        }
    }

    /// `cleaner_aggro`.
    pub(super) fn cleaner_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(CLEANER_SAY_AGGRO, guid, None, -1);
    }

    /// `cleaner_enter_evade` pre-base: evade + despawn.
    pub(super) fn cleaner_enter_evade(&mut self, guid: ObjectGuid) {
        self.despawn_creature_now(guid, 0);
    }

    /// `cleaner_update`.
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
            // Despawns when the threat list is empty.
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

    /// `firework_reset` (empty) + `ResetCreature` fold
    /// + `IsUsable` (1009-1021; entry -> table index).
    pub(super) fn firework_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.firework_state_mut(guid) {
            s.exists = false;
            s.is_lucky = false;
            s.done = false;
            s.index = 0;
            s.fortune_timer_ms = None;
        }
        // `IsUsable` (`npcs_special.cpp:991+1009-1021`): the ctor runs it
        // against the spawn entry, which is readable here — no bind re-run.
        let entry = self.creatures.get(&guid).map_or(0, |c| c.info.entry);
        self.firework_is_usable(guid, entry);
    }

    /// `firework_is_usable` for a known entry.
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

    /// `firework_update`: the show arm plus the lucky-rocket fortune timer.
    pub(super) fn firework_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Fortune timer (`npcs_special.cpp:1122-1126`): the 3 s delayed
        // lunar-fortune cast rides AI state — the scripted lambda-event
        // queue has no carrier here.
        let fortune_due = {
            let Some(s) = self.firework_state_mut(guid) else {
                return;
            };
            match s.fortune_timer_ms {
                None => false,
                Some(left) if left <= diff_ms => {
                    s.fortune_timer_ms = None;
                    true
                }
                Some(left) => {
                    s.fortune_timer_ms = Some(left - diff_ms);
                    false
                }
            }
        };
        if fortune_due {
            self.do_cast_spell_if_can(guid, FIREWORK_SPELL_LUNAR_FORTUNE, CastTarget::SelfCast);
        }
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
        // `NearTeleportTo` hops (`npcs_special.cpp:1051-1125`, large vs
        // small cluster tables) interleaved with the triggered
        // `CastSpell`s in oracle order; non-cluster rockets hop once.
        if FIREWORK_CLUSTER[index] {
            let hops = if FIREWORK_LARGE[index] {
                FIREWORK_HOPS_LARGE
            } else {
                FIREWORK_HOPS_SMALL
            };
            for (i, hop) in hops.iter().enumerate() {
                self.teleport_creature_in_map(
                    guid,
                    Position::new(pos.x + hop.0, pos.y + hop.1, pos.z + hop.2, 0.0),
                );
                self.do_cast_spell_if_can(guid, FIREWORK_SPELLS[index][i], CastTarget::SelfCast);
            }
        } else {
            // Non-cluster rockets are always z + 3.0 (`:1127`).
            self.teleport_creature_in_map(guid, Position::new(pos.x, pos.y, pos.z + 3.0, 0.0));
            self.do_cast_spell_if_can(guid, FIREWORK_SPELLS[index][0], CastTarget::SelfCast);
        }
        // Lucky-rocket follow-up (`npcs_special.cpp:1122-1126`): the fortune
        // cast lands 3 s later through the AI timer armed below.
        if lucky {
            if let Some(s) = self.firework_state_mut(guid) {
                s.fortune_timer_ms = Some(3000);
            }
        }
        // Summoner credit (`npcs_special.cpp:1128-1133`): a temporary
        // summon's player summoner gets the marker kill credit
        // (`KilledMonster` folds into `KilledMonsterCredit`, `Player.cpp`).
        if let Some(summoner) = self
            .summons
            .get(&guid)
            .map(|st| st.summoner)
            .filter(|p| p.is_player() && self.players.contains_key(p))
        {
            let marker = if FIREWORK_CLUSTER[index] {
                FIREWORK_NPC_CLUSTER_CREDIT
            } else {
                FIREWORK_NPC_CREDIT
            };
            self.quest_kill_credit_one(summoner, guid, marker);
        }
        // Recorded deviation: the Omen-launcher proximity hook
        // (`npcs_special.cpp:1135-1136`, `OnFireworkLaunch`) is owned by the
        // kal_zones Omen lane (firework counter + `MINIONS_OF_OMEN` start +
        // Omen summon); this lane keeps the launcher GO entry above as the
        // documented trigger point but advances no Omen state here.
        let _ = (
            pos,
            FIREWORK_GO_OMEN_CLUSTER_LAUNCHER,
            FIREWORK_OMEN_PROXIMITY,
        );
        if let Some(s) = self.firework_state_mut(guid) {
            s.done = true;
        }
    }

    /// `summon_possessed_reset` (empty) + `JustDied`.
    /// STATELESS (no state struct; no accessor).
    #[allow(clippy::unused_self)]
    pub(super) fn summon_possessed_reset(&mut self, _guid: ObjectGuid) {}

    pub(super) fn summon_possessed_just_died(&mut self, guid: ObjectGuid) {
        // Possession cleanup (`npcs_special.cpp:1154-1166`): the charming
        // player's aura from the creating spell is removed.
        let charmer = self.unit_charmer_guid(guid);
        if !charmer.is_player() || !self.players.contains_key(&charmer) {
            return;
        }
        let spell = self.unit_value_u32(guid, offsets::UNIT_CREATED_BY_SPELL);
        if spell != 0 {
            self.cancel_aura(charmer, spell);
        }
    }

    /// `riggle_reset` (empty; ctor day-reset NOTE-6) + `UpdateAI`.
    pub(super) fn riggle_reset(&mut self, guid: ObjectGuid) {
        // Ctor day-reset (`npcs_special.cpp:1189-1200`): a win older than a
        // day re-arms the announcement cycle. `QuestRewarded` (8193) is
        // owned by the quest/gossip lane (NOTE-10), not this check.
        let prev = self.get_saved_variable(RIGGLE_VAR_PREV_WIN_TIME, 0);
        if self.now_unix.saturating_sub(u64::from(prev)) > RIGGLE_WIN_STALE_SECS {
            self.set_saved_variable(RIGGLE_VAR_ANNOUNCE_BEGIN, 1);
            self.set_saved_variable(RIGGLE_VAR_ANNOUNCE_DESPAN, 0);
            self.set_saved_variable(RIGGLE_VAR_HAS_WINNER, 0);
        }
        let _ = guid;
    }

    /// `riggle_check_tournament`.
    fn riggle_check_tournament(&mut self, guid: ObjectGuid) {
        // Tournament state (`npcs_special.cpp:1206-1235`): while the event
        // runs with no winner, Riggle is a quest giver and yells the begin
        // call once; after the event (or with a winner) the flag drops and
        // the over call yells once pools despawn.
        if self.game_event_active(RIGGLE_EVENT_TOURNAMENT)
            && self.get_saved_variable(RIGGLE_VAR_HAS_WINNER, 0) == 0
        {
            if self.creature_npc_flags(guid) & RIGGLE_UNIT_NPC_FLAG_QUESTGIVER == 0 {
                let _ = self.object_add_flag(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    RIGGLE_UNIT_NPC_FLAG_QUESTGIVER,
                );
            }
            if self.get_saved_variable(RIGGLE_VAR_ANNOUNCE_BEGIN, 0) != 0 {
                self.do_script_text(RIGGLE_YELL_BEGIN, guid, None, SI_CHAT_ZONE_YELL);
                self.set_saved_variable(RIGGLE_VAR_ANNOUNCE_BEGIN, 0);
                self.set_saved_variable(RIGGLE_VAR_ANNOUNCE_DESPAN, 1);
            }
        } else {
            if self.creature_npc_flags(guid) & RIGGLE_UNIT_NPC_FLAG_QUESTGIVER != 0 {
                let _ = self.object_remove_flag(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    RIGGLE_UNIT_NPC_FLAG_QUESTGIVER,
                );
            }
            if !self.game_event_active(RIGGLE_EVENT_TOURNAMENT)
                && self.get_saved_variable(RIGGLE_VAR_ANNOUNCE_DESPAN, 0) != 0
            {
                self.do_script_text(RIGGLE_YELL_OVER, guid, None, SI_CHAT_ZONE_YELL);
                self.set_saved_variable(RIGGLE_VAR_ANNOUNCE_DESPAN, 0);
            }
        }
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

    /// `target_dummy_reset` (1337; combat-movement flag) + ctor NOTE-4/5.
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

    /// Empty `Aggro`/`AttackStart`/`EnterEvadeMode`:.
    #[allow(clippy::unused_self)]
    pub(super) fn target_dummy_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    /// `target_dummy_update`: corpse on expiry.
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
            // `combat_stop` + `DoKillUnit(self)` leaves a corpse).
            // `CombatStop` is implemented; the self-kill needs a
            // damage/death helper — named remainder, owned by the
            // combat/damage seam.
            self.combat_stop(guid, false);
            if let Some(s) = self.target_dummy_state_mut(guid) {
                s.active = false;
            }
        }
    }

    /// `shahram_reset` (empty) + `DespawnShahram` (1480; pet unsummon NEEDS).
    #[allow(clippy::unused_self)]
    pub(super) fn shahram_reset(&mut self, _guid: ObjectGuid) {}

    fn shahram_despawn(&mut self, guid: ObjectGuid) {
        // `DespawnShahram` (`npcs_special.cpp:1481`): the pet unsummons
        // deleted; anything not pet-tracked falls back to despawn.
        if self.pets.contains_key(&guid) {
            self.unsummon_pet(guid, crate::pets::PET_SAVE_AS_DELETED_MODE);
        } else {
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `shahram_update`: pet-base arm (1408-1467; pet base first, NOTE-9)
    /// folded with the update arm (1470-1478; the 10s hard cap runs first).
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
                // Nulls the pick when no victim is in 10.0.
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

    /// `land_mine_reset` (1515-1519; MLOS arming NOTE-5).
    pub(super) fn land_mine_reset(&mut self, guid: ObjectGuid) {
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
    }

    /// `MoveInLineOfSight`:: hostile within 5.0 trips the fuse.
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
        // Only hostiles trip the mine.
        if near && Self::is_hostile_pair(who, guid) {
            if let Some(s) = self.land_mine_state_mut(guid) {
                s.detonation = true;
            }
        }
    }

    /// `land_mine_update`.
    pub(super) fn land_mine_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Self-despawn clock.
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
        // Detonation arm.
        let (detonation, despawn) =
            self.ai
                .get(&guid)
                .map_or((false, true), |ai| match &ai.script {
                    Some(CreatureScriptAi::GoblinLandMine(s)) => (s.detonation, s.despawn),
                    _ => (false, true),
                });
        if detonation && !despawn {
            // `DoStartNoMovement(GetVictim())` (`ScriptedAI.cpp:63-70`,
            // `npcs_special.cpp:1558`): null-victim no-op, else
            // `MoveIdle` + `StopMoving`.
            if self.unit_victim(guid).is_some() {
                self.creature_move_idle(guid);
            }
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
                // Is a raw `CastSpell` (no CAST_OK gate).
                self.do_cast_spell_if_can(guid, GLM_SPELL_DETONATION, CastTarget::SelfCast);
                if let Some(s) = self.land_mine_state_mut(guid) {
                    s.despawn = true;
                    s.despawn_timer_ms = 500;
                    s.detonation = false;
                }
            }
        }
        // Despawn arm.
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
                // Owner-guardian removal + remove-from-world, no corpse
                // (`npcs_special.cpp:1578-1587`): a pet-tracked mine
                // unsummons deleted (the guardian row included); otherwise a
                // plain despawn drops the summons link either way.
                if self.pets.contains_key(&guid) {
                    self.unsummon_pet(guid, crate::pets::PET_SAVE_AS_DELETED_MODE);
                } else {
                    self.despawn_creature_now(guid, 0);
                }
            }
        }
    }

    /// `sickly_reset` fold (1624-1629; `Reset` is empty,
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

    /// `sickly_spell_hit`:: salve turns the critter.
    pub(super) fn sickly_spell_hit(&mut self, guid: ObjectGuid, caster: ObjectGuid, spell_id: u32) {
        if spell_id != SICKLY_SPELL_APPLY_SALVE {
            // Recorded deviation: the `CritterAI::SpellHit` base half has no
            // carrier (critter base classes are not modeled, NOTE-9).
            return;
        }
        let hit = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::SicklyCritter(s)) if s.is_hit),
        );
        if hit {
            return;
        }
        // Salve cure (`npcs_special.cpp:1635-1651`): a player caster on a
        // sick deer/gazelle; the cure records the player's team.
        if !caster.is_player() || !self.players.contains_key(&caster) {
            return;
        }
        let entry = self.object_entry(guid).unwrap_or(0);
        if entry != SICKLY_NPC_DEER && entry != SICKLY_NPC_GAZELLE {
            return;
        }
        let team = match self.player_team_of(caster) {
            Some(mangos_entities::unit::Team::Horde) => 1,
            _ => 0,
        };
        if let Some(s) = self.sickly_state_mut(guid) {
            s.player_guid = Some(caster);
            s.team = team;
            s.modify = true;
            s.is_hit = true;
        }
        // Recorded deviation (`npcs_special.cpp:1650`): `MoveFleeing(player)`
        // has no from-arbitrary-unit starter (`do_flee` flees from the current
        // victim only); the supported behavior keeps the 10 s despawn and
        // drops the flee, which the update cure does not depend on.
        // `ForcedDespawn(10 * IN_MILLISECONDS)` (`npcs_special.cpp:1652`):
        // despawn after 10 s on the normal respawn delay.
        let respawn = self.creature_respawn_delay(guid);
        self.despawn_creature_after(guid, 10_000, respawn);
    }

    /// `sickly_update` ( critter base NOTE-9).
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
                // Cure (`npcs_special.cpp:1657-1675`): entry + model by team
                // (`SetEntry` is the field write; the aura clear below is
                // the `RemoveAurasDueToSpell` arm). Recorded deviation S19g:
                // the `RewardPlayerAndGroupAtCast` salve credit rides the
                // cast-credit seam (same tail as the goober lane),
                // which this lane does not own; the supported behavior is the
                // visual cure.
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

    /// `bomb_dispenser_reset` (empty) + `ResetCreature` fold
    /// (1726-1732; passive aura) + `JustDied`: + `UpdateAI`:.
    pub(super) fn bomb_dispenser_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.bomb_dispenser_state_mut(guid) {
            s.exploded = false;
            s.alive_timer_ms = 60_000;
        }
        self.do_cast_spell_if_can(guid, BOMBDISP_SPELL_PASSIVE, CastTarget::SelfCast);
    }

    pub(super) fn bomb_dispenser_just_died(&mut self, guid: ObjectGuid) {
        // `Pet::DelayedUnsummon(5000, PET_SAVE_AS_DELETED)`
        // (`Pet.cpp:1118`, `npcs_special.cpp:1737`) via the S6
        // delayed-unsummon drain.
        self.delayed_unsummon_pet(guid, 5_000, crate::pets::PET_SAVE_AS_DELETED_MODE);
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
            // Is a raw `CastSpell` (no CAST_OK gate).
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

    pub(super) fn explosive_sheep_just_died(&mut self, guid: ObjectGuid) {
        // `Pet::DelayedUnsummon(5000, PET_SAVE_AS_DELETED)`
        // (`Pet.cpp:1118`, `npcs_special.cpp:1798`) via the S6
        // delayed-unsummon drain.
        self.delayed_unsummon_pet(guid, 5_000, crate::pets::PET_SAVE_AS_DELETED_MODE);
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

    /// `kwee_reset` (empty; ctor event/flag work NOTE-4/5).
    pub(super) fn kwee_reset(&mut self, guid: ObjectGuid) {
        // Ctor gate (`npcs_special.cpp:1864-1870`): without the Love event
        // Kwee is winner-summoned and loses the quest-giver flag. The vote
        // read recomputes on demand (`kwee_winning`); no state is stored.
        if !self.game_event_active(KWEE_EVENT_LOVE) {
            let _ = self.object_remove_flag(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                KWEE_UNIT_NPC_FLAG_QUESTGIVER,
            );
        }
    }

    /// Kwee vote read (`npcs_special.cpp:1878-1909`): the winning faction
    /// var plus the winning city zone from the `VAR_KWEE_*` counters;
    /// `(0, 0)` while no votes are in.
    fn kwee_winning(&self) -> (u32, u32) {
        let horde = self.get_saved_variable(KWEE_VAR_HORDE, 0);
        let alliance = self.get_saved_variable(KWEE_VAR_ALLIANCE, 0);
        let (winning_faction, first_boss) = match horde.cmp(&alliance) {
            std::cmp::Ordering::Greater => (KWEE_VAR_HORDE, KWEE_VAR_THRALL),
            std::cmp::Ordering::Less => (KWEE_VAR_ALLIANCE, KWEE_VAR_BOLVAR),
            std::cmp::Ordering::Equal => return (0, 0),
        };
        let mut winning_zone = 0;
        let mut count = 0;
        for offset in 0..3 {
            let var = first_boss + offset;
            let saved = self.get_saved_variable(var, 0);
            if saved > count {
                count = saved;
                winning_zone = KWEE_CITY_ZONES[(var - KWEE_VAR_THRALL) as usize];
            }
        }
        (winning_faction, winning_zone)
    }

    /// `kwee_reset_variables`.
    #[allow(dead_code)] // wired by the remove path (no dispatcher yet)
    fn kwee_reset_variables(&mut self) {
        // Vote reset + winner-event shutdown
        // (`npcs_special.cpp:1911-1925`; the oracle stops before 115).
        for var in KWEE_VAR_THRALL..=KWEE_VAR_HORDE {
            if self.get_saved_variable(var, 0) != 0 {
                self.set_saved_variable(var, 0);
            }
        }
        for event in KWEE_EVENT_WINNER_FIRST..KWEE_EVENT_WINNER_LAST {
            self.apply_script_game_event(event, false);
        }
    }

    /// `kwee_on_remove_from_world`.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the remove path (no dispatcher yet)
    fn kwee_on_remove_from_world(&mut self, guid: ObjectGuid) {
        // Winner handoff (`npcs_special.cpp:1927-1975`): a flagless Kwee
        // resets the vote for next year; a flagged Kwee in the winning zone
        // starts that city's winner event.
        let (_faction, winning_zone) = self.kwee_winning();
        if self.creature_npc_flags(guid) & KWEE_UNIT_NPC_FLAG_QUESTGIVER == 0 {
            self.kwee_reset_variables();
            return;
        }
        let zone = self
            .unit_position(guid)
            .map_or(0, |pos| self.zone_and_area_id(pos).0);
        if zone != winning_zone || winning_zone == 0 {
            return;
        }
        if let Some(event) = kwee_winner_event(zone) {
            self.apply_script_game_event(event, true);
        }
    }

    /// `kwee_receive_emote` (1978-1985; kiss -> smitten).
    /// Recorded deviation (S19f; JEF-290: unlisted virtual, no dispatcher
    /// arm; wired by the emote path, `TEXTEMOTE_KISS` value NOTE-7).
    #[allow(dead_code)] // wired by the emote path (no dispatcher yet)
    fn kwee_receive_emote(&mut self, guid: ObjectGuid, player: ObjectGuid, emote: u32) {
        // Kiss reply (`npcs_special.cpp:1978-1985`): the kissed player gets
        // smitten, cast by Kwee.
        if emote != KWEE_TEXTEMOTE_KISS {
            return;
        }
        if !player.is_player() || !self.players.contains_key(&player) {
            return;
        }
        self.do_cast_spell_if_can(guid, KWEE_SPELL_SMITTEN, CastTarget::Unit(player));
    }

    /// `jubjub_reset` + `SpellHit`.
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

    /// `jubjub_movement_inform` (2063-2071; point 1, mug guzzle).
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

    /// `jubjub_update` ( pet base NOTE-9).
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
                // Mug pickup (`npcs_special.cpp:2080-2085`): the nearest mug
                // within 1.0 leaves the world. The despawn subsumes the
                // `SetLootState(GO_JUST_DEACTIVATED)` + remove-list pair
                // (loot-state tracking stays with the GO lane).
                if let Some(pos) = self.unit_position(guid)
                    && let Some(mug) = self.nearest_gameobject_by_entry(JUBJUB_OBJECT_MUG, pos, 1.0)
                {
                    self.despawn_gameobject_now(mug);
                }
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

    /// `mouth_reset` (empty; ctor schedules the yell -> reset, NOTE-4).
    pub(super) fn mouth_reset(&mut self, guid: ObjectGuid) {
        let next = self.rng.urand(150_000, 3_600_000);
        if let Some(s) = self.mouth_state_mut(guid) {
            s.yell_timer_ms = next;
        }
    }

    /// `mouth_on_script_event`: zone-start/stop fanfare.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the world-script event bus (no dispatcher yet)
    fn mouth_on_script_event(&mut self, guid: ObjectGuid, event: u32) {
        // Zone fanfare (`scourge_invasion.cpp:294-315`): yells fire through
        // the zone-yell path and the stop arm removes the mouth. Recorded
        // deviations: `ChangeZoneEventStatus` has no zone-script carrier,
        // and scripted `SetWeather` overrides have no weather seam (ambient
        // weather is untouched) — storm/rain staging is not modeled.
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

    /// `mouth_update`: the single `EVENT_MOUTH_OF_KELTHUZAD_YELL`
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

    /// `necropolis_spell_hit`. STATELESS (no state struct).
    /// Active/visibility setup at spawn is NOTE-5.
    pub(super) fn necropolis_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        // Communique latch (`scourge_invasion.cpp:348-356`): the proxy's
        // communique raises the timer aura once; repeats are ignored while
        // it is held. (`TO_PROXIES` has no emitter in the oracle — the proxy
        // arm below answers it when DB scripts inject it.)
        if spell_id != SI_SPELL_COMMUNIQUE_PROXY_TO_NECROPOLIS {
            return;
        }
        if self.unit_has_aura(guid, SI_SPELL_COMMUNIQUE_TIMER_NECROPOLIS) {
            return;
        }
        self.apply_aura_by_id(guid, SI_SPELL_COMMUNIQUE_TIMER_NECROPOLIS, guid);
    }

    /// `necropolis_health_reset` (empty).
    #[allow(clippy::unused_self)]
    pub(super) fn necropolis_health_reset(&mut self, _guid: ObjectGuid) {}

    /// `necropolis_health_spell_hit`.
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
                // Zap kill (`scourge_invasion.cpp:382-387`, `3 = death`):
                // the third zap kills the health anchor outright, which
                // drives the death handshake below.
                if let Some(s) = self.necropolis_health_state_mut(guid) {
                    s.zapped += 1;
                }
                let zapped = self
                    .necropolis_health_state_mut(guid)
                    .map_or(0, |s| s.zapped);
                if zapped >= 3 {
                    self.kill_unit(guid, None);
                }
            }
            _ => {}
        }
    }

    /// `necropolis_health_just_died`.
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
        // Zone kill-counter (`scourge_invasion.cpp:393-418`): the zone's
        // `VARIABLE_SI_*_REMAINING` saved variable drops by one, floored at
        // zero. (Zone ids are the oracle `ZONEID_*` values.)
        let zone = self
            .unit_position(guid)
            .map_or(0, |pos| self.zone_and_area_id(pos).0);
        let var = match zone {
            SI_ZONE_TANARIS => Some(SI_VAR_TANARIS_REMAINING),
            SI_ZONE_BLASTED_LANDS => Some(SI_VAR_BLASTED_LANDS_REMAINING),
            SI_ZONE_EPL => Some(SI_VAR_EPL_REMAINING),
            SI_ZONE_BURNING_STEPPES => Some(SI_VAR_BURNING_STEPPES_REMAINING),
            SI_ZONE_WINTERSPRING => Some(SI_VAR_WINTERSPRING_REMAINING),
            SI_ZONE_AZSHARA => Some(SI_VAR_AZSHARA_REMAINING),
            _ => None,
        };
        if let Some(var) = var {
            let remaining = self.get_saved_variable(var, 0);
            if remaining > 0 {
                self.set_saved_variable(var, remaining - 1);
            }
        }
    }

    /// `necropolis_health_spell_hit_target`: necropolis answers death.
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
        // Death handshake (`scourge_invasion.cpp:421-428`): the answering
        // necropolis sheds its GO ring, then both creatures leave the world.
        if self.object_entry(target).unwrap_or(0) != SI_NPC_NECROPOLIS {
            return;
        }
        let center = self.unit_position(target).unwrap_or_default();
        let mut dead_ring: Vec<ObjectGuid> = Vec::new();
        for (go, info) in &self.gameobjects {
            if !SI_GOBJ_NECROPOLIS_ALL.contains(&info.info.id) {
                continue;
            }
            let near = self
                .object_position(*go)
                .is_some_and(|pos| crate::visibility::dist3d(center, pos) <= SI_GO_DESPAWN_RADIUS);
            if near {
                dead_ring.push(*go);
            }
        }
        for go in dead_ring {
            self.despawn_gameobject_now(go);
        }
        self.despawn_creature_now(target, 0);
        self.despawn_creature_now(guid, 0);
    }

    /// `necropolis_proxy_spell_hit`. STATELESS.
    pub(super) fn necropolis_proxy_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        match spell_id {
            SI_SPELL_COMMUNIQUE_NECROPOLIS_TO_PROXIES => {
                // (`scourge_invasion.cpp:454-455`): the necropolis ping
                // fans out through the relay, not back to the necropolis.
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_PROXY_TO_RELAY,
                    CastTarget::SelfCast,
                );
            }
            SI_SPELL_COMMUNIQUE_RELAY_TO_PROXY => {
                // (`scourge_invasion.cpp:457-458`): the relay ping answers
                // the necropolis, it does not loop back to the relay.
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_PROXY_TO_NECROPOLIS,
                    CastTarget::SelfCast,
                );
            }
            SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH => {
                // Nearest necropolis-health within 200 relays the death
                // communique (`scourge_invasion.cpp:460-463`).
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
                    .filter(|(_, d)| *d <= 200.0 * 200.0)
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

    /// `necropolis_proxy_spell_hit_target`.
    pub(super) fn necropolis_proxy_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        _target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH {
            // Recorded deviation (`scourge_invasion.cpp:467-472`):
            // `RemoveFromWorld` is an immediate despawn here (no corpse, no
            // respawn) — the supported behavior once the death communique
            // lands.
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `necropolis_relay_spell_hit` (`scourge_invasion.cpp:497-505`).
    pub(super) fn necropolis_relay_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        match spell_id {
            SI_SPELL_COMMUNIQUE_PROXY_TO_RELAY => {
                // The proxy ping fans out to the camp, it does not echo
                // back to the proxy.
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_RELAY_TO_CAMP,
                    CastTarget::SelfCast,
                );
            }
            SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY => {
                // The camp ping answers through the proxy, not the camp.
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_RELAY_TO_PROXY,
                    CastTarget::SelfCast,
                );
            }
            SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH => {
                // Death forward (`:503-505`): the nearest proxy within 200
                // carries the death communique onward; without one in range
                // the relay stays silent.
                let me = self.unit_position(guid).unwrap_or_default();
                let proxy = self
                    .creatures
                    .values()
                    .filter(|c| c.info.entry == SI_NPC_NECROPOLIS_PROXY && c.unit.is_alive())
                    .map(|c| {
                        let p = c.unit.world.position();
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        (c.unit.guid(), dx * dx + dy * dy)
                    })
                    .filter(|(_, d)| *d <= 200.0 * 200.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(g, _)| g);
                if let Some(proxy) = proxy {
                    self.do_cast_spell_if_can(
                        guid,
                        SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH,
                        CastTarget::Unit(proxy),
                    );
                }
            }
            _ => {}
        }
    }

    /// `necropolis_relay_spell_hit_target`.
    pub(super) fn necropolis_relay_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        _target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH {
            // Recorded deviation (`scourge_invasion.cpp:510-515`):
            // `RemoveFromWorld` is an immediate despawn here (no corpse, no
            // respawn) — the supported behavior once the death communique
            // lands.
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `GetFindersAmount` (`scourge_invasion.cpp:241-250`): finders within
    /// 60.0 of the shard, nearest first.
    fn si_finders_near(&self, guid: ObjectGuid) -> Vec<ObjectGuid> {
        let center = self.unit_position(guid).unwrap_or_default();
        let mut out =
            self.creatures_with_entry_in_radius(SI_NPC_FINDER, center, SI_FINDER_SCAN_RADIUS);
        out.sort_by(|a, b| {
            let da = self.unit_position(*a).map_or(f32::MAX, |p| {
                let dx = p.x - center.x;
                let dy = p.y - center.y;
                dx * dx + dy * dy
            });
            let db = self.unit_position(*b).map_or(f32::MAX, |p| {
                let dx = p.x - center.x;
                let dy = p.y - center.y;
                dx * dx + dy * dy
            });
            da.total_cmp(&db)
        });
        out
    }

    /// `HasMinion` (`scourge_invasion.cpp:204-216`): alive camp minions
    /// within `ATTACK_DISTANCE` (5.0; the oracle ignores its range param too).
    fn si_minions_near(&self, guid: ObjectGuid) -> u32 {
        let center = self.unit_position(guid).unwrap_or_default();
        let mut count = 0;
        for entry in SI_MINION_ENTRIES {
            for minion in self.creatures_with_entry_in_radius(entry, center, SI_GO_DESPAWN_RADIUS) {
                if self.unit_is_alive(minion) {
                    count += 1;
                }
            }
        }
        count
    }

    /// `DespawnCultists` (`scourge_invasion.cpp:180-190`): engineers within
    /// `INSPECT_DISTANCE` (10.0) despawn.
    fn si_despawn_cultists(&mut self, guid: ObjectGuid) {
        let center = self.unit_position(guid).unwrap_or_default();
        let cultists = self.creatures_with_entry_in_radius(
            SI_NPC_CULTIST_ENGINEER,
            center,
            SI_CULTIST_RING_RADIUS,
        );
        for cultist in cultists {
            self.despawn_creature_now(cultist, 0);
        }
    }

    /// `DespawnShadowsOfDoom` (`scourge_invasion.cpp:192-200`): shadows
    /// within 200.0 that are alive and out of combat despawn.
    fn si_despawn_shadows(&mut self, guid: ObjectGuid) {
        let center = self.unit_position(guid).unwrap_or_default();
        let shadows = self.creatures_with_entry_in_radius(
            SI_NPC_SHADOW_OF_DOOM,
            center,
            SI_SHADOW_SCAN_RADIUS,
        );
        for shadow in shadows {
            let fighting = self.unit_victim(shadow).is_some()
                || !self.threat_targets_sorted(shadow).is_empty();
            if self.unit_is_alive(shadow) && !fighting {
                self.despawn_creature_now(shadow, 0);
            }
        }
    }

    /// Camp pick (`scourge_invasion.cpp:586-597`): what the last `CHOOSE`
    /// cast stored, or 0 while the shard is camp-less.
    fn si_camp_type_of(&self, guid: ObjectGuid) -> u32 {
        self.ai.get(&guid).map_or(0, |ai| match &ai.script {
            Some(CreatureScriptAi::NecroticShard(s)) => s.camp_type,
            _ => 0,
        })
    }

    /// `DespawnEventDoodads` (`scourge_invasion.cpp:127-141`): the event
    /// doodad GOs within 60.0 plus nearby finders leave the world.
    fn si_despawn_event_doodads(&mut self, guid: ObjectGuid) {
        let mut dead_ring: Vec<ObjectGuid> = Vec::new();
        for entry in SI_GOBJ_EVENT_DOODADS {
            dead_ring.extend(self.gameobjects_with_entry_in_radius(
                guid,
                entry,
                SI_FINDER_SCAN_RADIUS,
            ));
        }
        for go in dead_ring {
            self.despawn_gameobject_now(go);
        }
        for finder in self.si_finders_near(guid) {
            self.despawn_creature_now(finder, 0);
        }
    }

    /// `SummonCultists` (`scourge_invasion.cpp:154-178`): the shield GOs
    /// within `INSPECT_DISTANCE` (10.0) fall, then the nearest summon
    /// circle anchors four fresh engineers that start channeling through
    /// the 16230 script event.
    #[allow(clippy::cast_precision_loss)] // ring counter runs 0..4: exact
    fn si_summon_cultists(&mut self, guid: ObjectGuid) {
        let shields = self.gameobjects_with_entry_in_radius(
            guid,
            SI_GOBJ_SUMMONER_SHIELD,
            SI_CULTIST_RING_RADIUS,
        );
        for shield in shields {
            self.despawn_gameobject_now(shield);
        }
        let Some(center) = self.unit_position(guid) else {
            return;
        };
        let Some(circle) = self.nearest_gameobject_by_entry(
            SI_GOBJ_SUMMON_CIRCLE,
            center,
            crate::state::CONTACT_DISTANCE,
        ) else {
            return;
        };
        let Some(anchor) = self.object_position(circle) else {
            return;
        };
        for i in 0..4 {
            let angle = std::f32::consts::PI * 2.0 * (i as f32) / 4.0;
            let x = anchor.x + 6.95 * angle.cos();
            let y = anchor.y + 6.75 * angle.sin();
            let z = self.ground_z(x, y, anchor.z + 5.0);
            let Some(engineer) = self.summon_creature(
                SI_NPC_CULTIST_ENGINEER,
                Position::new(x, y, z, angle - std::f32::consts::PI),
                guid,
                SI_TEMPSUMMON_TIMED_OR_DEAD,
                3_600_000,
            ) else {
                continue;
            };
            self.cultist_engineer_on_script_event(engineer, SI_NPC_CULTIST_ENGINEER, None);
        }
    }

    /// `NecroticShard::Reset` (empty).
    /// NOTE-4: the ctor is entry-gated (damaged 16172 schedules both spawner
    /// events; normal clears nearby duplicate shards, skipping itself).
    pub(super) fn necrotic_shard_reset(&mut self, guid: ObjectGuid) {
        if self.object_entry(guid).unwrap_or(0) == SI_NPC_DAMAGED_SHARD {
            if let Some(s) = self.necrotic_shard_state_mut(guid) {
                s.spawner_small_timer_ms = 0;
                s.spawner_small_on = true;
                s.spawner_buttress_timer_ms = 0;
                s.spawner_buttress_on = true;
            }
            return;
        }
        // Duplicate-clear (`scourge_invasion.cpp:538-544`): nearby shards of
        // either entry leave, except this one — a shard never clears itself.
        let center = self.unit_position(guid).unwrap_or_default();
        let mut dupes: Vec<ObjectGuid> = Vec::new();
        for entry in [SI_NPC_NECROTIC_SHARD, SI_NPC_DAMAGED_SHARD] {
            dupes.extend(
                self.creatures_with_entry_in_radius(entry, center, crate::state::CONTACT_DISTANCE)
                    .into_iter()
                    .filter(|g| *g != guid),
            );
        }
        for dupe in dupes {
            self.despawn_creature_now(dupe, 0);
        }
    }

    /// `NecroticShard::SpellHit`.
    #[allow(clippy::match_same_arms)]
    pub(super) fn necrotic_shard_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        match spell_id {
            SI_SPELL_ZAP_CRYSTAL_CORPSE => {
                // Crystal zap (`scourge_invasion.cpp:522`): the zap lands
                // for a quarter of max health on the shard.
                let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
                self.deal_damage(guid, guid, max / 4, false);
            }
            SI_SPELL_COMMUNIQUE_RELAY_TO_CAMP => {
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_CAMP_RECEIVES_COMMUNIQUE,
                    CastTarget::SelfCast,
                );
            }
            SI_SPELL_CHOOSE_CAMP_TYPE => {
                // Camp roll (`scourge_invasion.cpp:574-582`): undamaged
                // shards only.
                if self.object_entry(guid).unwrap_or(0) != SI_NPC_NECROTIC_SHARD {
                    return;
                }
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
                // Camp communique (`scourge_invasion.cpp:584-589`): a
                // camp-less undamaged shard rolls its camp and starts the
                // small-spawner pulse. (The finder count feeds the
                // `FIND_CAMP_TYPE` gate below, which reads it live.)
                if self.object_entry(guid).unwrap_or(0) != SI_NPC_NECROTIC_SHARD
                    || self.unit_has_aura(guid, SI_SPELL_CAMP_GHOST_SKELETON)
                    || self.unit_has_aura(guid, SI_SPELL_CAMP_GHOST_GHOUL)
                    || self.unit_has_aura(guid, SI_SPELL_CAMP_GHOUL_SKELETON)
                {
                    return;
                }
                self.do_cast_spell_if_can(guid, SI_SPELL_CHOOSE_CAMP_TYPE, CastTarget::SelfCast);
                if let Some(s) = self.necrotic_shard_state_mut(guid) {
                    s.spawner_small_timer_ms = 0;
                    s.spawner_small_on = true;
                }
            }
            SI_SPELL_FIND_CAMP_TYPE => {
                // Camp scout (`scourge_invasion.cpp:590-600`): the finders
                // must outnumber the camp's minions, or the scout reports
                // nothing. The finder (caster) lays the camp trap by the
                // shard's aura, falling back to the last camp pick.
                let finders = self.si_finders_near(guid).len() as u32;
                if finders < self.si_minions_near(guid) {
                    return;
                }
                let trap = if self.unit_has_aura(guid, SI_SPELL_CAMP_GHOST_SKELETON) {
                    SI_SPELL_SUMMON_MINION_GHOST_SKELETON
                } else if self.unit_has_aura(guid, SI_SPELL_CAMP_GHOST_GHOUL) {
                    SI_SPELL_SUMMON_MINION_GHOST_GHOUL
                } else if self.unit_has_aura(guid, SI_SPELL_CAMP_GHOUL_SKELETON) {
                    SI_SPELL_SUMMON_MINION_GHOUL_SKELETON
                } else {
                    match self.si_camp_type_of(guid) {
                        SI_SPELL_CAMP_GHOST_SKELETON => SI_SPELL_SUMMON_MINION_GHOST_SKELETON,
                        SI_SPELL_CAMP_GHOST_GHOUL => SI_SPELL_SUMMON_MINION_GHOST_GHOUL,
                        SI_SPELL_CAMP_GHOUL_SKELETON => SI_SPELL_SUMMON_MINION_GHOUL_SKELETON,
                        _ => 0,
                    }
                };
                if trap != 0 {
                    self.do_cast_spell_if_can(caster, trap, CastTarget::Unit(caster));
                }
            }
            SI_SPELL_ZAP_NECROPOLIS => {
                // Necropolis zap (`scourge_invasion.cpp:608-613`): the zap
                // lands for 1332, then the shard answers on its own crystal.
                self.deal_damage(guid, guid, 1332, false);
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
            // Damaged-shard answer (`scourge_invasion.cpp:603-607`): the
            // damaged shard leaves the world once its death is reported.
            if self.object_entry(guid).unwrap_or(0) != SI_NPC_DAMAGED_SHARD {
                return;
            }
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
        // Crossed-faction chip damage only
        // (`scourge_invasion.cpp:611`): only the shard's own
        // template (minions, the shard itself) deals damage.
        if self.unit_faction_template_id(attacker) != self.unit_faction_template_id(guid) {
            *damage = 0;
        }
        let _ = guid;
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
    pub(super) fn necrotic_shard_just_died(&mut self, guid: ObjectGuid) {
        // Life-cycle switch (`scourge_invasion.cpp:622-649`): a dead normal
        // shard becomes a damaged one; a dead damaged shard buffs players,
        // bolts the relay, and clears the camp.
        let damaged = self.object_entry(guid).unwrap_or(0) == SI_NPC_DAMAGED_SHARD;
        if damaged {
            // Damaged arm: buff players, death-bolt the nearest relay,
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
                .filter(|(_, d)| *d <= SI_RELAY_SCAN_RADIUS * SI_RELAY_SCAN_RADIUS)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g);
            if let Some(relay) = relay {
                self.do_cast_spell_if_can(
                    guid,
                    SI_SPELL_COMMUNIQUE_CAMP_TO_RELAY_DEATH,
                    CastTarget::Unit(relay),
                );
            }
            // Camp teardown (`scourge_invasion.cpp:635-646`): the engineers
            // and the event doodads leave with the shard.
            self.si_despawn_cultists(guid);
            self.si_despawn_event_doodads(guid);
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
        // Cracked-crystal death rattle (both arms header flow).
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
                // Camp scout pulse (`scourge_invasion.cpp:679-706`): up to
                // three live finders, nearest first and skipping guarded
                // ones, report the camp, then vanish on a 150-200 s respawn.
                let mut sent = 0;
                for finder in self.si_finders_near(guid) {
                    if sent >= 3 {
                        break;
                    }
                    if !self.unit_is_alive(finder) || self.si_minions_near(finder) > 0 {
                        continue;
                    }
                    self.do_cast_spell_if_can(
                        finder,
                        SI_SPELL_FIND_CAMP_TYPE,
                        CastTarget::Unit(guid),
                    );
                    let delay = self.rng.urand(150, 200);
                    if let Some(c) = self.creatures.get_mut(&finder) {
                        c.respawn_delay = delay;
                    }
                    self.disappear_and_die(finder);
                    sent += 1;
                }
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
                // Buttress pulse (`scourge_invasion.cpp:707-723`): the
                // shard heals to full, idle shadows withdraw, and a fresh
                // cultist ring is summoned to resume channeling.
                let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
                let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
                self.si_despawn_shadows(guid);
                self.si_summon_cultists(guid);
                if let Some(s) = self.necrotic_shard_state_mut(guid) {
                    s.spawner_buttress_timer_ms = 3000;
                }
            }
        }
    }

    /// `minion_spawner_reset` (empty; ctor schedules 2000 -> `new`).
    #[allow(clippy::unused_self)]
    pub(super) fn minion_spawner_reset(&mut self, _guid: ObjectGuid) {}

    /// `minion_spawner_update`: select-random-uncommon-minion entry +
    /// update:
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
        // Spawner table (`scourge_invasion.cpp:740-792`): each spawner entry
        // has its own uncommon/common pair; uncommon spawns need no rares
        // within 100.0 plus the 1/217 roll.
        let (uncommon, common) = match self.object_entry(guid).unwrap_or(0) {
            SI_NPC_SPAWNER_GHOST_GHOUL => (
                [SI_NPC_SPIRIT_OF_DAMNED, SI_NPC_LUMBERING_HORROR],
                [SI_NPC_SPECTRAL_SOLDIER, SI_NPC_GHOUL_BERSERKER],
            ),
            SI_NPC_SPAWNER_GHOST_SKELETON => (
                [SI_NPC_SPIRIT_OF_DAMNED, SI_NPC_BONE_WITCH],
                [SI_NPC_SPECTRAL_SOLDIER, SI_NPC_SKELETAL_SHOCKTROOPER],
            ),
            SI_NPC_SPAWNER_GHOUL_SKELETON => (
                [SI_NPC_LUMBERING_HORROR, SI_NPC_BONE_WITCH],
                [SI_NPC_GHOUL_BERSERKER, SI_NPC_SKELETAL_SHOCKTROOPER],
            ),
            _ => return,
        };
        let center = self.unit_position(guid).unwrap_or_default();
        let rares_clear = SI_RARE_MINION_ENTRIES.iter().all(|entry| {
            self.creatures_with_entry_in_radius(*entry, center, SI_UNCOMMON_SCAN_RADIUS)
                .is_empty()
        });
        let pair = if rares_clear && self.rng.urand(1, 217) == 1 {
            uncommon
        } else {
            common
        };
        let entry = pair[usize::try_from(self.rng.urand(0, 1)).unwrap_or(0)];
        if let Some(pos) = self.unit_position(guid) {
            let created = self.summon_creature(
                entry,
                Position::new(pos.x, pos.y, pos.z, pos.o),
                guid,
                SI_TEMPSUMMON_TIMED_OR_DEAD,
                3_600_000,
            );
            if let Some(minion) = created {
                // `SetWanderDistance(1.0)` (`:779`, "very low"); `SendSpellGo`
                // is unmodeled — named remainder.
                if let Some(c) = self.creatures.get_mut(&minion) {
                    c.wander_distance = 1.0;
                }
                self.do_cast_spell_if_can(minion, SI_SPELL_MINION_SPAWN_IN, CastTarget::SelfCast);
            }
        }
        if let Some(s) = self.minion_spawner_state_mut(guid) {
            s.summon_timer_ms = 60_000;
        }
    }

    /// `npc_cultist_engineer::Reset` (empty; ctor CHANNELING -> `new` off).
    #[allow(clippy::unused_self)]
    pub(super) fn cultist_engineer_reset(&mut self, _guid: ObjectGuid) {}

    /// `npc_cultist_engineer::JustDied`.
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
            // `SetChannelingSpellId(0)` (`scourge_invasion.cpp:800`).
            let _ = self.object_set_field(shard, u32::from(offsets::UNIT_CHANNEL_SPELL), 0);
        }
        // `FindNearestGameObject(GOBJ_SUMMONER_SHIELD,
        // CONTACT_DISTANCE)` + `Delete`
        // (`scourge_invasion.cpp:802`) via the S6 GO-lookup half;
        // the delete rides the shared immediate GO despawn.
        if let Some(pos) = self.unit_position(guid)
            && let Some(shield) = self.nearest_gameobject_by_entry(
                SI_GOBJ_SUMMONER_SHIELD,
                pos,
                crate::state::CONTACT_DISTANCE,
            )
        {
            self.despawn_gameobject_now(shield);
        }
    }

    /// `npc_cultist_engineer::OnScriptEventHappened` (824-855): takes
    /// `(uiEvent, uiData, pInvoker)`; `uiData` has no hook param
    /// (dispatcher gap, NOTE-1). Shadow arm requires `uiEvent == 7166 &&
    /// uiData == 0` with a player invoker (`ToPlayer(pInvoker)`,
    /// `scourge_invasion.cpp:831-844`).
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    /// D26: the destroy runs through `destroy_player_item_count`
    /// (Player-entity side + save persistence) when `invoker` is a
    /// live player; `None` skips only the destroy — the summon +
    /// suicide arms do not need the invoker, so the hook works
    /// without one.
    #[allow(dead_code)] // wired by the shard summon path (no dispatcher yet)
    pub(crate) fn cultist_engineer_on_script_event(
        &mut self,
        guid: ObjectGuid,
        event: u32,
        invoker: Option<ObjectGuid>,
    ) {
        match event {
            7166 => {
                // `SummonCreature(SHADOW_OF_DOOM)` at the engineer
                // (`scourge_invasion.cpp:836`, TIMED_OR_DEAD 3_600_000;
                // kept summoner-owned: the shadow summon needs no invoker).
                // `SetFlag` IMMUNE_TO_PLAYER rides the S6 flag word
                // (`scourge_invasion.cpp:840`); `SetFacingToObject`
                // + shadow `OnScriptEventHappened` have no invoker-free
                // shape yet, player `SendSpellGo(SUMMON_BOSS)` stays S9.
                // Oracle order (`scourge_invasion.cpp:831-844`): the runes
                // burn only when the shadow summon succeeds.
                let shadow = if let Some(pos) = self.unit_position(guid) {
                    let shadow = self.summon_creature(
                        SI_NPC_SHADOW_OF_DOOM,
                        Position::new(pos.x, pos.y, pos.z, pos.o),
                        guid,
                        SI_TEMPSUMMON_TIMED_OR_DEAD,
                        3_600_000,
                    );
                    if let Some(shadow) = shadow {
                        let _ = self.object_add_flag(
                            shadow,
                            u32::from(offsets::UNIT_FIELD_FLAGS),
                            crate::state::UNIT_FLAG_IMMUNE_TO_PLAYER,
                        );
                    }
                    shadow
                } else {
                    None
                };
                if shadow.is_some()
                    && invoker.is_some_and(|p| p.is_player() && self.players.contains_key(&p))
                {
                    let invoker = invoker.expect("player invoker");
                    self.destroy_player_item_count(invoker, SI_ITEM_NECROTIC_RUNE, 8);
                }
                self.do_cast_spell_if_can(guid, SI_SPELL_QUIET_SUICIDE, CastTarget::SelfCast);
            }
            SI_NPC_CULTIST_ENGINEER => {
                // `SetCorpseDelay(10)` (`scourge_invasion.cpp:849`;
                // corpse despawns 10s after the shadow spawns) via the
                // S6 corpse-delay stage; the channeling arm below is kept.
                self.set_corpse_delay(guid, 10);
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

    /// `npc_cultist_engineer::UpdateAI` (790-822): the CHANNELING event.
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
            // Channel the nearest damaged shard within 15.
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
                // Buttress channel (`scourge_invasion.cpp:810-820`): the
                // channel-spell id lands on both sides, the channel object
                // on the engineer, then the shard gains the aura (all four
                // cultists channeling is what the aura means).
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_CHANNEL_SPELL),
                    SI_SPELL_BUTTRESS_CHANNEL,
                );
                if let Some(u) = self.unit_base_mut(guid) {
                    u.values()
                        .set_guid(offsets::UNIT_FIELD_CHANNEL_OBJECT, shard);
                }
                let _ = self.object_set_field(
                    shard,
                    u32::from(offsets::UNIT_CHANNEL_SPELL),
                    SI_SPELL_BUTTRESS_CHANNEL,
                );
                self.apply_aura_by_id(shard, SI_SPELL_BUTTRESS_CHANNEL, shard);
            }
            if let Some(s) = self.cultist_engineer_state_mut(guid) {
                s.channeling_timer_ms = 1000;
            }
        }
    }

    /// `ScourgeMinion::Reset` (887-896; entry-gated arms, NOTE-4).
    pub(super) fn scourge_minion_reset(&mut self, guid: ObjectGuid) {
        // Entry-gated arming (`scourge_invasion.cpp:871-884`): the doom
        // schedules mindflay + fear, the flameshocker its touch.
        let entry = self.object_entry(guid).unwrap_or(0);
        let Some(s) = self.scourge_minion_state_mut(guid) else {
            return;
        };
        if entry == SI_NPC_SHADOW_OF_DOOM {
            s.mindflay_timer_ms = 2000;
            s.mindflay_on = true;
            s.fear_timer_ms = 2000;
            s.fear_on = true;
        } else if entry == SI_NPC_FLAMESHOCKER {
            s.touch_timer_ms = 2000;
            s.touch_on = true;
        }
    }

    /// `ScourgeMinion::OnScriptEventHappened`.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the shard/engineer summon path (no dispatcher yet)
    fn scourge_minion_on_script_event(&mut self, guid: ObjectGuid, event: u32) {
        match event {
            30 => {
                // Spawn say (broadcast-text 11698; no row in the
                // test DB snapshot, so this stays silent there —
                // same as before, exact call).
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
    pub(super) fn scourge_minion_just_died(&mut self, guid: ObjectGuid) {
        // Death casts (`scourge_invasion.cpp:908-918`): the doom answers with
        // a crystal corpse zap, the flameshocker with its revenge.
        // (Supersedes the earlier trap-summon draft: the oracle casts here,
        // it does not summon camp traps — those belong to FIND_CAMP_TYPE.)
        let entry = self.object_entry(guid).unwrap_or(0);
        if entry == SI_NPC_SHADOW_OF_DOOM {
            self.do_cast_spell_if_can(guid, SI_SPELL_ZAP_CRYSTAL_CORPSE, CastTarget::SelfCast);
        } else if entry == SI_NPC_FLAMESHOCKER {
            self.do_cast_spell_if_can(guid, SI_SPELL_FLAMESHOCKERS_REVENGE, CastTarget::SelfCast);
        }
    }

    /// `ScourgeMinion::SpellHit`.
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
        // Flameshocker bait (`scourge_invasion.cpp:937-945`): only the
        // flameshocker baits, and only guards/bosses take it. Guard/boss
        // check rides `si_is_guard_or_boss`; the drive owns the base
        // proximity pull.
        if self.object_entry(guid).unwrap_or(0) != SI_NPC_FLAMESHOCKER {
            return;
        }
        if self.si_is_guard_or_boss_entry_of(who) {
            self.attack_start(who, guid);
        }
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

    /// `ScourgeMinion::UpdateAI`.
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
                // Start-attack (`scourge_invasion.cpp:957-973`): the doom
                // drops player immunity and the summoner joins the zone
                // fight. (The summoner-side join rides the existing
                // zone-combat call; the doom's own combat drive runs below.)
                let _ = self.object_remove_flag(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    crate::state::UNIT_FLAG_IMMUNE_TO_PLAYER,
                );
                self.set_in_combat_with_zone(guid);
                if let Some(s) = self.scourge_minion_state_mut(guid) {
                    s.start_attack_on = false;
                }
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Scourge strike (`scourge_invasion.cpp:996`): non-flameshocker,
        // victim in 30yd, victim not player-controlled, valid target.
        let entry = self.creatures.get(&guid).map(|c| c.info.entry);
        let in_range = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => crate::visibility::dist3d(a, b) <= 30.0,
            _ => false,
        };
        if entry != Some(SI_NPC_FLAMESHOCKER)
            && in_range
            && !self.attacker_is_player_controlled(victim)
            && self.unit_valid_attack_target(guid, victim)
        {
            let _ =
                self.do_cast_spell_if_can(guid, SI_SPELL_SCOURGE_STRIKE, CastTarget::Unit(victim));
        }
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
                    // Is triggered + `PickRandomValue(TOUCH, TOUCH2)` (NOTE-8).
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

    /// `pallid_horror_reset` (1182-1188; fear aura + event schedule).
    pub(super) fn pallid_horror_reset(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, SI_SPELL_AURA_OF_FEAR, CastTarget::SelfCast);
        if let Some(s) = self.pallid_horror_state_mut(guid) {
            s.yell_timer_ms = 5000;
            s.damage_timer_ms = 5000;
            s.summon_timer_ms = 5000;
        }
    }

    /// `pallid_horror_move_in_line_of_sight`: guard bait + base.
    pub(super) fn pallid_horror_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        if self.si_is_guard_or_boss_entry_of(who) {
            self.attack_start(who, guid);
        }
    }

    /// `pallid_horror_just_died`.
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
        // Death pyre (`scourge_invasion.cpp:1203-1216`): every tracked
        // flameshocker is killed (`kill_unit` no-ops on the already dead,
        // the `IsAlive` guard), then the zone's crystal is summoned.
        let flames = self
            .pallid_horror_state_mut(guid)
            .map(|s| std::mem::take(&mut s.flameshockers))
            .unwrap_or_default();
        for flame in flames {
            self.kill_unit(flame, None);
        }
        // Crystal + next-attack timer (`:1218-1227`): Undercity raises the
        // faint crystal, Stormwind the cracked one, and the zone's attack
        // timer is pushed 45-60 min out.
        let zone = self
            .unit_position(guid)
            .map_or(0, |pos| self.zone_and_area_id(pos).0);
        let undercity = zone == SI_ZONE_UNDERCITY;
        let crystal = if undercity {
            SI_SPELL_SUMMON_FAINT_NECROTIC_CRYSTAL
        } else {
            SI_SPELL_CRACKED_CRYSTAL
        };
        self.do_cast_spell_if_can(guid, crystal, CastTarget::SelfCast);
        self.cancel_aura(guid, SI_SPELL_AURA_OF_FEAR);
        let attack_in = self
            .rng
            .urand(SI_CITY_ATTACK_MIN_SECS, SI_CITY_ATTACK_MAX_SECS);
        let var = if undercity {
            SI_VAR_UNDERCITY_TIME
        } else {
            SI_VAR_STORMWIND_TIME
        };
        self.set_saved_variable(
            var,
            self.now_unix.saturating_add(u64::from(attack_in)) as u32,
        );
    }

    /// `pallid_horror_summoned_creature_just_died`.
    pub(super) fn pallid_horror_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        if let Some(s) = self.pallid_horror_state_mut(guid) {
            s.flameshockers.retain(|g| *g != victim);
        }
    }

    /// `pallid_horror_summoned_creature_despawn`.
    pub(super) fn pallid_horror_summoned_creature_despawn(
        &mut self,
        guid: ObjectGuid,
        despawned: ObjectGuid,
    ) {
        if let Some(s) = self.pallid_horror_state_mut(guid) {
            s.flameshockers.retain(|g| *g != despawned);
        }
    }

    /// `pallid_horror_on_remove_from_world`.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the remove path (no dispatcher yet)
    #[allow(clippy::unused_self)]
    fn pallid_horror_on_remove_from_world(&mut self, guid: ObjectGuid) {
        // Abandoned-pyro cleanup (`scourge_invasion.cpp:1244-1251`): live
        // tracked flameshockers outside combat are killed, not despawned.
        let flames = self
            .pallid_horror_state_mut(guid)
            .map(|s| std::mem::take(&mut s.flameshockers))
            .unwrap_or_default();
        for flame in flames {
            let fighting =
                self.unit_victim(flame).is_some() || !self.threat_targets_sorted(flame).is_empty();
            if self.unit_is_alive(flame) && !fighting {
                self.kill_unit(flame, None);
            }
        }
    }

    /// Flameshocker spawn pick (`scourge_invasion.cpp:26-56`): an unfriendly
    /// creature in 533.0 that is LOS-clear, a valid target, in-zone, and
    /// flameshocker-free, chosen at random. Recorded deviation: the
    /// `CanSummonGuards` template screen has no carrier (creature templates
    /// carry no guard-summon flag), so guard-shaped callers are not filtered.
    fn pallid_flameshocker_spawn_target(&mut self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let me = self.unit_position(guid)?;
        let zone = self.zone_and_area_id(me).0;
        let cands: Vec<(ObjectGuid, Position)> = self
            .creatures
            .values()
            .filter(|c| c.unit.guid() != guid && c.unit.is_alive())
            .map(|c| (c.unit.guid(), c.unit.world.position()))
            .collect();
        let mut pool: Vec<ObjectGuid> = Vec::new();
        for (cand, p) in cands {
            let dx = p.x - me.x;
            let dy = p.y - me.y;
            let dz = p.z - me.z;
            if dx * dx + dy * dy + dz * dz > 533.0 * 533.0 {
                continue;
            }
            if self.unit_friendly_to(guid, cand) {
                continue;
            }
            if !self.object_los_clear(guid, cand) {
                continue;
            }
            if !self.unit_valid_attack_target(guid, cand) {
                continue;
            }
            if self.zone_and_area_id(p).0 != zone {
                continue;
            }
            if !self
                .creatures_with_entry_in_radius(SI_NPC_FLAMESHOCKER, p, 25.0)
                .is_empty()
            {
                continue;
            }
            pool.push(cand);
        }
        if pool.is_empty() {
            return None;
        }
        let hi = u32::try_from(pool.len() - 1).unwrap_or(0);
        pool.get(self.rng.urand(0, hi) as usize).copied()
    }

    /// `pallid_horror_update` (1285-1288 + events 1291-1357).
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
                // Is triggered vs guards; not modeled (NOTE-8).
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
            // Flameshocker muster (`scourge_invasion.cpp:1262-1280`): while the
            // ring stays under thirty, a spawn target anchors a fresh
            // flameshocker that starts the 60 s touch/despawn arm (the 40
            // event is the lane's id for the oracle's `NPC_FLAMESHOCKER`
            // event).
            let count = self
                .pallid_horror_state_mut(guid)
                .map_or(0, |s| s.flameshockers.len());
            if count < 30
                && let Some(target) = self.pallid_flameshocker_spawn_target(guid)
                && let Some(anchor) = self.unit_position(target)
            {
                // `GetNearPoint(5.0, 5.0)` (`:1267`): 5 yd out at angle 5.0.
                let x = anchor.x + 5.0 * 5.0f32.cos();
                let y = anchor.y + 5.0 * 5.0f32.sin();
                let z = self.ground_z(x, y, anchor.z);
                if let Some(spawn) = self.summon_creature(
                    SI_NPC_FLAMESHOCKER,
                    Position::new(x, y, z, anchor.o),
                    guid,
                    SI_TEMPSUMMON_TIMED_OR_DEAD,
                    3_600_000,
                ) {
                    self.do_cast_spell_if_can(
                        spawn,
                        SI_SPELL_MINION_SPAWN_IN,
                        CastTarget::SelfCast,
                    );
                    self.scourge_minion_on_script_event(spawn, 40);
                    if let Some(s) = self.pallid_horror_state_mut(guid)
                        && !s.flameshockers.contains(&spawn)
                    {
                        s.flameshockers.push(spawn);
                    }
                }
            }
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

    /// Collector team (`world_event_wareffort.cpp:284-293`): the Alliance
    /// faction templates serve Alliance, everything else Horde.
    fn aq_collector_team_of(&self, guid: ObjectGuid) -> u32 {
        let faction = self.unit_faction_template_id(guid);
        if WE_ALLIANCE_FACTIONS.contains(&faction) {
            WE_TEAM_ALLIANCE
        } else {
            WE_TEAM_HORDE
        }
    }

    /// `GetTeamStock` (`world_event_wareffort.cpp:209`): the shared stock
    /// var for the team, or the item-id var for faction rows.
    fn aq_collector_stock(&self, item: u32, team: u32) -> u32 {
        for (shared, _, horde_var, alliance_var, _) in WE_SHARED_OBJECTIVES {
            if shared == item {
                let var = if team == WE_TEAM_HORDE {
                    horde_var
                } else {
                    alliance_var
                };
                return self.get_saved_variable(var, 0);
            }
        }
        self.get_saved_variable(item, 0)
    }

    /// `GetActiveTransportEvent` (`world_event_wareffort.cpp:258-270`): the
    /// highest active DAY1..DAY5, else the gathering terminator.
    fn aq_collector_transport_event(&self) -> u32 {
        for event in WE_TRANSPORT_EVENTS.into_iter().rev() {
            if self.game_event_active(event) {
                return event;
            }
        }
        87
    }

    /// `ObjectiveReached(pQuest)` (`world_event_wareffort.cpp:444-500`):
    /// the quest's first requested item against the shared + faction
    /// tables; records the resource item/type on a table hit.
    fn aq_collector_objective_quest_done(&mut self, guid: ObjectGuid, quest_id: u32) -> bool {
        let team = self.aq_collector_team_of(guid);
        let Some(item) = self
            .stores
            .quest_templates
            .get(quest_id)
            .and_then(|q| q.req_item_ids.first().copied())
        else {
            return false;
        };
        if item == 0 {
            return false;
        }
        for (shared, required, _, _, rtype) in WE_SHARED_OBJECTIVES {
            if shared == item {
                if let Some(s) = self.aq_collector_state_mut(guid) {
                    s.resource_item = item;
                    s.resource_type = rtype;
                    s.team = team;
                }
                return self.aq_collector_stock(item, team) >= required;
            }
        }
        let table = if team == WE_TEAM_HORDE {
            WE_HORDE_OBJECTIVES
        } else {
            WE_ALLIANCE_OBJECTIVES
        };
        for (faction_item, required, rtype) in table {
            if faction_item == item {
                if let Some(s) = self.aq_collector_state_mut(guid) {
                    s.resource_item = item;
                    s.resource_type = rtype;
                    s.team = team;
                }
                return self.aq_collector_stock(item, team) >= required;
            }
        }
        false
    }

    /// `ObjectiveReached()` (`world_event_wareffort.cpp:502-518`): any of
    /// the collector's quests (starts + ends) whose objective is reached.
    fn aq_collector_objective_done(&mut self, guid: ObjectGuid) -> bool {
        let entry = self.object_entry(guid).unwrap_or(0);
        let mut quests: Vec<u32> = self.stores.quest_relations.creature_starts(entry).to_vec();
        quests.extend(
            self.stores
                .quest_relations
                .creature_ends(entry)
                .iter()
                .copied(),
        );
        for quest_id in quests {
            if self.stores.quest_templates.get(quest_id).is_none() {
                continue;
            }
            if self.aq_collector_objective_quest_done(guid, quest_id) {
                return true;
            }
        }
        false
    }

    /// `RemoveQuestGiverFlag` (`world_event_wareffort.cpp:309-310`).
    fn aq_collector_remove_questgiver(&mut self, guid: ObjectGuid) {
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            WE_UNIT_NPC_FLAG_QUESTGIVER,
        );
    }

    /// `HandleSupplyObjectSpawn` (`world_event_wareffort.cpp:405-419`):
    /// the nearest tier GO within 50.0 spawns (14-day respawn) or despawns.
    /// (`SaveToDB` persistence has no carrier; the world state is enough.)
    fn aq_collector_supply_spawn(&mut self, guid: ObjectGuid, entry: u32, spawn: bool) {
        let Some(center) = self.unit_position(guid) else {
            return;
        };
        let Some(go) = self.nearest_gameobject_by_entry(entry, center, WE_SUPPLY_SCAN_RADIUS)
        else {
            return;
        };
        if spawn {
            self.do_respawn_gameobject(go, WE_SUPPLY_RESPAWN_SECS);
        } else {
            self.despawn_gameobject_now(go);
        }
    }

    /// `HandleWarEffortGameObject` (`world_event_wareffort.cpp:345-403`):
    /// while gathering, each tier shows by progress; once the transports
    /// run, the active day pins the shown tier.
    fn aq_collector_send_world_state(&mut self, guid: ObjectGuid) {
        // The world-state pushes ride the NOTE-10 gossip path (the AI only
        // stages the supply GOs); the stock stores ride the QuestComplete
        // path (NOTE-3 census).
        let (rtype, team) = self
            .aq_collector_state_mut(guid)
            .map_or((WE_TYPE_BAR, WE_TEAM_HORDE), |s| (s.resource_type, s.team));
        let table = match rtype {
            WE_TYPE_HERBS => WE_GO_HERBS,
            WE_TYPE_SKINS => WE_GO_SKINS,
            WE_TYPE_COOKING => WE_GO_COOKING,
            WE_TYPE_BANDAGES => WE_GO_BANDAGES,
            _ => WE_GO_BARS,
        };
        if self.aq_collector_transport_event() == 87 {
            let mut objective = 0;
            let mut current = 0;
            for (item, required, _, _, itype) in WE_SHARED_OBJECTIVES {
                if itype != rtype {
                    continue;
                }
                objective += required;
                current += self.aq_collector_stock(item, team);
            }
            let faction_table = if team == WE_TEAM_HORDE {
                WE_HORDE_OBJECTIVES
            } else {
                WE_ALLIANCE_OBJECTIVES
            };
            for (item, required, itype) in faction_table {
                if itype != rtype {
                    continue;
                }
                objective += required;
                current += self.aq_collector_stock(item, team);
            }
            let mut remaining = objective;
            for j in (0..table.len()).rev() {
                let (_, entry, faction) = table[j];
                if faction != team {
                    continue;
                }
                self.aq_collector_supply_spawn(guid, entry, current >= remaining);
                remaining = remaining.saturating_sub(objective / 5);
            }
        } else {
            let tier = match self.aq_collector_transport_event() {
                54 => 5,
                55 => 4,
                56 => 3,
                57 => 2,
                _ => 1,
            };
            for (go_tier, entry, faction) in table {
                if faction != team {
                    continue;
                }
                self.aq_collector_supply_spawn(guid, entry, tier >= go_tier);
            }
        }
    }

    /// `aq_collector_gathering`.
    fn aq_collector_gathering(&mut self, guid: ObjectGuid) {
        self.aq_collector_send_world_state(guid);
    }

    /// `aq_collector_update`: 60s progress tick.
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

    /// Zone-gated whisper strength.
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

    /// `resonating_reset` (713-720; combat-movement flag).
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

    /// `resonating_move_in_line_of_sight`: 55.0 tripwire.
    pub(super) fn resonating_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Tripwire is players-only, game masters excluded.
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

    /// `resonating_many_players`.
    fn resonating_many_players(&mut self, guid: ObjectGuid) -> bool {
        let Some(me) = self.unit_position(guid) else {
            return false;
        };
        // Game masters do not count toward the pair.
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

    /// `resonating_aggro_all_near`.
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

    /// `resonating_update`.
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
                    // `enter_evade_mode` (already implemented; the base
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
        // Whisperings (`world_event_wareffort.cpp:793-806`): the 20 s crowd
        // whisper, fired at once when the charmed unit is polymorphed.
        // (Supersedes the earlier target-skip draft: the oracle bypasses the
        // timer on a polymorphed charm, it does not filter the pick.)
        if due || self.resonating_charm_polymorphed(guid) {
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

    /// Polymorphed-charm bypass (`world_event_wareffort.cpp:797-803`): the
    /// crystal's `UNIT_FIELD_CHARM` unit carrying a mage-polymorph
    /// `TRANSFORM` holder fires the whisper at once (same classify as the
    /// regen lane's polymorph check).
    fn resonating_charm_polymorphed(&self, guid: ObjectGuid) -> bool {
        let charm = self.unit_base(guid).map_or(ObjectGuid::EMPTY, |u| {
            u.world.object.values().get_guid(offsets::UNIT_FIELD_CHARM)
        });
        if charm.is_empty() {
            return false;
        }
        self.aura_holders(charm).iter().any(|holder| {
            let transforms = holder
                .effects
                .iter()
                .flatten()
                .any(|e| e.aura_type == mangos_spells::defines::aura::TRANSFORM);
            if !transforms {
                return false;
            }
            self.stores
                .spells
                .get(holder.spell_id)
                .is_some_and(|spell| {
                    spell.spell_family_name == RESON_SPELLFAMILY_MAGE
                        && spell.effects[0].apply_aura_name
                            == mangos_spells::defines::aura::MOD_CONFUSE
                })
        })
    }

    /// `infantryman_reset` (empty) + `infantryman_reset`.
    pub(super) fn infantryman_reset(&mut self, guid: ObjectGuid) {
        let kind = self.infantryman_state_mut(guid).map_or(0, |s| s.kind);
        if kind == 3 {
            let following = self.ai.get(&guid).is_some_and(|ai| {
                matches!(&ai.script, Some(CreatureScriptAi::Priestess(s)) if s.following_saurfang)
            });
            if following {
                // Follower mount.
                self.unit_mount(guid, 9695);
            }
        }
    }

    /// `priestess_aggro`: dismount.
    pub(super) fn priestess_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // `unmount`.
        self.unit_unmount(guid);
    }

    /// `infantryman_move_in_line_of_sight`: hostile-pull radius.
    pub(super) fn infantryman_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // Full gate set, no radius arm
        // (`world_event_wareffort.cpp:860`).
        self.custom_gated_pull(guid, who, None);
    }

    /// `infantryman_just_died`: respawn seat (followers) +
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
            // `set_respawn_near_saurfang`: re-seat home near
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

    /// `infantryman_enter_evade`: custom, NOT base (skips
    /// `MoveTargetedHome`), then `Reset`.
    pub(super) fn infantryman_enter_evade(&mut self, guid: ObjectGuid) {
        // Custom evade, NOT base : reset chain without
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
            // Follower re-seat.
            self.infantryman_follow_saurfang(guid);
        } else {
            // Wave-position re-seat.
            self.infantryman_move_to_wave(guid);
        }
        self.infantryman_reset(guid);
    }

    /// `infantryman_just_reached_home`: emote stance.
    /// `just_reached_home` HAS a live dispatcher.
    pub(super) fn infantryman_just_reached_home(&mut self, guid: ObjectGuid) {
        // Ready stance (;
        // per-kind emote bound in `with_kind`).
        let emote = self
            .infantryman_state_mut(guid)
            .map_or(0, |s| s.ready_emote);
        let _ = self.unit_set_emote_state(guid, emote);
    }

    /// `infantryman_just_respawned`.
    pub(super) fn infantryman_just_respawned(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.infantryman_state_mut(guid) {
            s.following_saurfang = false;
        }
    }

    /// Resolve the followed Saurfang: stored guid first, else the
    /// closest live 14720 within 400 yd (`FollowSaurfang` /
    /// `SetRespawnNearSaurfang` head).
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

    /// `infantryman_move_to_wave` +
    /// `npc_priestessAI` override (1131-1144): rotation-march home
    /// math + `SetHomePosition` + `MoveTargetedHome` when alive.
    fn infantryman_move_to_wave(&mut self, guid: ObjectGuid) {
        let kind = self.infantryman_state_mut(guid).map_or(0, |s| s.kind);
        if kind == 3 {
            // Priestess line-up: origin + align/10 * index.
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

    /// `infantryman_set_respawn_near_saurfang`: re-seat home from the
    /// follow dist/angle, or a near point when unset. Implemented
    /// exactly as written — including the missing
    /// saurfang-home offset in the dist/angle arm (absolute
    /// `dist*sin/dist*cos`, quirk preserved).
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

    /// `infantryman_follow_saurfang`
    ///.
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

    /// `infantryman_update`: event-gated march + base combat.
    pub(super) fn infantryman_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        // Wave/final-battle gates (`world_event_wareffort.cpp:918-936`):
        // the CH attack moves troops into position; the final battle starts
        // the Saurfang follow (re-seating home first on a fresh start).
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
        if !moved && self.game_event_active(WE_EVENT_CH_ATTACK) {
            self.infantryman_move_to_wave(guid);
        }
        let following = self
            .infantryman_state_mut(guid)
            .is_some_and(|s| s.following_saurfang);
        if !following && self.game_event_active(WE_EVENT_FINALBATTLE) {
            if !moved {
                self.infantryman_move_to_wave(guid);
            }
            if let Some(s) = self.infantryman_state_mut(guid) {
                s.following_saurfang = true;
            }
        }
        let following = self
            .infantryman_state_mut(guid)
            .is_some_and(|s| s.following_saurfang);
        if following {
            self.infantryman_follow_saurfang(guid);
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    /// `MoveToWaveBattlePosition` (`world_event_wareffort.cpp:1411-1415`):
    /// home to the wave-incoming point, then walk it.
    fn saurfang_move_to_wave(&mut self, guid: ObjectGuid) {
        self.creature_set_home_position(
            guid,
            Position::new(
                WE_SAURFANG_WAVE_HOME.0,
                WE_SAURFANG_WAVE_HOME.1,
                WE_SAURFANG_WAVE_HOME.2,
                2.6,
            ),
        );
        if self.unit_is_alive(guid) {
            self.creature_move_home(guid);
        }
    }

    /// Saurfang gate waypoints 0..11.
    /// `ASSERT`s the index; `None` guards it here.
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

    /// Saurfang speech text by step.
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

    /// `saurfang_reset` (1235-1240; combat rolls in reset).
    ///
    /// NOTE: the reset marker cited display 10719; the
    /// in-tree mounts 10278 here ,
    /// so the value is used.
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
        // Version gate mount (; see
        // the id note on this fn): 10278 while moving to the gate.
        if self
            .saurfang_state_mut(guid)
            .is_some_and(|s| s.moving_to_gate)
        {
            self.unit_mount(guid, 10278);
        }
    }

    /// `saurfang_aggro` mapped onto the `aggro`
    /// dispatcher (NOTE-14: the overrides `EnterCombat`, not `Aggro`).
    pub(super) fn saurfang_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // `unmount`.
        self.unit_unmount(guid);
        let text = self.saurfang_aggro_text();
        self.do_script_text(text, guid, None, -1);
        self.do_cast_spell_if_can(guid, WE_SPELL_SF_RAGE, CastTarget::SelfCast);
        self.do_script_text(WE_BCT_SAURFANG_RAGE, guid, None, -1);
    }

    /// `saurfang_killed_unit`: 10% taunt.
    pub(super) fn saurfang_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        if self.rng.urand(0, 99) < 10 {
            self.do_script_text(WE_BCT_SAURFANG_KILLED_UNIT, guid, None, -1);
        }
    }

    /// `saurfang_enter_evade` pre-base.
    pub(super) fn saurfang_enter_evade(&mut self, guid: ObjectGuid) {
        let last_wave = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Saurfang(s)) if s.last_wave),
        );
        if last_wave {
            self.do_script_text(WE_BCT_SAURFANG_BATTLE_WON, guid, None, -1);
            // Stance clear (`EMOTE_STATE_NONE` = 30).
            let _ = self.unit_set_emote_state(guid, 30);
        }
    }

    /// `saurfang_move_in_line_of_sight`: full gate set, no
    /// radius arm, into the dungeon threat-add path
    /// (`world_event_wareffort.cpp:1273`).
    pub(super) fn saurfang_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.custom_gated_pull(guid, who, None);
    }

    /// `saurfang_movement_inform`: gate-path advance.
    pub(super) fn saurfang_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // `set_facing_to(4.101)`.
        self.set_orientation(guid, 4.101);
        let _ = point_id;
        if let Some(s) = self.saurfang_state_mut(guid) {
            s.move_point_reached = true;
        }
    }

    /// `saurfang_just_reached_home`.
    /// `just_reached_home` HAS a live dispatcher.
    pub(super) fn saurfang_just_reached_home(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.saurfang_state_mut(guid) {
            s.movement_paused = false;
        }
    }

    /// `saurfang_just_respawned`: gate state reset.
    pub(super) fn saurfang_just_respawned(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.saurfang_state_mut(guid) {
            s.moving_to_gate = false;
            s.move_point = 0;
            s.move_point_reached = true;
            s.movement_paused = false;
        }
    }

    /// `saurfang_update` (1303-1337 speech/event machine,
    /// 1339-1417 movement + combat).
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn saurfang_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Speech machine.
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
                // Recorded deviation: the final-battle speech
                // (`SendBroadcastTextToWorld`) rides the zone-yell path —
                // the same map-wide fan-out the `do_script_text` lane
                // records, since zone ids are not computed.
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
        // Cenarion-hold warn + final battle
        // (`world_event_wareffort.cpp:1305-1326`): the CH attack seats
        // Saurfang at the wave position; the final battle immunes, mounts,
        // and starts the gate speech (re-seating first on a fresh start).
        let warned = self
            .saurfang_state_mut(guid)
            .is_some_and(|s| s.cenarion_warn);
        if !warned && self.game_event_active(WE_EVENT_CH_ATTACK) {
            self.saurfang_move_to_wave(guid);
            if let Some(s) = self.saurfang_state_mut(guid) {
                s.cenarion_warn = true;
            }
            return;
        }
        let final_battle = self
            .saurfang_state_mut(guid)
            .is_some_and(|s| s.final_battle);
        if !final_battle && self.game_event_active(WE_EVENT_FINALBATTLE) {
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                crate::state::UNIT_FLAG_IMMUNE_TO_PLAYER | WE_UNIT_FLAG_IMMUNE_TO_NPC,
            );
            if let Some(s) = self.saurfang_state_mut(guid) {
                s.in_speech = true;
                s.final_battle = true;
            }
            self.unit_mount(guid, 10_278);
            if !warned {
                self.saurfang_move_to_wave(guid);
                if let Some(s) = self.saurfang_state_mut(guid) {
                    s.cenarion_warn = true;
                }
            }
        }
        // Gate march (1235-1254 region): chain `MovePoint`s while unpaused.
        let marching = self.ai.get(&guid).is_some_and(|ai| {
            matches!(&ai.script, Some(CreatureScriptAi::Saurfang(s)) if s.moving_to_gate && s.move_point_reached && !s.movement_paused)
        });
        if marching {
            let point = self.saurfang_state_mut(guid).map_or(99, |s| s.move_point);
            if let Some((x, y, z)) = Self::saurfang_gate_point(point) {
                // Version gate march (walk on; the arrival home/write
                // below stays a motion-seam remainder).
                self.set_walk(guid, true);
                self.creature_move_point(guid, point, Position::new(x, y, z, 0.0), 0, 0.0, 0.0);
                let arrived = self.saurfang_state_mut(guid).is_some_and(|s| {
                    s.move_point_reached = false;
                    if point < 11 {
                        s.move_point = point + 1;
                        false
                    } else {
                        // Version gate arrival: walk off (home re-seat +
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
        // Combat rot (1339+; drive + melee; base `update_ai` tail).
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
            // Charge targets the victim directly
            // (`world_event_wareffort.cpp:1381`); no range
            // gate on the live path.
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

    /// `cenarion_reset` (empty) + `UpdateAI`.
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
        // Waves run unconditionally by design: the oracle
        // (`cenarionhold_attackAI::UpdateAI`) has no `BATTLE_HAS_BEGUN` or
        // player-presence gate — the timer alone drives the waves.
        let Some(me) = self.unit_position(guid) else {
            return;
        };
        for _ in 0..10 {
            // Entry: `urand(0, 5) ? ANUBISATH : DESTROYER`.
            let entry = if self.rng.urand(0, 5) != 0 {
                WE_NPC_COLOSSAL_ANUBISATH
            } else {
                WE_NPC_QIRAJI_DESTROYER
            };
            // Jitter via `spell_rng` (kept); summon height + home +
            // `MovePoint(1, targetPos)`.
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
                // Wave target
                //.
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
                // Last wave (`world_event_wareffort.cpp:1489-1495`): the
                // nearest Saurfang (533.0) learns the final wave is out.
                let me = self.unit_position(guid).unwrap_or_default();
                let saurfang = self
                    .creatures
                    .values()
                    .filter(|c| c.info.entry == WE_NPC_SAURFANG)
                    .map(|c| {
                        let p = c.unit.world.position();
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        (c.unit.guid(), dx * dx + dy * dy)
                    })
                    .filter(|(_, d)| *d <= 533.0 * 533.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(g, _)| g);
                if let Some(saurfang) = saurfang
                    && let Some(s) = self.saurfang_state_mut(saurfang)
                {
                    s.last_wave = true;
                }
            }
        }
    }

    // ---- totems ----

    /// `totem_glebe_spell_hit`. STATELESS (`TotemAI` base,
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
