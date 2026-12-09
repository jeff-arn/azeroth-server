//! Blackrock Depths creature scripts (arena, city, tomb of seven).
//!
//! Lane `cai_brd`: per-script consts + state (21 `*Ai` structs) and the
//! `Map` bodies for the BRD creature scripts. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*`
//! arms) stays in the parent `content` module and routes here.
//!
//! Covers the Blackrock Depths arena, city and tomb-of-seven scripts (census
//! below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_brd (consts + state) =====
// cai_brd: Blackrock Depths creature AI.
// Integration landed: `CreatureScriptAi` variants + `for_script` arms +
// local `*_state_mut` accessors + `creature_script_*` dispatcher arms all
// present (parent routes here; NOTE-1 retained for remaining lanes).
//
// Per script {script_name, variant, state struct, hooks}:
// - npc_theldren -> Theldren, TheldrenAi, reset/update.
// - npc_va_jashni -> VaJashni, VaJashniAi, reset/update.
// - npc_korv -> Korv, KorvAi, reset/update.
// - npc_lefty -> Lefty, LeftyAi, reset/update.
// - npc_snokh_blackspine -> SnokhBlackspine, SnokhBlackspineAi, reset/update.
// - npc_volida -> Volida, VolidaAi, reset/update.
// - npc_malgen_longspear -> MalgenLongspear, MalgenLongspearAi, reset/aggro(EnterCombat)/enter_evade/update.
// - mob_phalanx -> Phalanx, PhalanxAi, reset/movement_inform/update + phalanx_activate helper.
// - npc_mistress_nagmara -> MistressNagmara, MistressNagmaraAi, reset/update + nagmara_do_potion_of_love helper.
// - npc_watchman_doomgrip -> WatchmanDoomgrip, WatchmanDoomgripAi, reset/aggro/just_died/update.
// - npc_golem_lord_argelmach -> GolemLordArgelmach, GolemLordArgelmachAi, reset/aggro/just_died/update.
// - boss_plugger_spazzring -> PluggerSpazzring, PluggerSpazzringAi, reset/aggro/just_died/spell_hit(NODISP)/update + warn/attack_thief helpers.
// - boss_anubshiah -> Anubshiah, AnubshiahAi, reset/update.
// - boss_emperor_dagran_thaurissan -> EmperorThaurissan, EmperorThaurissanAi, reset/aggro/just_died/killed_unit/update (boss_emperor_*.).
// - boss_moira_bronzebeard -> MoiraBronzebeard, MoiraBronzebeardAi, reset/update.
// - boss_general_angerforge -> GeneralAngerforge, GeneralAngerforgeAi, reset/just_summoned/update.
// - boss_gorosh_the_dervish -> GoroshTheDervish, GoroshTheDervishAi, reset/update.
// - boss_grizzle -> Grizzle, GrizzleAi, reset/update.
// - boss_high_interrogator_gerstahn -> HighInterrogatorGerstahn, HighInterrogatorGerstahnAi, reset/update.
// - boss_magmus -> Magmus, MagmusAi, reset/aggro/just_died/update.
// - boss_doomrel -> Doomrel, DoomrelAi, reset/just_reached_home(NODISP)/just_died/just_summoned/update + dwarf_for_phase/call_to_fight helpers.
//
// Reused from content.rs (NOT redefined): IN_PROGRESS, DONE, BRD_TYPE_ROCKNOT,
// BRD_TYPE_TOMB_OF_SEVEN, BRD_TYPE_IRON_HALL, BRD_TYPE_DOOMGRIP, BRD_TYPE_PLUGGER,
// BRD_TYPE_PATROL, BRD_TYPE_NAGMARA, BRD_DATA_EMPEROR, BRD_DATA_PRINCESS,
// BRD_DATA_PHALANX, BRD_DATA_HATEREL, BRD_DATA_ANGERREL, BRD_DATA_VILEREL,
// BRD_DATA_GLOOMREL, BRD_DATA_SEETHREL, BRD_DATA_DOOMREL, BRD_DATA_DOPEREL,
// BRD_DATA_ROCKNOT, BRD_EVENT_BAR_PATRONS, BRD_PATRON_HOSTILE,
// BRD_FACTION_DARK_IRON (54, = tomb `FACTION_HOSTILE`), BRD_NPC_ANVILRAGE_MEDIC
// (8894), BRD_AURA_ROCKNOT_NAGMARA (15064, = nagmara `SPELL_NAGMARA_ROCKNOT`),
// BRD_NOT_STARTED, BRD_FAIL, BRD_SPECIAL.

// ---- enum (lines 19-51) ----

const THELDREN_SPELL_MORTAL_STRIKE: u32 = 17_547;
const THELDREN_SPELL_CHARGE: u32 = 22_911;
const THELDREN_SPELL_INTIMIDATING_SHOUT: u32 = 19_134;
const VAJASHNI_SPELL_FLASH_HEAL: u32 = 17_138;
const VAJASHNI_SPELL_SHIELD: u32 = 20_697;
const VAJASHNI_SPELL_RENEW: u32 = 23_895;
const KORV_SPELL_FROST_SHOCK: u32 = 21_401;
const KORV_SPELL_EARTHBIND_TOTEM: u32 = 15_786;
const KORV_SPELL_FIRENOVA_TOTEM: u32 = 11_314;
const LEFTY_SPELL_FIVE_FAT_FINGERS: u32 = 27_673;
const SNOKH_SPELL_PYROBLAST: u32 = 17_273;
const SNOKH_SPELL_SCORCH: u32 = 13_878;
const SNOKH_SPELL_FLAMESTRIKE: u32 = 18_399;
const SNOKH_SPELL_POLYMORPH: u32 = 13_323;
const VOLIDA_SPELL_BLIZZARD: u32 = 27_618;
const VOLIDA_SPELL_CONEOFCOLD: u32 = 12_557;
const MALGEN_SPELL_AIMED_SHOT: u32 = 20_902;
const MALGEN_SPELL_MULTI_SHOT: u32 = 20_735;
const MALGEN_SPELL_FEIGN_DEATH: u32 = 5384;
const MALGEN_SPELL_FROST_TRAP: u32 = 13_809;
// `SPELL_MALGEN_LONGSPEAR_PET`: / `SPELL_MALGEN_LONGSPEAR_SHOOT`
// (6660): never cast; dropped (oracle-dead, S19e D7).
const MALGEN_NPC_GNASHJAW: u32 = 16_095;
/// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT`.
const MALGEN_TEMPSUMMON_TIMED_OOC: u32 = 4;

// ---- CreatureAI consts ----

// `mob_phalanx` enum.
const PHALANX_SPELL_THUNDERCLAP: u32 = 15_588;
const PHALANX_SPELL_FIREBALLVOLLEY: u32 = 15_285;
const PHALANX_SPELL_MIGHTYBLOW: u32 = 14_099;
const PHALANX_YELL_AGGRO: i32 = 5300;
/// `MOVE_PATHFINDING` ; same bit as
/// `RFD_MOVE_PATHFINDING`, restated per-script.
const PHALANX_MOVE_PATHFINDING: u32 = 0x001;

// `npc_mistress_nagmara` enum ; gossip/quest ids are
// handler-owned (census only).
const NAGMARA_SPELL_POTION_LOVE: u32 = 14_928;
const NAGMARA_SAY_1: i32 = 5000;
const NAGMARA_SAY_2: i32 = 5001;
const NAGMARA_TEXTEMOTE: i32 = 5002;
const NAGMARA_TEXTEMOTE_ROCKNOT: i32 = 5003;
// `UNIT_NPC_FLAG_GOSSIP` / `UNIT_NPC_FLAG_QUESTGIVER`
// ; read-modify-write through `UNIT_NPC_FLAGS`.
const NAGMARA_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
const NAGMARA_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;

// `npc_watchman_doomgrip` defines.
const DOOMGRIP_SPELL_HEALING_POTION: u32 = 15_504;
const DOOMGRIP_SPELL_SUNDER_ARMOR: u32 = 11_971;
const DOOMGRIP_NPC_WARBRINGER_CONSTRUCT: u32 = 8905;
/// Hardcoded aura cleared from golems on aggro.
const DOOMGRIP_AURA_GOLEM_STUN: u32 = 10_255;
// `UNIT_FLAG_NOT_SELECTABLE` / `UNIT_FLAG_SPAWNING` /
// `UNIT_FLAG_IMMUNE_TO_NPC` ; read-modify-write
// through `UNIT_FIELD_FLAGS`.
const DOOMGRIP_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const DOOMGRIP_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const DOOMGRIP_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;

// `npc_golem_lord_argelmach` defines.
const ARGELMACH_SPELL_LIGHTNING_SHIELD: u32 = 15_507;
const ARGELMACH_SPELL_CHAIN_LIGHTNING: u32 = 15_305;
const ARGELMACH_SPELL_SHOCK: u32 = 15_605;

// `boss_plugger_spazzring` enum.
const PLUGGER_SPELL_BANISH: u32 = 8994;
const PLUGGER_SPELL_CURSE_OF_TONGUES: u32 = 13_338;
const PLUGGER_SPELL_DEMON_ARMOR: u32 = 13_787;
const PLUGGER_SPELL_IMMOLATE: u32 = 12_742;
const PLUGGER_SPELL_SHADOW_BOLT: u32 = 12_739;
const PLUGGER_SPELL_PICKPOCKET: u32 = 921;
const PLUGGER_SAY_OOC_1: i32 = 5310;
const PLUGGER_SAY_OOC_2: i32 = 5308;
const PLUGGER_SAY_OOC_3: i32 = 5307;
const PLUGGER_SAY_OOC_4: i32 = 5309;
const PLUGGER_YELL_STOLEN_1: i32 = 5054;
const PLUGGER_YELL_STOLEN_2: i32 = 5053;
const PLUGGER_YELL_STOLEN_3: i32 = 5055;
const PLUGGER_YELL_AGGRO_1: i32 = 5060;
const PLUGGER_YELL_AGGRO_2: i32 = 5267;
const PLUGGER_YELL_PICKPOCKETED: i32 = 5266;
/// `aRandomSays`.
const PLUGGER_RANDOM_SAYS: [i32; 4] = [
    PLUGGER_SAY_OOC_1,
    PLUGGER_SAY_OOC_2,
    PLUGGER_SAY_OOC_3,
    PLUGGER_SAY_OOC_4,
];
/// `aRandomYells`.
const PLUGGER_RANDOM_YELLS: [i32; 3] = [
    PLUGGER_YELL_STOLEN_1,
    PLUGGER_YELL_STOLEN_2,
    PLUGGER_YELL_STOLEN_3,
];

// ---- per-boss consts ----

// `boss_anubshiah` defines:
const ANUBSHIAH_SPELL_SHADOWBOLT: u32 = 15_472;
const ANUBSHIAH_SPELL_CURSE_OF_TONGUES: u32 = 15_470;
const ANUBSHIAH_SPELL_CURSE_OF_WEAKNESS: u32 = 12_493;
const ANUBSHIAH_SPELL_DEMON_ARMOR: u32 = 13_787;
const ANUBSHIAH_SPELL_ENVELOPING_WEB: u32 = 15_471;

// `eEmperor`.
const EMPEROR_FACTION_FRIENDLY: u32 = 35;
const EMPEROR_SAY_AGGRO: i32 = 5457;
const EMPEROR_SAY_SLAY: i32 = 5431;
const EMPEROR_EMOTE_SHAKEN: i32 = 5429;
const EMPEROR_SPELL_HAND_OF_THAURISSAN: u32 = 17_492;
const EMPEROR_SPELL_AVATAR_OF_FLAME: u32 = 15_636;
// `SPELL_IRONFOE`:: block commented out; dropped.

// `ePrincess` used by `boss_moira_bronzebeardAI` ;
// `SPELL_RENEW`: / `SPELL_SHIELD`: / `SPELL_SHADOW_BOLT`
// (15537) are never cast; dropped.
const MOIRA_SPELL_HEAL: u32 = 15_586;
const MOIRA_SPELL_MINDBLAST: u32 = 15_587;
const MOIRA_SPELL_SHADOWWORDPAIN: u32 = 15_654;
const MOIRA_SPELL_SMITE: u32 = 10_934;

// `boss_general_angerforge` enum ; medic entry reuses
// `BRD_NPC_ANVILRAGE_MEDIC`.
const ANGERFORGE_EMOTE_ALARM: i32 = 5286;
const ANGERFORGE_SPELL_SUNDER_ARMOR: u32 = 15_572;
const ANGERFORGE_NPC_ANVILRAGE_RESERVIST: u32 = 8901;
const ANGERFORGE_ADD_COUNT: usize = 10;
/// `TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN`.
const ANGERFORGE_TEMPSUMMON_TIMED_OR_CORPSE: u32 = 2;

// `boss_gorosh_the_dervish` defines.
const GOROSH_SPELL_WHIRLWIND: u32 = 15_589;
const GOROSH_SPELL_MORTAL_STRIKE: u32 = 15_708;
const GOROSH_SPELL_BLOODLUST: u32 = 21_049;

