//! Molten Core creature scripts.
//!
//! Lane `cai_mc`: per-script consts + state (16 `*Ai` structs) and the
//! `Map` bodies for the Molten Core creature scripts. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*`
//! arms) stays in the parent `content` module and routes here.
//!
//! Covers the Molten Core boss scripts (census below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_mc (consts + state) =====
// Molten Core creature AI.
// Integration landed: `CreatureScriptAi` variants + `for_script` arms +
// local `*_state_mut` accessors (+ `ai.rs` per-variant accessors) +
// `creature_script_*` dispatcher arms all present (parent routes here).
// Exemplars reused: `content.rs` HerodAi/SmiteState structs, `herod_*` /
// `trainee_*` / `update_smite` bodies, `script_combat_drive`,
// `do_cast_spell_if_can`, `creature_health_percent`.
//
// Per script: {script_name, suggested CreatureScriptAi variant, state struct, hooks}.
// - boss_baron_geddon | BaronGeddon | BaronGeddonAi | reset, aggro, just_died, update
// - boss_garr | Garr | GarrAi | reset, aggro, just_died, spell_hit, update (+ garr_firesworn_just_died helper)
// - mob_firesworn | Firesworn | FireswornAi | reset, aggro, just_died, spell_hit, update
// - boss_gehennas | Gehennas | GehennasAi | reset, aggro, just_died, update
// - boss_golemagg | Golemagg | GolemaggAi | reset, aggro, enter_evade, just_died, damage_taken, update (+ golemagg_kill_adds helper)
// - mob_core_rager | CoreRager | CoreRagerAi | reset, aggro, damage_taken, update
// - boss_lucifron | Lucifron | LucifronAi | reset, aggro, just_died, update
// - boss_majordomo | Majordomo | MajordomoAi | reset, summoned_creature_just_died, just_reached_home, killed_unit, aggro, movement_inform, update, on_script_event (+ majordomo_domo_event helper)
// - boss_ragnaros | Ragnaros | RagnarosAi | reset, aggro, spell_hit_target, just_died, killed_unit, update (+ ragnaros_summon_sons_of_flame / ragnaros_update_lava_burst / ragnaros_do_lava_burst / ragnaros_check_for_melee helpers)
// - boss_shazzrah | Shazzrah | ShazzrahAi | reset, aggro, just_died, update
// - boss_sulfuron | Sulfuron | SulfuronAi | reset, aggro, just_died, update
// - mob_firewalker | Firewalker | FirewalkerAi | reset, aggro, update
// - mob_ancient_core_hound | AncientCoreHound | AncientCoreHoundAi | reset, just_died, update
// - mob_core_hound | CoreHound | CoreHoundAi | reset, aggro, damage_taken, update (+ core_hound_resurrect_self / core_hound_feign_death / core_hound_kill_self helpers)
// - mob_firelord | Firelord | FirelordAi | reset, aggro, just_summoned, update
// - mob_lava_surger | LavaSurger | LavaSurgerAi | reset, just_died, update
//
// Reused from content.rs (NOT redefined here): DONE, IN_PROGRESS,
// MC_NOT_STARTED, MC_TYPE_* (0-9), MC_DATA_GARR, MC_DATA_GOLEMAGG,
// MC_NPC_MAJORDOMO, MC_NPC_CORE_RAGER, MC_NPC_CORE_HOUND,
// MC_NPC_FIRESWORN, MC_NPC_FLAMEWAKER_ELITE, MC_NPC_FLAMEWAKER_HEALER,
// MC_DOMO_RECOVERY_FLAGS (UNIT_FLAG_PET_RENAME |
// UNIT_FLAG_IMMUNE_TO_PLAYER | UNIT_FLAG_IN_COMBAT),
// MC_UNIT_NPC_FLAG_GOSSIP, STAND_STATE_STAND,
// TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT (kind 4).

// ---- `boss_baron_geddon` ----
const GEDDON_EMOTE_SERVICE: i32 = 8253;
const GEDDON_SPELL_INFERNO: u32 = 19_695;
const GEDDON_SPELL_IGNITEMANA: u32 = 19_659;
const GEDDON_SPELL_LIVINGBOMB: u32 = 20_475;
const GEDDON_SPELL_ARMAGEDDOM: u32 = 20_478;
const GEDDON_SPELL_INFERNO_DAMAGE: u32 = 19_698;

// ---- `boss_garr` ----
const GARR_SPELL_ANTIMAGICPULSE: u32 = 19_492;
const GARR_SPELL_MAGMASHACKLES: u32 = 19_496;
const GARR_SPELL_ENRAGE: u32 = 19_516;
const GARR_SPELL_SEPARATION_ANXIETY: u32 = 23_487;
const GARR_SPELL_ERUPTION_TRIGGER: u32 = 20_482;
const GARR_SPELL_ENRAGE_TRIGGER: u32 = 19_515;
const GARR_EMOTE_MASSIVE_ERUPTION: i32 = 8254;
// `EVENT_ANTIMAGICPULSE = 1` -> anti_magic_timer_ms;
// `EVENT_MAGMASHACKLES = 2` -> magma_shackles_timer_ms;
// `EVENT_MASSIVE_ERUPTION = 3` -> massive_eruption_timer_ms.
const FIRESWORN_SPELL_THRASH: u32 = 3391;
const FIRESWORN_SPELL_IMMOLATE: u32 = 15_732;
const FIRESWORN_SPELL_ADD_ERUPTION: u32 = 19_497;
const FIRESWORN_SPELL_MASSIVE_ERUPTION: u32 = 20_483;
// `EVENT_IMMOLATE = 1` -> immolate_timer_ms.

// ---- `boss_gehennas` ----
const GEHENNAS_SPELL_GEHENNAS_CURSE: u32 = 19_716;
const GEHENNAS_SPELL_RAIN_OF_FIRE: u32 = 19_717;
const GEHENNAS_SPELL_SHADOW_BOLT_RANDOM: u32 = 19_728;
const GEHENNAS_SPELL_SHADOW_BOLT_TARGET: u32 = 19_729;

// ---- `boss_golemagg` ----
const GOLEMAGG_SPELL_PYROBLAST: u32 = 20_228;
const GOLEMAGG_SPELL_EARTHQUAKE: u32 = 19_798;
const GOLEMAGG_SPELL_GOLEMAGG_TRUST: u32 = 20_553;
const GOLEMAGG_SPELL_ATTRACK_RAGER: u32 = 20_544;
// `EVENT_PYROBLAST = 1` -> pyroblast_timer_ms;
// `EVENT_EARTHQUAKE = 2` -> earthquake_timer_ms;
// `EVENT_GOLEMAGG_TRUST = 3` -> trust_timer_ms.
const CORERAGER_SPELL_MANGLE: u32 = 19_820;
const CORERAGER_SPELL_FULL_HEAL: u32 = 17_683;
const CORERAGER_EMOTE_LOWHP: i32 = 7865;
// `EVENT_MANGLE = 1` -> mangle_timer_ms; `EVENT_CHECK_LEASH = 3` ->
// leash_check_timer_ms (`EVENT_TRASH = 2` is-commented-out, dropped).

// ---- `boss_lucifron` ----
const LUCIFRON_SPELL_IMPENDING_DOOM: u32 = 19_702;
const LUCIFRON_SPELL_CURSE: u32 = 19_703;
const LUCIFRON_SPELL_SHADOW_SHOCK: u32 = 19_460;
// `EventImpendingDoom = 1` -> impending_doom_timer_ms (10s / 20s, 100ms retry);
// `EventCurse = 2` -> curse_timer_ms (20s / 15s, 100ms retry);
// `EventShadowShock = 3` -> shadow_shock_timer_ms (6s / 6s, no retry).

// ---- `boss_majordomo` ----
const DOMO_POINT_RESPAWN: u32 = 1;
/// `POINT_RESPAWN_O`.
const DOMO_POINT_RESPAWN_O: f32 = 2.91086;
/// `SetOrientation(5.231960f)`
/// `DomoEvent` case 15).
const DOMO_EVENT_15_O: f32 = 5.23196;
const DOMO_POINT_SUMMON1: u32 = 2;
const DOMO_POINT_SUMMON2: u32 = 3;
const DOMO_POINT_SUMMON3: u32 = 4;
const DOMO_SAY_AGGRO: i32 = 7612;
const DOMO_SAY_SLAY: i32 = 9425;
const DOMO_SAY_DEFEAT1: i32 = 7561;
const DOMO_SAY_DEFEAT2: i32 = 7567;
const DOMO_SAY_DEFEAT3: i32 = 7568;
const DOMO_SAY_LAST_ADD: i32 = 8545;
const DOMO_SAY_MAJ: i32 = 7655;
const DOMO_SAY_SUMMON_MAJ: i32 = 7657;
const DOMO_SAY_ARRIVAL1_RAG: i32 = 7636;
const DOMO_SAY_ARRIVAL2_MAJ: i32 = 7661;
const DOMO_SAY_ARRIVAL3_RAG: i32 = 7662;
const DOMO_SPELL_AEGIS_OF_RAGNAROS: u32 = 20_620;
const DOMO_SPELL_MAGIC_REFLECTION: u32 = 20_619;
const DOMO_SPELL_DAMAGE_SHIELD: u32 = 21_075;
const DOMO_SPELL_TELEPORT_TARGET: u32 = 20_534;
const DOMO_SPELL_TELEPORT_RANDOM: u32 = 20_618;
const DOMO_SPELL_ENCOURAGEMENT: u32 = 21_086;
const DOMO_SPELL_IMMUNITY: u32 = 21_087;
const DOMO_SPELL_CHAMPION: u32 = 21_090;
const DOMO_SPELL_SEPARATION_ANXIETY: u32 = 21_094;
const DOMO_SPELL_VISUAL_TELEPORT: u32 = 19_484;
const DOMO_SPELL_MAJORDOMO_TELEPORT: u32 = 19_527;
const DOMO_SPELL_ELEMENTAL_FIRE: u32 = 19_773;
const DOMO_SPELL_SUMMON_RAGNAROS: u32 = 19_774;
const DOMO_FACTION_FRIENDLY: u32 = 1080;
const DOMO_NPC_RAGNAROS: u32 = 11_502;
/// `OBJECT_LAVA_STEAM` / `OBJECT_LAVA_SPLASH`: spawned
/// before Ragnaros (`DomoEvent` case 6).
const DOMO_OBJECT_LAVA_STEAM: u32 = 178_107;
const DOMO_OBJECT_LAVA_SPLASH: u32 = 178_108;
const DOMO_EMOTE_ONESHOT_ROAR: u32 = 15;
const DOMO_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;
const DOMO_UNIT_FLAG_PET_RENAME: u32 = 0x10;
const DOMO_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
const DOMO_UNIT_FLAG_IN_COMBAT: u32 = 0x0008_0000;
/// Add spawn table (`m_aBosspawnLocs`): (entry, x, y, z, o).
/// Entries reuse `MC_NPC_FLAMEWAKER_ELITE` / `MC_NPC_FLAMEWAKER_HEALER`.
const DOMO_SPAWN_LOCS: [(u32, f32, f32, f32, f32); 8] = [
    (
        MC_NPC_FLAMEWAKER_ELITE,
        737.945,
        -1_156.48,
        -118.945,
        4.468_04,
    ),
    (
        MC_NPC_FLAMEWAKER_ELITE,
        752.52,
        -1_191.02,
        -118.218,
        2.495_82,
    ),
    (
        MC_NPC_FLAMEWAKER_ELITE,
        752.953,
        -1_163.94,
        -118.869,
        3.700_1,
    ),
    (
        MC_NPC_FLAMEWAKER_ELITE,
        738.814,
        -1_197.4,
        -118.018,
        1.832_6,
    ),
    (
        MC_NPC_FLAMEWAKER_HEALER,
        746.939,
        -1_194.87,
        -118.016,
        2.216_57,
    ),
    (
        MC_NPC_FLAMEWAKER_HEALER,
        747.132,
        -1_158.87,
        -118.897,
        4.031_71,
    ),
    (
        MC_NPC_FLAMEWAKER_HEALER,
        757.116,
        -1_170.12,
        -118.793,
        3.403_39,
    ),
    (
        MC_NPC_FLAMEWAKER_HEALER,
        755.91,
        -1_184.46,
        -118.449,
        2.809_98,
    ),
];

// ---- `boss_ragnaros` ----
const RAGNAROS_SAY_REINFORCEMENTS1: i32 = 8572;
const RAGNAROS_SAY_REINFORCEMENTS2: i32 = 8573;
const RAGNAROS_SAY_HAND: i32 = 9426;
const RAGNAROS_SAY_WRATH: i32 = 9427;
const RAGNAROS_SAY_KILL: i32 = 7626;
const RAGNAROS_SAY_MAGMABURST: i32 = -1_409_018;
const RAGNAROS_SAY_ARRIVAL5_RAG: i32 = 7685;
const RAGNAROS_SPELL_ELEMENTAL_FIRE_KILL: u32 = 19_773;
const RAGNAROS_SPELL_ELEMENTAL_FIRE_AURA: u32 = 20_563;
const RAGNAROS_SPELL_MELT_WEAPON_AURA: u32 = 21_387;
const RAGNAROS_SPELL_WRATH_OF_RAGNAROS: u32 = 20_566;
const RAGNAROS_SPELL_MAGMA_BLAST: u32 = 20_565;
const RAGNAROS_SPELL_MIGHT_OF_RAGNAROS: u32 = 21_154;
const RAGNAROS_SPELL_SUBMERGE_VISUAL: u32 = 20_567;
const RAGNAROS_SPELL_SUBMERGE_EFFECT: u32 = 21_859;
const RAGNAROS_SPELL_EMERGE_VISUAL: u32 = 20_568;
const RAGNAROS_NPC_SON_OF_FLAME: u32 = 12_143;
/// `POWER_MANA` (power type 0) for the Might target filter.
const MC_POWER_MANA: u8 = 0;
const RAGNAROS_EMOTE_ONESHOT_ROAR: u32 = 15;
const RAGNAROS_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
const RAGNAROS_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const RAGNAROS_STAND_STATE_CUSTOM: u8 = 9;
/// `GO_LAVA_BURST`: `DoLavaBurst` summon.
const RAGNAROS_GO_LAVA_BURST: u32 = 178_088;
/// Lava-burst GO spots (`PositionOfLavaBursts`): (x, y, z).
const RAGNAROS_LAVA_BURSTS: [(f32, f32, f32); 9] = [
    (812.0, -821.0, -232.0),
    (832.0, -798.0, -232.0),
    (820.0, -745.0, -232.0),
    (865.0, -807.0, -232.0),
    (894.0, -792.0, -232.0),
    (874.0, -839.0, -232.0),
    (862.0, -869.0, -232.0),
    (827.0, -873.0, -231.3),
    (760.0, -827.0, -232.0),
];
/// Sons spawn spots (`PositionOfAdds`): (x, y, z, o).
const RAGNAROS_SON_SPOTS: [(f32, f32, f32, f32); 8] = [
    (811.448, -814.058, -233.177, 0.0),
    (819.699, -894.288, -231.258, 1.282_81),
    (825.412, -869.328, -231.759, 1.242_53),
    (842.542, -797.822, -233.34, 0.0),
    (866.345, -891.08, -231.449, 2.010_42),
    (870.668, -821.862, -232.938, 0.0),
    (871.282, -858.217, -231.855, 2.460_03),
    (887.501, -791.383, -231.108, 3.549_88),
];

// ---- `boss_shazzrah` ----
const SHAZZRAH_SPELL_ARCANEEXPLOSION: u32 = 19_712;
const SHAZZRAH_SPELL_SHAZZRAHCURSE: u32 = 19_713;
const SHAZZRAH_SPELL_DEADENMAGIC: u32 = 19_714;
const SHAZZRAH_SPELL_COUNTERSPELL: u32 = 19_715;
const SHAZZRAH_SPELL_GATE_DUMMY: u32 = 23_138;

// ---- `boss_sulfuron` ----
const SULFURON_SPELL_DARKSTRIKE: u32 = 19_777;
const SULFURON_SPELL_DEMORALIZINGSHOUT: u32 = 19_778;
const SULFURON_SPELL_INSPIRE: u32 = 19_779;
const SULFURON_SPELL_KNOCKDOWN: u32 = 19_780;
const SULFURON_SPELL_FLAMESPEAR: u32 = 19_781;

// ---- `mob_firewalker` ----
const FIREWALKER_SPELL_FIREBLOSSOM: u32 = 19_637;
const FIREWALKER_SPELL_FIREBLOSSOM_CASTING: u32 = 19_636;
const FIREWALKER_SPELL_INCITE_FLAMES: u32 = 19_635;

// ---- `mob_ancient_core_hound` ----
const ANCIENTHOUND_SPELL_CONE_OF_FIRE: u32 = 19_630;
const ANCIENTHOUND_SPELL_VICIOUS_BITE: u32 = 19_319;
const ANCIENTHOUND_SPELL_BITE: u32 = 19_771;
const ANCIENTHOUND_SPELL_GROUND_STOMP: u32 = 19_364;
const ANCIENTHOUND_SPELL_ANCIENT_DREAD: u32 = 19_365;
const ANCIENTHOUND_SPELL_CAUTERIZING_FLAMES: u32 = 19_366;
const ANCIENTHOUND_SPELL_WITHERING_HEAT: u32 = 19_367;
const ANCIENTHOUND_SPELL_ANCIENT_DESPAIR: u32 = 19_369;
const ANCIENTHOUND_SPELL_ANCIENT_HYSTERIA: u32 = 19_372;

