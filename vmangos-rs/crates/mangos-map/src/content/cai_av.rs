//! Alterac Valley battleground creature scripts.
//!
//! Lane `cai_av`: per-script consts + state (17 `*Ai` structs;
//! `AvTriggerQuest` is STATELESS, hooks only) and the `Map` bodies for the
//! Alterac Valley battleground scripts. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*`
//! arms) stays in the parent `content` module and routes here.
//!
//! Fork: `vmangos/src/scripts/battlegrounds/` (`battleground.cpp`,
//! `battleground_alterac.cpp`; per-script files cited in the moved census
//! lines below).

#[allow(clippy::wildcard_imports)]
use super::*;

// - npc_spirit_guide -> SpiritGuide, SpiritGuideAi, reset/update/damage_taken/attack_start(empty)/corpse_removed(NODISP) + GetData(NODISP) (battleground.cpp 47-101; empty AttackedBy dropped as no-op).
// - npc_etendard -> Etendard, EtendardAi, update (battleground.cpp 143-165).
// - npc_Vanndar -> Vanndar, VanndarAi, reset/aggro/enter_evade/move_in_line_of_sight/update (battleground_alterac.cpp 83-256).
// - npc_DrekThar -> Drekthar, DrektharAi, reset/aggro/enter_evade/move_in_line_of_sight/update (319-528).
// - npc_Balinda -> Balinda, BalindaAi, reset/aggro/move_in_line_of_sight/update (555-762).
// - npc_Galvangar -> Galvangar, GalvangarAi, reset/aggro/move_in_line_of_sight/update (787-971).
// - npc_WarMaster -> WarMaster, WarMasterAi, reset/just_died/move_in_line_of_sight/update (990-1159).
// - npc_AlteracBowman -> AlteracBowman, AlteracBowmanAi, reset/just_reached_home/move_in_line_of_sight/update (1176-1240).
// - npc_AlteracDardosh -> AlteracDardosh, AlteracDardoshAi, reset/update, NOT REGISTERED (commented out, 4971-4976) (1248-1276).
// - npc_korrak_the_bloodrager -> Korrak, KorrakAi, reset/update (1477-1511).
// - av_warrider -> AvWarRider, AvWarRiderAi, reset/just_reached_home/update (3589-3691).
// - AV_commander -> AvCommander, AvCommanderAi, reset/update (4271-4309).
// - AV_dismount -> AvDismount, AvDismountAi, reset/aggro/update (4311-4385).
// - npc_frostwolf_shaman -> FrostwolfShaman, FrostwolfShamanAi, reset/aggro/update (4394-4473).
// - npc_druid_of_the_grove -> DruidOfGrove, DruidOfGroveAi, reset/aggro/update (4475-4543).
// - AV_landmine -> AvMineNpc, AvMineNpcAi, reset/aggro/just_respawned/update (4578-4682).
// - AV_mines -> AvMines, AvMinesAi, reset/just_respawned/update + select_creature_entry helper (4686-4853).
// - npc_av_trigger_for_quest -> AvTriggerQuest, STATELESS, move_in_line_of_sight (4863-4874).
// ---- battleground.cpp enum (lines 38-45) ----

const SPIRIT_GUIDE_SPELL_HEAL_CHANNEL: u32 = 22_011;
const SPIRIT_GUIDE_SPELL_HEAL: u32 = 22_012;
const SPIRIT_GUIDE_SPELL_WAITING_TO_RESURRECT: u32 = 2584;

// ---- battleground.cpp enum (lines 111-118) ----

const ETENDARD_SPELL_SPAWN_EFFECT: u32 = 23_235;
/// `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`) for the one-shot
/// setup flag (S-41F; battleground.cpp:154-165).
const ETENDARD_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;

// ---- battleground_alterac.cpp Vanndar enum (lines 21-40) ----

const VANNDAR_SPELL_AVATAR: u32 = 19_135;
const VANNDAR_SPELL_STORMBOLT: u32 = 19_136;
const VANNDAR_SPELL_THUNDERCLAP: u32 = 15_588;
const VANNDAR_SAY_AGGRO: i32 = 10_243;
const VANNDAR_SAY_RESET: i32 = 10_373;
const VANNDAR_SAY_RAID_WIPE: i32 = 10_374;
const VANNDAR_SAY_FIGHT1: i32 = 8838;
const VANNDAR_SAY_FIGHT2: i32 = 8839;
const VANNDAR_SAY_FIGHT3: i32 = 8840;
const VANNDAR_SAY_FIGHT4: i32 = 8841;
const VANNDAR_SAY_FIGHT5: i32 = 8842;
const VANNDAR_SAY_FIGHT6: i32 = 8843;

// ---- battleground_alterac.cpp Drek'Thar enum (lines 265-282) ----

const DREKTHAR_SPELL_FRENZY: u32 = 28_747;
const DREKTHAR_SPELL_WHIRLWIND: u32 = 13_736;
const DREKTHAR_SPELL_KNOCKDOWN: u32 = 19_128;
const DREKTHAR_NPC_WOLF_A: u32 = 12_121;
const DREKTHAR_NPC_WOLF_B: u32 = 12_122;
const DREKTHAR_SAY_AGGRO: i32 = 10_245;
const DREKTHAR_SAY_RESET: i32 = 10_377;
const DREKTHAR_SAY_RAID_WIPE: i32 = 10_376;
const DREKTHAR_SAY_FIGHT1: i32 = 8844;
const DREKTHAR_SAY_FIGHT2: i32 = 8845;
const DREKTHAR_SAY_FIGHT3: i32 = 8846;
const DREKTHAR_SAY_FIGHT4: i32 = 8847;
const DREKTHAR_SAY_FIGHT5: i32 = 8848;
const DREKTHAR_SAY_FIGHT6: i32 = 8849;

// ---- battleground_alterac.cpp Balinda enum (lines 537-550) ----

const BALINDA_SPELL_FIREBALL: u32 = 20_420;
const BALINDA_SPELL_FROSTBOLT: u32 = 5530;
const BALINDA_SPELL_CONEOFCOLD: u32 = 22_746;
const BALINDA_SPELL_ARCANEEXPLO: u32 = 19_712;
const BALINDA_SPELL_POLYMORPH: u32 = 15_534;
const BALINDA_SAY_AGGRO: i32 = 10_054;
const BALINDA_SAY_HALF_HP: i32 = 10_056;
const BALINDA_SAY_RESET: i32 = 10_375;

// ---- battleground_alterac.cpp Galvangar enum (lines 770-782) ----

const GALVANGAR_SPELL_WHIRLWIND: u32 = 13_736;
const GALVANGAR_SPELL_MORTALSTRIKE: u32 = 16_856;
const GALVANGAR_SPELL_CLEAVE: u32 = 15_284;
const GALVANGAR_SPELL_FRIGHTSHOUT: u32 = 19_134;
const GALVANGAR_SAY_AGGRO: i32 = 10_055;
const GALVANGAR_SAY_HALF_HP: i32 = 10_057;
const GALVANGAR_SAY_RESET: i32 = 10_378;

// ---- battleground_alterac.cpp WarMaster enum (lines 981-988) ----

const WARMASTER_SPELL_CHARGE: u32 = 22_911;
const WARMASTER_SPELL_CLEAVE: u32 = 20_684;
const WARMASTER_SPELL_DEMORALSHOUT: u32 = 23_511;
// `SPELL_ENRAGE_WM` (8599) reuses TIMMY_SPELL_ENRAGE from content.rs (NOTE-12).
const WARMASTER_SPELL_WHIRLWIND: u32 = 13_736;

// ---- battleground_alterac.cpp Bowman enum (lines 1167-1174) ----

const BOWMAN_SPELL_SHOOT: u32 = 22_121;
const BOWMAN_SPELL_ROOT_SELF: u32 = 17_507;

// ---- battleground_alterac.cpp Korrak enum (lines 1471-1474) ----

const KORRAK_SAY_SPAWN: i32 = 9038;

// ---- battleground_alterac.cpp WarRider spells (line 3559-3561) + insult say? ----

/// War-rider patrol homes (`battleground_alterac.cpp:3627-3636`).
const WARRIDER_NPC_GUSE: u32 = 14_943;
const WARRIDER_NPC_MULVERICK: u32 = 14_945;
const WARRIDER_NPC_JEZTOR: u32 = 14_944;
const WARRIDER_NPC_SLIDORE: u32 = 14_946;
const WARRIDER_NPC_ICHMAN: u32 = 14_947;
const WARRIDER_NPC_VIPORE: u32 = 14_948;
const WARRIDER_HOME_HORDE: (f32, f32, f32) = (618.4, -87.97, 85.77);
const WARRIDER_HOME_ALLIANCE: (f32, f32, f32) = (-1311.53, -355.28, 130.93);

const WARRIDER_SPELL_FIREBALL: u32 = 22_088;
const WARRIDER_SPELL_FIREBALL_VOLLEY: u32 = 15_285;
const WARRIDER_SPELL_STUN_BOMB: u32 = 21_188;

// ---- battleground_alterac.cpp commander/lieutenant/mount enum (lines 4237-4268) ----

// Dropped (entry-gated NOTE-4/5, values kept for the bind step): commanders
// RANDOLPH 13139, DARDOSH 13140, MULFORT 13153, LOUIS 13154, DUFFY 13319,
// KARL 13320, MORTIMER 13318, MALGOR 13152; mounts KODO 14348, HORSE 14337,
// STRIDER 6569, WOLF 14334, RAM 14577, SKELETAL_HORSE 10672, RAPTOR 14388,
// NIGHTSABER 9991.
const AV_SPELL_GRIP_OF_COMMAND: u32 = 21_172;
// Entry-gated dismount mounts (battleground_alterac.cpp:4237-4268,
// 4322-4346; S-41F): lieutenant/commander entry to mount display.
const AV_NPC_LONADIN: u32 = 13_299;
const AV_NPC_VOLTALAR: u32 = 13_144;
const AV_NPC_LEWIS: u32 = 13_147;
const AV_NPC_STOUTHANDLE: u32 = 13_297;
const AV_NPC_MORTIMER: u32 = 13_318;
const AV_NPC_RUGBA: u32 = 13_137;
const AV_NPC_MALGOR: u32 = 13_152;
const AV_NPC_GREYWAND: u32 = 13_298;
const AV_NPC_STRONGHOOF: u32 = 13_143;
const AV_NPC_LARGENT: u32 = 13_296;
const AV_NPC_SPENCER: u32 = 13_138;
const AV_NPC_MANCUSO: u32 = 13_300;
const AV_MOUNT_NIGHTSABER: u32 = 9991;
const AV_MOUNT_WAR_RAPTOR: u32 = 14_388;
const AV_MOUNT_SKELETAL_HORSE: u32 = 10_672;
const AV_MOUNT_WAR_RAM: u32 = 14_577;
const AV_MOUNT_WAR_WOLF: u32 = 14_334;
const AV_MOUNT_WAR_BLUE_STRIDER: u32 = 6569;
const AV_MOUNT_WAR_KODO: u32 = 14_348;
const AV_MOUNT_WAR_HORSE: u32 = 14_337;

// ---- battleground_alterac.cpp Frostwolf/Druid shared spells (lines 1515-1531, 4387-4391) ----