// `boss_grizzle` defines.
const GRIZZLE_EMOTE_FRENZY: i32 = 7797;
const GRIZZLE_SPELL_GROUNDTREMOR: u32 = 6524;
const GRIZZLE_SPELL_FRENZY: u32 = 8269;

// `boss_high_interrogator_gerstahn` enum.
const GERSTAHN_SPELL_SHADOWWORDPAIN: u32 = 14_032;
const GERSTAHN_SPELL_MANABURN: u32 = 14_033;
const GERSTAHN_SPELL_PSYCHICSCREAM: u32 = 13_704;
const GERSTAHN_SPELL_SHADOWSHIELD: u32 = 12_040;

// `boss_magmus` enum.
const MAGMUS_SPELL_FIERYBURST: u32 = 13_900;
const MAGMUS_SPELL_WARSTOMP: u32 = 24_375;

// `boss_doomrel` enum ; `FACTION_HOSTILE`: reuses
// `BRD_FACTION_DARK_IRON`.
const DOOMREL_FACTION_NEUTRAL: u32 = 734;
const DOOMREL_SPELL_SHADOWBOLTVOLLEY: u32 = 15_245;
const DOOMREL_SPELL_IMMOLATE: u32 = 12_742;
const DOOMREL_SPELL_CURSE_OF_WEAKNESS: u32 = 12_493;
const DOOMREL_SPELL_DEMON_ARMOR: u32 = 13_787;
const DOOMREL_SPELL_SUMMON_VOIDWALKERS: u32 = 15_092;
const DOOMREL_MAX_DWARF: u8 = 7;
// `UNIT_FLAG_IMMUNE_TO_PLAYER` ;
// read-modify-write through `UNIT_FIELD_FLAGS`.
const DOOMREL_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;

/// One `sSpawnLocation` row.
#[allow(clippy::approx_constant)]
struct AngerforgeSpawn {
    entry: u32,
    x: f32,
    y: f32,
    z: f32,
    o: f32,
}

/// `m_aAddspawnLocs`.
const ANGERFORGE_ADD_SPAWNS: [AngerforgeSpawn; ANGERFORGE_ADD_COUNT] = [
    AngerforgeSpawn {
        entry: ANGERFORGE_NPC_ANVILRAGE_RESERVIST,
        x: 716.816_8,
        y: 23.034_71,
        z: -45.344_14,
        o: 3.159_046,
    },
    AngerforgeSpawn {
        entry: ANGERFORGE_NPC_ANVILRAGE_RESERVIST,
        x: 719.819_5,
        y: 25.442_5,
        z: -45.328_54,
        o: 3.193_953,
    },
    AngerforgeSpawn {
        entry: ANGERFORGE_NPC_ANVILRAGE_RESERVIST,
        x: 720.068_3,
        y: 22.937_52,
        z: -45.341_4,
        o: 3.159_046,
    },
    AngerforgeSpawn {
        entry: ANGERFORGE_NPC_ANVILRAGE_RESERVIST,
        x: 719.929_9,
        y: 19.804_74,
        z: -45.358_73,
        o: 3.106_686,
    },
    AngerforgeSpawn {
        entry: ANGERFORGE_NPC_ANVILRAGE_RESERVIST,
        x: 724.481_9,
        y: 25.275_36,
        z: -45.316_46,
        o: 3.193_953,
    },
    AngerforgeSpawn {
        entry: ANGERFORGE_NPC_ANVILRAGE_RESERVIST,
        x: 724.495_8,
        y: 22.621_63,
        z: -45.327_86,
        o: 3.159_046,
    },
    AngerforgeSpawn {
        entry: ANGERFORGE_NPC_ANVILRAGE_RESERVIST,
        x: 724.705_6,
        y: 19.891_14,
        z: -45.338_29,
        o: 3.124_139,
    },
    AngerforgeSpawn {
        entry: ANGERFORGE_NPC_ANVILRAGE_RESERVIST,
        x: 728.701,
        y: 18.927_65,
        z: -46.002_28,
        o: 3.106_686,
    },
    AngerforgeSpawn {
        entry: BRD_NPC_ANVILRAGE_MEDIC,
        x: 728.546_4,
        y: 21.528_42,
        z: -45.892_6,
        #[allow(clippy::approx_constant)] // Literal
        o: 3.141_593,
    },
    AngerforgeSpawn {
        entry: BRD_NPC_ANVILRAGE_MEDIC,
        x: 728.647_8,
        y: 24.580_55,
        z: -45.947_35,
        o: 3.176_499,
    },
];

// ---- state structs (member order) ----

/// `TheldrenAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct TheldrenAi {
    intercept_timer_ms: u32,
    mortal_strike_timer_ms: u32,
    fear_timer_ms: u32,
}

impl TheldrenAi {
    pub(super) fn new() -> Self {
        Self {
            intercept_timer_ms: 10_000,
            mortal_strike_timer_ms: 10_000,
            fear_timer_ms: 30_000,
        }
    }
}

/// `VaJashniAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct VaJashniAi {
    flash_heal_timer_ms: u32,
    shield_timer_ms: u32,
    renew_timer_ms: u32,
}

impl VaJashniAi {
    pub(super) fn new() -> Self {
        Self {
            flash_heal_timer_ms: 10_000,
            shield_timer_ms: 20_000,
            renew_timer_ms: 30_000,
        }
    }
}

/// `KorvAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct KorvAi {
    frost_shock_timer_ms: u32,
    earthbind_timer_ms: u32,
    fire_nova_timer_ms: u32,
}

impl KorvAi {
    pub(super) fn new() -> Self {
        Self {
            frost_shock_timer_ms: 10_000,
            earthbind_timer_ms: 20_000,
            fire_nova_timer_ms: 20_000,
        }
    }
}

/// `LeftyAi` state.
pub(crate) struct LeftyAi {
    five_finger_timer_ms: u32,
}

impl LeftyAi {
    pub(super) fn new() -> Self {
        Self {
            five_finger_timer_ms: 2000,
        }
    }
}

/// `SnokhBlackspineAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct SnokhBlackspineAi {
    pyroblast_timer_ms: u32,
    scorch_timer_ms: u32,
    flamestrike_timer_ms: u32,
    polymorph_timer_ms: u32,
}

impl SnokhBlackspineAi {
    pub(super) fn new() -> Self {
        Self {
            pyroblast_timer_ms: 15_000,
            scorch_timer_ms: 4000,
            flamestrike_timer_ms: 20_000,
            polymorph_timer_ms: 30_000,
        }
    }
}

/// `VolidaAi` state.
pub(crate) struct VolidaAi {
    blizzard_timer_ms: u32,
    cone_of_cold_timer_ms: u32,
}

impl VolidaAi {
    pub(super) fn new() -> Self {
        Self {
            blizzard_timer_ms: 4000,
            cone_of_cold_timer_ms: 20_000,
        }
    }
}

/// `MalgenLongspearAi` state.
pub(crate) struct MalgenLongspearAi {
    aimed_shot_timer_ms: u32,
    multi_shot_timer_ms: u32,
    feign_death_timer_ms: u32,
    frost_trap_timer_ms: u32,
    is_feigned: bool,
    pet: ObjectGuid,
}

impl MalgenLongspearAi {
    pub(super) fn new() -> Self {
        Self {
            aimed_shot_timer_ms: 8000,
            multi_shot_timer_ms: 15_000,
            feign_death_timer_ms: 10_000,
            frost_trap_timer_ms: 0,
            is_feigned: false,
            pet: ObjectGuid::EMPTY,
        }
    }
}

/// `PhalanxAi` state.
pub(crate) struct PhalanxAi {
    thunder_clap_timer_ms: u32,
    fireball_volley_timer_ms: u32,
    mighty_blow_timer_ms: u32,
    call_patrol_timer_ms: u32,
    keep_door_orientation: f32,
    activated: bool,
}

impl PhalanxAi {
    pub(super) fn new() -> Self {
        Self {
            thunder_clap_timer_ms: 12_000,
            fireball_volley_timer_ms: 0,
            mighty_blow_timer_ms: 15_000,
            call_patrol_timer_ms: 0,
            keep_door_orientation: 2.060_59,
            activated: false,
        }
    }
}

/// `MistressNagmaraAi` state (`pRocknot` as guid; phase/timer
/// per `Reset`).
pub(crate) struct MistressNagmaraAi {
    phase: u8,
    phase_timer_ms: u32,
    rocknot: ObjectGuid,
}

impl MistressNagmaraAi {
    pub(super) fn new() -> Self {
        Self {
            phase: 0,
            phase_timer_ms: 0,
            rocknot: ObjectGuid::EMPTY,
        }
    }
}

/// `WatchmanDoomgripAi` state.
pub(crate) struct WatchmanDoomgripAi {
    healing_potion_timer_ms: u32,
    sunder_armor_timer_ms: u32,
}

impl WatchmanDoomgripAi {
    pub(super) fn new() -> Self {
        Self {
            healing_potion_timer_ms: 0,
            sunder_armor_timer_ms: 1000,
        }
    }
}

/// `GolemLordArgelmachAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct GolemLordArgelmachAi {
    lightning_shield_timer_ms: u32,
    chain_lightning_timer_ms: u32,
    shock_timer_ms: u32,
}

impl GolemLordArgelmachAi {
    pub(super) fn new() -> Self {
        Self {
            lightning_shield_timer_ms: 0,
            chain_lightning_timer_ms: 5000,
            shock_timer_ms: 2000,
        }
    }
}

/// `PluggerSpazzringAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct PluggerSpazzringAi {
    ooc_say_timer_ms: u32,
    demon_armor_timer_ms: u32,
    banish_timer_ms: u32,
    immolate_timer_ms: u32,
    shadow_bolt_timer_ms: u32,
    curse_of_tongues_timer_ms: u32,
    pickpocket_timer_ms: u32,
}

impl PluggerSpazzringAi {
    pub(super) fn new() -> Self {
        Self {
            ooc_say_timer_ms: 10_000,
            demon_armor_timer_ms: 1000,
            banish_timer_ms: 0,
            immolate_timer_ms: 0,
            shadow_bolt_timer_ms: 0,
            curse_of_tongues_timer_ms: 0,
            pickpocket_timer_ms: 0,
        }
    }
}

/// `AnubshiahAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct AnubshiahAi {
    shadow_bolt_timer_ms: u32,
    curse_of_tongues_timer_ms: u32,
    curse_of_weakness_timer_ms: u32,
    demon_armor_timer_ms: u32,
    enveloping_web_timer_ms: u32,
}

impl AnubshiahAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_bolt_timer_ms: 7000,
            curse_of_tongues_timer_ms: 24_000,
            curse_of_weakness_timer_ms: 12_000,
            demon_armor_timer_ms: 3000,
            enveloping_web_timer_ms: 16_000,
        }
    }
}

/// `EmperorThaurissanAi` state (hand timer rolled
/// in `Reset`). No `ironfoe` field: the block is
/// commented out , so no method reads it (dropped).
#[allow(clippy::struct_field_names)]
pub(crate) struct EmperorThaurissanAi {
    hand_of_thaurissan_timer_ms: u32,
    avatar_of_flame_timer_ms: u32,
    call_for_help_timer_ms: u32,
}

impl EmperorThaurissanAi {
    pub(super) fn new() -> Self {
        Self {
            hand_of_thaurissan_timer_ms: 0, // rolled by `emperor_thaurissan_reset`
            avatar_of_flame_timer_ms: 18_000,
            call_for_help_timer_ms: 8000,
        }
    }
}

/// `MoiraBronzebeardAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct MoiraBronzebeardAi {
    heal_timer_ms: u32,
    mind_blast_timer_ms: u32,
    shadow_word_pain_timer_ms: u32,
    smite_timer_ms: u32,
}

impl MoiraBronzebeardAi {
    pub(super) fn new() -> Self {
        Self {
            heal_timer_ms: 12_000,
            mind_blast_timer_ms: 16_000,
            shadow_word_pain_timer_ms: 2000,
            smite_timer_ms: 8000,
        }
    }
}

/// `GeneralAngerforgeAi` state (sunder timer rolled in
/// `Reset`).
pub(crate) struct GeneralAngerforgeAi {
    sunder_armor_timer_ms: u32,
    alarm_timer_ms: u32,
}

impl GeneralAngerforgeAi {
    pub(super) fn new() -> Self {
        Self {
            sunder_armor_timer_ms: 0, // rolled by `general_angerforge_reset`
            alarm_timer_ms: 0,
        }
    }
}

/// `GoroshTheDervishAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct GoroshTheDervishAi {
    whirlwind_timer_ms: u32,
    mortal_strike_timer_ms: u32,
    bloodlust_timer_ms: u32,
}

impl GoroshTheDervishAi {
    pub(super) fn new() -> Self {
        Self {
            whirlwind_timer_ms: 12_000,
            mortal_strike_timer_ms: 22_000,
            bloodlust_timer_ms: 0,
        }
    }
}

/// `GrizzleAi` state.
pub(crate) struct GrizzleAi {
    ground_tremor_timer_ms: u32,
    frenzy_timer_ms: u32,
}

