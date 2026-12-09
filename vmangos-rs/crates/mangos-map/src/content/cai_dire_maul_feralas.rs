//! Dire Maul + Feralas creature scripts.
//!
//! Lane `cai_dire_maul_feralas`: per-script consts + state (22 `*Ai` structs;
//! `KnotThimblejack` / `AlzzinsMinion` are STATELESS, hooks only) and the `Map`
//! bodies for the Dire Maul / Feralas creature scripts. Shared content-script
//! dispatch (`CreatureScriptAi` variants, `for_script` arms,
//! `creature_script_*` arms) stays in the parent `content` module and routes here.
//!
//! Covers the Dire Maul bosses, the Dire Maul instance script and the
//! Feralas zone scripts (census below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_dire_maul_feralas (consts + state) =====
// Dire Maul + Feralas creature AI, one script per boss/zone encounter.
// Shapes follow `boss_herod` / `mob_scarlet_trainee` in content.rs:
// per-script state struct + `new`, ONE `impl Map` block with a private
// `<snake>_state_mut` accessor (matches on `ai.script`) and hook methods
// named `<snake>_<hook>`, `script_combat_drive` head,
// `do_cast_spell_if_can` casts, `do_script_text(id, guid, None, -1)`.
// Integration landed: `CreatureScriptAi` variants + `for_script` arms +
// local `*_state_mut` accessors + `creature_script_*` dispatcher arms all
// present (parent routes here).
//
// Reused from content.rs (NOT redefined): DONE, IN_PROGRESS, GO_STATE_ACTIVE,
// GO_STATE_READY, DM_TYPE_CRISTAL_EVENT, DM_TYPE_IMMOL_THAR,
// DM_DATA_TENDRIS_AGGRO, DM_TYPE_BOSS_ZEVRIM, DM_TYPE_GORDOK_TRIBUTE,
// DM_TYPE_GORDOK_OGRE_SUIT, DM_TYPE_CHORUSH_EQUIPMENT, DM_TYPE_ALZZIN,
// DM_SPECIAL, DM_NOT_STARTED, DM_NPC_CHORUSH, DM_NPC_KING_GORDOK,
// DM_NPC_GUARD_SLIPKIK.
//
// Per-script census {script_name, variant, state, hooks}:
// - boss_king_gordok -> KingGordok, KingGordokAi, reset/aggro/update.
// - boss_chorush -> Chorush, ChoRushAi, reset/update.
// - boss_immol_thar -> ImmolThar, ImmolTharAi,
//   reset/aggro/just_died/enter_evade/update.
// - boss_tendris_warpwood -> TendrisWarpwood, TendrisWarpwoodAi,
//   reset/aggro/attack_start/just_died/update.
// - boss_zevrim -> Zevrim, ZevrimAi, reset/just_died/update.
// - boss_lord_hel_nurath -> LordHelNurath, LordHelNurathAi, reset/update.
// - boss_xorothian_dreadsteed -> XorothianDreadsteed, XorothianDreadsteedAi,
//   reset/just_died/update.
// - npc_reste_mana -> ResteMana, ResteManaAi, reset/just_died/update.
// - npc_arcane_aberration -> ArcaneAberration, ArcaneAberrationAi,
//   reset/just_died/damage_taken/update.
// - npc_residual_montruosity -> ResidualMontruosity, ResidualMontruosityAi,
//   reset/just_died/update.
// - npc_mizzle_the_crafty -> MizzleTheCrafty, MizzleTheCraftyAi,
// reset/just_reached_home/spell_hit_target (no UpdateAI).
// - npc_knot_thimblejack -> KnotThimblejack, STATELESS,
//   reset/movement_inform.
// - npc_gordok_brute -> GordokBrute, GordokBruteAi, reset/aggro/update.
// - boss_guards -> Guards, GuardsAi, reset/just_died/spell_hit_target/update.
// - boss_kromcrush -> Kromcrush, KromcrushAi, reset/aggro/just_died/
//   just_summoned/enter_evade/movement_inform/update + go_to_fengus(N).
// - boss_prince_tortheldrin -> PrinceTortheldrin, PrinceTortheldrinAi,
//   reset/update.
// - boss_alzzin_the_wildshaper -> AlzzinTheWildshaper, AlzzinTheWildshaperAi,
//   reset/movement_inform/summoned_creature_just_died/aura_removed/update.
// - npc_alzzins_minion -> AlzzinsMinion, STATELESS,
//   reset/move_in_line_of_sight.
// - boss_ferra -> Ferra, FerraAi, reset/move_in_line_of_sight/update.
// - boss_magister_kalendris -> MagisterKalendris, MagisterKalendrisAi,
//   reset/update.
// - boss_mushgog -> Mushgog, MushgogAi, reset/aggro/just_died/update.
// - boss_therazza -> TheRazza, TheRazzaAi, reset/aggro/just_died/update.
// - boss_skarrtheunbreakable -> SkarrTheUnbreakable, SkarrTheUnbreakableAi,
//   reset/aggro/update.
// - npc_captured_sprite_darter -> CapturedSpriteDarter, CapturedSpriteDarterAi,
//   reset/enter_evade/just_died/update.
// `alzzin_aura_removed` is dispatched (F6: `creature_script_aura_removed`
// from the `remove_aura_at_mode` funnel).
// `kromcrush_go_to_fengus` (N) is dispatched (gossip-select).
//
// Other-kinds census (not implemented): dreadsteed_ritual.cpp
// go_pedestal_of_immol_tharAI/go_ritual_nodeAI (GO, done in
// go_dreadsteed.rs), GOHello_go_ritual_node (GO hello),
// ProcessEventId_event_dreadsteed_ritual_start/second_part (event),
// AddSC_dreadsteed_ritual (setup); instance_dire_maul
// (instance, done in instance_dire_maul.rs), go_fixed_trap/go_warpwood_pod
// (GO), QuestRewarded_go_broken_trap (quest), knot/kromcrush gossip+quest
// handlers (gossip/quest), AddSC_instance_dire_maul (setup);
// GossipHello_npc_screecher_spirit (gossip),
// QuestAccept/EffectDummy shay+kindal (quest/spell); AddSC_* (setup).

// ---- `boss_king_gordok`: ----
const KING_GORDOK_SPELL_BERSERKER_CHARGE: u32 = 22_886;
const KING_GORDOK_SPELL_MORTAL_STRIKE: u32 = 15_708;
const KING_GORDOK_SPELL_WAR_STOMP: u32 = 16_727;
const KING_GORDOK_SPELL_SUNDER_ARMOR: u32 = 15_572;
const KING_GORDOK_SAY_AGGRO: i32 = 9481;
/// `SELECT_FLAG_PLAYER`.
const KING_GORDOK_SELECT_FLAG_PLAYER: u32 = 0x002;

// ---- `boss_chorush`: ----
const CHORUSH_SPELL_ARCANE_EXPLOSION: u32 = 13_745;
const CHORUSH_SPELL_FIREBALL: u32 = 17_290;
const CHORUSH_SPELL_FROST_NOVA: u32 = 15_331;
const CHORUSH_SPELL_BLOODLUST: u32 = 16_170;
const CHORUSH_SPELL_CHAIN_LIGHTNING: u32 = 15_305;
const CHORUSH_SPELL_EARTHGRAB_TOTEM: u32 = 8376;
const CHORUSH_SPELL_HEALING_WAVE: u32 = 15_982;
const CHORUSH_SPELL_LIGHTNING_BOLT: u32 = 15_234;
const CHORUSH_SPELL_MIND_BLAST: u32 = 17_194;
const CHORUSH_SPELL_HEAL: u32 = 22_883;
const CHORUSH_SPELL_POWER_WORD_SHIELD: u32 = 17_139;
const CHORUSH_SPELL_PSYCHIC_SCREAM: u32 = 22_884;
// `NPC_EARTHGRAB_TOTEM`:: entry never referenced; dropped (unresolved).
const CHORUSH_EQUIPMENT_MAGE: u32 = 12_072;
const CHORUSH_EQUIPMENT_SHAMAN: u32 = 12_071;
const CHORUSH_EQUIPMENT_PRIEST: u32 = 12_070;
const CHORUSH_MAX_SPELLS: usize = 4;
const CHORUSH_SET_MAGE: u8 = 1;
const CHORUSH_SET_SHAMAN: u8 = 2;
const CHORUSH_SET_PRIEST: u8 = 3;
// `SAY_KING_DEAD` (`dire_maul.h:50`): the king-death line Chorush says
// 5s after the kill, via the one-shot say timer below. Armed by the
// instance death handler (`dm_on_creature_death`, `cai_states.rs`).
const CHORUSH_SAY_KING_DEAD: i32 = 9472;

// ---- `boss_immol_thar`: ----
const IMMOL_THAR_SPELL_TRAMPLE: u32 = 5568;
const IMMOL_THAR_SPELL_INFECTED_BITE: u32 = 16_128;
const IMMOL_THAR_SPELL_ENRAGE: u32 = 8269;
const IMMOL_THAR_NPC_EYE: u32 = 14_396;
/// Raw `SendSpellGo` visual.
const IMMOL_THAR_SPELL_GO_VISUAL: u32 = 25_681;
/// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT`.
const IMMOL_THAR_TEMPSUMMON_TIMED_OOC: u32 = 4;
// `SPELL_EYE_OF_IMMOL_THAR`: / `SPELL_PORTAL_OF_IMMOL_THAR`::
// never cast; dropped (unresolved).

// ---- `boss_tendris_warpwood`: ----
const TENDRIS_SAY_AGGRO: i32 = 11_727;
const TENDRIS_SPELL_TRAMPLE: u32 = 5568;
const TENDRIS_SPELL_UPPERCUT: u32 = 22_916;
const TENDRIS_SPELL_GRASPING_VINES: u32 = 22_924;
const TENDRIS_SPELL_ENCHEVETREMENT: u32 = 22_994;
const TENDRIS_SPELL_ENRAGE: u32 = 8269;
const TENDRIS_NPC_IRONBARK_PROTECTOR: u32 = 11_459;
const TENDRIS_NPC_ANCIENT_EQUINE_SPIRIT: u32 = 14_566;
/// Raw `SendSpellGo` visual.
const TENDRIS_SPELL_GO_VISUAL: u32 = 25_681;
/// `TEMPSUMMON_CORPSE_TIMED_DESPAWN`.
const TENDRIS_TEMPSUMMON_CORPSE_TIMED: u32 = 6;

// ---- `boss_zevrim`: ----
const ZEVRIM_SPELL_INTENSIVE_PAIN: u32 = 22_478;
const ZEVRIM_SPELL_SACRIFICE: u32 = 22_651;
/// `SELECT_FLAG_NO_TOTEM`.
const ZEVRIM_SELECT_FLAG_NO_TOTEM: u32 = 0x100;

// ---- dreadsteed ritual CreatureAI (791-801) ----
const HEL_NURATH_SPELL_SHADOW_WORD: u32 = 17_146;
const HEL_NURATH_SPELL_VEIL_OF_SHADOW: u32 = 23_224;
const HEL_NURATH_SPELL_SLEEP: u32 = 20_989;
const HEL_NURATH_SPELL_KNOCK_AWAY: u32 = 18_670;
// Shared-enum spells used only by the dreadsteed (`SPELL_BERSERKER_CHARGE`
// 16636, `SPELL_FLAME_BUFFET` 22713, `SPELL_SUMMON_DREADSTEED_SPIRIT`
// 23159) live under the `DREADSTEED_` prefix below.
const DREADSTEED_SPELL_BERSERKER_CHARGE: u32 = 16_636;
const DREADSTEED_SPELL_FLAME_BUFFET: u32 = 22_713;
const DREADSTEED_SPELL_SUMMON_SPIRIT: u32 = 23_159;

// ---- `npc_reste_mana`: ----
const RESTE_SPELL_CHAINLIGHTNING: u32 = 15_659;
const RESTE_SPELL_BLINK: u32 = 14_514;

// ---- `npc_arcane_aberration`: ----
const ABERRATION_SPELL_MANABURN: u32 = 22_936;
const ABERRATION_SPELL_ARCANEBOLT: u32 = 15_979;

// ---- `npc_residual_montruosity`: ----
const RESIDUAL_SPELL_ARCANEBLAST: u32 = 22_940;
const RESIDUAL_SPELL_SUMMON_MANABURSTS: u32 = 22_939;
const RESIDUAL_SPELL_ARCANEBOLT: u32 = 13_748;
const RESIDUAL_NPC_MONTRUOSITY: u32 = 11_484;

// ---- `npc_mizzle_the_crafty`: ----
const MIZZLE_SAY_KILL_KING_1: i32 = 9348;
const MIZZLE_SAY_KILL_KING_2: i32 = 9411;
/// Ctor home.
const MIZZLE_HOME_X: f32 = 816.30;
const MIZZLE_HOME_Y: f32 = 481.80;
const MIZZLE_HOME_Z: f32 = 37.30;
const MIZZLE_HOME_O: f32 = 3.170;
/// `UNIT_NPC_FLAG_GOSSIP`.
const MIZZLE_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;

// ---- `GordokBruteAI`: ----
const BRUTE_SPELL_BACK_HAND: u32 = 6253;
const BRUTE_SPELL_ENRAGE: u32 = 15_716;
const BRUTE_SPELL_BRUISING_BLOW: u32 = 22_572;
const BRUTE_SPELL_PUMMEL: u32 = 15_615;
const BRUTE_SPELL_UPPERCUT: u32 = 18_072;

// ---- `boss_guardsAI`: ----
const GUARDS_SPELL_KNOCK_AWAY: u32 = 10_101;
const GUARDS_SPELL_SHIELD_CHARGE: u32 = 15_749;
const GUARDS_SPELL_STRIKE: u32 = 14_516;
const GUARDS_SPELL_SHIELD_BASH: u32 = 11_972;
const GUARDS_SPELL_ENRAGE: u32 = 8269;
const GUARDS_SPELL_ICE_LOCK: u32 = 22_856;
const GUARDS_EMOTE_ENRAGE: i32 = 9413;
/// `SELECT_FLAG_PLAYER | SELECT_FLAG_IN_LOS`.
const GUARDS_SELECT_FLAG_PLAYER_IN_LOS: u32 = 0x003;
// `SPELL_FENGUS_FEROCITY`:, `SPELL_SLIPKIKS_SAVVY`:,
// `SPELL_MOLDAR_MOXIE`:: never referenced; dropped (unresolved).

// ---- `boss_kromcrushAI`: ----
const KROM_SPELL_RETALIATION: u32 = 22_857;
const KROM_SPELL_MORTAL_CLEAVE: u32 = 22_859;
const KROM_SPELL_INTIMIDATING_SHOUT: u32 = 19_134;
/// `SPELL_ENRAGE` in `goToFengus` resolves to the file-scope
/// `GordokBruteAI` enum value , not a kromcrush enum entry.
/// Wired: read by `kromcrush_go_to_fengus` (tribute arm, called from
/// the gossip-select dispatcher).
const KROM_SPELL_ENRAGE: u32 = 15_716;
const KROM_NPC_GORDOK_REAVER: u32 = 11_450;
const KROM_EMOTE_RETALIATION: i32 = 9477;
const KROM_SAY_AGGRO: i32 = 9418;
const KROM_SAY_CALL_HELP: i32 = 9478;
/// Wired: read by `kromcrush_go_to_fengus` (tribute arm).
const KROM_SAY_GO_FURGUS: i32 = 9416;
const KROM_SAY_FIND_FURGUS: i32 = 9424;
/// `EMOTE_ONESHOT_ROAR`.
const KROM_EMOTE_ONESHOT_ROAR: u32 = 15;
/// `TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN`.
const KROM_TEMPSUMMON_TIMED_OR_CORPSE: u32 = 2;
/// `UNIT_FIELD_FLAGS` bits.
const KROM_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const KROM_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
/// `UNIT_NPC_FLAG_GOSSIP`.
/// Wired: read by `kromcrush_go_to_fengus` (tribute arm).
const KROM_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
// `SPELL_CALL_REAVERS`:: call commented out;
// dropped (unresolved).

// ---- `boss_prince_tortheldrinAI`: ----
const TORTHELDRIN_SPELL_ARCANE_BLAST: u32 = 22_920;
const TORTHELDRIN_SPELL_COUNTERSPELL: u32 = 20_537;
const TORTHELDRIN_SPELL_SUMMON: u32 = 22_995;
const TORTHELDRIN_SPELL_THRASH: u32 = 8876;
const TORTHELDRIN_SPELL_WHIRLWIND: u32 = 15_589;
/// `SELECT_FLAG_PLAYER | SELECT_FLAG_POWER_MANA`.
const TORTHELDRIN_SELECT_FLAG_PLAYER_MANA: u32 = 0x006;