// Dropped (escort-class spells, values kept): CHAIN_LIGHTNING 16006,
// EARTHBIND_TOTEM 15786, LIGHTNING_BOLT 15234, REJUVENATION 15981,
// FLAME_SHOCK 15616.
/// `AV_INVOCATION_SPELL` (`battleground_alterac.cpp:4390`) for the
/// shaman/druid channeling arms (S-41F).
const AV_SPELL_INVOCATION: u32 = 11_206;
const AV_SPELL_HEALING_WAVE: u32 = 12_492;
const AV_SPELL_ENTANGLING_ROOTS: u32 = 22_127;
const AV_SPELL_STARFIRE: u32 = 21_668;
const AV_SPELL_THORNS: u32 = 22_128;
const AV_SPELL_FROST_SHOCK: u32 = 21_401;
const AV_SPELL_LIGHTNING_SHIELD: u32 = 12_550;

// ---- battleground_alterac.cpp mine spells (lines 4571-4576) ----

const AVMINE_SPELL_BOMB: u32 = 9143;
// Dropped (player-scan NEEDS, value kept): AVMINE_SPELL_FLASH_BOMB 29419.
const AVMINE_SPELL_LANDMINE: u32 = 22_498;

// ===== state structs: battlegrounds =====

/// `npc_spirit_guideAI` state (battleground.cpp 47-101).
pub(crate) struct SpiritGuideAi {
    rez_timer_ms: u32,
}

impl SpiritGuideAi {
    pub(super) fn new() -> Self {
        Self { rez_timer_ms: 0 }
    }
}

/// `npc_etendardAI` state (battleground.cpp 143-165).
/// `m_bAutoRepeatSpell` reads the template `spells[0]` at bind (NOTE-4).
pub(crate) struct EtendardAi {
    spawned: bool,
    auto_repeat_spell: u32,
}

impl EtendardAi {
    pub(super) fn new() -> Self {
        Self {
            spawned: false,
            auto_repeat_spell: 0,
        }
    }
}

/// `npc_VanndarAI` state (`battleground_alterac.cpp` 83-120).
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct VanndarAi {
    global_cd_ms: u32,
    avatar_timer_ms: u32,
    stormbolt_timer_ms: u32,
    thunderclap_timer_ms: u32,
    aggro_say: bool,
    combat1: bool,
    combat2: bool,
    combat3: bool,
    combat4: bool,
    combat5: bool,
    leashed: bool,
}

impl VanndarAi {
    pub(super) fn new() -> Self {
        Self {
            global_cd_ms: 0,
            avatar_timer_ms: 0,
            stormbolt_timer_ms: 8000,
            thunderclap_timer_ms: 5000,
            aggro_say: true,
            combat1: true,
            combat2: true,
            combat3: true,
            combat4: true,
            combat5: true,
            leashed: false,
        }
    }
}

/// `npc_DrekTharAI` state (`battleground_alterac.cpp` 319-373).
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct DrektharAi {
    global_cd_ms: u32,
    whirlwind_timer_ms: u32,
    knockdown_timer_ms: u32,
    frenzy_timer_ms: u32,
    whirlwind_active_ms: u32,
    aggro_say: bool,
    combat1: bool,
    combat2: bool,
    combat3: bool,
    combat4: bool,
    combat5: bool,
    leashed: bool,
}

impl DrektharAi {
    pub(super) fn new() -> Self {
        Self {
            global_cd_ms: 0,
            whirlwind_timer_ms: 0,
            knockdown_timer_ms: 18_000,
            frenzy_timer_ms: 1000,
            whirlwind_active_ms: 0,
            aggro_say: true,
            combat1: true,
            combat2: true,
            combat3: true,
            combat4: true,
            combat5: true,
            leashed: false,
        }
    }
}

/// `npc_BalindaAI` state (`battleground_alterac.cpp` 555-591).
pub(crate) struct BalindaAi {
    global_cd_ms: u32,
    fireball_timer_ms: u32,
    frostbolt_timer_ms: u32,
    cone_timer_ms: u32,
    arcane_explo_timer_ms: u32,
    polymorph_timer_ms: u32,
    say_half: bool,
    say_aggro: bool,
    reset_said: bool,
}

impl BalindaAi {
    pub(super) fn new() -> Self {
        Self {
            global_cd_ms: 0,
            fireball_timer_ms: 0,
            frostbolt_timer_ms: 0,
            cone_timer_ms: 1500,
            arcane_explo_timer_ms: 2000,
            polymorph_timer_ms: 1750,
            say_half: true,
            say_aggro: true,
            reset_said: false,
        }
    }
}

/// `npc_GalvangarAI` state (`battleground_alterac.cpp` 787-830).
pub(crate) struct GalvangarAi {
    global_cd_ms: u32,
    whirlwind_timer_ms: u32,
    mortal_strike_timer_ms: u32,
    cleave_timer_ms: u32,
    fright_shout_timer_ms: u32,
    whirlwind_active_ms: u32,
    say_half: bool,
    say_aggro: bool,
    reset_said: bool,
}

impl GalvangarAi {
    pub(super) fn new() -> Self {
        Self {
            global_cd_ms: 0,
            whirlwind_timer_ms: 0,
            mortal_strike_timer_ms: 7000,
            cleave_timer_ms: 4000,
            fright_shout_timer_ms: 0,
            whirlwind_active_ms: 0,
            say_half: true,
            say_aggro: true,
            reset_said: false,
        }
    }
}

/// `npc_WarMasterAI` state (`battleground_alterac.cpp` 990-1018).
pub(crate) struct WarMasterAi {
    global_cd_ms: u32,
    charge_timer_ms: u32,
    cleave_timer_ms: u32,
    shout_timer_ms: u32,
    whirlwind_timer_ms: u32,
    whirlwind_active_ms: u32,
    enrage_timer_ms: u32,
    is_killed: bool,
}

impl WarMasterAi {
    pub(super) fn new() -> Self {
        Self {
            global_cd_ms: 0,
            charge_timer_ms: 0,
            cleave_timer_ms: 8000,
            shout_timer_ms: 4000,
            whirlwind_timer_ms: 12_000,
            whirlwind_active_ms: 0,
            enrage_timer_ms: 0,
            is_killed: false,
        }
    }
}

/// `npc_AlteracBowmanAI` state (`battleground_alterac.cpp` 1176-1193).
pub(crate) struct AlteracBowmanAi {
    shoot_timer_ms: u32,
    reset_timer_ms: u32,
}

impl AlteracBowmanAi {
    pub(super) fn new() -> Self {
        Self {
            shoot_timer_ms: 100,
            reset_timer_ms: 3000,
        }
    }
}

/// `npc_AlteracDardoshAI` state (`battleground_alterac.cpp` 1248-1259).
pub(crate) struct AlteracDardoshAi {
    cleave_timer_ms: u32,
}

impl AlteracDardoshAi {
    #[allow(dead_code)] // variant never constructed (unregistered in fork)
    pub(super) fn new() -> Self {
        Self {
            cleave_timer_ms: 1000,
        }
    }
}

/// `npc_korrak_the_bloodragerAI` state (`battleground_alterac.cpp` 1477-1511).
pub(crate) struct KorrakAi {
    appeared: bool,
    yelled: bool,
}

impl KorrakAi {
    pub(super) fn new() -> Self {
        Self {
            appeared: false,
            yelled: false,
        }
    }
}

/// `AV_WarRiderAI` state (`battleground_alterac.cpp` 3589-3617).
/// `m_uiCurrentWaypoint`/`isAttacking` are write-only in the fork (dropped);
/// the one-shot `m_uiTimerGoDown` arm is folded into `moving_to_point`.
pub(crate) struct AvWarRiderAi {
    fireball_timer_ms: u32,
    volley_timer_ms: u32,
    stun_bomb_timer_ms: u32,
    moving_to_point: bool,
}

impl AvWarRiderAi {
    pub(super) fn new() -> Self {
        Self {
            fireball_timer_ms: 0,
            volley_timer_ms: 8000,
            stun_bomb_timer_ms: 13_000,
            moving_to_point: false,
        }
    }
}

/// `AV_CommanderAI` state (`battleground_alterac.cpp` 4271-4281).
pub(crate) struct AvCommanderAi {
    grip_timer_ms: u32,
}

impl AvCommanderAi {
    pub(super) fn new() -> Self {
        Self { grip_timer_ms: 0 }
    }
}

/// `AV_DismountAI` state (`battleground_alterac.cpp` 4311-4359).
/// `m_uiMount` is entry-gated and consumed by NOTE-5 mount helpers only
/// (dropped; mapping kept in the `av_dismount_reset` NEEDS comment).
pub(crate) struct AvDismountAi {
    grip_timer_ms: u32,
}

impl AvDismountAi {
    pub(super) fn new() -> Self {
        Self { grip_timer_ms: 0 }
    }
}

/// `FrostwolfShamanAI` state (`battleground_alterac.cpp` 4394-4420).
/// `m_uiLightningShield_Timer` is never set by the fork ctor/`Reset`
/// (indeterminate); transcribed as 0 in `new()`. `b_isUsingMount`/`b_isChanneling`
/// feed NOTE-5 helpers only (dropped; transitions noted at `aggro`).
pub(crate) struct FrostwolfShamanAi {
    frost_shock_timer_ms: u32,
    healing_wave_timer_ms: u32,
    lightning_shield_timer_ms: u32,
    first_aggro: bool,
}

impl FrostwolfShamanAi {
    pub(super) fn new() -> Self {
        Self {
            frost_shock_timer_ms: 5000,
            healing_wave_timer_ms: 0,
            lightning_shield_timer_ms: 0,
            first_aggro: true,
        }
    }
}

/// `DruidOfTheGroveAI` state (`battleground_alterac.cpp` 4475-4501).
/// `b_isUsingMount`/`b_isChanneling` dropped like the shaman's.
pub(crate) struct DruidOfGroveAi {
    roots_timer_ms: u32,
    starfire_timer_ms: u32,
    #[allow(dead_code)] // fork timer; read side unmodeled
    thorns_timer_ms: u32,
    first_aggro: bool,
}

impl DruidOfGroveAi {
    pub(super) fn new() -> Self {
        Self {
            roots_timer_ms: 3000,
            starfire_timer_ms: 0,
            thorns_timer_ms: 0,
            first_aggro: true,
        }
    }
}

/// `MineNPC_AI` state (`battleground_alterac.cpp` 4578-4593).
pub(crate) struct AvMineNpcAi {
    bomb_launched: bool,
    bomb_timer_ms: u32,
    flash_bomb_timer_ms: u32,
    landmine_timer_ms: u32,
}

impl AvMineNpcAi {
    pub(super) fn new() -> Self {
        Self {
            bomb_launched: false,
            bomb_timer_ms: 2700,
            flash_bomb_timer_ms: 5000,
            landmine_timer_ms: 9000,
        }
    }
}

/// `AV_mineNpcAI` state (`battleground_alterac.cpp` 4686-4700).
/// `m_destX/Y/Z` are write-only (dropped); `m_originalEntry` gates upgrades.
pub(crate) struct AvMinesAi {
    original_entry: u32,
}

impl AvMinesAi {
    pub(super) fn new() -> Self {
        Self { original_entry: 0 }
    }
}

