//! Alterac Valley battleground creature scripts.
//!
//! Lane `cai_av`: per-script consts + state (17 `*Ai` structs;
//! `AvTriggerQuest` is STATELESS, hooks only) and the `Map` bodies for the
//! Alterac Valley battleground scripts. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*`
//! arms) stays in the parent `content` module and routes here.
//!
//! Covers the Alterac Valley battleground NPCs (census below).

#[allow(clippy::wildcard_imports)]
use super::*;

// - npc_spirit_guide -> SpiritGuide, SpiritGuideAi, reset/update/damage_taken/attack_start(empty)/corpse_removed(NODISP) + GetData(NODISP)(empty AttackedBy dropped as no-op).
// - npc_etendard -> Etendard, EtendardAi, update.
// - npc_Vanndar -> Vanndar, VanndarAi, reset/aggro/enter_evade/move_in_line_of_sight/update.
// - npc_DrekThar -> Drekthar, DrektharAi, reset/aggro/enter_evade/move_in_line_of_sight/update.
// - npc_Balinda -> Balinda, BalindaAi, reset/aggro/move_in_line_of_sight/update.
// - npc_Galvangar -> Galvangar, GalvangarAi, reset/aggro/move_in_line_of_sight/update.
// - npc_WarMaster -> WarMaster, WarMasterAi, reset/just_died/move_in_line_of_sight/update.
// - npc_AlteracBowman -> AlteracBowman, AlteracBowmanAi, reset/just_reached_home/move_in_line_of_sight/update.
// - npc_AlteracDardosh -> AlteracDardosh, AlteracDardoshAi, reset/update, NOT REGISTERED (commented out, 4971-4976).
// - npc_korrak_the_bloodrager -> Korrak, KorrakAi, reset/update.
// - av_warrider -> AvWarRider, AvWarRiderAi, reset/just_reached_home/update.
// - AV_commander -> AvCommander, AvCommanderAi, reset/update.
// - AV_dismount -> AvDismount, AvDismountAi, reset/aggro/update.
// - npc_frostwolf_shaman -> FrostwolfShaman, FrostwolfShamanAi, reset/aggro/update.
// - npc_druid_of_the_grove -> DruidOfGrove, DruidOfGroveAi, reset/aggro/update.
// - AV_landmine -> AvMineNpc, AvMineNpcAi, reset/aggro/just_respawned/update.
// - AV_mines -> AvMines, AvMinesAi, reset/just_respawned/update + select_creature_entry helper.
// - npc_av_trigger_for_quest -> AvTriggerQuest, STATELESS, move_in_line_of_sight.
// ---- spirit guide ids ----

const SPIRIT_GUIDE_SPELL_HEAL_CHANNEL: u32 = 22_011;
const SPIRIT_GUIDE_SPELL_HEAL: u32 = 22_012;
const SPIRIT_GUIDE_SPELL_WAITING_TO_RESURRECT: u32 = 2584;

// ---- etendard ids ----

const ETENDARD_SPELL_SPAWN_EFFECT: u32 = 23_235;
/// One-shot setup flag: immune to NPCs.
const ETENDARD_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;

// ---- Vanndar ids ----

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

// ---- Drek'Thar ids ----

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

// ---- Balinda ids ----

const BALINDA_SPELL_FIREBALL: u32 = 20_420;
const BALINDA_SPELL_FROSTBOLT: u32 = 5530;
const BALINDA_SPELL_CONEOFCOLD: u32 = 22_746;
const BALINDA_SPELL_ARCANEEXPLO: u32 = 19_712;
const BALINDA_SPELL_POLYMORPH: u32 = 15_534;
const BALINDA_SAY_AGGRO: i32 = 10_054;
const BALINDA_SAY_HALF_HP: i32 = 10_056;
const BALINDA_SAY_RESET: i32 = 10_375;

// ---- Galvangar ids ----

const GALVANGAR_SPELL_WHIRLWIND: u32 = 13_736;
const GALVANGAR_SPELL_MORTALSTRIKE: u32 = 16_856;
const GALVANGAR_SPELL_CLEAVE: u32 = 15_284;
const GALVANGAR_SPELL_FRIGHTSHOUT: u32 = 19_134;
const GALVANGAR_SAY_AGGRO: i32 = 10_055;
const GALVANGAR_SAY_HALF_HP: i32 = 10_057;
const GALVANGAR_SAY_RESET: i32 = 10_378;

// ---- WarMaster ids ----

const WARMASTER_SPELL_CHARGE: u32 = 22_911;
const WARMASTER_SPELL_CLEAVE: u32 = 20_684;
const WARMASTER_SPELL_DEMORALSHOUT: u32 = 23_511;
// `SPELL_ENRAGE_WM`: reuses TIMMY_SPELL_ENRAGE from content.rs (NOTE-12).
const WARMASTER_SPELL_WHIRLWIND: u32 = 13_736;