impl GrizzleAi {
    pub(super) fn new() -> Self {
        Self {
            ground_tremor_timer_ms: 12_000,
            frenzy_timer_ms: 0,
        }
    }
}

/// `HighInterrogatorGerstahnAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct HighInterrogatorGerstahnAi {
    shadow_word_pain_timer_ms: u32,
    mana_burn_timer_ms: u32,
    psychic_scream_timer_ms: u32,
    shadow_shield_timer_ms: u32,
}

impl HighInterrogatorGerstahnAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_word_pain_timer_ms: 4000,
            mana_burn_timer_ms: 14_000,
            psychic_scream_timer_ms: 32_000,
            shadow_shield_timer_ms: 8000,
        }
    }
}

/// `MagmusAi` state.
pub(crate) struct MagmusAi {
    fiery_burst_timer_ms: u32,
    war_stomp_timer_ms: u32,
    engaged: bool,
}

impl MagmusAi {
    pub(super) fn new() -> Self {
        Self {
            fiery_burst_timer_ms: 5000,
            war_stomp_timer_ms: 0,
            engaged: false,
        }
    }
}

/// `DoomrelAi` state.
pub(crate) struct DoomrelAi {
    shadow_volley_timer_ms: u32,
    immolate_timer_ms: u32,
    curse_of_weakness_timer_ms: u32,
    demon_armor_timer_ms: u32,
    call_to_fight_timer_ms: u32,
    wipe_check_timer_ms: u32,
    dwarf_round: u8,
    has_summoned: bool,
}

impl DoomrelAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_volley_timer_ms: 10_000,
            immolate_timer_ms: 18_000,
            curse_of_weakness_timer_ms: 5000,
            demon_armor_timer_ms: 16_000,
            call_to_fight_timer_ms: 0,
            wipe_check_timer_ms: 25_000,
            dwarf_round: 0,
            has_summoned: false,
        }
    }
}

// ---- `impl Map`: one `impl Map` block, accessors + hooks ----

