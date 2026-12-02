//! Scholomance + Western Plaguelands creature scripts.
//!
//! Lane `cai_scholomance_wpl`: per-script consts + state (12 `*Ai` structs)
//! and the `Map` bodies for the Scholomance boss + WPL creature scripts.
//! Shared content-script dispatch (`CreatureScriptAi` variants, `for_script`
//! arms, `creature_script_*` arms) stays in the parent `content` module and
//! routes here.
//!
//! Fork: `vmangos/src/scripts/.../western_plaguelands/scholomance/`
//! plus WPL files (per-script files cited in the moved census header below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_scholomance_wpl (consts + state) =====
#[allow(dead_code)] // used by undispatched hooks (step-3 remainder)
const ANDORHAL_GO_BEACON_TORCH: u32 = 176_093;
#[allow(dead_code)] // used by undispatched hooks (step-3 remainder)
const CAULDRON_NPC_FELSTONE: u32 = 11_075;
#[allow(dead_code)] // used by undispatched hooks (step-3 remainder)
const CAULDRON_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;
// Scratch transcription (Tier 3 lane): Scholomance bosses + Western Plaguelands
// CreatureAI scripts -> Rust `Map` methods. Integration landed:
// `CreatureScriptAi` variants + `for_script` arms + local `*_state_mut`
// accessors + `creature_script_*` dispatcher arms all present (parent
// routes here).
//
// Per-script census {script_name, suggested variant, state struct, hooks}:
// - boss_doctor_theolen_krastinov -> TheolenKrastinov, TheolenKrastinovAi,
//   hooks: reset / aggro(none) / update / just_died.
// - boss_illucia_barov -> IlluciaBarov, IlluciaBarovAi,
//   hooks: reset / update / just_died.
// - boss_instructor_malicia -> InstructorMalicia, InstructorMaliciaAi,
//   hooks: reset / update / just_died.
// - boss_jandice_barov -> JandiceBarov, JandiceBarovAi,
//   hooks: reset / update / just_died / damage_taken.
// - mob_illusionofjandicebarov -> JandiceIllusion, JandiceIllusionAi,
//   hooks: reset (urand roll lives here) / update.
// - boss_lord_alexei_barov -> AlexeiBarov, AlexeiBarovAi,
//   hooks: reset / update / just_died.
// - boss_lorekeeper_polkelt -> LorekeeperPolkelt, LorekeeperPolkeltAi,
//   hooks: reset / aggro / update / just_died.
// - boss_boss_ras_frostwhisper (fork double-`boss_` name, cpp 129) ->
//   RasFrostwhisper, RasFrostwhisperAi, hooks: reset / update (no JustDied).
// - boss_the_ravenian -> TheRavenian, TheRavenianAi,
//   hooks: reset / update / just_died.
// - boss_vectus -> Vectus, VectusAi,
//   hooks: reset / move_in_line_of_sight / update.
// - npc_scholomance_student -> ScholomanceStudent, ScholomanceStudentAi,
//   hooks: reset (empty) / aggro / spell_hit / just_died / just_respawned /
//   enter_evade (pre-base only; dispatcher calls reset after).
// - npc_the_scourge_cauldron -> STATELESS (no member fields),
//   hooks: reset / move_in_line_of_sight.
// - npc_andorhal_tower (Scripted_NoMovementAI) -> STATELESS,
//   hooks: reset / move_in_line_of_sight.
// - npc_highprotectorlorik -> HighprotectorLorik, HighprotectorLorikAi,
//   hooks: reset / update (no JustDied).
//
// Reused from content.rs (NOT redefined): DONE, SCH_TYPE_GANDLING,
// SCH_TYPE_THEOLEN, SCH_TYPE_MALICIA, SCH_TYPE_ILLUCIABAROV,
// SCH_TYPE_ALEXEIBAROV, SCH_TYPE_POLKELT, SCH_TYPE_RAVENIAN,
// SCH_TYPE_KIRTONOS, SCH_DATA_VECTUS, SCH_DATA_MARDUKE, SCH_NOT_STARTED.
//
// Dropped fork members (never read, write-only or commented out):
// - malicia TouchCounter (fork checks HealingTouch_Timer, never the counter).
// - ravenian HasYelled (set false in Reset, never read).
// - vectus m_uiFrenzy_Timer (whole frenzy block commented out, cpp 190-203).
// - jandice Illusioncounter (commented out, cpp 41).
// - jandice SPELL_BANISH (8994), SPELL_ILLUSION (17773), SPELL_PHASING
//   (16122): enum-only, never cast.
// - lorik m_uiDiff_Add (set 0 in Reset, never read) and NPC_HIGHPROTECTORLORIK
//   (1846, self entry, never referenced).

// ---- `boss_doctor_theolen_krastinov` (theolen cpp 12-17) ----
const THEOLEN_SPELL_REND: u32 = 16_509;
const THEOLEN_SPELL_BACKHAND: u32 = 18_103;
/// `SPELL_FRENZY` (`boss_doctor_theolen_krastinov.cpp:33`; same id as
/// the Herod frenzy, separately defined per fork file).
const THEOLEN_SPELL_FRENZY: u32 = 8269;
const THEOLEN_EMOTE_GENERIC_FRENZY_KILL: i32 = 7797;

/// `boss_theolenkrastinovAI` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct TheolenKrastinovAi {
    rend_timer_ms: u32,
    backhand_timer_ms: u32,
    frenzy_timer_ms: u32,
}

impl TheolenKrastinovAi {
    pub(super) fn new() -> Self {
        Self {
            rend_timer_ms: 8000,
            backhand_timer_ms: 9000,
            frenzy_timer_ms: 1000,
        }
    }
}

// ---- `boss_illucia_barov` (illucia cpp 20-23) ----
const ILLUCIA_SPELL_CURSE_OF_AGONY: u32 = 18_671;
const ILLUCIA_SPELL_SHADOWSHOCK: u32 = 20_603;
const ILLUCIA_SPELL_SILENCE: u32 = 15_487;
const ILLUCIA_SPELL_FEAR: u32 = 6215;

/// `boss_illuciabarovAI` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct IlluciaBarovAi {
    curse_of_agony_timer_ms: u32,
    shadowshock_timer_ms: u32,
    silence_timer_ms: u32,
    fear_timer_ms: u32,
}

impl IlluciaBarovAi {
    pub(super) fn new() -> Self {
        Self {
            curse_of_agony_timer_ms: 18_000,
            shadowshock_timer_ms: 9000,
            silence_timer_ms: 5000,
            fear_timer_ms: 30_000,
        }
    }
}

// ---- `boss_instructor_malicia` (malicia cpp 20-24) ----
const MALICIA_SPELL_CALL_OF_GRAVES: u32 = 17_831;
const MALICIA_SPELL_CORRUPTION: u32 = 11_672;
const MALICIA_SPELL_FLASH_HEAL: u32 = 10_917;
const MALICIA_SPELL_RENEW: u32 = 10_929;
const MALICIA_SPELL_HEALING_TOUCH: u32 = 9889;

/// `boss_instructormaliciaAI` state (`TouchCounter` dropped, see header).
pub(crate) struct InstructorMaliciaAi {
    call_of_graves_timer_ms: u32,
    corruption_timer_ms: u32,
    flash_heal_timer_ms: u32,
    renew_timer_ms: u32,
    healing_touch_timer_ms: u32,
    flash_counter: u32,
}

impl InstructorMaliciaAi {
    pub(super) fn new() -> Self {
        Self {
            call_of_graves_timer_ms: 4000,
            corruption_timer_ms: 8000,
            flash_heal_timer_ms: 22_000,
            renew_timer_ms: 15_000,
            healing_touch_timer_ms: 25_000,
            flash_counter: 0,
        }
    }
}

// ---- `boss_jandice_barov` (jandice cpp 13-19 + 24) ----
const JANDICE_SPELL_CURSE_OF_BLOOD: u32 = 16_098;
const JANDICE_SPELL_CLEAVE: u32 = 15_584;
const JANDICE_SPELL_DROP_JOURNAL: u32 = 26_096;
const JANDICE_NPC_ILLUSION: u32 = 11_439;
const JANDICE_TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN: u32 = 2;
const JANDICE_FACTION_VISIBLE: u32 = 14;
const JANDICE_FACTION_HIDDEN: u32 = 35;
const JANDICE_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;