// ---- Bowman ids ----

const BOWMAN_SPELL_SHOOT: u32 = 22_121;
const BOWMAN_SPELL_ROOT_SELF: u32 = 17_507;

// ---- Korrak ids ----

const KORRAK_SAY_SPAWN: i32 = 9038;

// ---- WarRider spells (line 3559-3561) + insult say? ----

/// War-rider patrol homes.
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

// ---- commander/lieutenant/mount enum (lines 4237-4268) ----

// Aura-of-command commanders (`AV_CommanderAI`, six entries).
// S16: the entry gate rides `object_entry`.
const AV_NPC_COMMANDER_RANDOLPH: u32 = 13_139;
const AV_NPC_COMMANDER_DARDOSH: u32 = 13_140;
const AV_NPC_COMMANDER_MULFORT: u32 = 13_153;
const AV_NPC_COMMANDER_LOUIS: u32 = 13_154;
const AV_NPC_COMMANDER_DUFFY: u32 = 13_319;
const AV_NPC_COMMANDER_KARL: u32 = 13_320;
const AV_SPELL_GRIP_OF_COMMAND: u32 = 21_172;
// Entry-gated dismount mounts: lieutenant/commander entry to mount display.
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

// ---- Frostwolf/Druid shared spells (lines 1515-1531, 4387-4391) ----

// Dropped (escort-class spells, values kept): CHAIN_LIGHTNING 16006,
// EARTHBIND_TOTEM 15786, LIGHTNING_BOLT 15234, REJUVENATION 15981,
// FLAME_SHOCK 15616.
/// `AV_INVOCATION_SPELL` for the shaman/druid channeling arms.
const AV_SPELL_INVOCATION: u32 = 11_206;
const AV_SPELL_HEALING_WAVE: u32 = 12_492;
const AV_SPELL_ENTANGLING_ROOTS: u32 = 22_127;
const AV_SPELL_STARFIRE: u32 = 21_668;
const AV_SPELL_THORNS: u32 = 22_128;
const AV_SPELL_FROST_SHOCK: u32 = 21_401;
const AV_SPELL_LIGHTNING_SHIELD: u32 = 12_550;

// ---- mine spells (lines 4571-4576) ----

const AVMINE_SPELL_BOMB: u32 = 9143;
// Dropped (player-scan NEEDS, value kept): AVMINE_SPELL_FLASH_BOMB 29419.
const AVMINE_SPELL_LANDMINE: u32 = 22_498;

// ===== state structs: battlegrounds =====

/// `SpiritGuideAi` state.
pub(crate) struct SpiritGuideAi {
    rez_timer_ms: u32,
}

impl SpiritGuideAi {
    pub(super) fn new() -> Self {
        Self { rez_timer_ms: 0 }
    }
}

/// `EtendardAi` state.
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

/// `VanndarAi` state.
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

/// `DrektharAi` state.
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

/// `BalindaAi` state.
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

/// `GalvangarAi` state.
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

/// `WarMasterAi` state.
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

/// `AlteracBowmanAi` state.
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

/// `AlteracDardoshAi` state.
pub(crate) struct AlteracDardoshAi {
    cleave_timer_ms: u32,
}

impl AlteracDardoshAi {
    #[allow(dead_code)] // variant never constructed (unregistered)
    pub(super) fn new() -> Self {
        Self {
            cleave_timer_ms: 1000,
        }
    }
}

/// `KorrakAi` state.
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

/// `AvWarRiderAi` state.
/// `m_uiCurrentWaypoint`/`isAttacking` are write-only (dropped);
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

/// `AvCommanderAi` state.
pub(crate) struct AvCommanderAi {
    grip_timer_ms: u32,
}

impl AvCommanderAi {
    pub(super) fn new() -> Self {
        Self { grip_timer_ms: 0 }
    }
}

/// `AvDismountAi` state.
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

/// `FrostwolfShamanAi` state.
/// `m_uiLightningShield_Timer` is never set by the ctor/`Reset`
/// (indeterminate); implemented as 0 in `new`. `b_isUsingMount`/`b_isChanneling`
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

/// `DruidOfGroveAi` state.
/// `b_isUsingMount`/`b_isChanneling` dropped like the shaman's.
pub(crate) struct DruidOfGroveAi {
    roots_timer_ms: u32,
    starfire_timer_ms: u32,
    #[allow(dead_code)] // Timer; read side unmodeled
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

/// `AvMineNpcAi` state.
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

/// `AvMinesAi` state.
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