impl Map {
    fn theldren_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TheldrenAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Theldren(s)) => Some(s),
            _ => None,
        })
    }

    fn va_jashni_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VaJashniAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::VaJashni(s)) => Some(s),
            _ => None,
        })
    }

    fn korv_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KorvAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Korv(s)) => Some(s),
            _ => None,
        })
    }

    fn lefty_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut LeftyAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Lefty(s)) => Some(s),
            _ => None,
        })
    }

    fn snokh_blackspine_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SnokhBlackspineAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SnokhBlackspine(s)) => Some(s),
            _ => None,
        })
    }

    fn volida_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VolidaAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Volida(s)) => Some(s),
            _ => None,
        })
    }

    fn malgen_longspear_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MalgenLongspearAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::MalgenLongspear(s)) => Some(s),
            _ => None,
        })
    }

    fn phalanx_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PhalanxAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Phalanx(s)) => Some(s),
            _ => None,
        })
    }

    fn mistress_nagmara_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MistressNagmaraAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::MistressNagmara(s)) => Some(s),
            _ => None,
        })
    }

    fn watchman_doomgrip_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut WatchmanDoomgripAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::WatchmanDoomgrip(s)) => Some(s),
            _ => None,
        })
    }

    fn golem_lord_argelmach_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut GolemLordArgelmachAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::GolemLordArgelmach(s)) => Some(s),
            _ => None,
        })
    }

    fn plugger_spazzring_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PluggerSpazzringAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::PluggerSpazzring(s)) => Some(s),
            _ => None,
        })
    }

    fn anubshiah_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AnubshiahAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Anubshiah(s)) => Some(s),
            _ => None,
        })
    }

    fn emperor_thaurissan_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut EmperorThaurissanAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::EmperorThaurissan(s)) => Some(s),
            _ => None,
        })
    }

    fn moira_bronzebeard_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MoiraBronzebeardAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::MoiraBronzebeard(s)) => Some(s),
            _ => None,
        })
    }

    fn general_angerforge_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut GeneralAngerforgeAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::GeneralAngerforge(s)) => Some(s),
            _ => None,
        })
    }

    fn gorosh_the_dervish_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut GoroshTheDervishAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::GoroshTheDervish(s)) => Some(s),
            _ => None,
        })
    }

    fn grizzle_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GrizzleAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Grizzle(s)) => Some(s),
            _ => None,
        })
    }

    fn gerstahn_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HighInterrogatorGerstahnAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::HighInterrogatorGerstahn(s)) => Some(s),
            _ => None,
        })
    }

    fn magmus_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MagmusAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Magmus(s)) => Some(s),
            _ => None,
        })
    }

    fn doomrel_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DoomrelAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Doomrel(s)) => Some(s),
            _ => None,
        })
    }

    /// `theldren_reset`.
    pub(super) fn theldren_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.theldren_state_mut(guid) {
            s.intercept_timer_ms = 10_000;
            s.mortal_strike_timer_ms = 10_000;
            s.fear_timer_ms = 30_000;
        }
    }

    /// `theldren_update`.
    pub(super) fn theldren_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let intercept_due = {
            let Some(s) = self.theldren_state_mut(guid) else {
                return;
            };
            if s.intercept_timer_ms < diff_ms {
                true
            } else {
                s.intercept_timer_ms -= diff_ms;
                false
            }
        };
        if intercept_due {
            // Intercept target (`arena_challenge_ai.cpp:75`):
            // nearest hostile player at least 8.0 away.
            let target = self.player_at_minimum_range(guid, 8.0);
            if let Some(target) = target {
                if self.do_cast_spell_if_can(guid, THELDREN_SPELL_CHARGE, CastTarget::Unit(target))
                {
                    let next = self.rng.urand(20_000, 30_000);
                    if let Some(s) = self.theldren_state_mut(guid) {
                        s.intercept_timer_ms = next;
                    }
                }
            }
        }
        let mortal_due = {
            let Some(s) = self.theldren_state_mut(guid) else {
                return;
            };
            if s.mortal_strike_timer_ms < diff_ms {
                true
            } else {
                s.mortal_strike_timer_ms -= diff_ms;
                false
            }
        };
        if mortal_due
            && self.do_cast_spell_if_can(
                guid,
                THELDREN_SPELL_MORTAL_STRIKE,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(8000, 15_000);
            if let Some(s) = self.theldren_state_mut(guid) {
                s.mortal_strike_timer_ms = next;
            }
        }
        let fear_due = {
            let Some(s) = self.theldren_state_mut(guid) else {
                return;
            };
            if s.fear_timer_ms < diff_ms {
                true
            } else {
                s.fear_timer_ms -= diff_ms;
                false
            }
        };
        if fear_due
            && self.do_cast_spell_if_can(
                guid,
                THELDREN_SPELL_INTIMIDATING_SHOUT,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(30_000, 40_000);
            if let Some(s) = self.theldren_state_mut(guid) {
                s.fear_timer_ms = next;
            }
        }
    }

    /// `va_jashni_reset`.
    pub(super) fn va_jashni_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.va_jashni_state_mut(guid) {
            s.flash_heal_timer_ms = 10_000;
            s.shield_timer_ms = 20_000;
            s.renew_timer_ms = 30_000;
        }
    }

    /// `va_jashni_update`: heals run before
    /// the drive (also OOC,).
    pub(super) fn va_jashni_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let flash_due = {
            let Some(s) = self.va_jashni_state_mut(guid) else {
                return;
            };
            if s.flash_heal_timer_ms < diff_ms {
                true
            } else {
                s.flash_heal_timer_ms -= diff_ms;
                false
            }
        };
        if flash_due {
            // `FindLowestHpFriendlyUnit(40.0f, 1)`.
            if let Some(target) = self.lowest_hp_friendly(guid, 40.0, 1, None) {
                if self.do_cast_spell_if_can(
                    guid,
                    VAJASHNI_SPELL_FLASH_HEAL,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(8000, 14_000);
                    if let Some(s) = self.va_jashni_state_mut(guid) {
                        s.flash_heal_timer_ms = next;
                    }
                }
            }
        }
        let shield_due = {
            let Some(s) = self.va_jashni_state_mut(guid) else {
                return;
            };
            if s.shield_timer_ms < diff_ms {
                true
            } else {
                s.shield_timer_ms -= diff_ms;
                false
            }
        };
        if shield_due {
            if let Some(target) = self.lowest_hp_friendly(guid, 40.0, 1, None) {
                if self.do_cast_spell_if_can(guid, VAJASHNI_SPELL_SHIELD, CastTarget::Unit(target))
                {
                    let next = self.rng.urand(40_000, 50_000);
                    if let Some(s) = self.va_jashni_state_mut(guid) {
                        s.shield_timer_ms = next;
                    }
                }
            }
        }
        let renew_due = {
            let Some(s) = self.va_jashni_state_mut(guid) else {
                return;
            };
            if s.renew_timer_ms < diff_ms {
                true
            } else {
                s.renew_timer_ms -= diff_ms;
                false
            }
        };
        if renew_due {
            if let Some(target) = self.lowest_hp_friendly(guid, 40.0, 1, None) {
                if self.do_cast_spell_if_can(guid, VAJASHNI_SPELL_RENEW, CastTarget::Unit(target)) {
                    let next = self.rng.urand(55_000, 65_000);
                    if let Some(s) = self.va_jashni_state_mut(guid) {
                        s.renew_timer_ms = next;
                    }
                }
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    /// `korv_reset`.
    pub(super) fn korv_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.korv_state_mut(guid) {
            s.frost_shock_timer_ms = 10_000;
            s.earthbind_timer_ms = 20_000;
            s.fire_nova_timer_ms = 20_000;
        }
    }

    /// `korv_update`.
    pub(super) fn korv_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let frost_due = {
            let Some(s) = self.korv_state_mut(guid) else {
                return;
            };
            if s.frost_shock_timer_ms < diff_ms {
                true
            } else {
                s.frost_shock_timer_ms -= diff_ms;
                false
            }
        };
        if frost_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) = self.select_random_hostile(guid) {
                if self.do_cast_spell_if_can(guid, KORV_SPELL_FROST_SHOCK, CastTarget::Unit(target))
                {
                    let next = self.rng.urand(10_000, 12_000);
                    if let Some(s) = self.korv_state_mut(guid) {
                        s.frost_shock_timer_ms = next;
                    }
                }
            }
        }
        let earthbind_due = {
            let Some(s) = self.korv_state_mut(guid) else {
                return;
            };
            if s.earthbind_timer_ms < diff_ms {
                true
            } else {
                s.earthbind_timer_ms -= diff_ms;
                false
            }
        };
        if earthbind_due
            && self.do_cast_spell_if_can(guid, KORV_SPELL_EARTHBIND_TOTEM, CastTarget::SelfCast)
        {
            if let Some(s) = self.korv_state_mut(guid) {
                s.earthbind_timer_ms = 20_000;
            }
        }
        let fire_nova_due = {
            let Some(s) = self.korv_state_mut(guid) else {
                return;
            };
            if s.fire_nova_timer_ms < diff_ms {
                true
            } else {
                s.fire_nova_timer_ms -= diff_ms;
                false
            }
        };
        if fire_nova_due
            && self.do_cast_spell_if_can(guid, KORV_SPELL_FIRENOVA_TOTEM, CastTarget::SelfCast)
        {
            if let Some(s) = self.korv_state_mut(guid) {
                s.fire_nova_timer_ms = 20_000;
            }
        }
    }

    /// `lefty_reset`.
    pub(super) fn lefty_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.lefty_state_mut(guid) {
            s.five_finger_timer_ms = 2000;
        }
    }

    /// `lefty_update`.
    pub(super) fn lefty_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.lefty_state_mut(guid) else {
                return;
            };
            if s.five_finger_timer_ms < diff_ms {
                true
            } else {
                s.five_finger_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(
                guid,
                LEFTY_SPELL_FIVE_FAT_FINGERS,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(2000, 3000);
            if let Some(s) = self.lefty_state_mut(guid) {
                s.five_finger_timer_ms = next;
            }
        }
    }

    /// `snokh_blackspine_reset`.
    pub(super) fn snokh_blackspine_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.snokh_blackspine_state_mut(guid) {
            s.pyroblast_timer_ms = 15_000;
            s.scorch_timer_ms = 4000;
            s.flamestrike_timer_ms = 20_000;
            s.polymorph_timer_ms = 30_000;
        }
    }

    /// `snokh_blackspine_update`.
    pub(super) fn snokh_blackspine_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let pyro_due = {
            let Some(s) = self.snokh_blackspine_state_mut(guid) else {
                return;
            };
            if s.pyroblast_timer_ms < diff_ms {
                true
            } else {
                s.pyroblast_timer_ms -= diff_ms;
                false
            }
        };
        if pyro_due
            && self.do_cast_spell_if_can(guid, SNOKH_SPELL_PYROBLAST, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(10_000, 20_000);
            if let Some(s) = self.snokh_blackspine_state_mut(guid) {
                s.pyroblast_timer_ms = next;
            }
        }
        let scorch_due = {
            let Some(s) = self.snokh_blackspine_state_mut(guid) else {
                return;
            };
            if s.scorch_timer_ms < diff_ms {
                true
            } else {
                s.scorch_timer_ms -= diff_ms;
                false
            }
        };
        if scorch_due
            && self.do_cast_spell_if_can(guid, SNOKH_SPELL_SCORCH, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(3000, 5000);
            if let Some(s) = self.snokh_blackspine_state_mut(guid) {
                s.scorch_timer_ms = next;
            }
        }
        let flamestrike_due = {
            let Some(s) = self.snokh_blackspine_state_mut(guid) else {
                return;
            };
            if s.flamestrike_timer_ms < diff_ms {
                true
            } else {
                s.flamestrike_timer_ms -= diff_ms;
                false
            }
        };
        if flamestrike_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) = self.select_random_hostile(guid) {
                if self.do_cast_spell_if_can(
                    guid,
                    SNOKH_SPELL_FLAMESTRIKE,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(10_000, 20_000);
                    if let Some(s) = self.snokh_blackspine_state_mut(guid) {
                        s.flamestrike_timer_ms = next;
                    }
                }
            }
        }
        let polymorph_due = {
            let Some(s) = self.snokh_blackspine_state_mut(guid) else {
                return;
            };
            if s.polymorph_timer_ms < diff_ms {
                true
            } else {
                s.polymorph_timer_ms -= diff_ms;
                false
            }
        };
        if polymorph_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) = self.select_random_hostile(guid) {
                if self.do_cast_spell_if_can(guid, SNOKH_SPELL_POLYMORPH, CastTarget::Unit(target))
                {
                    let next = self.rng.urand(25_000, 30_000);
                    if let Some(s) = self.snokh_blackspine_state_mut(guid) {
                        s.polymorph_timer_ms = next;
                    }
                }
            }
        }
    }

    /// `volida_reset`.
    pub(super) fn volida_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.volida_state_mut(guid) {
            s.blizzard_timer_ms = 4000;
            s.cone_of_cold_timer_ms = 20_000;
        }
    }

    /// `volida_update`.
    pub(super) fn volida_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let blizzard_due = {
            let Some(s) = self.volida_state_mut(guid) else {
                return;
            };
            if s.blizzard_timer_ms < diff_ms {
                true
            } else {
                s.blizzard_timer_ms -= diff_ms;
                false
            }
        };
        if blizzard_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) = self.select_random_hostile(guid) {
                if self.do_cast_spell_if_can(guid, VOLIDA_SPELL_BLIZZARD, CastTarget::Unit(target))
                {
                    let next = self.rng.urand(14_000, 18_000);
                    if let Some(s) = self.volida_state_mut(guid) {
                        s.blizzard_timer_ms = next;
                    }
                }
            }
        }
        let cone_due = {
            let Some(s) = self.volida_state_mut(guid) else {
                return;
            };
            if s.cone_of_cold_timer_ms < diff_ms {
                true
            } else {
                s.cone_of_cold_timer_ms -= diff_ms;
                false
            }
        };
        if cone_due
            && self.do_cast_spell_if_can(guid, VOLIDA_SPELL_CONEOFCOLD, CastTarget::Unit(victim))
        {
            if let Some(s) = self.volida_state_mut(guid) {
                s.cone_of_cold_timer_ms = 20_000;
            }
        }
    }

    /// `malgen_longspear_reset`.
    pub(super) fn malgen_longspear_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.malgen_longspear_state_mut(guid) {
            s.aimed_shot_timer_ms = 8000;
            s.multi_shot_timer_ms = 15_000;
            s.feign_death_timer_ms = 10_000;
            s.frost_trap_timer_ms = 0;
            s.is_feigned = false;
            s.pet = ObjectGuid::EMPTY;
        }
    }

    /// `enter_combat`; base `enter_combat`
    /// calls `Aggro`, so this is the aggro hook body: summon pet.
    pub(super) fn malgen_longspear_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let pet = self
            .malgen_longspear_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.pet);
        if !pet.is_empty() && self.creatures.contains_key(&pet) {
            return;
        }
        let pos = self.unit_position(guid).unwrap_or_default();
        if let Some(pet) = self.summon_creature(
            MALGEN_NPC_GNASHJAW,
            pos,
            guid,
            MALGEN_TEMPSUMMON_TIMED_OOC,
            10_000,
        ) {
            if let Some(s) = self.malgen_longspear_state_mut(guid) {
                s.pet = pet;
            }
        }
    }

    /// `enter_evade_mode` pre-base work : despawn
    /// the pet (the dispatcher runs reset after).
    pub(super) fn malgen_longspear_enter_evade(&mut self, guid: ObjectGuid) {
        let pet = self
            .malgen_longspear_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.pet);
        if !pet.is_empty() && self.creatures.contains_key(&pet) {
            self.despawn_creature_now(pet, 0);
            if let Some(s) = self.malgen_longspear_state_mut(guid) {
                s.pet = ObjectGuid::EMPTY;
            }
        }
    }

    /// Triggered-cast variant for the `CF_TRIGGERED` casts
    ///.
    fn malgen_triggered_cast(
        &mut self,
        guid: ObjectGuid,
        spell_id: u32,
        target: CastTarget,
    ) -> bool {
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

    /// `malgen_longspear_update`.
    pub(super) fn malgen_longspear_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Order: when feigned the hostile-target check is
        // skipped , so the feign/trap block runs first.
        // When not feigned and targetless the returns with
        // frozen timers.
        let feigned = self
            .malgen_longspear_state_mut(guid)
            .is_some_and(|s| s.is_feigned);
        if !feigned {
            let Some(_victim) = self.script_combat_drive(guid, true) else {
                return;
            };
        }
        self.malgen_feign_tick(guid, diff_ms);
        let feigned = self
            .malgen_longspear_state_mut(guid)
            .is_some_and(|s| s.is_feigned);
        if feigned {
            return;
        }
        // Re-drive: the trap branch may have ended feign and picked
        // a new chase target above; the then falls through to
        // the shot timers with a victim.
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let aimed_due = {
            let Some(s) = self.malgen_longspear_state_mut(guid) else {
                return;
            };
            if s.aimed_shot_timer_ms < diff_ms {
                true
            } else {
                s.aimed_shot_timer_ms -= diff_ms;
                false
            }
        };
        if aimed_due {
            // Aimed-shot target (`arena_challenge_ai.cpp:439`):
            // nearest hostile player at least 8.0 away.
            let target = self.player_at_minimum_range(guid, 8.0);
            if let Some(target) = target {
                if self.do_cast_spell_if_can(
                    guid,
                    MALGEN_SPELL_AIMED_SHOT,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(18_000, 24_000);
                    if let Some(s) = self.malgen_longspear_state_mut(guid) {
                        s.aimed_shot_timer_ms = next;
                    }
                }
            }
        }
        let multi_due = {
            let Some(s) = self.malgen_longspear_state_mut(guid) else {
                return;
            };
            if s.multi_shot_timer_ms < diff_ms {
                true
            } else {
                s.multi_shot_timer_ms -= diff_ms;
                false
            }
        };
        if multi_due {
            // Multi-shot target (`arena_challenge_ai.cpp:449`):
            // nearest hostile player at least 8.0 away.
            let target = self.player_at_minimum_range(guid, 8.0);
            if let Some(target) = target {
                if self.do_cast_spell_if_can(
                    guid,
                    MALGEN_SPELL_MULTI_SHOT,
                    CastTarget::Unit(target),
                ) {
                    if let Some(s) = self.malgen_longspear_state_mut(guid) {
                        s.multi_shot_timer_ms = 20_000;
                    }
                }
            }
        }
    }

    /// Feign-death + frost-trap block.
    fn malgen_feign_tick(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let feign_due = {
            let Some(s) = self.malgen_longspear_state_mut(guid) else {
                return;
            };
            if s.feign_death_timer_ms < diff_ms {
                true
            } else {
                s.feign_death_timer_ms -= diff_ms;
                false
            }
        };
        if feign_due
            && self.malgen_triggered_cast(guid, MALGEN_SPELL_FEIGN_DEATH, CastTarget::SelfCast)
        {
            let next = self.rng.urand(50_000, 60_000);
            if let Some(s) = self.malgen_longspear_state_mut(guid) {
                s.is_feigned = true;
                s.frost_trap_timer_ms = 1000;
                s.feign_death_timer_ms = next;
            }
        }
        let trap = self
            .malgen_longspear_state_mut(guid)
            .map_or(0, |s| s.frost_trap_timer_ms);
        if trap != 0 {
            if trap < diff_ms {
                self.remove_auras_due_to_spell(guid, MALGEN_SPELL_FEIGN_DEATH);
                self.malgen_triggered_cast(guid, MALGEN_SPELL_FROST_TRAP, CastTarget::SelfCast);
                if let Some(s) = self.malgen_longspear_state_mut(guid) {
                    s.frost_trap_timer_ms = 0;
                    s.is_feigned = false;
                }
                // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
                if let Some(target) = self.select_random_hostile(guid) {
                    self.creature_move_chase(guid, target, 0.0, 0.0);
                }
            } else if let Some(s) = self.malgen_longspear_state_mut(guid) {
                s.frost_trap_timer_ms -= diff_ms;
            }
        }
    }

    /// `phalanx_reset`.
    pub(super) fn phalanx_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.phalanx_state_mut(guid) {
            s.keep_door_orientation = 2.060_59;
            s.call_patrol_timer_ms = 0;
            s.thunder_clap_timer_ms = 12_000;
            s.fireball_volley_timer_ms = 0;
            s.mighty_blow_timer_ms = 15_000;
        }
    }

    /// `phalanx_activate`: external entry
    /// (rocknot/plugger); implemented as a `Map` helper.
    fn phalanx_activate(&mut self, guid: ObjectGuid) {
        let activated = self.phalanx_state_mut(guid).is_some_and(|s| s.activated);
        if activated {
            return;
        }
        if self.brd_get_data(BRD_TYPE_PLUGGER) == Some(DONE)
            || self.brd_get_data(BRD_TYPE_PLUGGER) == Some(IN_PROGRESS)
        {
            if let Some(s) = self.phalanx_state_mut(guid) {
                s.call_patrol_timer_ms = 10_000;
            }
            self.brd_set_data(BRD_TYPE_PLUGGER, DONE);
        }
        self.do_script_text(PHALANX_YELL_AGGRO, guid, None, -1);
        // `SetHomePosition(868.122, -223.884, -43.695, orientation)`
        //.
        let orientation = self
            .phalanx_state_mut(guid)
            .map_or(0.0, |s| s.keep_door_orientation);
        self.creature_set_home_position(
            guid,
            Position::new(868.122, -223.884, -43.695, orientation),
        );
        self.creature_move_point(
            guid,
            0,
            Position::new(865.555, -219.056, -43.70, 0.0),
            0,
            0.0,
            0.0,
        );
        // `set_faction_template_id(14)` (literal, no enum).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 14);
        if let Some(s) = self.phalanx_state_mut(guid) {
            s.activated = true;
        }
    }

    /// `phalanx_movement_inform`: the dispatcher
    /// only forwards `POINT_MOTION_TYPE`, so the `ui_type`
    /// filter is structural here.
    pub(super) fn phalanx_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        if point_id != 0 {
            return;
        }
        let orientation = self
            .phalanx_state_mut(guid)
            .map_or(2.060_59, |s| s.keep_door_orientation);
        self.creature_move_point(
            guid,
            1,
            Position::new(868.122, -223.884, -43.695, 0.0),
            PHALANX_MOVE_PATHFINDING,
            0.0,
            orientation,
        );
    }

    /// `phalanx_update`: the patrol timer
    /// runs before the drive (order).
    pub(super) fn phalanx_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self
            .phalanx_state_mut(guid)
            .is_some_and(|s| s.call_patrol_timer_ms != 0)
        {
            let fire = {
                let Some(s) = self.phalanx_state_mut(guid) else {
                    return;
                };
                // NOTE: uses `<=` here.
                if s.call_patrol_timer_ms <= diff_ms {
                    true
                } else {
                    s.call_patrol_timer_ms -= diff_ms;
                    false
                }
            };
            if fire && self.brd_get_data(BRD_TYPE_PATROL) != Some(DONE) {
                self.brd_set_data(BRD_TYPE_PATROL, IN_PROGRESS);
                if let Some(s) = self.phalanx_state_mut(guid) {
                    s.call_patrol_timer_ms = 0;
                }
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let thunder_due = {
            let Some(s) = self.phalanx_state_mut(guid) else {
                return;
            };
            if s.thunder_clap_timer_ms < diff_ms {
                true
            } else {
                s.thunder_clap_timer_ms -= diff_ms;
                false
            }
        };
        if thunder_due {
            self.do_cast_spell_if_can(guid, PHALANX_SPELL_THUNDERCLAP, CastTarget::Unit(victim));
            if let Some(s) = self.phalanx_state_mut(guid) {
                s.thunder_clap_timer_ms = 10_000;
            }
        }
        if self.creature_health_percent(guid) < 51.0 {
            let volley_due = {
                let Some(s) = self.phalanx_state_mut(guid) else {
                    return;
                };
                if s.fireball_volley_timer_ms < diff_ms {
                    true
                } else {
                    s.fireball_volley_timer_ms -= diff_ms;
                    false
                }
            };
            if volley_due {
                self.do_cast_spell_if_can(
                    guid,
                    PHALANX_SPELL_FIREBALLVOLLEY,
                    CastTarget::Unit(victim),
                );
                if let Some(s) = self.phalanx_state_mut(guid) {
                    s.fireball_volley_timer_ms = 15_000;
                }
            }
        }
        let mighty_due = {
            let Some(s) = self.phalanx_state_mut(guid) else {
                return;
            };
            if s.mighty_blow_timer_ms < diff_ms {
                true
            } else {
                s.mighty_blow_timer_ms -= diff_ms;
                false
            }
        };
        if mighty_due {
            self.do_cast_spell_if_can(guid, PHALANX_SPELL_MIGHTYBLOW, CastTarget::Unit(victim));
            if let Some(s) = self.phalanx_state_mut(guid) {
                s.mighty_blow_timer_ms = 10_000;
            }
        }
    }

    /// `mistress_nagmara_reset`.
    pub(super) fn mistress_nagmara_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.mistress_nagmara_state_mut(guid) {
            s.phase = 0;
            s.phase_timer_ms = 0;
        }
    }

    /// `DoPotionOfLoveIfCan`: external entry (gossip/
    /// quest); implemented as a `Map` helper.
    #[allow(dead_code)] // wired by the nagmara gossip/quest handlers
    /// `nagmara_do_potion_of_love`: gossip select/rewarded glue.
    pub(crate) fn nagmara_do_potion_of_love(&mut self, guid: ObjectGuid) {
        let rocknot = self
            .brd_get_data64(BRD_DATA_ROCKNOT)
            .unwrap_or(ObjectGuid::EMPTY);
        if rocknot.is_empty() || !self.creatures.contains_key(&rocknot) {
            return;
        }
        for flag in [
            NAGMARA_UNIT_NPC_FLAG_GOSSIP,
            NAGMARA_UNIT_NPC_FLAG_QUESTGIVER,
        ] {
            let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), flags & !flag);
        }
        let flags = self.object_get_field(rocknot, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            rocknot,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags & !NAGMARA_UNIT_NPC_FLAG_QUESTGIVER,
        );
        // `MoveIdle` + `MoveFollow(rocknot, 2.0f, 0)`.
        self.motion_clear(guid);
        self.creature_move_idle(guid);
        self.creature_move_follow(guid, rocknot, 2.0, 0.0);
        if let Some(s) = self.mistress_nagmara_state_mut(guid) {
            s.rocknot = rocknot;
            s.phase = 1;
        }
    }

    /// `mistress_nagmara_update`.
    pub(super) fn mistress_nagmara_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // NOTE: uses `<=` for the phase timer.
        if self
            .mistress_nagmara_state_mut(guid)
            .is_some_and(|s| s.phase_timer_ms != 0)
        {
            let elapsed = {
                let Some(s) = self.mistress_nagmara_state_mut(guid) else {
                    return;
                };
                if s.phase_timer_ms <= diff_ms {
                    s.phase_timer_ms = 0;
                    true
                } else {
                    s.phase_timer_ms -= diff_ms;
                    false
                }
            };
            if !elapsed {
                return;
            }
        }
        let rocknot = self
            .mistress_nagmara_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.rocknot);
        if rocknot.is_empty() {
            return;
        }
        let phase = self.mistress_nagmara_state_mut(guid).map_or(0, |s| s.phase);
        match phase {
            1 => {
                let near = match (self.object_position(guid), self.object_position(rocknot)) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        dx * dx + dy * dy <= 5.0 * 5.0
                    }
                    _ => false,
                };
                if near {
                    // `MoveIdle` + facing both ways.
                    self.creature_move_idle(guid);
                    self.set_facing_to_object(guid, rocknot);
                    self.set_facing_to_object(rocknot, guid);
                    self.do_script_text(NAGMARA_SAY_1, guid, None, -1);
                    if let Some(s) = self.mistress_nagmara_state_mut(guid) {
                        s.phase = 2;
                        s.phase_timer_ms = 5000;
                    }
                } else {
                    // `MoveFollow(rocknot, 2.0f, 0)`.
                    self.creature_move_follow(guid, rocknot, 2.0, 0.0);
                }
            }
            2 => {
                self.do_script_text(NAGMARA_SAY_2, guid, None, -1);
                if let Some(s) = self.mistress_nagmara_state_mut(guid) {
                    s.phase_timer_ms = 4000;
                    s.phase = 3;
                }
            }
            3 => {
                if self.do_cast_spell_if_can(guid, NAGMARA_SPELL_POTION_LOVE, CastTarget::SelfCast)
                {
                    if let Some(s) = self.mistress_nagmara_state_mut(guid) {
                        s.phase = 0;
                    }
                    self.brd_set_data(BRD_TYPE_NAGMARA, BRD_SPECIAL);
                    // `MoveFollow(rocknot, 2.0f, 0)`.
                    self.creature_move_follow(guid, rocknot, 2.0, 0.0);
                }
            }
            4 => {
                // `set_facing_to_object` both ways.
                self.set_facing_to_object(guid, rocknot);
                self.set_facing_to_object(rocknot, guid);
                if let Some(s) = self.mistress_nagmara_state_mut(guid) {
                    s.phase_timer_ms = 4000;
                    s.phase = 5;
                }
                self.brd_set_data(BRD_TYPE_NAGMARA, DONE);
            }
            5 => {
                self.do_script_text(NAGMARA_TEXTEMOTE, guid, None, -1);
                self.do_script_text(NAGMARA_TEXTEMOTE_ROCKNOT, rocknot, None, -1);
                // `SPELL_NAGMARA_ROCKNOT`: reuses
                // `BRD_AURA_ROCKNOT_NAGMARA`.
                self.do_cast_spell_if_can(guid, BRD_AURA_ROCKNOT_NAGMARA, CastTarget::SelfCast);
                self.do_cast_spell_if_can(rocknot, BRD_AURA_ROCKNOT_NAGMARA, CastTarget::SelfCast);
                if let Some(s) = self.mistress_nagmara_state_mut(guid) {
                    s.phase_timer_ms = 12_000;
                }
            }
            _ => {}
        }
    }

    /// `watchman_doomgrip_reset`.
    pub(super) fn watchman_doomgrip_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.watchman_doomgrip_state_mut(guid) {
            s.healing_potion_timer_ms = 0;
            s.sunder_armor_timer_ms = 1000;
        }
    }

    /// `watchman_doomgrip_aggro`.
    pub(super) fn watchman_doomgrip_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // `GetCreatureListWithEntryInGrid(8905, 20.0f)`.
        let me = self.unit_position(guid).unwrap_or_default();
        let golems: Vec<ObjectGuid> = self
            .creatures
            .iter()
            .filter_map(|(g, c)| {
                if c.info.entry != DOOMGRIP_NPC_WARBRINGER_CONSTRUCT {
                    return None;
                }
                let p = self.object_position(*g)?;
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                (dx * dx + dy * dy <= 20.0 * 20.0).then_some(*g)
            })
            .collect();
        for golem in golems {
            if !self.unit_is_alive(golem) {
                continue;
            }
            self.remove_auras_due_to_spell(golem, DOOMGRIP_AURA_GOLEM_STUN);
            let flags = self.object_get_field(golem, offsets::UNIT_FIELD_FLAGS);
            let _ = self.object_set_field(
                golem,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                flags
                    & !(DOOMGRIP_UNIT_FLAG_NOT_SELECTABLE
                        | DOOMGRIP_UNIT_FLAG_SPAWNING
                        | DOOMGRIP_UNIT_FLAG_IMMUNE_TO_NPC),
            );
            if !who.is_empty() && self.unit_is_alive(who) {
                self.attack_start(golem, who);
            }
        }
    }

    /// `watchman_doomgrip_just_died`.
    pub(super) fn watchman_doomgrip_just_died(&mut self, _guid: ObjectGuid) {
        self.brd_set_data(BRD_TYPE_DOOMGRIP, DONE);
    }

    /// `watchman_doomgrip_update`.
    pub(super) fn watchman_doomgrip_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.creature_health_percent(guid) < 51.0 {
            let due = {
                let Some(s) = self.watchman_doomgrip_state_mut(guid) else {
                    return;
                };
                if s.healing_potion_timer_ms < diff_ms {
                    true
                } else {
                    s.healing_potion_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // Casts on the victim , no `CAST_OK` gate.
                self.do_cast_spell_if_can(
                    guid,
                    DOOMGRIP_SPELL_HEALING_POTION,
                    CastTarget::Unit(victim),
                );
                if let Some(s) = self.watchman_doomgrip_state_mut(guid) {
                    s.healing_potion_timer_ms = 15_000;
                }
            }
        }
        let due = {
            let Some(s) = self.watchman_doomgrip_state_mut(guid) else {
                return;
            };
            if s.sunder_armor_timer_ms < diff_ms {
                true
            } else {
                s.sunder_armor_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // No `CAST_OK` gate.
            self.do_cast_spell_if_can(guid, DOOMGRIP_SPELL_SUNDER_ARMOR, CastTarget::Unit(victim));
            if let Some(s) = self.watchman_doomgrip_state_mut(guid) {
                s.sunder_armor_timer_ms = 10_000;
            }
        }
    }

    /// `golem_lord_argelmach_reset`.
    pub(super) fn golem_lord_argelmach_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.golem_lord_argelmach_state_mut(guid) {
            s.lightning_shield_timer_ms = 0;
            s.chain_lightning_timer_ms = 5000;
            s.shock_timer_ms = 2000;
        }
    }

    /// `golem_lord_argelmach_aggro`.
    pub(super) fn golem_lord_argelmach_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.creature_move_point(
            guid,
            0,
            Position::new(846.801, 16.280_6, -53.639_5, 0.0),
            0,
            0.0,
            0.0,
        );
        self.brd_set_data(BRD_DATA_ARGELMACH_AGGRO, IN_PROGRESS);
    }

    /// `golem_lord_argelmach_just_died`.
    pub(super) fn golem_lord_argelmach_just_died(&mut self, _guid: ObjectGuid) {
        self.brd_set_data(BRD_DATA_ARGELMACH_AGGRO, DONE);
    }

    /// `golem_lord_argelmach_update`.
    pub(super) fn golem_lord_argelmach_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let shield_due = {
            let Some(s) = self.golem_lord_argelmach_state_mut(guid) else {
                return;
            };
            if s.lightning_shield_timer_ms < diff_ms {
                true
            } else {
                s.lightning_shield_timer_ms -= diff_ms;
                false
            }
        };
        if shield_due
            && !self
                .aura_holders(guid)
                .iter()
                .any(|h| h.spell_id == ARGELMACH_SPELL_LIGHTNING_SHIELD)
            && self.do_cast_spell_if_can(
                guid,
                ARGELMACH_SPELL_LIGHTNING_SHIELD,
                CastTarget::SelfCast,
            )
        {
            if let Some(s) = self.golem_lord_argelmach_state_mut(guid) {
                s.lightning_shield_timer_ms = 15_000;
            }
        }
        let chain_due = {
            let Some(s) = self.golem_lord_argelmach_state_mut(guid) else {
                return;
            };
            if s.chain_lightning_timer_ms < diff_ms {
                true
            } else {
                s.chain_lightning_timer_ms -= diff_ms;
                false
            }
        };
        if chain_due
            && self.do_cast_spell_if_can(
                guid,
                ARGELMACH_SPELL_CHAIN_LIGHTNING,
                CastTarget::Unit(victim),
            )
        {
            if let Some(s) = self.golem_lord_argelmach_state_mut(guid) {
                s.chain_lightning_timer_ms = 14_000;
            }
        }
        let shock_due = {
            let Some(s) = self.golem_lord_argelmach_state_mut(guid) else {
                return;
            };
            if s.shock_timer_ms < diff_ms {
                true
            } else {
                s.shock_timer_ms -= diff_ms;
                false
            }
        };
        if shock_due
            && self.do_cast_spell_if_can(guid, ARGELMACH_SPELL_SHOCK, CastTarget::Unit(victim))
        {
            if let Some(s) = self.golem_lord_argelmach_state_mut(guid) {
                s.shock_timer_ms = 6000;
            }
        }
    }

    /// `plugger_spazzring_reset`.
    pub(super) fn plugger_spazzring_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.plugger_spazzring_state_mut(guid) {
            s.ooc_say_timer_ms = 10_000;
            s.demon_armor_timer_ms = 1000;
            s.banish_timer_ms = 0;
            s.immolate_timer_ms = 0;
            s.shadow_bolt_timer_ms = 0;
            s.curse_of_tongues_timer_ms = 0;
            s.pickpocket_timer_ms = 0;
        }
    }

    /// `plugger_spazzring_aggro`.
    pub(super) fn plugger_spazzring_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let banish = self.rng.urand(9000, 15_000);
        let immolate = self.rng.urand(5000, 8000);
        if let Some(s) = self.plugger_spazzring_state_mut(guid) {
            s.banish_timer_ms = banish;
            s.immolate_timer_ms = immolate;
            s.shadow_bolt_timer_ms = 1000;
            s.curse_of_tongues_timer_ms = 14_000;
        }
    }

    /// `plugger_spazzring_just_died`.
    pub(super) fn plugger_spazzring_just_died(&mut self, _guid: ObjectGuid) {
        self.brd_set_data(BRD_TYPE_PLUGGER, IN_PROGRESS);
        self.brd_set_data(BRD_EVENT_BAR_PATRONS, BRD_PATRON_HOSTILE);
        let phalanx = self
            .brd_get_data64(BRD_DATA_PHALANX)
            .unwrap_or(ObjectGuid::EMPTY);
        if !phalanx.is_empty() && self.unit_is_alive(phalanx) {
            // `dynamic_cast<mob_phalanxAI*>` : the
            // state accessor no-ops for non-phalanx scripts.
            self.phalanx_activate(phalanx);
        }
    }

    /// `plugger_spazzring_spell_hit`.
    /// Routed via `creature_script_spell_hit` (parent dispatcher).
    pub(super) fn plugger_spazzring_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        if caster.is_player() && spell_id == PLUGGER_SPELL_PICKPOCKET {
            if let Some(s) = self.plugger_spazzring_state_mut(guid) {
                s.pickpocket_timer_ms = 5000;
            }
        }
    }

    /// `WarnThief`: external entry (ale-mug GO
    /// handler); implemented as a `Map` helper
    /// (`blackrock_depths.cpp:1578-1582`, wired S19e).
    pub(crate) fn plugger_warn_thief(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        let yell = PLUGGER_RANDOM_YELLS[self.rng.urand(0, 2) as usize];
        self.do_script_text(yell, guid, None, -1);
        // `set_facing_to_object(pPlayer)`.
        self.set_facing_to_object(guid, player);
    }

    /// `AttackThief`: external entry; implemented as
    /// a `Map` helper (`blackrock_depths.cpp:1585-1594`, wired S19e).
    pub(crate) fn plugger_attack_thief(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if player.is_empty() {
            return;
        }
        let yell = if self.rng.urand(0, 1) < 1 {
            PLUGGER_YELL_AGGRO_1
        } else {
            PLUGGER_YELL_AGGRO_2
        };
        self.do_script_text(yell, guid, None, -1);
        // `set_facing_to_object(pPlayer)`.
        self.set_facing_to_object(guid, player);
        // `SetFactionTemporary(FACTION_DARK_IRON,
        // TEMPFACTION_RESTORE_RESPAWN)` (`blackrock_depths.cpp:1591`)
        // via the S6 temporary-faction stage.
        self.set_faction_temporary(
            guid,
            BRD_FACTION_DARK_IRON,
            crate::state::TEMPFACTION_RESTORE_RESPAWN,
        );
        self.attack_start(guid, player);
    }

    /// `plugger_spazzring_update`: combat
    /// branch on hostile target, else the OOC branch (order).
    /// Uses `get_hostile_target` (no evade/proximity side effects)
    /// so the OOC says survive targetless ticks.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn plugger_spazzring_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if let Some(victim) = self.get_hostile_target(guid) {
            let banish_due = {
                let Some(s) = self.plugger_spazzring_state_mut(guid) else {
                    return;
                };
                if s.banish_timer_ms < diff_ms {
                    true
                } else {
                    s.banish_timer_ms -= diff_ms;
                    false
                }
            };
            if banish_due {
                // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 1)`
                //.
                if let Some(target) = self.select_random_hostile(guid) {
                    if self.do_cast_spell_if_can(
                        guid,
                        PLUGGER_SPELL_BANISH,
                        CastTarget::Unit(target),
                    ) {
                        let next = self.rng.urand(26, 28) * 1000;
                        if let Some(s) = self.plugger_spazzring_state_mut(guid) {
                            s.banish_timer_ms = next;
                        }
                    }
                }
            }
            let immolate_due = {
                let Some(s) = self.plugger_spazzring_state_mut(guid) else {
                    return;
                };
                if s.immolate_timer_ms < diff_ms {
                    true
                } else {
                    s.immolate_timer_ms -= diff_ms;
                    false
                }
            };
            if immolate_due
                && self.do_cast_spell_if_can(guid, PLUGGER_SPELL_IMMOLATE, CastTarget::Unit(victim))
            {
                if let Some(s) = self.plugger_spazzring_state_mut(guid) {
                    s.immolate_timer_ms = 25_000;
                }
            }
            let bolt_due = {
                let Some(s) = self.plugger_spazzring_state_mut(guid) else {
                    return;
                };
                if s.shadow_bolt_timer_ms < diff_ms {
                    true
                } else {
                    s.shadow_bolt_timer_ms -= diff_ms;
                    false
                }
            };
            if bolt_due
                && self.do_cast_spell_if_can(
                    guid,
                    PLUGGER_SPELL_SHADOW_BOLT,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(36, 63) * 100;
                if let Some(s) = self.plugger_spazzring_state_mut(guid) {
                    s.shadow_bolt_timer_ms = next;
                }
            }
            let tongues_due = {
                let Some(s) = self.plugger_spazzring_state_mut(guid) else {
                    return;
                };
                if s.curse_of_tongues_timer_ms < diff_ms {
                    true
                } else {
                    s.curse_of_tongues_timer_ms -= diff_ms;
                    false
                }
            };
            if tongues_due {
                // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0,
                // SPELL_CURSE_OF_TONGUES, SELECT_FLAG_POWER_MANA)`
                //.
                if let Some(target) = self.select_attacking_target_for_spell(
                    guid,
                    0,
                    0,
                    Some(PLUGGER_SPELL_CURSE_OF_TONGUES),
                    0x004,
                ) {
                    if self.do_cast_spell_if_can(
                        guid,
                        PLUGGER_SPELL_CURSE_OF_TONGUES,
                        CastTarget::Unit(target),
                    ) {
                        let next = self.rng.urand(19, 31) * 1000;
                        if let Some(s) = self.plugger_spazzring_state_mut(guid) {
                            s.curse_of_tongues_timer_ms = next;
                        }
                    }
                }
            }
        } else {
            // NOTE: uses `<=` for the OOC timers.
            if self
                .plugger_spazzring_state_mut(guid)
                .is_some_and(|s| s.ooc_say_timer_ms != 0)
            {
                let say = {
                    let Some(s) = self.plugger_spazzring_state_mut(guid) else {
                        return;
                    };
                    if s.ooc_say_timer_ms <= diff_ms {
                        true
                    } else {
                        s.ooc_say_timer_ms -= diff_ms;
                        false
                    }
                };
                if say {
                    let text = PLUGGER_RANDOM_SAYS[self.rng.urand(0, 3) as usize];
                    self.do_script_text(text, guid, None, -1);
                    let next = self.rng.urand(30_000, 35_000);
                    if let Some(s) = self.plugger_spazzring_state_mut(guid) {
                        s.ooc_say_timer_ms = next;
                    }
                }
            }
            if self
                .plugger_spazzring_state_mut(guid)
                .is_some_and(|s| s.pickpocket_timer_ms != 0)
            {
                let caught = {
                    let Some(s) = self.plugger_spazzring_state_mut(guid) else {
                        return;
                    };
                    if s.pickpocket_timer_ms <= diff_ms {
                        true
                    } else {
                        s.pickpocket_timer_ms -= diff_ms;
                        false
                    }
                };
                if caught {
                    self.do_script_text(PLUGGER_YELL_PICKPOCKETED, guid, None, -1);
                    // `SetFactionTemporary(FACTION_DARK_IRON,
                    // TEMPFACTION_RESTORE_RESPAWN)`
                    // (`blackrock_depths.cpp:1660`) via the S6
                    // temporary-faction stage.
                    self.set_faction_temporary(
                        guid,
                        BRD_FACTION_DARK_IRON,
                        crate::state::TEMPFACTION_RESTORE_RESPAWN,
                    );
                    if let Some(s) = self.plugger_spazzring_state_mut(guid) {
                        s.pickpocket_timer_ms = 0;
                        s.ooc_say_timer_ms = 0;
                    }
                }
            }
            let armor_due = {
                let Some(s) = self.plugger_spazzring_state_mut(guid) else {
                    return;
                };
                if s.demon_armor_timer_ms < diff_ms {
                    true
                } else {
                    s.demon_armor_timer_ms -= diff_ms;
                    false
                }
            };
            if armor_due
                && self.do_cast_spell_if_can(guid, PLUGGER_SPELL_DEMON_ARMOR, CastTarget::SelfCast)
            {
                if let Some(s) = self.plugger_spazzring_state_mut(guid) {
                    s.demon_armor_timer_ms = 5 * 60 * 1000;
                }
            }
        }
    }

    /// `anubshiah_reset`.
    pub(super) fn anubshiah_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.anubshiah_state_mut(guid) {
            s.shadow_bolt_timer_ms = 7000;
            s.curse_of_tongues_timer_ms = 24_000;
            s.curse_of_weakness_timer_ms = 12_000;
            s.demon_armor_timer_ms = 3000;
            s.enveloping_web_timer_ms = 16_000;
        }
    }

    /// `anubshiah_update`: the shadow /
    /// weakness / armor casts have no `CAST_OK` gate and the random
    /// timers reset unconditionally.
    #[allow(clippy::too_many_lines)]
    pub(super) fn anubshiah_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let bolt_due = {
            let Some(s) = self.anubshiah_state_mut(guid) else {
                return;
            };
            if s.shadow_bolt_timer_ms < diff_ms {
                true
            } else {
                s.shadow_bolt_timer_ms -= diff_ms;
                false
            }
        };
        if bolt_due {
            self.do_cast_spell_if_can(guid, ANUBSHIAH_SPELL_SHADOWBOLT, CastTarget::Unit(victim));
            if let Some(s) = self.anubshiah_state_mut(guid) {
                s.shadow_bolt_timer_ms = 7000;
            }
        }
        let tongues_due = {
            let Some(s) = self.anubshiah_state_mut(guid) else {
                return;
            };
            if s.curse_of_tongues_timer_ms < diff_ms {
                true
            } else {
                s.curse_of_tongues_timer_ms -= diff_ms;
                false
            }
        };
        if tongues_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) = self.select_random_hostile(guid) {
                self.do_cast_spell_if_can(
                    guid,
                    ANUBSHIAH_SPELL_CURSE_OF_TONGUES,
                    CastTarget::Unit(target),
                );
            }
            if let Some(s) = self.anubshiah_state_mut(guid) {
                s.curse_of_tongues_timer_ms = 18_000;
            }
        }
        let weakness_due = {
            let Some(s) = self.anubshiah_state_mut(guid) else {
                return;
            };
            if s.curse_of_weakness_timer_ms < diff_ms {
                true
            } else {
                s.curse_of_weakness_timer_ms -= diff_ms;
                false
            }
        };
        if weakness_due {
            self.do_cast_spell_if_can(
                guid,
                ANUBSHIAH_SPELL_CURSE_OF_WEAKNESS,
                CastTarget::Unit(victim),
            );
            if let Some(s) = self.anubshiah_state_mut(guid) {
                s.curse_of_weakness_timer_ms = 45_000;
            }
        }
        let armor_due = {
            let Some(s) = self.anubshiah_state_mut(guid) else {
                return;
            };
            if s.demon_armor_timer_ms < diff_ms {
                true
            } else {
                s.demon_armor_timer_ms -= diff_ms;
                false
            }
        };
        if armor_due {
            self.do_cast_spell_if_can(guid, ANUBSHIAH_SPELL_DEMON_ARMOR, CastTarget::SelfCast);
            if let Some(s) = self.anubshiah_state_mut(guid) {
                s.demon_armor_timer_ms = 300_000;
            }
        }
        let web_due = {
            let Some(s) = self.anubshiah_state_mut(guid) else {
                return;
            };
            if s.enveloping_web_timer_ms < diff_ms {
                true
            } else {
                s.enveloping_web_timer_ms -= diff_ms;
                false
            }
        };
        if web_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) = self.select_random_hostile(guid) {
                self.do_cast_spell_if_can(
                    guid,
                    ANUBSHIAH_SPELL_ENVELOPING_WEB,
                    CastTarget::Unit(target),
                );
            }
            if let Some(s) = self.anubshiah_state_mut(guid) {
                s.enveloping_web_timer_ms = 12_000;
            }
        }
    }

    /// `emperor_thaurissan_reset`.
    pub(super) fn emperor_thaurissan_reset(&mut self, guid: ObjectGuid) {
        let hand = self.rng.urand(5000, 7500);
        if let Some(s) = self.emperor_thaurissan_state_mut(guid) {
            s.hand_of_thaurissan_timer_ms = hand;
            s.avatar_of_flame_timer_ms = 18_000;
            s.call_for_help_timer_ms = 8000;
        }
    }

    /// `emperor_thaurissan_aggro`.
    pub(super) fn emperor_thaurissan_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(EMPEROR_SAY_AGGRO, guid, None, -1);
        // `CallForHelp(VISIBLE_RANGE)` (`boss_emperor_dagran_thaurissan.cpp:65`,
        // S19e): VISIBLE_RANGE is 166.0 (`ScriptMgr.h:70`); helper is
        // `call_assistance` (S19d Razuvious precedent).
        self.call_assistance(guid, 166.0);
    }

    /// `emperor_thaurissan_just_died`.
    pub(super) fn emperor_thaurissan_just_died(&mut self, _guid: ObjectGuid) {
        // `GetCreature(GetData64(DATA_PRINCESS))`.
        let princess = self
            .brd_get_data64(BRD_DATA_PRINCESS)
            .unwrap_or(ObjectGuid::EMPTY);
        if princess.is_empty() || !self.creatures.contains_key(&princess) {
            return;
        }
        if !self.unit_is_alive(princess) {
            return;
        }
        let _ = self.object_set_field(
            princess,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            EMPEROR_FACTION_FRIENDLY,
        );
        self.enter_evade_mode(princess);
        self.do_script_text(EMPEROR_EMOTE_SHAKEN, princess, None, -1);
    }

    /// `emperor_thaurissan_killed_unit`.
    pub(super) fn emperor_thaurissan_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        self.do_script_text(EMPEROR_SAY_SLAY, guid, None, -1);
    }

    /// `emperor_thaurissan_update`.
    /// Oracle-dead (S19e, D7): the `m_ui_ironfoe_timer` block is commented
    /// out at `boss_emperor_dagran_thaurissan.cpp:119-126`; dropped.
    pub(super) fn emperor_thaurissan_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let hand_due = {
            let Some(s) = self.emperor_thaurissan_state_mut(guid) else {
                return;
            };
            if s.hand_of_thaurissan_timer_ms < diff_ms {
                true
            } else {
                s.hand_of_thaurissan_timer_ms -= diff_ms;
                false
            }
        };
        if hand_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 1,
            // nullptr, SELECT_FLAG_PLAYER)` existence check, then
            // the cast lands on the victim.
            if self.select_attacking_target(guid, 0, 1, 0x002).is_some()
                && self.do_cast_spell_if_can(
                    guid,
                    EMPEROR_SPELL_HAND_OF_THAURISSAN,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(10_000, 15_000);
                if let Some(s) = self.emperor_thaurissan_state_mut(guid) {
                    s.hand_of_thaurissan_timer_ms = next;
                }
            }
        }
        let avatar_due = {
            let Some(s) = self.emperor_thaurissan_state_mut(guid) else {
                return;
            };
            if s.avatar_of_flame_timer_ms < diff_ms {
                true
            } else {
                s.avatar_of_flame_timer_ms -= diff_ms;
                false
            }
        };
        if avatar_due {
            // No `CAST_OK` gate.
            self.do_cast_spell_if_can(guid, EMPEROR_SPELL_AVATAR_OF_FLAME, CastTarget::SelfCast);
            if let Some(s) = self.emperor_thaurissan_state_mut(guid) {
                s.avatar_of_flame_timer_ms = 18_000;
            }
        }
        let help_due = {
            let Some(s) = self.emperor_thaurissan_state_mut(guid) else {
                return;
            };
            if s.call_for_help_timer_ms < diff_ms {
                true
            } else {
                s.call_for_help_timer_ms -= diff_ms;
                false
            }
        };
        if help_due {
            // `CallForHelp(VISIBLE_RANGE)` (`boss_emperor_dagran_thaurissan.cpp:112`,
            // S19e) via `call_assistance`.
            self.call_assistance(guid, 166.0);
            if let Some(s) = self.emperor_thaurissan_state_mut(guid) {
                s.call_for_help_timer_ms = 20_000;
            }
        }
    }

    /// `moira_bronzebeard_reset`.
    pub(super) fn moira_bronzebeard_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.moira_bronzebeard_state_mut(guid) {
            s.heal_timer_ms = 12_000;
            s.mind_blast_timer_ms = 16_000;
            s.shadow_word_pain_timer_ms = 2000;
            s.smite_timer_ms = 8000;
        }
    }

    /// `moira_bronzebeard_update`: casts
    /// have no `CAST_OK` gate; timers reset unconditionally.
    pub(super) fn moira_bronzebeard_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let blast_due = {
            let Some(s) = self.moira_bronzebeard_state_mut(guid) else {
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
            self.do_cast_spell_if_can(guid, MOIRA_SPELL_MINDBLAST, CastTarget::Unit(victim));
            if let Some(s) = self.moira_bronzebeard_state_mut(guid) {
                s.mind_blast_timer_ms = 14_000;
            }
        }
        let pain_due = {
            let Some(s) = self.moira_bronzebeard_state_mut(guid) else {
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
            self.do_cast_spell_if_can(guid, MOIRA_SPELL_SHADOWWORDPAIN, CastTarget::Unit(victim));
            if let Some(s) = self.moira_bronzebeard_state_mut(guid) {
                s.shadow_word_pain_timer_ms = 18_000;
            }
        }
        let smite_due = {
            let Some(s) = self.moira_bronzebeard_state_mut(guid) else {
                return;
            };
            if s.smite_timer_ms < diff_ms {
                true
            } else {
                s.smite_timer_ms -= diff_ms;
                false
            }
        };
        if smite_due {
            self.do_cast_spell_if_can(guid, MOIRA_SPELL_SMITE, CastTarget::Unit(victim));
            if let Some(s) = self.moira_bronzebeard_state_mut(guid) {
                s.smite_timer_ms = 10_000;
            }
        }
        let heal_due = {
            let Some(s) = self.moira_bronzebeard_state_mut(guid) else {
                return;
            };
            if s.heal_timer_ms < diff_ms {
                true
            } else {
                s.heal_timer_ms -= diff_ms;
                false
            }
        };
        if heal_due {
            // `GetCreature(GetData64(DATA_EMPEROR))`.
            let emperor = self
                .brd_get_data64(BRD_DATA_EMPEROR)
                .unwrap_or(ObjectGuid::EMPTY);
            if !emperor.is_empty()
                && self.unit_is_alive(emperor)
                && (self.creature_health_percent(emperor) - 100.0).abs() > f32::EPSILON
            {
                self.do_cast_spell_if_can(guid, MOIRA_SPELL_HEAL, CastTarget::Unit(emperor));
            }
            if let Some(s) = self.moira_bronzebeard_state_mut(guid) {
                s.heal_timer_ms = 10_000;
            }
        }
    }

    /// `general_angerforge_reset`.
    pub(super) fn general_angerforge_reset(&mut self, guid: ObjectGuid) {
        let sunder = self.rng.urand(5 * 1000, 10 * 1000);
        if let Some(s) = self.general_angerforge_state_mut(guid) {
            s.sunder_armor_timer_ms = sunder;
            s.alarm_timer_ms = 0;
        }
    }

    /// `general_angerforge_just_summoned`.
    #[allow(clippy::unused_self)]
    pub(super) fn general_angerforge_just_summoned(
        &mut self,
        guid: ObjectGuid,
        summoned: ObjectGuid,
    ) {
        // `MoveFollow(m_creature, 0.0f, 0.0f)`.
        self.creature_move_follow(summoned, guid, 0.0, 0.0);
    }

    /// `general_angerforge_update`.
    pub(super) fn general_angerforge_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let sunder_due = {
            let Some(s) = self.general_angerforge_state_mut(guid) else {
                return;
            };
            if s.sunder_armor_timer_ms < diff_ms {
                true
            } else {
                s.sunder_armor_timer_ms -= diff_ms;
                false
            }
        };
        if sunder_due
            && self.do_cast_spell_if_can(
                guid,
                ANGERFORGE_SPELL_SUNDER_ARMOR,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(5 * 1000, 15 * 1000);
            if let Some(s) = self.general_angerforge_state_mut(guid) {
                s.sunder_armor_timer_ms = next;
            }
        }
        if self.creature_health_percent(guid) < 30.0 {
            let alarm_due = {
                let Some(s) = self.general_angerforge_state_mut(guid) else {
                    return;
                };
                if s.alarm_timer_ms < diff_ms {
                    true
                } else {
                    s.alarm_timer_ms -= diff_ms;
                    false
                }
            };
            if alarm_due {
                self.do_script_text(ANGERFORGE_EMOTE_ALARM, guid, None, -1);
                for spawn in &ANGERFORGE_ADD_SPAWNS {
                    self.summon_creature(
                        spawn.entry,
                        Position::new(spawn.x, spawn.y, spawn.z, spawn.o),
                        guid,
                        ANGERFORGE_TEMPSUMMON_TIMED_OR_CORPSE,
                        30 * 1000,
                    );
                }
                if let Some(s) = self.general_angerforge_state_mut(guid) {
                    s.alarm_timer_ms = 3 * 60 * 1000;
                }
            }
        }
    }

    /// `gorosh_the_dervish_reset`.
    pub(super) fn gorosh_the_dervish_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.gorosh_the_dervish_state_mut(guid) {
            s.whirlwind_timer_ms = 12_000;
            s.mortal_strike_timer_ms = 22_000;
            s.bloodlust_timer_ms = 0;
        }
    }

    /// `gorosh_the_dervish_update`: casts have
    /// no `CAST_OK` gate; timers reset unconditionally.
    pub(super) fn gorosh_the_dervish_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let whirlwind_due = {
            let Some(s) = self.gorosh_the_dervish_state_mut(guid) else {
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
            self.do_cast_spell_if_can(guid, GOROSH_SPELL_WHIRLWIND, CastTarget::SelfCast);
            if let Some(s) = self.gorosh_the_dervish_state_mut(guid) {
                s.whirlwind_timer_ms = 15_000;
            }
        }
        let mortal_due = {
            let Some(s) = self.gorosh_the_dervish_state_mut(guid) else {
                return;
            };
            if s.mortal_strike_timer_ms < diff_ms {
                true
            } else {
                s.mortal_strike_timer_ms -= diff_ms;
                false
            }
        };
        if mortal_due {
            self.do_cast_spell_if_can(guid, GOROSH_SPELL_MORTAL_STRIKE, CastTarget::Unit(victim));
            if let Some(s) = self.gorosh_the_dervish_state_mut(guid) {
                s.mortal_strike_timer_ms = 15_000;
            }
        }
        if self.creature_health_percent(guid) < 51.0 {
            let bloodlust_due = {
                let Some(s) = self.gorosh_the_dervish_state_mut(guid) else {
                    return;
                };
                if s.bloodlust_timer_ms < diff_ms {
                    true
                } else {
                    s.bloodlust_timer_ms -= diff_ms;
                    false
                }
            };
            if bloodlust_due {
                self.do_cast_spell_if_can(guid, GOROSH_SPELL_BLOODLUST, CastTarget::SelfCast);
                if let Some(s) = self.gorosh_the_dervish_state_mut(guid) {
                    s.bloodlust_timer_ms = 45_000;
                }
            }
        }
    }

    /// `grizzle_reset`.
    pub(super) fn grizzle_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.grizzle_state_mut(guid) {
            s.ground_tremor_timer_ms = 12_000;
            s.frenzy_timer_ms = 0;
        }
    }

    /// `grizzle_update`.
    pub(super) fn grizzle_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let tremor_due = {
            let Some(s) = self.grizzle_state_mut(guid) else {
                return;
            };
            if s.ground_tremor_timer_ms < diff_ms {
                true
            } else {
                s.ground_tremor_timer_ms -= diff_ms;
                false
            }
        };
        if tremor_due {
            // No `CAST_OK` gate.
            self.do_cast_spell_if_can(guid, GRIZZLE_SPELL_GROUNDTREMOR, CastTarget::SelfCast);
            if let Some(s) = self.grizzle_state_mut(guid) {
                s.ground_tremor_timer_ms = 8000;
            }
        }
        if self.creature_health_percent(guid) < 51.0 {
            let frenzy_due = {
                let Some(s) = self.grizzle_state_mut(guid) else {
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
                && self.do_cast_spell_if_can(guid, GRIZZLE_SPELL_FRENZY, CastTarget::SelfCast)
            {
                self.do_script_text(GRIZZLE_EMOTE_FRENZY, guid, None, -1);
                if let Some(s) = self.grizzle_state_mut(guid) {
                    s.frenzy_timer_ms = 15_000;
                }
            }
        }
    }

    /// `gerstahn_reset`.
    pub(super) fn gerstahn_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.gerstahn_state_mut(guid) {
            s.shadow_word_pain_timer_ms = 4000;
            s.mana_burn_timer_ms = 14_000;
            s.psychic_scream_timer_ms = 32_000;
            s.shadow_shield_timer_ms = 8000;
        }
    }

    /// `gerstahn_update`: the random casts have no `CAST_OK` gate and their timers
    /// reset unconditionally.
    pub(super) fn gerstahn_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let pain_due = {
            let Some(s) = self.gerstahn_state_mut(guid) else {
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
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) = self.select_random_hostile(guid) {
                self.do_cast_spell_if_can(
                    guid,
                    GERSTAHN_SPELL_SHADOWWORDPAIN,
                    CastTarget::Unit(target),
                );
            }
            if let Some(s) = self.gerstahn_state_mut(guid) {
                s.shadow_word_pain_timer_ms = 7000;
            }
        }
        let burn_due = {
            let Some(s) = self.gerstahn_state_mut(guid) else {
                return;
            };
            if s.mana_burn_timer_ms < diff_ms {
                true
            } else {
                s.mana_burn_timer_ms -= diff_ms;
                false
            }
        };
        if burn_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) = self.select_random_hostile(guid) {
                self.do_cast_spell_if_can(guid, GERSTAHN_SPELL_MANABURN, CastTarget::Unit(target));
            }
            if let Some(s) = self.gerstahn_state_mut(guid) {
                s.mana_burn_timer_ms = 10_000;
            }
        }
        let scream_due = {
            let Some(s) = self.gerstahn_state_mut(guid) else {
                return;
            };
            if s.psychic_scream_timer_ms < diff_ms {
                true
            } else {
                s.psychic_scream_timer_ms -= diff_ms;
                false
            }
        };
        if scream_due {
            // No `CAST_OK` gate.
            self.do_cast_spell_if_can(guid, GERSTAHN_SPELL_PSYCHICSCREAM, CastTarget::Unit(victim));
            if let Some(s) = self.gerstahn_state_mut(guid) {
                s.psychic_scream_timer_ms = 30_000;
            }
        }
        let shield_due = {
            let Some(s) = self.gerstahn_state_mut(guid) else {
                return;
            };
            if s.shadow_shield_timer_ms < diff_ms {
                true
            } else {
                s.shadow_shield_timer_ms -= diff_ms;
                false
            }
        };
        if shield_due {
            // No `CAST_OK` gate.
            self.do_cast_spell_if_can(guid, GERSTAHN_SPELL_SHADOWSHIELD, CastTarget::SelfCast);
            if let Some(s) = self.gerstahn_state_mut(guid) {
                s.shadow_shield_timer_ms = 25_000;
            }
        }
    }

    /// `magmus_reset`.
    pub(super) fn magmus_reset(&mut self, guid: ObjectGuid) {
        let was_engaged = if let Some(s) = self.magmus_state_mut(guid) {
            s.fiery_burst_timer_ms = 5000;
            s.war_stomp_timer_ms = 0;
            let engaged = s.engaged;
            s.engaged = false;
            engaged
        } else {
            false
        };
        if was_engaged {
            self.brd_set_data(BRD_TYPE_IRON_HALL, BRD_FAIL);
        }
    }

    /// `magmus_aggro`.
    pub(super) fn magmus_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if let Some(s) = self.magmus_state_mut(guid) {
            s.engaged = true;
        }
        self.brd_set_data(BRD_TYPE_IRON_HALL, IN_PROGRESS);
    }

    /// `magmus_just_died`.
    pub(super) fn magmus_just_died(&mut self, _guid: ObjectGuid) {
        self.brd_set_data(BRD_TYPE_IRON_HALL, DONE);
    }

    /// `magmus_update`: casts have no
    /// `CAST_OK` gate; timers reset unconditionally.
    pub(super) fn magmus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let fiery_due = {
            let Some(s) = self.magmus_state_mut(guid) else {
                return;
            };
            if s.fiery_burst_timer_ms < diff_ms {
                true
            } else {
                s.fiery_burst_timer_ms -= diff_ms;
                false
            }
        };
        if fiery_due {
            self.do_cast_spell_if_can(guid, MAGMUS_SPELL_FIERYBURST, CastTarget::Unit(victim));
            if let Some(s) = self.magmus_state_mut(guid) {
                s.fiery_burst_timer_ms = 6000;
            }
        }
        if self.creature_health_percent(guid) < 51.0 {
            let stomp_due = {
                let Some(s) = self.magmus_state_mut(guid) else {
                    return;
                };
                if s.war_stomp_timer_ms < diff_ms {
                    true
                } else {
                    s.war_stomp_timer_ms -= diff_ms;
                    false
                }
            };
            if stomp_due {
                self.do_cast_spell_if_can(guid, MAGMUS_SPELL_WARSTOMP, CastTarget::Unit(victim));
                if let Some(s) = self.magmus_state_mut(guid) {
                    s.war_stomp_timer_ms = 8000;
                }
            }
        }
    }

    /// `doomrel_reset`.
    pub(super) fn doomrel_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.doomrel_state_mut(guid) {
            s.shadow_volley_timer_ms = 10_000;
            s.immolate_timer_ms = 18_000;
            s.curse_of_weakness_timer_ms = 5000;
            s.demon_armor_timer_ms = 16_000;
            s.call_to_fight_timer_ms = 0;
            s.wipe_check_timer_ms = 25_000;
            s.dwarf_round = 0;
            s.has_summoned = false;
        }
    }

    /// `doomrel_just_reached_home` (already wired: dispatcher is
    /// `creature_script_just_reached_home`, `content.rs:5979`; S19e).
    pub(super) fn doomrel_just_reached_home(&mut self, _guid: ObjectGuid) {
        self.brd_set_data(BRD_TYPE_TOMB_OF_SEVEN, BRD_FAIL);
    }

    /// `doomrel_just_died` . The commented-out
    /// `SummonGameObject(169243, ...)` is dropped.
    pub(super) fn doomrel_just_died(&mut self, _guid: ObjectGuid) {
        self.brd_set_data(BRD_TYPE_TOMB_OF_SEVEN, DONE);
    }

    /// `doomrel_just_summoned`.
    pub(super) fn doomrel_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
        if let Some(target) = self.select_random_hostile(guid) {
            self.attack_start(summoned, target);
        }
    }

    /// Dwarf-for-phase as a guid lookup; phase 6 is Doomrel itself,
    /// out-of-range phases yield `None` (null). Missing instance reads
    /// yield `None` via the `brd_get_data64` accessors.
    fn doomrel_dwarf_for_phase(&self, guid: ObjectGuid, phase: u8) -> Option<ObjectGuid> {
        match phase {
            0 => self.brd_get_data64(BRD_DATA_ANGERREL),
            1 => self.brd_get_data64(BRD_DATA_SEETHREL),
            2 => self.brd_get_data64(BRD_DATA_DOPEREL),
            3 => self.brd_get_data64(BRD_DATA_GLOOMREL),
            4 => self.brd_get_data64(BRD_DATA_VILEREL),
            5 => self.brd_get_data64(BRD_DATA_HATEREL),
            6 => Some(guid),
            _ => None,
        }
    }

    /// `CallToFight`.
    fn doomrel_call_to_fight(&mut self, guid: ObjectGuid, round: u8, start_fight: bool) {
        let Some(dwarf) = self.doomrel_dwarf_for_phase(guid, round) else {
            return;
        };
        if !self.creatures.contains_key(&dwarf) {
            return;
        }
        if start_fight && self.unit_is_alive(dwarf) {
            let flags = self.object_get_field(dwarf, offsets::UNIT_FIELD_FLAGS);
            let _ = self.object_set_field(
                dwarf,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                flags & !DOOMREL_UNIT_FLAG_IMMUNE_TO_PLAYER,
            );
            // `set_faction_template_id(FACTION_HOSTILE)`;
            // `FACTION_HOSTILE`: reuses `BRD_FACTION_DARK_IRON`.
            let _ = self.object_set_field(
                dwarf,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                BRD_FACTION_DARK_IRON,
            );
            self.set_in_combat_with_zone(dwarf);
        } else {
            if !self.unit_is_alive(dwarf) {
                // `Respawn`: the dead dwarf returns now.
                self.respawn_creature(dwarf);
            }
            let _ = self.object_set_field(
                dwarf,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                DOOMREL_FACTION_NEUTRAL,
            );
        }
    }

    /// `doomrel_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn doomrel_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Tomb event driver (order: before the drive).
        if self.brd_get_data(BRD_TYPE_TOMB_OF_SEVEN) == Some(IN_PROGRESS) {
            let round = self.doomrel_state_mut(guid).map_or(0, |s| s.dwarf_round);
            if round < DOOMREL_MAX_DWARF {
                let call_due = {
                    let Some(s) = self.doomrel_state_mut(guid) else {
                        return;
                    };
                    if s.call_to_fight_timer_ms < diff_ms {
                        true
                    } else {
                        s.call_to_fight_timer_ms -= diff_ms;
                        false
                    }
                };
                if call_due {
                    self.doomrel_call_to_fight(guid, round, true);
                    if let Some(s) = self.doomrel_state_mut(guid) {
                        s.dwarf_round = s.dwarf_round.saturating_add(1);
                        s.call_to_fight_timer_ms = 30_000;
                        s.wipe_check_timer_ms = 25_000;
                    }
                }
                let wipe_due = {
                    let Some(s) = self.doomrel_state_mut(guid) else {
                        return;
                    };
                    if s.wipe_check_timer_ms < diff_ms {
                        true
                    } else {
                        s.wipe_check_timer_ms -= diff_ms;
                        false
                    }
                };
                if wipe_due {
                    // `GetDwarfForPhase(m_uiDwarfRound - 1)`: `checked_sub` keeps the `nullptr` case
                    // (`round == 0`) as `None`.
                    let dwarf = round
                        .checked_sub(1)
                        .and_then(|prev| self.doomrel_dwarf_for_phase(guid, prev));
                    if let Some(dwarf) = dwarf {
                        if self.creatures.contains_key(&dwarf)
                            && self.unit_is_alive(dwarf)
                            && (self.get_hostile_target(dwarf).is_none()
                                || self.unit_victim(dwarf).is_none())
                        {
                            self.brd_set_data(BRD_TYPE_TOMB_OF_SEVEN, BRD_FAIL);
                        }
                    }
                    if let Some(s) = self.doomrel_state_mut(guid) {
                        s.wipe_check_timer_ms = 50_000;
                    }
                }
            }
        } else if self.brd_get_data(BRD_TYPE_TOMB_OF_SEVEN) == Some(BRD_FAIL) {
            for round in 0..DOOMREL_MAX_DWARF {
                self.doomrel_call_to_fight(guid, round, false);
            }
            if let Some(s) = self.doomrel_state_mut(guid) {
                s.dwarf_round = 0;
                s.call_to_fight_timer_ms = 0;
            }
            self.brd_set_data(BRD_TYPE_TOMB_OF_SEVEN, BRD_NOT_STARTED);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let volley_due = {
            let Some(s) = self.doomrel_state_mut(guid) else {
                return;
            };
            if s.shadow_volley_timer_ms < diff_ms {
                true
            } else {
                s.shadow_volley_timer_ms -= diff_ms;
                false
            }
        };
        if volley_due {
            // No `CAST_OK` gate.
            self.do_cast_spell_if_can(
                guid,
                DOOMREL_SPELL_SHADOWBOLTVOLLEY,
                CastTarget::Unit(victim),
            );
            if let Some(s) = self.doomrel_state_mut(guid) {
                s.shadow_volley_timer_ms = 12_000;
            }
        }
        let immolate_due = {
            let Some(s) = self.doomrel_state_mut(guid) else {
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
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) = self.select_random_hostile(guid) {
                self.do_cast_spell_if_can(guid, DOOMREL_SPELL_IMMOLATE, CastTarget::Unit(target));
            }
            if let Some(s) = self.doomrel_state_mut(guid) {
                s.immolate_timer_ms = 25_000;
            }
        }
        let weakness_due = {
            let Some(s) = self.doomrel_state_mut(guid) else {
                return;
            };
            if s.curse_of_weakness_timer_ms < diff_ms {
                true
            } else {
                s.curse_of_weakness_timer_ms -= diff_ms;
                false
            }
        };
        if weakness_due {
            // No `CAST_OK` gate.
            self.do_cast_spell_if_can(
                guid,
                DOOMREL_SPELL_CURSE_OF_WEAKNESS,
                CastTarget::Unit(victim),
            );
            if let Some(s) = self.doomrel_state_mut(guid) {
                s.curse_of_weakness_timer_ms = 45_000;
            }
        }
        let armor_due = {
            let Some(s) = self.doomrel_state_mut(guid) else {
                return;
            };
            if s.demon_armor_timer_ms < diff_ms {
                true
            } else {
                s.demon_armor_timer_ms -= diff_ms;
                false
            }
        };
        if armor_due {
            // No `CAST_OK` gate.
            self.do_cast_spell_if_can(guid, DOOMREL_SPELL_DEMON_ARMOR, CastTarget::SelfCast);
            if let Some(s) = self.doomrel_state_mut(guid) {
                s.demon_armor_timer_ms = 300_000;
            }
        }
        let summon = self
            .doomrel_state_mut(guid)
            .is_some_and(|s| !s.has_summoned);
        if summon && self.creature_health_percent(guid) <= 50.0 {
            // `CastSpell(m_creature, SPELL_SUMMON_VOIDWALKERS, true)`: triggered self-cast.
            let _ = self.cast_spell(
                guid,
                DOOMREL_SPELL_SUMMON_VOIDWALKERS,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.doomrel_state_mut(guid) {
                s.has_summoned = true;
            }
        }
    }
}