// ---- `boss_alzzin_the_wildshaperAI`: ----
const ALZZIN_NPC_MINION: u32 = 11_460;
/// Wired: read by `alzzin_movement_inform` (point-0 channel).
const ALZZIN_SPELL_DARK_CHANNELING: u32 = 21_157;
const ALZZIN_SPELL_ENERVATE: u32 = 22_661;
const ALZZIN_SPELL_THORNS: u32 = 22_128;
const ALZZIN_SPELL_WITHER: u32 = 22_662;
const ALZZIN_SPELL_DIRE_WOLF_FORM: u32 = 22_660;
const ALZZIN_SPELL_VICIOUS_BITE: u32 = 19_319;
const ALZZIN_SPELL_MANGLE: u32 = 22_689;
const ALZZIN_SPELL_TREE_FORM: u32 = 22_688;
const ALZZIN_SPELL_WILD_REGENERATION: u32 = 7948;
const ALZZIN_SPELL_DISARM: u32 = 22_691;
/// `SPELL_KNOCK_AWAY` resolves to the file-scope `boss_guardsAI`
/// enum value , restated by the alzzin comment.
const ALZZIN_SPELL_KNOCK_AWAY: u32 = 10_101;
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`.
const ALZZIN_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1;
/// `SELECT_FLAG_PLAYER | SELECT_FLAG_POWER_MANA`.
const ALZZIN_SELECT_FLAG_PLAYER_MANA: u32 = 0x006;
/// OOC patrol points.
const ALZZIN_COORDS: [[f32; 3]; 2] = [[274.844, -427.251, -119.962], [262.298, -445.57, -119.962]];
/// Add summon points (: x, y, z, o).
const ALZZIN_MINION_COORDS: [[f32; 4]; 15] = [
    [258.87, -356.773, -106.255, 4.939_28],
    [261.65, -358.587, -105.996, 5.881_76],
    [260.443, -357.273, -106.288, 3.560_47],
    [261.335, -354.319, -105.331, 1.448_62],
    [263.817, -354.068, -105.126, 6.021_39],
    [252.266, -365.229, -109.915, 4.206_24],
    [254.409, -365.498, -109.99, 1.8675],
    [253.869, -362.235, -108.675, 0.331_613],
    [255.764, -362.91, -108.83, 5.096_36],
    [258.411, -360.927, -107.782, 4.886_92],
    [250.652, -370.499, -112.237, 4.206_24],
    [253.022, -371.107, -112.171, 1.8675],
    [250.207, -372.675, -112.839, 0.331_613],
    [252.79, -372.777, -112.676, 5.096_36],
    [251.389, -374.372, -113.371, 4.886_92],
];
/// Form-change mask.
const ALZZIN_PHASE_MASK: [[u8; 2]; 3] = [[1, 2], [0, 2], [0, 1]];

// ---- `boss_ferraAI`: ----
const FERRA_SPELL_CHARGE: u32 = 22_911;
const FERRA_SPELL_MAUL: u32 = 17_156;

// ---- `boss_magister_kalendrisAI`: ----
const KALENDRIS_SPELL_SHADOWFORM: u32 = 22_917;
const KALENDRIS_SPELL_SHADOW_WORD_PAIN: u32 = 17_146;
const KALENDRIS_SPELL_MIND_FLAY: u32 = 22_919;
const KALENDRIS_SPELL_MIND_BLAST: u32 = 17_287;
const KALENDRIS_SPELL_DOMINATE_MIND: u32 = 7645;
/// `SELECT_FLAG_PLAYER`.
const KALENDRIS_SELECT_FLAG_PLAYER: u32 = 0x002;

// ---- `MushgogAI`: ----
const MUSHGOG_SPELL_SPORE_CLOUD: u32 = 22_948;
const MUSHGOG_SPELL_ROOTS: u32 = 12_747;
const MUSHGOG_SPELL_THORN_VOLLEY: u32 = 21_748;
const MUSHGOG_SPELL_ENRAGE: u32 = 8599;
const MUSHGOG_NPC_GRINIBLIX: u32 = 14_395;
/// Black lotus gameobject.
const MUSHGOG_GO_BLACK_LOTUS: u32 = 176_589;
const MUSHGOG_GRINIBLIX_ANNOUNCE_01: i32 = 9502;
/// Raw `SendSpellGo` visual.
const MUSHGOG_SPELL_GO_VISUAL: u32 = 25_681;
// `SPELL_INVOCATION`:: never referenced; dropped (unresolved).

// ---- `TheRazzaAI`: ----
const RAZZA_SPELL_POISON_BOLT: u32 = 22_937;
const RAZZA_SPELL_CHAIN_LIGHTNING: u32 = 16_033;
const RAZZA_NPC_GRINIBLIX: u32 = 14_395;
const RAZZA_GRINIBLIX_ANNOUNCE_02: i32 = 9504;
const RAZZA_GRINIBLIX_ANNOUNCE_03: i32 = 9505;
/// Raw `SendSpellGo` visual.
const RAZZA_SPELL_GO_VISUAL: u32 = 25_681;

// ---- `SkarrTheUnbreakableAI`: ----
const SKARR_SPELL_CLEAVE: u32 = 15_496;
const SKARR_SPELL_MORTAL_STRIKE: u32 = 15_708;
const SKARR_SPELL_KNOCKDOWN: u32 = 16_033;
const SKARR_NPC_GRINIBLIX: u32 = 14_395;
const SKARR_GRINIBLIX_ANNOUNCE_04: i32 = 9507;
/// Raw `SendSpellGo` visual.
const SKARR_SPELL_GO_VISUAL: u32 = 25_681;

// ---- `npc_captured_sprite_darterAI`: ----
const SPRITE_SPELL_MANA_BURN: u32 = 11_981;
/// Run waypoints (: x, y, z).
const SPRITE_MOVE_POINTS: [[f32; 3]; 11] = [
    [-4531.78, 807.5, 59.92],
    [-4513.14, 765.45, 60.72],
    [-4529.44, 825.49, 60.51],
    [-4563.52, 877.13, 61.07],
    [-4578.42, 891.02, 65.79],
    [-4592.71, 890.61, 69.11],
    [-4582.46, 751.2, 49.65],
    [-4572.83, 741.11, 45.69],
    [-4557.85, 730.01, 45.57],
    [-4529.02, 706.96, 60.7],
    [-4515.88, 696.6, 64.38],
];
/// Run-path LUT (: start-point, end-point indexes).
const SPRITE_RUN_PATHS: [[u8; 2]; 11] = [
    [2, 3],
    [2, 4],
    [2, 5],
    [0, 6],
    [0, 7],
    [0, 8],
    [1, 6],
    [1, 7],
    [1, 8],
    [1, 9],
    [1, 10],
];

// ===== state structs (member order; RNG rolls run in `*_reset`) =====

/// `KingGordokAi` state. `m_uiPhase` (write-only `= 0`) is
/// dropped (unresolved); `m_bLinkCheckEnabled` is statically true (build is
/// patch 1.12, `>= WOW_PATCH_109`), so no field.
#[allow(clippy::struct_field_names)]
pub(crate) struct KingGordokAi {
    mortal_strike_timer_ms: u32,
    war_stomp_timer_ms: u32,
    berserker_charge_timer_ms: u32,
    sunder_armor_timer_ms: u32,
    link_check_timer_ms: u32,
}

impl KingGordokAi {
    pub(super) fn new() -> Self {
        Self {
            mortal_strike_timer_ms: 0,
            war_stomp_timer_ms: 0,
            berserker_charge_timer_ms: 0,
            sunder_armor_timer_ms: 0,
            link_check_timer_ms: 0,
        }
    }
}

/// `ChoRushAi` state.
pub(crate) struct ChoRushAi {
    equipment: u8,
    spell_timers_ms: [u32; CHORUSH_MAX_SPELLS],
    in_melee: bool,
    link_check_timer_ms: u32,
    /// One-shot `SAY_KING_DEAD` countdown armed by the instance death
    /// handler (`dm_on_creature_death`: `AddLambdaEventAtOffset(...,
    /// 5000)`); `None` when disarmed.
    pub(super) king_dead_say_ms: Option<u32>,
}

impl ChoRushAi {
    pub(super) fn new() -> Self {
        Self {
            equipment: 0,
            spell_timers_ms: [0; CHORUSH_MAX_SPELLS],
            in_melee: false,
            link_check_timer_ms: 0,
            king_dead_say_ms: None,
        }
    }
}

/// `ImmolTharAi` state.
pub(crate) struct ImmolTharAi {
    trample_timer_ms: u32,
    infected_bite_timer_ms: u32,
    eye_timer_ms: u32,
    portal_timer_ms: u32,
    enrage_timer_ms: u32,
    check_bug_ms: u32,
    engage: bool,
}

impl ImmolTharAi {
    pub(super) fn new() -> Self {
        Self {
            trample_timer_ms: 0,
            infected_bite_timer_ms: 0,
            eye_timer_ms: 0,
            portal_timer_ms: 0,
            enrage_timer_ms: 0,
            check_bug_ms: 0,
            engage: false,
        }
    }
}

/// `TendrisWarpwoodAi` state.
pub(crate) struct TendrisWarpwoodAi {
    trample_timer_ms: u32,
    uppercut_timer_ms: u32,
    grasping_vines_timer_ms: u32,
    invocation_timer_ms: u32,
    aggro_protector: bool,
}

impl TendrisWarpwoodAi {
    pub(super) fn new() -> Self {
        Self {
            trample_timer_ms: 0,
            uppercut_timer_ms: 0,
            grasping_vines_timer_ms: 0,
            invocation_timer_ms: 0,
            aggro_protector: false,
        }
    }
}

/// `ZevrimAi` state.
pub(crate) struct ZevrimAi {
    intense_pain_timer_ms: u32,
    sacrifice_timer_ms: u32,
}

impl ZevrimAi {
    pub(super) fn new() -> Self {
        Self {
            intense_pain_timer_ms: 0,
            sacrifice_timer_ms: 0,
        }
    }
}

/// `LordHelNurathAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct LordHelNurathAi {
    shadow_word_timer_ms: u32,
    veil_of_shadow_timer_ms: u32,
    sleep_timer_ms: u32,
    knock_away_timer_ms: u32,
}

impl LordHelNurathAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_word_timer_ms: 0,
            veil_of_shadow_timer_ms: 0,
            sleep_timer_ms: 0,
            knock_away_timer_ms: 0,
        }
    }
}

/// `XorothianDreadsteedAi` state.
pub(crate) struct XorothianDreadsteedAi {
    charge_timer_ms: u32,
    flame_buffet_timer_ms: u32,
}

impl XorothianDreadsteedAi {
    pub(super) fn new() -> Self {
        Self {
            charge_timer_ms: 0,
            flame_buffet_timer_ms: 0,
        }
    }
}

/// `ResteManaAi` state.
pub(crate) struct ResteManaAi {
    chain_lightning_timer_ms: u32,
    blink_timer_ms: u32,
}

impl ResteManaAi {
    pub(super) fn new() -> Self {
        Self {
            chain_lightning_timer_ms: 0,
            blink_timer_ms: 0,
        }
    }
}

/// `ArcaneAberrationAi` state.
pub(crate) struct ArcaneAberrationAi {
    arcane_bolt_timer_ms: u32,
    mana_burn_done: bool,
}

impl ArcaneAberrationAi {
    pub(super) fn new() -> Self {
        Self {
            arcane_bolt_timer_ms: 0,
            mana_burn_done: false,
        }
    }
}

/// `ResidualMontruosityAi` state.
pub(crate) struct ResidualMontruosityAi {
    arcane_bolt_timer_ms: u32,
    arcane_blast_timer_ms: u32,
}

impl ResidualMontruosityAi {
    pub(super) fn new() -> Self {
        Self {
            arcane_bolt_timer_ms: 0,
            arcane_blast_timer_ms: 0,
        }
    }
}

/// `MizzleTheCraftyAi` state. `spawned` folds the ctor (cpp
/// 835-842: home + walk-home + first say run once at spawn, while the
/// `Reset` is empty).
pub(crate) struct MizzleTheCraftyAi {
    spawned: bool,
    just_reached_home: bool,
}

impl MizzleTheCraftyAi {
    pub(super) fn new() -> Self {
        Self {
            spawned: false,
            just_reached_home: false,
        }
    }
}

/// `GordokBruteAi` state. `m_uiEquipment_id` is captured from the live
/// creature on first reset (ctor Save).
pub(crate) struct GordokBruteAi {
    equipment_id: u32,
    backhand_timer_ms: u32,
    bruising_blow_timer_ms: u32,
    pummel_timer_ms: u32,
    uppercut_timer_ms: u32,
    enrage: bool,
}

impl GordokBruteAi {
    pub(super) fn new() -> Self {
        Self {
            equipment_id: 0,
            backhand_timer_ms: 0,
            bruising_blow_timer_ms: 0,
            pummel_timer_ms: 0,
            uppercut_timer_ms: 0,
            enrage: false,
        }
    }
}

/// `GuardsAi` state.
pub(crate) struct GuardsAi {
    strike_timer_ms: u32,
    shield_charge_timer_ms: u32,
    knock_away_timer_ms: u32,
    shield_bash_timer_ms: u32,
    enrage_used: bool,
    combat_bug_timer_ms: u32,
}

impl GuardsAi {
    pub(super) fn new() -> Self {
        Self {
            strike_timer_ms: 0,
            shield_charge_timer_ms: 0,
            knock_away_timer_ms: 0,
            shield_bash_timer_ms: 0,
            enrage_used: false,
            combat_bug_timer_ms: 0,
        }
    }
}

/// `KromcrushAi` state. `m_uiRetaliation_Timer` is declared
/// but never read or written; dropped (unresolved).
pub(crate) struct KromcrushAi {
    mortal_cleave_timer_ms: u32,
    intimidating_shout_timer_ms: u32,
    retaliation_used: bool,
    call_reavers: bool,
}

impl KromcrushAi {
    pub(super) fn new() -> Self {
        Self {
            mortal_cleave_timer_ms: 0,
            intimidating_shout_timer_ms: 0,
            retaliation_used: false,
            call_reavers: false,
        }
    }
}

/// `PrinceTortheldrinAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct PrinceTortheldrinAi {
    arcane_blast_timer_ms: u32,
    counterspell_timer_ms: u32,
    summon_timer_ms: u32,
    whirlwind_timer_ms: u32,
}

impl PrinceTortheldrinAi {
    pub(super) fn new() -> Self {
        Self {
            arcane_blast_timer_ms: 0,
            counterspell_timer_ms: 0,
            summon_timer_ms: 0,
            whirlwind_timer_ms: 0,
        }
    }
}

/// `AlzzinTheWildshaperAi` state.
pub(crate) struct AlzzinTheWildshaperAi {
    summoned: bool,
    // F6 (JEF-290 S19e appendix): `pub(super)` for the aura-removed
    // loopback test (flag read).
    pub(super) cast_thorns: bool,
    ooc_phase: u8,
    ooc_timer_ms: u32,
    ch_phase: u8,
    phase_timer_ms: u32,
    evade_timer_ms: u32,
    #[allow(dead_code)] // read by NO-DISPATCHER aura_removed
    thorns_timer_ms: u32,
    disarm_timer_ms: u32,
    enervate_timer_ms: u32,
    knock_away_timer_ms: u32,
    mangle_timer_ms: u32,
    vicious_bite_timer_ms: u32,
    wild_regeneration_timer_ms: u32,
    wither_timer_ms: u32,
}

impl AlzzinTheWildshaperAi {
    pub(super) fn new() -> Self {
        Self {
            summoned: false,
            cast_thorns: false,
            ooc_phase: 0,
            ooc_timer_ms: 0,
            ch_phase: 0,
            phase_timer_ms: 0,
            evade_timer_ms: 0,
            thorns_timer_ms: 0,
            disarm_timer_ms: 0,
            enervate_timer_ms: 0,
            knock_away_timer_ms: 0,
            mangle_timer_ms: 0,
            vicious_bite_timer_ms: 0,
            wild_regeneration_timer_ms: 0,
            wither_timer_ms: 0,
        }
    }
}

/// `FerraAi` state.
pub(crate) struct FerraAi {
    charge_timer_ms: u32,
    maul_timer_ms: u32,
}

impl FerraAi {
    pub(super) fn new() -> Self {
        Self {
            charge_timer_ms: 0,
            maul_timer_ms: 0,
        }
    }
}

/// `MagisterKalendrisAi` state. `m_uiShadowformTimer` is
/// declared but never read or written; dropped (unresolved).
pub(crate) struct MagisterKalendrisAi {
    shadow_word_pain_timer_ms: u32,
    mind_flay_timer_ms: u32,
    mind_blast_timer_ms: u32,
    dominate_mind_timer_ms: u32,
    shadowform_used: bool,
    in_melee: bool,
}

impl MagisterKalendrisAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_word_pain_timer_ms: 0,
            mind_flay_timer_ms: 0,
            mind_blast_timer_ms: 0,
            dominate_mind_timer_ms: 0,
            shadowform_used: false,
            in_melee: false,
        }
    }
}

/// `MushgogAi` state.
pub(crate) struct MushgogAi {
    spore_cloud_timer_ms: u32,
    roots_timer_ms: u32,
    thorn_volley_timer_ms: u32,
    invocation_timer_ms: u32,
    enrage: bool,
    aggro: bool,
}

impl MushgogAi {
    pub(super) fn new() -> Self {
        Self {
            spore_cloud_timer_ms: 0,
            roots_timer_ms: 0,
            thorn_volley_timer_ms: 0,
            invocation_timer_ms: 0,
            enrage: false,
            aggro: false,
        }
    }
}

/// `TheRazzaAi` state.
pub(crate) struct TheRazzaAi {
    poison_bolt_timer_ms: u32,
    chain_lightning_timer_ms: u32,
    invocation_timer_ms: u32,
    aggro: bool,
}

impl TheRazzaAi {
    pub(super) fn new() -> Self {
        Self {
            poison_bolt_timer_ms: 0,
            chain_lightning_timer_ms: 0,
            invocation_timer_ms: 0,
            aggro: false,
        }
    }
}

/// `SkarrTheUnbreakableAi` state.
pub(crate) struct SkarrTheUnbreakableAi {
    cleave_timer_ms: u32,
    mortal_strike_timer_ms: u32,
    knockdown_timer_ms: u32,
    invocation_timer_ms: u32,
    aggro: bool,
}

impl SkarrTheUnbreakableAi {
    pub(super) fn new() -> Self {
        Self {
            cleave_timer_ms: 0,
            mortal_strike_timer_ms: 0,
            knockdown_timer_ms: 0,
            invocation_timer_ms: 0,
            aggro: false,
        }
    }
}

/// `npc_kindal_moonweaverAI` state (`feralas.cpp:594-637`):
/// `m_eventStarted`, saved/died sprite counters. The ctor
/// `SetSheath(SHEATH_STATE_UNARMED)` is unported (client-visual
/// only; no sheath writer exists on this path).
pub(crate) struct KindalMoonweaverAi {
    event_started: bool,
    saved_sprite_darter: u8,
    died_sprite_darter: u8,
}

impl KindalMoonweaverAi {
    pub(super) fn new() -> Self {
        Self {
            event_started: false,
            saved_sprite_darter: 0,
            died_sprite_darter: 0,
        }
    }
}

/// `CapturedSpriteDarterAi` state. `m_uiKindalGUID` / `m_uiGateGUID`
/// are written by the kindal escort `BeginEvent` (S12 GO entity).
pub(crate) struct CapturedSpriteDarterAi {
    run: bool,
    event_start: bool,
    run_path: u8,
    move_point: u8,
    run_start_timer_ms: u32,
    mana_burn_timer_ms: u32,
    kindal_guid: ObjectGuid,
    gate_guid: ObjectGuid,
}

impl CapturedSpriteDarterAi {
    pub(super) fn new() -> Self {
        Self {
            run: false,
            event_start: false,
            run_path: 0,
            move_point: 0,
            run_start_timer_ms: 0,
            mana_burn_timer_ms: 0,
            kindal_guid: ObjectGuid::EMPTY,
            gate_guid: ObjectGuid::EMPTY,
        }
    }
}

// ---- `impl Map` creature-script bodies ----