// ---- `impl Map` creature-script bodies ----

impl Map {
    fn spirit_guide_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SpiritGuideAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SpiritGuide(s)) => Some(s),
            _ => None,
        })
    }

    fn etendard_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut EtendardAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Etendard(s)) => Some(s),
            _ => None,
        })
    }

    fn vanndar_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VanndarAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Vanndar(s)) => Some(s),
            _ => None,
        })
    }

    fn drekthar_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DrektharAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Drekthar(s)) => Some(s),
            _ => None,
        })
    }

    fn balinda_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BalindaAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Balinda(s)) => Some(s),
            _ => None,
        })
    }

    fn galvangar_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GalvangarAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Galvangar(s)) => Some(s),
            _ => None,
        })
    }

    fn war_master_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut WarMasterAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::WarMaster(s)) => Some(s),
            _ => None,
        })
    }

    fn bowman_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AlteracBowmanAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::AlteracBowman(s)) => Some(s),
            _ => None,
        })
    }

    fn dardosh_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AlteracDardoshAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::AlteracDardosh(s)) => Some(s),
            _ => None,
        })
    }

    fn korrak_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KorrakAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Korrak(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_spirit_guideAI::Reset` (empty) + ctor `uiTimerRez = 0`.
    pub(super) fn spirit_guide_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.spirit_guide_state_mut(guid) {
            s.rez_timer_ms = 0;
        }
    }

    /// `npc_spirit_guideAI::UpdateAI` (battleground.cpp 62-73). No hostile
    /// check in the fork (runs out of combat).
    pub(super) fn spirit_guide_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.spirit_guide_state_mut(guid) else {
                return;
            };
            if s.rez_timer_ms < diff_ms {
                true
            } else {
                s.rez_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Fork `InterruptNonMeleeSpells(true)` before the casts.
            // Fork casts are triggered/non-triggered `CastSpell` (not
            // `DoCastSpellIfCan`); triggered-ness is not modeled here.
            self.interrupt_non_melee_spells(guid, true, 0);
            self.do_cast_spell_if_can(guid, SPIRIT_GUIDE_SPELL_HEAL, CastTarget::SelfCast);
            self.do_cast_spell_if_can(guid, SPIRIT_GUIDE_SPELL_HEAL_CHANNEL, CastTarget::SelfCast);
            if let Some(s) = self.spirit_guide_state_mut(guid) {
                s.rez_timer_ms = 30_000;
            }
        }
    }

    /// `npc_spirit_guideAI::DamageTaken`: immune (`damage = 0`).
    #[allow(clippy::unused_self)]
    pub(super) fn spirit_guide_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        let _ = guid;
        *damage = 0;
    }

    /// `npc_spirit_guideAI::AttackStart` (empty override; its presence replaces
    /// the drive chase sync) and `AttackedBy` (empty; no combat).
    #[allow(clippy::unused_self)]
    pub(super) fn spirit_guide_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    /// `npc_spirit_guideAI::CorpseRemoved` (battleground.cpp 75-94).
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the corpse-remove path (no dispatcher yet)
    fn spirit_guide_corpse_removed(&mut self, guid: ObjectGuid) {
        let Some(me) = self.unit_position(guid) else {
            return;
        };
        // NEEDS-MAP-HELPER: fork repops dead players within 20.0 carrying the
        // waiting aura (`RepopAtGraveyard`); no player aura/repop helpers found.
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            if self.unit_is_alive(player) {
                continue;
            }
            if let Some(pp) = self.object_position(player) {
                let dx = pp.x - me.x;
                let dy = pp.y - me.y;
                if dx * dx + dy * dy <= 20.0 * 20.0 {
                    let _ = SPIRIT_GUIDE_SPELL_WAITING_TO_RESURRECT;
                }
            }
        }
    }

    /// `npc_spirit_guideAI::GetData` (battleground.cpp 60).
    /// NO-DISPATCHER-YET (unlisted virtual; BG code reads `uiTimerRez`).
    #[allow(dead_code)] // read by the battleground code (no dispatcher yet)
    fn spirit_guide_get_data(&self, guid: ObjectGuid) -> u32 {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::SpiritGuide(s)) => Some(s.rez_timer_ms),
                _ => None,
            })
            .unwrap_or(0)
    }

    /// `npc_etendardAI::UpdateAI` (battleground.cpp 154-165). `NullCreatureAI`:
    /// no hostile check, one-shot setup.
    pub(super) fn etendard_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        let spell = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Etendard(s)) => Some(s.auto_repeat_spell),
                _ => None,
            })
            .unwrap_or(0);
        let spawned = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Etendard(s)) if s.spawned),
        );
        if !spawned {
            // Fork one-shot setup (battleground.cpp:154-165): untouchable
            // flag plus idle default movement.
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                ETENDARD_UNIT_FLAG_IMMUNE_TO_NPC,
            );
            if let Some(c) = self.creatures.get_mut(&guid) {
                c.default_movement_type = crate::motion::IDLE_MOTION_TYPE;
            }
            self.do_cast_spell_if_can(guid, ETENDARD_SPELL_SPAWN_EFFECT, CastTarget::SelfCast);
            if spell != 0 {
                self.do_cast_spell_if_can(guid, spell, CastTarget::SelfCast);
            }
            if let Some(s) = self.etendard_state_mut(guid) {
                s.spawned = true;
            }
        }
    }

    /// `vandar_fight_texts[urand(0, 5)]` (`battleground_alterac.cpp` 42).
    fn vanndar_fight_text(&mut self) -> i32 {
        match self.rng.urand(0, 5) {
            0 => VANNDAR_SAY_FIGHT1,
            1 => VANNDAR_SAY_FIGHT2,
            2 => VANNDAR_SAY_FIGHT3,
            3 => VANNDAR_SAY_FIGHT4,
            4 => VANNDAR_SAY_FIGHT5,
            _ => VANNDAR_SAY_FIGHT6,
        }
    }

    /// `npc_VanndarAI::Reset` (`battleground_alterac.cpp` 105-120).
    pub(super) fn vanndar_reset(&mut self, guid: ObjectGuid) {
        let avatar = self.rng.urand(12_000, 20_000);
        if let Some(s) = self.vanndar_state_mut(guid) {
            s.global_cd_ms = 0;
            s.avatar_timer_ms = avatar;
            s.stormbolt_timer_ms = 8000;
            s.thunderclap_timer_ms = 5000;
            s.aggro_say = true;
            s.leashed = false;
            s.combat1 = true;
            s.combat2 = true;
            s.combat3 = true;
            s.combat4 = true;
            s.combat5 = true;
        }
        if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
    }

    /// `npc_VanndarAI::EnterEvadeMode` pre-base (122-131).
    pub(super) fn vanndar_enter_evade(&mut self, guid: ObjectGuid) {
        let leashed = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Vanndar(s)) if s.leashed),
        );
        if leashed {
            self.do_script_text(VANNDAR_SAY_RESET, guid, None, -1);
        } else {
            self.do_script_text(VANNDAR_SAY_RAID_WIPE, guid, None, -1);
        }
        if let Some(s) = self.vanndar_state_mut(guid) {
            s.leashed = false;
        }
    }

    /// `npc_VanndarAI::Aggro` (133-140).
    pub(super) fn vanndar_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let say = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Vanndar(s)) if s.aggro_say),
        );
        if say {
            self.do_script_text(VANNDAR_SAY_AGGRO, guid, None, -1);
            if let Some(s) = self.vanndar_state_mut(guid) {
                s.aggro_say = false;
            }
        }
    }

    /// `npc_VanndarAI::MoveInLineOfSight` (142-149): 23.0 aggro radius.
    pub(super) fn vanndar_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 23.0 * 23.0
            }
            _ => false,
        };
        // NEEDS-MAP-HELPER: fork `IsHostileTo` faction check.
        if near {
            self.attack_start(guid, who);
        }
    }

    /// `npc_VanndarAI::UpdateAI` (151-255).
    #[allow(clippy::too_many_lines)]
    pub(super) fn vanndar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Leash runs BEFORE the drive in the fork (153-162).
        // Leash is fork-gated on `GetMapId() == MAP_ALTERAC_VALLEY` (30).
        let out = self.id() == 30
            && match self.unit_position(guid) {
                Some(p) => {
                    let dx = p.x - 722.4;
                    let dy = p.y - (-11.0);
                    dx * dx + dy * dy > 35.0 * 35.0
                }
                None => false,
            };
        if out {
            // Fork `CombatStop()` is subsumed by `enter_evade_mode` below
            // (superset: stop + threat wipe + home walk); heal/unroot kept.
            let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
            self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
            if let Some(u) = self.unit_base_mut(guid) {
                u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
            if let Some(s) = self.vanndar_state_mut(guid) {
                s.leashed = true;
            }
            self.enter_evade_mode(guid);
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Global cooldown (167-176): `IsNonMeleeSpellCasted` -> active-cast check.
        let is_casting = self.bot_casting_spell(guid).is_some();
        if let Some(s) = self.vanndar_state_mut(guid) {
            if s.global_cd_ms > diff_ms {
                s.global_cd_ms -= diff_ms;
            } else if is_casting {
                s.global_cd_ms = 1;
            } else {
                s.global_cd_ms = 0;
            }
        }
        let avatar_due = {
            let Some(s) = self.vanndar_state_mut(guid) else {
                return;
            };
            if s.avatar_timer_ms < diff_ms {
                true
            } else {
                s.avatar_timer_ms -= diff_ms;
                false
            }
        };
        if avatar_due {
            let gcd = self.vanndar_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(guid, VANNDAR_SPELL_AVATAR, CastTarget::SelfCast)
            {
                let next = self.rng.urand(20_000, 30_000);
                if let Some(s) = self.vanndar_state_mut(guid) {
                    s.avatar_timer_ms = next;
                    s.global_cd_ms = 1000;
                }
            }
        }
        let storm_due = {
            let Some(s) = self.vanndar_state_mut(guid) else {
                return;
            };
            if s.stormbolt_timer_ms < diff_ms {
                true
            } else {
                s.stormbolt_timer_ms -= diff_ms;
                false
            }
        };
        if storm_due {
            let gcd = self.vanndar_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(
                    guid,
                    VANNDAR_SPELL_STORMBOLT,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(8000, 10_000);
                if let Some(s) = self.vanndar_state_mut(guid) {
                    s.stormbolt_timer_ms = next;
                    s.global_cd_ms = 1000;
                }
            }
        }
        let thunder_due = {
            let Some(s) = self.vanndar_state_mut(guid) else {
                return;
            };
            if s.thunderclap_timer_ms < diff_ms {
                true
            } else {
                s.thunderclap_timer_ms -= diff_ms;
                false
            }
        };
        if thunder_due {
            let gcd = self.vanndar_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(guid, VANNDAR_SPELL_THUNDERCLAP, CastTarget::SelfCast)
            {
                let next = self.rng.urand(5000, 8000);
                if let Some(s) = self.vanndar_state_mut(guid) {
                    s.thunderclap_timer_ms = next;
                    s.global_cd_ms = 1000;
                }
            }
        }
        // Health-percent fight texts (223-251).
        for (threshold, flag) in [
            (80.0_f32, 1),
            (60.0_f32, 2),
            (40.0_f32, 3),
            (20.0_f32, 4),
            (5.0_f32, 5),
        ] {
            let pending = self.ai.get(&guid).is_some_and(|ai| match &ai.script {
                Some(CreatureScriptAi::Vanndar(s)) => match flag {
                    1 => s.combat1,
                    2 => s.combat2,
                    3 => s.combat3,
                    4 => s.combat4,
                    _ => s.combat5,
                },
                _ => false,
            });
            if pending && self.creature_health_percent(guid) < threshold {
                let text = self.vanndar_fight_text();
                self.do_script_text(text, guid, None, -1);
                if let Some(s) = self.vanndar_state_mut(guid) {
                    match flag {
                        1 => s.combat1 = false,
                        2 => s.combat2 = false,
                        3 => s.combat3 = false,
                        4 => s.combat4 = false,
                        _ => s.combat5 = false,
                    }
                }
            }
        }
        // NEEDS-MAP-HELPER: fork `AggroLinkedMobsIfNeeded()` (linked entries
        // 13333 + 14762-14769 inherit the threat list); no threat-list-copy helper.
    }

    /// `drekthar_fight_texts[urand(0, 5)]` (`battleground_alterac.cpp` 284).
    fn drekthar_fight_text(&mut self) -> i32 {
        match self.rng.urand(0, 5) {
            0 => DREKTHAR_SAY_FIGHT1,
            1 => DREKTHAR_SAY_FIGHT2,
            2 => DREKTHAR_SAY_FIGHT3,
            3 => DREKTHAR_SAY_FIGHT4,
            4 => DREKTHAR_SAY_FIGHT5,
            _ => DREKTHAR_SAY_FIGHT6,
        }
    }

    /// `npc_DrekTharAI::Reset` (343-373).
    pub(super) fn drekthar_reset(&mut self, guid: ObjectGuid) {
        let whirlwind = self.rng.urand(8000, 12_000);
        if let Some(s) = self.drekthar_state_mut(guid) {
            s.global_cd_ms = 0;
            s.whirlwind_timer_ms = whirlwind;
            s.whirlwind_active_ms = 0;
            s.knockdown_timer_ms = 18_000;
            s.frenzy_timer_ms = 1000;
            s.aggro_say = true;
            s.leashed = false;
            s.combat1 = true;
            s.combat2 = true;
            s.combat3 = true;
            s.combat4 = true;
            s.combat5 = true;
        }
        if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        self.cancel_aura(guid, DREKTHAR_SPELL_FRENZY);
        // Dead-wolf `Respawn()` sweep within 100y (`npc_DrekTharAI::Reset` 343-373).
        let me = self.unit_position(guid).unwrap_or_default();
        for entry in [DREKTHAR_NPC_WOLF_A, DREKTHAR_NPC_WOLF_B] {
            for wolf in self.creatures_with_entry_in_radius(entry, me, 100.0) {
                if !self.unit_is_alive(wolf) {
                    self.respawn_creature(wolf);
                }
            }
        }
    }

    /// `npc_DrekTharAI::EnterEvadeMode` pre-base (375-384).
    pub(super) fn drekthar_enter_evade(&mut self, guid: ObjectGuid) {
        let leashed = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Drekthar(s)) if s.leashed),
        );
        if leashed {
            self.do_script_text(DREKTHAR_SAY_RESET, guid, None, -1);
        } else {
            self.do_script_text(DREKTHAR_SAY_RAID_WIPE, guid, None, -1);
        }
        if let Some(s) = self.drekthar_state_mut(guid) {
            s.leashed = false;
        }
    }

    /// `npc_DrekTharAI::Aggro` (386-393).
    pub(super) fn drekthar_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let say = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Drekthar(s)) if s.aggro_say),
        );
        if say {
            self.do_script_text(DREKTHAR_SAY_AGGRO, guid, None, -1);
            if let Some(s) = self.drekthar_state_mut(guid) {
                s.aggro_say = false;
            }
        }
    }

    /// `npc_DrekTharAI::MoveInLineOfSight` (395-402): 22.0 aggro radius.
    pub(super) fn drekthar_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 22.0 * 22.0
            }
            _ => false,
        };
        // NEEDS-MAP-HELPER: fork `IsHostileTo` faction check.
        if near {
            self.attack_start(guid, who);
        }
    }

    /// `npc_DrekTharAI::UpdateAI` (404-527).
    #[allow(clippy::too_many_lines)]
    pub(super) fn drekthar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Leash runs BEFORE the timers/drive in the fork (406-417).
        // Leash is fork-gated on `GetMapId() == MAP_ALTERAC_VALLEY` (30).
        let out = self.id() == 30
            && match self.unit_position(guid) {
                Some(p) => {
                    let dx = p.x - (-1_370.9);
                    let dy = p.y - (-219.8);
                    dx * dx + dy * dy > 33.0 * 33.0
                }
                None => false,
            };
        if out {
            // Fork `CombatStop()` is subsumed by `enter_evade_mode` below
            // (superset: stop + threat wipe + home walk); heal/unroot kept.
            let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
            self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
            if let Some(u) = self.unit_base_mut(guid) {
                u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
            if let Some(s) = self.drekthar_state_mut(guid) {
                s.leashed = true;
            }
            self.enter_evade_mode(guid);
            return;
        }
        // Whirlwind-active countdown ticks before the drive (419-422).
        if let Some(s) = self.drekthar_state_mut(guid) {
            if s.whirlwind_active_ms < diff_ms {
                s.whirlwind_active_ms = 0;
            } else {
                s.whirlwind_active_ms -= diff_ms;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let is_casting = self.bot_casting_spell(guid).is_some();
        if let Some(s) = self.drekthar_state_mut(guid) {
            if s.global_cd_ms > diff_ms {
                s.global_cd_ms -= diff_ms;
            } else if is_casting {
                s.global_cd_ms = 1;
            } else {
                s.global_cd_ms = 0;
            }
        }
        // Root mirrors whirlwind-active (438-447; ROOT does not gate Rust motion
        // yet, so the cast also `stop_moving`s like the herod whirlwind arm).
        let whirling = self
            .drekthar_state_mut(guid)
            .map_or(0, |s| s.whirlwind_active_ms)
            != 0;
        if whirling {
            if let Some(u) = self.unit_base_mut(guid) {
                u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
            self.stop_moving(guid);
        } else if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        let whirl_due = {
            let Some(s) = self.drekthar_state_mut(guid) else {
                return;
            };
            if s.whirlwind_timer_ms < diff_ms {
                true
            } else {
                s.whirlwind_timer_ms -= diff_ms;
                false
            }
        };
        if whirl_due {
            let gcd = self.drekthar_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(guid, DREKTHAR_SPELL_WHIRLWIND, CastTarget::SelfCast)
            {
                let next = self.rng.urand(12_000, 16_000);
                if let Some(s) = self.drekthar_state_mut(guid) {
                    s.whirlwind_timer_ms = next;
                    s.whirlwind_active_ms = 2000;
                    s.global_cd_ms = 2000;
                }
            }
        }
        let knock_due = {
            let Some(s) = self.drekthar_state_mut(guid) else {
                return;
            };
            if s.knockdown_timer_ms < diff_ms {
                true
            } else {
                s.knockdown_timer_ms -= diff_ms;
                false
            }
        };
        if knock_due {
            let gcd = self.drekthar_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(
                    guid,
                    DREKTHAR_SPELL_KNOCKDOWN,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(16_000, 24_000);
                if let Some(s) = self.drekthar_state_mut(guid) {
                    s.knockdown_timer_ms = next;
                    s.global_cd_ms = 1000;
                }
            }
        }
        let frenzy_due = {
            let Some(s) = self.drekthar_state_mut(guid) else {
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
            let gcd = self.drekthar_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.creature_health_percent(guid) <= 30.0
                && self.do_cast_spell_if_can(guid, DREKTHAR_SPELL_FRENZY, CastTarget::SelfCast)
            {
                if let Some(s) = self.drekthar_state_mut(guid) {
                    s.frenzy_timer_ms = 120_000;
                    s.global_cd_ms = 1000;
                }
            }
        }
        for (threshold, flag) in [
            (80.0_f32, 1),
            (60.0_f32, 2),
            (40.0_f32, 3),
            (20.0_f32, 4),
            (5.0_f32, 5),
        ] {
            let pending = self.ai.get(&guid).is_some_and(|ai| match &ai.script {
                Some(CreatureScriptAi::Drekthar(s)) => match flag {
                    1 => s.combat1,
                    2 => s.combat2,
                    3 => s.combat3,
                    4 => s.combat4,
                    _ => s.combat5,
                },
                _ => false,
            });
            if pending && self.creature_health_percent(guid) < threshold {
                let text = self.drekthar_fight_text();
                self.do_script_text(text, guid, None, -1);
                if let Some(s) = self.drekthar_state_mut(guid) {
                    match flag {
                        1 => s.combat1 = false,
                        2 => s.combat2 = false,
                        3 => s.combat3 = false,
                        4 => s.combat4 = false,
                        _ => s.combat5 = false,
                    }
                }
            }
        }
        // NEEDS-MAP-HELPER: fork `AggroLinkedMobsIfNeeded()` (linked entries
        // 12121, 12122 + 14772-14777); no threat-list-copy helper.
    }

    /// `npc_BalindaAI::Reset` (576-591).
    pub(super) fn balinda_reset(&mut self, guid: ObjectGuid) {
        let said = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Balinda(s)) if s.reset_said),
        );
        if said {
            self.do_script_text(BALINDA_SAY_RESET, guid, None, -1);
        }
        if let Some(s) = self.balinda_state_mut(guid) {
            s.global_cd_ms = 0;
            s.fireball_timer_ms = 0;
            s.frostbolt_timer_ms = 0;
            s.cone_timer_ms = 1500;
            s.arcane_explo_timer_ms = 2000;
            s.polymorph_timer_ms = 1750;
            s.reset_said = true;
            s.say_half = true;
            s.say_aggro = true;
        }
        if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
    }

    /// `npc_BalindaAI::MoveInLineOfSight` (593-600): 28.0 aggro radius.
    pub(super) fn balinda_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // Fork `IsHostileTo` (faction reaction): entry 11949 is
        // the Stormpike captain; for players that is Horde-team
        // only. The drive only feeds players (fork also fires
        // for other units).
        if self
            .player(who)
            .is_none_or(|p| p.team != mangos_entities::unit::Team::Horde)
        {
            return;
        }
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                let dz = a.z - b.z;
                dx * dx + dy * dy + dz * dz < 28.0 * 28.0
            }
            _ => false,
        };
        if near {
            self.attack_start(guid, who);
        }
    }

    /// `npc_BalindaAI::Aggro` (602-609).
    pub(super) fn balinda_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let say = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Balinda(s)) if s.say_aggro),
        );
        if say {
            self.do_script_text(BALINDA_SAY_AGGRO, guid, None, -1);
            if let Some(s) = self.balinda_state_mut(guid) {
                s.say_aggro = false;
            }
        }
    }

    /// `npc_BalindaAI::UpdateAI` (611-761).
    #[allow(clippy::too_many_lines)]
    pub(super) fn balinda_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Fork checks the hostile target BEFORE the leash (611-624).
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Fork gates the leash on `MAP_ALTERAC_VALLEY` (30).
        let out = self.id() == 30
            && match self.unit_position(guid) {
                Some(p) => {
                    let dx = p.x - (-57.7);
                    let dy = p.y - (-286.6);
                    dx * dx + dy * dy > 45.0 * 45.0
                }
                None => false,
            };
        if out {
            // Fork `CombatStop()` is subsumed by `enter_evade_mode` below
            // (superset: stop + threat wipe + home walk); heal/unroot kept.
            let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
            self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
            if let Some(u) = self.unit_base_mut(guid) {
                u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
            self.enter_evade_mode(guid);
            return;
        }
        let half_pending = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Balinda(s)) if s.say_half),
        );
        if half_pending && self.creature_health_percent(guid) < 50.0 {
            self.do_script_text(BALINDA_SAY_HALF_HP, guid, None, -1);
            if let Some(s) = self.balinda_state_mut(guid) {
                s.say_half = false;
            }
        }
        let is_casting = self.bot_casting_spell(guid).is_some();
        if let Some(s) = self.balinda_state_mut(guid) {
            if s.global_cd_ms > diff_ms {
                s.global_cd_ms -= diff_ms;
            } else if is_casting {
                s.global_cd_ms = 1;
            } else {
                s.global_cd_ms = 0;
            }
        }
        // Root while the victim is in the 5..25 + LOS band (646-655).
        let (dist_sq, has_pos) = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                (dx * dx + dy * dy, true)
            }
            _ => (0.0, false),
        };
        // fork: balinda roots 5-25yd targets in LOS (battleground_alterac.cpp:646-655).
        if has_pos
            && (5.0 * 5.0..=25.0 * 25.0).contains(&dist_sq)
            && self.units_in_line_of_sight(guid, victim)
        {
            if let Some(u) = self.unit_base_mut(guid) {
                u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
            self.stop_moving(guid);
        } else if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        // Arcane explosion (657-682).
        let ae_due = {
            let Some(s) = self.balinda_state_mut(guid) else {
                return;
            };
            if s.arcane_explo_timer_ms < diff_ms {
                true
            } else {
                s.arcane_explo_timer_ms -= diff_ms;
                false
            }
        };
        if ae_due {
            let gcd = self.balinda_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0 {
                // Fork counts threat entries within 6.0
                // (`uiTargetInRangeCount`, 3D `IsWithinDistInMap`).
                let me = self.unit_position(guid);
                let nearby_threat: u32 = self.ai.get(&guid).map_or(0, |ai| {
                    ai.threat
                        .threat_list()
                        .iter()
                        .filter(|r| match (me, self.unit_position(r.target())) {
                            (Some(a), Some(b)) => {
                                let dx = a.x - b.x;
                                let dy = a.y - b.y;
                                let dz = a.z - b.z;
                                dx * dx + dy * dy + dz * dz <= 6.0 * 6.0
                            }
                            _ => false,
                        })
                        .count() as u32
                });
                let threshold = 1000 * (3 / (nearby_threat + 1));
                if self.rng.urand(0, 1000) > threshold {
                    if self.do_cast_spell_if_can(
                        guid,
                        BALINDA_SPELL_ARCANEEXPLO,
                        CastTarget::Unit(victim),
                    ) {
                        let next = self.rng.urand(6000, 9000);
                        if let Some(s) = self.balinda_state_mut(guid) {
                            s.arcane_explo_timer_ms = next;
                            s.global_cd_ms = 1000;
                        }
                    }
                } else if let Some(s) = self.balinda_state_mut(guid) {
                    s.arcane_explo_timer_ms = 1000;
                }
            }
        }
        // Cone of cold (684-702).
        let cone_due = {
            let Some(s) = self.balinda_state_mut(guid) else {
                return;
            };
            if s.cone_timer_ms < diff_ms {
                true
            } else {
                s.cone_timer_ms -= diff_ms;
                false
            }
        };
        if cone_due {
            let gcd = self.balinda_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0 {
                if dist_sq < 10.0 * 10.0
                    && self.do_cast_spell_if_can(
                        guid,
                        BALINDA_SPELL_CONEOFCOLD,
                        CastTarget::Unit(victim),
                    )
                {
                    let next = self.rng.urand(12_000, 16_000);
                    if let Some(s) = self.balinda_state_mut(guid) {
                        s.cone_timer_ms = next;
                        s.global_cd_ms = 1000;
                    }
                } else if let Some(s) = self.balinda_state_mut(guid) {
                    s.cone_timer_ms = 2000;
                }
            }
        }
        // Polymorph, second on threat (704-723; `ATTACKING_TARGET_TOPAGGRO` = 1).
        let poly_due = {
            let Some(s) = self.balinda_state_mut(guid) else {
                return;
            };
            if s.polymorph_timer_ms < diff_ms {
                true
            } else {
                s.polymorph_timer_ms -= diff_ms;
                false
            }
        };
        if poly_due {
            let gcd = self.balinda_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0 {
                if let Some(target) = self.select_attacking_target(guid, 1, 1, 0) {
                    if self.do_cast_spell_if_can(
                        guid,
                        BALINDA_SPELL_POLYMORPH,
                        CastTarget::Unit(target),
                    ) {
                        let next = self.rng.urand(16_000, 20_000);
                        if let Some(s) = self.balinda_state_mut(guid) {
                            s.polymorph_timer_ms = next;
                            s.global_cd_ms = 1000;
                        }
                    }
                } else if let Some(s) = self.balinda_state_mut(guid) {
                    s.polymorph_timer_ms = 2000;
                }
            }
        }
        // Frostbolt beyond 15.0 (725-743; note the fork resets the CONE timer
        // in the else arm, transcribed exactly).
        let frost_due = {
            let Some(s) = self.balinda_state_mut(guid) else {
                return;
            };
            if s.frostbolt_timer_ms < diff_ms {
                true
            } else {
                s.frostbolt_timer_ms -= diff_ms;
                false
            }
        };
        if frost_due {
            let gcd = self.balinda_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0 {
                if dist_sq > 15.0 * 15.0
                    && self.do_cast_spell_if_can(
                        guid,
                        BALINDA_SPELL_FROSTBOLT,
                        CastTarget::Unit(victim),
                    )
                {
                    let next = self.rng.urand(8000, 12_000);
                    if let Some(s) = self.balinda_state_mut(guid) {
                        s.frostbolt_timer_ms = next;
                        s.global_cd_ms = 1000;
                    }
                } else if let Some(s) = self.balinda_state_mut(guid) {
                    s.cone_timer_ms = 2000;
                }
            }
        }
        // Fireball (745-758).
        let fire_due = {
            let Some(s) = self.balinda_state_mut(guid) else {
                return;
            };
            if s.fireball_timer_ms < diff_ms {
                true
            } else {
                s.fireball_timer_ms -= diff_ms;
                false
            }
        };
        if fire_due {
            let gcd = self.balinda_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(guid, BALINDA_SPELL_FIREBALL, CastTarget::Unit(victim))
            {
                let next = self.rng.urand(2500, 3000);
                if let Some(s) = self.balinda_state_mut(guid) {
                    s.fireball_timer_ms = next;
                    s.global_cd_ms = 1000;
                }
            }
        }
    }

    /// `npc_GalvangarAI::Reset` (815-830; the fright-shout roll needs RNG).
    pub(super) fn galvangar_reset(&mut self, guid: ObjectGuid) {
        let whirlwind = self.rng.urand(8000, 12_000);
        let fright_extra = self.rng.urand(1000, 5000);
        let said = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Galvangar(s)) if s.reset_said),
        );
        if said {
            self.do_script_text(GALVANGAR_SAY_RESET, guid, None, -1);
        }
        if let Some(s) = self.galvangar_state_mut(guid) {
            s.global_cd_ms = 0;
            s.whirlwind_timer_ms = whirlwind;
            s.whirlwind_active_ms = 0;
            s.mortal_strike_timer_ms = 7000;
            s.cleave_timer_ms = 4000;
            s.fright_shout_timer_ms = whirlwind.saturating_add(fright_extra);
            s.reset_said = true;
            s.say_half = true;
            s.say_aggro = true;
        }
        if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
    }

    /// `npc_GalvangarAI::Aggro` (806-813).
    pub(super) fn galvangar_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let say = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Galvangar(s)) if s.say_aggro),
        );
        if say {
            self.do_script_text(GALVANGAR_SAY_AGGRO, guid, None, -1);
            if let Some(s) = self.galvangar_state_mut(guid) {
                s.say_aggro = false;
            }
        }
    }

    /// `npc_GalvangarAI::MoveInLineOfSight` (832-839): 28.0 aggro radius.
    pub(super) fn galvangar_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 28.0 * 28.0
            }
            _ => false,
        };
        // NEEDS-MAP-HELPER: fork `IsHostileTo` faction check.
        if near {
            self.attack_start(guid, who);
        }
    }

    /// `npc_GalvangarAI::UpdateAI` (841-970).
    #[allow(clippy::too_many_lines)]
    pub(super) fn galvangar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Fork checks the hostile target BEFORE the leash (843-857).
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Leash is fork-gated on `GetMapId() == MAP_ALTERAC_VALLEY` (30).
        let out = self.id() == 30
            && match self.unit_position(guid) {
                Some(p) => {
                    let dx = p.x - (-545.2);
                    let dy = p.y - (-165.3);
                    dx * dx + dy * dy > 45.0 * 45.0
                }
                None => false,
            };
        if out {
            // Fork `CombatStop()` is subsumed by `enter_evade_mode` below
            // (superset: stop + threat wipe + home walk); heal/unroot kept.
            let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
            self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
            if let Some(u) = self.unit_base_mut(guid) {
                u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
            self.enter_evade_mode(guid);
            return;
        }
        if let Some(s) = self.galvangar_state_mut(guid) {
            if s.whirlwind_active_ms < diff_ms {
                s.whirlwind_active_ms = 0;
            } else {
                s.whirlwind_active_ms -= diff_ms;
            }
        }
        let half_pending = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Galvangar(s)) if s.say_half),
        );
        if half_pending && self.creature_health_percent(guid) < 50.0 {
            self.do_script_text(GALVANGAR_SAY_HALF_HP, guid, None, -1);
            if let Some(s) = self.galvangar_state_mut(guid) {
                s.say_half = false;
            }
        }
        let is_casting = self.bot_casting_spell(guid).is_some();
        if let Some(s) = self.galvangar_state_mut(guid) {
            if s.global_cd_ms > diff_ms {
                s.global_cd_ms -= diff_ms;
            } else if is_casting {
                s.global_cd_ms = 1;
            } else {
                s.global_cd_ms = 0;
            }
        }
        let whirling = self
            .galvangar_state_mut(guid)
            .map_or(0, |s| s.whirlwind_active_ms)
            != 0;
        if whirling {
            if let Some(u) = self.unit_base_mut(guid) {
                u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
            self.stop_moving(guid);
        } else if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        // Whirlwind with the threat-proximity gamble (896-922).
        let whirl_due = {
            let Some(s) = self.galvangar_state_mut(guid) else {
                return;
            };
            if s.whirlwind_timer_ms < diff_ms {
                true
            } else {
                s.whirlwind_timer_ms -= diff_ms;
                false
            }
        };
        if whirl_due {
            let gcd = self.galvangar_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0 {
                // NEEDS-MAP-HELPER: fork counts threat entries within 6.0; none found.
                let nearby_threat: u32 = 0;
                if self.rng.urand(0, 1000) > 1000 * (3 / (nearby_threat + 1)) {
                    if self.do_cast_spell_if_can(
                        guid,
                        GALVANGAR_SPELL_WHIRLWIND,
                        CastTarget::Unit(victim),
                    ) {
                        let next = self.rng.urand(10_000, 16_000);
                        if let Some(s) = self.galvangar_state_mut(guid) {
                            s.whirlwind_timer_ms = next;
                            s.whirlwind_active_ms = 2000;
                            s.global_cd_ms = 2000;
                        }
                    }
                } else if let Some(s) = self.galvangar_state_mut(guid) {
                    s.whirlwind_timer_ms = 1000;
                }
            }
        }
        // Frightening shout (924-937).
        let shout_due = {
            let Some(s) = self.galvangar_state_mut(guid) else {
                return;
            };
            if s.fright_shout_timer_ms < diff_ms {
                true
            } else {
                s.fright_shout_timer_ms -= diff_ms;
                false
            }
        };
        if shout_due {
            let gcd = self.galvangar_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(
                    guid,
                    GALVANGAR_SPELL_FRIGHTSHOUT,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(24_000, 32_000);
                if let Some(s) = self.galvangar_state_mut(guid) {
                    s.fright_shout_timer_ms = next;
                    s.global_cd_ms = 1000;
                }
            }
        }
        // Cleave (939-952).
        let cleave_due = {
            let Some(s) = self.galvangar_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if cleave_due {
            let gcd = self.galvangar_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(guid, GALVANGAR_SPELL_CLEAVE, CastTarget::Unit(victim))
            {
                let next = self.rng.urand(7000, 9000);
                if let Some(s) = self.galvangar_state_mut(guid) {
                    s.cleave_timer_ms = next;
                    s.global_cd_ms = 1000;
                }
            }
        }
        // Mortal strike (954-967).
        let ms_due = {
            let Some(s) = self.galvangar_state_mut(guid) else {
                return;
            };
            if s.mortal_strike_timer_ms < diff_ms {
                true
            } else {
                s.mortal_strike_timer_ms -= diff_ms;
                false
            }
        };
        if ms_due {
            let gcd = self.galvangar_state_mut(guid).map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(
                    guid,
                    GALVANGAR_SPELL_MORTALSTRIKE,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(9000, 13_000);
                if let Some(s) = self.galvangar_state_mut(guid) {
                    s.mortal_strike_timer_ms = next;
                    s.global_cd_ms = 1000;
                }
            }
        }
    }

    /// `npc_WarMasterAI::Reset` (1008-1018).
    pub(super) fn war_master_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.war_master_state_mut(guid) {
            s.global_cd_ms = 0;
            s.charge_timer_ms = 0;
            s.cleave_timer_ms = 8000;
            s.shout_timer_ms = 4000;
            s.whirlwind_timer_ms = 12_000;
            s.enrage_timer_ms = 0;
            s.whirlwind_active_ms = 0;
        }
        if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
    }

    /// `npc_WarMasterAI::MoveInLineOfSight` (1020-1031): charge on pull.
    pub(super) fn war_master_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 22.0 * 22.0
            }
            _ => false,
        };
        // NEEDS-MAP-HELPER: fork `IsValidAttackTarget` check.
        if near {
            self.attack_start(guid, who);
            if self.do_cast_spell_if_can(guid, WARMASTER_SPELL_CHARGE, CastTarget::Unit(who)) {
                if let Some(s) = self.war_master_state_mut(guid) {
                    s.charge_timer_ms = 12_000;
                }
            }
        }
    }

    /// `npc_WarMasterAI::JustDied` (1033).
    pub(super) fn war_master_just_died(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.war_master_state_mut(guid) {
            s.is_killed = true;
        }
    }

    /// `npc_WarMasterAI::UpdateAI` (1035-1158).
    #[allow(clippy::too_many_lines)]
    pub(super) fn war_master_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Respawned-after-kill cleanup runs before everything (1037-1046).
        let killed = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::WarMaster(s)) if s.is_killed),
        );
        if killed {
            // fork: `DeleteLater()` (despawn without corpse).
            self.despawn_creature_now(guid, 0);
            return;
        }
        if let Some(s) = self.war_master_state_mut(guid) {
            if s.whirlwind_active_ms < diff_ms {
                s.whirlwind_active_ms = 0;
            } else {
                s.whirlwind_active_ms -= diff_ms;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let is_casting = self.bot_casting_spell(guid).is_some();
        if let Some(s) = self.war_master_state_mut(guid) {
            if s.global_cd_ms > diff_ms {
                s.global_cd_ms -= diff_ms;
            } else if is_casting {
                s.global_cd_ms = 1;
            } else {
                s.global_cd_ms = 0;
            }
        }
        // Fork uses the unguarded add/clear pair here (1066-1069).
        let whirling = self
            .war_master_state_mut(guid)
            .map_or(0, |s| s.whirlwind_active_ms)
            != 0;
        if whirling {
            if let Some(u) = self.unit_base_mut(guid) {
                u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
            }
            self.stop_moving(guid);
        } else if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        // Whirlwind double-tap (1071-1090).
        let whirl_due = {
            let Some(s) = self.war_master_state_mut(guid) else {
                return;
            };
            if s.whirlwind_timer_ms < diff_ms {
                true
            } else {
                s.whirlwind_timer_ms -= diff_ms;
                false
            }
        };
        if whirl_due {
            let gcd = self
                .war_master_state_mut(guid)
                .map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(guid, WARMASTER_SPELL_WHIRLWIND, CastTarget::SelfCast)
            {
                let active = self
                    .war_master_state_mut(guid)
                    .map_or(1, |s| s.whirlwind_active_ms);
                if active < diff_ms {
                    if let Some(s) = self.war_master_state_mut(guid) {
                        s.whirlwind_active_ms = 4000;
                        s.whirlwind_timer_ms = 2000;
                    }
                } else {
                    let next = self.rng.urand(11_000, 13_000);
                    if let Some(s) = self.war_master_state_mut(guid) {
                        s.whirlwind_timer_ms = next;
                    }
                }
                if let Some(s) = self.war_master_state_mut(guid) {
                    s.global_cd_ms = 2000;
                }
            }
        }
        // Enrage at <=30% (1092-1105; reuses TIMMY_SPELL_ENRAGE, NOTE-12).
        let enrage_due = {
            let Some(s) = self.war_master_state_mut(guid) else {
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
            let gcd = self
                .war_master_state_mut(guid)
                .map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.creature_health_percent(guid) <= 30.0
                && self.do_cast_spell_if_can(guid, TIMMY_SPELL_ENRAGE, CastTarget::SelfCast)
            {
                if let Some(s) = self.war_master_state_mut(guid) {
                    s.enrage_timer_ms = 120_000;
                    s.global_cd_ms = 1000;
                }
            }
        }
        // Charge at 8..25 (1107-1125).
        let charge_due = {
            let Some(s) = self.war_master_state_mut(guid) else {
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
            let gcd = self
                .war_master_state_mut(guid)
                .map_or(1, |s| s.global_cd_ms);
            if gcd == 0 {
                // NEEDS-MAP-HELPER: fork `GetVictimInRange(8.0, 25.0)`; no
                // victim-in-range-band helper found, victim used directly.
                if self.do_cast_spell_if_can(guid, WARMASTER_SPELL_CHARGE, CastTarget::Unit(victim))
                {
                    let next = self.rng.urand(12_000, 18_000);
                    if let Some(s) = self.war_master_state_mut(guid) {
                        s.charge_timer_ms = next;
                        s.global_cd_ms = 250;
                    }
                } else if let Some(s) = self.war_master_state_mut(guid) {
                    // Fork retries in 5..10s when no victim is in the band.
                    s.charge_timer_ms = 5000;
                }
            }
        }
        // Cleave (1127-1140).
        let cleave_due = {
            let Some(s) = self.war_master_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if cleave_due {
            let gcd = self
                .war_master_state_mut(guid)
                .map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(guid, WARMASTER_SPELL_CLEAVE, CastTarget::SelfCast)
            {
                let next = self.rng.urand(8000, 10_000);
                if let Some(s) = self.war_master_state_mut(guid) {
                    s.cleave_timer_ms = next;
                    s.global_cd_ms = 1000;
                }
            }
        }
        // Demoralizing shout (1142-1155).
        let shout_due = {
            let Some(s) = self.war_master_state_mut(guid) else {
                return;
            };
            if s.shout_timer_ms < diff_ms {
                true
            } else {
                s.shout_timer_ms -= diff_ms;
                false
            }
        };
        if shout_due {
            let gcd = self
                .war_master_state_mut(guid)
                .map_or(1, |s| s.global_cd_ms);
            if gcd == 0
                && self.do_cast_spell_if_can(
                    guid,
                    WARMASTER_SPELL_DEMORALSHOUT,
                    CastTarget::SelfCast,
                )
            {
                let next = self.rng.urand(14_000, 20_000);
                if let Some(s) = self.war_master_state_mut(guid) {
                    s.shout_timer_ms = next;
                    s.global_cd_ms = 1000;
                }
            }
        }
    }

    /// `npc_AlteracBowmanAI::Reset` (1189-1193; the ctor aura/combat-movement
    /// setup needs template + motion helpers, NOTE-4/5).
    pub(super) fn bowman_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.bowman_state_mut(guid) {
            s.shoot_timer_ms = 100;
            s.reset_timer_ms = 3000;
        }
    }

    /// `npc_AlteracBowmanAI::JustReachedHome` (1188): re-root.
    pub(super) fn bowman_just_reached_home(&mut self, guid: ObjectGuid) {
        self.apply_aura_by_id(guid, BOWMAN_SPELL_ROOT_SELF, guid);
    }

    /// `npc_AlteracBowmanAI::MoveInLineOfSight` (1197-1201): 80.0 + LOS.
    pub(super) fn bowman_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // NEEDS-MAP-HELPER: fork `IsValidAttackTarget` + `IsWithinLOSInMap`;
        // only the 80.0 range gates here.
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 80.0 * 80.0
            }
            _ => false,
        };
        if near {
            self.attack_start(guid, who);
        }
    }

    /// `npc_AlteracBowmanAI::UpdateAI` (1203-1232).
    pub(super) fn bowman_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Range-watch evade runs before the drive (1205-1215):
        // `!IsInEvadeMode() && (!victim || !inRange)` (fork-parity fix;
        // the old victim-absence approximation also fired while
        // already evading).
        let evading = self.is_in_evade_mode(guid);
        let victim = self.unit_victim(guid);
        let in_range = match (
            self.unit_position(guid),
            victim.and_then(|v| self.unit_position(v)),
        ) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 80.0 * 80.0
            }
            _ => false,
        };
        if !evading && (victim.is_none() || !in_range) {
            let expired = {
                let Some(s) = self.bowman_state_mut(guid) else {
                    return;
                };
                if s.reset_timer_ms < diff_ms {
                    true
                } else {
                    s.reset_timer_ms -= diff_ms;
                    false
                }
            };
            if expired {
                if let Some(s) = self.bowman_state_mut(guid) {
                    s.reset_timer_ms = 3000;
                }
                self.enter_evade_mode(guid);
                return;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let shoot_due = {
            let Some(s) = self.bowman_state_mut(guid) else {
                return;
            };
            if s.shoot_timer_ms < diff_ms {
                true
            } else {
                s.shoot_timer_ms -= diff_ms;
                false
            }
        };
        if shoot_due
            && !self.can_reach_melee(guid, victim)
            && self.do_cast_spell_if_can(guid, BOWMAN_SPELL_SHOOT, CastTarget::Unit(victim))
        {
            if let Some(s) = self.bowman_state_mut(guid) {
                s.shoot_timer_ms = 1700;
            }
        }
    }

    /// `npc_AlteracDardoshAI::Reset` (1259) + `UpdateAI` (1261-1275).
    /// NOTE: the fork registration is commented out (4971-4976); transcribe
    /// anyway, integrator to skip the `for_script` arm (NOTE-13).
    pub(super) fn dardosh_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.dardosh_state_mut(guid) {
            s.cleave_timer_ms = 1000;
        }
    }

    pub(super) fn dardosh_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.dardosh_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, GALVANGAR_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            if let Some(s) = self.dardosh_state_mut(guid) {
                s.cleave_timer_ms = 3000;
            }
        }
    }

    /// `npc_korrak_the_bloodragerAI::Reset` (empty) + `UpdateAI` (1486-1506).
    #[allow(clippy::unused_self)]
    pub(super) fn korrak_reset(&mut self, _guid: ObjectGuid) {}

    pub(super) fn korrak_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let _ = diff_ms;
        let appeared = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Korrak(s)) if s.appeared),
        );
        if !appeared {
            // Fork `DisappearAndDie()` + `SetRespawnTime(7200)` (cpp 1496):
            // vanish without the kill fan-out, back in 2h.
            self.set_creature_respawn_delay(guid, 7_200);
            self.disappear_and_die(guid);
            if let Some(s) = self.korrak_state_mut(guid) {
                s.appeared = true;
            }
            return;
        }
        let yelled = self
            .ai
            .get(&guid)
            .is_some_and(|ai| matches!(&ai.script, Some(CreatureScriptAi::Korrak(s)) if s.yelled));
        if !yelled {
            self.do_script_text(KORRAK_SAY_SPAWN, guid, None, -1);
            if let Some(s) = self.korrak_state_mut(guid) {
                s.yelled = true;
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    fn av_war_rider_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AvWarRiderAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::AvWarRider(s)) => Some(s),
            _ => None,
        })
    }

    fn av_commander_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AvCommanderAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::AvCommander(s)) => Some(s),
            _ => None,
        })
    }

    fn av_dismount_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AvDismountAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::AvDismount(s)) => Some(s),
            _ => None,
        })
    }

    fn frostwolf_shaman_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FrostwolfShamanAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::FrostwolfShaman(s)) => Some(s),
            _ => None,
        })
    }

    fn druid_of_grove_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DruidOfGroveAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::DruidOfGrove(s)) => Some(s),
            _ => None,
        })
    }

    fn av_mine_npc_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AvMineNpcAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::AvMineNpc(s)) => Some(s),
            _ => None,
        })
    }

    fn av_mines_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AvMinesAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::AvMines(s)) => Some(s),
            _ => None,
        })
    }

    /// `AV_WarRiderAI::Reset` (3607-3617; fly/walk need motion helpers, NOTE-5).
    pub(super) fn av_war_rider_reset(&mut self, guid: ObjectGuid) {
        // Fork reset (battleground_alterac.cpp:3607-3613): fly on,
        // walk off (timers below are already transcribed).
        self.unit_set_fly(guid, true);
        self.set_walk(guid, false);
        if let Some(s) = self.av_war_rider_state_mut(guid) {
            s.moving_to_point = false;
            s.fireball_timer_ms = 0;
            s.volley_timer_ms = 8000;
            s.stun_bomb_timer_ms = 13_000;
        }
    }

    /// `AV_WarRiderAI::JustReachedHome` (3618): random patrol.
    pub(super) fn av_war_rider_just_reached_home(&mut self, guid: ObjectGuid) {
        // `MoveRandom()` (cpp 3618).
        self.creature_move_random(guid, true, 0.0, 0);
    }

    /// `AV_WarRiderAI::UpdateAI` (3620-3690).
    #[allow(clippy::too_many_lines)]
    pub(super) fn av_war_rider_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // First tick parks the rider at its patrol home, then evades (3622-3648).
        let moving = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::AvWarRider(s)) if s.moving_to_point),
        );
        if !moving {
            // Patrol-home seat by entry + `SetWanderDistance(55)`
            // (cpp 3622-3648; fork `default:` returns with no home set).
            // NOTE: `SetCasterChaseDistance(25)` needs a drive consult
            // (the drive always chases to melee) — named remainder,
            // owner S-42B AV lane.
            let entry = self.creatures.get(&guid).map_or(0, |c| c.info.entry);
            let home = match entry {
                WARRIDER_NPC_GUSE | WARRIDER_NPC_MULVERICK | WARRIDER_NPC_JEZTOR => {
                    Some(WARRIDER_HOME_HORDE)
                }
                WARRIDER_NPC_SLIDORE | WARRIDER_NPC_ICHMAN | WARRIDER_NPC_VIPORE => {
                    Some(WARRIDER_HOME_ALLIANCE)
                }
                _ => None,
            };
            let Some((hx, hy, hz)) = home else {
                return;
            };
            self.creature_set_home_position(guid, Position::new(hx, hy, hz, 0.0));
            if let Some(c) = self.creatures.get_mut(&guid) {
                c.wander_distance = 55.0;
            }
            if let Some(s) = self.av_war_rider_state_mut(guid) {
                s.moving_to_point = true;
            }
            self.enter_evade_mode(guid);
            return;
        }
        // Targetless patrol acquisition (3651-3659).
        if self.unit_victim(guid).is_none() {
            // NEEDS-MAP-HELPER: fork `SelectNearestTarget(50.0)` + motion-type
            // read; no nearest-hostile helper found (see `select_random_hostile`
            // once a threat list exists, but that needs combat).
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let near = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 30.0 * 30.0
            }
            _ => false,
        };
        if !near {
            return;
        }
        let fire_due = {
            let Some(s) = self.av_war_rider_state_mut(guid) else {
                return;
            };
            if s.fireball_timer_ms < diff_ms {
                true
            } else {
                s.fireball_timer_ms -= diff_ms;
                false
            }
        };
        if fire_due
            && self.do_cast_spell_if_can(guid, WARRIDER_SPELL_FIREBALL, CastTarget::Unit(victim))
        {
            if let Some(s) = self.av_war_rider_state_mut(guid) {
                s.fireball_timer_ms = 5000;
            }
        }
        let volley_due = {
            let Some(s) = self.av_war_rider_state_mut(guid) else {
                return;
            };
            if s.volley_timer_ms < diff_ms {
                true
            } else {
                s.volley_timer_ms -= diff_ms;
                false
            }
        };
        if volley_due
            && self.do_cast_spell_if_can(
                guid,
                WARRIDER_SPELL_FIREBALL_VOLLEY,
                CastTarget::Unit(victim),
            )
        {
            if let Some(s) = self.av_war_rider_state_mut(guid) {
                s.volley_timer_ms = 7500;
            }
        }
        let stun_due = {
            let Some(s) = self.av_war_rider_state_mut(guid) else {
                return;
            };
            if s.stun_bomb_timer_ms < diff_ms {
                true
            } else {
                s.stun_bomb_timer_ms -= diff_ms;
                false
            }
        };
        if stun_due
            && self.do_cast_spell_if_can(guid, WARRIDER_SPELL_STUN_BOMB, CastTarget::Unit(victim))
        {
            if let Some(s) = self.av_war_rider_state_mut(guid) {
                s.stun_bomb_timer_ms = 9000;
            }
        }
    }

    /// `AV_CommanderAI::Reset` (empty) + `UpdateAI` (4283-4308).
    #[allow(clippy::unused_self)]
    pub(super) fn av_commander_reset(&mut self, _guid: ObjectGuid) {}

    pub(super) fn av_commander_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // NEEDS-MAP-HELPER: fork gates the aura on `GetEntry()` (six commander
        // entries AV_COMMANDER_*); no entry helper found, aura kept unconditional.
        let due = {
            let Some(s) = self.av_commander_state_mut(guid) else {
                return;
            };
            if s.grip_timer_ms < diff_ms {
                true
            } else {
                s.grip_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, AV_SPELL_GRIP_OF_COMMAND, CastTarget::SelfCast) {
            if let Some(s) = self.av_commander_state_mut(guid) {
                s.grip_timer_ms = 9000;
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    /// `AV_DismountAI::Reset` (4322-4359; entry-gated mount, NOTE-4).
    pub(super) fn av_dismount_reset(&mut self, guid: ObjectGuid) {
        // Fork entry-gated mount (battleground_alterac.cpp:4324-4346):
        // the entry→display table is read inline (the fork keeps it
        // in `m_uiMount`, consumed only here; `mount_id` binds the
        // same value for readers).
        let entry = self.creatures.get(&guid).map_or(0, |c| c.info.entry);
        let mount = match entry {
            AV_NPC_LONADIN => AV_MOUNT_NIGHTSABER,
            AV_NPC_VOLTALAR => AV_MOUNT_WAR_RAPTOR,
            AV_NPC_LEWIS => AV_MOUNT_SKELETAL_HORSE,
            AV_NPC_STOUTHANDLE | AV_NPC_MORTIMER => AV_MOUNT_WAR_RAM,
            AV_NPC_RUGBA | AV_NPC_MALGOR => AV_MOUNT_WAR_WOLF,
            AV_NPC_GREYWAND => AV_MOUNT_WAR_BLUE_STRIDER,
            AV_NPC_STRONGHOOF => AV_MOUNT_WAR_KODO,
            AV_NPC_LARGENT | AV_NPC_SPENCER | AV_NPC_MANCUSO => AV_MOUNT_WAR_HORSE,
            _ => 0,
        };
        self.unit_mount(guid, mount);
    }

    /// `AV_DismountAI::Aggro` (4361): dismount.
    pub(super) fn av_dismount_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Fork `Unmount()` (battleground_alterac.cpp:4361).
        self.unit_unmount(guid);
    }

    /// `AV_DismountAI::UpdateAI` (4363-4384).
    pub(super) fn av_dismount_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // NEEDS-MAP-HELPER: fork gates the aura on entries MALGOR/MORTIMER;
        // no entry helper found, aura kept unconditional.
        let due = {
            let Some(s) = self.av_dismount_state_mut(guid) else {
                return;
            };
            if s.grip_timer_ms < diff_ms {
                true
            } else {
                s.grip_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, AV_SPELL_GRIP_OF_COMMAND, CastTarget::SelfCast) {
            if let Some(s) = self.av_dismount_state_mut(guid) {
                s.grip_timer_ms = 9000;
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    /// `FrostwolfShamanAI::Reset` (4410-4420).
    pub(super) fn frostwolf_shaman_reset(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, AV_SPELL_LIGHTNING_SHIELD, CastTarget::SelfCast);
        if let Some(s) = self.frostwolf_shaman_state_mut(guid) {
            s.frost_shock_timer_ms = 5000;
            s.healing_wave_timer_ms = 0;
            s.first_aggro = true;
        }
        // Fork conditional re-mount/channel
        // (battleground_alterac.cpp:4410-4413): needs the dropped
        // using-mount/channeling bools (see struct doc; S-42B AV
        // lane owns re-adding them).
    }

    /// `FrostwolfShamanAI::Aggro` (4422-4437).
    pub(super) fn frostwolf_shaman_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let first = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::FrostwolfShaman(s)) if s.first_aggro),
        );
        if first {
            // Fork first-aggro (battleground_alterac.cpp:4424-4433):
            // interrupt the invocation channel when present, then
            // dismount (the mounted check lives in the dismount).
            // The bools stay dropped (see struct doc); the behavior
            // above needs no persistence.
            if self.unit_has_aura(guid, AV_SPELL_INVOCATION) {
                self.interrupt_non_melee_spells(guid, true, 0);
            }
            self.unit_unmount(guid);
            if let Some(s) = self.frostwolf_shaman_state_mut(guid) {
                s.first_aggro = false;
            }
        }
    }

    /// `FrostwolfShamanAI::UpdateAI` (4439-4472).
    pub(super) fn frostwolf_shaman_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let shock_due = {
            let Some(s) = self.frostwolf_shaman_state_mut(guid) else {
                return;
            };
            if s.frost_shock_timer_ms < diff_ms {
                true
            } else {
                s.frost_shock_timer_ms -= diff_ms;
                false
            }
        };
        if shock_due
            && self.do_cast_spell_if_can(guid, AV_SPELL_FROST_SHOCK, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(5000, 6000);
            if let Some(s) = self.frostwolf_shaman_state_mut(guid) {
                s.frost_shock_timer_ms = next;
            }
        }
        let heal_due = {
            let Some(s) = self.frostwolf_shaman_state_mut(guid) else {
                return;
            };
            if s.healing_wave_timer_ms < diff_ms {
                true
            } else {
                s.healing_wave_timer_ms -= diff_ms;
                false
            }
        };
        if heal_due && self.creature_health_percent(guid) < 70.0 {
            // Fork is a raw `CastSpell` (always re-cast, no CAST_OK gate).
            self.do_cast_spell_if_can(guid, AV_SPELL_HEALING_WAVE, CastTarget::SelfCast);
            if let Some(s) = self.frostwolf_shaman_state_mut(guid) {
                s.healing_wave_timer_ms = 7000;
            }
        }
        let shield_due = {
            let Some(s) = self.frostwolf_shaman_state_mut(guid) else {
                return;
            };
            if s.lightning_shield_timer_ms < diff_ms {
                true
            } else {
                s.lightning_shield_timer_ms -= diff_ms;
                false
            }
        };
        // fork: skips recast while LIGHTNING_SHIELD aura present (battleground_alterac.cpp:4463).
        if shield_due && !self.bot_has_aura(guid, AV_SPELL_LIGHTNING_SHIELD) {
            self.do_cast_spell_if_can(guid, AV_SPELL_LIGHTNING_SHIELD, CastTarget::SelfCast);
            let next = self.rng.urand(9000, 11_000);
            if let Some(s) = self.frostwolf_shaman_state_mut(guid) {
                s.lightning_shield_timer_ms = next;
            }
        }
    }

    /// `DruidOfTheGroveAI::Reset` (4491-4501).
    pub(super) fn druid_of_grove_reset(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, AV_SPELL_THORNS, CastTarget::SelfCast);
        if let Some(s) = self.druid_of_grove_state_mut(guid) {
            s.roots_timer_ms = 3000;
            s.starfire_timer_ms = 0;
            s.first_aggro = true;
        }
        // Fork conditional re-mount/channel
        // (battleground_alterac.cpp:4495-4498): needs the dropped
        // using-mount/channeling bools (see struct doc; S-42B AV
        // lane owns re-adding them).
    }

    /// `DruidOfTheGroveAI::Aggro` (4503-4518).
    pub(super) fn druid_of_grove_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let first = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::DruidOfGrove(s)) if s.first_aggro),
        );
        if first {
            // Fork first-aggro (battleground_alterac.cpp:4505-4515):
            // interrupt the invocation channel when present, then
            // dismount. The bools stay dropped (see struct doc).
            if self.unit_has_aura(guid, AV_SPELL_INVOCATION) {
                self.interrupt_non_melee_spells(guid, true, 0);
            }
            self.unit_unmount(guid);
            if let Some(s) = self.druid_of_grove_state_mut(guid) {
                s.first_aggro = false;
            }
        }
    }

    /// `DruidOfTheGroveAI::UpdateAI` (4520-4542).
    pub(super) fn druid_of_grove_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let roots_due = {
            let Some(s) = self.druid_of_grove_state_mut(guid) else {
                return;
            };
            if s.roots_timer_ms < diff_ms {
                true
            } else {
                s.roots_timer_ms -= diff_ms;
                false
            }
        };
        if roots_due
            && self.do_cast_spell_if_can(guid, AV_SPELL_ENTANGLING_ROOTS, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(9000, 13_000);
            if let Some(s) = self.druid_of_grove_state_mut(guid) {
                s.roots_timer_ms = next;
            }
        }
        let star_due = {
            let Some(s) = self.druid_of_grove_state_mut(guid) else {
                return;
            };
            if s.starfire_timer_ms < diff_ms {
                true
            } else {
                s.starfire_timer_ms -= diff_ms;
                false
            }
        };
        if star_due {
            // Fork is a raw `CastSpell` (no CAST_OK gate).
            self.do_cast_spell_if_can(guid, AV_SPELL_STARFIRE, CastTarget::Unit(victim));
            let next = self.rng.urand(7000, 9500);
            if let Some(s) = self.druid_of_grove_state_mut(guid) {
                s.starfire_timer_ms = next;
            }
        }
    }

    /// `MineNPC_AI::Reset` (4587-4593).
    pub(super) fn av_mine_npc_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.av_mine_npc_state_mut(guid) {
            s.bomb_launched = false;
            s.bomb_timer_ms = 2700;
            s.flash_bomb_timer_ms = 5000;
            s.landmine_timer_ms = 9000;
        }
        // NEEDS-MAP-HELPER: fork `EnableMoveInLosEvent()`; no MLOS-armer found.
    }

    /// `MineNPC_AI::JustRespawned` (4595-4612): re-arm the BG landmine event.
    /// `just_respawned` HAS a live dispatcher.
    #[allow(clippy::unused_self)]
    pub(super) fn av_mine_npc_just_respawned(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: fork `BattleGroundAV::ActivateEventWithoutSpawn`
        // for `BG_AV_LANDMINES_ALLIANCE/HORDE` by entry (13356/13357); no BG
        // event helper found.
        let _ = guid;
    }

    /// `MineNPC_AI::Aggro` (4613): zone-wide pull.
    pub(super) fn av_mine_npc_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `MineNPC_AI::UpdateAI` (4614-4681).
    pub(super) fn av_mine_npc_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Flash bomb vs shapeshifted players/pets within 35 (4624-4656).
        let flash_due = {
            let Some(s) = self.av_mine_npc_state_mut(guid) else {
                return;
            };
            if s.flash_bomb_timer_ms < diff_ms {
                true
            } else {
                s.flash_bomb_timer_ms -= diff_ms;
                false
            }
        };
        if flash_due {
            // NEEDS-MAP-HELPER: fork scans players for `IsNoWeaponShapeShift`
            // and their pets within 35.0; no shapeshift/pet helpers found.
            if let Some(s) = self.av_mine_npc_state_mut(guid) {
                s.bomb_launched = false;
            }
            let _ = victim;
        }
        // Bomb on a random target (4658-4669; `ATTACKING_TARGET_RANDOM` = 0).
        let launched = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::AvMineNpc(s)) if s.bomb_launched),
        );
        if !launched {
            let bomb_due = {
                let Some(s) = self.av_mine_npc_state_mut(guid) else {
                    return;
                };
                if s.bomb_timer_ms < diff_ms {
                    true
                } else {
                    s.bomb_timer_ms -= diff_ms;
                    false
                }
            };
            if bomb_due && self.select_attacking_target(guid, 0, 0, 0).is_some() {
                // Fork casts on the victim even when the random target differs.
                if self.do_cast_spell_if_can(guid, AVMINE_SPELL_BOMB, CastTarget::Unit(victim)) {
                    if let Some(s) = self.av_mine_npc_state_mut(guid) {
                        s.bomb_timer_ms = 7500;
                        s.bomb_launched = true;
                    }
                }
            }
        }
        // Landmine at feet (4671-4678).
        let mine_due = {
            let Some(s) = self.av_mine_npc_state_mut(guid) else {
                return;
            };
            if s.landmine_timer_ms < diff_ms {
                true
            } else {
                s.landmine_timer_ms -= diff_ms;
                false
            }
        };
        if mine_due {
            self.do_cast_spell_if_can(guid, AVMINE_SPELL_LANDMINE, CastTarget::SelfCast);
            if let Some(s) = self.av_mine_npc_state_mut(guid) {
                s.landmine_timer_ms = 9000;
            }
        }
    }

    /// `AV_mineNpcAI::Reset` (empty) + `JustRespawned`/`UpdateAI` reinforcement
    /// upgrades (4700-4707, 4842-4852) via `select_creature_entry`.
    #[allow(clippy::unused_self)]
    pub(super) fn av_mines_reset(&mut self, _guid: ObjectGuid) {}

    /// `AV_mineNpcAI::SelectCreatureEntry` (4709-4840): BG reinforcement level
    /// maps the spawn entry to its seasoned/veteran/champion upgrade.
    /// Fork reinforcement-level entry select
    /// (`BattleGroundAV::getReinforcementLevelGroundUnit`): feeds the
    /// entry morph in the callers below.
    /// NEEDS-MAP-HELPER: the BG-entry table behind the select;
    /// identity mapping kept (S-42B AV lane).
    fn av_mines_select_entry(&mut self, guid: ObjectGuid) -> u32 {
        self.av_mines_state_mut(guid)
            .map_or(0, |s| s.original_entry)
    }

    pub(super) fn av_mines_just_respawned(&mut self, guid: ObjectGuid) {
        // Fork entry restore (reinforcement-level entry, same
        // `getReinforcementLevelGroundUnit` + `UpdateEntry` shape as
        // the select helper's doc).
        let entry = self.av_mines_select_entry(guid);
        self.creature_update_entry(guid, entry);
    }

    pub(super) fn av_mines_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        // Fork entry restore (same shape as just-respawned above).
        let entry = self.av_mines_select_entry(guid);
        self.creature_update_entry(guid, entry);
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    /// `npc_av_trigger_for_questAI::Reset` (4867) + `MoveInLineOfSight` (4868-4873).
    /// STATELESS (no state struct; no accessor).
    pub(super) fn av_trigger_quest_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 10.0 * 10.0
            }
            _ => false,
        };
        // NEEDS-MAP-HELPER: fork `IsPlayer()` + `KilledMonsterCredit(entry)`;
        // no credit helper found.
        let _ = near;
    }
}