// ---- `mob_core_hound` ----
const COREHOUND_SPELL_FULL_HEAL: u32 = 17_683;
const COREHOUND_SPELL_SERRATED_BITE: u32 = 19_771;
const COREHOUND_SPELL_FIRE_NOVA_VISUAL: u32 = 19_823;
const COREHOUND_SPELL_PACIFY_SELF: u32 = 19_951;
const COREHOUND_SAY_FAKE_DEATH: i32 = 7866;
const COREHOUND_SAY_REVIVE: i32 = 7867;
const COREHOUND_STAND_STATE_DEAD: u8 = 7;
const COREHOUND_UNIT_DYNFLAG_DEAD: u32 = 0x20;

// ---- `mob_firelord` ----
const FIRELORD_SPELL_INCINERATE_AURA: u32 = 19_396;
const FIRELORD_SPELL_LAVASPAWN: u32 = 19_569;
const FIRELORD_SPELL_SOULBURN: u32 = 19_393;

// ---- `mob_lava_surger` ----
const LAVASURGER_SPELL_SURGE: u32 = 19_196;

/// `BaronGeddonAi` state (member order).
pub(crate) struct BaronGeddonAi {
    ignite_mana_timer_ms: u32,
    living_bomb_timer_ms: u32,
    inferno_timer_ms: u32,
    restore_target_timer_ms: u32,
    inf_count: u32,
    tick_ms: u32,
    inferno: bool,
    armageddon: bool,
}

impl BaronGeddonAi {
    pub(super) fn new() -> Self {
        Self {
            ignite_mana_timer_ms: 0,
            living_bomb_timer_ms: 0,
            inferno_timer_ms: 0,
            restore_target_timer_ms: 0,
            inf_count: 0,
            tick_ms: 0,
            inferno: false,
            armageddon: false,
        }
    }
}

/// `GarrAi` state (`EventMap` -> one timer per event + add registry).
pub(crate) struct GarrAi {
    anti_magic_timer_ms: u32,
    magma_shackles_timer_ms: u32,
    massive_eruption_timer_ms: u32,
    firesworn: Vec<ObjectGuid>,
}

impl GarrAi {
    pub(super) fn new() -> Self {
        Self {
            anti_magic_timer_ms: 0,
            magma_shackles_timer_ms: 0,
            massive_eruption_timer_ms: 0,
            firesworn: Vec::new(),
        }
    }
}

/// `FireswornAi` state.
pub(crate) struct FireswornAi {
    immolate_timer_ms: u32,
    force_explosion: bool,
}

impl FireswornAi {
    pub(super) fn new() -> Self {
        Self {
            immolate_timer_ms: 0,
            force_explosion: false,
        }
    }
}

/// `GehennasAi` state (member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct GehennasAi {
    gehennas_curse_timer_ms: u32,
    rain_of_fire_timer_ms: u32,
    shadow_bolt_random_timer_ms: u32,
    shadow_bolt_target_timer_ms: u32,
}

impl GehennasAi {
    pub(super) fn new() -> Self {
        Self {
            gehennas_curse_timer_ms: 0,
            rain_of_fire_timer_ms: 0,
            shadow_bolt_random_timer_ms: 0,
            shadow_bolt_target_timer_ms: 0,
        }
    }
}

/// `GolemaggAi` state (`EventMap` -> timers + add registry).
pub(crate) struct GolemaggAi {
    pyroblast_timer_ms: u32,
    earthquake_timer_ms: u32,
    trust_timer_ms: u32,
    enraged: bool,
    adds: Vec<ObjectGuid>,
}

impl GolemaggAi {
    pub(super) fn new() -> Self {
        Self {
            pyroblast_timer_ms: 0,
            earthquake_timer_ms: 0,
            trust_timer_ms: 0,
            enraged: false,
            adds: Vec::new(),
        }
    }
}

/// `CoreRagerAi` state.
pub(crate) struct CoreRagerAi {
    mangle_timer_ms: u32,
    leash_check_timer_ms: u32,
}

impl CoreRagerAi {
    pub(super) fn new() -> Self {
        Self {
            mangle_timer_ms: 0,
            leash_check_timer_ms: 0,
        }
    }
}

/// `LucifronAi` state (`EventMap` -> one timer per event).
#[allow(clippy::struct_field_names)]
pub(crate) struct LucifronAi {
    impending_doom_timer_ms: u32,
    curse_timer_ms: u32,
    shadow_shock_timer_ms: u32,
}

impl LucifronAi {
    pub(super) fn new() -> Self {
        Self {
            impending_doom_timer_ms: 0,
            curse_timer_ms: 0,
            shadow_shock_timer_ms: 0,
        }
    }
}

/// `MajordomoAi` state (member order).
#[allow(clippy::struct_excessive_bools)] // member-for-member
pub(crate) struct MajordomoAi {
    add_spawns: [ObjectGuid; 8],
    reflection_timer_ms: u32,
    tp_domo_timer_ms: u32,
    add_count: u32,
    add_spawn: bool,
    defeat_timer_ms: u32,
    defeat_start0: bool,
    defeat_start1: bool,
    defeat_start2: bool,
    defeat_start3: bool,
    teleport_start: bool,
    teleport_finished: bool,
    rag_step: u32,
    rag_timer_ms: u32,
    rag_start: bool,
}

impl MajordomoAi {
    pub(super) fn new() -> Self {
        Self {
            add_spawns: [ObjectGuid::EMPTY; 8],
            reflection_timer_ms: 0,
            tp_domo_timer_ms: 0,
            add_count: 0,
            add_spawn: false,
            defeat_timer_ms: 0,
            defeat_start0: false,
            defeat_start1: false,
            defeat_start2: false,
            defeat_start3: false,
            teleport_start: false,
            teleport_finished: false,
            rag_step: 0,
            rag_timer_ms: 0,
            rag_start: false,
        }
    }
}

/// `RagnarosAi` state (member order; `Explosion` and `HasAura`
/// are write-only and are dropped, see unresolved).
#[allow(clippy::struct_excessive_bools)] // member-for-member
pub(crate) struct RagnarosAi {
    wrath_timer_ms: u32,
    might_timer_ms: u32,
    magma_blast_timer_ms: u32,
    lava_burst_timer_ms: u32,
    lava_burst_secondary_timer_ms: u32,
    lava_burst_tertiary_timer_ms: u32,
    restore_target_timer_ms: u32,
    submerge_timer_ms: u32,
    attack_timer_ms: u32,
    emerge_state_timer_ms: u32,
    enter_combat_timer_ms: u32,
    yelled_aggro: bool,
    yelled_magma_blast: bool,
    submerged_once: bool,
    banished: bool,
    in_melee: bool,
}

impl RagnarosAi {
    pub(super) fn new() -> Self {
        Self {
            wrath_timer_ms: 0,
            might_timer_ms: 0,
            magma_blast_timer_ms: 0,
            lava_burst_timer_ms: 0,
            lava_burst_secondary_timer_ms: 0,
            lava_burst_tertiary_timer_ms: 0,
            restore_target_timer_ms: 0,
            submerge_timer_ms: 0,
            attack_timer_ms: 0,
            emerge_state_timer_ms: 0,
            enter_combat_timer_ms: 0,
            yelled_aggro: false,
            yelled_magma_blast: false,
            submerged_once: false,
            banished: false,
            in_melee: false,
        }
    }
}

/// `ShazzrahAi` state (member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct ShazzrahAi {
    arcane_explosion_timer_ms: u32,
    shazzrah_curse_timer_ms: u32,
    deaden_magic_timer_ms: u32,
    countspell_timer_ms: u32,
    blink_timer_ms: u32,
}

impl ShazzrahAi {
    pub(super) fn new() -> Self {
        Self {
            arcane_explosion_timer_ms: 0,
            shazzrah_curse_timer_ms: 0,
            deaden_magic_timer_ms: 0,
            countspell_timer_ms: 0,
            blink_timer_ms: 0,
        }
    }
}

/// `SulfuronAi` state (member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct SulfuronAi {
    darkstrike_timer_ms: u32,
    demoralizing_shout_timer_ms: u32,
    inspire_timer_ms: u32,
    knockdown_timer_ms: u32,
    flamespear_timer_ms: u32,
}

impl SulfuronAi {
    pub(super) fn new() -> Self {
        Self {
            darkstrike_timer_ms: 0,
            demoralizing_shout_timer_ms: 0,
            inspire_timer_ms: 0,
            knockdown_timer_ms: 0,
            flamespear_timer_ms: 0,
        }
    }
}

/// `FirewalkerAi` state (`m_uiFireBlossom_Timer` is write-only in the
/// And is dropped, see unresolved).
pub(crate) struct FirewalkerAi {
    fire_blossom_casting_timer_ms: u32,
    fire_blossom_preparing_timer_ms: u32,
    incite_flames_timer_ms: u32,
    nb_blossom: u32,
}

impl FirewalkerAi {
    pub(super) fn new() -> Self {
        Self {
            fire_blossom_casting_timer_ms: 0,
            fire_blossom_preparing_timer_ms: 0,
            incite_flames_timer_ms: 0,
            nb_blossom: 0,
        }
    }
}

/// `AncientCoreHoundAi` state (member order).
pub(crate) struct AncientCoreHoundAi {
    cone_of_fire_timer_ms: u32,
    random_debuff_timer_ms: u32,
    bite_timer_ms: u32,
    rand_debuff: u32,
}

impl AncientCoreHoundAi {
    pub(super) fn new() -> Self {
        Self {
            cone_of_fire_timer_ms: 0,
            random_debuff_timer_ms: 0,
            bite_timer_ms: 0,
            rand_debuff: 0,
        }
    }
}

/// `CoreHoundAi` state (`m_uiCastTimer` is declared but never
/// read and is dropped, see unresolved).
pub(crate) struct CoreHoundAi {
    serrated_bite_timer_ms: u32,
    resurrect_timer_ms: u32,
    dead: bool,
}

impl CoreHoundAi {
    pub(super) fn new() -> Self {
        Self {
            serrated_bite_timer_ms: 0,
            resurrect_timer_ms: 0,
            dead: false,
        }
    }
}

/// `FirelordAi` state (member order).
pub(crate) struct FirelordAi {
    summon_lava_spawn_timer_ms: u32,
    soul_burn_timer_ms: u32,
}

impl FirelordAi {
    pub(super) fn new() -> Self {
        Self {
            summon_lava_spawn_timer_ms: 0,
            soul_burn_timer_ms: 0,
        }
    }
}

/// `LavaSurgerAi` state.
pub(crate) struct LavaSurgerAi {
    surge_timer_ms: u32,
}

impl LavaSurgerAi {
    pub(super) fn new() -> Self {
        Self { surge_timer_ms: 0 }
    }
}