    /// `spirit_guide_reset` (empty) + ctor `uiTimerRez = 0`.
    pub(super) fn spirit_guide_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.spirit_guide_state_mut(guid) {
            s.rez_timer_ms = 0;
        }
    }

    /// `spirit_guide_update`. No hostile
    /// check (runs out of combat).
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
            // `interrupt_non_melee_spells(true)` before the casts.
            // Casts are triggered/non-triggered `CastSpell` (not
            // `DoCastSpellIfCan`); triggered-ness is not modeled here.
            self.interrupt_non_melee_spells(guid, true, 0);
            self.do_cast_spell_if_can(guid, SPIRIT_GUIDE_SPELL_HEAL, CastTarget::SelfCast);
            self.do_cast_spell_if_can(guid, SPIRIT_GUIDE_SPELL_HEAL_CHANNEL, CastTarget::SelfCast);
            if let Some(s) = self.spirit_guide_state_mut(guid) {
                s.rez_timer_ms = 30_000;
            }
        }
    }

    /// `spirit_guide_damage_taken`: immune (`damage = 0`).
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

    /// `spirit_guide_attack_start` (empty override; its presence replaces
    /// the drive chase sync) and `AttackedBy` (empty; no combat).
    #[allow(clippy::unused_self)]
    pub(super) fn spirit_guide_attack_start(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        let _ = guid;
    }

    /// `spirit_guide_corpse_removed`.
    /// NO-DISPATCHER-YET (unlisted virtual; see NOTE-1).
    #[allow(dead_code)] // wired by the corpse-remove path (no dispatcher yet)
    fn spirit_guide_corpse_removed(&mut self, guid: ObjectGuid) {
        // `npc_spirit_guideAI::CorpseRemoved`
        // (`battleground.cpp:75-98`, S16): dead players within 20
        // carrying the waiting aura (2584) repop at the graveyard.
        // Recorded delta: the range check is 2D (map admits no 3D
        // unit distance helper); aura-cancel opt-out rides the aura
        // presence check exactly.
        if self.bg.is_none() {
            return;
        }
        let Some(me) = self.unit_position(guid) else {
            return;
        };
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            if self.unit_is_alive(player) {
                continue;
            }
            if !self.unit_has_aura(player, SPIRIT_GUIDE_SPELL_WAITING_TO_RESURRECT) {
                continue;
            }
            if let Some(pp) = self.object_position(player) {
                let dx = pp.x - me.x;
                let dy = pp.y - me.y;
                if dx * dx + dy * dy <= 20.0 * 20.0 {
                    self.bg_repop_at_graveyard(player);
                }
            }
        }
    }

    /// `spirit_guide_get_data`.
    /// NO-DISPATCHER-YET (S19f; JEF-290: unlisted virtual, no dispatcher
    /// registration arm; BG code reads `uiTimerRez` directly).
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

    /// `etendard_update`. `NullCreatureAI`:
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
            // One-shot setup : untouchable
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

    /// `vandar_fight_texts[urand(0, 5)]`.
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

    /// `vanndar_reset`.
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

    /// `vanndar_enter_evade` pre-base.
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

    /// `vanndar_aggro`.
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

    /// `vanndar_move_in_line_of_sight`: 23.0 aggro radius.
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
        // Hostile gate (`battleground_alterac.cpp:142`): 23.0
        // proximity plus faction hostility.
        if near && self.unit_hostile_to(guid, who) {
            self.attack_start(guid, who);
        }
    }

    /// `vanndar_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn vanndar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Leash runs BEFORE the drive.
        // Leash is-gated on `GetMapId == MAP_ALTERAC_VALLEY`.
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
            // `combat_stop` is subsumed by `enter_evade_mode` below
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
        // Health-percent fight texts.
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
        // Linked-mob aggro (`battleground_alterac.cpp:64-80`), S16.
        self.av_aggro_linked_mobs_if_needed(
            guid,
            &[
                13333, 14762, 14763, 14764, 14765, 14766, 14767, 14768, 14769,
            ],
        );
    }

    /// Linked-mob aggro (`npc_alterac_bossHelper::
    /// AggroLinkedMobsIfNeeded`, `battleground_alterac.cpp:64-80`,
    /// S16): alive, out-of-combat creatures of the linked entries
    /// within 100 attack every unit on this creature's threat list.
    pub(crate) fn av_aggro_linked_mobs_if_needed(&mut self, guid: ObjectGuid, entries: &[u32]) {
        let Some(center) = self.unit_position(guid) else {
            return;
        };
        let mut linked: Vec<ObjectGuid> = Vec::new();
        for entry in entries {
            linked.extend(self.creatures_with_entry_in_radius(*entry, center, 100.0));
        }
        linked.retain(|g| *g != guid && self.unit_is_alive(*g) && !self.ai_in_combat(*g));
        if linked.is_empty() {
            return;
        }
        let targets = self.threat_targets_sorted(guid);
        for mob in linked {
            for target in &targets {
                self.attack_start(mob, *target);
            }
        }
    }

    /// `drekthar_fight_texts[urand(0, 5)]`.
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

    /// `drekthar_reset`.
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
        // Dead-wolf `Respawn` sweep within 100y (from the reset arm).
        let me = self.unit_position(guid).unwrap_or_default();
        for entry in [DREKTHAR_NPC_WOLF_A, DREKTHAR_NPC_WOLF_B] {
            for wolf in self.creatures_with_entry_in_radius(entry, me, 100.0) {
                if !self.unit_is_alive(wolf) {
                    self.respawn_creature(wolf);
                }
            }
        }
    }

    /// `drekthar_enter_evade` pre-base.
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

    /// `drekthar_aggro`.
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

    /// `drekthar_move_in_line_of_sight`: 22.0 aggro radius.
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
        // Hostile gate (`battleground_alterac.cpp:395`): 22.0
        // proximity plus faction hostility.
        if near && self.unit_hostile_to(guid, who) {
            self.attack_start(guid, who);
        }
    }

    /// `drekthar_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn drekthar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Leash runs BEFORE the timers/drive.
        // Leash is-gated on `GetMapId == MAP_ALTERAC_VALLEY`.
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
            // `combat_stop` is subsumed by `enter_evade_mode` below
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
        // Whirlwind-active countdown ticks before the drive.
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
        // Root mirrors whirlwind-active (ROOT does not gate Rust motion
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
        // Linked-mob aggro (`battleground_alterac.cpp:64-80`), S16.
        self.av_aggro_linked_mobs_if_needed(
            guid,
            &[12121, 12122, 14772, 14773, 14774, 14775, 14776, 14777],
        );
    }

    /// `balinda_reset`.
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

    /// `balinda_move_in_line_of_sight`: 28.0 aggro radius.
    pub(super) fn balinda_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // `is_hostile_to` (faction reaction): entry 11949 is
        // the Stormpike captain; for players that is Horde-team
        // only. The drive only feeds players (also fires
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

    /// `balinda_aggro`.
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

    /// `balinda_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn balinda_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Checks the hostile target BEFORE the leash.
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Gates the leash on `MAP_ALTERAC_VALLEY`:.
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
            // `combat_stop` is subsumed by `enter_evade_mode` below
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
        // Root while the victim is in the 5..25 + LOS band.
        let (dist_sq, has_pos) = match (self.unit_position(guid), self.unit_position(victim)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                (dx * dx + dy * dy, true)
            }
            _ => (0.0, false),
        };
        // Balinda roots 5-25yd targets in LOS.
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
        // Arcane explosion.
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
                // Counts threat entries within 6.0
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
        // Cone of cold.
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
        // Frostbolt beyond 15.0 (725-743; note the resets the CONE timer
        // in the else arm, implemented exactly).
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
        // Fireball.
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

    /// `galvangar_reset` (815-830; the fright-shout roll needs RNG).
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

    /// `galvangar_aggro`.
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

    /// `galvangar_move_in_line_of_sight`: 28.0 aggro radius.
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
        // Hostile gate (`battleground_alterac.cpp:832`): 2D 28.0
        // proximity (oracle `GetDistance` is 3D) plus faction hostility.
        if near && self.unit_hostile_to(guid, who) {
            self.attack_start(guid, who);
        }
    }

    /// `galvangar_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn galvangar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Checks the hostile target BEFORE the leash.
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Leash is-gated on `GetMapId == MAP_ALTERAC_VALLEY`.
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
            // `combat_stop` is subsumed by `enter_evade_mode` below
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
        // Whirlwind with the threat-proximity gamble.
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
                // Whirlwind gamble (`battleground_alterac.cpp:901`):
                // threat entries within 2D 6.0 (`IsWithinDistInMap`).
                let nearby_threat: u32 = self
                    .threat_targets_sorted(guid)
                    .into_iter()
                    .filter(
                        |t| match (self.unit_position(guid), self.unit_position(*t)) {
                            (Some(a), Some(b)) => crate::visibility::dist2d(a, b) <= 6.0,
                            _ => false,
                        },
                    )
                    .count()
                    .min(u32::MAX as usize) as u32;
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
                    // Gamble-fail backoff is the oracle's own `else`
                    // arm (`battleground_alterac.cpp:918`), not a
                    // local invention.
                    s.whirlwind_timer_ms = 1000;
                }
            }
        }
        // Frightening shout.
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
        // Cleave.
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
        // Mortal strike.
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

    /// `war_master_reset`.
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

    /// `war_master_move_in_line_of_sight`: charge on pull.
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
        // Pull gate (`battleground_alterac.cpp:1025`): 2D 22.0
        // proximity (oracle `GetDistance` is 3D) plus the
        // valid-attack-target screen.
        if near && self.unit_valid_attack_target(guid, who) {
            self.attack_start(guid, who);
            if self.do_cast_spell_if_can(guid, WARMASTER_SPELL_CHARGE, CastTarget::Unit(who)) {
                if let Some(s) = self.war_master_state_mut(guid) {
                    s.charge_timer_ms = 12_000;
                }
            }
        }
    }

    /// `war_master_just_died`.
    pub(super) fn war_master_just_died(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.war_master_state_mut(guid) {
            s.is_killed = true;
        }
    }

    /// `war_master_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn war_master_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Respawned-after-kill cleanup runs before everything.
        let killed = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::WarMaster(s)) if s.is_killed),
        );
        if killed {
            // `DeleteLater` (despawn without corpse).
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
        let Some(_victim) = self.script_combat_drive(guid, true) else {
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
        // Uses the unguarded add/clear pair here.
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
        // Whirlwind double-tap.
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
        // Charge at 8..25.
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
                // Charge target (`battleground_alterac.cpp:1112`): first
                // threat entry in the 8..25 band; the empty band
                // retries in `urand(5000, 10000)`.
                if let Some(target) = self.victim_in_range(guid, 8.0, 25.0) {
                    if self.do_cast_spell_if_can(
                        guid,
                        WARMASTER_SPELL_CHARGE,
                        CastTarget::Unit(target),
                    ) {
                        let next = self.rng.urand(12_000, 18_000);
                        if let Some(s) = self.war_master_state_mut(guid) {
                            s.charge_timer_ms = next;
                            s.global_cd_ms = 250;
                        }
                    }
                } else {
                    let retry = self.rng.urand(5000, 10_000);
                    if let Some(s) = self.war_master_state_mut(guid) {
                        s.charge_timer_ms = retry;
                    }
                }
            }
        }
        // Cleave.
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
        // Demoralizing shout.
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

    /// `bowman_reset` (1189-1193; the ctor aura/combat-movement
    /// setup needs template + motion helpers, NOTE-4/5).
    pub(super) fn bowman_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.bowman_state_mut(guid) {
            s.shoot_timer_ms = 100;
            s.reset_timer_ms = 3000;
        }
    }

    /// `bowman_just_reached_home`: re-root.
    pub(super) fn bowman_just_reached_home(&mut self, guid: ObjectGuid) {
        self.apply_aura_by_id(guid, BOWMAN_SPELL_ROOT_SELF, guid);
    }

    /// `bowman_move_in_line_of_sight`: 80.0 + LOS.
    pub(super) fn bowman_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // Pull gate (`battleground_alterac.cpp:1199`): valid target
        // inside 80.0 and LOS-clear (`TargetWithinShootRange`).
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 80.0 * 80.0
            }
            _ => false,
        };
        if near && self.unit_valid_attack_target(guid, who) && self.object_los_clear(guid, who) {
            self.attack_start(guid, who);
        }
    }

    /// `bowman_update`.
    pub(super) fn bowman_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Range-watch evade runs before the drive (1205-1215):
        // `!IsInEvadeMode && (!victim || !inRange)` (-parity fix;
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

    /// `dardosh_reset` + update.
    /// NOTE: the registration is commented out (4971-4976); implemented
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

    /// `korrak_reset` (empty) + `UpdateAI`.
    #[allow(clippy::unused_self)]
    pub(super) fn korrak_reset(&mut self, _guid: ObjectGuid) {}

    pub(super) fn korrak_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let _ = diff_ms;
        let appeared = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Korrak(s)) if s.appeared),
        );
        if !appeared {
            // `disappear_and_die` + `SetRespawnTime(7200)` :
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

    /// `av_war_rider_reset` (3607-3617; fly/walk need motion helpers, NOTE-5).
    pub(super) fn av_war_rider_reset(&mut self, guid: ObjectGuid) {
        // Reset : fly on,
        // walk off (timers below are already implemented).
        self.unit_set_fly(guid, true);
        self.set_walk(guid, false);
        if let Some(s) = self.av_war_rider_state_mut(guid) {
            s.moving_to_point = false;
            s.fireball_timer_ms = 0;
            s.volley_timer_ms = 8000;
            s.stun_bomb_timer_ms = 13_000;
        }
    }

    /// `av_war_rider_just_reached_home`: random patrol.
    pub(super) fn av_war_rider_just_reached_home(&mut self, guid: ObjectGuid) {
        // `MoveRandom`.
        self.creature_move_random(guid, true, 0.0, 0);
    }

    /// `av_war_rider_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn av_war_rider_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // First tick parks the rider at its patrol home, then evades.
        let moving = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::AvWarRider(s)) if s.moving_to_point),
        );
        if !moving {
            // Patrol-home seat by entry + `SetWanderDistance(55)`
            // (; `default:` returns with no home set).
            // NOTE: `SetCasterChaseDistance(25)` needs a drive consult
            // (the drive always chases to melee) — named remainder, owned
            // by the AV lane.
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
        // Targetless patrol acquisition (`battleground_alterac.cpp:3656`):
        // nearest hostile target in 50.0. The `HOME_MOTION_TYPE`
        // gate needs a motion-type read (S5 movement family).
        if self.unit_victim(guid).is_none() {
            if let Some(target) = self.select_nearest_target(guid, 50.0) {
                self.attack_start(guid, target);
            }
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

    /// `av_commander_reset` (empty) + `UpdateAI`.
    #[allow(clippy::unused_self)]
    pub(super) fn av_commander_reset(&mut self, _guid: ObjectGuid) {}

    pub(crate) fn av_commander_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Aura of command rides the six commander entries only
        // (`AV_CommanderAI`, `battleground_alterac.cpp:4276-4300`, S16).
        let entry = self.object_entry(guid).unwrap_or(0);
        let gated = matches!(
            entry,
            AV_NPC_COMMANDER_RANDOLPH
                | AV_NPC_COMMANDER_DARDOSH
                | AV_NPC_COMMANDER_MULFORT
                | AV_NPC_COMMANDER_LOUIS
                | AV_NPC_COMMANDER_DUFFY
                | AV_NPC_COMMANDER_KARL
        );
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
        if gated
            && due
            && self.do_cast_spell_if_can(guid, AV_SPELL_GRIP_OF_COMMAND, CastTarget::SelfCast)
        {
            if let Some(s) = self.av_commander_state_mut(guid) {
                s.grip_timer_ms = 9000;
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    /// `av_dismount_reset` (4322-4359; entry-gated mount, NOTE-4).
    pub(super) fn av_dismount_reset(&mut self, guid: ObjectGuid) {
        // Entry-gated mount :
        // the entry→display table is read inline (the keeps it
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

    /// `av_dismount_aggro`: dismount.
    pub(super) fn av_dismount_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // `unmount`.
        self.unit_unmount(guid);
    }

    /// `av_dismount_update`.
    pub(crate) fn av_dismount_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Aura of command rides MALGOR/MORTIMER only
        // (`AV_DismountAI`, `battleground_alterac.cpp:4356-4376`, S16).
        let entry = self.object_entry(guid).unwrap_or(0);
        let gated = matches!(entry, AV_NPC_MALGOR | AV_NPC_MORTIMER);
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
        if gated
            && due
            && self.do_cast_spell_if_can(guid, AV_SPELL_GRIP_OF_COMMAND, CastTarget::SelfCast)
        {
            if let Some(s) = self.av_dismount_state_mut(guid) {
                s.grip_timer_ms = 9000;
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    /// `frostwolf_shaman_reset`.
    pub(super) fn frostwolf_shaman_reset(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, AV_SPELL_LIGHTNING_SHIELD, CastTarget::SelfCast);
        if let Some(s) = self.frostwolf_shaman_state_mut(guid) {
            s.frost_shock_timer_ms = 5000;
            s.healing_wave_timer_ms = 0;
            s.first_aggro = true;
        }
        // Conditional re-mount/channel: needs the dropped
        // using-mount/channeling bools (see struct doc; the AV lane
        // owns re-adding them).
    }

    /// `frostwolf_shaman_aggro`.
    pub(super) fn frostwolf_shaman_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let first = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::FrostwolfShaman(s)) if s.first_aggro),
        );
        if first {
            // First-aggro :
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

    /// `frostwolf_shaman_update`.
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
            // Is a raw `CastSpell` (always re-cast, no CAST_OK gate).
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
        // Skips recast while LIGHTNING_SHIELD aura present.
        if shield_due && !self.bot_has_aura(guid, AV_SPELL_LIGHTNING_SHIELD) {
            self.do_cast_spell_if_can(guid, AV_SPELL_LIGHTNING_SHIELD, CastTarget::SelfCast);
            let next = self.rng.urand(9000, 11_000);
            if let Some(s) = self.frostwolf_shaman_state_mut(guid) {
                s.lightning_shield_timer_ms = next;
            }
        }
    }

    /// `druid_of_grove_reset`.
    pub(super) fn druid_of_grove_reset(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, AV_SPELL_THORNS, CastTarget::SelfCast);
        if let Some(s) = self.druid_of_grove_state_mut(guid) {
            s.roots_timer_ms = 3000;
            s.starfire_timer_ms = 0;
            s.first_aggro = true;
        }
        // Conditional re-mount/channel: needs the dropped
        // using-mount/channeling bools (see struct doc; the AV lane
        // owns re-adding them).
    }

    /// `druid_of_grove_aggro`.
    pub(super) fn druid_of_grove_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let first = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::DruidOfGrove(s)) if s.first_aggro),
        );
        if first {
            // First-aggro :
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

    /// `druid_of_grove_update`.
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
            // Is a raw `CastSpell` (no CAST_OK gate).
            self.do_cast_spell_if_can(guid, AV_SPELL_STARFIRE, CastTarget::Unit(victim));
            let next = self.rng.urand(7000, 9500);
            if let Some(s) = self.druid_of_grove_state_mut(guid) {
                s.starfire_timer_ms = next;
            }
        }
    }

    /// `av_mine_npc_reset`.
    pub(super) fn av_mine_npc_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.av_mine_npc_state_mut(guid) {
            s.bomb_launched = false;
            s.bomb_timer_ms = 2700;
            s.flash_bomb_timer_ms = 5000;
            s.landmine_timer_ms = 9000;
        }
        // S5/D19 false positive removed (open marker closed):
        // the oracle `AV_mineNpcAI::Reset` is empty
        // (`battleground_alterac.cpp:4700`); the file's only
        // `EnableMoveInLosEvent` (`:4867`) arms the
        // `npc_av_trigger_for_quest` trigger, whose Rust
        // `AvTriggerQuest` arm is already statically armed.
    }

    /// `av_mine_npc_just_respawned`: re-arm the BG landmine event.
    /// `just_respawned` HAS a live dispatcher. S16: re-arms via
    /// `bg_activate_event` (`BattleGroundAV.h:285-286` event ids);
    /// the `WithoutSpawn` half is vacuous here (spawning rides the
    /// BG event-object map, not this call).
    pub(crate) fn av_mine_npc_just_respawned(&mut self, guid: ObjectGuid) {
        // `AV_MineNPCAI::JustRespawned`
        // (`battleground_alterac.cpp:4597-4614`).
        const BG_AV_LANDMINES_HORDE: u8 = 100;
        const BG_AV_LANDMINES_ALLIANCE: u8 = 101;
        const NPC_LANDMINES_LAYER_A2: u32 = 13356;
        const NPC_LANDMINES_LAYER_H2: u32 = 13357;
        match self.object_entry(guid).unwrap_or(0) {
            NPC_LANDMINES_LAYER_A2 => self.bg_activate_event(BG_AV_LANDMINES_ALLIANCE, 0),
            NPC_LANDMINES_LAYER_H2 => self.bg_activate_event(BG_AV_LANDMINES_HORDE, 0),
            _ => {}
        }
    }

    /// `av_mine_npc_aggro`: zone-wide pull.
    pub(super) fn av_mine_npc_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// No-weapon shapeshift (`Unit::IsNoWeaponShapeShift`,
    /// `Unit.cpp:6017-6025`, S16): the unit's shapeshift form byte
    /// carries `SHAPESHIFT_FLAG_DONT_USE_WEAPON` (0x10) in the form
    /// store. Unknown forms read false (the oracle store always has
    /// the row; test worlds may not).
    fn av_no_weapon_shapeshift(&mut self, guid: ObjectGuid) -> bool {
        const DONT_USE_WEAPON: u32 = 0x10;
        let form = self
            .unit_base_mut(guid)
            .map_or(0, |u| u.values().get_byte(offsets::UNIT_FIELD_BYTES_1, 2));
        form != 0
            && self
                .stores
                .shapeshift_forms
                .get(&u32::from(form))
                .copied()
                .unwrap_or(0)
                & DONT_USE_WEAPON
                != 0
    }

    /// `av_mine_npc_update`.
    #[allow(clippy::too_many_lines)] // flash-bomb scan + bomb arms share one update
    pub(super) fn av_mine_npc_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Flash bomb vs shapeshifted players/pets within 35.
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
            // Flash bomb (`AV_MineNPCAI::UpdateAI`,
            // `battleground_alterac.cpp:4637-4655`, S16): the first
            // no-weapon-shapeshifted player within 35 (2D) takes
            // 29419, else the first in-range pet of a scanned player.
            // `m_bIsBombLaunched` sets on the first in-range
            // candidate even when the cast fails; the 7500 timer
            // re-arms only on `CAST_OK`.
            const FLASH_BOMB: u32 = 29419;
            let mut launched = false;
            if let Some(me) = self.unit_position(guid) {
                let in_range = |p: Position| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    dx * dx + dy * dy <= 35.0 * 35.0
                };
                let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
                for player in players {
                    let player_pos = self.unit_position(player);
                    if player_pos.is_none_or(|p| !in_range(p)) {
                        // The oracle's pet arm is an `else if`: the
                        // pet only counts when the player branch
                        // misses (out of range or not shapeshifted).
                        let pet = self
                            .pets
                            .iter()
                            .find(|(_, st)| st.owner == player)
                            .map(|(g, _)| *g);
                        if let Some(pet) = pet
                            && self.unit_position(pet).is_some_and(in_range)
                        {
                            if self.do_cast_spell_if_can(guid, FLASH_BOMB, CastTarget::Unit(pet))
                                && let Some(s) = self.av_mine_npc_state_mut(guid)
                            {
                                s.flash_bomb_timer_ms = 7500;
                            }
                            launched = true;
                            break;
                        }
                        continue;
                    }
                    if !self.av_no_weapon_shapeshift(player) {
                        let pet = self
                            .pets
                            .iter()
                            .find(|(_, st)| st.owner == player)
                            .map(|(g, _)| *g);
                        if let Some(pet) = pet
                            && self.unit_position(pet).is_some_and(in_range)
                        {
                            if self.do_cast_spell_if_can(guid, FLASH_BOMB, CastTarget::Unit(pet))
                                && let Some(s) = self.av_mine_npc_state_mut(guid)
                            {
                                s.flash_bomb_timer_ms = 7500;
                            }
                            launched = true;
                            break;
                        }
                        continue;
                    }
                    if self.do_cast_spell_if_can(guid, FLASH_BOMB, CastTarget::Unit(player))
                        && let Some(s) = self.av_mine_npc_state_mut(guid)
                    {
                        s.flash_bomb_timer_ms = 7500;
                    }
                    launched = true;
                    break;
                }
            }
            if let Some(s) = self.av_mine_npc_state_mut(guid) {
                s.bomb_launched = launched;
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
                // Casts on the victim even when the random target differs.
                if self.do_cast_spell_if_can(guid, AVMINE_SPELL_BOMB, CastTarget::Unit(victim)) {
                    if let Some(s) = self.av_mine_npc_state_mut(guid) {
                        s.bomb_timer_ms = 7500;
                        s.bomb_launched = true;
                    }
                }
            }
        }
        // Landmine at feet.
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

    /// `av_mines_reset` (empty) + `JustRespawned`/`UpdateAI` reinforcement
    /// upgrades (4700-4707, 4842-4852) via `select_creature_entry`.
    #[allow(clippy::unused_self)]
    pub(super) fn av_mines_reset(&mut self, _guid: ObjectGuid) {}

    /// `av_mines_select_entry` (4709-4840): BG reinforcement level
    /// maps the spawn entry to its seasoned/veteran/champion upgrade.
    /// Reinforcement-level entry select
    /// (`BattleGroundAV::getReinforcementLevelGroundUnit`): feeds the
    /// entry morph in the callers below.
    /// Narrowed (S16, BG-system seam): the select needs the live BG
    /// reinforcement level per faction (resource counters with the
    /// 500/1000/1500 thresholds, `BattleGroundAV::setReinforcement
    /// LevelGroundUnit`), which no BG state tracks; identity mapping
    /// kept (AV lane). The 8-row entry table (`:4719-4819`) is
    /// recorded here for the slice that lands the level state.
    fn av_mines_select_entry(&mut self, guid: ObjectGuid) -> u32 {
        self.av_mines_state_mut(guid)
            .map_or(0, |s| s.original_entry)
    }

    pub(super) fn av_mines_just_respawned(&mut self, guid: ObjectGuid) {
        // Entry restore (reinforcement-level entry, same
        // `getReinforcementLevelGroundUnit` + `UpdateEntry` shape as
        // the select helper's doc).
        let entry = self.av_mines_select_entry(guid);
        self.creature_update_entry(guid, entry);
    }

    pub(super) fn av_mines_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        // Entry restore (same shape as just-respawned above).
        let entry = self.av_mines_select_entry(guid);
        self.creature_update_entry(guid, entry);
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    /// `av_trigger_for_quest` reset + `av_trigger_quest_move_in_line_of_sight`.
    /// STATELESS (no state struct; no accessor).
    pub(crate) fn av_trigger_quest_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        // `npc_av_trigger_for_questAI::MoveInLineOfSight`
        // (`battleground_alterac.cpp:4863-4878`, S16): a player
        // within 10 takes kill credit for the trigger's entry.
        // `quest_kill_credit_one` is the single-recipient credit
        // body (no group spread, matching the oracle call).
        if !who.is_player() {
            return;
        }
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(a), Some(b)) => {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy <= 10.0 * 10.0
            }
            _ => false,
        };
        if near && let Some(entry) = self.object_entry(guid) {
            self.quest_kill_credit_one(who, guid, entry);
        }
    }
}