/// `boss_jandicebarovAI` state (`IllusionGUIDS` = illusion guids).
pub(crate) struct JandiceBarovAi {
    curse_of_blood_timer_ms: u32,
    illusion_timer_ms: u32,
    invisible_timer_ms: u32,
    invisible: bool,
    damage_taken: u32,
    check_for_damage: bool,
    illusion_guids: Vec<ObjectGuid>,
}

impl JandiceBarovAi {
    pub(super) fn new() -> Self {
        Self {
            curse_of_blood_timer_ms: 10_000,
            illusion_timer_ms: 15_000,
            invisible_timer_ms: 3000,
            invisible: false,
            damage_taken: 0,
            check_for_damage: false,
            illusion_guids: Vec::new(),
        }
    }
}

/// `mob_illusionofjandicebarovAI` state.
pub(crate) struct JandiceIllusionAi {
    cleave_timer_ms: u32,
}

impl JandiceIllusionAi {
    pub(super) fn new() -> Self {
        Self {
            cleave_timer_ms: 0, // rolled by `jandice_illusion_reset` (needs RNG)
        }
    }
}

// ---- `boss_lord_alexei_barov` (alexei cpp 24-25) ----
const ALEXEI_SPELL_IMMOLATE: u32 = 15_570;
const ALEXEI_SPELL_VEIL_OF_SHADOW: u32 = 17_820;

/// `boss_lordalexeibarovAI` state.
pub(crate) struct AlexeiBarovAi {
    immolate_timer_ms: u32,
    veil_of_shadow_timer_ms: u32,
}

impl AlexeiBarovAi {
    pub(super) fn new() -> Self {
        Self {
            immolate_timer_ms: 7000,
            veil_of_shadow_timer_ms: 15_000,
        }
    }
}

// ---- `boss_lorekeeper_polkelt` (polkelt cpp 20-23) ----
const POLKELT_SPELL_VOLATILE_INFECTION: u32 = 24_928;
const POLKELT_SPELL_DARKPLAGUE_AURA: u32 = 12_038;
const POLKELT_SPELL_CORROSIVE_ACID: u32 = 8245;
const POLKELT_SPELL_NOXIOUS_CATALYST: u32 = 18_151;

/// `boss_lorekeeperpolkeltAI` state (no darkplague timer in fork).
#[allow(clippy::struct_field_names)]
pub(crate) struct LorekeeperPolkeltAi {
    volatile_infection_timer_ms: u32,
    corrosive_acid_timer_ms: u32,
    noxious_catalyst_timer_ms: u32,
}

impl LorekeeperPolkeltAi {
    pub(super) fn new() -> Self {
        Self {
            volatile_infection_timer_ms: 38_000,
            corrosive_acid_timer_ms: 45_000,
            noxious_catalyst_timer_ms: 35_000,
        }
    }
}

// ---- `boss_ras_frostwhisper` (ras cpp 20-25) ----
const RAS_SPELL_FROSTBOLT: u32 = 21_369;
const RAS_SPELL_ICE_ARMOR: u32 = 18_100;
const RAS_SPELL_FREEZE: u32 = 18_763;
const RAS_SPELL_FEAR: u32 = 26_070;
const RAS_SPELL_CHILL_NOVA: u32 = 18_099;
const RAS_SPELL_FROST_VOLLEY: u32 = 8398;

/// `boss_rasfrostAI` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct RasFrostwhisperAi {
    ice_armor_timer_ms: u32,
    frostbolt_timer_ms: u32,
    freeze_timer_ms: u32,
    fear_timer_ms: u32,
    chill_nova_timer_ms: u32,
    frost_volley_timer_ms: u32,
}

impl RasFrostwhisperAi {
    pub(super) fn new() -> Self {
        Self {
            ice_armor_timer_ms: 2000,
            frostbolt_timer_ms: 8000,
            chill_nova_timer_ms: 12_000,
            freeze_timer_ms: 18_000,
            frost_volley_timer_ms: 24_000,
            fear_timer_ms: 45_000,
        }
    }
}

// ---- `boss_the_ravenian` (ravenian cpp 20-23) ----
const RAVENIAN_SPELL_TRAMPLE: u32 = 15_550;
const RAVENIAN_SPELL_CLEAVE: u32 = 20_691;
const RAVENIAN_SPELL_SUNDERING_CLEAVE: u32 = 25_174;
const RAVENIAN_SPELL_KNOCK_AWAY: u32 = 10_101;

/// `boss_theravenianAI` state (`HasYelled` dropped, see header).
#[allow(clippy::struct_field_names)]
pub(crate) struct TheRavenianAi {
    trample_timer_ms: u32,
    cleave_timer_ms: u32,
    sundering_cleave_timer_ms: u32,
    knock_away_timer_ms: u32,
}

impl TheRavenianAi {
    pub(super) fn new() -> Self {
        Self {
            trample_timer_ms: 24_000,
            cleave_timer_ms: 15_000,
            sundering_cleave_timer_ms: 40_000,
            knock_away_timer_ms: 32_000,
        }
    }
}

// ---- `boss_vectus` (vectus cpp 24-37) ----
const VECTUS_NPC_STUDENT: u32 = 10_475;
const VECTUS_NPC_MARDUK_BLACKPOOL: u32 = 10_433;
const VECTUS_NPC_VECTUS: u32 = 10_432;
const VECTUS_GO_DAWN_GAMBIT: u32 = 177_304;
const VECTUS_SPEECH_GAMBIT_EVENT_START: i32 = 6883;
const VECTUS_FACTION_MONSTER: u32 = 16;
const VECTUS_SPELL_STUDENT_TRANSFORM: u32 = 18_115;
const VECTUS_SPELL_FLAMESTRIKE: u32 = 18_399;
const VECTUS_SPELL_BLAST_WAVE: u32 = 16_046;

/// `boss_vectusAI` state (`pGambit` = `gambit_go`; frenzy timer dropped).
#[allow(clippy::struct_excessive_bools)] // fork member-for-member
pub(crate) struct VectusAi {
    flame_strike_timer_ms: u32,
    blast_wave_timer_ms: u32,
    gambit_event_timer_ms: u32,
    full_aggro_done: bool,
    gambit_done: bool,
    gambit_started: bool,
    gambit_found: bool,
    #[allow(dead_code)] // fork field; reader unmodeled (see lane unresolved)
    dialogue_started: bool,
    gambit_go: Option<ObjectGuid>,
}

impl VectusAi {
    pub(super) fn new() -> Self {
        Self {
            flame_strike_timer_ms: 2000,
            blast_wave_timer_ms: 14_000,
            gambit_event_timer_ms: 0,
            full_aggro_done: false,
            gambit_done: false,
            gambit_started: false,
            gambit_found: false,
            dialogue_started: false,
            gambit_go: None,
        }
    }
}

/// `npc_scholomance_studentAI` state.
pub(crate) struct ScholomanceStudentAi {
    is_transformed: bool,
}

impl ScholomanceStudentAi {
    pub(super) fn new() -> Self {
        Self {
            is_transformed: false,
        }
    }
}

// ---- `western_plaguelands` (wpl cpp 106-114) ----
const LORIK_SPELL_RETRIBUTION_AURA: u32 = 8990;
const LORIK_SPELL_ARCANE_BLAST: u32 = 10_833;
const LORIK_SPELL_DIVINE_SHIELD: u32 = 13_874;
const LORIK_SPELL_HOLY_LIGHT: u32 = 15_493;
const LORIK_SPELL_SHIELD_SLAM: u32 = 15_655;

/// `npc_highprotectorlorikAI` state (`m_uiDiff_Add` dropped, see header).
#[allow(clippy::struct_field_names)]
pub(crate) struct HighprotectorLorikAi {
    global_cooldown_ms: u32,
    arcane_blast_timer_ms: u32,
    divine_shield_timer_ms: u32,
    holy_light_timer_ms: u32,
    shield_slam_timer_ms: u32,
}

impl HighprotectorLorikAi {
    pub(super) fn new() -> Self {
        Self {
            global_cooldown_ms: 0,
            arcane_blast_timer_ms: 7000,
            divine_shield_timer_ms: 2000,
            holy_light_timer_ms: 2000,
            shield_slam_timer_ms: 2000,
        }
    }
}

// ---- `npc_the_scourge_cauldron` (wpl cpp 45-58) ----

// ---- `npc_andorhal_tower` (wpl cpp 79-82) ----