impl Map {
    fn geddon_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BaronGeddonAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.geddon_mut())
    }

    fn garr_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GarrAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.garr_mut())
    }

    fn firesworn_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FireswornAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.firesworn_mut())
    }

    fn gehennas_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GehennasAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.gehennas_mut())
    }

    fn golemagg_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GolemaggAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.golemagg_mut())
    }

    fn core_rager_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CoreRagerAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.core_rager_mut())
    }

    fn lucifron_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut LucifronAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.lucifron_mut())
    }

    fn majordomo_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MajordomoAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.majordomo_mut())
    }

    fn ragnaros_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RagnarosAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.ragnaros_mut())
    }

    fn shazzrah_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ShazzrahAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.shazzrah_mut())
    }

    fn sulfuron_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SulfuronAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.sulfuron_mut())
    }

    fn firewalker_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FirewalkerAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.firewalker_mut())
    }

    fn ancient_hound_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AncientCoreHoundAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.ancient_hound_mut())
    }

    fn core_hound_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CoreHoundAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.core_hound_mut())
    }

    fn firelord_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FirelordAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.firelord_mut())
    }

    fn lava_surger_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut LavaSurgerAi> {
        self.ai.get_mut(&guid).and_then(|ai| ai.lava_surger_mut())
    }

    /// Uniform random pick over the live threat list: proven equivalent
    /// (S19b) to every `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`
    /// in this lane (uniform over the threat set; list order is
    /// irrelevant). Position-1 (`RANDOM, 1`) keeps a recorded deviation at
    /// `domo_update_teleport_whisper`.
    #[allow(clippy::cast_possible_wrap)]
    fn mc_random_threat_target(&mut self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let threats = self.threat_targets_sorted(guid);
        if threats.is_empty() {
            return None;
        }
        let idx = self.spell_rng().irand(0, threats.len() as i32 - 1) as usize;
        threats.get(idx).copied()
    }

    /// `geddon_reset`.
    pub(super) fn geddon_reset(&mut self, guid: ObjectGuid) {
        let ignite = self.rng.urand(10_000, 15_000);
        let living_bomb = self.rng.urand(15_000, 20_000);
        let inferno = self.rng.urand(18_000, 24_000);
        if let Some(s) = self.geddon_state_mut(guid) {
            s.ignite_mana_timer_ms = ignite;
            s.living_bomb_timer_ms = living_bomb;
            s.inferno_timer_ms = inferno;
            s.restore_target_timer_ms = 0;
            s.inferno = false;
            s.armageddon = false;
        }
        if self.unit_is_alive(guid) {
            self.instance_set_data(MC_TYPE_GEDDON, MC_NOT_STARTED);
        }
        if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = true;
        }
    }

    /// `geddon_aggro`.
    pub(super) fn geddon_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(MC_TYPE_GEDDON, IN_PROGRESS);
        self.set_in_combat_with_zone(guid);
    }

    /// `geddon_just_died`.
    pub(super) fn geddon_just_died(&mut self, _guid: ObjectGuid) {
        self.instance_set_data(MC_TYPE_GEDDON, DONE);
    }

    /// `geddon_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn geddon_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::BaronGeddon(s)) if s.armageddon),
        ) {
            return;
        }
        // Armageddon below 5%.
        if !self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::BaronGeddon(s)) if s.armageddon),
        ) && self.creature_health_percent(guid) < 5.0
        {
            self.cancel_cast(guid, true);
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = false;
            }
            //-commented-out `SetTargetGuid(ObjectGuid)` is
            // dead code; not implemented.
            let _ = self.cast_spell(
                guid,
                GEDDON_SPELL_ARMAGEDDOM,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            self.do_script_text(GEDDON_EMOTE_SERVICE, guid, None, -1);
            if let Some(s) = self.geddon_state_mut(guid) {
                s.armageddon = true;
            }
            return;
        }
        // Living Bomb on a random player.
        let living_bomb_due = {
            let Some(s) = self.geddon_state_mut(guid) else {
                return;
            };
            if s.living_bomb_timer_ms < diff_ms {
                true
            } else {
                s.living_bomb_timer_ms -= diff_ms;
                false
            }
        };
        if living_bomb_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0, nullptr,
            // SELECT_FLAG_PLAYER)`.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x002) {
                if self.do_cast_spell_if_can(
                    guid,
                    GEDDON_SPELL_LIVINGBOMB,
                    CastTarget::Unit(target),
                ) {
                    // `set_in_front(pTarget)`.
                    self.set_facing_to_object(guid, target);
                    // `set_target_guid(pTarget)` visual override.
                    self.bot_set_target(guid, target);
                    let next = self.rng.urand(12_000, 15_000);
                    if let Some(s) = self.geddon_state_mut(guid) {
                        s.living_bomb_timer_ms = next;
                        s.restore_target_timer_ms = 800;
                    }
                }
            }
        }
        // Restore the original facing/target after the bomb (;
        // Uses `<=` here, not `<`).
        let restore_due = {
            let Some(s) = self.geddon_state_mut(guid) else {
                return;
            };
            if s.restore_target_timer_ms == 0 {
                false
            } else if s.restore_target_timer_ms <= diff_ms {
                true
            } else {
                s.restore_target_timer_ms -= diff_ms;
                false
            }
        };
        if restore_due {
            if let Some(target) = self.unit_victim(guid) {
                // `set_in_front(pTarget)`.
                self.set_facing_to_object(guid, target);
                // `set_target_guid(pTarget)` visual override.
                self.bot_set_target(guid, target);
                if let Some(s) = self.geddon_state_mut(guid) {
                    s.restore_target_timer_ms = 0;
                }
            }
        }
        // Ignite Mana.
        let ignite_due = {
            let Some(s) = self.geddon_state_mut(guid) else {
                return;
            };
            if s.ignite_mana_timer_ms < diff_ms {
                true
            } else {
                s.ignite_mana_timer_ms -= diff_ms;
                false
            }
        };
        if ignite_due
            && self.do_cast_spell_if_can(guid, GEDDON_SPELL_IGNITEMANA, CastTarget::SelfCast)
        {
            let next = self.rng.urand(20_000, 30_000);
            if let Some(s) = self.geddon_state_mut(guid) {
                s.ignite_mana_timer_ms = next;
            }
        }
        // Inferno.
        let inferno_due = {
            let Some(s) = self.geddon_state_mut(guid) else {
                return;
            };
            if s.inferno_timer_ms < diff_ms {
                true
            } else {
                s.inferno_timer_ms -= diff_ms;
                false
            }
        };
        if inferno_due
            && self.do_cast_spell_if_can(guid, GEDDON_SPELL_INFERNO, CastTarget::SelfCast)
        {
            let next = self.rng.urand(18_000, 24_000);
            if let Some(s) = self.geddon_state_mut(guid) {
                s.inferno_timer_ms = next;
                s.inf_count = 0;
                s.tick_ms = 1000;
                s.inferno = true;
            }
            // Relies on root to stop movement; the Rust root flag does
            // not gate motion yet (herod pattern), so also stop moving.
            if let Some(u) = self.unit_base_mut(guid) {
                u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
            self.stop_moving(guid);
        }
        // Escalating inferno ticks.
        let in_inferno = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::BaronGeddon(s)) if s.inferno),
        );
        if in_inferno {
            let tick = {
                let Some(s) = self.geddon_state_mut(guid) else {
                    return;
                };
                if s.tick_ms >= 1000 {
                    let damage: i32 = match s.inf_count {
                        0 | 1 => 500,
                        2 | 3 => 1000,
                        4 | 5 => 2000,
                        6 => 3000,
                        _ => 5000,
                    };
                    if s.inf_count >= 7 {
                        s.inferno = false;
                    }
                    s.inf_count = s.inf_count.saturating_add(1);
                    s.tick_ms = 0;
                    Some(damage)
                } else {
                    None
                }
            };
            if let Some(damage) = tick {
                if !self.ai.get(&guid).is_some_and(
                    |ai| matches!(&ai.script, Some(CreatureScriptAi::BaronGeddon(s)) if s.inferno),
                ) && let Some(u) = self.unit_base_mut(guid)
                {
                    u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
                }
                // `CastCustomSpell(19698, Damage)` : custom base
                // points through `CastOptions`.
                let _ = self.cast_spell(
                    guid,
                    GEDDON_SPELL_INFERNO_DAMAGE,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        custom_base_points: [Some(damage), None, None],
                        ..Default::default()
                    },
                );
            }
            if let Some(s) = self.geddon_state_mut(guid) {
                s.tick_ms = s.tick_ms.saturating_add(diff_ms);
            }
        }
    }

    /// `garr_reset`.
    pub(super) fn garr_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.garr_state_mut(guid) {
            s.anti_magic_timer_ms = 0;
            s.magma_shackles_timer_ms = 0;
            s.massive_eruption_timer_ms = 0;
            s.firesworn.clear();
        }
        if self.unit_is_alive(guid) && self.instance_get_data(MC_TYPE_GARR) != Some(DONE) {
            self.instance_set_data(MC_TYPE_GARR, MC_NOT_STARTED);
        }
    }

    /// `garr_aggro`.
    pub(super) fn garr_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if self.instance_get_data(MC_TYPE_GARR) == Some(DONE) {
            // `delete_later`: despawn, no respawn (Razorgore precedent).
            self.despawn_creature_now(guid, u32::MAX);
            return;
        }
        self.instance_set_data(MC_TYPE_GARR, IN_PROGRESS);
        self.set_in_combat_with_zone(guid);
        // Gather Firesworn within 150 yds.
        let me = self.unit_position(guid).unwrap_or_default();
        let mut adds: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != MC_NPC_FIRESWORN {
                continue;
            }
            let p = self.unit_position(*g).unwrap_or_default();
            let dx = p.x - me.x;
            let dy = p.y - me.y;
            if dx * dx + dy * dy <= 150.0 * 150.0 {
                adds.push(*g);
            }
        }
        if let Some(s) = self.garr_state_mut(guid) {
            s.firesworn.clone_from(&adds);
        }
        for add in adds {
            // `CF_TRIGGERED | CF_AURA_NOT_PRESENT`.
            if !self
                .aura_holders(add)
                .iter()
                .any(|h| h.spell_id == GARR_SPELL_SEPARATION_ANXIETY)
            {
                let _ = self.cast_spell(
                    guid,
                    GARR_SPELL_SEPARATION_ANXIETY,
                    CastTarget::Unit(add),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
        }
        if let Some(s) = self.garr_state_mut(guid) {
            s.anti_magic_timer_ms = 15_000;
            s.magma_shackles_timer_ms = 10_000;
            s.massive_eruption_timer_ms = 360_000;
        }
    }

    /// `garr_just_died`.
    pub(super) fn garr_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(MC_TYPE_GARR, DONE);
    }

    /// `garr_spell_hit` . No dispatcher yet.
    pub(super) fn garr_spell_hit(&mut self, guid: ObjectGuid, _caster: ObjectGuid, spell_id: u32) {
        if spell_id == GARR_SPELL_ENRAGE_TRIGGER {
            let _ = self.cast_spell(
                guid,
                GARR_SPELL_ENRAGE,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `garr_firesworn_just_died`: cross-AI call from
    /// `garr_firesworn_just_died` via `dynamic_cast`.
    fn garr_firesworn_just_died(&mut self, guid: ObjectGuid, add: ObjectGuid) {
        if let Some(s) = self.garr_state_mut(guid) {
            s.firesworn.retain(|g| *g != add);
        }
    }

    /// `garr_update` + `UpdateEvents`.
    #[allow(clippy::cast_possible_wrap)]
    pub(super) fn garr_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Anti-magic pulse (; handles one event per tick
        // and retries failed casts in 1s — implemented per-timer here).
        let anti_magic_due = {
            let Some(s) = self.garr_state_mut(guid) else {
                return;
            };
            if s.anti_magic_timer_ms < diff_ms {
                true
            } else {
                s.anti_magic_timer_ms -= diff_ms;
                false
            }
        };
        if anti_magic_due {
            if self.do_cast_spell_if_can(guid, GARR_SPELL_ANTIMAGICPULSE, CastTarget::SelfCast) {
                let next = self.rng.urand(15_000, 20_000);
                if let Some(s) = self.garr_state_mut(guid) {
                    s.anti_magic_timer_ms = next;
                }
            } else if let Some(s) = self.garr_state_mut(guid) {
                s.anti_magic_timer_ms = 1000;
            }
        }
        // Magma shackles.
        let shackles_due = {
            let Some(s) = self.garr_state_mut(guid) else {
                return;
            };
            if s.magma_shackles_timer_ms < diff_ms {
                true
            } else {
                s.magma_shackles_timer_ms -= diff_ms;
                false
            }
        };
        if shackles_due {
            if self.do_cast_spell_if_can(guid, GARR_SPELL_MAGMASHACKLES, CastTarget::SelfCast) {
                let next = self.rng.urand(10_000, 15_000);
                if let Some(s) = self.garr_state_mut(guid) {
                    s.magma_shackles_timer_ms = next;
                }
            } else if let Some(s) = self.garr_state_mut(guid) {
                s.magma_shackles_timer_ms = 1000;
            }
        }
        // Massive eruption : every 6 min, then every 20s a
        // random live Firesworn explodes.
        let eruption_due = {
            let Some(s) = self.garr_state_mut(guid) else {
                return;
            };
            if s.massive_eruption_timer_ms < diff_ms {
                true
            } else {
                s.massive_eruption_timer_ms -= diff_ms;
                false
            }
        };
        if eruption_due {
            let guids = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Garr(s)) => Some(s.firesworn.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            if !guids.is_empty() {
                let idx = self.spell_rng().irand(0, guids.len() as i32 - 1) as usize;
                if let Some(add) = guids.get(idx).copied()
                    && self.unit_is_alive(add)
                {
                    // `!HasAuraType(SPELL_AURA_MOD_STUN)`: interim is the stunned unit state (aura-type query
                    // unmodeled), see unresolved.
                    let stunned = self.unit_base_mut(add).is_some_and(|u| {
                        u.has_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED)
                    });
                    if !stunned {
                        self.do_script_text(GARR_EMOTE_MASSIVE_ERUPTION, guid, None, -1);
                        let _ = self.cast_spell(
                            guid,
                            GARR_SPELL_ERUPTION_TRIGGER,
                            CastTarget::Unit(add),
                            CastOptions {
                                triggered: true,
                                skip_known: true,
                                ..Default::default()
                            },
                        );
                    }
                }
            }
            if let Some(s) = self.garr_state_mut(guid) {
                s.massive_eruption_timer_ms = 20_000;
            }
        }
    }

    /// `firesworn_reset`.
    pub(super) fn firesworn_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.firesworn_state_mut(guid) {
            s.force_explosion = false;
            s.immolate_timer_ms = 0;
        }
    }

    /// `firesworn_aggro`.
    pub(super) fn firesworn_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // `CF_TRIGGERED | CF_AURA_NOT_PRESENT`.
        if !self
            .aura_holders(guid)
            .iter()
            .any(|h| h.spell_id == FIRESWORN_SPELL_THRASH)
        {
            let _ = self.cast_spell(
                guid,
                FIRESWORN_SPELL_THRASH,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        self.set_in_combat_with_zone(guid);
        if let Some(s) = self.firesworn_state_mut(guid) {
            s.immolate_timer_ms = 10_000;
        }
    }

    /// `firesworn_just_died`.
    pub(super) fn firesworn_just_died(&mut self, guid: ObjectGuid) {
        if let Some(garr) = self.instance_get_data64(MC_DATA_GARR) {
            if self.unit_is_alive(garr) {
                let _ = self.cast_spell(
                    guid,
                    GARR_SPELL_ENRAGE_TRIGGER,
                    CastTarget::Unit(garr),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                self.garr_firesworn_just_died(garr, guid);
            }
        }
        let force = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Firesworn(s)) => Some(s.force_explosion),
                _ => None,
            })
            .unwrap_or(false);
        if !force {
            // `CastSpell(self, ADD_ERUPTION, true)` : direct,
            // unchecked.
            let _ = self.cast_spell(
                guid,
                FIRESWORN_SPELL_ADD_ERUPTION,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `firesworn_spell_hit` . No dispatcher yet.
    pub(super) fn firesworn_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == GARR_SPELL_ERUPTION_TRIGGER {
            if let Some(s) = self.firesworn_state_mut(guid) {
                s.force_explosion = true;
            }
            // `CastSpell(self, MASSIVE_ERUPTION, true)` : direct,
            // unchecked.
            let _ = self.cast_spell(
                guid,
                FIRESWORN_SPELL_MASSIVE_ERUPTION,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `firesworn_update`.
    pub(super) fn firesworn_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let immolate_due = {
            let Some(s) = self.firesworn_state_mut(guid) else {
                return;
            };
            if s.immolate_timer_ms < diff_ms {
                true
            } else {
                s.immolate_timer_ms -= diff_ms;
                false
            }
        };
        if immolate_due {
            if self.do_cast_spell_if_can(guid, FIRESWORN_SPELL_IMMOLATE, CastTarget::Unit(victim)) {
                if let Some(s) = self.firesworn_state_mut(guid) {
                    s.immolate_timer_ms = 20_000;
                }
            } else if let Some(s) = self.firesworn_state_mut(guid) {
                s.immolate_timer_ms = 1000;
            }
        }
    }

    /// `gehennas_reset`.
    pub(super) fn gehennas_reset(&mut self, guid: ObjectGuid) {
        let curse = self.rng.urand(5_000, 10_000);
        let rain = self.rng.urand(6_000, 12_000);
        let bolt_random = self.rng.urand(3_000, 6_000);
        let bolt_target = self.rng.urand(3_000, 6_000);
        if let Some(s) = self.gehennas_state_mut(guid) {
            s.gehennas_curse_timer_ms = curse;
            s.rain_of_fire_timer_ms = rain;
            s.shadow_bolt_random_timer_ms = bolt_random;
            s.shadow_bolt_target_timer_ms = bolt_target;
        }
        if self.unit_is_alive(guid) {
            self.instance_set_data(MC_TYPE_GEHENNAS, MC_NOT_STARTED);
        }
    }

    /// `gehennas_aggro`.
    pub(super) fn gehennas_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(MC_TYPE_GEHENNAS, IN_PROGRESS);
        self.set_in_combat_with_zone(guid);
    }

    /// `gehennas_just_died`.
    pub(super) fn gehennas_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(MC_TYPE_GEHENNAS, DONE);
    }

    /// `gehennas_update`.
    pub(super) fn gehennas_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Rain of Fire on a random target.
        let rain_due = {
            let Some(s) = self.gehennas_state_mut(guid) else {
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
            // Proven equivalent (S19b, `boss_gehennas.cpp:82`):
            // `SelectAttackingTarget(RANDOM, 0)` is a uniform pick over the
            // threat list; `mc_random_threat_target` is the same.
            if let Some(target) = self.mc_random_threat_target(guid) {
                if self.do_cast_spell_if_can(
                    guid,
                    GEHENNAS_SPELL_RAIN_OF_FIRE,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(6_000, 12_000);
                    if let Some(s) = self.gehennas_state_mut(guid) {
                        s.rain_of_fire_timer_ms = next;
                    }
                }
            }
        }
        // Gehennas' Curse.
        let curse_due = {
            let Some(s) = self.gehennas_state_mut(guid) else {
                return;
            };
            if s.gehennas_curse_timer_ms < diff_ms {
                true
            } else {
                s.gehennas_curse_timer_ms -= diff_ms;
                false
            }
        };
        if curse_due
            && self.do_cast_spell_if_can(guid, GEHENNAS_SPELL_GEHENNAS_CURSE, CastTarget::SelfCast)
        {
            let next = self.rng.urand(25_000, 30_000);
            if let Some(s) = self.gehennas_state_mut(guid) {
                s.gehennas_curse_timer_ms = next;
            }
        }
        // Shadow Bolt on a random target.
        let bolt_random_due = {
            let Some(s) = self.gehennas_state_mut(guid) else {
                return;
            };
            if s.shadow_bolt_random_timer_ms < diff_ms {
                true
            } else {
                s.shadow_bolt_random_timer_ms -= diff_ms;
                false
            }
        };
        if bolt_random_due {
            // Proven equivalent (S19b, `boss_gehennas.cpp:100`):
            // `SelectAttackingTarget(RANDOM, 0)` is a uniform pick over the
            // threat list; `mc_random_threat_target` is the same.
            if let Some(target) = self.mc_random_threat_target(guid) {
                if self.do_cast_spell_if_can(
                    guid,
                    GEHENNAS_SPELL_SHADOW_BOLT_RANDOM,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(3_000, 6_000);
                    if let Some(s) = self.gehennas_state_mut(guid) {
                        s.shadow_bolt_random_timer_ms = next;
                    }
                }
            }
        }
        // Shadow Bolt on the victim.
        let bolt_target_due = {
            let Some(s) = self.gehennas_state_mut(guid) else {
                return;
            };
            if s.shadow_bolt_target_timer_ms < diff_ms {
                true
            } else {
                s.shadow_bolt_target_timer_ms -= diff_ms;
                false
            }
        };
        if bolt_target_due
            && self.do_cast_spell_if_can(
                guid,
                GEHENNAS_SPELL_SHADOW_BOLT_TARGET,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(3_000, 6_000);
            if let Some(s) = self.gehennas_state_mut(guid) {
                s.shadow_bolt_target_timer_ms = next;
            }
        }
    }

    /// `golemagg_reset`.
    pub(super) fn golemagg_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.golemagg_state_mut(guid) {
            s.enraged = false;
            s.pyroblast_timer_ms = 0;
            s.earthquake_timer_ms = 0;
            s.trust_timer_ms = 0;
            s.adds.clear();
        }
        if self.unit_is_alive(guid) {
            self.instance_set_data(MC_TYPE_GOLEMAGG, MC_NOT_STARTED);
        }
        // Kill then respawn Core Ragers within 250 yds :
        // alive ones take lethal damage first, then every listed
        // rager returns via `Respawn`.
        let me = self.unit_position(guid).unwrap_or_default();
        for rager in self.creatures_with_entry_in_radius(MC_NPC_CORE_RAGER, me, 250.0) {
            if self.unit_is_alive(rager) {
                let hp = self.unit_value_u32(rager, offsets::UNIT_FIELD_HEALTH);
                self.deal_damage(rager, rager, hp, false);
            }
            self.respawn_creature(rager);
        }
    }

    /// `golemagg_aggro`.
    pub(super) fn golemagg_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(MC_TYPE_GOLEMAGG, IN_PROGRESS);
        // Store add guids within 150 yds.
        let me = self.unit_position(guid).unwrap_or_default();
        let mut adds: Vec<ObjectGuid> = Vec::new();
        for (g, c) in &self.creatures {
            if c.info.entry != MC_NPC_CORE_RAGER {
                continue;
            }
            let p = self.unit_position(*g).unwrap_or_default();
            let dx = p.x - me.x;
            let dy = p.y - me.y;
            if dx * dx + dy * dy <= 150.0 * 150.0 {
                adds.push(*g);
            }
        }
        if let Some(s) = self.golemagg_state_mut(guid) {
            s.adds = adds;
            s.pyroblast_timer_ms = 7_000;
            s.trust_timer_ms = 10_000;
        }
    }

    /// `golemagg_enter_evade` pre-base work :
    /// kill (and respawn) the adds. The dispatcher runs reset after.
    pub(super) fn golemagg_enter_evade(&mut self, guid: ObjectGuid) {
        self.golemagg_kill_adds(guid, true);
    }

    /// `golemagg_just_died`.
    pub(super) fn golemagg_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(MC_TYPE_GOLEMAGG, DONE);
        self.golemagg_kill_adds(guid, false);
    }

    /// `golemagg_kill_adds`.
    fn golemagg_kill_adds(&mut self, guid: ObjectGuid, respawn: bool) {
        let adds = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Golemagg(s)) => Some(s.adds.clone()),
                _ => None,
            })
            .unwrap_or_default();
        for add in adds {
            if !self.creatures.contains_key(&add) {
                continue;
            }
            // `disappear_and_die` + conditional `Respawn`:
            // vanish without loot/XP, then immediate respawn when asked.
            self.disappear_and_die(add);
            if respawn {
                self.respawn_creature(add);
            }
        }
    }

    /// `golemagg_damage_taken` . No dispatcher yet.
    pub(super) fn golemagg_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        let enraged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Golemagg(s)) if s.enraged),
        );
        if !enraged
            && self.creature_health_percent(guid) < 10.0
            && self.do_cast_spell_if_can(guid, GOLEMAGG_SPELL_ATTRACK_RAGER, CastTarget::SelfCast)
        {
            if let Some(s) = self.golemagg_state_mut(guid) {
                s.enraged = true;
                s.earthquake_timer_ms = 5_000;
            }
        }
    }

    /// `golemagg_update` + `UpdateEvents`.
    pub(super) fn golemagg_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Pyroblast on a random player.
        let pyroblast_due = {
            let Some(s) = self.golemagg_state_mut(guid) else {
                return;
            };
            if s.pyroblast_timer_ms < diff_ms {
                true
            } else {
                s.pyroblast_timer_ms -= diff_ms;
                false
            }
        };
        if pyroblast_due {
            // Proven equivalent (S19b, `boss_golemagg.cpp:180`):
            // `SelectAttackingTarget(RANDOM, 0)` is a uniform pick over the
            // threat list; `mc_random_threat_target` is the same.
            if let Some(target) = self.mc_random_threat_target(guid) {
                if self.do_cast_spell_if_can(
                    guid,
                    GOLEMAGG_SPELL_PYROBLAST,
                    CastTarget::Unit(target),
                ) {
                    if let Some(s) = self.golemagg_state_mut(guid) {
                        s.pyroblast_timer_ms = 7_000;
                    }
                } else if let Some(s) = self.golemagg_state_mut(guid) {
                    s.pyroblast_timer_ms = 1000;
                }
            } else if let Some(s) = self.golemagg_state_mut(guid) {
                s.pyroblast_timer_ms = 1000;
            }
        }
        // Earthquake (; scheduled by DamageTaken).
        let earthquake_due = {
            let Some(s) = self.golemagg_state_mut(guid) else {
                return;
            };
            if s.earthquake_timer_ms == 0 {
                false
            } else if s.earthquake_timer_ms < diff_ms {
                true
            } else {
                s.earthquake_timer_ms -= diff_ms;
                false
            }
        };
        if earthquake_due {
            if self.do_cast_spell_if_can(guid, GOLEMAGG_SPELL_EARTHQUAKE, CastTarget::Unit(victim))
            {
                if let Some(s) = self.golemagg_state_mut(guid) {
                    s.earthquake_timer_ms = 5_000;
                }
            } else if let Some(s) = self.golemagg_state_mut(guid) {
                s.earthquake_timer_ms = 1000;
            }
        }
        // Golemagg's Trust.
        let trust_due = {
            let Some(s) = self.golemagg_state_mut(guid) else {
                return;
            };
            if s.trust_timer_ms < diff_ms {
                true
            } else {
                s.trust_timer_ms -= diff_ms;
                false
            }
        };
        if trust_due {
            if self.do_cast_spell_if_can(guid, GOLEMAGG_SPELL_GOLEMAGG_TRUST, CastTarget::SelfCast)
            {
                if let Some(s) = self.golemagg_state_mut(guid) {
                    s.trust_timer_ms = 2_000;
                }
            } else if let Some(s) = self.golemagg_state_mut(guid) {
                s.trust_timer_ms = 1000;
            }
        }
    }

    /// `core_rager_reset`.
    pub(super) fn core_rager_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.core_rager_state_mut(guid) {
            s.mangle_timer_ms = 0;
            s.leash_check_timer_ms = 0;
        }
    }

    /// `core_rager_aggro`.
    pub(super) fn core_rager_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if let Some(s) = self.core_rager_state_mut(guid) {
            s.mangle_timer_ms = 7_000;
            s.leash_check_timer_ms = 3_000;
        }
    }

    /// `core_rager_damage_taken` . No dispatcher yet.
    pub(super) fn core_rager_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        if self.instance_get_data(MC_TYPE_GOLEMAGG) == Some(DONE) {
            return;
        }
        // `HealthBelowPctDamaged(50, uiDamage)`.
        let hp = u64::from(self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH));
        let max = u64::from(self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH));
        if max != 0 && hp.saturating_sub(u64::from(*damage)) * 100 < 50 * max {
            *damage = 0;
            self.do_script_text(CORERAGER_EMOTE_LOWHP, guid, None, -1);
            let victim = self.unit_victim(guid);
            let healed = victim.is_some_and(|v| {
                self.do_cast_spell_if_can(guid, CORERAGER_SPELL_FULL_HEAL, CastTarget::Unit(v))
            });
            if !healed {
                // `SetHealth(GetMaxHealth)`.
                let max32 = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
                let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max32);
            }
        }
    }

    /// `core_rager_update` + `UpdateEvents`.
    pub(super) fn core_rager_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Mangle.
        let mangle_due = {
            let Some(s) = self.core_rager_state_mut(guid) else {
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
            if self.do_cast_spell_if_can(guid, CORERAGER_SPELL_MANGLE, CastTarget::Unit(victim)) {
                if let Some(s) = self.core_rager_state_mut(guid) {
                    s.mangle_timer_ms = 10_000;
                }
            } else if let Some(s) = self.core_rager_state_mut(guid) {
                s.mangle_timer_ms = 1000;
            }
        }
        // Leash check: evade Golemagg past 100 yds.
        let leash_due = {
            let Some(s) = self.core_rager_state_mut(guid) else {
                return;
            };
            if s.leash_check_timer_ms < diff_ms {
                true
            } else {
                s.leash_check_timer_ms -= diff_ms;
                false
            }
        };
        if leash_due {
            if let Some(golemagg) = self.instance_get_data64(MC_DATA_GOLEMAGG) {
                let far = match (self.unit_position(guid), self.unit_position(golemagg)) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        dx * dx + dy * dy > 100.0 * 100.0
                    }
                    _ => false,
                };
                if far {
                    self.enter_evade_mode(golemagg);
                }
            }
            if let Some(s) = self.core_rager_state_mut(guid) {
                s.leash_check_timer_ms = 3_000;
            }
        }
    }

    /// `lucifron_reset`.
    pub(super) fn lucifron_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.lucifron_state_mut(guid) {
            s.impending_doom_timer_ms = 10_000;
            s.curse_timer_ms = 20_000;
            s.shadow_shock_timer_ms = 6_000;
        }
        if self.unit_is_alive(guid) {
            self.instance_set_data(MC_TYPE_LUCIFRON, MC_NOT_STARTED);
        }
    }

    /// `lucifron_aggro`.
    pub(super) fn lucifron_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(MC_TYPE_LUCIFRON, IN_PROGRESS);
        self.set_in_combat_with_zone(guid);
    }

    /// `lucifron_just_died`.
    pub(super) fn lucifron_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(MC_TYPE_LUCIFRON, DONE);
    }

    /// `lucifron_update` (; `EventMap` -> timers).
    pub(super) fn lucifron_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Impending Doom : 20s repeat, 100ms on failure.
        let doom_due = {
            let Some(s) = self.lucifron_state_mut(guid) else {
                return;
            };
            if s.impending_doom_timer_ms < diff_ms {
                true
            } else {
                s.impending_doom_timer_ms -= diff_ms;
                false
            }
        };
        if doom_due {
            if self.do_cast_spell_if_can(guid, LUCIFRON_SPELL_IMPENDING_DOOM, CastTarget::SelfCast)
            {
                if let Some(s) = self.lucifron_state_mut(guid) {
                    s.impending_doom_timer_ms = 20_000;
                }
            } else if let Some(s) = self.lucifron_state_mut(guid) {
                s.impending_doom_timer_ms = 100;
            }
        }
        // Lucifron's Curse : 15s repeat, 100ms on failure.
        let curse_due = {
            let Some(s) = self.lucifron_state_mut(guid) else {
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
            if self.do_cast_spell_if_can(guid, LUCIFRON_SPELL_CURSE, CastTarget::SelfCast) {
                if let Some(s) = self.lucifron_state_mut(guid) {
                    s.curse_timer_ms = 15_000;
                }
            } else if let Some(s) = self.lucifron_state_mut(guid) {
                s.curse_timer_ms = 100;
            }
        }
        // Shadow Shock on a random target : 6s repeat on
        // success only; the drops the event on failure, so the
        // disarmed (0) timer stays disarmed via the nonzero gate.
        let shock_due = {
            let Some(s) = self.lucifron_state_mut(guid) else {
                return;
            };
            if s.shadow_shock_timer_ms != 0 && s.shadow_shock_timer_ms < diff_ms {
                true
            } else {
                s.shadow_shock_timer_ms = s.shadow_shock_timer_ms.saturating_sub(diff_ms);
                false
            }
        };
        if shock_due {
            // Proven equivalent (S19b, `boss_lucifron.cpp:91`):
            // `SelectAttackingTarget(RANDOM, 0)` is a uniform pick over the
            // threat list; `mc_random_threat_target` is the same.
            if let Some(target) = self.mc_random_threat_target(guid) {
                if self.do_cast_spell_if_can(
                    guid,
                    LUCIFRON_SPELL_SHADOW_SHOCK,
                    CastTarget::Unit(target),
                ) {
                    if let Some(s) = self.lucifron_state_mut(guid) {
                        s.shadow_shock_timer_ms = 6_000;
                    }
                } else if let Some(s) = self.lucifron_state_mut(guid) {
                    s.shadow_shock_timer_ms = 0;
                }
            } else if let Some(s) = self.lucifron_state_mut(guid) {
                s.shadow_shock_timer_ms = 0;
            }
        }
    }

    /// `majordomo_reset`.
    pub(super) fn majordomo_reset(&mut self, guid: ObjectGuid) {
        // `SetDefaultMovementType(IDLE_MOTION_TYPE)`.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.default_movement_type = crate::motion::IDLE_MOTION_TYPE;
        }
        let tp = 10_000 + self.rng.urand(0, 19_999);
        if let Some(s) = self.majordomo_state_mut(guid) {
            s.reflection_timer_ms = 30_000;
            s.tp_domo_timer_ms = tp;
            s.add_spawn = false;
            s.add_count = 8;
            s.defeat_timer_ms = 0;
            s.defeat_start0 = false;
            s.defeat_start1 = false;
            s.defeat_start2 = false;
            s.defeat_start3 = false;
            s.teleport_start = false;
            s.teleport_finished = false;
            s.rag_step = 0;
            s.rag_timer_ms = 0;
            s.rag_start = false;
        }
        // Despawn stale adds.
        let old: [ObjectGuid; 8] = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Majordomo(s)) => Some(s.add_spawns),
                _ => None,
            })
            .unwrap_or([ObjectGuid::EMPTY; 8]);
        for g in old {
            if g.is_empty() {
                continue;
            }
            // Clears the slot only when the old add resolves.
            if self.creatures.contains_key(&g) {
                // `DespawnOrUnsummon`: the adds are summons,
                // so the no-arg arm is a plain despawn with no respawn.
                self.despawn_creature_now(g, u32::MAX);
                if let Some(s) = self.majordomo_state_mut(guid) {
                    for slot in &mut s.add_spawns {
                        if *slot == g {
                            *slot = ObjectGuid::EMPTY;
                        }
                    }
                }
            }
        }
        if self.instance_get_data(MC_TYPE_MAJORDOMO) != Some(DONE) {
            self.instance_set_data(MC_TYPE_MAJORDOMO, MC_NOT_STARTED);
        }
    }

    /// `majordomo_summoned_creature_just_died`.
    /// No dispatcher yet.
    pub(super) fn majordomo_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        let _ = victim;
        let adds: [ObjectGuid; 8] = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Majordomo(s)) => Some(s.add_spawns),
                _ => None,
            })
            .unwrap_or([ObjectGuid::EMPTY; 8]);
        let add_count = {
            let Some(s) = self.majordomo_state_mut(guid) else {
                return;
            };
            s.add_count = s.add_count.saturating_sub(1);
            s.add_count
        };
        let live: Vec<ObjectGuid> = adds
            .into_iter()
            .filter(|g| !g.is_empty() && self.unit_is_alive(*g))
            .collect();
        if add_count > 0 {
            for add in &live {
                self.do_cast_spell_if_can(guid, DOMO_SPELL_ENCOURAGEMENT, CastTarget::Unit(*add));
            }
        }
        if add_count <= 4 {
            for add in &live {
                // `CF_TRIGGERED | CF_AURA_NOT_PRESENT`.
                if !self
                    .aura_holders(*add)
                    .iter()
                    .any(|h| h.spell_id == DOMO_SPELL_IMMUNITY)
                {
                    let _ = self.cast_spell(
                        guid,
                        DOMO_SPELL_IMMUNITY,
                        CastTarget::Unit(*add),
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                }
            }
        }
        if add_count == 1 {
            for add in &live {
                // `MonsterYell(SAY_LAST_ADD)` (; DM precedent maps
                // MonsterYell to `do_script_text`).
                self.do_script_text(DOMO_SAY_LAST_ADD, guid, None, -1);
                // `CF_TRIGGERED`.
                let _ = self.cast_spell(
                    guid,
                    DOMO_SPELL_CHAMPION,
                    CastTarget::Unit(*add),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
        } else if add_count == 0 {
            if self.instance_get_data(MC_TYPE_MAJORDOMO) != Some(DONE) {
                self.instance_set_data(MC_TYPE_MAJORDOMO, DONE);
            }
            self.enter_evade_mode(guid);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                MC_DOMO_RECOVERY_FLAGS,
            );
        }
    }

    /// `majordomo_just_reached_home` . No dispatcher yet.
    pub(super) fn majordomo_just_reached_home(&mut self, guid: ObjectGuid) {
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let start0 = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Majordomo(s)) => Some(s.defeat_start0),
                _ => None,
            })
            .unwrap_or(true);
        if flags & DOMO_UNIT_FLAG_PET_RENAME != 0 && !start0 {
            if let Some(s) = self.majordomo_state_mut(guid) {
                s.defeat_start0 = true;
            }
        }
    }

    /// `majordomo_killed_unit`.
    pub(super) fn majordomo_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        if self.object_get_field(guid, offsets::UNIT_FIELD_FACTIONTEMPLATE) != DOMO_FACTION_FRIENDLY
        {
            self.do_script_text(DOMO_SAY_SLAY, guid, None, -1);
        }
    }

    /// `majordomo_aggro`.
    pub(super) fn majordomo_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if self.object_get_field(guid, offsets::UNIT_FIELD_FACTIONTEMPLATE) != DOMO_FACTION_FRIENDLY
        {
            let adds: [ObjectGuid; 8] = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Majordomo(s)) => Some(s.add_spawns),
                    _ => None,
                })
                .unwrap_or([ObjectGuid::EMPTY; 8]);
            for add in adds {
                if add.is_empty() || !self.unit_is_alive(add) {
                    continue;
                }
                // `CF_TRIGGERED | CF_AURA_NOT_PRESENT`.
                if !self
                    .aura_holders(add)
                    .iter()
                    .any(|h| h.spell_id == DOMO_SPELL_SEPARATION_ANXIETY)
                {
                    let _ = self.cast_spell(
                        guid,
                        DOMO_SPELL_SEPARATION_ANXIETY,
                        CastTarget::Unit(add),
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                }
            }
            // `CF_TRIGGERED`.
            let _ = self.cast_spell(
                guid,
                DOMO_SPELL_AEGIS_OF_RAGNAROS,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            self.do_script_text(DOMO_SAY_AGGRO, guid, None, -1);
        }
        if self.instance_get_data(MC_TYPE_MAJORDOMO) != Some(DONE) {
            self.instance_set_data(MC_TYPE_MAJORDOMO, IN_PROGRESS);
        }
    }

    /// `majordomo_movement_inform`.
    pub(super) fn majordomo_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        match point_id {
            DOMO_POINT_RESPAWN | 15 => {
                // `set_orientation` (/): the
                // respawn point faces `POINT_RESPAWN_O`, `DomoEvent`
                // case 15 faces 5.231960.
                if point_id == DOMO_POINT_RESPAWN {
                    self.set_orientation(guid, DOMO_POINT_RESPAWN_O);
                } else {
                    self.set_orientation(guid, DOMO_EVENT_15_O);
                }
            }
            DOMO_POINT_SUMMON1 => {
                // `Clear` + `MovePoint(SUMMON2)`.
                self.motion_clear(guid);
                self.creature_move_point(
                    guid,
                    DOMO_POINT_SUMMON2,
                    Position::new(830.484, -814.4016, -228.9452, 0.0),
                    0,
                    0.0,
                    0.0,
                );
            }
            DOMO_POINT_SUMMON2 => {
                // `Clear` + `MovePoint(SUMMON3)`.
                // Note: "+1/-1 turns him back to the previous point".
                self.motion_clear(guid);
                self.creature_move_point(
                    guid,
                    DOMO_POINT_SUMMON3,
                    Position::new(830.484 + 1.0, -814.4016 - 1.0, -228.9452, 0.0),
                    0,
                    0.0,
                    0.0,
                );
            }
            DOMO_POINT_SUMMON3 => {
                // `Clear` + `MoveIdle`.
                self.motion_clear(guid);
                self.creature_move_idle(guid);
            }
            _ => {}
        }
    }

    /// `majordomo_domo_event`: Ragnaros summoning steps.
    fn majordomo_domo_event(&mut self, guid: ObjectGuid) {
        let step = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Majordomo(s)) => Some(s.rag_step),
                _ => None,
            })
            .unwrap_or(0);
        match step {
            6 => {
                self.creature_move_point(
                    guid,
                    DOMO_POINT_SUMMON1,
                    Position::new(839.1729, -811.2748, -229.5895, 0.0),
                    0,
                    0.0,
                    0.0,
                );
                // `SummonGameObject(OBJECT_LAVA_STEAM / OBJECT_LAVA_SPLASH)`: permanent summons (`respawnTime` 0).
                self.summon_gameobject(
                    guid,
                    DOMO_OBJECT_LAVA_STEAM,
                    Position::new(838.951, -830.383, -230.206, 0.837_757),
                    [0.0, 0.0, 0.406_736, 0.913_546],
                    0,
                    false,
                );
                self.summon_gameobject(
                    guid,
                    DOMO_OBJECT_LAVA_SPLASH,
                    Position::new(839.279, -831.058, -230.202, 4.904_38),
                    [0.0, 0.0, -0.636_078, 0.771_625],
                    0,
                    false,
                );
                self.do_cast_spell_if_can(guid, DOMO_SPELL_SUMMON_RAGNAROS, CastTarget::SelfCast);
                self.do_script_text(DOMO_SAY_MAJ, guid, None, -1);
            }
            21 => {
                self.do_script_text(DOMO_SAY_SUMMON_MAJ, guid, None, -1);
            }
            28 => {
                // Supported-behavior decision (S19b,
                // `boss_majordomo_executus.cpp` arrival-28): this lane runs
                // the 1.12 2 h Ragnaros despawn (the 1 h pre-1.4 value is
                // out of patch scope).
                let despawn_ms: u32 = 7_200_000;
                if let Some(ragnaros) = self.summon_creature(
                    DOMO_NPC_RAGNAROS,
                    Position::new(838.308, -831.466, -232.185, 2.199_11),
                    guid,
                    DOMO_TEMPSUMMON_DEAD_DESPAWN,
                    despawn_ms,
                ) {
                    // `set_facing_to_object(pRagnaros)`.
                    self.set_facing_to_object(guid, ragnaros);
                }
            }
            36 => {
                if let Some(ragnaros) =
                    self.nearest_creature_with_entry(guid, DOMO_NPC_RAGNAROS, 100.0)
                {
                    self.do_script_text(DOMO_SAY_ARRIVAL1_RAG, ragnaros, None, -1);
                    self.handle_emote_command(ragnaros, DOMO_EMOTE_ONESHOT_ROAR);
                }
            }
            50 => {
                self.do_script_text(DOMO_SAY_ARRIVAL2_MAJ, guid, None, -1);
            }
            60 => {
                if let Some(ragnaros) =
                    self.nearest_creature_with_entry(guid, DOMO_NPC_RAGNAROS, 100.0)
                {
                    // `set_target_guid(m_creature)` : Ragnaros
                    // shows Majordomo as target.
                    self.bot_set_target(ragnaros, guid);
                    self.do_script_text(DOMO_SAY_ARRIVAL3_RAG, ragnaros, None, -1);
                    self.handle_emote_command(ragnaros, DOMO_EMOTE_ONESHOT_ROAR);
                }
            }
            76 => {
                // `set_invincibility_hp_threshold(0)` : lift the
                // arrival damage cap (direct `invincibility_hp` write, enforced
                // by the damage gate; jeklik precedent).
                if let Some(ai) = self.ai.get_mut(&guid) {
                    ai.invincibility_hp = 0;
                }
                if let Some(ragnaros) =
                    self.nearest_creature_with_entry(guid, DOMO_NPC_RAGNAROS, 100.0)
                {
                    self.do_cast_spell_if_can(
                        guid,
                        DOMO_SPELL_ELEMENTAL_FIRE,
                        CastTarget::Unit(ragnaros),
                    );
                }
            }
            _ => {}
        }
    }

    /// `majordomo_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn majordomo_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Summon the adds when (re)spawning : runs out of
        // combat, before the drive (trainee pattern).
        let add_spawn = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Majordomo(s)) => Some(s.add_spawn),
                _ => None,
            })
            .unwrap_or(true);
        let friendly = self.object_get_field(guid, offsets::UNIT_FIELD_FACTIONTEMPLATE)
            == DOMO_FACTION_FRIENDLY;
        if !add_spawn && !friendly {
            let immune = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS)
                & DOMO_UNIT_FLAG_IMMUNE_TO_PLAYER
                != 0;
            if !immune {
                for (i, loc) in DOMO_SPAWN_LOCS.iter().enumerate() {
                    let old = self
                        .ai
                        .get(&guid)
                        .and_then(|ai| match &ai.script {
                            Some(CreatureScriptAi::Majordomo(s)) => Some(s.add_spawns[i]),
                            _ => None,
                        })
                        .unwrap_or(ObjectGuid::EMPTY);
                    // Clears the slot only when the old add resolves
                    //.
                    if !old.is_empty() && self.creatures.contains_key(&old) {
                        self.despawn_creature_now(old, 0);
                        if let Some(s) = self.majordomo_state_mut(guid) {
                            s.add_spawns[i] = ObjectGuid::EMPTY;
                        }
                    }
                    if let Some(new_add) = self.summon_creature(
                        loc.0,
                        Position::new(loc.1, loc.2, loc.3, loc.4),
                        guid,
                        DOMO_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    ) {
                        if let Some(s) = self.majordomo_state_mut(guid) {
                            s.add_spawns[i] = new_add;
                        }
                    }
                }
                if let Some(s) = self.majordomo_state_mut(guid) {
                    s.add_spawn = true;
                }
            }
        }
        // Defeat dialogue chain : each stage accumulates
        // the timer under its own gate; see `majordomo_defeat_update`.
        self.majordomo_defeat_update(guid, diff_ms);
        // Ragnaros summoning event ticks.
        let rag_start = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Majordomo(s)) => Some(s.rag_start),
                _ => None,
            })
            .unwrap_or(false);
        if rag_start && friendly {
            let step_up = {
                let Some(s) = self.majordomo_state_mut(guid) else {
                    return;
                };
                s.rag_timer_ms = s.rag_timer_ms.saturating_add(diff_ms);
                if s.rag_timer_ms > 1000 {
                    s.rag_step = s.rag_step.saturating_add(1);
                    s.rag_timer_ms = 0;
                    true
                } else {
                    false
                }
            };
            if step_up {
                self.majordomo_domo_event(guid);
            }
        }
        // Raid-wipe gate : hostile and targetless -> return.
        // Domo stays IDLE (no chase sync); side-effect-free read only.
        let victim = self
            .threat_targets_sorted(guid)
            .first()
            .copied()
            .or_else(|| self.unit_victim(guid));
        if !friendly && victim.is_none() {
            return;
        }
        // Aegis below 50%.
        if self.creature_health_percent(guid) < 50.0 {
            self.do_cast_spell_if_can(guid, DOMO_SPELL_AEGIS_OF_RAGNAROS, CastTarget::SelfCast);
        }
        // Reflection on the adds every 30s.
        let reflection_due = {
            let Some(s) = self.majordomo_state_mut(guid) else {
                return;
            };
            if s.reflection_timer_ms < diff_ms {
                true
            } else {
                s.reflection_timer_ms -= diff_ms;
                false
            }
        };
        if reflection_due {
            // `rand % 2 ? MAGIC : SHIELD` : nonzero picks
            // magic reflection.
            let reflect = if self.rng.urand(0, 1) == 0 {
                DOMO_SPELL_DAMAGE_SHIELD
            } else {
                DOMO_SPELL_MAGIC_REFLECTION
            };
            let adds: [ObjectGuid; 8] = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Majordomo(s)) => Some(s.add_spawns),
                    _ => None,
                })
                .unwrap_or([ObjectGuid::EMPTY; 8]);
            for add in adds {
                if add.is_empty() || !self.unit_is_alive(add) {
                    continue;
                }
                self.do_cast_spell_if_can(guid, reflect, CastTarget::Unit(add));
            }
            if let Some(s) = self.majordomo_state_mut(guid) {
                s.reflection_timer_ms = 30_000;
            }
        }
        // Teleport the victim away.
        let tp_due = {
            let Some(s) = self.majordomo_state_mut(guid) else {
                return;
            };
            if s.tp_domo_timer_ms < diff_ms {
                true
            } else {
                s.tp_domo_timer_ms -= diff_ms;
                false
            }
        };
        if tp_due {
            // Recorded deviation (S19b,
            // `boss_majordomo_executus.cpp:505-511`):
            // `SelectAttackingTarget(RANDOM, 1)` skips the top-threat slot
            // before the uniform pick; the supported behavior is the
            // coin-flip below (current victim vs uniform threat pick), both
            // player-gated.
            if self.rng.urand(0, 1) == 0 {
                if let Some(target) = self.mc_random_threat_target(guid) {
                    if target.is_player()
                        && self.do_cast_spell_if_can(
                            guid,
                            DOMO_SPELL_TELEPORT_RANDOM,
                            CastTarget::Unit(target),
                        )
                    {
                        self.do_reset_threat(guid);
                        let next = 20_000 + self.rng.urand(0, 9_999);
                        if let Some(s) = self.majordomo_state_mut(guid) {
                            s.tp_domo_timer_ms = next;
                        }
                    }
                }
            } else if let Some(target) = victim {
                if target.is_player()
                    && self.do_cast_spell_if_can(
                        guid,
                        DOMO_SPELL_TELEPORT_TARGET,
                        CastTarget::Unit(target),
                    )
                {
                    self.do_reset_threat(guid);
                    let next = 20_000 + self.rng.urand(0, 9_999);
                    if let Some(s) = self.majordomo_state_mut(guid) {
                        s.tp_domo_timer_ms = next;
                    }
                }
            }
        }
    }

    /// Defeat dialogue stages , split out of
    /// `majordomo_update` to keep borrows short. Each stage accumulates
    /// the timer under its own gate (`>` comparisons exact).
    #[allow(clippy::too_many_lines)]
    fn majordomo_defeat_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Stage 0: "Impossible!".
        let advance0 = {
            let Some(s) = self.majordomo_state_mut(guid) else {
                return;
            };
            if s.defeat_start0 {
                s.defeat_timer_ms = s.defeat_timer_ms.saturating_add(diff_ms);
                if s.defeat_timer_ms > 2400 {
                    s.defeat_start0 = false;
                    s.defeat_start1 = true;
                    s.defeat_timer_ms = 0;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if advance0 {
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                DOMO_FACTION_FRIENDLY,
            );
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                DOMO_UNIT_FLAG_IMMUNE_TO_PLAYER | DOMO_UNIT_FLAG_IN_COMBAT,
            );
            self.do_script_text(DOMO_SAY_DEFEAT1, guid, None, -1);
        }
        // Stage 1: "Brashly...".
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let (clear_in_combat, advance1) = {
            let Some(s) = self.majordomo_state_mut(guid) else {
                return;
            };
            if s.defeat_start1 {
                s.defeat_timer_ms = s.defeat_timer_ms.saturating_add(diff_ms);
                let clear = flags & DOMO_UNIT_FLAG_IN_COMBAT != 0 && s.defeat_timer_ms > 3600;
                if s.defeat_timer_ms > 7700 {
                    s.defeat_start1 = false;
                    s.defeat_start2 = true;
                    s.defeat_timer_ms = 0;
                    (clear, true)
                } else {
                    (clear, false)
                }
            } else {
                (false, false)
            }
        };
        if clear_in_combat {
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                flags & !DOMO_UNIT_FLAG_IN_COMBAT,
            );
        }
        if advance1 {
            self.do_script_text(DOMO_SAY_DEFEAT2, guid, None, -1);
        }
        // Stage 2: "I go now...".
        let advance2 = {
            let Some(s) = self.majordomo_state_mut(guid) else {
                return;
            };
            if s.defeat_start2 {
                s.defeat_timer_ms = s.defeat_timer_ms.saturating_add(diff_ms);
                if s.defeat_timer_ms > 8600 {
                    s.defeat_start2 = false;
                    s.defeat_start3 = true;
                    s.defeat_timer_ms = 0;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if advance2 {
            self.do_script_text(DOMO_SAY_DEFEAT3, guid, None, -1);
        }
        // Stage 3: wait at the summoning stone, then visual teleport
        //.
        let near_stone = match self.unit_position(guid) {
            Some(p) => {
                let dx = p.x - 758.089;
                let dy = p.y - (-1_176.71);
                dx * dx + dy * dy < 2.0 * 2.0
            }
            None => false,
        };
        let friendly_now = self.object_get_field(guid, offsets::UNIT_FIELD_FACTIONTEMPLATE)
            == DOMO_FACTION_FRIENDLY;
        let advance3 = {
            let Some(s) = self.majordomo_state_mut(guid) else {
                return;
            };
            if !s.defeat_start3 || !near_stone || !friendly_now {
                false
            } else {
                s.defeat_timer_ms = s.defeat_timer_ms.saturating_add(diff_ms);
                if s.defeat_timer_ms > 17_600 {
                    s.defeat_start3 = false;
                    s.teleport_start = true;
                    s.defeat_timer_ms = 0;
                    true
                } else {
                    false
                }
            }
        };
        if advance3 {
            // `CF_FORCE_CAST`: forced-cast nuance unmodeled.
            self.do_cast_spell_if_can(guid, DOMO_SPELL_VISUAL_TELEPORT, CastTarget::SelfCast);
        }
        // Teleport sequence start.
        let advance_tp = {
            let Some(s) = self.majordomo_state_mut(guid) else {
                return;
            };
            if s.teleport_start {
                s.defeat_timer_ms = s.defeat_timer_ms.saturating_add(diff_ms);
                if s.defeat_timer_ms > 1510 {
                    s.teleport_start = false;
                    s.teleport_finished = true;
                    s.defeat_timer_ms = 0;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if advance_tp {
            // `CF_FORCE_CAST`: forced-cast nuance unmodeled.
            self.do_cast_spell_if_can(guid, DOMO_SPELL_MAJORDOMO_TELEPORT, CastTarget::SelfCast);
        }
        // Teleport sequence end: enable gossip.
        let finish_tp = {
            let Some(s) = self.majordomo_state_mut(guid) else {
                return;
            };
            if s.teleport_finished {
                s.defeat_timer_ms = s.defeat_timer_ms.saturating_add(diff_ms);
                if s.defeat_timer_ms > 100 {
                    s.teleport_finished = false;
                    s.defeat_timer_ms = 0;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if finish_tp {
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                MC_UNIT_NPC_FLAG_GOSSIP,
            );
        }
    }

    /// `majordomo_on_script_event` (`boss_majordomo_executus.cpp:520-528`,
    /// S19b): gossip fires the Ragnaros event. Recorded deviation — no
    /// script-event dispatcher reaches C++-AI content hooks yet, so this
    /// entry point stays parked (dead code) with the invoker-is-player
    /// gate wired for the day it lands.
    #[allow(dead_code)]
    fn majordomo_on_script_event(
        &mut self,
        guid: ObjectGuid,
        _event: u32,
        _data: u32,
        invoker: Option<ObjectGuid>,
    ) {
        if invoker.is_none_or(|i| !i.is_player()) {
            return;
        }
        if let Some(s) = self.majordomo_state_mut(guid) {
            s.rag_start = true;
        }
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), 0);
    }

    /// `ragnaros_reset` . The ctor also runs
    /// `SetCombatMovement(false)` ; that write lands here.
    pub(super) fn ragnaros_reset(&mut self, guid: ObjectGuid) {
        let wrath = self.rng.urand(25_000, 30_000);
        let might = self.rng.urand(10_000, 15_000);
        let lava = self.rng.urand(10_000, 15_000);
        if let Some(s) = self.ragnaros_state_mut(guid) {
            s.magma_blast_timer_ms = 2000;
            s.wrath_timer_ms = wrath;
            s.might_timer_ms = might;
            s.restore_target_timer_ms = 0;
            s.lava_burst_timer_ms = lava;
            s.lava_burst_secondary_timer_ms = 0;
            s.lava_burst_tertiary_timer_ms = 0;
            s.submerge_timer_ms = 180_000;
            s.attack_timer_ms = 90_000;
            s.emerge_state_timer_ms = 0;
            s.enter_combat_timer_ms = 0;
            s.yelled_magma_blast = false;
            s.submerged_once = false;
            s.banished = false;
            s.yelled_aggro = false;
            s.in_melee = false;
        }
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
        if self.unit_is_alive(guid) {
            self.instance_set_data(MC_TYPE_RAGNAROS, MC_NOT_STARTED);
        }
    }

    /// `ragnaros_aggro`.
    pub(super) fn ragnaros_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Majordomo's death cast must not aggro (;
        // MC_NPC_MAJORDOMO reused from the instance implementation).
        if self.creatures.get(&who).map(|c| c.info.entry) == Some(MC_NPC_MAJORDOMO) {
            return;
        }
        self.instance_set_data(MC_TYPE_RAGNAROS, IN_PROGRESS);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !RAGNAROS_UNIT_FLAG_IMMUNE_TO_PLAYER,
        );
        self.set_in_combat_with_zone(guid);
        // `CF_TRIGGERED | CF_AURA_NOT_PRESENT` x2.
        for spell in [
            RAGNAROS_SPELL_MELT_WEAPON_AURA,
            RAGNAROS_SPELL_ELEMENTAL_FIRE_AURA,
        ] {
            if !self.aura_holders(guid).iter().any(|h| h.spell_id == spell) {
                let _ = self.cast_spell(
                    guid,
                    spell,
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

    /// `ragnaros_spell_hit_target`: Majordomo died,
    /// start the arrival sequence. No dispatcher yet.
    pub(super) fn ragnaros_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == RAGNAROS_SPELL_ELEMENTAL_FIRE_KILL
            && self.creatures.get(&target).map(|c| c.info.entry) == Some(MC_NPC_MAJORDOMO)
        {
            if let Some(s) = self.ragnaros_state_mut(guid) {
                s.enter_combat_timer_ms = 7000;
            }
        }
    }

    /// `ragnaros_just_died`.
    pub(super) fn ragnaros_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(MC_TYPE_RAGNAROS, DONE);
    }

    /// `ragnaros_killed_unit`.
    pub(super) fn ragnaros_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if self.creatures.get(&victim).map(|c| c.info.entry) == Some(MC_NPC_MAJORDOMO) {
            return;
        }
        self.do_script_text(RAGNAROS_SAY_KILL, guid, None, -1);
    }

    /// `ragnaros_summon_sons_of_flame`.
    fn ragnaros_summon_sons_of_flame(&mut self, guid: ObjectGuid) {
        for spot in RAGNAROS_SON_SPOTS {
            if let Some(son) = self.summon_creature(
                RAGNAROS_NPC_SON_OF_FLAME,
                Position::new(spot.0, spot.1, spot.2, spot.3),
                guid,
                TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                10_000,
            ) {
                // Recorded deviation (S19b, `boss_ragnaros.cpp:69-72,
                // :183-186`): the `ThreatListCopier` bulk copy has no
                // seam; the explicit 90%-threat + `AttackStart` + chase
                // below are the supported behavior.
                if let Some(target) = self.mc_random_threat_target(guid) {
                    self.modify_threat_percent_of(son, target, 90);
                    self.attack_start(son, target);
                    self.creature_move_chase(son, target, 0.0, 0.0);
                }
            }
        }
    }

    /// `ragnaros_update_lava_burst`: waves of three.
    fn ragnaros_update_lava_burst(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let primary_due = {
            let Some(s) = self.ragnaros_state_mut(guid) else {
                return;
            };
            if s.lava_burst_timer_ms < diff_ms {
                true
            } else {
                s.lava_burst_timer_ms -= diff_ms;
                false
            }
        };
        if primary_due {
            self.ragnaros_do_lava_burst(guid);
            let next = self.rng.urand(15_000, 20_000);
            let next_secondary = self.rng.urand(2000, 4000);
            if let Some(s) = self.ragnaros_state_mut(guid) {
                s.lava_burst_timer_ms = next;
                s.lava_burst_secondary_timer_ms = next_secondary;
            }
        }
        let secondary_due = {
            let Some(s) = self.ragnaros_state_mut(guid) else {
                return;
            };
            if s.lava_burst_secondary_timer_ms == 0 {
                false
            } else if s.lava_burst_secondary_timer_ms < diff_ms {
                true
            } else {
                s.lava_burst_secondary_timer_ms -= diff_ms;
                false
            }
        };
        if secondary_due {
            self.ragnaros_do_lava_burst(guid);
            let next_tertiary = self.rng.urand(2000, 4000);
            if let Some(s) = self.ragnaros_state_mut(guid) {
                s.lava_burst_secondary_timer_ms = 0;
                s.lava_burst_tertiary_timer_ms = next_tertiary;
            }
        }
        let tertiary_due = {
            let Some(s) = self.ragnaros_state_mut(guid) else {
                return;
            };
            if s.lava_burst_tertiary_timer_ms == 0 {
                false
            } else if s.lava_burst_tertiary_timer_ms < diff_ms {
                true
            } else {
                s.lava_burst_tertiary_timer_ms -= diff_ms;
                false
            }
        };
        if tertiary_due {
            self.ragnaros_do_lava_burst(guid);
            if let Some(s) = self.ragnaros_state_mut(guid) {
                s.lava_burst_tertiary_timer_ms = 0;
            }
        }
    }

    /// `ragnaros_do_lava_burst`.
    fn ragnaros_do_lava_burst(&mut self, guid: ObjectGuid) {
        let idx = self.spell_rng().irand(0, 8) as usize;
        let angle = self.rng.frand(0.0, core::f32::consts::PI);
        if let Some(spot) = RAGNAROS_LAVA_BURSTS.get(idx) {
            // `SummonGameObject(GO_LAVA_BURST, ...)` : permanent
            // summon (`respawnTime` 0). The `pGo->Use(m_creature)` arm has
            // no creature-Use helper (see unresolved).
            self.summon_gameobject(
                guid,
                RAGNAROS_GO_LAVA_BURST,
                Position::new(spot.0, spot.1, spot.2, angle),
                [0.0; 4],
                0,
                false,
            );
        }
    }

    /// `ragnaros_update`.
    #[allow(clippy::too_many_lines)] // long update body
    #[allow(clippy::cast_possible_wrap)]
    pub(super) fn ragnaros_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Post-Majordomo arrival sequence (; `<=` exact).
        let enter_combat = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Ragnaros(s)) => Some(s.enter_combat_timer_ms),
                _ => None,
            })
            .unwrap_or(0);
        if enter_combat != 0 {
            if enter_combat <= diff_ms {
                let yelled = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Ragnaros(s)) => Some(s.yelled_aggro),
                        _ => None,
                    })
                    .unwrap_or(true);
                if !yelled {
                    self.handle_emote_command(guid, RAGNAROS_EMOTE_ONESHOT_ROAR);
                    self.do_script_text(RAGNAROS_SAY_ARRIVAL5_RAG, guid, None, -1);
                    self.set_in_combat_with_zone(guid);
                    if let Some(s) = self.ragnaros_state_mut(guid) {
                        s.yelled_aggro = true;
                        s.enter_combat_timer_ms = 3000;
                    }
                    return;
                }
                let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags
                        & !(RAGNAROS_UNIT_FLAG_NOT_SELECTABLE
                            | RAGNAROS_UNIT_FLAG_IMMUNE_TO_PLAYER),
                );
                if let Some(s) = self.ragnaros_state_mut(guid) {
                    s.enter_combat_timer_ms = 0;
                }
                // Despawn Majordomo's corpse.
                let mut corpse: Option<ObjectGuid> = None;
                for (g, c) in &self.creatures {
                    if c.info.entry != MC_NPC_MAJORDOMO || self.unit_is_alive(*g) {
                        continue;
                    }
                    let p = self.unit_position(*g).unwrap_or_default();
                    let me = self.unit_position(guid).unwrap_or_default();
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    if dx * dx + dy * dy <= 20.0 * 20.0 {
                        corpse = Some(*g);
                        break;
                    }
                }
                if let Some(domo) = corpse {
                    self.despawn_creature_now(domo, 5);
                }
            } else if let Some(s) = self.ragnaros_state_mut(guid) {
                s.enter_combat_timer_ms -= diff_ms;
                return;
            } else {
                return;
            }
        }
        // Immune-flagged Ragnaros idles.
        if self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS)
            & RAGNAROS_UNIT_FLAG_IMMUNE_TO_PLAYER
            != 0
        {
            return;
        }
        // Emerge-visual pause back to phase 1 (; `<=` exact).
        let emerge = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Ragnaros(s)) => Some(s.emerge_state_timer_ms),
                _ => None,
            })
            .unwrap_or(0);
        if emerge != 0 {
            if emerge <= diff_ms {
                if let Some(s) = self.ragnaros_state_mut(guid) {
                    s.emerge_state_timer_ms = 0;
                }
            } else {
                if let Some(s) = self.ragnaros_state_mut(guid) {
                    s.emerge_state_timer_ms -= diff_ms;
                }
                return;
            }
        }
        // Phase 2: submerged.
        let banished = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Ragnaros(s)) => Some(s.banished),
                _ => None,
            })
            .unwrap_or(false);
        if banished {
            let attack_due = {
                let Some(s) = self.ragnaros_state_mut(guid) else {
                    return;
                };
                if s.attack_timer_ms < diff_ms {
                    true
                } else {
                    s.attack_timer_ms -= diff_ms;
                    false
                }
            };
            if attack_due {
                self.remove_auras_due_to_spell(guid, RAGNAROS_SPELL_SUBMERGE_VISUAL);
                self.remove_auras_due_to_spell(guid, RAGNAROS_SPELL_SUBMERGE_EFFECT);
                self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
                if self.do_cast_spell_if_can(
                    guid,
                    RAGNAROS_SPELL_EMERGE_VISUAL,
                    CastTarget::SelfCast,
                ) {
                    if let Some(s) = self.ragnaros_state_mut(guid) {
                        s.banished = false;
                        s.magma_blast_timer_ms = 3000;
                        s.yelled_magma_blast = false;
                        s.emerge_state_timer_ms = 2900;
                    }
                    return;
                }
                // Logs and falls through on emerge failure :
                // keep the banished branch (timers already ticked).
            } else {
                // Shorten the timer once every son is banished.
                let attack_now = {
                    let attack = self
                        .ai
                        .get(&guid)
                        .and_then(|ai| match &ai.script {
                            Some(CreatureScriptAi::Ragnaros(s)) => Some(s.attack_timer_ms),
                            _ => None,
                        })
                        .unwrap_or(0);
                    if attack <= 1500 {
                        false
                    } else {
                        let me = self.unit_position(guid).unwrap_or_default();
                        let sons: Vec<ObjectGuid> = self
                            .creatures
                            .iter()
                            .filter(|(g, c)| {
                                c.info.entry == RAGNAROS_NPC_SON_OF_FLAME && self.unit_is_alive(**g)
                            })
                            .filter(|(g, _)| {
                                let p = self.unit_position(**g).unwrap_or_default();
                                let dx = p.x - me.x;
                                let dy = p.y - me.y;
                                dx * dx + dy * dy <= 150.0 * 150.0
                            })
                            .map(|(g, _)| *g)
                            .collect();
                        let mut all_banished = true;
                        for son in sons {
                            let isolated = self.unit_base_mut(son).is_some_and(|u| {
                                u.has_unit_state(mangos_entities::unit::UNIT_STATE_ISOLATED)
                            });
                            if !isolated {
                                all_banished = false;
                                break;
                            }
                        }
                        all_banished
                    }
                };
                if attack_now {
                    if let Some(s) = self.ragnaros_state_mut(guid) {
                        s.attack_timer_ms = 0;
                    }
                }
                // Keep the submerge auras applied.
                for spell in [
                    RAGNAROS_SPELL_SUBMERGE_VISUAL,
                    RAGNAROS_SPELL_SUBMERGE_EFFECT,
                ] {
                    if !self.aura_holders(guid).iter().any(|h| h.spell_id == spell) {
                        self.apply_aura_by_id(guid, spell, guid);
                    }
                }
                self.ragnaros_update_lava_burst(guid, diff_ms);
                return;
            }
        }
        // Phase 1 head.
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        self.ragnaros_update_lava_burst(guid, diff_ms);
        // Restore facing after Might (; `<=` exact).
        let restore = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Ragnaros(s)) => Some(s.restore_target_timer_ms),
                _ => None,
            })
            .unwrap_or(0);
        if restore != 0 {
            if restore <= diff_ms {
                if let Some(target) = self.unit_victim(guid) {
                    // `set_facing_to_object`.
                    self.set_facing_to_object(guid, target);
                    // `set_target_guid` visual restore.
                    self.bot_set_target(guid, target);
                }
                if let Some(s) = self.ragnaros_state_mut(guid) {
                    s.restore_target_timer_ms = 0;
                }
            } else if let Some(s) = self.ragnaros_state_mut(guid) {
                s.restore_target_timer_ms -= diff_ms;
            }
        }
        // Submerge into phase 2 (; `<` + `else if >=` exact:
        // the decrements the timer even while banished).
        let submerge_due = {
            let Some(s) = self.ragnaros_state_mut(guid) else {
                return;
            };
            if !s.banished && s.submerge_timer_ms < diff_ms {
                true
            } else {
                if s.submerge_timer_ms >= diff_ms {
                    s.submerge_timer_ms -= diff_ms;
                }
                false
            }
        };
        if submerge_due {
            // `CF_TRIGGERED` x2 (/380).
            let effect_ok = self.cast_spell(
                guid,
                RAGNAROS_SPELL_SUBMERGE_EFFECT,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            ) == CastOutcome::Started;
            let visual_ok = effect_ok
                && self.cast_spell(
                    guid,
                    RAGNAROS_SPELL_SUBMERGE_VISUAL,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                ) == CastOutcome::Started;
            if visual_ok {
                let first = !self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Ragnaros(s)) => Some(s.submerged_once),
                        _ => None,
                    })
                    .unwrap_or(true);
                self.do_script_text(
                    if first {
                        RAGNAROS_SAY_REINFORCEMENTS1
                    } else {
                        RAGNAROS_SAY_REINFORCEMENTS2
                    },
                    guid,
                    None,
                    -1,
                );
                self.unit_set_byte(
                    guid,
                    offsets::UNIT_FIELD_BYTES_1,
                    0,
                    RAGNAROS_STAND_STATE_CUSTOM,
                );
                self.ragnaros_summon_sons_of_flame(guid);
                if let Some(s) = self.ragnaros_state_mut(guid) {
                    s.submerged_once = true;
                    s.banished = true;
                    s.submerge_timer_ms = 180_000;
                    s.attack_timer_ms = 90_000;
                }
                return;
            }
            // Logs and continues on submerge failure.
        }
        // Wrath of Ragnaros.
        let wrath_due = {
            let Some(s) = self.ragnaros_state_mut(guid) else {
                return;
            };
            if s.wrath_timer_ms < diff_ms {
                true
            } else {
                s.wrath_timer_ms -= diff_ms;
                false
            }
        };
        if wrath_due
            && self.do_cast_spell_if_can(
                guid,
                RAGNAROS_SPELL_WRATH_OF_RAGNAROS,
                CastTarget::SelfCast,
            )
        {
            self.do_reset_threat(guid);
            let next = self.rng.urand(25_000, 30_000);
            if let Some(s) = self.ragnaros_state_mut(guid) {
                s.wrath_timer_ms = next;
            }
            self.do_script_text(RAGNAROS_SAY_WRATH, guid, None, -1);
        }
        // Might of Ragnaros on a mana user.
        let might_due = {
            let Some(s) = self.ragnaros_state_mut(guid) else {
                return;
            };
            if s.might_timer_ms < diff_ms {
                true
            } else {
                s.might_timer_ms -= diff_ms;
                false
            }
        };
        if might_due {
            // Mana-player filter (`boss_ragnaros.cpp:413-430`, S19b):
            // alive non-GM mana users on the threat list.
            let candidates: Vec<ObjectGuid> = self
                .threat_targets_sorted(guid)
                .into_iter()
                .filter(|t| {
                    t.is_player()
                        && self.unit_is_alive(*t)
                        && self.unit_power_type(*t) == MC_POWER_MANA
                        && !self.player_is_game_master(*t)
                })
                .collect();
            if !candidates.is_empty() {
                let idx = self.spell_rng().irand(0, candidates.len() as i32 - 1) as usize;
                if let Some(target) = candidates.get(idx).copied() {
                    if self.do_cast_spell_if_can(
                        guid,
                        RAGNAROS_SPELL_MIGHT_OF_RAGNAROS,
                        CastTarget::Unit(target),
                    ) {
                        // `set_in_front`.
                        self.set_facing_to_object(guid, target);
                        // `set_target_guid` visual override.
                        self.bot_set_target(guid, target);
                        let next = self.rng.urand(9_000, 14_000);
                        if let Some(s) = self.ragnaros_state_mut(guid) {
                            s.might_timer_ms = next;
                            s.restore_target_timer_ms = 800;
                        }
                        if self.rng.urand(0, 1) != 0 {
                            self.do_script_text(RAGNAROS_SAY_HAND, guid, None, -1);
                        }
                    }
                }
            }
        }
        // Melee reach tracking.
        self.ragnaros_check_for_melee(guid);
        let (in_melee, yelled) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Ragnaros(s)) => Some((s.in_melee, s.yelled_magma_blast)),
                _ => None,
            })
            .unwrap_or((false, false));
        if in_melee && yelled {
            if let Some(s) = self.ragnaros_state_mut(guid) {
                s.yelled_magma_blast = false;
                s.magma_blast_timer_ms = 3000;
            }
        }
        if !in_melee {
            // Magma Blast at non-melee targets.
            let magma_due = {
                let Some(s) = self.ragnaros_state_mut(guid) else {
                    return;
                };
                if s.magma_blast_timer_ms < diff_ms {
                    true
                } else {
                    s.magma_blast_timer_ms -= diff_ms;
                    false
                }
            };
            if magma_due {
                let yelled_now = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Ragnaros(s)) => Some(s.yelled_magma_blast),
                        _ => None,
                    })
                    .unwrap_or(true);
                if !yelled_now {
                    self.do_script_text(RAGNAROS_SAY_MAGMABURST, guid, None, -1);
                    if let Some(s) = self.ragnaros_state_mut(guid) {
                        s.yelled_magma_blast = true;
                    }
                }
                // Tries a random player first, then a random
                // pet (`SELECT_FLAG_PLAYER_NOT_GM`, then
                // `SELECT_FLAG_PET`;/468).
                let target = self
                    .select_attacking_target(guid, 0, 0, 0x200)
                    .or_else(|| self.select_attacking_target(guid, 0, 0, 0x400));
                if let Some(target) = target {
                    if self.do_cast_spell_if_can(
                        guid,
                        RAGNAROS_SPELL_MAGMA_BLAST,
                        CastTarget::Unit(target),
                    ) {
                        if let Some(s) = self.ragnaros_state_mut(guid) {
                            s.magma_blast_timer_ms = 2500;
                        }
                    }
                }
                // Logs and continues with no target.
            }
        }
    }

    /// `ragnaros_check_for_melee`: reach tracking plus
    /// threat switches. Melee swing internals (`IsAttackReady`,
    /// `AttackerStateUpdate`, `ResetAttackTimer`) tick globally and are
    /// not implemented.
    fn ragnaros_check_for_melee(&mut self, guid: ObjectGuid) {
        // Current victim reachable : player,
        // not a GM, melee-reachable, in LOS.
        let victim_ok = self.unit_victim(guid).is_some_and(|v| {
            v.is_player()
                && !self.player_is_game_master(v)
                && self.can_reach_melee(guid, v)
                && self.units_in_line_of_sight(guid, v)
        });
        if victim_ok {
            if let Some(s) = self.ragnaros_state_mut(guid) {
                s.in_melee = true;
            }
            return;
        }
        // Top-aggro reachable player : threat switch.
        // `SelectAttackingTarget(TOPAGGRO, 0, nullptr,
        // SELECT_FLAG_PLAYER_NOT_GM | SELECT_FLAG_IN_LOS |
        // SELECT_FLAG_IN_MELEE_RANGE)`.
        let current = self.unit_victim(guid);
        let player_pick = self.select_attacking_target(guid, 1, 0, 0x200 | 0x001 | 0x040);
        if let Some(pick) = player_pick {
            if let Some(old) = current {
                self.modify_threat_percent_of(guid, old, -100);
            }
            self.modify_threat_percent_of(guid, pick, 100);
            if let Some(s) = self.ragnaros_state_mut(guid) {
                s.in_melee = true;
            }
            return;
        }
        // Any reachable pet.
        // `SelectAttackingTarget(TOPAGGRO, 0, nullptr,
        // SELECT_FLAG_PET | SELECT_FLAG_IN_LOS |
        // SELECT_FLAG_IN_MELEE_RANGE)`.
        let pet_pick = self.select_attacking_target(guid, 1, 0, 0x400 | 0x001 | 0x040);
        if let Some(pick) = pet_pick {
            if let Some(old) = current {
                self.modify_threat_percent_of(guid, old, -100);
            }
            self.modify_threat_percent_of(guid, pick, 100);
            return;
        }
        // Anything at all : threat switch, still no melee.
        // `SelectAttackingTarget(TOPAGGRO, 0, nullptr,
        // SELECT_FLAG_NOT_PLAYER | SELECT_FLAG_IN_LOS |
        // SELECT_FLAG_IN_MELEE_RANGE)`.
        if let Some(pick) = self.select_attacking_target(guid, 1, 0, 0x800 | 0x001 | 0x040) {
            if let Some(old) = current {
                self.modify_threat_percent_of(guid, old, -100);
            }
            self.modify_threat_percent_of(guid, pick, 100);
        }
        if let Some(s) = self.ragnaros_state_mut(guid) {
            s.in_melee = false;
        }
    }

    /// `shazzrah_reset`.
    pub(super) fn shazzrah_reset(&mut self, guid: ObjectGuid) {
        let blink = self.rng.urand(25_000, 30_000);
        if let Some(s) = self.shazzrah_state_mut(guid) {
            s.arcane_explosion_timer_ms = 2000;
            s.shazzrah_curse_timer_ms = 10_000;
            s.deaden_magic_timer_ms = 5000;
            s.countspell_timer_ms = 15_000;
            s.blink_timer_ms = blink;
        }
        if self.unit_is_alive(guid) {
            self.instance_set_data(MC_TYPE_SHAZZRAH, MC_NOT_STARTED);
        }
    }

    /// `shazzrah_aggro` (; no `SetInCombatWithZone`).
    pub(super) fn shazzrah_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(MC_TYPE_SHAZZRAH, IN_PROGRESS);
    }

    /// `shazzrah_just_died`.
    pub(super) fn shazzrah_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(MC_TYPE_SHAZZRAH, DONE);
    }

    /// `shazzrah_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn shazzrah_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Arcane Explosion.
        let arcane_due = {
            let Some(s) = self.shazzrah_state_mut(guid) else {
                return;
            };
            if s.arcane_explosion_timer_ms < diff_ms {
                true
            } else {
                s.arcane_explosion_timer_ms -= diff_ms;
                false
            }
        };
        if arcane_due
            && self.do_cast_spell_if_can(
                guid,
                SHAZZRAH_SPELL_ARCANEEXPLOSION,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(3000, 5000);
            if let Some(s) = self.shazzrah_state_mut(guid) {
                s.arcane_explosion_timer_ms = next;
            }
        }
        // Shazzrah's Curse (; `CF_AURA_NOT_PRESENT` on victim).
        let curse_due = {
            let Some(s) = self.shazzrah_state_mut(guid) else {
                return;
            };
            if s.shazzrah_curse_timer_ms < diff_ms {
                true
            } else {
                s.shazzrah_curse_timer_ms -= diff_ms;
                false
            }
        };
        if curse_due
            && !self
                .aura_holders(victim)
                .iter()
                .any(|h| h.spell_id == SHAZZRAH_SPELL_SHAZZRAHCURSE)
            && self.do_cast_spell_if_can(
                guid,
                SHAZZRAH_SPELL_SHAZZRAHCURSE,
                CastTarget::Unit(victim),
            )
        {
            if let Some(s) = self.shazzrah_state_mut(guid) {
                s.shazzrah_curse_timer_ms = 20_000;
            }
        }
        // Deaden Magic.
        let deaden_due = {
            let Some(s) = self.shazzrah_state_mut(guid) else {
                return;
            };
            if s.deaden_magic_timer_ms < diff_ms {
                true
            } else {
                s.deaden_magic_timer_ms -= diff_ms;
                false
            }
        };
        if deaden_due
            && self.do_cast_spell_if_can(guid, SHAZZRAH_SPELL_DEADENMAGIC, CastTarget::SelfCast)
        {
            let next = self.rng.urand(7000, 14_000);
            if let Some(s) = self.shazzrah_state_mut(guid) {
                s.deaden_magic_timer_ms = next;
            }
        }
        // Counterspell.
        let count_due = {
            let Some(s) = self.shazzrah_state_mut(guid) else {
                return;
            };
            if s.countspell_timer_ms < diff_ms {
                true
            } else {
                s.countspell_timer_ms -= diff_ms;
                false
            }
        };
        if count_due
            && self.do_cast_spell_if_can(
                guid,
                SHAZZRAH_SPELL_COUNTERSPELL,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(16_000, 18_000);
            if let Some(s) = self.shazzrah_state_mut(guid) {
                s.countspell_timer_ms = next;
            }
        }
        // Blink: gate dummy, then teleport to a random player (;
        // timer resets only on a successful gate cast).
        let blink_due = {
            let Some(s) = self.shazzrah_state_mut(guid) else {
                return;
            };
            if s.blink_timer_ms < diff_ms {
                true
            } else {
                s.blink_timer_ms -= diff_ms;
                false
            }
        };
        if blink_due
            && self.cast_spell(
                guid,
                SHAZZRAH_SPELL_GATE_DUMMY,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            ) == CastOutcome::Started
        {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0, nullptr,
            // SELECT_FLAG_PLAYER)` + `NearTeleportTo`.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x002) {
                self.do_reset_threat(guid);
                // `NearTeleportTo(pTarget->GetPosition())`
                // (`boss_shazzrah.cpp:127`).
                if let Some(at) = self.unit_position(target) {
                    self.teleport_creature_in_map(guid, at);
                }
                self.attack_start(guid, target);
            }
            let next = self.rng.urand(25_000, 35_000);
            if let Some(s) = self.shazzrah_state_mut(guid) {
                s.blink_timer_ms = next;
            }
        }
    }

    /// `sulfuron_reset`.
    pub(super) fn sulfuron_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.sulfuron_state_mut(guid) {
            s.darkstrike_timer_ms = 10_000;
            s.demoralizing_shout_timer_ms = 15_000;
            s.inspire_timer_ms = 13_000;
            s.knockdown_timer_ms = 6000;
            s.flamespear_timer_ms = 2000;
        }
        if self.unit_is_alive(guid) {
            self.instance_set_data(MC_TYPE_SULFURON, MC_NOT_STARTED);
        }
    }

    /// `sulfuron_aggro`.
    pub(super) fn sulfuron_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(MC_TYPE_SULFURON, IN_PROGRESS);
        self.set_in_combat_with_zone(guid);
    }

    /// `sulfuron_just_died`.
    pub(super) fn sulfuron_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(MC_TYPE_SULFURON, DONE);
    }

    /// `sulfuron_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn sulfuron_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Demoralizing Shout.
        let shout_due = {
            let Some(s) = self.sulfuron_state_mut(guid) else {
                return;
            };
            if s.demoralizing_shout_timer_ms < diff_ms {
                true
            } else {
                s.demoralizing_shout_timer_ms -= diff_ms;
                false
            }
        };
        if shout_due
            && self.do_cast_spell_if_can(
                guid,
                SULFURON_SPELL_DEMORALIZINGSHOUT,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(15_000, 20_000);
            if let Some(s) = self.sulfuron_state_mut(guid) {
                s.demoralizing_shout_timer_ms = next;
            }
        }
        // Inspire: buff a random add missing it, else self.
        let inspire_due = {
            let Some(s) = self.sulfuron_state_mut(guid) else {
                return;
            };
            if s.inspire_timer_ms < diff_ms {
                true
            } else {
                s.inspire_timer_ms -= diff_ms;
                false
            }
        };
        if inspire_due {
            // `DoFindFriendlyMissingBuff(45.0, SPELL_INSPIRE)` +
            // `rand % size` pick (`boss_sulfuron_harbinger.cpp:95-110`,
            // S19b): the friendly scan rides the hostility gate + the aura
            // check; a failed add-cast returns before the self-cast.
            let me = self.unit_position(guid).unwrap_or_default();
            let mut missing: Vec<ObjectGuid> = self
                .creatures
                .iter()
                .filter(|(g, _)| {
                    **g != guid
                        && self.unit_is_alive(**g)
                        && !self.unit_hostile_to(guid, **g)
                        && !self.unit_has_aura(**g, SULFURON_SPELL_INSPIRE)
                        && self.unit_position(**g).is_some_and(|p| {
                            let dx = p.x - me.x;
                            let dy = p.y - me.y;
                            let dz = p.z - me.z;
                            dx * dx + dy * dy + dz * dz <= 45.0 * 45.0
                        })
                })
                .map(|(g, _)| *g)
                .collect();
            missing.sort_by_key(|g| g.raw());
            if !missing.is_empty() {
                let top = i32::try_from(missing.len() - 1).unwrap_or(0);
                let idx = usize::try_from(self.spell_rng().irand(0, top).max(0)).unwrap_or(0);
                if let Some(target) = missing.get(idx).copied()
                    && !self.do_cast_spell_if_can(
                        guid,
                        SULFURON_SPELL_INSPIRE,
                        CastTarget::Unit(target),
                    )
                {
                    return;
                }
            }
            // Self-cast rides `Unit(self)`: `SelfCast` pairs only with
            // caster-implicit stand-ins (S19b).
            if self.do_cast_spell_if_can(guid, SULFURON_SPELL_INSPIRE, CastTarget::Unit(guid)) {
                let next = self.rng.urand(20_000, 26_000);
                if let Some(s) = self.sulfuron_state_mut(guid) {
                    s.inspire_timer_ms = next;
                }
            }
        }
        // Knockdown.
        let knockdown_due = {
            let Some(s) = self.sulfuron_state_mut(guid) else {
                return;
            };
            if s.knockdown_timer_ms < diff_ms {
                true
            } else {
                s.knockdown_timer_ms -= diff_ms;
                false
            }
        };
        if knockdown_due
            && self.do_cast_spell_if_can(guid, SULFURON_SPELL_KNOCKDOWN, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(12_000, 15_000);
            if let Some(s) = self.sulfuron_state_mut(guid) {
                s.knockdown_timer_ms = next;
            }
        }
        // Flamespear on a random target.
        let spear_due = {
            let Some(s) = self.sulfuron_state_mut(guid) else {
                return;
            };
            if s.flamespear_timer_ms < diff_ms {
                true
            } else {
                s.flamespear_timer_ms -= diff_ms;
                false
            }
        };
        if spear_due {
            // Proven equivalent (S19b, `boss_sulfuron_harbinger.cpp:127`):
            // `SelectAttackingTarget(RANDOM, 0)` is a uniform pick over the
            // threat list; `mc_random_threat_target` is the same.
            if let Some(target) = self.mc_random_threat_target(guid) {
                if self.do_cast_spell_if_can(
                    guid,
                    SULFURON_SPELL_FLAMESPEAR,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(12_000, 16_000);
                    if let Some(s) = self.sulfuron_state_mut(guid) {
                        s.flamespear_timer_ms = next;
                    }
                }
            }
        }
        // Darkstrike.
        let darkstrike_due = {
            let Some(s) = self.sulfuron_state_mut(guid) else {
                return;
            };
            if s.darkstrike_timer_ms < diff_ms {
                true
            } else {
                s.darkstrike_timer_ms -= diff_ms;
                false
            }
        };
        if darkstrike_due
            && self.do_cast_spell_if_can(guid, SULFURON_SPELL_DARKSTRIKE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(15_000, 18_000);
            if let Some(s) = self.sulfuron_state_mut(guid) {
                s.darkstrike_timer_ms = next;
            }
        }
    }

    /// `firewalker_reset`.
    pub(super) fn firewalker_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.firewalker_state_mut(guid) {
            s.fire_blossom_casting_timer_ms = 6000;
            s.fire_blossom_preparing_timer_ms = 0;
            s.incite_flames_timer_ms = 20_000;
            s.nb_blossom = 0;
        }
    }

    /// `firewalker_aggro`.
    pub(super) fn firewalker_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `firewalker_update`.
    pub(super) fn firewalker_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Fire Blossom channel start (; count/prepare latch even
        // when the cast fails).
        let casting_due = {
            let Some(s) = self.firewalker_state_mut(guid) else {
                return;
            };
            if s.fire_blossom_casting_timer_ms < diff_ms {
                true
            } else {
                s.fire_blossom_casting_timer_ms -= diff_ms;
                false
            }
        };
        if casting_due {
            if self.do_cast_spell_if_can(
                guid,
                FIREWALKER_SPELL_FIREBLOSSOM_CASTING,
                CastTarget::SelfCast,
            ) {
                if let Some(s) = self.firewalker_state_mut(guid) {
                    s.fire_blossom_casting_timer_ms = 12_000;
                }
            }
            if let Some(s) = self.firewalker_state_mut(guid) {
                s.nb_blossom = 6;
                s.fire_blossom_preparing_timer_ms = 1000;
            }
        }
        // Incite Flames.
        let incite_due = {
            let Some(s) = self.firewalker_state_mut(guid) else {
                return;
            };
            if s.incite_flames_timer_ms < diff_ms {
                true
            } else {
                s.incite_flames_timer_ms -= diff_ms;
                false
            }
        };
        if incite_due
            && self.do_cast_spell_if_can(
                guid,
                FIREWALKER_SPELL_INCITE_FLAMES,
                CastTarget::Unit(victim),
            )
            && let Some(s) = self.firewalker_state_mut(guid)
        {
            s.incite_flames_timer_ms = 20_000;
        }
        // Fire Blossom ticks : the `0 < diff` gate fires
        // immediately and `0 - 1` wraps the u32 counter; implemented with
        // `wrapping_sub` (underflow preserved, see unresolved).
        let preparing_due = {
            let Some(s) = self.firewalker_state_mut(guid) else {
                return;
            };
            if s.fire_blossom_preparing_timer_ms < diff_ms {
                true
            } else {
                s.fire_blossom_preparing_timer_ms -= diff_ms;
                false
            }
        };
        if preparing_due {
            let blossoms = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Firewalker(s)) => Some(s.nb_blossom),
                    _ => None,
                })
                .unwrap_or(0);
            if blossoms > 0 {
                // Proven equivalent (S19b, `molten_core.cpp:96`):
                // `SelectAttackingTarget(RANDOM, 0)` is a uniform pick over the
                // threat list; `mc_random_threat_target` is the same.
                if let Some(target) = self.mc_random_threat_target(guid) {
                    self.do_cast_spell_if_can(
                        guid,
                        FIREWALKER_SPELL_FIREBLOSSOM,
                        CastTarget::Unit(target),
                    );
                }
            }
            if let Some(s) = self.firewalker_state_mut(guid) {
                s.fire_blossom_preparing_timer_ms = 1000;
                s.nb_blossom = s.nb_blossom.wrapping_sub(1);
            }
        }
    }

    /// `ancient_hound_reset`.
    pub(super) fn ancient_hound_reset(&mut self, guid: ObjectGuid) {
        let roll = self.rng.urand(0, 5);
        let debuff = match roll {
            0 => ANCIENTHOUND_SPELL_GROUND_STOMP,
            1 => ANCIENTHOUND_SPELL_ANCIENT_DREAD,
            2 => ANCIENTHOUND_SPELL_CAUTERIZING_FLAMES,
            3 => ANCIENTHOUND_SPELL_WITHERING_HEAT,
            4 => ANCIENTHOUND_SPELL_ANCIENT_DESPAIR,
            _ => ANCIENTHOUND_SPELL_ANCIENT_HYSTERIA,
        };
        let cone = self.rng.urand(4000, 7000);
        let random_debuff = self.rng.urand(12_000, 15_000);
        if let Some(s) = self.ancient_hound_state_mut(guid) {
            s.rand_debuff = debuff;
            s.cone_of_fire_timer_ms = cone;
            s.random_debuff_timer_ms = random_debuff;
            s.bite_timer_ms = 4000;
        }
        // Proven equivalent (S19b, `molten_core.cpp` ancient-hound reset):
        // `SetNoCallAssistance(true)` suppresses automatic assistance
        // calls, which this lane never generates.
    }

    /// `ancient_hound_just_died`.
    pub(super) fn ancient_hound_just_died(&mut self, guid: ObjectGuid) {
        if self.instance_get_data(MC_TYPE_MAGMADAR) == Some(DONE) {
            // 7-day respawn + save: the helper stages the delay and, the hound
            // being dead, schedules it plus the saved-row write.
            self.set_creature_respawn_time(guid, 7 * 24 * 3_600);
        }
    }

    /// `ancient_hound_update` . The
    ///-commented-out `MoveInLineOfSight` override is
    /// dead code; not implemented.
    pub(super) fn ancient_hound_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Cone of Fire: direct cast.
        let cone_due = {
            let Some(s) = self.ancient_hound_state_mut(guid) else {
                return;
            };
            if s.cone_of_fire_timer_ms < diff_ms {
                true
            } else {
                s.cone_of_fire_timer_ms -= diff_ms;
                false
            }
        };
        if cone_due {
            let _ = self.cast_spell(
                guid,
                ANCIENTHOUND_SPELL_CONE_OF_FIRE,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            let next = self.rng.urand(6000, 8000);
            if let Some(s) = self.ancient_hound_state_mut(guid) {
                s.cone_of_fire_timer_ms = next;
            }
        }
        // Random debuff.
        let debuff_due = {
            let Some(s) = self.ancient_hound_state_mut(guid) else {
                return;
            };
            if s.random_debuff_timer_ms < diff_ms {
                true
            } else {
                s.random_debuff_timer_ms -= diff_ms;
                false
            }
        };
        if debuff_due {
            let debuff = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::AncientCoreHound(s)) => Some(s.rand_debuff),
                    _ => None,
                })
                .unwrap_or(ANCIENTHOUND_SPELL_GROUND_STOMP);
            if self.do_cast_spell_if_can(guid, debuff, CastTarget::SelfCast) {
                let next = self.rng.urand(14_000, 24_000);
                if let Some(s) = self.ancient_hound_state_mut(guid) {
                    s.random_debuff_timer_ms = next;
                }
            }
        }
        // Bite when in reach (; timer only resets in reach).
        let bite_due = {
            let Some(s) = self.ancient_hound_state_mut(guid) else {
                return;
            };
            if s.bite_timer_ms < diff_ms {
                true
            } else {
                s.bite_timer_ms -= diff_ms;
                false
            }
        };
        if bite_due && self.can_reach_melee(guid, victim) {
            let _ = self.cast_spell(
                guid,
                ANCIENTHOUND_SPELL_BITE,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.ancient_hound_state_mut(guid) {
                s.bite_timer_ms = 6000;
            }
        }
        // Vicious Bite on attack-ready in reach (; attack-timer
        // internals tick globally, reach gate implemented).
        if self.can_reach_melee(guid, victim) {
            let _ = self.cast_spell(
                guid,
                ANCIENTHOUND_SPELL_VICIOUS_BITE,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `core_hound_reset` (; runs `ResurrectSelf` like
    /// the).
    pub(super) fn core_hound_reset(&mut self, guid: ObjectGuid) {
        let bite = self.rng.urand(4000, 7000);
        if let Some(s) = self.core_hound_state_mut(guid) {
            s.serrated_bite_timer_ms = bite;
            s.resurrect_timer_ms = 10_000;
        }
        self.core_hound_resurrect_self(guid);
    }

    /// `core_hound_aggro`.
    pub(super) fn core_hound_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `core_hound_resurrect_self`.
    fn core_hound_resurrect_self(&mut self, guid: ObjectGuid) {
        self.remove_auras_due_to_spell(guid, COREHOUND_SPELL_PACIFY_SELF);
        // `CastSpell(self, FULL_HEAL, true)` : direct triggered.
        let _ = self.cast_spell(
            guid,
            COREHOUND_SPELL_FULL_HEAL,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        // `RemoveFlag(UNIT_DYNAMIC_FLAGS, UNIT_DYNFLAG_DEAD)`.
        let dyn_flags = self.object_get_field(guid, offsets::UNIT_DYNAMIC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_DYNAMIC_FLAGS),
            dyn_flags & !COREHOUND_UNIT_DYNFLAG_DEAD,
        );
        self.attack_stop(guid);
        // `SetMeleeAttack(true)` / `SetCombatMovement(true)`.
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.melee_enabled = true;
            ai.combat_movement = true;
        }
        if let Some(s) = self.core_hound_state_mut(guid) {
            s.dead = false;
        }
    }

    /// `core_hound_feign_death`.
    fn core_hound_feign_death(&mut self, guid: ObjectGuid) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // `MonsterTextEmote(BCT_FAKE_DEATH)` (; DM precedent maps
        // emote texts to `do_script_text`).
        self.do_script_text(COREHOUND_SAY_FAKE_DEATH, guid, None, -1);
        // `SetHealth(1)`.
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), 1);
        self.remove_all_auras(guid);
        // `CastSpell(self, PACIFY_SELF, true)` : direct triggered.
        let _ = self.cast_spell(
            guid,
            COREHOUND_SPELL_PACIFY_SELF,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        // `GetMotionMaster->Clear` + `MoveIdle`.
        self.motion_clear(guid);
        self.creature_move_idle(guid);
        self.unit_set_byte(
            guid,
            offsets::UNIT_FIELD_BYTES_1,
            0,
            COREHOUND_STAND_STATE_DEAD,
        );
        // `SetFlag(UNIT_DYNAMIC_FLAGS, UNIT_DYNFLAG_DEAD)`.
        let dyn_flags = self.object_get_field(guid, offsets::UNIT_DYNAMIC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_DYNAMIC_FLAGS),
            dyn_flags | COREHOUND_UNIT_DYNFLAG_DEAD,
        );
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.melee_enabled = false;
            ai.combat_movement = false;
        }
        if let Some(s) = self.core_hound_state_mut(guid) {
            s.resurrect_timer_ms = 10_000;
            s.dead = true;
        }
    }

    /// `core_hound_kill_self` (`molten_core.cpp` core-hound death arm,
    /// S19b): `SetInvincibilityHpThreshold(0)` + `DealDamage(self, 1)`
    /// lands as a real self-kill, so the corpse persists for the normal
    /// respawn path (the threshold write has no seam; the hound runs
    /// unshielded).
    fn core_hound_kill_self(&mut self, guid: ObjectGuid) {
        self.kill_unit(guid, None);
    }

    /// `core_hound_damage_taken` . No dispatcher yet.
    pub(super) fn core_hound_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        let dead = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::CoreHound(s)) => Some(s.dead),
                _ => None,
            })
            .unwrap_or(true);
        // `GetHealth < uiDamage` : lethal hit while up.
        let hp = self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
        if hp < *damage && !dead {
            self.core_hound_feign_death(guid);
        }
    }

    /// `core_hound_update`.
    pub(super) fn core_hound_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Also gates on `m_pInstance` ; the map always has an
        // instance kind here, so the null check is dropped (see unresolved).
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let dead = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::CoreHound(s)) => Some(s.dead),
                _ => None,
            })
            .unwrap_or(false);
        if dead {
            // Pack resurrection check.
            let resurrect_due = {
                let Some(s) = self.core_hound_state_mut(guid) else {
                    return;
                };
                if s.resurrect_timer_ms < diff_ms {
                    true
                } else {
                    s.resurrect_timer_ms -= diff_ms;
                    false
                }
            };
            if resurrect_due {
                let me = self.unit_position(guid).unwrap_or_default();
                let mut pack_up = false;
                for (g, c) in &self.creatures {
                    if c.info.entry != MC_NPC_CORE_HOUND || *g == guid {
                        continue;
                    }
                    let p = self.unit_position(*g).unwrap_or_default();
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    if dx * dx + dy * dy > 100.0 * 100.0 {
                        continue;
                    }
                    if self.ai_in_combat(*g)
                        && self.unit_value_u32(*g, offsets::UNIT_FIELD_HEALTH) > 1
                    {
                        pack_up = true;
                        break;
                    }
                }
                if pack_up {
                    self.core_hound_resurrect_self(guid);
                    // `CF_TRIGGERED`.
                    let _ = self.cast_spell(
                        guid,
                        COREHOUND_SPELL_FIRE_NOVA_VISUAL,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                    self.do_script_text(COREHOUND_SAY_REVIVE, guid, None, -1);
                } else {
                    self.core_hound_kill_self(guid);
                }
            }
            return;
        }
        // Serrated Bite.
        let bite_due = {
            let Some(s) = self.core_hound_state_mut(guid) else {
                return;
            };
            if s.serrated_bite_timer_ms < diff_ms {
                true
            } else {
                s.serrated_bite_timer_ms -= diff_ms;
                false
            }
        };
        if bite_due
            && self.do_cast_spell_if_can(
                guid,
                COREHOUND_SPELL_SERRATED_BITE,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(4000, 7000);
            if let Some(s) = self.core_hound_state_mut(guid) {
                s.serrated_bite_timer_ms = next;
            }
        }
    }

    /// `firelord_reset`.
    pub(super) fn firelord_reset(&mut self, guid: ObjectGuid) {
        let lava_spawn = self.rng.urand(7500, 12_500);
        let soul_burn = self.rng.urand(4000, 6000);
        if let Some(s) = self.firelord_state_mut(guid) {
            s.summon_lava_spawn_timer_ms = lava_spawn;
            s.soul_burn_timer_ms = soul_burn;
        }
    }

    /// `firelord_aggro`.
    pub(super) fn firelord_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // `CF_TRIGGERED | CF_AURA_NOT_PRESENT`.
        if !self
            .aura_holders(guid)
            .iter()
            .any(|h| h.spell_id == FIRELORD_SPELL_INCINERATE_AURA)
        {
            let _ = self.cast_spell(
                guid,
                FIRELORD_SPELL_INCINERATE_AURA,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `firelord_just_summoned`.
    pub(super) fn firelord_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        // Proven equivalent (S19b, `molten_core.cpp:431`):
        // `SelectAttackingTarget(RANDOM, 0)` is a uniform pick over the
        // threat list; `mc_random_threat_target` is the same.
        if let Some(target) = self.mc_random_threat_target(guid) {
            self.attack_start(created, target);
        }
    }

    /// `firelord_update`.
    pub(super) fn firelord_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Summon Lava Spawn.
        let lava_due = {
            let Some(s) = self.firelord_state_mut(guid) else {
                return;
            };
            if s.summon_lava_spawn_timer_ms < diff_ms {
                true
            } else {
                s.summon_lava_spawn_timer_ms -= diff_ms;
                false
            }
        };
        if lava_due
            && self.do_cast_spell_if_can(guid, FIRELORD_SPELL_LAVASPAWN, CastTarget::SelfCast)
        {
            let next = self.rng.urand(15_000, 20_000);
            if let Some(s) = self.firelord_state_mut(guid) {
                s.summon_lava_spawn_timer_ms = next;
            }
        }
        // Soul Burn on a random player (; `CF_TRIGGERED`).
        let burn_due = {
            let Some(s) = self.firelord_state_mut(guid) else {
                return;
            };
            if s.soul_burn_timer_ms < diff_ms {
                true
            } else {
                s.soul_burn_timer_ms -= diff_ms;
                false
            }
        };
        if burn_due {
            // `SelectAttackingTarget(RANDOM, 0, nullptr,
            // SELECT_FLAG_PLAYER)`.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x002) {
                if self.cast_spell(
                    guid,
                    FIRELORD_SPELL_SOULBURN,
                    CastTarget::Unit(target),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                ) == CastOutcome::Started
                {
                    let next = self.rng.urand(3000, 4000);
                    if let Some(s) = self.firelord_state_mut(guid) {
                        s.soul_burn_timer_ms = next;
                    }
                }
            }
        }
    }

    /// `lava_surger_reset`.
    pub(super) fn lava_surger_reset(&mut self, guid: ObjectGuid) {
        let surge = self.rng.urand(1000, 2000);
        if let Some(s) = self.lava_surger_state_mut(guid) {
            s.surge_timer_ms = surge;
        }
    }

    /// `lava_surger_just_died`.
    pub(super) fn lava_surger_just_died(&mut self, guid: ObjectGuid) {
        if self.instance_get_data(MC_TYPE_GARR) == Some(DONE) {
            // 7-day respawn + save: staged plus scheduled, like the hound arm above.
            self.set_creature_respawn_time(guid, 7 * 24 * 3_600);
        }
    }

    /// `lava_surger_update`.
    pub(super) fn lava_surger_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Banished (stun-aura) surgers skip their cooldowns :
        // interim is the stunned unit state, see unresolved.
        if self
            .unit_base_mut(guid)
            .is_some_and(|u| u.has_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED))
        {
            return;
        }
        // Surge the farthest player in range.
        let surge_due = {
            let Some(s) = self.lava_surger_state_mut(guid) else {
                return;
            };
            if s.surge_timer_ms < diff_ms {
                true
            } else {
                s.surge_timer_ms -= diff_ms;
                false
            }
        };
        if surge_due {
            // Targets `SelectAttackingTarget(FARTHEST, 0,
            // SPELL_SURGE, SELECT_FLAG_PLAYER |
            // SELECT_FLAG_IN_LOS)` : only surges
            // past 7yd.
            if let Some(target) = self.select_attacking_target_for_spell(
                guid,
                4,
                0,
                Some(LAVASURGER_SPELL_SURGE),
                0x002 | 0x001,
            ) {
                let me = self.unit_position(guid).unwrap_or_default();
                let tp = self.unit_position(target).unwrap_or_default();
                let dx = tp.x - me.x;
                let dy = tp.y - me.y;
                if dx * dx + dy * dy > 7.0 * 7.0
                    && self.do_cast_spell_if_can(
                        guid,
                        LAVASURGER_SPELL_SURGE,
                        CastTarget::Unit(target),
                    )
                {
                    let next = self.rng.urand(5000, 6000);
                    if let Some(s) = self.lava_surger_state_mut(guid) {
                        s.surge_timer_ms = next;
                    }
                }
            }
        }
    }
}