impl Map {
    fn king_gordok_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KingGordokAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::KingGordok(s)) => Some(s),
            _ => None,
        })
    }

    /// `king_gordok_reset`.
    pub(super) fn king_gordok_reset(&mut self, guid: ObjectGuid) {
        let war_stomp = self.rng.urand(7000, 8000);
        let mortal_strike = self.rng.urand(15_000, 25_000);
        let sunder = self.rng.urand(4000, 8000);
        let charge = self.rng.urand(9000, 12_000);
        if let Some(s) = self.king_gordok_state_mut(guid) {
            s.war_stomp_timer_ms = war_stomp;
            s.mortal_strike_timer_ms = mortal_strike;
            s.sunder_armor_timer_ms = sunder;
            s.berserker_charge_timer_ms = charge;
            s.link_check_timer_ms = 2500;
        }
    }

    /// `king_gordok_aggro`.
    pub(super) fn king_gordok_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(KING_GORDOK_SAY_AGGRO, guid, None, -1);
    }

    /// `king_gordok_update` . The link check (cpp
    /// 105-119) is statically enabled: the build is patch 1.12, so the
    /// `sWorld.GetWowPatch >= WOW_PATCH_109` gate is always true.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn king_gordok_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Sunder Armor : the re-arm reads the victim aura stack.
        let sunder_due = {
            let Some(s) = self.king_gordok_state_mut(guid) else {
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
            let _ = self.do_cast_spell_if_can(
                guid,
                KING_GORDOK_SPELL_SUNDER_ARMOR,
                CastTarget::Unit(victim),
            );
            let stacks = self
                .aura_holders(victim)
                .iter()
                .find(|h| h.spell_id == KING_GORDOK_SPELL_SUNDER_ARMOR)
                .map_or(0, |h| h.stack);
            let next = if stacks == 5 {
                self.rng.urand(15_000, 25_000)
            } else {
                self.rng.urand(5000, 15_000)
            };
            if let Some(s) = self.king_gordok_state_mut(guid) {
                s.sunder_armor_timer_ms = next;
            }
        }
        // Mortal Strike.
        let strike_due = {
            let Some(s) = self.king_gordok_state_mut(guid) else {
                return;
            };
            if s.mortal_strike_timer_ms < diff_ms {
                true
            } else {
                s.mortal_strike_timer_ms -= diff_ms;
                false
            }
        };
        let hoist68 = self.rng.urand(12_000, 20_000);
        if strike_due
            && self.do_cast_spell_if_can(
                guid,
                KING_GORDOK_SPELL_MORTAL_STRIKE,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.king_gordok_state_mut(guid)
        {
            s.mortal_strike_timer_ms = hoist68;
        }
        // War Stomp.
        let stomp_due = {
            let Some(s) = self.king_gordok_state_mut(guid) else {
                return;
            };
            if s.war_stomp_timer_ms < diff_ms {
                true
            } else {
                s.war_stomp_timer_ms -= diff_ms;
                false
            }
        };
        let hoist67 = self.rng.urand(20_000, 30_000);
        if stomp_due
            && self.do_cast_spell_if_can(guid, KING_GORDOK_SPELL_WAR_STOMP, CastTarget::SelfCast)
            && let Some(s) = self.king_gordok_state_mut(guid)
        {
            s.war_stomp_timer_ms = hoist67;
        }
        // Berserker Charge : random target past top aggro.
        let charge_due = {
            let Some(s) = self.king_gordok_state_mut(guid) else {
                return;
            };
            if s.berserker_charge_timer_ms < diff_ms {
                true
            } else {
                s.berserker_charge_timer_ms -= diff_ms;
                false
            }
        };
        if charge_due {
            let target = self.select_attacking_target(guid, 0, 1, KING_GORDOK_SELECT_FLAG_PLAYER);
            if let Some(target) = target {
                let hoist66 = self.rng.urand(25_000, 30_000);
                if self.do_cast_spell_if_can(
                    guid,
                    KING_GORDOK_SPELL_BERSERKER_CHARGE,
                    CastTarget::Unit(target),
                ) && let Some(s) = self.king_gordok_state_mut(guid)
                {
                    s.berserker_charge_timer_ms = hoist66;
                }
            }
        }
        // King/Observer link : pull Cho'Rush onto the victim
        // when it idles out of combat.
        let link_due = {
            let Some(s) = self.king_gordok_state_mut(guid) else {
                return;
            };
            if s.link_check_timer_ms < diff_ms {
                true
            } else {
                s.link_check_timer_ms -= diff_ms;
                false
            }
        };
        if link_due {
            if let Some(chorush) = self.dm_get_data64(DM_NPC_CHORUSH) {
                if self.unit_is_alive(chorush) && !self.ai_in_combat(chorush) {
                    self.attack_start(chorush, victim);
                }
            }
            if let Some(s) = self.king_gordok_state_mut(guid) {
                s.link_check_timer_ms = 2500;
            }
        }
    }

    pub(super) fn chorush_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ChoRushAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Chorush(s)) => Some(s),
            _ => None,
        })
    }

    /// `chorush_reset` . The equipment set comes from
    /// the instance (`dm_chorush_equipment`).
    pub(super) fn chorush_reset(&mut self, guid: ObjectGuid) {
        let equipment = self.dm_chorush_equipment();
        let mut rolls = [0u32; CHORUSH_MAX_SPELLS];
        for roll in &mut rolls {
            *roll = self.rng.urand(1000, 2000);
        }
        if let Some(s) = self.chorush_state_mut(guid) {
            s.link_check_timer_ms = 2500;
            s.equipment = equipment;
            s.in_melee = true;
            s.spell_timers_ms = rolls;
        }
        let equip_id = match equipment {
            CHORUSH_SET_MAGE => CHORUSH_EQUIPMENT_MAGE,
            CHORUSH_SET_SHAMAN => CHORUSH_EQUIPMENT_SHAMAN,
            CHORUSH_SET_PRIEST => CHORUSH_EQUIPMENT_PRIEST,
            _ => return,
        };
        self.creature_load_equipment(guid, equip_id);
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = true;
        }
    }

    /// `chorush_update` . The link check is
    /// statically enabled (patch 1.12 `>= WOW_PATCH_109`).
    pub(super) fn chorush_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // King-death say (fires OOC too — it ticks ahead of the combat
        // drive gate).
        let say_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            match s.king_dead_say_ms {
                Some(ms) if ms <= diff_ms => true,
                Some(ms) => {
                    s.king_dead_say_ms = Some(ms - diff_ms);
                    false
                }
                None => false,
            }
        };
        if say_due {
            if let Some(s) = self.chorush_state_mut(guid) {
                s.king_dead_say_ms = None;
            }
            self.do_script_text(CHORUSH_SAY_KING_DEAD, guid, None, -1);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let equipment = self.chorush_state_mut(guid).map_or(0, |s| s.equipment);
        match equipment {
            CHORUSH_SET_MAGE => self.chorush_update_mage(guid, victim, diff_ms),
            CHORUSH_SET_SHAMAN => self.chorush_update_shaman(guid, victim, diff_ms),
            CHORUSH_SET_PRIEST => self.chorush_update_prist(guid, victim, diff_ms),
            _ => {}
        }
        // Observer/King link.
        let link_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.link_check_timer_ms < diff_ms {
                true
            } else {
                s.link_check_timer_ms -= diff_ms;
                false
            }
        };
        if link_due {
            if let Some(king) = self.dm_get_data64(DM_NPC_KING_GORDOK) {
                if !self.ai_in_combat(king) {
                    self.attack_start(king, victim);
                }
            }
            if let Some(s) = self.chorush_state_mut(guid) {
                s.link_check_timer_ms = 2500;
            }
        }
    }

    /// `chorush_update_mage`.
    #[allow(clippy::too_many_lines)] // long update body
    #[allow(clippy::similar_names)]
    fn chorush_update_mage(&mut self, guid: ObjectGuid, victim: ObjectGuid, diff_ms: u32) {
        // Fireball.
        let fireball_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[0] < diff_ms {
                true
            } else {
                s.spell_timers_ms[0] -= diff_ms;
                false
            }
        };
        if fireball_due {
            let in_melee = self.chorush_state_mut(guid).is_some_and(|s| s.in_melee);
            let hoist101a = self.rng.urand(7000, 10_000);
            let hoist101b = self.rng.urand(3000, 4000);
            if self.do_cast_spell_if_can(guid, CHORUSH_SPELL_FIREBALL, CastTarget::Unit(victim))
                && let Some(s) = self.chorush_state_mut(guid)
            {
                s.spell_timers_ms[0] = if in_melee { hoist101a } else { hoist101b };
            }
        }
        // Bloodlust.
        let lust_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[3] < diff_ms {
                true
            } else {
                s.spell_timers_ms[3] -= diff_ms;
                false
            }
        };
        if lust_due {
            let mut target = None;
            if !self.unit_has_aura(guid, CHORUSH_SPELL_BLOODLUST) {
                target = Some(guid);
            }
            if let Some(king) = self.nearest_creature_with_entry(guid, DM_NPC_KING_GORDOK, 30.0) {
                if !self.unit_has_aura(king, CHORUSH_SPELL_BLOODLUST) && self.rng.urand(0, 1) != 0 {
                    target = Some(king);
                }
            }
            if let Some(target) = target {
                let hoist65 = self.rng.urand(10_000, 20_000);
                if self.do_cast_spell_if_can(
                    guid,
                    CHORUSH_SPELL_BLOODLUST,
                    CastTarget::Unit(target),
                ) && let Some(s) = self.chorush_state_mut(guid)
                {
                    s.spell_timers_ms[3] = hoist65;
                }
            }
        }
        // Arcane Explosion : gated on a melee attacker within
        // 8.0 (`chorush_melee_attacker_within`, the in-tree
        // `GetAttackers` reduction).
        let explosion_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[1] < diff_ms {
                true
            } else {
                s.spell_timers_ms[1] -= diff_ms;
                false
            }
        };
        if explosion_due {
            // Arcane Explosion (`boss_gordok_king.cpp:281`): a live
            // attacker within 2D 8.0 (`bot_attackers_of` is the
            // in-tree `GetAttackers` reduction).
            let melee = self.chorush_melee_attacker_within(guid, 8.0);
            if melee {
                let in_melee = self.chorush_state_mut(guid).is_some_and(|s| s.in_melee);
                let hoist = if in_melee {
                    self.rng.urand(9000, 13_000)
                } else {
                    self.rng.urand(15_000, 25_000)
                };
                if self.do_cast_spell_if_can(
                    guid,
                    CHORUSH_SPELL_ARCANE_EXPLOSION,
                    CastTarget::SelfCast,
                ) && let Some(s) = self.chorush_state_mut(guid)
                {
                    s.spell_timers_ms[1] = hoist;
                }
            }
        }
        // Frost Nova : same melee-attacker gate.
        let nova_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[2] < diff_ms {
                true
            } else {
                s.spell_timers_ms[2] -= diff_ms;
                false
            }
        };
        if nova_due {
            // Frost Nova (`boss_gordok_king.cpp:301`): a live attacker
            // within 2D 8.0; re-arm `urand(20000, 30000)` on success.
            if self.chorush_melee_attacker_within(guid, 8.0) {
                let hoist = self.rng.urand(20_000, 30_000);
                if self.do_cast_spell_if_can(guid, CHORUSH_SPELL_FROST_NOVA, CastTarget::SelfCast)
                    && let Some(s) = self.chorush_state_mut(guid)
                {
                    s.spell_timers_ms[2] = hoist;
                }
            }
        }
        self.chorush_melee_dance(guid, victim);
    }

    /// `chorush_update_shaman`.
    #[allow(clippy::too_many_lines)] // long update body
    fn chorush_update_shaman(&mut self, guid: ObjectGuid, victim: ObjectGuid, diff_ms: u32) {
        // Earthgrab Totem : melee attacker within 6.0.
        let totem_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[2] < diff_ms {
                true
            } else {
                s.spell_timers_ms[2] -= diff_ms;
                false
            }
        };
        if totem_due {
            // Earthgrab Totem (`boss_gordok_king.cpp:345`): a live
            // attacker within 2D 6.0; re-arm `urand(20000, 30000)`
            // on success.
            if self.chorush_melee_attacker_within(guid, 6.0) {
                let hoist = self.rng.urand(20_000, 30_000);
                if self.do_cast_spell_if_can(
                    guid,
                    CHORUSH_SPELL_EARTHGRAB_TOTEM,
                    CastTarget::SelfCast,
                ) && let Some(s) = self.chorush_state_mut(guid)
                {
                    s.spell_timers_ms[2] = hoist;
                }
            }
        }
        // Healing Wave.
        let wave_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[3] < diff_ms {
                true
            } else {
                s.spell_timers_ms[3] -= diff_ms;
                false
            }
        };
        if wave_due {
            let target = self
                .lowest_hp_friendly(guid, 40.0, 15_000, None)
                .or_else(|| {
                    if self.creature_health_percent(guid) < 50.0 {
                        Some(guid)
                    } else {
                        None
                    }
                });
            if let Some(target) = target {
                let hoist64 = self.rng.urand(10_000, 15_000);
                if self.do_cast_spell_if_can(
                    guid,
                    CHORUSH_SPELL_HEALING_WAVE,
                    CastTarget::Unit(target),
                ) && let Some(s) = self.chorush_state_mut(guid)
                {
                    s.spell_timers_ms[3] = hoist64;
                }
            }
        }
        // Lightning Bolt.
        let bolt_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[0] < diff_ms {
                true
            } else {
                s.spell_timers_ms[0] -= diff_ms;
                false
            }
        };
        if bolt_due {
            let in_melee = self.chorush_state_mut(guid).is_some_and(|s| s.in_melee);
            let melee_cd_ms = self.rng.urand(7000, 10_000);
            let ranged_cd_ms = self.rng.urand(3000, 4000);
            if self.do_cast_spell_if_can(
                guid,
                CHORUSH_SPELL_LIGHTNING_BOLT,
                CastTarget::Unit(victim),
            ) && let Some(s) = self.chorush_state_mut(guid)
            {
                s.spell_timers_ms[0] = if in_melee { melee_cd_ms } else { ranged_cd_ms };
            }
        }
        // Chain Lightning.
        let chain_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[1] < diff_ms {
                true
            } else {
                s.spell_timers_ms[1] -= diff_ms;
                false
            }
        };
        let hoist63 = self.rng.urand(15_000, 25_000);
        if chain_due
            && self.do_cast_spell_if_can(
                guid,
                CHORUSH_SPELL_CHAIN_LIGHTNING,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.chorush_state_mut(guid)
        {
            s.spell_timers_ms[1] = hoist63;
        }
        self.chorush_melee_dance(guid, victim);
    }

    /// `chorush_update_prist`.
    #[allow(clippy::too_many_lines)] // long update body
    #[allow(clippy::similar_names)]
    fn chorush_update_prist(&mut self, guid: ObjectGuid, victim: ObjectGuid, diff_ms: u32) {
        // Heal.
        let heal_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[3] < diff_ms {
                true
            } else {
                s.spell_timers_ms[3] -= diff_ms;
                false
            }
        };
        if heal_due {
            let target = self
                .lowest_hp_friendly(guid, 40.0, 15_000, None)
                .or_else(|| {
                    if self.creature_health_percent(guid) < 50.0 {
                        Some(guid)
                    } else {
                        None
                    }
                });
            if let Some(target) = target {
                let hoist62 = self.rng.urand(10_000, 15_000);
                if self.do_cast_spell_if_can(guid, CHORUSH_SPELL_HEAL, CastTarget::Unit(target))
                    && let Some(s) = self.chorush_state_mut(guid)
                {
                    s.spell_timers_ms[3] = hoist62;
                }
            }
        }
        // Mind Blast.
        let blast_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[0] < diff_ms {
                true
            } else {
                s.spell_timers_ms[0] -= diff_ms;
                false
            }
        };
        if blast_due {
            let in_melee = self.chorush_state_mut(guid).is_some_and(|s| s.in_melee);
            let hoist102a = self.rng.urand(7000, 10_000);
            let hoist102b = self.rng.urand(2000, 3000);
            if self.do_cast_spell_if_can(guid, CHORUSH_SPELL_MIND_BLAST, CastTarget::Unit(victim))
                && let Some(s) = self.chorush_state_mut(guid)
            {
                s.spell_timers_ms[0] = if in_melee { hoist102a } else { hoist102b };
            }
        }
        // Power Word: Shield . `FindLowestHpFriendlyUnit(40.0f)`
        // passes the default deficit; the helper maps 0 to 50.
        let shield_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[1] < diff_ms {
                true
            } else {
                s.spell_timers_ms[1] -= diff_ms;
                false
            }
        };
        if shield_due {
            if let Some(target) = self.lowest_hp_friendly(guid, 40.0, 0, None) {
                let hoist61 = self.rng.urand(17_000, 22_000);
                if self.do_cast_spell_if_can(
                    guid,
                    CHORUSH_SPELL_POWER_WORD_SHIELD,
                    CastTarget::Unit(target),
                ) && let Some(s) = self.chorush_state_mut(guid)
                {
                    s.spell_timers_ms[1] = hoist61;
                }
            }
        }
        // Psychic Scream : melee attacker within 8.0.
        let scream_due = {
            let Some(s) = self.chorush_state_mut(guid) else {
                return;
            };
            if s.spell_timers_ms[2] < diff_ms {
                true
            } else {
                s.spell_timers_ms[2] -= diff_ms;
                false
            }
        };
        if scream_due {
            // Psychic Scream (`boss_gordok_king.cpp:456`): a live
            // attacker within 2D 8.0; re-arm `urand(15000, 20000)`
            // on success.
            if self.chorush_melee_attacker_within(guid, 8.0) {
                let hoist = self.rng.urand(15_000, 20_000);
                if self.do_cast_spell_if_can(
                    guid,
                    CHORUSH_SPELL_PSYCHIC_SCREAM,
                    CastTarget::SelfCast,
                ) && let Some(s) = self.chorush_state_mut(guid)
                {
                    s.spell_timers_ms[2] = hoist;
                }
            }
        }
        self.chorush_melee_dance(guid, victim);
    }

    /// Attacker-set proximity scan shared by the Cho'Rush melee-gated
    /// casts (`boss_gordok_king.cpp:281` shape): whether a live
    /// attacker (`bot_attackers_of`, the in-tree `GetAttackers`
    /// reduction) sits within 2D `range`.
    fn chorush_melee_attacker_within(&self, guid: ObjectGuid, range: f32) -> bool {
        let Some(me) = self.unit_position(guid) else {
            return false;
        };
        self.bot_attackers_of(guid).into_iter().any(|a| {
            self.unit_position(a).is_some_and(|p| {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                dx * dx + dy * dy <= range * range
            })
        })
    }

    /// Shared melee/range dance.
    /// `IsCombatMovementEnabled` is `ai.combat_movement`; `DoStartMovement`
    /// re-chases, `DoStartNoMovement` stops (facing unmodeled).
    fn chorush_melee_dance(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let in_melee = self.chorush_state_mut(guid).is_some_and(|s| s.in_melee);
        let combat_movement = self.ai.get(&guid).is_some_and(|ai| ai.combat_movement);
        let dist2d = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                (dx * dx + dy * dy).sqrt()
            }
            _ => 0.0,
        };
        // Dance gates (`boss_gordok_king.cpp:313`): LOS plus 5%
        // mana in both arms. `GetPowerPercent` has no `Map` helper;
        // the exact rational comparison folds out of the existing
        // power accessors inline (no division truncation, no casts).
        let los = self.object_los_clear(guid, victim);
        let mana_low = self.unit_base(guid).is_some_and(|u| {
            let max = u.max_power(mangos_entities::unit::POWER_MANA);
            max != 0
                && u64::from(u.power(mangos_entities::unit::POWER_MANA)) * 100 < u64::from(max) * 5
        });
        if !combat_movement {
            if !in_melee && (dist2d < 5.0 || dist2d > 30.0 || !los || mana_low) {
                if let Some(ai) = self.ai.get_mut(&guid) {
                    ai.combat_movement = true;
                }
                self.creature_move_chase(guid, victim, 0.0, 0.0);
                if let Some(s) = self.chorush_state_mut(guid) {
                    s.in_melee = true;
                }
            }
        } else if in_melee && (5.0..=30.0).contains(&dist2d) && los && !mana_low {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = false;
            }
            self.stop_moving(guid);
            if let Some(s) = self.chorush_state_mut(guid) {
                s.in_melee = false;
            }
        }
    }

    fn immol_thar_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ImmolTharAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ImmolThar(s)) => Some(s),
            _ => None,
        })
    }

    /// `immol_thar_reset`.
    pub(super) fn immol_thar_reset(&mut self, guid: ObjectGuid) {
        let trample = self.rng.urand(5000, 9000);
        let bite = self.rng.urand(2000, 4000);
        let eye = self.rng.urand(7000, 12_000);
        let portal = self.rng.urand(10_000, 14_000);
        if let Some(s) = self.immol_thar_state_mut(guid) {
            s.enrage_timer_ms = 50_000;
            s.trample_timer_ms = trample;
            s.infected_bite_timer_ms = bite;
            s.eye_timer_ms = eye;
            s.portal_timer_ms = portal;
            s.check_bug_ms = 0;
            s.engage = false;
        }
    }

    /// `immol_thar_enter_evade` pre-base.
    #[allow(clippy::unused_self)]
    pub(super) fn immol_thar_enter_evade(&mut self, _guid: ObjectGuid) {
        // NOTE: `RemoveGuardians` removes guardian-type pets;
        // temp-summon guardian typing is an explicit Tier-1 non-goal
        // (`pets.rs`), so the call is a no-op here. The base evade
        // runs in the dispatcher after this hook.
    }

    /// `immol_thar_aggro`.
    pub(super) fn immol_thar_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if let Some(s) = self.immol_thar_state_mut(guid) {
            if !s.engage {
                s.engage = true;
            }
        }
    }

    /// `immol_thar_just_died`.
    pub(super) fn immol_thar_just_died(&mut self, _guid: ObjectGuid) {
        self.dm_set_data(DM_TYPE_IMMOL_THAR, DONE);
    }

    /// Immol'thar update. The `manage_timer`
    /// fold (`timer < diff` due with re-arm, else decrement) is implemented
    /// per timer in the standard shape; it evaluates the cooldown
    /// `urand` every tick while this portal rolls on fire (unresolved).
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn immol_thar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            // OOC pathfinding-bug reset . The drive above already
            // ran its own no-target handling; the 5s self-reset below
            // preserves the remainder.
            let overdue = {
                let Some(s) = self.immol_thar_state_mut(guid) else {
                    return;
                };
                s.check_bug_ms = s.check_bug_ms.saturating_add(diff_ms);
                s.check_bug_ms > 5000
            };
            if overdue {
                self.enter_evade_mode(guid);
                // `CombatStop` + full-heal : the stop is
                // subsumed by the evade above (superset); the heal is
                // explicit.
                let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
                let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
            }
            return;
        };
        if let Some(s) = self.immol_thar_state_mut(guid) {
            s.check_bug_ms = 0;
        }
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        // Trample.
        let trample_due = {
            let hoist60 = self.rng.urand(9000, 14_000);
            let Some(s) = self.immol_thar_state_mut(guid) else {
                return;
            };
            if s.trample_timer_ms < diff_ms {
                s.trample_timer_ms = hoist60;
                true
            } else {
                s.trample_timer_ms -= diff_ms;
                false
            }
        };
        if trample_due {
            let _ = self.do_cast_spell_if_can(guid, IMMOL_THAR_SPELL_TRAMPLE, CastTarget::SelfCast);
        }
        // Infected Bite.
        let bite_due = {
            let hoist59 = self.rng.urand(8000, 12_000);
            let Some(s) = self.immol_thar_state_mut(guid) else {
                return;
            };
            if s.infected_bite_timer_ms < diff_ms {
                s.infected_bite_timer_ms = hoist59;
                true
            } else {
                s.infected_bite_timer_ms -= diff_ms;
                false
            }
        };
        if bite_due {
            let _ = self.do_cast_spell_if_can(
                guid,
                IMMOL_THAR_SPELL_INFECTED_BITE,
                CastTarget::Unit(victim),
            );
        }
        // Eye of Immol'Thar summon.
        let eye_due = {
            let hoist58 = self.rng.urand(15_000, 22_000);
            let Some(s) = self.immol_thar_state_mut(guid) else {
                return;
            };
            if s.eye_timer_ms < diff_ms {
                s.eye_timer_ms = hoist58;
                true
            } else {
                s.eye_timer_ms -= diff_ms;
                false
            }
        };
        if eye_due {
            let at = self.unit_position(guid).unwrap_or_default();
            if let Some(eye) = self.summon_creature(
                IMMOL_THAR_NPC_EYE,
                at,
                guid,
                IMMOL_THAR_TEMPSUMMON_TIMED_OOC,
                5000,
            ) {
                self.send_spell_go_simple(guid, IMMOL_THAR_SPELL_GO_VISUAL, eye);
                self.enter_combat(eye, victim);
            }
        }
        // Portal pull.
        let portal_due = {
            let hoist57 = self.rng.urand(17_000, 24_000);
            let Some(s) = self.immol_thar_state_mut(guid) else {
                return;
            };
            if s.portal_timer_ms < diff_ms {
                s.portal_timer_ms = hoist57;
                true
            } else {
                s.portal_timer_ms -= diff_ms;
                false
            }
        };
        if portal_due {
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0) {
                let me = self.unit_position(guid).unwrap_or_default();
                let facing = self.object_position(target).map_or(0.0, |p| p.o);
                let at = Position::new(me.x, me.y, me.z + 1.0, facing);
                self.send_spell_go_simple(guid, IMMOL_THAR_SPELL_GO_VISUAL, target);
                if target.is_player() {
                    self.teleport_player_in_map(target, at);
                } else {
                    self.teleport_creature_in_map(target, at);
                }
                self.modify_threat_percent_of(guid, target, -100);
            }
        }
        // Enrage : aura-latched triggered cast.
        let enrage_due = {
            let Some(s) = self.immol_thar_state_mut(guid) else {
                return;
            };
            if s.enrage_timer_ms < diff_ms {
                true
            } else {
                s.enrage_timer_ms -= diff_ms;
                false
            }
        };
        if enrage_due {
            let engaged = self.immol_thar_state_mut(guid).is_some_and(|s| s.engage);
            if engaged && !self.unit_has_aura(guid, IMMOL_THAR_SPELL_ENRAGE) {
                let _ = self.cast_spell(
                    guid,
                    IMMOL_THAR_SPELL_ENRAGE,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
        }
    }

    fn tendris_warpwood_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TendrisWarpwoodAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TendrisWarpwood(s)) => Some(s),
            _ => None,
        })
    }

    /// `tendris_warpwood_reset`.
    pub(super) fn tendris_warpwood_reset(&mut self, guid: ObjectGuid) {
        let trample = self.rng.urand(5000, 9000);
        let uppercut = self.rng.urand(2000, 4000);
        let vines = self.rng.urand(9000, 12_000);
        if let Some(s) = self.tendris_warpwood_state_mut(guid) {
            s.invocation_timer_ms = 0;
            s.trample_timer_ms = trample;
            s.uppercut_timer_ms = uppercut;
            s.grasping_vines_timer_ms = vines;
            s.aggro_protector = false;
        }
    }

    /// `tendris_warpwood_aggro` . The patch gate
    /// (`>= WOW_PATCH_110`) is statically true on this build.
    pub(super) fn tendris_warpwood_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let called = self
            .tendris_warpwood_state_mut(guid)
            .is_some_and(|s| s.aggro_protector);
        if called {
            return;
        }
        // Living ironbark protectors join zone-wide.
        let me = self.unit_position(guid).unwrap_or_default();
        let mut protectors = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != TENDRIS_NPC_IRONBARK_PROTECTOR {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                let dz = p.z - me.z;
                if dx * dx + dy * dy + dz * dz <= 1800.0 * 1800.0 {
                    protectors.push(*g);
                }
            }
        }
        for protector in protectors {
            if self.unit_is_alive(protector) {
                self.set_in_combat_with_zone(protector);
            }
        }
        if let Some(s) = self.tendris_warpwood_state_mut(guid) {
            s.aggro_protector = true;
        }
        self.do_script_text(TENDRIS_SAY_AGGRO, guid, None, -1);
    }

    /// `tendris_warpwood_attack_start` override . The base
    /// chase sync already ran in the drive before this hook; the override
    /// only records instance aggro.
    pub(super) fn tendris_warpwood_attack_start(&mut self, _guid: ObjectGuid, _victim: ObjectGuid) {
        self.dm_set_data(DM_DATA_TENDRIS_AGGRO, IN_PROGRESS);
    }

    /// `tendris_warpwood_just_died` (`boss_tendris_warpwood.cpp:50`:
    /// summon the ancient equine spirit at the killer position +
    /// orientation (self position when the killer is unknown).
    pub(super) fn tendris_warpwood_just_died(
        &mut self,
        guid: ObjectGuid,
        killer: Option<ObjectGuid>,
    ) {
        let at = killer
            .and_then(|k| self.unit_position(k))
            .or_else(|| self.unit_position(guid))
            .unwrap_or_default();
        let _ = self.summon_creature(
            TENDRIS_NPC_ANCIENT_EQUINE_SPIRIT,
            at,
            guid,
            TENDRIS_TEMPSUMMON_CORPSE_TIMED,
            60_000,
        );
    }

    /// `tendris_warpwood_update` . Same `ManageTimer`
    /// fold note as `immol_thar_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn tendris_warpwood_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        // Trample.
        let trample_due = {
            let hoist56 = self.rng.urand(9000, 14_000);
            let Some(s) = self.tendris_warpwood_state_mut(guid) else {
                return;
            };
            if s.trample_timer_ms < diff_ms {
                s.trample_timer_ms = hoist56;
                true
            } else {
                s.trample_timer_ms -= diff_ms;
                false
            }
        };
        if trample_due {
            let _ = self.do_cast_spell_if_can(guid, TENDRIS_SPELL_TRAMPLE, CastTarget::SelfCast);
        }
        // Uppercut.
        let uppercut_due = {
            let hoist55 = self.rng.urand(12_000, 15_000);
            let Some(s) = self.tendris_warpwood_state_mut(guid) else {
                return;
            };
            if s.uppercut_timer_ms < diff_ms {
                s.uppercut_timer_ms = hoist55;
                true
            } else {
                s.uppercut_timer_ms -= diff_ms;
                false
            }
        };
        if uppercut_due {
            let _ =
                self.do_cast_spell_if_can(guid, TENDRIS_SPELL_UPPERCUT, CastTarget::Unit(victim));
        }
        // Grasping Vines.
        let vines_due = {
            let hoist54 = self.rng.urand(17_000, 22_000);
            let Some(s) = self.tendris_warpwood_state_mut(guid) else {
                return;
            };
            if s.grasping_vines_timer_ms < diff_ms {
                s.grasping_vines_timer_ms = hoist54;
                true
            } else {
                s.grasping_vines_timer_ms -= diff_ms;
                false
            }
        };
        if vines_due {
            let _ =
                self.do_cast_spell_if_can(guid, TENDRIS_SPELL_GRASPING_VINES, CastTarget::SelfCast);
        }
        // Enrage below 30% : aura-latched triggered cast.
        if self.creature_health_percent(guid) < 30.0
            && !self.unit_has_aura(guid, TENDRIS_SPELL_ENRAGE)
        {
            let _ = self.cast_spell(
                guid,
                TENDRIS_SPELL_ENRAGE,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        // Victim pull + root : only past 7.0, and the timer
        // re-arms only on a pull.
        let invocation_due = {
            let Some(s) = self.tendris_warpwood_state_mut(guid) else {
                return;
            };
            if s.invocation_timer_ms < diff_ms {
                true
            } else {
                s.invocation_timer_ms -= diff_ms;
                false
            }
        };
        if invocation_due {
            let far = match (self.unit_position(guid), self.unit_position(victim)) {
                (Some(a), Some(b)) => crate::visibility::dist3d(a, b) > 7.0,
                _ => false,
            };
            if far {
                let me = self.unit_position(guid).unwrap_or_default();
                let facing = self.object_position(victim).map_or(0.0, |p| p.o);
                let at = Position::new(me.x, me.y, me.z + 1.0, facing);
                self.send_spell_go_simple(guid, TENDRIS_SPELL_GO_VISUAL, victim);
                if victim.is_player() {
                    self.teleport_player_in_map(victim, at);
                } else {
                    self.teleport_creature_in_map(victim, at);
                }
                let hoist53 = self.rng.urand(10_000, 15_000);
                if let Some(s) = self.tendris_warpwood_state_mut(guid) {
                    s.invocation_timer_ms = hoist53;
                }
                let _ = self.do_cast_spell_if_can(
                    guid,
                    TENDRIS_SPELL_ENCHEVETREMENT,
                    CastTarget::Unit(victim),
                );
            }
        }
    }

    fn zevrim_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ZevrimAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Zevrim(s)) => Some(s),
            _ => None,
        })
    }

    /// `zevrim_reset`.
    pub(super) fn zevrim_reset(&mut self, guid: ObjectGuid) {
        let pain = self.rng.urand(5000, 9000);
        let sacrifice = self.rng.urand(9000, 12_000);
        if let Some(s) = self.zevrim_state_mut(guid) {
            s.intense_pain_timer_ms = pain;
            s.sacrifice_timer_ms = sacrifice;
        }
    }

    /// `zevrim_just_died`.
    pub(super) fn zevrim_just_died(&mut self, _guid: ObjectGuid) {
        self.dm_set_data(DM_TYPE_BOSS_ZEVRIM, DONE);
    }

    /// `zevrim_update` . Neither spell uses the
    /// victim (self-cast pain, random-target sacrifice).
    pub(super) fn zevrim_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        // Intensive Pain : unconditional re-arm.
        let pain_due = {
            let Some(s) = self.zevrim_state_mut(guid) else {
                return;
            };
            if s.intense_pain_timer_ms < diff_ms {
                true
            } else {
                s.intense_pain_timer_ms -= diff_ms;
                false
            }
        };
        if pain_due {
            let _ =
                self.do_cast_spell_if_can(guid, ZEVRIM_SPELL_INTENSIVE_PAIN, CastTarget::SelfCast);
            let hoist52 = self.rng.urand(20_000, 26_000);
            if let Some(s) = self.zevrim_state_mut(guid) {
                s.intense_pain_timer_ms = hoist52;
            }
        }
        // Sacrifice : random non-pet target; the timer only
        // re-arms when such a target is picked.
        let sacrifice_due = {
            let Some(s) = self.zevrim_state_mut(guid) else {
                return;
            };
            if s.sacrifice_timer_ms < diff_ms {
                true
            } else {
                s.sacrifice_timer_ms -= diff_ms;
                false
            }
        };
        if sacrifice_due {
            let target = self
                .select_attacking_target(guid, 0, 0, ZEVRIM_SELECT_FLAG_NO_TOTEM)
                .filter(|t| !self.is_pet(*t));
            if let Some(target) = target {
                let _ = self.do_cast_spell_if_can(
                    guid,
                    ZEVRIM_SPELL_SACRIFICE,
                    CastTarget::Unit(target),
                );
                let hoist51 = self.rng.urand(15_000, 18_000);
                if let Some(s) = self.zevrim_state_mut(guid) {
                    s.sacrifice_timer_ms = hoist51;
                }
            }
        }
    }

    fn lord_hel_nurath_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut LordHelNurathAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::LordHelNurath(s)) => Some(s),
            _ => None,
        })
    }

    /// `lord_hel_nurath_reset`.
    pub(super) fn lord_hel_nurath_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.lord_hel_nurath_state_mut(guid) {
            s.shadow_word_timer_ms = 28_000;
            s.veil_of_shadow_timer_ms = 16_000;
            s.sleep_timer_ms = 21_000;
            s.knock_away_timer_ms = 20_000;
        }
    }

    /// `lord_hel_nurath_update`.
    pub(super) fn lord_hel_nurath_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Shadow Word.
        let word_due = {
            let Some(s) = self.lord_hel_nurath_state_mut(guid) else {
                return;
            };
            if s.shadow_word_timer_ms < diff_ms {
                true
            } else {
                s.shadow_word_timer_ms -= diff_ms;
                false
            }
        };
        let hoist50 = self.rng.urand(10_000, 30_000);
        if word_due
            && self.do_cast_spell_if_can(
                guid,
                HEL_NURATH_SPELL_SHADOW_WORD,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.lord_hel_nurath_state_mut(guid)
        {
            s.shadow_word_timer_ms = hoist50;
        }
        // Veil of Shadow.
        let veil_due = {
            let Some(s) = self.lord_hel_nurath_state_mut(guid) else {
                return;
            };
            if s.veil_of_shadow_timer_ms < diff_ms {
                true
            } else {
                s.veil_of_shadow_timer_ms -= diff_ms;
                false
            }
        };
        let hoist49 = self.rng.urand(20_000, 85_000);
        if veil_due
            && self.do_cast_spell_if_can(
                guid,
                HEL_NURATH_SPELL_VEIL_OF_SHADOW,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.lord_hel_nurath_state_mut(guid)
        {
            s.veil_of_shadow_timer_ms = hoist49;
        }
        // Sleep : random target.
        let sleep_due = {
            let Some(s) = self.lord_hel_nurath_state_mut(guid) else {
                return;
            };
            if s.sleep_timer_ms < diff_ms {
                true
            } else {
                s.sleep_timer_ms -= diff_ms;
                false
            }
        };
        if sleep_due {
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0) {
                let hoist48 = self.rng.urand(15_000, 36_000);
                if self.do_cast_spell_if_can(guid, HEL_NURATH_SPELL_SLEEP, CastTarget::Unit(target))
                    && let Some(s) = self.lord_hel_nurath_state_mut(guid)
                {
                    s.sleep_timer_ms = hoist48;
                }
            }
        }
        // Knock Away.
        let knock_due = {
            let Some(s) = self.lord_hel_nurath_state_mut(guid) else {
                return;
            };
            if s.knock_away_timer_ms < diff_ms {
                true
            } else {
                s.knock_away_timer_ms -= diff_ms;
                false
            }
        };
        let hoist47 = self.rng.urand(6000, 10_000);
        if knock_due
            && self.do_cast_spell_if_can(
                guid,
                HEL_NURATH_SPELL_KNOCK_AWAY,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.lord_hel_nurath_state_mut(guid)
        {
            s.knock_away_timer_ms = hoist47;
        }
    }

    fn xorothian_dreadsteed_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut XorothianDreadsteedAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::XorothianDreadsteed(s)) => Some(s),
            _ => None,
        })
    }

    /// `xorothian_dreadsteed_reset`.
    pub(super) fn xorothian_dreadsteed_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.xorothian_dreadsteed_state_mut(guid) {
            s.charge_timer_ms = 8000;
            s.flame_buffet_timer_ms = 10_000;
        }
    }

    /// `xorothian_dreadsteed_just_died`: triggered spirit
    /// summon on self.
    pub(super) fn xorothian_dreadsteed_just_died(&mut self, guid: ObjectGuid) {
        let _ = self.cast_spell(
            guid,
            DREADSTEED_SPELL_SUMMON_SPIRIT,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `xorothian_dreadsteed_update`.
    pub(super) fn xorothian_dreadsteed_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Charge : random target.
        let charge_due = {
            let Some(s) = self.xorothian_dreadsteed_state_mut(guid) else {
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
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0) {
                let hoist46 = self.rng.urand(10_000, 18_000);
                if self.do_cast_spell_if_can(
                    guid,
                    DREADSTEED_SPELL_BERSERKER_CHARGE,
                    CastTarget::Unit(target),
                ) && let Some(s) = self.xorothian_dreadsteed_state_mut(guid)
                {
                    s.charge_timer_ms = hoist46;
                }
            }
        }
        // Flame Buffet.
        let buffet_due = {
            let Some(s) = self.xorothian_dreadsteed_state_mut(guid) else {
                return;
            };
            if s.flame_buffet_timer_ms < diff_ms {
                true
            } else {
                s.flame_buffet_timer_ms -= diff_ms;
                false
            }
        };
        let hoist45 = self.rng.urand(7000, 12_000);
        if buffet_due
            && self.do_cast_spell_if_can(
                guid,
                DREADSTEED_SPELL_FLAME_BUFFET,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.xorothian_dreadsteed_state_mut(guid)
        {
            s.flame_buffet_timer_ms = hoist45;
        }
    }

    fn reste_mana_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ResteManaAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ResteMana(s)) => Some(s),
            _ => None,
        })
    }

    /// `reste_mana_reset`.
    pub(super) fn reste_mana_reset(&mut self, guid: ObjectGuid) {
        let blink = self.rng.urand(12_000, 23_000);
        let chain = self.rng.urand(2000, 6000);
        if let Some(s) = self.reste_mana_state_mut(guid) {
            s.blink_timer_ms = blink;
            s.chain_lightning_timer_ms = chain;
        }
        // Recorded deviation (S19e, `instance_dire_maul.cpp:586`):
        // `ApplySpellImmune(0, IMMUNITY_SCHOOL, SPELL_SCHOOL_MASK_ARCANE,
        // true)` has no immunity seam (S19b twin precedent, `boss_twinemperors.cpp:645`).
    }

    /// `reste_mana_just_died`.
    pub(super) fn reste_mana_just_died(&mut self, guid: ObjectGuid) {
        self.dm_set_data64(DM_TYPE_CRISTAL_EVENT, guid);
    }

    /// `reste_mana_update` . Each due branch returns
    /// early (616), skipping the later spells that tick.
    pub(super) fn reste_mana_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        // Blink : casts on the victim, then returns.
        if let Some(s) = self.reste_mana_state_mut(guid) {
            if s.blink_timer_ms < diff_ms {
                let _ =
                    self.do_cast_spell_if_can(guid, RESTE_SPELL_BLINK, CastTarget::Unit(victim));
                if let Some(s) = self.reste_mana_state_mut(guid) {
                    s.blink_timer_ms = 6000;
                }
                return;
            }
            s.blink_timer_ms -= diff_ms;
        } else {
            return;
        }
        // Chain Lightning.
        if let Some(s) = self.reste_mana_state_mut(guid) {
            if s.chain_lightning_timer_ms < diff_ms {
                let _ = self.do_cast_spell_if_can(
                    guid,
                    RESTE_SPELL_CHAINLIGHTNING,
                    CastTarget::Unit(victim),
                );
                if let Some(s) = self.reste_mana_state_mut(guid) {
                    s.chain_lightning_timer_ms = 6000;
                }
                return;
            }
            s.chain_lightning_timer_ms -= diff_ms;
        }
    }

    fn arcane_aberration_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ArcaneAberrationAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ArcaneAberration(s)) => Some(s),
            _ => None,
        })
    }

    /// `arcane_aberration_reset`.
    pub(super) fn arcane_aberration_reset(&mut self, guid: ObjectGuid) {
        let bolt = self.rng.urand(0, 400);
        if let Some(s) = self.arcane_aberration_state_mut(guid) {
            s.arcane_bolt_timer_ms = bolt;
            s.mana_burn_done = false;
        }
        // Recorded deviation (S19e, `instance_dire_maul.cpp:649`):
        // `ApplySpellImmune(0, IMMUNITY_SCHOOL, SPELL_SCHOOL_MASK_ARCANE,
        // true)` has no immunity seam (S19b twin precedent, `boss_twinemperors.cpp:645`).
    }

    /// `arcane_aberration_just_died`.
    pub(super) fn arcane_aberration_just_died(&mut self, guid: ObjectGuid) {
        self.dm_set_data64(DM_TYPE_CRISTAL_EVENT, guid);
    }

    /// `arcane_aberration_damage_taken`: hits above 5%
    /// are ignored ; one self Mana Burn total.
    pub(super) fn arcane_aberration_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        if self.creature_health_percent(guid) > 5.0 {
            return;
        }
        let done = self
            .arcane_aberration_state_mut(guid)
            .is_some_and(|s| s.mana_burn_done);
        if !done {
            let _ =
                self.do_cast_spell_if_can(guid, ABERRATION_SPELL_MANABURN, CastTarget::SelfCast);
            if let Some(s) = self.arcane_aberration_state_mut(guid) {
                s.mana_burn_done = true;
            }
        }
    }

    /// `arcane_aberration_update`.
    pub(super) fn arcane_aberration_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        // Arcane Bolt : due branch returns early.
        if let Some(s) = self.arcane_aberration_state_mut(guid) {
            if s.arcane_bolt_timer_ms < diff_ms {
                let _ = self.do_cast_spell_if_can(
                    guid,
                    ABERRATION_SPELL_ARCANEBOLT,
                    CastTarget::Unit(victim),
                );
                let hoist44 = self.rng.urand(2400, 3800);
                if let Some(s) = self.arcane_aberration_state_mut(guid) {
                    s.arcane_bolt_timer_ms = hoist44;
                }
                return;
            }
            s.arcane_bolt_timer_ms -= diff_ms;
        }
    }

    fn residual_montruosity_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut ResidualMontruosityAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ResidualMontruosity(s)) => Some(s),
            _ => None,
        })
    }

    /// `residual_montruosity_reset`.
    pub(super) fn residual_montruosity_reset(&mut self, guid: ObjectGuid) {
        let blast = self.rng.urand(1000, 2500);
        let bolt = self.rng.urand(0, 400);
        if let Some(s) = self.residual_montruosity_state_mut(guid) {
            s.arcane_blast_timer_ms = blast;
            s.arcane_bolt_timer_ms = bolt;
        }
        // Recorded deviation (S19e, `instance_dire_maul.cpp:716`):
        // `ApplySpellImmune(0, IMMUNITY_SCHOOL, SPELL_SCHOOL_MASK_ARCANE,
        // true)` has no immunity seam (S19b twin precedent, `boss_twinemperors.cpp:645`).
    }

    /// `residual_montruosity_just_died`.
    pub(super) fn residual_montruosity_just_died(&mut self, guid: ObjectGuid) {
        let _ =
            self.do_cast_spell_if_can(guid, RESIDUAL_SPELL_SUMMON_MANABURSTS, CastTarget::SelfCast);
    }

    /// `residual_montruosity_formation_speed`.
    /// OOC walk-speed shaping against nearby same-entry adds.
    fn residual_montruosity_formation_speed(&mut self, guid: ObjectGuid) {
        let mut newspeed = 1.79;
        if self.unit_victim(guid).is_none() {
            // Distances below are 2D center distances.
            let me = self.unit_position(guid).unwrap_or_default();
            let mut closest_before = 45.0;
            // `has_in_arc` front-half bucket (default arc).
            let mut closest_behind = 45.0;
            for (g, c) in &self.creatures {
                if *g == guid || c.info.entry != RESIDUAL_NPC_MONTRUOSITY {
                    continue;
                }
                if let Some(p) = self.object_position(*g) {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    let distance = (dx * dx + dy * dy).sqrt();
                    if distance < 45.0 && self.has_in_arc(*g, guid, std::f32::consts::PI) {
                        if distance < closest_behind {
                            closest_behind = distance;
                        }
                    } else if distance < closest_before {
                        closest_before = distance;
                    }
                }
            }
            if closest_before > 36.0 && closest_behind < 32.0 {
                newspeed = 2.20;
            } else if closest_before < 32.0 && closest_behind > 36.0 {
                newspeed = 1.00;
            }
        }
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_WALK, newspeed);
    }

    /// `residual_montruosity_update` . The OOC
    /// formation-speed work runs before the drive.
    pub(super) fn residual_montruosity_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // OOC formation shaping (no victim yet).
        if self.unit_victim(guid).is_none() && self.get_hostile_target(guid).is_none() {
            self.residual_montruosity_formation_speed(guid);
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        // Arcane Bolt : due branch returns early.
        if let Some(s) = self.residual_montruosity_state_mut(guid) {
            if s.arcane_bolt_timer_ms < diff_ms {
                let _ = self.do_cast_spell_if_can(
                    guid,
                    RESIDUAL_SPELL_ARCANEBOLT,
                    CastTarget::Unit(victim),
                );
                let hoist43 = self.rng.urand(2400, 3800);
                if let Some(s) = self.residual_montruosity_state_mut(guid) {
                    s.arcane_bolt_timer_ms = hoist43;
                }
                return;
            }
            s.arcane_bolt_timer_ms -= diff_ms;
        } else {
            return;
        }
        // Arcane Blast.
        if let Some(s) = self.residual_montruosity_state_mut(guid) {
            if s.arcane_blast_timer_ms < diff_ms {
                let _ = self.do_cast_spell_if_can(
                    guid,
                    RESIDUAL_SPELL_ARCANEBLAST,
                    CastTarget::SelfCast,
                );
                let hoist42 = self.rng.urand(3800, 5200);
                if let Some(s) = self.residual_montruosity_state_mut(guid) {
                    s.arcane_blast_timer_ms = hoist42;
                }
                return;
            }
            s.arcane_blast_timer_ms -= diff_ms;
        }
    }

    fn mizzle_the_crafty_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MizzleTheCraftyAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::MizzleTheCrafty(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_mizzle_the_craftyAI` ctor + `Reset`. The ctor
    /// walks home and says the first line once at spawn; the `reset`
    /// itself is empty.
    pub(super) fn mizzle_the_crafty_reset(&mut self, guid: ObjectGuid) {
        let spawned = self
            .mizzle_the_crafty_state_mut(guid)
            .is_some_and(|s| s.spawned);
        if spawned {
            return;
        }
        // `SetHomePosition`: direct field write (BFD precedent).
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.home_position =
                Position::new(MIZZLE_HOME_X, MIZZLE_HOME_Y, MIZZLE_HOME_Z, MIZZLE_HOME_O);
        }
        // `MoveTargetedHome`: evade/home motion is base-handled.
        self.do_script_text(MIZZLE_SAY_KILL_KING_1, guid, None, -1);
        if let Some(s) = self.mizzle_the_crafty_state_mut(guid) {
            s.spawned = true;
        }
    }

    /// `mizzle_the_crafty_just_reached_home`.
    pub(super) fn mizzle_the_crafty_just_reached_home(&mut self, guid: ObjectGuid) {
        let done = self
            .mizzle_the_crafty_state_mut(guid)
            .is_some_and(|s| s.just_reached_home);
        if done {
            return;
        }
        self.do_script_text(MIZZLE_SAY_KILL_KING_2, guid, None, -1);
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags | MIZZLE_UNIT_NPC_FLAG_GOSSIP,
        );
        if let Some(s) = self.mizzle_the_crafty_state_mut(guid) {
            s.just_reached_home = true;
        }
    }

    /// `mizzle_the_crafty_spell_hit_target`.
    #[allow(clippy::unused_self)]
    pub(super) fn mizzle_the_crafty_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        _target: ObjectGuid,
        _spell_id: u32,
    ) {
        // `set_orientation(3.170f)`.
        self.set_orientation(guid, 3.170);
    }

    /// `knot_thimblejack_reset`: empty.
    #[allow(clippy::unused_self)]
    pub(super) fn knot_thimblejack_reset(&mut self, _guid: ObjectGuid) {}

    /// `knot_thimblejack_movement_inform`. The
    /// filters non-point motion; the dispatcher only carries the point id.
    pub(super) fn knot_thimblejack_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        let next: Option<(u32, f32, f32, f32)> = match point_id {
            1 => Some((2, 470.2253, 542.596, -25.3631)),
            2 => Some((3, 465.367, 542.8436, -23.9119)),
            3 => Some((4, 453.3466, 544.0044, -23.9005)),
            4 => Some((5, 435.0555, 542.5039, -18.3959)),
            5 => Some((6, 412.7007, 537.0092, -18.3433)),
            6 => Some((7, 401.0763, 524.25, -12.7877)),
            7 => Some((8, 390.5408, 502.8305, -12.6759)),
            8 => Some((9, 386.1123, 483.01, -7.2322)),
            9 => Some((10, 385.9635, 442.6064, -7.1936)),
            10 => Some((11, 385.5317, 416.6193, -1.7035)),
            11 => Some((12, 385.3559, 375.9404, -1.623)),
            12 => Some((13, 385.6203, 350.4671, 3.825)),
            _ => None,
        };
        if let Some((id, x, y, z)) = next {
            self.creature_move_point(guid, id, Position::new(x, y, z, 0.0), 0, 0.0, 0.0);
        } else if point_id == 13 {
            // `ForcedDespawn(5000)` : gone 5s after arrival,
            // back on the staged delay.
            let delay = self.creature_respawn_delay(guid);
            self.despawn_creature_after(guid, 5_000, delay);
        }
    }

    fn gordok_brute_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GordokBruteAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::GordokBrute(s)) => Some(s),
            _ => None,
        })
    }

    /// `gordok_brute_reset` . The equipment id is captured
    /// from the live creature on first reset (ctor save).
    pub(super) fn gordok_brute_reset(&mut self, guid: ObjectGuid) {
        let current = self.creatures.get(&guid).map_or(0, |c| c.info.equipment_id);
        if let Some(s) = self.gordok_brute_state_mut(guid) {
            if s.equipment_id == 0 {
                s.equipment_id = current;
            }
            s.backhand_timer_ms = 2000;
            s.uppercut_timer_ms = 0;
            s.bruising_blow_timer_ms = 6000;
            s.pummel_timer_ms = 5000;
            s.enrage = false;
        }
        let equip = self
            .gordok_brute_state_mut(guid)
            .map_or(0, |s| s.equipment_id);
        self.creature_load_equipment(guid, equip);
    }

    /// `gordok_brute_aggro`.
    #[allow(clippy::unused_self)]
    pub(super) fn gordok_brute_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Aggro yells : 1-in-5
        // talking, case 2 shouts the victim's name.
        match self.rng.urand(0, 4) {
            0 => self.monster_say_text(guid, MonsterSayKind::Say, "Me smash! You die!", None),
            1 => self.monster_say_text(
                guid,
                MonsterSayKind::Say,
                "The Great One will smash you!",
                None,
            ),
            2 => {
                let line = format!("Raaar!!! Me smash {}!", self.object_name(who));
                self.monster_say_text(guid, MonsterSayKind::Say, &line, None);
            }
            _ => {}
        }
    }

    /// Enrage arm : stow the club (untriggered cast);
    /// the emote line is a literal.
    fn gordok_brute_enrage(&mut self, guid: ObjectGuid) {
        if self.creature_health_percent(guid) < 30.0 {
            let enraged = self.gordok_brute_state_mut(guid).is_some_and(|s| s.enrage);
            if !enraged {
                // Enrage emote.
                self.monster_say_text(
                    guid,
                    MonsterSayKind::TextEmote,
                    "Gordok Brute puts his club away and begins swinging wildly!",
                    None,
                );
                self.creature_load_equipment(guid, 0);
                // Unconditional `CastSpell(..., false)` : the
                // latch below does not depend on the cast result.
                let _ = self.do_cast_spell_if_can(guid, BRUTE_SPELL_ENRAGE, CastTarget::SelfCast);
                if let Some(s) = self.gordok_brute_state_mut(guid) {
                    s.enrage = true;
                }
            }
        }
    }

    /// `gordok_brute_update`.
    pub(super) fn gordok_brute_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Bruising Blow above 30% : without the health gate
        // the timer neither re-arms nor ticks down.
        let blow_due = {
            let Some(s) = self.gordok_brute_state_mut(guid) else {
                return;
            };
            if s.bruising_blow_timer_ms < diff_ms {
                true
            } else {
                s.bruising_blow_timer_ms -= diff_ms;
                false
            }
        };
        if blow_due && self.creature_health_percent(guid) > 30.0 {
            let hoist41 = self.rng.urand(3000, 8000);
            if self.do_cast_spell_if_can(guid, BRUTE_SPELL_BRUISING_BLOW, CastTarget::Unit(victim))
                && let Some(s) = self.gordok_brute_state_mut(guid)
            {
                s.bruising_blow_timer_ms = hoist41;
            }
        }
        // Pummel: same health gate plus a victim-casting gate.
        let pummel_due = {
            let Some(s) = self.gordok_brute_state_mut(guid) else {
                return;
            };
            if s.pummel_timer_ms < diff_ms {
                true
            } else {
                s.pummel_timer_ms -= diff_ms;
                false
            }
        };
        let hoist40 = self.rng.urand(8000, 10_000);
        if pummel_due
            && self.creature_health_percent(guid) > 30.0
            && self.bot_casting_spell(victim).is_some()
            && self.do_cast_spell_if_can(guid, BRUTE_SPELL_PUMMEL, CastTarget::Unit(victim))
            && let Some(s) = self.gordok_brute_state_mut(guid)
        {
            s.pummel_timer_ms = hoist40;
        }
        // Enrage below 30%.
        self.gordok_brute_enrage(guid);
        // Backhand while enraged below 30%.
        if self.creature_health_percent(guid) < 30.0 {
            let enraged = self.gordok_brute_state_mut(guid).is_some_and(|s| s.enrage);
            if enraged {
                let backhand_due = {
                    let Some(s) = self.gordok_brute_state_mut(guid) else {
                        return;
                    };
                    if s.backhand_timer_ms < diff_ms {
                        true
                    } else {
                        s.backhand_timer_ms -= diff_ms;
                        false
                    }
                };
                let hoist39 = self.rng.urand(5000, 9000);
                if backhand_due
                    && self.do_cast_spell_if_can(
                        guid,
                        BRUTE_SPELL_BACK_HAND,
                        CastTarget::Unit(victim),
                    )
                    && let Some(s) = self.gordok_brute_state_mut(guid)
                {
                    s.backhand_timer_ms = hoist39;
                }
            }
        }
        // Uppercut.
        let uppercut_due = {
            let Some(s) = self.gordok_brute_state_mut(guid) else {
                return;
            };
            if s.uppercut_timer_ms < diff_ms {
                true
            } else {
                s.uppercut_timer_ms -= diff_ms;
                false
            }
        };
        let hoist38 = self.rng.urand(6000, 10_000);
        if uppercut_due
            && self.do_cast_spell_if_can(guid, BRUTE_SPELL_UPPERCUT, CastTarget::Unit(victim))
            && let Some(s) = self.gordok_brute_state_mut(guid)
        {
            s.uppercut_timer_ms = hoist38;
        }
    }

    fn guards_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GuardsAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Guards(s)) => Some(s),
            _ => None,
        })
    }

    /// `guards_reset`.
    pub(super) fn guards_reset(&mut self, guid: ObjectGuid) {
        let strike = self.rng.urand(10_000, 20_000);
        let knock = self.rng.urand(20_000, 30_000);
        let bash = self.rng.urand(8000, 15_000);
        if let Some(s) = self.guards_state_mut(guid) {
            s.shield_charge_timer_ms = 500;
            s.strike_timer_ms = strike;
            s.knock_away_timer_ms = knock;
            s.shield_bash_timer_ms = bash;
            s.enrage_used = false;
            s.combat_bug_timer_ms = 0;
        }
    }

    /// `guards_just_died`.
    pub(super) fn guards_just_died(&mut self, guid: ObjectGuid) {
        if self.dm_get_data(DM_TYPE_GORDOK_TRIBUTE) == Some(DONE) {
            // Tribute death :
            // betrayal line plus loot-recipient clear.
            self.monster_say_text(
                guid,
                MonsterSayKind::Say,
                "Why... Boss.. betray.. us...?",
                None,
            );
            self.clear_loot_tap(guid);
        }
    }

    /// `guards_spell_hit_target`: the knock-away
    /// victim sheds half its threat on the guard.
    pub(super) fn guards_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == GUARDS_SPELL_KNOCK_AWAY {
            self.modify_threat_percent_of(guid, target, -50);
        }
    }

    /// `guards_update` . The Slip'kik combat-bug
    /// timer runs before the drive.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn guards_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let bug_due = {
            let Some(s) = self.guards_state_mut(guid) else {
                return;
            };
            if s.combat_bug_timer_ms == 0 {
                false
            } else if s.combat_bug_timer_ms <= diff_ms {
                s.combat_bug_timer_ms = 0;
                true
            } else {
                s.combat_bug_timer_ms -= diff_ms;
                false
            }
        };
        if bug_due && self.ai_in_combat(guid) && self.unit_has_aura(guid, GUARDS_SPELL_ICE_LOCK) {
            // `CombatStop(true)` + `DeleteThreatList`.
            self.combat_stop(guid, true);
            self.delete_threat_list(guid);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Shield Charge : farthest player in line of sight.
        let charge_due = {
            let Some(s) = self.guards_state_mut(guid) else {
                return;
            };
            if s.shield_charge_timer_ms < diff_ms {
                true
            } else {
                s.shield_charge_timer_ms -= diff_ms;
                false
            }
        };
        if charge_due {
            // Targets `SelectAttackingTarget(FARTHEST, 0,
            // SPELL_SHIELD_CHARGE, SELECT_FLAG_PLAYER |
            // SELECT_FLAG_IN_LOS)`.
            let target = self.select_attacking_target_for_spell(
                guid,
                4,
                0,
                Some(GUARDS_SPELL_SHIELD_CHARGE),
                GUARDS_SELECT_FLAG_PLAYER_IN_LOS,
            );
            if let Some(target) = target {
                let hoist37 = self.rng.urand(12_000, 16_000);
                let is_slipkik = self.object_entry(guid) == Some(DM_NPC_GUARD_SLIPKIK);
                if self.do_cast_spell_if_can(
                    guid,
                    GUARDS_SPELL_SHIELD_CHARGE,
                    CastTarget::Unit(target),
                ) && let Some(s) = self.guards_state_mut(guid)
                {
                    s.shield_charge_timer_ms = hoist37;
                    if is_slipkik {
                        s.combat_bug_timer_ms = 3000;
                    }
                }
            }
        }
        // Shield Bash: only while the victim is casting, and the timer
        // neither re-arms nor ticks down otherwise.
        let bash_due = {
            let Some(s) = self.guards_state_mut(guid) else {
                return;
            };
            if s.shield_bash_timer_ms < diff_ms {
                true
            } else {
                s.shield_bash_timer_ms -= diff_ms;
                false
            }
        };
        if bash_due && self.bot_casting_spell(victim).is_some() {
            let hoist36 = self.rng.urand(10_000, 15_000);
            if self.do_cast_spell_if_can(guid, GUARDS_SPELL_SHIELD_BASH, CastTarget::Unit(victim))
                && let Some(s) = self.guards_state_mut(guid)
            {
                s.shield_bash_timer_ms = hoist36;
            }
        }
        // Strike.
        let strike_due = {
            let Some(s) = self.guards_state_mut(guid) else {
                return;
            };
            if s.strike_timer_ms < diff_ms {
                true
            } else {
                s.strike_timer_ms -= diff_ms;
                false
            }
        };
        let hoist35 = self.rng.urand(10_000, 15_000);
        if strike_due
            && self.do_cast_spell_if_can(guid, GUARDS_SPELL_STRIKE, CastTarget::Unit(victim))
            && let Some(s) = self.guards_state_mut(guid)
        {
            s.strike_timer_ms = hoist35;
        }
        // Knock Away.
        let knock_due = {
            let Some(s) = self.guards_state_mut(guid) else {
                return;
            };
            if s.knock_away_timer_ms < diff_ms {
                true
            } else {
                s.knock_away_timer_ms -= diff_ms;
                false
            }
        };
        let hoist34 = self.rng.urand(20_000, 30_000);
        if knock_due
            && self.do_cast_spell_if_can(guid, GUARDS_SPELL_KNOCK_AWAY, CastTarget::Unit(victim))
            && let Some(s) = self.guards_state_mut(guid)
        {
            s.knock_away_timer_ms = hoist34;
        }
        // Enrage below 50% : unlatched cast, emote, call out.
        if self.creature_health_percent(guid) < 50.0 {
            let used = self.guards_state_mut(guid).is_some_and(|s| s.enrage_used);
            if !used {
                let _ = self.do_cast_spell_if_can(guid, GUARDS_SPELL_ENRAGE, CastTarget::SelfCast);
                self.do_script_text(GUARDS_EMOTE_ENRAGE, guid, None, -1);
                self.call_assistance(guid, 50.0);
                if let Some(s) = self.guards_state_mut(guid) {
                    s.enrage_used = true;
                }
            }
        }
    }

    fn kromcrush_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KromcrushAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Kromcrush(s)) => Some(s),
            _ => None,
        })
    }

    /// `kromcrush_reset`.
    pub(super) fn kromcrush_reset(&mut self, guid: ObjectGuid) {
        let cleave = self.rng.urand(7000, 13_000);
        if let Some(s) = self.kromcrush_state_mut(guid) {
            s.mortal_cleave_timer_ms = cleave;
            s.intimidating_shout_timer_ms = 10_000;
            s.retaliation_used = false;
            s.call_reavers = false;
        }
    }

    /// `kromcrush_go_to_fengus` (`GossipSelect_boss_kromcrush` tribute arm).
    pub(crate) fn kromcrush_go_to_fengus(&mut self, guid: ObjectGuid) {
        self.dm_set_data(DM_TYPE_GORDOK_OGRE_SUIT, DONE);
        self.do_script_text(KROM_SAY_GO_FURGUS, guid, None, -1);
        let _ = self.do_cast_spell_if_can(guid, KROM_SPELL_ENRAGE, CastTarget::SelfCast);
        self.set_walk(guid, false);
        self.creature_move_point(
            guid,
            0,
            Position::new(501.971, 482.321, 29.463, 0.0),
            0,
            0.0,
            0.0,
        );
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | KROM_UNIT_FLAG_SPAWNING | KROM_UNIT_FLAG_NOT_SELECTABLE,
        );
        let npc_flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            npc_flags & !KROM_UNIT_NPC_FLAG_GOSSIP,
        );
    }

    /// `kromcrush_aggro`.
    pub(super) fn kromcrush_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        self.do_script_text(KROM_SAY_AGGRO, guid, Some(who), -1);
    }

    /// `kromcrush_movement_inform`. The filters
    /// non-point motion; the dispatcher only carries the point id.
    pub(super) fn kromcrush_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // `MOVE_PATHFINDING` ; same bit as
        // `PHALANX_MOVE_PATHFINDING`, restated per-script.
        const KROM_MOVE_PATHFINDING: u32 = 0x001;
        match point_id {
            0 => self.creature_move_point(
                guid,
                1,
                Position::new(536.947, 535.784, 27.917, 0.0),
                KROM_MOVE_PATHFINDING,
                0.0,
                0.0,
            ),
            1 => self.creature_move_point(
                guid,
                2,
                Position::new(533.410, 591.445, -4.755, 0.0),
                KROM_MOVE_PATHFINDING,
                0.0,
                0.0,
            ),
            2 => self.creature_move_point(
                guid,
                3,
                Position::new(538.760, 540.026, -25.403, 0.0),
                KROM_MOVE_PATHFINDING,
                0.0,
                0.0,
            ),
            3 => self.creature_move_point(
                guid,
                4,
                Position::new(386.963, 515.853, -12.788, 0.0),
                KROM_MOVE_PATHFINDING,
                0.0,
                0.0,
            ),
            4 => self.creature_move_point(
                guid,
                5,
                Position::new(383.887, 258.610, 11.440, 0.0),
                KROM_MOVE_PATHFINDING,
                0.0,
                0.0,
            ),
            5 => {
                self.do_script_text(KROM_SAY_FIND_FURGUS, guid, None, -1);
                self.stop_moving(guid);
                self.relocate_unit(guid, Position::new(383.887, 258.610, 11.440, 0.0));
                let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags & !(KROM_UNIT_FLAG_SPAWNING | KROM_UNIT_FLAG_NOT_SELECTABLE),
                );
            }
            _ => {}
        }
    }

    /// `kromcrush_just_died`.
    pub(super) fn kromcrush_just_died(&mut self, guid: ObjectGuid) {
        // `pInstance` is unused here beyond the tribute check.
        if self.dm_get_data(DM_TYPE_GORDOK_TRIBUTE) == Some(DONE) {
            // Tribute death :
            // betrayal line plus loot-recipient clear.
            self.monster_say_text(
                guid,
                MonsterSayKind::Say,
                "Why... Boss.. betray.. us...?",
                None,
            );
            self.clear_loot_tap(guid);
        }
    }

    /// `kromcrush_enter_evade`. The runs the
    /// base evade FIRST and only then redirects the Fengus walk, so this
    /// pre-base hook runs the redirect earlier (unresolved ordering).
    pub(super) fn kromcrush_enter_evade(&mut self, guid: ObjectGuid) {
        if self.dm_get_data(DM_TYPE_GORDOK_OGRE_SUIT) == Some(DONE) {
            self.stop_moving(guid);
            self.kromcrush_movement_inform(guid, 4);
        }
    }

    /// `kromcrush_just_summoned`.
    pub(super) fn kromcrush_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        if let Some(target) = self.select_random_hostile(guid) {
            self.attack_start(summoned, target);
        }
    }

    /// `kromcrush_call_reavers`.
    fn kromcrush_call_reavers(&mut self, guid: ObjectGuid) {
        self.handle_emote_command(guid, KROM_EMOTE_ONESHOT_ROAR);
        let near = match self.unit_position(guid) {
            Some(p) => {
                let dx = p.x - 495.395;
                let dy = p.y - 482.309;
                let dz = p.z - 29.4627;
                dx * dx + dy * dy + dz * dz <= 75.0 * 75.0
            }
            _ => false,
        };
        let (x, y, z, o) = if near {
            (495.395, 482.309, 29.4627, 6.267)
        } else {
            (633.437, 482.309, 29.4653, 3.198)
        };
        for _ in 0..2 {
            let _ = self.summon_creature(
                KROM_NPC_GORDOK_REAVER,
                Position::new(x, y, z, o),
                guid,
                KROM_TEMPSUMMON_TIMED_OR_CORPSE,
                300_000,
            );
        }
    }

    /// `kromcrush_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn kromcrush_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Mortal Cleave.
        let cleave_due = {
            let Some(s) = self.kromcrush_state_mut(guid) else {
                return;
            };
            if s.mortal_cleave_timer_ms < diff_ms {
                true
            } else {
                s.mortal_cleave_timer_ms -= diff_ms;
                false
            }
        };
        let hoist33 = self.rng.urand(15_000, 20_000);
        if cleave_due
            && self.do_cast_spell_if_can(guid, KROM_SPELL_MORTAL_CLEAVE, CastTarget::Unit(victim))
            && let Some(s) = self.kromcrush_state_mut(guid)
        {
            s.mortal_cleave_timer_ms = hoist33;
        }
        // Intimidating Shout.
        let shout_due = {
            let Some(s) = self.kromcrush_state_mut(guid) else {
                return;
            };
            if s.intimidating_shout_timer_ms < diff_ms {
                true
            } else {
                s.intimidating_shout_timer_ms -= diff_ms;
                false
            }
        };
        let hoist32 = self.rng.urand(30_000, 35_000);
        if shout_due
            && self.do_cast_spell_if_can(
                guid,
                KROM_SPELL_INTIMIDATING_SHOUT,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.kromcrush_state_mut(guid)
        {
            s.intimidating_shout_timer_ms = hoist32;
        }
        // Retaliation below 25%.
        if self.creature_health_percent(guid) < 25.0 {
            let used = self
                .kromcrush_state_mut(guid)
                .is_some_and(|s| s.retaliation_used);
            if !used {
                let _ =
                    self.do_cast_spell_if_can(guid, KROM_SPELL_RETALIATION, CastTarget::SelfCast);
                self.do_script_text(KROM_EMOTE_RETALIATION, guid, None, -1);
                if let Some(s) = self.kromcrush_state_mut(guid) {
                    s.retaliation_used = true;
                }
            }
        }
        // Call Reavers below 50%.
        if self.creature_health_percent(guid) < 50.0 {
            let called = self
                .kromcrush_state_mut(guid)
                .is_some_and(|s| s.call_reavers);
            if !called {
                self.do_script_text(KROM_SAY_CALL_HELP, guid, None, -1);
                self.kromcrush_call_reavers(guid);
                if let Some(s) = self.kromcrush_state_mut(guid) {
                    s.call_reavers = true;
                }
            }
        }
    }

    fn prince_tortheldrin_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut PrinceTortheldrinAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::PrinceTortheldrin(s)) => Some(s),
            _ => None,
        })
    }

    /// `prince_tortheldrin_reset` , including the
    /// triggered Thrash aura.
    pub(super) fn prince_tortheldrin_reset(&mut self, guid: ObjectGuid) {
        let blast = self.rng.urand(15_000, 20_000);
        let counter = self.rng.urand(10_000, 20_000);
        let summon = self.rng.urand(0, 3000);
        let whirlwind = self.rng.urand(14_000, 22_000);
        if let Some(s) = self.prince_tortheldrin_state_mut(guid) {
            s.arcane_blast_timer_ms = blast;
            s.counterspell_timer_ms = counter;
            s.summon_timer_ms = summon;
            s.whirlwind_timer_ms = whirlwind;
        }
        // `CF_TRIGGERED | CF_AURA_NOT_PRESENT` Thrash.
        if !self
            .aura_holders(guid)
            .iter()
            .any(|h| h.spell_id == TORTHELDRIN_SPELL_THRASH)
        {
            let _ = self.cast_spell(
                guid,
                TORTHELDRIN_SPELL_THRASH,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `prince_tortheldrin_update`.
    pub(super) fn prince_tortheldrin_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Summon.
        let summon_due = {
            let Some(s) = self.prince_tortheldrin_state_mut(guid) else {
                return;
            };
            if s.summon_timer_ms < diff_ms {
                true
            } else {
                s.summon_timer_ms -= diff_ms;
                false
            }
        };
        let hoist31 = self.rng.urand(13_000, 20_000);
        if summon_due
            && self.do_cast_spell_if_can(guid, TORTHELDRIN_SPELL_SUMMON, CastTarget::Unit(victim))
            && let Some(s) = self.prince_tortheldrin_state_mut(guid)
        {
            s.summon_timer_ms = hoist31;
        }
        // Whirlwind, only with a melee attacker in 7.0.
        let whirlwind_due = {
            let Some(s) = self.prince_tortheldrin_state_mut(guid) else {
                return;
            };
            if s.whirlwind_timer_ms < diff_ms {
                true
            } else {
                s.whirlwind_timer_ms -= diff_ms;
                false
            }
        };
        if whirlwind_due {
            // Whirlwind (`instance_dire_maul.cpp:1591`): a live attacker
            // within 2D 7.0; re-arm `urand(10000, 20000)` on success.
            if self.chorush_melee_attacker_within(guid, 7.0) {
                let hoist = self.rng.urand(10_000, 20_000);
                if self.do_cast_spell_if_can(
                    guid,
                    TORTHELDRIN_SPELL_WHIRLWIND,
                    CastTarget::SelfCast,
                ) && let Some(s) = self.prince_tortheldrin_state_mut(guid)
                {
                    s.whirlwind_timer_ms = hoist;
                }
            }
        }
        // Arcane Blast : threat wipe on success.
        let blast_due = {
            let Some(s) = self.prince_tortheldrin_state_mut(guid) else {
                return;
            };
            if s.arcane_blast_timer_ms < diff_ms {
                true
            } else {
                s.arcane_blast_timer_ms -= diff_ms;
                false
            }
        };
        if blast_due
            && self.do_cast_spell_if_can(
                guid,
                TORTHELDRIN_SPELL_ARCANE_BLAST,
                CastTarget::Unit(victim),
            )
        {
            self.do_reset_threat(guid);
            let hoist30 = self.rng.urand(10_000, 15_000);
            if let Some(s) = self.prince_tortheldrin_state_mut(guid) {
                s.arcane_blast_timer_ms = hoist30;
            }
        }
        // Counterspell : random mana user, only mid-cast.
        let counter_due = {
            let Some(s) = self.prince_tortheldrin_state_mut(guid) else {
                return;
            };
            if s.counterspell_timer_ms < diff_ms {
                true
            } else {
                s.counterspell_timer_ms -= diff_ms;
                false
            }
        };
        if counter_due {
            let target =
                self.select_attacking_target(guid, 0, 0, TORTHELDRIN_SELECT_FLAG_PLAYER_MANA);
            if let Some(target) = target {
                let hoist29 = self.rng.urand(25_000, 30_000);
                if self.bot_casting_spell(target).is_some()
                    && self.do_cast_spell_if_can(
                        guid,
                        TORTHELDRIN_SPELL_COUNTERSPELL,
                        CastTarget::Unit(target),
                    )
                    && let Some(s) = self.prince_tortheldrin_state_mut(guid)
                {
                    s.counterspell_timer_ms = hoist29;
                }
            }
        }
    }

    /// F6 (JEF-290 S19e appendix): `pub(super)` for the aura-removed
    /// loopback test (flag read).
    pub(super) fn alzzin_the_wildshaper_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut AlzzinTheWildshaperAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::AlzzinTheWildshaper(s)) => Some(s),
            _ => None,
        })
    }

    /// `alzzin_the_wildshaper_reset` . The thorns
    /// cast result is inverted into the re-cast flag.
    pub(super) fn alzzin_the_wildshaper_reset(&mut self, guid: ObjectGuid) {
        let ooc = self.rng.urand(30_000, 45_000);
        let thorns = self.rng.urand(1000, 3000);
        let disarm = self.rng.urand(5000, 10_000);
        let enervate = self.rng.urand(5000, 10_000);
        let knock = self.rng.urand(6000, 11_000);
        let mangle = self.rng.urand(3000, 7000);
        let bite = self.rng.urand(5000, 10_000);
        let regen = self.rng.urand(5000, 8000);
        let wither = self.rng.urand(2000, 5000);
        let phase = self.rng.urand(12_000, 15_000);
        if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
            s.ooc_phase = 0;
            s.ooc_timer_ms = ooc;
            s.thorns_timer_ms = thorns;
            s.disarm_timer_ms = disarm;
            s.enervate_timer_ms = enervate;
            s.knock_away_timer_ms = knock;
            s.mangle_timer_ms = mangle;
            s.vicious_bite_timer_ms = bite;
            s.wild_regeneration_timer_ms = regen;
            s.wither_timer_ms = wither;
            s.phase_timer_ms = phase;
            s.ch_phase = 0;
            s.evade_timer_ms = 3000;
            s.summoned = false;
        }
        let thorns_ok = self.do_cast_spell_if_can(guid, ALZZIN_SPELL_THORNS, CastTarget::SelfCast);
        if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
            s.cast_thorns = !thorns_ok;
        }
    }

    /// `alzzin_summon_adds`.
    fn alzzin_summon_adds(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        for coord in ALZZIN_MINION_COORDS {
            if let Some(add) = self.summon_creature(
                ALZZIN_NPC_MINION,
                Position::new(coord[0], coord[1], coord[2], coord[3]),
                guid,
                ALZZIN_TEMPSUMMON_TIMED_OR_DEAD,
                20_000,
            ) {
                self.attack_start(add, victim);
            }
        }
    }

    /// `alzzin_change_form`.
    fn alzzin_change_form(&mut self, guid: ObjectGuid) {
        let ch_phase = self
            .alzzin_the_wildshaper_state_mut(guid)
            .map_or(0, |s| s.ch_phase);
        let mask = ALZZIN_PHASE_MASK[ch_phase as usize % ALZZIN_PHASE_MASK.len()];
        let new_phase = if self.roll_chance_i(50) {
            mask[0]
        } else {
            mask[1]
        };
        match new_phase {
            0 => {
                self.cancel_aura(guid, ALZZIN_SPELL_DIRE_WOLF_FORM);
                self.cancel_aura(guid, ALZZIN_SPELL_TREE_FORM);
            }
            1 => {
                let _ = self.do_cast_spell_if_can(
                    guid,
                    ALZZIN_SPELL_DIRE_WOLF_FORM,
                    CastTarget::SelfCast,
                );
                self.cancel_aura(guid, ALZZIN_SPELL_TREE_FORM);
            }
            _ => {
                let _ =
                    self.do_cast_spell_if_can(guid, ALZZIN_SPELL_TREE_FORM, CastTarget::SelfCast);
                self.cancel_aura(guid, ALZZIN_SPELL_DIRE_WOLF_FORM);
            }
        }
        if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
            s.ch_phase = new_phase;
        }
    }

    /// `alzzin_aura_removed` (`instance_dire_maul.cpp:1772`).
    /// F6 (JEF-290 S19e appendix): wired via `creature_script_aura_removed`
    /// from the `remove_aura_at_mode` funnel. Oracle caveat: the arm has no
    /// base virtual and no in-tree caller there, so this wiring gives it the
    /// evident intent (re-arm Thorns on removal) rather than observed calls.
    pub(super) fn alzzin_aura_removed(&mut self, guid: ObjectGuid, spell_id: u32) {
        if spell_id == ALZZIN_SPELL_THORNS {
            if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
                s.cast_thorns = true;
            }
        }
    }

    /// `alzzin_summoned_creature_just_died` (cpp
    /// 1778-1782): pre-summon deaths despawn the corpse immediately (
    /// `DespawnOrUnsummon(1)` delay collapses to immediate).
    #[allow(clippy::similar_names)]
    pub(super) fn alzzin_summoned_creature_just_died(
        &mut self,
        summoner: ObjectGuid,
        victim: ObjectGuid,
    ) {
        let summoned = self
            .alzzin_the_wildshaper_state_mut(summoner)
            .is_some_and(|s| s.summoned);
        if !summoned {
            self.despawn_creature_now(victim, 0);
        }
    }

    /// `alzzin_movement_inform` . The
    /// Filters non-point motion; the dispatcher only carries the point
    /// id.
    pub(super) fn alzzin_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        match point_id {
            0 => {
                self.creature_move_idle(guid);
                // `set_facing_to(6.13f)`.
                self.set_orientation(guid, 6.13);
                let _ = self.do_cast_spell_if_can(
                    guid,
                    ALZZIN_SPELL_DARK_CHANNELING,
                    CastTarget::SelfCast,
                );
                let hoist28 = self.rng.urand(10_000, 30_000);
                if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
                    s.ooc_timer_ms = hoist28;
                }
            }
            1 => {
                // `GetMotionMaster->Initialize` : re-init
                // the motion stack (reset bottom generator).
                self.motion_clear(guid);
                let hoist27 = self.rng.urand(30_000, 45_000);
                if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
                    s.ooc_timer_ms = hoist27;
                }
            }
            _ => {}
        }
    }

    /// `alzzin_the_wildshaper_update` . The thorns
    /// re-cast runs before the drive ; the OOC patrol
    /// runs in the drive-else below.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn alzzin_the_wildshaper_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Thorns.
        let recast = self
            .alzzin_the_wildshaper_state_mut(guid)
            .is_some_and(|s| s.cast_thorns);
        if recast {
            let thorns_due = {
                let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) else {
                    return;
                };
                if s.thorns_timer_ms < diff_ms {
                    true
                } else {
                    s.thorns_timer_ms -= diff_ms;
                    false
                }
            };
            if thorns_due
                && !self.unit_has_aura(guid, ALZZIN_SPELL_DIRE_WOLF_FORM)
                && !self.unit_has_aura(guid, ALZZIN_SPELL_TREE_FORM)
                && self.do_cast_spell_if_can(guid, ALZZIN_SPELL_THORNS, CastTarget::SelfCast)
            {
                let hoist26 = self.rng.urand(10_000, 15_000);
                if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
                    s.thorns_timer_ms = hoist26;
                    s.cast_thorns = false;
                }
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            // OOC patrol . The drive above already ran its
            // own no-target handling (unresolved ordering, as in
            // `immol_thar_update`).
            let ooc = self.alzzin_the_wildshaper_state_mut(guid).and_then(|s| {
                if s.ooc_timer_ms == 0 {
                    None
                } else if s.ooc_timer_ms <= diff_ms {
                    s.ooc_timer_ms = 0;
                    Some(s.ooc_phase)
                } else {
                    s.ooc_timer_ms -= diff_ms;
                    None
                }
            });
            if let Some(phase) = ooc {
                // `InterruptNonMeleeSpells(false)`: the helper (not a silent cancel) so the
                // victim's cast fails with `INTERRUPTED`.
                self.interrupt_non_melee_spells(guid, false, 0);
                let point = ALZZIN_COORDS[phase as usize % ALZZIN_COORDS.len()];
                self.creature_move_point(
                    guid,
                    u32::from(phase),
                    Position::new(point[0], point[1], point[2], 0.0),
                    0,
                    0.0,
                    0.0,
                );
                if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
                    s.ooc_phase ^= 1;
                }
            }
            return;
        };
        // Adds below 45%.
        if self.creature_health_percent(guid) < 45.0 {
            let summoned = self
                .alzzin_the_wildshaper_state_mut(guid)
                .is_some_and(|s| s.summoned);
            if !summoned {
                if self.dm_get_data(DM_TYPE_ALZZIN) != Some(DM_SPECIAL) {
                    self.dm_set_data(DM_TYPE_ALZZIN, DM_SPECIAL);
                }
                // `CallForHelp(VISIBLE_RANGE)` (166.0f).
                self.call_assistance(guid, 166.0);
                self.alzzin_summon_adds(guid, victim);
                if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
                    s.summoned = true;
                }
            }
        }
        // Evade-zone check : 3D range around the first patrol
        // point.
        let evade_due = {
            let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) else {
                return;
            };
            if s.evade_timer_ms < diff_ms {
                true
            } else {
                s.evade_timer_ms -= diff_ms;
                false
            }
        };
        if evade_due {
            let home = ALZZIN_COORDS[0];
            let out = match self.unit_position(guid) {
                Some(p) => {
                    let dx = p.x - home[0];
                    let dy = p.y - home[1];
                    let dz = p.z - home[2];
                    dx * dx + dy * dy + dz * dz > 40.0 * 40.0
                }
                _ => false,
            };
            if out {
                self.enter_evade_mode(guid);
            }
            if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
                s.evade_timer_ms = 3000;
            }
        }
        // Form change.
        let phase_due = {
            let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) else {
                return;
            };
            if s.phase_timer_ms < diff_ms {
                true
            } else {
                s.phase_timer_ms -= diff_ms;
                false
            }
        };
        if phase_due {
            self.alzzin_change_form(guid);
            let hoist25 = self.rng.urand(12_000, 15_000);
            if let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) {
                s.phase_timer_ms = hoist25;
            }
        }
        let ch_phase = self
            .alzzin_the_wildshaper_state_mut(guid)
            .map_or(0, |s| s.ch_phase);
        match ch_phase {
            // Normal.
            0 => {
                let wither_due = {
                    let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) else {
                        return;
                    };
                    if s.wither_timer_ms < diff_ms {
                        true
                    } else {
                        s.wither_timer_ms -= diff_ms;
                        false
                    }
                };
                if wither_due {
                    // `CF_AURA_NOT_PRESENT`.
                    let present = self
                        .aura_holders(victim)
                        .iter()
                        .any(|h| h.spell_id == ALZZIN_SPELL_WITHER);
                    let hoist24 = self.rng.urand(8000, 10_000);
                    if !present
                        && self.do_cast_spell_if_can(
                            guid,
                            ALZZIN_SPELL_WITHER,
                            CastTarget::Unit(victim),
                        )
                        && let Some(s) = self.alzzin_the_wildshaper_state_mut(guid)
                    {
                        s.wither_timer_ms = hoist24;
                    }
                }
                let enervate_due = {
                    let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) else {
                        return;
                    };
                    if s.enervate_timer_ms < diff_ms {
                        true
                    } else {
                        s.enervate_timer_ms -= diff_ms;
                        false
                    }
                };
                if enervate_due {
                    let target =
                        self.select_attacking_target(guid, 0, 0, ALZZIN_SELECT_FLAG_PLAYER_MANA);
                    if let Some(target) = target {
                        let hoist23 = self.rng.urand(12_000, 15_000);
                        if self.do_cast_spell_if_can(
                            guid,
                            ALZZIN_SPELL_ENERVATE,
                            CastTarget::Unit(target),
                        ) && let Some(s) = self.alzzin_the_wildshaper_state_mut(guid)
                        {
                            s.enervate_timer_ms = hoist23;
                        }
                    }
                }
            }
            // Wolf.
            1 => {
                let mangle_due = {
                    let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) else {
                        return;
                    };
                    if s.mangle_timer_ms < diff_ms {
                        true
                    } else {
                        s.mangle_timer_ms -= diff_ms;
                        false
                    }
                };
                if mangle_due {
                    // `CF_AURA_NOT_PRESENT`.
                    let present = self
                        .aura_holders(victim)
                        .iter()
                        .any(|h| h.spell_id == ALZZIN_SPELL_MANGLE);
                    let hoist22 = self.rng.urand(8000, 10_000);
                    if !present
                        && self.do_cast_spell_if_can(
                            guid,
                            ALZZIN_SPELL_MANGLE,
                            CastTarget::Unit(victim),
                        )
                        && let Some(s) = self.alzzin_the_wildshaper_state_mut(guid)
                    {
                        s.mangle_timer_ms = hoist22;
                    }
                }
                let bite_due = {
                    let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) else {
                        return;
                    };
                    if s.vicious_bite_timer_ms < diff_ms {
                        true
                    } else {
                        s.vicious_bite_timer_ms -= diff_ms;
                        false
                    }
                };
                let hoist21 = self.rng.urand(8000, 15_000);
                if bite_due
                    && self.do_cast_spell_if_can(
                        guid,
                        ALZZIN_SPELL_VICIOUS_BITE,
                        CastTarget::Unit(victim),
                    )
                    && let Some(s) = self.alzzin_the_wildshaper_state_mut(guid)
                {
                    s.vicious_bite_timer_ms = hoist21;
                }
            }
            // Tree.
            _ => {
                let knock_due = {
                    let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) else {
                        return;
                    };
                    if s.knock_away_timer_ms < diff_ms {
                        true
                    } else {
                        s.knock_away_timer_ms -= diff_ms;
                        false
                    }
                };
                let hoist20 = self.rng.urand(16_000, 20_000);
                if knock_due
                    && self.do_cast_spell_if_can(
                        guid,
                        ALZZIN_SPELL_KNOCK_AWAY,
                        CastTarget::Unit(victim),
                    )
                    && let Some(s) = self.alzzin_the_wildshaper_state_mut(guid)
                {
                    s.knock_away_timer_ms = hoist20;
                }
                let disarm_due = {
                    let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) else {
                        return;
                    };
                    if s.disarm_timer_ms < diff_ms {
                        true
                    } else {
                        s.disarm_timer_ms -= diff_ms;
                        false
                    }
                };
                let hoist19 = self.rng.urand(16_000, 20_000);
                if disarm_due
                    && self.do_cast_spell_if_can(
                        guid,
                        ALZZIN_SPELL_DISARM,
                        CastTarget::Unit(victim),
                    )
                    && let Some(s) = self.alzzin_the_wildshaper_state_mut(guid)
                {
                    s.disarm_timer_ms = hoist19;
                }
                let regen_due = {
                    let Some(s) = self.alzzin_the_wildshaper_state_mut(guid) else {
                        return;
                    };
                    if s.wild_regeneration_timer_ms < diff_ms {
                        true
                    } else {
                        s.wild_regeneration_timer_ms -= diff_ms;
                        false
                    }
                };
                if regen_due && self.creature_health_percent(guid) < 50.0 {
                    // `CF_AURA_NOT_PRESENT`.
                    let present = self
                        .aura_holders(guid)
                        .iter()
                        .any(|h| h.spell_id == ALZZIN_SPELL_WILD_REGENERATION);
                    let hoist18 = self.rng.urand(10_000, 15_000);
                    if !present
                        && self.do_cast_spell_if_can(
                            guid,
                            ALZZIN_SPELL_WILD_REGENERATION,
                            CastTarget::SelfCast,
                        )
                        && let Some(s) = self.alzzin_the_wildshaper_state_mut(guid)
                    {
                        s.wild_regeneration_timer_ms = hoist18;
                    }
                }
            }
        }
    }

    /// `alzzins_minion_reset`: follow the summoner.
    /// STATELESS (no member state).
    #[allow(clippy::unused_self)]
    pub(super) fn alzzins_minion_reset(&mut self, guid: ObjectGuid) {
        // `MoveFollow(summoner, PET_FOLLOW_DIST, angle)`: the summoner side resolves via the summons table.
        let summoner = self
            .summons
            .get(&guid)
            .map_or(ObjectGuid::EMPTY, |s| s.summoner);
        if summoner.is_empty() {
            return;
        }
        let angle = match (self.object_position(guid), self.object_position(summoner)) {
            (Some(from), Some(to)) => (to.y - from.y).atan2(to.x - from.x),
            _ => 0.0,
        };
        self.creature_move_follow(guid, summoner, PET_FOLLOW_DIST, angle);
    }

    /// `alzzins_minion_move_in_line_of_sight`: aggro
    /// players in 30.0 with line of sight while idle.
    pub(super) fn alzzins_minion_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        if self.ai_in_combat(guid) {
            return;
        }
        if !who.is_player() {
            return;
        }
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                let dz = a.z - b.z;
                dx * dx + dy * dy + dz * dz <= 30.0 * 30.0
            }
            _ => false,
        };
        // Gates (`instance_dire_maul.cpp:1981`): player, targetable,
        // in 3D 30.0, LOS-clear.
        if near && self.unit_targetable_by(who, guid) && self.object_los_clear(guid, who) {
            // `AttackedBy(pWho)` : no attacked-by helper; the
            // nearest equivalent is entering combat on the newcomer.
            self.enter_combat(guid, who);
        }
    }

    fn ferra_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FerraAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Ferra(s)) => Some(s),
            _ => None,
        })
    }

    /// `ferra_reset`.
    pub(super) fn ferra_reset(&mut self, guid: ObjectGuid) {
        let maul = self.rng.urand(5000, 10_000);
        if let Some(s) = self.ferra_state_mut(guid) {
            s.charge_timer_ms = 0;
            s.maul_timer_ms = maul;
        }
        // Recorded deviation (S19e, `instance_dire_maul.cpp:2015`):
        // `SetNoCallAssistance(true)` has no Rust state and is
        // skipped (target_select precedent).
    }

    /// `ferra_move_in_line_of_sight`: 80.0 aggro that
    /// never pulls through the floor (victim at most 10.0 below).
    pub(super) fn ferra_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.ai_in_combat(guid) {
            return;
        }
        if !who.is_player() {
            return;
        }
        // Gates (`instance_dire_maul.cpp:2022`): player, in 3D 80.0,
        // LOS-clear, targetable, never through the floor (victim at
        // most 10.0 below).
        let pull = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                let dz = a.z - b.z;
                dx * dx + dy * dy + dz * dz <= 80.0 * 80.0 && (a.z - b.z) < 10.0
            }
            _ => false,
        };
        if pull && self.object_los_clear(guid, who) && self.unit_targetable_by(who, guid) {
            self.attack_start(guid, who);
        }
    }

    /// `ferra_update`.
    pub(super) fn ferra_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Maul.
        let maul_due = {
            let Some(s) = self.ferra_state_mut(guid) else {
                return;
            };
            if s.maul_timer_ms < diff_ms {
                true
            } else {
                s.maul_timer_ms -= diff_ms;
                false
            }
        };
        let hoist17 = self.rng.urand(15_000, 20_000);
        if maul_due
            && self.do_cast_spell_if_can(guid, FERRA_SPELL_MAUL, CastTarget::Unit(victim))
            && let Some(s) = self.ferra_state_mut(guid)
        {
            s.maul_timer_ms = hoist17;
        }
        // Charge.
        let charge_due = {
            let Some(s) = self.ferra_state_mut(guid) else {
                return;
            };
            if s.charge_timer_ms < diff_ms {
                true
            } else {
                s.charge_timer_ms -= diff_ms;
                false
            }
        };
        let hoist16 = self.rng.urand(6000, 10_000);
        if charge_due
            && self.do_cast_spell_if_can(guid, FERRA_SPELL_CHARGE, CastTarget::Unit(victim))
            && let Some(s) = self.ferra_state_mut(guid)
        {
            s.charge_timer_ms = hoist16;
        }
    }

    fn magister_kalendris_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut MagisterKalendrisAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::MagisterKalendris(s)) => Some(s),
            _ => None,
        })
    }

    /// `magister_kalendris_reset` . `m_bInMeele`
    /// starts false (is declaration-only); the dance sets it.
    pub(super) fn magister_kalendris_reset(&mut self, guid: ObjectGuid) {
        let pain = self.rng.urand(5000, 10_000);
        let flay = self.rng.urand(10_000, 20_000);
        let dominate = self.rng.urand(20_000, 30_000);
        if let Some(s) = self.magister_kalendris_state_mut(guid) {
            s.shadowform_used = false;
            s.in_melee = false;
            s.shadow_word_pain_timer_ms = pain;
            s.mind_flay_timer_ms = flay;
            s.mind_blast_timer_ms = 0;
            s.dominate_mind_timer_ms = dominate;
        }
    }

    /// `magister_kalendris_update`.
    #[allow(clippy::too_many_lines)] // long update body
    #[allow(clippy::similar_names)]
    pub(super) fn magister_kalendris_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Shadow Word: Pain : `CF_AURA_NOT_PRESENT`.
        let pain_due = {
            let Some(s) = self.magister_kalendris_state_mut(guid) else {
                return;
            };
            if s.shadow_word_pain_timer_ms < diff_ms {
                true
            } else {
                s.shadow_word_pain_timer_ms -= diff_ms;
                false
            }
        };
        if pain_due {
            let present = self
                .aura_holders(victim)
                .iter()
                .any(|h| h.spell_id == KALENDRIS_SPELL_SHADOW_WORD_PAIN);
            let hoist15 = self.rng.urand(9000, 11_000);
            if !present
                && self.do_cast_spell_if_can(
                    guid,
                    KALENDRIS_SPELL_SHADOW_WORD_PAIN,
                    CastTarget::Unit(victim),
                )
                && let Some(s) = self.magister_kalendris_state_mut(guid)
            {
                s.shadow_word_pain_timer_ms = hoist15;
            }
        }
        // Mind Flay.
        let flay_due = {
            let Some(s) = self.magister_kalendris_state_mut(guid) else {
                return;
            };
            if s.mind_flay_timer_ms < diff_ms {
                true
            } else {
                s.mind_flay_timer_ms -= diff_ms;
                false
            }
        };
        let hoist14 = self.rng.urand(18_000, 23_000);
        if flay_due
            && self.do_cast_spell_if_can(guid, KALENDRIS_SPELL_MIND_FLAY, CastTarget::Unit(victim))
            && let Some(s) = self.magister_kalendris_state_mut(guid)
        {
            s.mind_flay_timer_ms = hoist14;
        }
        // Mind Blast : melee-scaled re-arm.
        let blast_due = {
            let Some(s) = self.magister_kalendris_state_mut(guid) else {
                return;
            };
            if s.mind_blast_timer_ms < diff_ms {
                true
            } else {
                s.mind_blast_timer_ms -= diff_ms;
                false
            }
        };
        if blast_due {
            let in_melee = self
                .magister_kalendris_state_mut(guid)
                .is_some_and(|s| s.in_melee);
            let hoist103a = self.rng.urand(7000, 10_000);
            let hoist103b = self.rng.urand(2000, 3000);
            if self.do_cast_spell_if_can(guid, KALENDRIS_SPELL_MIND_BLAST, CastTarget::Unit(victim))
                && let Some(s) = self.magister_kalendris_state_mut(guid)
            {
                s.mind_blast_timer_ms = if in_melee { hoist103a } else { hoist103b };
            }
        }
        // Dominate Mind : random player past top aggro.
        let dominate_due = {
            let Some(s) = self.magister_kalendris_state_mut(guid) else {
                return;
            };
            if s.dominate_mind_timer_ms < diff_ms {
                true
            } else {
                s.dominate_mind_timer_ms -= diff_ms;
                false
            }
        };
        if dominate_due {
            let target = self.select_attacking_target(guid, 0, 1, KALENDRIS_SELECT_FLAG_PLAYER);
            if let Some(target) = target {
                let hoist13 = self.rng.urand(25_000, 35_000);
                if self.do_cast_spell_if_can(
                    guid,
                    KALENDRIS_SPELL_DOMINATE_MIND,
                    CastTarget::Unit(target),
                ) && let Some(s) = self.magister_kalendris_state_mut(guid)
                {
                    s.dominate_mind_timer_ms = hoist13;
                }
            }
        }
        // Shadowform below 50%.
        if self.creature_health_percent(guid) < 50.0 {
            let used = self
                .magister_kalendris_state_mut(guid)
                .is_some_and(|s| s.shadowform_used);
            if !used
                && self.do_cast_spell_if_can(guid, KALENDRIS_SPELL_SHADOWFORM, CastTarget::SelfCast)
                && let Some(s) = self.magister_kalendris_state_mut(guid)
            {
                s.shadowform_used = true;
            }
        }
        // Melee/range dance : same fold-out as
        // `chorush_melee_dance` (LOS + mana gates unresolved).
        let in_melee = self
            .magister_kalendris_state_mut(guid)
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
            if !in_melee && (dist2d < 5.0 || dist2d > 30.0) {
                if let Some(ai) = self.ai.get_mut(&guid) {
                    ai.combat_movement = true;
                }
                self.creature_move_chase(guid, victim, 0.0, 0.0);
                if let Some(s) = self.magister_kalendris_state_mut(guid) {
                    s.in_melee = true;
                }
            }
        } else if in_melee && (5.0..=30.0).contains(&dist2d) {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = false;
            }
            self.stop_moving(guid);
            if let Some(s) = self.magister_kalendris_state_mut(guid) {
                s.in_melee = false;
            }
        }
    }

    fn mushgog_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MushgogAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Mushgog(s)) => Some(s),
            _ => None,
        })
    }

    /// `mushgog_reset`.
    pub(super) fn mushgog_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.mushgog_state_mut(guid) {
            s.invocation_timer_ms = 1000;
            s.spore_cloud_timer_ms = 6000;
            s.roots_timer_ms = 2000;
            s.thorn_volley_timer_ms = 3500;
            s.enrage = false;
            s.aggro = false;
        }
    }

    /// `mushgog_aggro`: Griniblix announces once.
    pub(super) fn mushgog_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let announced = self.mushgog_state_mut(guid).is_some_and(|s| s.aggro);
        if announced {
            return;
        }
        // `nearest_creature_with_entry` already filters the dead.
        if let Some(grin) = self.nearest_creature_with_entry(guid, MUSHGOG_NPC_GRINIBLIX, 120.0) {
            self.do_script_text(MUSHGOG_GRINIBLIX_ANNOUNCE_01, grin, None, -1);
        }
        if let Some(s) = self.mushgog_state_mut(guid) {
            s.aggro = true;
        }
    }

    /// `mushgog_just_died`: 1-in-6 black lotus.
    pub(super) fn mushgog_just_died(&mut self, guid: ObjectGuid) {
        if self.rng.urand(0, 5) == 0 {
            // `SummonGameObject(176589, x, y - 5.0, z - 0.5, ...)` (cpp
            // 293): `SetSpawnedByDefault(false)` is the summon default
            // without attach; the `SetRespawnTime(9999999)` lands as the
            // summon lifetime (the `-1` overwritten).
            if let Some(pos) = self.unit_position(guid) {
                self.summon_gameobject(
                    guid,
                    MUSHGOG_GO_BLACK_LOTUS,
                    Position::new(pos.x, pos.y - 5.0, pos.z - 0.5, 0.0),
                    [0.0; 4],
                    9_999_999,
                    false,
                );
            }
        }
    }

    /// `mushgog_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn mushgog_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Spore Cloud : random target.
        let spore_due = {
            let Some(s) = self.mushgog_state_mut(guid) else {
                return;
            };
            if s.spore_cloud_timer_ms < diff_ms {
                true
            } else {
                s.spore_cloud_timer_ms -= diff_ms;
                false
            }
        };
        if spore_due {
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0) {
                let hoist12 = self.rng.urand(7500, 12_000);
                if self.do_cast_spell_if_can(
                    guid,
                    MUSHGOG_SPELL_SPORE_CLOUD,
                    CastTarget::Unit(target),
                ) && let Some(s) = self.mushgog_state_mut(guid)
                {
                    s.spore_cloud_timer_ms = hoist12;
                }
            }
        }
        // Roots.
        let roots_due = {
            let Some(s) = self.mushgog_state_mut(guid) else {
                return;
            };
            if s.roots_timer_ms < diff_ms {
                true
            } else {
                s.roots_timer_ms -= diff_ms;
                false
            }
        };
        let hoist11 = self.rng.urand(8000, 12_000);
        if roots_due
            && self.do_cast_spell_if_can(guid, MUSHGOG_SPELL_ROOTS, CastTarget::Unit(victim))
            && let Some(s) = self.mushgog_state_mut(guid)
        {
            s.roots_timer_ms = hoist11;
        }
        // Thorn Volley.
        let volley_due = {
            let Some(s) = self.mushgog_state_mut(guid) else {
                return;
            };
            if s.thorn_volley_timer_ms < diff_ms {
                true
            } else {
                s.thorn_volley_timer_ms -= diff_ms;
                false
            }
        };
        let hoist10 = self.rng.urand(5000, 9000);
        if volley_due
            && self.do_cast_spell_if_can(guid, MUSHGOG_SPELL_THORN_VOLLEY, CastTarget::Unit(victim))
            && let Some(s) = self.mushgog_state_mut(guid)
        {
            s.thorn_volley_timer_ms = hoist10;
        }
        // Enrage below 20% : untriggered cast, latched.
        if self.creature_health_percent(guid) < 20.0 {
            let enraged = self.mushgog_state_mut(guid).is_some_and(|s| s.enrage);
            if !enraged {
                let _ = self.do_cast_spell_if_can(guid, MUSHGOG_SPELL_ENRAGE, CastTarget::SelfCast);
                if let Some(s) = self.mushgog_state_mut(guid) {
                    s.enrage = true;
                }
            }
        }
        // Invocation pull : high-ground targets only, 5.0 up.
        let invocation_due = {
            let Some(s) = self.mushgog_state_mut(guid) else {
                return;
            };
            if s.invocation_timer_ms < diff_ms {
                true
            } else {
                s.invocation_timer_ms -= diff_ms;
                false
            }
        };
        if invocation_due {
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0) {
                let high = self.object_position(target).is_some_and(|p| p.z > 142.0);
                if high {
                    let me = self.unit_position(guid).unwrap_or_default();
                    let facing = self.object_position(target).map_or(0.0, |p| p.o);
                    let at = Position::new(me.x, me.y, me.z + 5.0, facing);
                    self.send_spell_go_simple(guid, MUSHGOG_SPELL_GO_VISUAL, target);
                    if target.is_player() {
                        self.teleport_player_in_map(target, at);
                    } else {
                        self.teleport_creature_in_map(target, at);
                    }
                    let hoist9 = self.rng.urand(5000, 10_000);
                    if let Some(s) = self.mushgog_state_mut(guid) {
                        s.invocation_timer_ms = hoist9;
                    }
                }
            }
        }
    }

    fn the_razza_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TheRazzaAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::TheRazza(s)) => Some(s),
            _ => None,
        })
    }

    /// `the_razza_reset`.
    pub(super) fn the_razza_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.the_razza_state_mut(guid) {
            s.invocation_timer_ms = 1000;
            s.poison_bolt_timer_ms = 5000;
            s.chain_lightning_timer_ms = 9000;
            s.aggro = false;
        }
    }

    /// `the_razza_aggro`.
    pub(super) fn the_razza_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let announced = self.the_razza_state_mut(guid).is_some_and(|s| s.aggro);
        if announced {
            return;
        }
        if let Some(grin) = self.nearest_creature_with_entry(guid, RAZZA_NPC_GRINIBLIX, 120.0) {
            self.do_script_text(RAZZA_GRINIBLIX_ANNOUNCE_02, grin, None, -1);
        }
        if let Some(s) = self.the_razza_state_mut(guid) {
            s.aggro = true;
        }
    }

    /// `the_razza_just_died`.
    pub(super) fn the_razza_just_died(&mut self, guid: ObjectGuid) {
        if let Some(grin) = self.nearest_creature_with_entry(guid, RAZZA_NPC_GRINIBLIX, 120.0) {
            self.do_script_text(RAZZA_GRINIBLIX_ANNOUNCE_03, grin, None, -1);
        }
    }

    /// `the_razza_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn the_razza_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Poison Bolt : fixed re-arm.
        let bolt_due = {
            let Some(s) = self.the_razza_state_mut(guid) else {
                return;
            };
            if s.poison_bolt_timer_ms < diff_ms {
                true
            } else {
                s.poison_bolt_timer_ms -= diff_ms;
                false
            }
        };
        if bolt_due
            && self.do_cast_spell_if_can(guid, RAZZA_SPELL_POISON_BOLT, CastTarget::Unit(victim))
            && let Some(s) = self.the_razza_state_mut(guid)
        {
            s.poison_bolt_timer_ms = 6000;
        }
        // Chain Lightning.
        let chain_due = {
            let Some(s) = self.the_razza_state_mut(guid) else {
                return;
            };
            if s.chain_lightning_timer_ms < diff_ms {
                true
            } else {
                s.chain_lightning_timer_ms -= diff_ms;
                false
            }
        };
        let hoist8 = self.rng.urand(4000, 7000);
        if chain_due
            && self.do_cast_spell_if_can(
                guid,
                RAZZA_SPELL_CHAIN_LIGHTNING,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.the_razza_state_mut(guid)
        {
            s.chain_lightning_timer_ms = hoist8;
        }
        // Invocation pull : high-ground targets only, 5.0 up.
        let invocation_due = {
            let Some(s) = self.the_razza_state_mut(guid) else {
                return;
            };
            if s.invocation_timer_ms < diff_ms {
                true
            } else {
                s.invocation_timer_ms -= diff_ms;
                false
            }
        };
        if invocation_due {
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0) {
                let high = self.object_position(target).is_some_and(|p| p.z > 142.0);
                if high {
                    let me = self.unit_position(guid).unwrap_or_default();
                    let facing = self.object_position(target).map_or(0.0, |p| p.o);
                    let at = Position::new(me.x, me.y, me.z + 5.0, facing);
                    self.send_spell_go_simple(guid, RAZZA_SPELL_GO_VISUAL, target);
                    if target.is_player() {
                        self.teleport_player_in_map(target, at);
                    } else {
                        self.teleport_creature_in_map(target, at);
                    }
                    let hoist7 = self.rng.urand(5000, 10_000);
                    if let Some(s) = self.the_razza_state_mut(guid) {
                        s.invocation_timer_ms = hoist7;
                    }
                }
            }
        }
    }

    fn captured_sprite_darter_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut CapturedSpriteDarterAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::CapturedSpriteDarter(s)) => Some(s),
            _ => None,
        })
    }

    /// `captured_sprite_darter_reset`.
    pub(super) fn captured_sprite_darter_reset(&mut self, guid: ObjectGuid) {
        let path = self.rng.urand(0, 10) as u8;
        let start = self.rng.urand(0, 3000);
        let burn = self.rng.urand(3000, 6000);
        if let Some(s) = self.captured_sprite_darter_state_mut(guid) {
            s.run = false;
            s.event_start = false;
            s.kindal_guid = ObjectGuid::EMPTY;
            s.gate_guid = ObjectGuid::EMPTY;
            s.move_point = 0;
            s.run_path = path;
            s.run_start_timer_ms = start;
            s.mana_burn_timer_ms = burn;
        }
    }

    /// `captured_sprite_darter_enter_evade` pre-base.
    /// The never calls the base evade; the dispatcher still runs base
    /// evade + reset after this hook.
    pub(super) fn captured_sprite_darter_enter_evade(&mut self, guid: ObjectGuid) {
        self.remove_all_auras(guid);
        // `DeleteThreatList` + `CombatStop(true)` and the
        // chase-only `MotionMaster::Clear`.
        self.delete_threat_list(guid);
        self.combat_stop(guid, true);
        self.motion_clear(guid);
        if let Some(s) = self.captured_sprite_darter_state_mut(guid) {
            s.move_point = s.move_point.saturating_sub(1);
        }
    }

    /// `captured_sprite_darter_just_died` (`feralas.cpp:684-693`):
    /// the dead sprite reports to its kindal escort, then
    /// `ForcedDespawn(10s)` : the corpse shows 10s; the
    /// kill-staged respawn yields to the delayed flow.
    pub(super) fn captured_sprite_darter_just_died(&mut self, guid: ObjectGuid) {
        let kindal = self
            .captured_sprite_darter_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.kindal_guid);
        if !kindal.is_empty() {
            self.kindal_sprite_died(kindal);
        }
        let delay = self.creature_respawn_delay(guid);
        self.respawns_due.remove(&guid);
        self.despawn_creature_after(guid, 10_000, delay);
    }

    fn kindal_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KindalMoonweaverAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::KindalMoonweaver(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_kindal_moonweaverAI::Reset` (`feralas.cpp:607-611`):
    /// clear the event flag while not following.
    pub(crate) fn kindal_reset(&mut self, guid: ObjectGuid) {
        if !self.escort_has_state(guid, crate::escort::STATE_FOLLOW_INPROGRESS)
            && let Some(s) = self.kindal_state_mut(guid)
        {
            s.event_started = false;
        }
    }

    /// `npc_kindal_moonweaverAI::JustRespawned` (`feralas.cpp:613-617`):
    /// re-arm `IMMUNE_TO_NPC` (the follow restart re-clears it at
    /// accept, mirroring `FollowerAI::JustRespawned`).
    pub(crate) fn kindal_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `npc_kindal_moonweaverAI::JustDied` (`feralas.cpp:619-624`):
    /// the follow framework handles the quest fail; respawn in 10 s.
    pub(crate) fn kindal_just_died(&mut self, guid: ObjectGuid) {
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.respawn_delay = 10;
        }
    }

    /// `npc_kindal_moonweaverAI::EnterCombat` (`feralas.cpp:632`):
    /// random aggro yell.
    pub(crate) fn kindal_aggro(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let text = self.rng.urand(4_122, 4_124);
        #[allow(clippy::cast_possible_wrap)]
        self.do_script_text(text as i32, guid, Some(victim), -1);
    }

    /// `npc_kindal_moonweaverAI::BeginEvent` (`feralas.cpp:766-795`,
    /// S12 kindal-cage GO arm): the closest cage door (143979) in
    /// 100.0 goes `READY`; every captured sprite darter (7997) in
    /// 40.0 of the gate resets and wires back to this kindal.
    /// No cage in range aborts, as in the oracle.
    pub(crate) fn kindal_begin_event(&mut self, kindal: ObjectGuid) {
        const GO_CAGE_DOOR: u32 = 143_979;
        const NPC_CAPTURED_SPRITE_DARTER: u32 = 7_997;
        let Some(gate) = self.nearest_gameobject_with_entry(kindal, GO_CAGE_DOOR, 100.0) else {
            return;
        };
        // Script AI materializes lazily; the accept path is the
        // escort's first touch.
        self.ensure_ai(kindal);
        if let Some(s) = self.kindal_state_mut(kindal) {
            s.saved_sprite_darter = 0;
            s.died_sprite_darter = 0;
            s.event_started = true;
        }
        let _ = self.object_set_field(gate, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
        let gate_pos = self.object_position(gate).unwrap_or_default();
        let sprites: Vec<ObjectGuid> = self
            .creatures
            .values()
            .filter(|c| {
                c.info.entry == NPC_CAPTURED_SPRITE_DARTER
                    && crate::visibility::dist2d(c.unit.world.position(), gate_pos) <= 40.0
            })
            .map(|c| c.unit.guid())
            .collect();
        for sprite in sprites {
            self.ensure_ai(sprite);
            self.captured_sprite_darter_reset(sprite);
            if let Some(s) = self.captured_sprite_darter_state_mut(sprite) {
                s.kindal_guid = kindal;
                s.gate_guid = gate;
                s.event_start = true;
            }
        }
    }

    /// `npc_kindal_moonweaverAI::SpriteSaved` (`feralas.cpp:797-815`):
    /// six saved darters complete quest 2969 at the leader.
    pub(crate) fn kindal_sprite_saved(&mut self, kindal: ObjectGuid) {
        const QUEST_FREEDOM_FOR_ALL_CREATURES: u32 = 2_969;
        const REQUEST_SAVED_SPRITE_DARTER: u8 = 6;
        const SAY_KINDAL_SUCCESS: i32 = 4_080;
        let saved = match self.kindal_state_mut(kindal) {
            Some(s) => {
                s.saved_sprite_darter = s.saved_sprite_darter.saturating_add(1);
                s.saved_sprite_darter
            }
            None => return,
        };
        if saved < REQUEST_SAVED_SPRITE_DARTER {
            return;
        }
        if let Some(leader) = self.follower_leader(kindal)
            && self.player_quest_incomplete(leader, QUEST_FREEDOM_FOR_ALL_CREATURES)
        {
            let pos = self.unit_position(kindal).unwrap_or_default();
            self.group_event_happens(leader, QUEST_FREEDOM_FOR_ALL_CREATURES, pos);
            self.do_script_text(SAY_KINDAL_SUCCESS, kindal, Some(leader), -1);
        }
        self.follower_set_complete(kindal, true);
        self.kindal_end_event(kindal);
    }

    /// `npc_kindal_moonweaverAI::SpriteDied` (`feralas.cpp:817-832`):
    /// more than five deaths fail quest 2969 at the leader.
    /// Dead-before-start reports drop, as in the oracle.
    pub(crate) fn kindal_sprite_died(&mut self, kindal: ObjectGuid) {
        const QUEST_FREEDOM_FOR_ALL_CREATURES: u32 = 2_969;
        const SAY_KINDAL_FAIL_SPRITES: i32 = 4_081;
        let died = match self.kindal_state_mut(kindal) {
            Some(s) => {
                if !s.event_started {
                    return;
                }
                s.died_sprite_darter = s.died_sprite_darter.saturating_add(1);
                s.died_sprite_darter
            }
            None => return,
        };
        if died <= 5 {
            return;
        }
        if let Some(leader) = self.follower_leader(kindal)
            && self.player_quest_incomplete(leader, QUEST_FREEDOM_FOR_ALL_CREATURES)
        {
            self.fail_quest(leader, QUEST_FREEDOM_FOR_ALL_CREATURES);
            self.do_script_text(SAY_KINDAL_FAIL_SPRITES, kindal, Some(leader), -1);
        }
        self.follower_set_complete(kindal, false);
        self.kindal_end_event(kindal);
    }

    /// `npc_kindal_moonweaverAI::EndEvent` (`feralas.cpp:834-840`):
    /// a completed follow (post-event state) closes and the
    /// escort respawns in 10 s.
    fn kindal_end_event(&mut self, kindal: ObjectGuid) {
        if !self.escort_has_state(kindal, crate::escort::STATE_FOLLOW_POSTEVENT) {
            return;
        }
        self.follower_set_complete(kindal, false);
        if let Some(c) = self.creatures.get_mut(&kindal) {
            c.respawn_delay = 10;
        }
    }

    /// `captured_sprite_darter_update` . The OOC arm
    /// holds both the cage-gate start and the run chain ; the
    /// mana-burn arm only runs in combat.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn captured_sprite_darter_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            // Both guids stay empty until the unported kindal `BeginEvent`
            // writes them.
            let (event_start, run, kindal, gate) = self
                .captured_sprite_darter_state_mut(guid)
                .map_or((false, false, ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                    (s.event_start, s.run, s.kindal_guid, s.gate_guid)
                });
            if kindal.is_empty() || gate.is_empty() {
                return;
            }
            if event_start && !run && self.go_state(gate) == GO_STATE_ACTIVE {
                let due = {
                    let Some(s) = self.captured_sprite_darter_state_mut(guid) else {
                        return;
                    };
                    if s.run_start_timer_ms < diff_ms {
                        true
                    } else {
                        s.run_start_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    // `SetFactionTemporary(FACTION_ESCORTEE_SPRITE=10,
                    // TEMPFACTION_RESTORE_RESPAWN)` (`feralas.cpp:711`)
                    // via the S6 temporary-faction stage.
                    self.set_faction_temporary(guid, 10, crate::state::TEMPFACTION_RESTORE_RESPAWN);
                    if let Some(s) = self.captured_sprite_darter_state_mut(guid) {
                        s.run = true;
                    }
                }
            }
            // Run chain. The only re-issues while not on
            // point motion; that filter folds out here (unresolved), so the
            // current leg re-issues every OOC tick until arrival advances it.
            let running = self
                .captured_sprite_darter_state_mut(guid)
                .is_some_and(|s| s.run);
            if running {
                let (path, point) = self
                    .captured_sprite_darter_state_mut(guid)
                    .map_or((0, 0), |s| (s.run_path, s.move_point));
                let legs = SPRITE_RUN_PATHS[path as usize % SPRITE_RUN_PATHS.len()];
                match point {
                    0 => {
                        let leg = SPRITE_MOVE_POINTS[legs[0] as usize % SPRITE_MOVE_POINTS.len()];
                        self.creature_move_point(
                            guid,
                            0,
                            Position::new(leg[0], leg[1], leg[2], 0.0),
                            crate::motion::MOVE_PATHFINDING,
                            0.0,
                            0.0,
                        );
                        if let Some(s) = self.captured_sprite_darter_state_mut(guid) {
                            s.move_point = 1;
                        }
                    }
                    1 => {
                        let leg = SPRITE_MOVE_POINTS[legs[1] as usize % SPRITE_MOVE_POINTS.len()];
                        self.creature_move_point(
                            guid,
                            1,
                            Position::new(leg[0], leg[1], leg[2], 0.0),
                            crate::motion::MOVE_PATHFINDING,
                            0.0,
                            0.0,
                        );
                        if let Some(s) = self.captured_sprite_darter_state_mut(guid) {
                            s.move_point = 2;
                        }
                    }
                    _ => {
                        // Run leg done (`feralas.cpp:733-740`): report
                        // to the kindal escort, then `ForcedDespawn`
                        // (normal respawn path).
                        let kindal = self
                            .captured_sprite_darter_state_mut(guid)
                            .map_or(ObjectGuid::EMPTY, |s| s.kindal_guid);
                        if !kindal.is_empty() {
                            self.kindal_sprite_saved(kindal);
                        }
                        self.despawn_creature_now(guid, 0);
                    }
                }
            }
            return;
        };
        // Mana Burn only ticks against mana victims (`feralas.cpp:751`).
        if usize::from(self.unit_power_type(victim)) == mangos_entities::unit::POWER_MANA {
            let burn_due = {
                let Some(s) = self.captured_sprite_darter_state_mut(guid) else {
                    return;
                };
                if s.mana_burn_timer_ms < diff_ms {
                    true
                } else {
                    s.mana_burn_timer_ms -= diff_ms;
                    false
                }
            };
            let hoist6 = self.rng.urand(7000, 10_000);
            if burn_due
                && self.do_cast_spell_if_can(guid, SPRITE_SPELL_MANA_BURN, CastTarget::Unit(victim))
                && let Some(s) = self.captured_sprite_darter_state_mut(guid)
            {
                s.mana_burn_timer_ms = hoist6;
            }
        }
    }

    fn skarr_the_unbreakable_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut SkarrTheUnbreakableAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SkarrTheUnbreakable(s)) => Some(s),
            _ => None,
        })
    }

    /// `skarr_the_unbreakable_reset`.
    pub(super) fn skarr_the_unbreakable_reset(&mut self, guid: ObjectGuid) {
        let cleave = self.rng.urand(7000, 10_000);
        let mortal = self.rng.urand(8000, 12_000);
        let knockdown = self.rng.urand(5000, 7000);
        if let Some(s) = self.skarr_the_unbreakable_state_mut(guid) {
            s.invocation_timer_ms = 1000;
            s.cleave_timer_ms = cleave;
            s.mortal_strike_timer_ms = mortal;
            s.knockdown_timer_ms = knockdown;
            s.aggro = false;
        }
    }

    /// `skarr_the_unbreakable_aggro`.
    pub(super) fn skarr_the_unbreakable_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let announced = self
            .skarr_the_unbreakable_state_mut(guid)
            .is_some_and(|s| s.aggro);
        if announced {
            return;
        }
        if let Some(grin) = self.nearest_creature_with_entry(guid, SKARR_NPC_GRINIBLIX, 120.0) {
            self.do_script_text(SKARR_GRINIBLIX_ANNOUNCE_04, grin, None, -1);
        }
        if let Some(s) = self.skarr_the_unbreakable_state_mut(guid) {
            s.aggro = true;
        }
    }

    /// `skarr_the_unbreakable_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn skarr_the_unbreakable_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Cleave.
        let cleave_due = {
            let Some(s) = self.skarr_the_unbreakable_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        let hoist5 = self.rng.urand(7000, 10_000);
        if cleave_due
            && self.do_cast_spell_if_can(guid, SKARR_SPELL_CLEAVE, CastTarget::Unit(victim))
            && let Some(s) = self.skarr_the_unbreakable_state_mut(guid)
        {
            s.cleave_timer_ms = hoist5;
        }
        // Mortal Strike.
        let mortal_due = {
            let Some(s) = self.skarr_the_unbreakable_state_mut(guid) else {
                return;
            };
            if s.mortal_strike_timer_ms < diff_ms {
                true
            } else {
                s.mortal_strike_timer_ms -= diff_ms;
                false
            }
        };
        let hoist4 = self.rng.urand(9000, 15_000);
        if mortal_due
            && self.do_cast_spell_if_can(guid, SKARR_SPELL_MORTAL_STRIKE, CastTarget::Unit(victim))
            && let Some(s) = self.skarr_the_unbreakable_state_mut(guid)
        {
            s.mortal_strike_timer_ms = hoist4;
        }
        // Knockdown.
        let knockdown_due = {
            let Some(s) = self.skarr_the_unbreakable_state_mut(guid) else {
                return;
            };
            if s.knockdown_timer_ms < diff_ms {
                true
            } else {
                s.knockdown_timer_ms -= diff_ms;
                false
            }
        };
        let hoist3 = self.rng.urand(10_000, 13_000);
        if knockdown_due
            && self.do_cast_spell_if_can(guid, SKARR_SPELL_KNOCKDOWN, CastTarget::Unit(victim))
            && let Some(s) = self.skarr_the_unbreakable_state_mut(guid)
        {
            s.knockdown_timer_ms = hoist3;
        }
        // Invocation pull : high-ground targets only, 5.0 up.
        let invocation_due = {
            let Some(s) = self.skarr_the_unbreakable_state_mut(guid) else {
                return;
            };
            if s.invocation_timer_ms < diff_ms {
                true
            } else {
                s.invocation_timer_ms -= diff_ms;
                false
            }
        };
        if invocation_due {
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0) {
                let high = self.object_position(target).is_some_and(|p| p.z > 142.0);
                if high {
                    let me = self.unit_position(guid).unwrap_or_default();
                    let facing = self.object_position(target).map_or(0.0, |p| p.o);
                    let at = Position::new(me.x, me.y, me.z + 5.0, facing);
                    self.send_spell_go_simple(guid, SKARR_SPELL_GO_VISUAL, target);
                    if target.is_player() {
                        self.teleport_player_in_map(target, at);
                    } else {
                        self.teleport_creature_in_map(target, at);
                    }
                    let hoist2 = self.rng.urand(5000, 10_000);
                    if let Some(s) = self.skarr_the_unbreakable_state_mut(guid) {
                        s.invocation_timer_ms = hoist2;
                    }
                }
            }
        }
    }
}