impl Map {
    fn theolen_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TheolenKrastinovAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::TheolenKrastinov(s)) => Some(s),
            _ => None,
        }
    }

    fn illucia_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut IlluciaBarovAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::IlluciaBarov(s)) => Some(s),
            _ => None,
        }
    }

    fn malicia_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut InstructorMaliciaAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::InstructorMalicia(s)) => Some(s),
            _ => None,
        }
    }

    fn jandice_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut JandiceBarovAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::JandiceBarov(s)) => Some(s),
            _ => None,
        }
    }

    fn jandice_illusion_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut JandiceIllusionAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::JandiceIllusion(s)) => Some(s),
            _ => None,
        }
    }

    fn alexei_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AlexeiBarovAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::AlexeiBarov(s)) => Some(s),
            _ => None,
        }
    }

    fn polkelt_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut LorekeeperPolkeltAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::LorekeeperPolkelt(s)) => Some(s),
            _ => None,
        }
    }

    fn ras_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RasFrostwhisperAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::RasFrostwhisper(s)) => Some(s),
            _ => None,
        }
    }

    fn ravenian_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TheRavenianAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::TheRavenian(s)) => Some(s),
            _ => None,
        }
    }

    fn vectus_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VectusAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Vectus(s)) => Some(s),
            _ => None,
        }
    }

    fn student_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ScholomanceStudentAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::ScholomanceStudent(s)) => Some(s),
            _ => None,
        }
    }

    fn lorik_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HighprotectorLorikAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::HighprotectorLorik(s)) => Some(s),
            _ => None,
        }
    }

    /// `boss_theolenkrastinovAI::Reset` (cpp 33-38).
    pub(super) fn theolen_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.theolen_state_mut(guid) {
            s.rend_timer_ms = 8000;
            s.backhand_timer_ms = 9000;
            s.frenzy_timer_ms = 1000;
        }
    }

    /// `boss_theolenkrastinovAI::JustDied` (cpp 40-44).
    pub(super) fn theolen_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(SCH_TYPE_THEOLEN, DONE);
    }

    /// `boss_theolenkrastinovAI::UpdateAI` (cpp 46-77).
    pub(super) fn theolen_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Rend_Timer.
        let rend_due = {
            let Some(s) = self.theolen_state_mut(guid) else {
                return;
            };
            if s.rend_timer_ms < diff_ms {
                true
            } else {
                s.rend_timer_ms -= diff_ms;
                false
            }
        };
        if rend_due {
            self.do_cast_spell_if_can(guid, THEOLEN_SPELL_REND, CastTarget::Unit(victim));
            if let Some(s) = self.theolen_state_mut(guid) {
                s.rend_timer_ms = 10_000;
            }
        }
        // Backhand_Timer (+ threat wipe).
        let backhand_due = {
            let Some(s) = self.theolen_state_mut(guid) else {
                return;
            };
            if s.backhand_timer_ms < diff_ms {
                true
            } else {
                s.backhand_timer_ms -= diff_ms;
                false
            }
        };
        if backhand_due {
            self.do_cast_spell_if_can(guid, THEOLEN_SPELL_BACKHAND, CastTarget::Unit(victim));
            self.modify_threat_percent_of(guid, victim, -100);
            if let Some(s) = self.theolen_state_mut(guid) {
                s.backhand_timer_ms = 10_000;
            }
        }
        // Frenzy_Timer (only ticks below 26% health, fork order).
        if self.creature_health_percent(guid) < 26.0 {
            let frenzy_due = {
                let Some(s) = self.theolen_state_mut(guid) else {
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
                && self.do_cast_spell_if_can(guid, THEOLEN_SPELL_FRENZY, CastTarget::SelfCast)
            {
                self.do_script_text(THEOLEN_EMOTE_GENERIC_FRENZY_KILL, guid, None, -1);
                if let Some(s) = self.theolen_state_mut(guid) {
                    s.frenzy_timer_ms = 120_000;
                }
            }
        }
    }

    /// `boss_illuciabarovAI::Reset` (cpp 33-39).
    pub(super) fn illucia_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.illucia_state_mut(guid) {
            s.curse_of_agony_timer_ms = 18_000;
            s.shadowshock_timer_ms = 9000;
            s.silence_timer_ms = 5000;
            s.fear_timer_ms = 30_000;
        }
    }

    /// `boss_illuciabarovAI::JustDied` (cpp 41-45).
    pub(super) fn illucia_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(SCH_TYPE_ILLUCIABAROV, DONE);
    }

    /// `boss_illuciabarovAI::UpdateAI` (cpp 47-84).
    pub(super) fn illucia_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // CurseOfAgony_Timer.
        let agony_due = {
            let Some(s) = self.illucia_state_mut(guid) else {
                return;
            };
            if s.curse_of_agony_timer_ms < diff_ms {
                true
            } else {
                s.curse_of_agony_timer_ms -= diff_ms;
                false
            }
        };
        if agony_due {
            self.do_cast_spell_if_can(guid, ILLUCIA_SPELL_CURSE_OF_AGONY, CastTarget::Unit(victim));
            if let Some(s) = self.illucia_state_mut(guid) {
                s.curse_of_agony_timer_ms = 30_000;
            }
        }
        // ShadowShock_Timer (random target).
        let shock_due = {
            let Some(s) = self.illucia_state_mut(guid) else {
                return;
            };
            if s.shadowshock_timer_ms < diff_ms {
                true
            } else {
                s.shadowshock_timer_ms -= diff_ms;
                false
            }
        };
        if shock_due {
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — boss_illucia_barov.cpp:73.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                self.do_cast_spell_if_can(
                    guid,
                    ILLUCIA_SPELL_SHADOWSHOCK,
                    CastTarget::Unit(target),
                );
            }
            if let Some(s) = self.illucia_state_mut(guid) {
                s.shadowshock_timer_ms = 12_000;
            }
        }
        // Silence_Timer.
        let silence_due = {
            let Some(s) = self.illucia_state_mut(guid) else {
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
            self.do_cast_spell_if_can(guid, ILLUCIA_SPELL_SILENCE, CastTarget::Unit(victim));
            if let Some(s) = self.illucia_state_mut(guid) {
                s.silence_timer_ms = 14_000;
            }
        }
        // Fear_Timer.
        let fear_due = {
            let Some(s) = self.illucia_state_mut(guid) else {
                return;
            };
            if s.fear_timer_ms < diff_ms {
                true
            } else {
                s.fear_timer_ms -= diff_ms;
                false
            }
        };
        if fear_due {
            self.do_cast_spell_if_can(guid, ILLUCIA_SPELL_FEAR, CastTarget::Unit(victim));
            if let Some(s) = self.illucia_state_mut(guid) {
                s.fear_timer_ms = 30_000;
            }
        }
    }

    /// `boss_instructormaliciaAI::Reset` (cpp 33-42).
    pub(super) fn malicia_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.malicia_state_mut(guid) {
            s.call_of_graves_timer_ms = 4000;
            s.corruption_timer_ms = 8000;
            s.flash_heal_timer_ms = 22_000;
            s.renew_timer_ms = 15_000;
            s.healing_touch_timer_ms = 25_000;
            s.flash_counter = 0;
        }
    }

    /// `boss_instructormaliciaAI::JustDied` (cpp 44-48).
    pub(super) fn malicia_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(SCH_TYPE_MALICIA, DONE);
    }

    /// `boss_instructormaliciaAI::UpdateAI` (cpp 50-106).
    pub(super) fn malicia_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // CallOfGraves_Timer.
        let graves_due = {
            let Some(s) = self.malicia_state_mut(guid) else {
                return;
            };
            if s.call_of_graves_timer_ms < diff_ms {
                true
            } else {
                s.call_of_graves_timer_ms -= diff_ms;
                false
            }
        };
        if graves_due {
            self.do_cast_spell_if_can(guid, MALICIA_SPELL_CALL_OF_GRAVES, CastTarget::Unit(victim));
            if let Some(s) = self.malicia_state_mut(guid) {
                s.call_of_graves_timer_ms = 65_000;
            }
        }
        // Corruption_Timer (random target).
        let corruption_due = {
            let Some(s) = self.malicia_state_mut(guid) else {
                return;
            };
            if s.corruption_timer_ms < diff_ms {
                true
            } else {
                s.corruption_timer_ms -= diff_ms;
                false
            }
        };
        if corruption_due {
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — boss_instructor_malicia.cpp:80.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                self.do_cast_spell_if_can(guid, MALICIA_SPELL_CORRUPTION, CastTarget::Unit(target));
            }
            if let Some(s) = self.malicia_state_mut(guid) {
                s.corruption_timer_ms = 24_000;
            }
        }
        // Renew_Timer.
        let renew_due = {
            let Some(s) = self.malicia_state_mut(guid) else {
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
            self.do_cast_spell_if_can(guid, MALICIA_SPELL_RENEW, CastTarget::SelfCast);
            if let Some(s) = self.malicia_state_mut(guid) {
                s.renew_timer_ms = 10_000;
            }
        }
        // FlashHeal_Timer (5-heal burst: 2 short + long).
        let flash_due = {
            let Some(s) = self.malicia_state_mut(guid) else {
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
            self.do_cast_spell_if_can(guid, MALICIA_SPELL_FLASH_HEAL, CastTarget::SelfCast);
            if let Some(s) = self.malicia_state_mut(guid) {
                if s.flash_counter < 2 {
                    s.flash_heal_timer_ms = 5000;
                    s.flash_counter += 1;
                } else {
                    s.flash_counter = 0;
                    s.flash_heal_timer_ms = 30_000;
                }
            }
        }
        // HealingTouch_Timer (fork compares the un-reset timer to 2;
        // TouchCounter is write-only in the fork and dropped).
        let touch_due = {
            let Some(s) = self.malicia_state_mut(guid) else {
                return;
            };
            if s.healing_touch_timer_ms < diff_ms {
                true
            } else {
                s.healing_touch_timer_ms -= diff_ms;
                false
            }
        };
        if touch_due {
            self.do_cast_spell_if_can(guid, MALICIA_SPELL_HEALING_TOUCH, CastTarget::SelfCast);
            if let Some(s) = self.malicia_state_mut(guid) {
                if s.healing_touch_timer_ms < 2 {
                    s.healing_touch_timer_ms = 5500;
                    // fork `++TouchCounter` (never read; field dropped).
                } else {
                    // fork `TouchCounter = 0` (never read; field dropped).
                    s.healing_touch_timer_ms = 30_000;
                }
            }
        }
    }

    /// `boss_jandicebarovAI::Reset` (cpp 49-57; fork leaves
    /// `IllusionGUIDS` uncleared here).
    pub(super) fn jandice_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.jandice_state_mut(guid) {
            s.curse_of_blood_timer_ms = 10_000;
            s.illusion_timer_ms = 15_000;
            s.invisible_timer_ms = 3000;
            s.invisible = false;
            s.damage_taken = 0;
            s.check_for_damage = false;
        }
    }

    /// `boss_jandicebarovAI::SummonIllusions` (cpp 59-66): fork
    /// `DoSpawnCreature(11439, 10.0f, TIMED_OR_CORPSE, 60000)` spawns at a
    /// random point within 10y; approximated with an frand box (herod style).
    fn jandice_summon_illusions(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let me = self.unit_position(guid).unwrap_or_default();
        let jx = self.rng.frand(-10.0, 10.0);
        let jy = self.rng.frand(-10.0, 10.0);
        let at = Position::new(me.x + jx, me.y + jy, me.z, 0.0);
        let summoned = self.summon_creature(
            JANDICE_NPC_ILLUSION,
            at,
            guid,
            JANDICE_TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN,
            60_000,
        );
        if let Some(created) = summoned {
            self.attack_start(created, victim);
            if let Some(s) = self.jandice_state_mut(guid) {
                s.illusion_guids.push(created);
            }
        }
    }

    /// `boss_jandicebarovAI::UnsummonIllusions` (cpp 68-79).
    fn jandice_unsummon_illusions(&mut self, guid: ObjectGuid) {
        let guids = self
            .jandice_state_mut(guid)
            .map(|s| std::mem::take(&mut s.illusion_guids))
            .unwrap_or_default();
        for g in guids {
            if self.creatures.contains_key(&g) {
                self.despawn_creature_now(g, 0);
            }
            // else fork `sLog` missing-creature line (no log helper ported).
        }
    }

    /// `boss_jandicebarovAI::JustDied` (cpp 81-90).
    pub(super) fn jandice_just_died(&mut self, guid: ObjectGuid) {
        self.jandice_unsummon_illusions(guid);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !JANDICE_UNIT_FLAG_NOT_SELECTABLE,
        );
        // `SetVisibility(VISIBILITY_ON)` (cpp 85).
        self.set_visibility(guid, UnitVisibility::On);
        // NEEDS-MAP-HELPER: `sWorld.GetWowPatch() >= WOW_PATCH_109` gate (cpp 87).
        let _ = self.cast_spell(
            guid,
            JANDICE_SPELL_DROP_JOURNAL,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                triggered_by_aura: false,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        );
    }

    /// `boss_jandicebarovAI::DamageTaken` (cpp 92-102; routed via
    /// `creature_script_damage_taken`).
    pub(super) fn jandice_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        let dealt = *damage;
        let over = {
            let Some(s) = self.jandice_state_mut(guid) else {
                return;
            };
            if !s.check_for_damage {
                return;
            }
            s.damage_taken = s.damage_taken.saturating_add(dealt);
            if s.damage_taken <= 500 {
                return;
            }
            s.check_for_damage = false;
            s.damage_taken = 0;
            true
        };
        if over {
            self.jandice_unsummon_illusions(guid);
        }
    }

    /// `boss_jandicebarovAI::UpdateAI` (cpp 104-156). The invisible
    /// preamble runs before the combat drive (fork order).
    pub(super) fn jandice_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let invisible = self.jandice_state_mut(guid).is_some_and(|s| s.invisible);
        if invisible {
            let due = {
                let Some(s) = self.jandice_state_mut(guid) else {
                    return;
                };
                if s.invisible_timer_ms < diff_ms {
                    true
                } else {
                    s.invisible_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // Become visible again.
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                    JANDICE_FACTION_VISIBLE,
                );
                let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags & !JANDICE_UNIT_FLAG_NOT_SELECTABLE,
                );
                // `SetVisibility(VISIBILITY_ON)` (cpp 111).
                self.set_visibility(guid, UnitVisibility::On);
                if let Some(s) = self.jandice_state_mut(guid) {
                    s.invisible = false;
                    s.damage_taken = 0;
                    s.check_for_damage = true;
                }
            } else {
                // Do nothing while invisible.
                return;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // CurseOfBlood_Timer.
        let curse_due = {
            let Some(s) = self.jandice_state_mut(guid) else {
                return;
            };
            if s.curse_of_blood_timer_ms < diff_ms {
                true
            } else {
                s.curse_of_blood_timer_ms -= diff_ms;
                false
            }
        };
        if curse_due {
            self.do_cast_spell_if_can(guid, JANDICE_SPELL_CURSE_OF_BLOOD, CastTarget::Unit(victim));
            if let Some(s) = self.jandice_state_mut(guid) {
                s.curse_of_blood_timer_ms = 30_000;
            }
        }
        // Illusion_Timer (skipped while invisible, fork `!Invisible &&`).
        let illusion_due = {
            let Some(s) = self.jandice_state_mut(guid) else {
                return;
            };
            if !s.invisible && s.illusion_timer_ms < diff_ms {
                true
            } else {
                s.illusion_timer_ms = s.illusion_timer_ms.saturating_sub(diff_ms);
                false
            }
        };
        if illusion_due {
            // `InterruptNonMeleeSpells(false)` (cpp 138).
            self.interrupt_non_melee_spells(guid, false, 0);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                JANDICE_FACTION_HIDDEN,
            );
            let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                flags | JANDICE_UNIT_FLAG_NOT_SELECTABLE,
            );
            self.modify_threat_percent_of(guid, victim, -99);
            // `SetVisibility(VISIBILITY_OFF)` (cpp 142).
            self.set_visibility(guid, UnitVisibility::Off);
            if let Some(s) = self.jandice_state_mut(guid) {
                s.damage_taken = 0;
                s.invisible = true;
                s.invisible_timer_ms = 3000;
                s.illusion_timer_ms = 25_000;
            }
            // Summon 10 illusions on random gamers.
            for _ in 0..10 {
                // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — boss_jandice_barov.cpp:163.
                if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                    self.jandice_summon_illusions(guid, target);
                }
            }
        }
    }

    /// `mob_illusionofjandicebarovAI::Reset` (cpp 172-176; the urand
    /// start roll runs here since Reset runs from the ctor).
    pub(super) fn jandice_illusion_reset(&mut self, guid: ObjectGuid) {
        let roll = self.rng.urand(2000, 8000);
        if let Some(s) = self.jandice_illusion_state_mut(guid) {
            s.cleave_timer_ms = roll;
        }
        // NEEDS-MAP-HELPER: `ApplySpellImmune(0, IMMUNITY_DAMAGE,
        // SPELL_SCHOOL_MASK_MAGIC, true)` (cpp 175).
    }

    /// `mob_illusionofjandicebarovAI::UpdateAI` (cpp 178-194).
    pub(super) fn jandice_illusion_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Cleave_Timer (re-roll only on successful cast, fork order).
        let cleave_due = {
            let Some(s) = self.jandice_illusion_state_mut(guid) else {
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
            && self.do_cast_spell_if_can(guid, JANDICE_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(5000, 15_000);
            if let Some(s) = self.jandice_illusion_state_mut(guid) {
                s.cleave_timer_ms = next;
            }
        }
    }

    /// `boss_lordalexeibarovAI::Reset` (cpp 37-42).
    pub(super) fn alexei_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.alexei_state_mut(guid) {
            s.immolate_timer_ms = 7000;
            s.veil_of_shadow_timer_ms = 15_000;
        }
        // NEEDS-MAP-HELPER: `LoadCreatureAddon(true)` (cpp 41).
    }

    /// `boss_lordalexeibarovAI::JustDied` (cpp 44-48).
    pub(super) fn alexei_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(SCH_TYPE_ALEXEIBAROV, DONE);
    }

    /// `boss_lordalexeibarovAI::UpdateAI` (cpp 50-77).
    pub(super) fn alexei_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Immolate_Timer (random target).
        let immolate_due = {
            let Some(s) = self.alexei_state_mut(guid) else {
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
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — boss_lord_alexei_barov.cpp:60.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                self.do_cast_spell_if_can(guid, ALEXEI_SPELL_IMMOLATE, CastTarget::Unit(target));
            }
            if let Some(s) = self.alexei_state_mut(guid) {
                s.immolate_timer_ms = 12_000;
            }
        }
        // VeilofShadow_Timer.
        let veil_due = {
            let Some(s) = self.alexei_state_mut(guid) else {
                return;
            };
            if s.veil_of_shadow_timer_ms < diff_ms {
                true
            } else {
                s.veil_of_shadow_timer_ms -= diff_ms;
                false
            }
        };
        if veil_due {
            self.do_cast_spell_if_can(guid, ALEXEI_SPELL_VEIL_OF_SHADOW, CastTarget::Unit(victim));
            if let Some(s) = self.alexei_state_mut(guid) {
                s.veil_of_shadow_timer_ms = 20_000;
            }
        }
    }

    /// `boss_lorekeeperpolkeltAI::Reset` (cpp 33-38; fork never
    /// re-arms a darkplague timer).
    pub(super) fn polkelt_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.polkelt_state_mut(guid) {
            s.volatile_infection_timer_ms = 38_000;
            s.corrosive_acid_timer_ms = 45_000;
            s.noxious_catalyst_timer_ms = 35_000;
        }
    }

    /// `boss_lorekeeperpolkeltAI::Aggro` (cpp 40): triggered aura
    /// cast only when the aura is absent.
    pub(super) fn polkelt_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if !self.bot_has_aura(guid, POLKELT_SPELL_DARKPLAGUE_AURA) {
            let _ = self.cast_spell(
                guid,
                POLKELT_SPELL_DARKPLAGUE_AURA,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
        }
    }

    /// `boss_lorekeeperpolkeltAI::JustDied` (cpp 42-46).
    pub(super) fn polkelt_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(SCH_TYPE_POLKELT, DONE);
    }

    /// `boss_lorekeeperpolkeltAI::UpdateAI` (cpp 48-80).
    pub(super) fn polkelt_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // VolatileInfection_Timer.
        let volatile_due = {
            let Some(s) = self.polkelt_state_mut(guid) else {
                return;
            };
            if s.volatile_infection_timer_ms < diff_ms {
                true
            } else {
                s.volatile_infection_timer_ms -= diff_ms;
                false
            }
        };
        if volatile_due {
            self.do_cast_spell_if_can(
                guid,
                POLKELT_SPELL_VOLATILE_INFECTION,
                CastTarget::Unit(victim),
            );
            if let Some(s) = self.polkelt_state_mut(guid) {
                s.volatile_infection_timer_ms = 32_000;
            }
        }
        // CorrosiveAcid_Timer.
        let acid_due = {
            let Some(s) = self.polkelt_state_mut(guid) else {
                return;
            };
            if s.corrosive_acid_timer_ms < diff_ms {
                true
            } else {
                s.corrosive_acid_timer_ms -= diff_ms;
                false
            }
        };
        if acid_due {
            self.do_cast_spell_if_can(guid, POLKELT_SPELL_CORROSIVE_ACID, CastTarget::Unit(victim));
            if let Some(s) = self.polkelt_state_mut(guid) {
                s.corrosive_acid_timer_ms = 25_000;
            }
        }
        // NoxiousCatalyst_Timer.
        let catalyst_due = {
            let Some(s) = self.polkelt_state_mut(guid) else {
                return;
            };
            if s.noxious_catalyst_timer_ms < diff_ms {
                true
            } else {
                s.noxious_catalyst_timer_ms -= diff_ms;
                false
            }
        };
        if catalyst_due {
            self.do_cast_spell_if_can(
                guid,
                POLKELT_SPELL_NOXIOUS_CATALYST,
                CastTarget::Unit(victim),
            );
            if let Some(s) = self.polkelt_state_mut(guid) {
                s.noxious_catalyst_timer_ms = 38_000;
            }
        }
    }

    /// `boss_rasfrostAI::Reset` (cpp 39-48): the `IceArmor` self-buff
    /// is a triggered cast running at Reset too.
    pub(super) fn ras_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ras_state_mut(guid) {
            s.ice_armor_timer_ms = 2000;
            s.frostbolt_timer_ms = 8000;
            s.chill_nova_timer_ms = 12_000;
            s.freeze_timer_ms = 18_000;
            s.frost_volley_timer_ms = 24_000;
            s.fear_timer_ms = 45_000;
        }
        let _ = self.cast_spell(
            guid,
            RAS_SPELL_ICE_ARMOR,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                triggered_by_aura: false,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        );
    }

    /// `boss_rasfrostAI::UpdateAI` (cpp 50-105).
    #[allow(clippy::too_many_lines)]
    pub(super) fn ras_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // IceArmor_Timer.
        let armor_due = {
            let Some(s) = self.ras_state_mut(guid) else {
                return;
            };
            if s.ice_armor_timer_ms < diff_ms {
                true
            } else {
                s.ice_armor_timer_ms -= diff_ms;
                false
            }
        };
        if armor_due {
            self.do_cast_spell_if_can(guid, RAS_SPELL_ICE_ARMOR, CastTarget::SelfCast);
            if let Some(s) = self.ras_state_mut(guid) {
                s.ice_armor_timer_ms = 180_000;
            }
        }
        // Frostbolt_Timer (random target).
        let bolt_due = {
            let Some(s) = self.ras_state_mut(guid) else {
                return;
            };
            if s.frostbolt_timer_ms < diff_ms {
                true
            } else {
                s.frostbolt_timer_ms -= diff_ms;
                false
            }
        };
        if bolt_due {
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — boss_ras_frostwhisper.cpp:74.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                self.do_cast_spell_if_can(guid, RAS_SPELL_FROSTBOLT, CastTarget::Unit(target));
            }
            if let Some(s) = self.ras_state_mut(guid) {
                s.frostbolt_timer_ms = 8000;
            }
        }
        // Freeze_Timer.
        let freeze_due = {
            let Some(s) = self.ras_state_mut(guid) else {
                return;
            };
            if s.freeze_timer_ms < diff_ms {
                true
            } else {
                s.freeze_timer_ms -= diff_ms;
                false
            }
        };
        if freeze_due {
            self.do_cast_spell_if_can(guid, RAS_SPELL_FREEZE, CastTarget::Unit(victim));
            if let Some(s) = self.ras_state_mut(guid) {
                s.freeze_timer_ms = 24_000;
            }
        }
        // Fear_Timer.
        let fear_due = {
            let Some(s) = self.ras_state_mut(guid) else {
                return;
            };
            if s.fear_timer_ms < diff_ms {
                true
            } else {
                s.fear_timer_ms -= diff_ms;
                false
            }
        };
        if fear_due {
            self.do_cast_spell_if_can(guid, RAS_SPELL_FEAR, CastTarget::Unit(victim));
            if let Some(s) = self.ras_state_mut(guid) {
                s.fear_timer_ms = 30_000;
            }
        }
        // ChillNova_Timer.
        let nova_due = {
            let Some(s) = self.ras_state_mut(guid) else {
                return;
            };
            if s.chill_nova_timer_ms < diff_ms {
                true
            } else {
                s.chill_nova_timer_ms -= diff_ms;
                false
            }
        };
        if nova_due {
            self.do_cast_spell_if_can(guid, RAS_SPELL_CHILL_NOVA, CastTarget::Unit(victim));
            if let Some(s) = self.ras_state_mut(guid) {
                s.chill_nova_timer_ms = 14_000;
            }
        }
        // FrostVolley_Timer.
        let volley_due = {
            let Some(s) = self.ras_state_mut(guid) else {
                return;
            };
            if s.frost_volley_timer_ms < diff_ms {
                true
            } else {
                s.frost_volley_timer_ms -= diff_ms;
                false
            }
        };
        if volley_due {
            self.do_cast_spell_if_can(guid, RAS_SPELL_FROST_VOLLEY, CastTarget::Unit(victim));
            if let Some(s) = self.ras_state_mut(guid) {
                s.frost_volley_timer_ms = 15_000;
            }
        }
    }

    /// `boss_theravenianAI::Reset` (cpp 36-43).
    pub(super) fn ravenian_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ravenian_state_mut(guid) {
            s.trample_timer_ms = 24_000;
            s.cleave_timer_ms = 15_000;
            s.sundering_cleave_timer_ms = 40_000;
            s.knock_away_timer_ms = 32_000;
        }
    }

    /// `boss_theravenianAI::JustDied` (cpp 45-49).
    pub(super) fn ravenian_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(SCH_TYPE_RAVENIAN, DONE);
    }

    /// `boss_theravenianAI::UpdateAI` (cpp 51-88).
    pub(super) fn ravenian_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Trample_Timer.
        let trample_due = {
            let Some(s) = self.ravenian_state_mut(guid) else {
                return;
            };
            if s.trample_timer_ms < diff_ms {
                true
            } else {
                s.trample_timer_ms -= diff_ms;
                false
            }
        };
        if trample_due {
            self.do_cast_spell_if_can(guid, RAVENIAN_SPELL_TRAMPLE, CastTarget::Unit(victim));
            if let Some(s) = self.ravenian_state_mut(guid) {
                s.trample_timer_ms = 10_000;
            }
        }
        // Cleave_Timer.
        let cleave_due = {
            let Some(s) = self.ravenian_state_mut(guid) else {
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
            self.do_cast_spell_if_can(guid, RAVENIAN_SPELL_CLEAVE, CastTarget::Unit(victim));
            if let Some(s) = self.ravenian_state_mut(guid) {
                s.cleave_timer_ms = 7000;
            }
        }
        // SunderingCleave_Timer.
        let sundering_due = {
            let Some(s) = self.ravenian_state_mut(guid) else {
                return;
            };
            if s.sundering_cleave_timer_ms < diff_ms {
                true
            } else {
                s.sundering_cleave_timer_ms -= diff_ms;
                false
            }
        };
        if sundering_due {
            self.do_cast_spell_if_can(
                guid,
                RAVENIAN_SPELL_SUNDERING_CLEAVE,
                CastTarget::Unit(victim),
            );
            if let Some(s) = self.ravenian_state_mut(guid) {
                s.sundering_cleave_timer_ms = 20_000;
            }
        }
        // KnockAway_Timer.
        let knock_due = {
            let Some(s) = self.ravenian_state_mut(guid) else {
                return;
            };
            if s.knock_away_timer_ms < diff_ms {
                true
            } else {
                s.knock_away_timer_ms -= diff_ms;
                false
            }
        };
        if knock_due {
            self.do_cast_spell_if_can(guid, RAVENIAN_SPELL_KNOCK_AWAY, CastTarget::Unit(victim));
            if let Some(s) = self.ravenian_state_mut(guid) {
                s.knock_away_timer_ms = 12_000;
            }
        }
    }

    /// `boss_vectusAI::Reset` (cpp 59-66): gambit/dialogue members are
    /// ctor-only in the fork and untouched here.
    pub(super) fn vectus_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.vectus_state_mut(guid) {
            s.flame_strike_timer_ms = 2000;
            s.blast_wave_timer_ms = 14_000;
            s.full_aggro_done = false;
        }
        // NEEDS-MAP-HELPER: `EnableMoveInLosEvent()` (cpp 65).
    }

    /// `boss_vectusAI::MoveInLineOfSight` (cpp 68-80; routed via
    /// `creature_script_move_in_line_of_sight`).
    pub(super) fn vectus_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let started = self
            .vectus_state_mut(guid)
            .is_none_or(|s| s.dialogue_started);
        if !started {
            // NOTE: `IsPlayer && WithinDist(32) && LOS` gate (cpp 72) is
            // S-41D's LOS family; the player check below is the kept
            // interim.
            let player_near = who.is_player();
            if player_near {
                // `SetDefaultMovementType(WAYPOINT)` + `Initialize()`
                // (cpp 74-75): restart the loaded waypoint path.
                self.motion_clear(guid);
                self.creature_move_waypoint(guid, 0, true);
                if let Some(s) = self.vectus_state_mut(guid) {
                    s.dialogue_started = true;
                }
            }
        }
        // fork `ScriptedAI::MoveInLineOfSight(pWho)` (base sight scan).
        let _ = who;
        self.try_proximity_aggro(guid);
    }

    /// `boss_vectusAI::UpdateAI` (cpp 82-170): the gambit preamble runs
    /// with no target (before the drive); the room-aggro sweep runs
    /// after the first successful drive (fork order).
    pub(super) fn vectus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let gambit_open = self.vectus_state_mut(guid).is_some_and(|s| !s.gambit_done);
        if gambit_open {
            let due = {
                let Some(s) = self.vectus_state_mut(guid) else {
                    return;
                };
                if s.gambit_event_timer_ms < diff_ms {
                    true
                } else {
                    s.gambit_event_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.vectus_gambit_step(guid);
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Room aggro sweep once pulled.
        let sweep = {
            let Some(s) = self.vectus_state_mut(guid) else {
                return;
            };
            if s.full_aggro_done {
                false
            } else {
                s.full_aggro_done = true;
                true
            }
        };
        if sweep {
            let students: Vec<ObjectGuid> = self
                .creatures
                .values()
                .filter(|c| c.info.entry == VECTUS_NPC_STUDENT)
                .filter(|c| {
                    match (
                        self.object_position(guid),
                        self.object_position(c.unit.guid()),
                    ) {
                        (Some(a), Some(b)) => {
                            let dx = a.x - b.x;
                            let dy = a.y - b.y;
                            dx * dx + dy * dy <= 100.0 * 100.0
                        }
                        _ => false,
                    }
                })
                .map(|c| c.unit.guid())
                .collect();
            for student in students {
                let _ = self.object_set_field(
                    student,
                    u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                    VECTUS_FACTION_MONSTER,
                );
                self.attack_start(student, victim);
            }
        }
        // FlameStrike_Timer (self ground cast in the fork; no position
        // arg: `DoCastSpellIfCan(m_creature, ...)`).
        let strike_due = {
            let Some(s) = self.vectus_state_mut(guid) else {
                return;
            };
            if s.flame_strike_timer_ms < diff_ms {
                true
            } else {
                s.flame_strike_timer_ms -= diff_ms;
                false
            }
        };
        if strike_due {
            self.do_cast_spell_if_can(guid, VECTUS_SPELL_FLAMESTRIKE, CastTarget::SelfCast);
            if let Some(s) = self.vectus_state_mut(guid) {
                s.flame_strike_timer_ms = 30_000;
            }
        }
        // BlastWave_Timer.
        let wave_due = {
            let Some(s) = self.vectus_state_mut(guid) else {
                return;
            };
            if s.blast_wave_timer_ms < diff_ms {
                true
            } else {
                s.blast_wave_timer_ms -= diff_ms;
                false
            }
        };
        if wave_due {
            self.do_cast_spell_if_can(guid, VECTUS_SPELL_BLAST_WAVE, CastTarget::Unit(victim));
            if let Some(s) = self.vectus_state_mut(guid) {
                s.blast_wave_timer_ms = 12_000;
            }
        }
        // Frenzy block commented out in the fork (cpp 190-203): skipped.
    }

    /// Gambit event step (vectus cpp 85-128), one timer tick.
    #[allow(clippy::too_many_lines)] // fork gambit-event transcription
    fn vectus_gambit_step(&mut self, guid: ObjectGuid) {
        let (started, found) = self
            .vectus_state_mut(guid)
            .map_or((true, true), |s| (s.gambit_started, s.gambit_found));
        if !started {
            if found {
                // Fork `pGambit->Delete()` (cpp 99; S-41E GO seam).
                if let Some(g) = self.vectus_state_mut(guid).and_then(|s| s.gambit_go) {
                    self.despawn_gameobject_now(g);
                }
                if let Some(s) = self.vectus_state_mut(guid) {
                    s.gambit_event_timer_ms = 12_000;
                    s.gambit_started = true;
                }
            } else {
                // `GetClosestGameObjectWithEntry(GO_DAWN_S_GAMBIT, 100.0f)`.
                let me = self.unit_position(guid).unwrap_or_default();
                let go = self
                    .gameobjects
                    .iter()
                    .filter(|(_, g)| g.info.id == VECTUS_GO_DAWN_GAMBIT)
                    .filter_map(|(g, _)| {
                        self.object_position(*g).map(|p| {
                            let dx = p.x - me.x;
                            let dy = p.y - me.y;
                            (*g, dx * dx + dy * dy)
                        })
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .filter(|(_, d)| *d <= 100.0 * 100.0)
                    .map(|(g, _)| g);
                if let Some(go) = go {
                    if let Some(s) = self.vectus_state_mut(guid) {
                        s.gambit_go = Some(go);
                        s.gambit_event_timer_ms = 2000;
                        s.gambit_found = true;
                    }
                }
            }
            return;
        }
        // Event start: Marduk + students hostile, students transformed.
        if let Some(marduk) =
            self.nearest_creature_with_entry(guid, VECTUS_NPC_MARDUK_BLACKPOOL, 100.0)
        {
            let _ = self.object_set_field(
                marduk,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                VECTUS_FACTION_MONSTER,
            );
            // Fork (boss_vectus.cpp:119-124): aggressive react plus
            // motion/AI re-init (`AIM_Initialize` re-runs the motion
            // master and reselects the AI; the script AI object is
            // stateless here so only the motion half is re-run).
            self.unit_set_react_state(marduk, REACT_AGGRESSIVE);
            self.motion_initialize(marduk);
        }
        let students: Vec<ObjectGuid> = self
            .creatures
            .values()
            .filter(|c| c.info.entry == VECTUS_NPC_STUDENT)
            .filter(|c| {
                match (
                    self.object_position(guid),
                    self.object_position(c.unit.guid()),
                ) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        dx * dx + dy * dy <= 100.0 * 100.0
                    }
                    _ => false,
                }
            })
            .map(|c| c.unit.guid())
            .collect();
        for student in students {
            let _ = self.cast_spell(
                student,
                VECTUS_SPELL_STUDENT_TRANSFORM,
                CastTarget::Unit(student),
                CastOptions {
                    triggered: true,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
            // NEEDS-MAP-HELPER: `CreatureGroup::RemoveMember` +
            // `SetCreatureGroup(nullptr)` (cpp 116-119).
            let _ = self.object_set_field(
                student,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                VECTUS_FACTION_MONSTER,
            );
            // Fork aggressive react + motion re-init (same
            // `AIM_Initialize` half as Marduk above).
            self.unit_set_react_state(student, REACT_AGGRESSIVE);
            self.motion_initialize(student);
        }
        self.do_script_text(VECTUS_SPEECH_GAMBIT_EVENT_START, guid, None, -1);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            VECTUS_FACTION_MONSTER,
        );
        // Fork aggressive react + motion re-init (same
        // `AIM_Initialize` half as Marduk above).
        self.unit_set_react_state(guid, REACT_AGGRESSIVE);
        self.motion_initialize(guid);
        if let Some(s) = self.vectus_state_mut(guid) {
            s.gambit_done = true;
        }
    }

    /// `npc_scholomance_studentAI::Reset` (cpp 232; fork Reset is empty,
    /// `isTransformed` is ctor-only).
    #[allow(clippy::unused_self)]
    pub(super) fn student_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    /// `npc_scholomance_studentAI::Aggro` (cpp 247-258): set the
    /// viewing room, Marduk and Vectus hostile.
    pub(super) fn student_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let students: Vec<ObjectGuid> = self
            .creatures
            .values()
            .filter(|c| c.info.entry == VECTUS_NPC_STUDENT)
            .filter(|c| {
                match (
                    self.object_position(guid),
                    self.object_position(c.unit.guid()),
                ) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        dx * dx + dy * dy <= 100.0 * 100.0
                    }
                    _ => false,
                }
            })
            .map(|c| c.unit.guid())
            .collect();
        for student in students {
            let _ = self.object_set_field(
                student,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                VECTUS_FACTION_MONSTER,
            );
        }
        if let Some(marduk) =
            self.nearest_creature_with_entry(guid, VECTUS_NPC_MARDUK_BLACKPOOL, 100.0)
        {
            let _ = self.object_set_field(
                marduk,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                VECTUS_FACTION_MONSTER,
            );
        }
        if let Some(vectus) = self.nearest_creature_with_entry(guid, VECTUS_NPC_VECTUS, 100.0) {
            let _ = self.object_set_field(
                vectus,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                VECTUS_FACTION_MONSTER,
            );
        }
    }

    /// `npc_scholomance_studentAI::SpellHit` (cpp 234-245; routed via
    /// `creature_script_spell_hit`).
    pub(super) fn student_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != VECTUS_SPELL_STUDENT_TRANSFORM {
            return;
        }
        if let Some(s) = self.student_state_mut(guid) {
            s.is_transformed = true;
        }
        // `GetGUIDLow() == 48949` gate + `ForcedDespawn()` + `Respawn()`
        // (cpp 239-243): the trigger student resets in place now.
        if guid.counter() == STUDENT_TRIGGER_DB_GUID {
            self.despawn_creature_now(guid, u32::MAX);
            self.respawn_creature(guid);
        }
    }

    /// `npc_scholomance_studentAI::JustDied` (cpp 260-286).
    pub(super) fn student_just_died(&mut self, guid: ObjectGuid) {
        let transformed = self
            .student_state_mut(guid)
            .is_some_and(|s| s.is_transformed);
        if !transformed {
            return;
        }
        let any_student = self
            .creatures
            .values()
            .filter(|c| c.info.entry == VECTUS_NPC_STUDENT && c.unit.is_alive())
            .filter(|c| {
                match (
                    self.object_position(guid),
                    self.object_position(c.unit.guid()),
                ) {
                    (Some(a), Some(b)) => {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        dx * dx + dy * dy <= 100.0 * 100.0
                    }
                    _ => false,
                }
            })
            .any(|c| c.unit.guid() != guid);
        if !any_student {
            let vectus = self.instance_get_data64(SCH_DATA_VECTUS);
            let marduke = self.instance_get_data64(SCH_DATA_MARDUKE);
            // NEEDS-MAP-HELPER: CreatureGroup delink of Vectus/Marduke when
            // both resolve and share a group (cpp 270-283).
            let _ = (vectus, marduke);
        }
        self.despawn_creature_now(guid, 0);
    }

    /// `npc_scholomance_studentAI::JustRespawned` (cpp 288-294; routed via
    /// `creature_script_just_respawned`).
    pub(super) fn student_just_respawned(&mut self, guid: ObjectGuid) {
        let transformed = self
            .student_state_mut(guid)
            .is_some_and(|s| s.is_transformed);
        if transformed {
            self.apply_aura_by_id(guid, VECTUS_SPELL_STUDENT_TRANSFORM, guid);
        }
        // fork `Reset()` (empty).
    }

    /// `npc_scholomance_studentAI::EnterEvadeMode` pre-base work
    /// (cpp 296-312); the dispatcher calls reset after.
    pub(super) fn student_enter_evade(&mut self, guid: ObjectGuid) {
        self.remove_all_auras(guid);
        // `DeleteThreatList()` + `CombatStop(true)` (cpp 298-308;
        // `LoadCreatureAddon(true)` re-application is unmodeled — named
        // remainder; `MoveTargetedHome()` + `SetLootRecipient` run in the
        // dispatcher base evade after this pre-base hook).
        self.delete_threat_list(guid);
        self.combat_stop(guid, true);
        let transformed = self
            .student_state_mut(guid)
            .is_some_and(|s| s.is_transformed);
        if transformed {
            self.apply_aura_by_id(guid, VECTUS_SPELL_STUDENT_TRANSFORM, guid);
        }
    }

    /// `npc_the_scourge_cauldronAI::Reset` (wpl cpp 23): stateless.
    #[allow(clippy::unused_self)]
    pub(super) fn cauldron_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // NEEDS-MAP-HELPER: `EnableMoveInLosEvent()` (wpl cpp 23).
    }

    /// `npc_the_scourge_cauldronAI::DoDie` (wpl cpp 25-34).
    fn cauldron_do_die(&mut self, guid: ObjectGuid) {
        // Fork `SetInvincibilityHpThreshold(0)` (wpl cpp 28; direct write).
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.invincibility_hp = 0;
        }
        let hp = self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
        self.deal_damage(guid, guid, hp, false);
        // `GetRespawnDelay() < 600` -> `SetRespawnDelay(600)`
        // (wpl cpp 31-33).
        if self.creature_respawn_delay(guid) < 600 {
            self.set_creature_respawn_delay(guid, 600);
        }
    }

    /// `npc_the_scourge_cauldronAI::MoveInLineOfSight` (wpl cpp 36-75; routed via
    /// `creature_script_move_in_line_of_sight`).
    /// Fork summons at explicit 0,0,0,0 (wpl cpp 48/55/62/69).
    pub(super) fn cauldron_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Fork `who` player early-out (wpl cpp 38-47); area `GetAreaId()`
        // switch + `GetQuestStatus()` pair gates have no helpers (remainder).
        if !who.is_player() {
            return;
        }
        let at = Position::new(0.0, 0.0, 0.0, 0.0);
        // Felstone / Dalson / Gahrron / Writhing summon entry chosen by the
        // area gate above; the four fork entries:
        let _ = self.summon_creature(
            CAULDRON_NPC_FELSTONE,
            at,
            guid,
            CAULDRON_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
            600_000,
        );
        // NEEDS-MAP-HELPER: area-gated choice between CAULDRON_NPC_FELSTONE
        // (11075), CAULDRON_NPC_DALSON (11077), CAULDRON_NPC_GAHRRON (11078),
        // CAULDRON_NPC_WRITHING (11076) (wpl cpp 48/55/62/69).
        self.cauldron_do_die(guid);
    }

    /// `npc_andorhal_towerAI::Reset` (wpl cpp 88): stateless.
    #[allow(clippy::unused_self)]
    pub(super) fn andorhal_tower_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // NEEDS-MAP-HELPER: `EnableMoveInLosEvent()` (wpl cpp 88).
    }

    /// `npc_andorhal_towerAI::MoveInLineOfSight` (wpl cpp 90-97; routed via
    /// `creature_script_move_in_line_of_sight`).
    #[allow(clippy::unused_self)]
    pub(super) fn andorhal_tower_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        let _ = (guid, who);
        // NEEDS-MAP-HELPER: `TYPEID_PLAYER` gate +
        // `GetClosestGameObjectWithEntry(GO_BEACON_TORCH, 20.0f)` +
        // `KilledMonsterCredit(entry, guid)` (wpl cpp 92-96).
        let _ = ANDORHAL_GO_BEACON_TORCH;
    }

    /// `npc_highprotectorlorikAI::Reset` (wpl cpp 127-135).
    pub(super) fn lorik_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.lorik_state_mut(guid) {
            s.global_cooldown_ms = 0;
            s.arcane_blast_timer_ms = 7000;
            s.divine_shield_timer_ms = 2000;
            s.holy_light_timer_ms = 2000;
            s.shield_slam_timer_ms = 2000;
        }
    }

    /// `npc_highprotectorlorikAI::UpdateAI` (wpl cpp 137-218). The aura
    /// upkeep runs before the combat drive (fork order).
    #[allow(clippy::too_many_lines)]
    pub(super) fn lorik_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.bot_has_aura(guid, LORIK_SPELL_RETRIBUTION_AURA) {
            let _ = self.cast_spell(
                guid,
                LORIK_SPELL_RETRIBUTION_AURA,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // GlobalCD block (fork `IsNonMeleeSpellCasted` ~ active cast).
        let gcd_start = self
            .lorik_state_mut(guid)
            .map_or(0, |s| s.global_cooldown_ms);
        let gcd = if gcd_start > diff_ms {
            if let Some(s) = self.lorik_state_mut(guid) {
                s.global_cooldown_ms -= diff_ms;
            }
            gcd_start - diff_ms
        } else if self.bot_casting_spell(guid).is_some() {
            if let Some(s) = self.lorik_state_mut(guid) {
                s.global_cooldown_ms = 1;
            }
            1
        } else {
            if let Some(s) = self.lorik_state_mut(guid) {
                s.global_cooldown_ms = 0;
            }
            0
        };
        // DIVINESHIELD (<=15% health, off-GCD).
        let shield_due = {
            let Some(s) = self.lorik_state_mut(guid) else {
                return;
            };
            if s.divine_shield_timer_ms < diff_ms {
                true
            } else {
                s.divine_shield_timer_ms -= diff_ms;
                false
            }
        };
        if shield_due
            && gcd == 0
            && self.creature_health_percent(guid) <= 15.0
            && self.do_cast_spell_if_can(guid, LORIK_SPELL_DIVINE_SHIELD, CastTarget::SelfCast)
        {
            if let Some(s) = self.lorik_state_mut(guid) {
                s.divine_shield_timer_ms = 45_000;
                s.global_cooldown_ms = 1000;
            }
        }
        // ARCANEBLAST (urand re-roll on success, fork order).
        let blast_due = {
            let Some(s) = self.lorik_state_mut(guid) else {
                return;
            };
            if s.arcane_blast_timer_ms < diff_ms {
                true
            } else {
                s.arcane_blast_timer_ms -= diff_ms;
                false
            }
        };
        if blast_due {
            let off_gcd = self
                .lorik_state_mut(guid)
                .is_some_and(|s| s.global_cooldown_ms == 0);
            if off_gcd
                && self.do_cast_spell_if_can(
                    guid,
                    LORIK_SPELL_ARCANE_BLAST,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(10_000, 12_000);
                if let Some(s) = self.lorik_state_mut(guid) {
                    s.arcane_blast_timer_ms = next;
                    s.global_cooldown_ms = 1000;
                }
            }
        }
        // HOLYLIGHT (<=60% health, mana gate; `GetPower(POWER_MANA)` ~
        // UNIT_FIELD_POWER1).
        let light_due = {
            let Some(s) = self.lorik_state_mut(guid) else {
                return;
            };
            if s.holy_light_timer_ms < diff_ms {
                true
            } else {
                s.holy_light_timer_ms -= diff_ms;
                false
            }
        };
        if light_due {
            let mana = self.unit_value_u32(guid, offsets::UNIT_FIELD_POWER1);
            let off_gcd = self
                .lorik_state_mut(guid)
                .is_some_and(|s| s.global_cooldown_ms == 0);
            if off_gcd
                && self.creature_health_percent(guid) <= 60.0
                && mana > 700
                && self.do_cast_spell_if_can(guid, LORIK_SPELL_HOLY_LIGHT, CastTarget::SelfCast)
            {
                let next = self.rng.urand(2000, 6000);
                if let Some(s) = self.lorik_state_mut(guid) {
                    s.holy_light_timer_ms = next;
                    s.global_cooldown_ms = 1000;
                }
            }
        }
        // SHIELDSLAM (victim mid-cast, off-GCD).
        let slam_due = {
            let Some(s) = self.lorik_state_mut(guid) else {
                return;
            };
            if s.shield_slam_timer_ms < diff_ms {
                true
            } else {
                s.shield_slam_timer_ms -= diff_ms;
                false
            }
        };
        if slam_due {
            let victim_casting = self.bot_casting_spell(victim).is_some();
            let off_gcd = self
                .lorik_state_mut(guid)
                .is_some_and(|s| s.global_cooldown_ms == 0);
            if off_gcd
                && victim_casting
                && self.do_cast_spell_if_can(
                    guid,
                    LORIK_SPELL_SHIELD_SLAM,
                    CastTarget::Unit(victim),
                )
            {
                if let Some(s) = self.lorik_state_mut(guid) {
                    s.shield_slam_timer_ms = 9000;
                    s.global_cooldown_ms = 1000;
                }
            }
        }
    }
}
